use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::auth::SavedAccountSummary;
use crate::model::{
    AudioTrack, ChannelInfo, CommentItem, CommunityPost, FeedChip, LiveChatEmote, LiveChatMessage,
    LiveChatPollAction, LiveChatViewOption, NotificationLevel, NotificationMenuItem,
    PlaylistOption, PlaylistPrivacy, PlaylistSummary, PoTokenMode, PreferredQuality,
    SearchChannelResult, SearchSuggestion, ShortsFeedMode, SidebarChannel, SponsorSegment,
    SubscribedChannel, SubscriptionSortOption, TranscriptCue, UpNextFilterMode, VideoFormat,
    VideoItem, WatchData,
};
use crate::mpv;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadControlAction {
    Pause,
    Cancel,
}

pub enum Request {
    LoadHome {
        requested_chip: Option<usize>,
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
    LoadExplore {
        category: crate::model::ExploreCategory,
    },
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
        request_id: u64,
        channel_id: String,
        params: Option<String>,
        continuation: Option<String>,
        append: bool,
    },
    SearchChannel {
        request_id: u64,
        channel_id: String,
        query: String,
        continuation: Option<String>,
    },
    Search {
        query: String,
        params: Option<String>,
        continuation: Option<String>,
        incognito: bool,
    },
    SearchSuggest {
        query: String,
        incognito: bool,
    },
    DeleteSearchHistoryItem {
        delete_url: String,
    },
    Watch {
        video_id: String,
        quality: PreferredQuality,
        sync_history: bool,
    },
    StartHistorySync {
        video_id: String,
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
        ios_vod_denied: bool,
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
        mention_text: Option<String>,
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
        generation: u64,
    },
    RefreshLiveChat {
        video_id: String,
        generation: u64,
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
    PlayPlaylist {
        browse_id: String,
        title: String,
        resume_video_id: Option<String>,
        shuffle: bool,
    },
    SetSubscribe {
        channel_id: String,
        subscribe: bool,
    },
    BatchSubscribe {
        channel_ids: Vec<String>,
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
        job_id: u64,
        video_id: String,
        title: String,
        options: crate::ytdlp::DownloadOptions,
        output_dir: Option<PathBuf>,
    },
    ControlDownload {
        job_id: u64,
        action: DownloadControlAction,
    },
    ProbeDownloadFormats {
        video_id: String,
    },
    ResolveBatchDownload {
        raw_input: String,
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
    CheckForUpdates,
    DownloadUpdate {
        url: String,
        dest_dir: PathBuf,
        file_name: String,
        total_hint: u64,
    },
    ResolveChannelAvatars {
        channel_ids: Vec<String>,
    },
    SetPoTokenMode(PoTokenMode),
    LoadAmbientArt {
        key: String,
        url: String,
        include_textures: bool,
    },
    CheckDropBoard,
    ProbeNetwork,
    ProcessScreenshot {
        temp_path: std::path::PathBuf,
        title: String,
        save_path: Option<std::path::PathBuf>,
    },
    LoadRelatedChip {
        chip_index: usize,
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
        chip_index: usize,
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
        request_id: u64,
        video_id: String,
        video_title: String,
        video_duration: f64,
        cues: Vec<TranscriptCue>,
        config: crate::ai_cut::AiCutConfig,
        force_refresh: bool,
    },
    CancelAiCut {
        request_id: u64,
    },
    SummarizeVideo {
        request_id: u64,
        video_id: String,
        video_title: String,
        video_duration: f64,
        cues: Vec<TranscriptCue>,
        config: crate::ai_cut::AiCutConfig,
        force_refresh: bool,
    },
    GenerateVideoChapters {
        request_id: u64,
        video_id: String,
        video_title: String,
        video_duration: f64,
        cues: Vec<TranscriptCue>,
        config: crate::ai_cut::AiCutConfig,
        force_refresh: bool,
    },
    AskVideoAi {
        request_id: u64,
        video_title: String,
        video_duration: f64,
        cues: Vec<TranscriptCue>,
        config: crate::ai_cut::AiCutConfig,
        history: Vec<crate::video_ai::AiChatMessage>,
        question: String,
    },
    FetchAiModels {
        config: crate::ai_cut::AiCutConfig,
    },
    GenerateTranscriptFromAudio {
        req: crate::stt::SttRequest,
        cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    },
    DownloadSttTools {
        backend: crate::stt::WhisperBackend,
        model: crate::stt::WhisperModelPreset,
    },
    SetLocation(String),
}

pub enum Response {
    HomeLoaded {
        requested_chip: Option<usize>,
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
    PlaylistPlayReady {
        browse_id: String,
        title: String,
        owner_name: String,
        owner_channel_id: Option<String>,
        cover_thumbnail_url: Option<String>,
        video_count_text: String,
        items: Vec<VideoItem>,
        continuation: Option<String>,
        resume_video_id: Option<String>,
        shuffle: bool,
    },
    PlaylistItemRemoved,
    PlaylistReordered,
    ExploreLoaded {
        category: crate::model::ExploreCategory,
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
    ChannelFailed { request_id: u64, message: String },
    ChannelLoaded {
        request_id: u64,
        channel_id: String,
        info: ChannelInfo,
        items: Vec<VideoItem>,
        posts: Vec<CommunityPost>,
        home_sections: Vec<crate::model::ChannelHomeSection>,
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
        request_id: u64,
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
        suggestions: Vec<SearchSuggestion>,
    },
    WatchFailed {
        video_id: String,
        message: String,
    },
    WatchRestricted {
        data: Box<WatchData>,
        message: String,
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
        has_reply_mention: bool,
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
        generation: u64,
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
        playlist_id: Option<String>,
        title: String,
        privacy: PlaylistPrivacy,
        video_count: usize,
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
    BatchSubscribeProgress {
        done: usize,
        total: usize,
        subscribed: usize,
        failed: usize,
        finished: bool,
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
        job_id: u64,
        progress: crate::ytdlp::DownloadProgress,
    },
    VideoDownloaded {
        job_id: u64,
        title: String,
        outcome: crate::ytdlp::DownloadOutcome,
    },
    DownloadProbeReady {
        video_id: String,
        result: Result<crate::ytdlp::DownloadProbeInfo, String>,
    },
    BatchDownloadResolved {
        title: Option<String>,
        items: Vec<VideoItem>,
        error: Option<String>,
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
    UpdateCheckResult(Result<crate::updater::UpdateInfo, String>),
    UpdateDownloadProgress {
        downloaded: u64,
        total: u64,
    },
    UpdateDownloaded(Result<PathBuf, String>),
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
        accent_pair: Option<([u8; 3], [u8; 3])>,
    },
    NetworkProbe {
        online: bool,
    },
    DetectedLocation(String),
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
        request_id: u64,
        video_id: String,
        segments: Vec<crate::ai_cut::AiCutSegment>,
        keep_spans: Vec<crate::ai_cut::AiKeepSpan>,
        model: String,
        from_cache: bool,
        error: Option<String>,
    },
    VideoSummaryReady {
        request_id: u64,
        summary: Option<crate::video_ai::AiSummaryResult>,
        error: Option<String>,
    },
    VideoChaptersReady {
        request_id: u64,
        chapters: Option<crate::video_ai::AiChaptersResult>,
        error: Option<String>,
    },
    VideoAiAnswerReady {
        request_id: u64,
        answer: Option<String>,
        model: String,
        error: Option<String>,
    },
    AiModelsLoaded {
        provider: crate::ai_cut::AiProvider,
        models: Vec<String>,
        error: Option<String>,
    },
    TranscriptSttProgress {
        job_id: u64,
        video_id: String,
        progress: f32,
        status: String,
        partial_cues: Vec<TranscriptCue>,
        detected_lang: Option<String>,
    },
    TranscriptSttDone {
        job_id: u64,
        video_id: String,
        cues: Vec<TranscriptCue>,
        detected_lang: Option<String>,
        engine: String,
        from_cache: bool,
        srt_path: Option<std::path::PathBuf>,
        error: Option<String>,
    },
    SttToolsStatus {
        status: String,
        error: Option<String>,
        done: bool,
    },
    RelatedChipLoaded {
        chip_index: usize,
        video_id: String,
        mode: UpNextFilterMode,
        chip_title: String,
        items: Vec<VideoItem>,
        next_continuation: Option<String>,
    },
    MoreRelatedLoaded {
        chip_index: usize,
        video_id: String,
        items: Vec<VideoItem>,
        next_continuation: Option<String>,
    },
    /// Emitted when the host's primary local IPv4/IPv6 route changes (e.g. Wi-Fi <-> hotspot).
    NetworkChanged,
    Error(String),
}

pub(super) struct VideoPlaybackTrack {
    pub(super) pos_ms: AtomicU64,
    pub(super) paused: AtomicBool,
    pub(super) generation: AtomicU64,
    pub(super) completed_gen: AtomicU64,
    pub(super) completed_pos_ms: AtomicU64,
    pub(super) notify: tokio::sync::Notify,
}

impl VideoPlaybackTrack {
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

    pub(super) fn pos_secs(&self) -> f64 {
        self.pos_ms.load(Ordering::Relaxed) as f64 / 1000.0
    }

    pub(super) fn completed_pos_for(&self, play_gen: u64) -> Option<f64> {
        if self.completed_gen.load(Ordering::Acquire) == play_gen {
            Some(self.completed_pos_ms.load(Ordering::Relaxed) as f64 / 1000.0)
        } else {
            None
        }
    }
}

/// Per-video playback cursor tracking so background tabs, Shorts, or `sync_history=false`
/// loads never prematurely kill another video's YouTube watchtime sync loop.
pub struct PlaybackCursor {
    videos: Mutex<HashMap<String, Arc<VideoPlaybackTrack>>>,
}

impl PlaybackCursor {
    pub(super) fn new() -> Self {
        Self {
            videos: Mutex::new(HashMap::new()),
        }
    }

    /// Starts or replaces the watchtime tracking generation for `video_id` only.
    pub(super) fn start_track(
        &self,
        video_id: &str,
        reset_pos: bool,
    ) -> (Arc<VideoPlaybackTrack>, u64) {
        let track = {
            let mut map = self.videos.lock().unwrap();
            map.entry(video_id.to_owned())
                .or_insert_with(|| Arc::new(VideoPlaybackTrack::new()))
                .clone()
        };
        let play_gen = track.generation.fetch_add(1, Ordering::AcqRel) + 1;
        if reset_pos {
            track.pos_ms.store(0, Ordering::Relaxed);
            track.paused.store(false, Ordering::Relaxed);
        }
        track.notify.notify_waiters();
        (track, play_gen)
    }

    /// Removes a finished track from the map only if no newer generation replaced it.
    pub(super) fn finish_track(&self, video_id: &str, play_gen: u64) {
        if let Ok(mut map) = self.videos.lock() {
            let remove = map
                .get(video_id)
                .is_some_and(|t| t.generation.load(Ordering::Acquire) == play_gen);
            if remove {
                map.remove(video_id);
            }
        }
    }

    /// Returns `true` if `video_id` currently has an active (non-completed) history sync loop.
    pub fn is_tracking(&self, video_id: &str) -> bool {
        self.videos
            .lock()
            .ok()
            .and_then(|map| map.get(video_id).cloned())
            .is_some_and(|t| {
                let g = t.generation.load(Ordering::Acquire);
                g > 0 && t.completed_gen.load(Ordering::Acquire) != g
            })
    }

    /// Updates playback position and pause state for a specific `video_id`.
    pub fn update_video(&self, video_id: &str, pos_secs: f64, paused: bool) {
        let track = self
            .videos
            .lock()
            .ok()
            .and_then(|map| map.get(video_id).cloned());
        let Some(track) = track else {
            return;
        };
        let next_ms = (pos_secs.max(0.0) * 1000.0) as u64;
        let prev_ms = track.pos_ms.swap(next_ms, Ordering::Relaxed);
        let prev_paused = track.paused.swap(paused, Ordering::Relaxed);
        // Wake the watchtime loop immediately on pause toggles or seeks/AI Cut jumps (> 5s)
        // so pre-jump progress is flushed before an outro cut or quick pause can race it.
        if prev_paused != paused || next_ms.abs_diff(prev_ms) > 5_000 {
            track.notify.notify_waiters();
        }
    }

    /// Marks `video_id` as finished at `duration_secs` and wakes its watchtime loop so YouTube
    /// receives `state=ended&final=1` with the full duration immediately at EOF.
    pub fn mark_completed(&self, video_id: &str, duration_secs: f64) {
        let track = self
            .videos
            .lock()
            .ok()
            .and_then(|map| map.get(video_id).cloned());
        let Some(track) = track else {
            return;
        };
        let play_gen = track.generation.load(Ordering::Acquire);
        let done_ms = (duration_secs.max(0.0) * 1000.0) as u64;
        track.pos_ms.fetch_max(done_ms, Ordering::Relaxed);
        track.completed_pos_ms.store(done_ms, Ordering::Relaxed);
        track.completed_gen.store(play_gen, Ordering::Release);
        track.notify.notify_waiters();
    }

    /// Stops tracking a specific `video_id` (e.g. when its tab is closed or switched to another
    /// video) and wakes its loop to flush its final progress without disturbing other tabs.
    pub fn stop_video(&self, video_id: &str) {
        let track = self
            .videos
            .lock()
            .ok()
            .and_then(|mut map| map.remove(video_id));
        if let Some(track) = track {
            track.generation.fetch_add(1, Ordering::AcqRel);
            track.notify.notify_waiters();
        }
    }

    /// Stops all active history sync loops (used on app exit).
    pub fn stop(&self) {
        let tracks: Vec<Arc<VideoPlaybackTrack>> = self
            .videos
            .lock()
            .ok()
            .map(|mut map| map.drain().map(|(_, t)| t).collect())
            .unwrap_or_default();
        for track in tracks {
            track.generation.fetch_add(1, Ordering::AcqRel);
            track.notify.notify_waiters();
        }
    }
}
