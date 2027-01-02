mod app_log;
mod dto;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::Value;
use tokio::sync::{Mutex, OnceCell, RwLock};
use yt_core::auth::{Session, TvAuth, TvDeviceCode, TvPollResult};
use yt_core::botguard;
use yt_core::innertube::{self, PlayerClient, WebConfig};
use yt_core::model::{
    LiveChatEmote, PlaylistSummary, PoTokens, SearchFilter, SidebarChannel, VideoItem, WatchData,
};
use yt_core::proxy::StreamProxy;
use yt_core::tv_challenge::{
    BUNDLED_EJS_CORE, BUNDLED_EJS_LIB, apply_solved_streaming_challenges,
    collect_streaming_challenges, fetch_tv_player_js_with_cached,
};

pub use dto::*;

uniffi::setup_scaffolding!();

struct PendingTvWatch {
    video_id: String,
    player_json: Value,
    next_json: Option<Value>,
    label: String,
    user_agent: String,
    stream_pot: Option<String>,
    created_secs: u64,
}

#[derive(uniffi::Object)]
pub struct YtAndroidClient {
    http: reqwest::Client,
    data_dir: PathBuf,
    cfg: RwLock<WebConfig>,
    cfg_initialized: RwLock<bool>,
    cfg_init_lock: Mutex<()>,
    region_override: RwLock<Option<String>>,
    session: RwLock<Option<Session>>,
    tv_auth: RwLock<Option<TvAuth>>,
    pending_tv_watches: RwLock<HashMap<String, PendingTvWatch>>,
    last_home_items: RwLock<Vec<VideoItem>>,
    last_watch_related: RwLock<HashMap<String, Vec<VideoItem>>>,
    proxy: OnceCell<Option<StreamProxy>>,
    guide_cache: RwLock<Option<(Instant, Vec<SidebarChannel>, Vec<PlaylistSummary>)>>,
}

#[uniffi::export(async_runtime = "tokio")]
impl YtAndroidClient {
    #[uniffi::constructor]
    pub fn new(data_dir: String) -> Result<Arc<Self>, YtError> {
        let dir = PathBuf::from(data_dir);
        let _ = std::fs::create_dir_all(&dir);
        app_log::init_app_logging(&dir);
        yt_core::i18n::init("en", &dir);

        let http = reqwest::Client::builder()
            .user_agent(innertube::WEB_UA)
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(25))
            .pool_idle_timeout(Duration::from_secs(12))
            .pool_max_idle_per_host(2)
            .tcp_keepalive(Duration::from_secs(20))
            .build()
            .map_err(|e| YtError::Api {
                detail: format!("HTTP client init failed: {e}"),
            })?;

        let saved_session = Session::load(&dir);
        let saved_tv_auth = TvAuth::load(&dir);
        let mut cached_cfg = load_cached_web_config(&dir, saved_session.is_some());
        if let Some(ref mut cfg) = cached_cfg {
            let prev = cfg.delegated_session_id.clone();
            apply_session_page_id_policy(cfg, saved_session.as_ref());
            if cfg.delegated_session_id != prev {
                save_cached_web_config(&dir, cfg, saved_session.is_some());
            }
        }
        let has_cached_cfg = cached_cfg.is_some();

