//! Portable backup, export, and third-party import support (`yt-rust` JSON,
//! OPML, YouTube Takeout, FreeTube, and NewPipe).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crossbeam_channel::Receiver;
use serde::{Deserialize, Serialize};

use crate::ai_cut::AiCutConfig;
use crate::autocut::AutoCutConfig;
use crate::model::{
    AccentPreset, AmbientMode, BlockedChannel, ChannelGroup, EqPreset, HoverPreviewQuality,
    HwdecMode, PoTokenMode, PreferredQuality, QualitySelectionMode, ShortcutConfig, SpectrumTheme,
    SponsorAction, SponsorCategory, SubtitleColorPreset, ThemeMode, UpNextFilterMode, VideoItem,
    WindowMaterial, format_hex_rgb, normalize_channel_groups,
};

pub const BACKUP_FORMAT_ID: &str = "yt-rust-backup";
pub const BACKUP_FORMAT_VERSION: u32 = 1;

/// Selection flags for exporting a portable `yt-rust` JSON backup.
#[derive(Clone, Copy, Debug)]
pub struct ExportSelection {
    pub settings: bool,
    pub subscriptions: bool,
    pub channel_groups: bool,
    pub watch_later: bool,
    pub history: bool,
    pub search_history: bool,
}

impl Default for ExportSelection {
    fn default() -> Self {
        Self {
            settings: true,
            subscriptions: true,
            channel_groups: true,
            watch_later: true,
            history: true,
            search_history: true,
        }
    }
}

/// Export format options for the UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ExportFormat {
    #[default]
    YtRustJson,
    Opml,
    NewPipeJson,
}

impl ExportFormat {
    pub const ALL: [Self; 3] = [Self::YtRustJson, Self::Opml, Self::NewPipeJson];

    pub fn label(self) -> &'static str {
        match self {
            Self::YtRustJson => crate::i18n::t("models.export_format.yt_rust_json"),
            Self::Opml => crate::i18n::t("models.export_format.opml"),
            Self::NewPipeJson => crate::i18n::t("models.export_format.newpipe_json"),
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::YtRustJson | Self::NewPipeJson => "json",
            Self::Opml => "opml",
        }
    }

    pub fn default_filename(self) -> &'static str {
        match self {
            Self::YtRustJson => "yt-rust-backup.json",
            Self::Opml => "yt-rust-subscriptions.opml",
            Self::NewPipeJson => "yt-rust-subscriptions-newpipe.json",
        }
    }
}

/// A subscribed channel entry in portable backups and third-party imports.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BackupSubscription {
    pub channel_id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub handle: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avatar_url: Option<String>,
}

/// Non-secret user settings included in a portable `yt-rust` JSON backup.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct BackupSettings {
    // Playback
    pub volume: f64,
    pub preferred_quality: PreferredQuality,
    pub quality_mode: QualitySelectionMode,
    pub hover_preview_quality: HoverPreviewQuality,
    pub hover_preview_muted: bool,
    pub autoplay_next: bool,
    pub default_audio_only: bool,
    pub auto_resume_on_start: bool,
    pub theater_mode: bool,
    pub up_next_mode: UpNextFilterMode,
    pub shorts_feed_mode: String,
    pub loudnorm_enabled: bool,
    pub eq_preset: EqPreset,
    pub audio_tuning: crate::mpv::AudioTuning,
    pub audio_device: String,
    pub sub_font_size: u32,
    pub sub_bg_opacity: f32,
    pub sub_color: SubtitleColorPreset,
    pub sec_sub_font_size: u32,
    pub sec_sub_bg_opacity: f32,
    pub sec_sub_color: SubtitleColorPreset,
    pub sleep_fade_enabled: bool,

    // SponsorBlock / DeArrow / RYD
    pub sponsorblock_enabled: bool,
    pub sponsorblock_rules: HashMap<SponsorCategory, SponsorAction>,
    pub sponsorblock_skip_bg: bool,
    pub sponsorblock_show_undo: bool,
    pub sponsorblock_whitelist: Vec<String>,
    pub dearrow_enabled: bool,
    pub dearrow_titles: bool,
    pub dearrow_thumbnails: bool,
    pub dearrow_feed_cards: bool,
    pub ryd_enabled: bool,

    // Appearance & Shell
    pub language: String,
    pub theme_mode: ThemeMode,
    pub accent_preset: AccentPreset,
    pub custom_accent: String,
    pub accent_from_thumbnail: bool,
    pub window_material: WindowMaterial,
    #[serde(default)]
    pub playing_tab_glow: bool,
    #[serde(skip_serializing)]
    pub tab_glow_mode: Option<String>,
    pub tab_lighting: Option<crate::ui::TabGlow>,
    pub tab_effect: Option<crate::mpv::TabEffect>,
    pub ambient_mode: AmbientMode,
    pub ambient_opacity: f32,
    pub ambient_glow: bool,
    pub audio_spectrum_enabled: bool,
    pub audio_spectrum_theme: SpectrumTheme,
    pub always_on_top: bool,
    pub close_to_tray: bool,
    pub minimize_to_tray: bool,
    pub sidebar_expanded: bool,
    pub sidebar_width: f32,
    pub show_topbar_account_name: bool,

    // Engine & Account prefs (no secrets/cookies)
    pub shared_renderer_auto: bool,
    pub video_renderer: Option<crate::decoder::Renderer>,
    pub preferred_codec: yt_core::codec::PreferredCodec,
    pub hwdec_mode: HwdecMode,
    pub po_token_mode: PoTokenMode,
    pub download_dir: String,
    pub sync_history: bool,
    pub sign_out_save_account: bool,

    // Filters & Privacy
    pub hide_shorts: bool,
    pub title_filter_keywords: Vec<String>,
    pub blocked_channels: Vec<BlockedChannel>,

    // Shortcuts & Auto-Cut (AI config without_secrets)
    pub shortcuts: ShortcutConfig,
    pub autocut_config: AutoCutConfig,
    pub ai_cut_config: AiCutConfig,
}

