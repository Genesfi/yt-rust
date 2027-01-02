pub(crate) mod access;
mod autocut_ctrl;
mod cards;
mod channel_sort;
mod emoji;
mod pages;
mod playback;
mod responses;
mod shortcuts;
mod sidebar;
mod state;
mod tabs;
mod topbar;
mod watch;

fn open_watch_in_browser(ctx: &egui::Context, url: &str) {
    #[cfg(windows)]
    if crate::links::handles_https() {
        if let Err(err) = crate::links::open_browser(url) {
            crate::links::show_error(&err);
        }
        return;
    }
    ctx.open_url(egui::OpenUrl::new_tab(url));
}

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::glow;
use egui::{Align, Color32, Frame, Layout, Margin, ViewportCommand};

use crate::ai_cut::AiCutConfig;
use crate::audio_viz::AudioSpectrumHandle;
use crate::autocut::{AutoCutConfig, AutoCutRuntime};
use crate::stt::{SttConfig, SttRuntime};
use crate::ui::state::VideoAiRuntime;
use crate::backend::{Backend, DownloadControlAction, Request};
use crate::i18n;
use crate::innertube;
use crate::model::{
    AccentPreset, AmbientMode, AppLogo, AspectMode, BlockedChannel, ChannelGroup, ChannelInfo,
    ChannelNotificationParams, CommentItem, CommunityPost, EqPreset, FeedChip,
    HoverPreviewQuality, HwdecMode, LastWatched, LiveChatEmote, LiveChatMessage, LiveChatPoll,
    LiveChatViewOption, NotificationMenuItem, PlaylistHistoryEntry, PlaylistOption,
    PlaylistPrivacy, PlaylistSortMode, PlaylistSummary, PlaylistsLibraryFilter, PoTokenMode,
    PreferredQuality, SavedLivePollVote, SearchChannelResult, SearchFilter, SearchSuggestion,
    ShortcutConfig,
    ShortcutSlot, ShortsFeedMode, SidebarChannel, SpectrumTheme, SponsorAction, SponsorCategory,
    SponsorSegment, SubscribedChannel, SubscriptionSortOption, SubscriptionsSort,
    SubtitleColorPreset, ThemeMode, TranscriptCue, UpNextFilterMode, VideoItem, WatchData,
    WindowMaterial, format_hex_rgb, matches_blocked_channel, normalize_playlist_history_id,
    parse_hex_rgb, should_hide_video_item, upsert_playlist_history,
};
use crate::mpv::{
    AMB_GRID_H, AMB_GRID_W, GlProcAddrFn, LibmpvDownloadProgress, LibmpvDownloadStage, MpvPlayer,
    PlaybackState,
};
use crate::os_media::OsMedia;
use crate::theme;
use crate::win_shell::WinShell;
use crate::ytdlp;