        Ok(Arc::new(Self {
            http,
            data_dir: dir,
            cfg: RwLock::new(cached_cfg.unwrap_or_default()),
            cfg_initialized: RwLock::new(has_cached_cfg),
            cfg_init_lock: Mutex::new(()),
            region_override: RwLock::new(None),
            session: RwLock::new(saved_session),
            tv_auth: RwLock::new(saved_tv_auth),
            pending_tv_watches: RwLock::new(HashMap::new()),
            last_home_items: RwLock::new(Vec::new()),
            last_watch_related: RwLock::new(HashMap::new()),
            proxy: OnceCell::new(),
            guide_cache: RwLock::new(None),
        }))
    }

    pub async fn set_region(&self, gl: String) {
        let code = gl.trim().to_ascii_uppercase();
        if code.len() == 2 {
            *self.region_override.write().await = Some(code.clone());
            let mut cfg = self.cfg.write().await;
            cfg.gl = code;
        }
    }

    pub async fn set_locale(&self, code: String) {
        yt_core::i18n::set_locale(&code);
    }

    pub async fn is_signed_in(&self) -> bool {
        self.session.read().await.is_some()
    }

    pub async fn sign_in_account(
        &self,
        cookie: String,
        index: u32,
        delegated_session_id: Option<String>,
        expected_channel: Option<String>,
    ) -> Result<AndroidAccountInfo, YtError> {
        let mut candidate = Session::from_cookie_with_index(cookie, index);
        candidate.delegated_session_id = delegated_session_id
            .map(|p| p.trim().to_owned())
            .filter(|p| !p.is_empty());
        let mut cfg = innertube::fetch_web_config(&self.http, Some(&candidate)).await;
        apply_session_page_id_policy(&mut cfg, Some(&candidate));
        let (name, avatar_url, channel_id) =
            innertube::fetch_account_info(&self.http, &cfg, &candidate)
                .await
                .ok_or_else(|| YtError::Api { detail: "Could not verify Google session".into() })?;
        if expected_channel.is_some() && channel_id != expected_channel {
            return Err(YtError::Api { detail: "Saved channel has changed".into() });
        }
        candidate.account_name = Some(name.clone());
        candidate.account_avatar = avatar_url.clone();
        candidate.account_channel_id = channel_id.clone();
        let mut guard = self.session.write().await;
        if let Some(region) = self.region_override.read().await.clone() {
            cfg.gl = region;
        }
        let _ = std::fs::remove_file(web_config_cache_path(&self.data_dir));
        candidate.save(&self.data_dir);
        *guard = Some(candidate);
        *self.cfg.write().await = cfg;
        *self.cfg_initialized.write().await = true;
        *self.guide_cache.write().await = None;
        self.last_home_items.write().await.clear();
        Ok(AndroidAccountInfo { name, avatar_url, channel_id })
    }

    pub async fn set_session_cookie(
        &self,
        cookie: Option<String>,
        index: u32,
        delegated_session_id: Option<String>,
    ) {
        let mut guard = self.session.write().await;
        let dir = self.data_dir.clone();
        match cookie.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()) {
            Some(c) => {
                let mut s = Session::from_cookie_with_index(c, index);
                s.delegated_session_id = delegated_session_id
                    .map(|p| p.trim().to_owned())
                    .filter(|p| !p.is_empty());
                let s_clone = s.clone();
                let d_clone = dir.clone();
                let _ = tokio::task::spawn_blocking(move || s_clone.save(&d_clone)).await;
                *guard = Some(s);
            }
            None => {
                let d_clone = dir.clone();
                let _ = tokio::task::spawn_blocking(move || Session::clear(&d_clone)).await;
                *guard = None;
            }
        }
        self.last_home_items.write().await.clear();
        *self.cfg_initialized.write().await = false;
        *self.guide_cache.write().await = None;
        let _ = tokio::task::spawn_blocking(move || {
            let _ = std::fs::remove_file(web_config_cache_path(&dir));
        })
        .await;
    }

    pub async fn fetch_accounts_list(&self) -> Result<Vec<AndroidAccountOption>, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let Some(sess) = session.as_ref() else {
            return Ok(Vec::new());
        };
        let list = innertube::fetch_accounts_list(&self.http, &cfg, sess).await;
        Ok(list
            .into_iter()
            .map(|opt| AndroidAccountOption {
                name: opt.name,
                avatar_url: opt.avatar,
                channel_id: opt.channel_id,
                session_index: opt.session_index,
                delegated_session_id: opt.delegated_session_id,
                is_selected: opt.is_selected,
            })
            .collect())
    }

    pub async fn fetch_account_info(&self) -> Result<Option<AndroidAccountInfo>, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let Some(sess) = session.as_ref() else {
            return Ok(None);
        };
        let info = innertube::fetch_account_info(&self.http, &cfg, sess).await;
        if let Some((name, avatar, channel_id)) = info {
            let mut guard = self.session.write().await;
            if !same_session(guard.as_ref(), Some(sess))
                || (sess.account_channel_id.is_some() && sess.account_channel_id != channel_id)
            {
                return Ok(None);
            }
            if let Some(s) = guard.as_mut() {
                s.account_name = Some(name.clone());
                s.account_avatar = avatar.clone();
                s.account_channel_id = channel_id.clone();
                s.save(&self.data_dir);
            }
            return Ok(Some(AndroidAccountInfo {
                name,
                avatar_url: avatar,
                channel_id,
            }));
        }
        Ok(sess.account_name.as_ref().map(|n| AndroidAccountInfo {
            name: n.clone(),
            avatar_url: sess.account_avatar.clone(),
            channel_id: sess.account_channel_id.clone(),
        }))
    }

    pub async fn get_po_binding_id(&self) -> String {
        let (cfg, _) = self.ensure_config().await;
        cfg.auth_po_binding_id()
            .unwrap_or_default()
            .to_owned()
    }

    pub async fn fetch_home(
        &self,
        params: Option<String>,
        continuation: Option<String>,
    ) -> Result<AndroidFeedPage, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let mut page = innertube::home_feed(
            &self.http,
            params.as_deref(),
            continuation.as_deref(),
            &cfg,
            session.as_ref(),
        )
        .await?;
        self.maybe_update_visitor_data(page.visitor_data.take()).await;
        if params.is_none() && continuation.is_none() && !page.items.is_empty() {
            self.remember_home(session.as_ref(), &page.items).await;
        }
        Ok(page.into())
    }

    pub async fn fetch_trending(&self) -> Result<AndroidFeedPage, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let mut page = innertube::trending_feed(&self.http, &cfg, session.as_ref()).await?;
        self.maybe_update_visitor_data(page.visitor_data.take()).await;
        Ok(page.into())
    }

    pub async fn fetch_search_suggestions(
        &self,
        query: String,
    ) -> Result<Vec<AndroidSearchSuggestion>, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let list =
            innertube::search_suggestions(&self.http, &query, &cfg, session.as_ref()).await?;
        Ok(list.into_iter().map(Into::into).collect())
    }

    pub async fn delete_search_history_item(&self, delete_url: String) -> Result<(), YtError> {
        let (cfg, session) = self.ensure_config().await;
        if let Some(sess) = session.as_ref() {
            innertube::delete_search_history_item(&self.http, &delete_url, &cfg, sess).await?;
        }
        Ok(())
    }

    pub async fn search(
        &self,
        query: String,
        filter: AndroidSearchFilter,
        continuation: Option<String>,
    ) -> Result<AndroidSearchPage, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let sf: SearchFilter = filter.into();
        let params = innertube::encode_search_params(sf);
        let mut page = innertube::search(
            &self.http,
            &query,
            params.as_deref(),
            continuation.as_deref(),
            &cfg,
            session.as_ref(),
        )
        .await?;
        self.maybe_update_visitor_data(page.visitor_data.take()).await;
        Ok(page.into())
    }

    pub async fn fetch_subscriptions(
        &self,
        continuation: Option<String>,
    ) -> Result<AndroidFeedPage, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let sess = require_session(&session)?;
        let mut page =
            innertube::subscriptions_feed(&self.http, continuation.as_deref(), &cfg, sess).await?;
        self.maybe_update_visitor_data(page.visitor_data.take()).await;
        Ok(page.into())
    }

    pub async fn fetch_subscribed_channels(&self) -> Result<Vec<AndroidSubscribedChannel>, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let Some(sess) = session.as_ref() else {
            return Ok(Vec::new());
        };
        if let Ok(page) =
            innertube::subscribed_channels(&self.http, None, None, &cfg, sess).await
        {
            if !page.channels.is_empty() {
                return Ok(page.channels.into_iter().map(Into::into).collect());
            }
        }
        let (channels, _) = self.fetch_guide_cached(&cfg, sess).await?;
        Ok(channels.into_iter().map(Into::into).collect())
    }

    pub async fn fetch_channel(
        &self,
        channel_id: String,
        params: Option<String>,
        continuation: Option<String>,
    ) -> Result<AndroidChannelPage, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let (info, mut feed) = innertube::channel_videos(
            &self.http,
            &channel_id,
            params.as_deref(),
            continuation.as_deref(),
            &cfg,
            session.as_ref(),
        )
        .await?;
        self.maybe_update_visitor_data(feed.visitor_data.take()).await;
        Ok(AndroidChannelPage {
            info: info.into(),
            feed: feed.into(),
        })
    }

    pub async fn search_channel(
        &self,
        channel_id: String,
        query: String,
        continuation: Option<String>,
    ) -> Result<AndroidFeedPage, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let mut page = innertube::search_channel(
            &self.http,
            &channel_id,
            &query,
            continuation.as_deref(),
            &cfg,
            session.as_ref(),
        )
        .await?;
        self.maybe_update_visitor_data(page.visitor_data.take()).await;
        Ok(page.into())
    }

    pub async fn fetch_watch(&self, video_id: String) -> Result<AndroidWatchData, YtError> {
        self.fetch_watch_with_pot(video_id, None, None).await
    }

    /// Use only after a VOD media denial. A timeout leaves the normal fallback chain intact.
    pub async fn fetch_producer_vod(&self, video_id: String, height: u32) -> Option<AndroidWatchData> {
        let attempt = async {
            let (cfg, _) = self.ensure_config().await;
            let http = yt_core::proxy::youtube_player_client(&self.http);
            let data = innertube::producer_vod(&http, &video_id, &cfg).await?;
            let ua = innertube::PRODUCER_UA;
            if probe_hls_denial(&self.http, data.hls_url.as_deref()?, height, ua).await != Some(false) {
                return None;
            }
            let result = self.enrich_and_wrap_watch(
                &video_id, data, ua.to_owned(), "InnerTube (iOS Producer)".to_owned(),
            ).await;
            (!result.video_formats.is_empty()).then_some(result)
        };
        tokio::time::timeout(std::time::Duration::from_secs(4), attempt).await.ok().flatten()
    }

    pub async fn fetch_watch_with_pot(
        &self,
        video_id: String,
        player_pot: Option<String>,
        stream_pot: Option<String>,
    ) -> Result<AndroidWatchData, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let sess_ref = session.as_ref();
        let pot = match (player_pot, stream_pot) {
            (Some(p), Some(s)) if !p.is_empty() && !s.is_empty() => Some(PoTokens {
                player: p,
                stream: s,
            }),
            _ => None,
        };

        // Prefer IPv4 for YouTube InnerTube player requests (matches desktop) so dual-stack ISPs
        // with throttled/bot-flagged IPv6 ranges get clean IPv4-signed streams.
        let yt_http = yt_core::proxy::youtube_player_client(&self.http);
        let used_v4 = !yt_core::proxy::ipv4_disabled();
        let mut watch_res =
            innertube::watch_with_pot(&yt_http, &video_id, &cfg, sess_ref, pot.as_ref()).await;
        if let Err(ref e) = watch_res {
            if is_transient_net_error(e) {
                if used_v4 {
                    log::warn!("IPv4 YouTube player request failed; retrying with dual-stack HTTP");
                    let fallback_res =
                        innertube::watch_with_pot(&self.http, &video_id, &cfg, sess_ref, pot.as_ref())
                            .await;
                    if fallback_res.is_ok() {
                        // Only cool down IPv4 when dual-stack actually succeeds (avoid permanent disable when offline).
                        yt_core::proxy::mark_ipv4_connect_failed();
                    }
                    watch_res = fallback_res;
                } else if let Some(fresh) = build_fresh_player_http(true)
                    .or_else(|| build_fresh_player_http(false))
                {
                    log::warn!("YouTube player request timed out/failed on pooled HTTP; retrying on fresh socket");
                    let fresh_res =
                        innertube::watch_with_pot(&fresh, &video_id, &cfg, sess_ref, pot.as_ref())
                            .await;
                    if fresh_res.is_ok() {
                        yt_core::proxy::clear_ipv4_cooldown();
                    }
                    watch_res = fresh_res;
                }
            }
        }
        let (data, client) = watch_res?;
        let ua = match client {
            PlayerClient::VisionOs => innertube::VISIONOS_UA.to_owned(),
            PlayerClient::AndroidVr => {
                "com.google.android.apps.youtube.vr.pico/1.73.21 (Linux; U; Android 10; A8110 Build/QKQ1) gzip".to_owned()
            }
            PlayerClient::Ios => {
                "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)"
                    .to_owned()
            }
        };
        let label = client.label().to_owned();
        Ok(self.enrich_and_wrap_watch(&video_id, data, ua, label).await)
    }

    /// Check the selected VOD playlists and first media segments on recovery.
    /// As with direct tracks, only a confirmed denial rules out a source.
    pub async fn hls_media_denied(&self, url: String, height: u32, user_agent: String) -> bool {
        let check = probe_hls_denial(&self.http, &url, height, &user_agent);
        matches!(tokio::time::timeout(Duration::from_secs(2), check).await, Ok(Some(true)))
    }

    /// Match the proxy's range modes. A timeout or an uncertain response must
    /// not discard a potentially usable track.
    pub async fn direct_media_denied(
        &self,
        video: String,
        size: u64,
        audio: Option<String>,
        user_agent: String,
    ) -> bool {
        let probe = |url: String, size: u64| {
            let ua = &user_agent;
            async move {
                if !url.starts_with("https://") || url.contains("range=")
                    || url.contains(".m3u8") || url.contains("/manifest/")
                {
                    return false;
                }
                let http = yt_core::proxy::client_for_url(&self.http, &url);
                // Match the real proxy block on both tracks. Only read headers.
                let size = size.max(yt_core::proxy::extract_clen_from_url(&url));
                let (start, end) = yt_core::proxy::block_range(2, size);
                let range = if start < size {
                    format!("{start}-{end}")
                } else {
                    format!("0-{}", if size == 0 { 1023 } else { (size - 1).min(1023) })
                };
                let sep = if url.contains('?') { '&' } else { '?' };
                let query = format!("{url}{sep}range={range}");
                let alt = if ua == innertube::VISIONOS_UA {
                    innertube::WEB_UA
                } else {
                    innertube::VISIONOS_UA
                };
                for (uri, agent, header) in [
                    (query.as_str(), ua.as_str(), false),
                    (url.as_str(), ua.as_str(), true),
                    (url.as_str(), alt, true),
                ] {
                    let mut req = http.get(uri).header("User-Agent", agent);
                    if header {
                        req = req.header("Range", format!("bytes={range}"));
                    }
                    if !matches!(req.send().await, Ok(r) if r.status() == reqwest::StatusCode::FORBIDDEN) {
                        return false;
                    }
                }
                true
            }
        };
        let check = async {
            let (v, a) = tokio::join!(probe(video, size), probe(audio.unwrap_or_default(), 0));
            v || a
        };
        tokio::time::timeout(Duration::from_secs(2), check).await.unwrap_or(false)
    }

    /// Wraps a progressive/adaptive `googlevideo.com` URL in the local chunked `&range=a-b`
    /// `StreamProxy` (4 parallel workers, IP-family matched) to bypass YouTube single-socket
    /// throttling, matching Desktop playback performance.
    pub async fn proxy_stream_url(
        &self,
        raw_url: String,
        content_length: u64,
        user_agent: String,
        prefetch_blocks: u32,
    ) -> String {
        if raw_url.is_empty()
            || raw_url.starts_with("http://127.0.0.1:")
            || raw_url.contains(".m3u8")
            || raw_url.contains("/manifest/hls")
            || raw_url.contains("range=")
        {
            return raw_url;
        }
        let effective_len = if content_length > 0 {
            content_length
        } else {
            yt_core::proxy::extract_clen_from_url(&raw_url)
        };
        if effective_len == 0 {
            return raw_url;
        }
        let Some(proxy) = self.ensure_proxy().await else {
            return raw_url;
        };
        if prefetch_blocks > 0 {
            proxy.register_prefetch_blocks_with_ua(
                &raw_url,
                effective_len,
                &user_agent,
                prefetch_blocks as usize,
            )
        } else {
            proxy.register_with_ua(&raw_url, effective_len, &user_agent)
        }
    }

    /// Wraps an HLS master playlist URL in `StreamProxy` so ExoPlayer receives a trimmed
    /// single-variant manifest (1 video variant <= `max_height` + 1 matching original audio
    /// rendition) with native A/V timestamp sync and zero 30-variant probing delay.
    pub async fn proxy_hls_url(&self, raw_url: String, max_height: u32, is_live: bool) -> String {
        if raw_url.is_empty() || raw_url.starts_with("http://127.0.0.1:") {
            return raw_url;
        }
        let Some(proxy) = self.ensure_proxy().await else {
            return raw_url;
        };
        proxy.register_hls(&raw_url, max_height, is_live)
    }

    /// Preloads an upcoming VOD Short's HLS master playlist, selected variant playlists, init map,
    /// and opening segment into bounded RAM cache for instant Shorts transitions.
    pub async fn prefetch_hls_short(&self, hls_url: String, max_height: u32) {
        if hls_url.is_empty() {
            return;
        }
        if let Some(proxy) = self.ensure_proxy().await {
            proxy.prefetch_hls_short(&hls_url, max_height);
        }
    }

    /// Cancels idle `StreamProxy` sessions not referenced by `keep_urls` to keep RAM low.
    pub async fn cancel_idle_proxy_sessions(&self, keep_urls: Vec<String>) {
        if let Some(Some(proxy)) = self.proxy.get() {
            let refs: Vec<&str> = keep_urls.iter().map(String::as_str).collect();
            proxy.cancel_idle_sessions_except(&refs);
        }
    }

    pub async fn load_related_chip(
        &self,
        video_id: String,
        mode: AndroidUpNextFilterMode,
        continuation: Option<String>,
        channel_name: String,
        video_title: String,
    ) -> Result<AndroidRelatedPage, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let mut items = Vec::new();
        let mut next_continuation = None;
        if let Some(tok) = continuation.as_deref() {
            if let Ok((list, next_cont)) =
                innertube::fetch_next_chip(&self.http, &video_id, tok, &cfg, session.as_ref())
                    .await
            {
                items = list;
                next_continuation = next_cont;
            }
        }
        if items.is_empty() {
            let base_related = self
                .last_watch_related
                .read()
                .await
                .get(&video_id)
                .cloned()
                .unwrap_or_default();
            let mut home_fallback = self.last_home_items.read().await.clone();
            if home_fallback.is_empty() && mode == AndroidUpNextFilterMode::ForYou {
                if let Ok(page) =
                    innertube::home_feed(&self.http, None, None, &cfg, session.as_ref()).await
                {
                    if !page.items.is_empty() {
                        self.remember_home(session.as_ref(), &page.items).await;
                        home_fallback = page.items;
                    }
                }
            }
            items = innertube::resolve_related_chip_fallback(
                &self.http,
                &cfg,
                session.as_ref(),
                &video_id,
                mode.into(),
                &channel_name,
                &video_title,
                &base_related,
                &home_fallback,
            )
            .await;
        }
        if mode == AndroidUpNextFilterMode::Related {
            innertube::rank_related(&mut items, &video_title, &channel_name);
        }
        Ok(AndroidRelatedPage {
            items: items.into_iter().map(Into::into).collect(),
            continuation: next_continuation,
        })
    }

    pub async fn load_more_related(
        &self,
        video_id: String,
        continuation: String,
    ) -> Result<AndroidRelatedPage, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let (items, continuation) = innertube::fetch_next_chip(
            &self.http,
            &video_id,
            &continuation,
            &cfg,
            session.as_ref(),
        )
        .await?;
        Ok(AndroidRelatedPage {
            items: items.into_iter().map(Into::into).collect(),
            continuation,
        })
    }

    pub async fn fetch_comments(&self, token: String) -> Result<AndroidCommentPage, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let page = innertube::fetch_comments(&self.http, &token, &cfg, session.as_ref()).await?;
        Ok(page.into())
    }

    pub async fn fetch_comment_replies(&self, token: String) -> Result<AndroidCommentPage, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let page = innertube::fetch_comments(&self.http, &token, &cfg, session.as_ref()).await?;
        Ok(page.into())
    }

    pub async fn create_comment(
        &self,
        text: String,
        create_params: String,
    ) -> Result<(), YtError> {
        let (cfg, session) = self.ensure_config().await;
        let sess = require_session(&session)?;
        innertube::create_comment(&self.http, &text, &create_params, &cfg, sess).await?;
        Ok(())
    }

    pub async fn create_comment_reply(
        &self,
        text: String,
        reply_params: String,
    ) -> Result<(), YtError> {
        let (cfg, session) = self.ensure_config().await;
        let sess = require_session(&session)?;
        innertube::create_comment_reply(&self.http, &text, &reply_params, &cfg, sess).await?;
        Ok(())
    }

    pub async fn perform_comment_action(&self, action_params: String) -> Result<(), YtError> {
        let (cfg, session) = self.ensure_config().await;
        let sess = require_session(&session)?;
        innertube::perform_comment_action(&self.http, &action_params, &cfg, sess).await?;
        Ok(())
    }

    pub async fn set_like(&self, video_id: String, like: bool) -> Result<(), YtError> {
        let (cfg, session) = self.ensure_config().await;
        let sess = require_session(&session)?;
        innertube::set_like(&self.http, &video_id, like, &cfg, sess).await?;
        Ok(())
    }

    pub async fn set_dislike(&self, video_id: String, dislike: bool) -> Result<(), YtError> {
        let (cfg, session) = self.ensure_config().await;
        let sess = require_session(&session)?;
        innertube::set_dislike(&self.http, &video_id, dislike, &cfg, sess).await?;
        Ok(())
    }

    pub async fn set_subscribe(&self, channel_id: String, subscribe: bool) -> Result<(), YtError> {
        let (cfg, session) = self.ensure_config().await;
        let sess = require_session(&session)?;
        innertube::set_subscribe(&self.http, &channel_id, subscribe, &cfg, sess).await?;
        *self.guide_cache.write().await = None;
        Ok(())
    }

    pub async fn modify_channel_notification(&self, params: String) -> Result<(), YtError> {
        let (cfg, session) = self.ensure_config().await;
        let sess = require_session(&session)?;
        innertube::modify_channel_notification_preference(&self.http, &params, &cfg, sess).await?;
        Ok(())
    }

    pub async fn set_watch_later(&self, video_id: String, add: bool) -> Result<(), YtError> {
        let (cfg, session) = self.ensure_config().await;
        let sess = require_session(&session)?;
        innertube::set_watch_later(&self.http, &video_id, add, &cfg, sess).await?;
        Ok(())
    }

    pub async fn get_add_to_playlist(
        &self,
        video_id: String,
    ) -> Result<Vec<AndroidPlaylistOption>, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let sess = require_session(&session)?;
        let list = innertube::get_add_to_playlist(&self.http, &video_id, &cfg, sess).await?;
        Ok(list.into_iter().map(Into::into).collect())
    }

    pub async fn edit_playlist_video(
        &self,
        playlist_id: String,
        video_id: String,
        add: bool,
    ) -> Result<(), YtError> {
        let (cfg, session) = self.ensure_config().await;
        let sess = require_session(&session)?;
        innertube::edit_playlist(&self.http, &playlist_id, &video_id, add, &cfg, sess).await?;
        Ok(())
    }

    pub async fn remove_playlist_item(
        &self,
        playlist_id: String,
        video_id: String,
        set_video_id: Option<String>,
    ) -> Result<(), YtError> {
        let (cfg, session) = self.ensure_config().await;
        let sess = require_session(&session)?;
        innertube::remove_playlist_item(
            &self.http,
            &playlist_id,
            &video_id,
            set_video_id.as_deref(),
            &cfg,
            sess,
        )
        .await?;
        Ok(())
    }

    pub async fn create_playlist(
        &self,
        title: String,
        description: Option<String>,
        privacy: AndroidPlaylistPrivacy,
        video_ids: Vec<String>,
    ) -> Result<(), YtError> {
        let (cfg, session) = self.ensure_config().await;
        let sess = require_session(&session)?;
        innertube::create_playlist(
            &self.http,
            &title,
            description.as_deref(),
            privacy.into(),
            &video_ids,
            &cfg,
            sess,
        )
        .await?;
        *self.guide_cache.write().await = None;
        Ok(())
    }

    pub async fn delete_playlist(&self, playlist_id: String) -> Result<(), YtError> {
        let (cfg, session) = self.ensure_config().await;
        let sess = require_session(&session)?;
        innertube::delete_playlist(&self.http, &playlist_id, &cfg, sess).await?;
        *self.guide_cache.write().await = None;
        Ok(())
    }

    pub async fn send_feedback(&self, token: String) -> Result<(), YtError> {
        let (cfg, session) = self.ensure_config().await;
        let sess = require_session(&session)?;
        innertube::send_feedback(&self.http, &token, &cfg, sess).await?;
        Ok(())
    }

    pub async fn fetch_history(
        &self,
        query: Option<String>,
        continuation: Option<String>,
    ) -> Result<AndroidHistoryPage, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let sess = require_session(&session)?;
        let (mut feed, feedback_tokens, meta) = innertube::history_feed(
            &self.http,
            query.as_deref(),
            continuation.as_deref(),
            &cfg,
            sess,
        )
        .await?;
        self.maybe_update_visitor_data(feed.visitor_data.take()).await;
        Ok(AndroidHistoryPage::from_parts(feed, feedback_tokens, meta))
    }

    pub async fn fetch_playlists(&self) -> Result<Vec<AndroidPlaylistSummary>, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let sess = require_session(&session)?;
        let (_, mut playlists) = self.fetch_guide_cached(&cfg, sess).await?;
        let missing: Vec<String> = playlists
            .iter()
            .filter(|p| p.thumbnail_url.is_none())
            .map(|p| p.browse_id.clone())
            .collect();
        if !missing.is_empty() {
            let thumbs = innertube::fetch_missing_playlist_thumbs(&self.http, missing, &cfg, sess).await;
            for p in &mut playlists {
                if p.thumbnail_url.is_none() {
                    let key = p.browse_id.strip_prefix("VL").unwrap_or(&p.browse_id);
                    if let Some(t) = thumbs.get(key) {
                        p.thumbnail_url = Some(t.clone());
                    }
                }
            }
        }
        Ok(playlists.into_iter().map(Into::into).collect())
    }

    pub async fn fetch_playlist(
        &self,
        browse_id: String,
        continuation: Option<String>,
    ) -> Result<AndroidPlaylistPage, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let (meta, mut feed) = innertube::playlist_feed(
            &self.http,
            &browse_id,
            continuation.as_deref(),
            &cfg,
            session.as_ref(),
        )
        .await?;
        self.maybe_update_visitor_data(feed.visitor_data.take()).await;
        Ok(AndroidPlaylistPage::from_parts(meta, feed))
    }

    pub async fn fetch_mix_queue(
        &self,
        playlist_id: String,
        video_id: Option<String>,
        continuation: Option<String>,
    ) -> Result<AndroidMixPage, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let (title, items, next_cont) = innertube::mix_queue(
            &self.http,
            &playlist_id,
            video_id.as_deref(),
            continuation.as_deref(),
            &cfg,
            session.as_ref(),
        )
        .await?;
        Ok(AndroidMixPage {
            title,
            items: items.into_iter().map(Into::into).collect(),
            continuation: next_cont,
        })
    }

    pub async fn fetch_notifications(&self) -> Result<AndroidNotificationsPage, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let sess = require_session(&session)?;
        // Always fetch native bell notifications and the subscriptions feed in parallel:
        // YouTube's bell inbox can return >= 8 items exclusively from channel memberships
        // while omitting regular uploads from channels with Personalized bell settings.
        let (menu_res, sub_res, guide_res) = tokio::join!(
            innertube::fetch_notifications_menu(&self.http, &cfg, sess),
            innertube::subscriptions_feed(&self.http, None, &cfg, sess),
            self.fetch_guide_cached(&cfg, sess),
        );
        let (native_items, native_unseen, native_seen_token) = match menu_res {
            Ok(v) => v,
            Err(_) => (Vec::new(), 0, None),
        };
        match sub_res {
            Ok(page) => {
                let guide = guide_res.map(|(ch, _)| ch).unwrap_or_default();
                let seed = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(1, |d| d.as_nanos() as u64);
                let empty_av = HashMap::new();
                let (mut sub_notifs, sub_unseen) = innertube::build_subscription_notifications(
                    &page.items,
                    &guide,
                    &[],
                    &empty_av,
                    seed,
                );
                let missing_cids: Vec<String> = sub_notifs
                    .iter()
                    .filter(|n| n.channel_avatar_url.is_none())
                    .filter_map(|n| n.channel_id.clone())
                    .collect();
                if !missing_cids.is_empty() {
                    let fetched = innertube::fetch_channel_avatars(
                        &self.http,
                        missing_cids,
                        &cfg,
                        Some(sess),
                    )
                    .await;
                    if !fetched.is_empty() {
                        for n in &mut sub_notifs {
                            if n.channel_avatar_url.is_none() {
                                if let Some(cid) = &n.channel_id {
                                    if let Some(av) = fetched.get(cid) {
                                        n.channel_avatar_url = Some(av.clone());
                                    }
                                }
                            }
                        }
                    }
                }
                let merged = innertube::merge_and_sort_notifications(native_items, sub_notifs);
                Ok(AndroidNotificationsPage {
                    items: merged.into_iter().map(Into::into).collect(),
                    unseen_count: if native_unseen > 0 {
                        native_unseen
                    } else {
                        sub_unseen
                    },
                    seen_token: native_seen_token,
                })
            }
            Err(sub_err) => {
                if !native_items.is_empty() {
                    let sorted = innertube::merge_and_sort_notifications(native_items, Vec::new());
                    Ok(AndroidNotificationsPage {
                        items: sorted.into_iter().map(Into::into).collect(),
                        unseen_count: native_unseen,
                        seen_token: native_seen_token,
                    })
                } else {
                    Err(sub_err.into())
                }
            }
        }
    }

    pub async fn fetch_unseen_notification_count(&self) -> Result<u32, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let Some(sess) = session.as_ref() else {
            return Ok(0);
        };
        Ok(innertube::fetch_unseen_notification_count(&self.http, &cfg, sess)
            .await
            .unwrap_or(0))
    }

    pub async fn mark_notifications_seen(&self, seen_token: String) -> Result<(), YtError> {
        let (cfg, session) = self.ensure_config().await;
        let sess = require_session(&session)?;
        innertube::mark_notifications_seen(&self.http, &seen_token, &cfg, sess).await?;
        Ok(())
    }

    pub async fn report_play(
        &self,
        video_id: String,
    ) -> Result<Option<AndroidWatchtimeHandle>, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let Some(sess) = session.as_ref() else {
            return Ok(None);
        };
        let sts = innertube::fetch_signature_timestamp(&self.http, &self.data_dir).await;
        match innertube::report_play(&self.http, &video_id, &cfg, sess, sts).await {
            Ok(handle) => Ok(Some(handle.into())),
            Err(_) => Ok(None),
        }
    }

    pub async fn report_watchtime(
        &self,
        handle: AndroidWatchtimeHandle,
        from_secs: f64,
        to_secs: f64,
        elapsed_secs: f64,
        is_final: bool,
    ) -> Result<(), YtError> {
        let session = self.session.read().await.clone();
        let Some(sess) = session.as_ref() else {
            return Ok(());
        };
        let h: innertube::WatchtimeHandle = handle.into();
        let _ = innertube::report_watchtime(
            &self.http,
            &h,
            sess,
            from_secs,
            to_secs,
            elapsed_secs,
            is_final,
        )
        .await;
        Ok(())
    }

    pub async fn fetch_shorts_feed(
        &self,
        mode: AndroidShortsFeedMode,
    ) -> Result<AndroidShortsPage, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let (items, continuation) =
            innertube::shorts_feed(&self.http, &cfg, session.as_ref(), mode.into()).await?;
        Ok(AndroidShortsPage {
            items: items.into_iter().map(Into::into).collect(),
            continuation,
        })
    }

    pub async fn fetch_shorts_sequence(
        &self,
        seed_video_id: Option<String>,
        continuation: Option<String>,
    ) -> Result<AndroidShortsPage, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let (items, next_cont) = innertube::fetch_shorts_sequence(
            &self.http,
            seed_video_id.as_deref(),
            continuation.as_deref(),
            &cfg,
            session.as_ref(),
        )
        .await?;
        Ok(AndroidShortsPage {
            items: items.into_iter().map(Into::into).collect(),
            continuation: next_cont,
        })
    }

    pub async fn fetch_transcript(
        &self,
        transcript_params: Option<String>,
        fallback_vtt_url: Option<String>,
    ) -> Result<Vec<AndroidTranscriptCue>, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let cues = innertube::fetch_transcript(
            &self.http,
            transcript_params.as_deref(),
            fallback_vtt_url.as_deref(),
            &cfg,
            session.as_ref(),
        )
        .await?;
        Ok(cues.into_iter().map(Into::into).collect())
    }

    pub async fn botguard_fetch_challenge(&self) -> Result<String, YtError> {
        Ok(botguard::fetch_challenge(&self.http, None).await?)
    }

    pub async fn botguard_generate_integrity_token(
        &self,
        bg_response: String,
    ) -> Result<AndroidIntegrityToken, YtError> {
        let (u8_expr, ttl_secs) =
            botguard::generate_integrity_token(&self.http, &bg_response, None).await?;
        Ok(AndroidIntegrityToken { u8_expr, ttl_secs })
    }

    pub async fn is_tv_linked(&self) -> bool {
        self.tv_auth.read().await.is_some()
    }

    pub async fn unlink_tv(&self) {
        *self.tv_auth.write().await = None;
        TvAuth::clear(&self.data_dir);
    }

    pub async fn start_tv_link(&self) -> Result<AndroidTvDeviceCode, YtError> {
        let dc = yt_core::auth::start_tv_device_login(&self.http).await?;
        Ok(dc.into())
    }

    pub async fn poll_tv_link(&self, dc: AndroidTvDeviceCode) -> Result<AndroidTvPollStatus, YtError> {
        let core_dc = TvDeviceCode {
            device_code: dc.device_code,
            user_code: dc.user_code,
            activate_url: dc.activate_url,
            interval_secs: dc.interval_secs,
            expires_in_secs: dc.expires_in_secs,
        };
        match yt_core::auth::poll_tv_device_login(&self.http, &core_dc).await? {
            TvPollResult::Pending => Ok(AndroidTvPollStatus::Pending),
            TvPollResult::SlowDown => Ok(AndroidTvPollStatus::SlowDown),
            TvPollResult::Approved(auth) => {
                auth.save(&self.data_dir);
                *self.tv_auth.write().await = Some(auth);
                Ok(AndroidTvPollStatus::Approved)
            }
        }
    }

    pub async fn prepare_tv_watch(
        &self,
        video_id: String,
        cached_player_id: Option<String>,
    ) -> Result<AndroidTvWatchPrep, YtError> {
        self.prepare_solved_watch(video_id, None, cached_player_id)
            .await
    }

    pub async fn prepare_web_watch(
        &self,
        video_id: String,
        player_pot: String,
        stream_pot: String,
        cached_player_id: Option<String>,
    ) -> Result<AndroidTvWatchPrep, YtError> {
        self.prepare_solved_watch(
            video_id,
            Some((player_pot, stream_pot)),
            cached_player_id,
        )
        .await
    }

    pub async fn finalize_tv_watch(
        &self,
        challenge_id: String,
        n_solved: HashMap<String, String>,
        sig_solved: HashMap<String, String>,
    ) -> Result<AndroidWatchData, YtError> {
        let mut entry = self
            .pending_tv_watches
            .write()
            .await
            .remove(&challenge_id)
            .ok_or_else(|| YtError::Api {
                detail: "Watch challenge expired or not found".to_owned(),
            })?;
        let challenges = collect_streaming_challenges(&entry.player_json["streamingData"]);
        apply_solved_streaming_challenges(
            &mut entry.player_json["streamingData"],
            challenges,
            &n_solved,
            &sig_solved,
            entry.stream_pot.as_deref(),
        );
        let mut data = innertube::build_watch_data(&entry.video_id, entry.player_json, entry.next_json);
        if let Some(dvr) = data.live_dvr.as_mut() {
            dvr.user_agent = entry.user_agent.clone();
            if let Some(pot) = entry.stream_pot.as_deref() {
                dvr.append_pot_param(pot);
            }
        }
        if data.video_formats.is_empty() && data.hls_url.is_none() && data.live_dvr.is_none() {
            return Err(YtError::Api {
                detail: format!("{} returned no playable streams after challenge solve", entry.label),
            });
        }
        Ok(self
            .enrich_and_wrap_watch(
                &entry.video_id,
                data,
                entry.user_agent,
                entry.label,
            )
            .await)
    }

    pub async fn refresh_live_chat(&self, video_id: String) -> Result<AndroidLiveChatPage, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let page =
            innertube::refresh_live_chat(&self.http, &video_id, &cfg, session.as_ref()).await?;
        Ok(page.into())
    }

    pub async fn fetch_live_chat(
        &self,
        continuation: String,
        player_offset_ms: Option<u64>,
    ) -> Result<AndroidLiveChatPage, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let page = innertube::fetch_live_chat(
            &self.http,
            &continuation,
            player_offset_ms,
            &cfg,
            session.as_ref(),
        )
        .await?;
        Ok(page.into())
    }

    pub async fn send_live_chat_message(
        &self,
        params: String,
        message: String,
        emotes: Vec<AndroidLiveChatEmote>,
    ) -> Result<(), YtError> {
        let (cfg, session) = self.ensure_config().await;
        let sess = require_session(&session)?;
        let core_emotes: Vec<LiveChatEmote> = emotes.into_iter().map(Into::into).collect();
        innertube::send_live_chat_message(
            &self.http,
            &params,
            &message,
            &core_emotes,
            &cfg,
            sess,
        )
        .await?;
        Ok(())
    }

    pub async fn vote_live_chat_poll(
        &self,
        endpoint: String,
        payload_json: String,
    ) -> Result<Option<AndroidLiveChatPollAction>, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let sess = require_session(&session)?;
        let payload: Value = serde_json::from_str(&payload_json).map_err(|e| YtError::Api {
            detail: format!("Invalid poll payload JSON: {e}"),
        })?;
        let action =
            innertube::vote_live_chat_poll(&self.http, &endpoint, payload, &cfg, sess).await?;
        Ok(action.map(Into::into))
    }

    pub async fn fetch_sponsor_segments(&self, video_id: String) -> Vec<AndroidSponsorSegment> {
        self.fetch_sponsor_segments_checked(video_id)
            .await
            .unwrap_or_default()
    }

    pub async fn fetch_sponsor_segments_checked(
        &self,
        video_id: String,
    ) -> Result<Vec<AndroidSponsorSegment>, YtError> {
        let v4 = yt_core::proxy::youtube_player_client(&self.http);
        let used_v4 = !yt_core::proxy::ipv4_disabled();
        let res = match yt_core::sponsorblock::fetch_segments(&v4, &video_id).await {
            Ok(segs) => Ok(segs),
            Err(e4) => {
                if !used_v4 {
                    Err(e4)
                } else {
                    yt_core::sponsorblock::fetch_segments(&self.http, &video_id).await
                }
            }
        };
        res.map(|segs| segs.into_iter().map(Into::into).collect())
            .map_err(|e| YtError::Api {
                detail: format!("SponsorBlock fetch failed: {e:#}"),
            })
    }

    pub async fn fetch_dearrow(&self, video_id: String) -> Option<AndroidDeArrowBranding> {
        let v4 = yt_core::proxy::youtube_player_client(&self.http);
        let used_v4 = !yt_core::proxy::ipv4_disabled();
        match yt_core::sponsorblock::fetch_dearrow(&v4, &video_id).await {
            Ok(b) => b.map(Into::into),
            Err(_) if used_v4 => {
                yt_core::sponsorblock::fetch_dearrow(&self.http, &video_id)
                    .await
                    .ok()
                    .flatten()
                    .map(Into::into)
            }
            Err(_) => None,
        }
    }

    pub async fn fetch_dislikes(&self, video_id: String) -> Option<String> {
        let v4 = yt_core::proxy::youtube_player_client(&self.http);
        let used_v4 = !yt_core::proxy::ipv4_disabled();
        let res = tokio::time::timeout(
            Duration::from_secs(3),
            yt_core::sponsorblock::fetch_dislikes_count(&v4, &video_id),
        )
        .await
        .ok()
        .flatten();
        if res.is_some() || !used_v4 {
            return res;
        }
        tokio::time::timeout(
            Duration::from_secs(3),
            yt_core::sponsorblock::fetch_dislikes_count(&self.http, &video_id),
        )
        .await
        .ok()
        .flatten()
    }

    pub fn append_android_log(&self, level: String, tag: String, message: String) {
        app_log::append_line(&level, &tag, &message);
    }

    pub async fn read_recent_app_logs(&self, max_lines: u32) -> String {
        let dir = self.data_dir.clone();
        tokio::task::spawn_blocking(move || app_log::read_recent_lines(&dir, max_lines as usize))
            .await
            .unwrap_or_default()
    }

    pub async fn clear_app_logs(&self) {
        let dir = self.data_dir.clone();
        let _ = tokio::task::spawn_blocking(move || app_log::clear_logs(&dir)).await;
    }

    pub async fn get_log_file_size(&self) -> u64 {
        let dir = self.data_dir.clone();
        tokio::task::spawn_blocking(move || app_log::log_files_bytes(&dir))
            .await
            .unwrap_or(0)
    }

    pub async fn get_web_config_summary(&self) -> String {
        let cfg = self.cfg.read().await;
        let vd_ok = cfg.visitor_data.as_deref().is_some_and(|s| !s.is_empty());
        format!("ver={} gl={} vd={}", cfg.client_version, cfg.gl, vd_ok)
    }

    pub async fn ping_sponsorblock_ms(&self) -> Option<u64> {
        let v4 = yt_core::proxy::youtube_player_client(&self.http);
        let used_v4 = !yt_core::proxy::ipv4_disabled();
        if let Ok(ms) = yt_core::sponsorblock::ping_sponsorblock(&v4).await {
            return Some(ms as u64);
        }
        if used_v4 {
            if let Ok(ms) = yt_core::sponsorblock::ping_sponsorblock(&self.http).await {
                return Some(ms as u64);
            }
        }
        None
    }

    pub async fn analyze_ai_cuts(
        &self,
        video_id: String,
        video_title: String,
        video_duration_secs: f64,
        cues: Vec<AndroidTranscriptCue>,
        config: AndroidAiCutConfig,
        force_refresh: bool,
    ) -> Result<AndroidAiCutAnalysisResult, YtError> {
        let core_cues: Vec<yt_core::model::TranscriptCue> =
            cues.into_iter().map(Into::into).collect();
        let core_cfg: yt_core::ai_cut::AiCutConfig = config.into();
        let (segments, _keep_spans, model_used, from_cache) =
            yt_core::ai_cut::analyze_transcript_for_cuts(
            &self.http,
            &self.data_dir,
            &core_cfg,
            &video_id,
            &video_title,
            video_duration_secs,
            &core_cues,
            force_refresh,
        )
        .await?;
        Ok(AndroidAiCutAnalysisResult {
            segments: segments
                .into_iter()
                .map(|s| AndroidCutSegment {
                    start_secs: s.start,
                    end_secs: s.end,
                    is_fade_cut: true,
                    is_ai: true,
                    reason: s.reason,
                    enabled: s.enabled,
                    boost_speed: 1.0,
                })
                .collect(),
            model_used,
            from_cache,
        })
    }

    pub async fn fetch_ai_models(&self, config: AndroidAiCutConfig) -> Result<Vec<String>, YtError> {
        let core_cfg: yt_core::ai_cut::AiCutConfig = config.into();
        Ok(yt_core::ai_cut::fetch_available_models(&self.http, &core_cfg).await?)
    }
}

