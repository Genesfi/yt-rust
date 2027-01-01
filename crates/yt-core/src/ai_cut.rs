use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::model::TranscriptCue;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AiProvider {
    #[default]
    Gemini,
    OpenAiCompatible,
}

impl AiProvider {
    pub const ALL: [Self; 2] = [Self::Gemini, Self::OpenAiCompatible];

    pub fn label(self) -> &'static str {
        match self {
            Self::Gemini => crate::i18n::t("models.ai_provider.gemini"),
            Self::OpenAiCompatible => crate::i18n::t("models.ai_provider.openai_compatible"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AiCutPreset {
    #[default]
    StorytellingOnly,
    SkipDonationsAndBanter,
    HighlightsOnly,
    Custom,
}

impl AiCutPreset {
    pub const ALL: [Self; 4] = [
        Self::StorytellingOnly,
        Self::SkipDonationsAndBanter,
        Self::HighlightsOnly,
        Self::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::StorytellingOnly => crate::i18n::t("models.ai_preset.storytelling"),
            Self::SkipDonationsAndBanter => crate::i18n::t("models.ai_preset.skip_donations"),
            Self::HighlightsOnly => crate::i18n::t("models.ai_preset.highlights"),
            Self::Custom => crate::i18n::t("models.ai_preset.custom"),
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::StorytellingOnly => crate::i18n::t("models.ai_preset.storytelling_short"),
            Self::SkipDonationsAndBanter => crate::i18n::t("models.ai_preset.skip_donations_short"),
            Self::HighlightsOnly => crate::i18n::t("models.ai_preset.highlights_short"),
            Self::Custom => crate::i18n::t("models.ai_preset.custom_short"),
        }
    }

    pub fn uses_keep_mode(self) -> bool {
        matches!(self, Self::StorytellingOnly | Self::HighlightsOnly)
    }

    pub fn instruction(self, custom_prompt: &str) -> String {
        match self {
            Self::StorytellingOnly => {
                "Find and KEEP ONLY the segments where the speaker is actively telling a story, \
                 reading a submitted story/thread/DM/case, or narrating/analyzing the main story topic. \
                 EXCLUDE (do NOT include in `keep`): stream intro & small talk, greeting viewers or calling out usernames, \
                 reading/replying to live chat messages, reading donations/superchats/Saweria/Trakteer/Sociabuzz/tips/memberships, \
                 random banter/jokes with chat, checking OBS/mic/overlay/technical issues, scrolling unrelated memes/tweets, \
                 AFK/drink breaks, and closing/outro chatter. \
                 If the speaker pauses mid-story to read donations or chat with viewers and then resumes the story, \
                 SPLIT `keep` into two separate ranges so the interruption is excluded."
                    .to_owned()
            }
            Self::SkipDonationsAndBanter => {
                "Mark for CUT all segments that interrupt the main topic: \
                 (1) reading donations, superchats, tips, Saweria, Trakteer, Sociabuzz, or thanking new members/subs, \
                 (2) greeting viewers, calling out chat usernames, or replying to unrelated live chat messages/questions, \
                 (3) stream intro warm-up chatter, technical/mic/OBS checks, AFK/drink breaks, and outro farewells, \
                 (4) long off-topic tangents with chat. \
                 Do NOT leave viewer chat conversations uncut just because no money was donated."
                    .to_owned()
            }
            Self::HighlightsOnly => {
                "Find and KEEP ONLY the most gripping, funny, dramatic, or climactic storytelling moments and key payoffs. \
                 EXCLUDE slow setup, repetitive filler, routine chat reading, viewer banter, donations, intro, and outro."
                    .to_owned()
            }
            Self::Custom => {
                let trimmed = custom_prompt.trim();
                if trimmed.is_empty() {
                    Self::StorytellingOnly.instruction("")
                } else {
                    trimmed.to_owned()
                }
            }
        }
    }
}

/// Output language preference for Video AI Summary and Timestamps.
/// Audio recognition (STT) and Ask AI question-language matching remain separate.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiOutputLanguage {
    /// Follow the active application UI language.
    #[default]
    Auto,
    /// Keep the video transcript's own language without translating existing originals.
    Original,
    Indonesian,
    English,
    Japanese,
    Korean,
    Spanish,
}

impl AiOutputLanguage {
    pub const ALL: [Self; 7] = [
        Self::Auto,
        Self::Original,
        Self::Indonesian,
        Self::English,
        Self::Japanese,
        Self::Korean,
        Self::Spanish,
    ];

    /// Normalized language key used for per-language disk caching.
    pub fn cache_key_name(self) -> String {
        match self {
            Self::Auto => active_ai_language_name(),
            Self::Original => "original".to_owned(),
            Self::Indonesian => "Indonesian".to_owned(),
            Self::English => "English".to_owned(),
            Self::Japanese => "Japanese".to_owned(),
            Self::Korean => "Korean".to_owned(),
            Self::Spanish => "Spanish".to_owned(),
        }
    }

    /// Language instruction inserted into LLM analysis prompts.
    pub fn prompt_instruction(self) -> String {
        match self {
            Self::Original => "the same language as the video transcript".to_owned(),
            other => other.cache_key_name(),
        }
    }

    pub fn is_original(self) -> bool {
        matches!(self, Self::Original)
    }