impl Default for BackupSettings {
    fn default() -> Self {
        Self {
            volume: 100.0,
            preferred_quality: PreferredQuality::Best4K,
            quality_mode: QualitySelectionMode::Auto,
            hover_preview_quality: HoverPreviewQuality::P480,
            hover_preview_muted: true,
            autoplay_next: true,
            default_audio_only: false,
            auto_resume_on_start: false,
            theater_mode: false,
            up_next_mode: UpNextFilterMode::All,
            shorts_feed_mode: "for_you".to_owned(),
            loudnorm_enabled: false,
            eq_preset: EqPreset::Flat,
            audio_tuning: Default::default(),
            audio_device: String::new(),
            sub_font_size: 20,
            sub_bg_opacity: 0.65,
            sub_color: SubtitleColorPreset::White,
            sec_sub_font_size: 16,
            sec_sub_bg_opacity: 0.55,
            sec_sub_color: SubtitleColorPreset::Yellow,
            sleep_fade_enabled: true,
            sponsorblock_enabled: true,
            sponsorblock_rules: SponsorCategory::default_rules(),
            sponsorblock_skip_bg: true,
            sponsorblock_show_undo: true,
            sponsorblock_whitelist: Vec::new(),
            dearrow_enabled: false,
            dearrow_titles: true,
            dearrow_thumbnails: true,
            dearrow_feed_cards: false,
            ryd_enabled: true,
            language: "auto".to_owned(),
            theme_mode: ThemeMode::default(),
            accent_preset: AccentPreset::default(),
            custom_accent: format_hex_rgb(AccentPreset::DEFAULT_CUSTOM_RGB),
            accent_from_thumbnail: false,
            window_material: WindowMaterial::default(),
            playing_tab_glow: false,
            tab_glow_mode: None,
            tab_lighting: None,
            tab_effect: None,
            ambient_mode: AmbientMode::VideoAmbilight,
            ambient_opacity: 0.35,
            ambient_glow: true,
            audio_spectrum_enabled: true,
            audio_spectrum_theme: SpectrumTheme::default(),
            always_on_top: false,
            close_to_tray: false,
            minimize_to_tray: false,
            sidebar_expanded: true,
            sidebar_width: 224.0,
            show_topbar_account_name: true,
            shared_renderer_auto: true,
            video_renderer: None,
            preferred_codec: Default::default(),
            hwdec_mode: HwdecMode::AutoCopy,
            po_token_mode: PoTokenMode::Auto,
            download_dir: String::new(),
            sync_history: true,
            sign_out_save_account: true,
            hide_shorts: false,
            title_filter_keywords: Vec::new(),
            blocked_channels: Vec::new(),
            shortcuts: ShortcutConfig::default(),
            autocut_config: AutoCutConfig::default(),
            ai_cut_config: AiCutConfig::default(),
        }
    }
}

/// Portable `yt-rust` backup file schema.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct YtRustBackup {
    pub format: String,
    pub version: u32,
    pub exported_at_unix: u64,
    pub app_version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub settings: Option<BackupSettings>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subscriptions: Vec<BackupSubscription>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub channel_groups: Vec<ChannelGroup>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub watch_later: Vec<VideoItem>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub history: Vec<VideoItem>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub resume_positions: HashMap<String, f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub search_history: Vec<String>,
}

/// Detected source format of an imported file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportSourceFormat {
    YtRustBackup,
    Opml,
    YouTubeTakeoutSubsCsv,
    YouTubeTakeoutHistoryJson,
    YouTubeTakeoutPlaylistCsv,
    FreeTubeSubscriptions,
    FreeTubePlaylists,
    FreeTubeHistory,
    NewPipeJson,
}

impl ImportSourceFormat {
    pub fn label(self) -> &'static str {
        match self {
            Self::YtRustBackup => crate::i18n::t("models.import_format.yt_rust_backup"),
            Self::Opml => crate::i18n::t("models.import_format.opml"),
            Self::YouTubeTakeoutSubsCsv => crate::i18n::t("models.import_format.yt_takeout_subs"),
            Self::YouTubeTakeoutHistoryJson => crate::i18n::t("models.import_format.yt_takeout_history"),
            Self::YouTubeTakeoutPlaylistCsv => crate::i18n::t("models.import_format.yt_takeout_playlist"),
            Self::FreeTubeSubscriptions => crate::i18n::t("models.import_format.freetube_subs"),
            Self::FreeTubePlaylists => crate::i18n::t("models.import_format.freetube_playlists"),
            Self::FreeTubeHistory => crate::i18n::t("models.import_format.freetube_history"),
            Self::NewPipeJson => crate::i18n::t("models.import_format.newpipe_json"),
        }
    }
}

/// Parsed result of an import file ready for preview and user confirmation.
#[derive(Clone, Debug)]
pub struct ImportPreview {
    pub file_name: String,
    pub source_format: ImportSourceFormat,
    pub settings: Option<BackupSettings>,
    pub subscriptions: Vec<BackupSubscription>,
    pub channel_groups: Vec<ChannelGroup>,
    pub watch_later: Vec<VideoItem>,
    pub history: Vec<VideoItem>,
    pub resume_positions: HashMap<String, f64>,
    pub search_history: Vec<String>,
    pub warnings: Vec<String>,
}

impl ImportPreview {
    pub fn has_any_data(&self) -> bool {
        self.settings.is_some()
            || !self.subscriptions.is_empty()
            || !self.channel_groups.is_empty()
            || !self.watch_later.is_empty()
            || !self.history.is_empty()
            || !self.resume_positions.is_empty()
            || !self.search_history.is_empty()
    }
}

pub fn unix_now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Exports subscriptions as a standard YouTube RSS OPML document.
pub fn export_opml(subs: &[BackupSubscription]) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<opml version=\"1.1\">\n  <body>\n    <outline text=\"YouTube Subscriptions\" title=\"YouTube Subscriptions\">\n",
    );
    for sub in subs {
        let cid = sub.channel_id.trim();
        if cid.is_empty() {
            continue;
        }
        let name = if sub.name.trim().is_empty() {
            cid
        } else {
            sub.name.trim()
        };
        let escaped_name = escape_xml_attr(name);
        let escaped_cid = escape_xml_attr(cid);
        out.push_str(&format!(
            "      <outline text=\"{escaped_name}\" title=\"{escaped_name}\" type=\"rss\" xmlUrl=\"https://www.youtube.com/feeds/videos.xml?channel_id={escaped_cid}\" />\n"
        ));
    }
    out.push_str("    </outline>\n  </body>\n</opml>\n");
    out
}