use cards::{GridAction, draw_video_grid};
use playback::{accumulate_seekbar_delta, clamped_live_seek_target};
#[cfg(test)]
use playback::{
    AbrFallbackAction, is_genuine_frame_stall, pick_abr_fallback_action, pick_abr_recovery_idx,
    should_upgrade_to_target, sleep_fade_gain,
};
use state::{
    ActiveDownload, BatchDownloadEntry, ChannelGroupModal, DownloadModalState, DownloadModalTarget,
    DownloadState, HistoryFilter, HudIcon, LastSponsorSkip, NavEntry, NotifFilter, Page,
    PlayerMenu, PlayerSlot, RepeatMode, RightTab, SettingsTab, SharedWatch, ShortsOutgoing,
    SleepTimer, SubsFilter, WIN_PIP_MAX_SIZE, WIN_PIP_MIN_SIZE,
};
#[cfg(test)]
use tabs::{bg_index_for_visual_tab, plan_tab_move, plan_tab_switch, visual_tab_for_bg_index};

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TabStyle {
    #[default]
    #[serde(alias = "joined", alias = "bottom_bloom", alias = "drop_shadow")]
    BottomGlow,
    Classic,
    Glass,
    Ambient,
    Aurora,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TabColor {
    #[default]
    Video,
    Accent,
    Custom,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct TabGlow {
    enabled: bool,
    all_playing: bool,
    player_glow: bool,
    style: TabStyle,
    source: TabColor,
    custom: [u8; 3],
    intensity: u32,
}

impl Default for TabGlow {
    fn default() -> Self {
        Self {
            enabled: true,
            all_playing: false,
            player_glow: true,
            style: TabStyle::BottomGlow,
            source: TabColor::Video,
            custom: [62, 166, 255],
            intensity: 72,
        }
    }
}

impl TabGlow {
    fn restore(settings: Option<Self>, mode: Option<&str>, enabled: bool) -> Self {
        let mut value = settings.unwrap_or_else(|| Self {
            enabled: mode.map_or(enabled, |s| s != "off"),
            all_playing: mode == Some("all"),
            style: if matches!(mode, Some("active" | "all")) {
                TabStyle::Aurora
            } else {
                TabStyle::BottomGlow
            },
            ..Self::default()
        });
        value.intensity = value.intensity.clamp(1, 100);
        value
    }
}

pub struct YtApp {
    pub(super) backend: Backend,
    pub(super) egui_ctx: egui::Context,
    pub(super) mpv: Option<MpvPlayer>,
    pub(super) os_media: Option<OsMedia>,
    pub(super) win_shell: Option<WinShell>,
    #[cfg(windows)]
    pub(super) link_integration: Option<crate::links::Integration>,
    pub(super) mpv_error: Option<String>,
    pub(super) libmpv_installed: bool,
    pub(super) get_proc_address: Option<GlProcAddrFn>,
    pub(super) downloading_mpv: bool,
    pub(super) mpv_download_progress: Option<LibmpvDownloadProgress>,
    pub(super) net_online: Option<bool>,
    pub(super) net_probe_inflight: bool,
    pub(super) net_last_probe_at: Option<Instant>,
    pub(super) net_auto_reloaded: bool,
    pub(super) updating_stream_tools: bool,
    pub(super) stream_tools_status: Option<String>,

    pub(super) page: Page,
    pub(super) prev_page: Page,
    pub(super) active_watch_id: Option<String>,
    pub(super) nav_back: Vec<NavEntry>,
    pub(super) nav_forward: Vec<NavEntry>,
    pub(super) last_nav: NavEntry,
    pub(super) nav_applying: bool,
    pub(super) sidebar_expanded: bool,
    pub(super) sidebar_width: f32,

    pub(super) signed_in: bool,
    pub(super) signing_in: bool,
    pub(super) has_saved_browser_login: bool,
    pub(super) clearing_browser_login: bool,
    pub(super) sign_out_modal_open: bool,
    pub(super) sign_out_save_account: bool,
    pub(super) saved_accounts: Vec<crate::auth::SavedAccountSummary>,
    pub(super) account_name: Option<String>,
    pub(super) account_avatar: Option<String>,
    pub(super) account_channel_id: Option<String>,
    pub(super) show_topbar_account_name: bool,
    pub(super) tv_auth_linked: bool,
    pub(super) tv_link_pending: bool,
    pub(super) tv_link_code: Option<String>,
    pub(super) tv_link_url: Option<String>,
    pub(super) tv_link_error: Option<String>,
    pub(super) tv_hint_dismissed: bool,

    pub(super) notifications: Vec<NotificationMenuItem>,
    pub(super) notifications_loading: bool,
    pub(super) notifications_open: bool,
    pub(super) unread_notifications: u32,
    pub(super) notifications_seen_params: Option<String>,
    pub(super) notifications_loaded_at: Option<Instant>,
    pub(super) seen_fallback_notif_ids: std::collections::HashSet<String>,

    pub(super) search_input: String,
    pub(super) active_query: String,
    pub(super) search_suggestions: Vec<SearchSuggestion>,
    pub(super) search_history: Vec<String>,
    pub(super) remote_search_history: Vec<SearchSuggestion>,
    pub(super) search_history_delete_urls: HashMap<String, String>,
    pub(super) removed_search_history: HashSet<String>,
    pub(super) last_suggest_query: String,
    pub(super) last_suggest_edit: Option<Instant>,
    pub(super) search_popup_open: bool,
    pub(super) search_suggest_idx: Option<usize>,
    pub(super) search_typed_draft: String,
    pub(super) search_history_synced_at: Option<Instant>,

    pub(super) guide_channels: Vec<SidebarChannel>,
    pub(super) guide_playlists: Vec<PlaylistSummary>,
    pub(super) playlists_filter: PlaylistsLibraryFilter,
    pub(super) playlists_search: String,
    pub(super) playlist_create_modal_open: bool,
    pub(super) playlist_create_title: String,
    pub(super) playlist_create_desc: String,
    pub(super) playlist_create_privacy: PlaylistPrivacy,
    pub(super) playlist_edit_modal: Option<(String, String, String, PlaylistPrivacy)>,
    pub(super) playlist_delete_confirm: Option<(String, String)>,
    pub(super) subs_list_open: bool,
    pub(super) you_section_open: bool,
    pub(super) playlists_section_open: bool,
    pub(super) subs_sidebar_expanded: bool,
    pub(super) playlists_sidebar_expanded: bool,

    pub(super) active_playlist_id: Option<String>,
    pub(super) active_playlist_title: String,
    pub(super) active_playlist_description: String,
    pub(super) active_playlist_privacy: Option<PlaylistPrivacy>,
    pub(super) active_playlist_owner: String,
    pub(super) active_playlist_owner_id: Option<String>,
    pub(super) active_playlist_updated: String,
    pub(super) active_playlist_views: String,
    pub(super) active_playlist_cover_url: Option<String>,
    pub(super) playlist_items: Vec<VideoItem>,
    pub(super) playlist_continuation: Option<String>,
    pub(super) playlist_loading: bool,
    pub(super) playlist_is_editable: bool,
    pub(super) playlist_sort: PlaylistSortMode,
    pub(super) playlist_sort_desc: bool,
    pub(super) playlist_sort_prefs: HashMap<String, (PlaylistSortMode, bool)>,
    pub(super) playlist_search_query: String,
    pub(super) playlist_meta_edit_open: bool,
    pub(super) playlist_edit_title: String,
    pub(super) playlist_edit_desc: String,
    pub(super) playlist_edit_privacy: PlaylistPrivacy,
    pub(super) playlist_drag_idx: Option<usize>,
    pub(super) playlist_drag_hover_idx: Option<usize>,
    pub(super) playlist_drag_origin: Option<(egui::Pos2, Instant)>,
    pub(super) playlist_drag_active: bool,

    pub(super) home_items: Vec<VideoItem>,
    pub(super) home_chips: Vec<FeedChip>,
    pub(super) home_is_fallback: bool,
    pub(super) home_continuation: Option<String>,
    pub(super) home_loading: bool,
    pub(super) scroll_home_to_top: bool,
    pub(super) selected_topic_chip: usize,
    pub(super) chips_scroll_x: f32,
    pub(super) chips_scroll_target: f32,
    pub(super) chips_dragging: bool,
    pub(super) chips_drag_dist: f32,

    pub(super) subs_items: Vec<VideoItem>,
    pub(super) subs_continuation: Option<String>,
    pub(super) subs_loading: bool,
    pub(super) subs_filter: SubsFilter,
    pub(super) channel_groups: Vec<ChannelGroup>,
    pub(super) subs_group: Option<String>,
    pub(super) subs_group_autoload: u32,
    pub(super) subs_group_members_open: bool,
    pub(super) channel_group_modal: Option<ChannelGroupModal>,

    pub(super) all_subs_channels: Vec<SubscribedChannel>,
    pub(super) all_subs_sort_options: Vec<SubscriptionSortOption>,
    pub(super) all_subs_sort: SubscriptionsSort,
    pub(super) all_subs_search: String,
    pub(super) all_subs_continuation: Option<String>,
    pub(super) all_subs_loading: bool,

    pub(super) trending_items: Vec<VideoItem>,
    pub(super) trending_loading: bool,
    pub(super) explore_category: crate::model::ExploreCategory,

    pub(super) shorts_items: Vec<VideoItem>,
    pub(super) shorts_loading: bool,

    pub(super) channel_id: Option<String>,
    pub(super) channel_name: String,
    pub(super) channel_info: Option<ChannelInfo>,
    pub(super) channel_tab_params: Option<String>,
    channel_sort: channel_sort::ChannelSort,
    pub(super) channel_chips: Vec<FeedChip>,
    pub(super) channel_items: Vec<VideoItem>,
    pub(super) channel_posts: Vec<CommunityPost>,
    pub(super) channel_home_sections: Vec<crate::model::ChannelHomeSection>,
    pub(super) expanded_post_id: Option<String>,
    pub(super) post_comments: Vec<CommentItem>,
    pub(super) post_comments_next_token: Option<String>,
    pub(super) post_comments_loading: bool,
    pub(super) post_comment_create_params: Option<String>,
    pub(super) post_comment_draft: String,
    pub(super) post_reply_target_id: Option<String>,
    pub(super) post_reply_target_author: String,
    pub(super) post_reply_draft: String,
    pub(super) channel_continuation: Option<String>,
    pub(super) channel_requests: channel_sort::ChannelRequests,
    pub(super) channel_search_input: String,
    pub(super) channel_search_active: String,

    pub(super) search_channels: Vec<SearchChannelResult>,
    pub(super) search_items: Vec<VideoItem>,
    pub(super) search_filter: SearchFilter,
    pub(super) search_filters_open: bool,
    pub(super) search_continuation: Option<String>,
    pub(super) search_loading: bool,

    pub(super) history: Vec<VideoItem>,
    pub(super) playlist_history: Vec<PlaylistHistoryEntry>,
    pub(super) playlist_history_clear_confirm: bool,
    pub(super) active_playing_playlist_id: Option<String>,
    pub(super) opening_from_playlist: bool,
    pub(super) remote_history: Vec<VideoItem>,
    pub(super) remote_history_continuation: Option<String>,
    pub(super) remote_history_loading: bool,
    pub(super) history_search_input: String,
    pub(super) history_search_active: String,
    pub(super) history_clear_confirm: bool,
    pub(super) history_paused: bool,
    pub(super) history_clear_token: Option<String>,
    pub(super) history_pause_token: Option<String>,
    pub(super) saved: Vec<VideoItem>,
    pub(super) queue: Vec<VideoItem>,
    pub(super) queue_history: Vec<VideoItem>,
    pub(super) queue_repeat_overflow: Vec<VideoItem>,
    pub(super) active_mix_id: Option<String>,
    pub(super) active_mix_title: String,
    pub(super) active_mix_continuation: Option<String>,
    pub(super) active_mix_loading: bool,
    pub(super) queue_drag_idx: Option<usize>,
    pub(super) queue_drag_origin: Option<(egui::Pos2, Instant)>,
    pub(super) queue_drag_active: bool,
    pub(super) save_queue_open: bool,
    pub(super) save_queue_title: String,
    pub(super) save_queue_privacy: PlaylistPrivacy,
    pub(super) resume_positions: HashMap<String, f64>,
    pub(super) link_start: Option<u32>,
    pub(super) pending_resume: Option<(String, f64, Option<f32>)>,
    pub(super) force_start_from_zero: bool,
    pub(super) autoplay_played_ids: HashSet<String>,

    pub(super) watch_loading: bool,
    pub(super) watch: Option<SharedWatch>,
    pub(super) selected_format_idx: Option<usize>,
    pub(super) selected_audio_idx: usize,
    pub(super) selected_caption_idx: Option<usize>,
    pub(super) selected_caption_tlang: Option<String>,
    pub(super) secondary_caption_idx: Option<usize>,
    pub(super) secondary_caption_tlang: Option<String>,
    pub(super) audio_only_mode: bool,
    pub(super) ab_loop_a: Option<f64>,
    pub(super) ab_loop_b: Option<f64>,
    pub(super) repeat_mode: RepeatMode,
    pub(super) queue_shuffle: bool,
    pub(super) transcript: Vec<TranscriptCue>,
    pub(super) transcript_loading: bool,
    pub(super) transcript_error: Option<String>,
    pub(super) transcript_query: String,
    pub(super) transcript_auto_scroll: bool,
    pub(super) transcript_last_active_idx: Option<usize>,
    pub(super) transcript_caption_idx: usize,
    pub(super) autocut: AutoCutRuntime,
    pub(super) video_ai: VideoAiRuntime,
    pub(super) autocut_config: AutoCutConfig,
    pub(super) ai_cut_config: AiCutConfig,
    pub(super) stt: SttRuntime,
    pub(super) stt_config: SttConfig,
    pub(super) next_stt_job_id: u64,
    pub(super) next_video_ai_req_id: u64,
    pub(super) stt_tools_downloading: bool,
    pub(super) stt_tools_status: Option<String>,
    pub(super) stt_tools_error: Option<String>,
    pub(super) show_ai_seekbar_parts: bool,
    pub(super) ai_api_key_revealed: bool,
    pub(super) ai_models_loading: bool,
    pub(super) ai_fetched_models: Vec<String>,
    pub(super) ai_models_error: Option<String>,
    pub(super) used_ytdlp: bool,
    pub(super) stream_source: String,
    pub(super) sponsor_segments: Vec<SponsorSegment>,
    pub(super) last_skipped_end: f64,
    pub(super) sponsor_unskipped: Vec<(f64, f64)>,
    pub(super) last_sponsor_skip: Option<LastSponsorSkip>,

    pub(super) comments: Vec<CommentItem>,
    pub(super) comments_next_token: Option<String>,
    pub(super) comments_loading: bool,
    pub(super) comment_sort_options: Vec<(String, String)>,
    pub(super) selected_comment_sort: usize,
    pub(super) comment_create_params: Option<String>,
    pub(super) comment_draft: String,
    pub(super) comment_reply_target_id: Option<String>,
    pub(super) comment_reply_target_author: String,
    pub(super) comment_reply_draft: String,
    pub(super) comment_emotes: Vec<LiveChatEmote>,
    pub(super) yt_global_emotes: Vec<LiveChatEmote>,
    pub(super) show_chapters: bool,

    pub(super) live_chat: Vec<LiveChatMessage>,
    pub(super) live_chat_token: Option<String>,
    pub(super) live_chat_next_poll: Option<Instant>,
    pub(super) live_chat_send_params: Option<String>,
    pub(super) live_chat_draft: String,
    pub(super) live_chat_emotes: Vec<LiveChatEmote>,
    pub(super) live_chat_is_replay: bool,
    pub(super) live_chat_replay_initial_token: Option<String>,
    pub(super) live_chat_last_replay_pos: f64,
    pub(super) live_chat_replay_pending: Vec<LiveChatMessage>,
    pub(super) live_chat_generation: u64,
    pub(super) live_chat_in_flight: bool,
    pub(super) live_chat_emote_picker_open: bool,
    pub(super) live_chat_view_options: Vec<LiveChatViewOption>,
    pub(super) live_chat_view_menu_open: bool,
    pub(super) live_chat_emote_tab: u8,
    pub(super) live_chat_emote_search: String,
    pub(super) live_chat_viewer_is_member: Option<bool>,
    pub(super) live_chat_viewer_badge_url: Option<String>,
    pub(super) live_chat_restricted_msg: Option<String>,
    pub(super) live_chat_poll: Option<LiveChatPoll>,
    pub(super) live_chat_poll_collapsed: bool,
    pub(super) live_poll_votes: Vec<SavedLivePollVote>,
    pub(super) watch_right_panel_w: Option<f32>,
    pub(super) right_tab: RightTab,
    pub(super) related_base: Vec<VideoItem>,
    pub(super) related_base_continuation: Option<String>,
    pub(super) up_next_mode: UpNextFilterMode,
    pub(super) up_next_active_chip: usize,
    pub(super) up_next_loading: bool,
    pub(super) dropboard_online: bool,
    pub(super) dropboard_last_check: Option<Instant>,
    pub(super) active_player_tab: usize,
    pub(super) bg_player_tabs: Vec<Box<PlayerSlot>>,
    pub(super) mini_player_dismissed: bool,
    pub(super) mini_pip_tab: Option<usize>,
    pub(super) shorts_slot: Box<PlayerSlot>,
    pub(super) shorts_feed_mode: ShortsFeedMode,
    pub(super) shorts_sequence_continuation: Option<String>,
    pub(super) shorts_sequence_loading: bool,
    pub(super) shorts_left_at: Option<Instant>,
    pub(super) shorts_queue: Vec<VideoItem>,
    pub(super) shorts_idx: usize,
    pub(super) shorts_slide_anim: Option<(i8, Instant)>,
    pub(super) shorts_outgoing: Option<ShortsOutgoing>,
    pub(super) shorts_opened_at: Option<Instant>,
    pub(super) shorts_last_wheel_at: Option<Instant>,
    pub(super) shorts_comments_open: bool,
    pub(super) shorts_grid_view: bool,
    pub(super) shorts_paused_video: bool,
    pub(super) history_feedback_tokens: HashMap<String, String>,
    pub(super) active_downloads: Vec<ActiveDownload>,
    pub(super) next_download_id: u64,
    pub(super) download_concurrency: usize,
    pub(super) download_embed_subs: bool,
    pub(super) download_embed_thumbnail: bool,
    pub(super) download_modal: Option<DownloadModalState>,

    pub(super) playback: PlaybackState,
    pub(super) watch_loading_since: Option<Instant>,
    pub(super) watch_started_at: Option<Instant>,
    pub(super) active_stream_urls: (String, Option<String>),
    pub(super) active_live_dvr: Option<crate::ui::state::ActiveLiveDvr>,
    pub(super) playing_hls_master: bool,
    pub(super) pending_hls_target_height: Option<u32>,
    pub(super) stream_recovery_attempts: u8,
    pub(super) stream_recovering: Option<String>,
    pub(super) stream_recovering_since: Option<Instant>,
    pub(super) buffering_since: Option<Instant>,
    pub(super) stall_since: Option<Instant>,
    pub(super) stall_last_pos: f64,
    pub(super) network_switched_at: Option<Instant>,
    pub(super) frame_stall_count: u64,
    pub(super) frame_stall_pos: f64,
    pub(super) frame_stall_since: Option<Instant>,
    pub(super) hwdec_fallback_tried: bool,
    pub(super) last_abr_switch_at: Option<Instant>,
    pub(super) stable_playback_since: Option<Instant>,
    pub(super) last_abr_progress_pos: f64,
    pub(super) abr_initial_format_idx: Option<usize>,
    pub(super) abr_target_height: Option<u32>,
    pub(super) abr_downgraded: bool,
    pub(super) abr_upgrade_attempts: u8,
    pub(super) abr_tried_formats: HashSet<usize>,
    pub(super) seeking_pos: Option<f64>,
    pub(super) volume: f64,
    pub(super) muted: bool,
    pub(super) speed: f64,
    pub(super) aspect_mode: AspectMode,
    pub(super) hold_boost_restore_speed: Option<f64>,
    pub(super) hold_boost_space_since: Option<Instant>,
    pub(super) hold_boost_mouse_since: Option<Instant>,
    pub(super) hold_boost_suppress_click: bool,
    pub(super) live_rejoin_attempts: u8,
    pub(super) last_bg_poll_at: Option<Instant>,
    pub(super) hover_prefetch_candidate: Option<(String, Instant)>,
    pub(super) hover_prefetched_ids: HashSet<String>,
    pub(super) preferred_quality: PreferredQuality,
    pub(super) quality_mode: crate::model::QualitySelectionMode,
    pub(super) resolving_ytdlp: bool,
    pub(super) hover_preview_quality: HoverPreviewQuality,
    pub(super) hover_preview_muted: bool,
    pub(super) hover_preview_mpv: Option<MpvPlayer>,
    pub(super) hover_preview_playback: PlaybackState,
    pub(super) hover_preview_candidate: Option<(String, Instant)>,
    pub(super) hover_preview_loading_id: Option<String>,
    pub(super) hover_preview_active_id: Option<String>,
    pub(super) hover_preview_urls: (String, Option<String>),
    pub(super) hover_preview_duration: f64,
    pub(super) hover_preview_last_hover_at: Option<Instant>,
    pub(super) hover_preview_stopped_at: Option<Instant>,
    pub(super) retired_mpv: Arc<Mutex<Vec<MpvPlayer>>>,
    #[cfg(windows)]
    pub(super) shared_renderer_at_start: bool,
    pub(super) renderer: crate::decoder::Renderer,
    pub(super) preferred_codec: yt_core::codec::PreferredCodec,
    pub(super) hwdec_mode: HwdecMode,
    pub(super) download_dir: String,
    pub(super) sponsorblock_enabled: bool,
    pub(super) sponsorblock_rules: HashMap<SponsorCategory, SponsorAction>,
    pub(super) sponsorblock_skip_bg: bool,
    pub(super) sponsorblock_show_undo: bool,
    pub(super) sponsorblock_whitelist: Vec<String>,
    pub(super) sponsorblock_cache: HashMap<String, Vec<SponsorSegment>>,
    pub(super) sponsorblock_last_ok: Option<bool>,
    pub(super) dearrow_enabled: bool,
    pub(super) dearrow_titles: bool,
    pub(super) dearrow_thumbnails: bool,
    pub(super) dearrow_feed_cards: bool,
    pub(super) dearrow_cache: Arc<HashMap<String, (Option<String>, Option<String>)>>,
    pub(super) dearrow_inflight: HashSet<String>,
    pub(super) dearrow_failed_at: HashMap<String, Instant>,
    pub(super) dearrow_show_original: HashSet<String>,
    pub(super) ryd_enabled: bool,
    pub(super) ryd_cache: HashMap<String, String>,
    pub(super) ryd_inflight: HashSet<String>,
    pub(super) sync_history: bool,
    pub(super) incognito_mode: bool,
    pub(super) hide_shorts: bool,
    pub(super) title_filter_keywords: Vec<String>,
    pub(super) title_filter_input: String,
    pub(super) blocked_channels: Vec<BlockedChannel>,
    pub(super) block_channel_input: String,
    pub(super) autoplay_next: bool,
    pub(super) default_audio_only: bool,
    pub(super) auto_resume_on_start: bool,
    pub(super) theater_mode: bool,
    pub(super) fullscreen: bool,
    pub(super) fullscreen_live_chat_open: bool,
    pub(super) win_pip_mode: bool,
    pub(super) win_pip_saved_rect: Option<egui::Rect>,
    pub(super) win_pip_saved_phys_pos: Option<(i32, i32)>,
    pub(super) win_pip_saved_maximized: bool,
    pub(super) win_pip_saved_aot: bool,
    pub(super) win_pip_saved_page: Page,
    pub(super) win_pip_last_pos: Option<(i32, i32)>,
    pub(super) win_pip_last_size: Option<[f32; 2]>,
    pub(super) win_pip_pending_pos: Option<(i32, i32)>,
    pub(super) win_pip_pending_frames: u8,
    pub(super) win_pip_entered_at: Option<Instant>,
    pub(super) win_pip_last_ppp: f32,
    pub(super) win_pip_last_aspect: f32,
    pub(super) win_pip_monitor_check_at: Option<Instant>,
    pub(super) win_pip_vol_dragging: bool,
    pub(super) always_on_top: bool,
    pub(super) sleep_timer: SleepTimer,
    pub(super) sleep_fade_enabled: bool,
    pub(super) sleep_fade_active: bool,
    pub(super) sleep_pick_h: u32,
    pub(super) sleep_pick_m: u32,
    pub(super) sleep_pick_s: u32,
    pub(super) sleep_editing_seg: Option<u8>,
    pub(super) sleep_seg_buf: String,
    pub(super) start_paused: bool,
    pub(super) live_needs_resync: bool,
    pub(super) live_seek_edge_pending: bool,
    pub(super) paused_since: Option<Instant>,
    pub(super) hibernated_pos: Option<f64>,
    pub(super) close_to_tray: bool,
    pub(super) minimize_to_tray: bool,
    pub(super) hidden_to_tray: bool,
    pub(super) was_minimized: bool,
    pub(super) video_track_hidden: bool,
    pub(super) quitting_from_tray: bool,
    pub(super) ambient_glow: bool,
    pub(super) audio_spectrum_enabled: bool,
    pub(super) audio_spectrum_theme: SpectrumTheme,
    pub(super) audio_spectrum: AudioSpectrumHandle,
    pub(super) po_token_mode: PoTokenMode,
    pub(super) language: String,
    pub(super) youtube_location: String,
    pub(super) detected_yt_location: String,
    pub(super) location_search_query: String,
    pub(super) theme_mode: ThemeMode,
    pub(super) accent_preset: AccentPreset,
    pub(super) custom_accent_rgb: [u8; 3],
    pub(super) custom_accent_hex: String,
    pub(super) accent_from_thumbnail: bool,
    pub(super) playing_accent: Option<(String, [u8; 3], [u8; 3])>,
    pub(super) app_logo: AppLogo,
    pub(super) logo_icon_synced: bool,
    pub(super) show_topbar_brand_text: bool,
    pub(super) window_material: WindowMaterial,
    pub(super) tab_glow: TabGlow,
    pub(super) tab_effect: crate::mpv::TabEffect,
    pub(super) ambient_mode: AmbientMode,
    pub(super) ambient_opacity: f32,
    pub(super) ambient_requested_key: Option<String>,
    pub(super) ambient_requested_with_tex: bool,
    pub(super) ambient_tex_soft: Option<(String, egui::TextureHandle)>,
    pub(super) ambient_tex_tiled: Option<(String, egui::TextureHandle)>,
    pub(super) ambient_prev_soft: Option<egui::TextureHandle>,
    pub(super) live_amb_tex: Option<egui::TextureHandle>,
    pub(super) live_amb_gen: u64,
    pub(super) ambient_palette: [[u8; 3]; 4],
    pub(super) ambient_prev_palette: [[u8; 3]; 4],
    pub(super) ambient_changed_at: Option<Instant>,
    pub(super) settings_tab: SettingsTab,
    pub(super) settings_query: String,
    pub(super) settings_search_in_group: bool,
    pub(super) diagnostics_snapshot: Option<crate::diag::DiagnosticsSnapshot>,
    pub(super) diagnostics_loading: bool,
    pub(super) diagnostics_clearing_cache: bool,
    pub(super) diagnostics_show_logs: bool,
    pub(super) export_format: crate::backup::ExportFormat,
    pub(super) export_selection: crate::backup::ExportSelection,
    pub(super) export_dialog_rx: Option<crossbeam_channel::Receiver<Option<PathBuf>>>,
    pub(super) import_dialog_rx: Option<crossbeam_channel::Receiver<Option<PathBuf>>>,
    pub(super) import_preview: Option<crate::backup::ImportPreview>,
    pub(super) import_replace_existing: bool,
    pub(super) import_folder_name: String,
    pub(super) batch_subscribe_progress: Option<(usize, usize, usize, usize)>,
    pub(super) update_info: Option<crate::updater::UpdateInfo>,
    pub(super) update_checking: bool,
    pub(super) update_error: Option<String>,
    pub(super) update_downloading: bool,
    pub(super) update_download_progress: Option<(u64, u64)>,
    pub(super) update_downloaded_path: Option<PathBuf>,
    pub(super) update_prompt_open: bool,
    pub(super) update_restart_prompt_open: bool,
    pub(super) install_update_on_exit: bool,
    pub(super) skipped_update_version: String,
    pub(super) check_updates_on_startup: bool,
    pub(super) notif_filter: NotifFilter,
    pub(super) history_filter: HistoryFilter,
    pub(super) sub_font_size: u32,
    pub(super) sub_bg_opacity: f32,
    pub(super) sub_color: SubtitleColorPreset,
    pub(super) sec_sub_font_size: u32,
    pub(super) sec_sub_bg_opacity: f32,
    pub(super) sec_sub_color: SubtitleColorPreset,
    pub(super) audio_device: String,
    pub(super) audio_reload_pending_at: Option<Instant>,
    pub(super) last_ao_recovery_at: Option<Instant>,
    pub(super) loudnorm_enabled: bool,
    pub(super) eq_preset: EqPreset,
    audio_tuning: crate::mpv::AudioTuning,
    bookmarks: std::collections::HashMap<String, std::collections::BTreeMap<u64, String>>,
    pub(super) shortcuts: ShortcutConfig,
    pub(super) rebinding_shortcut: Option<ShortcutSlot>,
    pub(super) watch_scrolled_into_pip: bool,
    pub(super) scroll_watch_to_top: bool,
    pub(super) show_description: bool,

    pub(super) last_watched: Option<LastWatched>,
    pub(super) last_watch_saved_at: Instant,
    pub(super) last_resume_sync_at: Instant,
    pub(super) history_sync_requested: HashMap<String, Instant>,

    pub(super) last_pointer_move: Instant,
    pub(super) last_pointer_pos: Option<egui::Pos2>,
    pub(super) player_menu: PlayerMenu,
    pub(super) show_stats_for_nerds: bool,
    pub(super) hud_feedback: Option<(HudIcon, String, Instant)>,
    pub(super) seekbar_delta_badge: Option<(i32, Instant)>,
    pub(super) pending_key_seek: Option<(String, f64, Instant)>,
    pub(super) last_key_seek: Option<(String, f64, Instant)>,
    pub(super) pip_pos: Option<egui::Pos2>,
    pub(super) pip_snap_target: Option<egui::Pos2>,
    pub(super) pip_pre_queue_pos: Option<egui::Pos2>,
    pub(super) pip_queue_open: bool,

    pub(super) status_toast: Option<(String, Instant)>,
    access_notice: Option<access::Notice>,
    pub(super) last_error: Option<String>,
    pub(super) playlist_modal_video: Option<VideoItem>,
    pub(super) playlist_modal_opened_at: Option<Instant>,
    pub(super) playlist_options: Vec<PlaylistOption>,
    pub(super) playlist_options_loading: bool,
    pub(super) playlist_filter: String,
    pub(super) new_playlist_title: String,
    pub(super) new_playlist_privacy: PlaylistPrivacy,
    pub(super) channel_avatars: HashMap<String, String>,
    pub(super) avatar_requested: HashSet<String>,
}

pub(super) const GUEST_TOPICS: &[(&str, Option<&str>)] = &[
    ("pages.home.topics.all", None),
    ("pages.home.topics.music", Some("official music video 2026")),
    ("pages.home.topics.gaming", Some("gaming gameplay highlights")),
    ("pages.home.topics.tech", Some("technology hardware review")),
    ("pages.home.topics.programming", Some("rust programming software engineering")),
    ("pages.home.topics.podcasts", Some("podcast full episode")),
    ("pages.home.topics.science", Some("science documentary explained")),
];

impl YtApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        backend: Backend,
        #[cfg(windows)] incoming: Option<crate::links::Target>,
    ) -> Self {
        theme::install(&cc.egui_ctx);

        let wake_ctx = cc.egui_ctx.clone();
        let os_media = OsMedia::new(cc, Arc::new(move || wake_ctx.request_repaint()));
        let tray_wake_ctx = cc.egui_ctx.clone();
        let win_shell = WinShell::new(cc, Arc::new(move || tray_wake_ctx.request_repaint()));

        let get_proc_address = cc.get_proc_address.clone();
        // Lazy-initialize libmpv when playback starts so sitting on Home/Search uses 0 MB of libmpv/GL RAM.
        let mpv: Option<MpvPlayer> = None;
        let libmpv_installed = crate::mpv::find_libmpv(&backend.data_dir).is_some();
        let mpv_error = if get_proc_address.is_none() {
            Some("OpenGL get_proc_address unavailable".to_owned())
        } else if !libmpv_installed {
            Some(if crate::mpv::LIBMPV_AUTO_DOWNLOAD {
                "libmpv-2.dll not found".to_owned()
            } else {
                crate::mpv::libmpv_install_hint().to_owned()
            })
        } else {
            None
        };

        let mut volume = 85.0f64;
        let mut sponsorblock_enabled = true;
        let mut sponsorblock_rules = SponsorCategory::default_rules();
        let mut sponsorblock_skip_bg = true;
        let mut sponsorblock_show_undo = true;
        let mut sponsorblock_whitelist: Vec<String> = Vec::new();
        let mut dearrow_enabled = false;
        let mut dearrow_titles = true;
        let mut dearrow_thumbnails = true;
        let mut dearrow_feed_cards = true;
        let mut ryd_enabled = false;
        let mut sync_history = true;
        let mut hide_shorts = false;
        let mut title_filter_keywords: Vec<String> = Vec::new();
        let mut blocked_channels: Vec<BlockedChannel> = Vec::new();
        let mut channel_groups = load_channel_groups_file(backend.data_dir());
        let playlist_history = load_playlist_history_file(backend.data_dir());
        let mut autoplay_next = true;
        let mut default_audio_only = false;
        let mut auto_resume_on_start = false;
        let mut theater_mode = false;
        let mut fullscreen_live_chat_open = false;
        let mut up_next_mode = UpNextFilterMode::All;
        let mut shorts_feed_mode = ShortsFeedMode::Recommended;
        let mut always_on_top = false;
        let mut close_to_tray = false;
        let mut minimize_to_tray = false;
        let mut ambient_glow = true;
        let mut tab_glow = TabGlow::default();
        let mut tab_effect = crate::mpv::TabEffect::default();
        let mut audio_spectrum_enabled = true;
        let mut audio_spectrum_theme = SpectrumTheme::NeonBars;
        let mut po_token_mode = PoTokenMode::Auto;
        let mut language = String::from("auto");
        let mut youtube_location = String::from("auto");
        let mut theme_mode = ThemeMode::System;
        let mut accent_preset = AccentPreset::default();
        let mut custom_accent_rgb = AccentPreset::DEFAULT_CUSTOM_RGB;
        let mut accent_from_thumbnail = false;
        let mut app_logo = AppLogo::default();
        let mut show_topbar_brand_text = true;
        let mut window_material = WindowMaterial::None;
        let mut ambient_mode = AmbientMode::SoftBlur;
        let mut ambient_opacity = 0.28f32;
        let mut sub_font_size = 46u32;
        let mut sub_bg_opacity = 0.70f32;
        let mut sub_color = SubtitleColorPreset::White;
        let mut sec_sub_font_size = 38u32;
        let mut sec_sub_bg_opacity = 0.70f32;
        let mut sec_sub_color = SubtitleColorPreset::Yellow;
        let mut audio_device = String::from("auto");
        let mut loudnorm_enabled = false;
        let mut eq_preset = EqPreset::Flat;
        let mut shortcuts = ShortcutConfig::default();
        let mut preferred_quality = PreferredQuality::P1080;
        let mut quality_mode = crate::model::QualitySelectionMode::RememberLast;
        let mut hover_preview_quality = HoverPreviewQuality::P480;
        let mut hover_preview_muted = true;
        let mut show_topbar_account_name = false;
        let mut sign_out_save_account = true;
        let mut cached_signed_in = false;
        let mut cached_account_name: Option<String> = None;
        let mut cached_account_avatar: Option<String> = None;
        let mut cached_account_channel_id: Option<String> = None;
        let mut sleep_timer = SleepTimer::Off;
        let mut sleep_fade_enabled = true;
        let mut autocut_config = AutoCutConfig::default();
        let mut ai_cut_config = AiCutConfig::default();
        let mut stt_config = SttConfig::default();
        let mut show_ai_seekbar_parts = true;
        let shared_renderer_auto = cc.storage
            .and_then(|s| s.get_string("shared_renderer_auto"))
            .as_deref() != Some("0");
        let renderer = crate::decoder::Renderer::load(
            cc.storage.and_then(|s| s.get_string("video_renderer")).as_deref(),
            shared_renderer_auto,
        );
        let preferred_codec = cc.storage.and_then(|s| s.get_string("preferred_codec"))
            .and_then(|value| yt_core::codec::PreferredCodec::ALL.into_iter().find(|c| c.label() == value))
            .unwrap_or_default();
        let mut hwdec_mode = HwdecMode::AutoCopy;
        let mut download_dir = String::new();
        let mut sidebar_expanded = true;
        let mut sidebar_width = 208.0_f32;
        let mut subs_list_open = true;
        let mut you_section_open = true;
        let mut history = Vec::new();
        let mut saved = Vec::new();
        let mut resume_positions = HashMap::new();
        let mut search_history: Vec<String> = Vec::new();
        let mut win_pip_last_pos: Option<(i32, i32)> = None;
        let mut win_pip_last_size: Option<[f32; 2]> = None;

        let mut check_updates_on_startup = true;
        let mut skipped_update_version = String::new();
        if let Some(storage) = cc.storage {
            if let Some(v) = storage.get_string("volume").and_then(|s| s.parse().ok()) {
                volume = v;
            }
            if let Some(sb) = storage.get_string("sponsorblock") {
                sponsorblock_enabled = sb != "0";
            }
            if let Some(sbr) = storage.get_string("sb_rules") {
                if let Ok(parsed) = serde_json::from_str::<HashMap<SponsorCategory, SponsorAction>>(&sbr) {
                    for (cat, act) in parsed {
                        sponsorblock_rules.insert(
                            cat,
                            if cat.is_poi() && matches!(act, SponsorAction::AutoSkip | SponsorAction::ManualSkip) {
                                SponsorAction::SeekbarOnly
                            } else {
                                act
                            },
                        );
                    }
                }
            } else if let Some(sbc) = storage.get_string("sb_categories") {
                // Seamless migration from legacy checkbox HashSet
                if let Ok(parsed) = serde_json::from_str::<HashSet<SponsorCategory>>(&sbc) {
                    for &cat in SponsorCategory::ALL {
                        let action = if parsed.contains(&cat) {
                            if cat.is_poi() {
                                SponsorAction::SeekbarOnly
                            } else {
                                SponsorAction::AutoSkip
                            }
                        } else if matches!(cat, SponsorCategory::Highlight) {
                            SponsorAction::SeekbarOnly
                        } else {
                            SponsorAction::Off
                        };
                        sponsorblock_rules.insert(cat, action);
                    }
                }
            }
            if let Some(bg) = storage.get_string("sb_skip_bg") {
                sponsorblock_skip_bg = bg != "0";
            }
            if let Some(un) = storage.get_string("sb_show_undo") {
                sponsorblock_show_undo = un != "0";
            }
            if let Some(wl) = storage.get_string("sb_whitelist") {
                if let Ok(parsed) = serde_json::from_str::<Vec<String>>(&wl) {
                    sponsorblock_whitelist = parsed;
                }
            }
            if let Some(da) = storage.get_string("dearrow") {
                dearrow_enabled = da == "1";
            }
            if let Some(v) = storage.get_string("dearrow_titles") {
                dearrow_titles = v != "0";
            }
            if let Some(v) = storage.get_string("dearrow_thumbnails") {
                dearrow_thumbnails = v != "0";
            }
            if let Some(v) = storage.get_string("dearrow_feed_cards") {
                dearrow_feed_cards = v != "0";
            }
            if let Some(ryd) = storage.get_string("ryd") {
                ryd_enabled = ryd == "1";
            }
            if let Some(sh) = storage.get_string("sync_history") {
                sync_history = sh != "0";
            }
            if let Some(ap) = storage.get_string("autoplay") {
                autoplay_next = ap != "0";
            }
            if let Some(dao) = storage.get_string("default_audio_only") {
                default_audio_only = dao == "1";
            }
            if let Some(ar) = storage.get_string("auto_resume_on_start") {
                auto_resume_on_start = ar == "1";
            }
            if let Some(tm) = storage.get_string("theater_mode") {
                theater_mode = tm == "1";
            }
            if let Some(flc) = storage.get_string("fullscreen_live_chat") {
                fullscreen_live_chat_open = flc == "1";
            }
            if let Some(um) = storage.get_string("up_next_mode") {
                up_next_mode = UpNextFilterMode::from_key(&um);
            }
            if let Some(aot) = storage.get_string("always_on_top") {
                always_on_top = aot == "1";
            }
            if let Some(ct) = storage.get_string("close_to_tray") {
                close_to_tray = ct == "1";
            }
            if let Some(mt) = storage.get_string("minimize_to_tray") {
                minimize_to_tray = mt == "1";
            }
            if let Some(ag) = storage.get_string("ambient_glow") {
                ambient_glow = ag != "0";
            }
            let legacy_mode = storage.get_string("tab_glow_mode")
                .and_then(|s| serde_json::from_str::<String>(&s).ok());
            tab_glow = TabGlow::restore(
                storage.get_string("tab_lighting").and_then(|s| serde_json::from_str(&s).ok()),
                legacy_mode.as_deref(),
                storage.get_string("playing_tab_glow").as_deref() != Some("0"),
            );
            tab_effect = storage.get_string("tab_effect")
                .and_then(|json| serde_json::from_str(&json).ok())
                .unwrap_or_else(|| crate::mpv::TabEffect::from_legacy_glow(ambient_glow));
            if let Some(sn) = storage.get_string("show_topbar_account_name") {
                show_topbar_account_name = sn == "1";
            }
            if let Some(si) = storage.get_string("account_signed_in") {
                cached_signed_in = si == "1";
            }
            if cached_signed_in {
                cached_account_name = storage
                    .get_string("account_name")
                    .filter(|s| !s.trim().is_empty());
                cached_account_avatar = storage
                    .get_string("account_avatar")
                    .filter(|s| !s.trim().is_empty());
                cached_account_channel_id = storage
                    .get_string("account_channel_id")
                    .filter(|s| !s.trim().is_empty());
            }
            let sleep_mode = storage.get_string("sleep_timer_mode");
            let sleep_until = storage
                .get_string("sleep_timer_until_unix")
                .and_then(|s| s.parse::<f64>().ok());
            if sleep_mode.is_some() || sleep_until.is_some() {
                sleep_timer = restore_sleep_timer(
                    sleep_mode.as_deref(),
                    sleep_until,
                    unix_now_secs(),
                    Instant::now(),
                );
            }
            if let Some(sf) = storage.get_string("sleep_fade_enabled") {
                sleep_fade_enabled = sf != "0";
            }
            if let Some(ac) = storage.get_string("autocut_config") {
                if let Ok(parsed) = serde_json::from_str::<AutoCutConfig>(&ac) {
                    autocut_config = parsed;
                }
            }
            if let Some(aic) = storage.get_string("ai_cut_config") {
                if let Ok(parsed) = serde_json::from_str::<AiCutConfig>(&aic) {
                    ai_cut_config = parsed;
                }
            }
            if let Some(stc) = storage.get_string("stt_config") {
                if let Ok(parsed) = serde_json::from_str::<SttConfig>(&stc) {
                    stt_config = parsed;
                }
            }
            if let Some(sp) = storage.get_string("show_ai_seekbar_parts") {
                show_ai_seekbar_parts = sp != "0";
            }
            if let Some(pt) = storage.get_string("po_token_mode") {
                po_token_mode = match pt.as_str() {
                    "on" => PoTokenMode::On,
                    "off" => PoTokenMode::Off,
                    _ => PoTokenMode::Auto,
                };
            }
            if let Some(lang) = storage.get_string("language") {
                if !lang.trim().is_empty() {
                    language = lang;
                }
            }
            if let Some(loc) = storage.get_string("youtube_location") {
                youtube_location = crate::region::normalize_location_code(&loc);
            }
            if let Some(tm) = storage.get_string("theme_mode") {
                theme_mode = ThemeMode::from_key(&tm);
            }
            if let Some(ap) = storage.get_string("accent_preset") {
                accent_preset = AccentPreset::from_key(&ap);
            }
            if let Some(ca) = storage.get_string("custom_accent").and_then(|s| parse_hex_rgb(&s)) {
                custom_accent_rgb = ca;
            }
            if let Some(at) = storage.get_string("accent_from_thumbnail") {
                accent_from_thumbnail = at == "1";
            }
            if let Some(al) = storage.get_string("app_logo") {
                app_logo = AppLogo::from_key(&al);
            }
            if let Some(bt) = storage.get_string("show_topbar_brand_text") {
                show_topbar_brand_text = bt != "0";
            }
            if let Some(wm) = storage.get_string("window_material") {
                window_material = WindowMaterial::from_key(&wm);
            }
            if let Some(am) = storage.get_string("ambient_mode") {
                ambient_mode = AmbientMode::from_key(&am);
            }
            if let Some(ao) = storage.get_string("ambient_opacity").and_then(|s| s.parse().ok()) {
                ambient_opacity = ao;
            }
            if let Some(sf) = storage.get_string("sub_font_size").and_then(|s| s.parse().ok()) {
                sub_font_size = sf;
            }
            if let Some(sb) = storage.get_string("sub_bg_opacity").and_then(|s| s.parse().ok()) {
                sub_bg_opacity = sb;
            }
            if let Some(sc) = storage.get_string("sub_color") {
                sub_color = SubtitleColorPreset::from_key(&sc);
            }
            if let Some(sf) = storage
                .get_string("sec_sub_font_size")
                .and_then(|s| s.parse().ok())
            {
                sec_sub_font_size = sf;
            }
            if let Some(sb) = storage
                .get_string("sec_sub_bg_opacity")
                .and_then(|s| s.parse().ok())
            {
                sec_sub_bg_opacity = sb;
            }
            if let Some(sc) = storage.get_string("sec_sub_color") {
                sec_sub_color = SubtitleColorPreset::from_key(&sc);
            }
            if let Some(ad) = storage.get_string("audio_device") {
                if !ad.trim().is_empty() {
                    audio_device = ad;
                }
            }
            if let Some(ln) = storage.get_string("loudnorm_enabled") {
                loudnorm_enabled = ln == "1";
            }
            if let Some(eq) = storage.get_string("eq_preset") {
                eq_preset = EqPreset::from_key(&eq);
            }
            if let Some(se) = storage.get_string("audio_spectrum_enabled") {
                audio_spectrum_enabled = se != "0";
            }
            if let Some(st) = storage.get_string("audio_spectrum_theme") {
                audio_spectrum_theme = SpectrumTheme::from_key(&st);
            }
            if let Some(sfm) = storage.get_string("shorts_feed_mode") {
                shorts_feed_mode = ShortsFeedMode::from_key(&sfm);
            }
            if let Some(sc) = storage.get_string("shortcuts") {
                if let Ok(parsed) = serde_json::from_str::<ShortcutConfig>(&sc) {
                    shortcuts = parsed;
                }
            }
            if let Some(hs) = storage.get_string("hide_shorts") {
                hide_shorts = hs == "1";
            }
            if let Some(tf) = storage.get_string("title_filter_keywords") {
                if let Ok(parsed) = serde_json::from_str::<Vec<String>>(&tf) {
                    title_filter_keywords = parsed;
                }
            }
            if let Some(bc) = storage.get_string("blocked_channels") {
                if let Ok(parsed) = serde_json::from_str::<Vec<BlockedChannel>>(&bc) {
                    blocked_channels = parsed;
                }
            }
            if channel_groups.is_empty() {
                if let Some(cg) = storage.get_string("channel_groups") {
                    if let Ok(parsed) = serde_json::from_str::<Vec<ChannelGroup>>(&cg) {
                        channel_groups = crate::model::normalize_channel_groups(parsed);
                    }
                }
            }
            if let Some(so) = storage.get_string("sign_out_save_account") {
                sign_out_save_account = so != "0";
            }
            if let Some(se) = storage.get_string("sidebar") {
                sidebar_expanded = se != "0";
            }
            if let Some(sw) = storage
                .get_string("sidebar_width")
                .and_then(|s| s.parse::<f32>().ok())
            {
                sidebar_width = sw.clamp(180.0, 360.0);
            }
            if let Some(so) = storage.get_string("subs_list_open") {
                subs_list_open = so != "0";
            }
            if let Some(yo) = storage.get_string("you_section_open") {
                you_section_open = yo != "0";
            }
            if let Some(hw) = storage.get_string("hwdec") {
                hwdec_mode = crate::decoder::load_mode(&hw);
            }
            if let Some(dd) = storage.get_string("download_dir") {
                download_dir = dd;
            }
            if let Some(q) = storage.get_string("quality") {
                preferred_quality = match q.as_str() {
                    "4k" => PreferredQuality::Best4K,
                    "1440" => PreferredQuality::P1440,
                    "720" => PreferredQuality::P720,
                    "480" => PreferredQuality::P480,
                    "360" => PreferredQuality::P360,
                    _ => PreferredQuality::P1080,
                };
            }
            if let Some(qm) = storage.get_string("quality_mode") {
                quality_mode = crate::model::QualitySelectionMode::from_key(&qm);
            }
            if let Some(hq) = storage.get_string("hover_preview_quality") {
                hover_preview_quality = HoverPreviewQuality::from_key(&hq);
            }
            if let Some(hm) = storage.get_string("hover_preview_muted") {
                hover_preview_muted = hm != "0";
            }
            if let Some(h) = storage.get_string("history") {
                if let Ok(parsed) = serde_json::from_str::<Vec<VideoItem>>(&h) {
                    history = parsed;
                }
            }
            if let Some(s) = storage.get_string("saved") {
                if let Ok(parsed) = serde_json::from_str::<Vec<VideoItem>>(&s) {
                    saved = parsed;
                }
            }
            if let Some(r) = storage.get_string("resume_positions") {
                if let Ok(parsed) = serde_json::from_str::<HashMap<String, f64>>(&r) {
                    resume_positions = parsed;
                }
            }
            if let Some(sh) = storage.get_string("search_history") {
                if let Ok(parsed) = serde_json::from_str::<Vec<String>>(&sh) {
                    search_history = parsed;
                }
            }
            if let Some(pos_s) = storage.get_string("win_pip_pos") {
                if let Some((xs, ys)) = pos_s.split_once(',') {
                    if let (Ok(x), Ok(y)) = (xs.trim().parse::<i32>(), ys.trim().parse::<i32>()) {
                        win_pip_last_pos = Some((x, y));
                    }
                }
            }
            if let Some(sz_s) = storage.get_string("win_pip_size") {
                if let Some((ws, hs)) = sz_s.split_once(',') {
                    if let (Ok(w), Ok(h)) = (ws.trim().parse::<f32>(), hs.trim().parse::<f32>()) {
                        if w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0 {
                            win_pip_last_size = Some([
                                w.clamp(WIN_PIP_MIN_SIZE.x, WIN_PIP_MAX_SIZE.x),
                                h.clamp(WIN_PIP_MIN_SIZE.y, WIN_PIP_MAX_SIZE.y),
                            ]);
                        }
                    }
                }
            }
            if let Some(cu) = storage.get_string("check_updates_on_startup") {
                check_updates_on_startup = cu != "0";
            }
            if let Some(sk) = storage.get_string("skipped_update_version") {
                skipped_update_version = sk;
            }
        }

        hwdec_mode = crate::decoder::validated(renderer, hwdec_mode);
        #[cfg(windows)]
        {
            preferred_codec.apply();
            crate::mpv::init_shared_renderer(renderer.shared(hwdec_mode));
            log::info!("Playback preferences: renderer={renderer:?} hwdec={hwdec_mode:?} codec={preferred_codec:?}");
        }
        if let Some(p) = &mpv {
            p.set_volume(volume);
            p.set_hwdec(hwdec_mode);
        }

        let has_saved_browser_login = backend.data_dir.join("login-webview").exists();
        let mut queue = load_queue_file(&backend.data_dir);
        let live_poll_votes = load_live_poll_votes_file(&backend.data_dir);
        let last_watched = load_last_watched_file(&backend.data_dir);
        if let Some(ref lw) = last_watched {
            if lw.position_secs > 2.0 {
                resume_positions.insert(lw.id.clone(), lw.position_secs);
            }
            if let Some(ref bg) = lw.second_tab {
                if bg.position_secs > 2.0 {
                    resume_positions.insert(bg.id.clone(), bg.position_secs);
                }
            }
        }

        let _ = backend.tx.send(Request::SetPoTokenMode(po_token_mode));
        let _ = backend.tx.send(Request::SetLocation(youtube_location.clone()));
        let _ = backend.tx.send(Request::LoadHome {
            requested_chip: None,
            params: None,
            continuation: None,
            append: false,
            auth_epoch: backend.auth_epoch(),
        });

        crate::i18n::init(&language, backend.data_dir());
        crate::ai_cut::load_or_migrate_private_keys(&backend.data_dir, &mut ai_cut_config);

        let (acc_d, acc_l) = accent_preset.rgb_pair(custom_accent_rgb);
        theme::set_accent_pair(acc_d, acc_l);
        theme::sync_active_theme(&cc.egui_ctx, theme_mode);

        let mut app = Self {
            backend,
            egui_ctx: cc.egui_ctx.clone(),
            mpv,
            os_media,
            win_shell,
            #[cfg(windows)]
            link_integration: None,
            mpv_error,
            libmpv_installed,
            get_proc_address,
            downloading_mpv: false,
            mpv_download_progress: None,
            net_online: None,
            net_probe_inflight: false,
            net_last_probe_at: None,
            net_auto_reloaded: false,
            updating_stream_tools: false,
            stream_tools_status: None,
            page: Page::Home,
            prev_page: Page::Home,
            active_watch_id: None,
            nav_back: Vec::new(),
            nav_forward: Vec::new(),
            last_nav: NavEntry::Home,
            nav_applying: false,
            sidebar_expanded,
            sidebar_width,
            signed_in: cached_signed_in,
            signing_in: false,
            has_saved_browser_login,
            clearing_browser_login: false,
            sign_out_modal_open: false,
            sign_out_save_account,
            saved_accounts: Vec::new(),
            account_name: cached_account_name,
            account_avatar: cached_account_avatar,
            account_channel_id: cached_account_channel_id,
            show_topbar_account_name,
            tv_auth_linked: false,
            tv_link_pending: false,
            tv_link_code: None,
            tv_link_url: None,
            tv_link_error: None,
            tv_hint_dismissed: false,
            notifications: Vec::new(),
            notifications_loading: false,
            notifications_open: false,
            unread_notifications: 0,
            notifications_seen_params: None,
            notifications_loaded_at: None,
            seen_fallback_notif_ids: std::collections::HashSet::new(),
            search_input: String::new(),
            active_query: String::new(),
            search_suggestions: Vec::new(),
            search_history,
            remote_search_history: Vec::new(),
            search_history_delete_urls: HashMap::new(),
            removed_search_history: HashSet::new(),
            last_suggest_query: String::new(),
            last_suggest_edit: None,
            search_popup_open: false,
            search_suggest_idx: None,
            search_typed_draft: String::new(),
            search_history_synced_at: None,
            guide_channels: Vec::new(),
            guide_playlists: Vec::new(),
            playlists_filter: PlaylistsLibraryFilter::RecentlyAdded,
            playlists_search: String::new(),
            playlist_create_modal_open: false,
            playlist_create_title: String::new(),
            playlist_create_desc: String::new(),
            playlist_create_privacy: PlaylistPrivacy::Private,
            playlist_edit_modal: None,
            playlist_delete_confirm: None,
            subs_list_open,
            you_section_open,
            playlists_section_open: false,
            subs_sidebar_expanded: false,
            playlists_sidebar_expanded: false,
            active_playlist_id: None,
            active_playlist_title: String::new(),
            active_playlist_description: String::new(),
            active_playlist_privacy: None,
            active_playlist_owner: String::new(),
            active_playlist_owner_id: None,
            active_playlist_updated: String::new(),
            active_playlist_views: String::new(),
            active_playlist_cover_url: None,
            playlist_items: Vec::new(),
            playlist_continuation: None,
            playlist_loading: false,
            playlist_is_editable: false,
            playlist_sort: PlaylistSortMode::Manual,
            playlist_sort_desc: false,
            playlist_sort_prefs: HashMap::new(),
            playlist_search_query: String::new(),
            playlist_meta_edit_open: false,
            playlist_edit_title: String::new(),
            playlist_edit_desc: String::new(),
            playlist_edit_privacy: PlaylistPrivacy::Private,
            playlist_drag_idx: None,
            playlist_drag_hover_idx: None,
            playlist_drag_origin: None,
            playlist_drag_active: false,
            home_items: Vec::new(),
            home_chips: Vec::new(),
            home_is_fallback: false,
            home_continuation: None,
            home_loading: true,
            scroll_home_to_top: false,
            selected_topic_chip: 0,
            chips_scroll_x: 0.0,
            chips_scroll_target: 0.0,
            chips_dragging: false,
            chips_drag_dist: 0.0,
            subs_items: Vec::new(),
            subs_continuation: None,
            subs_loading: false,
            subs_filter: SubsFilter::All,
            channel_groups,
            subs_group: None,
            subs_group_autoload: 0,
            subs_group_members_open: false,
            channel_group_modal: None,
            all_subs_channels: Vec::new(),
            all_subs_sort_options: Vec::new(),
            all_subs_sort: SubscriptionsSort::MostRelevant,
            all_subs_search: String::new(),
            all_subs_continuation: None,
            all_subs_loading: false,
            trending_items: Vec::new(),
            trending_loading: false,
            explore_category: crate::model::ExploreCategory::All,
            shorts_items: Vec::new(),
            shorts_loading: false,
            channel_id: None,
            channel_name: String::new(),
            channel_info: None,
            channel_tab_params: None,
            channel_sort: Default::default(),
            channel_chips: Vec::new(),
            channel_items: Vec::new(),
            channel_posts: Vec::new(),
            channel_home_sections: Vec::new(),
            expanded_post_id: None,
            post_comments: Vec::new(),
            post_comments_next_token: None,
            post_comments_loading: false,
            post_comment_create_params: None,
            post_comment_draft: String::new(),
            post_reply_target_id: None,
            post_reply_target_author: String::new(),
            post_reply_draft: String::new(),
            channel_continuation: None,
            channel_requests: Default::default(),
            channel_search_input: String::new(),
            channel_search_active: String::new(),
            search_channels: Vec::new(),
            search_items: Vec::new(),
            search_filter: SearchFilter::default(),
            search_filters_open: false,
            search_continuation: None,
            search_loading: false,
            history,
            playlist_history,
            playlist_history_clear_confirm: false,
            active_playing_playlist_id: None,
            opening_from_playlist: false,
            remote_history: Vec::new(),
            remote_history_continuation: None,
            remote_history_loading: false,
            history_search_input: String::new(),
            history_search_active: String::new(),
            history_clear_confirm: false,
            history_paused: false,
            history_clear_token: None,
            history_pause_token: None,
            saved,
            queue: Vec::new(),
            queue_history: Vec::new(),
            queue_repeat_overflow: Vec::new(),
            active_mix_id: None,
            active_mix_title: String::new(),
            active_mix_continuation: None,
            active_mix_loading: false,
            queue_drag_idx: None,
            queue_drag_origin: None,
            queue_drag_active: false,
            save_queue_open: false,
            save_queue_title: String::new(),
            save_queue_privacy: PlaylistPrivacy::Private,
            resume_positions,
            link_start: None,
            pending_resume: None,
            force_start_from_zero: false,
            autoplay_played_ids: HashSet::new(),
            watch_loading: false,
            watch: None,
            selected_format_idx: None,
            selected_audio_idx: 0,
            selected_caption_idx: None,
            selected_caption_tlang: None,
            secondary_caption_idx: None,
            secondary_caption_tlang: None,
            audio_only_mode: default_audio_only,
            ab_loop_a: None,
            ab_loop_b: None,
            repeat_mode: RepeatMode::Off,
            queue_shuffle: false,
            transcript: Vec::new(),
            transcript_loading: false,
            transcript_error: None,
            transcript_query: String::new(),
            transcript_auto_scroll: true,
            transcript_last_active_idx: None,
            transcript_caption_idx: 0,
            autocut: AutoCutRuntime::default(),
            video_ai: VideoAiRuntime::default(),
            autocut_config,
            ai_cut_config,
            stt: SttRuntime::default(),
            stt_config,
            next_stt_job_id: 0,
            next_video_ai_req_id: 0,
            stt_tools_downloading: false,
            stt_tools_status: None,
            stt_tools_error: None,
            show_ai_seekbar_parts,
            ai_api_key_revealed: false,
            ai_models_loading: false,
            ai_fetched_models: Vec::new(),
            ai_models_error: None,
            used_ytdlp: false,
            stream_source: String::new(),
            sponsor_segments: Vec::new(),
            last_skipped_end: -1.0,
            sponsor_unskipped: Vec::new(),
            last_sponsor_skip: None,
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
            yt_global_emotes: Vec::new(),
            show_chapters: false,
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
            live_poll_votes,
            watch_right_panel_w: None,
            shorts_queue: Vec::new(),
            shorts_idx: 0,
            shorts_slide_anim: None,
            shorts_outgoing: None,
            shorts_opened_at: None,
            shorts_last_wheel_at: None,
            shorts_comments_open: false,
            shorts_grid_view: false,
            shorts_paused_video: false,
            active_player_tab: 0,
            bg_player_tabs: Vec::new(),
            mini_player_dismissed: false,
            mini_pip_tab: None,
            shorts_slot: {
                let mut s = Box::new(PlayerSlot::new(1.0));
                s.volume = volume;
                s
            },
            shorts_feed_mode,
            shorts_sequence_continuation: None,
            shorts_sequence_loading: false,
            shorts_left_at: None,
            history_feedback_tokens: HashMap::new(),
            active_downloads: Vec::new(),
            next_download_id: 1,
            download_concurrency: 2,
            download_embed_subs: false,
            download_embed_thumbnail: false,
            download_modal: None,
            channel_avatars: HashMap::new(),
            avatar_requested: HashSet::new(),
            right_tab: RightTab::UpNext,
            related_base: Vec::new(),
            related_base_continuation: None,
            up_next_mode,
            up_next_active_chip: 0,
            up_next_loading: false,
            dropboard_online: false,
            dropboard_last_check: None,
            playback: PlaybackState::default(),
            watch_loading_since: None,
            watch_started_at: None,
            active_stream_urls: (String::new(), None),
            active_live_dvr: None,
            playing_hls_master: false,
            pending_hls_target_height: None,
            stream_recovery_attempts: 0,
            stream_recovering: None,
            stream_recovering_since: None,
            buffering_since: None,
            stall_since: None,
            stall_last_pos: 0.0,
            network_switched_at: None,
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
            volume,
            muted: false,
            speed: 1.0,
            aspect_mode: AspectMode::Original,
            hold_boost_restore_speed: None,
            hold_boost_space_since: None,
            hold_boost_mouse_since: None,
            hold_boost_suppress_click: false,
            live_rejoin_attempts: 0,
            last_bg_poll_at: None,
            hover_prefetch_candidate: None,
            hover_prefetched_ids: HashSet::new(),
            preferred_quality,
            quality_mode,
            resolving_ytdlp: false,
            hover_preview_quality,
            hover_preview_muted,
            hover_preview_mpv: None,
            hover_preview_playback: PlaybackState::default(),
            hover_preview_candidate: None,
            hover_preview_loading_id: None,
            hover_preview_active_id: None,
            hover_preview_urls: (String::new(), None),
            hover_preview_duration: 0.0,
            hover_preview_last_hover_at: None,
            hover_preview_stopped_at: None,
            retired_mpv: Arc::new(Mutex::new(Vec::new())),
            #[cfg(windows)]
            shared_renderer_at_start: renderer.shared(hwdec_mode),
            renderer,
            preferred_codec,
            hwdec_mode,
            download_dir,
            sponsorblock_enabled,
            sponsorblock_rules,
            sponsorblock_skip_bg,
            sponsorblock_show_undo,
            sponsorblock_whitelist,
            sponsorblock_cache: HashMap::new(),
            sponsorblock_last_ok: None,
            dearrow_enabled,
            dearrow_titles,
            dearrow_thumbnails,
            dearrow_feed_cards,
            dearrow_cache: Arc::new(HashMap::new()),
            dearrow_inflight: HashSet::new(),
            dearrow_failed_at: HashMap::new(),
            dearrow_show_original: HashSet::new(),
            ryd_enabled,
            ryd_cache: HashMap::new(),
            ryd_inflight: HashSet::new(),
            sync_history,
            incognito_mode: false,
            hide_shorts,
            title_filter_keywords,
            title_filter_input: String::new(),
            blocked_channels,
            block_channel_input: String::new(),
            autoplay_next,
            default_audio_only,
            auto_resume_on_start,
            theater_mode,
            fullscreen: false,
            fullscreen_live_chat_open,
            win_pip_mode: false,
            win_pip_saved_rect: None,
            win_pip_saved_phys_pos: None,
            win_pip_saved_maximized: false,
            win_pip_saved_aot: always_on_top,
            win_pip_saved_page: Page::Home,
            win_pip_last_pos,
            win_pip_last_size,
            win_pip_pending_pos: None,
            win_pip_pending_frames: 0,
            win_pip_entered_at: None,
            win_pip_last_ppp: cc.egui_ctx.pixels_per_point(),
            win_pip_last_aspect: 0.0,
            win_pip_monitor_check_at: None,
            win_pip_vol_dragging: false,
            always_on_top,
            sleep_timer,
            sleep_fade_enabled,
            sleep_fade_active: false,
            sleep_pick_h: 0,
            sleep_pick_m: 30,
            sleep_pick_s: 0,
            sleep_editing_seg: None,
            sleep_seg_buf: String::new(),
            start_paused: false,
            live_needs_resync: false,
            live_seek_edge_pending: false,
            paused_since: None,
            hibernated_pos: None,
            close_to_tray,
            minimize_to_tray,
            hidden_to_tray: false,
            was_minimized: false,
            video_track_hidden: false,
            quitting_from_tray: false,
            ambient_glow,
            audio_spectrum_enabled,
            audio_spectrum_theme,
            audio_spectrum: AudioSpectrumHandle::start(),
            po_token_mode,
            language,
            youtube_location,
            detected_yt_location: String::from("US"),
            location_search_query: String::new(),
            theme_mode,
            accent_preset,
            custom_accent_rgb,
            custom_accent_hex: format_hex_rgb(custom_accent_rgb),
            accent_from_thumbnail,
            playing_accent: None,
            app_logo,
            logo_icon_synced: false,
            show_topbar_brand_text,
            window_material,
            tab_glow,
            tab_effect,
            ambient_mode,
            ambient_opacity,
            ambient_requested_key: None,
            ambient_requested_with_tex: false,
            ambient_tex_soft: None,
            ambient_tex_tiled: None,
            ambient_prev_soft: None,
            live_amb_tex: None,
            live_amb_gen: 0,
            ambient_palette: [[96, 128, 210], [180, 92, 130], [72, 118, 178], [148, 86, 148]],
            ambient_prev_palette: [[96, 128, 210], [180, 92, 130], [72, 118, 178], [148, 86, 148]],
            ambient_changed_at: None,
            settings_tab: SettingsTab::Account,
            settings_query: String::new(),
            settings_search_in_group: false,
            diagnostics_snapshot: None,
            diagnostics_loading: false,
            diagnostics_clearing_cache: false,
            diagnostics_show_logs: false,
            export_format: crate::backup::ExportFormat::YtRustJson,
            export_selection: crate::backup::ExportSelection::default(),
            export_dialog_rx: None,
            import_dialog_rx: None,
            import_preview: None,
            import_replace_existing: false,
            import_folder_name: "Imported".to_owned(),
            batch_subscribe_progress: None,
            update_info: None,
            update_checking: false,
            update_error: None,
            update_downloading: false,
            update_download_progress: None,
            update_downloaded_path: None,
            update_prompt_open: false,
            update_restart_prompt_open: false,
            install_update_on_exit: false,
            skipped_update_version,
            check_updates_on_startup,
            notif_filter: NotifFilter::All,
            history_filter: HistoryFilter::All,
            sub_font_size,
            sub_bg_opacity,
            sub_color,
            sec_sub_font_size,
            sec_sub_bg_opacity,
            sec_sub_color,
            audio_device,
            audio_reload_pending_at: None,
            last_ao_recovery_at: None,
            loudnorm_enabled,
            eq_preset,
            audio_tuning: cc.storage.and_then(|s| s.get_string("audio_tuning"))
                .and_then(|s| serde_json::from_str::<crate::mpv::AudioTuning>(&s).ok())
                .unwrap_or_default().bounded(),
            bookmarks: cc.storage.and_then(|s| s.get_string("video_bookmarks"))
                .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(),
            shortcuts,
            rebinding_shortcut: None,
            watch_scrolled_into_pip: false,
            scroll_watch_to_top: false,
            show_description: false,
            last_watched,
            last_watch_saved_at: Instant::now(),
            last_resume_sync_at: Instant::now() - Duration::from_secs(5),
            history_sync_requested: HashMap::new(),
            last_pointer_move: Instant::now(),
            last_pointer_pos: None,
            player_menu: PlayerMenu::None,
            show_stats_for_nerds: false,
            hud_feedback: None,
            seekbar_delta_badge: None,
            pending_key_seek: None,
            last_key_seek: None,
            pip_pos: None,
            pip_snap_target: None,
            pip_pre_queue_pos: None,
            pip_queue_open: false,
            status_toast: None,
            access_notice: None,
            last_error: None,
            playlist_modal_video: None,
            playlist_modal_opened_at: None,
            playlist_options: Vec::new(),
            playlist_options_loading: false,
            playlist_filter: String::new(),
            new_playlist_title: String::new(),
            new_playlist_privacy: PlaylistPrivacy::Private,
        };
        if !queue.is_empty() {
            app.ingest_and_request_avatars(&mut queue);
            app.queue = queue;
        }
        #[cfg(windows)]
        let has_link = incoming.is_some();
        #[cfg(not(windows))]
        let has_link = false;
        #[cfg(windows)]
        if let Some(target) = incoming {
            app.open_external_link(&cc.egui_ctx, target);
        }
        if !has_link && app.auto_resume_on_start && app.last_watched.is_some() {
            let ctx = cc.egui_ctx.clone();
            app.resume_last_watched(&ctx);
        }
        if app.always_on_top {
            cc.egui_ctx
                .send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
        }
        if app.check_updates_on_startup {
            app.update_checking = true;
            let _ = app.backend.tx.send(Request::CheckForUpdates);
        }
        if let Some(mpv) = &app.mpv {
            app.configure_mpv_player(mpv);
        }
        app.last_nav = app.current_nav_entry();
        app
    }

    pub(super) fn toast(&mut self, msg: impl Into<String>) {
        self.status_toast = Some((msg.into(), Instant::now()));
    }

    pub(super) fn sponsor_action(&self, cat: SponsorCategory) -> SponsorAction {
        let act = self
            .sponsorblock_rules
            .get(&cat)
            .copied()
            .unwrap_or_else(|| cat.default_action());
        if cat.is_poi() && matches!(act, SponsorAction::AutoSkip | SponsorAction::ManualSkip) {
            SponsorAction::SeekbarOnly
        } else {
            act
        }
    }

    pub(super) fn is_channel_whitelisted_for_sb(
        &self,
        channel_id: Option<&str>,
        channel_name: &str,
    ) -> bool {
        if self.sponsorblock_whitelist.is_empty() {
            return false;
        }
        let cid = channel_id.unwrap_or("").trim();
        let cname = channel_name.trim();
        self.sponsorblock_whitelist.iter().any(|entry| {
            let e = entry.trim();
            !e.is_empty()
                && ((!cid.is_empty() && e.eq_ignore_ascii_case(cid))
                    || (!cname.is_empty() && e.eq_ignore_ascii_case(cname)))
        })
    }

    pub(super) fn dearrow_any_active(&self) -> bool {
        self.dearrow_enabled && (self.dearrow_titles || self.dearrow_thumbnails)
    }

    pub(super) fn dearrow_has_title(&self, video_id: &str, original: &str) -> bool {
        if !self.dearrow_enabled || !self.dearrow_titles {
            return false;
        }
        self.dearrow_cache
            .get(video_id)
            .and_then(|(t, _)| t.as_deref())
            .is_some_and(|t| !t.is_empty() && t != original)
    }

    pub(super) fn dearrow_effective_title<'a>(
        &'a self,
        video_id: &str,
        original: &'a str,
    ) -> (&'a str, bool) {
        if self.dearrow_enabled
            && self.dearrow_titles
            && !self.dearrow_show_original.contains(video_id)
        {
            if let Some((Some(t), _)) = self.dearrow_cache.get(video_id) {
                if !t.is_empty() && t != original {
                    return (t.as_str(), true);
                }
            }
        }
        (original, false)
    }

    pub(super) fn dearrow_effective_thumbnail<'a>(
        &'a self,
        video_id: &str,
        original: &'a str,
        is_feed_card: bool,
    ) -> &'a str {
        if self.dearrow_enabled
            && self.dearrow_thumbnails
            && (!is_feed_card || self.dearrow_feed_cards)
        {
            if let Some((_, Some(thumb))) = self.dearrow_cache.get(video_id) {
                if !thumb.is_empty() {
                    return thumb.as_str();
                }
            }
        }
        original
    }

    pub(super) fn request_community_meta(&mut self, video_id: &str, force_sb: bool, force_ryd: bool) {
        self.request_community_meta_ex(video_id, force_sb, false, force_ryd);
    }

    pub(super) fn request_community_meta_ex(
        &mut self,
        video_id: &str,
        force_sb: bool,
        force_da: bool,
        force_ryd: bool,
    ) {
        if video_id.is_empty() || video_id.starts_with("local:") {
            return;
        }
        let want_sb = self.sponsorblock_enabled
            && (force_sb || !self.sponsorblock_cache.contains_key(video_id));
        let da_recently_failed = !force_da
            && self
                .dearrow_failed_at
                .get(video_id)
                .is_some_and(|t| t.elapsed() < Duration::from_secs(60));
        let want_da = self.dearrow_any_active()
            && (force_da
                || (!self.dearrow_cache.contains_key(video_id)
                    && !self.dearrow_inflight.contains(video_id)
                    && !da_recently_failed));
        let want_ryd = self.ryd_enabled
            && (force_ryd
                || (!self.ryd_cache.contains_key(video_id)
                    && !self.ryd_inflight.contains(video_id)));
        if want_da {
            if force_da {
                self.dearrow_failed_at.remove(video_id);
                Arc::make_mut(&mut self.dearrow_cache).remove(video_id);
            }
            self.dearrow_inflight.insert(video_id.to_owned());
        }
        if want_ryd {
            self.ryd_inflight.insert(video_id.to_owned());
        }
        if want_sb || want_da || want_ryd {
            let _ = self.backend.tx.send(Request::LoadCommunityMeta {
                video_id: video_id.to_owned(),
                sponsorblock: want_sb,
                dearrow: want_da,
                ryd: want_ryd,
            });
        }
    }

    pub(super) fn is_feed_only_error(msg: &str) -> bool {
        msg.starts_with("Home feed failed:")
            || msg.starts_with("Subscriptions failed:")
            || msg.starts_with("Subscribed channels failed:")
            || msg.starts_with("Watch history failed:")
            || msg.starts_with("Trending feed failed:")
            || msg.starts_with("Shorts load failed:")
            || msg.starts_with("Channel load failed:")
            || msg.starts_with("Search failed:")
            || msg.starts_with("Playlist load failed:")
            || msg.starts_with("Comments load failed:")
            || msg.starts_with("Notification update failed:")
            || msg.starts_with("Post comments failed:")
            || msg.starts_with("Mix queue load failed:")
            || msg.starts_with("Sign in to ")
    }

    fn draw_access_toast(&mut self, ctx: &egui::Context, has_player: bool) {
        let watch_visible = self.page == Page::Watch && !self.watch_scrolled_into_pip;
        let mini_visible = has_player && !watch_visible && self.page != Page::Shorts;
        let now = Instant::now();
        let active = self.access_notice.as_mut().and_then(|notice| {
            notice.show_if_needed(
                self.active_watch_id.as_deref(), self.last_error.as_deref(),
                watch_visible || self.page == Page::Shorts, now,
            )
        });
        if self.fullscreen || self.page == Page::Shorts {
            return;
        }
        let target = if let Some(notice) = active {
            Some((self.active_player_tab, notice))
        } else {
            let active_tab = self.active_player_tab;
            self.bg_player_tabs.iter_mut().enumerate().find_map(|(idx, slot)| {
                let notice = slot.access_notice.as_mut()?.show_if_needed(
                    slot.active_watch_id.as_deref(), slot.last_error.as_deref(), false, now,
                )?;
                Some((tabs::visual_tab_for_bg_index(active_tab, idx), notice))
            })
        };
        if let Some((tab, notice)) = target {
            if notice.draw(ctx, mini_visible, now) {
                if self.page != Page::Watch {
                    self.prev_page = self.page;
                }
                self.switch_player_tab_to(tab);
                self.page = Page::Watch;
                self.watch_scrolled_into_pip = false;
                self.scroll_watch_to_top = true;
            }
        }
    }

    fn set_playback_error(&mut self, video_id: &str, message: String) {
        self.access_notice = access::Notice::new(video_id, &message);
        self.last_error = Some(message);
    }

    fn video_access_notice(&self) -> Option<access::Access<'_>> {
        self.video_access_overlay()
            .filter(|(_, checking)| !*checking)
            .map(|(a, _)| a)
    }

    fn video_access_overlay(&self) -> Option<(access::Access<'_>, bool)> {
        let notice = self.access_notice.as_ref()?;
        let active_id = self.active_watch_id.as_deref();
        let checking = self.watch_loading
            || (active_id.is_some() && self.stream_recovering.as_deref() == active_id);
        if checking {
            if notice.matches_video(active_id) {
                return notice.access().map(|a| (a, true));
            }
            return None;
        }
        if !self.is_stream_error_active() {
            return None;
        }
        if !notice.matches(active_id, self.last_error.as_deref()) {
            return None;
        }
        access::restriction(self.last_error.as_deref()?).map(|a| (a, false))
    }

    pub(super) fn is_stream_error_active(&self) -> bool {
        self.last_error
            .as_deref()
            .is_some_and(|e| !Self::is_feed_only_error(e))
    }

    fn reset_shorts_feed_state(&mut self, stop_player: bool) {
        self.shorts_items.clear();
        self.shorts_queue.clear();
        self.shorts_idx = 0;
        self.shorts_sequence_continuation = None;
        self.shorts_sequence_loading = false;
        self.shorts_loading = false;
        self.shorts_slide_anim = None;
        self.shorts_outgoing = None;
        if stop_player {
            self.cancel_stream_pair(&self.shorts_slot.active_stream_urls);
            self.shorts_slot.active_stream_urls = (String::new(), None);
            if let Some(m) = &self.shorts_slot.mpv {
                m.stop();
            }
            self.shorts_slot.watch = None;
            self.shorts_slot.active_watch_id = None;
            self.shorts_slot.watch_loading = false;
            self.shorts_slot.watch_loading_since = None;
            self.shorts_slot.playback = PlaybackState::default();
        }
    }

    // Account changes invalidate in-flight polls and explicit chat refreshes,
    // including those owned by a background player.
    fn reset_chat_viewer(&mut self) {
        self.live_chat_viewer_is_member = None;
        self.live_chat_viewer_badge_url = None;
        self.live_chat_generation = self.live_chat_generation.wrapping_add(1);
        self.live_chat_in_flight = false;
        for slot in self.bg_player_tabs.iter_mut().chain(std::iter::once(&mut self.shorts_slot)) {
            slot.live_chat_viewer_is_member = None;
            slot.live_chat_viewer_badge_url = None;
            slot.live_chat_generation = slot.live_chat_generation.wrapping_add(1);
            slot.live_chat_in_flight = false;
        }
    }

    fn reset_signed_out_state(&mut self) {
        self.reset_chat_viewer();
        self.signed_in = false;
        self.signing_in = false;
        self.account_name = None;
        self.account_avatar = None;
        self.account_channel_id = None;
        self.notifications.clear();
        self.notifications_open = false;
        self.unread_notifications = 0;
        self.notifications_seen_params = None;
        self.notifications_loaded_at = None;
        self.seen_fallback_notif_ids.clear();
        self.subs_items.clear();
        self.all_subs_channels.clear();
        self.all_subs_sort_options.clear();
        self.all_subs_continuation = None;
        self.all_subs_loading = false;
        self.guide_channels.clear();
        self.guide_playlists.clear();
        self.playlist_items.clear();
        self.active_playlist_id = None;
        self.remote_history.clear();
        self.remote_history_continuation = None;
        self.history_feedback_tokens.clear();
        self.remote_search_history.clear();
        self.search_history_delete_urls.clear();
        self.removed_search_history.clear();
        self.search_suggestions.clear();
        self.last_suggest_query.clear();
        self.search_suggest_idx = None;
        self.search_history_synced_at = None;
        self.channel_requests.cancel();
        self.channel_sort = Default::default();
        self.channel_items.clear();
        self.channel_posts.clear();
        self.channel_home_sections.clear();
        self.post_comments.clear();
        self.search_items.clear();
        self.diagnostics_snapshot = None;
        self.home_items.clear();
        self.home_chips.clear();
        self.home_continuation = None;
        self.home_loading = true;
        self.last_error = None;
        self.reset_shorts_feed_state(true);
        let auth_epoch = self.backend.auth_epoch();
        let _ = self.backend.tx.send(Request::LoadHome {
            requested_chip: None,
            params: None,
            continuation: None,
            append: false,
            auth_epoch,
        });
        if self.page == Page::Shorts {
            self.shorts_loading = true;
            let _ = self.backend.tx.send(Request::LoadShorts {
                mode: self.shorts_feed_mode,
                auth_epoch,
            });
        }
    }

    pub(super) fn trigger_hud(&mut self, ico: HudIcon, msg: impl Into<String>) {
        self.hud_feedback = Some((ico, msg.into(), Instant::now()));
    }

    pub(super) fn trigger_seekbar_delta(&mut self, delta_secs: i32) {
        if delta_secs == 0 {
            return;
        }
        let now = Instant::now();
        let next = accumulate_seekbar_delta(self.seekbar_delta_badge, delta_secs, now);
        self.seekbar_delta_badge = Some((next, now));
        if matches!(
            self.hud_feedback,
            Some((HudIcon::SeekBack | HudIcon::SeekForward, _, _))
        ) {
            self.hud_feedback = None;
        }
    }

    pub(super) fn resume_last_watched(&mut self, ctx: &egui::Context) {
        let Some(lw) = self.last_watched.clone() else {
            return;
        };
        let old_bgs: Vec<_> = self.bg_player_tabs.drain(..).collect();
        for mut bg in old_bgs {
            self.cancel_stream_pair(&bg.active_stream_urls);
            self.retire_mpv(bg.mpv.take());
        }
        self.active_player_tab = 0;
        let default_vol = self.volume;
        if let Some(v) = lw.volume {
            self.volume = v.clamp(0.0, 100.0);
        }
        self.muted = lw.muted;
        if let Some(mpv) = &self.mpv {
            mpv.set_volume(self.volume);
            mpv.set_mute(self.muted);
        }
        self.queue = lw.queue;
        self.queue_history = lw.queue_history;
        if !self.queue.is_empty() || !self.queue_history.is_empty() {
            self.right_tab = RightTab::Queue;
        }
        self.persist_queue();

        let local_path = lw.id.strip_prefix("local_path:").map(PathBuf::from);
        if let Some(path) = local_path {
            if path.is_file() {
                self.open_local_file(&path);
                if lw.position_secs > 2.0 {
                    if let Some(mpv) = &self.mpv {
                        mpv.load_stream(&path.to_string_lossy(), None, Some(lw.position_secs));
                    }
                    self.toast(format!("Resumed at {}", format_duration(lw.position_secs)));
                }
            }
        } else {
            self.pending_resume = Some((lw.id.clone(), lw.position_secs, None));
            if lw.position_secs > 2.0 {
                self.resume_positions.insert(lw.id.clone(), lw.position_secs);
            }
            self.open_video_id(&lw.id);
        }

        let mut extra_list = if !lw.extra_tabs.is_empty() {
            lw.extra_tabs
        } else if let Some(bg_lw) = lw.second_tab {
            vec![*bg_lw]
        } else {
            Vec::new()
        };
        let saved_active_tab = lw.active_tab as usize;
        let mut kept_before_active = 0usize;
        for (extra_idx, bg_lw) in extra_list.drain(..).enumerate() {
            let mut slot = Box::new(PlayerSlot::new(self.speed));
            slot.volume = bg_lw.volume.map_or(default_vol, |v| v.clamp(0.0, 100.0));
            slot.muted = bg_lw.muted;
            slot.queue = bg_lw.queue;
            slot.queue_history = bg_lw.queue_history;
            if !slot.queue.is_empty() || !slot.queue_history.is_empty() {
                slot.right_tab = RightTab::Queue;
            }
            slot.ensure_mpv(
                &self.backend.data_dir,
                &self.get_proc_address,
                ctx,
                slot.volume,
                self.hwdec_mode,
                self.sub_font_size,
                self.sub_bg_opacity,
            );
            if let Some(path) = bg_lw.id.strip_prefix("local_path:").map(PathBuf::from) {
                if path.is_file() {
                    let title = path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Local Media")
                        .to_owned();
                    let path_str = path.to_string_lossy().into_owned();
                    slot.active_watch_id = Some(format!("local:{title}"));
                    slot.active_stream_urls = (path_str.clone(), None);
                    slot.watch = Some(SharedWatch::from(WatchData {
                        creators: Vec::new(),
                        id: format!("local:{title}"),
                        title,
                        channel: "Offline Download".to_owned(),
                        channel_id: None,
                        channel_avatar_url: None,
                        subscribers_text: String::new(),
                        views_text: "Local file".to_owned(),
                        published_text: path_str.clone(),
                        likes_text: String::new(),
                        dislikes_text: None,
                        is_liked: false,
                        is_disliked: false,
                        is_subscribed: false,
                        notifications: ChannelNotificationParams::default(),
                        description: String::new(),
                        duration_secs: bg_lw.duration_secs.max(0.0),
                        video_formats: Vec::new(),
                        audio_url: None,
                        audio_content_length: 0,
                        audio_tracks: Vec::new(),
                        replay_archive: None,
                        hls_url: None,
                        captions: Vec::new(),
                        translation_languages: Vec::new(),
                        transcript_params: None,
                        chapters: Vec::new(),
                        heatmap: Vec::new(),
                        storyboard: None,
                        comments_token: None,
                        comments_count_text: String::new(),
                        live_chat_token: None,
                        related: Vec::new(),
                        related_chips: Vec::new(),
                        related_continuation: None,
                        is_live: false,
                        live_dvr: None,
                        upcoming_waiting_message: None,
                        is_members_only: false,
                        resume_secs: (bg_lw.position_secs > 2.0).then_some(bg_lw.position_secs),
                        loudness_db: None,
                    }));
                    if let Some(mpv) = &slot.mpv {
                        let start = (bg_lw.position_secs > 2.0).then_some(bg_lw.position_secs);
                        mpv.load_stream(&path_str, None, start);
                        mpv.set_paused(true);
                    }
                    self.bg_player_tabs.push(slot);
                    if extra_idx < saved_active_tab {
                        kept_before_active += 1;
                    }
                }
            } else {
                if bg_lw.position_secs > 2.0 {
                    self.resume_positions
                        .insert(bg_lw.id.clone(), bg_lw.position_secs);
                }
                slot.active_watch_id = Some(bg_lw.id.clone());
                slot.watch_loading = true;
                slot.start_paused = true;
                slot.pending_resume = Some((bg_lw.id.clone(), bg_lw.position_secs, None));
                self.bg_player_tabs.push(slot);
                if extra_idx < saved_active_tab {
                    kept_before_active += 1;
                }
                let _ = self.backend.tx.send(Request::Watch {
                    video_id: bg_lw.id,
                    quality: self.preferred_quality,
                    sync_history: false,
                });
            }
        }
        self.active_player_tab = kept_before_active.min(self.bg_player_tabs.len());

        if !self.queue.is_empty() {
            self.right_tab = RightTab::Queue;
        }
    }

    /// Existing players survive tab switches. New or hibernated players pick
    /// up the selected decoder when their video instance is created.
    fn apply_decoder_to_players(&self) {
        let players = self.mpv.iter()
            .chain(self.bg_player_tabs.iter().filter_map(|tab| tab.mpv.as_ref()))
            .chain(self.shorts_slot.mpv.iter())
            .chain(self.hover_preview_mpv.iter());
        for player in players {
            if !player.is_audio_only() {
                player.set_hwdec(self.hwdec_mode);
            }
        }
    }

    pub(super) fn persist_queue(&self) {
        save_queue_file(&self.backend.data_dir, &self.queue);
        self.sync_loop_file();
    }

    pub(super) fn persist_live_poll_votes(&self) {
        save_live_poll_votes_file(&self.backend.data_dir, &self.live_poll_votes);
    }

    pub(super) fn persist_channel_groups(&self) {
        save_channel_groups_file(&self.backend.data_dir, &self.channel_groups);
    }

    pub(super) fn persist_playlist_history(&self) {
        save_playlist_history_file(&self.backend.data_dir, &self.playlist_history);
    }

    pub(super) fn record_playlist_history(&mut self, mut entry: PlaylistHistoryEntry) {
        if self.history_paused || self.incognito_mode {
            return;
        }
        if entry.last_played_unix == 0 {
            entry.last_played_unix = unix_now_secs() as u64;
        }
        upsert_playlist_history(&mut self.playlist_history, entry);
        self.persist_playlist_history();
    }

    pub(super) fn enrich_playlist_history_meta(
        &mut self,
        browse_id: &str,
        title: &str,
        owner_name: &str,
        owner_channel_id: Option<&str>,
        thumbnail_url: Option<&str>,
        video_count_text: &str,
    ) {
        let key = normalize_playlist_history_id(browse_id);
        let Some(existing) = self
            .playlist_history
            .iter_mut()
            .find(|e| normalize_playlist_history_id(&e.browse_id) == key)
        else {
            return;
        };
        let mut changed = false;
        if !title.trim().is_empty() && existing.title != title {
            existing.title = title.to_owned();
            changed = true;
        }
        if !owner_name.trim().is_empty() && existing.owner_name.trim().is_empty() {
            existing.owner_name = owner_name.to_owned();
            changed = true;
        }
        if owner_channel_id.is_some() && existing.owner_channel_id.is_none() {
            existing.owner_channel_id = owner_channel_id.map(str::to_owned);
            changed = true;
        }
        if thumbnail_url.is_some() && existing.thumbnail_url.is_none() {
            existing.thumbnail_url = thumbnail_url.map(str::to_owned);
            changed = true;
        }
        if !video_count_text.trim().is_empty() && existing.video_count_text.trim().is_empty() {
            existing.video_count_text = video_count_text.to_owned();
            changed = true;
        }
        if changed {
            self.persist_playlist_history();
        }
    }

    pub(super) fn update_active_playlist_last_video(&mut self, video: &VideoItem) {
        if self.history_paused || self.incognito_mode {
            return;
        }
        let Some(pid) = self.active_playing_playlist_id.clone() else {
            return;
        };
        let key = normalize_playlist_history_id(&pid);
        let Some(pos) = self
            .playlist_history
            .iter()
            .position(|e| normalize_playlist_history_id(&e.browse_id) == key)
        else {
            return;
        };
        let mut entry = self.playlist_history.remove(pos);
        entry.last_video_id = Some(video.id.clone());
        if !video.title.trim().is_empty() {
            entry.last_video_title = Some(video.title.clone());
        }
        if entry.thumbnail_url.is_none() && !video.thumbnail_url.is_empty() {
            entry.thumbnail_url = Some(video.thumbnail_url.clone());
        }
        entry.last_played_unix = unix_now_secs() as u64;
        self.playlist_history.insert(0, entry);
        self.persist_playlist_history();
    }

    pub(super) fn remove_playlist_history(&mut self, browse_id: &str) {
        let key = normalize_playlist_history_id(browse_id);
        let before = self.playlist_history.len();
        self.playlist_history
            .retain(|e| normalize_playlist_history_id(&e.browse_id) != key);
        if self.playlist_history.len() != before {
            self.persist_playlist_history();
            self.toast(crate::i18n::t("pages.history.playlist_removed_toast"));
        }
    }

    pub(super) fn clear_playlist_history(&mut self) {
        self.playlist_history.clear();
        self.playlist_history_clear_confirm = false;
        self.persist_playlist_history();
        self.toast(crate::i18n::t("pages.history.playlist_cleared_toast"));
    }

    pub(super) fn play_playlist_history_entry(
        &mut self,
        entry: PlaylistHistoryEntry,
        resume: bool,
        shuffle: bool,
    ) {
        if entry.is_mix {
            let seed = entry.last_video_id.clone().map(|vid| VideoItem {
                id: vid.clone(),
                title: entry.last_video_title.clone().unwrap_or_else(|| entry.title.clone()),
                channel: entry.owner_name.clone(),
                channel_id: entry.owner_channel_id.clone(),
                thumbnail_url: entry
                    .thumbnail_url
                    .clone()
                    .unwrap_or_else(|| format!("https://i.ytimg.com/vi/{vid}/mqdefault.jpg")),
                ..Default::default()
            });
            self.start_mix(entry.browse_id, seed, entry.title);
            return;
        }
        let resume_video_id = if resume && !shuffle {
            entry.last_video_id.clone()
        } else {
            None
        };
        self.toast(crate::i18n::tf(
            "playback.loading_title",
            &[("title", &entry.title)],
        ));
        let _ = self.backend.tx.send(Request::PlayPlaylist {
            browse_id: entry.browse_id,
            title: entry.title,
            resume_video_id,
            shuffle,
        });
    }

    pub(super) fn record_live_poll_vote(&mut self, video_id: &str, poll: &LiveChatPoll) {
        let Some(choice_idx) = poll.choices.iter().position(|c| c.selected) else {
            return;
        };
        let key = crate::model::live_poll_vote_key(video_id, poll);
        let percentages: Vec<String> = poll
            .choices
            .iter()
            .map(|c| c.vote_percentage.clone())
            .collect();
        let ratios: Vec<Option<f32>> = poll.choices.iter().map(|c| c.vote_ratio).collect();
        if let Some(existing) = self.live_poll_votes.iter_mut().find(|v| v.key == key) {
            existing.choice_idx = choice_idx;
            if percentages.iter().any(|p| !p.is_empty()) {
                existing.percentages = percentages;
            }
            if ratios.iter().any(|r| r.is_some()) {
                existing.ratios = ratios;
            }
        } else {
            self.live_poll_votes.push(SavedLivePollVote {
                key,
                choice_idx,
                percentages,
                ratios,
            });
            if self.live_poll_votes.len() > 40 {
                let drop_n = self.live_poll_votes.len() - 40;
                self.live_poll_votes.drain(..drop_n);
            }
        }
        self.persist_live_poll_votes();
    }

    pub(super) fn clear_last_watched(&mut self) {
        self.last_watched = None;
        enqueue_persist_write(last_watched_path(&self.backend.data_dir), None);
    }

    fn flush_last_watched_now(&mut self) {
        self.flush_last_watched_inner(false);
    }

    fn flush_last_watched_inner(&mut self, sync_write: bool) {
        if self.incognito_mode {
            return;
        }
        let has_multiple_tabs = !self.bg_player_tabs.is_empty();
        fn build_lw(
            w: &WatchData,
            playback: &PlaybackState,
            queue: &[VideoItem],
            queue_history: &[VideoItem],
            volume: f64,
            muted: bool,
            keep_finished: bool,
        ) -> Option<LastWatched> {
            let pos = playback.time_pos.max(0.0);
            let dur = playback.duration.max(w.duration_secs).max(0.0);
            let finished = !w.is_live && dur > 15.0 && pos >= dur * 0.94;
            if finished && !keep_finished {
                return None;
            }
            let id = if w.id.starts_with("local:") {
                format!("local_path:{}", w.published_text)
            } else {
                w.id.clone()
            };
            Some(LastWatched {
                id,
                title: w.title.clone(),
                channel: w.channel.clone(),
                thumbnail_url: if w.id.starts_with("local:") {
                    String::new()
                } else {
                    format!("https://i.ytimg.com/vi/{}/mqdefault.jpg", w.id)
                },
                position_secs: if w.is_live || finished { 0.0 } else { pos },
                duration_secs: dur,
                second_tab: None,
                extra_tabs: Vec::new(),
                active_tab: 0,
                queue: queue.to_vec(),
                queue_history: queue_history.to_vec(),
                volume: Some(volume.clamp(0.0, 100.0)),
                muted,
            })
        }
        fn build_lw_loading(
            active_watch_id: Option<&str>,
            queue: &[VideoItem],
            queue_history: &[VideoItem],
            volume: f64,
            muted: bool,
        ) -> Option<LastWatched> {
            let vid = active_watch_id?.trim();
            if vid.is_empty() || vid.starts_with("local:") {
                return None;
            }
            Some(LastWatched {
                id: vid.to_owned(),
                title: String::new(),
                channel: String::new(),
                thumbnail_url: format!("https://i.ytimg.com/vi/{vid}/mqdefault.jpg"),
                position_secs: 0.0,
                duration_secs: 0.0,
                second_tab: None,
                extra_tabs: Vec::new(),
                active_tab: 0,
                queue: queue.to_vec(),
                queue_history: queue_history.to_vec(),
                volume: Some(volume.clamp(0.0, 100.0)),
                muted,
            })
        }

        let active_lw = self
            .watch
            .as_ref()
            .and_then(|w| {
                build_lw(
                    w,
                    &self.playback,
                    &self.queue,
                    &self.queue_history,
                    self.volume,
                    self.muted,
                    has_multiple_tabs,
                )
            })
            .or_else(|| {
                build_lw_loading(
                    self.active_watch_id.as_deref(),
                    &self.queue,
                    &self.queue_history,
                    self.volume,
                    self.muted,
                )
            });

        let mut bg_lws: Vec<LastWatched> = Vec::with_capacity(self.bg_player_tabs.len());
        let mut saved_before_active = 0usize;
        for (bg_idx, bg) in self.bg_player_tabs.iter().enumerate() {
            let lw_opt = bg
                .watch
                .as_ref()
                .and_then(|w| {
                    build_lw(
                        w,
                        &bg.playback,
                        &bg.queue,
                        &bg.queue_history,
                        bg.volume,
                        bg.muted,
                        true,
                    )
                })
                .or_else(|| {
                    build_lw_loading(
                        bg.active_watch_id.as_deref(),
                        &bg.queue,
                        &bg.queue_history,
                        bg.volume,
                        bg.muted,
                    )
                });
            if let Some(lw) = lw_opt {
                if bg_idx < self.active_player_tab {
                    saved_before_active += 1;
                }
                bg_lws.push(lw);
            }
        }

        let (mut primary, saved_active_tab) = if let Some(act) = active_lw {
            (act, saved_before_active)
        } else if !bg_lws.is_empty() {
            (bg_lws.remove(0), 0)
        } else {
            if self.watch.is_some() {
                self.clear_last_watched();
            }
            return;
        };

        if let Some(first_bg) = bg_lws.first() {
            primary.second_tab = Some(Box::new(first_bg.clone()));
        }
        primary.extra_tabs = bg_lws;
        primary.active_tab = if !primary.extra_tabs.is_empty() {
            saved_active_tab as u8
        } else {
            0
        };

        self.last_watched = Some(primary.clone());
        if sync_write {
            if let Ok(json) = serde_json::to_string(&primary) {
                let _ = std::fs::write(last_watched_path(&self.backend.data_dir), json);
            }
        } else {
            save_last_watched_file(&self.backend.data_dir, &primary);
        }
        self.last_watch_saved_at = Instant::now();
    }

    pub(super) fn custom_download_dir(&self) -> Option<PathBuf> {
        let trimmed = self.download_dir.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(PathBuf::from(trimmed))
        }
    }

    pub(super) fn effective_download_dir(&self) -> PathBuf {
        self.custom_download_dir()
            .unwrap_or_else(|| ytdlp::default_downloads_dir(&self.backend.data_dir))
    }

    pub(super) fn start_sign_in(&mut self) {
        if self.signing_in {
            return;
        }
        self.signing_in = true;
        let _ = self.backend.tx.send(Request::SignIn {
            choose_account: false,
        });
    }

    pub(super) fn start_add_account(&mut self) {
        if self.signing_in {
            return;
        }
        self.signing_in = true;
        let _ = self.backend.tx.send(Request::SignIn {
            choose_account: true,
        });
    }

    pub(super) fn open_channel(&mut self, channel_id: String, name: String) {
        self.page = Page::Channel;
        self.channel_id = Some(channel_id.clone());
        self.channel_name = name;
        self.channel_info = None;
        self.channel_tab_params = None;
        self.channel_chips.clear();
        self.channel_sort = Default::default();
        self.channel_items.clear();
        self.channel_posts.clear();
        self.channel_home_sections.clear();
        self.expanded_post_id = None;
        self.post_comments.clear();
        self.post_comments_next_token = None;
        self.post_comments_loading = false;
        self.post_comment_create_params = None;
        self.post_comment_draft.clear();
        self.post_reply_target_id = None;
        self.channel_continuation = None;
        self.channel_search_input.clear();
        self.channel_search_active.clear();
        self.last_error = None;
        let _ = self.backend.tx.send(Request::LoadChannel {
            request_id: self.channel_requests.begin(),
            channel_id,
            params: None,
            continuation: None,
            append: false,
        });
    }

    pub(super) fn open_playlist(&mut self, browse_id: String, title: String) {
        self.page = Page::Playlist;
        self.active_playlist_id = Some(browse_id.clone());
        self.active_playlist_title = title;
        self.active_playlist_description.clear();
        self.active_playlist_privacy = None;
        self.active_playlist_owner.clear();
        self.active_playlist_owner_id = None;
        self.active_playlist_updated.clear();
        self.active_playlist_views.clear();
        self.active_playlist_cover_url = self
            .guide_playlists
            .iter()
            .find(|p| p.browse_id == browse_id)
            .and_then(|p| p.thumbnail_url.clone());
        self.playlist_items.clear();
        self.playlist_continuation = None;
        self.playlist_loading = true;
        self.playlist_is_editable = false;
        let (saved_sort, saved_desc) = self
            .playlist_sort_prefs
            .get(&browse_id)
            .copied()
            .unwrap_or((PlaylistSortMode::Manual, false));
        self.playlist_sort = saved_sort;
        self.playlist_sort_desc = saved_desc;
        self.playlist_search_query.clear();
        self.playlist_meta_edit_open = false;
        self.playlist_edit_title.clear();
        self.playlist_edit_desc.clear();
        self.playlist_edit_privacy = PlaylistPrivacy::Private;
        self.playlist_drag_idx = None;
        self.playlist_drag_hover_idx = None;
        self.playlist_drag_origin = None;
        self.playlist_drag_active = false;
        self.last_error = None;
        let _ = self.backend.tx.send(Request::LoadPlaylist {
            browse_id,
            continuation: None,
        });
    }

    pub(super) fn play_all(
        &mut self,
        items: &[VideoItem],
        shuffle: bool,
        playlist_cont: Option<(String, String)>,
    ) -> Option<VideoItem> {
        let mut list: Vec<VideoItem> = items
            .iter()
            .filter(|it| it.playlist_browse_id.is_none())
            .cloned()
            .collect();
        if list.is_empty() {
            return None;
        }
        if shuffle {
            let seed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0x9e37_79b9_7f4a_7c15, |d| d.as_nanos() as u64);
            shuffle_vec(&mut list, seed);
        }
        let total_loaded = list.len();
        let first = list.remove(0);
        self.queue_history.clear();
        self.queue_repeat_overflow.clear();
        self.queue = list;
        self.persist_queue();
        self.right_tab = RightTab::Queue;
        self.opening_from_playlist = true;
        self.open_video(first.clone());
        if let Some((browse_id, continuation)) = playlist_cont {
            let _ = self.backend.tx.send(Request::LoadFullPlaylistForQueue {
                browse_id,
                continuation,
                shuffle,
            });
        }
        self.toast(if shuffle {
            format!("Shuffling {total_loaded} videos")
        } else {
            format!("Playing {total_loaded} videos")
        });
        Some(first)
    }

    pub(super) fn move_playlist_item(&mut self, from: usize, to: usize) {
        if from >= self.playlist_items.len() || to >= self.playlist_items.len() || from == to {
            return;
        }
        let Some(pid) = self.active_playlist_id.clone() else {
            return;
        };
        let Some(set_id) = self.playlist_items[from].playlist_set_video_id.clone() else {
            return;
        };
        let item = self.playlist_items.remove(from);
        self.playlist_items.insert(to, item);
        let successor = self
            .playlist_items
            .get(to + 1)
            .and_then(|x| x.playlist_set_video_id.clone());
        let _ = self.backend.tx.send(Request::PlaylistMoveItem {
            playlist_id: pid,
            set_video_id: set_id,
            successor_set_video_id: successor,
        });
    }

    pub(super) fn remove_playlist_item(&mut self, item: &VideoItem) {
        let Some(pid) = self.active_playlist_id.clone() else {
            return;
        };
        if let Some(sid) = item.playlist_set_video_id.as_deref() {
            self.playlist_items
                .retain(|x| x.playlist_set_video_id.as_deref() != Some(sid));
        } else {
            self.playlist_items.retain(|x| x.id != item.id);
        }
        let _ = self.backend.tx.send(Request::PlaylistRemoveItem {
            playlist_id: pid,
            video_id: item.id.clone(),
            set_video_id: item.playlist_set_video_id.clone(),
        });
        self.toast(format!("Removed \"{}\"", item.title));
    }

    pub(super) fn is_channel_blocked(&self, channel_id: Option<&str>, name: &str) -> bool {
        matches_blocked_channel(&self.blocked_channels, channel_id, name)
    }

    pub(super) fn is_video_hidden(&self, item: &VideoItem, respect_hide_shorts: bool) -> bool {
        should_hide_video_item(
            item,
            respect_hide_shorts && self.hide_shorts,
            &self.title_filter_keywords,
            &self.blocked_channels,
        )
    }

    pub(super) fn filter_visible_videos(
        &self,
        items: &[VideoItem],
        respect_hide_shorts: bool,
    ) -> Vec<VideoItem> {
        if !(respect_hide_shorts && self.hide_shorts)
            && self.title_filter_keywords.is_empty()
            && self.blocked_channels.is_empty()
        {
            return items.to_vec();
        }
        items
            .iter()
            .filter(|it| !self.is_video_hidden(it, respect_hide_shorts))
            .cloned()
            .collect()
    }

    pub(super) fn block_channel_entry(&mut self, entry: BlockedChannel) {
        if self.blocked_channels.iter().any(|b| b.same_entry(&entry)) {
            self.toast(crate::i18n::tf(
                "settings.privacy.already_blocked_toast",
                &[("name", &entry.name)],
            ));
            return;
        }
        let label = entry.name.clone();
        self.blocked_channels.push(entry);
        let purge = |list: &mut Vec<VideoItem>, blocked: &[BlockedChannel]| {
            list.retain(|v| !matches_blocked_channel(blocked, v.channel_id.as_deref(), &v.channel));
        };
        purge(&mut self.home_items, &self.blocked_channels);
        purge(&mut self.subs_items, &self.blocked_channels);
        purge(&mut self.search_items, &self.blocked_channels);
        purge(&mut self.trending_items, &self.blocked_channels);
        purge(&mut self.shorts_items, &self.blocked_channels);
        purge(&mut self.related_base, &self.blocked_channels);
        if let Some(w) = &mut self.watch {
            purge(&mut w.related, &self.blocked_channels);
        }
        self.toast(crate::i18n::tf(
            "settings.privacy.blocked_toast",
            &[("name", &label)],
        ));
    }

    #[cfg(windows)]
    fn open_external_link(&mut self, ctx: &egui::Context, target: crate::links::Target) {
        use crate::links::Target;
        if self.win_pip_mode {
            self.exit_win_pip(ctx);
        }
        if self.fullscreen {
            self.toggle_fullscreen(ctx);
        }
        if self.page == Page::Shorts && !matches!(&target, Target::Short(_)) {
            self.return_from_shorts_to_video();
        }
        let item = |id: String| VideoItem {
            title: format!("YouTube · {id}"),
            thumbnail_url: format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"),
            id,
            ..Default::default()
        };
        match target {
            Target::Video(id, start) => {
                let video = item(id);
                if crate::links::new_tab() && (self.watch.is_some() || self.watch_loading) {
                    if let Some(mpv) = &self.mpv {
                        mpv.set_paused(true);
                    }
                    if self.watch_loading {
                        self.start_paused = true;
                    }
                    self.open_video_in_second_tab(ctx, video);
                } else {
                    self.open_video(video);
                }
                self.force_start_from_zero = false;
                self.link_start = start;
            }
            Target::Short(id) => {
                let mut video = item(id);
                video.duration_text = "Short".into();
                self.open_short(video, Vec::new());
            }
            Target::Playlist(id) => self.open_playlist(format!("VL{id}"), String::new()),
            Target::Channel(id) => self.open_channel(id, String::new()),
        }
    }

    pub(super) fn open_video(&mut self, mut item: VideoItem) {
        if !std::mem::take(&mut self.opening_from_playlist) {
            self.active_playing_playlist_id = None;
        }
        if self.hover_preview_active_id.as_deref() == Some(item.id.as_str())
            && !item.is_live
            && !item.is_short()
            && item.resume_secs.is_none()
            && self.hover_preview_playback.time_pos > 2.0
        {
            let dur = self.hover_preview_duration.max(self.hover_preview_playback.duration);
            if dur <= 0.0 || self.hover_preview_playback.time_pos + 5.0 < dur {
                item.resume_secs = Some(self.hover_preview_playback.time_pos);
            }
        }
        self.stop_hover_preview();
        let already_finished = item.watched_percent.is_some_and(|p| p >= 0.94);
        if already_finished {
            self.resume_positions.remove(&item.id);
            self.force_start_from_zero = true;
        } else if !self.incognito_mode {
            if let Some(s) = item.resume_secs.filter(|&s| s > 2.0) {
                self.resume_positions.insert(item.id.clone(), s);
            }
        }
        self.pending_resume = if already_finished {
            None
        } else {
            Some((
                item.id.clone(),
                item.resume_secs.unwrap_or(0.0),
                item.watched_percent,
            ))
        };
        if self.autoplay_played_ids.len() >= 200 {
            self.autoplay_played_ids.clear();
        }
        self.autoplay_played_ids.insert(item.id.clone());
        self.record_history(item.clone());
        self.open_video_id(&item.id);
    }

    fn record_history(&mut self, item: VideoItem) {
        if self.history_paused || self.incognito_mode {
            return;
        }
        self.history.retain(|x| x.id != item.id);
        self.history.insert(0, item);
        self.history.truncate(100);
    }

    pub(super) fn submit_search(&mut self) {
        let q = self.search_input.trim().to_owned();
        if q.is_empty() {
            return;
        }
        if let Some((mix_id, opt_vid)) = innertube::extract_mix_list_id(&q) {
            let seed = opt_vid.map(|vid| VideoItem {
                id: vid.clone(),
                title: format!("Mix {mix_id}"),
                thumbnail_url: format!("https://i.ytimg.com/vi/{vid}/mqdefault.jpg"),
                ..Default::default()
            });
            self.start_mix(mix_id, seed, "YouTube Mix".to_owned());
            return;
        }
        if let Some(vid) = innertube::extract_video_id(&q) {
            if q.contains("/shorts/") {
                let item = VideoItem {
                    id: vid.clone(),
                    title: format!("Short {vid}"),
                    channel: String::new(),
                    channel_id: None,
                    channel_avatar_url: None,
                    views_text: String::new(),
                    published_text: String::new(),
                    duration_text: "Short".to_owned(),
                    thumbnail_url: format!("https://i.ytimg.com/vi/{vid}/mqdefault.jpg"),
                    is_live: false,
                    watched_percent: None,
                    resume_secs: None,
                    playlist_browse_id: None,
                    mix_playlist_id: None,
                    playlist_set_video_id: None,
                    is_new: false,
                    is_members_only: false,
                    ..Default::default()
                };
                self.open_short(item, Vec::new());
            } else {
                self.open_video_id(&vid);
            }
            return;
        }
        self.search_popup_open = false;
        self.search_suggest_idx = None;
        self.search_typed_draft.clear();
        self.last_suggest_edit = None;
        if !self.incognito_mode {
            let key = q.to_lowercase();
            self.removed_search_history.remove(&key);
            self.search_history
                .retain(|h| !h.eq_ignore_ascii_case(&q));
            self.search_history.insert(0, q.clone());
            self.search_history.truncate(30);
            if self.signed_in {
                let existing_du = self.search_history_delete_urls.get(&key).cloned();
                self.remote_search_history
                    .retain(|h| !h.query.eq_ignore_ascii_case(&q));
                self.remote_search_history.insert(
                    0,
                    SearchSuggestion {
                        query: q.clone(),
                        is_history: true,
                        delete_url: existing_du,
                    },
                );
                self.remote_search_history.truncate(30);
                self.search_history_synced_at = None;
            }
        }

        self.active_query = q.clone();
        self.page = Page::Search;
        self.search_filter = SearchFilter::default();
        self.search_filters_open = false;
        self.search_channels.clear();
        self.search_items.clear();
        self.search_continuation = None;
        self.search_loading = true;
        self.last_error = None;
        let _ = self.backend.tx.send(Request::Search {
            query: q,
            params: innertube::encode_search_params(self.search_filter),
            continuation: None,
            incognito: self.incognito_mode,
        });
    }

    pub(super) fn trigger_filtered_search(&mut self) {
        if self.active_query.trim().is_empty() {
            return;
        }
        self.search_channels.clear();
        self.search_items.clear();
        self.search_continuation = None;
        self.search_loading = true;
        self.last_error = None;
        let _ = self.backend.tx.send(Request::Search {
            query: self.active_query.clone(),
            params: innertube::encode_search_params(self.search_filter),
            continuation: None,
            incognito: self.incognito_mode,
        });
    }

    fn ingest_resume_metadata(&mut self, items: &mut [VideoItem]) {
        for it in items {
            if let Some(s) = it.resume_secs.filter(|&s| s > 2.0) {
                if self.resume_positions.len() >= 500 && !self.resume_positions.contains_key(&it.id)
                {
                    if let Some(evict_key) = self.resume_positions.keys().next().cloned() {
                        self.resume_positions.remove(&evict_key);
                    }
                }
                self.resume_positions.insert(it.id.clone(), s);
            } else if it.watched_percent.is_none() {
                if let Some(&s) = self.resume_positions.get(&it.id) {
                    if let Some(dur) = parse_duration_text(&it.duration_text) {
                        if dur > 10.0 && s > 2.0 {
                            it.resume_secs = Some(s);
                            it.watched_percent = Some(((s / dur) as f32).clamp(0.02, 1.0));
                        }
                    }
                }
            }
        }
    }

    fn ingest_and_request_avatars(&mut self, items: &mut [VideoItem]) {
        let mut missing = Vec::new();
        for it in items.iter_mut() {
            if let Some(cid) = it.channel_id.as_ref().filter(|c| c.starts_with("UC")) {
                if let Some(av) = &it.channel_avatar_url {
                    if self.channel_avatars.len() >= 2000
                        && !self.channel_avatars.contains_key(cid)
                    {
                        self.channel_avatars.clear();
                    }
                    self.channel_avatars.insert(cid.clone(), av.clone());
                } else if let Some(cached) = self.channel_avatars.get(cid) {
                    it.channel_avatar_url = Some(cached.clone());
                } else if !self.avatar_requested.contains(cid) && missing.len() < 36 {
                    if self.avatar_requested.len() >= 2000 {
                        self.avatar_requested.clear();
                    }
                    self.avatar_requested.insert(cid.clone());
                    missing.push(cid.clone());
                }
            }
        }
        if !missing.is_empty() {
            let _ = self
                .backend
                .tx
                .send(Request::ResolveChannelAvatars { channel_ids: missing });
        }
    }

    fn patch_all_channel_avatars(&mut self) {
        let map = &self.channel_avatars;
        let patch = |list: &mut [VideoItem]| {
            for it in list {
                if it.channel_avatar_url.is_none() {
                    if let Some(cid) = &it.channel_id {
                        if let Some(av) = map.get(cid) {
                            it.channel_avatar_url = Some(av.clone());
                        }
                    }
                }
            }
        };
        patch(&mut self.home_items);
        patch(&mut self.subs_items);
        patch(&mut self.playlist_items);
        patch(&mut self.trending_items);
        patch(&mut self.channel_items);
        patch(&mut self.search_items);
        patch(&mut self.remote_history);
        patch(&mut self.history);
        patch(&mut self.saved);
        patch(&mut self.queue);
        patch(&mut self.shorts_items);
        patch(&mut self.shorts_queue);
        if let Some(w) = &mut self.watch {
            if w.channel_avatar_url.is_none() {
                if let Some(cid) = &w.channel_id {
                    if let Some(av) = map.get(cid) {
                        w.channel_avatar_url = Some(av.clone());
                    }
                }
            }
            patch(&mut w.related);
        }
        for bg in &mut self.bg_player_tabs {
            if let Some(w) = &mut bg.watch {
                if w.channel_avatar_url.is_none() {
                    if let Some(cid) = &w.channel_id {
                        if let Some(av) = map.get(cid) {
                            w.channel_avatar_url = Some(av.clone());
                        }
                    }
                }
                patch(&mut w.related);
            }
        }
        if let Some(w) = &mut self.shorts_slot.watch {
            if w.channel_avatar_url.is_none() {
                if let Some(cid) = &w.channel_id {
                    if let Some(av) = map.get(cid) {
                        w.channel_avatar_url = Some(av.clone());
                    }
                }
            }
            patch(&mut w.related);
        }
        for n in &mut self.notifications {
            if n.channel_avatar_url.is_none() {
                if let Some(cid) = &n.channel_id {
                    if let Some(av) = map.get(cid) {
                        n.channel_avatar_url = Some(av.clone());
                    }
                }
            }
        }
    }

    pub(super) fn open_playlist_picker(&mut self, video: VideoItem) {
        self.playlist_filter.clear();
        self.new_playlist_title.clear();
        self.playlist_options = self
            .guide_playlists
            .iter()
            .map(|p| PlaylistOption {
                id: p.browse_id.strip_prefix("VL").unwrap_or(&p.browse_id).to_owned(),
                title: p.title.clone(),
                is_added: false,
                thumbnail_url: p.thumbnail_url.clone(),
            })
            .collect();
        self.playlist_options_loading = self.signed_in;
        if self.signed_in {
            let _ = self.backend.tx.send(Request::LoadPlaylistOptions {
                video_id: video.id.clone(),
            });
        }
        self.playlist_modal_video = Some(video);
        self.playlist_modal_opened_at = Some(Instant::now());
    }

    pub(super) fn open_download_modal(
        &mut self,
        video_id: String,
        title: String,
        audio_only: bool,
        duration_secs: f64,
    ) {
        let local_watch = self
            .watch
            .as_ref()
            .filter(|w| w.id == video_id && !w.video_formats.is_empty())
            .or_else(|| {
                self.bg_player_tabs.iter().find_map(|s| {
                    s.watch
                        .as_ref()
                        .filter(|w| w.id == video_id && !w.video_formats.is_empty())
                })
            });
        let (probe, probing, resolved_dur, mut selected_height) = if let Some(w) = local_watch {
            let info = crate::ytdlp::build_download_probe_from_watch(&video_id, w);
            let h = info
                .video_options
                .iter()
                .find(|o| o.height <= self.preferred_quality.max_height())
                .or_else(|| info.video_options.first())
                .map(|o| o.height)
                .unwrap_or_else(|| self.preferred_quality.max_height());
            (Some(info), false, w.duration_secs.max(duration_secs), h)
        } else {
            let _ = self.backend.tx.send(Request::ProbeDownloadFormats {
                video_id: video_id.clone(),
            });
            (None, true, duration_secs, self.preferred_quality.max_height())
        };
        if selected_height == 0 {
            selected_height = 1080;
        }
        self.download_modal = Some(DownloadModalState {
            target: DownloadModalTarget::Single {
                video_id,
                title,
                duration_secs: resolved_dur,
                probe,
                probing,
                probe_error: None,
            },
            audio_only,
            selected_height,
            embed_subs: self.download_embed_subs,
            embed_thumbnail: self.download_embed_thumbnail,
        });
    }

    pub(super) fn open_batch_download_modal(
        &mut self,
        heading: String,
        items: Vec<VideoItem>,
        audio_only: bool,
    ) {
        let mut seen = HashSet::new();
        let entries: Vec<BatchDownloadEntry> = items
            .into_iter()
            .filter(|it| it.playlist_browse_id.is_none() && seen.insert(it.id.clone()))
            .map(|it| BatchDownloadEntry {
                video_id: it.id,
                title: it.title,
                channel: it.channel,
                duration_secs: crate::ytdlp::parse_duration_text_secs(&it.duration_text),
                selected: true,
            })
            .collect();
        self.download_modal = Some(DownloadModalState {
            target: DownloadModalTarget::Batch {
                heading,
                items: entries,
                url_input: String::new(),
                resolving: false,
                resolve_error: None,
                search_filter: String::new(),
            },
            audio_only,
            selected_height: self.preferred_quality.max_height(),
            embed_subs: self.download_embed_subs,
            embed_thumbnail: self.download_embed_thumbnail,
        });
    }

    pub(super) fn open_batch_url_download_modal(&mut self) {
        self.download_modal = Some(DownloadModalState {
            target: DownloadModalTarget::Batch {
                heading: String::new(),
                items: Vec::new(),
                url_input: String::new(),
                resolving: false,
                resolve_error: None,
                search_filter: String::new(),
            },
            audio_only: false,
            selected_height: self.preferred_quality.max_height(),
            embed_subs: self.download_embed_subs,
            embed_thumbnail: self.download_embed_thumbnail,
        });
    }

    pub(super) fn enqueue_download(
        &mut self,
        video_id: String,
        title: String,
        options: crate::ytdlp::DownloadOptions,
        est_size_bytes: Option<u64>,
        batch_label: Option<String>,
        show_toast: bool,
    ) {
        if let Some(existing) = self.active_downloads.iter_mut().find(|d| {
            d.video_id == video_id
                && d.audio_only == options.audio_only
                && (options.audio_only || d.max_height == options.max_height)
                && matches!(
                    d.state,
                    DownloadState::Queued | DownloadState::Downloading | DownloadState::Paused
                )
        }) {
            if existing.state == DownloadState::Paused {
                existing.state = DownloadState::Queued;
                existing.status = i18n::t("pages.downloads.status_queued").to_owned();
                self.pump_download_queue();
            }
            return;
        }
        let job_id = self.next_download_id;
        self.next_download_id = self.next_download_id.wrapping_add(1).max(1);
        let total_size = est_size_bytes
            .map(|b| format!("~{}", crate::ytdlp::format_download_size(b)))
            .unwrap_or_default();
        self.active_downloads.push(ActiveDownload {
            id: job_id,
            video_id,
            title: title.clone(),
            audio_only: options.audio_only,
            max_height: options.max_height,
            embed_subs: options.embed_subs,
            embed_thumbnail: options.embed_thumbnail,
            state: DownloadState::Queued,
            percent: 0.0,
            downloaded_size: String::new(),
            speed: String::new(),
            total_size,
            eta: String::new(),
            status: i18n::t("pages.downloads.status_queued").to_owned(),
            error: None,
            output_path: None,
            batch_label,
        });
        if show_toast {
            let kind = if options.audio_only { "audio" } else { "video" };
            self.toast(format!("Queued {kind}: {title}"));
        }
        self.pump_download_queue();
    }

    pub(super) fn pump_download_queue(&mut self) {
        let mut running = self
            .active_downloads
            .iter()
            .filter(|d| d.state == DownloadState::Downloading)
            .count();
        let limit = self.download_concurrency.clamp(1, 4);
        let out_dir = self.custom_download_dir();
        for dl in &mut self.active_downloads {
            if running >= limit {
                break;
            }
            if dl.state == DownloadState::Queued {
                dl.state = DownloadState::Downloading;
                dl.error = None;
                dl.status = i18n::t("pages.downloads.status_starting").to_owned();
                let _ = self.backend.tx.send(Request::DownloadVideo {
                    job_id: dl.id,
                    video_id: dl.video_id.clone(),
                    title: dl.title.clone(),
                    options: crate::ytdlp::DownloadOptions {
                        audio_only: dl.audio_only,
                        max_height: dl.max_height,
                        embed_subs: dl.embed_subs,
                        embed_thumbnail: dl.embed_thumbnail,
                    },
                    output_dir: out_dir.clone(),
                });
                running += 1;
            }
        }
    }

    pub(super) fn pause_download(&mut self, job_id: u64) {
        let mut was_running = false;
        if let Some(dl) = self.active_downloads.iter_mut().find(|d| d.id == job_id) {
            match dl.state {
                DownloadState::Downloading => {
                    was_running = true;
                    dl.state = DownloadState::Paused;
                    dl.speed.clear();
                    dl.eta.clear();
                    dl.status = i18n::t("pages.downloads.status_paused").to_owned();
                    let _ = self.backend.tx.send(Request::ControlDownload {
                        job_id,
                        action: DownloadControlAction::Pause,
                    });
                }
                DownloadState::Queued => {
                    dl.state = DownloadState::Paused;
                    dl.status = i18n::t("pages.downloads.status_paused").to_owned();
                }
                _ => {}
            }
        }
        if was_running {
            self.pump_download_queue();
        }
    }

    pub(super) fn resume_or_retry_download(&mut self, job_id: u64) {
        if let Some(dl) = self.active_downloads.iter_mut().find(|d| d.id == job_id) {
            if matches!(dl.state, DownloadState::Paused | DownloadState::Failed) {
                if dl.state == DownloadState::Failed {
                    dl.percent = 0.0;
                    dl.downloaded_size.clear();
                }
                dl.state = DownloadState::Queued;
                dl.error = None;
                dl.speed.clear();
                dl.eta.clear();
                dl.status = i18n::t("pages.downloads.status_queued").to_owned();
            }
        }
        self.pump_download_queue();
    }

    pub(super) fn cancel_download(&mut self, job_id: u64) {
        let was_running = self
            .active_downloads
            .iter()
            .any(|d| d.id == job_id && d.state == DownloadState::Downloading);
        if was_running {
            let _ = self.backend.tx.send(Request::ControlDownload {
                job_id,
                action: DownloadControlAction::Cancel,
            });
        }
        self.active_downloads.retain(|d| d.id != job_id);
        if was_running {
            self.pump_download_queue();
        }
    }

    pub(super) fn pause_all_downloads(&mut self) {
        let ids: Vec<u64> = self
            .active_downloads
            .iter()
            .filter(|d| matches!(d.state, DownloadState::Downloading | DownloadState::Queued))
            .map(|d| d.id)
            .collect();
        for id in ids {
            if let Some(dl) = self.active_downloads.iter_mut().find(|d| d.id == id) {
                if dl.state == DownloadState::Downloading {
                    let _ = self.backend.tx.send(Request::ControlDownload {
                        job_id: id,
                        action: DownloadControlAction::Pause,
                    });
                }
                dl.state = DownloadState::Paused;
                dl.speed.clear();
                dl.eta.clear();
                dl.status = i18n::t("pages.downloads.status_paused").to_owned();
            }
        }
    }

    pub(super) fn resume_all_downloads(&mut self) {
        for dl in &mut self.active_downloads {
            if dl.state == DownloadState::Paused {
                dl.state = DownloadState::Queued;
                dl.error = None;
                dl.status = i18n::t("pages.downloads.status_queued").to_owned();
            }
        }
        self.pump_download_queue();
    }

    pub(super) fn clear_finished_downloads(&mut self) {
        self.active_downloads
            .retain(|d| !matches!(d.state, DownloadState::Completed | DownloadState::Failed));
    }

    fn set_upcoming_reminder_flag(&mut self, video_id: &str, reminder_set: bool) {
        for list in [
            &mut self.home_items,
            &mut self.subs_items,
            &mut self.trending_items,
            &mut self.channel_items,
            &mut self.search_items,
            &mut self.playlist_items,
        ] {
            for item in list.iter_mut() {
                if item.id == video_id {
                    item.reminder_set = reminder_set;
                }
            }
        }
    }

    fn handle_grid_action(
        &mut self,
        ctx: &egui::Context,
        action: GridAction,
        load_more: impl FnOnce(&mut Self),
    ) {
        match action {
            GridAction::Open(it) => {
                if let Some(mix_id) = it.mix_playlist_id.clone() {
                    let seed = (it.id.len() == 11).then(|| {
                        let mut v = it.clone();
                        v.mix_playlist_id = None;
                        v
                    });
                    self.start_mix(mix_id, seed, it.title);
                } else if let Some(bid) = it.playlist_browse_id.clone() {
                    self.open_playlist(bid, it.title);
                } else if it.duration_text == "Short" || self.page == Page::Shorts {
                    let list = match self.page {
                        Page::Shorts => self.shorts_items.clone(),
                        Page::Home => {
                            if self.shorts_feed_mode == ShortsFeedMode::Subscriptions {
                                self.prioritized_home_shorts()
                            } else {
                                Vec::new()
                            }
                        }
                        Page::Subscriptions => self.subs_items.clone(),
                        Page::Trending => self.trending_items.clone(),
                        Page::Channel => self.channel_items.clone(),
                        Page::Search => self.search_items.clone(),
                        _ => Vec::new(),
                    };
                    self.open_short(it, list);
                } else {
                    self.open_video(it);
                }
            }
            GridAction::OpenInSecondTab(it) => {
                self.open_video_in_second_tab(ctx, it);
            }
            GridAction::OpenChannel { channel_id, name } => self.open_channel(channel_id, name),
            GridAction::PlayNext(it) => {
                let title = it.title.clone();
                let is_active_tab_watch = self.watch.is_some()
                    || !self.bg_player_tabs.iter().any(|b| b.watch.is_some());
                let q = self.target_queue_mut();
                q.retain(|x| x.id != it.id);
                q.insert(0, it);
                if is_active_tab_watch {
                    self.persist_queue();
                }
                self.toast(format!("Playing next: {title}"));
            }
            GridAction::AddQueue(it) => {
                let title = it.title.clone();
                let is_active_tab_watch = self.watch.is_some()
                    || !self.bg_player_tabs.iter().any(|b| b.watch.is_some());
                let q = self.target_queue_mut();
                if !q.iter().any(|x| x.id == it.id) {
                    q.push(it);
                    if is_active_tab_watch {
                        self.persist_queue();
                    }
                    self.toast(format!("Queued: {title}"));
                } else {
                    self.toast("Already in Queue");
                }
            }
            GridAction::ToggleWatchLater(it) => {
                let is_saved = self.saved.iter().any(|x| x.id == it.id);
                if self.signed_in {
                    let _ = self.backend.tx.send(Request::SetWatchLater {
                        video_id: it.id.clone(),
                        add: !is_saved,
                    });
                }
                if is_saved {
                    self.saved.retain(|x| x.id != it.id);
                    self.toast("Removed from Watch Later");
                } else {
                    self.saved.insert(0, it);
                    self.toast("Saved to Watch Later");
                }
            }
            GridAction::ToggleReminder(it) => {
                if !self.signed_in {
                    self.toast("Sign in with Google to set reminders");
                    return;
                }
                let add = !it.reminder_set;
                let params = if add {
                    it.reminder_add_params.clone()
                } else {
                    it.reminder_remove_params.clone()
                };
                self.set_upcoming_reminder_flag(&it.id, add);
                let _ = self.backend.tx.send(Request::SetUpcomingReminder {
                    video_id: it.id,
                    params,
                    add,
                });
                self.toast(if add {
                    "Notification on — we'll notify you when it starts"
                } else {
                    "Reminder turned off"
                });
            }
            GridAction::OpenPlaylistPicker(it) => {
                self.open_playlist_picker(it);
            }
            GridAction::Download { item, audio_only } => {
                let dur = crate::ytdlp::parse_duration_text_secs(&item.duration_text);
                self.open_download_modal(item.id, item.title, audio_only, dur);
            }
            GridAction::CopyUrl(id) => {
                ctx.copy_text(format!("https://www.youtube.com/watch?v={id}"));
                self.toast("Copied YouTube link");
            }
            GridAction::NotInterested(it) => {
                self.home_items.retain(|x| x.id != it.id);
                self.subs_items.retain(|x| x.id != it.id);
                self.search_items.retain(|x| x.id != it.id);
                self.trending_items.retain(|x| x.id != it.id);
                self.shorts_items.retain(|x| x.id != it.id);
                self.related_base.retain(|x| x.id != it.id);
                if let Some(w) = &mut self.watch {
                    w.related.retain(|x| x.id != it.id);
                }
                if self.signed_in {
                    if let Some(tok) = it.not_interested_token {
                        let _ = self
                            .backend
                            .tx
                            .send(Request::SendFeedFeedback { feedback_token: tok });
                    }
                }
                self.toast("Video removed — marked as Not interested");
            }
            GridAction::DontRecommendChannel(it) => {
                let target_cid = it.channel_id.as_deref();
                let target_name = it.channel.trim();
                let matches_channel = |v: &VideoItem| -> bool {
                    if let Some(cid) = target_cid {
                        if v.channel_id.as_deref() == Some(cid) {
                            return true;
                        }
                    }
                    !target_name.is_empty() && v.channel.eq_ignore_ascii_case(target_name)
                };
                self.home_items.retain(|x| !matches_channel(x));
                self.subs_items.retain(|x| !matches_channel(x));
                self.search_items.retain(|x| !matches_channel(x));
                self.trending_items.retain(|x| !matches_channel(x));
                self.shorts_items.retain(|x| !matches_channel(x));
                self.related_base.retain(|x| !matches_channel(x));
                if let Some(w) = &mut self.watch {
                    w.related.retain(|x| !matches_channel(x));
                }
                if self.signed_in {
                    if let Some(tok) = it.dont_recommend_channel_token {
                        let _ = self
                            .backend
                            .tx
                            .send(Request::SendFeedFeedback { feedback_token: tok });
                    }
                }
                if !target_name.is_empty() {
                    self.toast(format!("Won't recommend {target_name}"));
                } else {
                    self.toast("Won't recommend this channel");
                }
            }
            GridAction::BlockChannel(it) => {
                if let Some(entry) = BlockedChannel::from_video(&it) {
                    self.block_channel_entry(entry);
                } else {
                    self.toast("Channel metadata unavailable for blocking");
                }
            }
            GridAction::RemoveFromHistory(it) => {
                self.history.retain(|x| x.id != it.id);
                self.remote_history.retain(|x| x.id != it.id);
                self.resume_positions.remove(&it.id);
                if self.last_watched.as_ref().is_some_and(|lw| lw.id == it.id) {
                    self.clear_last_watched();
                }
                if self.signed_in && self.sync_history {
                    if let Some(tok) = self.history_feedback_tokens.remove(&it.id) {
                        let _ = self.backend.tx.send(Request::RemoveFromHistory {
                            feedback_token: tok,
                        });
                    } else {
                        self.toast("Removed from local view");
                    }
                } else {
                    self.toast("Removed from Watch History");
                }
            }
            GridAction::RemoveFromPlaylist(it) => {
                self.remove_playlist_item(&it);
            }
            GridAction::LoadMore => load_more(self),
        }
    }

    pub(super) fn toggle_fullscreen(&mut self, ctx: &egui::Context) {
        self.fullscreen = !self.fullscreen;
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.fullscreen));
    }

    pub(super) fn has_live_chat(&self) -> bool {
        self.watch.as_ref().is_some_and(|w| {
            w.live_chat_token.is_some()
                || self.live_chat_token.is_some()
                || !self.live_chat.is_empty()
        })
    }

    pub(super) fn is_live_chat_visible(&self) -> bool {
        if self.page != Page::Watch || !self.has_live_chat() {
            return false;
        }
        if self.fullscreen {
            self.fullscreen_live_chat_open
        } else {
            self.right_tab == RightTab::LiveChat
        }
    }

    pub(super) fn set_fullscreen_live_chat_open(&mut self, open: bool) {
        self.fullscreen_live_chat_open = open;
        if open {
            if self.live_chat_token.is_some() && self.live_chat_next_poll.is_none() {
                self.live_chat_next_poll = Some(Instant::now());
            }
        } else {
            self.live_chat_view_menu_open = false;
            self.live_chat_emote_picker_open = false;
        }
    }

    pub(super) fn toggle_fullscreen_live_chat(&mut self) {
        self.set_fullscreen_live_chat_open(!self.fullscreen_live_chat_open);
    }

    pub(super) fn set_app_logo(&mut self, ctx: &egui::Context, logo: AppLogo) {
        if self.app_logo == logo {
            return;
        }
        self.app_logo = logo;
        ctx.send_viewport_cmd(ViewportCommand::Icon(Some(std::sync::Arc::new(
            theme::generate_app_icon_for(logo),
        ))));
    }

    fn current_nav_entry(&self) -> NavEntry {
        match self.page {
            Page::Home => NavEntry::Home,
            Page::Shorts => NavEntry::Shorts,
            Page::Subscriptions => NavEntry::Subscriptions,
            Page::AllSubscriptions => NavEntry::AllSubscriptions,
            Page::Trending => NavEntry::Trending,
            Page::Playlists => NavEntry::Playlists,
            Page::Playlist => NavEntry::Playlist {
                browse_id: self.active_playlist_id.clone().unwrap_or_default(),
                title: self.active_playlist_title.clone(),
            },
            Page::Channel => NavEntry::Channel {
                channel_id: self.channel_id.clone().unwrap_or_default(),
                name: self.channel_name.clone(),
            },
            Page::Search => NavEntry::Search {
                query: self.active_query.clone(),
            },
            Page::Watch => NavEntry::Watch {
                video_id: self
                    .active_watch_id
                    .clone()
                    .or_else(|| self.watch.as_ref().map(|w| w.id.clone()))
                    .unwrap_or_default(),
            },
            Page::History => NavEntry::History,
            Page::Saved => NavEntry::Saved,
            Page::Downloads => NavEntry::Downloads,
            Page::Settings => NavEntry::Settings,
        }
    }

    fn apply_nav_entry(&mut self, entry: NavEntry) {
        match entry {
            NavEntry::Home => {
                self.page = Page::Home;
                if self.home_items.is_empty() && !self.home_loading {
                    self.home_loading = true;
                    let _ = self.backend.tx.send(Request::LoadHome {
                        requested_chip: None,
                        params: None,
                        continuation: None,
                        append: false,
                        auth_epoch: self.backend.auth_epoch(),
                    });
                }
            }
            NavEntry::Shorts => {
                self.open_shorts_page();
            }
            NavEntry::Subscriptions => {
                self.page = Page::Subscriptions;
                if self.signed_in && self.subs_items.is_empty() && !self.subs_loading {
                    self.subs_loading = true;
                    let _ = self
                        .backend
                        .tx
                        .send(Request::LoadSubscriptions { continuation: None });
                }
            }
            NavEntry::AllSubscriptions => {
                self.open_all_subscriptions_page();
            }
            NavEntry::Trending => {
                self.page = Page::Trending;
                if self.trending_items.is_empty() && !self.trending_loading {
                    self.trending_loading = true;
                    let _ = self.backend.tx.send(Request::LoadExplore {
                        category: self.explore_category,
                    });
                }
            }
            NavEntry::Playlists => {
                self.page = Page::Playlists;
            }
            NavEntry::Playlist { browse_id, title } => {
                if self.active_playlist_id.as_deref() == Some(browse_id.as_str())
                    && !self.playlist_items.is_empty()
                {
                    self.page = Page::Playlist;
                } else if !browse_id.is_empty() {
                    self.open_playlist(browse_id, title);
                }
            }
            NavEntry::Channel { channel_id, name } => {
                if self.channel_id.as_deref() == Some(channel_id.as_str())
                    && !self.channel_items.is_empty()
                {
                    self.page = Page::Channel;
                } else if !channel_id.is_empty() {
                    self.open_channel(channel_id, name);
                }
            }
            NavEntry::Search { query } => {
                if self.active_query == query
                    && (!self.search_items.is_empty() || !self.search_channels.is_empty())
                {
                    self.page = Page::Search;
                } else if !query.is_empty() {
                    self.search_input = query.clone();
                    self.active_query = query.clone();
                    self.page = Page::Search;
                    self.search_channels.clear();
                    self.search_items.clear();
                    self.search_continuation = None;
                    self.search_loading = true;
                    let _ = self.backend.tx.send(Request::Search {
                        query,
                        params: innertube::encode_search_params(self.search_filter),
                        continuation: None,
                        incognito: self.incognito_mode,
                    });
                }
            }
            NavEntry::Watch { video_id } => {
                if self.watch.as_ref().is_some_and(|w| w.id == video_id)
                    && self.active_watch_id.as_deref() == Some(video_id.as_str())
                {
                    self.page = Page::Watch;
                    self.watch_scrolled_into_pip = false;
                    self.scroll_watch_to_top = true;
                } else if let Some(idx) = self.queue_history.iter().rposition(|v| v.id == video_id) {
                    self.play_from_queue_history(idx);
                } else if let Some(idx) = self.queue.iter().position(|v| v.id == video_id) {
                    if let Some(item) = self.advance_queue_at(idx) {
                        self.open_video(item);
                    }
                } else if !video_id.is_empty() && !video_id.starts_with("local:") {
                    self.open_video_id(&video_id);
                } else if self.watch.is_some() {
                    self.page = Page::Watch;
                }
            }
            NavEntry::History => {
                self.page = Page::History;
                if self.signed_in && self.sync_history && !self.remote_history_loading {
                    self.remote_history_loading = true;
                    let query = (!self.history_search_active.trim().is_empty())
                        .then(|| self.history_search_active.trim().to_owned());
                    let _ = self.backend.tx.send(Request::LoadHistory {
                        query,
                        continuation: None,
                    });
                }
            }
            NavEntry::Saved => self.page = Page::Saved,
            NavEntry::Downloads => self.page = Page::Downloads,
            NavEntry::Settings => self.page = Page::Settings,
        }
    }

    pub(super) fn nav_go_back(&mut self) {
        if let Some(target) = self.nav_back.pop() {
            let cur = self.current_nav_entry();
            self.nav_forward.push(cur);
            self.nav_applying = true;
            self.apply_nav_entry(target);
        } else if self.page == Page::Watch || self.page == Page::Shorts {
            self.page = self.prev_page;
        }
    }

    pub(super) fn nav_go_forward(&mut self) {
        if let Some(target) = self.nav_forward.pop() {
            let cur = self.current_nav_entry();
            self.nav_back.push(cur);
            self.nav_applying = true;
            self.apply_nav_entry(target);
        }
    }

    fn record_nav_transition(&mut self) {
        let cur = self.current_nav_entry();
        if cur != self.last_nav {
            if !self.nav_applying {
                if self.nav_back.len() >= 50 {
                    self.nav_back.remove(0);
                }
                self.nav_back.push(self.last_nav.clone());
                self.nav_forward.clear();
            }
            if self.page != Page::Channel && !self.post_comments.is_empty() {
                self.post_comments.clear();
            }
            self.last_nav = cur;
            crate::images::notify_page_navigated();
            self.egui_ctx
                .request_repaint_after(Duration::from_millis(1300));
        }
        self.nav_applying = false;
    }

    pub(super) fn maybe_check_dropboard(&mut self, force: bool) {
        let due = force
            || self
                .dropboard_last_check
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(5));
        if due {
            self.dropboard_last_check = Some(Instant::now());
            let _ = self.backend.tx.send(Request::CheckDropBoard);
        }
    }

    pub(super) fn capture_current_page_screenshot(&mut self) {
        if self.page == Page::Shorts && !self.shorts_grid_view {
            let mut slot = Box::new(PlayerSlot::new(1.0));
            std::mem::swap(&mut self.shorts_slot, &mut slot);
            self.swap_active_with(&mut slot);
            self.capture_video_screenshot();
            self.swap_active_with(&mut slot);
            std::mem::swap(&mut self.shorts_slot, &mut slot);
        } else {
            self.capture_video_screenshot();
        }
    }

    pub(super) fn capture_video_screenshot(&mut self) {
        let Some(mpv) = &self.mpv else {
            self.toast("No active video player");
            return;
        };
        let title = match &self.watch {
            Some(w) if self.playback.time_pos > 0.5 => {
                format!("{} @ {}", w.title, format_duration(self.playback.time_pos))
            }
            Some(w) => w.title.clone(),
            None => "YouTube Screenshot".to_owned(),
        };
        match mpv.start_screenshot_to_file(&self.backend.data_dir) {
            Ok(temp_path) => {
                let _ = self.backend.tx.send(Request::ProcessScreenshot {
                    temp_path,
                    title,
                    save_path: None,
                });
            }
            Err(e) => {
                self.toast(format!("Screenshot failed: {e:#}"));
            }
        }
    }

    pub(super) fn save_video_snapshot_file(&mut self) {
        let Some(mpv) = &self.mpv else {
            self.toast("No active video player");
            return;
        };
        let dir = self.effective_download_dir();
        let base_title = self
            .watch
            .as_ref()
            .map(|w| w.title.as_str())
            .unwrap_or("youtube_snapshot");
        let clean = sanitize_filename(base_title);
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let out_path = dir.join(format!("{clean}_{stamp}.png"));
        match mpv.start_screenshot_to_file(&self.backend.data_dir) {
            Ok(temp_path) => {
                let _ = self.backend.tx.send(Request::ProcessScreenshot {
                    temp_path,
                    title: String::new(),
                    save_path: Some(out_path),
                });
            }
            Err(e) => self.toast(format!("Snapshot failed: {e:#}")),
        }
    }

    pub(super) fn playing_video_id_for_accent(&self) -> Option<&str> {
        if self.page == Page::Shorts {
            self.shorts_slot
                .watch
                .as_ref()
                .map(|w| w.id.as_str())
                .filter(|id| !id.is_empty() && !id.starts_with("local:"))
        } else {
            self.watch
                .as_ref()
                .map(|w| w.id.as_str())
                .filter(|id| !id.is_empty() && !id.starts_with("local:"))
                .or_else(|| {
                    self.bg_player_tabs
                        .iter()
                        .filter_map(|b| b.watch.as_ref())
                        .map(|w| w.id.as_str())
                        .find(|id| !id.is_empty() && !id.starts_with("local:"))
                })
        }
    }

    pub(super) fn effective_accent_pair(&self) -> ([u8; 3], [u8; 3]) {
        if self.accent_from_thumbnail {
            if let Some(vid) = self.playing_video_id_for_accent() {
                if let Some((k, d, l)) = &self.playing_accent {
                    if k == vid {
                        return (*d, *l);
                    }
                }
            }
        }
        self.accent_preset.rgb_pair(self.custom_accent_rgb)
    }

    pub(super) fn sync_theme_and_accent(&self, ctx: &egui::Context) {
        let thumb_override = self.accent_from_thumbnail
            && self.playing_video_id_for_accent().is_some_and(|vid| {
                self.playing_accent
                    .as_ref()
                    .is_some_and(|(k, ..)| k == vid)
            });
        let (acc_d, acc_l) = self.effective_accent_pair();
        theme::set_accent_pair(acc_d, acc_l);
        theme::set_seekbar_default_red(!thumb_override && self.accent_preset == AccentPreset::Default);
        theme::sync_active_theme(ctx, self.theme_mode);
    }

    fn sync_and_paint_ambient_backdrop(&mut self, ctx: &egui::Context, screen: egui::Rect) {
        let wants_ambient = self.ambient_mode != AmbientMode::Off && !self.fullscreen;
        let wants_thumb_accent = self.accent_from_thumbnail;
        let playing_id = self.playing_video_id_for_accent().map(str::to_owned);
        let target_id = if wants_ambient {
            playing_id.clone().or_else(|| {
                self.home_items
                    .iter()
                    .find(|it| !it.id.is_empty() && !it.id.starts_with("local:"))
                    .map(|it| it.id.as_str())
                    .map(str::to_owned)
            })
        } else if wants_thumb_accent {
            playing_id
        } else {
            None
        };
        if let Some(vid) = target_id {
            let need_request = self.ambient_requested_key.as_deref() != Some(vid.as_str())
                || (wants_ambient && !self.ambient_requested_with_tex);
            if need_request {
                self.ambient_requested_key = Some(vid.clone());
                self.ambient_requested_with_tex = wants_ambient;
                let _ = self.backend.tx.send(Request::LoadAmbientArt {
                    key: vid.clone(),
                    url: format!("https://i.ytimg.com/vi/{vid}/hqdefault.jpg"),
                    include_textures: wants_ambient,
                });
            }
        }

        let live_snap = if self.ambient_mode == AmbientMode::VideoAmbilight
            && !self.fullscreen
            && self.page == Page::Watch
            && self.watch.is_some()
            && !self.audio_only_mode
        {
            self.mpv.as_ref().and_then(|m| m.live_ambient_snapshot())
        } else {
            None
        };
        if let Some(snap) = &live_snap {
            if self.live_amb_tex.is_none() || snap.generation != self.live_amb_gen {
                let mut rgb = Vec::with_capacity(AMB_GRID_W * AMB_GRID_H * 3);
                for px in snap.grid {
                    rgb.extend_from_slice(&px);
                }
                let img = egui::ColorImage::from_rgb([AMB_GRID_W, AMB_GRID_H], &rgb);
                match &mut self.live_amb_tex {
                    Some(tex) => tex.set(img, egui::TextureOptions::LINEAR),
                    None => {
                        self.live_amb_tex = Some(ctx.load_texture(
                            "live_video_ambilight",
                            img,
                            egui::TextureOptions::LINEAR,
                        ));
                    }
                }
                self.live_amb_gen = snap.generation;
            }
        }

        let acrylic = cfg!(windows)
            && self.window_material != WindowMaterial::None
            && !self.fullscreen
            && crate::win_shell::windows_backdrop_supported();
        let ambient =
            wants_ambient && (self.ambient_tex_soft.is_some() || live_snap.is_some());
        theme::set_backdrop_flags(acrylic, ambient);

        if !acrylic && !ambient {
            return;
        }

        let painter = ctx.layer_painter(egui::LayerId::background());
        if acrylic {
            // Subtle wash so Windows 11 Acrylic/Mica stays readable with crisp contrast
            let wash = if theme::is_dark() {
                Color32::from_rgba_unmultiplied(12, 12, 16, 86)
            } else {
                Color32::from_rgba_unmultiplied(248, 249, 252, 40)
            };
            painter.rect_filled(screen, 0.0, wash);
        } else {
            painter.rect_filled(screen, 0.0, theme::bg());
        }

        if ambient {
            let light_scale = if theme::is_dark() { 1.0 } else { 0.68 };
            let strength = self.ambient_opacity.clamp(0.05, 0.70) * light_scale;
            let fade = self
                .ambient_changed_at
                .map_or(1.0, |at| (at.elapsed().as_secs_f32() / 0.8).clamp(0.0, 1.0));
            let animated_watch =
                self.page == Page::Watch && self.ambient_glow && !self.playback.paused;
            let t = if animated_watch {
                ctx.input(|i| i.time) as f32
            } else {
                0.0
            };
            if fade < 1.0 {
                ctx.request_repaint_after(Duration::from_millis(33));
            } else {
                self.ambient_prev_soft = None;
                // Video playback already wakes egui via libmpv; avoid continuous 90ms idle repaints
                // when paused or browsing feeds. Only animate SoftBlur gently in Audio-Only Watch.
                if animated_watch && self.audio_only_mode && self.ambient_mode == AmbientMode::SoftBlur {
                    ctx.request_repaint_after(Duration::from_millis(100));
                }
            }
            let drift_u = (t * 0.16).sin() * 0.025;
            let drift_v = (t * 0.12).cos() * 0.025;
            let full_uv = egui::Rect::from_min_max(
                egui::pos2(0.08 + drift_u, 0.08 + drift_v),
                egui::pos2(0.92 + drift_u, 0.92 + drift_v),
            );
            let pulse = 0.92 + 0.08 * (t * 0.45).sin();
            match self.ambient_mode {
                AmbientMode::VideoAmbilight => {
                    if live_snap.is_some() {
                        if let Some(tex) = &self.live_amb_tex {
                            let uv = egui::Rect::from_min_max(
                                egui::pos2(0.04, 0.04),
                                egui::pos2(0.96, 0.96),
                            );
                            painter.image(
                                tex.id(),
                                screen,
                                uv,
                                Color32::WHITE.gamma_multiply((strength * 0.92).clamp(0.08, 0.78)),
                            );
                        }
                    } else if let Some((_, tex)) = &self.ambient_tex_soft {
                        painter.image(
                            tex.id(),
                            screen,
                            full_uv,
                            Color32::WHITE.gamma_multiply(strength * 0.72 * pulse * fade),
                        );
                    }
                }
                AmbientMode::SoftBlur => {
                    if let Some(prev) = &self.ambient_prev_soft {
                        if fade < 1.0 {
                            painter.image(
                                prev.id(),
                                screen,
                                full_uv,
                                Color32::WHITE.gamma_multiply(strength * 0.72 * pulse * (1.0 - fade)),
                            );
                        }
                    }
                    if let Some((_, tex)) = &self.ambient_tex_soft {
                        painter.image(
                            tex.id(),
                            screen,
                            full_uv,
                            Color32::WHITE.gamma_multiply(strength * 0.72 * pulse * fade),
                        );
                    }
                }
                AmbientMode::TiledBlur => {
                    if let Some((_, tex)) = &self.ambient_tex_tiled {
                        let tile_px = 560.0_f32;
                        let u_span = (screen.width() / tile_px).max(1.0);
                        let v_span = (screen.height() / tile_px).max(1.0);
                        let tiled_uv = egui::Rect::from_min_max(
                            egui::pos2(0.0, 0.0),
                            egui::pos2(u_span, v_span),
                        );
                        painter.image(
                            tex.id(),
                            screen,
                            tiled_uv,
                            Color32::WHITE.gamma_multiply(strength * 0.86 * fade),
                        );
                    }
                }
                AmbientMode::Off => {}
            }
            let mut scrim = egui::Mesh::default();
            let (top_col, mid_col, bot_col) = if theme::is_dark() {
                if acrylic {
                    (
                        Color32::from_black_alpha(36),
                        Color32::from_black_alpha(64),
                        Color32::from_black_alpha(110),
                    )
                } else {
                    (
                        Color32::from_rgba_unmultiplied(15, 15, 15, 68),
                        Color32::from_rgba_unmultiplied(15, 15, 15, 150),
                        Color32::from_rgba_unmultiplied(15, 15, 15, 228),
                    )
                }
            } else if acrylic {
                (
                    Color32::from_rgba_unmultiplied(255, 255, 255, 24),
                    Color32::from_rgba_unmultiplied(255, 255, 255, 44),
                    Color32::from_rgba_unmultiplied(255, 255, 255, 72),
                )
            } else {
                (
                    Color32::from_rgba_unmultiplied(255, 255, 255, 125),
                    Color32::from_rgba_unmultiplied(255, 255, 255, 165),
                    Color32::from_rgba_unmultiplied(255, 255, 255, 205),
                )
            };
            let mid_y = screen.top() + screen.height() * 0.48;
            scrim.colored_vertex(screen.left_top(), top_col);
            scrim.colored_vertex(screen.right_top(), top_col);
            scrim.colored_vertex(egui::pos2(screen.left(), mid_y), mid_col);
            scrim.colored_vertex(egui::pos2(screen.right(), mid_y), mid_col);
            scrim.colored_vertex(screen.left_bottom(), bot_col);
            scrim.colored_vertex(screen.right_bottom(), bot_col);
            scrim.add_triangle(0, 1, 2);
            scrim.add_triangle(1, 3, 2);
            scrim.add_triangle(2, 3, 4);
            scrim.add_triangle(3, 5, 4);
            painter.add(egui::Shape::mesh(scrim));
        }
    }
}

