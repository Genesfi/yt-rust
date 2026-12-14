mod dto;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::sync::RwLock;
use yt_core::auth::Session;
use yt_core::botguard;
use yt_core::innertube::{self, PlayerClient, WebConfig};
use yt_core::model::{PoTokens, SearchFilter};

pub use dto::*;

uniffi::setup_scaffolding!();

#[derive(uniffi::Object)]
pub struct YtAndroidClient {
    http: reqwest::Client,
    data_dir: PathBuf,
    cfg: RwLock<WebConfig>,
    cfg_initialized: RwLock<bool>,
    session: RwLock<Option<Session>>,
}

#[uniffi::export(async_runtime = "tokio")]
impl YtAndroidClient {
    #[uniffi::constructor]
    pub fn new(data_dir: String) -> Result<Arc<Self>, YtError> {
        #[cfg(target_os = "android")]
        {
            android_logger::init_once(
                android_logger::Config::default()
                    .with_max_level(log::LevelFilter::Info)
                    .with_tag("yt-rust-core"),
            );
        }

        let dir = PathBuf::from(data_dir);
        let _ = std::fs::create_dir_all(&dir);
        yt_core::i18n::init("en", &dir);

        let http = reqwest::Client::builder()
            .user_agent(innertube::WEB_UA)
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(25))
            .build()
            .map_err(|e| YtError::Api {
                detail: format!("HTTP client init failed: {e}"),
            })?;

        let saved_session = Session::load(&dir);

        Ok(Arc::new(Self {
            http,
            data_dir: dir,
            cfg: RwLock::new(WebConfig::default()),
            cfg_initialized: RwLock::new(false),
            session: RwLock::new(saved_session),
        }))
    }

    pub async fn set_region(&self, gl: String) {
        let code = gl.trim().to_ascii_uppercase();
        if code.len() == 2 {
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

    pub async fn set_session_cookie(&self, cookie: Option<String>) {
        let mut guard = self.session.write().await;
        match cookie.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()) {
            Some(c) => {
                let s = Session::from_cookie(c);
                s.save(&self.data_dir);
                *guard = Some(s);
            }
            None => {
                Session::clear(&self.data_dir);
                *guard = None;
            }
        }
        *self.cfg_initialized.write().await = false;
    }

    pub async fn fetch_account_info(&self) -> Result<Option<AndroidAccountInfo>, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let Some(sess) = session.as_ref() else {
            return Ok(None);
        };
        let info = innertube::fetch_account_info(&self.http, &cfg, sess).await;
        if let Some((name, avatar, channel_id)) = info {
            let mut guard = self.session.write().await;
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
        Ok(page.into())
    }

    pub async fn fetch_trending(&self) -> Result<AndroidFeedPage, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let mut page = innertube::trending_feed(&self.http, &cfg, session.as_ref()).await?;
        self.maybe_update_visitor_data(page.visitor_data.take()).await;
        Ok(page.into())
    }

    pub async fn fetch_search_suggestions(&self, query: String) -> Result<Vec<String>, YtError> {
        Ok(innertube::search_suggestions(&self.http, &query).await?)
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
        let (channels, _) = innertube::fetch_guide_fast(&self.http, &cfg, sess).await?;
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

        let (mut data, client) =
            innertube::watch_with_pot(&self.http, &video_id, &cfg, sess_ref, pot.as_ref()).await?;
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

        // Expand HLS master playlist variants if needed (e.g., VisionOS / live / >360p ladder).
        if let Some(hls) = data.hls_url.clone() {
            let max_h = data
                .video_formats
                .iter()
                .map(|f| f.quality_class())
                .max()
                .unwrap_or(0);
            if data.is_live || data.video_formats.is_empty() || max_h <= 360 {
                let (fmts, audio) =
                    innertube::fetch_hls_variants_with_ua(&self.http, &hls, &ua).await;
                if !fmts.is_empty() {
                    data.video_formats = fmts;
                }
                if !audio.is_empty() && (data.is_live || data.audio_tracks.is_empty()) {
                    data.audio_url = audio.first().map(|a| a.url.clone());
                    data.audio_tracks = audio;
                }
            }
        }

        // Best-effort Return YouTube Dislike count (fast timeout).
        if let Ok(Some(ryd)) = tokio::time::timeout(
            Duration::from_secs(2),
            yt_core::sponsorblock::fetch_dislikes_count(&self.http, &video_id),
        )
        .await
        {
            data.dislikes_text = Some(ryd);
        }

        Ok(AndroidWatchData::from_watch(data, ua, label))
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
        Ok(())
    }

    pub async fn delete_playlist(&self, playlist_id: String) -> Result<(), YtError> {
        let (cfg, session) = self.ensure_config().await;
        let sess = require_session(&session)?;
        innertube::delete_playlist(&self.http, &playlist_id, &cfg, sess).await?;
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
        let (_, mut playlists) = innertube::fetch_guide_fast(&self.http, &cfg, sess).await?;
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

    pub async fn fetch_notifications(&self) -> Result<AndroidNotificationsPage, YtError> {
        let (cfg, session) = self.ensure_config().await;
        let sess = require_session(&session)?;
        // Always fetch native bell notifications and the subscriptions feed in parallel:
        // YouTube's bell inbox can return >= 8 items exclusively from channel memberships
        // while omitting regular uploads from channels with Personalized bell settings.
        let (menu_res, sub_res, guide_res) = tokio::join!(
            innertube::fetch_notifications_menu(&self.http, &cfg, sess),
            innertube::subscriptions_feed(&self.http, None, &cfg, sess),
            innertube::fetch_guide_fast(&self.http, &cfg, sess),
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

fn require_session(session: &Option<Session>) -> Result<&Session, YtError> {
    session.as_ref().ok_or_else(|| YtError::Api {
        detail: "Sign in required".to_owned(),
    })
}

impl YtAndroidClient {
    async fn ensure_config(&self) -> (WebConfig, Option<Session>) {
        let session = self.session.read().await.clone();
        if !*self.cfg_initialized.read().await {
            let current_gl = self.cfg.read().await.gl.clone();
            let mut fetched = innertube::fetch_web_config(&self.http, session.as_ref()).await;
            if !current_gl.is_empty() && current_gl != "US" {
                fetched.gl = current_gl;
            }
            *self.cfg.write().await = fetched;
            *self.cfg_initialized.write().await = true;
        }
        (self.cfg.read().await.clone(), session)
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
