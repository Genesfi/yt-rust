use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use crossbeam_channel::{Receiver, Sender, unbounded};
use serde::{Deserialize, Serialize};

use crate::auth::{self, SavedAccountSummary, Session, TvAuth, TvPollResult};
use crate::innertube::{self, FeedPage, WebConfig};
use crate::model::{
    AudioTrack, ChannelInfo, ChannelNotificationParams, CommentItem, CommunityPost, FeedChip,
    LiveChatEmote, LiveChatMessage, LiveChatPollAction, LiveChatViewOption, NotificationLevel,
    NotificationMenuItem, PlaylistOption, PlaylistPrivacy, PlaylistSummary, PoTokenMode,
    PreferredQuality, SearchChannelResult, SearchFilter, ShortsFeedMode, SidebarChannel,
    SponsorSegment, SubscribedChannel, SubscriptionSortOption, TranscriptCue, UpNextFilterMode,
    VideoFormat, VideoItem, WatchData,
};
use crate::potoken::PoTokenClient;
use crate::proxy::StreamProxy;
use crate::{login, mpv, sponsorblock, win_shell, ytdlp};

pub enum Request {
    LoadHome {
        params: Option<String>,
        continuation: Option<String>,
        append: bool,
        auth_epoch: u64,
    },
    LoadCommunityMeta {
        video_id: String,
        sponsorblock: bool,
        dearrow: bool,
        ryd: bool,
    },
    LoadDeArrowBatch {
        video_ids: Vec<String>,
    },
    RefreshGuide,
    LoadSubscriptions {
        continuation: Option<String>,
    },
    LoadSubscribedChannels {
        params: Option<String>,
        continuation: Option<String>,
        append: bool,
    },
    LoadHistory {
        query: Option<String>,
        continuation: Option<String>,
    },
    ClearWatchHistory {
        feedback_token: Option<String>,
    },
    TogglePauseWatchHistory {
        pause: bool,
        feedback_token: Option<String>,
    },
    LoadPlaylist {
        browse_id: String,
        continuation: Option<String>,
    },
    LoadFullPlaylistForQueue {
        browse_id: String,
        continuation: String,
        shuffle: bool,
    },
    PlaylistRemoveItem {
        playlist_id: String,
        video_id: String,
        set_video_id: Option<String>,
    },
    PlaylistMoveItem {
        playlist_id: String,
        set_video_id: String,
        successor_set_video_id: Option<String>,
    },
    LoadTrending,
    LoadShorts {
        mode: ShortsFeedMode,
        auth_epoch: u64,
    },
    LoadShortsQueue {
        seed_video_id: String,
        continuation: Option<String>,
        mode: ShortsFeedMode,
        auth_epoch: u64,
    },
    LoadChannel {
        channel_id: String,
        params: Option<String>,
        continuation: Option<String>,
        append: bool,
    },
    SearchChannel {
        channel_id: String,
        query: String,
        continuation: Option<String>,
    },
    Search {
        query: String,
        params: Option<String>,
        continuation: Option<String>,
    },
    SearchSuggest {
        query: String,
    },
    Watch {
        video_id: String,
        quality: PreferredQuality,
        sync_history: bool,
    },
    PrefetchShort {
        video_id: String,
        quality: PreferredQuality,
        head_blocks: usize,
    },
    PrefetchWatch {
        video_id: String,
        quality: PreferredQuality,
    },
    ResolveHoverPreview {
        video_id: String,
        max_height: u32,
    },
    CancelHoverPreview,
    RecoverStream {
        video_id: String,
        quality: PreferredQuality,
        preferred_height: Option<u32>,
        preferred_audio_id: Option<String>,
        resume_secs: f64,
        bypass_anon: bool,
    },
    LoadComments {
        video_id: String,
        continuation: String,
        append: bool,
    },
    LoadCommentReplies {
        video_id: String,
        comment_id: String,
        continuation: String,
    },
    PostComment {
        video_id: String,
        text: String,
        params: String,
        reload_continuation: Option<String>,
    },
    PostCommentReply {
        video_id: String,
        comment_id: String,
        text: String,
        params: String,
        replies_continuation: Option<String>,
    },
    LoadLiveChat {
        video_id: String,
        continuation: String,
        replay_offset_ms: Option<u64>,
    },
    RefreshLiveChat {
        video_id: String,
    },
    SendLiveChat {
        video_id: String,
        params: String,
        message: String,
        emotes: Vec<LiveChatEmote>,
    },
    VoteLiveChatPoll {
        video_id: String,
        endpoint: String,
        payload: serde_json::Value,
    },
    PerformCommentAction {
        video_id: String,
        comment_id: String,
        action_params: String,
        liked: bool,
    },
    RemoveFromHistory {
        feedback_token: String,
    },
    SendFeedFeedback {
        feedback_token: String,
    },
    SetLike {
        video_id: String,
        like: bool,
    },
    SetDislike {
        video_id: String,
        dislike: bool,
    },
    SetWatchLater {
        video_id: String,
        add: bool,
    },
    SetUpcomingReminder {
        video_id: String,
        params: Option<String>,
        add: bool,
    },
    EditPlaylist {
        playlist_id: String,
        playlist_title: String,
        video_id: String,
        add: bool,
    },
    LoadPlaylistOptions {
        video_id: String,
    },
    CreatePlaylist {
        title: String,
        description: Option<String>,
        privacy: PlaylistPrivacy,
        video_ids: Vec<String>,
    },
    UpdatePlaylistMeta {
        playlist_id: String,
        title: Option<String>,
        description: Option<String>,
        privacy: Option<PlaylistPrivacy>,
    },
    DeletePlaylist {
        playlist_id: String,
        title: String,
    },
    AddPlaylistToQueue {
        browse_id: String,
        title: String,
    },
    SetSubscribe {
        channel_id: String,
        subscribe: bool,
    },
    LoadNotifications,
    MarkNotificationsSeen {
        params: String,
    },
    SetChannelNotifications {
        channel_id: String,
        level: NotificationLevel,
        params: String,
    },
    DownloadVideo {
        video_id: String,
        title: String,
        audio_only: bool,
        max_height: u32,
        output_dir: Option<PathBuf>,
    },
    SignIn {
        choose_account: bool,
    },
    QuickSignIn {
        channel_id: Option<String>,
        name: Option<String>,
    },
    RemoveSavedAccount {
        channel_id: Option<String>,
        name: Option<String>,
    },
    SignOut {
        keep_browser_login: bool,
    },
    ForgetLoginBrowser,
    StartTvLink,
    CancelTvLink,
    UnlinkTvAuth,
    DownloadLibmpv,
    UpdateStreamTools,
    RunDiagnostics,
    ClearTempCaches,
    ResolveChannelAvatars {
        channel_ids: Vec<String>,
    },
    SetPoTokenMode(PoTokenMode),
    LoadAmbientArt {
        key: String,
        url: String,
    },
    CheckDropBoard,
    ProbeNetwork,
    ProcessScreenshot {
        temp_path: std::path::PathBuf,
        title: String,
        save_path: Option<std::path::PathBuf>,
    },
    LoadRelatedChip {
        video_id: String,
        mode: UpNextFilterMode,
        chip_title: String,
        continuation: Option<String>,
        channel_name: String,
        video_title: String,
        base_related: Vec<VideoItem>,
        home_fallback: Vec<VideoItem>,
    },
    LoadMoreRelated {
        video_id: String,
        continuation: String,
    },
    LoadMixQueue {
        playlist_id: String,
        video_id: Option<String>,
        continuation: Option<String>,
        append: bool,
    },
    VoteCommunityPoll {
        post_id: String,
        choice_idx: usize,
        action_params: Option<String>,
    },
    LikeCommunityPost {
        post_id: String,
        action_params: String,
        liked: bool,
    },
    LoadPostComments {
        post_id: String,
        browse_id: Option<String>,
        params: Option<String>,
        continuation: Option<String>,
        append: bool,
    },
    LoadTranscript {
        video_id: String,
        transcript_params: Option<String>,
        fallback_vtt_url: Option<String>,
    },
    AnalyzeAiCut {
        video_id: String,
        video_title: String,
        video_duration: f64,
        cues: Vec<TranscriptCue>,
        config: crate::ai_cut::AiCutConfig,
        force_refresh: bool,
    },
    FetchAiModels {
        config: crate::ai_cut::AiCutConfig,
    },
}

pub enum Response {
    HomeLoaded {
        items: Vec<VideoItem>,
        chips: Vec<FeedChip>,
        continuation: Option<String>,
        append: bool,
        is_fallback_trending: bool,
    },
    SubscriptionsLoaded {
        items: Vec<VideoItem>,
        continuation: Option<String>,
        append: bool,
    },
    SubscribedChannelsLoaded {
        channels: Vec<SubscribedChannel>,
        sort_options: Vec<SubscriptionSortOption>,
        continuation: Option<String>,
        append: bool,
    },
    HistoryLoaded {
        items: Vec<VideoItem>,
        continuation: Option<String>,
        append: bool,
        feedback_tokens: HashMap<String, String>,
        clear_token: Option<String>,
        pause_token: Option<String>,
        is_paused: bool,
    },
    HistoryCleared,
    HistoryPauseUpdated(bool),
    GuideLoaded {
        channels: Vec<SidebarChannel>,
        playlists: Vec<PlaylistSummary>,
    },
    PlaylistLoaded {
        browse_id: String,
        title: String,
        description: String,
        privacy: PlaylistPrivacy,
        is_editable: bool,
        owner_name: String,
        owner_channel_id: Option<String>,
        updated_text: String,
        view_count_text: String,
        cover_thumbnail_url: Option<String>,
        items: Vec<VideoItem>,
        continuation: Option<String>,
        append: bool,
    },
    PlaylistMetaUpdated {
        playlist_id: String,
        title: Option<String>,
        description: Option<String>,
        privacy: Option<PlaylistPrivacy>,
    },
    FullPlaylistQueueLoaded {
        items: Vec<VideoItem>,
        shuffle: bool,
    },
    PlaylistItemRemoved,
    PlaylistReordered,
    TrendingLoaded {
        items: Vec<VideoItem>,
    },
    ShortsLoaded {
        items: Vec<VideoItem>,
        continuation: Option<String>,
        mode: ShortsFeedMode,
    },
    ShortsQueueLoaded {
        seed_video_id: String,
        items: Vec<VideoItem>,
        continuation: Option<String>,
        mode: ShortsFeedMode,
    },
    ChannelLoaded {
        channel_id: String,
        info: ChannelInfo,
        items: Vec<VideoItem>,
        posts: Vec<CommunityPost>,
        chips: Vec<FeedChip>,
        continuation: Option<String>,
        append: bool,
    },
    MixQueueLoaded {
        playlist_id: String,
        title: String,
        items: Vec<VideoItem>,
        continuation: Option<String>,
        append: bool,
    },
    CommunityPollVoted {
        post_id: String,
        choice_idx: usize,
        synced: bool,
    },
    CommunityPostLikeUpdated {
        post_id: String,
        liked: bool,
    },
    ChannelSearchLoaded {
        channel_id: String,
        query: String,
        items: Vec<VideoItem>,
        continuation: Option<String>,
        append: bool,
    },
    SearchLoaded {
        query: String,
        params: Option<String>,
        channels: Vec<SearchChannelResult>,
        items: Vec<VideoItem>,
        continuation: Option<String>,
        append: bool,
    },
    SearchSuggestions {
        query: String,
        suggestions: Vec<String>,
    },
    WatchReady {
        data: Box<WatchData>,
        selected_video_url: String,
        selected_audio_url: Option<String>,
        selected_format_idx: Option<usize>,
        used_ytdlp: bool,
        stream_source: String,
    },
    HoverPreviewReady {
        video_id: String,
        video_url: String,
        audio_url: Option<String>,
        duration_secs: f64,
        is_live: bool,
    },
    HoverPreviewFailed {
        video_id: String,
    },
    StreamRecovered {
        video_id: String,
        video_formats: Vec<VideoFormat>,
        audio_url: Option<String>,
        audio_content_length: u64,
        audio_tracks: Vec<AudioTrack>,
        hls_url: Option<String>,
        selected_video_url: String,
        selected_audio_url: Option<String>,
        selected_format_idx: Option<usize>,
        selected_audio_idx: usize,
        used_ytdlp: bool,
        stream_source: String,
        resume_secs: f64,
    },
    StreamRecoverFailed {
        video_id: String,
        message: String,
    },
    CommentsLoaded {
        video_id: String,
        comments: Vec<CommentItem>,
        next_token: Option<String>,
        sort_options: Vec<(String, String)>,
        create_params: Option<String>,
        custom_emojis: Vec<LiveChatEmote>,
        append: bool,
    },
    CommentRepliesLoaded {
        video_id: String,
        comment_id: String,
        replies: Vec<CommentItem>,
        next_token: Option<String>,
    },
    CommentPosted {
        video_id: String,
    },
    CommentReplyPosted {
        video_id: String,
        comment_id: String,
        text: String,
    },
    LiveChatLoaded {
        video_id: String,
        messages: Vec<LiveChatMessage>,
        next_token: Option<String>,
        send_params: Option<String>,
        restricted_message: Option<String>,
        emotes: Vec<LiveChatEmote>,
        view_options: Vec<LiveChatViewOption>,
        viewer_is_member: Option<bool>,
        viewer_badge_url: Option<String>,
        poll_interval_ms: u64,
        is_replay: bool,
        poll_action: Option<LiveChatPollAction>,
    },
    LiveChatSent {
        video_id: String,
        messages: Vec<LiveChatMessage>,
    },
    LiveChatPollUpdated {
        video_id: String,
        action: LiveChatPollAction,
    },
    CommentActionUpdated {
        video_id: String,
        comment_id: String,
        liked: bool,
    },
    HistoryRemoved,
    FeedFeedbackSent,
    LikeUpdated {
        video_id: String,
        liked: bool,
    },
    DislikeUpdated {
        video_id: String,
        disliked: bool,
    },
    WatchLaterUpdated,
    UpcomingReminderSet {
        video_id: String,
        reminder_set: bool,
        ok: bool,
        error: Option<String>,
    },
    PlaylistEdited {
        playlist_title: String,
        added: bool,
    },
    PlaylistOptionsLoaded {
        video_id: String,
        options: Vec<PlaylistOption>,
    },
    PlaylistThumbsResolved(HashMap<String, String>),
    ChannelAvatarsResolved(HashMap<String, String>),
    PlaylistCreated {
        title: String,
    },
    PlaylistDeleted {
        playlist_id: String,
        title: String,
    },
    PlaylistQueued {
        title: String,
        items: Vec<VideoItem>,
    },
    SubscribeUpdated {
        channel_id: String,
        subscribed: bool,
    },
    NotificationsCountLoaded(u32),
    NotificationsLoaded {
        items: Vec<NotificationMenuItem>,
        unseen_count: u32,
        seen_params: Option<String>,
    },
    ChannelNotificationLevelUpdated {
        channel_id: String,
        level: NotificationLevel,
    },
    DownloadProgress {
        video_id: String,
        audio_only: bool,
        progress: crate::ytdlp::DownloadProgress,
    },
    VideoDownloaded {
        video_id: String,
        audio_only: bool,
        title: String,
        result: Result<PathBuf, String>,
    },
    SponsorSegments {
        video_id: String,
        segments: Vec<SponsorSegment>,
        ok: bool,
    },
    DeArrowLoaded {
        video_id: String,
        title: Option<String>,
        thumbnail_url: Option<String>,
        ok: bool,
    },
    DislikesLoaded {
        video_id: String,
        dislikes_text: Option<String>,
    },
    SignedIn {
        name: Option<String>,
        avatar: Option<String>,
        channel_id: Option<String>,
        restored: bool,
    },
    SignedOut {
        kept_browser_login: bool,
    },
    SavedAccountsUpdated(Vec<SavedAccountSummary>),
    LoginBrowserCleared,
    SessionRestoreSignedOut,
    SessionRevoked,
    TvAuthStatus {
        linked: bool,
    },
    TvLinkCode {
        user_code: String,
        activate_url: String,
    },
    TvLinkFailed(String),
    FallbackToYtdlp {
        video_id: String,
    },
    LibmpvDownloadProgress(mpv::LibmpvDownloadProgress),
    LibmpvDownloaded(Result<PathBuf, String>),
    StreamToolsUpdated {
        status: String,
        ok: bool,
    },
    DiagnosticsReady(crate::diag::DiagnosticsSnapshot),
    TempCachesCleared {
        freed_bytes: u64,
        usage: crate::diag::CacheUsage,
    },
    AmbientArtReady {
        key: String,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
        tiled_width: u32,
        tiled_height: u32,
        tiled_rgba: Vec<u8>,
        palette: [[u8; 3]; 4],
    },
    NetworkProbe {
        online: bool,
    },
    DropBoardStatus(bool),
    ScreenshotDone {
        sent_to_dropboard: bool,
        saved_name: Option<String>,
        error: Option<String>,
    },
    TranscriptLoaded {
        video_id: String,
        cues: Vec<TranscriptCue>,
        error: Option<String>,
    },
    AiCutReady {
        video_id: String,
        segments: Vec<crate::ai_cut::AiCutSegment>,
        model: String,
        from_cache: bool,
        error: Option<String>,
    },
    AiModelsLoaded {
        provider: crate::ai_cut::AiProvider,
        models: Vec<String>,
        error: Option<String>,
    },
    RelatedChipLoaded {
        video_id: String,
        mode: UpNextFilterMode,
        chip_title: String,
        items: Vec<VideoItem>,
        next_continuation: Option<String>,
    },
    MoreRelatedLoaded {
        video_id: String,
        items: Vec<VideoItem>,
        next_continuation: Option<String>,
    },
    Error(String),
}