/// Exports subscriptions in NewPipe-compatible JSON format.
pub fn export_newpipe_json(subs: &[BackupSubscription]) -> Result<String, String> {
    #[derive(Serialize)]
    struct NewPipeEntry<'a> {
        service_id: u32,
        url: String,
        name: &'a str,
    }
    #[derive(Serialize)]
    struct NewPipeExport<'a> {
        app_version: &'a str,
        app_version_int: u32,
        subscriptions: Vec<NewPipeEntry<'a>>,
    }

    let entries: Vec<NewPipeEntry<'_>> = subs
        .iter()
        .filter(|s| !s.channel_id.trim().is_empty())
        .map(|s| {
            let cid = s.channel_id.trim();
            let name = if s.name.trim().is_empty() {
                cid
            } else {
                s.name.trim()
            };
            NewPipeEntry {
                service_id: 0,
                url: format!("https://www.youtube.com/channel/{cid}"),
                name,
            }
        })
        .collect();

    let payload = NewPipeExport {
        app_version: env!("CARGO_PKG_VERSION"),
        app_version_int: 0,
        subscriptions: entries,
    };
    serde_json::to_string_pretty(&payload).map_err(|e| format!("Failed to serialize NewPipe JSON: {e}"))
}

/// Reads and parses an import file from disk, auto-detecting its format.
pub fn parse_import_file(path: &Path) -> Result<ImportPreview, String> {
    let content = std::fs::read_to_string(path)
        .map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("import");
    parse_import_str(&content, name)
}

/// Parses import text content, auto-detecting `yt-rust` JSON, OPML,
/// YouTube Takeout (CSV/JSON), FreeTube (`.db`/JSON), or NewPipe JSON.
pub fn parse_import_str(content: &str, file_name_hint: &str) -> Result<ImportPreview, String> {
    let trimmed = content.trim_start_matches('\u{feff}').trim();
    if trimmed.is_empty() {
        return Err("Import file is empty".to_owned());
    }

    // 1. OPML / XML
    if trimmed.starts_with('<')
        || trimmed.contains("<opml")
        || trimmed.contains("<outline")
    {
        return parse_opml_import(trimmed, file_name_hint);
    }

    // 2. JSON or NDJSON (yt-rust, NewPipe, YouTube Takeout watch-history, FreeTube)
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        if let Some(res) = try_parse_json_or_ndjson(trimmed, file_name_hint) {
            return res;
        }
    }

    // 3. CSV (YouTube Takeout subscriptions.csv or Watch later.csv)
    if let Some(res) = try_parse_takeout_csv(trimmed, file_name_hint) {
        return res;
    }

    Err(format!(
        "Unrecognized import format for \"{file_name_hint}\". Supported: yt-rust JSON, OPML, YouTube Takeout (CSV/JSON), FreeTube (.db/JSON), NewPipe JSON."
    ))
}

fn parse_opml_import(xml: &str, file_name: &str) -> Result<ImportPreview, String> {
    let mut subs = Vec::new();
    let mut seen = HashSet::new();
    let mut warnings = Vec::new();

    let mut rest = xml;
    while let Some(idx) = rest.find("<outline") {
        rest = &rest[idx + "<outline".len()..];
        let Some(end) = rest.find('>') else {
            break;
        };
        let attrs = &rest[..end];
        rest = &rest[end + 1..];

        let xml_url = extract_xml_attr(attrs, "xmlUrl").unwrap_or_default();
        let html_url = extract_xml_attr(attrs, "htmlUrl").unwrap_or_default();
        let cid = extract_channel_id_from_url(&xml_url)
            .or_else(|| extract_channel_id_from_url(&html_url));

        let Some(channel_id) = cid else {
            continue;
        };
        if !seen.insert(channel_id.clone()) {
            continue;
        }
        let name = extract_xml_attr(attrs, "title")
            .or_else(|| extract_xml_attr(attrs, "text"))
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| channel_id.clone());

        subs.push(BackupSubscription {
            channel_id,
            name,
            handle: None,
            avatar_url: None,
        });
    }

    if subs.is_empty() {
        warnings.push("No YouTube channel IDs found in OPML <outline> elements.".to_owned());
    }

    Ok(ImportPreview {
        file_name: file_name.to_owned(),
        source_format: ImportSourceFormat::Opml,
        settings: None,
        subscriptions: subs,
        channel_groups: Vec::new(),
        watch_later: Vec::new(),
        history: Vec::new(),
        resume_positions: HashMap::new(),
        search_history: Vec::new(),
        warnings,
    })
}

fn try_parse_json_or_ndjson(
    trimmed: &str,
    file_name: &str,
) -> Option<Result<ImportPreview, String>> {
    // First try single JSON value.
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) {
        if let Some(obj) = val.as_object() {
            // A. yt-rust portable backup
            let looks_like_yt_rust = obj
                .get("format")
                .and_then(|v| v.as_str())
                .is_some_and(|f| f == BACKUP_FORMAT_ID)
                || obj.contains_key("settings")
                || obj.contains_key("channel_groups")
                || obj.contains_key("watch_later")
                || obj.contains_key("resume_positions")
                || obj.contains_key("search_history");

            if looks_like_yt_rust {
                return Some(parse_yt_rust_backup(val, file_name));
            }

            // B. NewPipe or FreeTube wrapper: { "subscriptions": [ ... ] }
            if let Some(arr) = obj.get("subscriptions").and_then(|v| v.as_array()) {
                return Some(parse_subscriptions_json_array(arr, file_name));
            }
        } else if let Some(arr) = val.as_array() {
            // C. Array: YouTube Takeout watch-history.json OR FreeTube subscriptions JSON array
            return Some(parse_json_array_auto(arr, file_name));
        }
    }

    // D. NDJSON (FreeTube .db files: one JSON object per line)
    let lines: Vec<&str> = trimmed
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && l.starts_with('{'))
        .collect();
    if !lines.is_empty() {
        let mut objects = Vec::with_capacity(lines.len());
        for line in lines {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
                objects.push(v);
            }
        }
        if !objects.is_empty() {
            return Some(parse_freetube_ndjson(&objects, file_name));
        }
    }

    None
}

