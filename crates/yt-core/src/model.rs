use serde::{Deserialize, Serialize};

/// BotGuard Proof-of-Origin tokens (player + stream/GVS).
#[derive(Clone, Debug)]
pub struct PoTokens {
    pub player: String,
    pub stream: String,
}

/// A filter chip on Home / Explore (e.g. "All", "Gaming", "Music", "Live").
#[derive(Clone, Debug, Default)]
pub struct FeedChip {
    pub title: String,
    pub params: Option<String>,
    pub continuation: Option<String>,
    pub selected: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VideoCreator {
    pub id: String,
    pub name: String,
    pub avatar: Option<String>,
}

/// A video card shown in Home feed, Subscriptions, Trending, Search, History, Channel, or Related list.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct VideoItem {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub creators: Vec<VideoCreator>,
    pub id: String,
    pub title: String,
    pub channel: String,
    pub channel_id: Option<String>,
    #[serde(default)]
    pub channel_avatar_url: Option<String>,
    pub views_text: String,
    pub published_text: String,
    pub duration_text: String,
    pub thumbnail_url: String,
    pub is_live: bool,
    /// 0.0..=1.0 playback progress bar shown at bottom of thumbnail.
    #[serde(default)]
    pub watched_percent: Option<f32>,
    /// Server-side or local resume position in seconds.
    #[serde(default)]
    pub resume_secs: Option<f64>,
    /// Set when a card represents a playlist (e.g. inside a channel's Playlists tab).
    #[serde(default)]
    pub playlist_browse_id: Option<String>,
    /// Set when a card represents a YouTube Mix / Radio (`RD...` playlistId).
    #[serde(default)]
    pub mix_playlist_id: Option<String>,
    /// Playlist item instance ID (`playlistVideoRenderer.setVideoId`) for remove/reorder actions.
    #[serde(default)]
    pub playlist_set_video_id: Option<String>,
    /// True if YouTube marks this upload as "New" or it was recently published.
    #[serde(default)]
    pub is_new: bool,
    /// True if this video/Short is Members-only.
    #[serde(default)]
    pub is_members_only: bool,
    /// True if this item is an upcoming scheduled livestream or premiere.
    #[serde(default)]
    pub is_upcoming: bool,
    /// Scheduled premiere/live start text (e.g. "Scheduled for 7/12/26, 22:30").
    #[serde(default)]
    pub upcoming_text: String,
    /// True when the signed-in user has enabled "Notify me" for this upcoming event.
    #[serde(default)]
    pub reminder_set: bool,
    /// InnerTube `params` for `notification/add_upcoming_event_reminder`.
    #[serde(default)]
    pub reminder_add_params: Option<String>,
    /// InnerTube `params` for `notification/remove_upcoming_event_reminder`.
    #[serde(default)]
    pub reminder_remove_params: Option<String>,
    /// InnerTube feedback token for "Not interested".
    #[serde(default)]
    pub not_interested_token: Option<String>,
    /// InnerTube feedback token for "Don't recommend channel".
    #[serde(default)]
    pub dont_recommend_channel_token: Option<String>,
}

/// A single choice inside a Channel Community poll (`pollRenderer`).
#[derive(Clone, Debug, Default)]
pub struct CommunityPollChoice {
    pub text: String,
    pub num_votes_text: String,
    pub vote_ratio: Option<f32>,
    pub selected: bool,
    pub vote_params: Option<String>,
}

/// A post inside a channel's Community / Posts tab.
#[derive(Clone, Debug, Default)]
pub struct CommunityPost {
    pub id: String,
    pub author: String,
    pub author_avatar_url: Option<String>,
    pub published_text: String,
    pub content: String,
    pub likes_text: String,
    pub is_liked: bool,
    pub like_params: Option<String>,
    pub unlike_params: Option<String>,
    pub comments_text: String,
    pub comments_browse_id: Option<String>,
    pub comments_browse_params: Option<String>,
    pub comments_token: Option<String>,
    pub images: Vec<String>,
    pub attached_video: Option<VideoItem>,
    pub poll_total_votes: String,
    pub poll_choices: Vec<CommunityPollChoice>,
    pub is_members_only: bool,
}

#[derive(Clone, Debug, Default)]
pub struct ChannelHomeFeatured {
    pub video: VideoItem,
    pub description: String,
}

#[derive(Clone, Debug, Default)]
pub struct ChannelHomeChannelCard {
    pub id: String,
    pub title: String,
    pub subscribers_text: String,
    pub avatar_url: Option<String>,
}

#[derive(Clone, Debug)]
pub enum ChannelHomeSectionKind {
    Featured(ChannelHomeFeatured),
    Videos {
        items: Vec<VideoItem>,
        play_all_playlist_id: Option<String>,
    },
    Shorts {
        items: Vec<VideoItem>,
    },
    Channels {
        channels: Vec<ChannelHomeChannelCard>,
    },
    Posts {
        posts: Vec<CommunityPost>,
    },
}

#[derive(Clone, Debug)]
pub struct ChannelHomeSection {
    pub title: String,
    pub subtitle: String,
    pub kind: ChannelHomeSectionKind,
}

impl VideoItem {
    /// Returns true if this item represents a vertical YouTube Short.
    pub fn is_short(&self) -> bool {
        self.duration_text.eq_ignore_ascii_case("Short")
    }
}

/// Notification preference level for a subscribed channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum NotificationLevel {
    All,
    #[default]
    Personalized,
    None,
}

impl NotificationLevel {
    pub fn label(self) -> &'static str {
        match self {
            Self::All => crate::i18n::t("models.notification_level.all"),
            Self::Personalized => crate::i18n::t("models.notification_level.personalized"),
            Self::None => crate::i18n::t("models.notification_level.none"),
        }
    }
}

/// Extracted InnerTube notification menu params & current state for a channel.
#[derive(Clone, Debug, Default)]
pub struct ChannelNotificationParams {
    pub level: NotificationLevel,
    pub all_params: Option<String>,
    pub personalized_params: Option<String>,
    pub none_params: Option<String>,
}

impl ChannelNotificationParams {
    pub fn params_for(&self, level: NotificationLevel) -> Option<&str> {
        match level {
            NotificationLevel::All => self.all_params.as_deref(),
            NotificationLevel::Personalized => self.personalized_params.as_deref(),
            NotificationLevel::None => self.none_params.as_deref(),
        }
    }

    pub fn has_controls(&self) -> bool {
        self.all_params.is_some()
            || self.personalized_params.is_some()
            || self.none_params.is_some()
    }
}

/// A members-only stream may also be live.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NotificationKind {
    #[default]
    Regular,
    Mention,
    Reply,
    Members,
}

/// Entry from InnerTube `notification/get_notification_menu`.
#[derive(Clone, Debug, Default)]
pub struct NotificationMenuItem {
    pub kind: NotificationKind,
    pub message: String,
    pub sent_time_text: String,
    pub section: Option<String>,
    pub channel_avatar_url: Option<String>,
    pub video_thumbnail_url: Option<String>,
    pub video_id: Option<String>,
    pub channel_id: Option<String>,
    pub read: bool,
    pub is_live: bool,
}

/// A YouTube channel card returned in global search results (`channelRenderer`).
#[derive(Clone, Debug, Default)]
pub struct SearchChannelResult {
    pub id: String,
    pub title: String,
    pub handle: String,
    pub subscribers_text: String,
    pub video_count_text: String,
    pub description_snippet: String,
    pub avatar_url: Option<String>,
    pub is_subscribed: bool,
}

/// A single search dropdown entry returned by YouTube autocomplete / search history.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchSuggestion {
    pub query: String,
    pub is_history: bool,
    pub delete_url: Option<String>,
}

/// A subscribed channel entry on the All Subscriptions / Manage Channels page (`FEchannels`).
#[derive(Clone, Debug, Default)]
pub struct SubscribedChannel {
    pub id: String,
    pub title: String,
    pub handle: String,
    pub subscribers_text: String,
    pub video_count_text: String,
    pub description_snippet: String,
    pub avatar_url: Option<String>,
    pub is_subscribed: bool,
    pub notifications: ChannelNotificationParams,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SubscriptionsSort {
    #[default]
    MostRelevant,
    NewActivity,
    AZ,
}

impl SubscriptionsSort {
    pub const ALL: [Self; 3] = [Self::MostRelevant, Self::NewActivity, Self::AZ];

    pub fn label(self) -> &'static str {
        match self {
            Self::MostRelevant => crate::i18n::t("models.subs_sort.most_relevant"),
            Self::NewActivity => crate::i18n::t("models.subs_sort.new_activity"),
            Self::AZ => crate::i18n::t("models.subs_sort.az"),
        }
    }

    pub fn from_yt_label(label: &str) -> Option<Self> {
        let low = label.trim().to_ascii_lowercase();
        if low.contains("a-z") || low.contains("a–z") || low.contains("a to z") {
            Some(Self::AZ)
        } else if low.contains("new") || low.contains("activity") || low.contains("recent") {
            Some(Self::NewActivity)
        } else if low.contains("relevant") || low.contains("popular") {
            Some(Self::MostRelevant)
        } else {
            None
        }
    }
}

