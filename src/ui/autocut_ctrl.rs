use std::time::{Duration, Instant};

use crate::ai_cut::AiCutConfig;
use crate::autocut::{
    AutoCutConfig, AutoCutKind, AutoCutPhase, AutoCutSource, resolve_fade_cut_target,
    smooth_fade_curve,
};
use crate::backend::Request;
use crate::i18n;
use crate::ui::state::Page;
use crate::ui::{YtApp, format_duration};

impl YtApp {
    pub(super) fn rebuild_autocut(&mut self) {
        let dur = self.playback.duration;
        self.autocut.rebuild(&self.transcript, self.autocut_config, dur);
    }

    pub(super) fn recompute_autocut_effective(&mut self) {
        self.autocut
            .recompute_effective(&self.transcript, self.autocut_config);
    }

    pub(super) fn cancel_autocut_transition(&mut self, restore_mpv: bool) {
        let was_fading = self.autocut.is_fading_audio();
        let was_speeding = self.autocut.is_speeding_up();
        self.autocut.phase = AutoCutPhase::Idle;
        self.autocut.visual_dim = 0.0;
        self.autocut.volume_gain = 1.0;
        if restore_mpv {
            if let Some(mpv) = &self.mpv {
                if was_fading && !self.sleep_fade_active {
                    mpv.set_volume(self.volume);
                }
                if was_speeding && self.hold_boost_restore_speed.is_none() {
                    mpv.set_speed(self.speed);
                }
            }
        }
    }

    pub(super) fn set_autocut_enabled(&mut self, enabled: bool) {
        if self.autocut.enabled == enabled {
            return;
        }
        self.autocut.enabled = enabled;
        if enabled {
            if !self.autocut.segments_built {
                self.rebuild_autocut();
            } else {
                self.recompute_autocut_effective();
            }
            self.autocut.bypass_segment = None;
            self.autocut.last_cut_target = -1.0;
            self.autocut.last_observed_pos = self.playback.time_pos;
            let n = self.autocut.silence_segments.len();
            if n > 0 {
                self.toast(i18n::tf(
                    "watch.transcript.autocut_on_summary",
                    &[
                        ("mode", self.autocut_config.mode.label()),
                        ("count", &n.to_string()),
                        ("saved", &format_duration(self.autocut.silence_saved_secs)),
                    ],
                ));
            } else {
                self.toast(i18n::t("watch.transcript.autocut_on_none"));
            }
        } else {
            self.cancel_autocut_transition(true);
            self.recompute_autocut_effective();
            self.autocut.status_badge = None;
            self.toast(i18n::t("watch.transcript.autocut_off"));
        }
    }

    pub(super) fn set_ai_cut_enabled(&mut self, enabled: bool) {
        if self.autocut.ai_enabled == enabled {
            return;
        }
        self.autocut.ai_enabled = enabled;
        self.cancel_autocut_transition(true);
        self.recompute_autocut_effective();
        if enabled {
            self.autocut.bypass_segment = None;
            self.autocut.last_cut_target = -1.0;
            self.autocut.last_observed_pos = self.playback.time_pos;
            self.toast(i18n::tf(
                "watch.transcript.aicut_on_summary",
                &[
                    (
                        "count",
                        &self
                            .autocut
                            .ai_segments
                            .iter()
                            .filter(|s| s.enabled)
                            .count()
                            .to_string(),
                    ),
                    ("saved", &format_duration(self.autocut.ai_saved_secs)),
                ],
            ));
        } else {
            self.autocut.status_badge = None;
            self.toast(i18n::t("watch.transcript.aicut_off"));
        }
    }

    fn alloc_video_ai_req_id(&mut self) -> u64 {
        self.next_video_ai_req_id = self.next_video_ai_req_id.wrapping_add(1).max(1);
        self.next_video_ai_req_id
    }

    pub(super) fn request_video_summary(&mut self, force_refresh: bool) {
        let Some(w) = self.watch.clone() else {
            return;
        };
        if w.is_live || self.transcript.is_empty() {
            self.video_ai.summary_error = Some("Transcript is required for AI summary.".to_owned());
            return;
        }
        if !self.ai_cut_config.has_any_provider_configured() {
            self.settings_tab = crate::ui::state::SettingsTab::Ai;
            self.page = Page::Settings;
            return;
        }
        if self.video_ai.summary_loading {
            return;
        }
        let duration = if self.playback.duration > 1.0 {
            self.playback.duration
        } else {
            w.duration_secs
        };
        let request_id = self.alloc_video_ai_req_id();
        self.video_ai.summary_loading = true;
        self.video_ai.summary_req_id = Some(request_id);
        self.video_ai.summary_req_lang = Some(self.ai_cut_config.output_language);
        self.video_ai.summary_error = None;
        let _ = self.backend.tx.send(Request::SummarizeVideo {
            request_id,
            video_id: w.id.clone(),
            video_title: w.title.clone(),
            video_duration: duration,
            cues: self.transcript.clone(),
            config: self.ai_cut_config.clone(),
            force_refresh,
        });
    }