#[uniffi::export]
pub fn build_silence_cuts(
    cues: Vec<AndroidTranscriptCue>,
    config: AndroidAutoCutConfig,
    duration_secs: f64,
) -> Vec<AndroidCutSegment> {
    silence_cuts_from_cues(cues, config, duration_secs)
}

#[uniffi::export]
pub fn botguard_bridge_js() -> String {
    botguard::BOTGUARD_BRIDGE.to_owned()
}

#[uniffi::export]
pub fn botguard_string_to_u8(s: String) -> String {
    botguard::string_to_u8(&s)
}

#[uniffi::export]
pub fn botguard_u8_to_base64url(csv: String) -> Result<String, YtError> {
    Ok(botguard::u8_to_base64url(&csv)?)
}

async fn probe_hls_denial(
    http: &reqwest::Client,
    url: &str,
    height: u32,
    ua: &str,
) -> Option<bool> {
    use yt_core::proxy::{client_for_url, hls_attr, resolve_hls_url, select_hls_master};
    let get = |url: &str| client_for_url(http, url).get(url).header("User-Agent", ua);
    let forbidden = reqwest::StatusCode::FORBIDDEN;
    let probe_segment = |base: String, text: String| async move {
        let path = text.lines().map(str::trim)
            .skip_while(|line| !line.starts_with("#EXTINF:"))
            .find(|line| !line.is_empty() && !line.starts_with('#'))?;
        let res = get(&resolve_hls_url(&base, path)).send().await.ok()?;
        if res.status() == forbidden {
            Some(true)
        } else {
            res.status().is_success().then_some(false)
        }
    };
    let master = get(url).send().await.ok()?;
    if master.status() == forbidden {
        return Some(true);
    }
    let text = master.error_for_status().ok()?.text().await.ok()?;
    if text.contains("#EXTINF:") {
        return probe_segment(url.to_owned(), text).await;
    }
    let selected = select_hls_master(&text, height)?;
    let probe_track = |uri: String| async move {
        let track = resolve_hls_url(url, &uri);
        let res = get(&track).send().await.ok()?;
        if res.status() == forbidden {
            return Some(true);
        }
        probe_segment(track, res.error_for_status().ok()?.text().await.ok()?).await
    };
    let video = selected.lines().map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('#'))?;
    let audio = selected.lines().find(|line| line.starts_with("#EXT-X-MEDIA:"))
        .and_then(|line| hls_attr(line, "URI"));
    if let Some(audio) = audio {
        let (v, a) = tokio::join!(probe_track(video.to_owned()), probe_track(audio));
        match (v, a) {
            (Some(true), _) | (_, Some(true)) => Some(true),
            (Some(false), Some(false)) => Some(false),
            _ => None,
        }
    } else {
        probe_track(video.to_owned()).await
    }
}