fn parse_yt_rust_backup(val: serde_json::Value, file_name: &str) -> Result<ImportPreview, String> {
    let mut backup: YtRustBackup = serde_json::from_value(val)
        .map_err(|e| format!("Invalid yt-rust backup JSON: {e}"))?;
    backup.channel_groups = normalize_channel_groups(backup.channel_groups);
    let subscriptions = dedupe_subscriptions(backup.subscriptions);
    let watch_later = dedupe_videos(backup.watch_later);
    let history = dedupe_videos(backup.history);

    Ok(ImportPreview {
        file_name: file_name.to_owned(),
        source_format: ImportSourceFormat::YtRustBackup,
        settings: backup.settings,
        subscriptions,
        channel_groups: backup.channel_groups,
        watch_later,
        history,
        resume_positions: backup.resume_positions,
        search_history: backup.search_history,
        warnings: Vec::new(),
    })
}

fn parse_subscriptions_json_array(
    arr: &[serde_json::Value],
    file_name: &str,
) -> Result<ImportPreview, String> {
    let mut subs = Vec::new();
    let mut is_newpipe = false;
    for item in arr {
        let Some(obj) = item.as_object() else {
            continue;
        };
        if obj.contains_key("service_id") || obj.contains_key("url") {
            is_newpipe = true;
        }
        if let Some(sub) = subscription_from_json_obj(obj) {
            subs.push(sub);
        }
    }
    let source_format = if is_newpipe {
        ImportSourceFormat::NewPipeJson
    } else {
        ImportSourceFormat::FreeTubeSubscriptions
    };
    Ok(ImportPreview {
        file_name: file_name.to_owned(),
        source_format,
        settings: None,
        subscriptions: dedupe_subscriptions(subs),
        channel_groups: Vec::new(),
        watch_later: Vec::new(),
        history: Vec::new(),
        resume_positions: HashMap::new(),
        search_history: Vec::new(),
        warnings: Vec::new(),
    })
}