    pub(super) fn request_video_chapters(&mut self, force_refresh: bool) {
        let Some(w) = self.watch.clone() else {
            return;
        };
        if w.is_live || self.transcript.is_empty() {
            self.video_ai.chapters_error =
                Some("Transcript is required for AI timestamps.".to_owned());
            return;
        }
        if !self.ai_cut_config.has_any_provider_configured() {
            self.settings_tab = crate::ui::state::SettingsTab::Ai;
            self.page = Page::Settings;
            return;
        }
        if self.video_ai.chapters_loading {
            return;
        }
        let duration = if self.playback.duration > 1.0 {
            self.playback.duration
        } else {
            w.duration_secs
        };
        let request_id = self.alloc_video_ai_req_id();
        self.video_ai.chapters_loading = true;
        self.video_ai.chapters_req_id = Some(request_id);
        self.video_ai.chapters_req_lang = Some(self.ai_cut_config.output_language);
        self.video_ai.chapters_error = None;
        let _ = self.backend.tx.send(Request::GenerateVideoChapters {
            request_id,
            video_id: w.id.clone(),
            video_title: w.title.clone(),
            video_duration: duration,
            cues: self.transcript.clone(),
            config: self.ai_cut_config.clone(),
            force_refresh,
        });
    }

    pub(super) fn request_video_ai_ask(&mut self, question: String) {
        let trimmed = question.trim().to_owned();
        if trimmed.is_empty() {
            return;
        }
        let Some(w) = self.watch.clone() else {
            return;
        };
        if w.is_live || self.transcript.is_empty() {
            self.video_ai.ask_error = Some("Transcript is required to ask about this video.".to_owned());
            return;
        }
        if !self.ai_cut_config.has_any_provider_configured() {
            self.settings_tab = crate::ui::state::SettingsTab::Ai;
            self.page = Page::Settings;
            return;
        }
        if self.video_ai.ask_loading {
            return;
        }
        let request_id = self.alloc_video_ai_req_id();
        let history = self.video_ai.ask_messages.clone();
        self.video_ai
            .ask_messages
            .push(crate::video_ai::AiChatMessage::user(trimmed.clone()));
        self.video_ai.ask_draft.clear();
        self.video_ai.ask_loading = true;
        self.video_ai.ask_req_id = Some(request_id);
        self.video_ai.ask_error = None;
        let duration = if self.playback.duration > 1.0 {
            self.playback.duration
        } else {
            w.duration_secs
        };
        let _ = self.backend.tx.send(Request::AskVideoAi {
            request_id,
            video_title: w.title.clone(),
            video_duration: duration,
            cues: self.transcript.clone(),
            config: self.ai_cut_config.clone(),
            history,
            question: trimmed,
        });
    }

    pub(super) fn cancel_ai_cut(&mut self) {
        if let Some(request_id) = self.autocut.ai_req_id.take() {
            let _ = self.backend.tx.send(Request::CancelAiCut { request_id });
        }
        self.autocut.ai_loading = false;
        self.autocut.ai_error = None;
    }

    pub(super) fn request_ai_cut(&mut self, force_refresh: bool) {
        self.request_ai_cut_inner(force_refresh, true);
    }