fn append_pot_param(url: &str, pot: &str) -> String {
    if pot.is_empty() || url.contains("pot=") {
        return url.to_owned();
    }
    let sep = if url.contains('?') { '&' } else { '?' };
    format!("{url}{sep}pot={pot}")
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn web_config_cache_path(dir: &std::path::Path) -> PathBuf {
    dir.join("web_config_cache.json")
}

fn load_cached_web_config(dir: &std::path::Path, has_session: bool) -> Option<WebConfig> {
    const MAX_AGE_SECS: u64 = 24 * 60 * 60;
    let raw = std::fs::read_to_string(web_config_cache_path(dir)).ok()?;
    let v: Value = serde_json::from_str(&raw).ok()?;
    if v.get("has_session")?.as_bool()? != has_session {
        return None;
    }
    let saved_at = v.get("saved_at")?.as_u64()?;
    if now_unix_secs().saturating_sub(saved_at) > MAX_AGE_SECS {
        return None;
    }
    let client_version = v
        .get("client_version")
        .and_then(|s| s.as_str())
        .filter(|s| !s.is_empty())?
        .to_owned();
    let gl = v
        .get("gl")
        .and_then(|s| s.as_str())
        .filter(|s| s.len() == 2)
        .unwrap_or("US")
        .to_owned();
    let opt_str = |key: &str| {
        v.get(key)
            .and_then(|s| s.as_str())
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
    };
    Some(WebConfig {
        client_version,
        visitor_data: opt_str("visitor_data"),
        gl,
        delegated_session_id: opt_str("delegated_session_id"),
        datasync_id: opt_str("datasync_id"),
    })
}

fn save_cached_web_config(dir: &std::path::Path, cfg: &WebConfig, has_session: bool) {
    let payload = serde_json::json!({
        "saved_at": now_unix_secs(),
        "has_session": has_session,
        "client_version": cfg.client_version,
        "visitor_data": cfg.visitor_data,
        "gl": cfg.gl,
        "delegated_session_id": cfg.delegated_session_id,
        "datasync_id": cfg.datasync_id,
    });
    if let Ok(text) = serde_json::to_string(&payload) {
        let _ = std::fs::write(web_config_cache_path(dir), text);
    }
}

fn is_transient_net_error(err: &anyhow::Error) -> bool {
    if err.chain().any(|c| {
        c.downcast_ref::<reqwest::Error>()
            .is_some_and(|re| re.is_connect() || re.is_timeout())
    }) {
        return true;
    }
    let msg = format!("{err:#}").to_ascii_lowercase();
    msg.contains("timed out") || msg.contains("timeout") || msg.contains("connection reset")
}

fn build_fresh_player_http(ipv4_only: bool) -> Option<reqwest::Client> {
    let mut b = reqwest::Client::builder()
        .user_agent(innertube::WEB_UA)
        .connect_timeout(Duration::from_secs(6))
        .timeout(Duration::from_secs(14))
        .pool_max_idle_per_host(0);
    if ipv4_only {
        b = b.local_address(std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED));
    }
    b.build().ok()
}