    pub fn locale_key(self) -> &'static str {
        match self {
            Self::Auto => "models.ai_output_lang.auto",
            Self::Original => "models.ai_output_lang.original",
            Self::Indonesian => "models.ai_output_lang.indonesian",
            Self::English => "models.ai_output_lang.english",
            Self::Japanese => "models.ai_output_lang.japanese",
            Self::Korean => "models.ai_output_lang.korean",
            Self::Spanish => "models.ai_output_lang.spanish",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiCutConfig {
    #[serde(default)]
    pub provider: AiProvider,
    #[serde(default)]
    pub gemini_api_key: String,
    #[serde(default = "default_gemini_model")]
    pub gemini_model: String,
    #[serde(default = "default_openai_base_url")]
    pub openai_base_url: String,
    #[serde(default)]
    pub openai_api_key: String,
    #[serde(default = "default_openai_model")]
    pub openai_model: String,
    /// Automatically try fallback models when the primary model hits 503/429 high demand or rate limits.
    #[serde(default = "default_true")]
    pub auto_rotate_models: bool,
    /// Optional comma-separated fallback model IDs (leave empty to use built-in Gemini fallbacks).
    #[serde(default)]
    pub fallback_models: String,
    /// If the primary provider fails completely, try the other configured provider (Gemini <-> OpenAI-Compatible).
    #[serde(default = "default_true")]
    pub fallback_secondary_provider: bool,
    #[serde(default)]
    pub preset: AiCutPreset,
    #[serde(default = "default_custom_prompt")]
    pub custom_prompt: String,
    /// Preferred output language for Video AI Summary and Timestamps.
    #[serde(default)]
    pub output_language: AiOutputLanguage,
}

fn default_gemini_model() -> String {
    "gemini-4-hydrogen".to_owned()
}

fn default_openai_base_url() -> String {
    "https://api.openai.com/v1".to_owned()
}

fn default_openai_model() -> String {
    "gpt-4o-mini".to_owned()
}

fn default_custom_prompt() -> String {
    "Keep only the main storytelling parts. Cut donation readings, chat shoutouts, and off-topic banter.".to_owned()
}

impl Default for AiCutConfig {
    fn default() -> Self {
        Self {
            provider: AiProvider::Gemini,
            gemini_api_key: String::new(),
            gemini_model: default_gemini_model(),
            openai_base_url: default_openai_base_url(),
            openai_api_key: String::new(),
            openai_model: default_openai_model(),
            auto_rotate_models: true,
            fallback_models: String::new(),
            fallback_secondary_provider: true,
            preset: AiCutPreset::StorytellingOnly,
            custom_prompt: default_custom_prompt(),
            output_language: AiOutputLanguage::Auto,
        }
    }
}

impl AiCutConfig {
    /// Returns a copy with API keys stripped so general app storage (`app.ron`) never holds secrets.
    pub fn without_secrets(&self) -> Self {
        let mut copy = self.clone();
        copy.gemini_api_key.clear();
        copy.openai_api_key.clear();
        copy
    }

    pub fn is_provider_configured(&self, provider: AiProvider) -> bool {
        match provider {
            AiProvider::Gemini => {
                !self.gemini_api_key.trim().is_empty() && !self.gemini_model.trim().is_empty()
            }
            AiProvider::OpenAiCompatible => {
                let base = self.openai_base_url.trim();
                let model = self.openai_model.trim();
                if base.is_empty() || model.is_empty() {
                    return false;
                }
                let is_local = base.contains("127.0.0.1") || base.contains("localhost");
                is_local || !self.openai_api_key.trim().is_empty()
            }
        }
    }

    pub fn has_any_provider_configured(&self) -> bool {
        self.is_provider_configured(AiProvider::Gemini)
            || self.is_provider_configured(AiProvider::OpenAiCompatible)
    }

    pub fn active_model(&self) -> &str {
        match self.provider {
            AiProvider::Gemini => self.gemini_model.trim(),
            AiProvider::OpenAiCompatible => self.openai_model.trim(),
        }
    }

    /// Returns candidate `(provider, model_id)` pairs in priority order.
    pub fn candidate_endpoints(&self) -> Vec<(AiProvider, String)> {
        let mut out: Vec<(AiProvider, String)> = Vec::new();
        let mut push_for = |provider: AiProvider, include_fallbacks: bool| {
            let primary = match provider {
                AiProvider::Gemini => self.gemini_model.trim(),
                AiProvider::OpenAiCompatible => self.openai_model.trim(),
            };
            if !primary.is_empty() {
                out.push((provider, primary.to_owned()));
            }
            if !include_fallbacks || !self.auto_rotate_models {
                return;
            }
            if provider == self.provider {
                for raw in self.fallback_models.split([',', '\n']) {
                    let m = raw.trim();
                    if !m.is_empty()
                        && !out
                            .iter()
                            .any(|(p, x)| *p == provider && x.eq_ignore_ascii_case(m))
                    {
                        out.push((provider, m.to_owned()));
                    }
                }
            }
            if provider == AiProvider::Gemini {
                for builtin in [
                    "gemini-4-hydrogen",
                    "gemini-3.5-flash-lite",
                    "gemini-3.8-flash",
                    "gemini-4-neon",
                    "gemini-2.5-flash",
                ] {
                    if !out
                        .iter()
                        .any(|(p, x)| *p == provider && x.eq_ignore_ascii_case(builtin))
                    {
                        out.push((provider, builtin.to_owned()));
                    }
                }
            }
        };

        if self.is_provider_configured(self.provider) {
            push_for(self.provider, true);
        }
        if self.fallback_secondary_provider {
            let other = match self.provider {
                AiProvider::Gemini => AiProvider::OpenAiCompatible,
                AiProvider::OpenAiCompatible => AiProvider::Gemini,
            };
            if self.is_provider_configured(other) {
                push_for(other, true);
            }
        }
        out
    }

    /// Returns the ordered list of model IDs to try for the active provider.
    #[cfg(test)]
    pub fn candidate_models(&self) -> Vec<String> {
        self.candidate_endpoints()
            .into_iter()
            .filter(|(p, _)| *p == self.provider)
            .map(|(_, m)| m)
            .collect()
    }

    pub fn cache_key(&self, video_id: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(b"v2|");
        hasher.update(video_id.as_bytes());
        hasher.update(b"|");
        hasher.update(self.preset.label().as_bytes());
        hasher.update(b"|");
        if self.preset == AiCutPreset::Custom {
            hasher.update(self.custom_prompt.trim().as_bytes());
        }
        let lang_code = crate::i18n::active_code();
        if !lang_code.eq_ignore_ascii_case("en") {
            hasher.update(b"|lang=");
            hasher.update(lang_code.as_bytes());
        }
        let digest = hasher.finalize();
        let safe_vid: String = video_id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .take(24)
            .collect();
        format!(
            "{}_{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
            if safe_vid.is_empty() { "vid" } else { &safe_vid },
            digest[0],
            digest[1],
            digest[2],
            digest[3],
            digest[4],
            digest[5],
        )
    }
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AiCutSegment {
    pub start: f64,
    pub end: f64,
    pub reason: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

const AI_KEYS_FILE: &str = "ai_keys.json";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct StoredAiKeys {
    #[serde(default)]
    gemini_api_key: String,
    #[serde(default)]
    openai_api_key: String,
}

/// Loads API keys from the owner-only private file (`data_dir/ai_keys.json`) into `cfg`.
/// If `cfg` already carries legacy keys migrated from `eframe::Storage` and no private file
/// exists yet, writes them into the private file immediately.
pub fn load_or_migrate_private_keys(data_dir: &Path, cfg: &mut AiCutConfig) {
    let path = data_dir.join(AI_KEYS_FILE);
    if let Ok(raw) = std::fs::read_to_string(&path) {
        if let Ok(keys) = serde_json::from_str::<StoredAiKeys>(&raw) {
            if !keys.gemini_api_key.is_empty() {
                cfg.gemini_api_key = keys.gemini_api_key;
            }
            if !keys.openai_api_key.is_empty() {
                cfg.openai_api_key = keys.openai_api_key;
            }
            return;
        }
    }
    if !cfg.gemini_api_key.is_empty() || !cfg.openai_api_key.is_empty() {
        save_private_keys(data_dir, cfg);
    }
}

/// Persists AI API keys to `data_dir/ai_keys.json` with owner-only `0600` permissions on Unix.
pub fn save_private_keys(data_dir: &Path, cfg: &AiCutConfig) {
    let path = data_dir.join(AI_KEYS_FILE);
    if cfg.gemini_api_key.trim().is_empty() && cfg.openai_api_key.trim().is_empty() {
        let _ = std::fs::remove_file(path);
        return;
    }
    let payload = StoredAiKeys {
        gemini_api_key: cfg.gemini_api_key.clone(),
        openai_api_key: cfg.openai_api_key.clone(),
    };
    if let Ok(json_str) = serde_json::to_string_pretty(&payload) {
        crate::auth::write_private_file(data_dir, AI_KEYS_FILE, &json_str);
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct CachedAiCut {
    video_id: String,
    model: String,
    segments: Vec<AiCutSegment>,
    #[serde(default)]
    keep_spans: Vec<AiKeepSpan>,
}

fn cache_file_path(data_dir: &Path, cfg: &AiCutConfig, video_id: &str) -> PathBuf {
    data_dir
        .join("ai_cuts")
        .join(format!("{}.json", cfg.cache_key(video_id)))
}

pub fn load_cached_ai_cuts(
    data_dir: &Path,
    cfg: &AiCutConfig,
    video_id: &str,
) -> Option<(Vec<AiCutSegment>, Vec<AiKeepSpan>, String)> {
    let path = cache_file_path(data_dir, cfg, video_id);
    let raw = std::fs::read_to_string(path).ok()?;
    let parsed: CachedAiCut = serde_json::from_str(&raw).ok()?;
    if parsed.video_id != video_id
        || (parsed.segments.is_empty() && parsed.keep_spans.is_empty())
    {
        return None;
    }
    Some((parsed.segments, parsed.keep_spans, parsed.model))
}

pub fn save_cached_ai_cuts(
    data_dir: &Path,
    cfg: &AiCutConfig,
    video_id: &str,
    model: &str,
    segments: &[AiCutSegment],
    keep_spans: &[AiKeepSpan],
) {
    let path = cache_file_path(data_dir, cfg, video_id);
    if segments.is_empty() && keep_spans.is_empty() {
        let _ = std::fs::remove_file(path);
        return;
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let payload = CachedAiCut {
        video_id: video_id.to_owned(),
        model: model.to_owned(),
        segments: segments.to_vec(),
        keep_spans: keep_spans.to_vec(),
    };
    if let Ok(json_str) = serde_json::to_string_pretty(&payload) {
        let _ = std::fs::write(path, json_str);
    }
}

/// Deduplicates rolling YouTube auto-caption lines and merges cues into compact
/// `[seconds] text` blocks to cut LLM token usage by 50-70% while keeping accurate timestamps.
pub fn compress_transcript_for_ai(cues: &[TranscriptCue]) -> Vec<(f64, f64, String)> {
    let mut blocks: Vec<(f64, f64, String)> = Vec::new();
    let mut prev_norm = String::new();

    for cue in cues {
        let text = cue.text.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() {
            continue;
        }
        let norm = text.to_ascii_lowercase();
        // Skip exact duplicates or rolling prefixes/suffixes common in YouTube VTT auto-captions.
        if norm == prev_norm {
            if let Some(last) = blocks.last_mut() {
                last.1 = last.1.max(cue.end_secs);
            }
            continue;
        }
        let mut append_text = text.as_str();
        if !prev_norm.is_empty() && norm.starts_with(&prev_norm) && text.len() > prev_norm.len() {
            // Current cue extends the previous rolling line; only take the newly spoken tail.
            let tail = text
                .get(prev_norm.len()..)
                .map(str::trim)
                .unwrap_or(text.as_str());
            if !tail.is_empty() {
                append_text = tail;
            }
        }
        prev_norm = norm;

        let start = cue.start_secs.max(0.0);
        let end = cue.end_secs.max(start + 0.2);

        if let Some(last) = blocks.last_mut() {
            let gap = start - last.1;
            let span = end - last.0;
            if gap <= 2.2 && span <= 12.0 && last.2.len() + append_text.len() < 260 {
                last.1 = last.1.max(end);
                last.2.push(' ');
                last.2.push_str(append_text);
                continue;
            }
        }
        blocks.push((start, end, append_text.to_owned()));
    }

    blocks
}

pub(crate) fn format_blocks(blocks: &[(f64, f64, String)]) -> String {
    let mut out = String::with_capacity(blocks.len() * 48);
    for (start, _end, text) in blocks {
        let s = start.round() as u64;
        out.push('[');
        out.push_str(&s.to_string());
        out.push_str("] ");
        out.push_str(text);
        out.push('\n');
    }
    out
}

pub(crate) fn chunk_blocks(
    blocks: &[(f64, f64, String)],
    max_chars: usize,
) -> Vec<Vec<(f64, f64, String)>> {
    if blocks.is_empty() {
        return Vec::new();
    }
    let mut chunks = Vec::new();
    let mut i = 0usize;
    while i < blocks.len() {
        let mut cur = Vec::new();
        let mut chars = 0usize;
        let start_i = i;
        while i < blocks.len() {
            let line_len = blocks[i].2.len() + 12;
            if !cur.is_empty() && chars + line_len > max_chars {
                break;
            }
            chars += line_len;
            cur.push(blocks[i].clone());
            i += 1;
        }
        chunks.push(cur);
        if i < blocks.len() {
            // Slight overlap (up to 4 blocks) so cuts across chunk boundaries stay coherent.
            let overlap = 4.min(i - start_i);
            if i > start_i + overlap {
                i -= overlap;
            }
        }
    }
    chunks
}

pub(crate) fn active_ai_language_name() -> String {
    let info = crate::i18n::active_locale_info();
    let name = info.name.trim();
    if name.is_empty() {
        "English".to_owned()
    } else {
        name.to_owned()
    }
}

fn build_prompts(
    video_title: &str,
    video_duration: f64,
    instruction: &str,
    transcript_chunk: &str,
    keep_mode: bool,
) -> (String, String) {
    let lang = active_ai_language_name();
    let system = if keep_mode {
        format!(
            "You are a precision video editor extracting ONLY the core storytelling/content from long livestreams, VODs, and podcasts. \
You analyze timestamped transcripts (where each line starts with `[seconds]`) and return ONLY valid JSON listing the timestamp ranges to KEEP.\n\
Everything OUTSIDE your `keep` ranges will be automatically cut out (including intro chat, viewer Q&A, live chat banter, donation readings, AFK breaks, and outro).\n\
Rules:\n\
1. Return strictly a JSON object with this schema: {{\"keep\": [{{\"start\": <number seconds>, \"end\": <number seconds>, \"topic\": \"<short 2-5 word {lang} title>\"}}]}}.\n\
2. Write every `topic` title naturally in {lang}.\n\
3. `start` and `end` MUST be numbers in seconds matching the `[seconds]` markers in the transcript.\n\
4. Be strict about excluding viewer chat, greetings, banter, donation/Saweria/Trakteer/Superchat reads, and stream setup — ONLY put genuine storytelling/narrative/core-topic segments in `keep`.\n\
5. If the speaker interrupts a story to chat with viewers or read donations and later returns to the story, split `keep` into separate ranges around the interruption (even for 15+ second interruptions).\n\
6. Include clean sentence boundaries (start right when the story begins, end right when it pauses or finishes).\n\
7. If this transcript chunk contains NO matching story/highlight content at all, return {{\"keep\": []}}."
        )
    } else {
        format!(
            "You are a precision video editor for long-form livestreams, VODs, podcasts, and storytelling videos. \
You analyze timestamped transcripts (where each line starts with `[seconds]`) and return ONLY valid JSON listing the timestamp ranges to CUT OUT.\n\
Rules:\n\
1. Return strictly a JSON object with this schema: {{\"cuts\": [{{\"start\": <number seconds>, \"end\": <number seconds>, \"reason\": \"<short 2-5 word {lang} label>\"}}]}}.\n\
2. Write every `reason` label naturally in {lang}.\n\
3. `start` and `end` MUST be numbers in seconds matching the `[seconds]` markers in the transcript.\n\
4. Catch BOTH donation readings AND unpaid viewer chat interactions/banter/greetings/intro/outro that interrupt the main topic.\n\
5. Merge adjacent cuts into one clean range. Do not emit cuts shorter than 4 seconds.\n\
6. If nothing should be cut, return {{\"cuts\": []}}."
        )
    };

    let dur_info = if video_duration > 1.0 {
        format!("Video duration: {:.0} seconds\n", video_duration)
    } else {
        String::new()
    };
    let user = format!(
        "Video title: {video_title}\n{dur_info}Editing goal: {instruction}\n\nTranscript (timestamps in seconds):\n{transcript_chunk}"
    );
    (system, user)
}

pub fn parse_timestamp_value(v: &Value) -> Option<f64> {
    if let Some(n) = v.as_f64() {
        return n.is_finite().then_some(n);
    }
    let s = v.as_str()?.trim();
    if let Ok(n) = s.parse::<f64>() {
        return n.is_finite().then_some(n);
    }
    let parts: Vec<f64> = s.split(':').filter_map(|p| p.trim().parse().ok()).collect();
    match parts.as_slice() {
        [m, sec] => Some(m * 60.0 + sec),
        [h, m, sec] => Some(h * 3600.0 + m * 60.0 + sec),
        _ => None,
    }
}

pub fn strip_code_fences(raw: &str) -> &str {
    let s = raw.trim();
    if let Some(rest) = s.strip_prefix("```") {
        let rest = rest
            .strip_prefix("json")
            .or_else(|| rest.strip_prefix("JSON"))
            .unwrap_or(rest)
            .trim_start_matches(['\r', '\n']);
        if let Some((body, _)) = rest.rsplit_once("```") {
            return body.trim();
        }
        return rest.trim();
    }
    s
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AiKeepSpan {
    pub start: f64,
    pub end: f64,
    pub topic: String,
}

pub enum ParsedAiEdit {
    Cuts(Vec<AiCutSegment>),
    Keep(Vec<AiKeepSpan>),
}

pub fn parse_ai_edit_json(raw: &str, video_duration: f64) -> anyhow::Result<ParsedAiEdit> {
    let cleaned = strip_code_fences(raw);
    let parsed: Value = serde_json::from_str(cleaned).or_else(|_| {
        // Fallback: locate the first JSON object or array within surrounding prose.
        let start = cleaned.find(['{', '[']).unwrap_or(0);
        let end = cleaned
            .rfind(['}', ']'])
            .map(|i| i + 1)
            .unwrap_or(cleaned.len());
        serde_json::from_str(&cleaned[start..end])
    })?;

    let max_end = if video_duration.is_finite() && video_duration > 1.0 {
        video_duration - 0.5
    } else {
        f64::INFINITY
    };

    if let Some(keep_arr) = parsed.get("keep").and_then(Value::as_array) {
        let mut keeps = Vec::new();
        for item in keep_arr {
            let Some(start) = item.get("start").and_then(parse_timestamp_value) else {
                continue;
            };
            let Some(end) = item.get("end").and_then(parse_timestamp_value) else {
                continue;
            };
            let s = start.max(0.0);
            let e = end.min(max_end);
            if e - s < 2.0 {
                continue;
            }
            let topic = item
                .get("topic")
                .or_else(|| item.get("title"))
                .or_else(|| item.get("label"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|r| !r.is_empty())
                .unwrap_or_else(|| crate::i18n::t("watch.transcript.ai_story_fallback"))
                .chars()
                .take(40)
                .collect();
            keeps.push(AiKeepSpan {
                start: s,
                end: e,
                topic,
            });
        }
        return Ok(ParsedAiEdit::Keep(keeps));
    }

    let arr = if let Some(list) = parsed.get("cuts").and_then(Value::as_array) {
        list
    } else if let Some(list) = parsed.get("segments").and_then(Value::as_array) {
        list
    } else if let Some(list) = parsed.as_array() {
        list
    } else {
        anyhow::bail!("AI response did not contain a `keep` or `cuts` array");
    };

    let mut out = Vec::new();
    for item in arr {
        let Some(start) = item.get("start").and_then(parse_timestamp_value) else {
            continue;
        };
        let Some(end) = item.get("end").and_then(parse_timestamp_value) else {
            continue;
        };
        let s = start.max(0.0);
        let e = end.min(max_end);
        if e - s < 2.5 {
            continue;
        }
        let reason = item
            .get("reason")
            .or_else(|| item.get("label"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|r| !r.is_empty())
            .unwrap_or_else(|| crate::i18n::t("watch.transcript.ai_cut_fallback"))
            .chars()
            .take(48)
            .collect();
        out.push(AiCutSegment {
            start: s,
            end: e,
            reason,
            enabled: true,
        });
    }

    Ok(ParsedAiEdit::Cuts(normalize_ai_segments(out)))
}

/// Merges overlapping or adjacent keep spans (< 3s apart) and returns both the
/// complementary cut segments and the merged keep spans (so UI can display active topics).
pub fn invert_keep_spans_with_topics(
    mut keeps: Vec<AiKeepSpan>,
    video_duration: f64,
) -> (Vec<AiCutSegment>, Vec<AiKeepSpan>) {
    if keeps.is_empty() {
        return (Vec::new(), Vec::new());
    }
    keeps.sort_by(|a, b| a.start.total_cmp(&b.start).then_with(|| a.end.total_cmp(&b.end)));

    // Merge overlapping or very close keep spans (< 3s apart) so we never stutter between lines.
    let mut merged: Vec<AiKeepSpan> = Vec::with_capacity(keeps.len());
    for k in keeps {
        if let Some(last) = merged.last_mut() {
            if k.start <= last.end + 3.0 {
                if k.end > last.end {
                    last.end = k.end;
                }
                continue;
            }
        }
        merged.push(k);
    }

    let mut cuts = Vec::new();
    let pad_in = 0.6_f64;
    let pad_out = 0.5_f64;

    let intro_prefix = crate::i18n::t("watch.transcript.ai_intro_prefix");
    let break_prefix = crate::i18n::t("watch.transcript.ai_break_prefix");
    let outro_label = crate::i18n::t("watch.transcript.ai_outro_label");

    // 1. Intro / pre-story chatter before the first story begins.
    let first = &merged[0];
    let intro_end = (first.start - pad_in).max(0.0);
    if intro_end >= 5.0 {
        cuts.push(AiCutSegment {
            start: 1.0,
            end: intro_end,
            reason: format!("{intro_prefix} -> {}", first.topic),
            enabled: true,
        });
    }

    // 2. Intermissions / viewer banter / donations between kept story spans.
    for pair in merged.windows(2) {
        let cut_start = (pair[0].end + pad_out).max(0.0);
        let cut_end = (pair[1].start - pad_in).max(0.0);
        if cut_end - cut_start >= 3.5 {
            cuts.push(AiCutSegment {
                start: cut_start,
                end: cut_end,
                reason: format!("{break_prefix} -> {}", pair[1].topic),
                enabled: true,
            });
        }
    }

    // 3. Outro chatter after the last story ends.
    if let Some(last) = merged.last() {
        if video_duration.is_finite() && video_duration > last.end + 6.0 {
            let outro_start = (last.end + pad_out).max(0.0);
            let outro_end = (video_duration - 1.0).max(outro_start);
            if outro_end - outro_start >= 5.0 {
                cuts.push(AiCutSegment {
                    start: outro_start,
                    end: outro_end,
                    reason: outro_label.to_owned(),
                    enabled: true,
                });
            }
        }
    }

    (normalize_ai_segments(cuts), merged)
}

/// Converts a list of kept story/highlight spans into the complementary cut segments
/// covering intro chat, mid-stream viewer banter/donations, and outro chatter.
pub fn invert_keep_spans_to_cuts(
    keeps: Vec<AiKeepSpan>,
    video_duration: f64,
) -> Vec<AiCutSegment> {
    invert_keep_spans_with_topics(keeps, video_duration).0
}

#[cfg(test)]
pub fn parse_ai_cuts_json(raw: &str, video_duration: f64) -> anyhow::Result<Vec<AiCutSegment>> {
    match parse_ai_edit_json(raw, video_duration)? {
        ParsedAiEdit::Cuts(c) => Ok(c),
        ParsedAiEdit::Keep(k) => Ok(invert_keep_spans_to_cuts(k, video_duration)),
    }
}

pub fn normalize_ai_segments(mut segs: Vec<AiCutSegment>) -> Vec<AiCutSegment> {
    segs.sort_by(|a, b| a.start.total_cmp(&b.start).then_with(|| a.end.total_cmp(&b.end)));
    let mut merged: Vec<AiCutSegment> = Vec::with_capacity(segs.len());
    for seg in segs {
        if let Some(last) = merged.last_mut() {
            if seg.start <= last.end + 1.2 {
                if seg.end > last.end {
                    last.end = seg.end;
                }
                if last.reason.is_empty() && !seg.reason.is_empty() {
                    last.reason = seg.reason;
                }
                continue;
            }
        }
        merged.push(seg);
    }
    merged
}

pub struct AiCallError {
    pub rotatable: bool,
    pub short_reason: String,
    pub message: String,
}

pub fn summarize_http_error(status: reqwest::StatusCode, msg: &str) -> String {
    let low = msg.to_ascii_lowercase();
    let code = status.as_u16();
    if low.contains("limit: 0") || (low.contains("free_tier") && low.contains("limit")) {
        format!("{code} free-tier limit 0")
    } else if low.contains("high demand") || low.contains("overloaded") {
        format!("{code} high demand")
    } else if status == reqwest::StatusCode::TOO_MANY_REQUESTS
        || low.contains("rate limit")
        || low.contains("quota")
    {
        format!("{code} rate limit")
    } else if status == reqwest::StatusCode::NOT_FOUND {
        format!("{code} not found")
    } else if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN
    {
        format!("{code} auth/key error")
    } else {
        format!("{code} {}", status.canonical_reason().unwrap_or("error"))
    }
}

pub fn is_rotatable_http_error(status: reqwest::StatusCode, msg: &str) -> bool {
    if status == reqwest::StatusCode::TOO_MANY_REQUESTS
        || status == reqwest::StatusCode::SERVICE_UNAVAILABLE
        || status == reqwest::StatusCode::INTERNAL_SERVER_ERROR
        || status == reqwest::StatusCode::BAD_GATEWAY
        || status == reqwest::StatusCode::GATEWAY_TIMEOUT
        || status == reqwest::StatusCode::NOT_FOUND
    {
        return true;
    }
    let low = msg.to_ascii_lowercase();
    low.contains("high demand")
        || low.contains("overloaded")
        || low.contains("temporarily unavailable")
        || low.contains("rate limit")
        || low.contains("quota")
}

pub(crate) async fn call_gemini(
    http: &reqwest::Client,
    api_key: &str,
    model: &str,
    system: &str,
    user: &str,
    json_mode: bool,
) -> Result<String, AiCallError> {
    let model = model.trim().trim_start_matches("models/");
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent"
    );
    let generation_config = if json_mode {
        json!({
            "temperature": 0.15,
            "responseMimeType": "application/json"
        })
    } else {
        json!({
            "temperature": 0.35
        })
    };
    let body = json!({
        "systemInstruction": {
            "parts": [{ "text": system }]
        },
        "contents": [{
            "role": "user",
            "parts": [{ "text": user }]
        }],
        "generationConfig": generation_config
    });
    let resp = http
        .post(&url)
        .header("x-goog-api-key", api_key.trim())
        .timeout(Duration::from_secs(120))
        .json(&body)
        .send()
        .await
        .map_err(|e| AiCallError {
            rotatable: e.is_timeout(),
            short_reason: if e.is_timeout() {
                "timeout".to_owned()
            } else {
                "network error".to_owned()
            },
            message: format!("Gemini request failed: {e}"),
        })?;
    let status = resp.status();
    let text = resp.text().await.map_err(|e| AiCallError {
        rotatable: true,
        short_reason: "read error".to_owned(),
        message: format!("Gemini response read failed: {e}"),
    })?;
    if !status.is_success() {
        let msg = serde_json::from_str::<Value>(&text)
            .ok()
            .and_then(|v| v["error"]["message"].as_str().map(str::to_owned))
            .unwrap_or_else(|| text.chars().take(240).collect());
        return Err(AiCallError {
            rotatable: is_rotatable_http_error(status, &msg),
            short_reason: summarize_http_error(status, &msg),
            message: format!("Gemini API error ({status}): {msg}"),
        });
    }
    let val: Value = serde_json::from_str(&text).map_err(|e| AiCallError {
        rotatable: false,
        short_reason: "invalid json".to_owned(),
        message: format!("Invalid JSON from Gemini: {e}"),
    })?;
    let content = val["candidates"][0]["content"]["parts"][0]["text"]
        .as_str()
        .ok_or_else(|| AiCallError {
            rotatable: true,
            short_reason: "empty response".to_owned(),
            message: "Empty response from Gemini".to_owned(),
        })?;
    Ok(content.to_owned())
}

pub(crate) async fn call_openai_compatible(
    http: &reqwest::Client,
    base_url: &str,
    api_key: &str,
    model: &str,
    system: &str,
    user: &str,
    temperature: f32,
) -> Result<String, AiCallError> {
    let base = base_url.trim().trim_end_matches('/');
    let url = if base.ends_with("/chat/completions") {
        base.to_owned()
    } else {
        format!("{base}/chat/completions")
    };
    let body = json!({
        "model": model.trim(),
        "temperature": temperature,
        "max_tokens": 4096,
        "messages": [
            { "role": "system", "content": system },
            { "role": "user", "content": user }
        ]
    });
    let mut req = http
        .post(&url)
        .timeout(Duration::from_secs(120))
        .json(&body);
    if !api_key.trim().is_empty() {
        req = req.bearer_auth(api_key.trim());
    }
    let resp = req.send().await.map_err(|e| AiCallError {
        rotatable: e.is_timeout(),
        short_reason: if e.is_timeout() {
            "timeout".to_owned()
        } else {
            "network error".to_owned()
        },
        message: format!("AI request failed: {e}"),
    })?;
    let status = resp.status();
    let text = resp.text().await.map_err(|e| AiCallError {
        rotatable: true,
        short_reason: "read error".to_owned(),
        message: format!("AI response read failed: {e}"),
    })?;
    if !status.is_success() {
        let msg = serde_json::from_str::<Value>(&text)
            .ok()
            .and_then(|v| v["error"]["message"].as_str().map(str::to_owned))
            .unwrap_or_else(|| text.chars().take(240).collect());
        return Err(AiCallError {
            rotatable: is_rotatable_http_error(status, &msg),
            short_reason: summarize_http_error(status, &msg),
            message: format!("AI API error ({status}): {msg}"),
        });
    }
    let val: Value = serde_json::from_str(&text).map_err(|e| AiCallError {
        rotatable: false,
        short_reason: "invalid json".to_owned(),
        message: format!("Invalid JSON from AI provider: {e}"),
    })?;
    let content = val["choices"][0]["message"]["content"]
        .as_str()
        .ok_or_else(|| AiCallError {
            rotatable: true,
            short_reason: "empty response".to_owned(),
            message: "Empty response from AI provider".to_owned(),
        })?;
    Ok(content.to_owned())
}

/// Fetches live model IDs available to the user's configured provider & API key.
pub async fn fetch_available_models(
    http: &reqwest::Client,
    cfg: &AiCutConfig,
) -> anyhow::Result<Vec<String>> {
    match cfg.provider {
        AiProvider::Gemini => {
            let key = cfg.gemini_api_key.trim();
            if key.is_empty() {
                anyhow::bail!("Enter a Gemini API key first.");
            }
            let url = "https://generativelanguage.googleapis.com/v1beta/models?pageSize=100";
            let resp = http
                .get(url)
                .header("x-goog-api-key", key)
                .timeout(Duration::from_secs(20))
                .send()
                .await?;
            let status = resp.status();
            let text = resp.text().await?;
            if !status.is_success() {
                let msg = serde_json::from_str::<Value>(&text)
                    .ok()
                    .and_then(|v| v["error"]["message"].as_str().map(str::to_owned))
                    .unwrap_or_else(|| text.chars().take(200).collect());
                anyhow::bail!("Gemini API error ({status}): {msg}");
            }
            let val: Value = serde_json::from_str(&text)?;
            let mut models: Vec<String> = val["models"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter(|m| {
                            m["supportedGenerationMethods"]
                                .as_array()
                                .is_some_and(|methods| {
                                    methods.iter().any(|x| x.as_str() == Some("generateContent"))
                                })
                        })
                        .filter_map(|m| m["name"].as_str())
                        .map(|n| n.trim_start_matches("models/").to_owned())
                        .filter(|id| {
                            !id.contains("embedding")
                                && !id.contains("aqa")
                                && !id.contains("imagen")
                                && !id.contains("veo")
                        })
                        .collect()
                })
                .unwrap_or_default();
            models.sort();
            models.reverse();
            Ok(models)
        }
        AiProvider::OpenAiCompatible => {
            let base = cfg.openai_base_url.trim().trim_end_matches('/');
            if base.is_empty() {
                anyhow::bail!("Enter a Base URL first.");
            }
            let url = if let Some(prefix) = base.strip_suffix("/chat/completions") {
                format!("{prefix}/models")
            } else {
                format!("{base}/models")
            };
            let mut req = http.get(&url).timeout(Duration::from_secs(20));
            if !cfg.openai_api_key.trim().is_empty() {
                req = req.bearer_auth(cfg.openai_api_key.trim());
            }
            let resp = req.send().await?;
            let status = resp.status();
            let text = resp.text().await?;
            if !status.is_success() {
                let msg = serde_json::from_str::<Value>(&text)
                    .ok()
                    .and_then(|v| v["error"]["message"].as_str().map(str::to_owned))
                    .unwrap_or_else(|| text.chars().take(200).collect());
                anyhow::bail!("Provider error ({status}): {msg}");
            }
            let val: Value = serde_json::from_str(&text)?;
            let mut models: Vec<String> = val["data"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|m| m["id"].as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            models.sort();
            models.dedup();
            Ok(models)
        }
    }
}

/// Runs AI Cut analysis over the video transcript (using local disk cache unless `force_refresh` is true).
pub async fn analyze_transcript_for_cuts(
    http: &reqwest::Client,
    data_dir: &Path,
    cfg: &AiCutConfig,
    video_id: &str,
    video_title: &str,
    video_duration: f64,
    cues: &[TranscriptCue],
    force_refresh: bool,
) -> anyhow::Result<(Vec<AiCutSegment>, Vec<AiKeepSpan>, String, bool)> {
    if cues.is_empty() {
        anyhow::bail!("Transcript is empty");
    }
    if !cfg.has_any_provider_configured() {
        anyhow::bail!("AI provider is not configured. Add an API key in Settings -> AI & Auto-Cut.");
    }

    if !force_refresh {
        if let Some((cached, keep_spans, model)) = load_cached_ai_cuts(data_dir, cfg, video_id) {
            return Ok((cached, keep_spans, model, true));
        }
    }

    let blocks = compress_transcript_for_ai(cues);
    if blocks.is_empty() {
        anyhow::bail!("Transcript had no usable text");
    }

    let max_chunk_chars = match cfg.provider {
        AiProvider::Gemini => 140_000,
        AiProvider::OpenAiCompatible => 38_000,
    };
    let chunks = chunk_blocks(&blocks, max_chunk_chars);
    let instruction = cfg.preset.instruction(&cfg.custom_prompt);
    let keep_mode = cfg.preset.uses_keep_mode();
    let candidates = cfg.candidate_endpoints();
    if candidates.is_empty() {
        anyhow::bail!("No AI model configured.");
    }

    let effective_dur = if video_duration.is_finite() && video_duration > 1.0 {
        video_duration
    } else {
        blocks.last().map(|b| b.1).unwrap_or(0.0)
    };

    let mut active_candidate_idx = 0usize;
    let mut used_model = candidates[0].1.clone();
    let mut all_cuts = Vec::new();
    let mut all_keeps = Vec::new();
    for chunk in &chunks {
        let formatted = format_blocks(chunk);
        let (system, user) = build_prompts(
            video_title,
            effective_dur,
            &instruction,
            &formatted,
            keep_mode,
        );
        let mut raw_opt: Option<String> = None;
        let mut last_err: Option<String> = None;
        let mut tried: Vec<String> = Vec::new();

        for idx in active_candidate_idx..candidates.len() {
            let (provider, model_id) = &candidates[idx];
            let res = match provider {
                AiProvider::Gemini => {
                    call_gemini(http, &cfg.gemini_api_key, model_id, &system, &user, true).await
                }
                AiProvider::OpenAiCompatible => {
                    call_openai_compatible(
                        http,
                        &cfg.openai_base_url,
                        &cfg.openai_api_key,
                        model_id,
                        &system,
                        &user,
                        0.15,
                    )
                    .await
                }
            };
            match res {
                Ok(raw) => {
                    active_candidate_idx = idx;
                    used_model = model_id.clone();
                    raw_opt = Some(raw);
                    break;
                }
                Err(err) => {
                    tried.push(format!("{model_id} ({})", err.short_reason));
                    last_err = Some(err.message);
                    // Only abort early on non-rotatable errors if there is no secondary provider left to try.
                    let has_other_provider_ahead = candidates[idx + 1..]
                        .iter()
                        .any(|(p, _)| p != provider);
                    if !err.rotatable && !has_other_provider_ahead {
                        break;
                    }
                }
            }
        }

        let Some(raw) = raw_opt else {
            if tried.len() > 1 {
                anyhow::bail!("All models unavailable: {}", tried.join(" · "));
            }
            anyhow::bail!("{}", last_err.unwrap_or_else(|| "Unknown AI error".to_owned()));
        };
        match parse_ai_edit_json(&raw, effective_dur)? {
            ParsedAiEdit::Keep(mut keeps) => all_keeps.append(&mut keeps),
            ParsedAiEdit::Cuts(mut cuts) => all_cuts.append(&mut cuts),
        }
    }

    let (merged, merged_keeps) = if !all_keeps.is_empty() {
        invert_keep_spans_with_topics(all_keeps, effective_dur)
    } else {
        (normalize_ai_segments(all_cuts), Vec::new())
    };
    save_cached_ai_cuts(data_dir, cfg, video_id, &used_model, &merged, &merged_keeps);
    Ok((merged, merged_keeps, used_model, false))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cue(start: f64, end: f64, text: &str) -> TranscriptCue {
        TranscriptCue {
            start_secs: start,
            end_secs: end,
            text: text.to_owned(),
        }
    }

    #[test]
    fn compresses_rolling_captions_without_duplication() {
        let cues = vec![
            cue(10.0, 12.0, "Oh no."),
            cue(10.0, 14.0, "Oh no. 7 tahun."),
            cue(14.5, 16.0, "Tapi menurut lu possible?"),
        ];
        let blocks = compress_transcript_for_ai(&cues);
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].2, "Oh no. 7 tahun. Tapi menurut lu possible?");
    }

    #[test]
    fn parses_fenced_json_and_mmss_timestamps() {
        let raw = r#"```json
        {
          "cuts": [
            { "start": "02:10", "end": "03:05", "reason": "Donation reading" },
            { "start": 400.0, "end": 445.5, "reason": "Chat banter" },
            { "start": 446.0, "end": 460.0, "reason": "Chat banter" }
          ]
        }
        ```"#;
        let segs = parse_ai_cuts_json(raw, 1200.0).expect("valid cuts json");
        assert_eq!(segs.len(), 2);
        assert!((segs[0].start - 130.0).abs() < 0.1);
        assert!((segs[0].end - 185.0).abs() < 0.1);
        assert_eq!(segs[0].reason, "Donation reading");
        // Adjacent 400..445.5 and 446..460 should merge cleanly
        assert!((segs[1].start - 400.0).abs() < 0.1);
        assert!((segs[1].end - 460.0).abs() < 0.1);
    }

    #[test]
    fn builds_deduplicated_rotation_candidates() {
        let mut cfg = AiCutConfig::default();
        cfg.gemini_api_key = "AIza-test".to_owned();
        cfg.gemini_model = "gemini-4-hydrogen".to_owned();
        cfg.fallback_models = "gemini-3.5-flash-lite, gemini-4-hydrogen, custom-fast".to_owned();
        let list = cfg.candidate_models();
        assert_eq!(list[0], "gemini-4-hydrogen");
        assert_eq!(list[1], "gemini-3.5-flash-lite");
        assert_eq!(list[2], "custom-fast");
        assert!(list.iter().filter(|m| m.as_str() == "gemini-4-hydrogen").count() == 1);

        // Cross-provider fallback includes OpenAI-compatible when configured
        cfg.openai_api_key = "sk-test".to_owned();
        let endpoints = cfg.candidate_endpoints();
        assert!(endpoints.iter().any(|(p, _)| *p == AiProvider::OpenAiCompatible));

        cfg.auto_rotate_models = false;
        assert_eq!(cfg.candidate_models(), vec!["gemini-4-hydrogen"]);
    }

    #[test]
    fn inverts_keep_story_spans_into_intro_intermission_and_outro_cuts() {
        let raw = r#"{
            "keep": [
                { "start": "15:00", "end": "28:00", "topic": "Story 1: Haunted dorm" },
                { "start": "34:00", "end": "48:00", "topic": "Story 2: Night bus" }
            ]
        }"#;
        let cuts = parse_ai_cuts_json(raw, 3600.0).expect("valid keep json");
        assert_eq!(cuts.len(), 3);
        // 1. Intro cut: 1s .. ~899.4s
        assert!((cuts[0].start - 1.0).abs() < 0.1);
        assert!((cuts[0].end - 899.4).abs() < 0.2);
        assert!(cuts[0].reason.contains("Haunted dorm"));
        // 2. Intermission cut: ~1680.5s .. ~2039.4s
        assert!((cuts[1].start - 1680.5).abs() < 0.2);
        assert!((cuts[1].end - 2039.4).abs() < 0.2);
        // 3. Outro cut: ~2880.5s .. ~3599s
        assert!((cuts[2].start - 2880.5).abs() < 0.2);
        assert!((cuts[2].end - 3599.0).abs() < 0.2);
    }

    #[test]
    fn ignores_empty_cached_ai_cuts() {
        let dir = std::env::temp_dir().join(format!(
            "yt_rust_ai_cut_empty_cache_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let cfg = AiCutConfig::default();
        let path = cache_file_path(&dir, &cfg, "vid123");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            r#"{"video_id":"vid123","model":"test","segments":[],"keep_spans":[]}"#,
        )
        .unwrap();
        assert!(load_cached_ai_cuts(&dir, &cfg, "vid123").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