fn parse_json_array_auto(
    arr: &[serde_json::Value],
    file_name: &str,
) -> Result<ImportPreview, String> {
    let first_obj = arr.iter().find_map(|v| v.as_object());
    let looks_like_takeout_history = first_obj
        .is_some_and(|o| o.contains_key("titleUrl") || o.contains_key("header"));

    if looks_like_takeout_history {
        let mut history = Vec::new();
        for item in arr {
            let Some(obj) = item.as_object() else {
                continue;
            };
            let title_url = obj.get("titleUrl").and_then(|v| v.as_str()).unwrap_or("");
            let Some(vid) = extract_video_id_from_url(title_url) else {
                continue;
            };
            let raw_title = obj.get("title").and_then(|v| v.as_str()).unwrap_or("");
            let title = raw_title
                .strip_prefix("Watched ")
                .unwrap_or(raw_title)
                .trim()
                .to_owned();
            let (channel, channel_id) = obj
                .get("subtitles")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .and_then(|s| s.as_object())
                .map(|sub| {
                    let cname = sub
                        .get("name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim()
                        .to_owned();
                    let cid = sub
                        .get("url")
                        .and_then(|v| v.as_str())
                        .and_then(extract_channel_id_from_url);
                    (cname, cid)
                })
                .unwrap_or_default();

            history.push(VideoItem {
                id: vid.clone(),
                title: if title.is_empty() { vid.clone() } else { title },
                channel,
                channel_id,
                thumbnail_url: format!("https://i.ytimg.com/vi/{vid}/hqdefault.jpg"),
                ..Default::default()
            });
        }
        return Ok(ImportPreview {
            file_name: file_name.to_owned(),
            source_format: ImportSourceFormat::YouTubeTakeoutHistoryJson,
            settings: None,
            subscriptions: Vec::new(),
            channel_groups: Vec::new(),
            watch_later: Vec::new(),
            history: dedupe_videos(history),
            resume_positions: HashMap::new(),
            search_history: Vec::new(),
            warnings: Vec::new(),
        });
    }

    // Otherwise treat as subscriptions JSON array (FreeTube / NewPipe)
    parse_subscriptions_json_array(arr, file_name)
}

fn parse_freetube_ndjson(
    objects: &[serde_json::Value],
    file_name: &str,
) -> Result<ImportPreview, String> {
    let mut subs = Vec::new();
    let mut watch_later = Vec::new();
    let mut history = Vec::new();
    let mut detected = ImportSourceFormat::FreeTubeSubscriptions;

    for val in objects {
        let Some(obj) = val.as_object() else {
            continue;
        };
        // FreeTube playlists.db: { "playlistName": "...", "videos": [...] }
        if let Some(videos) = obj.get("videos").and_then(|v| v.as_array()) {
            detected = ImportSourceFormat::FreeTubePlaylists;
            for v in videos {
                if let Some(item) = video_from_freetube_obj(v) {
                    watch_later.push(item);
                }
            }
            continue;
        }
        // FreeTube history.db: { "videoId": "...", "timeWatched": ... }
        if obj.contains_key("videoId") {
            detected = ImportSourceFormat::FreeTubeHistory;
            if let Some(item) = video_from_freetube_obj(val) {
                history.push(item);
            }
            continue;
        }
        // FreeTube subscriptions.db: { "subscriptions": [...] } OR { "id": "UC...", "name": "..." }
        if let Some(arr) = obj.get("subscriptions").and_then(|v| v.as_array()) {
            for entry in arr {
                if let Some(eobj) = entry.as_object() {
                    if let Some(sub) = subscription_from_json_obj(eobj) {
                        subs.push(sub);
                    }
                }
            }
            continue;
        }
        if let Some(sub) = subscription_from_json_obj(obj) {
            subs.push(sub);
        }
    }

    Ok(ImportPreview {
        file_name: file_name.to_owned(),
        source_format: detected,
        settings: None,
        subscriptions: dedupe_subscriptions(subs),
        channel_groups: Vec::new(),
        watch_later: dedupe_videos(watch_later),
        history: dedupe_videos(history),
        resume_positions: HashMap::new(),
        search_history: Vec::new(),
        warnings: Vec::new(),
    })
}

fn try_parse_takeout_csv(trimmed: &str, file_name: &str) -> Option<Result<ImportPreview, String>> {
    let mut lines = trimmed.lines();
    let header_line = lines.next()?.trim();
    let headers: Vec<String> = parse_csv_row(header_line)
        .into_iter()
        .map(|h| h.trim().to_ascii_lowercase())
        .collect();

    // 1. YouTube Takeout subscriptions.csv: "Channel Id,Channel Url,Channel Title"
    let cid_col = headers
        .iter()
        .position(|h| h == "channel id" || h == "channel_id");
    let url_col = headers
        .iter()
        .position(|h| h == "channel url" || h == "channel_url");
    let title_col = headers
        .iter()
        .position(|h| h == "channel title" || h == "channel_title" || h == "title" || h == "name");

    if cid_col.is_some() || url_col.is_some() {
        let mut subs = Vec::new();
        for line in lines {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let cols = parse_csv_row(line);
            let cid = cid_col
                .and_then(|i| cols.get(i))
                .map(|s| s.trim().to_owned())
                .filter(|s| s.starts_with("UC"))
                .or_else(|| {
                    url_col
                        .and_then(|i| cols.get(i))
                        .and_then(|u| extract_channel_id_from_url(u))
                });
            let Some(channel_id) = cid else {
                continue;
            };
            let name = title_col
                .and_then(|i| cols.get(i))
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| channel_id.clone());
            subs.push(BackupSubscription {
                channel_id,
                name,
                handle: None,
                avatar_url: None,
            });
        }
        return Some(Ok(ImportPreview {
            file_name: file_name.to_owned(),
            source_format: ImportSourceFormat::YouTubeTakeoutSubsCsv,
            settings: None,
            subscriptions: dedupe_subscriptions(subs),
            channel_groups: Vec::new(),
            watch_later: Vec::new(),
            history: Vec::new(),
            resume_positions: HashMap::new(),
            search_history: Vec::new(),
            warnings: Vec::new(),
        }));
    }

    // 2. YouTube Takeout playlist CSV (e.g. Watch later.csv): "Video ID,Playlist Video Creation Timestamp"
    let vid_col = headers
        .iter()
        .position(|h| h == "video id" || h == "video_id");
    if let Some(vi) = vid_col {
        let mut videos = Vec::new();
        for line in lines {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let cols = parse_csv_row(line);
            let Some(raw_id) = cols.get(vi).map(|s| s.trim()) else {
                continue;
            };
            if raw_id.is_empty() || raw_id.eq_ignore_ascii_case("video id") {
                continue;
            }
            let vid = raw_id.to_owned();
            videos.push(VideoItem {
                id: vid.clone(),
                title: format!("YouTube Video ({vid})"),
                thumbnail_url: format!("https://i.ytimg.com/vi/{vid}/hqdefault.jpg"),
                ..Default::default()
            });
        }
        return Some(Ok(ImportPreview {
            file_name: file_name.to_owned(),
            source_format: ImportSourceFormat::YouTubeTakeoutPlaylistCsv,
            settings: None,
            subscriptions: Vec::new(),
            channel_groups: Vec::new(),
            watch_later: dedupe_videos(videos),
            history: Vec::new(),
            resume_positions: HashMap::new(),
            search_history: Vec::new(),
            warnings: Vec::new(),
        }));
    }

    None
}

fn subscription_from_json_obj(
    obj: &serde_json::Map<String, serde_json::Value>,
) -> Option<BackupSubscription> {
    let channel_id = obj
        .get("channel_id")
        .or_else(|| obj.get("channelId"))
        .or_else(|| obj.get("id"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| s.starts_with("UC"))
        .map(str::to_owned)
        .or_else(|| {
            obj.get("url")
                .and_then(|v| v.as_str())
                .and_then(extract_channel_id_from_url)
        })?;

    let name = obj
        .get("name")
        .or_else(|| obj.get("title"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&channel_id)
        .to_owned();

    let avatar_url = obj
        .get("avatar_url")
        .or_else(|| obj.get("thumbnail"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);

    Some(BackupSubscription {
        channel_id,
        name,
        handle: obj
            .get("handle")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned),
        avatar_url,
    })
}

fn video_from_freetube_obj(val: &serde_json::Value) -> Option<VideoItem> {
    let obj = val.as_object()?;
    let vid = obj
        .get("videoId")
        .or_else(|| obj.get("id"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())?
        .to_owned();
    let title = obj
        .get("title")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&vid)
        .to_owned();
    let channel = obj
        .get("author")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_owned();
    let channel_id = obj
        .get("authorId")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    Some(VideoItem {
        id: vid.clone(),
        title,
        channel,
        channel_id,
        thumbnail_url: format!("https://i.ytimg.com/vi/{vid}/hqdefault.jpg"),
        ..Default::default()
    })
}

fn dedupe_subscriptions(items: Vec<BackupSubscription>) -> Vec<BackupSubscription> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for mut s in items {
        s.channel_id = s.channel_id.trim().to_owned();
        if s.channel_id.is_empty() || !seen.insert(s.channel_id.clone()) {
            continue;
        }
        out.push(s);
    }
    out
}

fn dedupe_videos(items: Vec<VideoItem>) -> Vec<VideoItem> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for v in items {
        let id = v.id.trim();
        if id.is_empty() || !seen.insert(id.to_owned()) {
            continue;
        }
        out.push(v);
    }
    out
}