fn require_session(session: &Option<Session>) -> Result<&Session, YtError> {
    session.as_ref().ok_or_else(|| YtError::Api {
        detail: "Sign in required".to_owned(),
    })
}

impl YtAndroidClient {
    async fn prepare_solved_watch(
        &self,
        video_id: String,
        web_pot: Option<(String, String)>,
        cached_player_id: Option<String>,
    ) -> Result<AndroidTvWatchPrep, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let yt_http = yt_core::proxy::youtube_player_client(&self.http);
        let used_v4 = !yt_core::proxy::ipv4_disabled();
        let (player_id, sts, base_js) = match fetch_tv_player_js_with_cached(
            &yt_http,
            &self.data_dir,
            cached_player_id.as_deref(),
        )
        .await
        {
            Ok(v) => v,
            Err(e) if is_transient_net_error(&e) && used_v4 => {
                fetch_tv_player_js_with_cached(
                    &self.http,
                    &self.data_dir,
                    cached_player_id.as_deref(),
                )
                .await?
            }
            Err(e) => return Err(e.into()),
        };

        let (player_json, next_json, label, ua, stream_pot) =
            if let Some((player_pot, stream_pot)) = web_pot {
                let vd = cfg.visitor_data.as_deref().unwrap_or("");
                let next_fut = innertube::post_web(
                    &self.http,
                    "next",
                    serde_json::json!({ "videoId": video_id }),
                    &cfg,
                    session.as_ref(),
                );
                let player_fut = innertube::player_web_with_ua(
                    &yt_http,
                    &video_id,
                    &cfg,
                    session.as_ref(),
                    vd,
                    sts,
                    Some(&player_pot),
                    innertube::VISIONOS_UA,
                );
                let (next_res, player_res) = tokio::join!(next_fut, player_fut);
                let pjson = player_res?;
                (
                    pjson,
                    next_res.ok(),
                    "InnerTube (WEB+BotGuard)".to_owned(),
                    innertube::VISIONOS_UA.to_owned(),
                    Some(stream_pot).filter(|s| !s.is_empty()),
                )
            } else {
                let tv_bearer = {
                    let mut guard = self.tv_auth.write().await;
                    if let Some(auth) = guard.as_mut() {
                        match auth.valid_access_token(&self.http, &self.data_dir).await {
                            Ok(tok) => Some(tok),
                            Err(e) => {
                                let msg = format!("{e:#}");
                                log::warn!("TV token refresh error: {msg}");
                                if msg.contains("invalid_grant") || msg.contains("unauthorized_client") {
                                    *guard = None;
                                    TvAuth::clear(&self.data_dir);
                                }
                                None
                            }
                        }
                    } else {
                        None
                    }
                };
                let next_fut = innertube::post_web(
                    &self.http,
                    "next",
                    serde_json::json!({ "videoId": video_id }),
                    &cfg,
                    session.as_ref(),
                );
                let vd = if tv_bearer.is_none() {
                    cfg.visitor_data.as_deref().unwrap_or("")
                } else {
                    ""
                };
                let label = if tv_bearer.is_some() {
                    "InnerTube (TV OAuth)".to_owned()
                } else {
                    "InnerTube (TVHTML5)".to_owned()
                };
                let player_fut = innertube::player_tv(
                    &yt_http,
                    &video_id,
                    &cfg,
                    session.as_ref().filter(|_| tv_bearer.is_none()),
                    vd,
                    sts,
                    tv_bearer.as_deref(),
                );
                let (next_res, player_res) = tokio::join!(next_fut, player_fut);
                let pjson = player_res?;
                (
                    pjson,
                    next_res.ok(),
                    label,
                    innertube::TV_UA.to_owned(),
                    None,
                )
            };

