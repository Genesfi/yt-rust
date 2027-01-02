mod background;
mod cache;
mod media;
mod types;
mod watch;

#[cfg(test)]
mod tests;

pub use media::encode_base64;
pub use types::{DownloadControlAction, PlaybackCursor, Request, Response};
pub use watch::pick_format_index;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

use crossbeam_channel::{Receiver, Sender, unbounded};

use crate::auth::{self, Session, TvPollResult};
use crate::innertube::{self, FeedPage};
use crate::model::{PoTokenMode, PreferredQuality, SidebarChannel, VideoItem, WatchData};
use crate::potoken::PoTokenClient;
use crate::proxy::StreamProxy;
use crate::{login, mpv, sponsorblock, win_shell, ytdlp};

use self::background::{report_history_loop, rotate_cookies_loop};
use self::cache::{ThumbDiskCache, load_guide_and_backfill_thumbs};
use self::media::{blur_ambient_art, resolve_related_chip_fallback};
#[allow(unused_imports)]
use self::watch::{
    TV_AUTH_LINKED, TV_LINK_GEN, get_tv_bearer, init_tv_auth, resolve_watch, resolve_watch_inner,
    resolve_watch_with_height, select_and_wrap_watch, select_and_wrap_watch_height, set_tv_auth,
    stream_ua_for_source, tv_auth_is_linked,
};