pub(super) fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
                || c.is_control()
            {
                '_'
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        "youtube_export".to_owned()
    } else {
        trimmed.chars().take(80).collect()
    }
}

impl eframe::App for YtApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        if self.win_pip_mode {
            return [0.0, 0.0, 0.0, 1.0];
        }
        if cfg!(windows)
            && self.window_material != WindowMaterial::None
            && !self.fullscreen
            && crate::win_shell::windows_backdrop_supported()
        {
            return [0.0, 0.0, 0.0, 0.0];
        }
        if theme::is_dark() {
            [15.0 / 255.0, 15.0 / 255.0, 15.0 / 255.0, 1.0]
        } else {
            [1.0, 1.0, 1.0, 1.0]
        }
    }
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.persist_queue();
        storage.set_string("volume", format!("{:.1}", self.volume));
        storage.set_string(
            "sponsorblock",
            if self.sponsorblock_enabled { "1" } else { "0" }.into(),
        );
        if let Ok(sbr) = serde_json::to_string(&self.sponsorblock_rules) {
            storage.set_string("sb_rules", sbr);
        }
        storage.set_string(
            "sb_skip_bg",
            if self.sponsorblock_skip_bg { "1" } else { "0" }.into(),
        );
        storage.set_string(
            "sb_show_undo",
            if self.sponsorblock_show_undo { "1" } else { "0" }.into(),
        );
        if let Ok(wl) = serde_json::to_string(&self.sponsorblock_whitelist) {
            storage.set_string("sb_whitelist", wl);
        }
        storage.set_string(
            "dearrow",
            if self.dearrow_enabled { "1" } else { "0" }.into(),
        );
        storage.set_string(
            "dearrow_titles",
            if self.dearrow_titles { "1" } else { "0" }.into(),
        );
        storage.set_string(
            "dearrow_thumbnails",
            if self.dearrow_thumbnails { "1" } else { "0" }.into(),
        );
        storage.set_string(
            "dearrow_feed_cards",
            if self.dearrow_feed_cards { "1" } else { "0" }.into(),
        );
        storage.set_string(
            "ryd",
            if self.ryd_enabled { "1" } else { "0" }.into(),
        );
        storage.set_string(
            "sync_history",
            if self.sync_history { "1" } else { "0" }.into(),
        );
        storage.set_string(
            "autoplay",
            if self.autoplay_next { "1" } else { "0" }.into(),
        );
        storage.set_string(
            "default_audio_only",
            if self.default_audio_only { "1" } else { "0" }.into(),
        );
        storage.set_string(
            "auto_resume_on_start",
            if self.auto_resume_on_start { "1" } else { "0" }.into(),
        );
        storage.set_string(
            "theater_mode",
            if self.theater_mode { "1" } else { "0" }.into(),
        );
        storage.set_string(
            "fullscreen_live_chat",
            if self.fullscreen_live_chat_open { "1" } else { "0" }.into(),
        );
        storage.set_string("up_next_mode", self.up_next_mode.key().into());
        storage.set_string(
            "always_on_top",
            if self.always_on_top { "1" } else { "0" }.into(),
        );
        storage.set_string(
            "close_to_tray",
            if self.close_to_tray { "1" } else { "0" }.into(),
        );
        storage.set_string(
            "minimize_to_tray",
            if self.minimize_to_tray { "1" } else { "0" }.into(),
        );
        storage.set_string(
            "ambient_glow",
            if self.ambient_glow { "1" } else { "0" }.into(),
        );
        storage.set_string(
            "audio_spectrum_enabled",
            if self.audio_spectrum_enabled { "1" } else { "0" }.into(),
        );
        storage.set_string(
            "audio_spectrum_theme",
            self.audio_spectrum_theme.key().into(),
        );
        storage.set_string("shorts_feed_mode", self.shorts_feed_mode.key().into());
        storage.set_string(
            "show_topbar_account_name",
            if self.show_topbar_account_name { "1" } else { "0" }.into(),
        );
        storage.set_string(
            "account_signed_in",
            if self.signed_in { "1" } else { "0" }.into(),
        );
        storage.set_string(
            "account_name",
            if self.signed_in {
                self.account_name.clone().unwrap_or_default()
            } else {
                String::new()
            },
        );
        storage.set_string(
            "account_avatar",
            if self.signed_in {
                self.account_avatar.clone().unwrap_or_default()
            } else {
                String::new()
            },
        );
        storage.set_string(
            "account_channel_id",
            if self.signed_in {
                self.account_channel_id.clone().unwrap_or_default()
            } else {
                String::new()
            },
        );
        let pt = match self.po_token_mode {
            PoTokenMode::Auto => "auto",
            PoTokenMode::On => "on",
            PoTokenMode::Off => "off",
        };
        storage.set_string("po_token_mode", pt.into());
        storage.set_string("language", self.language.clone());
        storage.set_string("youtube_location", self.youtube_location.clone());
        storage.set_string("theme_mode", self.theme_mode.key().into());
        storage.set_string("accent_preset", self.accent_preset.key().into());
        storage.set_string("custom_accent", format_hex_rgb(self.custom_accent_rgb));
        storage.set_string(
            "accent_from_thumbnail",
            if self.accent_from_thumbnail { "1" } else { "0" }.into(),
        );
        storage.set_string("app_logo", self.app_logo.key().into());
        storage.set_string(
            "show_topbar_brand_text",
            if self.show_topbar_brand_text { "1" } else { "0" }.into(),
        );
        storage.set_string("window_material", self.window_material.key().into());
        if let Ok(mode) = serde_json::to_string(&self.tab_glow) {
            storage.set_string("tab_lighting", mode);
        }
        if let Ok(json) = serde_json::to_string(&self.tab_effect) {
            storage.set_string("tab_effect", json);
        }
        storage.set_string("ambient_mode", self.ambient_mode.key().into());
        storage.set_string("ambient_opacity", format!("{:.2}", self.ambient_opacity));
        storage.set_string("sub_font_size", self.sub_font_size.to_string());
        storage.set_string("sub_bg_opacity", format!("{:.2}", self.sub_bg_opacity));
        storage.set_string("sub_color", self.sub_color.key().into());
        storage.set_string("sec_sub_font_size", self.sec_sub_font_size.to_string());
        storage.set_string("sec_sub_bg_opacity", format!("{:.2}", self.sec_sub_bg_opacity));
        storage.set_string("sec_sub_color", self.sec_sub_color.key().into());
        storage.set_string("audio_device", self.audio_device.clone());
        storage.set_string(
            "loudnorm_enabled",
            if self.loudnorm_enabled { "1" } else { "0" }.into(),
        );
        if let Ok(json) = serde_json::to_string(&self.bookmarks) {
            storage.set_string("video_bookmarks", json);
        }
        if let Ok(json) = serde_json::to_string(&self.audio_tuning) {
            storage.set_string("audio_tuning", json);
        }
        storage.set_string("eq_preset", self.eq_preset.key().into());
        if let Ok(sc) = serde_json::to_string(&self.shortcuts) {
            storage.set_string("shortcuts", sc);
        }
        storage.set_string(
            "sidebar",
            if self.sidebar_expanded { "1" } else { "0" }.into(),
        );
        storage.set_string("sidebar_width", format!("{:.0}", self.sidebar_width));
        storage.set_string(
            "subs_list_open",
            if self.subs_list_open { "1" } else { "0" }.into(),
        );
        storage.set_string(
            "you_section_open",
            if self.you_section_open { "1" } else { "0" }.into(),
        );
        storage.set_string("video_renderer", self.renderer.label().into());
        storage.set_string("preferred_codec", self.preferred_codec.label().into());
        storage.set_string("shared_renderer_auto", if self.renderer.shared(self.hwdec_mode) { "1" } else { "0" }.into());
        storage.set_string("hwdec", self.hwdec_mode.mpv_value().into());
        storage.set_string("download_dir", self.download_dir.clone());
        let q = match self.preferred_quality {
            PreferredQuality::Best4K => "4k",
            PreferredQuality::P1440 => "1440",
            PreferredQuality::P1080 => "1080",
            PreferredQuality::P720 => "720",
            PreferredQuality::P480 => "480",
            PreferredQuality::P360 => "360",
        };
        storage.set_string("quality", q.into());
        storage.set_string("quality_mode", self.quality_mode.key().into());
        storage.set_string(
            "hover_preview_quality",
            self.hover_preview_quality.key().into(),
        );
        storage.set_string(
            "hover_preview_muted",
            if self.hover_preview_muted { "1" } else { "0" }.into(),
        );
        if let Ok(h) = serde_json::to_string(&self.history) {
            storage.set_string("history", h);
        }
        if let Ok(s) = serde_json::to_string(&self.saved) {
            storage.set_string("saved", s);
        }
        if let Ok(r) = serde_json::to_string(&self.resume_positions) {
            storage.set_string("resume_positions", r);
        }
        if let Ok(sh) = serde_json::to_string(&self.search_history) {
            storage.set_string("search_history", sh);
        }
        let (st_mode, st_until) =
            encode_sleep_timer(&self.sleep_timer, Instant::now(), unix_now_secs());
        storage.set_string("sleep_timer_mode", st_mode.into());
        storage.set_string("sleep_timer_until_unix", st_until);
        storage.set_string(
            "sleep_fade_enabled",
            if self.sleep_fade_enabled { "1" } else { "0" }.into(),
        );
        if let Ok(ac) = serde_json::to_string(&self.autocut_config) {
            storage.set_string("autocut_config", ac);
        }
        if let Ok(aic) = serde_json::to_string(&self.ai_cut_config.without_secrets()) {
            storage.set_string("ai_cut_config", aic);
        }
        if let Ok(stc) = serde_json::to_string(&self.stt_config) {
            storage.set_string("stt_config", stc);
        }
        storage.set_string(
            "show_ai_seekbar_parts",
            if self.show_ai_seekbar_parts { "1" } else { "0" }.into(),
        );
        crate::ai_cut::save_private_keys(&self.backend.data_dir, &self.ai_cut_config);
        if let Some((px, py)) = self.win_pip_last_pos {
            storage.set_string("win_pip_pos", format!("{px},{py}"));
        }
        if let Some([pw, ph]) = self.win_pip_last_size {
            storage.set_string("win_pip_size", format!("{pw:.1},{ph:.1}"));
        }
        storage.set_string(
            "hide_shorts",
            if self.hide_shorts { "1" } else { "0" }.into(),
        );
        if let Ok(tf) = serde_json::to_string(&self.title_filter_keywords) {
            storage.set_string("title_filter_keywords", tf);
        }
        if let Ok(bc) = serde_json::to_string(&self.blocked_channels) {
            storage.set_string("blocked_channels", bc);
        }
        if let Ok(cg) = serde_json::to_string(&self.channel_groups) {
            storage.set_string("channel_groups", cg);
        }
        storage.set_string(
            "sign_out_save_account",
            if self.sign_out_save_account { "1" } else { "0" }.into(),
        );
        storage.set_string(
            "check_updates_on_startup",
            if self.check_updates_on_startup { "1" } else { "0" }.into(),
        );
        storage.set_string(
            "skipped_update_version",
            self.skipped_update_version.clone(),
        );
    }

    fn on_exit(&mut self, gl: Option<&glow::Context>) {
        if self.install_update_on_exit {
            if let Some(path) = &self.update_downloaded_path {
                let _ = crate::updater::install_downloaded_update_on_exit(path);
            }
        }
        self.flush_last_watched_inner(true);
        self.persist_queue();
        // The replacement process may read queue.json as soon as run_native returns.
        flush_persist_writes();
        self.backend.cursor.stop();
        if let Some(mpv) = &self.mpv {
            mpv.destroy_gl(gl);
        }
        for bg in &self.bg_player_tabs {
            if let Some(mpv) = &bg.mpv {
                mpv.destroy_gl(gl);
            }
        }
        if let Some(mpv) = &self.shorts_slot.mpv {
            mpv.destroy_gl(gl);
        }
        if let Some(mpv) = &self.hover_preview_mpv {
            mpv.destroy_gl(gl);
        }
        if let Ok(mut q) = self.retired_mpv.lock() {
            for mpv in q.drain(..) {
                mpv.destroy_gl(gl);
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if !self.logo_icon_synced {
            self.logo_icon_synced = true;
            if self.app_logo != AppLogo::default() {
                ui.ctx().send_viewport_cmd(ViewportCommand::Icon(Some(
                    std::sync::Arc::new(theme::generate_app_icon_for(self.app_logo)),
                )));
            }
        }
        let active_vid = if self.page == Page::Shorts {
            self.shorts_slot.active_watch_id.as_deref().unwrap_or("-")
        } else {
            self.active_watch_id.as_deref().unwrap_or("-")
        };
        let frame_ctx = format!(
            "page={:?} vid={} pip={} loading={}",
            self.page,
            active_vid,
            self.win_pip_mode,
            if self.page == Page::Shorts {
                self.shorts_slot.watch_loading
            } else {
                self.watch_loading
            }
        );
        let _frame_guard = crate::diag::UiFrameGuard::begin(&frame_ctx);

        let ctx = ui.ctx().clone();
        self.sync_theme_and_accent(&ctx);
        self.schedule_retired_mpv_gl_cleanup(&ctx);
        crate::diag::set_ui_phase(crate::diag::UiPhase::DrainBackend);
        self.drain_backend(&ctx);
        crate::diag::set_ui_phase(crate::diag::UiPhase::HandleInputAndShell);
        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::InputShortcuts);
        self.handle_shortcuts(&ctx);
        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::InputOsMedia);
        self.handle_os_media();
        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::InputWinShell);
        self.handle_win_shell(&ctx);
        crate::diag::set_ui_phase(crate::diag::UiPhase::PollPlayback);
        self.poll_playback_and_sponsorblock(&ctx);
        self.poll_network_recovery(&ctx);

        if self.win_pip_mode {
            crate::diag::set_ui_phase(crate::diag::UiPhase::DrawPage);
            crate::diag::set_ui_subphase(crate::diag::UiSubPhase::WinPip);
            theme::set_backdrop_flags(false, false);
            self.sync_win_pip_window(&ctx);
            if self.watch.is_none() {
                self.exit_win_pip(&ctx);
            } else {
                egui::CentralPanel::default()
                    .frame(
                        Frame::central_panel(ui.style())
                            .fill(Color32::BLACK)
                            .inner_margin(Margin::ZERO),
                    )
                    .show(ui, |ui| {
                        self.draw_win_pip_view(ui, &ctx);
                    });
                self.draw_toast_snackbar(&ctx);
                return;
            }
        }

        let screen = ui.max_rect();
        crate::diag::set_ui_phase(crate::diag::UiPhase::AmbientBackdrop);
        self.sync_and_paint_ambient_backdrop(&ctx, screen);

        crate::diag::set_ui_phase(crate::diag::UiPhase::DrawPage);
        let page_before_chrome = self.page;
        if !self.fullscreen {
            crate::diag::set_ui_subphase(crate::diag::UiSubPhase::TopBar);
            self.draw_top_bar(ui);
            crate::diag::set_ui_subphase(crate::diag::UiSubPhase::Sidebar);
            self.draw_sidebar(ui);
        }
        if self.page != page_before_chrome {
            let vid = if self.page == Page::Shorts {
                self.shorts_slot.active_watch_id.as_deref().unwrap_or("-")
            } else {
                self.active_watch_id.as_deref().unwrap_or("-")
            };
            let loading = if self.page == Page::Shorts {
                self.shorts_slot.watch_loading
            } else {
                self.watch_loading
            };
            crate::diag::set_ui_context(&format!(
                "page={:?} vid={} pip={} loading={}",
                self.page, vid, self.win_pip_mode, loading
            ));
        }
        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::PageContent);

        let central_margin = if self.fullscreen && self.page == Page::Watch {
            Margin::ZERO
        } else if self.page == Page::Watch {
            Margin {
                left: 6,
                right: 16,
                top: if self.tab_glow.enabled { watch::JOINED_TAB_GAP } else { 10 },
                bottom: 10,
            }
        } else {
            Margin {
                left: 12,
                right: 6,
                top: if self.join_home_tab() { watch::JOINED_TAB_GAP } else { 12 },
                bottom: 14,
            }
        };

        egui::CentralPanel::default()
            .frame(
                Frame::central_panel(ui.style())
                    .fill(theme::panel_bg())
                    .inner_margin(central_margin),
            )
            .show(ui, |ui| {
                if let Some(err) = self.last_error.clone() {
                    let can_reload_stream = (self.watch.is_some()
                        || self.active_watch_id.is_some())
                        && !Self::is_feed_only_error(&err);
                    // On Watch view the video player already shows an inline card over the player,
                    // so skip duplicating the same notice in a top banner.
                    let covered_by_player = can_reload_stream
                        && self.page == Page::Watch
                        && !self.watch_scrolled_into_pip
                        && self.watch.is_some();
                    // Access restrictions stay with the video, including in the mini player.
                    let restricted = self.video_access_notice().is_some();
                    if !covered_by_player && !restricted {
                        let info = classify_stream_notice(&err, self.net_online);
                        let (bg_fill, border_col, text_col, btn_fill, btn_text) = match info.kind {
                            StreamNoticeKind::Network | StreamNoticeKind::SessionExpired => (
                                Color32::from_rgb(33, 29, 24),
                                Color32::from_rgba_unmultiplied(245, 185, 90, 70),
                                Color32::from_rgb(245, 206, 140),
                                theme::text(),
                                Color32::from_rgb(15, 15, 15),
                            ),
                            StreamNoticeKind::Playback => (
                                Color32::from_rgb(40, 26, 28),
                                Color32::from_rgba_unmultiplied(235, 110, 110, 70),
                                Color32::from_rgb(245, 190, 190),
                                Color32::from_rgb(215, 72, 76),
                                Color32::WHITE,
                            ),
                        };
                        let banner_msg = format!("{} — {}", info.title, info.detail);
                        Frame::new()
                            .fill(bg_fill)
                            .stroke(egui::Stroke::new(1.0, border_col))
                            .corner_radius(10)
                            .inner_margin(Margin::symmetric(14, 10))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.colored_label(text_col, &banner_msg);
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.spacing_mut().item_spacing.x = 8.0;
                                        if banner_action_btn(
                                            ui,
                                            "Dismiss",
                                            Color32::from_rgba_unmultiplied(255, 255, 255, 22),
                                            theme::text(),
                                        )
                                        .clicked()
                                        {
                                            self.last_error = None;
                                            self.net_online = None;
                                            self.net_auto_reloaded = false;
                                        }
                                        if can_reload_stream {
                                            let reload_lbl = if info.kind == StreamNoticeKind::Network {
                                                "Retry"
                                            } else {
                                                "Reload"
                                            };
                                            if banner_action_btn(ui, reload_lbl, btn_fill, btn_text)
                                                .on_hover_text("Reload stream (F5)")
                                                .clicked()
                                            {
                                                self.reload_active_stream();
                                            }
                                            if info.kind == StreamNoticeKind::SessionExpired
                                                && !self.tv_auth_linked
                                                && !self.tv_link_pending
                                            {
                                                if banner_action_btn(
                                                    ui,
                                                    &format!("{}  Link TV Playback", theme::icon::RADIO),
                                                    theme::yt_blue(),
                                                    Color32::from_rgb(15, 15, 15),
                                                )
                                                .on_hover_text(
                                                    "One-time link via youtube.com/activate to bypass YouTube bot checks and slow yt-dlp fallback",
                                                )
                                                .clicked()
                                                {
                                                    self.tv_link_pending = true;
                                                    self.tv_link_error = None;
                                                    let _ = self.backend.tx.send(Request::StartTvLink);
                                                }
                                            }
                                        }
                                    });
                                });
                            });
                        ui.add_space(10.0);
                    }
                }

                let show_tv_watch_banner = !self.fullscreen
                    && !self.tv_auth_linked
                    && (self.tv_link_pending
                        || (self.page == Page::Watch
                            && (self.used_ytdlp || self.resolving_ytdlp)
                            && !self.tv_hint_dismissed));
                if show_tv_watch_banner {
                    Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(24, 34, 48, 235))
                        .stroke(egui::Stroke::new(
                            1.0,
                            theme::yt_blue().gamma_multiply(0.35),
                        ))
                        .corner_radius(10)
                        .inner_margin(Margin::symmetric(14, 9))
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                if self.tv_link_pending {
                                    ui.spinner();
                                    ui.label(
                                        egui::RichText::new(
                                            "Approve TV Playback in your browser at youtube.com/activate",
                                        )
                                        .font(theme::medium(12.5))
                                        .color(theme::text()),
                                    );
                                    let code_opt = self.tv_link_code.clone();
                                    let url_opt = self.tv_link_url.clone();
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.spacing_mut().item_spacing.x = 8.0;
                                        if banner_action_btn(
                                            ui,
                                            "Cancel",
                                            Color32::from_rgba_unmultiplied(255, 255, 255, 22),
                                            theme::text(),
                                        )
                                        .clicked()
                                        {
                                            self.tv_link_pending = false;
                                            self.tv_link_code = None;
                                            self.tv_link_url = None;
                                            let _ = self.backend.tx.send(Request::CancelTvLink);
                                        }
                                        if let Some(ref url) = url_opt {
                                            if banner_action_btn(
                                                ui,
                                                &format!("{}  Open page", theme::icon::LINK),
                                                theme::chip(),
                                                theme::text(),
                                            )
                                            .clicked()
                                            {
                                                ctx.open_url(egui::OpenUrl::new_tab(url.clone()));
                                            }
                                        }
                                        if let Some(ref code) = code_opt {
                                            if banner_action_btn(
                                                ui,
                                                &format!("{}  {code}", theme::icon::COPY),
                                                theme::yt_blue(),
                                                Color32::from_rgb(15, 15, 15),
                                            )
                                            .on_hover_text("Click to copy activation code")
                                            .clicked()
                                            {
                                                ctx.copy_text(code.clone());
                                                self.toast("Copied TV activation code");
                                            }
                                        }
                                    });
                                } else {
                                    theme::draw_icon(ui, theme::icon::RADIO, 15.0, theme::yt_blue());
                                    ui.label(
                                        egui::RichText::new(
                                            "Using slow yt-dlp fallback due to YouTube bot checks. Link TV Playback once for fast native loading.",
                                        )
                                        .font(theme::regular(12.5))
                                        .color(theme::text()),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.spacing_mut().item_spacing.x = 8.0;
                                        if banner_action_btn(
                                            ui,
                                            "Dismiss",
                                            Color32::from_rgba_unmultiplied(255, 255, 255, 22),
                                            theme::text(),
                                        )
                                        .clicked()
                                        {
                                            self.tv_hint_dismissed = true;
                                        }
                                        if banner_action_btn(
                                            ui,
                                            "Link TV Playback",
                                            theme::yt_blue(),
                                            Color32::from_rgb(15, 15, 15),
                                        )
                                        .clicked()
                                        {
                                            self.tv_link_pending = true;
                                            self.tv_link_error = None;
                                            let _ = self.backend.tx.send(Request::StartTvLink);
                                        }
                                    });
                                }
                            });
                        });
                    ui.add_space(10.0);
                }

                if !self.fullscreen
                    && self.page != Page::Watch
                    && (self.watch.is_some() || self.watch_loading || !self.bg_player_tabs.is_empty())
                {
                    if self.join_home_tab() {
                        // Match Watch's 6/16 insets without moving the feed below the tabs.
                        let mut strip = ui.available_rect_before_wrap();
                        strip.min.x -= 6.0;
                        strip.max.x -= 10.0;
                        let mut tabs = ui.new_child(egui::UiBuilder::new().max_rect(strip));
                        self.draw_player_tab_bar(&mut tabs, false);
                        ui.add_space(tabs.cursor().top() - ui.cursor().top());
                    } else {
                        self.draw_player_tab_bar(ui, false);
                    }
                }

                self.begin_dearrow_card_frame(&ctx);
                self.begin_hover_preview_frame(&ctx);
                match self.page {
                    Page::Home => {
                        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::PageHome);
                        self.draw_home_page(ui);
                    }
                    Page::Shorts => {
                        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::PageOther);
                        self.draw_shorts_page(ui);
                    }
                    Page::Subscriptions => {
                        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::PageOther);
                        self.draw_subscriptions_page(ui);
                    }
                    Page::AllSubscriptions => {
                        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::PageOther);
                        self.draw_all_subscriptions_page(ui);
                    }
                    Page::Trending => {
                        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::PageOther);
                        self.draw_explore_page(ui, &ctx);
                    }
                    Page::Playlists => {
                        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::PagePlaylists);
                        self.draw_playlists_library_page(ui, &ctx);
                    }
                    Page::Playlist => {
                        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::PagePlaylists);
                        self.draw_playlist_page(ui, &ctx);
                    }
                    Page::Channel => {
                        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::PageOther);
                        self.draw_channel_page(ui, &ctx);
                    }
                    Page::Search => {
                        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::PageOther);
                        self.draw_search_page(ui, &ctx);
                    }
                    Page::History => {
                        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::PageOther);
                        self.draw_history_page(ui, &ctx);
                    }
                    Page::Saved => {
                        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::PageOther);
                        let items = self.saved.clone();
                        if let Some(act) = draw_video_grid(
                            ui,
                            crate::i18n::t("nav.watch_later"),
                            &items,
                            false,
                            false,
                        ) {
                            self.handle_grid_action(&ctx, act, |_| {});
                        }
                    }
                    Page::Downloads => {
                        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::PageOther);
                        self.draw_downloads_page(ui);
                    }
                    Page::Settings => {
                        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::PageSettings);
                        self.draw_settings_page(ui);
                    }
                    Page::Watch => self.draw_watch_page(ui, &ctx),
                }
            });

        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::HoverPreview);
        self.end_hover_preview_frame(&ctx);
        self.end_dearrow_card_frame(&ctx);

        if self.page == Page::Watch && !self.watch_scrolled_into_pip {
            self.mini_player_dismissed = false;
        }
        let has_video_player = self.watch.is_some() || self.has_any_bg_watch();
        if !self.fullscreen
            && has_video_player
            && !self.mini_player_dismissed
            && self.page != Page::Shorts
            && (self.page != Page::Watch || self.watch_scrolled_into_pip)
        {
            crate::diag::set_ui_subphase(crate::diag::UiSubPhase::MiniPlayer);
            self.draw_mini_player(&ctx);
        }
        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::Modals);
        self.draw_playlist_picker_modal(&ctx);
        self.draw_download_modal(&ctx);
        self.draw_playlist_crud_modals(&ctx);
        self.draw_channel_group_modals(&ctx);
        self.draw_sign_out_modal(&ctx);
        self.draw_update_modals(&ctx);
        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::ToastAndNav);
        self.draw_toast_snackbar(&ctx);
        self.draw_access_toast(&ctx, has_video_player);
        self.record_nav_transition();
    }
}