pub struct PlaybackCursor {
    pos_ms: AtomicU64,
    paused: AtomicBool,
    generation: AtomicU64,
    completed_gen: AtomicU64,
    completed_pos_ms: AtomicU64,
    notify: tokio::sync::Notify,
}

impl PlaybackCursor {
    fn new() -> Self {
        Self {
            pos_ms: AtomicU64::new(0),
            paused: AtomicBool::new(false),
            generation: AtomicU64::new(0),
            completed_gen: AtomicU64::new(0),
            completed_pos_ms: AtomicU64::new(0),
            notify: tokio::sync::Notify::new(),
        }
    }

    pub fn update(&self, pos_secs: f64, paused: bool) {
        self.pos_ms
            .store((pos_secs.max(0.0) * 1000.0) as u64, Ordering::Relaxed);
        self.paused.store(paused, Ordering::Relaxed);
    }

    /// Marks the active video as finished at `duration_secs` and wakes the watchtime loop
    /// so YouTube receives `final=1` with the full duration immediately at EOF.
    pub fn mark_completed(&self, duration_secs: f64) {
        let play_gen = self.generation.load(Ordering::Acquire);
        self.completed_pos_ms
            .store((duration_secs.max(0.0) * 1000.0) as u64, Ordering::Relaxed);
        self.completed_gen.store(play_gen, Ordering::Release);
        self.notify.notify_waiters();
    }

    pub fn stop(&self) {
        self.generation.fetch_add(1, Ordering::AcqRel);
        self.notify.notify_waiters();
    }

    fn pos_secs(&self) -> f64 {
        self.pos_ms.load(Ordering::Relaxed) as f64 / 1000.0
    }