    pub(super) fn request_ai_cut_inner(&mut self, force_refresh: bool, open_panel: bool) {
        let Some(w) = self.watch.clone() else {
            return;
        };
        if w.is_live {
            if open_panel {
                self.toast(i18n::t("watch.transcript.aicut_vods_only"));
            }
            return;
        }
        if self.transcript.is_empty() {
            if open_panel {
                self.toast(i18n::t("watch.transcript.aicut_needs_transcript"));
            }
            return;
        }
        if !self.ai_cut_config.has_any_provider_configured() {
            if open_panel {
                self.autocut.ai_error = Some(i18n::t("watch.transcript.aicut_needs_key").to_owned());
                self.autocut.ai_panel_open = true;
            }
            return;
        }
        if let Some(prev_req_id) = self.autocut.ai_req_id.take() {
            let _ = self.backend.tx.send(Request::CancelAiCut {
                request_id: prev_req_id,
            });
        }
        let request_id = self.alloc_video_ai_req_id();
        self.autocut.ai_loading = true;
        self.autocut.ai_req_id = Some(request_id);
        self.autocut.ai_error = None;
        if open_panel {
            self.autocut.ai_panel_open = true;
        }
        let _ = self.backend.tx.send(Request::AnalyzeAiCut {
            request_id,
            video_id: w.id.clone(),
            video_title: w.title.clone(),
            video_duration: self.playback.duration,
            cues: self.transcript.clone(),
            config: self.ai_cut_config.clone(),
            force_refresh,
        });
    }

    pub(super) fn maybe_auto_run_autocut(&mut self) {
        let cfg = self.autocut_config;
        let ai_cfg = self.ai_cut_config.clone();
        let is_shorts = self.page == Page::Shorts;
        let in_queue = !self.queue.is_empty() || !self.queue_history.is_empty();
        self.maybe_auto_run_autocut_with(cfg, &ai_cfg, is_shorts, in_queue);
    }

    pub(super) fn maybe_auto_run_autocut_with(
        &mut self,
        cfg: AutoCutConfig,
        ai_cfg: &AiCutConfig,
        is_shorts: bool,
        in_queue: bool,
    ) {
        if self.autocut.auto_ran_for_video || is_shorts || !cfg.auto_run.is_enabled(in_queue) {
            return;
        }
        let Some(w) = self.watch.clone() else {
            return;
        };
        if w.is_live || w.id.starts_with("local:") {
            return;
        }
        // Wait for transcript first; fetch silently in background if not loaded yet.
        if self.transcript.is_empty() {
            if !self.transcript_loading
                && self.transcript_error.is_none()
                && (w.transcript_params.is_some() || !w.captions.is_empty())
            {
                self.request_transcript(None);
            }
            return;
        }

        self.autocut.auto_ran_for_video = true;

        // 1. Always enable Silence Auto-Cut immediately (zero API dependency).
        if !self.autocut.enabled {
            self.autocut.enabled = true;
            self.autocut.bypass_segment = None;
            self.autocut.last_cut_target = -1.0;
            self.autocut.last_observed_pos = self.playback.time_pos;
            if !self.autocut.segments_built {
                self.autocut
                    .rebuild(&self.transcript, cfg, self.playback.duration);
            } else {
                self.autocut.recompute_effective(&self.transcript, cfg);
            }
        }

        // 2. If any AI provider is configured, also kick off AI Cut silently (using cache if present).
        if ai_cfg.has_any_provider_configured()
            && !self.autocut.ai_loading
            && self.autocut.ai_segments.is_empty()
        {
            let request_id = self.alloc_video_ai_req_id();
            self.autocut.ai_loading = true;
            self.autocut.ai_req_id = Some(request_id);
            self.autocut.ai_error = None;
            let _ = self.backend.tx.send(Request::AnalyzeAiCut {
                request_id,
                video_id: w.id.clone(),
                video_title: w.title.clone(),
                video_duration: self.playback.duration,
                cues: self.transcript.clone(),
                config: ai_cfg.clone(),
                force_refresh: false,
            });
        }
    }