impl YtApp {
    fn draw_sign_out_modal(&mut self, ctx: &egui::Context) {
        if !self.sign_out_modal_open {
            return;
        }
        if !self.signed_in {
            self.sign_out_modal_open = false;
            return;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.sign_out_modal_open = false;
            return;
        }

        let mut open = true;
        let mut cancel_now = false;
        let mut confirm_now = false;
        let acct_label = self
            .account_name
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(crate::i18n::t("modals.sign_out.your_account"))
            .to_owned();

        egui::Window::new(crate::i18n::t("modals.sign_out.title"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .fixed_size(egui::Vec2::new(392.0, 176.0))
            .frame(
                Frame::new()
                    .fill(theme::surface())
                    .stroke(egui::Stroke::new(1.0, theme::border()))
                    .corner_radius(14)
                    .inner_margin(Margin::same(18)),
            )
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new(crate::i18n::tf(
                        "modals.sign_out.prompt",
                        &[("account", &acct_label)],
                    ))
                    .font(theme::semibold(15.0))
                    .color(theme::text()),
                );
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(crate::i18n::t("modals.sign_out.guest_notice"))
                        .font(theme::regular(12.5))
                        .color(theme::text_dim()),
                );
                ui.add_space(12.0);
                ui.checkbox(
                    &mut self.sign_out_save_account,
                    egui::RichText::new(crate::i18n::t("modals.sign_out.save_account"))
                        .font(theme::medium(13.0))
                        .color(theme::text()),
                );
                ui.add_space(3.0);
                let hint = if self.sign_out_save_account {
                    crate::i18n::t("modals.sign_out.save_account_hint")
                } else {
                    crate::i18n::t("modals.sign_out.clear_cookies_hint")
                };
                ui.label(
                    egui::RichText::new(hint)
                        .font(theme::regular(11.5))
                        .color(theme::text_dim()),
                );
                ui.add_space(16.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let signout_btn = ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(crate::i18n::t("topbar.sign_out"))
                                    .font(theme::semibold(13.0))
                                    .color(Color32::WHITE),
                            )
                            .fill(theme::YT_RED)
                            .corner_radius(16)
                            .min_size(egui::Vec2::new(88.0, 32.0)),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if signout_btn.clicked() {
                        confirm_now = true;
                    }
                    let cancel_btn = ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(crate::i18n::t("common.cancel"))
                                    .font(theme::medium(13.0))
                                    .color(theme::text()),
                            )
                            .fill(theme::chip())
                            .corner_radius(16)
                            .min_size(egui::Vec2::new(78.0, 32.0)),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if cancel_btn.clicked() {
                        cancel_now = true;
                    }
                });
            });

        if confirm_now {
            self.sign_out_modal_open = false;
            let _ = self.backend.tx.send(Request::SignOut {
                keep_browser_login: self.sign_out_save_account,
            });
        } else if !open || cancel_now {
            self.sign_out_modal_open = false;
        }
    }

    pub(super) fn stop_hover_preview(&mut self) {
        if self.hover_preview_loading_id.take().is_some() {
            let _ = self.backend.tx.send(Request::CancelHoverPreview);
        }
        self.hover_preview_candidate = None;
        self.hover_preview_active_id = None;
        self.cancel_stream_pair(&self.hover_preview_urls);
        self.hover_preview_urls = (String::new(), None);
        self.hover_preview_duration = 0.0;
        self.hover_preview_last_hover_at = None;
        self.hover_preview_playback = PlaybackState::default();
        if let Some(mpv) = &self.hover_preview_mpv {
            mpv.stop();
            if self.hover_preview_stopped_at.is_none() {
                self.hover_preview_stopped_at = Some(Instant::now());
            }
        }
    }

    fn begin_dearrow_card_frame(&mut self, ctx: &egui::Context) {
        let active = self.dearrow_enabled
            && self.dearrow_feed_cards
            && (self.dearrow_titles || self.dearrow_thumbnails);
        let overlay = if active {
            cards::DeArrowCardOverlay {
                active: true,
                titles: self.dearrow_titles,
                thumbnails: self.dearrow_thumbnails,
                map: Arc::clone(&self.dearrow_cache),
            }
        } else {
            cards::DeArrowCardOverlay::default()
        };
        let has_active_watch =
            self.watch.is_some() || self.bg_player_tabs.iter().any(|b| b.watch.is_some());
        ctx.data_mut(|d| {
            d.insert_temp(cards::dearrow_overlay_id(), overlay);
            d.insert_temp(cards::dearrow_misses_id(), Vec::<String>::new());
            d.insert_temp(cards::has_active_watch_id(), has_active_watch);
        });
    }

    fn target_queue_mut(&mut self) -> &mut Vec<VideoItem> {
        if self.watch.is_none() {
            if let Some(bg) = self.bg_player_tabs.iter_mut().find(|b| b.watch.is_some()) {
                return &mut bg.queue;
            }
        }
        &mut self.queue
    }

    fn end_dearrow_card_frame(&mut self, ctx: &egui::Context) {
        let misses = ctx.data_mut(|d| {
            // Drop overlay Arc ref so `dearrow_cache` keeps strong_count == 1 for O(1) updates.
            d.remove_temp::<cards::DeArrowCardOverlay>(cards::dearrow_overlay_id());
            d.remove_temp::<Vec<String>>(cards::dearrow_misses_id())
                .unwrap_or_default()
        });
        if misses.is_empty()
            || !self.dearrow_enabled
            || !self.dearrow_feed_cards
            || !(self.dearrow_titles || self.dearrow_thumbnails)
            || self.dearrow_inflight.len() >= 24
        {
            return;
        }
        let budget = (24 - self.dearrow_inflight.len()).min(12);
        let mut batch = Vec::with_capacity(budget);
        for vid in misses {
            if batch.len() >= budget {
                break;
            }
            if vid.is_empty()
                || vid.starts_with("local:")
                || self.dearrow_cache.contains_key(&vid)
                || self.dearrow_inflight.contains(&vid)
                || self
                    .dearrow_failed_at
                    .get(&vid)
                    .is_some_and(|t| t.elapsed() < Duration::from_secs(60))
            {
                continue;
            }
            self.dearrow_inflight.insert(vid.clone());
            batch.push(vid);
        }
        if !batch.is_empty() {
            let _ = self
                .backend
                .tx
                .send(Request::LoadDeArrowBatch { video_ids: batch });
        }
    }

    fn begin_hover_preview_frame(&mut self, ctx: &egui::Context) {
        let allowed = self.hover_preview_quality != HoverPreviewQuality::Off
            && !matches!(self.page, Page::Watch | Page::Shorts)
            && !self.win_pip_mode
            && !self.hidden_to_tray
            && !self.fullscreen;
        if !allowed {
            self.stop_hover_preview();
            if self.hover_preview_mpv.is_some() {
                let retired = self.hover_preview_mpv.take();
                self.retire_mpv(retired);
                self.hover_preview_stopped_at = None;
            }
            ctx.data_mut(|d| {
                d.insert_temp(cards::hover_input_id(), cards::HoverPreviewInput::default());
                d.insert_temp(
                    cards::hover_output_id(),
                    cards::HoverPreviewOutput::default(),
                );
            });
            return;
        }
        if self.hover_preview_active_id.is_none()
            && self.hover_preview_loading_id.is_none()
            && self.hover_preview_candidate.is_none()
            && self.hover_preview_mpv.is_some()
        {
            if let Some(t) = self.hover_preview_stopped_at {
                let elapsed = t.elapsed();
                if elapsed >= Duration::from_secs(4) {
                    if let Some(m) = self.hover_preview_mpv.take() {
                        self.retire_mpv(Some(m));
                    }
                    self.hover_preview_stopped_at = None;
                } else {
                    ctx.request_repaint_after(
                        Duration::from_secs(4).saturating_sub(elapsed)
                            + Duration::from_millis(50),
                    );
                }
            }
        }
        if let (Some(mpv), Some(_)) = (&self.hover_preview_mpv, &self.hover_preview_active_id) {
            self.hover_preview_stopped_at = None;
            self.hover_preview_playback = mpv.poll_state();
            if !self.hover_preview_playback.paused {
                ctx.request_repaint_after(Duration::from_millis(33));
            }
        }
        let input = cards::HoverPreviewInput {
            enabled: true,
            active_id: self.hover_preview_active_id.clone(),
            loading_id: self.hover_preview_loading_id.clone(),
            muted: self.hover_preview_muted,
            time_pos: self.hover_preview_playback.time_pos,
            duration: self
                .hover_preview_duration
                .max(self.hover_preview_playback.duration),
            has_frame: self.hover_preview_active_id.is_some()
                && self.hover_preview_playback.video_h > 0,
            render_handle: self.hover_preview_mpv.as_ref().map(|m| m.render_handle()),
        };
        ctx.data_mut(|d| {
            d.insert_temp(cards::hover_input_id(), input);
            d.insert_temp(
                cards::hover_output_id(),
                cards::HoverPreviewOutput::default(),
            );
        });
    }

    fn end_hover_preview_frame(&mut self, ctx: &egui::Context) {
        if matches!(self.page, Page::Watch | Page::Shorts)
            || self.win_pip_mode
            || self.hidden_to_tray
            || self.fullscreen
        {
            self.hover_prefetch_candidate = None;
            return;
        }
        let out = ctx
            .data_mut(|d| d.get_temp::<cards::HoverPreviewOutput>(cards::hover_output_id()))
            .unwrap_or_default();

        // Lightweight hover metadata prefetch (works even when Hover Video Preview is Off):
        // after resting 350ms on a video card, resolve stream metadata in background for instant click playback.
        let popup_open = egui::Popup::is_any_open(ctx);
        if let Some(ref vid) = out.hovered_id {
            if !popup_open && !self.hover_prefetched_ids.contains(vid) {
                match &self.hover_prefetch_candidate {
                    Some((cand, started)) if cand == vid => {
                        if started.elapsed() >= Duration::from_millis(350) {
                            let target = vid.clone();
                            self.hover_prefetch_candidate = None;
                            if self.hover_prefetched_ids.len() >= 48 {
                                self.hover_prefetched_ids.clear();
                            }
                            self.hover_prefetched_ids.insert(target.clone());
                            let _ = self.backend.tx.send(Request::PrefetchWatch {
                                video_id: target,
                                quality: self.preferred_quality,
                            });
                        } else {
                            ctx.request_repaint_after(Duration::from_millis(80));
                        }
                    }
                    _ => {
                        self.hover_prefetch_candidate = Some((vid.clone(), Instant::now()));
                        ctx.request_repaint_after(Duration::from_millis(370));
                    }
                }
            }
        } else {
            self.hover_prefetch_candidate = None;
        }

        if self.hover_preview_quality == HoverPreviewQuality::Off {
            return;
        }

        if out.toggle_mute {
            self.hover_preview_muted = !self.hover_preview_muted;
            if let Some(mpv) = &self.hover_preview_mpv {
                mpv.set_mute(self.hover_preview_muted);
                mpv.set_volume(self.volume);
            }
        }
        if let Some(target) = out.seek_to {
            if let Some(mpv) = &self.hover_preview_mpv {
                mpv.seek_abs(target);
                self.hover_preview_playback.time_pos = target;
            }
        }

        match out.hovered_id {
            Some(vid) if !popup_open => {
                self.hover_preview_last_hover_at = Some(Instant::now());
                if self.hover_preview_active_id.as_deref() == Some(vid.as_str())
                    || self.hover_preview_loading_id.as_deref() == Some(vid.as_str())
                {
                    return;
                }
                match &self.hover_preview_candidate {
                    Some((cand, started)) if cand == &vid => {
                        if started.elapsed() >= Duration::from_millis(500) {
                            let target = vid;
                            self.hover_preview_candidate = None;
                            self.hover_preview_active_id = None;
                            self.hover_preview_duration = 0.0;
                            self.hover_preview_playback = PlaybackState::default();
                            if let Some(mpv) = &self.hover_preview_mpv {
                                mpv.stop();
                            }
                            self.hover_preview_loading_id = Some(target.clone());
                            let _ = self.backend.tx.send(Request::ResolveHoverPreview {
                                video_id: target,
                                max_height: self.hover_preview_quality.max_height(),
                            });
                        } else {
                            ctx.request_repaint_after(Duration::from_millis(80));
                        }
                    }
                    _ => {
                        if self.hover_preview_active_id.is_some()
                            || self.hover_preview_loading_id.is_some()
                        {
                            self.stop_hover_preview();
                            self.hover_preview_last_hover_at = Some(Instant::now());
                        }
                        self.hover_preview_candidate = Some((vid, Instant::now()));
                        ctx.request_repaint_after(Duration::from_millis(520));
                    }
                }
            }
            _ => {
                self.hover_preview_candidate = None;
                let has_active_or_loading = self.hover_preview_active_id.is_some()
                    || self.hover_preview_loading_id.is_some();
                if has_active_or_loading {
                    let expired = popup_open
                        || self
                            .hover_preview_last_hover_at
                            .is_none_or(|t| t.elapsed() >= Duration::from_millis(160));
                    if expired {
                        self.stop_hover_preview();
                    } else {
                        ctx.request_repaint_after(Duration::from_millis(60));
                    }
                }
            }
        }
    }
}