        let challenges = collect_streaming_challenges(&player_json["streamingData"]);
        if challenges.ns.is_empty() && challenges.sigs.is_empty() {
            let mut data = innertube::build_watch_data(&video_id, player_json, next_json);
            if let Some(pot) = stream_pot.as_deref() {
                for f in &mut data.video_formats {
                    f.url = append_pot_param(&f.url, pot);
                }
                for a in &mut data.audio_tracks {
                    a.url = append_pot_param(&a.url, pot);
                }
                if let Some(u) = &mut data.audio_url {
                    *u = append_pot_param(u, pot);
                }
                if let Some(u) = &mut data.hls_url {
                    *u = append_pot_param(u, pot);
                }
            }
            if let Some(dvr) = data.live_dvr.as_mut() {
                dvr.user_agent = ua.clone();
                if let Some(pot) = stream_pot.as_deref() {
                    dvr.append_pot_param(pot);
                }
            }
            if data.video_formats.is_empty() && data.hls_url.is_none() && data.live_dvr.is_none() {
                return Err(YtError::Api {
                    detail: format!("{label} returned no playable streams"),
                });
            }
            let wrapped = self.enrich_and_wrap_watch(&video_id, data, ua, label).await;
            return Ok(AndroidTvWatchPrep {
                ready_watch: Some(wrapped),
                challenge_id: String::new(),
                player_id,
                player_js: String::new(),
                solver_lib_js: String::new(),
                solver_core_js: String::new(),
                ns: Vec::new(),
                sigs: Vec::new(),
            });
        }

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(1u128, |d| d.as_nanos());
        let challenge_id = format!("tv_{video_id}_{nanos}");
        let now_secs = now_unix_secs();
        {
            let mut pending = self.pending_tv_watches.write().await;
            if pending.len() >= 8 {
                if let Some(oldest_k) = pending
                    .iter()
                    .min_by_key(|(_, v)| v.created_secs)
                    .map(|(k, _)| k.clone())
                {
                    pending.remove(&oldest_k);
                }
            }
            pending.insert(
                challenge_id.clone(),
                PendingTvWatch {
                    video_id,
                    player_json,
                    next_json,
                    label,
                    user_agent: ua,
                    stream_pot,
                    created_secs: now_secs,
                },
            );
        }