fn extract_channel_id_from_url(raw: &str) -> Option<String> {
    let s = raw.trim();
    if let Some(pos) = s.find("channel_id=") {
        let rest = &s[pos + "channel_id=".len()..];
        let cid: String = rest
            .chars()
            .take_while(|c| !matches!(c, '&' | '#' | '?' | '"' | '\'' | ' '))
            .collect();
        if cid.starts_with("UC") && cid.len() >= 10 {
            return Some(cid);
        }
    }
    if let Some(pos) = s.find("/channel/") {
        let rest = &s[pos + "/channel/".len()..];
        let cid: String = rest
            .chars()
            .take_while(|c| !matches!(c, '/' | '&' | '#' | '?' | '"' | '\'' | ' '))
            .collect();
        if cid.starts_with("UC") && cid.len() >= 10 {
            return Some(cid);
        }
    }
    None
}

fn extract_video_id_from_url(raw: &str) -> Option<String> {
    let s = raw.trim();
    if let Some(pos) = s.find("v=") {
        let rest = &s[pos + 2..];
        let vid: String = rest
            .chars()
            .take_while(|c| !matches!(c, '&' | '#' | '?' | '/'))
            .collect();
        if !vid.is_empty() {
            return Some(vid);
        }
    }
    if let Some(pos) = s.find("/shorts/") {
        let rest = &s[pos + "/shorts/".len()..];
        let vid: String = rest
            .chars()
            .take_while(|c| !matches!(c, '&' | '#' | '?' | '/'))
            .collect();
        if !vid.is_empty() {
            return Some(vid);
        }
    }
    if let Some(pos) = s.find("youtu.be/") {
        let rest = &s[pos + "youtu.be/".len()..];
        let vid: String = rest
            .chars()
            .take_while(|c| !matches!(c, '&' | '#' | '?' | '/'))
            .collect();
        if !vid.is_empty() {
            return Some(vid);
        }
    }
    None
}

fn extract_xml_attr(attrs: &str, name: &str) -> Option<String> {
    let needle = format!("{name}=");
    let pos = attrs.find(&needle)?;
    let after = attrs[pos + needle.len()..].trim_start();
    let quote = after.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let inner = &after[1..];
    let end = inner.find(quote)?;
    Some(unescape_xml(&inner[..end]))
}

fn escape_xml_attr(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn unescape_xml(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
}

fn parse_csv_row(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                if in_quotes && chars.peek() == Some(&'"') {
                    cur.push('"');
                    chars.next();
                } else {
                    in_quotes = !in_quotes;
                }
            }
            ',' if !in_quotes => {
                out.push(std::mem::take(&mut cur));
            }
            _ => cur.push(c),
        }
    }
    out.push(cur);
    out
}

/// Spawns a non-blocking native Save File dialog on a background thread.
pub fn pick_export_file_async(default_name: String, extension: &'static str) -> Receiver<Option<PathBuf>> {
    let (tx, rx) = crossbeam_channel::bounded(1);
    std::thread::spawn(move || {
        let picked = native_save_file_dialog(&default_name, extension);
        let _ = tx.send(picked);
    });
    rx
}

/// Spawns a non-blocking native Open File dialog on a background thread.
pub fn pick_import_file_async() -> Receiver<Option<PathBuf>> {
    let (tx, rx) = crossbeam_channel::bounded(1);
    std::thread::spawn(move || {
        let picked = native_open_file_dialog();
        let _ = tx.send(picked);
    });
    rx
}

#[cfg(windows)]
fn native_save_file_dialog(default_name: &str, extension: &str) -> Option<PathBuf> {
    let filter: Vec<u16> = if extension.eq_ignore_ascii_case("opml") {
        to_wide_filter(&[("OPML Files (*.opml)", "*.opml"), ("All Files (*.*)", "*.*")])
    } else {
        to_wide_filter(&[("JSON Files (*.json)", "*.json"), ("All Files (*.*)", "*.*")])
    };
    win32_file_dialog(true, default_name, Some(extension), &filter)
}

#[cfg(windows)]
fn native_open_file_dialog() -> Option<PathBuf> {
    let filter = to_wide_filter(&[
        (
            "Supported Backups (*.json;*.opml;*.xml;*.csv;*.db)",
            "*.json;*.opml;*.xml;*.csv;*.db",
        ),
        ("All Files (*.*)", "*.*"),
    ]);
    win32_file_dialog(false, "", None, &filter)
}

#[cfg(windows)]
fn to_wide_filter(pairs: &[(&str, &str)]) -> Vec<u16> {
    let mut out = Vec::new();
    for (label, pat) in pairs {
        out.extend(label.encode_utf16());
        out.push(0);
        out.extend(pat.encode_utf16());
        out.push(0);
    }
    out.push(0);
    out
}