fn parse_duration_text(s: &str) -> Option<f64> {
    let parts: Vec<u64> = s.trim().split(':').filter_map(|p| p.parse().ok()).collect();
    match parts.as_slice() {
        [m, sec] => Some((m * 60 + sec) as f64),
        [h, m, sec] => Some((h * 3600 + m * 60 + sec) as f64),
        _ => None,
    }
}

pub fn format_duration(secs: f64) -> String {
    if secs <= 0.0 || !secs.is_finite() {
        return "0:00".to_owned();
    }
    let total = secs.round() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

fn last_watched_path(data_dir: &std::path::Path) -> PathBuf {
    data_dir.join("last_watch.json")
}

fn load_last_watched_file(data_dir: &std::path::Path) -> Option<LastWatched> {
    let raw = std::fs::read_to_string(last_watched_path(data_dir)).ok()?;
    serde_json::from_str::<LastWatched>(&raw).ok()
}

enum PersistJob {
    Write(PathBuf, Option<String>),
    Flush(crossbeam_channel::Sender<()>),
}

/// Serialize writes so an older snapshot cannot replace a newer one.
fn persist_sender() -> &'static crossbeam_channel::Sender<PersistJob> {
    static TX: std::sync::OnceLock<crossbeam_channel::Sender<PersistJob>> = std::sync::OnceLock::new();
    TX.get_or_init(|| {
        let (tx, rx) = crossbeam_channel::unbounded();
        let _ = std::thread::Builder::new()
            .name("yt-rust-persist".into())
            .spawn(move || {
                while let Ok(job) = rx.recv() {
                    let (dest, content) = match job {
                        PersistJob::Flush(done) => {
                            let _ = done.send(());
                            continue;
                        }
                        PersistJob::Write(dest, content) => (dest, content),
                    };
                    match content {
                        None => {
                            let _ = std::fs::remove_file(&dest);
                        }
                        Some(json) => {
                            let mut tmp_os = dest.as_os_str().to_os_string();
                            tmp_os.push(".tmp");
                            let tmp = PathBuf::from(tmp_os);
                            if std::fs::write(&tmp, &json).is_ok() {
                                if std::fs::rename(&tmp, &dest).is_err() {
                                    let _ = std::fs::write(&dest, &json);
                                    let _ = std::fs::remove_file(&tmp);
                                }
                            }
                        }
                    }
                }
            });
        tx
    })
}

