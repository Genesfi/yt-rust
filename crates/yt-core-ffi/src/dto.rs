use std::collections::HashMap;

use yt_core::innertube::{
    CommentPage, FeedPage, HistoryFeedMeta, PlaylistPageMeta, SearchResultPage, WatchtimeHandle,
};
use yt_core::model::{
    AudioTrack, CaptionTrack, ChannelInfo, ChannelNotificationParams, ChannelTab, Chapter,
    CommentItem, FeedChip, NotificationLevel, NotificationMenuItem, PlaylistOption,
    PlaylistPrivacy, PlaylistSummary, SearchChannelResult, SearchDateFilter, SearchDurationFilter,
    SearchFilter, SearchSortBy, SearchTypeFilter, ShortsFeedMode, SidebarChannel,
    SubscribedChannel, TranscriptCue, VideoFormat, VideoItem, WatchData,
};

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum YtError {
    #[error("{detail}")]
    Api { detail: String },
}

impl From<anyhow::Error> for YtError {
    fn from(err: anyhow::Error) -> Self {
        Self::Api {
            detail: format!("{err:#}"),
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidAccountInfo {
    pub name: String,
    pub avatar_url: Option<String>,
    pub channel_id: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum AndroidNotificationLevel {
    All,
    Personalized,
    None,
}

impl From<NotificationLevel> for AndroidNotificationLevel {
    fn from(l: NotificationLevel) -> Self {
        match l {
            NotificationLevel::All => Self::All,
            NotificationLevel::Personalized => Self::Personalized,
            NotificationLevel::None => Self::None,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidChannelNotifications {
    pub level: AndroidNotificationLevel,
    pub all_params: Option<String>,
    pub personalized_params: Option<String>,
    pub none_params: Option<String>,
}

impl From<ChannelNotificationParams> for AndroidChannelNotifications {
    fn from(n: ChannelNotificationParams) -> Self {
        Self {
            level: n.level.into(),
            all_params: n.all_params,
            personalized_params: n.personalized_params,
            none_params: n.none_params,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidFeedChip {
    pub title: String,
    pub params: Option<String>,
    pub continuation: Option<String>,
    pub selected: bool,
}

impl From<FeedChip> for AndroidFeedChip {
    fn from(c: FeedChip) -> Self {
        Self {
            title: c.title,
            params: c.params,
            continuation: c.continuation,
            selected: c.selected,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidVideoItem {
    pub id: String,
    pub title: String,
    pub channel: String,
    pub channel_id: Option<String>,
    pub channel_avatar_url: Option<String>,
    pub views_text: String,
    pub published_text: String,
    pub duration_text: String,
    pub thumbnail_url: String,
    pub is_live: bool,
    pub is_short: bool,
    pub is_upcoming: bool,
    pub upcoming_text: String,
    pub is_members_only: bool,
    pub watched_percent: Option<f32>,
    pub playlist_browse_id: Option<String>,
    pub mix_playlist_id: Option<String>,
    pub playlist_set_video_id: Option<String>,
    pub not_interested_token: Option<String>,
    pub dont_recommend_channel_token: Option<String>,
}

impl From<VideoItem> for AndroidVideoItem {
    fn from(v: VideoItem) -> Self {
        let is_short = v.is_short();
        Self {
            id: v.id,
            title: v.title,
            channel: v.channel,
            channel_id: v.channel_id,
            channel_avatar_url: v.channel_avatar_url,
            views_text: v.views_text,
            published_text: v.published_text,
            duration_text: v.duration_text,
            thumbnail_url: v.thumbnail_url,
            is_live: v.is_live,
            is_short,
            is_upcoming: v.is_upcoming,
            upcoming_text: v.upcoming_text,
            is_members_only: v.is_members_only,
            watched_percent: v.watched_percent,
            playlist_browse_id: v.playlist_browse_id,
            mix_playlist_id: v.mix_playlist_id,
            playlist_set_video_id: v.playlist_set_video_id,
            not_interested_token: v.not_interested_token,
            dont_recommend_channel_token: v.dont_recommend_channel_token,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidFeedPage {
    pub items: Vec<AndroidVideoItem>,
    pub chips: Vec<AndroidFeedChip>,
    pub continuation: Option<String>,
    pub is_fallback_trending: bool,
}

impl From<FeedPage> for AndroidFeedPage {
    fn from(p: FeedPage) -> Self {
        Self {
            items: p.items.into_iter().map(Into::into).collect(),
            chips: p.chips.into_iter().map(Into::into).collect(),
            continuation: p.continuation,
            is_fallback_trending: p.is_fallback_trending,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidHistoryPage {
    pub items: Vec<AndroidVideoItem>,
    pub continuation: Option<String>,
    pub feedback_tokens: HashMap<String, String>,
    pub clear_token: Option<String>,
    pub pause_token: Option<String>,
    pub is_paused: bool,
}

impl AndroidHistoryPage {
    pub fn from_parts(
        feed: FeedPage,
        feedback_tokens: HashMap<String, String>,
        meta: HistoryFeedMeta,
    ) -> Self {
        Self {
            items: feed.items.into_iter().map(Into::into).collect(),
            continuation: feed.continuation,
            feedback_tokens,
            clear_token: meta.clear_token,
            pause_token: meta.pause_token,
            is_paused: meta.is_paused,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum AndroidPlaylistPrivacy {
    Private,
    Unlisted,
    Public,
}

impl From<PlaylistPrivacy> for AndroidPlaylistPrivacy {
    fn from(p: PlaylistPrivacy) -> Self {
        match p {
            PlaylistPrivacy::Private => Self::Private,
            PlaylistPrivacy::Unlisted => Self::Unlisted,
            PlaylistPrivacy::Public => Self::Public,
        }
    }
}

impl From<AndroidPlaylistPrivacy> for PlaylistPrivacy {
    fn from(p: AndroidPlaylistPrivacy) -> Self {
        match p {
            AndroidPlaylistPrivacy::Private => Self::Private,
            AndroidPlaylistPrivacy::Unlisted => Self::Unlisted,
            AndroidPlaylistPrivacy::Public => Self::Public,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidPlaylistSummary {
    pub title: String,
    pub browse_id: String,
    pub subtitle: String,
    pub thumbnail_url: Option<String>,
    pub video_count_text: String,
    pub privacy: Option<AndroidPlaylistPrivacy>,
    pub updated_text: String,
    pub owner_name: String,
    pub is_owned: bool,
}

impl From<PlaylistSummary> for AndroidPlaylistSummary {
    fn from(p: PlaylistSummary) -> Self {
        Self {
            title: p.title,
            browse_id: p.browse_id,
            subtitle: p.subtitle,
            thumbnail_url: p.thumbnail_url,
            video_count_text: p.video_count_text,
            privacy: p.privacy.map(Into::into),
            updated_text: p.updated_text,
            owner_name: p.owner_name,
            is_owned: p.is_owned,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidPlaylistPage {
    pub title: String,
    pub description: String,
    pub privacy: AndroidPlaylistPrivacy,
    pub is_editable: bool,
    pub owner_name: String,
    pub owner_channel_id: Option<String>,
    pub updated_text: String,
    pub view_count_text: String,
    pub cover_thumbnail_url: Option<String>,
    pub items: Vec<AndroidVideoItem>,
    pub continuation: Option<String>,
}

impl AndroidPlaylistPage {
    pub fn from_parts(meta: PlaylistPageMeta, feed: FeedPage) -> Self {
        Self {
            title: meta.title,
            description: meta.description,
            privacy: meta.privacy.into(),
            is_editable: meta.is_editable,
            owner_name: meta.owner_name,
            owner_channel_id: meta.owner_channel_id,
            updated_text: meta.updated_text,
            view_count_text: meta.view_count_text,
            cover_thumbnail_url: meta.cover_thumbnail_url,
            items: feed.items.into_iter().map(Into::into).collect(),
            continuation: feed.continuation,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidPlaylistOption {
    pub id: String,
    pub title: String,
    pub is_added: bool,
    pub thumbnail_url: Option<String>,
}

impl From<PlaylistOption> for AndroidPlaylistOption {
    fn from(o: PlaylistOption) -> Self {
        Self {
            id: o.id,
            title: o.title,
            is_added: o.is_added,
            thumbnail_url: o.thumbnail_url,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidNotificationItem {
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

impl From<NotificationMenuItem> for AndroidNotificationItem {
    fn from(n: NotificationMenuItem) -> Self {
        Self {
            message: n.message,
            sent_time_text: n.sent_time_text,
            section: n.section,
            channel_avatar_url: n.channel_avatar_url,
            video_thumbnail_url: n.video_thumbnail_url,
            video_id: n.video_id,
            channel_id: n.channel_id,
            read: n.read,
            is_live: n.is_live,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidNotificationsPage {
    pub items: Vec<AndroidNotificationItem>,
    pub unseen_count: u32,
    pub seen_token: Option<String>,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidSearchChannel {
    pub id: String,
    pub title: String,
    pub handle: String,
    pub subscribers_text: String,
    pub video_count_text: String,
    pub description_snippet: String,
    pub avatar_url: Option<String>,
    pub is_subscribed: bool,
}

impl From<SearchChannelResult> for AndroidSearchChannel {
    fn from(c: SearchChannelResult) -> Self {
        Self {
            id: c.id,
            title: c.title,
            handle: c.handle,
            subscribers_text: c.subscribers_text,
            video_count_text: c.video_count_text,
            description_snippet: c.description_snippet,
            avatar_url: c.avatar_url,
            is_subscribed: c.is_subscribed,
        }
    }
}

#[derive(Clone, Copy, Debug, uniffi::Enum)]
pub enum AndroidSearchType {
    All,
    Videos,
    Channels,
    Playlists,
    Live,
}

#[derive(Clone, Copy, Debug, uniffi::Enum)]
pub enum AndroidSearchDate {
    Anytime,
    LastHour,
    Today,
    ThisWeek,
    ThisMonth,
    ThisYear,
}

#[derive(Clone, Copy, Debug, uniffi::Enum)]
pub enum AndroidSearchDuration {
    Any,
    Short,
    Medium,
    Long,
}

#[derive(Clone, Copy, Debug, uniffi::Enum)]
pub enum AndroidSearchSort {
    Relevance,
    UploadDate,
    ViewCount,
    Rating,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidSearchFilter {
    pub kind: AndroidSearchType,
    pub date: AndroidSearchDate,
    pub duration: AndroidSearchDuration,
    pub sort: AndroidSearchSort,
}

impl From<AndroidSearchFilter> for SearchFilter {
    fn from(f: AndroidSearchFilter) -> Self {
        Self {
            kind: match f.kind {
                AndroidSearchType::All => SearchTypeFilter::All,
                AndroidSearchType::Videos => SearchTypeFilter::Videos,
                AndroidSearchType::Channels => SearchTypeFilter::Channels,
                AndroidSearchType::Playlists => SearchTypeFilter::Playlists,
                AndroidSearchType::Live => SearchTypeFilter::Live,
            },
            date: match f.date {
                AndroidSearchDate::Anytime => SearchDateFilter::Anytime,
                AndroidSearchDate::LastHour => SearchDateFilter::LastHour,
                AndroidSearchDate::Today => SearchDateFilter::Today,
                AndroidSearchDate::ThisWeek => SearchDateFilter::ThisWeek,
                AndroidSearchDate::ThisMonth => SearchDateFilter::ThisMonth,
                AndroidSearchDate::ThisYear => SearchDateFilter::ThisYear,
            },
            duration: match f.duration {
                AndroidSearchDuration::Any => SearchDurationFilter::Any,
                AndroidSearchDuration::Short => SearchDurationFilter::Short,
                AndroidSearchDuration::Medium => SearchDurationFilter::Medium,
                AndroidSearchDuration::Long => SearchDurationFilter::Long,
            },
            sort: match f.sort {
                AndroidSearchSort::Relevance => SearchSortBy::Relevance,
                AndroidSearchSort::UploadDate => SearchSortBy::UploadDate,
                AndroidSearchSort::ViewCount => SearchSortBy::ViewCount,
                AndroidSearchSort::Rating => SearchSortBy::Rating,
            },
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidSearchPage {
    pub channels: Vec<AndroidSearchChannel>,
    pub items: Vec<AndroidVideoItem>,
    pub chips: Vec<AndroidFeedChip>,
    pub continuation: Option<String>,
}

impl From<SearchResultPage> for AndroidSearchPage {
    fn from(p: SearchResultPage) -> Self {
        Self {
            channels: p.channels.into_iter().map(Into::into).collect(),
            items: p.items.into_iter().map(Into::into).collect(),
            chips: p.chips.into_iter().map(Into::into).collect(),
            continuation: p.continuation,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidSubscribedChannel {
    pub id: String,
    pub title: String,
    pub handle: String,
    pub subscribers_text: String,
    pub avatar_url: Option<String>,
    pub is_live: bool,
}

impl From<SidebarChannel> for AndroidSubscribedChannel {
    fn from(c: SidebarChannel) -> Self {
        Self {
            id: c.browse_id,
            title: c.name,
            handle: String::new(),
            subscribers_text: String::new(),
            avatar_url: c.avatar_url,
            is_live: c.is_live,
        }
    }
}

impl From<SubscribedChannel> for AndroidSubscribedChannel {
    fn from(c: SubscribedChannel) -> Self {
        Self {
            id: c.id,
            title: c.title,
            handle: c.handle,
            subscribers_text: c.subscribers_text,
            avatar_url: c.avatar_url,
            is_live: false,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidChannelTab {
    pub title: String,
    pub params: Option<String>,
    pub selected: bool,
}

impl From<ChannelTab> for AndroidChannelTab {
    fn from(t: ChannelTab) -> Self {
        Self {
            title: t.title,
            params: t.params,
            selected: t.selected,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidChannelInfo {
    pub id: String,
    pub name: String,
    pub handle: String,
    pub avatar_url: Option<String>,
    pub banner_url: Option<String>,
    pub subscribers_text: String,
    pub is_subscribed: bool,
    pub notifications: AndroidChannelNotifications,
    pub tabs: Vec<AndroidChannelTab>,
}

impl From<ChannelInfo> for AndroidChannelInfo {
    fn from(c: ChannelInfo) -> Self {
        Self {
            id: c.id,
            name: c.name,
            handle: c.handle,
            avatar_url: c.avatar_url,
            banner_url: c.banner_url,
            subscribers_text: c.subscribers_text,
            is_subscribed: c.is_subscribed,
            notifications: c.notifications.into(),
            tabs: c.tabs.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidChannelPage {
    pub info: AndroidChannelInfo,
    pub feed: AndroidFeedPage,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidVideoFormat {
    pub itag: u64,
    pub url: String,
    pub mime: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bitrate: u64,
    pub content_length: u64,
    pub has_audio: bool,
    pub quality_class: u32,
    pub quality_label: String,
    pub quality_badge: Option<String>,
    pub codec_family: String,
}

impl From<VideoFormat> for AndroidVideoFormat {
    fn from(f: VideoFormat) -> Self {
        let quality_class = f.quality_class();
        let (quality_label, quality_badge) = f.yt_label();
        let codec_family = f.codec_family().to_owned();
        Self {
            itag: f.itag,
            url: f.url,
            mime: f.mime,
            width: f.width,
            height: f.height,
            fps: f.fps,
            bitrate: f.bitrate,
            content_length: f.content_length,
            has_audio: f.has_audio,
            quality_class,
            quality_label,
            quality_badge: quality_badge.map(str::to_owned),
            codec_family,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidAudioTrack {
    pub id: String,
    pub label: String,
    pub is_default: bool,
    pub url: String,
    pub content_length: u64,
}

impl From<AudioTrack> for AndroidAudioTrack {
    fn from(t: AudioTrack) -> Self {
        Self {
            id: t.id,
            label: t.label,
            is_default: t.is_default,
            url: t.url,
            content_length: t.content_length,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidCaptionTrack {
    pub name: String,
    pub language_code: String,
    pub vtt_url: String,
    pub is_auto: bool,
}

impl From<CaptionTrack> for AndroidCaptionTrack {
    fn from(c: CaptionTrack) -> Self {
        Self {
            name: c.name,
            language_code: c.language_code,
            vtt_url: c.vtt_url,
            is_auto: c.is_auto,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidChapter {
    pub title: String,
    pub start_secs: f64,
}

impl From<Chapter> for AndroidChapter {
    fn from(c: Chapter) -> Self {
        Self {
            title: c.title,
            start_secs: c.start_secs,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidHeatmapPoint {
    pub start_secs: f64,
    pub end_secs: f64,
    pub intensity: f32,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidTranslationLanguage {
    pub code: String,
    pub name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum AndroidShortsFeedMode {
    Recommended,
    Subscriptions,
}

impl From<AndroidShortsFeedMode> for ShortsFeedMode {
    fn from(m: AndroidShortsFeedMode) -> Self {
        match m {
            AndroidShortsFeedMode::Recommended => Self::Recommended,
            AndroidShortsFeedMode::Subscriptions => Self::Subscriptions,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidShortsPage {
    pub items: Vec<AndroidVideoItem>,
    pub continuation: Option<String>,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidTranscriptCue {
    pub start_secs: f64,
    pub end_secs: f64,
    pub text: String,
}

impl From<TranscriptCue> for AndroidTranscriptCue {
    fn from(t: TranscriptCue) -> Self {
        Self {
            start_secs: t.start_secs,
            end_secs: t.end_secs,
            text: t.text,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidWatchData {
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
    pub notifications: AndroidChannelNotifications,
    pub description: String,
    pub duration_secs: f64,
    pub video_formats: Vec<AndroidVideoFormat>,
    pub audio_url: Option<String>,
    pub audio_tracks: Vec<AndroidAudioTrack>,
    pub hls_url: Option<String>,
    pub user_agent: String,
    pub captions: Vec<AndroidCaptionTrack>,
    pub translation_languages: Vec<AndroidTranslationLanguage>,
    pub transcript_params: Option<String>,
    pub chapters: Vec<AndroidChapter>,
    pub heatmap: Vec<AndroidHeatmapPoint>,
    pub comments_token: Option<String>,
    pub related: Vec<AndroidVideoItem>,
    pub related_chips: Vec<AndroidFeedChip>,
    pub related_continuation: Option<String>,
    pub is_live: bool,
    pub player_client_label: String,
}

impl AndroidWatchData {
    pub fn from_watch(w: WatchData, user_agent: String, player_client_label: String) -> Self {
        Self {
            id: w.id,
            title: w.title,
            channel: w.channel,
            channel_id: w.channel_id,
            channel_avatar_url: w.channel_avatar_url,
            subscribers_text: w.subscribers_text,
            views_text: w.views_text,
            published_text: w.published_text,
            likes_text: w.likes_text,
            dislikes_text: w.dislikes_text,
            is_liked: w.is_liked,
            is_disliked: w.is_disliked,
            is_subscribed: w.is_subscribed,
            notifications: w.notifications.into(),
            description: w.description,
            duration_secs: w.duration_secs,
            video_formats: w.video_formats.into_iter().map(Into::into).collect(),
            audio_url: w.audio_url,
            audio_tracks: w.audio_tracks.into_iter().map(Into::into).collect(),
            hls_url: w.hls_url,
            user_agent,
            captions: w.captions.into_iter().map(Into::into).collect(),
            translation_languages: w
                .translation_languages
                .into_iter()
                .map(|(code, name)| AndroidTranslationLanguage { code, name })
                .collect(),
            transcript_params: w.transcript_params,
            chapters: w.chapters.into_iter().map(Into::into).collect(),
            heatmap: w
                .heatmap
                .into_iter()
                .map(|(start_secs, end_secs, intensity)| AndroidHeatmapPoint {
                    start_secs,
                    end_secs,
                    intensity,
                })
                .collect(),
            comments_token: w.comments_token,
            related: w.related.into_iter().map(Into::into).collect(),
            related_chips: w.related_chips.into_iter().map(Into::into).collect(),
            related_continuation: w.related_continuation,
            is_live: w.is_live,
            player_client_label,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidWatchtimeHandle {
    pub url: Option<String>,
    pub cpn: String,
    pub flush_at: Vec<u64>,
    pub flush_every: u64,
}

impl From<WatchtimeHandle> for AndroidWatchtimeHandle {
    fn from(h: WatchtimeHandle) -> Self {
        Self {
            url: h.url,
            cpn: h.cpn,
            flush_at: h.flush_at,
            flush_every: h.flush_every,
        }
    }
}

impl From<AndroidWatchtimeHandle> for WatchtimeHandle {
    fn from(h: AndroidWatchtimeHandle) -> Self {
        Self {
            url: h.url,
            cpn: h.cpn,
            flush_at: h.flush_at,
            flush_every: h.flush_every,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidCommentItem {
    pub id: String,
    pub author: String,
    pub avatar_url: Option<String>,
    pub published_text: String,
    pub text: String,
    pub likes_text: String,
    pub reply_count_text: String,
    pub replies_token: Option<String>,
    pub reply_params: Option<String>,
    pub is_liked: bool,
    pub like_action_params: Option<String>,
    pub unlike_action_params: Option<String>,
    pub is_pinned: bool,
    pub is_hearted: bool,
}

impl From<CommentItem> for AndroidCommentItem {
    fn from(c: CommentItem) -> Self {
        Self {
            id: c.id,
            author: c.author,
            avatar_url: c.avatar_url,
            published_text: c.published,
            text: c.text,
            likes_text: c.likes,
            reply_count_text: c.reply_count_text,
            replies_token: c.replies_token,
            reply_params: c.reply_params,
            is_liked: c.is_liked,
            like_action_params: c.like_action_params,
            unlike_action_params: c.unlike_action_params,
            is_pinned: c.is_pinned,
            is_hearted: c.has_creator_heart,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidCommentSortOption {
    pub label: String,
    pub token: String,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidCommentPage {
    pub comments: Vec<AndroidCommentItem>,
    pub next_token: Option<String>,
    pub create_params: Option<String>,
    pub sort_options: Vec<AndroidCommentSortOption>,
}

impl From<CommentPage> for AndroidCommentPage {
    fn from(p: CommentPage) -> Self {
        Self {
            comments: p.comments.into_iter().map(Into::into).collect(),
            next_token: p.next_token,
            create_params: p.create_params,
            sort_options: p
                .sort_options
                .into_iter()
                .map(|(label, token)| AndroidCommentSortOption { label, token })
                .collect(),
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidIntegrityToken {
    pub u8_expr: String,
    pub ttl_secs: u64,
}
