use yt_core::innertube::{CommentPage, FeedPage, SearchResultPage};
use yt_core::model::{
    AudioTrack, CaptionTrack, ChannelInfo, ChannelTab, Chapter, CommentItem, FeedChip,
    SearchChannelResult, SearchDateFilter, SearchDurationFilter, SearchFilter, SearchSortBy,
    SearchTypeFilter, SidebarChannel, SubscribedChannel, VideoFormat, VideoItem, WatchData,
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
    pub description: String,
    pub duration_secs: f64,
    pub video_formats: Vec<AndroidVideoFormat>,
    pub audio_url: Option<String>,
    pub audio_tracks: Vec<AndroidAudioTrack>,
    pub hls_url: Option<String>,
    pub user_agent: String,
    pub captions: Vec<AndroidCaptionTrack>,
    pub chapters: Vec<AndroidChapter>,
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
            description: w.description,
            duration_secs: w.duration_secs,
            video_formats: w.video_formats.into_iter().map(Into::into).collect(),
            audio_url: w.audio_url,
            audio_tracks: w.audio_tracks.into_iter().map(Into::into).collect(),
            hls_url: w.hls_url,
            user_agent,
            captions: w.captions.into_iter().map(Into::into).collect(),
            chapters: w.chapters.into_iter().map(Into::into).collect(),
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
pub struct AndroidCommentItem {
    pub id: String,
    pub author: String,
    pub avatar_url: Option<String>,
    pub published_text: String,
    pub text: String,
    pub likes_text: String,
    pub reply_count_text: String,
    pub replies_token: Option<String>,
    pub is_pinned: bool,
    pub is_hearted: bool,
    pub is_author_channel_owner: bool,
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
            is_pinned: c.is_pinned,
            is_hearted: c.has_creator_heart,
            is_author_channel_owner: false,
        }
    }
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct AndroidCommentPage {
    pub comments: Vec<AndroidCommentItem>,
    pub next_token: Option<String>,
}

impl From<CommentPage> for AndroidCommentPage {
    fn from(p: CommentPage) -> Self {
        Self {
            comments: p.comments.into_iter().map(Into::into).collect(),
            next_token: p.next_token,
        }
    }
}