fn enqueue_persist_write(dest: PathBuf, content: Option<String>) {
    if persist_sender().send(PersistJob::Write(dest, content)).is_err() {
        log::error!("Persistence worker unavailable");
    }
}

/// Only block on exit. Acknowledgement follows all prior writes and deletions.
fn flush_persist_writes() {
    let (done, ack) = crossbeam_channel::bounded(1);
    if persist_sender().send(PersistJob::Flush(done)).is_err() || ack.recv().is_err() {
        log::error!("Persistence worker stopped before flushing pending writes");
    }
}

fn save_last_watched_file(data_dir: &std::path::Path, lw: &LastWatched) {
    if let Ok(json) = serde_json::to_string(lw) {
        enqueue_persist_write(last_watched_path(data_dir), Some(json));
    }
}

fn queue_path(data_dir: &std::path::Path) -> PathBuf {
    data_dir.join("queue.json")
}

fn load_queue_file(data_dir: &std::path::Path) -> Vec<VideoItem> {
    let Ok(raw) = std::fs::read_to_string(queue_path(data_dir)) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<VideoItem>>(&raw).unwrap_or_default()
}

fn save_queue_file(data_dir: &std::path::Path, queue: &[VideoItem]) {
    let dest = queue_path(data_dir);
    if queue.is_empty() {
        enqueue_persist_write(dest, None);
        return;
    }
    if let Ok(json) = serde_json::to_string(queue) {
        enqueue_persist_write(dest, Some(json));
    }
}