#[derive(Clone, Debug)]
pub struct SubscriptionSortOption {
    pub sort: SubscriptionsSort,
    pub label: String,
    pub params: Option<String>,
    pub continuation: Option<String>,
    pub selected: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SearchTypeFilter {
    #[default]
    All,
    Videos,
    Channels,
    Playlists,
    Live,
}

impl SearchTypeFilter {
    pub fn label(self) -> &'static str {
        match self {
            Self::All => crate::i18n::t("models.search_type.all"),
            Self::Videos => crate::i18n::t("models.search_type.videos"),
            Self::Channels => crate::i18n::t("models.search_type.channels"),
            Self::Playlists => crate::i18n::t("models.search_type.playlists"),
            Self::Live => crate::i18n::t("models.search_type.live"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SearchDateFilter {
    #[default]
    Anytime,
    LastHour,
    Today,
    ThisWeek,
    ThisMonth,
    ThisYear,
}

impl SearchDateFilter {
    pub fn label(self) -> &'static str {
        match self {
            Self::Anytime => crate::i18n::t("models.search_date.anytime"),
            Self::LastHour => crate::i18n::t("models.search_date.last_hour"),
            Self::Today => crate::i18n::t("models.search_date.today"),
            Self::ThisWeek => crate::i18n::t("models.search_date.this_week"),
            Self::ThisMonth => crate::i18n::t("models.search_date.this_month"),
            Self::ThisYear => crate::i18n::t("models.search_date.this_year"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SearchDurationFilter {
    #[default]
    Any,
    Short,
    Medium,
    Long,
}

impl SearchDurationFilter {
    pub fn label(self) -> &'static str {
        match self {
            Self::Any => crate::i18n::t("models.search_duration.any"),
            Self::Short => crate::i18n::t("models.search_duration.short"),
            Self::Medium => crate::i18n::t("models.search_duration.medium"),
            Self::Long => crate::i18n::t("models.search_duration.long"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SearchSortBy {
    #[default]
    Relevance,
    UploadDate,
    ViewCount,
    Rating,
}

impl SearchSortBy {
    pub fn label(self) -> &'static str {
        match self {
            Self::Relevance => crate::i18n::t("models.search_sort.relevance"),
            Self::UploadDate => crate::i18n::t("models.search_sort.upload_date"),
            Self::ViewCount => crate::i18n::t("models.search_sort.view_count"),
            Self::Rating => crate::i18n::t("models.search_sort.rating"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct SearchFilter {
    pub kind: SearchTypeFilter,
    pub date: SearchDateFilter,
    pub duration: SearchDurationFilter,
    pub sort: SearchSortBy,
}

impl SearchFilter {
    pub fn is_default(self) -> bool {
        self == Self::default()
    }

    pub fn active_advanced_count(self) -> usize {
        usize::from(self.date != SearchDateFilter::Anytime)
            + usize::from(self.duration != SearchDurationFilter::Any)
            + usize::from(self.sort != SearchSortBy::Relevance)
    }
}

/// Channel header info & available tabs returned on `Page::Channel`.
#[derive(Clone, Debug, Default)]
pub struct ChannelInfo {
    pub id: String,
    pub name: String,
    pub handle: String,
    pub avatar_url: Option<String>,
    pub banner_url: Option<String>,
    pub subscribers_text: String,
    pub is_subscribed: bool,
    pub notifications: ChannelNotificationParams,
    pub tabs: Vec<ChannelTab>,
}

#[derive(Clone, Debug)]
pub struct ChannelTab {
    pub title: String,
    pub params: Option<String>,
    pub selected: bool,
}

/// Subscribed channel entry from InnerTube `/youtubei/v1/guide`.
#[derive(Clone, Debug)]
pub struct SidebarChannel {
    pub name: String,
    pub browse_id: String,
    pub avatar_url: Option<String>,
    pub is_live: bool,
}

/// User playlist entry (Watch Later, Liked Videos, custom playlists).
#[derive(Clone, Debug, Default)]
pub struct PlaylistSummary {
    pub title: String,
    pub browse_id: String,
    pub subtitle: String,
    pub thumbnail_url: Option<String>,
    pub video_count_text: String,
    pub privacy: Option<PlaylistPrivacy>,
    pub updated_text: String,
    pub owner_name: String,
    pub is_owned: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PlaylistsLibraryFilter {
    #[default]
    RecentlyAdded,
    Playlists,
    Owned,
    Saved,
}

impl PlaylistsLibraryFilter {
    pub const ALL: [Self; 4] = [
        Self::RecentlyAdded,
        Self::Playlists,
        Self::Owned,
        Self::Saved,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::RecentlyAdded => crate::i18n::t("models.playlists_filter.recently_added"),
            Self::Playlists => crate::i18n::t("models.playlists_filter.playlists"),
            Self::Owned => crate::i18n::t("models.playlists_filter.owned"),
            Self::Saved => crate::i18n::t("models.playlists_filter.saved"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PlaylistSortMode {
    #[default]
    Manual,
    DateAdded,
    Name,
    Popular,
}

impl PlaylistSortMode {
    pub const ALL: [Self; 4] = [Self::Manual, Self::DateAdded, Self::Name, Self::Popular];

    pub fn label(self) -> &'static str {
        match self {
            Self::Manual => crate::i18n::t("models.playlist_sort.manual"),
            Self::DateAdded => crate::i18n::t("models.playlist_sort.date_added"),
            Self::Name => crate::i18n::t("models.playlist_sort.name"),
            Self::Popular => crate::i18n::t("models.playlist_sort.popular"),
        }
    }

    pub fn direction_label(self, desc: bool) -> &'static str {
        match (self, desc) {
            (Self::Manual, false) => crate::i18n::t("models.playlist_sort.dir_default"),
            (Self::Manual, true) => crate::i18n::t("models.playlist_sort.dir_reversed"),
            (Self::DateAdded, false) => crate::i18n::t("models.playlist_sort.dir_older"),
            (Self::DateAdded, true) => crate::i18n::t("models.playlist_sort.dir_newer"),
            (Self::Name, false) => crate::i18n::t("models.playlist_sort.dir_az"),
            (Self::Name, true) => crate::i18n::t("models.playlist_sort.dir_za"),
            (Self::Popular, false) => crate::i18n::t("models.playlist_sort.dir_high_low"),
            (Self::Popular, true) => crate::i18n::t("models.playlist_sort.dir_low_high"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PlaylistPrivacy {
    #[default]
    Private,
    Unlisted,
    Public,
}

impl PlaylistPrivacy {
    pub const ALL: [Self; 3] = [Self::Private, Self::Unlisted, Self::Public];

    pub fn api_value(self) -> &'static str {
        match self {
            Self::Private => "PRIVATE",
            Self::Unlisted => "UNLISTED",
            Self::Public => "PUBLIC",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Private => crate::i18n::t("models.playlist_privacy.private"),
            Self::Unlisted => crate::i18n::t("models.playlist_privacy.unlisted"),
            Self::Public => crate::i18n::t("models.playlist_privacy.public"),
        }
    }

    pub fn from_api(s: &str) -> Self {
        match s.trim().to_ascii_uppercase().as_str() {
            "PUBLIC" => Self::Public,
            "UNLISTED" => Self::Unlisted,
            _ => Self::Private,
        }
    }
}

/// Selectable playlist entry from `playlist/get_add_to_playlist`.
#[derive(Clone, Debug)]
pub struct PlaylistOption {
    pub id: String,
    pub title: String,
    pub is_added: bool,
    pub thumbnail_url: Option<String>,
}

/// Selectable audio track from adaptiveFormats (Original / Auto-dubbed).
#[derive(Clone, Debug)]
pub struct AudioTrack {
    pub id: String,
    pub label: String,
    pub is_default: bool,
    pub url: String,
    pub content_length: u64,
}

/// A selectable video stream format from InnerTube `adaptiveFormats` or `formats`.
#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct VideoFormat {
    pub itag: u64,
    pub url: String,
    pub mime: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bitrate: u64,
    pub content_length: u64,
    pub has_audio: bool,
}

impl VideoFormat {
    pub fn codec_family(&self) -> &'static str {
        if self.mime.contains("av01") {
            "AV1"
        } else if self.mime.contains("vp9") || self.mime.contains("vp09") {
            "VP9"
        } else if self.mime.contains("avc1") {
            "H.264"
        } else {
            "Video"
        }
    }

    pub fn label(&self) -> String {
        let codec = self.codec_family();
        if self.fps > 30 {
            format!("{}p{} ({codec})", self.height, self.fps)
        } else {
            format!("{}p ({codec})", self.height)
        }
    }

    /// Standard YouTube resolution class (e.g. 2160, 1440, 1080, 720, 480, 360, 240, 144).
    /// Handles vertical Shorts (e.g. 1080x1920 -> 1080p) and ultrawide crops (e.g. 1920x800 -> 1080p).
    pub fn quality_class(&self) -> u32 {
        let short = if self.width > 0 && self.height > 0 {
            self.width.min(self.height)
        } else {
            self.height
        };
        let long = self.width.max(self.height);
        // Check long edge for ultrawide videos (e.g. 3840x1600 is 4K, 1920x816 is 1080p)
        if short >= 2100 || long >= 3800 {
            2160
        } else if short >= 1400 || long >= 2500 {
            1440
        } else if short >= 1040 || long >= 1880 {
            1080
        } else if short >= 700 || long >= 1240 {
            720
        } else if short >= 460 {
            480
        } else if short >= 340 {
            360
        } else if short >= 220 {
            240
        } else {
            144
        }
    }

    /// YouTube-style resolution label + badge (`4K`, `HD`, or `None`).
    pub fn yt_label(&self) -> (String, Option<&'static str>) {
        let q = self.quality_class();
        let text = if self.fps > 45 {
            format!("{q}p{}", self.fps)
        } else {
            format!("{q}p")
        };
        let badge = if q >= 2160 {
            Some("4K")
        } else if q >= 720 {
            Some("HD")
        } else {
            None
        };
        (text, badge)
    }
}

#[derive(Clone, Debug)]
pub struct CaptionTrack {
    pub name: String,
    pub language_code: String,
    pub vtt_url: String,
    pub is_auto: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TranscriptCue {
    pub start_secs: f64,
    pub end_secs: f64,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AspectMode {
    #[default]
    Original,
    ZoomFill,
    Stretch,
    Wide21x9,
    Wide18x9,
    SuperWide32x9,
}

impl AspectMode {
    pub const ALL: [Self; 6] = [
        Self::Original,
        Self::ZoomFill,
        Self::Stretch,
        Self::Wide21x9,
        Self::Wide18x9,
        Self::SuperWide32x9,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Original => crate::i18n::t("models.aspect_mode.original"),
            Self::ZoomFill => crate::i18n::t("models.aspect_mode.zoom_fill"),
            Self::Stretch => crate::i18n::t("models.aspect_mode.stretch"),
            Self::Wide21x9 => crate::i18n::t("models.aspect_mode.wide_21_9"),
            Self::Wide18x9 => crate::i18n::t("models.aspect_mode.wide_18_9"),
            Self::SuperWide32x9 => crate::i18n::t("models.aspect_mode.super_wide_32_9"),
        }
    }

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|&m| m == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum EqPreset {
    #[default]
    Flat,
    VoiceClarity,
    BassBoost,
    Music,
    Custom,
}

impl EqPreset {
    pub const ALL: [Self; 5] = [Self::Flat, Self::VoiceClarity, Self::BassBoost, Self::Music, Self::Custom];

    pub fn label(self) -> &'static str {
        match self {
            Self::Flat => crate::i18n::t("models.eq_preset.flat"),
            Self::VoiceClarity => crate::i18n::t("models.eq_preset.voice_clarity"),
            Self::BassBoost => crate::i18n::t("models.eq_preset.bass_boost"),
            Self::Music => crate::i18n::t("models.eq_preset.music"),
            Self::Custom => crate::i18n::t("models.eq_preset.custom"),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Flat => "flat",
            Self::VoiceClarity => "voice",
            Self::BassBoost => "bass",
            Self::Music => "music",
            Self::Custom => "custom",
        }
    }

    pub fn from_key(s: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|p| p.key() == s.trim())
            .unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SubtitleColorPreset {
    #[default]
    White,
    Yellow,
    Cyan,
    Green,
}

impl SubtitleColorPreset {
    pub const ALL: [Self; 4] = [Self::White, Self::Yellow, Self::Cyan, Self::Green];

    pub fn label(self) -> &'static str {
        match self {
            Self::White => crate::i18n::t("models.subtitle_color.white"),
            Self::Yellow => crate::i18n::t("models.subtitle_color.yellow"),
            Self::Cyan => crate::i18n::t("models.subtitle_color.cyan"),
            Self::Green => crate::i18n::t("models.subtitle_color.green"),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::White => "white",
            Self::Yellow => "yellow",
            Self::Cyan => "cyan",
            Self::Green => "green",
        }
    }

    pub fn from_key(s: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|c| c.key() == s.trim())
            .unwrap_or_default()
    }

    pub fn mpv_hex(self) -> &'static str {
        match self {
            Self::White => "#FFFFFFFF",
            Self::Yellow => "#FFFFE14D",
            Self::Cyan => "#FF78E6FF",
            Self::Green => "#FF86F0A8",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Chapter {
    pub start_secs: f64,
    pub title: String,
}

#[derive(Clone, Debug)]
pub struct CommentItem {
    pub id: String,
    pub author: String,
    pub has_reply_mention: bool,
    pub author_handle: Option<String>,
    pub author_channel_id: Option<String>,
    pub avatar_url: Option<String>,
    pub published: String,
    pub likes: String,
    pub text: String,
    pub reply_count_text: String,
    pub replies_token: Option<String>,
    pub reply_params: Option<String>,
    pub replies: Vec<CommentItem>,
    pub replies_loading: bool,
    pub is_liked: bool,
    pub like_action_params: Option<String>,
    pub unlike_action_params: Option<String>,
    pub is_pinned: bool,
    pub has_creator_heart: bool,
}

#[derive(Clone, Debug)]
pub enum LiveChatRun {
    Text(String),
    Emoji { alt: String, url: Option<String> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LiveChatKind {
    Normal,
    SuperChat { amount: String, bg_color: u32 },
    Membership { header: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiveChatEmoteCategory {
    Channel,
    YouTube,
    Standard,
}

#[derive(Clone, Debug)]
pub struct LiveChatEmote {
    pub shortcut: String,
    pub emoji_id: String,
    pub url: Option<String>,
    pub category: LiveChatEmoteCategory,
    pub is_locked: bool,
    pub search_terms: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct LiveChatPollChoice {
    pub text: String,
    pub selected: bool,
    pub vote_ratio: Option<f32>,
    pub vote_percentage: String,
    pub vote_endpoint: Option<String>,
    pub vote_payload: Option<serde_json::Value>,
}

#[derive(Clone, Debug)]
pub struct LiveChatPoll {
    pub poll_id: String,
    pub panel_id: Option<String>,
    pub question: String,
    pub author_avatar_url: Option<String>,
    pub metadata_text: String,
    pub choices: Vec<LiveChatPollChoice>,
    pub closed: bool,
}

#[derive(Clone, Debug)]
pub enum LiveChatPollAction {
    Show(LiveChatPoll),
    Update(LiveChatPoll),
    Close { panel_id: Option<String> },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedLivePollVote {
    pub key: String,
    pub choice_idx: usize,
    #[serde(default)]
    pub percentages: Vec<String>,
    #[serde(default)]
    pub ratios: Vec<Option<f32>>,
}

pub fn live_poll_vote_key(video_id: &str, poll: &LiveChatPoll) -> String {
    if !poll.poll_id.is_empty() {
        format!("{video_id}::{}", poll.poll_id)
    } else {
        format!("{video_id}::{}", poll.question)
    }
}

#[derive(Clone, Debug)]
pub struct LiveChatViewOption {
    pub title: String,
    pub subtitle: String,
    pub continuation: String,
    pub selected: bool,
}

#[derive(Clone, Debug)]
pub struct LiveChatMessage {
    pub id: String,
    pub author: String,
    pub avatar_url: Option<String>,
    pub text: String,
    pub runs: Vec<LiveChatRun>,
    pub is_owner: bool,
    pub is_mod: bool,
    pub is_member: bool,
    pub is_verified: bool,
    pub badge_url: Option<String>,
    pub badge_tooltip: Option<String>,
    pub kind: LiveChatKind,
    #[allow(dead_code)]
    pub offset_ms: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct StoryboardSpec {
    pub base_url: String,
    pub level: usize,
    pub width: u32,
    pub height: u32,
    pub count: usize,
    pub cols: usize,
    pub rows: usize,
    pub interval_ms: u64,
    pub name_template: String,
    pub sigh: String,
}

impl StoryboardSpec {
    /// Returns `(sheet_image_url, [u0, v0, u1, v1])` for `secs` into the video.
    pub fn frame_at(&self, secs: f64, duration_secs: f64) -> Option<(String, [f32; 4])> {
        if self.count == 0 || self.cols == 0 || self.rows == 0 {
            return None;
        }
        let frame_idx = if self.interval_ms > 0 {
            ((secs.max(0.0) * 1000.0) / self.interval_ms as f64).floor() as usize
        } else if duration_secs > 0.0 {
            ((secs.max(0.0) / duration_secs) * self.count as f64).floor() as usize
        } else {
            0
        }
        .min(self.count - 1);

        let per_sheet = self.cols * self.rows;
        let sheet = frame_idx / per_sheet;
        let in_sheet = frame_idx % per_sheet;
        let col = in_sheet % self.cols;
        let row = in_sheet / self.cols;

        let sheet_frames = (self.count - sheet * per_sheet).min(per_sheet);
        let sheet_rows = sheet_frames.div_ceil(self.cols).max(1);

        let name = self.name_template.replace("$M", &sheet.to_string());
        let mut url = self
            .base_url
            .replace("$L", &self.level.to_string())
            .replace("$N", &name);
        if !self.sigh.is_empty() {
            if url.contains('?') {
                url.push_str(&format!("&sigh={}", self.sigh));
            } else {
                url.push_str(&format!("?sigh={}", self.sigh));
            }
        }

        let u0 = col as f32 / self.cols as f32;
        let u1 = (col + 1) as f32 / self.cols as f32;
        let v0 = row as f32 / sheet_rows as f32;
        let v1 = (row + 1) as f32 / sheet_rows as f32;
        Some((url, [u0, v0, u1, v1]))
    }
}

/// Direct tracks whose reported durations cover a finished livestream.
#[derive(Clone, Debug)]
pub struct ReplayArchive {
    pub segments: Option<crate::live_dvr::LiveDvrInfo>,
    pub video_formats: Vec<VideoFormat>,
    pub audio_tracks: Vec<AudioTrack>,
}

/// Full watch page data for a video.
#[derive(Clone, Debug)]
pub struct WatchData {
    pub creators: Vec<VideoCreator>,
    pub id: String,
    pub title: String,
    pub channel: String,
    pub channel_id: Option<String>,
    pub channel_avatar_url: Option<String>,
    pub subscribers_text: String,
    pub views_text: String,
    pub published_text: String,
    pub likes_text: String,
    pub dislikes_text: Option<String>,
    pub is_liked: bool,
    pub is_disliked: bool,
    pub is_subscribed: bool,
    pub notifications: ChannelNotificationParams,
    pub description: String,
    pub duration_secs: f64,
    pub video_formats: Vec<VideoFormat>,
    pub audio_url: Option<String>,
    pub audio_content_length: u64,
    pub audio_tracks: Vec<AudioTrack>,
    pub replay_archive: Option<ReplayArchive>,
    pub hls_url: Option<String>,
    pub captions: Vec<CaptionTrack>,
    pub translation_languages: Vec<(String, String)>,
    pub transcript_params: Option<String>,
    pub chapters: Vec<Chapter>,
    pub heatmap: Vec<(f64, f64, f32)>,
    pub storyboard: Option<StoryboardSpec>,
    pub comments_token: Option<String>,
    pub comments_count_text: String,
    pub live_chat_token: Option<String>,
    pub related: Vec<VideoItem>,
    pub related_chips: Vec<FeedChip>,
    pub related_continuation: Option<String>,
    pub is_live: bool,
    pub live_dvr: Option<crate::live_dvr::LiveDvrInfo>,
    pub upcoming_waiting_message: Option<String>,
    pub is_members_only: bool,
    pub resume_secs: Option<f64>,
    pub loudness_db: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum UpNextFilterMode {
    #[default]
    All,
    FromChannel,
    Related,
    ForYou,
}

impl UpNextFilterMode {
    pub fn key(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::FromChannel => "from_channel",
            Self::Related => "related",
            Self::ForYou => "for_you",
        }
    }

    pub fn from_key(s: &str) -> Self {
        match s {
            "from_channel" => Self::FromChannel,
            "related" => Self::Related,
            "for_you" => Self::ForYou,
            _ => Self::All,
        }
    }

    pub fn classify_chip(title: &str, channel_name: &str) -> Option<Self> {
        let low = title.trim().to_ascii_lowercase();
        if low == "all" || low == "semua" {
            return Some(Self::All);
        }
        if low == "related" || low == "terkait" {
            return Some(Self::Related);
        }
        if low == "for you" || low == "untuk anda" {
            return Some(Self::ForYou);
        }
        let ch = channel_name.trim().to_ascii_lowercase();
        if low.starts_with("from ")
            || low.starts_with("dari ")
            || (!ch.is_empty() && low == ch)
        {
            return Some(Self::FromChannel);
        }
        None
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpNextChip {
    pub mode: UpNextFilterMode,
    pub title: String,
    pub continuation: Option<String>,
}

/// Builds the canonical ordered Up Next filter chips (`All`, `From <Channel>`,
/// `Related`, `For you`, plus any extra InnerTube topic chips with continuations).
pub fn build_up_next_chips(channel_name: &str, related_chips: &[FeedChip]) -> Vec<UpNextChip> {
    let find_tok = |target: UpNextFilterMode| -> Option<(String, Option<String>)> {
        related_chips
            .iter()
            .find(|c| UpNextFilterMode::classify_chip(&c.title, channel_name) == Some(target))
            .map(|c| (c.title.clone(), c.continuation.clone()))
    };

    let mut out = Vec::new();
    let (all_title, all_tok) =
        find_tok(UpNextFilterMode::All).unwrap_or_else(|| ("All".to_owned(), None));
    out.push(UpNextChip {
        mode: UpNextFilterMode::All,
        title: all_title,
        continuation: all_tok,
    });

    if !channel_name.trim().is_empty() && channel_name != "Unknown" {
        let (ch_title, ch_tok) = find_tok(UpNextFilterMode::FromChannel)
            .unwrap_or_else(|| (format!("From {channel_name}"), None));
        out.push(UpNextChip {
            mode: UpNextFilterMode::FromChannel,
            title: ch_title,
            continuation: ch_tok,
        });
    }

    let (rel_title, rel_tok) =
        find_tok(UpNextFilterMode::Related).unwrap_or_else(|| ("Related".to_owned(), None));
    out.push(UpNextChip {
        mode: UpNextFilterMode::Related,
        title: rel_title,
        continuation: rel_tok,
    });

    let (fy_title, fy_tok) =
        find_tok(UpNextFilterMode::ForYou).unwrap_or_else(|| ("For you".to_owned(), None));
    out.push(UpNextChip {
        mode: UpNextFilterMode::ForYou,
        title: fy_title,
        continuation: fy_tok,
    });

    for c in related_chips {
        if UpNextFilterMode::classify_chip(&c.title, channel_name).is_none()
            && c.continuation.is_some()
        {
            out.push(UpNextChip {
                mode: UpNextFilterMode::Related,
                title: c.title.clone(),
                continuation: c.continuation.clone(),
            });
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HwdecMode {
    AutoCopy,
    D3d11va,
    D3d11vaCopy,
    Nvdec,
    NvdecCopy,
    Dxva2Copy,
    Software,
}

impl HwdecMode {
    pub fn mpv_value(self) -> &'static str {
        match self {
            Self::AutoCopy => "auto-copy",
            Self::D3d11va => "d3d11va",
            Self::D3d11vaCopy => "d3d11va-copy",
            Self::Nvdec => "nvdec",
            Self::NvdecCopy => "nvdec-copy",
            Self::Dxva2Copy => "dxva2-copy",
            Self::Software => "no",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::AutoCopy => crate::i18n::t("models.hwdec.auto_copy"),
            Self::D3d11va => "D3D11VA",
            Self::D3d11vaCopy => "D3D11VA-Copy",
            Self::Nvdec => "NVDEC",
            Self::NvdecCopy => "NVDEC-Copy",
            Self::Dxva2Copy => "DXVA2-Copy",
            Self::Software => crate::i18n::t("models.hwdec.software"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HoverPreviewQuality {
    Off,
    P360,
    P480,
    P720,
}

impl HoverPreviewQuality {
    pub fn max_height(self) -> u32 {
        match self {
            Self::Off => 0,
            Self::P360 => 360,
            Self::P480 => 480,
            Self::P720 => 720,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::P360 => "360",
            Self::P480 => "480",
            Self::P720 => "720",
        }
    }

    pub fn from_key(s: &str) -> Self {
        match s {
            "off" => Self::Off,
            "360" => Self::P360,
            "720" => Self::P720,
            _ => Self::P480,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => crate::i18n::t("models.hover_preview.off"),
            Self::P360 => crate::i18n::t("models.hover_preview.p360"),
            Self::P480 => crate::i18n::t("models.hover_preview.p480"),
            Self::P720 => crate::i18n::t("models.hover_preview.p720"),
        }
    }

    pub const ALL: [Self; 4] = [Self::Off, Self::P360, Self::P480, Self::P720];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PreferredQuality {
    Best4K,
    P1440,
    P1080,
    P720,
    P480,
    P360,
}

impl PreferredQuality {
    pub fn max_height(self) -> u32 {
        match self {
            Self::Best4K => 2160,
            Self::P1440 => 1440,
            Self::P1080 => 1080,
            Self::P720 => 720,
            Self::P480 => 480,
            Self::P360 => 360,
        }
    }

    pub fn from_height(height: u32) -> Self {
        match height {
            0..=360 => Self::P360,
            361..=480 => Self::P480,
            481..=720 => Self::P720,
            721..=1080 => Self::P1080,
            1081..=1440 => Self::P1440,
            _ => Self::Best4K,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Best4K => crate::i18n::t("models.preferred_quality.best_4k"),
            Self::P1440 => crate::i18n::t("models.preferred_quality.p1440"),
            Self::P1080 => crate::i18n::t("models.preferred_quality.p1080"),
            Self::P720 => crate::i18n::t("models.preferred_quality.p720"),
            Self::P480 => crate::i18n::t("models.preferred_quality.p480"),
            Self::P360 => crate::i18n::t("models.preferred_quality.p360"),
        }
    }

    pub const ALL: [Self; 6] = [
        Self::Best4K,
        Self::P1440,
        Self::P1080,
        Self::P720,
        Self::P480,
        Self::P360,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum QualitySelectionMode {
    /// Adapts resolution on buffering up to preferred max without overwriting saved preference.
    Auto,
    /// Remembers the last resolution chosen in the player across next / auto-play videos.
    #[default]
    RememberLast,
    /// Strictly enforces Preferred max quality on every video and disables ABR auto-downgrade.
    Locked,
}

impl QualitySelectionMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => crate::i18n::t("models.quality_mode.auto"),
            Self::RememberLast => crate::i18n::t("models.quality_mode.remember_last"),
            Self::Locked => crate::i18n::t("models.quality_mode.locked"),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::RememberLast => "remember",
            Self::Locked => "locked",
        }
    }

    pub fn from_key(k: &str) -> Self {
        match k {
            "auto" => Self::Auto,
            "locked" => Self::Locked,
            _ => Self::RememberLast,
        }
    }

    pub const ALL: [Self; 3] = [Self::Auto, Self::RememberLast, Self::Locked];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PoTokenMode {
    #[default]
    Auto,
    On,
    Off,
}

impl PoTokenMode {
    pub const ALL: [Self; 3] = [Self::Auto, Self::On, Self::Off];

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => crate::i18n::t("models.po_token.auto"),
            Self::On => crate::i18n::t("models.po_token.on"),
            Self::Off => crate::i18n::t("models.po_token.off"),
        }
    }

    pub fn as_u8(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::Auto => 1,
            Self::On => 2,
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Off,
            2 => Self::On,
            _ => Self::Auto,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemeMode {
    #[default]
    System,
    Dark,
    OledBlack,
    Light,
}

impl ThemeMode {
    pub const ALL: [Self; 4] = [Self::System, Self::Dark, Self::OledBlack, Self::Light];

    pub fn label(self) -> &'static str {
        match self {
            Self::System => crate::i18n::t("models.theme_mode.system"),
            Self::Dark => crate::i18n::t("models.theme_mode.dark"),
            Self::OledBlack => crate::i18n::t("models.theme_mode.oled_black"),
            Self::Light => crate::i18n::t("models.theme_mode.light"),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Dark => "dark",
            Self::OledBlack => "oled_black",
            Self::Light => "light",
        }
    }

    pub fn from_key(s: &str) -> Self {
        let trimmed = s.trim();
        if trimmed == "oled" {
            return Self::OledBlack;
        }
        Self::ALL
            .into_iter()
            .find(|m| m.key() == trimmed)
            .unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AccentPreset {
    #[default]
    Default,
    YouTubeBlue,
    YouTubeRed,
    Emerald,
    Purple,
    Amber,
    Pink,
    Cyan,
    Custom,
}

impl AccentPreset {
    pub const ALL: [Self; 9] = [
        Self::Default,
        Self::YouTubeBlue,
        Self::YouTubeRed,
        Self::Emerald,
        Self::Purple,
        Self::Amber,
        Self::Pink,
        Self::Cyan,
        Self::Custom,
    ];

    pub const DEFAULT_CUSTOM_RGB: [u8; 3] = [62, 166, 255];

    pub fn label(self) -> &'static str {
        match self {
            Self::Default => crate::i18n::t("models.accent_preset.default"),
            Self::YouTubeBlue => crate::i18n::t("models.accent_preset.youtube_blue"),
            Self::YouTubeRed => crate::i18n::t("models.accent_preset.youtube_red"),
            Self::Emerald => crate::i18n::t("models.accent_preset.emerald"),
            Self::Purple => crate::i18n::t("models.accent_preset.purple"),
            Self::Amber => crate::i18n::t("models.accent_preset.amber"),
            Self::Pink => crate::i18n::t("models.accent_preset.pink"),
            Self::Cyan => crate::i18n::t("models.accent_preset.cyan"),
            Self::Custom => crate::i18n::t("models.accent_preset.custom"),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::YouTubeBlue => "youtube_blue",
            Self::YouTubeRed => "youtube_red",
            Self::Emerald => "emerald",
            Self::Purple => "purple",
            Self::Amber => "amber",
            Self::Pink => "pink",
            Self::Cyan => "cyan",
            Self::Custom => "custom",
        }
    }

    pub fn from_key(s: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|p| p.key() == s.trim())
            .unwrap_or_default()
    }

    /// Returns `(dark_rgb, light_rgb)` for this preset.
    pub fn rgb_pair(self, custom_rgb: [u8; 3]) -> ([u8; 3], [u8; 3]) {
        match self {
            Self::Default | Self::YouTubeBlue => ([62, 166, 255], [6, 95, 212]),
            Self::YouTubeRed => ([255, 78, 69], [204, 0, 0]),
            Self::Emerald => ([52, 211, 153], [5, 150, 105]),
            Self::Purple => ([168, 85, 247], [124, 58, 237]),
            Self::Amber => ([251, 191, 36], [217, 119, 6]),
            Self::Pink => ([251, 113, 133], [225, 29, 72]),
            Self::Cyan => ([34, 211, 238], [8, 145, 178]),
            Self::Custom => (
                ensure_dark_bg_contrast(custom_rgb),
                ensure_light_bg_contrast(custom_rgb),
            ),
        }
    }

    pub fn swatch_rgb(self, dark: bool, custom_rgb: [u8; 3]) -> [u8; 3] {
        let (d, l) = self.rgb_pair(custom_rgb);
        if dark { d } else { l }
    }
}

pub fn parse_hex_rgb(raw: &str) -> Option<[u8; 3]> {
    let hex = raw.trim().strip_prefix('#').unwrap_or(raw.trim());
    if hex.len() != 6 || !hex.is_ascii() {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some([r, g, b])
}

pub fn format_hex_rgb(rgb: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

pub const DEFAULT_ACCENT_DARK: [u8; 3] = [62, 166, 255];
pub const DEFAULT_ACCENT_LIGHT: [u8; 3] = [6, 95, 212];

/// Ensures an accent RGB color stays clearly legible against dark/OLED backgrounds.
pub fn ensure_dark_bg_contrast(rgb: [u8; 3]) -> [u8; 3] {
    let r = rgb[0] as f64 / 255.0;
    let g = rgb[1] as f64 / 255.0;
    let b = rgb[2] as f64 / 255.0;
    let luma = 0.299 * r + 0.587 * g + 0.114 * b;
    if luma >= 0.22 {
        return rgb;
    }
    let (h, s, l) = rgb_to_hsl(r, g, b);
    let (nr, ng, nb) = hsl_to_rgb(h, s, l.max(0.52));
    let out = [
        (nr * 255.0).round().clamp(0.0, 255.0) as u8,
        (ng * 255.0).round().clamp(0.0, 255.0) as u8,
        (nb * 255.0).round().clamp(0.0, 255.0) as u8,
    ];
    let nluma = 0.299 * nr + 0.587 * ng + 0.114 * nb;
    if nluma < 0.18 {
        DEFAULT_ACCENT_DARK
    } else {
        out
    }
}

/// Ensures an accent RGB color stays clearly legible against light/white backgrounds.
pub fn ensure_light_bg_contrast(rgb: [u8; 3]) -> [u8; 3] {
    let r = rgb[0] as f64 / 255.0;
    let g = rgb[1] as f64 / 255.0;
    let b = rgb[2] as f64 / 255.0;
    let luma = 0.299 * r + 0.587 * g + 0.114 * b;
    if luma <= 0.52 {
        return rgb;
    }
    let (h, s, l) = rgb_to_hsl(r, g, b);
    let (nr, ng, nb) = hsl_to_rgb(h, s.max(0.50), l.min(0.42));
    let nluma = 0.299 * nr + 0.587 * ng + 0.114 * nb;
    if nluma > 0.58 {
        DEFAULT_ACCENT_LIGHT
    } else {
        [
            (nr * 255.0).round().clamp(0.0, 255.0) as u8,
            (ng * 255.0).round().clamp(0.0, 255.0) as u8,
            (nb * 255.0).round().clamp(0.0, 255.0) as u8,
        ]
    }
}

pub fn rgb_to_hsl(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) * 0.5;
    let d = max - min;

    if d <= 1e-6 {
        return (0.0, 0.0, l);
    }

    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };

    let mut h = if (max - r).abs() < 1e-6 {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if (max - g).abs() < 1e-6 {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    h /= 6.0;

    (h.rem_euclid(1.0), s.clamp(0.0, 1.0), l.clamp(0.0, 1.0))
}

pub fn hsl_to_rgb(h: f64, s: f64, l: f64) -> (f64, f64, f64) {
    if s <= 1e-6 {
        return (l, l, l);
    }

    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;

    let r = hue_to_rgb(p, q, h + 1.0 / 3.0);
    let g = hue_to_rgb(p, q, h);
    let b = hue_to_rgb(p, q, h - 1.0 / 3.0);
    (r, g, b)
}

fn hue_to_rgb(p: f64, q: f64, mut t: f64) -> f64 {
    if t < 0.0 {
        t += 1.0;
    }
    if t > 1.0 {
        t -= 1.0;
    }
    if t < 1.0 / 6.0 {
        return p + (q - p) * 6.0 * t;
    }
    if t < 0.5 {
        return q;
    }
    if t < 2.0 / 3.0 {
        return p + (q - p) * (2.0 / 3.0 - t) * 6.0;
    }
    p
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AppLogo {
    #[default]
    GearPlay8,
    GearPure8,
    GearFine14,
    GearHub10,
    GearChunky6,
    Classic,
}

impl AppLogo {
    pub const ALL: [Self; 6] = [
        Self::GearPlay8,
        Self::GearPure8,
        Self::GearFine14,
        Self::GearHub10,
        Self::GearChunky6,
        Self::Classic,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Classic => crate::i18n::t("models.app_logo.classic"),
            Self::GearPlay8 => crate::i18n::t("models.app_logo.gear_play_8"),
            Self::GearPure8 => crate::i18n::t("models.app_logo.gear_pure_8"),
            Self::GearFine14 => crate::i18n::t("models.app_logo.gear_fine_14"),
            Self::GearHub10 => crate::i18n::t("models.app_logo.gear_hub_10"),
            Self::GearChunky6 => crate::i18n::t("models.app_logo.gear_chunky_6"),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::GearPlay8 => "gear_play_8",
            Self::GearPure8 => "gear_pure_8",
            Self::GearFine14 => "gear_fine_14",
            Self::GearHub10 => "gear_hub_10",
            Self::GearChunky6 => "gear_chunky_6",
        }
    }

    pub fn from_key(s: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|l| l.key() == s.trim())
            .unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum WindowMaterial {
    #[default]
    None,
    Acrylic,
    Mica,
    MicaAlt,
}

impl WindowMaterial {
    pub const ALL: [Self; 4] = [Self::None, Self::Acrylic, Self::Mica, Self::MicaAlt];

    pub fn label(self) -> &'static str {
        match self {
            Self::None => crate::i18n::t("models.window_material.none"),
            Self::Acrylic => crate::i18n::t("models.window_material.acrylic"),
            Self::Mica => crate::i18n::t("models.window_material.mica"),
            Self::MicaAlt => crate::i18n::t("models.window_material.mica_alt"),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Acrylic => "acrylic",
            Self::Mica => "mica",
            Self::MicaAlt => "mica_alt",
        }
    }

    pub fn from_key(s: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|m| m.key() == s.trim())
            .unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AmbientMode {
    #[default]
    SoftBlur,
    TiledBlur,
    VideoAmbilight,
    Off,
}

impl AmbientMode {
    pub const ALL: [Self; 4] = [
        Self::SoftBlur,
        Self::TiledBlur,
        Self::VideoAmbilight,
        Self::Off,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => crate::i18n::t("models.ambient_mode.off"),
            Self::SoftBlur => crate::i18n::t("models.ambient_mode.soft_blur"),
            Self::TiledBlur => crate::i18n::t("models.ambient_mode.tiled_blur"),
            Self::VideoAmbilight => crate::i18n::t("models.ambient_mode.video_ambilight"),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::SoftBlur => "soft",
            Self::TiledBlur => "tiled",
            Self::VideoAmbilight => "video_ambilight",
        }
    }

    pub fn from_key(s: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|m| m.key() == s.trim())
            .unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SpectrumTheme {
    #[default]
    WaveBars,
    SynthHorizon,
    AuroraRibbon,
    NeonBars,
    RadialHalo,
    DotMatrix,
}

impl SpectrumTheme {
    pub const ALL: [Self; 6] = [
        Self::WaveBars,
        Self::SynthHorizon,
        Self::AuroraRibbon,
        Self::NeonBars,
        Self::RadialHalo,
        Self::DotMatrix,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::WaveBars => crate::i18n::t("models.spectrum_theme.wave_bars"),
            Self::SynthHorizon => crate::i18n::t("models.spectrum_theme.synth_horizon"),
            Self::AuroraRibbon => crate::i18n::t("models.spectrum_theme.aurora_ribbon"),
            Self::NeonBars => crate::i18n::t("models.spectrum_theme.neon_bars"),
            Self::RadialHalo => crate::i18n::t("models.spectrum_theme.radial_halo"),
            Self::DotMatrix => crate::i18n::t("models.spectrum_theme.dot_matrix"),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::WaveBars => "wave_bars",
            Self::SynthHorizon => "synth_horizon",
            Self::AuroraRibbon => "aurora_ribbon",
            Self::NeonBars => "neon_bars",
            Self::RadialHalo => "radial_halo",
            Self::DotMatrix => "dot_matrix",
        }
    }

    pub fn from_key(s: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|t| t.key() == s.trim())
            .unwrap_or_default()
    }

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|&t| t == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SponsorSegment {
    pub start: f64,
    pub end: f64,
    pub video_duration: f64,
    pub category: SponsorCategory,
    pub is_poi: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SponsorAction {
    AutoSkip,
    ManualSkip,
    SeekbarOnly,
    Off,
}

impl SponsorAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::AutoSkip => crate::i18n::t("models.sponsor_action.auto_skip"),
            Self::ManualSkip => crate::i18n::t("models.sponsor_action.manual_skip"),
            Self::SeekbarOnly => crate::i18n::t("models.sponsor_action.seekbar_only"),
            Self::Off => crate::i18n::t("models.sponsor_action.off"),
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::AutoSkip => crate::i18n::t("models.sponsor_action.auto_short"),
            Self::ManualSkip => crate::i18n::t("models.sponsor_action.manual_short"),
            Self::SeekbarOnly => crate::i18n::t("models.sponsor_action.seekbar_short"),
            Self::Off => crate::i18n::t("models.sponsor_action.off_short"),
        }
    }

    pub fn show_on_seekbar(self) -> bool {
        !matches!(self, Self::Off)
    }

    pub fn allowed_for(cat: SponsorCategory) -> &'static [Self] {
        if cat.is_poi() {
            &[Self::SeekbarOnly, Self::Off]
        } else {
            &[Self::AutoSkip, Self::ManualSkip, Self::SeekbarOnly, Self::Off]
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SponsorCategory {
    Sponsor,
    SelfPromo,
    Interaction,
    Intro,
    Outro,
    Preview,
    Filler,
    #[serde(alias = "Other")]
    MusicOfftopic,
    Highlight,
}

impl SponsorCategory {
    pub const ALL: &'static [Self] = &[
        Self::Sponsor,
        Self::SelfPromo,
        Self::Interaction,
        Self::Intro,
        Self::Outro,
        Self::Preview,
        Self::Filler,
        Self::MusicOfftopic,
        Self::Highlight,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Sponsor => crate::i18n::t("models.sponsor_category.sponsor"),
            Self::SelfPromo => crate::i18n::t("models.sponsor_category.self_promo"),
            Self::Interaction => crate::i18n::t("models.sponsor_category.interaction"),
            Self::Intro => crate::i18n::t("models.sponsor_category.intro"),
            Self::Outro => crate::i18n::t("models.sponsor_category.outro"),
            Self::Preview => crate::i18n::t("models.sponsor_category.preview"),
            Self::Filler => crate::i18n::t("models.sponsor_category.filler"),
            Self::MusicOfftopic => crate::i18n::t("models.sponsor_category.music_offtopic"),
            Self::Highlight => crate::i18n::t("models.sponsor_category.highlight"),
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Sponsor => crate::i18n::t("models.sponsor_category.sponsor_short"),
            Self::SelfPromo => crate::i18n::t("models.sponsor_category.self_promo_short"),
            Self::Interaction => crate::i18n::t("models.sponsor_category.interaction_short"),
            Self::Intro => crate::i18n::t("models.sponsor_category.intro_short"),
            Self::Outro => crate::i18n::t("models.sponsor_category.outro_short"),
            Self::Preview => crate::i18n::t("models.sponsor_category.preview_short"),
            Self::Filler => crate::i18n::t("models.sponsor_category.filler_short"),
            Self::MusicOfftopic => crate::i18n::t("models.sponsor_category.music_offtopic_short"),
            Self::Highlight => crate::i18n::t("models.sponsor_category.highlight_short"),
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Sponsor => crate::i18n::t("models.sponsor_category.sponsor_desc"),
            Self::SelfPromo => crate::i18n::t("models.sponsor_category.self_promo_desc"),
            Self::Interaction => crate::i18n::t("models.sponsor_category.interaction_desc"),
            Self::Intro => crate::i18n::t("models.sponsor_category.intro_desc"),
            Self::Outro => crate::i18n::t("models.sponsor_category.outro_desc"),
            Self::Preview => crate::i18n::t("models.sponsor_category.preview_desc"),
            Self::Filler => crate::i18n::t("models.sponsor_category.filler_desc"),
            Self::MusicOfftopic => crate::i18n::t("models.sponsor_category.music_offtopic_desc"),
            Self::Highlight => crate::i18n::t("models.sponsor_category.highlight_desc"),
        }
    }

    pub fn color_rgb(self) -> [u8; 3] {
        match self {
            Self::Sponsor => [0, 212, 0],
            Self::SelfPromo => [255, 255, 0],
            Self::Interaction => [204, 0, 255],
            Self::Intro => [0, 255, 255],
            Self::Outro => [77, 139, 255],
            Self::Preview => [0, 143, 214],
            Self::Filler => [168, 85, 247],
            Self::MusicOfftopic => [255, 153, 0],
            Self::Highlight => [255, 22, 132],
        }
    }

    pub fn is_poi(self) -> bool {
        matches!(self, Self::Highlight)
    }

    pub fn default_action(self) -> SponsorAction {
        match self {
            Self::Sponsor
            | Self::SelfPromo
            | Self::Interaction
            | Self::Intro
            | Self::Outro => SponsorAction::AutoSkip,
            Self::Preview | Self::MusicOfftopic => SponsorAction::ManualSkip,
            Self::Filler | Self::Highlight => SponsorAction::SeekbarOnly,
        }
    }

    pub fn default_rules() -> std::collections::HashMap<Self, SponsorAction> {
        Self::ALL
            .iter()
            .map(|&cat| (cat, cat.default_action()))
            .collect()
    }
}

/// Customizable keyboard shortcut binding (e.g. `"Space"`, `"Ctrl+I"`, `"Left"`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyBinding {
    pub key: String,
    #[serde(default)]
    pub ctrl: bool,
    #[serde(default)]
    pub alt: bool,
    #[serde(default)]
    pub shift: bool,
}

impl KeyBinding {
    pub fn simple(key: &str) -> Self {
        Self {
            key: key.to_owned(),
            ctrl: false,
            alt: false,
            shift: false,
        }
    }

    pub fn ctrl(key: &str) -> Self {
        Self {
            key: key.to_owned(),
            ctrl: true,
            alt: false,
            shift: false,
        }
    }

    pub fn display(&self) -> String {
        let mut parts = Vec::new();
        if self.ctrl {
            parts.push("Ctrl");
        }
        if self.alt {
            parts.push("Alt");
        }
        if self.shift {
            parts.push("Shift");
        }
        parts.push(self.key.as_str());
        parts.join("+")
    }

    #[cfg(test)]
    pub fn parse(spec: &str) -> Option<Self> {
        let mut ctrl = false;
        let mut alt = false;
        let mut shift = false;
        let mut key_part = None;
        for tok in spec.split('+').map(str::trim).filter(|t| !t.is_empty()) {
            match tok.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => ctrl = true,
                "alt" => alt = true,
                "shift" => shift = true,
                _ => key_part = Some(tok),
            }
        }
        let k = key_part?;
        let canonical = match k.to_ascii_lowercase().as_str() {
            "space" | " " => "Space".to_owned(),
            "left" | "arrowleft" => "Left".to_owned(),
            "right" | "arrowright" => "Right".to_owned(),
            "up" | "arrowup" => "Up".to_owned(),
            "down" | "arrowdown" => "Down".to_owned(),
            "enter" | "return" => "Enter".to_owned(),
            "," | "comma" => ",".to_owned(),
            "." | "period" => ".".to_owned(),
            other if other.len() == 1 => other.to_ascii_uppercase(),
            other => {
                let mut ch = other.chars();
                let first = ch.next()?.to_ascii_uppercase();
                format!("{first}{}", ch.as_str())
            }
        };
        Some(Self {
            key: canonical,
            ctrl,
            alt,
            shift,
        })
    }

    #[cfg(feature = "egui")]
    pub fn egui_key(&self) -> Option<egui::Key> {
        match self.key.as_str() {
            "Space" => Some(egui::Key::Space),
            "Left" => Some(egui::Key::ArrowLeft),
            "Right" => Some(egui::Key::ArrowRight),
            "Up" => Some(egui::Key::ArrowUp),
            "Down" => Some(egui::Key::ArrowDown),
            "Enter" => Some(egui::Key::Enter),
            "," | "Comma" => Some(egui::Key::Comma),
            "." | "Period" => Some(egui::Key::Period),
            s => egui::Key::from_name(s),
        }
    }

    #[cfg(feature = "egui")]
    pub fn key_name(key: egui::Key) -> &'static str {
        match key {
            egui::Key::Space => "Space",
            egui::Key::ArrowLeft => "Left",
            egui::Key::ArrowRight => "Right",
            egui::Key::ArrowUp => "Up",
            egui::Key::ArrowDown => "Down",
            egui::Key::Comma => ",",
            egui::Key::Period => ".",
            _ => key.name(),
        }
    }

    #[cfg(feature = "egui")]
    pub fn matches(&self, input: &egui::InputState) -> bool {
        let Some(k) = self.egui_key() else {
            return false;
        };
        input.key_pressed(k)
            && input.modifiers.ctrl == self.ctrl
            && input.modifiers.alt == self.alt
            && input.modifiers.shift == self.shift
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShortcutConfig {
    pub play_pause: KeyBinding,
    pub play_pause_alt: KeyBinding,
    pub seek_back: KeyBinding,
    pub seek_forward: KeyBinding,
    pub seek_back_big: KeyBinding,
    pub seek_forward_big: KeyBinding,
    pub mute: KeyBinding,
    pub theater: KeyBinding,
    pub fullscreen: KeyBinding,
    pub volume_up: KeyBinding,
    pub volume_down: KeyBinding,
    pub stats_for_nerds: KeyBinding,
    pub toggle_captions: KeyBinding,
    pub screenshot: KeyBinding,
    pub frame_back: KeyBinding,
    pub frame_forward: KeyBinding,
    pub ab_loop: KeyBinding,
}

impl Default for ShortcutConfig {
    fn default() -> Self {
        Self {
            play_pause: KeyBinding::simple("Space"),
            play_pause_alt: KeyBinding::simple("K"),
            seek_back: KeyBinding::simple("Left"),
            seek_forward: KeyBinding::simple("Right"),
            seek_back_big: KeyBinding::simple("J"),
            seek_forward_big: KeyBinding::simple("L"),
            mute: KeyBinding::simple("M"),
            theater: KeyBinding::simple("T"),
            fullscreen: KeyBinding::simple("F"),
            volume_up: KeyBinding::simple("Up"),
            volume_down: KeyBinding::simple("Down"),
            stats_for_nerds: KeyBinding::ctrl("I"),
            toggle_captions: KeyBinding::simple("C"),
            screenshot: KeyBinding::ctrl("S"),
            frame_back: KeyBinding::simple(","),
            frame_forward: KeyBinding::simple("."),
            ab_loop: KeyBinding::simple("B"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcutSlot {
    PlayPause,
    PlayPauseAlt,
    SeekBack,
    SeekForward,
    SeekBackBig,
    SeekForwardBig,
    Mute,
    Theater,
    Fullscreen,
    VolumeUp,
    VolumeDown,
    StatsForNerds,
    ToggleCaptions,
    Screenshot,
    FrameBack,
    FrameForward,
    AbLoop,
}

impl ShortcutSlot {
    pub const ALL: &'static [Self] = &[
        Self::PlayPause,
        Self::PlayPauseAlt,
        Self::SeekBack,
        Self::SeekForward,
        Self::SeekBackBig,
        Self::SeekForwardBig,
        Self::Mute,
        Self::Theater,
        Self::Fullscreen,
        Self::VolumeUp,
        Self::VolumeDown,
        Self::StatsForNerds,
        Self::ToggleCaptions,
        Self::Screenshot,
        Self::FrameBack,
        Self::FrameForward,
        Self::AbLoop,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::PlayPause => crate::i18n::t("models.shortcuts.play_pause"),
            Self::PlayPauseAlt => crate::i18n::t("models.shortcuts.play_pause_alt"),
            Self::SeekBack => crate::i18n::t("models.shortcuts.seek_back"),
            Self::SeekForward => crate::i18n::t("models.shortcuts.seek_forward"),
            Self::SeekBackBig => crate::i18n::t("models.shortcuts.seek_back_big"),
            Self::SeekForwardBig => crate::i18n::t("models.shortcuts.seek_forward_big"),
            Self::Mute => crate::i18n::t("models.shortcuts.mute"),
            Self::Theater => crate::i18n::t("models.shortcuts.theater"),
            Self::Fullscreen => crate::i18n::t("models.shortcuts.fullscreen"),
            Self::VolumeUp => crate::i18n::t("models.shortcuts.volume_up"),
            Self::VolumeDown => crate::i18n::t("models.shortcuts.volume_down"),
            Self::StatsForNerds => crate::i18n::t("models.shortcuts.stats_for_nerds"),
            Self::ToggleCaptions => crate::i18n::t("models.shortcuts.toggle_captions"),
            Self::Screenshot => crate::i18n::t("models.shortcuts.screenshot"),
            Self::FrameBack => crate::i18n::t("models.shortcuts.frame_back"),
            Self::FrameForward => crate::i18n::t("models.shortcuts.frame_forward"),
            Self::AbLoop => crate::i18n::t("models.shortcuts.ab_loop"),
        }
    }
}

impl ShortcutConfig {
    pub fn get(&self, slot: ShortcutSlot) -> &KeyBinding {
        match slot {
            ShortcutSlot::PlayPause => &self.play_pause,
            ShortcutSlot::PlayPauseAlt => &self.play_pause_alt,
            ShortcutSlot::SeekBack => &self.seek_back,
            ShortcutSlot::SeekForward => &self.seek_forward,
            ShortcutSlot::SeekBackBig => &self.seek_back_big,
            ShortcutSlot::SeekForwardBig => &self.seek_forward_big,
            ShortcutSlot::Mute => &self.mute,
            ShortcutSlot::Theater => &self.theater,
            ShortcutSlot::Fullscreen => &self.fullscreen,
            ShortcutSlot::VolumeUp => &self.volume_up,
            ShortcutSlot::VolumeDown => &self.volume_down,
            ShortcutSlot::StatsForNerds => &self.stats_for_nerds,
            ShortcutSlot::ToggleCaptions => &self.toggle_captions,
            ShortcutSlot::Screenshot => &self.screenshot,
            ShortcutSlot::FrameBack => &self.frame_back,
            ShortcutSlot::FrameForward => &self.frame_forward,
            ShortcutSlot::AbLoop => &self.ab_loop,
        }
    }

    pub fn set(&mut self, slot: ShortcutSlot, binding: KeyBinding) {
        match slot {
            ShortcutSlot::PlayPause => self.play_pause = binding,
            ShortcutSlot::PlayPauseAlt => self.play_pause_alt = binding,
            ShortcutSlot::SeekBack => self.seek_back = binding,
            ShortcutSlot::SeekForward => self.seek_forward = binding,
            ShortcutSlot::SeekBackBig => self.seek_back_big = binding,
            ShortcutSlot::SeekForwardBig => self.seek_forward_big = binding,
            ShortcutSlot::Mute => self.mute = binding,
            ShortcutSlot::Theater => self.theater = binding,
            ShortcutSlot::Fullscreen => self.fullscreen = binding,
            ShortcutSlot::VolumeUp => self.volume_up = binding,
            ShortcutSlot::VolumeDown => self.volume_down = binding,
            ShortcutSlot::StatsForNerds => self.stats_for_nerds = binding,
            ShortcutSlot::ToggleCaptions => self.toggle_captions = binding,
            ShortcutSlot::Screenshot => self.screenshot = binding,
            ShortcutSlot::FrameBack => self.frame_back = binding,
            ShortcutSlot::FrameForward => self.frame_forward = binding,
            ShortcutSlot::AbLoop => self.ab_loop = binding,
        }
    }
}

impl SponsorSegment {
    pub fn fits(&self, duration: f64) -> bool {
        if duration <= 0.0 {
            return true;
        }
        if self.start >= duration + 1.0 {
            return false;
        }
        if self.video_duration <= 0.0 {
            return true;
        }
        // Tolerate minor HLS/DASH container or re-encode duration deltas (up to 5%, min 10s, max 45s)
        // while still rejecting segments submitted against a completely different cut.
        let tol = (duration * 0.05).clamp(10.0, 45.0);
        (self.video_duration - duration).abs() <= tol
    }
}

/// Recommendation strategy for the Shorts tab & infinite reel queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ShortsFeedMode {
    /// YouTube's native evolving Shorts recommendation algorithm (doomscroll / discovery).
    #[default]
    Recommended,
    /// Prioritize Shorts uploaded by your subscribed channels.
    Subscriptions,
}

impl ShortsFeedMode {
    pub const ALL: [Self; 2] = [Self::Recommended, Self::Subscriptions];

    pub fn label(self) -> &'static str {
        match self {
            Self::Recommended => crate::i18n::t("models.shorts_feed.recommended"),
            Self::Subscriptions => crate::i18n::t("models.shorts_feed.subscriptions"),
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Recommended => crate::i18n::t("models.shorts_feed.recommended_short"),
            Self::Subscriptions => crate::i18n::t("models.shorts_feed.subscriptions_short"),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Recommended => "recommended",
            Self::Subscriptions => "subscriptions",
        }
    }

    pub fn from_key(s: &str) -> Self {
        match s {
            "subscriptions" | "subs" => Self::Subscriptions,
            _ => Self::Recommended,
        }
    }
}

/// App-local record of a played playlist or YouTube Mix so users can resume
/// listening directly from History without revisiting the source channel.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct PlaylistHistoryEntry {
    pub browse_id: String,
    pub title: String,
    #[serde(default)]
    pub owner_name: String,
    #[serde(default)]
    pub owner_channel_id: Option<String>,
    #[serde(default)]
    pub thumbnail_url: Option<String>,
    #[serde(default)]
    pub video_count_text: String,
    #[serde(default)]
    pub last_video_id: Option<String>,
    #[serde(default)]
    pub last_video_title: Option<String>,
    #[serde(default)]
    pub last_played_unix: u64,
    #[serde(default)]
    pub is_mix: bool,
}

/// Canonical comparison key for playlist IDs (`VLPL...` and `PL...` refer to the same playlist).
pub fn normalize_playlist_history_id(id: &str) -> &str {
    let trimmed = id.trim();
    trimmed.strip_prefix("VL").unwrap_or(trimmed)
}

/// Inserts or promotes a played playlist in `entries`, merging non-empty metadata
/// with any existing record and capping history at 100 entries.
pub fn upsert_playlist_history(
    entries: &mut Vec<PlaylistHistoryEntry>,
    mut incoming: PlaylistHistoryEntry,
) {
    let incoming_key = normalize_playlist_history_id(&incoming.browse_id).to_owned();
    if incoming_key.is_empty() {
        return;
    }
    if let Some(pos) = entries
        .iter()
        .position(|e| normalize_playlist_history_id(&e.browse_id) == incoming_key)
    {
        let prev = entries.remove(pos);
        if incoming.title.trim().is_empty() {
            incoming.title = prev.title;
        }
        if incoming.owner_name.trim().is_empty() {
            incoming.owner_name = prev.owner_name;
        }
        if incoming.owner_channel_id.is_none() {
            incoming.owner_channel_id = prev.owner_channel_id;
        }
        if incoming.thumbnail_url.is_none() {
            incoming.thumbnail_url = prev.thumbnail_url;
        }
        if incoming.video_count_text.trim().is_empty() {
            incoming.video_count_text = prev.video_count_text;
        }
        if incoming.last_video_id.is_none() {
            incoming.last_video_id = prev.last_video_id;
        }
        if incoming.last_video_title.is_none() {
            incoming.last_video_title = prev.last_video_title;
        }
        incoming.is_mix = incoming.is_mix || prev.is_mix;
        if incoming.last_played_unix == 0 {
            incoming.last_played_unix = prev.last_played_unix;
        }
    }
    if incoming.title.trim().is_empty() {
        incoming.title = incoming_key;
    }
    entries.insert(0, incoming);
    entries.truncate(100);
}

/// Persisted snapshot of active watch tab(s) for crash-safe / restart resume.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LastWatched {
    pub id: String,
    pub title: String,
    pub channel: String,
    pub thumbnail_url: String,
    pub position_secs: f64,
    pub duration_secs: f64,
    #[serde(default)]
    pub second_tab: Option<Box<LastWatched>>,
    #[serde(default)]
    pub extra_tabs: Vec<LastWatched>,
    #[serde(default)]
    pub active_tab: u8,
    #[serde(default)]
    pub queue: Vec<VideoItem>,
    #[serde(default)]
    pub queue_history: Vec<VideoItem>,
    #[serde(default)]
    pub volume: Option<f64>,
    #[serde(default)]
    pub muted: bool,
}

/// Official YouTube Explore category hubs (each respects `WebConfig.gl` region).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ExploreCategory {
    #[default]
    All,
    Music,
    Gaming,
    Live,
    News,
    Sports,
}

impl ExploreCategory {
    pub const ALL: [Self; 6] = [
        Self::All,
        Self::Music,
        Self::Gaming,
        Self::Live,
        Self::News,
        Self::Sports,
    ];

    pub fn browse_id(self) -> Option<&'static str> {
        match self {
            Self::All => None,
            Self::Music => Some("UC-9-kyTW8ZkZNDHQJ6FgpwQ"),
            Self::Gaming => Some("UCOpNcN46UbXVtpKMrmU4Abg"),
            Self::Live => Some("UC4R8DWoMoI7CAwX8_LjQHig"),
            Self::News => Some("UCYfdidRxbB8Qhf0Nx7ioOYw"),
            Self::Sports => Some("UCEgdi0XIXXZ-qJOFPf4JSKw"),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => crate::i18n::t("common.all"),
            Self::Music => crate::i18n::t("pages.explore.music"),
            Self::Gaming => crate::i18n::t("pages.explore.gaming"),
            Self::Live => crate::i18n::t("pages.explore.live"),
            Self::News => crate::i18n::t("pages.explore.news"),
            Self::Sports => crate::i18n::t("pages.explore.sports"),
        }
    }
}

/// Locally blocked channel entry persisted in user settings.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BlockedChannel {
    #[serde(default)]
    pub channel_id: Option<String>,
    pub name: String,
}

impl BlockedChannel {
    pub fn from_video(item: &VideoItem) -> Option<Self> {
        let cid = item
            .channel_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let name = item.channel.trim().to_string();
        if cid.is_none() && name.is_empty() {
            return None;
        }
        let display_name = if name.is_empty() {
            cid.clone().unwrap_or_default()
        } else {
            name
        };
        Some(Self {
            channel_id: cid,
            name: display_name,
        })
    }

    pub fn matches(&self, channel_id: Option<&str>, name: &str) -> bool {
        if let (Some(blocked_cid), Some(cand_cid)) = (
            self.channel_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty()),
            channel_id.map(str::trim).filter(|s| !s.is_empty()),
        ) {
            if blocked_cid.eq_ignore_ascii_case(cand_cid) {
                return true;
            }
        }
        let blocked_name = self.name.trim();
        let cand_name = name.trim();
        !blocked_name.is_empty()
            && !cand_name.is_empty()
            && blocked_name.eq_ignore_ascii_case(cand_name)
    }

    pub fn same_entry(&self, other: &Self) -> bool {
        self.matches(other.channel_id.as_deref(), &other.name)
    }
}

/// Maximum characters allowed in a local subscription folder name.
pub const CHANNEL_GROUP_NAME_MAX: usize = 40;
/// Maximum number of local subscription folders.
pub const CHANNEL_GROUPS_MAX: usize = 32;

/// A channel assigned to a local subscription folder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelGroupMember {
    pub channel_id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub avatar_url: Option<String>,
}

/// Local user-defined subscription folder (e.g. *Tech*, *Music*, *Gaming*).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelGroup {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub channels: Vec<ChannelGroupMember>,
}

impl ChannelGroup {
    pub fn contains_channel(&self, channel_id: &str) -> bool {
        let cid = channel_id.trim();
        !cid.is_empty()
            && self
                .channels
                .iter()
                .any(|m| m.channel_id.eq_ignore_ascii_case(cid))
    }

    /// True when a feed item belongs to a channel in this folder (by channel ID,
    /// falling back to a case-insensitive channel name match when the ID is missing).
    pub fn matches_video(&self, item: &VideoItem) -> bool {
        if let Some(cid) = item.channel_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            if self.contains_channel(cid) {
                return true;
            }
        }
        let name = item.channel.trim();
        !name.is_empty()
            && self
                .channels
                .iter()
                .any(|m| !m.name.trim().is_empty() && m.name.trim().eq_ignore_ascii_case(name))
    }

    /// Adds the channel if absent, removes it if present. Returns `true` when it was added.
    pub fn toggle_channel(&mut self, member: ChannelGroupMember) -> bool {
        let cid = member.channel_id.trim().to_owned();
        if cid.is_empty() {
            return false;
        }
        if let Some(pos) = self
            .channels
            .iter()
            .position(|m| m.channel_id.eq_ignore_ascii_case(&cid))
        {
            self.channels.remove(pos);
            false
        } else {
            self.channels.push(ChannelGroupMember {
                channel_id: cid,
                ..member
            });
            true
        }
    }
}

/// Normalizes a user-entered folder name (trim, collapse whitespace, cap length).
pub fn sanitize_channel_group_name(raw: &str) -> Option<String> {
    let collapsed = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        return None;
    }
    Some(collapsed.chars().take(CHANNEL_GROUP_NAME_MAX).collect())
}

/// Returns a folder ID that is unique among `existing`.
pub fn new_channel_group_id(existing: &[ChannelGroup]) -> String {
    let mut n = existing.len() + 1;
    loop {
        let id = format!("grp{n}");
        if !existing.iter().any(|g| g.id == id) {
            return id;
        }
        n += 1;
    }
}

/// Validates persisted folders: drops empty/duplicate IDs and names, dedupes members.
pub fn normalize_channel_groups(groups: Vec<ChannelGroup>) -> Vec<ChannelGroup> {
    let mut out: Vec<ChannelGroup> = Vec::new();
    for mut g in groups {
        let Some(name) = sanitize_channel_group_name(&g.name) else {
            continue;
        };
        g.name = name;
        if g.id.trim().is_empty() || out.iter().any(|o| o.id == g.id) {
            g.id = new_channel_group_id(&out);
        }
        if out.iter().any(|o| o.name.eq_ignore_ascii_case(&g.name)) {
            continue;
        }
        let mut members: Vec<ChannelGroupMember> = Vec::new();
        for m in g.channels {
            let cid = m.channel_id.trim();
            if cid.is_empty() || members.iter().any(|x| x.channel_id.eq_ignore_ascii_case(cid)) {
                continue;
            }
            members.push(ChannelGroupMember {
                channel_id: cid.to_owned(),
                ..m
            });
        }
        g.channels = members;
        out.push(g);
        if out.len() >= CHANNEL_GROUPS_MAX {
            break;
        }
    }
    out
}

/// Parses comma- or newline-separated keyword tokens into deduplicated lowercase terms.
pub fn parse_filter_keywords(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    for part in raw.split([',', '\n', ';']) {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !out.iter().any(|k: &String| k.eq_ignore_ascii_case(trimmed)) {
            out.push(trimmed.to_string());
        }
    }
    out
}

pub fn matches_blocked_channel(
    blocked: &[BlockedChannel],
    channel_id: Option<&str>,
    name: &str,
) -> bool {
    blocked.iter().any(|b| b.matches(channel_id, name))
}

pub fn matches_spoiler_keyword(keywords: &[String], title: &str) -> bool {
    if keywords.is_empty() || title.trim().is_empty() {
        return false;
    }
    let title_low = title.to_ascii_lowercase();
    keywords.iter().any(|kw| {
        let k = kw.trim();
        !k.is_empty() && title_low.contains(&k.to_ascii_lowercase())
    })
}

pub fn should_hide_video_item(
    item: &VideoItem,
    hide_shorts: bool,
    title_keywords: &[String],
    blocked_channels: &[BlockedChannel],
) -> bool {
    if hide_shorts && item.is_short() {
        return true;
    }
    if matches_blocked_channel(blocked_channels, item.channel_id.as_deref(), &item.channel) {
        return true;
    }
    matches_spoiler_keyword(title_keywords, &item.title)
}

#[cfg(test)]
mod tests {
    use super::{
        KeyBinding, PlaylistHistoryEntry, ShortcutConfig, ShortcutSlot, UpNextFilterMode,
        normalize_playlist_history_id, upsert_playlist_history,
    };

    #[test]
    fn classifies_up_next_filter_chips() {
        assert_eq!(
            UpNextFilterMode::classify_chip("All", "Dr. Tirta"),
            Some(UpNextFilterMode::All)
        );
        assert_eq!(
            UpNextFilterMode::classify_chip("Semua", "Dr. Tirta"),
            Some(UpNextFilterMode::All)
        );
        assert_eq!(
            UpNextFilterMode::classify_chip("From Dr. Tirta", "Dr. Tirta"),
            Some(UpNextFilterMode::FromChannel)
        );
        assert_eq!(
            UpNextFilterMode::classify_chip("Dari Ado", "Ado"),
            Some(UpNextFilterMode::FromChannel)
        );
        assert_eq!(
            UpNextFilterMode::classify_chip("Terkait", "Ado"),
            Some(UpNextFilterMode::Related)
        );
        assert_eq!(
            UpNextFilterMode::classify_chip("Untuk Anda", "Ado"),
            Some(UpNextFilterMode::ForYou)
        );
        assert_eq!(UpNextFilterMode::classify_chip("Anime", "Ado"), None);
    }

    #[test]
    fn parses_and_formats_key_bindings() {
        let b = KeyBinding::parse("ctrl + shift + i").unwrap();
        assert!(b.ctrl);
        assert!(b.shift);
        assert!(!b.alt);
        assert_eq!(b.key, "I");
        assert_eq!(b.display(), "Ctrl+Shift+I");
        #[cfg(feature = "egui")]
        assert_eq!(b.egui_key(), Some(egui::Key::I));

        let sp = KeyBinding::parse("space").unwrap();
        assert_eq!(sp.display(), "Space");
        #[cfg(feature = "egui")]
        assert_eq!(sp.egui_key(), Some(egui::Key::Space));

        let mut cfg = ShortcutConfig::default();
        assert_eq!(cfg.get(ShortcutSlot::StatsForNerds).display(), "Ctrl+I");
        assert_eq!(cfg.get(ShortcutSlot::Screenshot).display(), "Ctrl+S");
        assert_eq!(cfg.get(ShortcutSlot::FrameBack).display(), ",");
        assert_eq!(cfg.get(ShortcutSlot::FrameForward).display(), ".");
        assert_eq!(cfg.get(ShortcutSlot::AbLoop).display(), "B");
        cfg.set(ShortcutSlot::Mute, KeyBinding::simple("N"));
        let raw = serde_json::to_string(&cfg).unwrap();
        let back: ShortcutConfig = serde_json::from_str(&raw).unwrap();
        assert_eq!(back, cfg);

        let fb = KeyBinding::parse("comma").unwrap();
        #[cfg(feature = "egui")]
        assert_eq!(fb.egui_key(), Some(egui::Key::Comma));
        let ff = KeyBinding::parse(".").unwrap();
        #[cfg(feature = "egui")]
        assert_eq!(ff.egui_key(), Some(egui::Key::Period));
        let _ = (fb, ff);
    }

    #[test]
    fn roundtrips_eq_and_subtitle_color_presets() {
        use super::{AmbientMode, EqPreset, SpectrumTheme, SubtitleColorPreset};
        for p in EqPreset::ALL {
            assert_eq!(EqPreset::from_key(p.key()), p);
        }
        for c in SubtitleColorPreset::ALL {
            assert_eq!(SubtitleColorPreset::from_key(c.key()), c);
            assert!(c.mpv_hex().starts_with('#'));
        }
        for a in AmbientMode::ALL {
            assert_eq!(AmbientMode::from_key(a.key()), a);
        }
        for s in SpectrumTheme::ALL {
            assert_eq!(SpectrumTheme::from_key(s.key()), s);
        }
        for m in super::ShortsFeedMode::ALL {
            assert_eq!(super::ShortsFeedMode::from_key(m.key()), m);
        }
        assert_eq!(super::PreferredQuality::from_height(360), super::PreferredQuality::P360);
        assert_eq!(super::PreferredQuality::from_height(480), super::PreferredQuality::P480);
        assert_eq!(super::PreferredQuality::from_height(720), super::PreferredQuality::P720);
        assert_eq!(super::PreferredQuality::from_height(1080), super::PreferredQuality::P1080);
        assert_eq!(super::PreferredQuality::from_height(1440), super::PreferredQuality::P1440);
        assert_eq!(super::PreferredQuality::from_height(2160), super::PreferredQuality::Best4K);
        for qm in super::QualitySelectionMode::ALL {
            assert_eq!(super::QualitySelectionMode::from_key(qm.key()), qm);
        }
    }

    #[test]
    fn filters_shorts_spoilers_and_blocked_channels() {
        use super::{
            BlockedChannel, VideoItem, matches_spoiler_keyword, parse_filter_keywords,
            should_hide_video_item,
        };

        let kws = parse_filter_keywords("Finale, spoiler\nLEAKED; finale ");
        assert_eq!(kws, vec!["Finale", "spoiler", "LEAKED"]);
        assert!(matches_spoiler_keyword(&kws, "Season FINALE Breakdown"));
        assert!(!matches_spoiler_keyword(&kws, "Regular Episode Review"));

        let short_item = VideoItem {
            id: "sh1".to_owned(),
            title: "Quick clip #shorts".to_owned(),
            duration_text: "Short".to_owned(),
            ..Default::default()
        };
        let regular_item = VideoItem {
            id: "v1".to_owned(),
            title: "Rust UI Deep Dive".to_owned(),
            channel: "RustLab".to_owned(),
            channel_id: Some("UC1234567890123456789012".to_owned()),
            duration_text: "12:34".to_owned(),
            ..Default::default()
        };
        let blocked = vec![BlockedChannel {
            channel_id: Some("UC1234567890123456789012".to_owned()),
            name: "RustLab".to_owned(),
        }];

        assert!(should_hide_video_item(&short_item, true, &[], &[]));
        assert!(!should_hide_video_item(&short_item, false, &[], &[]));
        assert!(should_hide_video_item(&regular_item, false, &[], &blocked));

        let same_cid_renamed = VideoItem {
            id: "v2".to_owned(),
            title: "Other Video".to_owned(),
            channel: "Renamed Channel".to_owned(),
            channel_id: Some("UC1234567890123456789012".to_owned()),
            duration_text: "8:00".to_owned(),
            ..Default::default()
        };
        assert!(should_hide_video_item(&same_cid_renamed, false, &[], &blocked));

        let name_only_blocked = vec![BlockedChannel {
            channel_id: None,
            name: "rustlab".to_owned(),
        }];
        let no_cid_item = VideoItem {
            id: "v3".to_owned(),
            title: "Test".to_owned(),
            channel: "RustLab".to_owned(),
            duration_text: "5:00".to_owned(),
            ..Default::default()
        };
        assert!(should_hide_video_item(
            &no_cid_item,
            false,
            &[],
            &name_only_blocked
        ));
    }

    #[test]
    fn channel_groups_toggle_match_and_normalize() {
        use super::{
            ChannelGroup, ChannelGroupMember, VideoItem, new_channel_group_id,
            normalize_channel_groups, sanitize_channel_group_name,
        };

        assert_eq!(sanitize_channel_group_name("   "), None);
        assert_eq!(
            sanitize_channel_group_name("  Tech   \n News ").as_deref(),
            Some("Tech News")
        );
        assert_eq!(
            sanitize_channel_group_name(&"x".repeat(80)).map(|s| s.chars().count()),
            Some(super::CHANNEL_GROUP_NAME_MAX)
        );

        let mut g = ChannelGroup {
            id: "grp1".to_owned(),
            name: "Tech".to_owned(),
            channels: Vec::new(),
        };
        let member = ChannelGroupMember {
            channel_id: " UCabc ".to_owned(),
            name: "RustLab".to_owned(),
            avatar_url: None,
        };
        assert!(g.toggle_channel(member.clone()));
        assert!(g.contains_channel("ucabc"));
        assert_eq!(g.channels[0].channel_id, "UCabc");

        let by_id = VideoItem {
            channel: "Renamed".to_owned(),
            channel_id: Some("UCabc".to_owned()),
            ..Default::default()
        };
        let by_name = VideoItem {
            channel: "rustlab".to_owned(),
            ..Default::default()
        };
        let other = VideoItem {
            channel: "Other".to_owned(),
            channel_id: Some("UCzzz".to_owned()),
            ..Default::default()
        };
        assert!(g.matches_video(&by_id));
        assert!(g.matches_video(&by_name));
        assert!(!g.matches_video(&other));

        assert!(!g.toggle_channel(member));
        assert!(g.channels.is_empty());

        assert_eq!(new_channel_group_id(&[g.clone()]), "grp2");

        let dup_member = ChannelGroupMember {
            channel_id: "UC1".to_owned(),
            name: String::new(),
            avatar_url: None,
        };
        let raw = vec![
            ChannelGroup {
                id: "grp1".to_owned(),
                name: " Music ".to_owned(),
                channels: vec![dup_member.clone(), dup_member.clone()],
            },
            ChannelGroup {
                id: "grp1".to_owned(),
                name: "Gaming".to_owned(),
                channels: Vec::new(),
            },
            ChannelGroup {
                id: "grp9".to_owned(),
                name: "music".to_owned(),
                channels: Vec::new(),
            },
            ChannelGroup {
                id: "grp10".to_owned(),
                name: "   ".to_owned(),
                channels: Vec::new(),
            },
        ];
        let norm = normalize_channel_groups(raw);
        assert_eq!(norm.len(), 2);
        assert_eq!(norm[0].name, "Music");
        assert_eq!(norm[0].channels.len(), 1);
        assert_eq!(norm[1].name, "Gaming");
        assert_ne!(norm[1].id, "grp1");
    }

    #[test]
    fn upserts_and_deduplicates_playlist_history_entries() {
        assert_eq!(normalize_playlist_history_id("VLPL123"), "PL123");
        assert_eq!(normalize_playlist_history_id("PL123"), "PL123");

        let mut list = Vec::new();
        upsert_playlist_history(
            &mut list,
            PlaylistHistoryEntry {
                browse_id: "VLPL_ABC".into(),
                title: "Chill Coding Mix".into(),
                owner_name: "Lofi Girl".into(),
                owner_channel_id: Some("UC_LOFI".into()),
                thumbnail_url: Some("https://i.ytimg.com/vi/abc/hqdefault.jpg".into()),
                video_count_text: "42 videos".into(),
                last_video_id: Some("vid_01".into()),
                last_video_title: Some("Track 1".into()),
                last_played_unix: 100,
                is_mix: false,
            },
        );
        upsert_playlist_history(
            &mut list,
            PlaylistHistoryEntry {
                browse_id: "VLPL_OTHER".into(),
                title: "Podcast Series".into(),
                last_played_unix: 200,
                ..Default::default()
            },
        );
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].browse_id, "VLPL_OTHER");

        // Re-playing PL_ABC without VL prefix and sparse metadata promotes it to top
        // while preserving existing owner, thumbnail, and count metadata.
        upsert_playlist_history(
            &mut list,
            PlaylistHistoryEntry {
                browse_id: "PL_ABC".into(),
                title: String::new(),
                last_video_id: Some("vid_12".into()),
                last_video_title: Some("Track 12".into()),
                last_played_unix: 300,
                ..Default::default()
            },
        );
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].title, "Chill Coding Mix");
        assert_eq!(list[0].owner_name, "Lofi Girl");
        assert_eq!(list[0].owner_channel_id.as_deref(), Some("UC_LOFI"));
        assert_eq!(list[0].last_video_id.as_deref(), Some("vid_12"));
        assert_eq!(list[0].last_video_title.as_deref(), Some("Track 12"));
    }
}

impl CommentItem {
    /// YouTube renders the handle but expects @UC… in the posted commentText.
    pub fn encode_reply_mention(&self, text: &str) -> Option<String> {
        let handle = self.author_handle.as_deref()?;
        let channel = self.author_channel_id.as_deref()?;
        if !channel.starts_with("UC") || channel.len() != 24
            || !channel.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        {
            return None;
        }
        let rest = text.strip_prefix(handle)?;
        if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
            return None;
        }
        Some(format!("@{channel}{rest}"))
    }
}