    fn completed_pos_for(&self, play_gen: u64) -> Option<f64> {
        if self.completed_gen.load(Ordering::Acquire) == play_gen {
            Some(self.completed_pos_ms.load(Ordering::Relaxed) as f64 / 1000.0)
        } else {
            None
        }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct ThumbDiskCache {
    playlist_thumbs: HashMap<String, String>,
    channel_avatars: HashMap<String, String>,
}

impl ThumbDiskCache {
    fn load(dir: &Path) -> Self {
        let Ok(raw) = std::fs::read_to_string(dir.join("thumb_caches.json")) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    fn save(&self, dir: &Path) {
        if self.playlist_thumbs.is_empty() && self.channel_avatars.is_empty() {
            return;
        }
        if let Ok(json) = serde_json::to_string(self) {
            let _ = std::fs::write(dir.join("thumb_caches.json"), json);
        }
    }
}

async fn load_guide_and_backfill_thumbs(
    http: reqwest::Client,
    cfg: WebConfig,
    session: Session,
    thumb_cache: Arc<Mutex<ThumbDiskCache>>,
    latest_guide_channels: Arc<Mutex<Vec<SidebarChannel>>>,
    data_dir: PathBuf,
    resp_tx: Sender<Response>,
    wake: Arc<dyn Fn() + Send + Sync>,
) {
    let Ok((channels, mut playlists)) = innertube::fetch_guide_fast(&http, &cfg, &session).await
    else {
        return;
    };
    *latest_guide_channels.lock().unwrap() = channels.clone();

    let mut missing = Vec::new();
    {
        let mut tc = thumb_cache.lock().unwrap();
        let mut cache_dirty = false;
        for ch in &channels {
            if let Some(av) = &ch.avatar_url {
                if tc
                    .channel_avatars
                    .insert(ch.browse_id.clone(), av.clone())
                    .as_deref()
                    != Some(av.as_str())
                {
                    cache_dirty = true;
                }
            }
        }
        for pl in &mut playlists {
            let key = pl.browse_id.strip_prefix("VL").unwrap_or(&pl.browse_id);
            if let Some(thumb) = &pl.thumbnail_url {
                if tc
                    .playlist_thumbs
                    .insert(key.to_owned(), thumb.clone())
                    .as_deref()
                    != Some(thumb.as_str())
                {
                    cache_dirty = true;
                }
            } else if let Some(cached) = tc.playlist_thumbs.get(key) {
                pl.thumbnail_url = Some(cached.clone());
            } else if !pl.browse_id.is_empty() {
                missing.push(pl.browse_id.clone());
            }
        }
        if cache_dirty {
            tc.save(&data_dir);
        }
    }

    let _ = resp_tx.send(Response::GuideLoaded {
        channels,
        playlists,
    });
    wake();

    if !missing.is_empty() {
        let resolved =
            innertube::fetch_missing_playlist_thumbs(&http, missing, &cfg, &session).await;
        if !resolved.is_empty() {
            {
                let mut tc = thumb_cache.lock().unwrap();
                for (pid, url) in &resolved {
                    tc.playlist_thumbs.insert(pid.clone(), url.clone());
                }
                tc.save(&data_dir);
            }
            let _ = resp_tx.send(Response::PlaylistThumbsResolved(resolved));
            wake();
        }
    }
}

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

    pub fn cancel_proxy_url(&self, url: &str) {
        if let Some(p) = &self.proxy {
            p.cancel_url(url);
        }
    }

    pub fn cancel_idle_proxy_sessions(&self) {
        if let Some(p) = &self.proxy {
            p.cancel_idle_sessions();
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

                    if let Some(ref s) = session {
                        // Refresh account display name/avatar/channel_id in the background so
                        // startup Home & Watch auto-resume are never blocked on an extra RTT.
                        {
                            let http_acc = http.clone();
                            let cfg_acc = cfg.clone();
                            let mut s_acc = s.clone();
                            let dir_acc = dir_clone.clone();
                            let tx_acc = resp_tx.clone();
                            let wake_acc = wake.clone();
                            tokio::spawn(async move {
                                if let Some((name, avatar, channel_id)) =
                                    innertube::fetch_account_info(&http_acc, &cfg_acc, &s_acc).await
                                {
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
                                        let _ = tx_acc.send(Response::SignedIn {
                                            name: Some(name),
                                            avatar,
                                            channel_id: s_acc.account_channel_id.clone(),
                                            restored: true,
                                        });
                                        wake_acc();
                                    }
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
                        let tc_sub = thumb_cache.clone();
                        tokio::spawn(async move {
                            let (sub_res, unseen_res) = tokio::join!(
                                innertube::subscriptions_feed(&http_sub, None, &cfg_sub, &s_sub),
                                innertube::fetch_unseen_notification_count(
                                    &http_sub, &cfg_sub, &s_sub
                                ),
                            );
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

                    let shared_session = Arc::new(Mutex::new(session));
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
                                        if !append {
                                            *latest_home_items.lock().unwrap() = items.clone();
                                        }
                                        let _ = resp_tx.send(Response::HomeLoaded {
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
                                        let _ = resp_tx.send(Response::Error(format!(
                                            "Home feed failed: {e:#}"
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
                            Request::LoadTrending => {
                                match innertube::trending_feed(&http, &cfg, session.as_ref()).await {
                                    Ok(FeedPage {
                                        items,
                                        visitor_data,
                                        ..
                                    }) => {
                                        if visitor_data.is_some() {
                                            cfg.visitor_data = visitor_data;
                                        }
                                        let _ = resp_tx.send(Response::TrendingLoaded { items });
                                    }
                                    Err(e) => {
                                        let _ = resp_tx.send(Response::Error(format!(
                                            "Trending feed failed: {e:#}"
                                        )));
                                    }
                                }
                                wake();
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
                                            channel_id,
                                            info,
                                            items,
                                            posts,
                                            chips,
                                            continuation,
                                            append,
                                        });
                                    }
                                    Err(e) => {
                                        let _ = resp_tx.send(Response::Error(format!(
                                            "Channel load failed: {e:#}"
                                        )));
                                    }
                                }
                                wake();
                            }
                            Request::SearchChannel {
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
                                                channel_id,
                                                query,
                                                items,
                                                continuation,
                                                append,
                                            });
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::Error(format!(
                                                "Channel search failed: {e:#}"
                                            )));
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
                                        &text,
                                        &params,
                                        &cfg_clone,
                                        &s,
                                    )
                                    .await
                                    {
                                        Ok(()) => {
                                            let _ = resp_tx.send(Response::CommentReplyPosted {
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
                                        });
                                        wake();
                                    }
                                });
                            }
                            Request::RefreshLiveChat { video_id } => {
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
                                    match innertube::create_playlist(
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
                                        Ok(()) => {
                                            let _ = resp_tx.send(Response::PlaylistCreated {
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
                                    let menu_res = innertube::fetch_notifications_menu(
                                        &http, &cfg_clone, &s,
                                    )
                                    .await;
                                    match menu_res {
                                        Ok((items, unseen_count, seen_params))
                                            if items.len() >= 8 =>
                                        {
                                            let _ = resp_tx.send(Response::NotificationsLoaded {
                                                items,
                                                unseen_count,
                                                seen_params,
                                            });
                                        }
                                        native_sparse_or_err => {
                                            let (native_items, native_unseen, native_seen_params) =
                                                match native_sparse_or_err {
                                                    Ok((it, un, sp)) => (it, un, sp),
                                                    Err(_) => (Vec::new(), 0, None),
                                                };
                                            let sub_res = innertube::subscriptions_feed(
                                                &http, None, &cfg_clone, &s,
                                            )
                                            .await;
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
                                                        let fetched =
                                                            innertube::fetch_channel_avatars(
                                                                &http,
                                                                missing_cids,
                                                                &cfg_clone,
                                                                Some(&s),
                                                            )
                                                            .await;
                                                        if !fetched.is_empty() {
                                                            for n in &mut sub_notifs {
                                                                if n.channel_avatar_url.is_none() {
                                                                    if let Some(cid) =
                                                                        &n.channel_id
                                                                    {
                                                                        if let Some(av) =
                                                                            fetched.get(cid)
                                                                        {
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
                                                    let mut merged = native_items;
                                                    let existing_vids: std::collections::HashSet<
                                                        String,
                                                    > = merged
                                                        .iter()
                                                        .filter_map(|n| n.video_id.clone())
                                                        .collect();
                                                    let had_native = !merged.is_empty();
                                                    for sn in sub_notifs {
                                                        if sn
                                                            .video_id
                                                            .as_ref()
                                                            .is_some_and(|v| {
                                                                existing_vids.contains(v)
                                                            })
                                                        {
                                                            continue;
                                                        }
                                                        merged.push(sn);
                                                    }
                                                    // Merge into a single unified chronological feed:
                                                    // active Live streams first, then newest uploads/memberships
                                                    // by publish age (so 8-day-old membership alerts don't bury
                                                    // fresh uploads from minutes ago).
                                                    for item in &mut merged {
                                                        item.section = None;
                                                    }
                                                    merged.sort_by_key(|n| {
                                                        let age = innertube::publish_age_minutes(
                                                            &n.sent_time_text,
                                                        )
                                                        .unwrap_or(u64::MAX / 2);
                                                        let active_live =
                                                            n.is_live && age <= 12 * 60;
                                                        (!active_live, age)
                                                    });
                                                    let _ = resp_tx.send(
                                                        Response::NotificationsLoaded {
                                                            items: merged,
                                                            unseen_count: if had_native {
                                                                native_unseen
                                                            } else {
                                                                sub_unseen
                                                            },
                                                            seen_params: native_seen_params,
                                                        },
                                                    );
                                                }
                                                Err(sub_err) => {
                                                    if !native_items.is_empty() {
                                                        let _ = resp_tx.send(
                                                            Response::NotificationsLoaded {
                                                                items: native_items,
                                                                unseen_count: native_unseen,
                                                                seen_params: native_seen_params,
                                                            },
                                                        );
                                                    } else {
                                                        let _ = resp_tx.send(Response::Error(
                                                            format!(
                                                                "Notifications load failed: {sub_err:#}"
                                                            ),
                                                        ));
                                                    }
                                                }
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
                            } => {
                                let append = continuation.is_some();
                                match innertube::search(
                                    &http,
                                    &query,
                                    params.as_deref(),
                                    continuation.as_deref(),
                                    &cfg,
                                    session.as_ref(),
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
                                        let _ = resp_tx.send(Response::Error(format!(
                                            "Search failed: {e:#}"
                                        )));
                                    }
                                }
                                wake();
                            }
                            Request::SearchSuggest { query } => {
                                tokio::spawn(async move {
                                    if let Ok(suggestions) =
                                        innertube::search_suggestions(&http, &query).await
                                    {
                                        let _ = resp_tx.send(Response::SearchSuggestions {
                                            query,
                                            suggestions,
                                        });
                                        wake();
                                    }
                                });
                            }
                            Request::DownloadVideo {
                                video_id,
                                title,
                                audio_only,
                                max_height,
                                output_dir,
                            } => {
                                let cookie = session.as_ref().map(|s| s.cookie.clone());
                                tokio::spawn(async move {
                                    let vid_prog = video_id.clone();
                                    let tx_prog = resp_tx.clone();
                                    let wake_prog = wake.clone();
                                    let result = ytdlp::download_video(
                                        &http,
                                        &data_dir,
                                        output_dir.as_deref(),
                                        cookie.as_deref(),
                                        &video_id,
                                        audio_only,
                                        max_height,
                                        move |progress| {
                                            let _ = tx_prog.send(Response::DownloadProgress {
                                                video_id: vid_prog.clone(),
                                                audio_only,
                                                progress,
                                            });
                                            wake_prog();
                                        },
                                    )
                                    .await
                                    .map_err(|e| format!("{e:#}"));
                                    let _ = resp_tx.send(Response::VideoDownloaded {
                                        video_id,
                                        audio_only,
                                        title,
                                        result,
                                    });
                                    wake();
                                });
                            }
                            Request::Watch {
                                video_id,
                                quality,
                                sync_history,
                            } => {
                                let cfg_clone = cfg.clone();
                                let sess_clone = session.clone();
                                let proxy_clone = proxy.clone();
                                let play_gen = cursor_bg.generation.fetch_add(1, Ordering::AcqRel) + 1;
                                cursor_bg.update(0.0, false);
                                cursor_bg.notify.notify_waiters();
                                let cur_clone = cursor_bg.clone();
                                tokio::spawn(async move {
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
                                            let resolved = resolve_watch(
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
                                                0,
                                                true,
                                                Some((&resp_tx, &wake)),
                                            )
                                            .await;
                                            if let Ok(Response::WatchReady {
                                                ref data,
                                                used_ytdlp,
                                                ref stream_source,
                                                ..
                                            }) = resolved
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
                                    match res {
                                        Ok(res) => {
                                            let _ = resp_tx.send(res);
                                            wake();
                                            if sync_history {
                                                if let Some(sess) = sess_clone {
                                                    tokio::spawn(async move {
                                                        report_history_loop(
                                                            http,
                                                            data_dir,
                                                            video_id,
                                                            cfg_clone,
                                                            sess,
                                                            cur_clone,
                                                            play_gen,
                                                        )
                                                        .await;
                                                    });
                                                }
                                            }
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::Error(format!(
                                                "Playback failed: {e:#}"
                                            )));
                                            wake();
                                        }
                                    }
                                });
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
                                        let cache = hover_cache.lock().await;
                                        if let Some((v_url, a_url, dur, is_live, cached_h, at)) =
                                            cache.get(&video_id)
                                        {
                                            if *cached_h == max_height
                                                && at.elapsed()
                                                    < std::time::Duration::from_secs(5 * 60)
                                            {
                                                if hover_gen.load(Ordering::Relaxed) == my_gen {
                                                    let _ = resp_tx.send(
                                                        Response::HoverPreviewReady {
                                                            video_id,
                                                            video_url: v_url.clone(),
                                                            audio_url: a_url.clone(),
                                                            duration_secs: *dur,
                                                            is_live: *is_live,
                                                        },
                                                    );
                                                    wake();
                                                }
                                                return;
                                            }
                                        }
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
                                                    cache.remove(&oldest_k);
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
                                                        cache.remove(&oldest_k);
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
                            } => {
                                let cfg_clone = cfg.clone();
                                let sess_clone = session.clone();
                                let proxy_clone = proxy.clone();
                                tokio::spawn(async move {
                                    // Always invalidate stale cached URLs when recovering/reloading.
                                    watch_cache.lock().await.remove(&video_id);
                                    short_cache.lock().await.remove(&video_id);
                                    hover_cache.lock().await.remove(&video_id);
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
                                        // Only bypass anonymous clients on an actual 403 on an anon stream,
                                        // not on transient Tab 2 init stalls or live rejoins.
                                        bypass_anon && sess_clone.is_some(),
                                        true,
                                        Some((&resp_tx, &wake)),
                                    )
                                    .await
                                    {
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
                                        login::Outcome::Cookie(cookie) => {
                                            let mut s = Session::from_cookie(cookie);
                                            cfg = innertube::fetch_web_config(&http, Some(&s))
                                                .await;
                                            if let Some((name, avatar, channel_id)) =
                                                innertube::fetch_account_info(&http, &cfg, &s).await
                                            {
                                                s.account_name = Some(name);
                                                s.account_avatar = avatar;
                                                s.account_channel_id = channel_id;
                                            }
                                            s.save(&data_dir);
                                            let saved =
                                                Session::save_account_snapshot(&s, &data_dir);
                                            let _ =
                                                resp_tx.send(Response::SavedAccountsUpdated(saved));
                                            let name = s.account_name.clone();
                                            let avatar = s.account_avatar.clone();
                                            let channel_id = s.account_channel_id.clone();
                                            *shared_session.lock().unwrap() = Some(s.clone());
                                            auth_epoch_bg.fetch_add(1, Ordering::SeqCst);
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
                                let picked = saved.into_iter().find(|s| {
                                    s.matches_account(channel_id.as_deref(), name.as_deref())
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
                                    Some(mut s) => {
                                        cfg = innertube::fetch_web_config(&http, Some(&s)).await;
                                        if let Some((acct_name, avatar, acct_cid)) =
                                            innertube::fetch_account_info(&http, &cfg, &s).await
                                        {
                                            s.account_name = Some(acct_name);
                                            s.account_avatar = avatar;
                                            s.account_channel_id = acct_cid;
                                            s.save(&data_dir);
                                            let r_name = s.account_name.clone();
                                            let r_avatar = s.account_avatar.clone();
                                            let r_cid = s.account_channel_id.clone();
                                            *shared_session.lock().unwrap() = Some(s.clone());
                                            auth_epoch_bg.fetch_add(1, Ordering::SeqCst);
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
                                        } else {
                                            let rem = Session::remove_saved_account(
                                                s.account_channel_id.as_deref(),
                                                s.account_name.as_deref(),
                                                &data_dir,
                                            );
                                            let _ = resp_tx
                                                .send(Response::SavedAccountsUpdated(rem));
                                            let _ = resp_tx.send(Response::Error(
                                                "Saved Google session expired — please sign in via browser".to_owned(),
                                            ));
                                        }
                                    }
                                }
                                wake();
                            }
                            Request::RemoveSavedAccount { channel_id, name } => {
                                let rem = Session::remove_saved_account(
                                    channel_id.as_deref(),
                                    name.as_deref(),
                                    &data_dir,
                                );
                                let _ = resp_tx.send(Response::SavedAccountsUpdated(rem));
                                wake();
                            }
                            Request::SignOut { keep_browser_login } => {
                                let prev = shared_session.lock().unwrap().take();
                                auth_epoch_bg.fetch_add(1, Ordering::SeqCst);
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
                                cfg = innertube::fetch_web_config(&http, None).await;
                                let _ = resp_tx.send(Response::SignedOut {
                                    kept_browser_login: keep_browser_login,
                                });
                                wake();
                            }
                            Request::ForgetLoginBrowser => {
                                let dir = data_dir.clone();
                                Session::clear_saved_accounts(&dir);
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
                                tokio::spawn(async move {
                                    let (ejs_res, ytdlp_res) = tokio::join!(
                                        jsc_cli.update_solver(&http),
                                        ytdlp::update_ytdlp(&http, &data_dir)
                                    );
                                    watch_cache.lock().await.clear();
                                    short_cache.lock().await.clear();
                                    hover_cache.lock().await.clear();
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
                            Request::ClearTempCaches => {
                                tokio::spawn(async move {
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
                            Request::LoadAmbientArt { key, url } => {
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
                                        blur_ambient_art(&bytes)
                                    })
                                    .await
                                    .ok()
                                    .flatten();
                                    if let Some((
                                        (width, height, rgba),
                                        (tiled_width, tiled_height, tiled_rgba),
                                        palette,
                                    )) = ok
                                    {
                                        let _ = resp_tx.send(Response::AmbientArtReady {
                                            key,
                                            width,
                                            height,
                                            rgba,
                                            tiled_width,
                                            tiled_height,
                                            tiled_rgba,
                                            palette,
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
                                    let _ = resp_tx.send(Response::RelatedChipLoaded {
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
                                video_id,
                                video_title,
                                video_duration,
                                cues,
                                config,
                                force_refresh,
                            } => {
                                tokio::spawn(async move {
                                    match crate::ai_cut::analyze_transcript_for_cuts(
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
                                        Ok((segments, model, from_cache)) => {
                                            let _ = resp_tx.send(Response::AiCutReady {
                                                video_id,
                                                segments,
                                                model,
                                                from_cache,
                                                error: None,
                                            });
                                        }
                                        Err(e) => {
                                            let _ = resp_tx.send(Response::AiCutReady {
                                                video_id,
                                                segments: Vec::new(),
                                                model: config.active_model().to_owned(),
                                                from_cache: false,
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

async fn rotate_cookies_loop(
    http: reqwest::Client,
    shared_session: Arc<Mutex<Option<Session>>>,
    auth_epoch: Arc<AtomicU64>,
    data_dir: PathBuf,
    resp_tx: Sender<Response>,
    wake: Arc<dyn Fn() + Send + Sync>,
) {
    tokio::time::sleep(std::time::Duration::from_secs(15)).await;
    loop {
        let cur = shared_session.lock().unwrap().clone();
        if let Some(sess) = cur {
            match sess.rotate(&http).await {
                Ok(lines) => {
                    let updated = {
                        let mut guard = shared_session.lock().unwrap();
                        if let Some(ref active) = *guard {
                            if let Some(next) =
                                active.updated(lines.iter().map(String::as_str))
                            {
                                *guard = Some(next.clone());
                                Some(next)
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    };
                    if let Some(s) = updated {
                        s.save(&data_dir);
                    }
                }
                Err(e) if e.is::<crate::auth::RevokedError>() => {
                    *shared_session.lock().unwrap() = None;
                    auth_epoch.fetch_add(1, Ordering::SeqCst);
                    Session::clear(&data_dir);
                    let _ = resp_tx.send(Response::SessionRevoked);
                    wake();
                }
                Err(e) => {
                    log::warn!("cookie rotation skipped (transient): {e:#}");
                }
            }
        }
        tokio::time::sleep(std::time::Duration::from_secs(480)).await;
    }
}

async fn report_history_loop(
    http: reqwest::Client,
    data_dir: PathBuf,
    video_id: String,
    cfg: WebConfig,
    session: Session,
    cursor: Arc<PlaybackCursor>,
    generation: u64,
) {
    let sts = innertube::fetch_signature_timestamp(&http, &data_dir).await;
    let Ok(w) = innertube::report_play(&http, &video_id, &cfg, &session, sts).await else {
        log::warn!("failed to report play for {video_id}");
        return;
    };

    let started = std::time::Instant::now();
    let mut flush = w.flush_at.iter().copied();
    let mut due = flush.next().unwrap_or(w.flush_every);
    let mut from = cursor.pos_secs();
    let mut at = from;

    loop {
        tokio::select! {
            _ = tokio::time::sleep(std::time::Duration::from_secs(1)) => {}
            _ = cursor.notify.notified() => {}
        }
        let completed_pos = cursor.completed_pos_for(generation);
        let gone = cursor.generation.load(Ordering::Acquire) != generation
            || completed_pos.is_some();
        if let Some(done_pos) = completed_pos {
            at = at.max(done_pos);
        } else if !gone && !cursor.paused.load(Ordering::Relaxed) {
            let now = cursor.pos_secs();
            if now < at || now > at + 5.0 {
                from = now;
            }
            at = now;
        }
        let elapsed = started.elapsed().as_secs();
        if !gone && elapsed < due {
            continue;
        }
        if at > from || gone {
            if let Err(e) = innertube::report_watchtime(
                &http,
                &w,
                &session,
                from,
                at,
                started.elapsed().as_secs_f64(),
                gone,
            )
            .await
            {
                log::warn!("watchtime report failed for {video_id}: {e:#}");
            }
            from = at;
        }
        if gone {
            return;
        }
        due = flush.next().unwrap_or(due + w.flush_every);
    }
}

/// Populates or upgrades `data.video_formats` from `data.hls_url` when live, when no direct
/// video formats were returned, or when direct formats are capped at <=360p (e.g. progressive
/// `itag 18` alongside an HD VisionOS/Safari HLS master manifest).
async fn populate_hls_variants_if_needed(
    http: &reqwest::Client,
    data: &mut WatchData,
    ua: &str,
) -> bool {
    let Some(hls) = data.hls_url.as_deref() else {
        return false;
    };
    let cur_max_h = max_watch_height(data);
    let cur_tiers: std::collections::HashSet<u32> = data
        .video_formats
        .iter()
        .map(|f| f.quality_class())
        .collect();
    // Always inspect HLS when we have fewer than 6 resolution tiers or are below 4K,
    // so 2160p 4K / 1440p HD / 480p / 240p / 144p are never hidden behind a 3-format fallback.
    if !data.is_live && cur_tiers.len() >= 6 && cur_max_h >= 2160 {
        return false;
    }
    let (fmts, audio) = innertube::fetch_hls_variants_with_ua(
        crate::proxy::client_for_url(http, hls),
        hls,
        ua,
    )
    .await;
    let hls_max_h = fmts.iter().map(|f| f.quality_class()).max().unwrap_or(0);
    let hls_tiers: std::collections::HashSet<u32> =
        fmts.iter().map(|f| f.quality_class()).collect();
    let hls_only_dubbed_muxed = audio.is_empty()
        && !fmts.is_empty()
        && fmts
            .iter()
            .all(|f| f.has_audio && innertube::url_is_dubbed_audio(&f.url));
    let upgraded = !fmts.is_empty()
        && !(hls_only_dubbed_muxed && !data.video_formats.is_empty())
        && (data.is_live
            || data.video_formats.is_empty()
            || hls_max_h > cur_max_h
            || hls_tiers.len() > cur_tiers.len());
    if upgraded {
        data.video_formats = fmts;
    }
    if (data.is_live
        || data.audio_tracks.is_empty()
        || data.video_formats.is_empty()
        || (upgraded
            && data.video_formats.iter().any(|f| !f.has_audio)
            && audio.len() >= data.audio_tracks.len()))
        && !audio.is_empty()
    {
        data.audio_url = audio.first().map(|t| t.url.clone());
        data.audio_content_length = 0;
        data.audio_tracks = audio;
    }
    upgraded
}

fn apply_ytdlp_streams(
    data: &mut WatchData,
    yt: ytdlp::YtdlpStreams,
    quality: PreferredQuality,
    proxy: Option<&StreamProxy>,
    prefetch_blocks: usize,
) -> (String, Option<String>, Option<usize>) {
    let ua = yt.user_agent.as_deref().unwrap_or("");
    let wrap_yt = |url: &str, len: u64| -> String {
        let is_hls = url.contains(".m3u8") || url.contains("/manifest/hls");
        match proxy {
            Some(p) if !is_hls => {
                if prefetch_blocks > 0 {
                    p.register_prefetch_blocks_with_ua(url, len, ua, prefetch_blocks)
                } else {
                    p.register_with_ua(url, len, ua)
                }
            }
            _ => url.to_owned(),
        }
    };
    if !yt.video_formats.is_empty() {
        data.video_formats = yt.video_formats;
    }
    if !yt.audio_tracks.is_empty() {
        data.audio_tracks = yt.audio_tracks;
    }
    if yt.audio_url.is_some() {
        data.audio_url = yt.audio_url.clone();
        data.audio_content_length = yt.audio_content_length;
    }
    if yt.hls_url.is_some() {
        data.hls_url = yt.hls_url.clone();
    }
    if let Some(live) = yt.is_live {
        data.is_live = live;
    }
    if data.is_live {
        if let Some(hls) = data.hls_url.clone() {
            let hint_idx = if quality != PreferredQuality::Best4K {
                pick_format_index(&data.video_formats, quality.max_height())
            } else {
                None
            };
            let proxied = proxy
                .map(|p| p.register_hls(&hls, quality.max_height(), true))
                .unwrap_or(hls);
            return (proxied, None, hint_idx);
        }
    }
    let fmt_idx = pick_format_index(&data.video_formats, quality.max_height());
    let (v_url, a_url) = if let Some(idx) = fmt_idx {
        let fmt = &data.video_formats[idx];
        let v = wrap_yt(&fmt.url, fmt.content_length);
        let a = if fmt.has_audio {
            None
        } else {
            data.audio_url
                .as_deref()
                .map(|u| wrap_yt(u, data.audio_content_length))
        };
        (v, a)
    } else if yt.video_url.contains(".m3u8") || yt.video_url.contains("/manifest/hls") {
        let a = yt
            .audio_url
            .as_deref()
            .map(|u| wrap_yt(u, yt.audio_content_length));
        (yt.video_url, a)
    } else {
        (
            wrap_yt(&yt.video_url, yt.video_content_length),
            yt.audio_url
                .as_deref()
                .map(|u| wrap_yt(u, yt.audio_content_length)),
        )
    };
    (v_url, a_url, fmt_idx)
}

async fn anon_visitor_data(
    http: &reqwest::Client,
    cfg: &WebConfig,
    session: Option<&Session>,
) -> String {
    if session.is_none() {
        if let Some(v) = cfg.visitor_data.as_deref().filter(|s| !s.is_empty()) {
            return v.to_owned();
        }
    }
    static CACHED: tokio::sync::Mutex<Option<(String, std::time::Instant)>> =
        tokio::sync::Mutex::const_new(None);
    {
        let g = CACHED.lock().await;
        if let Some((v, at)) = g.as_ref() {
            if at.elapsed() < std::time::Duration::from_secs(30 * 60) && !v.is_empty() {
                return v.clone();
            }
        }
    }
    let vd = innertube::fetch_web_config(http, None)
        .await
        .visitor_data
        .filter(|s| !s.is_empty())
        .or_else(|| cfg.visitor_data.clone())
        .unwrap_or_default();
    if !vd.is_empty() {
        *CACHED.lock().await = Some((vd.clone(), std::time::Instant::now()));
    }
    vd
}

async fn mint_po_tokens_if_needed(
    http: &reqwest::Client,
    cfg: &WebConfig,
    session: Option<&Session>,
    potoken: &PoTokenClient,
    video_id: &str,
) -> Option<(String, crate::potoken::PoTokens)> {
    let vd = anon_visitor_data(http, cfg, session).await;
    if vd.is_empty() {
        log::warn!("potoken: visitor_data unavailable, skipping mint");
        return None;
    }
    match potoken.mint(&vd, video_id).await {
        Ok(toks) => {
            log::info!("potoken: minted anon BotGuard PO tokens for {video_id}");
            Some((vd, toks))
        }
        Err(e) => {
            log::warn!("potoken: anon mint failed for {video_id}: {e:#}");
            None
        }
    }
}

async fn mint_auth_po_tokens_if_needed(
    cfg: &WebConfig,
    potoken: &PoTokenClient,
    video_id: &str,
) -> Option<crate::potoken::PoTokens> {
    let Some(bind_id) = cfg.auth_po_binding_id() else {
        log::warn!("potoken: no DATASYNC_ID / visitor_data for signed-in mint");
        return None;
    };
    match potoken.mint(bind_id, video_id).await {
        Ok(toks) => {
            log::info!("potoken: minted authenticated BotGuard PO tokens for {video_id}");
            Some(toks)
        }
        Err(e) => {
            log::warn!("potoken: authenticated mint failed for {video_id}: {e:#}");
            None
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn resolve_ytdlp_with_potoken(
    http: &reqwest::Client,
    data_dir: &Path,
    video_id: &str,
    max_height: u32,
    cfg: &WebConfig,
    session: Option<&Session>,
    potoken: &PoTokenClient,
    po_mode: PoTokenMode,
    blocked_hint: bool,
    prefer_cookies_for_auth: bool,
    existing_pot: Option<(String, crate::potoken::PoTokens)>,
) -> anyhow::Result<ytdlp::YtdlpStreams> {
    let cookie = session.map(|s| s.cookie.as_str());
    let eager_pot = if existing_pot.is_some() {
        existing_pot
    } else if prefer_cookies_for_auth {
        None
    } else {
        match po_mode {
            PoTokenMode::On => mint_po_tokens_if_needed(http, cfg, session, potoken, video_id).await,
            PoTokenMode::Auto if blocked_hint => {
                mint_po_tokens_if_needed(http, cfg, session, potoken, video_id).await
            }
            _ => None,
        }
    };

    let res = ytdlp::resolve_video(
        http,
        data_dir,
        cookie,
        video_id,
        max_height,
        eager_pot.as_ref().map(|(_, t)| t),
        eager_pot.as_ref().map(|(vd, _)| vd.as_str()),
        prefer_cookies_for_auth,
    )
    .await;

    match res {
        Ok(s) => Ok(s),
        Err(err) => {
            let msg = format!("{err:#}");
            if po_mode == PoTokenMode::Auto
                && eager_pot.is_none()
                && ytdlp::needs_potoken_retry(&msg)
            {
                if let Some((vd, pot)) =
                    mint_po_tokens_if_needed(http, cfg, session, potoken, video_id).await
                {
                    return ytdlp::resolve_video(
                        http,
                        data_dir,
                        cookie,
                        video_id,
                        max_height,
                        Some(&pot),
                        Some(&vd),
                        false,
                    )
                    .await;
                }
            }
            Err(err)
        }
    }
}

fn is_hard_unplayable_error(msg: &str) -> bool {
    let lc = msg.to_ascii_lowercase();
    lc.contains("members on level")
        || lc.contains("members-only")
        || lc.contains("this video is private")
        || lc.contains("not made this video available in your country")
        || lc.contains("this video has been removed")
        || lc.contains("this video is unavailable")
}

/// Detects YouTube's `LIVE_STREAM_OFFLINE` playability state (scheduled livestream / premiere
/// waiting room) and extracts the clean human-readable countdown/waiting message.
fn parse_live_stream_offline_reason(msg: &str) -> Option<String> {
    if let Some(idx) = msg.find("LIVE_STREAM_OFFLINE") {
        let rest = msg[idx + "LIVE_STREAM_OFFLINE".len()..]
            .trim_start_matches(|c: char| c == ':' || c.is_whitespace());
        let clean = rest.lines().next().unwrap_or("").trim();
        return Some(if clean.is_empty() {
            "This live event hasn't started yet.".to_owned()
        } else {
            clean.to_owned()
        });
    }
    let lc = msg.to_ascii_lowercase();
    if lc.contains("this live event will begin")
        || lc.contains("live event will begin in")
        || lc.contains("premieres in ")
        || lc.contains("premiere will begin")
    {
        let clean = msg
            .split_once("]:")
            .map(|(_, r)| r)
            .unwrap_or(msg)
            .trim();
        return Some(clean.to_owned());
    }
    None
}

async fn build_waiting_room_response(
    http: &reqwest::Client,
    video_id: &str,
    cfg: &WebConfig,
    session: Option<&Session>,
    existing_next: Option<&serde_json::Value>,
    reason: String,
) -> Response {
    let fetched_next = if existing_next.is_some() {
        None
    } else {
        innertube::fetch_next_json(http, video_id, cfg, session).await
    };
    let next_ref = existing_next.or(fetched_next.as_ref());
    let mut data = next_ref
        .and_then(|n| innertube::watch_data_from_next(video_id, n))
        .unwrap_or_else(|| WatchData {
            id: video_id.to_owned(),
            title: format!("Upcoming Live ({video_id})"),
            channel: String::new(),
            channel_id: None,
            channel_avatar_url: None,
            subscribers_text: String::new(),
            views_text: String::new(),
            published_text: String::new(),
            likes_text: String::new(),
            dislikes_text: None,
            is_liked: false,
            is_disliked: false,
            is_subscribed: false,
            notifications: ChannelNotificationParams::default(),
            description: String::new(),
            duration_secs: 0.0,
            video_formats: Vec::new(),
            audio_url: None,
            audio_content_length: 0,
            audio_tracks: Vec::new(),
            hls_url: None,
            captions: Vec::new(),
            translation_languages: Vec::new(),
            transcript_params: None,
            chapters: Vec::new(),
            heatmap: Vec::new(),
            storyboard: None,
            comments_token: None,
            live_chat_token: None,
            related: Vec::new(),
            related_chips: Vec::new(),
            related_continuation: None,
            is_live: true,
            upcoming_waiting_message: None,
            is_members_only: false,
            resume_secs: None,
            loudness_db: None,
        });
    data.is_live = true;
    data.upcoming_waiting_message = Some(reason);
    Response::WatchReady {
        data: Box::new(data),
        selected_video_url: String::new(),
        selected_audio_url: None,
        selected_format_idx: None,
        used_ytdlp: false,
        stream_source: "Waiting Room".to_owned(),
    }
}

fn summarize_probe_url(url: &str) -> String {
    let Ok(u) = reqwest::Url::parse(url) else {
        return "invalid".to_owned();
    };
    let host = u.host_str().unwrap_or("?");
    let path = u.path();
    let mut itag = None;
    let mut client = None;
    let mut has_n = path.contains("/n/");
    let mut has_pot = path.contains("/pot/");
    let mut has_sig = path.contains("/signature/") || path.contains("/sig/");
    for (k, v) in u.query_pairs() {
        match k.as_ref() {
            "itag" => itag = Some(v.into_owned()),
            "c" => client = Some(v.into_owned()),
            "n" => has_n = true,
            "pot" => has_pot = true,
            "sig" | "signature" | "lsig" => has_sig = true,
            _ => {}
        }
    }
    let ip_fam = match crate::proxy::ip_family_of_url(url) {
        Some(crate::proxy::IpFamily::V4) => "v4",
        Some(crate::proxy::IpFamily::V6) => "v6",
        None => "-",
    };
    format!(
        "host={host} ip={ip_fam} c={} itag={} n={has_n} sig={has_sig} pot={has_pot}",
        client.as_deref().unwrap_or("-"),
        itag.as_deref().unwrap_or("-")
    )
}

async fn probe_url_ok(http: &reqwest::Client, url: &str, ua: &str) -> bool {
    if url.contains(".m3u8") || url.contains("/manifest/hls") {
        let Ok(resp) = crate::proxy::client_for_url(http, url)
            .get(url)
            .header("User-Agent", ua)
            .timeout(std::time::Duration::from_secs(4))
            .send()
            .await
        else {
            return false;
        };
        if !resp.status().is_success() {
            log::warn!(
                "probe_url_ok: HLS master HTTP {} ({})",
                resp.status().as_u16(),
                summarize_probe_url(url)
            );
            return false;
        }
        let Ok(master_text) = resp.text().await else {
            return false;
        };
        // If `url` is already a media playlist (contains `#EXTINF:`), probe a media segment
        // directly (first segment for VODs with ENDLIST, last live-edge segment for live).
        if master_text.contains("#EXTINF:") {
            let is_vod_playlist = master_text.contains("#EXT-X-ENDLIST");
            let seg_line = if is_vod_playlist {
                master_text
                    .lines()
                    .map(str::trim)
                    .find(|l| !l.is_empty() && !l.starts_with('#'))
            } else {
                master_text
                    .lines()
                    .rev()
                    .map(str::trim)
                    .find(|l| !l.is_empty() && !l.starts_with('#'))
            };
            if let Some(seg_line) = seg_line {
                let seg_abs = reqwest::Url::parse(url)
                    .ok()
                    .and_then(|b| b.join(seg_line).ok())
                    .map_or_else(|| seg_line.to_owned(), |u| u.to_string());
                if let Ok(s_resp) = crate::proxy::client_for_url(http, &seg_abs)
                    .get(&seg_abs)
                    .header("User-Agent", ua)
                    .timeout(std::time::Duration::from_secs(4))
                    .send()
                    .await
                {
                    let ok = s_resp.status().is_success() || s_resp.status().as_u16() == 206;
                    if !ok {
                        log::warn!(
                            "probe_url_ok: HLS media segment HTTP {} ({})",
                            s_resp.status().as_u16(),
                            summarize_probe_url(&seg_abs)
                        );
                    }
                    return ok;
                }
            }
            return true;
        }
        // Master playlists can return 200 OK even when variant playlists or media segments
        // return HTTP 403 (e.g. WEB+jsc HLS without a valid n/PO token). Probe 1 variant + 1 segment.
        let variant_url = master_text
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty() && !l.starts_with('#'));
        let Some(v_line) = variant_url else {
            return true;
        };
        let v_abs = reqwest::Url::parse(url)
            .ok()
            .and_then(|b| b.join(v_line).ok())
            .map_or_else(|| v_line.to_owned(), |u| u.to_string());
        let Ok(v_resp) = crate::proxy::client_for_url(http, &v_abs)
            .get(&v_abs)
            .header("User-Agent", ua)
            .timeout(std::time::Duration::from_secs(4))
            .send()
            .await
        else {
            return false;
        };
        if !v_resp.status().is_success() {
            log::warn!(
                "probe_url_ok: HLS variant HTTP {} ({})",
                v_resp.status().as_u16(),
                summarize_probe_url(&v_abs)
            );
            return false;
        }
        let Ok(var_text) = v_resp.text().await else {
            return false;
        };
        let is_vod_playlist = var_text.contains("#EXT-X-ENDLIST");
        let seg_line = if is_vod_playlist {
            var_text
                .lines()
                .map(str::trim)
                .find(|l| !l.is_empty() && !l.starts_with('#'))
        } else {
            var_text
                .lines()
                .rev()
                .map(str::trim)
                .find(|l| !l.is_empty() && !l.starts_with('#'))
        };
        if let Some(seg_line) = seg_line {
            let seg_abs = reqwest::Url::parse(&v_abs)
                .ok()
                .and_then(|b| b.join(seg_line).ok())
                .map_or_else(|| seg_line.to_owned(), |u| u.to_string());
            if let Ok(s_resp) = crate::proxy::client_for_url(http, &seg_abs)
                .get(&seg_abs)
                .header("User-Agent", ua)
                .timeout(std::time::Duration::from_secs(4))
                .send()
                .await
            {
                let ok = s_resp.status().is_success() || s_resp.status().as_u16() == 206;
                if !ok {
                    log::warn!(
                        "probe_url_ok: HLS segment HTTP {} ({})",
                        s_resp.status().as_u16(),
                        summarize_probe_url(&seg_abs)
                    );
                }
                return ok;
            }
        }
        return true;
    }
    let sep = if url.contains('?') { '&' } else { '?' };
    let probe_url = if url.contains("range=") {
        url.to_owned()
    } else {
        format!("{url}{sep}range=0-1023")
    };
    match crate::proxy::client_for_url(http, &probe_url)
        .get(&probe_url)
        .header("User-Agent", ua)
        .timeout(std::time::Duration::from_secs(4))
        .send()
        .await
    {
        Ok(resp) => {
            if !resp.status().is_success() {
                log::warn!(
                    "probe_url_ok: stream HTTP {} ({})",
                    resp.status().as_u16(),
                    summarize_probe_url(&probe_url)
                );
                false
            } else {
                true
            }
        }
        Err(_) => true,
    }
}

fn select_and_wrap_watch(
    data: &WatchData,
    quality: PreferredQuality,
    proxy: Option<&StreamProxy>,
    ua: Option<&str>,
    prefetch_blocks: usize,
) -> Option<(String, Option<String>, Option<usize>, String, Option<String>)> {
    select_and_wrap_watch_height(
        data,
        quality.max_height(),
        quality != PreferredQuality::Best4K,
        proxy,
        ua,
        prefetch_blocks,
    )
}

fn select_and_wrap_watch_height(
    data: &WatchData,
    max_height: u32,
    hint_non_4k: bool,
    proxy: Option<&StreamProxy>,
    ua: Option<&str>,
    prefetch_blocks: usize,
) -> Option<(String, Option<String>, Option<usize>, String, Option<String>)> {
    let wrap = |url: &str, len: u64| -> String {
        let is_hls = url.contains(".m3u8") || url.contains("/manifest/hls");
        match proxy {
            Some(p) if !is_hls => match (prefetch_blocks > 0, ua) {
                (true, Some(u)) => p.register_prefetch_blocks_with_ua(url, len, u, prefetch_blocks),
                (true, None) => p.register_prefetch_blocks_with_ua(
                    url,
                    len,
                    crate::innertube::VISIONOS_UA,
                    prefetch_blocks,
                ),
                (false, Some(u)) => p.register_with_ua(url, len, u),
                (false, None) => p.register(url, len),
            },
            _ => url.to_owned(),
        }
    };
    if data.is_live {
        if let Some(hls) = data.hls_url.clone() {
            let hint_idx = if hint_non_4k {
                pick_format_index(&data.video_formats, max_height)
            } else {
                None
            };
            let proxied = proxy
                .map(|p| p.register_hls(&hls, max_height, true))
                .unwrap_or_else(|| hls.clone());
            return Some((proxied, None, hint_idx, hls, None));
        }
    }
    if let Some(idx) = pick_format_index(&data.video_formats, max_height) {
        let fmt = &data.video_formats[idx];
        let raw_v = fmt.url.clone();
        let raw_a = if fmt.has_audio {
            None
        } else {
            data.audio_url.clone()
        };
        let v_url = wrap(&raw_v, fmt.content_length);
        let a_url = raw_a
            .as_deref()
            .map(|u| wrap(u, data.audio_content_length));
        return Some((v_url, a_url, Some(idx), raw_v, raw_a));
    }
    if let Some(hls) = data.hls_url.clone() {
        let proxied = if let Some(p) = proxy {
            if prefetch_blocks > 0 && !data.is_live {
                p.prefetch_hls_short(&hls, max_height);
            }
            p.register_hls(&hls, max_height, data.is_live)
        } else {
            hls.clone()
        };
        return Some((proxied, None, None, hls, None));
    }
    None
}

fn max_watch_height(data: &WatchData) -> u32 {
    data.video_formats
        .iter()
        .map(|f| f.quality_class())
        .max()
        .unwrap_or(0)
}

fn stream_ua_for_source(stream_source: &str, used_ytdlp: bool) -> Option<&'static str> {
    if stream_source.contains("TVHTML5") {
        Some(innertube::TV_UA)
    } else if stream_source.contains("WEB_SAFARI") {
        Some(innertube::WEB_SAFARI_UA)
    } else if used_ytdlp || stream_source.contains("WEB") {
        Some(innertube::WEB_UA)
    } else {
        None
    }
}

async fn probe_and_wrap_solved_watch(
    http: &reqwest::Client,
    data: &WatchData,
    quality: PreferredQuality,
    proxy: Option<&StreamProxy>,
    ua: &str,
    prefetch_blocks: usize,
) -> Option<(String, Option<String>, Option<usize>)> {
    // Select unproxied raw URLs first so preflight HTTP 403s do not trigger speculative proxy prefetches.
    if let Some((_, _, _, raw_v, raw_a)) =
        select_and_wrap_watch(data, quality, None, Some(ua), 0)
    {
        let ok = match raw_a.as_deref() {
            Some(a) => {
                let (vo, ao) = tokio::join!(
                    probe_url_ok(http, &raw_v, ua),
                    probe_url_ok(http, a, ua),
                );
                vo && ao
            }
            None => probe_url_ok(http, &raw_v, ua).await,
        };
        if ok {
            if let Some((v_url, a_url, idx, _, _)) =
                select_and_wrap_watch(data, quality, proxy, Some(ua), prefetch_blocks)
            {
                return Some((v_url, a_url, idx));
            }
        }
    }
    if let Some(hls) = data.hls_url.clone() {
        // Avoid returning a 403-blocked HLS manifest without falling through to PO / yt-dlp.
        if !probe_url_ok(http, &hls, ua).await {
            return None;
        }
        let idx = (quality != PreferredQuality::Best4K)
            .then(|| pick_format_index(&data.video_formats, quality.max_height()))
            .flatten();
        let proxied = if let Some(p) = proxy {
            if prefetch_blocks > 0 && !data.is_live {
                p.prefetch_hls_short(&hls, quality.max_height());
            }
            p.register_hls(&hls, quality.max_height(), data.is_live)
        } else {
            hls
        };
        return Some((proxied, None, idx));
    }
    None
}

static ANON_BOT_BLOCKED_AT: std::sync::Mutex<Option<std::time::Instant>> =
    std::sync::Mutex::new(None);
static TV_AUTH_STATE: OnceLock<tokio::sync::Mutex<Option<TvAuth>>> = OnceLock::new();
static TV_AUTH_LINKED: AtomicBool = AtomicBool::new(false);
static TV_LINK_GEN: AtomicU64 = AtomicU64::new(0);

fn tv_auth_lock() -> &'static tokio::sync::Mutex<Option<TvAuth>> {
    TV_AUTH_STATE.get_or_init(|| tokio::sync::Mutex::new(None))
}

fn tv_auth_is_linked() -> bool {
    TV_AUTH_LINKED.load(Ordering::Relaxed)
}

async fn init_tv_auth(data_dir: &Path) -> bool {
    let loaded = TvAuth::load(data_dir);
    let linked = loaded.is_some();
    *tv_auth_lock().lock().await = loaded;
    TV_AUTH_LINKED.store(linked, Ordering::Relaxed);
    linked
}

async fn set_tv_auth(auth_opt: Option<TvAuth>, data_dir: &Path) {
    match &auth_opt {
        Some(a) => a.save(data_dir),
        None => TvAuth::clear(data_dir),
    }
    TV_AUTH_LINKED.store(auth_opt.is_some(), Ordering::Relaxed);
    *tv_auth_lock().lock().await = auth_opt;
}

async fn get_tv_bearer(http: &reqwest::Client, data_dir: &Path) -> Option<String> {
    if !tv_auth_is_linked() {
        return None;
    }
    let mut guard = tv_auth_lock().lock().await;
    let auth = guard.as_mut()?;
    match auth.valid_access_token(http, data_dir).await {
        Ok(tok) => Some(tok),
        Err(e) => {
            log::warn!("TV OAuth token unavailable: {e:#}");
            None
        }
    }
}

fn anon_recently_bot_blocked() -> bool {
    ANON_BOT_BLOCKED_AT
        .lock()
        .ok()
        .and_then(|g| *g)
        .is_some_and(|at| at.elapsed() < std::time::Duration::from_secs(90))
}

fn mark_anon_bot_blocked() {
    if let Ok(mut g) = ANON_BOT_BLOCKED_AT.lock() {
        *g = Some(std::time::Instant::now());
    }
}

#[allow(clippy::too_many_arguments)]
async fn resolve_web_native(
    http: &reqwest::Client,
    data_dir: &Path,
    video_id: &str,
    quality: PreferredQuality,
    target_h: u32,
    cfg: &WebConfig,
    session: Option<&Session>,
    proxy: Option<&StreamProxy>,
    potoken: &PoTokenClient,
    jsc: &crate::jsc::Solver,
    po_mode: PoTokenMode,
    mut need_pot: bool,
    strict_auth: bool,
    prefetch_blocks: usize,
    allow_potoken: bool,
) -> (
    Option<Response>,
    Option<serde_json::Value>,
    Option<(String, crate::potoken::PoTokens)>,
    Option<String>,
) {
    let anon_blocked = anon_recently_bot_blocked();
    let tv_bearer = if po_mode != PoTokenMode::On {
        get_tv_bearer(http, data_dir).await
    } else {
        None
    };

    // If TV OAuth is linked OR user is signed in (WEB_SAFARI+jsc auth HLS works without PO
    // token), skip upfront BotGuard WebView2 minting; never spawn WebView2 for background prefetches.
    let want_auth_pot = allow_potoken
        && tv_bearer.is_none()
        && session.is_some()
        && po_mode == PoTokenMode::On;
    let want_anon_pot = allow_potoken
        && tv_bearer.is_none()
        && session.is_none()
        && po_mode != PoTokenMode::Off
        && (po_mode == PoTokenMode::On || need_pot || anon_blocked);

    let (next_json, js_res, mut auth_pot, anon_init) = tokio::join!(
        innertube::fetch_next_json(http, video_id, cfg, session),
        jsc.player(http),
        async {
            if want_auth_pot {
                mint_auth_po_tokens_if_needed(cfg, potoken, video_id).await
            } else {
                None
            }
        },
        async {
            if want_anon_pot {
                mint_po_tokens_if_needed(http, cfg, session, potoken, video_id).await
            } else {
                None
            }
        }
    );

    if let Err(e) = &js_res {
        log::warn!("jsc solver unavailable ({e:#}); falling back");
        return (None, next_json, anon_init, None);
    }

    let (mut vd, mut anon_pot) = match anon_init {
        Some((v, p)) => (Some(v), Some(p)),
        None => (None, None),
    };
    let mut sd_fallback: Option<Response> = None;

    // Stage 0 (Signed-in fastest path): WEB_SAFARI+jsc auth HLS without PO token resolves 1080p
    // VODs & live streams directly in ~0.5-1s (faster & more reliable than TVHTML5 OAuth, which
    // YouTube frequently caps at 360p or DRM-flags).
    if session.is_some() && po_mode != PoTokenMode::On {
        let auth_vd = cfg.visitor_data.as_deref().unwrap_or("");
        match innertube::watch_web_safari_solved(
            http,
            video_id,
            cfg,
            session,
            jsc,
            auth_vd,
            None,
            next_json.clone(),
            true,
        )
        .await
        {
            Ok(mut data) => {
                let upgraded_hls =
                    populate_hls_variants_if_needed(http, &mut data, innertube::WEB_SAFARI_UA)
                        .await;
                let max_h = max_watch_height(&data);
                let is_sd_capped = !data.is_live && target_h > 360 && max_h <= 360;
                let attempt_prefetch = if is_sd_capped { 0 } else { prefetch_blocks };
                if let Some((v_url, a_url, idx)) = probe_and_wrap_solved_watch(
                    http,
                    &data,
                    quality,
                    proxy,
                    innertube::WEB_SAFARI_UA,
                    attempt_prefetch,
                )
                .await
                {
                    let has_hls = upgraded_hls || data.hls_url.is_some();
                    let source = if has_hls {
                        "InnerTube (WEB_SAFARI+jsc auth HLS)"
                    } else {
                        "InnerTube (WEB_SAFARI+jsc auth)"
                    };
                    let chosen_raw_v = idx
                        .and_then(|i| data.video_formats.get(i))
                        .map(|f| f.url.as_str())
                        .unwrap_or("");
                    let is_dubbed_only = !data.is_live
                        && data.audio_tracks.is_empty()
                        && (innertube::url_is_dubbed_audio(chosen_raw_v)
                            || innertube::url_is_dubbed_audio(&v_url));
                    let resp = Response::WatchReady {
                        selected_video_url: v_url,
                        selected_audio_url: a_url,
                        selected_format_idx: idx,
                        data: Box::new(data),
                        used_ytdlp: false,
                        stream_source: source.to_owned(),
                    };
                    if is_sd_capped || is_dubbed_only {
                        if is_dubbed_only {
                            log::warn!(
                                "WEB_SAFARI+jsc auth for {video_id} only returned dubbed muxed audio with no track options; keeping as fallback"
                            );
                        } else {
                            log::warn!(
                                "WEB_SAFARI+jsc auth for {video_id} only returned {max_h}p; keeping as SD fallback"
                            );
                        }
                        if sd_fallback.is_none() {
                            sd_fallback = Some(resp);
                        }
                    } else {
                        if po_mode == PoTokenMode::Auto {
                            potoken.close_if_running();
                        }
                        log::info!(
                            "WEB_SAFARI+jsc auth resolved {video_id} (po=false, max={max_h}p)"
                        );
                        return (Some(resp), next_json, None, None);
                    }
                } else {
                    log::warn!("WEB_SAFARI+jsc auth stream for {video_id} (po=false) failed preflight");
                }
            }
            Err(e) => {
                let msg = format!("{e:#}");
                if let Some(reason) = parse_live_stream_offline_reason(&msg) {
                    log::info!("Upcoming livestream waiting room for {video_id}: {reason}");
                    let resp = build_waiting_room_response(
                        http,
                        video_id,
                        cfg,
                        session,
                        next_json.as_ref(),
                        reason,
                    )
                    .await;
                    return (Some(resp), next_json, None, None);
                }
                log::warn!("WEB_SAFARI+jsc auth player for {video_id} (po=false) failed: {msg}");
                if is_hard_unplayable_error(&msg) {
                    return (None, next_json, None, Some(msg));
                }
            }
        }
    }

    // Stage 1 (TV fallback): try TVHTML5+jsc OAuth (if linked), or TVHTML5+jsc with session cookies
    // (matches yt-dlp's `cookies: web_safari/tv` path without requiring PO tokens).
    let tv_attempts: Vec<(bool, Option<&str>, &'static str)> = match (tv_bearer.as_deref(), session.is_some()) {
        (Some(b), true) => vec![
            (false, Some(b), "TVHTML5+jsc OAuth"),
            (true, None, "TVHTML5+jsc cookies"),
        ],
        (Some(b), false) => vec![(false, Some(b), "TVHTML5+jsc OAuth")],
        (None, true) => vec![(true, None, "TVHTML5+jsc cookies")],
        (None, false) => Vec::new(),
    };
    for (use_cookies, bearer_opt, tv_label) in tv_attempts {
        match innertube::watch_tv_solved(
            http,
            video_id,
            cfg,
            session.filter(|_| use_cookies),
            jsc,
            if use_cookies {
                cfg.visitor_data.as_deref().unwrap_or("")
            } else {
                ""
            },
            next_json.clone(),
            use_cookies,
            bearer_opt,
        )
        .await
        {
            Ok(mut data) => {
                let upgraded_hls =
                    populate_hls_variants_if_needed(http, &mut data, innertube::TV_UA).await;
                let max_h = max_watch_height(&data);
                let is_sd_capped = !data.is_live && target_h > 360 && max_h <= 360;
                let attempt_prefetch = if is_sd_capped { 0 } else { prefetch_blocks };
                if let Some((v_url, a_url, idx)) = probe_and_wrap_solved_watch(
                    http,
                    &data,
                    quality,
                    proxy,
                    innertube::TV_UA,
                    attempt_prefetch,
                )
                .await
                {
                    let source = if upgraded_hls || (data.is_live && data.hls_url.is_some()) {
                        format!("InnerTube ({tv_label} HLS)")
                    } else {
                        format!("InnerTube ({tv_label})")
                    };
                    let resp = Response::WatchReady {
                        selected_video_url: v_url,
                        selected_audio_url: a_url,
                        selected_format_idx: idx,
                        data: Box::new(data),
                        used_ytdlp: false,
                        stream_source: source,
                    };
                    if is_sd_capped {
                        log::warn!(
                            "{tv_label} for {video_id} only returned {max_h}p; keeping as SD fallback"
                        );
                        if sd_fallback.is_none() {
                            sd_fallback = Some(resp);
                        }
                    } else {
                        if po_mode == PoTokenMode::Auto {
                            potoken.close_if_running();
                        }
                        log::info!("{tv_label} resolved {video_id} (max={max_h}p)");
                        return (Some(resp), next_json, None, None);
                    }
                } else {
                    log::warn!("{tv_label} stream for {video_id} failed preflight");
                }
            }
            Err(e) => {
                let msg = format!("{e:#}");
                if let Some(reason) = parse_live_stream_offline_reason(&msg) {
                    log::info!("Upcoming livestream waiting room for {video_id}: {reason}");
                    let resp = build_waiting_room_response(
                        http,
                        video_id,
                        cfg,
                        session,
                        next_json.as_ref(),
                        reason,
                    )
                    .await;
                    return (Some(resp), next_json, None, None);
                }
                log::warn!("{tv_label} player for {video_id} failed: {msg}");
                if is_hard_unplayable_error(&msg) {
                    return (None, next_json, None, Some(msg));
                }
            }
        }
    }

    // Stage 2 (Signed-in PO fallback): only when allow_potoken is true (skip on hover/prefetch
    // so background hovers never spawn the 80 MB BotGuard WebView2 process).
    if session.is_some() && allow_potoken {
        if auth_pot.is_none() && po_mode != PoTokenMode::Off {
            auth_pot = mint_auth_po_tokens_if_needed(cfg, potoken, video_id).await;
        }
        let auth_vd = cfg.visitor_data.as_deref().unwrap_or("");
        for use_safari in [false, true] {
            if use_safari && auth_pot.is_none() && po_mode != PoTokenMode::On {
                // Already tried WEB_SAFARI+jsc auth with po=false in Stage 0.
                continue;
            }
            let req_pot = auth_pot.as_ref();
            let (ua, res) = if use_safari {
                (
                    innertube::WEB_SAFARI_UA,
                    innertube::watch_web_safari_solved(
                        http,
                        video_id,
                        cfg,
                        session,
                        jsc,
                        auth_vd,
                        req_pot,
                        next_json.clone(),
                        true,
                    )
                    .await,
                )
            } else {
                (
                    innertube::WEB_UA,
                    innertube::watch_web_solved(
                        http,
                        video_id,
                        cfg,
                        session,
                        jsc,
                        auth_vd,
                        req_pot,
                        next_json.clone(),
                        true,
                    )
                    .await,
                )
            };
            let used_po = req_pot.is_some();
            let client_tag = if use_safari { "WEB_SAFARI" } else { "WEB" };
            match res {
                Ok(mut data) => {
                    let upgraded_hls = populate_hls_variants_if_needed(http, &mut data, ua).await;
                    let max_h = max_watch_height(&data);
                    let is_sd_capped = !data.is_live && target_h > 360 && max_h <= 360;
                    let attempt_prefetch = if is_sd_capped { 0 } else { prefetch_blocks };
                    if let Some((v_url, a_url, idx)) =
                        probe_and_wrap_solved_watch(http, &data, quality, proxy, ua, attempt_prefetch)
                            .await
                    {
                        let has_hls = upgraded_hls || (use_safari && data.hls_url.is_some());
                        let source = match (used_po, has_hls) {
                            (true, true) => format!("InnerTube ({client_tag}+jsc auth + PO HLS)"),
                            (true, false) => format!("InnerTube ({client_tag}+jsc auth + PO)"),
                            (false, true) => format!("InnerTube ({client_tag}+jsc auth HLS)"),
                            (false, false) => format!("InnerTube ({client_tag}+jsc auth)"),
                        };
                        let resp = Response::WatchReady {
                            selected_video_url: v_url,
                            selected_audio_url: a_url,
                            selected_format_idx: idx,
                            data: Box::new(data),
                            used_ytdlp: false,
                            stream_source: source,
                        };
                        if is_sd_capped {
                            log::warn!(
                                "{client_tag}+jsc auth for {video_id} only returned {max_h}p; keeping as SD fallback"
                            );
                            if sd_fallback.is_none() {
                                sd_fallback = Some(resp);
                            }
                            if auth_pot.is_none() && po_mode == PoTokenMode::Auto {
                                auth_pot =
                                    mint_auth_po_tokens_if_needed(cfg, potoken, video_id).await;
                            }
                            continue;
                        }
                        log::info!(
                            "{client_tag}+jsc auth resolved {video_id} (po={used_po}, max={max_h}p)"
                        );
                        return (
                            Some(resp),
                            next_json,
                            anon_pot.and_then(|p| vd.map(|v| (v, p))),
                            None,
                        );
                    }
                    log::warn!(
                        "{client_tag}+jsc auth stream for {video_id} (po={used_po}) failed preflight"
                    );
                    if allow_potoken && auth_pot.is_none() && po_mode == PoTokenMode::Auto {
                        auth_pot = mint_auth_po_tokens_if_needed(cfg, potoken, video_id).await;
                    }
                    need_pot = true;
                }
                Err(e) => {
                    let msg = format!("{e:#}");
                    if let Some(reason) = parse_live_stream_offline_reason(&msg) {
                        log::info!("Upcoming livestream waiting room for {video_id}: {reason}");
                        let resp = build_waiting_room_response(
                            http,
                            video_id,
                            cfg,
                            session,
                            next_json.as_ref(),
                            reason,
                        )
                        .await;
                        return (Some(resp), next_json, None, None);
                    }
                    log::warn!(
                        "{client_tag}+jsc auth player for {video_id} (po={used_po}) failed: {msg}"
                    );
                    if is_hard_unplayable_error(&msg) {
                        return (None, next_json, None, Some(msg));
                    }
                    if allow_potoken && auth_pot.is_none() && po_mode == PoTokenMode::Auto {
                        auth_pot = mint_auth_po_tokens_if_needed(cfg, potoken, video_id).await;
                    }
                    need_pot = true;
                }
            }
        }
    }

    if strict_auth && session.is_some() {
        return (
            sd_fallback,
            next_json,
            anon_pot.and_then(|p| vd.map(|v| (v, p))),
            None,
        );
    }

    // Stage 2 (Anonymous fast path when IP is NOT known bot-blocked): try TVHTML5+jsc & WEB_SAFARI+jsc
    // without spawning BotGuard WebView2. Skip these when anon_blocked is active to avoid wasted retries.
    if po_mode != PoTokenMode::On && !anon_blocked {
        if vd.is_none() {
            vd = Some(anon_visitor_data(http, cfg, session).await);
        }
        let attempt_vd = vd.as_deref().unwrap_or("");
        if let Ok(mut data) = innertube::watch_tv_solved(
            http,
            video_id,
            cfg,
            session,
            jsc,
            attempt_vd,
            next_json.clone(),
            false,
            None,
        )
        .await
        {
            let upgraded_hls =
                populate_hls_variants_if_needed(http, &mut data, innertube::TV_UA).await;
            let max_h = max_watch_height(&data);
            let is_sd_capped = !data.is_live && target_h > 360 && max_h <= 360;
            let attempt_prefetch = if is_sd_capped { 0 } else { prefetch_blocks };
            if let Some((v_url, a_url, idx)) = probe_and_wrap_solved_watch(
                http,
                &data,
                quality,
                proxy,
                innertube::TV_UA,
                attempt_prefetch,
            )
            .await
            {
                let resp = Response::WatchReady {
                    selected_video_url: v_url,
                    selected_audio_url: a_url,
                    selected_format_idx: idx,
                    data: Box::new(data),
                    used_ytdlp: false,
                    stream_source: if upgraded_hls {
                        "InnerTube (TVHTML5+jsc HLS)".to_owned()
                    } else {
                        "InnerTube (TVHTML5+jsc)".to_owned()
                    },
                };
                if is_sd_capped {
                    if sd_fallback.is_none() {
                        sd_fallback = Some(resp);
                    }
                } else {
                    if po_mode == PoTokenMode::Auto {
                        potoken.close_if_running();
                    }
                    log::info!("TVHTML5+jsc anon resolved {video_id} (max={max_h}p)");
                    return (Some(resp), next_json, None, None);
                }
            }
        }
    }

    // Stage 3 (Anonymous WEB / WEB_SAFARI + PO Token): skip BotGuard minting on background prefetches.
    if allow_potoken
        && anon_pot.is_none()
        && (need_pot || anon_blocked || po_mode == PoTokenMode::On)
        && po_mode != PoTokenMode::Off
    {
        if let Some((v, p)) =
            mint_po_tokens_if_needed(http, cfg, session, potoken, video_id).await
        {
            vd = Some(v);
            anon_pot = Some(p);
        }
    }
    let attempt_vd = match vd {
        Some(v) => v,
        None => anon_visitor_data(http, cfg, session).await,
    };
    for use_safari in [false, true] {
        let (ua, res) = if use_safari {
            (
                innertube::WEB_SAFARI_UA,
                innertube::watch_web_safari_solved(
                    http,
                    video_id,
                    cfg,
                    session,
                    jsc,
                    &attempt_vd,
                    anon_pot.as_ref(),
                    next_json.clone(),
                    false,
                )
                .await,
            )
        } else {
            (
                innertube::WEB_UA,
                innertube::watch_web_solved(
                    http,
                    video_id,
                    cfg,
                    session,
                    jsc,
                    &attempt_vd,
                    anon_pot.as_ref(),
                    next_json.clone(),
                    false,
                )
                .await,
            )
        };
        let client_tag = if use_safari { "WEB_SAFARI" } else { "WEB" };
        match res {
            Ok(mut data) => {
                let upgraded_hls = populate_hls_variants_if_needed(http, &mut data, ua).await;
                let max_h = max_watch_height(&data);
                let is_sd_capped = !data.is_live && target_h > 360 && max_h <= 360;
                let attempt_prefetch = if is_sd_capped { 0 } else { prefetch_blocks };
                if let Some((v_url, a_url, idx)) =
                    probe_and_wrap_solved_watch(http, &data, quality, proxy, ua, attempt_prefetch)
                        .await
                {
                    let has_hls = upgraded_hls || (use_safari && data.hls_url.is_some());
                    let source = match (anon_pot.is_some(), has_hls) {
                        (true, true) => format!("InnerTube ({client_tag}+jsc + PO HLS)"),
                        (true, false) => format!("InnerTube ({client_tag}+jsc + PO)"),
                        (false, true) => format!("InnerTube ({client_tag}+jsc HLS)"),
                        (false, false) => format!("InnerTube ({client_tag}+jsc)"),
                    };
                    let resp = Response::WatchReady {
                        selected_video_url: v_url,
                        selected_audio_url: a_url,
                        selected_format_idx: idx,
                        data: Box::new(data),
                        used_ytdlp: false,
                        stream_source: source,
                    };
                    if is_sd_capped {
                        if sd_fallback.is_none() {
                            sd_fallback = Some(resp);
                        }
                        continue;
                    }
                    log::info!(
                        "{client_tag}+jsc anon resolved {video_id} (po={}, max={max_h}p)",
                        anon_pot.is_some()
                    );
                    return (
                        Some(resp),
                        next_json,
                        anon_pot.map(|p| (attempt_vd, p)),
                        None,
                    );
                }
                log::warn!(
                    "{client_tag}+jsc anon stream for {video_id} failed preflight"
                );
            }
            Err(e) => {
                let msg = format!("{e:#}");
                if let Some(reason) = parse_live_stream_offline_reason(&msg) {
                    log::info!("Upcoming livestream waiting room for {video_id}: {reason}");
                    let resp = build_waiting_room_response(
                        http,
                        video_id,
                        cfg,
                        session,
                        next_json.as_ref(),
                        reason,
                    )
                    .await;
                    return (Some(resp), next_json, None, None);
                }
                log::warn!("{client_tag}+jsc anon player for {video_id} failed: {msg}");
            }
        }
    }

    (sd_fallback, next_json, anon_pot.map(|p| (attempt_vd, p)), None)
}

#[allow(clippy::too_many_arguments)]
async fn resolve_watch(
    http: &reqwest::Client,
    data_dir: &PathBuf,
    video_id: &str,
    quality: PreferredQuality,
    cfg: &WebConfig,
    session: Option<&Session>,
    proxy: Option<&StreamProxy>,
    potoken: &PoTokenClient,
    jsc: &crate::jsc::Solver,
    po_mode: PoTokenMode,
    prefetch_blocks: usize,
    allow_ytdlp: bool,
    fallback_notify: Option<(&crossbeam_channel::Sender<Response>, &Arc<dyn Fn() + Send + Sync>)>,
) -> anyhow::Result<Response> {
    resolve_watch_with_height(
        http,
        data_dir,
        video_id,
        quality,
        None,
        cfg,
        session,
        proxy,
        potoken,
        jsc,
        po_mode,
        prefetch_blocks,
        allow_ytdlp,
        fallback_notify,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn resolve_watch_with_height(
    http: &reqwest::Client,
    data_dir: &PathBuf,
    video_id: &str,
    quality: PreferredQuality,
    height_override: Option<u32>,
    cfg: &WebConfig,
    session: Option<&Session>,
    proxy: Option<&StreamProxy>,
    potoken: &PoTokenClient,
    jsc: &crate::jsc::Solver,
    po_mode: PoTokenMode,
    prefetch_blocks: usize,
    allow_ytdlp: bool,
    fallback_notify: Option<(&crossbeam_channel::Sender<Response>, &Arc<dyn Fn() + Send + Sync>)>,
) -> anyhow::Result<Response> {
    resolve_watch_inner(
        http,
        data_dir,
        video_id,
        quality,
        height_override,
        cfg,
        session,
        proxy,
        potoken,
        jsc,
        po_mode,
        prefetch_blocks,
        false,
        allow_ytdlp,
        fallback_notify,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn resolve_watch_inner(
    http: &reqwest::Client,
    data_dir: &PathBuf,
    video_id: &str,
    quality: PreferredQuality,
    height_override: Option<u32>,
    cfg: &WebConfig,
    session: Option<&Session>,
    proxy: Option<&StreamProxy>,
    potoken: &PoTokenClient,
    jsc: &crate::jsc::Solver,
    po_mode: PoTokenMode,
    prefetch_blocks: usize,
    force_skip_anon: bool,
    allow_ytdlp: bool,
    fallback_notify: Option<(&crossbeam_channel::Sender<Response>, &Arc<dyn Fn() + Send + Sync>)>,
) -> anyhow::Result<Response> {
    let target_h = height_override.unwrap_or_else(|| quality.max_height());
    let mut blocked_hint = po_mode == PoTokenMode::On || force_skip_anon;
    let mut strict_auth = false;
    let mut sd_fallback: Option<Response> = None;

    // Prefer IPv4 for YouTube player API calls so dual-stack ISPs with bot-flagged IPv6 `/64`
    // prefixes get clean IPv4-signed streams (automatically falls back to `http` on IPv6-only).
    let mut yt_http = crate::proxy::youtube_player_client(http);

    // Try fast anonymous InnerTube (VisionOS / AndroidVR / iOS) first whenever the IP hasn't
    // recently been bot-blocked — it resolves direct 1080p/4K adaptive streams in ~0.3-0.5s.
    let skip_anon = force_skip_anon || (session.is_some() && anon_recently_bot_blocked());
    if po_mode != PoTokenMode::On && !skip_anon {
        let mut watch_res = innertube::watch(yt_http, video_id, cfg, session).await;
        if let Err(ref e) = watch_res {
            let is_connect = e.chain().any(|c| {
                c.downcast_ref::<reqwest::Error>()
                    .is_some_and(|re| re.is_connect())
            });
            if is_connect && !crate::proxy::ipv4_disabled() {
                log::warn!("IPv4 connect failed for YouTube player; switching to dual-stack HTTP");
                crate::proxy::mark_ipv4_connect_failed();
                yt_http = http;
                watch_res = innertube::watch(yt_http, video_id, cfg, session).await;
            }
        }
        match watch_res {
            Ok((mut data, client)) => {
                let had_direct_formats = !data.video_formats.is_empty();
                let upgraded_from_hls =
                    populate_hls_variants_if_needed(http, &mut data, innertube::VISIONOS_UA).await;
                let max_h = max_watch_height(&data);
                let is_sd_capped = !data.is_live && target_h > 360 && max_h <= 360;
                let use_hls_master = data.is_live || !had_direct_formats || upgraded_from_hls;
                let source_label = if use_hls_master && data.hls_url.is_some() {
                    format!("{} HLS", client.label())
                } else {
                    client.label().to_owned()
                };

                if use_hls_master {
                    if let Some(hls) = data.hls_url.clone() {
                        let hls_alive = upgraded_from_hls
                            || probe_url_ok(http, &hls, innertube::VISIONOS_UA).await;
                        if hls_alive {
                            let hint_idx = if quality != PreferredQuality::Best4K {
                                pick_format_index(&data.video_formats, target_h)
                            } else {
                                None
                            };
                            let proxied_hls = if let Some(p) = proxy {
                                if prefetch_blocks > 0 && !data.is_live && !is_sd_capped {
                                    p.prefetch_hls_short(&hls, target_h);
                                }
                                p.register_hls(&hls, target_h, data.is_live)
                            } else {
                                hls
                            };
                            let resp = Response::WatchReady {
                                selected_video_url: proxied_hls,
                                selected_audio_url: None,
                                selected_format_idx: hint_idx,
                                data: Box::new(data),
                                used_ytdlp: false,
                                stream_source: source_label.clone(),
                            };
                            if is_sd_capped {
                                log::warn!(
                                    "{source_label} for {video_id} only returned {max_h}p; keeping as SD fallback while trying WEB+jsc / yt-dlp HD"
                                );
                                sd_fallback = Some(resp);
                            } else {
                                if po_mode == PoTokenMode::Auto {
                                    potoken.close_if_running();
                                }
                                log::info!("{source_label} resolved {video_id} (max={max_h}p)");
                                return Ok(resp);
                            }
                        } else {
                            log::warn!(
                                "{source_label} HLS manifest for {video_id} failed preflight; falling back to WEB+jsc"
                            );
                        }
                    }
                } else if let Some((v_url, a_url, idx, _, _)) = select_and_wrap_watch_height(
                    &data,
                    target_h,
                    quality != PreferredQuality::Best4K,
                    proxy,
                    None,
                    if is_sd_capped { 0 } else { prefetch_blocks },
                ) {
                    if is_sd_capped {
                        if data.video_formats.iter().all(|f| f.has_audio) {
                            blocked_hint = true;
                        }
                        log::warn!(
                            "{source_label} for {video_id} only returned {max_h}p; keeping as SD fallback while trying WEB+jsc / yt-dlp HD"
                        );
                        sd_fallback = Some(Response::WatchReady {
                            selected_video_url: v_url,
                            selected_audio_url: a_url,
                            selected_format_idx: idx,
                            data: Box::new(data),
                            used_ytdlp: false,
                            stream_source: source_label,
                        });
                    } else {
                        if po_mode == PoTokenMode::Auto {
                            potoken.close_if_running();
                        }
                        log::info!("{source_label} resolved {video_id} (max={max_h}p)");
                        return Ok(Response::WatchReady {
                            selected_video_url: v_url,
                            selected_audio_url: a_url,
                            selected_format_idx: idx,
                            data: Box::new(data),
                            used_ytdlp: false,
                            stream_source: source_label,
                        });
                    }
                }
            }
            Err(inner_err) => {
                let inner_msg = format!("{inner_err:#}");
                if let Some(reason) = parse_live_stream_offline_reason(&inner_msg) {
                    log::info!("Upcoming livestream waiting room for {video_id}: {reason}");
                    let resp = build_waiting_room_response(
                        http,
                        video_id,
                        cfg,
                        session,
                        None,
                        reason,
                    )
                    .await;
                    return Ok(resp);
                }
                let lc = inner_msg.to_ascii_lowercase();
                strict_auth = lc.contains("confirm your age")
                    || lc.contains("age-restricted")
                    || lc.contains("members-only")
                    || lc.contains("members on level");
                blocked_hint = ytdlp::is_auth_required_error(&inner_msg)
                    || inner_msg.contains("UNPLAYABLE");
                if blocked_hint {
                    mark_anon_bot_blocked();
                }
                log::warn!("InnerTube watch failed ({inner_msg}), trying native TVHTML5/WEB_SAFARI/WEB+jsc");
            }
        }
    } else if skip_anon {
        blocked_hint = true;
    }

    let (web_res, next_json, minted_pot, hard_err) = resolve_web_native(
        yt_http,
        data_dir,
        video_id,
        quality,
        target_h,
        cfg,
        session,
        proxy,
        potoken,
        jsc,
        po_mode,
        blocked_hint || po_mode == PoTokenMode::On,
        strict_auth,
        prefetch_blocks,
        allow_ytdlp,
    )
    .await;
    if let Some(msg) = hard_err {
        anyhow::bail!("{msg}");
    }
    match web_res {
        Some(Response::WatchReady { ref data, .. })
            if !data.is_live && target_h > 360 && max_watch_height(data) <= 360 =>
        {
            if sd_fallback.is_none() {
                sd_fallback = web_res;
            }
        }
        Some(resp) => return Ok(resp),
        None => {}
    };

    if !allow_ytdlp {
        if let Some(sd) = sd_fallback {
            return Ok(sd);
        }
        anyhow::bail!(
            "Native InnerTube stream unavailable for {video_id} (yt-dlp skipped for background prefetch)"
        );
    }

    log::warn!("Native TVHTML5/WEB_SAFARI/WEB+jsc fallback unavailable for {video_id}, falling back to yt-dlp");
    if let Some((tx, wake)) = fallback_notify {
        let _ = tx.send(Response::FallbackToYtdlp {
            video_id: video_id.to_owned(),
        });
        wake();
    }
    let yt = match resolve_ytdlp_with_potoken(
        http,
        data_dir,
        video_id,
        target_h,
        cfg,
        session,
        potoken,
        po_mode,
        blocked_hint,
        strict_auth,
        minted_pot,
    )
    .await
    {
        Ok(yt) => yt,
        Err(err) => {
            if let Some(sd) = sd_fallback {
                log::warn!("yt-dlp failed for {video_id} ({err:#}); using SD fallback");
                return Ok(sd);
            }
            return Err(err);
        }
    };
    let yt_max_h = ytdlp::max_stream_height(&yt);
    if po_mode == PoTokenMode::Auto && !yt.source_label.contains("+ PO") {
        potoken.close_if_running();
    }
    log::info!(
        "yt-dlp fallback resolved {video_id} (source={}, max={}p, formats={})",
        yt.source_label,
        yt_max_h,
        yt.video_formats.len()
    );
    if target_h > 360 && yt_max_h == 0 {
        if let Some(sd) = sd_fallback {
            log::warn!("yt-dlp returned no sized video formats for {video_id}; using SD fallback");
            return Ok(sd);
        }
    }
    let yt_source_label = yt.source_label.clone();
    let next_opt = next_json.and_then(|v| innertube::watch_data_from_next(video_id, &v));
    let mut data = next_opt.unwrap_or_else(|| WatchData {
        id: video_id.to_owned(),
        title: format!("Video {video_id}"),
        channel: "Unknown".to_owned(),
        channel_id: None,
        channel_avatar_url: None,
        subscribers_text: String::new(),
        views_text: String::new(),
        published_text: String::new(),
        likes_text: String::new(),
        dislikes_text: None,
        is_liked: false,
        is_disliked: false,
        is_subscribed: false,
        notifications: ChannelNotificationParams::default(),
        description: String::new(),
        duration_secs: 0.0,
        video_formats: Vec::new(),
        audio_url: None,
        audio_content_length: 0,
        audio_tracks: Vec::new(),
        hls_url: None,
        captions: Vec::new(),
        translation_languages: Vec::new(),
        transcript_params: None,
        chapters: Vec::new(),
        heatmap: Vec::new(),
        storyboard: None,
        comments_token: None,
        live_chat_token: None,
        related: Vec::new(),
        related_chips: Vec::new(),
        related_continuation: None,
        is_live: false,
        upcoming_waiting_message: None,
        is_members_only: false,
        resume_secs: None,
        loudness_db: None,
    });
    if let Some(t) = yt.title.as_deref().filter(|s| !s.is_empty()) {
        if data.title.starts_with("Video ") || data.title.is_empty() {
            data.title = t.to_owned();
        }
    }
    if let Some(c) = yt.channel.as_deref().filter(|s| !s.is_empty()) {
        if data.channel == "Unknown" || data.channel.is_empty() {
            data.channel = c.to_owned();
        }
    }
    if data.channel_id.is_none() {
        data.channel_id = yt.channel_id.clone();
    }
    if data.description.is_empty() && !yt.description.is_empty() {
        data.description = yt.description.clone();
    }
    if data.duration_secs <= 0.0 {
        data.duration_secs = yt.duration_secs;
    }
    let (selected_video_url, selected_audio_url, fmt_idx) =
        apply_ytdlp_streams(&mut data, yt, quality, proxy, prefetch_blocks);
    Ok(Response::WatchReady {
        selected_video_url,
        selected_audio_url,
        selected_format_idx: fmt_idx,
        data: Box::new(data),
        used_ytdlp: true,
        stream_source: yt_source_label,
    })
}

pub fn pick_format_index(formats: &[VideoFormat], max_height: u32) -> Option<usize> {
    if formats.is_empty() {
        return None;
    }
    formats
        .iter()
        .position(|f| f.quality_class() <= max_height && !f.has_audio)
        .or_else(|| formats.iter().position(|f| f.quality_class() <= max_height))
        .or_else(|| Some(formats.len() - 1))
}

fn blur_ambient_art(
    bytes: &[u8],
) -> Option<((u32, u32, Vec<u8>), (u32, u32, Vec<u8>), [[u8; 3]; 4])> {
    const N: u32 = 64;
    let img = image::load_from_memory(bytes).ok()?.to_rgb8();
    let small = image::imageops::resize(&img, N, N, image::imageops::FilterType::Triangle);

    let mut sum = [0.0f32; 3];
    let mut best = (0.0f32, [120.0f32, 90.0, 210.0]);
    for p in small.pixels() {
        let rgb = [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0];
        sum[0] += rgb[0];
        sum[1] += rgb[1];
        sum[2] += rgb[2];
        let max_c = rgb[0].max(rgb[1]).max(rgb[2]);
        let min_c = rgb[0].min(rgb[1]).min(rgb[2]);
        let sat = if max_c > 0.001 {
            (max_c - min_c) / max_c
        } else {
            0.0
        };
        let score = sat * max_c * (1.0 - (max_c - 0.65).abs() * 0.4);
        if score > best.0 {
            best = (score, [p[0] as f32, p[1] as f32, p[2] as f32]);
        }
    }
    let count = (N * N) as f32;
    let tint = if best.0 > 0.08 {
        best.1
    } else {
        [
            (sum[0] / count * 255.0).max(56.0),
            (sum[1] / count * 255.0).max(56.0),
            (sum[2] / count * 255.0).max(72.0),
        ]
    };

    let mut px: Vec<[f32; 3]> = small
        .pixels()
        .map(|p| {
            let r = p[0] as f32;
            let g = p[1] as f32;
            let b = p[2] as f32;
            let luma = (0.299 * r + 0.587 * g + 0.114 * b) / 255.0;
            let dark = (1.0 - (luma / 0.45).clamp(0.0, 1.0)).powi(2);
            [
                r + (tint[0] - r) * dark * 0.42,
                g + (tint[1] - g) * dark * 0.42,
                b + (tint[2] - b) * dark * 0.42,
            ]
        })
        .collect();

    let box_pass = |src: &[[f32; 3]], side: usize, r: isize, wrap: bool, horizontal: bool| -> Vec<[f32; 3]> {
        let d = (2 * r + 1) as f32;
        let mut out = vec![[0.0f32; 3]; src.len()];
        for y in 0..side {
            for x in 0..side {
                let mut acc = [0.0f32; 3];
                for o in -r..=r {
                    let (sx, sy) = if horizontal {
                        let nx = if wrap {
                            (x as isize + o).rem_euclid(side as isize) as usize
                        } else {
                            (x as isize + o).clamp(0, side as isize - 1) as usize
                        };
                        (nx, y)
                    } else {
                        let ny = if wrap {
                            (y as isize + o).rem_euclid(side as isize) as usize
                        } else {
                            (y as isize + o).clamp(0, side as isize - 1) as usize
                        };
                        (x, ny)
                    };
                    let p = src[sy * side + sx];
                    acc[0] += p[0];
                    acc[1] += p[1];
                    acc[2] += p[2];
                }
                out[y * side + x] = [acc[0] / d, acc[1] / d, acc[2] / d];
            }
        }
        out
    };

    let n = N as usize;
    for _ in 0..3 {
        let h = box_pass(&px, n, 5, false, true);
        px = box_pass(&h, n, 5, false, false);
    }

    let to_rgba = |buf: &[[f32; 3]]| -> Vec<u8> {
        buf.iter()
            .flat_map(|p| {
                [
                    p[0].clamp(0.0, 255.0) as u8,
                    p[1].clamp(0.0, 255.0) as u8,
                    p[2].clamp(0.0, 255.0) as u8,
                    255,
                ]
            })
            .collect()
    };

    let soft_rgba = to_rgba(&px);

    // Build a 128x128 seamless 2x2 mirrored tile + periodic wrap-around heavy blur
    // so repeating across any viewport produces organic blended glow with zero visible seams/squares.
    let tw = n * 2;
    let mut tiled = vec![[0.0f32; 3]; tw * tw];
    for y in 0..tw {
        let sy = if y < n { y } else { tw - 1 - y };
        for x in 0..tw {
            let sx = if x < n { x } else { tw - 1 - x };
            tiled[y * tw + x] = px[sy * n + sx];
        }
    }
    for _ in 0..3 {
        let h = box_pass(&tiled, tw, 9, true, true);
        tiled = box_pass(&h, tw, 9, true, false);
    }
    let tiled_rgba = to_rgba(&tiled);

    let sample_quad = |x: usize, y: usize| -> [u8; 3] {
        let p = px[y * n + x];
        let mx = p[0].max(p[1]).max(p[2]).max(1.0);
        let boost = if mx < 85.0 { 85.0 / mx } else { 1.0 };
        [
            (p[0] * boost).clamp(24.0, 245.0) as u8,
            (p[1] * boost).clamp(24.0, 245.0) as u8,
            (p[2] * boost).clamp(28.0, 245.0) as u8,
        ]
    };
    let palette = [
        sample_quad(n / 4, n / 4),
        sample_quad(n * 3 / 4, n / 4),
        sample_quad(n / 4, n * 3 / 4),
        sample_quad(n * 3 / 4, n * 3 / 4),
    ];

    Some(((N, N, soft_rgba), (tw as u32, tw as u32, tiled_rgba), palette))
}

#[allow(clippy::too_many_arguments)]
async fn resolve_related_chip_fallback(
    http: &reqwest::Client,
    cfg: &WebConfig,
    session: Option<&Session>,
    video_id: &str,
    mode: UpNextFilterMode,
    channel_name: &str,
    video_title: &str,
    base_related: &[VideoItem],
    home_fallback: &[VideoItem],
) -> Vec<VideoItem> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    seen.insert(video_id.to_owned());

    fn push_unique(
        out: &mut Vec<VideoItem>,
        seen: &mut std::collections::HashSet<String>,
        list: &[VideoItem],
    ) {
        for it in list {
            if !it.id.is_empty() && it.playlist_browse_id.is_none() && seen.insert(it.id.clone()) {
                out.push(it.clone());
            }
        }
    }

    match mode {
        UpNextFilterMode::All => {
            push_unique(&mut out, &mut seen, base_related);
        }
        UpNextFilterMode::FromChannel => {
            let ch_low = channel_name.trim().to_ascii_lowercase();
            let matching: Vec<VideoItem> = base_related
                .iter()
                .filter(|it| {
                    !ch_low.is_empty() && it.channel.trim().to_ascii_lowercase() == ch_low
                })
                .cloned()
                .collect();
            push_unique(&mut out, &mut seen, &matching);
            if out.len() < 8 && !channel_name.trim().is_empty() {
                if let Ok(page) = innertube::search(
                    http,
                    channel_name,
                    innertube::encode_search_params(SearchFilter::default()).as_deref(),
                    None,
                    cfg,
                    session,
                )
                .await
                {
                    let exact: Vec<VideoItem> = page
                        .items
                        .iter()
                        .filter(|it| it.channel.trim().to_ascii_lowercase() == ch_low)
                        .cloned()
                        .collect();
                    push_unique(&mut out, &mut seen, &exact);
                    if out.len() < 5 {
                        push_unique(&mut out, &mut seen, &page.items);
                    }
                }
            }
            if out.is_empty() {
                push_unique(&mut out, &mut seen, base_related);
            }
        }
        UpNextFilterMode::Related => {
            let query = extract_related_topic_query(video_title, channel_name);
            if !query.is_empty() {
                if let Ok(page) = innertube::search(
                    http,
                    &query,
                    innertube::encode_search_params(SearchFilter::default()).as_deref(),
                    None,
                    cfg,
                    session,
                )
                .await
                {
                    push_unique(&mut out, &mut seen, &page.items);
                }
            }
            push_unique(&mut out, &mut seen, base_related);
        }
        UpNextFilterMode::ForYou => {
            push_unique(&mut out, &mut seen, home_fallback);
            push_unique(&mut out, &mut seen, base_related);
        }
    }
    out
}

pub fn extract_related_topic_query(title: &str, channel: &str) -> String {
    let mut cleaned = String::with_capacity(title.len());
    let mut paren_depth = 0usize;
    let mut bracket_depth = 0usize;
    for ch in title.chars() {
        match ch {
            '(' => paren_depth += 1,
            ')' => paren_depth = paren_depth.saturating_sub(1),
            '[' => bracket_depth += 1,
            ']' => bracket_depth = bracket_depth.saturating_sub(1),
            '|' | '｜' | '•' | '/' if paren_depth == 0 && bracket_depth == 0 => {
                cleaned.push(' ');
            }
            _ if paren_depth == 0 && bracket_depth == 0 => cleaned.push(ch),
            _ => {}
        }
    }
    let words: Vec<&str> = cleaned
        .split_whitespace()
        .filter(|w| !w.starts_with('#') && w.chars().any(|c| c.is_alphanumeric()))
        .take(7)
        .collect();
    let base = words.join(" ");
    if base.is_empty() {
        channel.trim().to_owned()
    } else {
        base
    }
}

pub fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as usize;
        let b1 = chunk.get(1).copied().unwrap_or(0) as usize;
        let b2 = chunk.get(2).copied().unwrap_or(0) as usize;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[(n >> 18) & 0x3F] as char);
        out.push(TABLE[(n >> 12) & 0x3F] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(n >> 6) & 0x3F] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[n & 0x3F] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_highest_adaptive_within_max_height() {
        let fmt = |height: u32, has_audio: bool| VideoFormat {
            itag: 0,
            url: format!("u{height}"),
            mime: "video/mp4; codecs=\"avc1\"".into(),
            width: height * 16 / 9,
            height,
            fps: 30,
            bitrate: 1_000_000,
            content_length: 0,
            has_audio,
        };
        let formats = vec![fmt(2160, false), fmt(1080, false), fmt(720, true)];
        assert_eq!(pick_format_index(&formats, 1080), Some(1));
        assert_eq!(pick_format_index(&formats, 720), Some(2));
        assert_eq!(pick_format_index(&[], 1080), None);

        // Vertical Shorts (e.g. 1080x1920, 720x1280, 360x640) must match by quality_class(), not raw height.
        let vfmt = |width: u32, height: u32, has_audio: bool| VideoFormat {
            itag: 0,
            url: format!("u{width}x{height}"),
            mime: "video/mp4; codecs=\"avc1\"".into(),
            width,
            height,
            fps: 30,
            bitrate: 1_000_000,
            content_length: 0,
            has_audio,
        };
        let vertical = vec![
            vfmt(1080, 1920, false),
            vfmt(720, 1280, false),
            vfmt(480, 854, false),
            vfmt(360, 640, true),
        ];
        assert_eq!(pick_format_index(&vertical, 720), Some(1));
        assert_eq!(pick_format_index(&vertical, 1080), Some(0));
    }

    #[test]
    fn encodes_base64_and_extracts_topic_query() {
        assert_eq!(encode_base64(b"Man"), "TWFu");
        assert_eq!(encode_base64(b"Ma"), "TWE=");
        assert_eq!(encode_base64(b"M"), "TQ==");
        assert_eq!(
            extract_related_topic_query(
                "Tips Jaga Jantung & Tidur (Full Podcast) [4K] #kesehatan | Dr. Tirta",
                "Tirta PengPengPeng",
            ),
            "Tips Jaga Jantung Tidur Dr. Tirta"
        );
    }

    #[test]
    fn maps_stream_source_to_expected_user_agent() {
        assert_eq!(
            stream_ua_for_source("InnerTube (TVHTML5+jsc auth)", false),
            Some(innertube::TV_UA)
        );
        assert_eq!(
            stream_ua_for_source("InnerTube (WEB_SAFARI+jsc auth HLS)", false),
            Some(innertube::WEB_SAFARI_UA)
        );
        assert_eq!(
            stream_ua_for_source("InnerTube (WEB+jsc auth)", false),
            Some(innertube::WEB_UA)
        );
        assert_eq!(
            stream_ua_for_source("yt-dlp", true),
            Some(innertube::WEB_UA)
        );
        assert_eq!(
            stream_ua_for_source("InnerTube (VisionOS)", false),
            None
        );
    }

    #[test]
    fn parses_live_stream_offline_waiting_reason() {
        assert_eq!(
            parse_live_stream_offline_reason(
                "LIVE_STREAM_OFFLINE: This live event will begin in 10 minutes."
            )
            .as_deref(),
            Some("This live event will begin in 10 minutes.")
        );
        assert_eq!(
            parse_live_stream_offline_reason("LIVE_STREAM_OFFLINE").as_deref(),
            Some("This live event hasn't started yet.")
        );
        assert_eq!(
            parse_live_stream_offline_reason("UNPLAYABLE: Sign in to confirm you're not a bot"),
            None
        );
    }
}