fn live_poll_votes_path(data_dir: &std::path::Path) -> PathBuf {
    data_dir.join("live_poll_votes.json")
}

fn load_live_poll_votes_file(data_dir: &std::path::Path) -> Vec<SavedLivePollVote> {
    let Ok(raw) = std::fs::read_to_string(live_poll_votes_path(data_dir)) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<SavedLivePollVote>>(&raw).unwrap_or_default()
}

fn save_live_poll_votes_file(data_dir: &std::path::Path, votes: &[SavedLivePollVote]) {
    let dest = live_poll_votes_path(data_dir);
    if votes.is_empty() {
        enqueue_persist_write(dest, None);
        return;
    }
    if let Ok(json) = serde_json::to_string(votes) {
        enqueue_persist_write(dest, Some(json));
    }
}

fn channel_groups_path(data_dir: &std::path::Path) -> PathBuf {
    data_dir.join("channel_groups.json")
}

fn load_channel_groups_file(data_dir: &std::path::Path) -> Vec<ChannelGroup> {
    let Ok(raw) = std::fs::read_to_string(channel_groups_path(data_dir)) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<ChannelGroup>>(&raw)
        .map(crate::model::normalize_channel_groups)
        .unwrap_or_default()
}

fn save_channel_groups_file(data_dir: &std::path::Path, groups: &[ChannelGroup]) {
    let dest = channel_groups_path(data_dir);
    if groups.is_empty() {
        enqueue_persist_write(dest, None);
        return;
    }
    if let Ok(json) = serde_json::to_string(groups) {
        enqueue_persist_write(dest, Some(json));
    }
}

