use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;

use crate::autocut::AutoCutRuntime;
use crate::stt::SttRuntime;
use crate::video_ai::{
    AiChaptersResult, AiChatMessage, AiOutputLanguage, AiSummaryResult, VideoAiTab,
};
use crate::model::{
    ChannelGroupMember, CommentItem, HwdecMode, LiveChatEmote, LiveChatMessage, LiveChatPoll, LiveChatViewOption,
    PlaylistHistoryEntry, SponsorCategory, SponsorSegment, TranscriptCue, VideoItem, WatchData,
};
use crate::mpv::{GlProcAddrFn, MpvPlayer, PlaybackState};

#[derive(Clone, Debug, Default)]
pub struct VideoAiRuntime {
    pub active_tab: VideoAiTab,
    pub summary: Option<AiSummaryResult>,
    pub summary_lang: Option<AiOutputLanguage>,
    pub summary_loading: bool,
    pub summary_req_id: Option<u64>,
    pub summary_req_lang: Option<AiOutputLanguage>,
    pub summary_error: Option<String>,
    pub chapters: Option<AiChaptersResult>,
    pub chapters_lang: Option<AiOutputLanguage>,
    pub chapters_loading: bool,
    pub chapters_req_id: Option<u64>,
    pub chapters_req_lang: Option<AiOutputLanguage>,
    pub chapters_error: Option<String>,
    pub ask_messages: Vec<AiChatMessage>,
    pub ask_draft: String,
    pub ask_loading: bool,
    pub ask_req_id: Option<u64>,
    pub ask_error: Option<String>,
    pub ask_model_used: Option<String>,
}

impl VideoAiRuntime {
    /// Summary and chapter requests use a snapshot of the cues. Retire their
    /// IDs on revision so late responses cannot repopulate stale results.
    pub(super) fn replace_transcript(
        &mut self,
        current: &mut Vec<TranscriptCue>,
        next: Vec<TranscriptCue>,
    ) {
        if *current != next {
            self.clear_analysis();
            *current = next;
        }
    }

    fn clear_analysis(&mut self) {
        self.summary = None;
        self.summary_lang = None;
        self.summary_loading = false;
        self.summary_req_id = None;
        self.summary_req_lang = None;
        self.summary_error = None;
        self.chapters = None;
        self.chapters_lang = None;
        self.chapters_loading = false;
        self.chapters_req_id = None;
        self.chapters_req_lang = None;
        self.chapters_error = None;
    }

