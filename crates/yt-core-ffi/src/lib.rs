mod dto;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::RwLock;
use yt_core::auth::Session;
use yt_core::innertube::{self, PlayerClient, WebConfig};
use yt_core::model::SearchFilter;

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
        let Some(sess) = session.as_ref() else {
            return Err(YtError::Api {
                detail: "Sign in required to load Subscriptions".to_owned(),
            });
        };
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
        let (cfg, session) = self.ensure_config().await;
        let sess_ref = session.as_ref();

        let (mut data, client) = innertube::watch(&self.http, &video_id, &cfg, sess_ref).await?;
        let ua = match client {
            PlayerClient::VisionOs => innertube::VISIONOS_UA.to_owned(),
            PlayerClient::AndroidVr => {
                "com.google.android.apps.youtube.vr.oculus/1.71.26 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip".to_owned()
            }
            PlayerClient::Ios => {
                "com.google.ios.youtube/21.02.3 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)"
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