#[cfg(windows)]
fn win32_file_dialog(
    is_save: bool,
    default_name: &str,
    default_ext: Option<&str>,
    filter: &[u16],
) -> Option<PathBuf> {
    use std::ffi::c_void;

    #[repr(C)]
    struct OpenFileNameW {
        l_struct_size: u32,
        hwnd_owner: *mut c_void,
        h_instance: *mut c_void,
        lpstr_filter: *const u16,
        lpstr_custom_filter: *mut u16,
        n_max_custom_filter: u32,
        n_filter_index: u32,
        lpstr_file: *mut u16,
        n_max_file: u32,
        lpstr_file_title: *mut u16,
        n_max_file_title: u32,
        lpstr_initial_dir: *const u16,
        lpstr_title: *const u16,
        flags: u32,
        n_file_offset: u16,
        n_file_extension: u16,
        lpstr_def_ext: *const u16,
        l_cust_data: isize,
        lpfn_hook: *mut c_void,
        lp_template_name: *const u16,
        pv_reserved: *mut c_void,
        dw_reserved: u32,
        flags_ex: u32,
    }

    #[link(name = "comdlg32")]
    unsafe extern "system" {
        fn GetOpenFileNameW(lpofn: *mut OpenFileNameW) -> i32;
        fn GetSaveFileNameW(lpofn: *mut OpenFileNameW) -> i32;
    }

    const OFN_OVERWRITEPROMPT: u32 = 0x0000_0002;
    const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
    const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;
    const OFN_NOCHANGEDIR: u32 = 0x0000_0008;

    let mut buf = vec![0u16; 4096];
    for (i, ch) in default_name.encode_utf16().take(buf.len() - 1).enumerate() {
        buf[i] = ch;
    }
    let ext_w: Option<Vec<u16>> = default_ext.map(|e| e.encode_utf16().chain(Some(0)).collect());
    let title_w: Vec<u16> = if is_save {
        "Export yt-rust Backup"
    } else {
        "Import Backup or Subscriptions"
    }
    .encode_utf16()
    .chain(Some(0))
    .collect();

    let mut ofn = OpenFileNameW {
        l_struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
        hwnd_owner: std::ptr::null_mut(),
        h_instance: std::ptr::null_mut(),
        lpstr_filter: filter.as_ptr(),
        lpstr_custom_filter: std::ptr::null_mut(),
        n_max_custom_filter: 0,
        n_filter_index: 1,
        lpstr_file: buf.as_mut_ptr(),
        n_max_file: buf.len() as u32,
        lpstr_file_title: std::ptr::null_mut(),
        n_max_file_title: 0,
        lpstr_initial_dir: std::ptr::null(),
        lpstr_title: title_w.as_ptr(),
        flags: OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | if is_save {
                OFN_OVERWRITEPROMPT
            } else {
                OFN_FILEMUSTEXIST
            },
        n_file_offset: 0,
        n_file_extension: 0,
        lpstr_def_ext: ext_w.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()),
        l_cust_data: 0,
        lpfn_hook: std::ptr::null_mut(),
        lp_template_name: std::ptr::null(),
        pv_reserved: std::ptr::null_mut(),
        dw_reserved: 0,
        flags_ex: 0,
    };

    let ok = unsafe {
        if is_save {
            GetSaveFileNameW(&mut ofn)
        } else {
            GetOpenFileNameW(&mut ofn)
        }
    };
    if ok == 0 {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let path_str = String::from_utf16_lossy(&buf[..len]);
    let trimmed = path_str.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(PathBuf::from(trimmed))
    }
}

#[cfg(target_os = "macos")]
fn native_save_file_dialog(default_name: &str, _extension: &str) -> Option<PathBuf> {
    let script = format!(
        "POSIX path of (choose file name with prompt \"Export yt-rust Backup\" default name \"{}\")",
        default_name.replace('"', "\\\"")
    );
    let out = std::process::Command::new("osascript")
        .args(["-e", &script])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let p = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    (!p.is_empty()).then(|| PathBuf::from(p))
}