    pub fn reset_for_new_video(&mut self) {
        self.clear_analysis();
        self.ask_messages.clear();
        self.ask_draft.clear();
        self.ask_loading = false;
        self.ask_req_id = None;
        self.ask_error = None;
        self.ask_model_used = None;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Page {
    Home,
    Shorts,
    Subscriptions,
    AllSubscriptions,
    Trending,
    Playlists,
    Playlist,
    Channel,
    Search,
    Watch,
    History,
    Saved,
    Downloads,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RightTab {
    UpNext,
    Queue,
    LiveChat,
    Transcript,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum NotifFilter {
    #[default]
    All,
    Live,
    Videos,
    Mentions,
    Replies,
    Members,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum HistoryFilter {
    #[default]
    All,
    Videos,
    Shorts,
    Playlists,
}

#[derive(Clone)]
pub(crate) enum PlaylistHistoryAction {
    Open {
        browse_id: String,
        title: String,
        is_mix: bool,
        last_video_id: Option<String>,
        thumbnail_url: Option<String>,
    },
    Play {
        entry: PlaylistHistoryEntry,
        resume: bool,
        shuffle: bool,
    },
    AddToQueue {
        browse_id: String,
        title: String,
    },
    OpenChannel {
        channel_id: String,
        name: String,
    },
    CopyLink {
        browse_id: String,
        is_mix: bool,
    },
    Remove {
        browse_id: String,
    },
    RequestClearAll,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SubsFilter {
    All,
    Unwatched,
    Live,
}

/// Pending create / rename / delete dialog for local subscription folders.
#[derive(Clone)]
pub(crate) enum ChannelGroupModal {
    Create {
        name: String,
        member: Option<ChannelGroupMember>,
    },
    Rename {
        id: String,
        name: String,
    },
    Manage {
        id: String,
        search: String,
    },
    Delete {
        id: String,
        name: String,
    },
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) enum NavEntry {
    Home,
    Shorts,
    Subscriptions,
    AllSubscriptions,
    Trending,
    Playlists,
    Playlist { browse_id: String, title: String },
    Channel { channel_id: String, name: String },
    Search { query: String },
    Watch { video_id: String },
    History,
    Saved,
    Downloads,
    Settings,
}

pub(super) const MAIN_WIN_MIN_SIZE: egui::Vec2 = egui::vec2(840.0, 540.0);
pub(super) const WIN_PIP_DEFAULT_SIZE: egui::Vec2 = egui::vec2(448.0, 252.0);
pub(super) const WIN_PIP_MIN_SIZE: egui::Vec2 = egui::vec2(224.0, 126.0);
pub(super) const WIN_PIP_MAX_SIZE: egui::Vec2 = egui::vec2(960.0, 540.0);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlayerMenu {
    None,
    Settings,
    SettingsQuality,
    SettingsSpeed,
    SettingsAudioTrack,
    SettingsEqualizer,
    SettingsBookmarks,
    SettingsAspect,
    SettingsTools,
    Captions,
    SleepTimer,
}

impl PlayerMenu {
    pub fn is_settings_family(self) -> bool {
        matches!(
            self,
            Self::Settings
                | Self::SettingsQuality
                | Self::SettingsSpeed
                | Self::SettingsAudioTrack
                | Self::SettingsEqualizer
                | Self::SettingsBookmarks
                | Self::SettingsAspect
                | Self::SettingsTools
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum SleepTimer {
    Off,
    EndOfVideo,
    Until(Instant),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

impl RepeatMode {
    pub(crate) fn next(self, has_queue: bool) -> Self {
        match (self, has_queue) {
            (Self::Off, true) => Self::All,
            (Self::All, true) => Self::One,
            (Self::One, _) => Self::Off,
            (Self::Off, false) => Self::One,
            (Self::All, false) => Self::Off,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum SettingsTab {
    #[default]
    General,
    Account,
    Playback,
    Ai,
    Appearance,
    Engine,
    Connections,
    Privacy,
    Data,
    Shortcuts,
    Diagnostics,
    About,
}

impl SettingsTab {
    pub const ALL: [Self; 12] = [
        Self::General,
        Self::Account,
        Self::Playback,
        Self::Ai,
        Self::Appearance,
        Self::Engine,
        Self::Connections,
        Self::Privacy,
        Self::Data,
        Self::Shortcuts,
        Self::Diagnostics,
        Self::About,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::General => crate::i18n::t("settings.tabs.general"),
            Self::Account => crate::i18n::t("settings.tabs.account"),
            Self::Playback => crate::i18n::t("settings.tabs.playback"),
            Self::Ai => crate::i18n::t("settings.tabs.ai"),
            Self::Appearance => crate::i18n::t("settings.tabs.appearance"),
            Self::Engine => crate::i18n::t("settings.tabs.engine"),
            Self::Connections => crate::i18n::t("settings.tabs.connections"),
            Self::Privacy => crate::i18n::t("settings.tabs.privacy"),
            Self::Data => crate::i18n::t("settings.tabs.data"),
            Self::Shortcuts => crate::i18n::t("settings.tabs.shortcuts"),
            Self::Diagnostics => crate::i18n::t("settings.tabs.diagnostics"),
            Self::About => crate::i18n::t("settings.tabs.about"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum HudIcon {
    Play,
    Pause,
    SeekBack,
    SeekForward,
    VolumeOn,
    VolumeMuted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DownloadState {
    Queued,
    Downloading,
    Paused,
    Failed,
    Completed,
}

#[derive(Clone, Debug)]
pub(crate) struct ActiveDownload {
    pub id: u64,
    pub video_id: String,
    pub title: String,
    pub audio_only: bool,
    pub max_height: u32,
    pub embed_subs: bool,
    pub embed_thumbnail: bool,
    pub state: DownloadState,
    pub percent: f32,
    pub downloaded_size: String,
    pub speed: String,
    pub total_size: String,
    pub eta: String,
    pub status: String,
    pub error: Option<String>,
    pub output_path: Option<std::path::PathBuf>,
    pub batch_label: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct BatchDownloadEntry {
    pub video_id: String,
    pub title: String,
    pub channel: String,
    pub duration_secs: f64,
    pub selected: bool,
}

#[derive(Clone, Debug)]
pub(crate) enum DownloadModalTarget {
    Single {
        video_id: String,
        title: String,
        duration_secs: f64,
        probe: Option<crate::ytdlp::DownloadProbeInfo>,
        probing: bool,
        probe_error: Option<String>,
    },
    Batch {
        heading: String,
        items: Vec<BatchDownloadEntry>,
        url_input: String,
        resolving: bool,
        resolve_error: Option<String>,
        search_filter: String,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct DownloadModalState {
    pub target: DownloadModalTarget,
    pub audio_only: bool,
    pub selected_height: u32,
    pub embed_subs: bool,
    pub embed_thumbnail: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct ShortsOutgoing {
    pub thumbnail_url: String,
    pub title: String,
    pub channel: String,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct LastSponsorSkip {
    pub seg_start: f64,
    pub seg_end: f64,
    pub from_pos: f64,
    pub category: SponsorCategory,
    pub at: Instant,
}

#[derive(Clone, Debug)]
pub(crate) struct ActiveLiveDvr {
    pub session_id: u64,
    pub video_track_id: String,
    pub audio_track_id: Option<String>,
    pub start_sq: u64,
    pub seek_base_secs: f64,
    pub anchor_mpv_pos: Option<f64>,
    pub seek_load_at: Instant,
    pub cache_pause: Option<(Instant, i64)>,
}

pub(crate) fn parse_lcat_url(url: &str) -> Option<(u64, String, u64)> {
    let (_, after) = url.split_once("/lcat/")?;
    let (path, query) = after.split_once('?').unwrap_or((after, ""));
    let (sid_str, track_id) = path.split_once('/')?;
    let session_id = sid_str.parse::<u64>().ok()?;
    let start_sq = query
        .split('&')
        .find_map(|kv| kv.strip_prefix("start_sq="))
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);
    Some((session_id, track_id.to_owned(), start_sq))
}

/// Renderers keep a read snapshot while handling actions that can change the
/// active tab. Only copy the payload if an edit overlaps a live snapshot.
#[derive(Clone, Debug)]
pub(crate) struct SharedWatch(Arc<WatchData>);

impl From<WatchData> for SharedWatch {
    fn from(data: WatchData) -> Self {
        Self(Arc::new(data))
    }
}

impl std::ops::Deref for SharedWatch {
    type Target = WatchData;

    fn deref(&self) -> &WatchData {
        &self.0
    }
}

impl std::ops::DerefMut for SharedWatch {
    fn deref_mut(&mut self) -> &mut WatchData {
        Arc::make_mut(&mut self.0)
    }
}

#[test]
fn watch_snapshots_share_reads_and_isolate_edits() {
    let mut watch = SharedWatch::from(crate::innertube::build_watch_data(
        "test",
        serde_json::json!({}),
        None,
    ));
    watch.related.push(VideoItem::default());
    let snapshot = watch.clone();
    assert!(Arc::ptr_eq(&watch.0, &snapshot.0));

    watch.related.clear();
    assert_eq!(snapshot.related.len(), 1);
    assert!(watch.related.is_empty());
    let unique = Arc::as_ptr(&watch.0);
    watch.is_liked = true;
    assert_eq!(Arc::as_ptr(&watch.0), unique);
    assert!(!snapshot.is_liked);
}

pub(crate) struct PlayerSlot {
    pub mpv: Option<MpvPlayer>,
    pub watch: Option<SharedWatch>,
    pub active_watch_id: Option<String>,
    pub watch_loading: bool,
    pub watch_loading_since: Option<Instant>,
    pub playback: PlaybackState,
    pub watch_started_at: Option<Instant>,
    pub active_stream_urls: (String, Option<String>),
    pub active_live_dvr: Option<ActiveLiveDvr>,
    pub playing_hls_master: bool,
    pub pending_hls_target_height: Option<u32>,
    pub stream_recovery_attempts: u8,
    pub live_rejoin_attempts: u8,
    pub stream_recovering: Option<String>,
    pub stream_recovering_since: Option<Instant>,
    pub(super) access_notice: Option<super::access::Notice>,
    pub last_error: Option<String>,
    pub net_auto_reloaded: bool,
    pub buffering_since: Option<Instant>,
    pub stall_since: Option<Instant>,
    pub stall_last_pos: f64,
    pub frame_stall_count: u64,
    pub frame_stall_pos: f64,
    pub frame_stall_since: Option<Instant>,
    pub hwdec_fallback_tried: bool,
    pub last_abr_switch_at: Option<Instant>,
    pub stable_playback_since: Option<Instant>,
    pub last_abr_progress_pos: f64,
    pub abr_initial_format_idx: Option<usize>,
    pub abr_target_height: Option<u32>,
    pub abr_downgraded: bool,
    pub abr_upgrade_attempts: u8,
    pub abr_tried_formats: HashSet<usize>,
    pub seeking_pos: Option<f64>,
    pub volume: f64,
    pub muted: bool,
    pub speed: f64,
    pub selected_format_idx: Option<usize>,
    pub selected_audio_idx: usize,
    pub selected_caption_idx: Option<usize>,
    pub selected_caption_tlang: Option<String>,
    pub secondary_caption_idx: Option<usize>,
    pub secondary_caption_tlang: Option<String>,
    pub audio_only_mode: bool,
    pub ab_loop_a: Option<f64>,
    pub ab_loop_b: Option<f64>,
    pub transcript: Vec<TranscriptCue>,
    pub transcript_loading: bool,
    pub transcript_error: Option<String>,
    pub transcript_query: String,
    pub transcript_auto_scroll: bool,
    pub transcript_last_active_idx: Option<usize>,
    pub transcript_caption_idx: usize,
    pub autocut: AutoCutRuntime,
    pub video_ai: VideoAiRuntime,
    pub stt: SttRuntime,
    pub used_ytdlp: bool,
    pub stream_source: String,
    pub sponsor_segments: Vec<SponsorSegment>,
    pub last_skipped_end: f64,
    pub sponsor_unskipped: Vec<(f64, f64)>,
    pub last_sponsor_skip: Option<LastSponsorSkip>,
    pub active_playing_playlist_id: Option<String>,
    pub force_start_from_zero: bool,
    pub link_start: Option<u32>,
    pub pending_resume: Option<(String, f64, Option<f32>)>,
    pub comments: Vec<CommentItem>,
    pub comments_next_token: Option<String>,
    pub comments_loading: bool,
    pub comment_sort_options: Vec<(String, String)>,
    pub selected_comment_sort: usize,
    pub comment_create_params: Option<String>,
    pub comment_draft: String,
    pub comment_reply_target_id: Option<String>,
    pub comment_reply_target_author: String,
    pub comment_reply_draft: String,
    pub comment_emotes: Vec<LiveChatEmote>,
    pub show_chapters: bool,
    pub show_description: bool,
    pub watch_scrolled_into_pip: bool,
    pub scroll_watch_to_top: bool,
    pub player_menu: PlayerMenu,
    pub live_chat: Vec<LiveChatMessage>,
    pub live_chat_token: Option<String>,
    pub live_chat_next_poll: Option<Instant>,
    pub live_chat_send_params: Option<String>,
    pub live_chat_draft: String,
    pub live_chat_emotes: Vec<LiveChatEmote>,
    pub live_chat_is_replay: bool,
    pub live_chat_replay_initial_token: Option<String>,
    pub live_chat_last_replay_pos: f64,
    pub live_chat_replay_pending: Vec<LiveChatMessage>,
    pub live_chat_generation: u64,
    pub live_chat_in_flight: bool,
    pub live_chat_emote_picker_open: bool,
    pub live_chat_view_options: Vec<LiveChatViewOption>,
    pub live_chat_view_menu_open: bool,
    pub live_chat_emote_tab: u8,
    pub live_chat_emote_search: String,
    pub live_chat_viewer_is_member: Option<bool>,
    pub live_chat_viewer_badge_url: Option<String>,
    pub live_chat_restricted_msg: Option<String>,
    pub live_chat_poll: Option<LiveChatPoll>,
    pub live_chat_poll_collapsed: bool,
    pub right_tab: RightTab,
    pub start_paused: bool,
    pub live_needs_resync: bool,
    pub live_seek_edge_pending: bool,
    pub paused_since: Option<Instant>,
    pub hibernated_pos: Option<f64>,
    pub related_base: Vec<VideoItem>,
    pub related_base_continuation: Option<String>,
    pub up_next_active_chip: usize,
    pub up_next_loading: bool,
    pub queue: Vec<VideoItem>,
    pub queue_history: Vec<VideoItem>,
    pub queue_repeat_overflow: Vec<VideoItem>,
    pub repeat_mode: RepeatMode,
    pub queue_shuffle: bool,
    pub active_mix_id: Option<String>,
    pub active_mix_title: String,
    pub active_mix_continuation: Option<String>,
    pub active_mix_loading: bool,
    pub pip_queue_open: bool,
}

impl PlayerSlot {
    pub fn new(speed: f64) -> Self {
        Self {
            mpv: None,
            watch: None,
            active_watch_id: None,
            watch_loading: false,
            watch_loading_since: None,
            playback: PlaybackState::default(),
            watch_started_at: None,
            active_stream_urls: (String::new(), None),
            active_live_dvr: None,
            playing_hls_master: false,
            pending_hls_target_height: None,
            stream_recovery_attempts: 0,
            live_rejoin_attempts: 0,
            stream_recovering: None,
            stream_recovering_since: None,
            access_notice: None,
            last_error: None,
            net_auto_reloaded: false,
            buffering_since: None,
            stall_since: None,
            stall_last_pos: 0.0,
            frame_stall_count: 0,
            frame_stall_pos: 0.0,
            frame_stall_since: None,
            hwdec_fallback_tried: false,
            last_abr_switch_at: None,
            stable_playback_since: None,
            last_abr_progress_pos: 0.0,
            abr_initial_format_idx: None,
            abr_target_height: None,
            abr_downgraded: false,
            abr_upgrade_attempts: 0,
            abr_tried_formats: HashSet::new(),
            seeking_pos: None,
            volume: 100.0,
            muted: false,
            speed,
            selected_format_idx: None,
            selected_audio_idx: 0,
            selected_caption_idx: None,
            selected_caption_tlang: None,
            secondary_caption_idx: None,
            secondary_caption_tlang: None,
            audio_only_mode: false,
            ab_loop_a: None,
            ab_loop_b: None,
            transcript: Vec::new(),
            transcript_loading: false,
            transcript_error: None,
            transcript_query: String::new(),
            transcript_auto_scroll: true,
            transcript_last_active_idx: None,
            transcript_caption_idx: 0,
            autocut: AutoCutRuntime::default(),
            video_ai: VideoAiRuntime::default(),
            stt: SttRuntime::default(),
            used_ytdlp: false,
            stream_source: String::new(),
            sponsor_segments: Vec::new(),
            last_skipped_end: -1.0,
            sponsor_unskipped: Vec::new(),
            last_sponsor_skip: None,
            active_playing_playlist_id: None,
            force_start_from_zero: false,
            link_start: None,
            pending_resume: None,
            comments: Vec::new(),
            comments_next_token: None,
            comments_loading: false,
            comment_sort_options: Vec::new(),
            selected_comment_sort: 0,
            comment_create_params: None,
            comment_draft: String::new(),
            comment_reply_target_id: None,
            comment_reply_target_author: String::new(),
            comment_reply_draft: String::new(),
            comment_emotes: Vec::new(),
            show_chapters: false,
            show_description: false,
            watch_scrolled_into_pip: false,
            scroll_watch_to_top: false,
            player_menu: PlayerMenu::None,
            live_chat: Vec::new(),
            live_chat_token: None,
            live_chat_next_poll: None,
            live_chat_send_params: None,
            live_chat_draft: String::new(),
            live_chat_emotes: Vec::new(),
            live_chat_is_replay: false,
            live_chat_replay_initial_token: None,
            live_chat_last_replay_pos: 0.0,
            live_chat_replay_pending: Vec::new(),
            live_chat_generation: 0,
            live_chat_in_flight: false,
            live_chat_emote_picker_open: false,
            live_chat_view_options: Vec::new(),
            live_chat_view_menu_open: false,
            live_chat_emote_tab: 0,
            live_chat_emote_search: String::new(),
            live_chat_viewer_is_member: None,
            live_chat_viewer_badge_url: None,
            live_chat_restricted_msg: None,
            live_chat_poll: None,
            live_chat_poll_collapsed: false,
            right_tab: RightTab::UpNext,
            start_paused: false,
            live_needs_resync: false,
            live_seek_edge_pending: false,
            paused_since: None,
            hibernated_pos: None,
            related_base: Vec::new(),
            related_base_continuation: None,
            up_next_active_chip: 0,
            up_next_loading: false,
            queue: Vec::new(),
            queue_history: Vec::new(),
            queue_repeat_overflow: Vec::new(),
            repeat_mode: RepeatMode::Off,
            queue_shuffle: false,
            active_mix_id: None,
            active_mix_title: String::new(),
            active_mix_continuation: None,
            active_mix_loading: false,
            pip_queue_open: false,
        }
    }

    pub fn matches_video(&self, video_id: &str) -> bool {
        self.active_watch_id.as_deref() == Some(video_id)
            || self.watch.as_ref().is_some_and(|w| w.id == video_id)
    }

    pub fn clear_for_new_video(&mut self, video_id: &str) {
        self.active_watch_id = Some(video_id.to_owned());
        self.watch_scrolled_into_pip = false;
        self.scroll_watch_to_top = true;
        self.watch_loading = true;
        self.watch_loading_since = Some(Instant::now());
        self.used_ytdlp = false;
        self.start_paused = false;
        self.live_needs_resync = false;
        self.live_seek_edge_pending = false;
        self.paused_since = None;
        self.hibernated_pos = None;
        self.watch_started_at = None;
        self.active_stream_urls = (String::new(), None);
        self.active_live_dvr = None;
        self.playing_hls_master = false;
        self.pending_hls_target_height = None;
        self.stream_recovery_attempts = 0;
        self.live_rejoin_attempts = 0;
        self.stream_recovering = None;
        self.stream_recovering_since = None;
        self.last_error = None;
        self.net_auto_reloaded = false;
        self.buffering_since = None;
        self.stall_since = None;
        self.stall_last_pos = 0.0;
        self.frame_stall_count = 0;
        self.frame_stall_pos = 0.0;
        self.frame_stall_since = None;
        self.hwdec_fallback_tried = false;
        self.last_abr_switch_at = None;
        self.stable_playback_since = None;
        self.last_abr_progress_pos = 0.0;
        self.abr_initial_format_idx = None;
        self.abr_target_height = None;
        self.abr_downgraded = false;
        self.abr_upgrade_attempts = 0;
        self.abr_tried_formats.clear();
        self.sponsor_segments.clear();
        self.last_skipped_end = -1.0;
        self.sponsor_unskipped.clear();
        self.last_sponsor_skip = None;
        self.seeking_pos = None;
        self.selected_audio_idx = 0;
        self.selected_caption_idx = None;
        self.selected_caption_tlang = None;
        self.secondary_caption_idx = None;
        self.secondary_caption_tlang = None;
        self.ab_loop_a = None;
        self.ab_loop_b = None;
        self.transcript.clear();
        self.transcript_loading = false;
        self.transcript_error = None;
        self.transcript_query.clear();
        self.transcript_auto_scroll = true;
        self.transcript_last_active_idx = None;
        self.transcript_caption_idx = 0;
        self.autocut.reset_for_new_video();
        self.video_ai.reset_for_new_video();
        self.stt.cancel_and_reset();
        self.player_menu = PlayerMenu::None;
        self.comments.clear();
        self.comments_next_token = None;
        self.comments_loading = false;
        self.comment_sort_options.clear();
        self.selected_comment_sort = 0;
        self.comment_create_params = None;
        self.comment_draft.clear();
        self.comment_reply_target_id = None;
        self.comment_reply_target_author.clear();
        self.comment_reply_draft.clear();
        self.comment_emotes.clear();
        self.show_chapters = false;
        self.live_chat.clear();
        self.live_chat_token = None;
        self.live_chat_next_poll = None;
        self.live_chat_send_params = None;
        self.live_chat_draft.clear();
        self.live_chat_emotes.clear();
        self.live_chat_is_replay = false;
        self.live_chat_replay_initial_token = None;
        self.live_chat_last_replay_pos = 0.0;
        self.live_chat_replay_pending.clear();
        self.live_chat_generation = self.live_chat_generation.wrapping_add(1);
        self.live_chat_in_flight = false;
        self.live_chat_emote_picker_open = false;
        self.live_chat_view_options.clear();
        self.live_chat_view_menu_open = false;
        self.live_chat_emote_tab = 0;
        self.live_chat_emote_search.clear();
        self.live_chat_viewer_is_member = None;
        self.live_chat_viewer_badge_url = None;
        self.live_chat_restricted_msg = None;
        self.live_chat_poll = None;
        self.live_chat_poll_collapsed = false;
        self.related_base.clear();
        self.related_base_continuation = None;
        self.up_next_active_chip = usize::MAX;
        self.up_next_loading = false;
    }

    pub fn ensure_mpv(
        &mut self,
        data_dir: &std::path::Path,
        gpa: &Option<GlProcAddrFn>,
        ctx: &egui::Context,
        volume: f64,
        hwdec: HwdecMode,
        sub_font_size: u32,
        sub_bg_opacity: f32,
    ) {
        self.ensure_mpv_inner(
            data_dir,
            gpa,
            ctx,
            volume,
            hwdec,
            sub_font_size,
            sub_bg_opacity,
            false,
        );
    }

    pub fn ensure_short_mpv(
        &mut self,
        data_dir: &std::path::Path,
        gpa: &Option<GlProcAddrFn>,
        ctx: &egui::Context,
        volume: f64,
        hwdec: HwdecMode,
        sub_font_size: u32,
        sub_bg_opacity: f32,
    ) {
        self.ensure_mpv_inner(
            data_dir,
            gpa,
            ctx,
            volume,
            hwdec,
            sub_font_size,
            sub_bg_opacity,
            true,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn ensure_mpv_inner(
        &mut self,
        data_dir: &std::path::Path,
        gpa: &Option<GlProcAddrFn>,
        ctx: &egui::Context,
        volume: f64,
        hwdec: HwdecMode,
        sub_font_size: u32,
        sub_bg_opacity: f32,
        is_short: bool,
    ) {
        if self.mpv.is_some() {
            return;
        }
        if let Some(gpa) = gpa.clone() {
            let created = if is_short {
                MpvPlayer::new_short(data_dir, gpa, ctx.clone())
            } else {
                MpvPlayer::new(data_dir, gpa, ctx.clone())
            };
            if let Ok(player) = created {
                player.set_volume(volume);
                player.set_mute(self.muted);
                player.set_hwdec(hwdec);
                player.set_subtitle_style(sub_font_size, sub_bg_opacity);
                self.mpv = Some(player);
            }
        }
    }
}

#[cfg(test)]
mod video_ai_tests {
    use super::*;

    fn cue(text: &str, start_secs: f64) -> TranscriptCue {
        TranscriptCue { text: text.into(), start_secs, end_secs: start_secs + 1.0 }
    }

    #[test]
    fn changed_cues_retire_analysis_requests_and_preserve_chat() {
        let mut cues = vec![cue("hello", 0.0)];
        for next in [
            vec![cue("halo", 0.0)],
            vec![cue("halo", 0.0), cue("lagi", 1.0)],
            vec![cue("halo", 0.0), cue("lagi", 1.5)],
            vec![],
        ] {
            let mut ai = VideoAiRuntime {
                summary: Some(Default::default()),
                chapters: Some(Default::default()),
                summary_req_id: Some(1),
                chapters_req_id: Some(2),
                summary_loading: true,
                chapters_loading: true,
                ask_messages: vec![AiChatMessage::user("question")],
                ask_draft: "draft".into(),
                ..Default::default()
            };
            ai.replace_transcript(&mut cues, next.clone());
            assert_eq!(cues, next);
            assert!(ai.summary.is_none() && ai.chapters.is_none());
            assert!(ai.summary_req_id.is_none() && ai.chapters_req_id.is_none());
            assert!(!ai.summary_loading && !ai.chapters_loading);
            assert_eq!(ai.ask_messages.len(), 1);
            assert_eq!(ai.ask_draft, "draft");
        }
    }

    #[test]
    fn identical_cues_keep_results_and_pending_requests() {
        let mut cues = vec![cue("hello", 0.0)];
        let mut ai = VideoAiRuntime {
            summary: Some(Default::default()),
            chapters_req_id: Some(7),
            chapters_loading: true,
            ..Default::default()
        };
        ai.replace_transcript(&mut cues, vec![cue("hello", 0.0)]);
        assert!(ai.summary.is_some());
        assert_eq!(ai.chapters_req_id, Some(7));
        assert!(ai.chapters_loading);
    }
}