#[derive(Clone)]
pub struct Backend {
    pub tx: Sender<Request>,
    pub rx: Receiver<Response>,
    pub data_dir: PathBuf,
    proxy: Option<StreamProxy>,
    pub cursor: Arc<PlaybackCursor>,
    auth_epoch: Arc<AtomicU64>,
    http: reqwest::Client,
    rt: tokio::runtime::Handle,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl Backend {
    pub fn auth_epoch(&self) -> u64 {
        self.auth_epoch.load(Ordering::SeqCst)
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn http(&self) -> reqwest::Client {
        self.http.clone()
    }

    pub fn spawn_task<F>(&self, fut: F)
    where
        F: std::future::Future<Output = ()> + Send + 'static,
    {
        self.rt.spawn(fut);
    }

    pub fn wake(&self) {
        (self.wake)();
    }

    pub fn proxy_url(&self, raw_url: &str, content_length: u64) -> String {
        match &self.proxy {
            Some(p) => {
                if raw_url.contains("c=TVHTML5") {
                    p.register_with_ua(raw_url, content_length, innertube::TV_UA)
                } else if raw_url.contains("c=WEB") {
                    p.register_with_ua(raw_url, content_length, innertube::WEB_UA)
                } else {
                    p.register(raw_url, content_length)
                }
            }
            None => raw_url.to_owned(),
        }
    }

    pub fn proxy_hls_url(&self, raw_url: &str, max_height: u32, is_live: bool) -> String {
        match &self.proxy {
            Some(p) => p.register_hls(raw_url, max_height, is_live),
            None => raw_url.to_owned(),
        }
    }

    pub fn proxy_hls_live_tail_url(&self, raw_url: &str) -> String {
        match &self.proxy {
            Some(p) => p.register_hls_live_tail(raw_url),
            None => raw_url.to_owned(),
        }
    }

    pub fn live_dvr_lcat_url(&self, session_id: u64, track_id: &str, start_sq: u64) -> Option<String> {
        self.proxy
            .as_ref()
            .map(|p| p.live_dvr_lcat_url(session_id, track_id, start_sq))
    }

    pub fn live_dvr_window(&self, session_id: u64) -> Option<yt_core::live_dvr::LiveDvrWindow> {
        self.proxy.as_ref()?.live_dvr_window(session_id)
    }

    pub fn cancel_live_dvr(&self, session_id: u64) {
        if let Some(p) = &self.proxy {
            p.cancel_live_dvr(session_id);
        }
    }

    pub fn cancel_proxy_url(&self, url: &str) {
        if let Some(p) = &self.proxy {
            p.cancel_url(url);
        }
    }

    pub fn cancel_idle_proxy_sessions(&self, keep_urls: &[&str]) {
        if let Some(p) = &self.proxy {
            p.cancel_idle_sessions_except(keep_urls);
        }
    }

    pub fn clear_hls_preload(&self) {
        if let Some(p) = &self.proxy {
            p.clear_hls_preload();
        }
    }

    pub fn is_proxy_forbidden(&self, url: &str) -> bool {
        self.proxy
            .as_ref()
            .is_some_and(|p| p.is_session_forbidden(url))
    }

    pub fn is_proxy_failed(&self, url: &str) -> bool {
        self.proxy
            .as_ref()
            .is_some_and(|p| p.is_session_failed(url))
    }

    pub fn estimated_bandwidth_bps(&self) -> Option<(u64, std::time::Duration)> {
        self.proxy.as_ref().and_then(|p| p.estimated_bps())
    }

    pub fn spawn(data_dir: PathBuf, wake: Arc<dyn Fn() + Send + Sync>) -> Self {
        let (req_tx, req_rx) = unbounded::<Request>();
        let (resp_tx, resp_rx) = unbounded::<Response>();
        let (proxy_tx, proxy_rx) = std::sync::mpsc::channel::<Option<StreamProxy>>();
        let cursor = Arc::new(PlaybackCursor::new());
        let cursor_bg = cursor.clone();
        let auth_epoch = Arc::new(AtomicU64::new(0));
        let auth_epoch_bg = auth_epoch.clone();
        let saved_accounts_lock = Arc::new(std::sync::Mutex::new(()));
        let saved_accounts_gen = Arc::new(AtomicU64::new(0));
        let dir_clone = data_dir.clone();

        let tokio_workers = std::thread::available_parallelism()
            .map_or(2, |n| n.get().clamp(2, 4));
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(tokio_workers)
            .enable_all()
            .build()
            .expect("tokio runtime");
        let rt_handle = rt.handle().clone();
        let http = reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
            .build()
            .expect("reqwest client");
        let http_for_struct = http.clone();
        let wake_for_struct = wake.clone();

        std::thread::Builder::new()
            .name("yt-rust-backend".into())
            .spawn(move || {
                rt.block_on(async move {
                    let proxy = StreamProxy::start(http.clone()).await.ok();
                    let _ = proxy_tx.send(proxy.clone());

                    // Monitor the host's primary IPv4/IPv6 local route (zero packets sent) to
                    // evict stale pooled sockets and notify playback immediately on network switch.
                    {
                        let proxy_net = proxy.clone();
                        let resp_net = resp_tx.clone();
                        let wake_net = wake.clone();
                        tokio::spawn(async move {
                            let mut last_fp = probe_network_fingerprint();
                            let mut interval =
                                tokio::time::interval(std::time::Duration::from_secs(2));
                            interval.set_missed_tick_behavior(
                                tokio::time::MissedTickBehavior::Skip,
                            );
                            interval.tick().await;
                            loop {
                                interval.tick().await;
                                let fp = probe_network_fingerprint();
                                if fp == last_fp {
                                    continue;
                                }
                                let prev = last_fp;
                                last_fp = fp;
                                // Only trigger recovery when transitioning onto a reachable route.
                                if fp != (None, None) && prev != (None, None)
                                    || (prev == (None, None) && fp != (None, None))
                                {
                                    log::info!(
                                        "Network change detected: {:?} -> {:?}; resetting HTTP connection pools",
                                        prev,
                                        fp
                                    );
                                    if let Some(p) = proxy_net.as_ref() {
                                        p.reset_connection_pools();
                                    } else {
                                        crate::proxy::reset_http_clients();
                                    }
                                    let _ = resp_net.send(Response::NetworkChanged);
                                    wake_net();
                                }
                            }
                        });
                    }

                    // Pre-warm the in-process QuickJS challenge solver immediately in parallel with
                    // initial web config and account fetches so TVHTML5/WEB fallback is instant.
                    let jsc = Arc::new(crate::jsc::Solver::new(&dir_clone));
                    {
                        let jsc_warm = jsc.clone();
                        let http_warm = http.clone();
                        tokio::spawn(async move {
                            if let Err(e) = jsc_warm.warm(&http_warm).await {
                                log::debug!("jsc warm-up skipped: {e:#}");
                            }
                        });
                    }

                    let thumb_cache = Arc::new(Mutex::new(ThumbDiskCache::load(&dir_clone)));
                    let latest_guide_channels: Arc<Mutex<Vec<SidebarChannel>>> =
                        Arc::new(Mutex::new(Vec::new()));
                    let latest_home_items: Arc<Mutex<Vec<VideoItem>>> =
                        Arc::new(Mutex::new(Vec::new()));
                    ytdlp::remove_leftover_cookies(&dir_clone);
                    let _ = std::fs::remove_file(dir_clone.join("notif_debug.json"));
                    let session = Session::load(&dir_clone);
                    let shared_session = Arc::new(Mutex::new(session.clone()));
                    let saved = if let Some(ref s) = session {
                        let list = Session::load_saved_accounts(&dir_clone);
                        if !list.iter().any(|existing| {
                            existing.matches_account(
                                s.account_channel_id.as_deref(),
                                s.account_name.as_deref(),
                            )
                        }) {
                            Session::save_account_snapshot(s, &dir_clone)
                        } else {
                            auth::summaries_of(&list)
                        }
                    } else {
                        auth::summaries_of(&Session::load_saved_accounts(&dir_clone))
                    };
                    if !saved.is_empty() {
                        let _ = resp_tx.send(Response::SavedAccountsUpdated(saved));
                    }
                    if let Some(ref s) = session {
                        let _ = resp_tx.send(Response::SignedIn {
                            name: s.account_name.clone(),
                            avatar: s.account_avatar.clone(),
                            channel_id: s.account_channel_id.clone(),
                            restored: true,
                        });
                        wake();
                    } else {
                        let _ = resp_tx.send(Response::SessionRestoreSignedOut);
                        wake();
                    }
                    let tv_linked = init_tv_auth(&dir_clone).await;
                    let _ = resp_tx.send(Response::TvAuthStatus { linked: tv_linked });
                    let mut cfg = innertube::fetch_web_config(&http, session.as_ref()).await;
                    let mut detected_gl = cfg.gl.clone();
                    let mut location_override: Option<String> = None;
                    let _ = resp_tx.send(Response::DetectedLocation(detected_gl.clone()));
                    wake();

                    if let Some(ref s) = session {
                        // Refresh account display name/avatar/channel_id in the background so
                        // startup Home & Watch auto-resume are never blocked on an extra RTT.
                        {
                            let http_acc = http.clone();
                            let cfg_acc = cfg.clone();
                            let mut s_acc = s.clone();
                            let epoch = auth_epoch_bg.clone();
                            let saved_lock = saved_accounts_lock.clone();
                            let saved_gen = saved_accounts_gen.clone();
                            let initial_saved_gen = saved_gen.load(Ordering::SeqCst);
                            let current = shared_session.clone();
                            let dir_acc = dir_clone.clone();
                            let tx_acc = resp_tx.clone();
                            let wake_acc = wake.clone();
                            tokio::spawn(async move {
                                if let Some((name, avatar, channel_id)) =
                                    innertube::fetch_account_info(&http_acc, &cfg_acc, &s_acc).await
                                {
                                    let mut active = current.lock().unwrap();
                                    if epoch.load(Ordering::SeqCst) != 0
                                        || active.as_ref().is_none_or(|s| {
                                            s.cookie != s_acc.cookie
                                                || s.session_index != s_acc.session_index
                                                || s.delegated_session_id
                                                    != s_acc.delegated_session_id
                                        })
                                        || (s_acc.account_channel_id.is_some()
                                            && !s_acc.verifies_identity(channel_id.as_deref(), &name))
                                    {
                                        return;
                                    }
                                    let changed = s_acc.account_name.as_deref() != Some(name.as_str())
                                        || s_acc.account_avatar != avatar
                                        || (channel_id.is_some()
                                            && s_acc.account_channel_id != channel_id);
                                    s_acc.account_name = Some(name.clone());
                                    s_acc.account_avatar = avatar.clone();
                                    if channel_id.is_some() {
                                        s_acc.account_channel_id = channel_id.clone();
                                    }
                                    if changed {
                                        s_acc.save(&dir_acc);
                                        *active = Some(s_acc.clone());
                                        let _ = tx_acc.send(Response::SignedIn {
                                            name: Some(name),
                                            avatar,
                                            channel_id: s_acc.account_channel_id.clone(),
                                            restored: true,
                                        });
                                        wake_acc();
                                    }
                                }
                                let discovered =
                                    innertube::fetch_accounts_list(&http_acc, &cfg_acc, &s_acc)
                                        .await;
                                if !discovered.is_empty() {
                                    let extra: Vec<Session> = discovered
                                        .into_iter()
                                        .map(|opt| {
                                            let mut item = Session::from_cookie_with_index(
                                                s_acc.cookie.clone(),
                                                opt.session_index,
                                            );
                                            item.delegated_session_id = opt.delegated_session_id;
                                            item.account_name = Some(opt.name);
                                            item.account_avatar = opt.avatar;
                                            item.account_channel_id = opt.channel_id;
                                            item
                                        })
                                        .collect();
                                    let saved = {
                                        let _guard = saved_lock.lock().unwrap();
                                        if epoch.load(Ordering::SeqCst) != 0
                                            || saved_gen.load(Ordering::SeqCst) != initial_saved_gen
                                        {
                                            return;
                                        }
                                        Session::merge_discovered_accounts(
                                            &extra, &s_acc, &dir_acc,
                                        )
                                    };
                                    let _ = tx_acc.send(Response::SavedAccountsUpdated(saved));
                                    wake_acc();
                                }
                            });
                        }
                        tokio::spawn(load_guide_and_backfill_thumbs(
                            http.clone(),
                            cfg.clone(),
                            s.clone(),
                            thumb_cache.clone(),
                            latest_guide_channels.clone(),
                            dir_clone.clone(),
                            resp_tx.clone(),
                            wake.clone(),
                        ));
                        let http_sub = http.clone();
                        let cfg_sub = cfg.clone();
                        let s_sub = s.clone();
                        let tx_sub = resp_tx.clone();
                        let wake_sub = wake.clone();
                        let guide_sub = latest_guide_channels.clone();
                        let home_sub = latest_home_items.clone();
                        let epoch_sub = auth_epoch_bg.clone();
                        let tc_sub = thumb_cache.clone();
                        tokio::spawn(async move {
                            let (sub_res, unseen_res) = tokio::join!(
                                innertube::subscriptions_feed(&http_sub, None, &cfg_sub, &s_sub),
                                innertube::fetch_unseen_notification_count(
                                    &http_sub, &cfg_sub, &s_sub
                                ),
                            );
                            if epoch_sub.load(Ordering::SeqCst) != 0 { return; }
                            let native_unseen = unseen_res.unwrap_or(0);
                            if native_unseen > 0 {
                                let _ = tx_sub.send(Response::NotificationsCountLoaded(native_unseen));
                                wake_sub();
                            }
                            if let Ok(page) = sub_res {
                                if native_unseen == 0 {
                                    let guide_snap = guide_sub.lock().unwrap().clone();
                                    let home_snap = home_sub.lock().unwrap().clone();
                                    let av_snap = tc_sub.lock().unwrap().channel_avatars.clone();
                                    let seed = std::time::SystemTime::now()
                                        .duration_since(std::time::UNIX_EPOCH)
                                        .map_or(1, |d| d.as_secs());
                                    let (_, fb_unseen) = innertube::build_subscription_notifications(
                                        &page.items,
                                        &guide_snap,
                                        &home_snap,
                                        &av_snap,
                                        seed,
                                    );
                                    if fb_unseen > 0 {
                                        let _ = tx_sub
                                            .send(Response::NotificationsCountLoaded(fb_unseen));
                                    }
                                }
                                let _ = tx_sub.send(Response::SubscriptionsLoaded {
                                    items: page.items,
                                    continuation: page.continuation,
                                    append: false,
                                });
                                wake_sub();
                            }
                        });
                    }

                    let potoken = Arc::new(PoTokenClient::new(&dir_clone));
                    let po_token_mode = Arc::new(AtomicU8::new(PoTokenMode::Auto.as_u8()));
                    let short_cache: Arc<
                        tokio::sync::Mutex<
                            HashMap<String, (Response, PreferredQuality, std::time::Instant)>,
                        >,
                    > = Arc::new(tokio::sync::Mutex::new(HashMap::new()));
                    let short_inflight: Arc<tokio::sync::Mutex<std::collections::HashSet<String>>> =
                        Arc::new(tokio::sync::Mutex::new(std::collections::HashSet::new()));
                    let watch_cache: Arc<
                        tokio::sync::Mutex<
                            HashMap<
                                String,
                                (
                                    WatchData,
                                    bool,
                                    String,
                                    PreferredQuality,
                                    std::time::Instant,
                                ),
                            >,
                        >,
                    > = Arc::new(tokio::sync::Mutex::new(HashMap::new()));
                    let watch_inflight: Arc<tokio::sync::Mutex<std::collections::HashSet<String>>> =
                        Arc::new(tokio::sync::Mutex::new(std::collections::HashSet::new()));
                    let watch_notify = Arc::new(tokio::sync::Notify::new());
                    let short_notify = Arc::new(tokio::sync::Notify::new());
                    let hover_cache: Arc<
                        tokio::sync::Mutex<
                            HashMap<String, (String, Option<String>, f64, bool, u32, std::time::Instant)>,
                        >,
                    > = Arc::new(tokio::sync::Mutex::new(HashMap::new()));
                    let hover_gen = Arc::new(std::sync::atomic::AtomicU64::new(0));
                    let stream_recover_gen: Arc<std::sync::Mutex<HashMap<String, u64>>> =
                        Arc::new(std::sync::Mutex::new(HashMap::new()));
                    let watch_req_inflight: Arc<
                        std::sync::Mutex<HashMap<String, (PreferredQuality, u64)>>,
                    > = Arc::new(std::sync::Mutex::new(HashMap::new()));
                    let download_controls: Arc<std::sync::Mutex<HashMap<u64, Arc<AtomicU8>>>> =
                        Arc::new(std::sync::Mutex::new(HashMap::new()));
                    let ai_cut_tasks: Arc<
                        std::sync::Mutex<HashMap<u64, tokio::task::AbortHandle>>,
                    > = Arc::new(std::sync::Mutex::new(HashMap::new()));
                    {
                        let rot_http = http.clone();
                        let rot_sess = shared_session.clone();
                        let rot_epoch = auth_epoch_bg.clone();
                        let rot_dir = dir_clone.clone();
                        let rot_tx = resp_tx.clone();
                        let rot_wake = wake.clone();
                        tokio::spawn(async move {
                            rotate_cookies_loop(
                                rot_http, rot_sess, rot_epoch, rot_dir, rot_tx, rot_wake,
                            )
                            .await;
                        });
                    }

                    while let Ok(req) = req_rx.recv() {
                        let session = shared_session.lock().unwrap().clone();
                        let http = http.clone();
                        let resp_tx = resp_tx.clone();
                        let wake = wake.clone();
                        let data_dir = dir_clone.clone();
                        let thumb_cache = thumb_cache.clone();
                        let potoken = potoken.clone();
                        let jsc = jsc.clone();
                        let po_token_mode = po_token_mode.clone();
                        let short_cache = short_cache.clone();
                        let short_inflight = short_inflight.clone();
                        let short_notify = short_notify.clone();
                        let watch_cache = watch_cache.clone();
                        let watch_inflight = watch_inflight.clone();
                        let watch_notify = watch_notify.clone();
                        let hover_cache = hover_cache.clone();
                        let hover_gen = hover_gen.clone();
                        let ai_cut_tasks = ai_cut_tasks.clone();

                        match req {
                            Request::RefreshGuide => {
                                if let Some(s) = session.clone() {
                                    tokio::spawn(load_guide_and_backfill_thumbs(
                                        http.clone(),
                                        cfg.clone(),
                                        s,
                                        thumb_cache.clone(),
                                        latest_guide_channels.clone(),
                                        dir_clone.clone(),
                                        resp_tx.clone(),
                                        wake.clone(),
                                    ));
                                }
                            }
                            Request::LoadHome {
                                requested_chip,
                                params,
                                continuation,
                                append,
                                auth_epoch: req_epoch,
                            } => {
                                if req_epoch != auth_epoch_bg.load(Ordering::SeqCst) {
                                    continue;
                                }
                                match innertube::home_feed(
                                    &http,
                                    params.as_deref(),
                                    continuation.as_deref(),
                                    &cfg,
                                    session.as_ref(),
                                )
                                .await
                                {
                                    Ok(FeedPage {
                                        items,
                                        chips,
                                        continuation,
                                        visitor_data,
                                        is_fallback_trending,
                                        ..
                                    }) => {
                                        if req_epoch != auth_epoch_bg.load(Ordering::SeqCst) {
                                            continue;
                                        }
                                        if visitor_data.is_some() {
                                            cfg.visitor_data = visitor_data;
                                        }
                                        if !append && !items.is_empty() {
                                            *latest_home_items.lock().unwrap() = items.clone();
                                        }
                                        let _ = resp_tx.send(Response::HomeLoaded {
                                            requested_chip,
                                            items,
                                            chips,
                                            continuation,
                                            append,
                                            is_fallback_trending,
                                        });
                                    }
                                    Err(e) => {
                                        if req_epoch != auth_epoch_bg.load(Ordering::SeqCst) {
                                            continue;
                                        }
                                        let phase = if append { "pagination: " } else { "" };
                                        let _ = resp_tx.send(Response::Error(format!(
                                            "Home feed failed: {phase}{e:#}"
                                        )));
                                    }
                                }
                                wake();
                            }
                            Request::LoadCommunityMeta {
                                video_id,
                                sponsorblock,
                                dearrow,
                                ryd,
                            } => {
                                if sponsorblock {
                                    let sb_http = http.clone();
                                    let sb_id = video_id.clone();
                                    let sb_tx = resp_tx.clone();
                                    let sb_wake = wake.clone();
                                    tokio::spawn(async move {
                                        let (segments, ok) = match sponsorblock::fetch_segments(
                                            &sb_http, &sb_id,
                                        )
                                        .await
                                        {
                                            Ok(segs) => (segs, true),
                                            Err(_) => (Vec::new(), false),
                                        };
                                        let _ = sb_tx.send(Response::SponsorSegments {
                                            video_id: sb_id,
                                            segments,
                                            ok,
                                        });
                                        sb_wake();
                                    });
                                }
                                if dearrow {
                                    let da_http = http.clone();
                                    let da_id = video_id.clone();
                                    let da_tx = resp_tx.clone();
                                    let da_wake = wake.clone();
                                    tokio::spawn(async move {
                                        let (title, thumbnail_url, ok) =
                                            match sponsorblock::fetch_dearrow(&da_http, &da_id)
                                                .await
                                            {
                                                Ok(Some(b)) => (b.title, b.thumbnail_url, true),
                                                Ok(None) => (None, None, true),
                                                Err(_) => (None, None, false),
                                            };
                                        let _ = da_tx.send(Response::DeArrowLoaded {
                                            video_id: da_id,
                                            title,
                                            thumbnail_url,
                                            ok,
                                        });
                                        da_wake();
                                    });
                                }
                                if ryd {
                                    let ryd_http = http.clone();
                                    let ryd_id = video_id.clone();
                                    let ryd_tx = resp_tx.clone();
                                    let ryd_wake = wake.clone();
                                    tokio::spawn(async move {
                                        let dislikes_text =
                                            sponsorblock::fetch_dislikes_count(&ryd_http, &ryd_id)
                                                .await;
                                        let _ = ryd_tx.send(Response::DislikesLoaded {
                                            video_id: ryd_id,
                                            dislikes_text,
                                        });
                                        ryd_wake();
                                    });
                                }
                            }
                            Request::LoadDeArrowBatch { video_ids } => {
                                let da_http = http.clone();
                                let da_tx = resp_tx.clone();
                                let da_wake = wake.clone();
                                tokio::spawn(async move {
                                    let sem = Arc::new(tokio::sync::Semaphore::new(4));
                                    for da_id in video_ids {
                                        let Ok(permit) = sem.clone().acquire_owned().await else {
                                            break;
                                        };
                                        let http = da_http.clone();
                                        let tx = da_tx.clone();
                                        let wake = da_wake.clone();
                                        tokio::spawn(async move {
                                            let _permit = permit;
                                            let (title, thumbnail_url, ok) =
                                                match sponsorblock::fetch_dearrow(&http, &da_id)
                                                    .await
                                                {
                                                    Ok(Some(b)) => (b.title, b.thumbnail_url, true),
                                                    Ok(None) => (None, None, true),
                                                    Err(_) => (None, None, false),
                                                };
                                            let _ = tx.send(Response::DeArrowLoaded {
                                                video_id: da_id,
                                                title,
                                                thumbnail_url,
                                                ok,
                                            });
                                            wake();
                                        });
                                    }
                                });
                            }
                            Request::LoadSubscriptions { continuation } => {
                                let Some(ref s) = session else {
                                    let _ = resp_tx.send(Response::Error(
                                        "Sign in to view Subscriptions".into(),
                                    ));
                                    wake();
                                    continue;
                                };
                                let append = continuation.is_some();
                                match innertube::subscriptions_feed(
                                    &http,
                                    continuation.as_deref(),
                                    &cfg,
                                    s,
                                )
                                .await
                                {
                                    Ok(FeedPage {
                                        items,
                                        continuation,
                                        visitor_data,
                                        ..
                                    }) => {
                                        if visitor_data.is_some() {
                                            cfg.visitor_data = visitor_data;
                                        }
                                        let _ = resp_tx.send(Response::SubscriptionsLoaded {
                                            items,
                                            continuation,
                                            append,
                                        });
                                    }
                                    Err(e) => {
                                        let _ = resp_tx.send(Response::Error(format!(
                                            "Subscriptions failed: {e:#}"
                                        )));
                                    }
                                }
                                wake();
                            }
                            Request::LoadSubscribedChannels {
                                params,
                                continuation,
                                append,
                            } => {
                                let Some(ref s) = session else {
                                    let _ = resp_tx.send(Response::Error(
                                        "Sign in to view all subscriptions".into(),
                                    ));
                                    wake();
                                    continue;
                                };
                                match innertube::subscribed_channels(
                                    &http,
                                    params.as_deref(),
                                    continuation.as_deref(),
                                    &cfg,
                                    s,
                                )
                                .await
                                {
                                    Ok(page) => {
                                        if page.visitor_data.is_some() {
                                            cfg.visitor_data = page.visitor_data;
                                        }
                                        let _ = resp_tx.send(Response::SubscribedChannelsLoaded {
                                            channels: page.channels,
                                            sort_options: page.sort_options,
                                            continuation: page.continuation,
                                            append,
                                        });
                                    }
                                    Err(e) => {
                                        let _ = resp_tx.send(Response::Error(format!(
                                            "All subscriptions failed: {e:#}"
                                        )));
                                    }
                                }
                                wake();
                            }
                            Request::LoadHistory {
                                query,
                                continuation,
                            } => {
                                let Some(ref s) = session else {
                                    continue;
                                };
                                let append = continuation.is_some();
                                match innertube::history_feed(
                                    &http,
                                    query.as_deref(),
                                    continuation.as_deref(),
                                    &cfg,
                                    s,
                                )
                                .await
                                {
                                    Ok((
                                        FeedPage {
                                            items,
                                            continuation,
                                            visitor_data,
                                            ..
                                        },
                                        feedback_tokens,
                                        hmeta,
                                    )) => {
                                        if visitor_data.is_some() {
                                            cfg.visitor_data = visitor_data;
                                        }
                                        let _ = resp_tx.send(Response::HistoryLoaded {
                                            items,
                                            continuation,
                                            append,
                                            feedback_tokens,
                                            clear_token: hmeta.clear_token,
                                            pause_token: hmeta.pause_token,
                                            is_paused: hmeta.is_paused,
                                        });
                                    }
                                    Err(e) => {
                                        let _ = resp_tx.send(Response::Error(format!(
                                            "History failed: {e:#}"
                                        )));
                                    }
                                }
                                wake();
                            }
                            Request::ClearWatchHistory { feedback_token } => {
                                if let (Some(tok), Some(s)) = (feedback_token, session.clone()) {
                                    let cfg_clone = cfg.clone();
                                    tokio::spawn(async move {
                                        match innertube::remove_from_history(
                                            &http,
                                            &tok,
                                            &cfg_clone,
                                            &s,
                                        )
                                        .await
                                        {
                                            Ok(()) => {
                                                let _ = resp_tx.send(Response::HistoryCleared);
                                            }
                                            Err(e) => {
                                                let _ = resp_tx.send(Response::Error(format!(
                                                    "Clear watch history failed: {e:#}"
                                                )));
                                            }
                                        }
                                        wake();
                                    });
                                } else {
                                    let _ = resp_tx.send(Response::HistoryCleared);
                                    wake();
                                }
                            }
                            Request::TogglePauseWatchHistory {
                                pause,
                                feedback_token,
                            } => {
                                if let (Some(tok), Some(s)) = (feedback_token, session.clone()) {
                                    let cfg_clone = cfg.clone();
                                    tokio::spawn(async move {
                                        match innertube::remove_from_history(
                                            &http,
                                            &tok,
                                            &cfg_clone,
                                            &s,
                                        )
                                        .await
                                        {
                                            Ok(()) => {
                                                let _ = resp_tx
                                                    .send(Response::HistoryPauseUpdated(pause));
                                            }
                                            Err(e) => {
                                                let _ = resp_tx.send(Response::Error(format!(
                                                    "Update watch history setting failed: {e:#}"
                                                )));
                                            }
                                        }
                                        wake();
                                    });
                                } else {
                                    let _ = resp_tx.send(Response::HistoryPauseUpdated(pause));
                                    wake();
                                }
                            }
                            Request::LoadPlaylist {
                                browse_id,
                                continuation,
                            } => {
                                let append = continuation.is_some();
                                let cfg_clone = cfg.clone();
                                let sess_clone = session.clone();
                                tokio::spawn(async move {
                                    match innertube::playlist_feed(
                                        &http,
                                        &browse_id,
                                        continuation.as_deref(),
                                        &cfg_clone,
                                        sess_clone.as_ref(),
                                    )
                                    .await
                                    {
                                        Ok((
                                            meta,
                                            FeedPage {
                                                items,
                                                continuation,
                                                ..
                                            },
                                        )) => {
                                            let _ = resp_tx.send(Response::PlaylistLoaded {
                                                browse_id,
                                                title: meta.title,
                                                description: meta.description,
                                                privacy: meta.privacy,
                                                is_editable: meta.is_editable,
                                                owner_name: meta.owner_name,
                                                owner_channel_id: meta.owner_channel_id,
                                                updated_text: meta.updated_text,
                                                view_count_text: meta.view_count_text,
                                                cover_thumbnail_url: meta.cover_thumbnail_url,
                                                items,
                                                continuation,
                                                append,
                                            });
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::Error(format!(
                                                "Playlist failed: {e:#}"
                                            )));
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::LoadFullPlaylistForQueue {
                                browse_id,
                                continuation,
                                shuffle,
                            } => {
                                let cfg_clone = cfg.clone();
                                let sess_clone = session.clone();
                                tokio::spawn(async move {
                                    let mut all = Vec::new();
                                    let mut cont = Some(continuation);
                                    for _ in 0..8 {
                                        let Some(tok) = cont.take() else { break };
                                        match innertube::playlist_feed(
                                            &http,
                                            &browse_id,
                                            Some(&tok),
                                            &cfg_clone,
                                            sess_clone.as_ref(),
                                        )
                                        .await
                                        {
                                            Ok((_, page)) => {
                                                all.extend(page.items);
                                                cont = page.continuation;
                                            }
                                            Err(_) => break,
                                        }
                                    }
                                    if !all.is_empty() {
                                        let _ = resp_tx.send(Response::FullPlaylistQueueLoaded {
                                            items: all,
                                            shuffle,
                                        });
                                        wake();
                                    }
                                });
                            }
                            Request::PlaylistRemoveItem {
                                playlist_id,
                                video_id,
                                set_video_id,
                            } => {
                                let Some(s) = session.clone() else {
                                    let _ = resp_tx.send(Response::Error(
                                        "Sign in to edit playlists".into(),
                                    ));
                                    wake();
                                    continue;
                                };
                                let cfg_clone = cfg.clone();
                                tokio::spawn(async move {
                                    match innertube::remove_playlist_item(
                                        &http,
                                        &playlist_id,
                                        &video_id,
                                        set_video_id.as_deref(),
                                        &cfg_clone,
                                        &s,
                                    )
                                    .await
                                    {
                                        Ok(()) => {
                                            let _ = resp_tx.send(Response::PlaylistItemRemoved);
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::Error(format!(
                                                "Remove from playlist failed: {e:#}"
                                            )));
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::PlaylistMoveItem {
                                playlist_id,
                                set_video_id,
                                successor_set_video_id,
                            } => {
                                let Some(s) = session.clone() else {
                                    let _ = resp_tx.send(Response::Error(
                                        "Sign in to reorder playlists".into(),
                                    ));
                                    wake();
                                    continue;
                                };
                                let cfg_clone = cfg.clone();
                                tokio::spawn(async move {
                                    match innertube::reorder_playlist_item(
                                        &http,
                                        &playlist_id,
                                        &set_video_id,
                                        successor_set_video_id.as_deref(),
                                        &cfg_clone,
                                        &s,
                                    )
                                    .await
                                    {
                                        Ok(()) => {
                                            let _ = resp_tx.send(Response::PlaylistReordered);
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::Error(format!(
                                                "Reorder playlist failed: {e:#}"
                                            )));
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::LoadExplore { category } => {
                                let cfg_clone = cfg.clone();
                                let sess_clone = session.clone();
                                tokio::spawn(async move {
                                    match innertube::explore_feed(
                                        &http,
                                        category,
                                        &cfg_clone,
                                        sess_clone.as_ref(),
                                    )
                                    .await
                                    {
                                        Ok(FeedPage { items, .. }) => {
                                            let _ = resp_tx.send(Response::ExploreLoaded {
                                                category,
                                                items,
                                            });
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::Error(format!(
                                                "Explore feed failed: {e:#}"
                                            )));
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::LoadShorts {
                                mode,
                                auth_epoch: req_epoch,
                            } => {
                                if req_epoch != auth_epoch_bg.load(Ordering::SeqCst) {
                                    continue;
                                }
                                let cfg_clone = cfg.clone();
                                let sess_clone = session.clone();
                                let epoch_ref = auth_epoch_bg.clone();
                                tokio::spawn(async move {
                                    match innertube::shorts_feed(
                                        &http,
                                        &cfg_clone,
                                        sess_clone.as_ref(),
                                        mode,
                                    )
                                    .await
                                    {
                                        Ok((items, continuation)) => {
                                            if epoch_ref.load(Ordering::SeqCst) != req_epoch {
                                                return;
                                            }
                                            let _ = resp_tx.send(Response::ShortsLoaded {
                                                items,
                                                continuation,
                                                mode,
                                            });
                                        }
                                        Err(e) => {
                                            if epoch_ref.load(Ordering::SeqCst) != req_epoch {
                                                return;
                                            }
                                            let _ = resp_tx.send(Response::Error(format!(
                                                "Shorts load failed: {e:#}"
                                            )));
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::LoadShortsQueue {
                                seed_video_id,
                                continuation,
                                mode,
                                auth_epoch: req_epoch,
                            } => {
                                if req_epoch != auth_epoch_bg.load(Ordering::SeqCst) {
                                    continue;
                                }
                                let cfg_clone = cfg.clone();
                                let sess_clone = session.clone();
                                let epoch_ref = auth_epoch_bg.clone();
                                tokio::spawn(async move {
                                    let res = innertube::fetch_shorts_sequence(
                                        &http,
                                        Some(seed_video_id.as_str()),
                                        continuation.as_deref(),
                                        &cfg_clone,
                                        sess_clone.as_ref(),
                                    )
                                    .await;
                                    // If a continuation token expired or returned empty, re-seed from the currently watched Short
                                    // so the recommendation stream keeps evolving seamlessly.
                                    let (items, next_cont) = match res {
                                        Ok((items, next_cont)) if !items.is_empty() => {
                                            (items, next_cont)
                                        }
                                        _ if continuation.is_some() => {
                                            innertube::fetch_shorts_sequence(
                                                &http,
                                                Some(seed_video_id.as_str()),
                                                None,
                                                &cfg_clone,
                                                sess_clone.as_ref(),
                                            )
                                            .await
                                            .unwrap_or_default()
                                        }
                                        _ => (Vec::new(), None),
                                    };
                                    if epoch_ref.load(Ordering::SeqCst) != req_epoch {
                                        return;
                                    }
                                    let _ = resp_tx.send(Response::ShortsQueueLoaded {
                                        seed_video_id,
                                        items,
                                        continuation: next_cont,
                                        mode,
                                    });
                                    wake();
                                });
                            }
                            Request::LoadChannel {
                                request_id,
                                channel_id,
                                params,
                                continuation,
                                append,
                            } => {
                                match innertube::channel_videos(
                                    &http,
                                    &channel_id,
                                    params.as_deref(),
                                    continuation.as_deref(),
                                    &cfg,
                                    session.as_ref(),
                                )
                                .await
                                {
                                    Ok((
                                        info,
                                        FeedPage {
                                            items,
                                            posts,
                                            home_sections,
                                            chips,
                                            continuation,
                                            visitor_data,
                                            ..
                                        },
                                    )) => {
                                        if visitor_data.is_some() {
                                            cfg.visitor_data = visitor_data;
                                        }
                                        let _ = resp_tx.send(Response::ChannelLoaded {
                                            request_id,
                                            channel_id,
                                            info,
                                            items,
                                            posts,
                                            home_sections,
                                            chips,
                                            continuation,
                                            append,
                                        });
                                    }
                                    Err(e) => {
                                        let _ = resp_tx.send(Response::ChannelFailed {
                                            request_id,
                                            message: format!("Channel load failed: {e:#}"),
                                        });
                                    }
                                }
                                wake();
                            }
                            Request::SearchChannel {
                                request_id,
                                channel_id,
                                query,
                                continuation,
                            } => {
                                let append = continuation.is_some();
                                let cfg_clone = cfg.clone();
                                let sess_clone = session.clone();
                                tokio::spawn(async move {
                                    match innertube::search_channel(
                                        &http,
                                        &channel_id,
                                        &query,
                                        continuation.as_deref(),
                                        &cfg_clone,
                                        sess_clone.as_ref(),
                                    )
                                    .await
                                    {
                                        Ok(FeedPage {
                                            items,
                                            continuation,
                                            ..
                                        }) => {
                                            let _ = resp_tx.send(Response::ChannelSearchLoaded {
                                                request_id,
                                                channel_id,
                                                query,
                                                items,
                                                continuation,
                                                append,
                                            });
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::ChannelFailed {
                                                request_id,
                                                message: format!("Channel search failed: {e:#}"),
                                            });
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::LoadComments {
                                video_id,
                                continuation,
                                append,
                            } => {
                                let cfg_clone = cfg.clone();
                                let sess_clone = session.clone();
                                tokio::spawn(async move {
                                    match innertube::fetch_comments(
                                        &http,
                                        &continuation,
                                        &cfg_clone,
                                        sess_clone.as_ref(),
                                    )
                                    .await
                                    {
                                        Ok(page) => {
                                            let _ = resp_tx.send(Response::CommentsLoaded {
                                                video_id,
                                                comments: page.comments,
                                                next_token: page.next_token,
                                                sort_options: page.sort_options,
                                                create_params: page.create_params,
                                                custom_emojis: page.custom_emojis,
                                                append,
                                            });
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::Error(format!(
                                                "Comments failed: {e:#}"
                                            )));
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::LoadCommentReplies {
                                video_id,
                                comment_id,
                                continuation,
                            } => {
                                let cfg_clone = cfg.clone();
                                let sess_clone = session.clone();
                                tokio::spawn(async move {
                                    match innertube::fetch_comment_replies(
                                        &http,
                                        &continuation,
                                        &cfg_clone,
                                        sess_clone.as_ref(),
                                    )
                                    .await
                                    {
                                        Ok((replies, next_token)) => {
                                            let _ = resp_tx.send(Response::CommentRepliesLoaded {
                                                video_id,
                                                comment_id,
                                                replies,
                                                next_token,
                                            });
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::Error(format!(
                                                "Replies failed: {e:#}"
                                            )));
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::PostComment {
                                video_id,
                                text,
                                params,
                                reload_continuation,
                            } => {
                                let Some(s) = session.clone() else {
                                    let _ = resp_tx.send(Response::Error(
                                        "Sign in to post comments".into(),
                                    ));
                                    wake();
                                    continue;
                                };
                                let cfg_clone = cfg.clone();
                                tokio::spawn(async move {
                                    match innertube::create_comment(
                                        &http,
                                        &text,
                                        &params,
                                        &cfg_clone,
                                        &s,
                                    )
                                    .await
                                    {
                                        Ok(()) => {
                                            let _ = resp_tx.send(Response::CommentPosted {
                                                video_id: video_id.clone(),
                                            });
                                            if let Some(tok) = reload_continuation {
                                                if let Ok(page) = innertube::fetch_comments(
                                                    &http,
                                                    &tok,
                                                    &cfg_clone,
                                                    Some(&s),
                                                )
                                                .await
                                                {
                                                    let _ = resp_tx.send(Response::CommentsLoaded {
                                                        video_id,
                                                        comments: page.comments,
                                                        next_token: page.next_token,
                                                        sort_options: page.sort_options,
                                                        create_params: page.create_params,
                                                        custom_emojis: page.custom_emojis,
                                                        append: false,
                                                    });
                                                }
                                            }
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::Error(format!(
                                                "Comment failed: {e:#}"
                                            )));
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::PostCommentReply {
                                mention_text,
                                video_id,
                                comment_id,
                                text,
                                params,
                                replies_continuation,
                            } => {
                                let Some(s) = session.clone() else {
                                    let _ = resp_tx.send(Response::Error(
                                        "Sign in to reply to comments".into(),
                                    ));
                                    wake();
                                    continue;
                                };
                                let cfg_clone = cfg.clone();
                                tokio::spawn(async move {
                                    match innertube::create_comment_reply(
                                        &http,
                                        mention_text.as_deref().unwrap_or(&text),
                                        &params,
                                        &cfg_clone,
                                        &s,
                                    )
                                    .await
                                    {
                                        Ok(()) => {
                                            let _ = resp_tx.send(Response::CommentReplyPosted {
                                                has_reply_mention: mention_text.is_some(),
                                                video_id: video_id.clone(),
                                                comment_id: comment_id.clone(),
                                                text,
                                            });
                                            if let Some(tok) = replies_continuation {
                                                if let Ok((replies, next_token)) =
                                                    innertube::fetch_comment_replies(
                                                        &http,
                                                        &tok,
                                                        &cfg_clone,
                                                        Some(&s),
                                                    )
                                                    .await
                                                {
                                                    let _ = resp_tx.send(
                                                        Response::CommentRepliesLoaded {
                                                            video_id,
                                                            comment_id,
                                                            replies,
                                                            next_token,
                                                        },
                                                    );
                                                }
                                            }
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::Error(format!(
                                                "Reply failed: {e:#}"
                                            )));
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::LoadLiveChat {
                                video_id,
                                continuation,
                                replay_offset_ms,
                                generation,
                            } => {
                                let cfg_clone = cfg.clone();
                                let sess_clone = session.clone();
                                tokio::spawn(async move {
                                    if let Ok(page) = innertube::fetch_live_chat(
                                        &http,
                                        &continuation,
                                        replay_offset_ms,
                                        &cfg_clone,
                                        sess_clone.as_ref(),
                                    )
                                    .await
                                    {
                                        let _ = resp_tx.send(Response::LiveChatLoaded {
                                            video_id,
                                            messages: page.messages,
                                            next_token: page.next_token,
                                            send_params: page.send_params,
                                            restricted_message: page.restricted_message,
                                            emotes: page.emotes,
                                            view_options: page.view_options,
                                            viewer_is_member: page.viewer_is_member,
                                            viewer_badge_url: page.viewer_badge_url,
                                            poll_interval_ms: page.poll_interval_ms,
                                            is_replay: page.is_replay,
                                            poll_action: page.poll_action,
                                            generation,
                                        });
                                        wake();
                                    }
                                });
                            }
                            Request::RefreshLiveChat { video_id, generation } => {
                                let cfg_clone = cfg.clone();
                                let sess_clone = session.clone();
                                tokio::spawn(async move {
                                    if let Ok(page) = innertube::refresh_live_chat(
                                        &http,
                                        &video_id,
                                        &cfg_clone,
                                        sess_clone.as_ref(),
                                    )
                                    .await
                                    {
                                        let _ = resp_tx.send(Response::LiveChatLoaded {
                                            video_id,
                                            messages: page.messages,
                                            next_token: page.next_token,
                                            send_params: page.send_params,
                                            restricted_message: page.restricted_message,
                                            emotes: page.emotes,
                                            view_options: page.view_options,
                                            viewer_is_member: page.viewer_is_member,
                                            viewer_badge_url: page.viewer_badge_url,
                                            poll_interval_ms: page.poll_interval_ms,
                                            is_replay: page.is_replay,
                                            poll_action: page.poll_action,
                                            generation,
                                        });
                                        wake();
                                    }
                                });
                            }
                            Request::VoteLiveChatPoll {
                                video_id,
                                endpoint,
                                payload,
                            } => {
                                let Some(s) = session.clone() else {
                                    let _ = resp_tx.send(Response::Error(
                                        "Sign in to vote in live polls".into(),
                                    ));
                                    wake();
                                    continue;
                                };
                                let cfg_clone = cfg.clone();
                                tokio::spawn(async move {
                                    match innertube::vote_live_chat_poll(
                                        &http,
                                        &endpoint,
                                        payload,
                                        &cfg_clone,
                                        &s,
                                    )
                                    .await
                                    {
                                        Ok(Some(action)) => {
                                            let _ = resp_tx.send(Response::LiveChatPollUpdated {
                                                video_id,
                                                action,
                                            });
                                        }
                                        Ok(None) => {}
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::Error(format!(
                                                "Live poll vote failed: {e:#}"
                                            )));
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::SendLiveChat {
                                video_id,
                                params,
                                message,
                                emotes,
                            } => {
                                let Some(s) = session.clone() else {
                                    let _ = resp_tx.send(Response::Error(
                                        "Sign in to send live chat messages".into(),
                                    ));
                                    wake();
                                    continue;
                                };
                                let cfg_clone = cfg.clone();
                                tokio::spawn(async move {
                                    match innertube::send_live_chat_message(
                                        &http,
                                        &params,
                                        &message,
                                        &emotes,
                                        &cfg_clone,
                                        &s,
                                    )
                                    .await
                                    {
                                        Ok(messages) => {
                                            let _ = resp_tx.send(Response::LiveChatSent {
                                                video_id,
                                                messages,
                                            });
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::Error(format!(
                                                "Live chat send failed: {e:#}"
                                            )));
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::PerformCommentAction {
                                video_id,
                                comment_id,
                                action_params,
                                liked,
                            } => {
                                let Some(s) = session.clone() else {
                                    let _ = resp_tx.send(Response::Error(
                                        "Sign in to like comments".into(),
                                    ));
                                    wake();
                                    continue;
                                };
                                let cfg_clone = cfg.clone();
                                tokio::spawn(async move {
                                    match innertube::perform_comment_action(
                                        &http,
                                        &action_params,
                                        &cfg_clone,
                                        &s,
                                    )
                                    .await
                                    {
                                        Ok(()) => {
                                            let _ = resp_tx.send(Response::CommentActionUpdated {
                                                video_id,
                                                comment_id,
                                                liked,
                                            });
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::Error(format!(
                                                "Comment action failed: {e:#}"
                                            )));
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::RemoveFromHistory { feedback_token } => {
                                let Some(s) = session.clone() else {
                                    continue;
                                };
                                let cfg_clone = cfg.clone();
                                tokio::spawn(async move {
                                    match innertube::remove_from_history(
                                        &http,
                                        &feedback_token,
                                        &cfg_clone,
                                        &s,
                                    )
                                    .await
                                    {
                                        Ok(()) => {
                                            let _ = resp_tx.send(Response::HistoryRemoved);
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::Error(format!(
                                                "Remove from history failed: {e:#}"
                                            )));
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::SendFeedFeedback { feedback_token } => {
                                let Some(s) = session.clone() else {
                                    continue;
                                };
                                let cfg_clone = cfg.clone();
                                tokio::spawn(async move {
                                    match innertube::send_feedback(
                                        &http,
                                        &feedback_token,
                                        &cfg_clone,
                                        &s,
                                    )
                                    .await
                                    {
                                        Ok(()) => {
                                            let _ = resp_tx.send(Response::FeedFeedbackSent);
                                        }
                                        Err(e) => {
                                            log::warn!("Feed feedback failed: {e:#}");
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::SetLike { video_id, like } => {
                                let Some(s) = session.clone() else {
                                    let _ = resp_tx.send(Response::Error(
                                        "Sign in to like videos".into(),
                                    ));
                                    wake();
                                    continue;
                                };
                                let cfg_clone = cfg.clone();
                                tokio::spawn(async move {
                                    match innertube::set_like(&http, &video_id, like, &cfg_clone, &s)
                                        .await
                                    {
                                        Ok(()) => {
                                            let _ = resp_tx.send(Response::LikeUpdated {
                                                video_id,
                                                liked: like,
                                            });
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::Error(format!(
                                                "Like failed: {e:#}"
                                            )));
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::SetDislike { video_id, dislike } => {
                                let Some(s) = session.clone() else {
                                    let _ = resp_tx.send(Response::Error(
                                        "Sign in to dislike videos".into(),
                                    ));
                                    wake();
                                    continue;
                                };
                                let cfg_clone = cfg.clone();
                                tokio::spawn(async move {
                                    match innertube::set_dislike(
                                        &http, &video_id, dislike, &cfg_clone, &s,
                                    )
                                    .await
                                    {
                                        Ok(()) => {
                                            let _ = resp_tx.send(Response::DislikeUpdated {
                                                video_id,
                                                disliked: dislike,
                                            });
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::Error(format!(
                                                "Dislike failed: {e:#}"
                                            )));
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::SetWatchLater { video_id, add } => {
                                let Some(s) = session.clone() else {
                                    let _ = resp_tx.send(Response::Error(
                                        "Sign in to edit Watch Later".into(),
                                    ));
                                    wake();
                                    continue;
                                };
                                let cfg_clone = cfg.clone();
                                tokio::spawn(async move {
                                    match innertube::set_watch_later(
                                        &http,
                                        &video_id,
                                        add,
                                        &cfg_clone,
                                        &s,
                                    )
                                    .await
                                    {
                                        Ok(()) => {
                                            let _ = resp_tx.send(Response::WatchLaterUpdated);
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::Error(format!(
                                                "Watch Later failed: {e:#}"
                                            )));
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::SetUpcomingReminder {
                                video_id,
                                params,
                                add,
                            } => {
                                let Some(s) = session.clone() else {
                                    let _ = resp_tx.send(Response::UpcomingReminderSet {
                                        video_id,
                                        reminder_set: !add,
                                        ok: false,
                                        error: Some(
                                            "Sign in with Google to set reminders".to_owned(),
                                        ),
                                    });
                                    wake();
                                    continue;
                                };
                                let cfg_clone = cfg.clone();
                                tokio::spawn(async move {
                                    match innertube::set_upcoming_reminder(
                                        &http,
                                        &video_id,
                                        params.as_deref(),
                                        add,
                                        &cfg_clone,
                                        &s,
                                    )
                                    .await
                                    {
                                        Ok(()) => {
                                            let _ = resp_tx.send(Response::UpcomingReminderSet {
                                                video_id,
                                                reminder_set: add,
                                                ok: true,
                                                error: None,
                                            });
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::UpcomingReminderSet {
                                                video_id,
                                                reminder_set: !add,
                                                ok: false,
                                                error: Some(format!("Reminder failed: {e:#}")),
                                            });
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::EditPlaylist {
                                playlist_id,
                                playlist_title,
                                video_id,
                                add,
                            } => {
                                let Some(s) = session.clone() else {
                                    let _ = resp_tx.send(Response::Error(
                                        "Sign in to save to playlists".into(),
                                    ));
                                    wake();
                                    continue;
                                };
                                let cfg_clone = cfg.clone();
                                tokio::spawn(async move {
                                    match innertube::edit_playlist(
                                        &http,
                                        &playlist_id,
                                        &video_id,
                                        add,
                                        &cfg_clone,
                                        &s,
                                    )
                                    .await
                                    {
                                        Ok(()) => {
                                            let _ = resp_tx.send(Response::PlaylistEdited {
                                                playlist_title,
                                                added: add,
                                            });
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::Error(format!(
                                                "Playlist update failed: {e:#}"
                                            )));
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::LoadPlaylistOptions { video_id } => {
                                let Some(s) = session.clone() else {
                                    let _ = resp_tx.send(Response::PlaylistOptionsLoaded {
                                        video_id,
                                        options: Vec::new(),
                                    });
                                    wake();
                                    continue;
                                };
                                let cfg_clone = cfg.clone();
                                tokio::spawn(async move {
                                    match innertube::get_add_to_playlist(
                                        &http,
                                        &video_id,
                                        &cfg_clone,
                                        &s,
                                    )
                                    .await
                                    {
                                        Ok(mut options) => {
                                            let mut missing = Vec::new();
                                            {
                                                let tc = thumb_cache.lock().unwrap();
                                                for opt in &mut options {
                                                    if opt.thumbnail_url.is_none() {
                                                        if let Some(cached) =
                                                            tc.playlist_thumbs.get(&opt.id)
                                                        {
                                                            opt.thumbnail_url = Some(cached.clone());
                                                        } else if opt.id != "WL" {
                                                            missing.push(opt.id.clone());
                                                        }
                                                    }
                                                }
                                            }
                                            let _ = resp_tx.send(Response::PlaylistOptionsLoaded {
                                                video_id,
                                                options,
                                            });
                                            wake();
                                            if !missing.is_empty() {
                                                let resolved =
                                                    innertube::fetch_missing_playlist_thumbs(
                                                        &http,
                                                        missing,
                                                        &cfg_clone,
                                                        &s,
                                                    )
                                                    .await;
                                                if !resolved.is_empty() {
                                                    {
                                                        let mut tc = thumb_cache.lock().unwrap();
                                                        for (pid, url) in &resolved {
                                                            tc.playlist_thumbs
                                                                .insert(pid.clone(), url.clone());
                                                        }
                                                        tc.save(&data_dir);
                                                    }
                                                    let _ = resp_tx.send(
                                                        Response::PlaylistThumbsResolved(resolved),
                                                    );
                                                }
                                            }
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::Error(format!(
                                                "Load playlists failed: {e:#}"
                                            )));
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::CreatePlaylist {
                                title,
                                description,
                                privacy,
                                video_ids,
                            } => {
                                let Some(s) = session.clone() else {
                                    let _ = resp_tx.send(Response::Error(
                                        "Sign in to create playlists".into(),
                                    ));
                                    wake();
                                    continue;
                                };
                                let cfg_clone = cfg.clone();
                                let guide_snap = latest_guide_channels.clone();
                                tokio::spawn(async move {
                                    let video_count = video_ids.len();
                                    match innertube::create_playlist_with_id(
                                        &http,
                                        &title,
                                        description.as_deref(),
                                        privacy,
                                        &video_ids,
                                        &cfg_clone,
                                        &s,
                                    )
                                    .await
                                    {
                                        Ok(playlist_id) => {
                                            let _ = resp_tx.send(Response::PlaylistCreated {
                                                playlist_id,
                                                title,
                                                privacy,
                                                video_count,
                                            });
                                            load_guide_and_backfill_thumbs(
                                                http,
                                                cfg_clone,
                                                s,
                                                thumb_cache,
                                                guide_snap,
                                                data_dir,
                                                resp_tx.clone(),
                                                wake.clone(),
                                            )
                                            .await;
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::Error(format!(
                                                "Create playlist failed: {e:#}"
                                            )));
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::UpdatePlaylistMeta {
                                playlist_id,
                                title,
                                description,
                                privacy,
                            } => {
                                let Some(s) = session.clone() else {
                                    continue;
                                };
                                let cfg_clone = cfg.clone();
                                let guide_snap = latest_guide_channels.clone();
                                tokio::spawn(async move {
                                    match innertube::update_playlist_metadata(
                                        &http,
                                        &playlist_id,
                                        title.as_deref(),
                                        description.as_deref(),
                                        privacy,
                                        &cfg_clone,
                                        &s,
                                    )
                                    .await
                                    {
                                        Ok(()) => {
                                            let _ = resp_tx.send(Response::PlaylistMetaUpdated {
                                                playlist_id,
                                                title,
                                                description,
                                                privacy,
                                            });
                                            load_guide_and_backfill_thumbs(
                                                http,
                                                cfg_clone,
                                                s,
                                                thumb_cache,
                                                guide_snap,
                                                data_dir,
                                                resp_tx.clone(),
                                                wake.clone(),
                                            )
                                            .await;
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::Error(format!(
                                                "Update playlist failed: {e:#}"
                                            )));
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::DeletePlaylist { playlist_id, title } => {
                                let Some(s) = session.clone() else {
                                    let _ = resp_tx.send(Response::Error(
                                        "Sign in to delete playlists".into(),
                                    ));
                                    wake();
                                    continue;
                                };
                                let cfg_clone = cfg.clone();
                                let guide_snap = latest_guide_channels.clone();
                                tokio::spawn(async move {
                                    match innertube::delete_playlist(
                                        &http,
                                        &playlist_id,
                                        &cfg_clone,
                                        &s,
                                    )
                                    .await
                                    {
                                        Ok(()) => {
                                            let _ = resp_tx.send(Response::PlaylistDeleted {
                                                playlist_id,
                                                title,
                                            });
                                            load_guide_and_backfill_thumbs(
                                                http,
                                                cfg_clone,
                                                s,
                                                thumb_cache,
                                                guide_snap,
                                                data_dir,
                                                resp_tx.clone(),
                                                wake.clone(),
                                            )
                                            .await;
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::Error(format!(
                                                "Delete playlist failed: {e:#}"
                                            )));
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::AddPlaylistToQueue { browse_id, title } => {
                                let cfg_clone = cfg.clone();
                                let sess_clone = session.clone();
                                tokio::spawn(async move {
                                    let mut all = Vec::new();
                                    let mut cont: Option<String> = None;
                                    for page_idx in 0..4 {
                                        if page_idx > 0 && cont.is_none() {
                                            break;
                                        }
                                        match innertube::playlist_feed(
                                            &http,
                                            &browse_id,
                                            cont.as_deref(),
                                            &cfg_clone,
                                            sess_clone.as_ref(),
                                        )
                                        .await
                                        {
                                            Ok((_, page)) => {
                                                all.extend(page.items);
                                                cont = page.continuation;
                                            }
                                            Err(e) => {
                                                if page_idx == 0 {
                                                    let _ = resp_tx.send(Response::Error(format!(
                                                        "Queue playlist failed: {e:#}"
                                                    )));
                                                }
                                                break;
                                            }
                                        }
                                    }
                                    if !all.is_empty() {
                                        let _ = resp_tx.send(Response::PlaylistQueued {
                                            title,
                                            items: all,
                                        });
                                    }
                                    wake();
                                });
                            }
                            Request::PlayPlaylist {
                                browse_id,
                                title,
                                resume_video_id,
                                shuffle,
                            } => {
                                let cfg_clone = cfg.clone();
                                let sess_clone = session.clone();
                                tokio::spawn(async move {
                                    match innertube::playlist_feed(
                                        &http,
                                        &browse_id,
                                        None,
                                        &cfg_clone,
                                        sess_clone.as_ref(),
                                    )
                                    .await
                                    {
                                        Ok((meta, page)) => {
                                            let mut items = page.items;
                                            let mut cont = page.continuation;
                                            if let Some(target_vid) =
                                                resume_video_id.as_deref().filter(|_| !shuffle)
                                            {
                                                for _ in 0..3 {
                                                    if items.iter().any(|it| it.id == target_vid) {
                                                        break;
                                                    }
                                                    let Some(tok) = cont.take() else { break };
                                                    match innertube::playlist_feed(
                                                        &http,
                                                        &browse_id,
                                                        Some(&tok),
                                                        &cfg_clone,
                                                        sess_clone.as_ref(),
                                                    )
                                                    .await
                                                    {
                                                        Ok((_, next_page)) => {
                                                            for it in next_page.items {
                                                                if !items
                                                                    .iter()
                                                                    .any(|x| x.id == it.id)
                                                                {
                                                                    items.push(it);
                                                                }
                                                            }
                                                            cont = next_page.continuation;
                                                        }
                                                        Err(_) => break,
                                                    }
                                                }
                                            }
                                            let resolved_title = if !meta.title.is_empty() {
                                                meta.title
                                            } else {
                                                title
                                            };
                                            let _ = resp_tx.send(Response::PlaylistPlayReady {
                                                browse_id,
                                                title: resolved_title,
                                                owner_name: meta.owner_name,
                                                owner_channel_id: meta.owner_channel_id,
                                                cover_thumbnail_url: meta.cover_thumbnail_url,
                                                video_count_text: meta.view_count_text,
                                                items,
                                                continuation: cont,
                                                resume_video_id,
                                                shuffle,
                                            });
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::Error(format!(
                                                "Play playlist failed: {e:#}"
                                            )));
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::SetSubscribe {
                                channel_id,
                                subscribe,
                            } => {
                                let Some(s) = session.clone() else {
                                    let _ = resp_tx.send(Response::Error(
                                        "Sign in to subscribe to channels".into(),
                                    ));
                                    wake();
                                    continue;
                                };
                                let cfg_clone = cfg.clone();
                                tokio::spawn(async move {
                                    match innertube::set_subscribe(
                                        &http,
                                        &channel_id,
                                        subscribe,
                                        &cfg_clone,
                                        &s,
                                    )
                                    .await
                                    {
                                        Ok(()) => {
                                            let _ = resp_tx.send(Response::SubscribeUpdated {
                                                channel_id,
                                                subscribed: subscribe,
                                            });
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::Error(format!(
                                                "Subscribe failed: {e:#}"
                                            )));
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::BatchSubscribe { channel_ids } => {
                                let Some(s) = session.clone() else {
                                    let _ = resp_tx.send(Response::Error(
                                        "Sign in to subscribe to imported channels".into(),
                                    ));
                                    wake();
                                    continue;
                                };
                                let cfg_clone = cfg.clone();
                                tokio::spawn(async move {
                                    let total = channel_ids.len();
                                    let mut subscribed = 0usize;
                                    let mut failed = 0usize;
                                    for (idx, cid) in channel_ids.into_iter().enumerate() {
                                        match innertube::set_subscribe(
                                            &http,
                                            &cid,
                                            true,
                                            &cfg_clone,
                                            &s,
                                        )
                                        .await
                                        {
                                            Ok(()) => {
                                                subscribed += 1;
                                                let _ = resp_tx.send(Response::SubscribeUpdated {
                                                    channel_id: cid,
                                                    subscribed: true,
                                                });
                                            }
                                            Err(_) => {
                                                failed += 1;
                                            }
                                        }
                                        let done = idx + 1;
                                        let finished = done == total;
                                        if finished || done % 5 == 0 {
                                            let _ = resp_tx.send(Response::BatchSubscribeProgress {
                                                done,
                                                total,
                                                subscribed,
                                                failed,
                                                finished,
                                            });
                                            wake();
                                        }
                                        if !finished {
                                            tokio::time::sleep(std::time::Duration::from_millis(160)).await;
                                        }
                                    }
                                    if total == 0 {
                                        let _ = resp_tx.send(Response::BatchSubscribeProgress {
                                            done: 0,
                                            total: 0,
                                            subscribed: 0,
                                            failed: 0,
                                            finished: true,
                                        });
                                        wake();
                                    }
                                });
                            }
                            Request::LoadNotifications => {
                                let Some(s) = session.clone() else {
                                    let _ = resp_tx.send(Response::Error(
                                        "Sign in to view notifications".into(),
                                    ));
                                    wake();
                                    continue;
                                };
                                let cfg_clone = cfg.clone();
                                let guide_snap = latest_guide_channels.clone();
                                let home_snap = latest_home_items.clone();
                                let tc_snap = thumb_cache.clone();
                                let dir_save = dir_clone.clone();
                                tokio::spawn(async move {
                                    // Always fetch native bell notifications and the subscriptions
                                    // feed in parallel: YouTube's bell inbox can return >= 8 items
                                    // exclusively from channel memberships (e.g. TnM) while omitting
                                    // regular uploads from channels with Personalized bell settings.
                                    let (menu_res, sub_res) = tokio::join!(
                                        innertube::fetch_notifications_menu(
                                            &http, &cfg_clone, &s,
                                        ),
                                        innertube::subscriptions_feed(
                                            &http, None, &cfg_clone, &s,
                                        ),
                                    );
                                    let (native_items, native_unseen, native_seen_params) =
                                        match menu_res {
                                            Ok((it, un, sp)) => (it, un, sp),
                                            Err(_) => (Vec::new(), 0, None),
                                        };
                                    match sub_res {
                                        Ok(page) => {
                                            let guide = guide_snap.lock().unwrap().clone();
                                            let home = home_snap.lock().unwrap().clone();
                                            let av_map = tc_snap
                                                .lock()
                                                .unwrap()
                                                .channel_avatars
                                                .clone();
                                            let seed = std::time::SystemTime::now()
                                                .duration_since(std::time::UNIX_EPOCH)
                                                .map_or(1, |d| d.as_nanos() as u64);
                                            let (mut sub_notifs, sub_unseen) =
                                                innertube::build_subscription_notifications(
                                                    &page.items,
                                                    &guide,
                                                    &home,
                                                    &av_map,
                                                    seed,
                                                );
                                            let missing_cids: Vec<String> = sub_notifs
                                                .iter()
                                                .filter(|n| n.channel_avatar_url.is_none())
                                                .filter_map(|n| n.channel_id.clone())
                                                .collect();
                                            if !missing_cids.is_empty() {
                                                let fetched = innertube::fetch_channel_avatars(
                                                    &http,
                                                    missing_cids,
                                                    &cfg_clone,
                                                    Some(&s),
                                                )
                                                .await;
                                                if !fetched.is_empty() {
                                                    for n in &mut sub_notifs {
                                                        if n.channel_avatar_url.is_none() {
                                                            if let Some(cid) = &n.channel_id {
                                                                if let Some(av) = fetched.get(cid) {
                                                                    n.channel_avatar_url =
                                                                        Some(av.clone());
                                                                }
                                                            }
                                                        }
                                                    }
                                                    let mut tc = tc_snap.lock().unwrap();
                                                    for (cid, av) in fetched {
                                                        tc.channel_avatars.insert(cid, av);
                                                    }
                                                    tc.save(&dir_save);
                                                }
                                            }
                                            let merged = innertube::merge_and_sort_notifications(
                                                native_items,
                                                sub_notifs,
                                            );
                                            let _ = resp_tx.send(Response::NotificationsLoaded {
                                                items: merged,
                                                unseen_count: if native_unseen > 0 {
                                                    native_unseen
                                                } else {
                                                    sub_unseen
                                                },
                                                seen_params: native_seen_params,
                                            });
                                        }
                                        Err(sub_err) => {
                                            if !native_items.is_empty() {
                                                let sorted =
                                                    innertube::merge_and_sort_notifications(
                                                        native_items,
                                                        Vec::new(),
                                                    );
                                                let _ = resp_tx.send(
                                                    Response::NotificationsLoaded {
                                                        items: sorted,
                                                        unseen_count: native_unseen,
                                                        seen_params: native_seen_params,
                                                    },
                                                );
                                            } else {
                                                let _ = resp_tx.send(Response::Error(format!(
                                                    "Notifications load failed: {sub_err:#}"
                                                )));
                                            }
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::MarkNotificationsSeen { params } => {
                                let Some(s) = session.clone() else {
                                    continue;
                                };
                                let cfg_clone = cfg.clone();
                                tokio::spawn(async move {
                                    let _ = innertube::mark_notifications_seen(
                                        &http,
                                        &params,
                                        &cfg_clone,
                                        &s,
                                    )
                                    .await;
                                    let _ = resp_tx.send(Response::NotificationsCountLoaded(0));
                                    wake();
                                });
                            }
                            Request::SetChannelNotifications {
                                channel_id,
                                level,
                                params,
                            } => {
                                let Some(s) = session.clone() else {
                                    let _ = resp_tx.send(Response::Error(
                                        "Sign in to change notification settings".into(),
                                    ));
                                    wake();
                                    continue;
                                };
                                let cfg_clone = cfg.clone();
                                tokio::spawn(async move {
                                    match innertube::modify_channel_notification_preference(
                                        &http,
                                        &params,
                                        &cfg_clone,
                                        &s,
                                    )
                                    .await
                                    {
                                        Ok(()) => {
                                            let _ = resp_tx.send(
                                                Response::ChannelNotificationLevelUpdated {
                                                    channel_id,
                                                    level,
                                                },
                                            );
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::Error(format!(
                                                "Notification update failed: {e:#}"
                                            )));
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::Search {
                                query,
                                params,
                                continuation,
                                incognito,
                            } => {
                                let append = continuation.is_some();
                                let search_session = if incognito { None } else { session.as_ref() };
                                match innertube::search(
                                    &http,
                                    &query,
                                    params.as_deref(),
                                    continuation.as_deref(),
                                    &cfg,
                                    search_session,
                                )
                                .await
                                {
                                    Ok(innertube::SearchResultPage {
                                        channels,
                                        items,
                                        continuation,
                                        visitor_data,
                                        ..
                                    }) => {
                                        if visitor_data.is_some() {
                                            cfg.visitor_data = visitor_data;
                                        }
                                        let _ = resp_tx.send(Response::SearchLoaded {
                                            query,
                                            params,
                                            channels,
                                            items,
                                            continuation,
                                            append,
                                        });
                                    }
                                    Err(e) => {
                                        let prefix = if append {
                                            "Search failed: pagination:"
                                        } else {
                                            "Search failed:"
                                        };
                                        let _ = resp_tx.send(Response::Error(format!(
                                            "{prefix} {e:#}"
                                        )));
                                    }
                                }
                                wake();
                            }
                            Request::SearchSuggest { query, incognito } => {
                                let cfg_clone = cfg.clone();
                                let sess = if incognito { None } else { session.clone() };
                                tokio::spawn(async move {
                                    if let Ok(suggestions) = innertube::search_suggestions(
                                        &http,
                                        &query,
                                        &cfg_clone,
                                        sess.as_ref(),
                                    )
                                    .await
                                    {
                                        let _ = resp_tx.send(Response::SearchSuggestions {
                                            query,
                                            suggestions,
                                        });
                                        wake();
                                    }
                                });
                            }
                            Request::DeleteSearchHistoryItem { delete_url } => {
                                if let Some(s) = session.clone() {
                                    let cfg_clone = cfg.clone();
                                    tokio::spawn(async move {
                                        let _ = innertube::delete_search_history_item(
                                            &http,
                                            &delete_url,
                                            &cfg_clone,
                                            &s,
                                        )
                                        .await;
                                    });
                                }
                            }
                            Request::DownloadVideo {
                                job_id,
                                video_id,
                                title,
                                options,
                                output_dir,
                            } => {
                                let cookie = session.as_ref().map(|s| s.cookie.clone());
                                let ctrl = Arc::new(AtomicU8::new(ytdlp::DL_CTRL_RUNNING));
                                if let Ok(mut g) = download_controls.lock() {
                                    g.insert(job_id, ctrl.clone());
                                }
                                let controls_map = download_controls.clone();
                                tokio::spawn(async move {
                                    let tx_prog = resp_tx.clone();
                                    let wake_prog = wake.clone();
                                    let outcome = ytdlp::download_video_controlled(
                                        &http,
                                        &data_dir,
                                        output_dir.as_deref(),
                                        cookie.as_deref(),
                                        &video_id,
                                        options,
                                        ctrl,
                                        move |progress| {
                                            let _ = tx_prog.send(Response::DownloadProgress {
                                                job_id,
                                                progress,
                                            });
                                            wake_prog();
                                        },
                                    )
                                    .await;
                                    if let Ok(mut g) = controls_map.lock() {
                                        g.remove(&job_id);
                                    }
                                    let _ = resp_tx.send(Response::VideoDownloaded {
                                        job_id,
                                        title,
                                        outcome,
                                    });
                                    wake();
                                });
                            }
                            Request::ControlDownload { job_id, action } => {
                                if let Ok(g) = download_controls.lock() {
                                    if let Some(ctrl) = g.get(&job_id) {
                                        let flag = match action {
                                            DownloadControlAction::Pause => ytdlp::DL_CTRL_PAUSED,
                                            DownloadControlAction::Cancel => {
                                                ytdlp::DL_CTRL_CANCELLED
                                            }
                                        };
                                        ctrl.store(flag, Ordering::Release);
                                    }
                                }
                            }
                            Request::ProbeDownloadFormats { video_id } => {
                                let cfg_clone = cfg.clone();
                                let sess_clone = session.clone();
                                let wc_clone = watch_cache.clone();
                                tokio::spawn(async move {
                                    let cached_probe = {
                                        let wc = wc_clone.lock().await;
                                        wc.get(&video_id).map(|(data, ..)| {
                                            ytdlp::build_download_probe_from_watch(&video_id, data)
                                        })
                                    };
                                    let result = if let Some(p) = cached_probe
                                        .filter(|p| !p.video_options.is_empty())
                                    {
                                        Ok(p)
                                    } else {
                                        let yt_http = crate::proxy::youtube_player_client(&http);
                                        match innertube::watch(
                                            &yt_http,
                                            &video_id,
                                            &cfg_clone,
                                            sess_clone.as_ref(),
                                        )
                                        .await
                                        {
                                            Ok((data, _)) if !data.video_formats.is_empty() => Ok(
                                                ytdlp::build_download_probe_from_watch(
                                                    &video_id, &data,
                                                ),
                                            ),
                                            _ => {
                                                let cookie =
                                                    sess_clone.as_ref().map(|s| s.cookie.as_str());
                                                ytdlp::resolve_video(
                                                    &http,
                                                    &data_dir,
                                                    cookie,
                                                    &video_id,
                                                    2160,
                                                    None,
                                                    None,
                                                    false,
                                                )
                                                .await
                                                .map(|s| {
                                                    ytdlp::build_download_probe_from_ytdlp(
                                                        &video_id, &s,
                                                    )
                                                })
                                                .map_err(|e| format!("{e:#}"))
                                            }
                                        }
                                    };
                                    let _ = resp_tx.send(Response::DownloadProbeReady {
                                        video_id,
                                        result,
                                    });
                                    wake();
                                });
                            }
                            Request::ResolveBatchDownload { raw_input } => {
                                let cfg_clone = cfg.clone();
                                let sess_clone = session.clone();
                                tokio::spawn(async move {
                                    let mut seen_ids = std::collections::HashSet::new();
                                    let mut items: Vec<VideoItem> = Vec::new();
                                    let mut playlist_title: Option<String> = None;
                                    let mut direct_ids: Vec<String> = Vec::new();
                                    let mut playlist_ids: Vec<String> = Vec::new();

                                    for tok in raw_input
                                        .split(|c: char| c.is_whitespace() || c == ',' || c == ';')
                                        .map(str::trim)
                                        .filter(|s| !s.is_empty())
                                    {
                                        if let Some(pid) = innertube::extract_playlist_browse_id(tok)
                                        {
                                            if !playlist_ids.contains(&pid) {
                                                playlist_ids.push(pid);
                                            }
                                        } else if let Some(vid) = innertube::extract_video_id(tok) {
                                            if seen_ids.insert(vid.clone()) {
                                                direct_ids.push(vid);
                                            }
                                        }
                                    }

                                    let mut last_err: Option<String> = None;
                                    for pid in playlist_ids {
                                        let mut cont: Option<String> = None;
                                        for page_idx in 0..5 {
                                            match innertube::playlist_feed(
                                                &http,
                                                &pid,
                                                cont.as_deref(),
                                                &cfg_clone,
                                                sess_clone.as_ref(),
                                            )
                                            .await
                                            {
                                                Ok((meta, page)) => {
                                                    if page_idx == 0
                                                        && playlist_title.is_none()
                                                        && !meta.title.is_empty()
                                                    {
                                                        playlist_title = Some(meta.title);
                                                    }
                                                    for it in page.items {
                                                        if it.playlist_browse_id.is_none()
                                                            && seen_ids.insert(it.id.clone())
                                                        {
                                                            items.push(it);
                                                        }
                                                    }
                                                    cont = page.continuation;
                                                    if cont.is_none() || items.len() >= 200 {
                                                        break;
                                                    }
                                                }
                                                Err(e) => {
                                                    last_err = Some(format!("{e:#}"));
                                                    break;
                                                }
                                            }
                                        }
                                    }

                                    if !direct_ids.is_empty() {
                                        let yt_http = crate::proxy::youtube_player_client(&http);
                                        let resolve_meta = direct_ids.len() <= 12;
                                        for vid in direct_ids {
                                            let mut item = VideoItem {
                                                id: vid.clone(),
                                                title: format!("Video {vid}"),
                                                thumbnail_url: format!(
                                                    "https://i.ytimg.com/vi/{vid}/mqdefault.jpg"
                                                ),
                                                ..Default::default()
                                            };
                                            if resolve_meta {
                                                if let Ok((data, _)) = innertube::watch(
                                                    &yt_http,
                                                    &vid,
                                                    &cfg_clone,
                                                    sess_clone.as_ref(),
                                                )
                                                .await
                                                {
                                                    if !data.title.is_empty() {
                                                        item.title = data.title;
                                                    }
                                                    item.channel = data.channel;
                                                    if data.duration_secs > 0.0 {
                                                        let secs = data.duration_secs as u64;
                                                        let h = secs / 3600;
                                                        let m = (secs % 3600) / 60;
                                                        let s = secs % 60;
                                                        item.duration_text = if h > 0 {
                                                            format!("{h}:{m:02}:{s:02}")
                                                        } else {
                                                            format!("{m}:{s:02}")
                                                        };
                                                    }
                                                }
                                            }
                                            items.push(item);
                                        }
                                    }

                                    let error = if items.is_empty() {
                                        Some(last_err.unwrap_or_else(|| {
                                            "No valid YouTube video or playlist URLs found"
                                                .to_owned()
                                        }))
                                    } else {
                                        None
                                    };
                                    let _ = resp_tx.send(Response::BatchDownloadResolved {
                                        title: playlist_title,
                                        items,
                                        error,
                                    });
                                    wake();
                                });
                            }
                            Request::Watch {
                                video_id,
                                quality,
                                sync_history,
                            } => {
                                let should_coalesce = watch_req_inflight
                                    .lock()
                                    .ok()
                                    .and_then(|g| g.get(&video_id).copied())
                                    .is_some_and(|(q, req_gen)| {
                                        q == quality
                                            && is_video_gen_current(
                                                &stream_recover_gen,
                                                &video_id,
                                                req_gen,
                                            )
                                    });
                                if should_coalesce {
                                    log::info!("Coalescing duplicate Watch request for {video_id}");
                                    continue;
                                }
                                let cfg_clone = cfg.clone();
                                let sess_clone = session.clone();
                                let proxy_clone = proxy.clone();
                                let history_track = if sync_history && sess_clone.is_some() {
                                    Some(cursor_bg.start_track(&video_id, true))
                                } else {
                                    None
                                };
                                let my_watch_gen = bump_video_gen(&stream_recover_gen, &video_id);
                                if let Ok(mut g) = watch_req_inflight.lock() {
                                    g.insert(video_id.clone(), (quality, my_watch_gen));
                                }
                                let watch_gens = stream_recover_gen.clone();
                                let inflight_map = watch_req_inflight.clone();
                                let cur_clone = cursor_bg.clone();
                                tokio::spawn(async move {
                                    struct WatchInflightGuard {
                                        map: Arc<
                                            std::sync::Mutex<
                                                HashMap<String, (PreferredQuality, u64)>,
                                            >,
                                        >,
                                        video_id: String,
                                        req_gen: u64,
                                    }
                                    impl Drop for WatchInflightGuard {
                                        fn drop(&mut self) {
                                            if let Ok(mut g) = self.map.lock() {
                                                if g.get(&self.video_id)
                                                    .is_some_and(|&(_, cur)| cur == self.req_gen)
                                                {
                                                    g.remove(&self.video_id);
                                                }
                                            }
                                        }
                                    }
                                    let _inflight_guard = WatchInflightGuard {
                                        map: inflight_map,
                                        video_id: video_id.clone(),
                                        req_gen: my_watch_gen,
                                    };
                                    let check_vid = video_id.clone();
                                    let check_gens = watch_gens.clone();
                                    let is_superseded = move || {
                                        !is_video_gen_current(&check_gens, &check_vid, my_watch_gen)
                                    };
                                    let sb_http = http.clone();
                                    let sb_id = video_id.clone();
                                    let sb_tx = resp_tx.clone();
                                    let sb_wake = wake.clone();
                                    tokio::spawn(async move {
                                        let (segments, ok) = match sponsorblock::fetch_segments(
                                            &sb_http, &sb_id,
                                        )
                                        .await
                                        {
                                            Ok(segs) => (segs, true),
                                            Err(_) => (Vec::new(), false),
                                        };
                                        let _ = sb_tx.send(Response::SponsorSegments {
                                            video_id: sb_id,
                                            segments,
                                            ok,
                                        });
                                        sb_wake();
                                    });

                                    let po_cli = potoken.clone();
                                    let jsc_cli = jsc.clone();
                                    let po_mode =
                                        PoTokenMode::from_u8(po_token_mode.load(Ordering::Relaxed));
                                    let take_cached_short = |cache: &mut HashMap<String, (Response, PreferredQuality, std::time::Instant)>| {
                                        match cache.remove(&video_id) {
                                            Some((resp, cq, at))
                                                if cq == quality
                                                    && at.elapsed()
                                                        < std::time::Duration::from_secs(5 * 60) =>
                                            {
                                                let urls_live = match (&resp, proxy_clone.as_ref()) {
                                                    (
                                                        Response::WatchReady {
                                                            selected_video_url,
                                                            selected_audio_url,
                                                            ..
                                                        },
                                                        Some(p),
                                                    ) => {
                                                        p.is_url_live(selected_video_url)
                                                            && selected_audio_url
                                                                .as_deref()
                                                                .is_none_or(|a| p.is_url_live(a))
                                                    }
                                                    _ => true,
                                                };
                                                if urls_live {
                                                    Some(resp)
                                                } else {
                                                    None
                                                }
                                            }
                                            Some((stale_resp, _, _)) => {
                                                if let (
                                                    Some(p),
                                                    Response::WatchReady {
                                                        selected_video_url,
                                                        selected_audio_url,
                                                        ..
                                                    },
                                                ) = (proxy_clone.as_ref(), stale_resp)
                                                {
                                                    p.cancel_url(&selected_video_url);
                                                    if let Some(a) = selected_audio_url {
                                                        p.cancel_url(&a);
                                                    }
                                                }
                                                None
                                            }
                                            None => None,
                                        }
                                    };
                                    let mut cached_short = {
                                        let mut cache = short_cache.lock().await;
                                        take_cached_short(&mut cache)
                                    };
                                    if cached_short.is_none() {
                                        let build_from_watch_cache = |cache: &HashMap<
                                            String,
                                            (
                                                WatchData,
                                                bool,
                                                String,
                                                PreferredQuality,
                                                std::time::Instant,
                                            ),
                                        >| {
                                            let (data, used_ytdlp, stream_source, cq, at) =
                                                cache.get(&video_id)?;
                                            if *used_ytdlp
                                                || stream_source.ends_with(watch::PARTIAL_REPLAY_SOURCE_SUFFIX)
                                                || *cq != quality
                                                || at.elapsed()
                                                    >= std::time::Duration::from_secs(30 * 60)
                                            {
                                                return None;
                                            }
                                            let data = data.clone();
                                            let cached_ua =
                                                stream_ua_for_source(stream_source, *used_ytdlp);
                                            let (v_url, a_url, idx, _, _) = select_and_wrap_watch(
                                                &data,
                                                quality,
                                                proxy_clone.as_ref(),
                                                cached_ua,
                                                0,
                                            )?;
                                            Some(Response::WatchReady {
                                                data: Box::new(data),
                                                selected_video_url: v_url,
                                                selected_audio_url: a_url,
                                                selected_format_idx: idx,
                                                used_ytdlp: *used_ytdlp,
                                                stream_source: stream_source.clone(),
                                            })
                                        };
                                        cached_short = {
                                            let wc = watch_cache.lock().await;
                                            build_from_watch_cache(&wc)
                                        };
                                        if cached_short.is_none()
                                            && watch_inflight.lock().await.contains(&video_id)
                                        {
                                            let deadline = tokio::time::Instant::now()
                                                + std::time::Duration::from_secs(10);
                                            loop {
                                                let notified = watch_notify.notified();
                                                tokio::pin!(notified);
                                                if !watch_inflight.lock().await.contains(&video_id) {
                                                    break;
                                                }
                                                if tokio::time::timeout_at(deadline, notified)
                                                    .await
                                                    .is_err()
                                                {
                                                    break;
                                                }
                                            }
                                            let wc = watch_cache.lock().await;
                                            cached_short = build_from_watch_cache(&wc);
                                        }
                                    }
                                    if cached_short.is_none()
                                        && short_inflight.lock().await.contains(&video_id)
                                    {
                                        let deadline = tokio::time::Instant::now()
                                            + std::time::Duration::from_secs(12);
                                        loop {
                                            let notified = short_notify.notified();
                                            tokio::pin!(notified);
                                            if !short_inflight.lock().await.contains(&video_id) {
                                                break;
                                            }
                                            if tokio::time::timeout_at(deadline, notified)
                                                .await
                                                .is_err()
                                            {
                                                break;
                                            }
                                        }
                                        let mut cache = short_cache.lock().await;
                                        cached_short = take_cached_short(&mut cache);
                                    }
                                    let res = match cached_short {
                                        Some(resp) => Ok(resp),
                                        None => {
                                            let resolved = resolve_watch_inner(
                                                &http,
                                                &data_dir,
                                                &video_id,
                                                quality,
                                                None,
                                                &cfg_clone,
                                                sess_clone.as_ref(),
                                                proxy_clone.as_ref(),
                                                &po_cli,
                                                &jsc_cli,
                                                po_mode,
                                                0,
                                                false,
                                                false,
                                                true,
                                                Some((&resp_tx, &wake)),
                                                Some(&is_superseded),
                                            )
                                            .await;
                                            if let Ok(Response::WatchReady {
                                                ref data,
                                                used_ytdlp,
                                                ref stream_source,
                                                ..
                                            }) = resolved
                                            {
                                                if !data.is_live
                                                    && !stream_source.ends_with(watch::PARTIAL_REPLAY_SOURCE_SUFFIX)
                                                {
                                                    let mut wc = watch_cache.lock().await;
                                                    while wc.len() >= 16 {
                                                        if let Some(oldest) = wc
                                                            .iter()
                                                            .min_by_key(|(_, v)| v.4)
                                                            .map(|(k, _)| k.clone())
                                                        {
                                                            wc.remove(&oldest);
                                                        } else {
                                                            break;
                                                        }
                                                    }
                                                    wc.insert(
                                                        video_id.clone(),
                                                        (
                                                            (**data).clone(),
                                                            used_ytdlp,
                                                            stream_source.clone(),
                                                            quality,
                                                            std::time::Instant::now(),
                                                        ),
                                                    );
                                                }
                                            }
                                            resolved
                                        }
                                    };
                                    drop(_inflight_guard);
                                    if is_superseded() {
                                        log::info!(
                                            "Dropping superseded Watch result for {video_id}"
                                        );
                                        if let Some((_, play_gen)) = history_track {
                                            cur_clone.finish_track(&video_id, play_gen);
                                        }
                                        return;
                                    }
                                    match res {
                                        Ok(res) => {
                                            let _ = resp_tx.send(res);
                                            wake();
                                            if let (Some(sess), Some((track, play_gen))) =
                                                (sess_clone, history_track)
                                            {
                                                tokio::spawn(async move {
                                                    report_history_loop(
                                                        http,
                                                        data_dir,
                                                        video_id,
                                                        cfg_clone,
                                                        sess,
                                                        cur_clone,
                                                        track,
                                                        play_gen,
                                                    )
                                                    .await;
                                                });
                                            }
                                        }
                                        Err(e) => {
                                            if let Some((_, play_gen)) = history_track {
                                                cur_clone.finish_track(&video_id, play_gen);
                                            }
                                            let msg = format!("Playback failed: {e:#}");
                                            if let Some(access) =
                                                crate::ui::access::restriction(&msg)
                                            {
                                                let is_members = matches!(
                                                    access,
                                                    crate::ui::access::Access::Members(_)
                                                );
                                                let next = innertube::fetch_next_json(
                                                    &http,
                                                    &video_id,
                                                    &cfg_clone,
                                                    sess_clone.as_ref(),
                                                )
                                                .await;
                                                if is_superseded() {
                                                    log::info!(
                                                        "Dropping superseded Watch result for {video_id}"
                                                    );
                                                    return;
                                                }
                                                if let Some(next) = next {
                                                    if let Some(mut data) =
                                                        innertube::watch_data_from_next(
                                                            &video_id, &next,
                                                        )
                                                    {
                                                        data.is_members_only = is_members;
                                                        let _ = resp_tx.send(
                                                            Response::WatchRestricted {
                                                                data: Box::new(data),
                                                                message: msg,
                                                            },
                                                        );
                                                        wake();
                                                        return;
                                                    }
                                                }
                                            }
                                            let _ = resp_tx.send(Response::WatchFailed {
                                                video_id,
                                                message: msg,
                                            });
                                            wake();
                                        }
                                    }
                                });
                            }
                            Request::StartHistorySync { video_id } => {
                                if let Some(sess) = session.clone() {
                                    if !cursor_bg.is_tracking(&video_id) {
                                        let (track, play_gen) =
                                            cursor_bg.start_track(&video_id, false);
                                        let cfg_clone = cfg.clone();
                                        let cur_clone = cursor_bg.clone();
                                        tokio::spawn(async move {
                                            report_history_loop(
                                                http,
                                                data_dir,
                                                video_id,
                                                cfg_clone,
                                                sess,
                                                cur_clone,
                                                track,
                                                play_gen,
                                            )
                                            .await;
                                        });
                                    }
                                }
                            }
                            Request::PrefetchShort {
                                video_id,
                                quality,
                                head_blocks,
                            } => {
                                let cfg_clone = cfg.clone();
                                let sess_clone = session.clone();
                                let proxy_clone = proxy.clone();
                                tokio::spawn(async move {
                                    {
                                        let cache = short_cache.lock().await;
                                        if let Some((_, cq, at)) = cache.get(&video_id) {
                                            if *cq == quality
                                                && at.elapsed()
                                                    < std::time::Duration::from_secs(5 * 60)
                                            {
                                                return;
                                            }
                                        }
                                    }
                                    {
                                        let mut inf = short_inflight.lock().await;
                                        if !inf.insert(video_id.clone()) {
                                            return;
                                        }
                                    }
                                    let po_cli = potoken.clone();
                                    let jsc_cli = jsc.clone();
                                    let po_mode =
                                        PoTokenMode::from_u8(po_token_mode.load(Ordering::Relaxed));
                                    if let Ok(resp) = resolve_watch(
                                        &http,
                                        &data_dir,
                                        &video_id,
                                        quality,
                                        &cfg_clone,
                                        sess_clone.as_ref(),
                                        proxy_clone.as_ref(),
                                        &po_cli,
                                        &jsc_cli,
                                        po_mode,
                                        head_blocks.max(2),
                                        false,
                                        None,
                                    )
                                    .await
                                    {
                                        let mut cache = short_cache.lock().await;
                                        while cache.len() >= 2 {
                                            if let Some(oldest_k) = cache
                                                .iter()
                                                .min_by_key(|(_, (_, _, at))| *at)
                                                .map(|(k, _)| k.clone())
                                            {
                                                if let Some((evicted_resp, _, _)) =
                                                    cache.remove(&oldest_k)
                                                {
                                                    if let (
                                                        Some(p),
                                                        Response::WatchReady {
                                                            selected_video_url,
                                                            selected_audio_url,
                                                            ..
                                                        },
                                                    ) = (proxy_clone.as_ref(), evicted_resp)
                                                    {
                                                        p.cancel_url(&selected_video_url);
                                                        if let Some(a) = selected_audio_url {
                                                            p.cancel_url(&a);
                                                        }
                                                    }
                                                }
                                            } else {
                                                break;
                                            }
                                        }
                                        cache.insert(
                                            video_id.clone(),
                                            (resp, quality, std::time::Instant::now()),
                                        );
                                    }
                                    short_inflight.lock().await.remove(&video_id);
                                    short_notify.notify_waiters();
                                });
                            }
                            Request::PrefetchWatch { video_id, quality } => {
                                let cfg_clone = cfg.clone();
                                let sess_clone = session.clone();
                                tokio::spawn(async move {
                                    {
                                        let wc = watch_cache.lock().await;
                                        if let Some((_, _, _, cq, at)) = wc.get(&video_id) {
                                            if *cq == quality
                                                && at.elapsed()
                                                    < std::time::Duration::from_secs(30 * 60)
                                            {
                                                return;
                                            }
                                        }
                                    }
                                    {
                                        let mut inf = watch_inflight.lock().await;
                                        if !inf.insert(video_id.clone()) {
                                            return;
                                        }
                                    }
                                    let po_cli = potoken.clone();
                                    let jsc_cli = jsc.clone();
                                    let po_mode =
                                        PoTokenMode::from_u8(po_token_mode.load(Ordering::Relaxed));
                                    // Resolve metadata & URLs only (proxy = None) so hovering uses zero stream bandwidth/RAM.
                                    if let Ok(Response::WatchReady {
                                        data,
                                        used_ytdlp,
                                        stream_source,
                                        ..
                                    }) = resolve_watch(
                                        &http,
                                        &data_dir,
                                        &video_id,
                                        quality,
                                        &cfg_clone,
                                        sess_clone.as_ref(),
                                        None,
                                        &po_cli,
                                        &jsc_cli,
                                        po_mode,
                                        0,
                                        false,
                                        None,
                                    )
                                    .await
                                    {
                                        if !data.is_live {
                                            let mut wc = watch_cache.lock().await;
                                            while wc.len() >= 16 {
                                                if let Some(oldest) = wc
                                                    .iter()
                                                    .min_by_key(|(_, v)| v.4)
                                                    .map(|(k, _)| k.clone())
                                                {
                                                    wc.remove(&oldest);
                                                } else {
                                                    break;
                                                }
                                            }
                                            wc.insert(
                                                video_id.clone(),
                                                (
                                                    *data,
                                                    used_ytdlp,
                                                    stream_source,
                                                    quality,
                                                    std::time::Instant::now(),
                                                ),
                                            );
                                        }
                                    }
                                    watch_inflight.lock().await.remove(&video_id);
                                    watch_notify.notify_waiters();
                                });
                            }
                            Request::CancelHoverPreview => {
                                hover_gen.fetch_add(1, Ordering::Relaxed);
                            }
                            Request::ResolveHoverPreview {
                                video_id,
                                max_height,
                            } => {
                                let my_gen = hover_gen.fetch_add(1, Ordering::Relaxed) + 1;
                                let cfg_clone = cfg.clone();
                                let sess_clone = session.clone();
                                let proxy_clone = proxy.clone();
                                let hover_cache = hover_cache.clone();
                                let hover_gen = hover_gen.clone();
                                tokio::spawn(async move {
                                    {
                                        let mut cache = hover_cache.lock().await;
                                        let hit = cache.get(&video_id).and_then(
                                            |(v_url, a_url, dur, is_live, cached_h, at)| {
                                                let alive = proxy_clone.as_ref().is_none_or(|p| {
                                                    p.has_url(v_url)
                                                        && a_url
                                                            .as_ref()
                                                            .is_none_or(|a| p.has_url(a))
                                                });
                                                if alive
                                                    && *cached_h == max_height
                                                    && at.elapsed()
                                                        < std::time::Duration::from_secs(5 * 60)
                                                {
                                                    Some((
                                                        v_url.clone(),
                                                        a_url.clone(),
                                                        *dur,
                                                        *is_live,
                                                    ))
                                                } else {
                                                    None
                                                }
                                            },
                                        );
                                        if let Some((v_url, a_url, dur, is_live)) = hit {
                                            if hover_gen.load(Ordering::Relaxed) == my_gen {
                                                let _ = resp_tx.send(
                                                    Response::HoverPreviewReady {
                                                        video_id,
                                                        video_url: v_url,
                                                        audio_url: a_url,
                                                        duration_secs: dur,
                                                        is_live,
                                                    },
                                                );
                                                wake();
                                            }
                                            return;
                                        }
                                        cache.remove(&video_id);
                                    }
                                    if hover_gen.load(Ordering::Relaxed) != my_gen {
                                        return;
                                    }
                                    // Reuse an already-prefetched (or in-flight) WatchData entry instead
                                    // of firing a duplicate parallel player resolution on thumbnail hover.
                                    if watch_inflight.lock().await.contains(&video_id) {
                                        let deadline = tokio::time::Instant::now()
                                            + std::time::Duration::from_secs(4);
                                        loop {
                                            let notified = watch_notify.notified();
                                            tokio::pin!(notified);
                                            if hover_gen.load(Ordering::Relaxed) != my_gen
                                                || !watch_inflight.lock().await.contains(&video_id)
                                            {
                                                break;
                                            }
                                            if tokio::time::timeout_at(deadline, notified)
                                                .await
                                                .is_err()
                                            {
                                                break;
                                            }
                                        }
                                    }
                                    if hover_gen.load(Ordering::Relaxed) != my_gen {
                                        return;
                                    }
                                    let cached_from_watch = {
                                        let wc = watch_cache.lock().await;
                                        wc.get(&video_id).and_then(|(data, used_ytdlp, src, _, at)| {
                                            if at.elapsed() >= std::time::Duration::from_secs(30 * 60) {
                                                return None;
                                            }
                                            let ua = stream_ua_for_source(src, *used_ytdlp);
                                            let (v_url, a_url, _, _, _) = select_and_wrap_watch_height(
                                                data,
                                                max_height,
                                                true,
                                                proxy_clone.as_ref(),
                                                ua,
                                                0,
                                            )?;
                                            Some((
                                                v_url,
                                                a_url,
                                                if data.is_live { 0.0 } else { data.duration_secs },
                                                data.is_live,
                                            ))
                                        })
                                    };
                                    if let Some((v_url, a_url, dur, is_live)) = cached_from_watch {
                                        {
                                            let mut cache = hover_cache.lock().await;
                                            if cache.len() >= 10 {
                                                if let Some(oldest_k) = cache
                                                    .iter()
                                                    .min_by_key(|(_, (_, _, _, _, _, at))| *at)
                                                    .map(|(k, _)| k.clone())
                                                {
                                                    if let Some((ev_v, ev_a, ..)) =
                                                        cache.remove(&oldest_k)
                                                    {
                                                        if let Some(p) = proxy_clone.as_ref() {
                                                            p.cancel_url(&ev_v);
                                                            if let Some(a) = ev_a {
                                                                p.cancel_url(&a);
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                            cache.insert(
                                                video_id.clone(),
                                                (
                                                    v_url.clone(),
                                                    a_url.clone(),
                                                    dur,
                                                    is_live,
                                                    max_height,
                                                    std::time::Instant::now(),
                                                ),
                                            );
                                        }
                                        if hover_gen.load(Ordering::Relaxed) == my_gen {
                                            let _ = resp_tx.send(Response::HoverPreviewReady {
                                                video_id,
                                                video_url: v_url,
                                                audio_url: a_url,
                                                duration_secs: dur,
                                                is_live,
                                            });
                                            wake();
                                        }
                                        return;
                                    }
                                    let po_cli = potoken.clone();
                                    let jsc_cli = jsc.clone();
                                    let po_mode =
                                        PoTokenMode::from_u8(po_token_mode.load(Ordering::Relaxed));
                                    let target_q = if max_height <= 480 {
                                        PreferredQuality::P480
                                    } else {
                                        PreferredQuality::P720
                                    };
                                    match resolve_watch_with_height(
                                        &http,
                                        &data_dir,
                                        &video_id,
                                        target_q,
                                        Some(max_height),
                                        &cfg_clone,
                                        sess_clone.as_ref(),
                                        proxy_clone.as_ref(),
                                        &po_cli,
                                        &jsc_cli,
                                        po_mode,
                                        0,
                                        false,
                                        None,
                                    )
                                    .await
                                    {
                                        Ok(Response::WatchReady {
                                            data,
                                            selected_video_url,
                                            selected_audio_url,
                                            ..
                                        }) => {
                                            let is_live = data.is_live;
                                            let dur = if is_live { 0.0 } else { data.duration_secs };
                                            {
                                                let mut cache = hover_cache.lock().await;
                                                if cache.len() >= 10 {
                                                    if let Some(oldest_k) = cache
                                                        .iter()
                                                        .min_by_key(|(_, (_, _, _, _, _, at))| *at)
                                                        .map(|(k, _)| k.clone())
                                                    {
                                                        if let Some((ev_v, ev_a, ..)) =
                                                            cache.remove(&oldest_k)
                                                        {
                                                            if let Some(p) = proxy_clone.as_ref() {
                                                                p.cancel_url(&ev_v);
                                                                if let Some(a) = ev_a {
                                                                    p.cancel_url(&a);
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                                cache.insert(
                                                    video_id.clone(),
                                                    (
                                                        selected_video_url.clone(),
                                                        selected_audio_url.clone(),
                                                        dur,
                                                        is_live,
                                                        max_height,
                                                        std::time::Instant::now(),
                                                    ),
                                                );
                                            }
                                            if hover_gen.load(Ordering::Relaxed) == my_gen {
                                                let _ = resp_tx.send(Response::HoverPreviewReady {
                                                    video_id,
                                                    video_url: selected_video_url,
                                                    audio_url: selected_audio_url,
                                                    duration_secs: dur,
                                                    is_live,
                                                });
                                                wake();
                                            }
                                        }
                                        _ => {
                                            if hover_gen.load(Ordering::Relaxed) == my_gen {
                                                let _ = resp_tx.send(Response::HoverPreviewFailed {
                                                    video_id,
                                                });
                                                wake();
                                            }
                                        }
                                    }
                                });
                            }
                            Request::RecoverStream {
                                video_id,
                                quality,
                                preferred_height,
                                preferred_audio_id,
                                resume_secs,
                                bypass_anon,
                                ios_vod_denied,
                            } => {
                                let cfg_clone = cfg.clone();
                                let sess_clone = session.clone();
                                let proxy_clone = proxy.clone();
                                let recover_gens = stream_recover_gen.clone();
                                let my_recover_gen = bump_video_gen(&recover_gens, &video_id);
                                tokio::spawn(async move {
                                    let check_vid = video_id.clone();
                                    let check_gens = recover_gens.clone();
                                    let is_superseded = move || {
                                        !is_video_gen_current(&check_gens, &check_vid, my_recover_gen)
                                    };
                                    // Always invalidate stale cached URLs and pooled sockets when recovering/reloading.
                                    if let Some(p) = proxy_clone.as_ref() {
                                        p.reset_connection_pools();
                                    } else {
                                        crate::proxy::reset_http_clients();
                                    }
                                    watch_cache.lock().await.remove(&video_id);
                                    if let Some((
                                        Response::WatchReady {
                                            selected_video_url,
                                            selected_audio_url,
                                            ..
                                        },
                                        ..,
                                    )) = short_cache.lock().await.remove(&video_id)
                                    {
                                        if let Some(p) = proxy_clone.as_ref() {
                                            p.cancel_url(&selected_video_url);
                                            if let Some(a) = selected_audio_url {
                                                p.cancel_url(&a);
                                            }
                                        }
                                    }
                                    if let Some((ev_v, ev_a, ..)) =
                                        hover_cache.lock().await.remove(&video_id)
                                    {
                                        if let Some(p) = proxy_clone.as_ref() {
                                            p.cancel_url(&ev_v);
                                            if let Some(a) = ev_a {
                                                p.cancel_url(&a);
                                            }
                                        }
                                    }
                                    let effective_quality = match preferred_height {
                                        Some(h) if h <= 360 => PreferredQuality::P360,
                                        Some(h) if h <= 480 => PreferredQuality::P480,
                                        Some(h) if h <= 720 => PreferredQuality::P720,
                                        Some(h) if h <= 1080 => PreferredQuality::P1080,
                                        Some(h) if h <= 1440 => PreferredQuality::P1440,
                                        Some(_) => PreferredQuality::Best4K,
                                        None => quality,
                                    };
                                    let po_cli = potoken.clone();
                                    let jsc_cli = jsc.clone();
                                    let po_mode =
                                        PoTokenMode::from_u8(po_token_mode.load(Ordering::Relaxed));
                                    // A media 403 only disqualifies this stream. Pass bypass_anon
                                    // to recovery without suppressing native playback in other tabs.
                                    match resolve_watch_inner(
                                        &http,
                                        &data_dir,
                                        &video_id,
                                        effective_quality,
                                        preferred_height,
                                        &cfg_clone,
                                        sess_clone.as_ref(),
                                        proxy_clone.as_ref(),
                                        &po_cli,
                                        &jsc_cli,
                                        po_mode,
                                        0,
                                        bypass_anon,
                                        ios_vod_denied,
                                        true,
                                        Some((&resp_tx, &wake)),
                                        Some(&is_superseded),
                                    )
                                    .await
                                    {
                                        _ if is_superseded() => {
                                            log::info!(
                                                "Dropping superseded RecoverStream result for {video_id}"
                                            );
                                        }
                                        Ok(Response::WatchReady {
                                            data,
                                            mut selected_video_url,
                                            mut selected_audio_url,
                                            mut selected_format_idx,
                                            used_ytdlp,
                                            stream_source,
                                        }) => {
                                            let mut selected_audio_idx = 0;
                                            if let Some(aid) = preferred_audio_id.as_deref() {
                                                if let Some(aidx) =
                                                    data.audio_tracks.iter().position(|t| t.id == aid)
                                                {
                                                    selected_audio_idx = aidx;
                                                }
                                            }
                                            // Keep proxied HLS master URL intact for live streams (it already
                                            // enforces `preferred_height` via `?max=` without breaking audio/mux).
                                            let keep_hls_master = data.is_live
                                                && (selected_video_url.contains("/h/")
                                                    || selected_video_url.contains(".m3u8")
                                                    || selected_video_url.contains("/manifest/hls"));
                                            if !keep_hls_master {
                                                if let Some(h) = preferred_height {
                                                    if let Some(idx) =
                                                        pick_format_index(&data.video_formats, h)
                                                    {
                                                        let need_rewrap = selected_format_idx
                                                            != Some(idx)
                                                            || selected_audio_idx != 0;
                                                        if need_rewrap {
                                                            let fmt = &data.video_formats[idx];
                                                            let ua = proxy_clone
                                                                .as_ref()
                                                                .and_then(|p| {
                                                                    p.session_user_agent(
                                                                        &selected_video_url,
                                                                    )
                                                                })
                                                                .or_else(|| {
                                                                    stream_ua_for_source(
                                                                        &stream_source,
                                                                        used_ytdlp,
                                                                    )
                                                                    .map(str::to_owned)
                                                                });
                                                            if let Some(p) = proxy_clone.as_ref() {
                                                                p.cancel_url(&selected_video_url);
                                                                if let Some(a) =
                                                                    selected_audio_url.as_deref()
                                                                {
                                                                    p.cancel_url(a);
                                                                }
                                                            }
                                                            let wrap = |url: &str, len: u64| -> String {
                                                                let is_hls = url.contains(".m3u8")
                                                                    || url.contains("/manifest/hls");
                                                                match proxy_clone.as_ref() {
                                                                    Some(p) if !is_hls => {
                                                                        match ua.as_deref() {
                                                                            Some(u) => p
                                                                                .register_with_ua(
                                                                                    url, len, u,
                                                                                ),
                                                                            None => {
                                                                                p.register(url, len)
                                                                            }
                                                                        }
                                                                    }
                                                                    _ => url.to_owned(),
                                                                }
                                                            };
                                                            selected_format_idx = Some(idx);
                                                            selected_video_url =
                                                                wrap(&fmt.url, fmt.content_length);
                                                            selected_audio_url = if fmt.has_audio {
                                                                None
                                                            } else if let Some(tr) = data
                                                                .audio_tracks
                                                                .get(selected_audio_idx)
                                                            {
                                                                Some(wrap(
                                                                    &tr.url,
                                                                    tr.content_length,
                                                                ))
                                                            } else {
                                                                data.audio_url.as_deref().map(|u| {
                                                                    wrap(
                                                                        u,
                                                                        data.audio_content_length,
                                                                    )
                                                                })
                                                            };
                                                        }
                                                    }
                                                }
                                            }
                                            let _ = resp_tx.send(Response::StreamRecovered {
                                                video_id,
                                                video_formats: data.video_formats,
                                                audio_url: data.audio_url,
                                                audio_content_length: data.audio_content_length,
                                                audio_tracks: data.audio_tracks,
                                                hls_url: data.hls_url,
                                                selected_video_url,
                                                selected_audio_url,
                                                selected_format_idx,
                                                selected_audio_idx,
                                                used_ytdlp,
                                                stream_source,
                                                resume_secs,
                                            });
                                        }
                                        Ok(_) => {}
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::StreamRecoverFailed {
                                                video_id,
                                                message: format!("Stream recovery failed: {e:#}"),
                                            });
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::SignIn { choose_account } => {
                                let profile = data_dir.join("login-webview");
                                let (tx, rx) = tokio::sync::oneshot::channel();
                                login::spawn(profile.clone(), choose_account, move |outcome| {
                                    let _ = tx.send(outcome);
                                });
                                if let Ok(outcome) = rx.await {
                                    match outcome {
                                        login::Outcome::Cookie {
                                            cookie,
                                            session_index,
                                            delegated_session_id,
                                        } => {
                                            let mut s = Session::from_cookie_with_index(
                                                cookie,
                                                session_index,
                                            );
                                            s.delegated_session_id = delegated_session_id;
                                            cfg = innertube::fetch_web_config(&http, Some(&s))
                                                .await;
                                            detected_gl = cfg.gl.clone();
                                            if let Some(ref ov) = location_override {
                                                cfg.gl = ov.clone();
                                            }
                                            let _ = resp_tx.send(Response::DetectedLocation(
                                                detected_gl.clone(),
                                            ));
                                            if let Some((name, avatar, channel_id)) =
                                                innertube::fetch_account_info(&http, &cfg, &s).await
                                            {
                                                s.account_name = Some(name);
                                                s.account_avatar = avatar;
                                                s.account_channel_id = channel_id;
                                            }
                                            let discovered = innertube::fetch_accounts_list(
                                                &http, &cfg, &s,
                                            )
                                            .await;
                                            let extra: Vec<Session> = discovered
                                                .into_iter()
                                                .map(|opt| {
                                                    let mut item = Session::from_cookie_with_index(
                                                        s.cookie.clone(),
                                                        opt.session_index,
                                                    );
                                                    item.delegated_session_id =
                                                        opt.delegated_session_id;
                                                    item.account_name = Some(opt.name);
                                                    item.account_avatar = opt.avatar;
                                                    item.account_channel_id = opt.channel_id;
                                                    item
                                                })
                                                .collect();
                                            let saved = {
                                                let mut active = shared_session.lock().unwrap();
                                                s.save(&data_dir);
                                                *active = Some(s.clone());
                                                auth_epoch_bg.fetch_add(1, Ordering::SeqCst);
                                                Session::save_account_snapshot(&s, &data_dir);
                                                Session::merge_discovered_accounts(
                                                    &extra, &s, &data_dir,
                                                )
                                            };
                                            let _ =
                                                resp_tx.send(Response::SavedAccountsUpdated(saved));
                                            let name = s.account_name.clone();
                                            let avatar = s.account_avatar.clone();
                                            let channel_id = s.account_channel_id.clone();
                                            let session_ref = Some(s);
                                            let _ = resp_tx.send(Response::SignedIn {
                                                name,
                                                avatar,
                                                channel_id,
                                                restored: false,
                                            });
                                            wake();
                                            // Automatically refresh Home feed with authenticated session
                                            match innertube::home_feed(
                                                &http,
                                                None,
                                                None,
                                                &cfg,
                                                session_ref.as_ref(),
                                            )
                                            .await
                                            {
                                                Ok(FeedPage {
                                                    items,
                                                    chips,
                                                    continuation,
                                                    visitor_data,
                                                    is_fallback_trending,
                                                    ..
                                                }) => {
                                                    if visitor_data.is_some() {
                                                        cfg.visitor_data = visitor_data;
                                                    }
                                                    *latest_home_items.lock().unwrap() =
                                                        items.clone();
                                                    let _ = resp_tx.send(Response::HomeLoaded {
                                                        requested_chip: None,
                                                        items,
                                                        chips,
                                                        continuation,
                                                        append: false,
                                                        is_fallback_trending,
                                                    });
                                                }
                                                Err(e) => {
                                                    let _ = resp_tx.send(Response::Error(format!(
                                                        "Home feed failed: {e:#}"
                                                    )));
                                                }
                                            }
                                            if let Some(ref s) = session_ref {
                                                tokio::spawn(load_guide_and_backfill_thumbs(
                                                    http.clone(),
                                                    cfg.clone(),
                                                    s.clone(),
                                                    thumb_cache.clone(),
                                                    latest_guide_channels.clone(),
                                                    data_dir.clone(),
                                                    resp_tx.clone(),
                                                    wake.clone(),
                                                ));
                                                let http_sub = http.clone();
                                                let cfg_sub = cfg.clone();
                                                let s_sub = s.clone();
                                                let tx_sub = resp_tx.clone();
                                                let wake_sub = wake.clone();
                                                tokio::spawn(async move {
                                                    if let Ok(page) = innertube::subscriptions_feed(
                                                        &http_sub, None, &cfg_sub, &s_sub,
                                                    )
                                                    .await
                                                    {
                                                        let _ = tx_sub.send(
                                                            Response::SubscriptionsLoaded {
                                                                items: page.items,
                                                                continuation: page.continuation,
                                                                append: false,
                                                            },
                                                        );
                                                        wake_sub();
                                                    }
                                                });
                                            }
                                        }
                                        login::Outcome::Cancelled => {
                                            let _ = resp_tx.send(Response::SavedAccountsUpdated(
                                                auth::summaries_of(&Session::load_saved_accounts(
                                                    &data_dir,
                                                )),
                                            ));
                                        }
                                        login::Outcome::Failed(msg) => {
                                            let _ = resp_tx.send(Response::SavedAccountsUpdated(
                                                auth::summaries_of(&Session::load_saved_accounts(
                                                    &data_dir,
                                                )),
                                            ));
                                            let _ = resp_tx.send(Response::Error(msg));
                                        }
                                    }
                                    wake();
                                }
                            }
                            Request::QuickSignIn { channel_id, name } => {
                                let saved = Session::load_saved_accounts(&data_dir);
                                let picked = saved.iter().find(|s| {
                                    s.verifies_identity(channel_id.as_deref(), name.as_deref().unwrap_or_default())
                                        && (channel_id.is_none() || s.account_channel_id == channel_id)
                                });
                                match picked {
                                    None => {
                                        let _ = resp_tx.send(Response::Error(
                                            "Saved account not found — please sign in via Google"
                                                .to_owned(),
                                        ));
                                        let _ = resp_tx.send(Response::SavedAccountsUpdated(
                                            auth::summaries_of(&Session::load_saved_accounts(
                                                &data_dir,
                                            )),
                                        ));
                                    }
                                    Some(target) => {
                                        // Google can renumber authuser slots when accounts are added
                                        // or removed. Try the snapshot first, then known browser slots.
                                        let mut slots = vec![target.session_index, 0, 1];
                                        slots.extend(saved.iter().map(|s| s.session_index));
                                        let mut tried = std::collections::HashSet::new();
                                        let mut verified = None;
                                        for source in std::iter::once(target).chain(session.iter()) {
                                            for &slot in &slots {
                                                if !tried.insert((&source.cookie, slot)) {
                                                    continue;
                                                }
                                                let mut candidate = Session::from_cookie_with_index(source.cookie.clone(), slot);
                                                candidate.delegated_session_id =
                                                    target.delegated_session_id.clone();
                                                let config = innertube::fetch_web_config(&http, Some(&candidate)).await;
                                                let Some((label, avatar, id)) =
                                                    innertube::fetch_account_info(&http, &config, &candidate).await
                                                else { break };
                                                if target.verifies_identity(id.as_deref(), &label) {
                                                    candidate.account_name = Some(label);
                                                    candidate.account_avatar = avatar;
                                                    candidate.account_channel_id = id;
                                                    verified = Some((candidate, config));
                                                    break;
                                                }
                                                if target.account_channel_id.is_none() {
                                                    break;
                                                }
                                            }
                                            if verified.is_some() || target.account_channel_id.is_none() {
                                                break;
                                            }
                                        }
                                        if let Some((s, config)) = verified {
                                            cfg = config;
                                            detected_gl = cfg.gl.clone();
                                            if let Some(ref ov) = location_override {
                                                cfg.gl = ov.clone();
                                            }
                                            let _ = resp_tx.send(Response::DetectedLocation(detected_gl.clone()));
                                            let saved = {
                                                let mut active = shared_session.lock().unwrap();
                                                s.save(&data_dir);
                                                *active = Some(s.clone());
                                                auth_epoch_bg.fetch_add(1, Ordering::SeqCst);
                                                Session::save_account_snapshot(&s, &data_dir)
                                            };
                                            let _ = resp_tx.send(Response::SavedAccountsUpdated(saved));
                                            let r_name = s.account_name.clone();
                                            let r_avatar = s.account_avatar.clone();
                                            let r_cid = s.account_channel_id.clone();
                                            let session_ref = Some(s);
                                            let _ = resp_tx.send(Response::SignedIn {
                                                name: r_name,
                                                avatar: r_avatar,
                                                channel_id: r_cid,
                                                restored: false,
                                            });
                                            wake();
                                            match innertube::home_feed(
                                                &http,
                                                None,
                                                None,
                                                &cfg,
                                                session_ref.as_ref(),
                                            )
                                            .await
                                            {
                                                Ok(FeedPage {
                                                    items,
                                                    chips,
                                                    continuation,
                                                    visitor_data,
                                                    is_fallback_trending,
                                                    ..
                                                }) => {
                                                    if visitor_data.is_some() {
                                                        cfg.visitor_data = visitor_data;
                                                    }
                                                    *latest_home_items.lock().unwrap() =
                                                        items.clone();
                                                    let _ = resp_tx.send(Response::HomeLoaded {
                                                        requested_chip: None,
                                                        items,
                                                        chips,
                                                        continuation,
                                                        append: false,
                                                        is_fallback_trending,
                                                    });
                                                }
                                                Err(e) => {
                                                    let _ = resp_tx.send(Response::Error(format!(
                                                        "Home feed failed: {e:#}"
                                                    )));
                                                }
                                            }
                                            if let Some(ref s) = session_ref {
                                                tokio::spawn(load_guide_and_backfill_thumbs(
                                                    http.clone(),
                                                    cfg.clone(),
                                                    s.clone(),
                                                    thumb_cache.clone(),
                                                    latest_guide_channels.clone(),
                                                    data_dir.clone(),
                                                    resp_tx.clone(),
                                                    wake.clone(),
                                                ));
                                                let expected = auth_epoch_bg.load(Ordering::SeqCst);
                                                let epoch = auth_epoch_bg.clone();
                                                let http_sub = http.clone();
                                                let cfg_sub = cfg.clone();
                                                let s_sub = s.clone();
                                                let tx_sub = resp_tx.clone();
                                                let wake_sub = wake.clone();
                                                tokio::spawn(async move {
                                                    if let Ok(page) = innertube::subscriptions_feed(
                                                        &http_sub, None, &cfg_sub, &s_sub,
                                                    )
                                                    .await
                                                    {
                                                        if epoch.load(Ordering::SeqCst) != expected { return; }
                                                        let _ = tx_sub.send(
                                                            Response::SubscriptionsLoaded {
                                                                items: page.items,
                                                                continuation: page.continuation,
                                                                append: false,
                                                            },
                                                        );
                                                        wake_sub();
                                                    }
                                                });
                                            }
                                        } else {
                                            let _ = resp_tx.send(Response::Error(
                                                "Could not verify the selected account. Retry or use Add account (Browser).".to_owned(),
                                            ));
                                        }
                                    }
                                }
                                wake();
                            }
                            Request::RemoveSavedAccount { channel_id, name } => {
                                let rem = {
                                    let _guard = saved_accounts_lock.lock().unwrap();
                                    saved_accounts_gen.fetch_add(1, Ordering::SeqCst);
                                    Session::remove_saved_account(
                                        channel_id.as_deref(),
                                        name.as_deref(),
                                        &data_dir,
                                    )
                                };
                                let _ = resp_tx.send(Response::SavedAccountsUpdated(rem));
                                wake();
                            }
                            Request::SignOut { keep_browser_login } => {
                                let prev = {
                                    let mut active = shared_session.lock().unwrap();
                                    auth_epoch_bg.fetch_add(1, Ordering::SeqCst);
                                    active.take()
                                };
                                Session::clear(&data_dir);
                                let saved = if keep_browser_login {
                                    if let Some(ref cur) = prev {
                                        Session::save_account_snapshot(cur, &data_dir)
                                    } else {
                                        auth::summaries_of(&Session::load_saved_accounts(&data_dir))
                                    }
                                } else {
                                    login::forget(&data_dir.join("login-webview"));
                                    if let Some(ref cur) = prev {
                                        Session::remove_saved_account(
                                            cur.account_channel_id.as_deref(),
                                            cur.account_name.as_deref(),
                                            &data_dir,
                                        )
                                    } else {
                                        auth::summaries_of(&Session::load_saved_accounts(&data_dir))
                                    }
                                };
                                let _ = resp_tx.send(Response::SavedAccountsUpdated(saved));
                                watch_cache.lock().await.clear();
                                for (_, (resp, ..)) in short_cache.lock().await.drain() {
                                    if let (
                                        Some(p),
                                        Response::WatchReady {
                                            selected_video_url,
                                            selected_audio_url,
                                            ..
                                        },
                                    ) = (proxy.as_ref(), resp)
                                    {
                                        p.cancel_url(&selected_video_url);
                                        if let Some(a) = selected_audio_url {
                                            p.cancel_url(&a);
                                        }
                                    }
                                }
                                for (_, (ev_v, ev_a, ..)) in hover_cache.lock().await.drain() {
                                    if let Some(p) = proxy.as_ref() {
                                        p.cancel_url(&ev_v);
                                        if let Some(a) = ev_a {
                                            p.cancel_url(&a);
                                        }
                                    }
                                }
                                if let Some(p) = proxy.as_ref() {
                                    p.clear_hls_preload();
                                }
                                latest_guide_channels.lock().unwrap().clear();
                                latest_home_items.lock().unwrap().clear();
                                cfg = innertube::fetch_web_config(&http, None).await;
                                detected_gl = cfg.gl.clone();
                                if let Some(ref ov) = location_override {
                                    cfg.gl = ov.clone();
                                }
                                let _ = resp_tx.send(Response::DetectedLocation(
                                    detected_gl.clone(),
                                ));
                                let _ = resp_tx.send(Response::SignedOut {
                                    kept_browser_login: keep_browser_login,
                                });
                                wake();
                            }
                            Request::ForgetLoginBrowser => {
                                let dir = data_dir.clone();
                                {
                                    let _guard = saved_accounts_lock.lock().unwrap();
                                    saved_accounts_gen.fetch_add(1, Ordering::SeqCst);
                                    Session::clear_saved_accounts(&dir);
                                }
                                let _ = resp_tx.send(Response::SavedAccountsUpdated(Vec::new()));
                                let tx = resp_tx.clone();
                                let wk = wake.clone();
                                tokio::spawn(async move {
                                    let _ = tokio::task::spawn_blocking(move || {
                                        login::forget(&dir.join("login-webview"));
                                    })
                                    .await;
                                    let _ = tx.send(Response::LoginBrowserCleared);
                                    wk();
                                });
                            }
                            Request::StartTvLink => {
                                let link_gen = TV_LINK_GEN.fetch_add(1, Ordering::SeqCst) + 1;
                                tokio::spawn(async move {
                                    match auth::start_tv_device_login(&http).await {
                                        Ok(dc) => {
                                            if TV_LINK_GEN.load(Ordering::SeqCst) != link_gen {
                                                return;
                                            }
                                            let _ = resp_tx.send(Response::TvLinkCode {
                                                user_code: dc.user_code.clone(),
                                                activate_url: dc.activate_url.clone(),
                                            });
                                            wake();
                                            let deadline = std::time::Instant::now()
                                                + std::time::Duration::from_secs(dc.expires_in_secs);
                                            let mut interval = dc.interval_secs.max(3);
                                            while std::time::Instant::now() < deadline {
                                                tokio::time::sleep(std::time::Duration::from_secs(
                                                    interval,
                                                ))
                                                .await;
                                                if TV_LINK_GEN.load(Ordering::SeqCst) != link_gen {
                                                    return;
                                                }
                                                match auth::poll_tv_device_login(&http, &dc).await {
                                                    Ok(TvPollResult::Pending) => {}
                                                    Ok(TvPollResult::SlowDown) => {
                                                        interval = (interval + 3).min(20);
                                                    }
                                                    Ok(TvPollResult::Approved(tv_auth)) => {
                                                        if TV_LINK_GEN.load(Ordering::SeqCst)
                                                            != link_gen
                                                        {
                                                            return;
                                                        }
                                                        set_tv_auth(Some(tv_auth), &data_dir).await;
                                                        let _ = resp_tx.send(
                                                            Response::TvAuthStatus { linked: true },
                                                        );
                                                        wake();
                                                        return;
                                                    }
                                                    Err(e) => {
                                                        let _ = resp_tx.send(
                                                            Response::TvLinkFailed(format!(
                                                                "{e:#}"
                                                            )),
                                                        );
                                                        wake();
                                                        return;
                                                    }
                                                }
                                            }
                                            if TV_LINK_GEN.load(Ordering::SeqCst) == link_gen {
                                                let _ = resp_tx.send(Response::TvLinkFailed(
                                                    "Activation code expired. Try again.".into(),
                                                ));
                                                wake();
                                            }
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::TvLinkFailed(format!(
                                                "Could not start TV link: {e:#}"
                                            )));
                                            wake();
                                        }
                                    }
                                });
                            }
                            Request::CancelTvLink => {
                                TV_LINK_GEN.fetch_add(1, Ordering::SeqCst);
                            }
                            Request::UnlinkTvAuth => {
                                TV_LINK_GEN.fetch_add(1, Ordering::SeqCst);
                                set_tv_auth(None, &data_dir).await;
                                let _ = resp_tx.send(Response::TvAuthStatus { linked: false });
                                wake();
                            }
                            Request::ProbeNetwork => {
                                tokio::spawn(async move {
                                    let online = http
                                        .get("https://www.youtube.com/generate_204")
                                        .timeout(std::time::Duration::from_secs(3))
                                        .send()
                                        .await
                                        .is_ok_and(|r| {
                                            r.status().as_u16() == 204 || r.status().is_success()
                                        });
                                    let _ = resp_tx.send(Response::NetworkProbe { online });
                                    wake();
                                });
                            }
                            Request::DownloadLibmpv => {
                                tokio::spawn(async move {
                                    let tx = resp_tx.clone();
                                    let wake_cb = wake.clone();
                                    let res = mpv::download_libmpv_windows_with_progress(
                                        &http,
                                        &data_dir,
                                        move |progress| {
                                            let _ = tx.send(Response::LibmpvDownloadProgress(progress));
                                            wake_cb();
                                        },
                                    )
                                    .await
                                    .map_err(|e| format!("{e:#}"));
                                    let _ = resp_tx.send(Response::LibmpvDownloaded(res));
                                    wake();
                                });
                            }
                            Request::UpdateStreamTools => {
                                let jsc_cli = jsc.clone();
                                let proxy_clone = proxy.clone();
                                tokio::spawn(async move {
                                    let (ejs_res, ytdlp_res) = tokio::join!(
                                        jsc_cli.update_solver(&http),
                                        ytdlp::update_ytdlp(&http, &data_dir)
                                    );
                                    watch_cache.lock().await.clear();
                                    for (_, (resp, ..)) in short_cache.lock().await.drain() {
                                        if let (
                                            Some(p),
                                            Response::WatchReady {
                                                selected_video_url,
                                                selected_audio_url,
                                                ..
                                            },
                                        ) = (proxy_clone.as_ref(), resp)
                                        {
                                            p.cancel_url(&selected_video_url);
                                            if let Some(a) = selected_audio_url {
                                                p.cancel_url(&a);
                                            }
                                        }
                                    }
                                    for (_, (ev_v, ev_a, ..)) in hover_cache.lock().await.drain() {
                                        if let Some(p) = proxy_clone.as_ref() {
                                            p.cancel_url(&ev_v);
                                            if let Some(a) = ev_a {
                                                p.cancel_url(&a);
                                            }
                                        }
                                    }
                                    if ejs_res.is_ok() {
                                        let http_warm = http.clone();
                                        let jsc_warm = jsc_cli.clone();
                                        tokio::spawn(async move {
                                            let _ = jsc_warm.warm(&http_warm).await;
                                        });
                                    }
                                    let (ok, status) = match (ejs_res, ytdlp_res) {
                                        (Ok(ejs_v), Ok(yt_v)) => (
                                            true,
                                            format!("Updated EJS v{ejs_v} & yt-dlp v{yt_v}"),
                                        ),
                                        (Ok(ejs_v), Err(e)) => (
                                            false,
                                            format!("Updated EJS v{ejs_v}, yt-dlp failed: {e:#}"),
                                        ),
                                        (Err(e), Ok(yt_v)) => (
                                            false,
                                            format!("Updated yt-dlp v{yt_v}, EJS failed: {e:#}"),
                                        ),
                                        (Err(e1), Err(e2)) => (
                                            false,
                                            format!("Update failed (EJS: {e1:#}; yt-dlp: {e2:#})"),
                                        ),
                                    };
                                    let _ = resp_tx.send(Response::StreamToolsUpdated { status, ok });
                                    wake();
                                });
                            }
                            Request::RunDiagnostics => {
                                tokio::spawn(async move {
                                    let sb_fut = sponsorblock::ping_sponsorblock(&http);
                                    let dd = data_dir.clone();
                                    let local_fut = tokio::task::spawn_blocking(move || {
                                        let mpv_path = mpv::find_libmpv(&dd);
                                        let libmpv = match mpv_path {
                                            Some(p) => crate::diag::HealthCheckItem {
                                                name: "libmpv".into(),
                                                status: "Ready".into(),
                                                detail: p.display().to_string(),
                                                level: crate::diag::HealthLevel::Ok,
                                            },
                                            None => crate::diag::HealthCheckItem {
                                                name: "libmpv".into(),
                                                status: "Missing".into(),
                                                detail: "libmpv library not found (install in Downloads & Engine)".into(),
                                                level: crate::diag::HealthLevel::Error,
                                            },
                                        };

                                        let ytdlp_lbl = ytdlp::installed_ytdlp_label(&dd);
                                        let ytdlp_missing = ytdlp_lbl
                                            .to_ascii_lowercase()
                                            .contains("not installed");
                                        let ytdlp_item = crate::diag::HealthCheckItem {
                                            name: "yt-dlp".into(),
                                            status: if ytdlp_missing {
                                                "Not installed".into()
                                            } else {
                                                "Ready".into()
                                            },
                                            detail: ytdlp_lbl,
                                            level: if ytdlp_missing {
                                                crate::diag::HealthLevel::Warn
                                            } else {
                                                crate::diag::HealthLevel::Ok
                                            },
                                        };

                                        let ejs_lbl = crate::jsc::Solver::active_version_label(&dd);
                                        let quickjs = crate::diag::HealthCheckItem {
                                            name: "QuickJS / EJS Solver".into(),
                                            status: "Ready".into(),
                                            detail: format!("In-process rquickjs · EJS {ejs_lbl}"),
                                            level: crate::diag::HealthLevel::Ok,
                                        };

                                        let webview = match crate::diag::detect_webview_version() {
                                            Ok(ver) => crate::diag::HealthCheckItem {
                                                name: "WebView2 / PO Token".into(),
                                                status: "Available".into(),
                                                detail: format!("WebView runtime v{ver}"),
                                                level: crate::diag::HealthLevel::Ok,
                                            },
                                            Err(err) => crate::diag::HealthCheckItem {
                                                name: "WebView2 / PO Token".into(),
                                                status: "Unavailable".into(),
                                                detail: err,
                                                level: crate::diag::HealthLevel::Warn,
                                            },
                                        };

                                        let cache = crate::diag::scan_cache_usage(&dd);
                                        let recent_log_tail = crate::diag::read_recent_logs(&dd, 120);
                                        (libmpv, ytdlp_item, quickjs, webview, cache, recent_log_tail)
                                    });

                                    let (sb_res, local_res) = tokio::join!(sb_fut, local_fut);
                                    if let Ok((libmpv, ytdlp_item, quickjs, webview, cache, recent_log_tail)) =
                                        local_res
                                    {
                                        let sponsorblock = match sb_res {
                                            Ok(ms) => crate::diag::HealthCheckItem {
                                                name: "SponsorBlock API".into(),
                                                status: format!("Reachable ({ms} ms)"),
                                                detail: "https://sponsor.ajay.app/api/status".into(),
                                                level: crate::diag::HealthLevel::Ok,
                                            },
                                            Err(err) => crate::diag::HealthCheckItem {
                                                name: "SponsorBlock API".into(),
                                                status: "Unreachable".into(),
                                                detail: err,
                                                level: crate::diag::HealthLevel::Warn,
                                            },
                                        };
                                        let snapshot = crate::diag::DiagnosticsSnapshot {
                                            checked_at: crate::diag::current_utc_timestamp(),
                                            libmpv,
                                            ytdlp: ytdlp_item,
                                            quickjs,
                                            webview,
                                            sponsorblock,
                                            cache,
                                            recent_log_tail,
                                        };
                                        let _ = resp_tx.send(Response::DiagnosticsReady(snapshot));
                                        wake();
                                    }
                                });
                            }
                            Request::CheckForUpdates => {
                                tokio::spawn(async move {
                                    let res = crate::updater::check_latest_release(&http).await;
                                    let _ = resp_tx.send(Response::UpdateCheckResult(res));
                                    wake();
                                });
                            }
                            Request::DownloadUpdate {
                                url,
                                dest_dir,
                                file_name,
                                total_hint,
                            } => {
                                tokio::spawn(async move {
                                    let tx_prog = resp_tx.clone();
                                    let wake_prog = wake.clone();
                                    let res = crate::updater::download_release_asset(
                                        &http,
                                        &url,
                                        &dest_dir,
                                        &file_name,
                                        total_hint,
                                        move |downloaded, total| {
                                            let _ = tx_prog.send(Response::UpdateDownloadProgress {
                                                downloaded,
                                                total,
                                            });
                                            wake_prog();
                                        },
                                    )
                                    .await;
                                    let _ = resp_tx.send(Response::UpdateDownloaded(res));
                                    wake();
                                });
                            }
                            Request::ClearTempCaches => {
                                let proxy_clone = proxy.clone();
                                tokio::spawn(async move {
                                    watch_cache.lock().await.clear();
                                    for (_, (resp, ..)) in short_cache.lock().await.drain() {
                                        if let (
                                            Some(p),
                                            Response::WatchReady {
                                                selected_video_url,
                                                selected_audio_url,
                                                ..
                                            },
                                        ) = (proxy_clone.as_ref(), resp)
                                        {
                                            p.cancel_url(&selected_video_url);
                                            if let Some(a) = selected_audio_url {
                                                p.cancel_url(&a);
                                            }
                                        }
                                    }
                                    for (_, (ev_v, ev_a, ..)) in hover_cache.lock().await.drain() {
                                        if let Some(p) = proxy_clone.as_ref() {
                                            p.cancel_url(&ev_v);
                                            if let Some(a) = ev_a {
                                                p.cancel_url(&a);
                                            }
                                        }
                                    }
                                    if let Some(p) = proxy_clone.as_ref() {
                                        p.clear_hls_preload();
                                    }
                                    let dd = data_dir.clone();
                                    if let Ok((freed_bytes, usage)) =
                                        tokio::task::spawn_blocking(move || {
                                            let freed = crate::diag::clear_temp_caches(&dd);
                                            let usage = crate::diag::scan_cache_usage(&dd);
                                            (freed, usage)
                                        })
                                        .await
                                    {
                                        let _ = resp_tx.send(Response::TempCachesCleared {
                                            freed_bytes,
                                            usage,
                                        });
                                        wake();
                                    }
                                });
                            }
                            Request::ResolveChannelAvatars { channel_ids } => {
                                let cfg_clone = cfg.clone();
                                let sess_clone = session.clone();
                                tokio::spawn(async move {
                                    let mut resolved = HashMap::new();
                                    let mut missing = Vec::new();
                                    {
                                        let tc = thumb_cache.lock().unwrap();
                                        for cid in channel_ids {
                                            if let Some(av) = tc.channel_avatars.get(&cid) {
                                                resolved.insert(cid, av.clone());
                                            } else {
                                                missing.push(cid);
                                            }
                                        }
                                    }
                                    if !missing.is_empty() {
                                        let fetched = innertube::fetch_channel_avatars(
                                            &http,
                                            missing,
                                            &cfg_clone,
                                            sess_clone.as_ref(),
                                        )
                                        .await;
                                        if !fetched.is_empty() {
                                            {
                                                let mut tc = thumb_cache.lock().unwrap();
                                                for (cid, av) in &fetched {
                                                    tc.channel_avatars
                                                        .insert(cid.clone(), av.clone());
                                                }
                                                tc.save(&data_dir);
                                            }
                                            resolved.extend(fetched);
                                        }
                                    }
                                    if !resolved.is_empty() {
                                        let _ = resp_tx
                                            .send(Response::ChannelAvatarsResolved(resolved));
                                        wake();
                                    }
                                });
                            }
                            Request::SetPoTokenMode(mode) => {
                                po_token_mode.store(mode.as_u8(), Ordering::Relaxed);
                                if mode == PoTokenMode::Off {
                                    potoken.close_if_running();
                                }
                            }
                            Request::SetLocation(code) => {
                                let norm = crate::region::normalize_location_code(&code);
                                if norm == "auto" {
                                    location_override = None;
                                    cfg.gl = detected_gl.clone();
                                } else {
                                    location_override = Some(norm.clone());
                                    cfg.gl = norm;
                                }
                                log::info!("YouTube content location (gl) set to {}", cfg.gl);
                                let wc = watch_cache.clone();
                                tokio::spawn(async move {
                                    wc.lock().await.clear();
                                });
                            }
                            Request::LoadAmbientArt {
                                key,
                                url,
                                include_textures,
                            } => {
                                tokio::spawn(async move {
                                    let Ok(resp) = http
                                        .get(&url)
                                        .timeout(std::time::Duration::from_secs(10))
                                        .send()
                                        .await
                                    else {
                                        return;
                                    };
                                    let Ok(bytes) = resp.bytes().await else {
                                        return;
                                    };
                                    let ok = tokio::task::spawn_blocking(move || {
                                        blur_ambient_art(&bytes, include_textures)
                                    })
                                    .await
                                    .ok()
                                    .flatten();
                                    if let Some(res) = ok {
                                        let (width, height, rgba) =
                                            res.soft.unwrap_or((0, 0, Vec::new()));
                                        let (tiled_width, tiled_height, tiled_rgba) =
                                            res.tiled.unwrap_or((0, 0, Vec::new()));
                                        let _ = resp_tx.send(Response::AmbientArtReady {
                                            key,
                                            width,
                                            height,
                                            rgba,
                                            tiled_width,
                                            tiled_height,
                                            tiled_rgba,
                                            palette: res.palette,
                                            accent_pair: res.accent_pair,
                                        });
                                        wake();
                                    }
                                });
                            }
                            Request::CheckDropBoard => {
                                tokio::spawn(async move {
                                    let online = http
                                        .get("http://127.0.0.1:28888/ping")
                                        .timeout(std::time::Duration::from_millis(350))
                                        .send()
                                        .await
                                        .is_ok_and(|r| r.status().is_success());
                                    let _ = resp_tx.send(Response::DropBoardStatus(online));
                                    wake();
                                });
                            }
                            Request::ProcessScreenshot {
                                temp_path,
                                title,
                                save_path,
                            } => {
                                tokio::spawn(async move {
                                    let png_res = tokio::task::spawn_blocking(move || {
                                        let mut bytes = Vec::new();
                                        for attempt in 0..30 {
                                            if let Ok(b) = std::fs::read(&temp_path) {
                                                let png_complete = b.len() > 16
                                                    && (b.ends_with(&[
                                                        0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60,
                                                        0x82,
                                                    ]) || attempt >= 28);
                                                if png_complete {
                                                    bytes = b;
                                                    break;
                                                }
                                            }
                                            std::thread::sleep(std::time::Duration::from_millis(20));
                                        }
                                        let _ = std::fs::remove_file(&temp_path);
                                        anyhow::ensure!(
                                            !bytes.is_empty(),
                                            "No video frame available to capture"
                                        );
                                        Ok::<Vec<u8>, anyhow::Error>(bytes)
                                    })
                                    .await;

                                    let png_bytes = match png_res {
                                        Ok(Ok(b)) => b,
                                        Ok(Err(e)) => {
                                            let _ = resp_tx.send(Response::ScreenshotDone {
                                                sent_to_dropboard: false,
                                                saved_name: save_path.as_ref().map(|p| {
                                                    p.file_name()
                                                        .and_then(|s| s.to_str())
                                                        .unwrap_or("snapshot.png")
                                                        .to_owned()
                                                }),
                                                error: Some(format!("{e:#}")),
                                            });
                                            wake();
                                            return;
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::ScreenshotDone {
                                                sent_to_dropboard: false,
                                                saved_name: None,
                                                error: Some(format!("{e}")),
                                            });
                                            wake();
                                            return;
                                        }
                                    };

                                    if let Some(out_path) = save_path {
                                        let saved_name = out_path
                                            .file_name()
                                            .and_then(|s| s.to_str())
                                            .unwrap_or("snapshot.png")
                                            .to_owned();
                                        let err = tokio::task::spawn_blocking(move || {
                                            if let Some(parent) = out_path.parent() {
                                                std::fs::create_dir_all(parent)?;
                                            }
                                            std::fs::write(&out_path, &png_bytes)
                                        })
                                        .await
                                        .map_err(|e| format!("{e}"))
                                        .and_then(|r| r.map_err(|e| format!("{e}")))
                                        .err();
                                        let _ = resp_tx.send(Response::ScreenshotDone {
                                            sent_to_dropboard: false,
                                            saved_name: Some(saved_name),
                                            error: err,
                                        });
                                        wake();
                                        return;
                                    }

                                    let b64 = encode_base64(&png_bytes);
                                    let payload = serde_json::json!({
                                        "url": format!("data:image/png;base64,{b64}"),
                                        "title": title,
                                    });
                                    let sent_to_dropboard = http
                                        .post("http://127.0.0.1:28888/add")
                                        .json(&payload)
                                        .timeout(std::time::Duration::from_secs(2))
                                        .send()
                                        .await
                                        .is_ok_and(|r| r.status().is_success());
                                    if sent_to_dropboard {
                                        let _ = resp_tx.send(Response::ScreenshotDone {
                                            sent_to_dropboard: true,
                                            saved_name: None,
                                            error: None,
                                        });
                                    } else {
                                        let err = tokio::task::spawn_blocking(move || {
                                            win_shell::copy_png_to_clipboard(&png_bytes)
                                        })
                                        .await
                                        .map_err(|e| format!("{e}"))
                                        .and_then(|r| r.map_err(|e| format!("{e:#}")))
                                        .err();
                                        let _ = resp_tx.send(Response::ScreenshotDone {
                                            sent_to_dropboard: false,
                                            saved_name: None,
                                            error: err,
                                        });
                                    }
                                    wake();
                                });
                            }
                            Request::LoadRelatedChip {
                                chip_index,
                                video_id,
                                mode,
                                chip_title,
                                continuation,
                                channel_name,
                                video_title,
                                base_related,
                                home_fallback,
                            } => {
                                let cfg_clone = cfg.clone();
                                let sess_clone = session.clone();
                                tokio::spawn(async move {
                                    let mut items = Vec::new();
                                    let mut next_continuation = None;
                                    if let Some(tok) = continuation.as_deref() {
                                        if let Ok((list, next_cont)) = innertube::fetch_next_chip(
                                            &http,
                                            &video_id,
                                            tok,
                                            &cfg_clone,
                                            sess_clone.as_ref(),
                                        )
                                        .await
                                        {
                                            items = list;
                                            next_continuation = next_cont;
                                        }
                                    }
                                    if items.is_empty() {
                                        items = resolve_related_chip_fallback(
                                            &http,
                                            &cfg_clone,
                                            sess_clone.as_ref(),
                                            &video_id,
                                            mode,
                                            &channel_name,
                                            &video_title,
                                            &base_related,
                                            &home_fallback,
                                        )
                                        .await;
                                    }
                                    if mode == crate::model::UpNextFilterMode::Related {
                                        innertube::rank_related(&mut items, &video_title, &channel_name);
                                    }
                                    let _ = resp_tx.send(Response::RelatedChipLoaded {
                                        chip_index,
                                        video_id,
                                        mode,
                                        chip_title,
                                        items,
                                        next_continuation,
                                    });
                                    wake();
                                });
                            }
                            Request::LoadMoreRelated {
                                chip_index,
                                video_id,
                                continuation,
                            } => {
                                let cfg_clone = cfg.clone();
                                let sess_clone = session.clone();
                                tokio::spawn(async move {
                                    let (items, next_continuation) = innertube::fetch_next_chip(
                                        &http,
                                        &video_id,
                                        &continuation,
                                        &cfg_clone,
                                        sess_clone.as_ref(),
                                    )
                                    .await
                                    .unwrap_or_default();
                                    let _ = resp_tx.send(Response::MoreRelatedLoaded {
                                        chip_index,
                                        video_id,
                                        items,
                                        next_continuation,
                                    });
                                    wake();
                                });
                            }
                            Request::LoadMixQueue {
                                playlist_id,
                                video_id,
                                continuation,
                                append,
                            } => {
                                let cfg_clone = cfg.clone();
                                let sess_clone = session.clone();
                                tokio::spawn(async move {
                                    match innertube::mix_queue(
                                        &http,
                                        &playlist_id,
                                        video_id.as_deref(),
                                        continuation.as_deref(),
                                        &cfg_clone,
                                        sess_clone.as_ref(),
                                    )
                                    .await
                                    {
                                        Ok((title, items, next_cont)) => {
                                            let _ = resp_tx.send(Response::MixQueueLoaded {
                                                playlist_id,
                                                title,
                                                items,
                                                continuation: next_cont,
                                                append,
                                            });
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::Error(format!(
                                                "Mix queue load failed: {e:#}"
                                            )));
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::VoteCommunityPoll {
                                post_id,
                                choice_idx,
                                action_params,
                            } => {
                                let mut synced = false;
                                if let (Some(s), Some(act)) = (&session, &action_params) {
                                    synced = innertube::perform_comment_action(
                                        &http, act, &cfg, s,
                                    )
                                    .await
                                    .is_ok();
                                }
                                let _ = resp_tx.send(Response::CommunityPollVoted {
                                    post_id,
                                    choice_idx,
                                    synced,
                                });
                                wake();
                            }
                            Request::LikeCommunityPost {
                                post_id,
                                action_params,
                                liked,
                            } => {
                                let Some(ref s) = session else {
                                    let _ = resp_tx.send(Response::Error(
                                        "Sign in to like posts".into(),
                                    ));
                                    wake();
                                    continue;
                                };
                                match innertube::perform_comment_action(
                                    &http,
                                    &action_params,
                                    &cfg,
                                    s,
                                )
                                .await
                                {
                                    Ok(()) => {
                                        let _ = resp_tx.send(Response::CommunityPostLikeUpdated {
                                            post_id,
                                            liked,
                                        });
                                    }
                                    Err(e) => {
                                        let _ = resp_tx.send(Response::Error(format!(
                                            "Post like failed: {e:#}"
                                        )));
                                    }
                                }
                                wake();
                            }
                            Request::LoadPostComments {
                                post_id,
                                browse_id,
                                params,
                                continuation,
                                append,
                            } => {
                                let cfg_clone = cfg.clone();
                                let sess_clone = session.clone();
                                tokio::spawn(async move {
                                    match innertube::fetch_post_comments(
                                        &http,
                                        browse_id.as_deref(),
                                        params.as_deref(),
                                        continuation.as_deref(),
                                        &cfg_clone,
                                        sess_clone.as_ref(),
                                    )
                                    .await
                                    {
                                        Ok(page) => {
                                            let _ = resp_tx.send(Response::CommentsLoaded {
                                                video_id: post_id,
                                                comments: page.comments,
                                                next_token: page.next_token,
                                                sort_options: page.sort_options,
                                                create_params: page.create_params,
                                                custom_emojis: page.custom_emojis,
                                                append,
                                            });
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::Error(format!(
                                                "Post comments failed: {e:#}"
                                            )));
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::LoadTranscript {
                                video_id,
                                transcript_params,
                                fallback_vtt_url,
                            } => {
                                let cfg_clone = cfg.clone();
                                let sess_clone = session.clone();
                                tokio::spawn(async move {
                                    match innertube::fetch_transcript(
                                        &http,
                                        transcript_params.as_deref(),
                                        fallback_vtt_url.as_deref(),
                                        &cfg_clone,
                                        sess_clone.as_ref(),
                                    )
                                    .await
                                    {
                                        Ok(cues) => {
                                            let _ = resp_tx.send(Response::TranscriptLoaded {
                                                video_id,
                                                cues,
                                                error: None,
                                            });
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::TranscriptLoaded {
                                                video_id,
                                                cues: Vec::new(),
                                                error: Some(format!("{e:#}")),
                                            });
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::AnalyzeAiCut {
                                request_id,
                                video_id,
                                video_title,
                                video_duration,
                                cues,
                                config,
                                force_refresh,
                            } => {
                                let tasks = ai_cut_tasks.clone();
                                let tasks_done = ai_cut_tasks.clone();
                                let handle = tokio::spawn(async move {
                                    let res = crate::ai_cut::analyze_transcript_for_cuts(
                                        &http,
                                        &data_dir,
                                        &config,
                                        &video_id,
                                        &video_title,
                                        video_duration,
                                        &cues,
                                        force_refresh,
                                    )
                                    .await;
                                    if let Ok(mut map) = tasks_done.lock() {
                                        map.remove(&request_id);
                                    }
                                    match res {
                                        Ok((segments, keep_spans, model, from_cache)) => {
                                            let _ = resp_tx.send(Response::AiCutReady {
                                                request_id,
                                                video_id,
                                                segments,
                                                keep_spans,
                                                model,
                                                from_cache,
                                                error: None,
                                            });
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::AiCutReady {
                                                request_id,
                                                video_id,
                                                segments: Vec::new(),
                                                keep_spans: Vec::new(),
                                                model: config.active_model().to_owned(),
                                                from_cache: false,
                                                error: Some(format!("{e:#}")),
                                            });
                                        }
                                    }
                                    wake();
                                });
                                if let Ok(mut map) = tasks.lock() {
                                    if !handle.is_finished() {
                                        map.insert(request_id, handle.abort_handle());
                                    }
                                }
                            }
                            Request::CancelAiCut { request_id } => {
                                if let Ok(mut map) = ai_cut_tasks.lock() {
                                    if let Some(handle) = map.remove(&request_id) {
                                        handle.abort();
                                    }
                                }
                            }
                            Request::SummarizeVideo {
                                request_id,
                                video_id,
                                video_title,
                                video_duration,
                                cues,
                                config,
                                force_refresh,
                            } => {
                                tokio::spawn(async move {
                                    match crate::video_ai::summarize_transcript(
                                        &http,
                                        &data_dir,
                                        &config,
                                        &video_id,
                                        &video_title,
                                        video_duration,
                                        &cues,
                                        force_refresh,
                                    )
                                    .await
                                    {
                                        Ok(summary) => {
                                            let _ = resp_tx.send(Response::VideoSummaryReady {
                                                request_id,
                                                summary: Some(summary),
                                                error: None,
                                            });
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::VideoSummaryReady {
                                                request_id,
                                                summary: None,
                                                error: Some(format!("{e:#}")),
                                            });
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::GenerateVideoChapters {
                                request_id,
                                video_id,
                                video_title,
                                video_duration,
                                cues,
                                config,
                                force_refresh,
                            } => {
                                tokio::spawn(async move {
                                    match crate::video_ai::generate_chapters_from_transcript(
                                        &http,
                                        &data_dir,
                                        &config,
                                        &video_id,
                                        &video_title,
                                        video_duration,
                                        &cues,
                                        force_refresh,
                                    )
                                    .await
                                    {
                                        Ok(chapters) => {
                                            let _ = resp_tx.send(Response::VideoChaptersReady {
                                                request_id,
                                                chapters: Some(chapters),
                                                error: None,
                                            });
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::VideoChaptersReady {
                                                request_id,
                                                chapters: None,
                                                error: Some(format!("{e:#}")),
                                            });
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::AskVideoAi {
                                request_id,
                                video_title,
                                video_duration,
                                cues,
                                config,
                                history,
                                question,
                            } => {
                                tokio::spawn(async move {
                                    match crate::video_ai::ask_transcript(
                                        &http,
                                        &config,
                                        &video_title,
                                        video_duration,
                                        &cues,
                                        &history,
                                        &question,
                                    )
                                    .await
                                    {
                                        Ok((answer, model)) => {
                                            let _ = resp_tx.send(Response::VideoAiAnswerReady {
                                                request_id,
                                                answer: Some(answer),
                                                model,
                                                error: None,
                                            });
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::VideoAiAnswerReady {
                                                request_id,
                                                answer: None,
                                                model: config.active_model().to_owned(),
                                                error: Some(format!("{e:#}")),
                                            });
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::FetchAiModels { config } => {
                                tokio::spawn(async move {
                                    let provider = config.provider;
                                    match crate::ai_cut::fetch_available_models(&http, &config).await
                                    {
                                        Ok(models) => {
                                            let _ = resp_tx.send(Response::AiModelsLoaded {
                                                provider,
                                                models,
                                                error: None,
                                            });
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::AiModelsLoaded {
                                                provider,
                                                models: Vec::new(),
                                                error: Some(format!("{e:#}")),
                                            });
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::GenerateTranscriptFromAudio { mut req, cancel } => {
                                req.cookie = session.as_ref().map(|s| s.cookie.clone());
                                tokio::spawn(async move {
                                    let job_id = req.job_id;
                                    let video_id = req.video_id.clone();
                                    let tx_prog = resp_tx.clone();
                                    let wake_prog = wake.clone();
                                    let vid_prog = video_id.clone();
                                    match crate::stt::transcribe_audio_to_cues(
                                        &http,
                                        &data_dir,
                                        req,
                                        cancel,
                                        move |progress, status, partial_cues, detected_lang| {
                                            let _ = tx_prog.send(Response::TranscriptSttProgress {
                                                job_id,
                                                video_id: vid_prog.clone(),
                                                progress,
                                                status,
                                                partial_cues,
                                                detected_lang,
                                            });
                                            wake_prog();
                                        },
                                    )
                                    .await
                                    {
                                        Ok((cues, detected_lang, engine, from_cache)) => {
                                            let srt_path =
                                                crate::stt::write_stt_srt(&data_dir, &video_id, &cues);
                                            let _ = resp_tx.send(Response::TranscriptSttDone {
                                                job_id,
                                                video_id,
                                                cues,
                                                detected_lang,
                                                engine,
                                                from_cache,
                                                srt_path,
                                                error: None,
                                            });
                                        }
                                        Err(e) => {
                                            let msg = format!("{e:#}");
                                            if msg != "Cancelled" {
                                                log::warn!("stt failed for {video_id}: {msg}");
                                            }
                                            let _ = resp_tx.send(Response::TranscriptSttDone {
                                                job_id,
                                                video_id,
                                                cues: Vec::new(),
                                                detected_lang: None,
                                                engine: String::new(),
                                                from_cache: false,
                                                srt_path: None,
                                                error: Some(msg),
                                            });
                                        }
                                    }
                                    wake();
                                });
                            }
                            Request::DownloadSttTools { backend, model } => {
                                tokio::spawn(async move {
                                    let tx1 = resp_tx.clone();
                                    let wake1 = wake.clone();
                                    if let Err(e) = crate::stt::ensure_ffmpeg(
                                        &http,
                                        &data_dir,
                                        None,
                                        &|status| {
                                            let _ = tx1.send(Response::SttToolsStatus {
                                                status,
                                                error: None,
                                                done: false,
                                            });
                                            wake1();
                                        },
                                    )
                                    .await
                                    {
                                        let _ = resp_tx.send(Response::SttToolsStatus {
                                            status: String::new(),
                                            error: Some(format!("{e:#}")),
                                            done: true,
                                        });
                                        wake();
                                        return;
                                    }
                                    let tx2 = resp_tx.clone();
                                    let wake2 = wake.clone();
                                    if let Err(e) = crate::stt::ensure_whisper_cli(
                                        &http,
                                        &data_dir,
                                        backend,
                                        None,
                                        &|status| {
                                            let _ = tx2.send(Response::SttToolsStatus {
                                                status,
                                                error: None,
                                                done: false,
                                            });
                                            wake2();
                                        },
                                    )
                                    .await
                                    {
                                        let _ = resp_tx.send(Response::SttToolsStatus {
                                            status: String::new(),
                                            error: Some(format!("{e:#}")),
                                            done: true,
                                        });
                                        wake();
                                        return;
                                    }
                                    let tx3 = resp_tx.clone();
                                    let wake3 = wake.clone();
                                    match crate::stt::ensure_whisper_model(
                                        &http,
                                        &data_dir,
                                        model,
                                        None,
                                        &|status| {
                                            let _ = tx3.send(Response::SttToolsStatus {
                                                status,
                                                error: None,
                                                done: false,
                                            });
                                            wake3();
                                        },
                                    )
                                    .await
                                    {
                                        Ok(_) => {
                                            let _ = resp_tx.send(Response::SttToolsStatus {
                                                status: "Ready".to_owned(),
                                                error: None,
                                                done: true,
                                            });
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::SttToolsStatus {
                                                status: String::new(),
                                                error: Some(format!("{e:#}")),
                                                done: true,
                                            });
                                        }
                                    }
                                    wake();
                                });
                            }
                        }
                    }
                });
            })
            .expect("spawn backend thread");

        let proxy = proxy_rx.recv().ok().flatten();
        Self {
            tx: req_tx,
            rx: resp_rx,
            data_dir,
            proxy,
            cursor,
            auth_epoch,
            http: http_for_struct,
            rt: rt_handle,
            wake: wake_for_struct,
        }
    }
}

/// Increments and returns the per-video generation counter so superseded recovery tasks abort cleanly.
fn bump_video_gen(gens: &std::sync::Mutex<HashMap<String, u64>>, video_id: &str) -> u64 {
    let mut g = gens.lock().unwrap_or_else(|e| e.into_inner());
    let next = g.get(video_id).copied().unwrap_or(0).wrapping_add(1);
    g.insert(video_id.to_owned(), next);
    next
}

/// Returns `true` when `expected_gen` is still the active generation for `video_id`.
fn is_video_gen_current(
    gens: &std::sync::Mutex<HashMap<String, u64>>,
    video_id: &str,
    expected_gen: u64,
) -> bool {
    gens.lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(video_id)
        .copied()
        == Some(expected_gen)
}

/// Probes the OS routing table for the primary local IPv4 and IPv6 addresses without sending
/// any network packets. Returns `(v4, v6)` so changes in active interface/IP are detected.
fn probe_network_fingerprint() -> (Option<std::net::IpAddr>, Option<std::net::IpAddr>) {
    let v4 = std::net::UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| {
            s.connect("8.8.8.8:80")?;
            s.local_addr()
        })
        .ok()
        .map(|a| a.ip());
    let v6 = std::net::UdpSocket::bind("[::]:0")
        .and_then(|s| {
            s.connect("[2001:4860:4860::8888]:80")?;
            s.local_addr()
        })
        .ok()
        .map(|a| a.ip());
    (v4, v6)
}