#[cfg(target_os = "macos")]
fn native_open_file_dialog() -> Option<PathBuf> {
    let out = std::process::Command::new("osascript")
        .args(["-e", "POSIX path of (choose file with prompt \"Import Backup or Subscriptions\")"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let p = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    (!p.is_empty()).then(|| PathBuf::from(p))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn native_save_file_dialog(default_name: &str, _extension: &str) -> Option<PathBuf> {
    if let Ok(out) = std::process::Command::new("zenity")
        .args([
            "--file-selection",
            "--save",
            "--confirm-overwrite",
            "--title=Export yt-rust Backup",
            &format!("--filename={default_name}"),
        ])
        .output()
    {
        if out.status.success() {
            let p = String::from_utf8_lossy(&out.stdout).trim().to_owned();
            if !p.is_empty() {
                return Some(PathBuf::from(p));
            }
        }
    }
    if let Ok(out) = std::process::Command::new("kdialog")
        .args(["--getsavefilename", default_name])
        .output()
    {
        if out.status.success() {
            let p = String::from_utf8_lossy(&out.stdout).trim().to_owned();
            if !p.is_empty() {
                return Some(PathBuf::from(p));
            }
        }
    }
    None
}

#[cfg(all(unix, not(target_os = "macos")))]
fn native_open_file_dialog() -> Option<PathBuf> {
    if let Ok(out) = std::process::Command::new("zenity")
        .args([
            "--file-selection",
            "--title=Import Backup or Subscriptions",
        ])
        .output()
    {
        if out.status.success() {
            let p = String::from_utf8_lossy(&out.stdout).trim().to_owned();
            if !p.is_empty() {
                return Some(PathBuf::from(p));
            }
        }
    }
    if let Ok(out) = std::process::Command::new("kdialog")
        .args(["--getopenfilename", "."])
        .output()
    {
        if out.status.success() {
            let p = String::from_utf8_lossy(&out.stdout).trim().to_owned();
            if !p.is_empty() {
                return Some(PathBuf::from(p));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoder_backup_preserves_choices_and_legacy_gl() {
        let old: BackupSettings = serde_json::from_str(r#"{"shared_renderer_auto":false,"hwdec_mode":"Software"}"#).unwrap();
        assert_eq!(old.video_renderer, None);
        assert!(!old.shared_renderer_auto);
        assert_eq!(old.hwdec_mode, HwdecMode::Software);
        let settings = BackupSettings {
            video_renderer: Some(crate::decoder::Renderer::OpenGL),
            hwdec_mode: HwdecMode::Nvdec,
            preferred_codec: yt_core::codec::PreferredCodec::Vp9,
            ..Default::default()
        };
        let restored: BackupSettings = serde_json::from_value(serde_json::to_value(&settings).unwrap()).unwrap();
        assert_eq!(restored.video_renderer, settings.video_renderer);
        assert_eq!(restored.hwdec_mode, settings.hwdec_mode);
        assert_eq!(restored.preferred_codec, settings.preferred_codec);
    }

    #[test]
    fn roundtrips_yt_rust_backup_json() {
        let backup = YtRustBackup {
            format: BACKUP_FORMAT_ID.to_owned(),
            version: BACKUP_FORMAT_VERSION,
            exported_at_unix: 1_700_000_000,
            app_version: "0.3.4".to_owned(),
            settings: Some(BackupSettings {
                volume: 82.5,
                hide_shorts: true,
                title_filter_keywords: vec!["spoiler".to_owned()],
                ..Default::default()
            }),
            subscriptions: vec![BackupSubscription {
                channel_id: "UC1234567890123456789012".to_owned(),
                name: "Rust Channel".to_owned(),
                handle: Some("@rust".to_owned()),
                avatar_url: None,
            }],
            channel_groups: vec![ChannelGroup {
                id: "grp1".to_owned(),
                name: "Tech".to_owned(),
                channels: Vec::new(),
            }],
            watch_later: vec![VideoItem {
                id: "dQw4w9WgXcQ".to_owned(),
                title: "Test Video".to_owned(),
                ..Default::default()
            }],
            history: vec![VideoItem {
                id: "abcDEF12345".to_owned(),
                title: "History Video".to_owned(),
                ..Default::default()
            }],
            resume_positions: HashMap::from([("abcDEF12345".to_owned(), 42.5)]),
            search_history: vec!["rust egui".to_owned()],
        };
        let json = serde_json::to_string_pretty(&backup).unwrap();
        let parsed = parse_import_str(&json, "backup.json").unwrap();
        assert_eq!(parsed.source_format, ImportSourceFormat::YtRustBackup);
        assert_eq!(parsed.subscriptions.len(), 1);
        assert_eq!(parsed.channel_groups.len(), 1);
        assert_eq!(parsed.watch_later.len(), 1);
        assert_eq!(parsed.history.len(), 1);
        assert_eq!(parsed.resume_positions.get("abcDEF12345"), Some(&42.5));
        assert_eq!(parsed.search_history, vec!["rust egui"]);
        assert_eq!(parsed.settings.unwrap().volume, 82.5);
    }

    #[test]
    fn roundtrips_opml_with_xml_entities() {
        let subs = vec![
            BackupSubscription {
                channel_id: "UCaaaaaaaaaaaaaaaaaaaaaa".to_owned(),
                name: "Tech & Code <Live>".to_owned(),
                ..Default::default()
            },
            BackupSubscription {
                channel_id: "UCbbbbbbbbbbbbbbbbbbbbbb".to_owned(),
                name: "Music".to_owned(),
                ..Default::default()
            },
        ];
        let opml = export_opml(&subs);
        let parsed = parse_import_str(&opml, "subs.opml").unwrap();
        assert_eq!(parsed.source_format, ImportSourceFormat::Opml);
        assert_eq!(parsed.subscriptions.len(), 2);
        assert_eq!(parsed.subscriptions[0].name, "Tech & Code <Live>");
        assert_eq!(parsed.subscriptions[1].channel_id, "UCbbbbbbbbbbbbbbbbbbbbbb");
    }

    #[test]
    fn parses_youtube_takeout_csv_and_history_json() {
        let csv = "Channel Id,Channel Url,Channel Title\n\
                   UC1111111111111111111111,http://www.youtube.com/channel/UC1111111111111111111111,\"Alpha, Beta\"\n\
                   UC2222222222222222222222,http://www.youtube.com/channel/UC2222222222222222222222,Gamma\n";
        let parsed_csv = parse_import_str(csv, "subscriptions.csv").unwrap();
        assert_eq!(
            parsed_csv.source_format,
            ImportSourceFormat::YouTubeTakeoutSubsCsv
        );
        assert_eq!(parsed_csv.subscriptions.len(), 2);
        assert_eq!(parsed_csv.subscriptions[0].name, "Alpha, Beta");

        let wl_csv = "Video ID,Playlist Video Creation Timestamp\ndQw4w9WgXcQ,2025-01-01T00:00:00Z\n";
        let parsed_wl = parse_import_str(wl_csv, "Watch later.csv").unwrap();
        assert_eq!(
            parsed_wl.source_format,
            ImportSourceFormat::YouTubeTakeoutPlaylistCsv
        );
        assert_eq!(parsed_wl.watch_later.len(), 1);
        assert_eq!(parsed_wl.watch_later[0].id, "dQw4w9WgXcQ");

        let hist_json = r#"[
          {
            "header": "YouTube",
            "title": "Watched Building a Browser in Rust",
            "titleUrl": "https://www.youtube.com/watch?v=xyz12345678",
            "subtitles": [{"name": "DevChannel", "url": "https://www.youtube.com/channel/UC3333333333333333333333"}]
          }
        ]"#;
        let parsed_hist = parse_import_str(hist_json, "watch-history.json").unwrap();
        assert_eq!(
            parsed_hist.source_format,
            ImportSourceFormat::YouTubeTakeoutHistoryJson
        );
        assert_eq!(parsed_hist.history.len(), 1);
        assert_eq!(parsed_hist.history[0].id, "xyz12345678");
        assert_eq!(parsed_hist.history[0].title, "Building a Browser in Rust");
        assert_eq!(parsed_hist.history[0].channel, "DevChannel");
    }

    #[test]
    fn parses_freetube_and_newpipe_formats() {
        let newpipe = export_newpipe_json(&[BackupSubscription {
            channel_id: "UC4444444444444444444444".to_owned(),
            name: "NewPipe Ch".to_owned(),
            ..Default::default()
        }])
        .unwrap();
        let parsed_np = parse_import_str(&newpipe, "newpipe.json").unwrap();
        assert_eq!(parsed_np.source_format, ImportSourceFormat::NewPipeJson);
        assert_eq!(parsed_np.subscriptions.len(), 1);
        assert_eq!(parsed_np.subscriptions[0].name, "NewPipe Ch");

        let ft_ndjson = "{\"id\":\"UC5555555555555555555555\",\"name\":\"FT Sub\"}\n";
        let parsed_ft = parse_import_str(ft_ndjson, "subscriptions.db").unwrap();
        assert_eq!(
            parsed_ft.source_format,
            ImportSourceFormat::FreeTubeSubscriptions
        );
        assert_eq!(parsed_ft.subscriptions[0].name, "FT Sub");

        let ft_hist = "{\"videoId\":\"vid99999999\",\"title\":\"FT Video\",\"author\":\"FT Auth\",\"authorId\":\"UC6666666666666666666666\"}\n";
        let parsed_fth = parse_import_str(ft_hist, "history.db").unwrap();
        assert_eq!(parsed_fth.source_format, ImportSourceFormat::FreeTubeHistory);
        assert_eq!(parsed_fth.history[0].id, "vid99999999");
    }
}
