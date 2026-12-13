use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::ai_cut::AiCutSegment;
use crate::model::TranscriptCue;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AutoCutMode {
    /// Speed up short pauses smoothly (zero seek delay) and fade-cut long pauses.
    #[default]
    Hybrid,
    /// Fade audio/video and jump-cut every detected pause directly to the next speech cue.
    FadeCut,
}

impl AutoCutMode {
    pub const ALL: [Self; 2] = [Self::Hybrid, Self::FadeCut];

    pub fn label(self) -> &'static str {
        match self {
            Self::Hybrid => crate::i18n::t("models.autocut_mode.hybrid"),
            Self::FadeCut => crate::i18n::t("models.autocut_mode.fade_cut"),
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Hybrid => crate::i18n::t("models.autocut_mode.hybrid_desc"),
            Self::FadeCut => crate::i18n::t("models.autocut_mode.fade_cut_desc"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AutoCutPreset {
    Relaxed,
    #[default]
    Normal,
    Tight,
}

impl AutoCutPreset {
    pub const ALL: [Self; 3] = [Self::Relaxed, Self::Normal, Self::Tight];

    pub fn label(self) -> &'static str {
        match self {
            Self::Relaxed => crate::i18n::t("models.autocut_preset.relaxed"),
            Self::Normal => crate::i18n::t("models.autocut_preset.normal"),
            Self::Tight => crate::i18n::t("models.autocut_preset.tight"),
        }
    }

    /// Minimum raw dead-air gap (in seconds) between merged speech blocks to consider cutting.
    pub fn min_gap_secs(self) -> f64 {
        match self {
            Self::Relaxed => 4.0,
            Self::Normal => 2.5,
            Self::Tight => 1.5,
        }
    }

    /// Breathing room kept after the previous sentence ends before starting the cut/speed-up.
    pub fn pad_out_secs(self) -> f64 {
        match self {
            Self::Relaxed => 0.45,
            Self::Normal => 0.35,
            Self::Tight => 0.25,
        }
    }

    /// Lead-in kept before the next sentence begins so words are never clipped.
    pub fn pad_in_secs(self) -> f64 {
        match self {
            Self::Relaxed => 0.35,
            Self::Normal => 0.25,
            Self::Tight => 0.20,
        }
    }

    /// In Hybrid mode, gaps whose cuttable span is at least this long use Fade-Cut;
    /// shorter gaps use smooth speed-up.
    pub fn hybrid_cut_threshold_secs(self) -> f64 {
        match self {
            Self::Relaxed => 7.0,
            Self::Normal => 5.5,
            Self::Tight => 4.0,
        }
    }

    /// Temporary playback speed used for short pauses in Hybrid mode.
    pub fn boost_speed(self) -> f64 {
        match self {
            Self::Relaxed => 2.25,
            Self::Normal => 2.75,
            Self::Tight => 3.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AutoRunMode {
    #[default]
    Off,
    QueueOnly,
    AllVods,
}

impl AutoRunMode {
    pub const ALL: [Self; 3] = [Self::Off, Self::QueueOnly, Self::AllVods];

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => crate::i18n::t("models.autorun_mode.off"),
            Self::QueueOnly => crate::i18n::t("models.autorun_mode.queue_only"),
            Self::AllVods => crate::i18n::t("models.autorun_mode.all_vods"),
        }
    }

    pub fn pill_label(self) -> &'static str {
        match self {
            Self::Off => crate::i18n::t("models.autorun_mode.pill_off"),
            Self::QueueOnly => crate::i18n::t("models.autorun_mode.pill_queue"),
            Self::AllVods => crate::i18n::t("models.autorun_mode.pill_always"),
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::QueueOnly,
            Self::QueueOnly => Self::AllVods,
            Self::AllVods => Self::Off,
        }
    }

    pub fn is_enabled(self, in_queue: bool) -> bool {
        match self {
            Self::Off => false,
            Self::QueueOnly => in_queue,
            Self::AllVods => true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoCutConfig {
    #[serde(default)]
    pub mode: AutoCutMode,
    #[serde(default)]
    pub preset: AutoCutPreset,
    #[serde(default)]
    pub auto_run: AutoRunMode,
    /// Ignore pure non-speech caption tags like `[Music]`, `[Applause]`, `♪`.
    #[serde(default = "default_true")]
    pub skip_non_speech_cues: bool,
    /// Paint a subtle dip-to-dark fade over the video surface during fade-cuts.
    #[serde(default = "default_true")]
    pub visual_fade: bool,
    /// Duration of fade-out and fade-in ramps in milliseconds.
    #[serde(default = "default_fade_ms")]
    pub fade_ms: u32,
}

fn default_true() -> bool {
    true
}

fn default_fade_ms() -> u32 {
    180
}

impl Default for AutoCutConfig {
    fn default() -> Self {
        Self {
            mode: AutoCutMode::Hybrid,
            preset: AutoCutPreset::Normal,
            auto_run: AutoRunMode::Off,
            skip_non_speech_cues: true,
            visual_fade: true,
            fade_ms: default_fade_ms(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoCutKind {
    FadeCut,
    SpeedUp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoCutSource {
    Silence,
    Ai,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AutoCutSegment {
    pub start: f64,
    pub end: f64,
    pub kind: AutoCutKind,
    pub source: AutoCutSource,
    pub reason: Option<String>,
}

impl AutoCutSegment {
    pub fn duration(&self) -> f64 {
        (self.end - self.start).max(0.0)
    }

    pub fn estimated_saved_secs(&self, boost_speed: f64) -> f64 {
        let dur = self.duration();
        match self.kind {
            AutoCutKind::FadeCut => dur,
            AutoCutKind::SpeedUp => {
                let sp = boost_speed.max(1.05);
                dur * (1.0 - 1.0 / sp)
            }
        }
    }
}

#[derive(Clone, Debug, Default)]
pub enum AutoCutPhase {
    #[default]
    Idle,
    FadeOut {
        seg_start: f64,
        target: f64,
        source: AutoCutSource,
        reason: Option<String>,
        started_at: Instant,
        duration_ms: u32,
    },
    Seeking {
        seg_start: f64,
        target: f64,
        source: AutoCutSource,
        reason: Option<String>,
        seeked_at: Instant,
    },
    FadeIn {
        started_at: Instant,
        duration_ms: u32,
    },
    SpeedUp {
        seg_start: f64,
        seg_end: f64,
        boost_speed: f64,
    },
}

/// Per-watch-tab Auto-Cut & AI Cut runtime state.
#[derive(Clone, Debug)]
pub struct AutoCutRuntime {
    /// Opt-in silence Auto-Cut toggle for the current video.
    pub enabled: bool,
    /// Guards automatic Queue/VOD activation so it runs once per video without fighting manual toggles.
    pub auto_ran_for_video: bool,
    pub settings_open: bool,
    pub segments_built: bool,
    /// Silence-only dead-air segments detected from transcript timestamps.
    pub silence_segments: Vec<AutoCutSegment>,
    pub silence_saved_secs: f64,
    /// AI-detected content cuts (e.g. donation readings, chat banter).
    pub ai_enabled: bool,
    pub ai_loading: bool,
    pub ai_error: Option<String>,
    pub ai_model_used: Option<String>,
    pub ai_from_cache: bool,
    pub ai_panel_open: bool,
    pub ai_segments: Vec<AiCutSegment>,
    pub ai_saved_secs: f64,
    /// Effective sorted, non-overlapping active segments (merged from enabled Silence + AI sources).
    pub segments: Vec<AutoCutSegment>,
    pub total_saved_secs: f64,
    /// Precomputed per-cue flags (O(1) lookup during UI rendering so 5,000+ cue VODs stay 60+ FPS).
    pub cue_is_non_speech: Vec<bool>,
    /// Precomputed `cue_idx -> segment_idx` for inline pause/cut badges (O(1) lookup).
    pub cue_cut_before: Vec<Option<usize>>,
    pub cuts_done: u32,
    pub saved_so_far_secs: f64,
    pub phase: AutoCutPhase,
    /// Visual dim strength `0.0..=1.0` applied as a soft dip-to-dark overlay during fade cuts.
    pub visual_dim: f32,
    /// Current audio volume multiplier `0.0..=1.0` while fading (`1.0` when idle).
    pub volume_gain: f64,
    /// If the user manually seeks inside a segment, skip auto-cutting that segment until they leave it.
    pub bypass_segment: Option<(f64, f64)>,
    /// Prevents immediately re-triggering the same target after landing.
    pub last_cut_target: f64,
    /// Short transient status text shown on the player overlay.
    pub status_badge: Option<(String, Instant)>,
    /// Last observed playback position to detect manual user seeks.
    pub last_observed_pos: f64,
}

impl Default for AutoCutRuntime {
    fn default() -> Self {
        Self {
            enabled: false,
            auto_ran_for_video: false,
            settings_open: false,
            segments_built: false,
            silence_segments: Vec::new(),
            silence_saved_secs: 0.0,
            ai_enabled: false,
            ai_loading: false,
            ai_error: None,
            ai_model_used: None,
            ai_from_cache: false,
            ai_panel_open: false,
            ai_segments: Vec::new(),
            ai_saved_secs: 0.0,
            segments: Vec::new(),
            total_saved_secs: 0.0,
            cue_is_non_speech: Vec::new(),
            cue_cut_before: Vec::new(),
            cuts_done: 0,
            saved_so_far_secs: 0.0,
            phase: AutoCutPhase::Idle,
            visual_dim: 0.0,
            volume_gain: 1.0,
            bypass_segment: None,
            last_cut_target: -1.0,
            status_badge: None,
            last_observed_pos: 0.0,
        }
    }
}

impl AutoCutRuntime {
    pub fn reset_for_new_video(&mut self) {
        *self = Self::default();
    }

    pub fn is_active(&self) -> bool {
        self.enabled || (self.ai_enabled && self.ai_segments.iter().any(|s| s.enabled))
    }

    pub fn rebuild(&mut self, cues: &[TranscriptCue], cfg: AutoCutConfig, video_duration: f64) {
        self.silence_segments = build_autocut_segments(cues, cfg, video_duration);
        self.segments_built = true;
        let boost = cfg.preset.boost_speed();
        self.silence_saved_secs = self
            .silence_segments
            .iter()
            .map(|s| s.estimated_saved_secs(boost))
            .sum();
        self.cue_is_non_speech = cues.iter().map(|c| is_non_speech_cue(&c.text)).collect();
        self.recompute_effective(cues, cfg);
    }

    /// Recomputes merged active `segments` and O(1) `cue_cut_before` lookup table whenever
    /// silence/AI toggles or individual AI segment checkboxes change.
    pub fn recompute_effective(&mut self, cues: &[TranscriptCue], cfg: AutoCutConfig) {
        self.ai_saved_secs = self
            .ai_segments
            .iter()
            .filter(|s| s.enabled)
            .map(|s| (s.end - s.start).max(0.0))
            .sum();

        let mut active: Vec<AutoCutSegment> = Vec::new();
        if self.ai_enabled {
            for ai in &self.ai_segments {
                if !ai.enabled || ai.end <= ai.start + 0.5 {
                    continue;
                }
                active.push(AutoCutSegment {
                    start: ai.start,
                    end: ai.end,
                    kind: AutoCutKind::FadeCut,
                    source: AutoCutSource::Ai,
                    reason: (!ai.reason.trim().is_empty()).then(|| ai.reason.trim().to_owned()),
                });
            }
        }
        if self.enabled {
            for s in &self.silence_segments {
                // Skip silence segments that overlap an active AI cut so AI cuts take priority cleanly.
                let overlaps_ai = active.iter().any(|a| {
                    a.source == AutoCutSource::Ai
                        && s.start < a.end + 0.35
                        && s.end > a.start - 0.35
                });
                if !overlaps_ai {
                    active.push(s.clone());
                }
            }
        }
        active.sort_by(|a, b| a.start.total_cmp(&b.start).then_with(|| a.end.total_cmp(&b.end)));

        let boost = cfg.preset.boost_speed();
        self.total_saved_secs = active.iter().map(|s| s.estimated_saved_secs(boost)).sum();
        self.segments = active;

        // Precompute cue_idx -> segment_idx in O(N + M) so rendering is O(1) per visible row.
        self.cue_cut_before.clear();
        self.cue_cut_before.resize(cues.len(), None);
        if !self.segments.is_empty() && !cues.is_empty() {
            let mut seg_idx = 0usize;
            for (cue_idx, cue) in cues.iter().enumerate() {
                if cfg.skip_non_speech_cues
                    && self
                        .cue_is_non_speech
                        .get(cue_idx)
                        .copied()
                        .unwrap_or(false)
                {
                    continue;
                }
                while seg_idx < self.segments.len()
                    && self.segments[seg_idx].end < cue.start_secs - 1.5
                {
                    seg_idx += 1;
                }
                if seg_idx < self.segments.len() {
                    let seg = &self.segments[seg_idx];
                    if cue.start_secs >= seg.end - 0.5 && cue.start_secs <= seg.end + 1.5 {
                        self.cue_cut_before[cue_idx] = Some(seg_idx);
                        seg_idx += 1;
                    }
                }
            }
        }
    }

    pub fn is_transitioning(&self) -> bool {
        !matches!(self.phase, AutoCutPhase::Idle)
    }

    pub fn is_fading_audio(&self) -> bool {
        matches!(
            self.phase,
            AutoCutPhase::FadeOut { .. }
                | AutoCutPhase::Seeking { .. }
                | AutoCutPhase::FadeIn { .. }
        )
    }

    pub fn is_speeding_up(&self) -> bool {
        matches!(self.phase, AutoCutPhase::SpeedUp { .. })
    }

    /// Binary-search lookup for an active segment containing `pos` in O(log M).
    pub fn find_segment_at(&self, pos: f64) -> Option<&AutoCutSegment> {
        let idx = self.segments.partition_point(|s| s.end <= pos);
        self.segments
            .get(idx)
            .filter(|s| pos >= s.start - 0.2 && pos <= s.end + 0.2)
    }

    /// Returns a subtle label to display on the player surface while actively cutting/boosting,
    /// or briefly right after a cut completes.
    pub fn active_overlay_label(&self) -> Option<(String, AutoCutSource)> {
        match &self.phase {
            AutoCutPhase::FadeOut {
                seg_start,
                target,
                source,
                reason,
                ..
            }
            | AutoCutPhase::Seeking {
                seg_start,
                target,
                source,
                reason,
                ..
            } => {
                let secs = (target - seg_start).max(0.0).round() as u64;
                let prefix = match source {
                    AutoCutSource::Ai => reason
                        .as_deref()
                        .map(|r| format!("AI Cut · {r}"))
                        .unwrap_or_else(|| "AI Cut".to_owned()),
                    AutoCutSource::Silence => "Auto-Cut".to_owned(),
                };
                if secs > 0 {
                    Some((format!("{prefix} · -{secs}s"), *source))
                } else {
                    Some((prefix, *source))
                }
            }
            AutoCutPhase::SpeedUp { boost_speed, .. } => Some((
                format!("Auto-Cut · {boost_speed:.2}×"),
                AutoCutSource::Silence,
            )),
            AutoCutPhase::FadeIn { .. } | AutoCutPhase::Idle => {
                self.status_badge.as_ref().and_then(|(msg, at)| {
                    (at.elapsed().as_millis() < 1800).then(|| {
                        let src = if msg.starts_with("AI Cut") {
                            AutoCutSource::Ai
                        } else {
                            AutoCutSource::Silence
                        };
                        (msg.clone(), src)
                    })
                })
            }
        }
    }
}

/// Zero-allocation check returning `true` when a caption cue contains only non-speech annotations
/// such as `[Music]`, `[Applause]`, `(laughter)`, `♪ ♪`, or punctuation.
/// Mixed cues like `[gasps] Oh no.` return `false` because actual speech remains.
pub fn is_non_speech_cue(text: &str) -> bool {
    let mut bracket_depth: u32 = 0;
    let mut paren_depth: u32 = 0;
    for ch in text.chars() {
        match ch {
            '[' => bracket_depth += 1,
            ']' => bracket_depth = bracket_depth.saturating_sub(1),
            '(' => paren_depth += 1,
            ')' => paren_depth = paren_depth.saturating_sub(1),
            '♪' | '♫' | '♬' | '♩' => {}
            _ if bracket_depth == 0 && paren_depth == 0 && ch.is_alphanumeric() => {
                return false;
            }
            _ => {}
        }
    }
    true
}

/// Smooth cosine ease-in-out curve `0.0..=1.0 -> 0.0..=1.0`.
pub fn smooth_fade_curve(t: f64) -> f64 {
    let x = t.clamp(0.0, 1.0);
    0.5 - 0.5 * (std::f64::consts::PI * x).cos()
}

/// Derives sorted, non-overlapping dead-air segments from transcript cues.
pub fn build_autocut_segments(
    cues: &[TranscriptCue],
    cfg: AutoCutConfig,
    video_duration: f64,
) -> Vec<AutoCutSegment> {
    if cues.is_empty() {
        return Vec::new();
    }

    // 1. Collect effective speech intervals, filtering pure non-speech tags if enabled.
    let mut intervals: Vec<(f64, f64)> = Vec::with_capacity(cues.len());
    for cue in cues {
        if !cue.start_secs.is_finite() || !cue.end_secs.is_finite() {
            continue;
        }
        if cfg.skip_non_speech_cues && is_non_speech_cue(&cue.text) {
            continue;
        }
        let start = cue.start_secs.max(0.0);
        // Guard against pathological YouTube VTT captions where a short cue's end timestamp
        // is stretched across a long silence until the next caption appears.
        let words = cue.text.split_whitespace().count();
        let max_reasonable_dur = ((words as f64) * 0.85 + 3.5).max(5.0);
        let raw_end = cue.end_secs.max(start + 0.2);
        let end = raw_end.min(start + max_reasonable_dur);
        intervals.push((start, end));
    }

    if intervals.is_empty() {
        return Vec::new();
    }

    // 2. Sort and merge overlapping / closely adjacent speech intervals.
    intervals.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
    let mut merged: Vec<(f64, f64)> = Vec::with_capacity(intervals.len());
    for (s, e) in intervals {
        if let Some(last) = merged.last_mut() {
            if s <= last.1 + 0.15 {
                if e > last.1 {
                    last.1 = e;
                }
                continue;
            }
        }
        merged.push((s, e));
    }

    let min_gap = cfg.preset.min_gap_secs();
    let pad_out = cfg.preset.pad_out_secs();
    let pad_in = cfg.preset.pad_in_secs();
    let hybrid_cut_min = cfg.preset.hybrid_cut_threshold_secs();
    let max_pos = if video_duration.is_finite() && video_duration > 1.0 {
        video_duration - 0.5
    } else {
        f64::INFINITY
    };

    let mut out = Vec::new();

    // 3. Optional leading silence (e.g. VOD "Starting Soon" screen before streamer talks).
    if let Some(&(first_start, _)) = merged.first() {
        let cut_start = 1.0_f64;
        let cut_end = (first_start - pad_in).min(max_pos);
        if first_start >= min_gap + 1.5 && cut_end - cut_start >= 1.25 {
            let kind = match cfg.mode {
                AutoCutMode::FadeCut => AutoCutKind::FadeCut,
                AutoCutMode::Hybrid => {
                    if cut_end - cut_start >= hybrid_cut_min {
                        AutoCutKind::FadeCut
                    } else {
                        AutoCutKind::SpeedUp
                    }
                }
            };
            out.push(AutoCutSegment {
                start: cut_start,
                end: cut_end,
                kind,
                source: AutoCutSource::Silence,
                reason: None,
            });
        }
    }

    // 4. Dead-air gaps between consecutive merged speech blocks.
    for pair in merged.windows(2) {
        let prev_end = pair[0].1;
        let next_start = pair[1].0;
        let raw_gap = next_start - prev_end;
        if raw_gap < min_gap {
            continue;
        }
        let cut_start = (prev_end + pad_out).max(0.0);
        let cut_end = (next_start - pad_in).min(max_pos);
        let span = cut_end - cut_start;
        if span < 0.75 {
            continue;
        }
        let kind = match cfg.mode {
            AutoCutMode::FadeCut => AutoCutKind::FadeCut,
            AutoCutMode::Hybrid => {
                if span >= hybrid_cut_min {
                    AutoCutKind::FadeCut
                } else {
                    AutoCutKind::SpeedUp
                }
            }
        };
        out.push(AutoCutSegment {
            start: cut_start,
            end: cut_end,
            kind,
            source: AutoCutSource::Silence,
            reason: None,
        });
    }

    out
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
    fn detects_pure_non_speech_cues_but_keeps_mixed_speech() {
        assert!(is_non_speech_cue("[berdehem]"));
        assert!(is_non_speech_cue("[terkesiap]"));
        assert!(is_non_speech_cue("[Music] [Applause]"));
        assert!(is_non_speech_cue("♪ ♪"));
        assert!(is_non_speech_cue("(laughter) ..."));
        assert!(!is_non_speech_cue("[gasps] Oh no."));
        assert!(!is_non_speech_cue("jadi tujuh"));
    }

    #[test]
    fn detects_gap_across_non_speech_cue_like_vod_screenshot() {
        let cues = vec![
            cue(1306.0, 1309.0, "[terkesiap] Oh no."),
            cue(1309.0, 1312.0, "Oh no."),
            cue(1309.0, 1313.5, "Oh no. Oh no. 7 tahun."),
            cue(1317.0, 1319.0, "[berdehem]"),
            cue(1333.0, 1336.0, "Tapi menurut lu possible enggak"),
            cue(1338.0, 1341.0, "jadi tujuh"),
        ];

        let cfg = AutoCutConfig::default();
        let segs = build_autocut_segments(&cues, cfg, 3600.0);
        assert_eq!(segs.len(), 2);
        let pause = &segs[1];
        assert_eq!(pause.kind, AutoCutKind::FadeCut);
        assert!((pause.start - 1313.85).abs() < 0.05);
        assert!((pause.end - 1332.75).abs() < 0.05);
    }

    #[test]
    fn hybrid_uses_speedup_for_short_gaps_and_fadecut_for_long_gaps() {
        let cues = vec![
            cue(1.0, 3.0, "Hello everyone"),
            cue(7.0, 9.0, "short story beat"),
            cue(25.0, 28.0, "now back to the main story"),
        ];
        let cfg = AutoCutConfig {
            mode: AutoCutMode::Hybrid,
            preset: AutoCutPreset::Normal,
            ..Default::default()
        };
        let segs = build_autocut_segments(&cues, cfg, 120.0);
        assert_eq!(segs.len(), 2);
        assert_eq!(segs[0].kind, AutoCutKind::SpeedUp);
        assert_eq!(segs[1].kind, AutoCutKind::FadeCut);

        let fade_only = AutoCutConfig {
            mode: AutoCutMode::FadeCut,
            ..cfg
        };
        let segs_fade = build_autocut_segments(&cues, fade_only, 120.0);
        assert_eq!(segs_fade.len(), 2);
        assert_eq!(segs_fade[0].kind, AutoCutKind::FadeCut);
        assert_eq!(segs_fade[1].kind, AutoCutKind::FadeCut);
    }

    #[test]
    fn merges_ai_cuts_over_overlapping_silence_cuts() {
        let cues = vec![
            cue(1.0, 3.0, "Start of story"),
            cue(20.0, 23.0, "Thanks for the 10k donation bro"),
            cue(40.0, 44.0, "Okay back to the story"),
        ];
        let cfg = AutoCutConfig::default();
        let mut rt = AutoCutRuntime::default();
        rt.enabled = true;
        rt.ai_enabled = true;
        rt.ai_segments = vec![AiCutSegment {
            start: 18.0,
            end: 39.5,
            reason: "Donation reading".to_owned(),
            enabled: true,
        }];
        rt.rebuild(&cues, cfg, 120.0);
        assert!(rt.segments.iter().any(|s| s.source == AutoCutSource::Ai));
        // The silence segment (3.35..19.75) overlaps 18.0..39.5 so it should not double-cut.
        assert_eq!(rt.segments.len(), 1);
        assert_eq!(rt.segments[0].reason.as_deref(), Some("Donation reading"));
    }

    #[test]
    fn smooth_fade_curve_endpoints_and_monotonicity() {
        assert!((smooth_fade_curve(0.0) - 0.0).abs() < 1e-6);
        assert!((smooth_fade_curve(0.5) - 0.5).abs() < 1e-6);
        assert!((smooth_fade_curve(1.0) - 1.0).abs() < 1e-6);
        assert!(smooth_fade_curve(0.25) < smooth_fade_curve(0.5));
        assert!(smooth_fade_curve(0.75) > smooth_fade_curve(0.5));
    }
}