    pub(super) fn tick_autocut(&mut self, ctx: &egui::Context) {
        let is_live = self.watch.as_ref().is_some_and(|w| w.is_live);
        let is_shorts = self.page == Page::Shorts;
        if !self.autocut.is_active()
            || is_live
            || is_shorts
            || self.watch.is_none()
            || self.watch_loading
            || self.playback.eof
            || self.sleep_fade_active
            || self.seeking_pos.is_some()
            || self.pending_key_seek.is_some()
        {
            if self.autocut.is_transitioning() {
                self.cancel_autocut_transition(true);
            }
            return;
        }

        let pos = self.playback.time_pos.max(0.0);
        let dur = self.playback.duration;

        if self.playback.paused {
            if self.autocut.is_transitioning() {
                self.cancel_autocut_transition(true);
            }
            self.autocut.last_observed_pos = pos;
            return;
        }

        if self.hold_boost_restore_speed.is_some() {
            if self.autocut.is_speeding_up() {
                // Leave mpv speed owned by the active 2x hold-boost.
                self.cancel_autocut_transition(false);
            }
            self.autocut.last_observed_pos = pos;
            return;
        }

        // Detect manual user seeks so we never yank them away from a segment they scrubbed into.
        if matches!(
            self.autocut.phase,
            AutoCutPhase::Idle | AutoCutPhase::SpeedUp { .. } | AutoCutPhase::FadeOut { .. }
        ) {
            let jumped = self.autocut.last_observed_pos > 0.5
                && (pos - self.autocut.last_observed_pos).abs() > 1.75;
            if jumped {
                if self.autocut.is_transitioning() {
                    self.cancel_autocut_transition(true);
                }
                if let Some(seg) = self.autocut.find_segment_at(pos) {
                    self.autocut.bypass_segment = Some((seg.start, seg.end));
                }
            }
            self.autocut.last_observed_pos = pos;
        }

        if let Some((bs, be)) = self.autocut.bypass_segment {
            let settling = self
                .mpv
                .as_ref()
                .is_some_and(|m| m.recently_seeked(Duration::from_millis(900)));
            if !settling && (pos < bs - 0.5 || pos > be + 0.5) {
                self.autocut.bypass_segment = None;
            }
        }

        // Keep overlay badge repainting smoothly until it expires.
        if let Some((_, at)) = &self.autocut.status_badge {
            if at.elapsed() >= Duration::from_millis(1900) {
                self.autocut.status_badge = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }

        let fade_ms = self.autocut_config.fade_ms.clamp(60, 500);
        let phase = self.autocut.phase.clone();

        match phase {
            AutoCutPhase::FadeOut {
                seg_start,
                seg_bounds,
                target,
                exact_seek,
                source,
                reason,
                started_at,
                duration_ms,
            } => {
                let frac = (started_at.elapsed().as_secs_f64()
                    / (duration_ms.max(40) as f64 / 1000.0))
                    .clamp(0.0, 1.0);
                let eased = smooth_fade_curve(frac);
                let gain = (1.0 - eased).clamp(0.0, 1.0);
                self.autocut.volume_gain = gain;
                self.autocut.visual_dim = eased as f32;
                if let Some(mpv) = &self.mpv {
                    if !self.muted {
                        mpv.set_volume(self.volume * gain);
                    }
                    if frac >= 1.0 {
                        if exact_seek {
                            mpv.seek_abs(target);
                        } else {
                            mpv.seek_abs_keyframe(target);
                        }
                        self.autocut.last_cut_target = target;
                        self.autocut.bypass_segment = Some(seg_bounds);
                        self.autocut.phase = AutoCutPhase::Seeking {
                            seg_start,
                            seg_bounds,
                            target,
                            source,
                            reason,
                            seeked_at: Instant::now(),
                        };
                    }
                } else {
                    self.cancel_autocut_transition(false);
                }
                ctx.request_repaint_after(Duration::from_millis(16));
            }
            AutoCutPhase::Seeking {
                seg_start,
                seg_bounds,
                target,
                source,
                reason,
                seeked_at,
            } => {
                self.autocut.volume_gain = 0.0;
                self.autocut.visual_dim = 1.0;
                let elapsed = seeked_at.elapsed();
                let moved_from_start =
                    (pos - seg_start).abs() > 0.6 || (target - seg_start) <= 1.0;
                let landed = moved_from_start
                    && (pos - target).abs() <= 4.0
                    && !self.playback.buffering
                    && !self.playback.seeking
                    && elapsed >= Duration::from_millis(60);
                let timed_out = elapsed >= Duration::from_millis(2200);
                if landed || timed_out {
                    if landed {
                        let cut_secs = (target - seg_start).max(0.0);
                        self.autocut.cuts_done += 1;
                        self.autocut.saved_so_far_secs += cut_secs;
                        let badge = match source {
                            AutoCutSource::Ai => {
                                let label = reason
                                    .as_deref()
                                    .unwrap_or_else(|| i18n::t("watch.transcript.segment_default"));
                                format!(
                                    "{} · {label} (-{})",
                                    i18n::t("watch.transcript.aicut_title"),
                                    format_duration(cut_secs)
                                )
                            }
                            AutoCutSource::Silence => {
                                let secs = cut_secs.round().max(1.0) as u64;
                                i18n::tf(
                                    "watch.transcript.cut_pause_reason",
                                    &[("secs", &secs.to_string())],
                                )
                            }
                        };
                        self.autocut.status_badge = Some((badge, Instant::now()));
                    }
                    self.autocut.bypass_segment = Some(seg_bounds);
                    self.autocut.last_observed_pos = pos;
                    self.autocut.phase = AutoCutPhase::FadeIn {
                        started_at: Instant::now(),
                        duration_ms: fade_ms,
                    };
                }
                ctx.request_repaint_after(Duration::from_millis(16));
            }
            AutoCutPhase::FadeIn {
                started_at,
                duration_ms,
            } => {
                let frac = (started_at.elapsed().as_secs_f64()
                    / (duration_ms.max(40) as f64 / 1000.0))
                    .clamp(0.0, 1.0);
                let eased = smooth_fade_curve(frac);
                self.autocut.volume_gain = eased;
                self.autocut.visual_dim = (1.0 - eased) as f32;
                if let Some(mpv) = &self.mpv {
                    if !self.muted {
                        mpv.set_volume(self.volume * eased);
                    }
                }
                if frac >= 1.0 {
                    self.autocut.volume_gain = 1.0;
                    self.autocut.visual_dim = 0.0;
                    self.autocut.phase = AutoCutPhase::Idle;
                    self.autocut.last_observed_pos = pos;
                    if let Some(mpv) = &self.mpv {
                        mpv.set_volume(self.volume);
                    }
                } else {
                    ctx.request_repaint_after(Duration::from_millis(16));
                }
            }
            AutoCutPhase::SpeedUp {
                seg_start,
                seg_end,
                boost_speed,
            } => {
                if pos >= seg_end - 0.12 || pos < seg_start - 0.5 {
                    if let Some(mpv) = &self.mpv {
                        mpv.set_speed(self.speed);
                    }
                    if pos >= seg_end - 0.12 {
                        let span = (seg_end - seg_start).max(0.0);
                        self.autocut.cuts_done += 1;
                        self.autocut.saved_so_far_secs +=
                            span * (1.0 - 1.0 / boost_speed.max(1.05));
                    }
                    self.autocut.last_cut_target = seg_end;
                    self.autocut.phase = AutoCutPhase::Idle;
                } else {
                    ctx.request_repaint_after(Duration::from_millis(33));
                }
            }
            AutoCutPhase::Idle => {
                self.autocut.visual_dim = 0.0;
                self.autocut.volume_gain = 1.0;
                if !self.autocut.segments_built && !self.transcript.is_empty() && dur > 1.0 {
                    self.rebuild_autocut();
                }
                let ab = match (self.ab_loop_a, self.ab_loop_b) {
                    (Some(a), Some(b)) if b > a => Some((a, b)),
                    _ => None,
                };
                let found = self
                    .autocut
                    .find_segment_at(pos)
                    .filter(|s| {
                        let in_span = pos >= s.start && pos < s.end - 0.55;
                        let not_recent = (s.end - self.autocut.last_cut_target).abs() > 0.4;
                        let not_bypassed = self.autocut.bypass_segment.is_none_or(|(bs, be)| {
                            (bs - s.start).abs() > 0.25 || (be - s.end).abs() > 0.25
                        });
                        let in_ab = ab.is_none_or(|(a, b)| s.start >= a && s.end <= b);
                        in_span && not_recent && not_bypassed && in_ab
                    })
                    .cloned();
                if let Some(seg) = found {
                    match seg.kind {
                        AutoCutKind::FadeCut => {
                            if let Some((target, exact_seek)) =
                                resolve_fade_cut_target(pos, seg.end, dur)
                            {
                                self.autocut.phase = AutoCutPhase::FadeOut {
                                    seg_start: pos,
                                    seg_bounds: (seg.start, seg.end),
                                    target,
                                    exact_seek,
                                    source: seg.source,
                                    reason: seg.reason,
                                    started_at: Instant::now(),
                                    duration_ms: fade_ms,
                                };
                                ctx.request_repaint_after(Duration::from_millis(16));
                            }
                        }
                        AutoCutKind::SpeedUp => {
                            let boost = (self.speed * self.autocut_config.preset.boost_speed())
                                .clamp(1.5, 4.0);
                            if boost > self.speed + 0.15 {
                                if let Some(mpv) = &self.mpv {
                                    mpv.set_speed(boost);
                                    self.autocut.phase = AutoCutPhase::SpeedUp {
                                        seg_start: pos,
                                        seg_end: seg.end,
                                        boost_speed: boost,
                                    };
                                    ctx.request_repaint_after(Duration::from_millis(33));
                                }
                            }
                        }
                    }
                }
            }
        }
    }

}