        let send_solver = !base_js.is_empty();
        Ok(AndroidTvWatchPrep {
            ready_watch: None,
            challenge_id,
            player_id,
            player_js: base_js,
            solver_lib_js: if send_solver { BUNDLED_EJS_LIB.to_owned() } else { String::new() },
            solver_core_js: if send_solver { BUNDLED_EJS_CORE.to_owned() } else { String::new() },
            ns: challenges.ns,
            sigs: challenges.sigs,
        })
    }

    async fn enrich_and_wrap_watch(
        &self,
        video_id: &str,
        mut data: WatchData,
        ua: String,
        label: String,
    ) -> AndroidWatchData {
        // Expand HLS master playlist variants if needed (e.g., Live, missing direct formats,
        // >360p ladder, or VisionOS/iOS streams so audio tracks don't stay on progressive HTTPS
        // URLs), guarding against dubbed-only muxed playlists overwriting primary HD formats.
        let prefer_hls_variants = label.contains("VisionOS") || label.contains("iOS");
        if let Some(hls) = data.hls_url.clone() {
            let cur_max_h = data
                .video_formats
                .iter()
                .map(|f| f.quality_class())
                .max()
                .unwrap_or(0);
            let cur_tiers: HashSet<u32> = data
                .video_formats
                .iter()
                .map(|f| f.quality_class())
                .collect();
            if data.is_live || data.video_formats.is_empty() || cur_max_h <= 360 || prefer_hls_variants
            {
                let hls_http = yt_core::proxy::client_for_url(&self.http, &hls);
                if let Some(raw_master) =
                    innertube::fetch_hls_master_text_with_ua(&hls_http, &hls, &ua).await
                {
                    let (fmts, audio) = innertube::parse_hls_master_variants(&raw_master, &hls);
                    if !data.is_live {
                        if let Some(proxy) = self.ensure_proxy().await {
                            proxy.cache_hls_master(&hls, raw_master);
                        }
                    }
                    let hls_max_h = fmts.iter().map(|f| f.quality_class()).max().unwrap_or(0);
                    let hls_tiers: HashSet<u32> = fmts.iter().map(|f| f.quality_class()).collect();
                    let hls_only_dubbed_muxed = audio.is_empty()
                        && !fmts.is_empty()
                        && fmts
                            .iter()
                            .all(|f| f.has_audio && innertube::url_is_dubbed_audio(&f.url));
                    let upgraded = !fmts.is_empty()
                        && !(hls_only_dubbed_muxed && !data.video_formats.is_empty())
                        && (data.is_live
                            || data.video_formats.is_empty()
                            || prefer_hls_variants
                            || hls_max_h > cur_max_h
                            || hls_tiers.len() > cur_tiers.len());
                    if upgraded {
                        data.video_formats = fmts;
                    }
                    if !audio.is_empty()
                        && (data.is_live
                            || prefer_hls_variants
                            || data.audio_tracks.is_empty()
                            || data.video_formats.is_empty()
                            || (upgraded
                                && data.video_formats.iter().any(|f| !f.has_audio)
                                && audio.len() >= data.audio_tracks.len()))
                    {
                        data.audio_url = audio.first().map(|a| a.url.clone());
                        data.audio_content_length = 0;
                        data.audio_tracks = audio;
                    }
                }
            }
        }

        if !data.related.is_empty() {
            let mut cache = self.last_watch_related.write().await;
            if cache.len() >= 8 && !cache.contains_key(video_id) {
                if let Some(evict_k) = cache.keys().next().cloned() {
                    cache.remove(&evict_k);
                }
            }
            cache.insert(video_id.to_owned(), data.related.clone());
        }

        let mut live_dvr_mpd_url: Option<String> = None;
        if data.is_live {
            if let Some(dvr) = data.live_dvr.as_ref().filter(|d| d.is_dvr_enabled) {
                if let Some(probe_url) = dvr.probe_url() {
                    let probe_http = yt_core::proxy::client_for_url(&self.http, probe_url);
                    let eff_ua = if dvr.user_agent.is_empty() {
                        ua.as_str()
                    } else {
                        dvr.user_agent.as_str()
                    };
                    if let Some(head) =
                        yt_core::live_dvr::probe_live_dvr_head(&probe_http, probe_url, eff_ua).await
                    {
                        if let Some(proxy) = self.ensure_proxy().await {
                            let mut info = dvr.clone();
                            if info.user_agent.is_empty() {
                                info.user_agent = ua.clone();
                            }
                            if let Some(urls) =
                                proxy.register_live_dvr(info, head, 1080, None)
                            {
                                log::info!(
                                    "Android Live DVR MPD ready for {}: head_sq={} start_sq={} window={:.0}s",
                                    data.id,
                                    urls.window.head_sq,
                                    urls.window.start_sq,
                                    urls.window.total_secs
                                );
                                live_dvr_mpd_url = Some(urls.mpd_url);
                            }
                        }
                    }
                }
            }
        }

        let mut wrapped = AndroidWatchData::from_watch(data, ua, label);
        wrapped.live_dvr_mpd_url = live_dvr_mpd_url;
        wrapped
    }

    async fn ensure_proxy(&self) -> Option<StreamProxy> {
        self.proxy
            .get_or_init(|| async {
                match StreamProxy::start(self.http.clone()).await {
                    Ok(p) => Some(p),
                    Err(e) => {
                        log::warn!("Failed to start Android local StreamProxy: {e:#}");
                        None
                    }
                }
            })
            .await
            .clone()
    }

    async fn fetch_guide_cached(
        &self,
        cfg: &WebConfig,
        sess: &Session,
    ) -> anyhow::Result<(Vec<SidebarChannel>, Vec<PlaylistSummary>)> {
        const GUIDE_CACHE_TTL: Duration = Duration::from_secs(60);
        {
            let guard = self.guide_cache.read().await;
            if let Some((at, channels, playlists)) = guard.as_ref() {
                if at.elapsed() < GUIDE_CACHE_TTL {
                    return Ok((channels.clone(), playlists.clone()));
                }
            }
        }
        let (channels, playlists) = innertube::fetch_guide_fast(&self.http, cfg, sess).await?;
        let active = self.session.read().await;
        if same_session(active.as_ref(), Some(sess)) {
            *self.guide_cache.write().await = Some((Instant::now(), channels.clone(), playlists.clone()));
        }
        Ok((channels, playlists))
    }

    async fn remember_home(&self, session: Option<&Session>, items: &[VideoItem]) {
        let active = self.session.read().await;
        if same_session(active.as_ref(), session) {
            *self.last_home_items.write().await = items.to_vec();
        }
    }

    async fn ensure_config(&self) -> (WebConfig, Option<Session>) {
        let session = self.session.read().await;
        if !*self.cfg_initialized.read().await {
            let _guard = self.cfg_init_lock.lock().await;
            if !*self.cfg_initialized.read().await {
                let region_override = self.region_override.read().await.clone();
                let mut fetched = if let Some(cached) =
                    load_cached_web_config(&self.data_dir, session.is_some())
                {
                    let mut cached = cached;
                    apply_session_page_id_policy(&mut cached, session.as_ref());
                    cached
                } else {
                    let mut fresh =
                        innertube::fetch_web_config(&self.http, session.as_ref()).await;
                    apply_session_page_id_policy(&mut fresh, session.as_ref());
                    save_cached_web_config(&self.data_dir, &fresh, session.is_some());
                    fresh
                };
                if let Some(ovr) = region_override {
                    fetched.gl = ovr;
                }
                *self.cfg.write().await = fetched;
                *self.cfg_initialized.write().await = true;
            }
        }
        (self.cfg.read().await.clone(), session.clone())
    }

    async fn maybe_update_visitor_data(&self, vd: Option<String>) {
        if let Some(new_vd) = vd.filter(|s| !s.is_empty()) {
            let mut cfg = self.cfg.write().await;
            if cfg.visitor_data.is_none() {
                cfg.visitor_data = Some(new_vd);
            }
        }
    }
}