fn playlist_history_path(data_dir: &std::path::Path) -> PathBuf {
    data_dir.join("playlist_history.json")
}

fn load_playlist_history_file(data_dir: &std::path::Path) -> Vec<PlaylistHistoryEntry> {
    let Ok(raw) = std::fs::read_to_string(playlist_history_path(data_dir)) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<PlaylistHistoryEntry>>(&raw).unwrap_or_default()
}

fn save_playlist_history_file(data_dir: &std::path::Path, entries: &[PlaylistHistoryEntry]) {
    let dest = playlist_history_path(data_dir);
    if entries.is_empty() {
        enqueue_persist_write(dest, None);
        return;
    }
    if let Ok(json) = serde_json::to_string(entries) {
        enqueue_persist_write(dest, Some(json));
    }
}

pub(super) fn shuffle_vec<T>(items: &mut [T], mut seed: u64) {
    if items.len() <= 1 {
        return;
    }
    if seed == 0 {
        seed = 0x9e37_79b9_7f4a_7c15;
    }
    for i in (1..items.len()).rev() {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let j = (seed as usize) % (i + 1);
        items.swap(i, j);
    }
}

pub(super) fn unix_now_secs() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
}

/// Encode `SleepTimer` using a wall-clock UNIX deadline so active countdowns
/// can survive app restarts (and expire cleanly if the deadline already passed).
pub(super) fn encode_sleep_timer(
    timer: &SleepTimer,
    now_instant: Instant,
    now_unix: f64,
) -> (&'static str, String) {
    match timer {
        SleepTimer::Off => ("", String::new()),
        SleepTimer::EndOfVideo => ("eov", String::new()),
        SleepTimer::Until(deadline) => {
            let rem = deadline.saturating_duration_since(now_instant);
            if rem.is_zero() {
                ("", String::new())
            } else {
                ("until", format!("{:.3}", now_unix + rem.as_secs_f64()))
            }
        }
    }
}

pub(super) fn restore_sleep_timer(
    mode: Option<&str>,
    until_unix: Option<f64>,
    now_unix: f64,
    now_instant: Instant,
) -> SleepTimer {
    match mode.map(str::trim) {
        Some("eov") => SleepTimer::EndOfVideo,
        Some("until") => match until_unix {
            Some(target) if target.is_finite() && target > now_unix => {
                let rem = (target - now_unix).min(86_400.0 * 30.0);
                SleepTimer::Until(now_instant + Duration::from_secs_f64(rem))
            }
            _ => SleepTimer::Off,
        },
        _ => SleepTimer::Off,
    }
}

#[cfg(test)]
pub(super) fn parse_sleep_timer_input(raw: &str) -> Option<Duration> {
    let s = raw.trim().to_ascii_lowercase();
    if s.is_empty() {
        return None;
    }
    if let Some((lhs, rhs)) = s.split_once(':') {
        let h: u64 = lhs.trim().parse().ok()?;
        let m: u64 = rhs.trim().parse().ok()?;
        let total = h.saturating_mul(3600).saturating_add(m.saturating_mul(60));
        return (total >= 10).then(|| Duration::from_secs(total.min(24 * 3600)));
    }
    if let Ok(mins) = s.parse::<f64>() {
        if !mins.is_finite() || mins <= 0.0 {
            return None;
        }
        let secs = (mins * 60.0).round() as u64;
        return (secs >= 10).then(|| Duration::from_secs(secs.min(24 * 3600)));
    }

    let mut total_secs: f64 = 0.0;
    let mut matched = false;
    let mut num_buf = String::new();
    let mut unit_buf = String::new();
    let flush = |n_str: &mut String, u_str: &mut String, total: &mut f64, ok: &mut bool| {
        if n_str.is_empty() {
            u_str.clear();
            return;
        }
        if let Ok(v) = n_str.parse::<f64>() {
            if v.is_finite() && v > 0.0 {
                let u = u_str.trim();
                let mult = if u.is_empty()
                    || u.starts_with("m")
                    || u.starts_with("menit")
                    || u.starts_with("min")
                {
                    60.0
                } else if u.starts_with("h") || u.starts_with("j") {
                    3600.0
                } else if u.starts_with("s") || u.starts_with("d") {
                    1.0
                } else {
                    0.0
                };
                if mult > 0.0 {
                    *total += v * mult;
                    *ok = true;
                }
            }
        }
        n_str.clear();
        u_str.clear();
    };

    for ch in s.chars() {
        if ch.is_ascii_digit() || ch == '.' {
            if !unit_buf.is_empty() {
                flush(&mut num_buf, &mut unit_buf, &mut total_secs, &mut matched);
            }
            num_buf.push(ch);
        } else if ch.is_ascii_alphabetic() {
            unit_buf.push(ch);
        } else if !num_buf.is_empty() && !unit_buf.is_empty() {
            flush(&mut num_buf, &mut unit_buf, &mut total_secs, &mut matched);
        }
    }
    flush(&mut num_buf, &mut unit_buf, &mut total_secs, &mut matched);
    if !matched {
        return None;
    }
    let secs = total_secs.round() as u64;
    (secs >= 10).then(|| Duration::from_secs(secs.min(24 * 3600)))
}

impl YtApp {
    pub(super) fn start_libmpv_download(&mut self) {
        if self.downloading_mpv {
            return;
        }
        self.downloading_mpv = true;
        self.mpv_download_progress = Some(LibmpvDownloadProgress {
            stage: LibmpvDownloadStage::FetchingRelease,
            downloaded_bytes: 0,
            total_bytes: None,
        });
        let _ = self.backend.tx.send(Request::DownloadLibmpv);
    }

    pub(super) fn libmpv_download_progress_ui(&self) -> (Option<f32>, String, String) {
        format_libmpv_progress(self.mpv_download_progress.as_ref())
    }

    fn poll_network_recovery(&mut self, ctx: &egui::Context) {
        let Some(err) = self.last_error.as_deref() else {
            self.net_online = None;
            return;
        };
        if classify_stream_notice(err, self.net_online).kind != StreamNoticeKind::Network {
            self.net_online = None;
            return;
        }
        if !self.net_probe_inflight
            && self
                .net_last_probe_at
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(3))
        {
            self.net_probe_inflight = true;
            self.net_last_probe_at = Some(Instant::now());
            let _ = self.backend.tx.send(Request::ProbeNetwork);
        }
        if self.net_online == Some(false) || self.net_probe_inflight {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StreamNoticeKind {
    Network,
    SessionExpired,
    Playback,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct StreamNoticeInfo {
    pub kind: StreamNoticeKind,
    pub title: &'static str,
    pub detail: String,
}

pub(super) fn classify_stream_notice(raw: &str, net_online: Option<bool>) -> StreamNoticeInfo {
    let low = raw.to_ascii_lowercase();
    let is_network = low.contains("timed out")
        || low.contains("error sending request")
        || low.contains("network")
        || low.contains("connection")
        || low.contains("offline")
        || low.contains("dns")
        || low.contains("reset by peer")
        || low.contains("broken pipe")
        || low.contains("unexpected eof")
        || low.contains("failed to start in time")
        || low.contains("buffering");
    if is_network {
        let (title, detail) = match net_online {
            Some(false) => (
                "No internet connection",
                "Waiting for internet connection — playback will retry automatically.",
            ),
            None => (
                "Connection interrupted",
                "Checking network connection...",
            ),
            Some(true) => (
                "Connection interrupted",
                "Temporary network hiccup. Click Retry to reload.",
            ),
        };
        return StreamNoticeInfo {
            kind: StreamNoticeKind::Network,
            title,
            detail: detail.to_owned(),
        };
    }
    if low.contains("403") || low.contains("forbidden") || low.contains("expired") {
        return StreamNoticeInfo {
            kind: StreamNoticeKind::SessionExpired,
            title: "Stream session expired",
            detail: "YouTube closed this stream link (HTTP 403). Reload or switch quality."
                .to_owned(),
        };
    }
    StreamNoticeInfo {
        kind: StreamNoticeKind::Playback,
        title: "Playback paused",
        detail: raw.to_owned(),
    }
}

pub(super) fn format_libmpv_progress(
    progress: Option<&LibmpvDownloadProgress>,
) -> (Option<f32>, String, String) {
    let Some(p) = progress else {
        return (
            None,
            "Downloading & extracting libmpv-2.dll...".to_owned(),
            "Installing...".to_owned(),
        );
    };
    match p.stage {
        LibmpvDownloadStage::FetchingRelease => (
            None,
            "Checking latest libmpv release...".to_owned(),
            "Checking...".to_owned(),
        ),
        LibmpvDownloadStage::Downloading => {
            let dl_mb = p.downloaded_bytes as f64 / 1_048_576.0;
            if let Some(total) = p.total_bytes.filter(|&t| t > 0) {
                let frac = (p.downloaded_bytes as f64 / total as f64).clamp(0.0, 1.0);
                let pct = (frac * 100.0).round() as u32;
                let total_mb = total as f64 / 1_048_576.0;
                (
                    Some(frac as f32),
                    format!("Downloading libmpv-2.dll... {pct}% ({dl_mb:.1} / {total_mb:.1} MB)"),
                    format!("{pct}%"),
                )
            } else {
                (
                    None,
                    format!("Downloading libmpv-2.dll... {dl_mb:.1} MB"),
                    format!("{dl_mb:.1} MB"),
                )
            }
        }
        LibmpvDownloadStage::Extracting => (
            Some(1.0),
            "Extracting libmpv-2.dll (100%)...".to_owned(),
            "Extracting...".to_owned(),
        ),
    }
}

fn banner_action_btn(
    ui: &mut egui::Ui,
    label: &str,
    fill: Color32,
    text_color: Color32,
) -> egui::Response {
    ui.add(
        egui::Button::new(
            egui::RichText::new(label)
                .font(theme::semibold(12.0))
                .color(text_color),
        )
        .fill(fill)
        .corner_radius(6),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[cfg(test)]
mod ui_tests {
    use super::{
        AbrFallbackAction, SleepTimer, encode_sleep_timer, parse_sleep_timer_input,
        pick_abr_fallback_action, pick_abr_recovery_idx, restore_sleep_timer,
        should_upgrade_to_target, shuffle_vec, sleep_fade_gain,
    };
    use crate::model::VideoFormat;
    use std::collections::HashSet;
    use std::time::{Duration, Instant};

    #[test]
    fn exit_flush_finishes_queue_replacement_and_removal() {
        let dir = std::env::temp_dir().join(format!("yt-rust-queue-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = super::queue_path(&dir);
        super::enqueue_persist_write(path.clone(), Some("[1]".into()));
        super::enqueue_persist_write(path.clone(), Some("[2]".into()));
        super::flush_persist_writes();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "[2]");
        super::save_queue_file(&dir, &[]);
        super::flush_persist_writes();
        assert!(!path.exists());
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn shuffle_preserves_all_elements() {
        let mut v = vec![1, 2, 3, 4, 5, 6, 7, 8];
        shuffle_vec(&mut v, 12345);
        v.sort();
        assert_eq!(v, vec![1, 2, 3, 4, 5, 6, 7, 8]);
    }

    #[test]
    fn parses_sleep_timer_presets_and_manual_inputs() {
        assert_eq!(parse_sleep_timer_input("30"), Some(Duration::from_secs(1800)));
        assert_eq!(parse_sleep_timer_input("120"), Some(Duration::from_secs(7200)));
        assert_eq!(parse_sleep_timer_input("2h"), Some(Duration::from_secs(7200)));
        assert_eq!(parse_sleep_timer_input("2 jam"), Some(Duration::from_secs(7200)));
        assert_eq!(parse_sleep_timer_input("1:30"), Some(Duration::from_secs(5400)));
        assert_eq!(parse_sleep_timer_input("1h 30m"), Some(Duration::from_secs(5400)));
        assert_eq!(parse_sleep_timer_input("45 menit"), Some(Duration::from_secs(2700)));
        assert_eq!(parse_sleep_timer_input("0"), None);
        assert_eq!(parse_sleep_timer_input("abc"), None);
    }

    #[test]
    fn abr_fallback_swaps_codec_at_same_res_then_drops_resolution() {
        let fmt = |height: u32, mime: &str, bitrate: u64| VideoFormat {
            itag: 0,
            url: format!("u{height}"),
            mime: mime.to_owned(),
            width: height * 16 / 9,
            height,
            fps: 30,
            bitrate,
            content_length: 0,
            has_audio: false,
        };
        let formats = vec![
            fmt(1080, "video/mp4; codecs=\"avc1.640028\"", 4_000_000),
            fmt(1080, "video/webm; codecs=\"vp9\"", 3_500_000),
            fmt(720, "video/mp4; codecs=\"avc1.4d401f\"", 2_000_000),
            fmt(480, "video/mp4; codecs=\"avc1.4d401e\"", 1_000_000),
        ];

        let mut tried = HashSet::from([0usize]);
        assert_eq!(
            pick_abr_fallback_action(&formats, Some(0), &tried, false, false),
            Some(AbrFallbackAction::SwitchFormat {
                idx: 1,
                same_height_codec_swap: true
            })
        );

        tried.insert(1);
        assert_eq!(
            pick_abr_fallback_action(&formats, Some(1), &tried, false, false),
            Some(AbrFallbackAction::SwitchFormat {
                idx: 2,
                same_height_codec_swap: false
            })
        );

        tried.insert(2);
        assert_eq!(
            pick_abr_fallback_action(&formats, Some(2), &tried, false, false),
            Some(AbrFallbackAction::SwitchFormat {
                idx: 3,
                same_height_codec_swap: false
            })
        );

        // 300 Mbps restores 1080p from 480p; 3 Mbps stays at 480p.
        assert!(should_upgrade_to_target(&formats[0], 300_000_000, 6.0));
        assert!(!should_upgrade_to_target(&formats[0], 3_000_000, 6.0));
        assert_eq!(
            pick_abr_recovery_idx(&formats, 1080, Some(0), &tried, true),
            Some(0)
        );
    }

    #[test]
    fn persists_and_restores_sleep_timer_across_restarts() {
        let now = Instant::now();
        let (mode, until) = encode_sleep_timer(
            &SleepTimer::Until(now + Duration::from_secs(600)),
            now,
            1_700_000_000.0,
        );
        assert_eq!(mode, "until");
        let parsed: f64 = until.parse().unwrap();

        // Reopen 120s later: ~480s should remain.
        match restore_sleep_timer(Some(mode), Some(parsed), 1_700_000_120.0, now) {
            SleepTimer::Until(deadline) => {
                let rem = deadline.saturating_duration_since(now).as_secs_f64();
                assert!((rem - 480.0).abs() < 0.01, "rem={rem}");
            }
            other => panic!("expected Until, got {:?}", other),
        }

        // Reopen after deadline passed: must clear back to Off.
        assert_eq!(
            restore_sleep_timer(Some(mode), Some(parsed), 1_700_000_900.0, now),
            SleepTimer::Off
        );

        // End of video mode also persists across restarts.
        let (eov_mode, eov_until) =
            encode_sleep_timer(&SleepTimer::EndOfVideo, now, 1_700_000_000.0);
        assert_eq!(eov_mode, "eov");
        assert!(eov_until.is_empty());
        assert_eq!(
            restore_sleep_timer(Some(eov_mode), None, 1_700_000_900.0, now),
            SleepTimer::EndOfVideo
        );
    }

    #[test]
    fn computes_smooth_sleep_fade_gain() {
        assert!((sleep_fade_gain(10.0, 10.0) - 1.0).abs() < 1e-6);
        assert!((sleep_fade_gain(0.0, 10.0) - 0.0).abs() < 1e-6);
        let mid = sleep_fade_gain(5.0, 10.0);
        assert!((mid - 0.5).abs() < 1e-6);
        assert!(sleep_fade_gain(2.0, 10.0) < mid);
    }

    #[test]
    fn multi_tab_visual_index_mapping_and_switch_order() {
        use super::{bg_index_for_visual_tab, plan_tab_switch, visual_tab_for_bg_index};
        // Tabs visually: [A, B*, C, D] -> active = 1, bg = [A, C, D] (len = 3)
        let mut active = 1usize;
        let mut active_val = 'B';
        let mut bg = vec!['A', 'C', 'D'];

        assert_eq!(bg_index_for_visual_tab(active, 0, bg.len()), Some(0));
        assert_eq!(bg_index_for_visual_tab(active, 1, bg.len()), None);
        assert_eq!(bg_index_for_visual_tab(active, 2, bg.len()), Some(1));
        assert_eq!(bg_index_for_visual_tab(active, 3, bg.len()), Some(2));
        assert_eq!(visual_tab_for_bg_index(active, 0), 0);
        assert_eq!(visual_tab_for_bg_index(active, 1), 2);
        assert_eq!(visual_tab_for_bg_index(active, 2), 3);

        // Switch from 1 (B) -> 3 (D): visual order stays [A, B, C, D*]
        let (rem, ins) = plan_tab_switch(active, 3, bg.len()).unwrap();
        let mut slot = bg.remove(rem);
        std::mem::swap(&mut active_val, &mut slot);
        bg.insert(ins, slot);
        active = 3;
        assert_eq!(active_val, 'D');
        assert_eq!(bg, vec!['A', 'B', 'C']);

        // Switch from 3 (D) -> 0 (A): visual order stays [A*, B, C, D]
        let (rem, ins) = plan_tab_switch(active, 0, bg.len()).unwrap();
        let mut slot = bg.remove(rem);
        std::mem::swap(&mut active_val, &mut slot);
        bg.insert(ins, slot);
        active = 0;
        assert_eq!(active_val, 'A');
        assert_eq!(bg, vec!['B', 'C', 'D']);

        // Exhaustively verify plan_tab_move against Vec remove+insert for all tab counts 2..=6
        for total in 2..=6usize {
            let bg_len = total - 1;
            for init_active in 0..total {
                for from in 0..total {
                    for to in 0..total {
                        let mut expected: Vec<usize> = (0..total).collect();
                        let moved = expected.remove(from);
                        expected.insert(to, moved);

                        let mut bg_slots: Vec<usize> = (0..total)
                            .filter(|&v| v != init_active)
                            .collect();
                        let mut cur_active = init_active;
                        if let Some((bg_op, new_active)) =
                            super::plan_tab_move(cur_active, from, to, bg_len)
                        {
                            if let Some((rem_bg, ins_bg)) = bg_op {
                                let s = bg_slots.remove(rem_bg);
                                bg_slots.insert(ins_bg, s);
                            }
                            cur_active = new_active;
                        }
                        let mut actual = Vec::with_capacity(total);
                        for vis in 0..total {
                            if vis == cur_active {
                                actual.push(init_active);
                            } else {
                                let bi = bg_index_for_visual_tab(cur_active, vis, bg_len).unwrap();
                                actual.push(bg_slots[bi]);
                            }
                        }
                        assert_eq!(
                            actual, expected,
                            "total={total} active={init_active} from={from} to={to}"
                        );
                    }
                }
            }
        }
        assert_eq!(bg_index_for_visual_tab(active, 0, bg.len()), None);
    }

    #[test]
    fn warm_bg_video_tab_policy_preserves_unmuted_playing_tabs() {
        use super::tabs::should_keep_bg_video_warm;
        assert!(should_keep_bg_video_warm(false, false, false, false, 2));
        assert!(should_keep_bg_video_warm(false, false, false, false, 1));
        assert!(!should_keep_bg_video_warm(false, false, false, false, 0));
        assert!(!should_keep_bg_video_warm(true, false, false, false, 2));
        assert!(!should_keep_bg_video_warm(false, true, false, false, 2));
        assert!(!should_keep_bg_video_warm(false, false, true, false, 2));
        assert!(!should_keep_bg_video_warm(false, false, false, true, 2));
    }

    #[test]
    fn formats_libmpv_download_progress_percentages() {
        use super::{LibmpvDownloadProgress, LibmpvDownloadStage, format_libmpv_progress};
        let (frac, full, short) = format_libmpv_progress(Some(&LibmpvDownloadProgress {
            stage: LibmpvDownloadStage::Downloading,
            downloaded_bytes: 25 * 1_048_576,
            total_bytes: Some(50 * 1_048_576),
        }));
        assert_eq!(frac, Some(0.5));
        assert!(full.contains("50%"));
        assert!(full.contains("25.0 / 50.0 MB"));
        assert_eq!(short, "50%");

        let (frac_ex, full_ex, short_ex) = format_libmpv_progress(Some(&LibmpvDownloadProgress {
            stage: LibmpvDownloadStage::Extracting,
            downloaded_bytes: 50 * 1_048_576,
            total_bytes: Some(50 * 1_048_576),
        }));
        assert_eq!(frac_ex, Some(1.0));
        assert!(full_ex.contains("Extracting"));
        assert_eq!(short_ex, "Extracting...");
    }

    #[test]
    fn classifies_stream_and_network_notices_calmly() {
        use super::{StreamNoticeKind, classify_stream_notice};
        let off = classify_stream_notice(
            "Home feed failed: error sending request for url (https://www.youtube.com/x): operation timed out",
            Some(false),
        );
        assert_eq!(off.kind, StreamNoticeKind::Network);
        assert_eq!(off.title, "No internet connection");
        assert!(!off.detail.contains("https://"));

        let exp = classify_stream_notice(
            "YouTube closed this stream link (HTTP 403). Click Reload or switch quality.",
            Some(true),
        );
        assert_eq!(exp.kind, StreamNoticeKind::SessionExpired);
        assert_eq!(exp.title, "Stream session expired");

        let pb = classify_stream_notice("Video decoder stopped producing frames.", None);
        assert_eq!(pb.kind, StreamNoticeKind::Playback);
        assert_eq!(pb.title, "Playback paused");
    }

    #[test]
    fn accumulates_seekbar_delta_and_computes_autoscroll_step() {
        let now = Instant::now();
        assert_eq!(super::accumulate_seekbar_delta(None, 5, now), 5);
        assert_eq!(super::accumulate_seekbar_delta(Some((5, now)), 5, now), 10);
        assert_eq!(super::accumulate_seekbar_delta(Some((10, now)), -5, now), -5);
        let expired = now - Duration::from_secs(2);
        assert_eq!(
            super::accumulate_seekbar_delta(Some((10, expired)), 5, now),
            5
        );

        assert_eq!(super::cards::compute_autoscroll_step(0.0, 0.016), 0.0);
        assert_eq!(super::cards::compute_autoscroll_step(8.0, 0.016), 0.0);
        let slow = super::cards::compute_autoscroll_step(30.0, 0.016);
        let fast = super::cards::compute_autoscroll_step(150.0, 0.016);
        assert!(slow > 0.0);
        assert!(fast > slow * 5.0);
        assert!(super::cards::compute_autoscroll_step(-60.0, 0.016) < 0.0);

        // Live-edge forward seek clamping (keeps 6s safety cushion behind live tip)
        assert_eq!(super::clamped_live_seek_target(100.0, 120.0, 5.0), Some(105.0));
        assert_eq!(super::clamped_live_seek_target(111.0, 120.0, 5.0), Some(114.0));
        assert_eq!(super::clamped_live_seek_target(114.0, 120.0, 5.0), None);
        assert_eq!(super::clamped_live_seek_target(118.0, 120.0, 10.0), None);

        // Live seekbar clamping (keeps 4s start margin & 10s live-edge margin)
        assert_eq!(super::playback::clamp_live_seekbar_target(0.0, 60.0), 4.0);
        assert_eq!(super::playback::clamp_live_seekbar_target(25.0, 60.0), 25.0);
        assert_eq!(super::playback::clamp_live_seekbar_target(58.0, 60.0), 50.0);
        assert_eq!(super::playback::clamp_live_seekbar_target(0.0, 12.0), 0.0);
        assert_eq!(super::playback::clamp_live_seekbar_target(11.0, 12.0), 2.0);

        // Frozen-decoder detector ignores recent seeks and forward seek leaps
        assert!(super::is_genuine_frame_stall(5.5, 5.0, 1.0, false));
        assert!(!super::is_genuine_frame_stall(5.5, 5.0, 1.0, true));
        assert!(!super::is_genuine_frame_stall(5.5, 25.0, 1.0, false));
        assert!(!super::is_genuine_frame_stall(3.0, 3.0, 1.0, false));
    }
}