/// If signed into a primary account (no explicit Brand Account `delegated_session_id`),
/// do not let a remembered `DELEGATED_SESSION_ID` in landing HTML or cached `web_config`
/// inject `X-Goog-PageId` and silently switch requests back to a Brand Account on restart.
fn apply_session_page_id_policy(cfg: &mut WebConfig, session: Option<&Session>) {
    if session.is_some_and(|s| s.delegated_session_id.as_deref().is_none_or(|p| p.trim().is_empty())) {
        cfg.delegated_session_id = None;
    }
}

fn same_session(a: Option<&Session>, b: Option<&Session>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => {
            a.cookie == b.cookie
                && a.session_index == b.session_index
                && a.delegated_session_id == b.delegated_session_id
        }
        (None, None) => true,
        _ => false,
    }
}

#[test]
fn account_slots_are_distinct_even_with_shared_cookies() {
    let a = Session::from_cookie_with_index("shared".into(), 0);
    let b = Session::from_cookie_with_index("shared".into(), 1);
    assert!(!same_session(Some(&a), Some(&b)));
    assert!(!same_session(Some(&a), None));
    assert!(same_session(Some(&a), Some(&a)));
}

#[test]
fn primary_session_clears_landing_delegated_session_id() {
    let mut primary = Session::from_cookie_with_index("cookie".into(), 0);
    primary.delegated_session_id = None;
    let mut cfg = WebConfig {
        delegated_session_id: Some("10987654321".into()),
        ..WebConfig::default()
    };
    apply_session_page_id_policy(&mut cfg, Some(&primary));
    assert_eq!(cfg.delegated_session_id, None);

    // Brand Account session keeps config untouched (session page ID takes precedence).
    let mut brand = Session::from_cookie_with_index("cookie".into(), 0);
    brand.delegated_session_id = Some("10987654321".into());
    let mut brand_cfg = WebConfig {
        delegated_session_id: Some("10987654321".into()),
        ..WebConfig::default()
    };
    apply_session_page_id_policy(&mut brand_cfg, Some(&brand));
    assert_eq!(
        brand_cfg.delegated_session_id.as_deref(),
        Some("10987654321")
    );

    // Blank/whitespace delegated_session_id is treated like primary.
    let mut blank = Session::from_cookie_with_index("cookie".into(), 0);
    blank.delegated_session_id = Some("   ".into());
    let mut blank_cfg = WebConfig {
        delegated_session_id: Some("10987654321".into()),
        ..WebConfig::default()
    };
    apply_session_page_id_policy(&mut blank_cfg, Some(&blank));
    assert_eq!(blank_cfg.delegated_session_id, None);

    // Unauthenticated session is untouched.
    let mut anon_cfg = WebConfig {
        delegated_session_id: Some("10987654321".into()),
        ..WebConfig::default()
    };
    apply_session_page_id_policy(&mut anon_cfg, None);
    assert_eq!(
        anon_cfg.delegated_session_id.as_deref(),
        Some("10987654321")
    );
}

#[test]
fn new_client_sanitizes_cached_brand_page_id_for_primary_session() {
    let dir = std::env::temp_dir().join(format!(
        "yt-core-ffi-primary-restore-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let mut primary = Session::from_cookie_with_index("cookie".into(), 0);
    primary.delegated_session_id = None;
    primary.save(&dir);

    let stale_cfg = WebConfig {
        delegated_session_id: Some("10987654321".into()),
        ..WebConfig::default()
    };
    save_cached_web_config(&dir, &stale_cfg, true);

    let client = YtAndroidClient::new(dir.to_string_lossy().into_owned()).unwrap();
    assert!(*client.cfg_initialized.blocking_read());
    assert_eq!(client.cfg.blocking_read().delegated_session_id, None);

    let reloaded = load_cached_web_config(&dir, true).unwrap();
    assert_eq!(reloaded.delegated_session_id, None);

    let _ = std::fs::remove_dir_all(&dir);
}
