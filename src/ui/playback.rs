use std::collections::HashSet;
use std::time::{Duration, Instant};

use egui::ViewportCommand;

use crate::autocut::{AutoCutKind, AutoCutPhase, AutoCutSource, smooth_fade_curve};
use crate::backend::Request;
use crate::innertube;
use crate::model::{
    HwdecMode, PreferredQuality, SponsorAction, SponsorSegment, UpNextFilterMode, VideoItem,
    WatchData,
};
use crate::mpv::{MpvPlayer, PlaybackState};
use crate::ui::state::{
    HudIcon, LastSponsorSkip, MAIN_WIN_MIN_SIZE, Page, PlayerMenu, PlayerSlot, RightTab,
    SleepTimer, WIN_PIP_DEFAULT_SIZE, WIN_PIP_MAX_SIZE, WIN_PIP_MIN_SIZE,
};
use crate::ui::{YtApp, format_duration};

impl YtApp {
    pub(super) fn switch_quality(&mut self, idx: usize) {
        self.switch_quality_inner(idx, true, true);
    }

    pub(super) fn switch_quality_inner(&mut self, idx: usize, notify_toast: bool, is_manual: bool) {
        let Some(w) = &self.watch else { return };
        let Some(fmt) = w.video_formats.get(idx) else { return };
        let label = fmt.label();
        let target_h = fmt.height;
        let target_fps = fmt.fps;
        let target_bps = fmt.bitrate;
        let fmt_url = fmt.url.clone();
        let fmt_len = fmt.content_length;
        let fmt_has_audio = fmt.has_audio;
        let fmt_is_hls = fmt_url.contains(".m3u8") || fmt_url.contains("/manifest/hls");
        let is_live = w.is_live;
        let hls_url = w.hls_url.clone();

        if is_manual {
            if self.quality_mode == crate::model::QualitySelectionMode::RememberLast {
                self.preferred_quality = PreferredQuality::from_height(target_h);
            }
            self.audio_only_mode = false;
            self.abr_initial_format_idx = Some(idx);
            self.abr_target_height = Some(target_h);
            self.abr_downgraded = false;
            self.abr_upgrade_attempts = 0;
            self.abr_tried_formats.clear();
            self.buffering_since = None;
            self.stall_since = None;
            self.stable_playback_since = None;
            self.last_error = None;
        }
        // Capture current playback position before `ensure_active_mpv(false)` resets `self.playback`
        // when transitioning back from headless Audio-Only mode.
        let pos = self.playback.time_pos.max(0.0);

        self.ensure_active_mpv(false);

        if self.playing_hls_master {
            if let Some(mpv) = &self.mpv {
                let tracks = mpv.video_tracks();
                let picked = tracks
                    .iter()
                    .filter(|t| t.height == target_h)
                    .min_by_key(|t| (t.fps.round() as i32 - target_fps as i32).abs());
                if let Some(tr) = picked {
                    mpv.set_vid(Some(tr.id));
                    self.pending_hls_target_height = None;
                    self.selected_format_idx = Some(idx);
                    if notify_toast {
                        self.toast(format!("Quality: {label}"));
                    }
                    return;
                }
            }
        }

        if (self.playing_hls_master && hls_url.is_some())
            || fmt_is_hls
            || (is_live && hls_url.is_some())
        {
            let hls_src = hls_url.as_deref().unwrap_or(&fmt_url);
            let proxied = self.backend.proxy_hls_url(hls_src, target_h, is_live);
            self.cancel_stream_pair(&self.active_stream_urls);
            if let Some(mpv) = &self.mpv {
                mpv.set_live_stream_tuning(is_live);
                mpv.set_hls_bitrate((target_bps > 0).then_some(target_bps));
                mpv.load_stream(&proxied, None, (!is_live).then_some(pos));
                mpv.set_speed(self.speed);
                mpv.set_ab_loop(self.ab_loop_a, self.ab_loop_b);
                self.apply_active_subtitles();
            }
            self.watch_started_at = Some(Instant::now());
            self.playing_hls_master = hls_url.is_some();
            self.pending_hls_target_height = hls_url.as_ref().map(|_| target_h);
            self.active_stream_urls = (proxied, None);
            self.selected_format_idx = Some(idx);
            if notify_toast {
                self.toast(format!("Quality: {label}"));
            }
            return;
        }

        let video_url = self.backend.proxy_url(&fmt_url, fmt_len);
        let audio = if fmt_has_audio {
            None
        } else {
            let w_cloned = self.watch.clone();
            w_cloned.as_ref().and_then(|w| self.selected_audio_stream(w))
        };

        self.cancel_stream_pair(&self.active_stream_urls);
        if let Some(mpv) = &self.mpv {
            mpv.set_live_stream_tuning(is_live);
            mpv.set_hls_bitrate(None);
            mpv.load_stream(
                &video_url,
                audio.as_deref(),
                (!is_live).then_some(pos),
            );
            mpv.set_speed(self.speed);
            mpv.set_ab_loop(self.ab_loop_a, self.ab_loop_b);
            self.apply_active_subtitles();
        }
        self.watch_started_at = Some(Instant::now());
        self.playing_hls_master = false;
        self.pending_hls_target_height = None;
        self.active_stream_urls = (video_url, audio);
        self.selected_format_idx = Some(idx);
        if notify_toast {
            self.toast(format!("Quality: {label}"));
        }
    }

    pub(super) fn switch_quality_auto(&mut self) {
        self.switch_quality_auto_inner(true, true);
    }

    pub(super) fn switch_quality_auto_inner(&mut self, notify_toast: bool, is_manual: bool) {
        let Some(w) = &self.watch else { return };
        let Some(hls) = w.hls_url.clone() else { return };
        let is_live = w.is_live;
        if is_manual {
            self.audio_only_mode = false;
            self.abr_initial_format_idx = None;
            self.abr_target_height = None;
            self.abr_downgraded = false;
            self.abr_upgrade_attempts = 0;
            self.abr_tried_formats.clear();
            self.buffering_since = None;
            self.stall_since = None;
            self.stable_playback_since = None;
            self.last_error = None;
        }
        // Capture playback position before `ensure_active_mpv(false)` resets `self.playback`.
        let pos = self.playback.time_pos.max(0.0);
        self.ensure_active_mpv(false);
        let proxied_hls = self
            .backend
            .proxy_hls_url(&hls, self.preferred_quality.max_height(), is_live);
        if let Some(mpv) = &self.mpv {
            mpv.set_live_stream_tuning(is_live);
            mpv.set_hls_bitrate(None);
            self.cancel_stream_pair(&self.active_stream_urls);
            mpv.load_stream(&proxied_hls, None, (!is_live).then_some(pos));
            mpv.set_speed(self.speed);
            mpv.set_ab_loop(self.ab_loop_a, self.ab_loop_b);
            self.apply_active_subtitles();
            self.watch_started_at = Some(Instant::now());
            self.playing_hls_master = true;
            self.active_stream_urls = (proxied_hls, None);
        }
        self.pending_hls_target_height = None;
        self.selected_format_idx = None;
        if notify_toast {
            self.toast("Quality: Auto");
        }
    }

    pub(super) fn selected_audio_stream(&self, w: &WatchData) -> Option<String> {
        let wrap = |url: &str, len: u64| -> String {
            if w.is_live && (url.contains(".m3u8") || url.contains("/manifest/hls")) {
                self.backend.proxy_hls_live_tail_url(url)
            } else {
                self.backend.proxy_url(url, len)
            }
        };
        if let Some(tr) = w.audio_tracks.get(self.selected_audio_idx) {
            return Some(wrap(&tr.url, tr.content_length));
        }
        w.audio_url
            .as_deref()
            .map(|a| wrap(a, w.audio_content_length))
    }

    pub(super) fn switch_audio_track(&mut self, idx: usize) {
        let Some(w) = self.watch.clone() else { return };
        let Some(tr) = w.audio_tracks.get(idx) else { return };
        let label = tr.label.clone();
        self.selected_audio_idx = idx;
        let audio = if w.is_live && (tr.url.contains(".m3u8") || tr.url.contains("/manifest/hls")) {
            self.backend.proxy_hls_live_tail_url(&tr.url)
        } else {
            self.backend.proxy_url(&tr.url, tr.content_length)
        };
        let pos = self.playback.time_pos.max(0.0);
        self.watch_started_at = Some(Instant::now());
        self.buffering_since = None;
        self.stall_since = None;
        self.live_seek_edge_pending = self.audio_only_mode && w.is_live;
        if self.audio_only_mode {
            self.cancel_stream_pair(&self.active_stream_urls);
            self.ensure_active_mpv(true);
            if let Some(mpv) = &self.mpv {
                mpv.set_live_stream_tuning(w.is_live);
                mpv.load_stream(&audio, None, (!w.is_live).then_some(pos));
                mpv.set_video_enabled(false);
                mpv.set_speed(self.speed);
                mpv.set_ab_loop(self.ab_loop_a, self.ab_loop_b);
                self.apply_active_subtitles();
            }
            self.active_stream_urls = (audio, None);
        } else if let Some(fmt_idx) = self.selected_format_idx {
            if let Some(fmt) = w.video_formats.get(fmt_idx) {
                let video_url = self.backend.proxy_url(&fmt.url, fmt.content_length);
                self.cancel_stream_pair(&self.active_stream_urls);
                self.ensure_active_mpv(false);
                if let Some(mpv) = &self.mpv {
                    mpv.load_stream(&video_url, Some(&audio), (!w.is_live).then_some(pos));
                    mpv.set_speed(self.speed);
                    mpv.set_ab_loop(self.ab_loop_a, self.ab_loop_b);
                    self.apply_active_subtitles();
                }
                self.active_stream_urls = (video_url, Some(audio));
            }
        }
        self.toast(format!("Audio: {label}"));
    }

    pub(super) fn cycle_aspect_mode(&mut self) {
        self.aspect_mode = self.aspect_mode.next();
        if let Some(m) = &self.mpv {
            m.set_aspect_mode(self.aspect_mode);
        }
        self.toast(format!("Aspect: {}", self.aspect_mode.label()));
    }

    pub(super) fn step_playback_speed(&mut self, faster: bool) {
        let next = if faster {
            ((self.speed * 4.0).round() + 1.0) / 4.0
        } else {
            ((self.speed * 4.0).round() - 1.0) / 4.0
        }
        .clamp(0.25, 2.0);
        self.speed = next;
        if let Some(m) = &self.mpv {
            m.set_speed(next);
        }
        let lbl = if (next - 1.0).abs() < 0.01 {
            "Normal (1x)".to_owned()
        } else {
            format!("{next:.2}x")
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_owned()
                + "x"
        };
        let clean_lbl = if (next - 1.0).abs() < 0.01 {
            "1x".to_owned()
        } else {
            format!("{next}x")
        };
        self.trigger_hud(
            if faster {
                HudIcon::SeekForward
            } else {
                HudIcon::SeekBack
            },
            clean_lbl,
        );
        let _ = lbl;
    }

    pub(super) fn step_chapter(&mut self, delta: i32) {
        let Some(w) = &self.watch else {
            return;
        };
        if w.chapters.is_empty() {
            return;
        }
        let pos = self.playback.time_pos.max(0.0);
        let cur_idx = w
            .chapters
            .iter()
            .rposition(|c| c.start_secs <= pos + 0.5)
            .unwrap_or(0);
        let target_idx = if delta < 0 {
            if pos - w.chapters[cur_idx].start_secs > 3.0 {
                cur_idx
            } else {
                cur_idx.saturating_sub(1)
            }
        } else {
            (cur_idx + 1).min(w.chapters.len() - 1)
        };
        let target = &w.chapters[target_idx];
        let secs = target.start_secs;
        let title = target.title.clone();
        if let Some(m) = &self.mpv {
            m.seek_abs(secs);
        }
        self.trigger_hud(
            if delta < 0 {
                HudIcon::SeekBack
            } else {
                HudIcon::SeekForward
            },
            format_duration(secs),
        );
        if !title.is_empty() {
            self.toast(format!("Chapter: {title}"));
        }
    }

    pub(super) fn configure_mpv_player(&self, mpv: &MpvPlayer) {
        mpv.set_dual_subtitle_style(
            self.sub_font_size,
            self.sub_bg_opacity,
            self.sub_color,
            self.sec_sub_font_size,
            self.sec_sub_bg_opacity,
            self.sec_sub_color,
        );
        let loudness = self.watch.as_ref().and_then(|w| w.loudness_db);
        mpv.set_audio_filters_with_loudness(self.loudnorm_enabled, self.eq_preset, loudness);
        mpv.set_aspect_mode(self.aspect_mode);
        if self.audio_device != "auto" {
            mpv.reload_audio_device(&self.audio_device);
        }
    }

    pub(super) fn apply_audio_filters_all(&self) {
        if let Some(mpv) = &self.mpv {
            let l = self.watch.as_ref().and_then(|w| w.loudness_db);
            mpv.set_audio_filters_with_loudness(self.loudnorm_enabled, self.eq_preset, l);
        }
        for bg in &self.bg_player_tabs {
            if let Some(mpv) = &bg.mpv {
                let l = bg.watch.as_ref().and_then(|w| w.loudness_db);
                mpv.set_audio_filters_with_loudness(self.loudnorm_enabled, self.eq_preset, l);
            }
        }
        if let Some(mpv) = &self.shorts_slot.mpv {
            let l = self.shorts_slot.watch.as_ref().and_then(|w| w.loudness_db);
            mpv.set_audio_filters_with_loudness(self.loudnorm_enabled, self.eq_preset, l);
        }
    }

    pub(super) fn reload_audio_devices_all(&self) {
        for mpv in self
            .mpv
            .as_ref()
            .into_iter()
            .chain(self.bg_player_tabs.iter().filter_map(|b| b.mpv.as_ref()))
            .chain(self.shorts_slot.mpv.as_ref())
            .chain(self.hover_preview_mpv.as_ref())
        {
            mpv.reload_audio_device(&self.audio_device);
        }
    }

    pub(super) fn apply_subtitle_style_all(&self) {
        for mpv in self
            .mpv
            .as_ref()
            .into_iter()
            .chain(self.bg_player_tabs.iter().filter_map(|b| b.mpv.as_ref()))
            .chain(self.shorts_slot.mpv.as_ref())
        {
            mpv.set_dual_subtitle_style(
                self.sub_font_size,
                self.sub_bg_opacity,
                self.sub_color,
                self.sec_sub_font_size,
                self.sec_sub_bg_opacity,
                self.sec_sub_color,
            );
        }
    }

    pub(super) fn resolve_caption_url(
        &self,
        caption_idx: Option<usize>,
        tlang: Option<&str>,
    ) -> Option<String> {
        let w = self.watch.as_ref()?;
        let idx = caption_idx?;
        let track = w.captions.get(idx)?;
        Some(match tlang.filter(|s| !s.is_empty()) {
            Some(lang) => innertube::translated_vtt_url(&track.vtt_url, lang),
            None => track.vtt_url.clone(),
        })
    }

    pub(super) fn apply_active_subtitles(&self) {
        let primary = self.resolve_caption_url(
            self.selected_caption_idx,
            self.selected_caption_tlang.as_deref(),
        );
        let secondary = self.resolve_caption_url(
            self.secondary_caption_idx,
            self.secondary_caption_tlang.as_deref(),
        );
        if let Some(mpv) = &self.mpv {
            mpv.set_dual_subtitles(primary.as_deref(), secondary.as_deref());
        }
    }

    pub(super) fn toggle_audio_only_mode(&mut self) {
        let Some(w) = self.watch.clone() else {
            return;
        };
        let was_paused = self.playback.paused;
        let pos = self.playback.time_pos.max(0.0);
        if w.id.starts_with("local:") {
            let next = !self.audio_only_mode;
            self.audio_only_mode = next;
            let path = self.active_stream_urls.0.clone();
            if self.ensure_active_mpv(next) {
                if let Some(mpv) = &self.mpv {
                    mpv.load_stream(&path, None, Some(pos));
                    mpv.set_video_enabled(!next);
                    mpv.set_speed(self.speed);
                    mpv.set_ab_loop(self.ab_loop_a, self.ab_loop_b);
                    if was_paused {
                        mpv.set_paused(true);
                    }
                }
            }
            self.toast(if next {
                "Audio-Only mode: On (lightweight headless audio)"
            } else {
                "Audio-Only mode: Off"
            });
            return;
        }
        let next = !self.audio_only_mode;
        self.audio_only_mode = next;
        self.stream_recovery_attempts = 0;
        self.buffering_since = None;
        self.stall_since = None;
        self.frame_stall_count = 0;
        self.frame_stall_since = None;
        self.last_error = None;
        self.watch_started_at = Some(Instant::now());
        self.live_seek_edge_pending = next && w.is_live && !was_paused;
        let start_at = (!w.is_live).then_some(pos);
        if next {
            // Cancel old video proxy sessions & retire OpenGL MpvPlayer -> switch to headless vo=null audio player.
            self.cancel_stream_pair(&self.active_stream_urls);
            self.active_stream_urls = (String::new(), None);
            self.backend.cancel_idle_proxy_sessions();
            let audio_opt = self
                .selected_audio_stream(&w)
                .filter(|u| !w.is_live || u.contains("/hlive/"));
            self.ensure_active_mpv(true);
            if let Some(audio) = audio_opt {
                if let Some(mpv) = &self.mpv {
                    mpv.set_live_stream_tuning(w.is_live);
                    mpv.set_hls_bitrate(None);
                    mpv.load_stream(&audio, None, start_at);
                    mpv.set_video_enabled(false);
                    mpv.set_speed(self.speed);
                    mpv.set_ab_loop(self.ab_loop_a, self.ab_loop_b);
                    if was_paused {
                        mpv.set_paused(true);
                    }
                }
                self.playing_hls_master = false;
                self.active_stream_urls = (audio, None);
            } else if let Some(hls) = w.hls_url.clone() {
                let proxied = self.backend.proxy_hls_url(&hls, 144, w.is_live);
                if let Some(mpv) = &self.mpv {
                    mpv.set_live_stream_tuning(w.is_live);
                    mpv.set_hls_bitrate(Some(160_000));
                    mpv.load_stream(&proxied, None, start_at);
                    mpv.set_video_enabled(false);
                    mpv.set_speed(self.speed);
                    mpv.set_ab_loop(self.ab_loop_a, self.ab_loop_b);
                    if was_paused {
                        mpv.set_paused(true);
                    }
                }
                self.playing_hls_master = false;
                self.active_stream_urls = (proxied, None);
            }
            self.toast("Audio-Only mode: On (lightweight headless audio)");
        } else {
            self.cancel_stream_pair(&self.active_stream_urls);
            self.active_stream_urls = (String::new(), None);
            if let Some(idx) = self.selected_format_idx {
                self.switch_quality_inner(idx, false, true);
            } else if w.hls_url.is_some() {
                self.switch_quality_auto_inner(false, true);
            } else if !w.video_formats.is_empty() {
                self.switch_quality_inner(0, false, true);
            } else {
                self.ensure_active_mpv(false);
            }
            if !w.is_live {
                self.playback.time_pos = pos;
            }
            self.watch_started_at = Some(Instant::now());
            if was_paused {
                if let Some(mpv) = &self.mpv {
                    mpv.set_paused(true);
                }
            }
            self.toast("Video mode restored");
        }
    }

    pub(super) fn set_ab_loop_a(&mut self, pos: f64) {
        let dur = self
            .playback
            .duration
            .max(self.watch.as_ref().map_or(0.0, |w| w.duration_secs));
        let a = if dur > 0.0 { pos.clamp(0.0, dur) } else { pos.max(0.0) };
        self.ab_loop_a = Some(a);
        if let Some(b) = self.ab_loop_b {
            if b <= a + 0.1 {
                self.ab_loop_b = None;
            }
        }
        if let Some(mpv) = &self.mpv {
            mpv.set_ab_loop(self.ab_loop_a, self.ab_loop_b);
        }
        self.toast(format!("Loop A set at {}", format_duration(a)));
    }

    pub(super) fn set_ab_loop_b(&mut self, pos: f64) {
        let dur = self
            .playback
            .duration
            .max(self.watch.as_ref().map_or(0.0, |w| w.duration_secs));
        let b = if dur > 0.0 { pos.clamp(0.0, dur) } else { pos.max(0.0) };
        let Some(a) = self.ab_loop_a else {
            self.set_ab_loop_a(b);
            return;
        };
        if b <= a + 0.15 {
            self.toast("Loop B must be after Loop A");
            return;
        }
        self.ab_loop_b = Some(b);
        if let Some(mpv) = &self.mpv {
            mpv.set_ab_loop(Some(a), Some(b));
        }
        self.toast(format!(
            "A-B loop: {} -> {}",
            format_duration(a),
            format_duration(b)
        ));
    }

    pub(super) fn clear_ab_loop(&mut self) {
        self.ab_loop_a = None;
        self.ab_loop_b = None;
        if let Some(mpv) = &self.mpv {
            mpv.set_ab_loop(None, None);
        }
        self.toast("A-B loop cleared");
    }

    pub(super) fn cycle_ab_loop(&mut self) {
        let pos = self.playback.time_pos.max(0.0);
        match (self.ab_loop_a, self.ab_loop_b) {
            (None, _) => self.set_ab_loop_a(pos),
            (Some(_), None) => self.set_ab_loop_b(pos),
            (Some(_), Some(_)) => self.clear_ab_loop(),
        }
    }

    pub(super) fn request_transcript(&mut self, caption_idx: Option<usize>) {
        let Some(w) = &self.watch else {
            return;
        };
        if w.id.starts_with("local:") {
            self.transcript.clear();
            self.cancel_autocut_transition(true);
            self.autocut.reset_for_new_video();
            self.transcript_error = Some("Transcript is unavailable for local files".to_owned());
            return;
        }
        let chosen_idx = caption_idx
            .filter(|&i| i < w.captions.len())
            .unwrap_or_else(|| {
                self.selected_caption_idx
                    .filter(|&i| i < w.captions.len())
                    .unwrap_or(0)
            });
        self.transcript_caption_idx = chosen_idx;
        let use_inner = caption_idx.is_none() && w.transcript_params.is_some();
        let params = if use_inner {
            w.transcript_params.clone()
        } else {
            None
        };
        let fallback_vtt = w.captions.get(chosen_idx).map(|c| c.vtt_url.clone());
        if params.is_none() && fallback_vtt.is_none() {
            self.transcript.clear();
            self.cancel_autocut_transition(true);
            self.autocut.reset_for_new_video();
            self.transcript_error = Some("No transcript or captions found for this video".to_owned());
            return;
        }
        self.transcript_loading = true;
        self.transcript_error = None;
        self.transcript_last_active_idx = None;
        let _ = self.backend.tx.send(Request::LoadTranscript {
            video_id: w.id.clone(),
            transcript_params: params,
            fallback_vtt_url: fallback_vtt,
        });
    }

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
                self.toast(format!(
                    "Auto-Cut ON ({} · {} pauses, ~{} saved)",
                    self.autocut_config.mode.label(),
                    n,
                    format_duration(self.autocut.silence_saved_secs)
                ));
            } else {
                self.toast("Auto-Cut ON (no long pauses detected in transcript)");
            }
        } else {
            self.cancel_autocut_transition(true);
            self.recompute_autocut_effective();
            self.autocut.status_badge = None;
            self.toast("Silence Auto-Cut OFF");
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
            self.toast(format!(
                "AI Cut ON ({} active cuts, -{})",
                self.autocut.ai_segments.iter().filter(|s| s.enabled).count(),
                format_duration(self.autocut.ai_saved_secs)
            ));
        } else {
            self.autocut.status_badge = None;
            self.toast("AI Cut OFF");
        }
    }

    pub(super) fn request_ai_cut(&mut self, force_refresh: bool) {
        let Some(w) = self.watch.clone() else {
            return;
        };
        if w.is_live {
            self.toast("AI Cut is only available on VODs, not live streams");
            return;
        }
        if self.transcript.is_empty() {
            self.toast("Transcript is required for AI Cut");
            return;
        }
        if !self.ai_cut_config.is_configured() {
            self.autocut.ai_error = Some(
                "Add an API key in Settings -> AI & Auto-Cut first.".to_owned(),
            );
            self.autocut.ai_panel_open = true;
            return;
        }
        self.autocut.ai_loading = true;
        self.autocut.ai_error = None;
        self.autocut.ai_panel_open = true;
        let _ = self.backend.tx.send(Request::AnalyzeAiCut {
            video_id: w.id,
            video_title: w.title,
            video_duration: self.playback.duration,
            cues: self.transcript.clone(),
            config: self.ai_cut_config.clone(),
            force_refresh,
        });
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
            let jumped = (pos - self.autocut.last_observed_pos).abs() > 1.75;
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
            if pos < bs - 0.5 || pos > be + 0.5 {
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
                target,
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
                        mpv.seek_abs(target);
                        self.autocut.last_cut_target = target;
                        self.autocut.phase = AutoCutPhase::Seeking {
                            seg_start,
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
                target,
                source,
                reason,
                seeked_at,
            } => {
                self.autocut.volume_gain = 0.0;
                self.autocut.visual_dim = 1.0;
                let elapsed = seeked_at.elapsed();
                let landed = (pos - target).abs() <= 1.35
                    && !self.playback.buffering
                    && elapsed >= Duration::from_millis(45);
                let timed_out = elapsed >= Duration::from_millis(1600);
                if landed || timed_out {
                    if landed {
                        let cut_secs = (target - seg_start).max(0.0);
                        self.autocut.cuts_done += 1;
                        self.autocut.saved_so_far_secs += cut_secs;
                        let badge = match source {
                            AutoCutSource::Ai => {
                                let label = reason.as_deref().unwrap_or("Segment");
                                format!("AI Cut · {label} (-{})", format_duration(cut_secs))
                            }
                            AutoCutSource::Silence => {
                                format!("Cut {}s pause", cut_secs.round().max(1.0) as u64)
                            }
                        };
                        self.autocut.status_badge = Some((badge, Instant::now()));
                    }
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
                            let target = if dur > 1.0 {
                                seg.end.min((dur - 0.35).max(0.0))
                            } else {
                                seg.end
                            };
                            if target > pos + 0.35 {
                                self.autocut.phase = AutoCutPhase::FadeOut {
                                    seg_start: pos,
                                    target,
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

    pub(super) fn select_up_next_chip(
        &mut self,
        idx: usize,
        mode: UpNextFilterMode,
        chip_title: String,
        continuation: Option<String>,
    ) {
        self.up_next_active_chip = idx;
        self.up_next_mode = mode;
        let Some(w) = &mut self.watch else {
            return;
        };
        if mode == UpNextFilterMode::All && continuation.is_none() && !self.related_base.is_empty() {
            w.related = self.related_base.clone();
            w.related_continuation = self.related_base_continuation.clone();
            self.up_next_loading = false;
            return;
        }
        let req = Request::LoadRelatedChip {
            video_id: w.id.clone(),
            mode,
            chip_title,
            continuation,
            channel_name: w.channel.clone(),
            video_title: w.title.clone(),
            base_related: self.related_base.clone(),
            home_fallback: self.home_items.clone(),
        };
        self.up_next_loading = true;
        let _ = self.backend.tx.send(req);
    }

    pub(super) fn set_always_on_top(&mut self, ctx: &egui::Context, on: bool) {
        self.always_on_top = on;
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if on {
            egui::WindowLevel::AlwaysOnTop
        } else {
            egui::WindowLevel::Normal
        }));
        self.toast(if on {
            "Keep on Top: On"
        } else {
            "Keep on Top: Off"
        });
    }

    pub(super) fn toggle_win_pip(&mut self, ctx: &egui::Context) {
        if self.win_pip_mode {
            self.exit_win_pip(ctx);
        } else {
            self.enter_win_pip(ctx);
        }
    }

    pub(super) fn effective_pip_bounds(&self, ctx: &egui::Context) -> (egui::Vec2, egui::Vec2) {
        let monitor_sz = ctx.input(|i| i.viewport().monitor_size);
        let max_sz = if let Some(ms) = monitor_sz {
            egui::vec2(
                WIN_PIP_MAX_SIZE
                    .x
                    .min((ms.x * 0.85).max(WIN_PIP_MIN_SIZE.x)),
                WIN_PIP_MAX_SIZE
                    .y
                    .min((ms.y * 0.85).max(WIN_PIP_MIN_SIZE.y)),
            )
        } else {
            WIN_PIP_MAX_SIZE
        };
        (WIN_PIP_MIN_SIZE, max_sz)
    }

    pub(super) fn enter_win_pip(&mut self, ctx: &egui::Context) {
        if self.win_pip_mode {
            return;
        }
        if self.watch.is_none() {
            if let Some(target_tab) = self.first_bg_watch_tab_idx() {
                self.switch_player_tab_to(target_tab);
            } else {
                self.toast("Play a video first to pop out Windows PiP");
                return;
            }
        }
        let (outer_rect, maximized, monitor_size) = ctx.input(|i| {
            let vp = i.viewport();
            (vp.outer_rect, vp.maximized.unwrap_or(false), vp.monitor_size)
        });
        let ppp = ctx.pixels_per_point().max(0.5);
        let anchor_phys = self.win_shell.as_ref().and_then(|ws| ws.window_rect());
        self.win_pip_saved_rect = outer_rect;
        self.win_pip_saved_phys_pos = anchor_phys.map(|(l, t, _, _)| (l, t));
        self.win_pip_saved_maximized = maximized;
        self.win_pip_saved_aot = self.always_on_top;
        self.win_pip_saved_page = self.page;

        if self.fullscreen {
            self.fullscreen = false;
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
        }
        self.win_pip_mode = true;
        self.always_on_top = true;
        self.page = Page::Watch;
        self.watch_scrolled_into_pip = false;
        self.player_menu = PlayerMenu::None;
        self.notifications_open = false;
        self.win_pip_vol_dragging = false;

        let (min_sz, max_sz) = self.effective_pip_bounds(ctx);
        let mut pip_size = self
            .win_pip_last_size
            .map(|[w, h]| egui::vec2(w, h))
            .unwrap_or(WIN_PIP_DEFAULT_SIZE);
        pip_size.x = pip_size.x.clamp(min_sz.x, max_sz.x);
        pip_size.y = pip_size.y.clamp(min_sz.y, max_sz.y);

        let monitors = self
            .win_shell
            .as_ref()
            .map(|ws| ws.monitor_work_areas())
            .unwrap_or_default();
        let target_pos = if !monitors.is_empty() {
            let size_px = (
                (pip_size.x * ppp).round().max(1.0) as i32,
                (pip_size.y * ppp).round().max(1.0) as i32,
            );
            if let Some((px, py)) = crate::win_shell::resolve_safe_window_pos(
                self.win_pip_last_pos,
                size_px,
                anchor_phys,
                &monitors,
            ) {
                self.win_pip_last_pos = Some((px, py));
                self.win_pip_pending_pos = Some((px, py));
                self.win_pip_pending_frames = if maximized { 3 } else { 2 };
                egui::pos2(px as f32 / ppp, py as f32 / ppp)
            } else {
                egui::pos2(80.0, 80.0)
            }
        } else if let Some((lx, ly)) = self.win_pip_last_pos {
            let mut p = egui::pos2(lx as f32, ly as f32);
            if let Some(ms) = monitor_size {
                if p.x + pip_size.x * 0.5 < 0.0
                    || p.x + pip_size.x * 0.5 > ms.x
                    || p.y + pip_size.y * 0.5 < 0.0
                    || p.y + pip_size.y * 0.5 > ms.y
                {
                    p.x = p.x.clamp(16.0, (ms.x - pip_size.x - 16.0).max(16.0));
                    p.y = p.y.clamp(16.0, (ms.y - pip_size.y - 48.0).max(16.0));
                }
            }
            p
        } else if let Some(ms) = monitor_size {
            egui::pos2(
                (ms.x - pip_size.x - 24.0).max(16.0),
                (ms.y - pip_size.y - 64.0).max(16.0),
            )
        } else if let Some(r) = outer_rect {
            egui::pos2(
                (r.right() - pip_size.x - 16.0).max(16.0),
                (r.bottom() - pip_size.y - 16.0).max(16.0),
            )
        } else {
            egui::pos2(80.0, 80.0)
        };

        self.win_pip_entered_at = Some(Instant::now());
        self.win_pip_last_ppp = ppp;
        self.win_pip_monitor_check_at = Some(Instant::now() + Duration::from_millis(700));

        if maximized {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
        }
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(min_sz));
        ctx.send_viewport_cmd(ViewportCommand::MaxInnerSize(max_sz));
        ctx.send_viewport_cmd(ViewportCommand::Decorations(false));
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(pip_size));
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(target_pos));
    }

    pub(super) fn snapshot_win_pip_geometry(&mut self, ctx: &egui::Context) {
        if !self.win_pip_mode {
            return;
        }
        let settled = self
            .win_pip_entered_at
            .is_none_or(|t| t.elapsed() >= Duration::from_millis(350));
        if !settled || self.win_pip_pending_frames > 0 {
            return;
        }
        let (inner_rect, outer_rect, minimized) = ctx.input(|i| {
            let vp = i.viewport();
            (vp.inner_rect, vp.outer_rect, vp.minimized == Some(true))
        });
        if minimized {
            return;
        }
        let (min_sz, max_sz) = self.effective_pip_bounds(ctx);
        if let Some(ir) = inner_rect {
            let sz = ir.size();
            if sz.x >= min_sz.x - 12.0
                && sz.y >= min_sz.y - 12.0
                && sz.x <= max_sz.x + 12.0
                && sz.y <= max_sz.y + 12.0
            {
                self.win_pip_last_size = Some([
                    sz.x.clamp(WIN_PIP_MIN_SIZE.x, WIN_PIP_MAX_SIZE.x),
                    sz.y.clamp(WIN_PIP_MIN_SIZE.y, WIN_PIP_MAX_SIZE.y),
                ]);
            }
        }
        if let Some(ws) = &self.win_shell {
            if let Some(rect) = ws.window_rect() {
                let monitors = ws.monitor_work_areas();
                // Only record live position while it sits on a connected monitor.
                if monitors.is_empty()
                    || crate::win_shell::rescue_offscreen_window_pos(rect, &monitors).is_none()
                {
                    self.win_pip_last_pos = Some((rect.0, rect.1));
                }
            }
        } else if let Some(or) = outer_rect {
            self.win_pip_last_pos = Some((or.min.x.round() as i32, or.min.y.round() as i32));
        }
    }

    pub(super) fn ensure_pip_on_visible_monitor(&mut self, ctx: &egui::Context) {
        if !self.win_pip_mode {
            return;
        }
        let Some(ws) = &self.win_shell else {
            return;
        };
        let Some(rect) = ws.window_rect() else {
            return;
        };
        let monitors = ws.monitor_work_areas();
        if let Some((safe_x, safe_y)) =
            crate::win_shell::rescue_offscreen_window_pos(rect, &monitors)
        {
            let ppp = ctx.pixels_per_point().max(0.5);
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(egui::pos2(
                safe_x as f32 / ppp,
                safe_y as f32 / ppp,
            )));
            self.win_pip_last_pos = Some((safe_x, safe_y));
            let (min_sz, max_sz) = self.effective_pip_bounds(ctx);
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(min_sz));
            ctx.send_viewport_cmd(ViewportCommand::MaxInnerSize(max_sz));
            if let Some([w, h]) = self.win_pip_last_size {
                let cw = w.clamp(min_sz.x, max_sz.x);
                let ch = h.clamp(min_sz.y, max_sz.y);
                if (cw - w).abs() > 1.0 || (ch - h).abs() > 1.0 {
                    self.win_pip_last_size = Some([cw, ch]);
                    ctx.send_viewport_cmd(ViewportCommand::InnerSize(egui::vec2(cw, ch)));
                }
            }
            self.toast("Display changed — moved PiP to active screen");
        }
    }

    pub(super) fn sync_win_pip_window(&mut self, ctx: &egui::Context) {
        if !self.win_pip_mode {
            return;
        }
        if self.win_pip_pending_frames > 0 {
            self.win_pip_pending_frames -= 1;
            ctx.request_repaint();
            if self.win_pip_pending_frames == 0 {
                if let Some((px, py)) = self.win_pip_pending_pos.take() {
                    let ppp = ctx.pixels_per_point().max(0.5);
                    ctx.send_viewport_cmd(ViewportCommand::OuterPosition(egui::pos2(
                        px as f32 / ppp,
                        py as f32 / ppp,
                    )));
                    self.ensure_pip_on_visible_monitor(ctx);
                }
            }
            return;
        }

        let ppp = ctx.pixels_per_point().max(0.5);
        if (ppp - self.win_pip_last_ppp).abs() > 0.01 {
            self.win_pip_last_ppp = ppp;
            let (min_sz, max_sz) = self.effective_pip_bounds(ctx);
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(min_sz));
            ctx.send_viewport_cmd(ViewportCommand::MaxInnerSize(max_sz));
        }

        let pointer_down = ctx.input(|i| i.pointer.primary_down());
        if !pointer_down {
            self.snapshot_win_pip_geometry(ctx);
            let due = self
                .win_pip_monitor_check_at
                .is_none_or(|t| Instant::now() >= t);
            if due {
                self.ensure_pip_on_visible_monitor(ctx);
                self.win_pip_monitor_check_at = Some(Instant::now() + Duration::from_millis(1200));
            }
        }
    }

    pub(super) fn exit_win_pip(&mut self, ctx: &egui::Context) {
        if !self.win_pip_mode {
            return;
        }
        self.snapshot_win_pip_geometry(ctx);
        self.win_pip_mode = false;
        self.win_pip_pending_pos = None;
        self.win_pip_pending_frames = 0;
        self.win_pip_entered_at = None;
        self.win_pip_monitor_check_at = None;
        self.win_pip_vol_dragging = false;
        self.always_on_top = self.win_pip_saved_aot;
        self.player_menu = PlayerMenu::None;
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(MAIN_WIN_MIN_SIZE));
        ctx.send_viewport_cmd(ViewportCommand::MaxInnerSize(egui::Vec2::INFINITY));
        ctx.send_viewport_cmd(ViewportCommand::Decorations(true));
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if self.always_on_top {
            egui::WindowLevel::AlwaysOnTop
        } else {
            egui::WindowLevel::Normal
        }));
        let saved_phys_pos = self.win_pip_saved_phys_pos.take();
        if let Some(r) = self.win_pip_saved_rect.take() {
            let sz = egui::vec2(
                r.width().max(MAIN_WIN_MIN_SIZE.x),
                r.height().max(MAIN_WIN_MIN_SIZE.y),
            );
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(sz));
            let mut target_pos = r.min;
            if let Some(ws) = &self.win_shell {
                let monitors = ws.monitor_work_areas();
                if let Some((px, py)) = saved_phys_pos {
                    let ppp = ctx.pixels_per_point().max(0.5);
                    let w_px = (sz.x * ppp).round() as i32;
                    let h_px = (sz.y * ppp).round() as i32;
                    if let Some((sx, sy)) = crate::win_shell::resolve_safe_window_pos(
                        Some((px, py)),
                        (w_px, h_px),
                        None,
                        &monitors,
                    ) {
                        target_pos = egui::pos2(sx as f32 / ppp, sy as f32 / ppp);
                    }
                }
            }
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(target_pos));
        } else {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(egui::vec2(1280.0, 800.0)));
        }
        if self.win_pip_saved_maximized {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
        }
    }

    pub(super) fn reload_active_stream(&mut self) {
        self.last_error = None;
        self.stream_recovery_attempts = 0;
        self.buffering_since = None;
        self.stall_since = None;
        self.stable_playback_since = None;
        self.abr_tried_formats.clear();
        self.abr_downgraded = false;

        if let Some(w) = self.watch.clone() {
            if w.id.starts_with("local:") {
                let path = self.active_stream_urls.0.clone();
                let pos = self.playback.time_pos.max(0.0);
                if let Some(mpv) = &self.mpv {
                    mpv.load_stream(&path, None, Some(pos));
                    mpv.set_speed(self.speed);
                    mpv.set_ab_loop(self.ab_loop_a, self.ab_loop_b);
                    self.apply_active_subtitles();
                }
                self.watch_started_at = Some(Instant::now());
                self.toast("Reloaded local media");
                return;
            }
            let resume_secs = if w.is_live {
                0.0
            } else {
                self.seeking_pos
                    .unwrap_or(self.playback.time_pos)
                    .max(self.resume_positions.get(&w.id).copied().unwrap_or(0.0))
                    .max(0.0)
            };
            let preferred_height = self
                .selected_format_idx
                .and_then(|i| w.video_formats.get(i))
                .map(|f| f.height);
            let preferred_audio_id = w
                .audio_tracks
                .get(self.selected_audio_idx)
                .map(|t| t.id.clone());

            let prev_urls =
                std::mem::replace(&mut self.active_stream_urls, (String::new(), None));
            self.cancel_stream_pair(&prev_urls);
            // Retire and recreate libmpv on manual reload so any wedged demuxer/decoder state
            // resets cleanly without requiring a full app restart.
            let old_mpv = self.mpv.take();
            self.retire_mpv(old_mpv);
            self.stream_recovering = Some(w.id.clone());
            self.stream_recovering_since = Some(Instant::now());
            self.watch_started_at = None;
            let _ = self.backend.tx.send(Request::RecoverStream {
                video_id: w.id,
                quality: self.preferred_quality,
                preferred_height,
                preferred_audio_id,
                resume_secs,
                bypass_anon: false,
            });
            self.toast("Reloading stream...");
        } else if let Some(vid_id) = self.active_watch_id.clone() {
            if !vid_id.starts_with("local:") {
                self.open_video_id(&vid_id);
                self.toast("Reloading video...");
            }
        }
    }

    pub(super) fn sleep_timer_remaining_label(&self) -> Option<String> {
        match self.sleep_timer {
            SleepTimer::Off => None,
            SleepTimer::EndOfVideo => Some("End of video".to_owned()),
            SleepTimer::Until(deadline) => {
                let rem = deadline
                    .saturating_duration_since(Instant::now())
                    .as_secs_f64();
                Some(format_duration(rem.max(1.0)))
            }
        }
    }

    pub(super) fn apply_sleep_fade_volume(&self, gain: f64) {
        let vol = (self.volume * gain.clamp(0.0, 1.0)).clamp(0.0, 100.0);
        if let Some(mpv) = &self.mpv {
            mpv.set_volume(vol);
        }
        for bg in &self.bg_player_tabs {
            if let Some(mpv) = &bg.mpv {
                mpv.set_volume(vol);
            }
        }
        if let Some(mpv) = &self.shorts_slot.mpv {
            mpv.set_volume(vol);
        }
    }

    pub(super) fn restore_sleep_volume(&mut self) {
        if self.sleep_fade_active {
            self.sleep_fade_active = false;
            self.apply_sleep_fade_volume(1.0);
        }
    }

    pub(super) fn pause_all_for_sleep(&mut self, msg: &str) {
        if let Some(mpv) = &self.mpv {
            mpv.set_paused(true);
        }
        for bg in &self.bg_player_tabs {
            if let Some(mpv) = &bg.mpv {
                mpv.set_paused(true);
            }
        }
        if let Some(mpv) = &self.shorts_slot.mpv {
            mpv.set_paused(true);
        }
        self.sleep_timer = SleepTimer::Off;
        self.sleep_fade_active = false;
        self.apply_sleep_fade_volume(1.0);
        self.toast(msg);
        self.trigger_hud(HudIcon::Pause, "Sleep timer");
    }

    pub(super) fn hide_to_tray(&mut self, ctx: &egui::Context) {
        self.hidden_to_tray = true;
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
    }

    pub(super) fn restore_from_tray(&mut self, ctx: &egui::Context) {
        self.hidden_to_tray = false;
        self.was_minimized = false;
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
        if let Some(ws) = &self.win_shell {
            ws.restore_main_window();
        }
    }

    pub(super) fn start_mix(
        &mut self,
        mix_id: String,
        seed_video: Option<VideoItem>,
        title: String,
    ) {
        self.queue.clear();
        self.active_mix_id = Some(mix_id.clone());
        self.active_mix_title = title.clone();
        self.active_mix_continuation = None;
        self.active_mix_loading = true;
        self.save_queue_open = false;
        self.right_tab = RightTab::Queue;
        let seed_id = seed_video.as_ref().map(|v| v.id.clone());
        if let Some(seed) = seed_video {
            self.open_video(seed);
            self.right_tab = RightTab::Queue;
        } else {
            self.toast(format!("Loading {title}..."));
        }
        let _ = self.backend.tx.send(Request::LoadMixQueue {
            playlist_id: mix_id,
            video_id: seed_id,
            continuation: None,
            append: false,
        });
    }

    pub(super) fn maybe_refill_mix_queue(&mut self) {
        let Some(mix_id) = self.active_mix_id.clone() else {
            return;
        };
        if self.active_mix_loading || self.queue.len() > 3 {
            return;
        }
        let seed_vid = self
            .queue
            .last()
            .map(|v| v.id.clone())
            .or_else(|| self.watch.as_ref().map(|w| w.id.clone()));
        let cont = self.active_mix_continuation.take();
        if seed_vid.is_none() && cont.is_none() {
            return;
        }
        self.active_mix_loading = true;
        let _ = self.backend.tx.send(Request::LoadMixQueue {
            playlist_id: mix_id,
            video_id: seed_vid,
            continuation: cont,
            append: true,
        });
    }

    pub(super) fn play_next_video(&mut self) {
        if !self.queue.is_empty() {
            let next = self.queue.remove(0);
            self.persist_queue();
            self.maybe_refill_mix_queue();
            self.open_video(next);
        } else if let Some(next) = self
            .watch
            .as_ref()
            .and_then(|w| {
                w.related
                    .iter()
                    .find(|it| !it.is_short() && !self.is_video_hidden(it, true))
            })
            .cloned()
        {
            self.open_video(next);
        }
    }

    pub(super) fn play_previous_video(&mut self) {
        if self.playback.time_pos > 5.0 || self.history.len() < 2 {
            if let Some(m) = &self.mpv {
                m.seek_abs(0.0);
                self.trigger_hud(HudIcon::SeekBack, "Restart");
            }
        } else {
            let prev = self.history[1].clone();
            self.open_video(prev);
        }
    }

    pub(super) fn toggle_play_pause(&mut self) {
        if let Some(m) = &self.mpv {
            m.toggle_pause();
            self.trigger_hud(
                if self.playback.paused {
                    HudIcon::Play
                } else {
                    HudIcon::Pause
                },
                if self.playback.paused {
                    "Playing"
                } else {
                    "Paused"
                },
            );
        }
    }

    pub(super) fn trigger_stream_recovery(&mut self, toast_msg: &str, bypass_anon: bool) -> bool {
        let Some(w) = &self.watch else {
            return false;
        };
        if self.stream_recovery_attempts >= 2 {
            return false;
        }
        self.stream_recovery_attempts += 1;
        // On the 2nd automatic recovery attempt, retire and recreate libmpv cleanly
        // so wedged demuxer/HTTP/hwdec states recover automatically without app restart.
        if self.stream_recovery_attempts >= 2 {
            let prev_urls =
                std::mem::replace(&mut self.active_stream_urls, (String::new(), None));
            self.cancel_stream_pair(&prev_urls);
            let old_mpv = self.mpv.take();
            self.retire_mpv(old_mpv);
        }
        self.stream_recovering = Some(w.id.clone());
        self.stream_recovering_since = Some(Instant::now());
        self.watch_started_at = None;
        self.live_seek_edge_pending = false;
        self.resolving_ytdlp = false;
        self.buffering_since = None;
        self.stall_since = None;
        let preferred_height = self
            .selected_format_idx
            .and_then(|i| w.video_formats.get(i))
            .map(|f| f.height);
        let preferred_audio_id = w
            .audio_tracks
            .get(self.selected_audio_idx)
            .map(|t| t.id.clone());
        let resume_secs = if w.is_live {
            0.0
        } else {
            self.playback.time_pos.max(0.0)
        };
        let _ = self.backend.tx.send(Request::RecoverStream {
            video_id: w.id.clone(),
            quality: self.preferred_quality,
            preferred_height,
            preferred_audio_id,
            resume_secs,
            bypass_anon,
        });
        self.toast(toast_msg);
        true
    }

    pub(super) fn fail_active_stream(&mut self, msg: &str) {
        self.watch_started_at = None;
        self.live_seek_edge_pending = false;
        self.resolving_ytdlp = false;
        self.buffering_since = None;
        self.stall_since = None;
        self.stream_recovering = None;
        self.stream_recovering_since = None;
        let prev_pos = self.playback.time_pos.max(0.0);
        let prev_dur = self.playback.duration.max(0.0);
        self.cancel_stream_pair(&self.active_stream_urls);
        if let Some(mpv) = &self.mpv {
            mpv.stop();
        }
        self.playback = PlaybackState::default();
        self.playback.time_pos = prev_pos;
        self.playback.duration = prev_dur;
        self.playback.paused = true;
        self.playback.idle = true;
        self.last_error = Some(msg.to_owned());
    }

    pub(super) fn poll_active_stream_health(&mut self, is_bg_tab: bool) {
        // Hard timeout for hung initial watch load or stream recovery so spinners never loop forever.
        let load_timeout = if self.resolving_ytdlp {
            Duration::from_secs(48)
        } else {
            Duration::from_secs(30)
        };
        if self.watch_loading
            && self
                .watch_loading_since
                .is_some_and(|t| t.elapsed() >= load_timeout)
        {
            self.watch_loading = false;
            self.watch_loading_since = None;
            self.fail_active_stream("Loading video timed out. Click Reload to try again.");
            return;
        }
        if self.stream_recovering.is_some()
            && self
                .stream_recovering_since
                .is_some_and(|t| t.elapsed() >= Duration::from_secs(24))
        {
            self.fail_active_stream("Reloading stream timed out. Click Reload to try again.");
            return;
        }

        if self.watch.is_none() || self.mpv.is_none() {
            return;
        }
        let was_eof = self.playback.eof;
        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::PollMpvState);
        if let Some(mpv) = &self.mpv {
            self.playback = mpv.poll_state();
            if self.playing_hls_master {
                if let Some(target_h) = self.pending_hls_target_height {
                    let tracks = mpv.video_tracks();
                    if !tracks.is_empty() {
                        let picked = tracks
                            .iter()
                            .filter(|t| t.height > 0 && t.height <= target_h)
                            .max_by_key(|t| (t.height, t.fps.round() as i32))
                            .or_else(|| {
                                tracks
                                    .iter()
                                    .filter(|t| t.height > 0)
                                    .min_by_key(|t| t.height)
                            });
                        if let Some(tr) = picked {
                            mpv.set_vid(Some(tr.id));
                        }
                        self.pending_hls_target_height = None;
                    }
                }
            }
        }
        let is_live = self.watch.as_ref().is_some_and(|w| w.is_live);
        if is_live
            && self.live_seek_edge_pending
            && !self.playback.paused
            && !self.playback.idle
            && self.playback.duration > 2.0
            && (self.playback.time_pos > 0.1
                || self
                    .watch_started_at
                    .is_some_and(|t| t.elapsed() >= Duration::from_millis(600)))
        {
            self.live_seek_edge_pending = false;
            let live_behind = (self.playback.duration - self.playback.time_pos).max(0.0);
            if live_behind > 28.0 {
                if let Some(mpv) = &self.mpv {
                    mpv.seek_live_edge((self.playback.duration - 8.0).max(0.0));
                }
            }
        }
        let is_remote_watch = self
            .watch
            .as_ref()
            .is_some_and(|w| !w.id.starts_with("local:"));
        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::PollProxyCheck);
        let proxy_403 = self.backend.is_proxy_forbidden(&self.active_stream_urls.0)
            || self
                .active_stream_urls
                .1
                .as_deref()
                .is_some_and(|u| self.backend.is_proxy_forbidden(u));
        let proxy_failed = proxy_403
            || self.backend.is_proxy_failed(&self.active_stream_urls.0)
            || self
                .active_stream_urls
                .1
                .as_deref()
                .is_some_and(|u| self.backend.is_proxy_failed(u));
        let video_disabled = self.audio_only_mode || is_bg_tab;
        let start_stalled = (self.playback.idle
            && !self.playback.eof
            && self.playback.duration <= 0.0
            && (video_disabled || self.playback.video_h == 0)
            && self
                .watch_started_at
                .is_some_and(|t| t.elapsed() >= Duration::from_secs(10)))
            || (!self.playback.paused
                && !self.playback.eof
                && self.playback.time_pos <= 0.1
                && ((video_disabled && self.playback.duration <= 0.0)
                    || (!video_disabled && self.playback.video_h == 0))
                && self
                    .watch_started_at
                    .is_some_and(|t| t.elapsed() >= Duration::from_secs(15)));
        let mid_eof_drop = !is_live
            && self.playback.eof
            && !was_eof
            && self.playback.duration > 20.0
            && self.playback.time_pos > 1.0
            && self.playback.time_pos + 10.0 < self.playback.duration
            && proxy_failed;
        let live_eof_drop = is_live
            && self.playback.eof
            && !was_eof
            && !self.playback.paused
            && self.live_rejoin_attempts < 3;

        if !self.watch_loading
            && is_remote_watch
            && self.stream_recovering.is_none()
            && self.last_error.is_none()
            && (proxy_failed || start_stalled || mid_eof_drop || live_eof_drop)
        {
            if live_eof_drop {
                self.live_rejoin_attempts += 1;
                self.stream_recovery_attempts = 0;
                self.trigger_stream_recovery("Live stream interrupted — rejoining...", false);
                return;
            }
            let bypass_anon = proxy_403
                && !self.used_ytdlp
                && !self.stream_source.contains("WEB")
                && !self.stream_source.contains("TVHTML5");
            if !self.trigger_stream_recovery("Stream interrupted — refreshing...", bypass_anon) {
                log::warn!(
                    "stream failed: proxy_403={proxy_403} proxy_failed={proxy_failed} start_stalled={start_stalled} mid_eof={mid_eof_drop} idle={} vh={} dur={:.1} pos={:.1} src={}",
                    self.playback.idle,
                    self.playback.video_h,
                    self.playback.duration,
                    self.playback.time_pos,
                    self.stream_source
                );
                let msg = if proxy_403 {
                    "YouTube closed this stream link (HTTP 403). Click Reload or switch quality."
                } else if start_stalled {
                    "Connection timed out starting playback. Checking network..."
                } else {
                    "Connection interrupted while streaming. Checking network..."
                };
                self.fail_active_stream(msg);
            }
            return;
        }

        // Prevent infinite buffering: track continuous stalls for both VOD and Live streams.
        if !self.watch_loading
            && is_remote_watch
            && self.stream_recovering.is_none()
            && self.last_error.is_none()
            && self.seeking_pos.is_none()
            && !self.playback.paused
            && !self.playback.eof
            && !self.playback.idle
        {
            let stalled_now = self.playback.buffering
                || (!self.audio_only_mode && self.playback.video_h == 0);
            if stalled_now {
                if (self.playback.time_pos - self.stall_last_pos).abs() > 0.25 {
                    self.stall_last_pos = self.playback.time_pos;
                    self.stall_since = Some(Instant::now());
                } else {
                    let stalled_for = self
                        .stall_since
                        .get_or_insert_with(Instant::now)
                        .elapsed();
                    let abr_exhausted = !is_live
                        && self.watch.as_ref().is_some_and(|w| {
                            pick_abr_fallback_action(
                                &w.video_formats,
                                self.selected_format_idx,
                                &self.abr_tried_formats,
                                w.hls_url.is_some(),
                                self.playing_hls_master,
                            )
                            .is_none()
                        });
                    let hard_limit = if abr_exhausted {
                        Duration::from_secs(9)
                    } else {
                        Duration::from_secs(14)
                    };
                    if stalled_for >= hard_limit {
                        if !self.trigger_stream_recovery(
                            "Buffering stalled — refreshing stream...",
                            false,
                        )
                        {
                            self.fail_active_stream(
                                "Playback stalled while buffering. Click Reload or switch quality.",
                            );
                        }
                        return;
                    }
                }
            } else {
                self.stall_since = None;
                self.stall_last_pos = self.playback.time_pos;
                // After steady playback resumes, restore auto-recovery budget for long videos.
                if self.playback.video_h > 0 && !self.playback.buffering && !self.playback.idle {
                    self.net_auto_reloaded = false;
                }
                if self.stream_recovery_attempts > 0
                    && self
                        .stable_playback_since
                        .is_some_and(|t| t.elapsed() >= Duration::from_secs(8))
                {
                    self.stream_recovery_attempts = 0;
                }
                if is_live
                    && self.live_rejoin_attempts > 0
                    && self
                        .watch_started_at
                        .is_some_and(|t| t.elapsed() >= Duration::from_secs(30))
                {
                    self.live_rejoin_attempts = 0;
                }
            }
        } else {
            self.stall_since = None;
        }

        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::PollAbrAndDecoder);
        self.poll_adaptive_quality(is_remote_watch, is_live);
        // Background tabs aren't rendered to GL, so their `presented_frames` counter stays flat
        // while video decoding continues; never misclassify them as a frozen GPU decoder.
        if is_bg_tab {
            self.frame_stall_since = None;
        } else {
            self.check_frozen_video_decoder(is_live);
        }
    }

    /// Detects a stalled GPU/hardware video decoder where audio (`time_pos`) keeps advancing
    /// while zero new video frames are presented, and automatically falls back to software decode.
    pub(super) fn check_frozen_video_decoder(&mut self, is_live: bool) {
        let Some(mpv) = &self.mpv else {
            self.frame_stall_since = None;
            return;
        };
        let near_end = self.playback.duration > 0.0
            && self.playback.duration - self.playback.time_pos < 2.0;
        if self.watch_loading
            || self.stream_recovering.is_some()
            || self.last_error.is_some()
            || self.audio_only_mode
            || self.video_track_hidden
            || self.hidden_to_tray
            || self.was_minimized
            || self.seeking_pos.is_some()
            || mpv.recently_seeked(Duration::from_secs(4))
            || self.playback.paused
            || self.playback.buffering
            || self.playback.idle
            || self.playback.eof
            || self.playback.video_h <= 0
            || is_live
            || near_end
        {
            self.frame_stall_since = None;
            return;
        }

        let presented = mpv.presented_frames();
        if self.frame_stall_since.is_none()
            || presented != self.frame_stall_count
            || self.playback.time_pos < self.frame_stall_pos
        {
            self.frame_stall_count = presented;
            self.frame_stall_pos = self.playback.time_pos;
            self.frame_stall_since = Some(Instant::now());
            return;
        }

        let advanced = self.playback.time_pos - self.frame_stall_pos;
        let elapsed = self
            .frame_stall_since
            .map_or(Duration::ZERO, |t| t.elapsed());
        // Ignore seek jumps where playback time leaped faster than real playback speed.
        if advanced > elapsed.as_secs_f64() * (self.speed.max(1.0) * 1.8) + 1.5 {
            self.frame_stall_count = presented;
            self.frame_stall_pos = self.playback.time_pos;
            self.frame_stall_since = Some(Instant::now());
            return;
        }
        if !is_genuine_frame_stall(elapsed.as_secs_f64(), advanced, self.speed, false) {
            return;
        }

        self.frame_stall_since = None;
        if self.hwdec_fallback_tried {
            self.fail_active_stream(
                "Video decoder stopped producing frames. Click Reload to retry.",
            );
            return;
        }

        self.hwdec_fallback_tried = true;
        let (v_url, a_url) = self.active_stream_urls.clone();
        let pos = self.playback.time_pos.max(0.0);
        if !v_url.is_empty() {
            if let Some(m) = &self.mpv {
                m.set_hwdec(HwdecMode::Software);
                m.load_stream(&v_url, a_url.as_deref(), Some(pos));
                m.set_speed(self.speed);
                m.set_ab_loop(self.ab_loop_a, self.ab_loop_b);
            }
            self.apply_active_subtitles();
            self.watch_started_at = Some(Instant::now());
            self.toast("GPU video decoder froze — switched to software decode");
        }
    }

    fn measured_network_bps(&self) -> u64 {
        let proxy_bps = self
            .backend
            .estimated_bandwidth_bps()
            .filter(|(_, age)| *age <= Duration::from_secs(20))
            .map(|(bps, _)| bps)
            .unwrap_or(0);
        proxy_bps.max(self.playback.cache_speed_bps)
    }

    pub(super) fn poll_adaptive_quality(&mut self, is_remote_watch: bool, is_live: bool) {
        const PROLONGED_BUFFER_WAIT: Duration = Duration::from_millis(5500);
        const ABR_SWITCH_COOLDOWN: Duration = Duration::from_secs(6);
        const UPGRADE_STABLE_WAIT: Duration = Duration::from_secs(10);
        const UPGRADE_COOLDOWN: Duration = Duration::from_secs(12);

        if self.watch_loading
            || !is_remote_watch
            || is_live
            || self.stream_recovering.is_some()
            || self.last_error.is_some()
            || self.seeking_pos.is_some()
            || self.playback.paused
            || self.playback.idle
            || self.playback.eof
        {
            self.buffering_since = None;
            if self.playback.paused || self.seeking_pos.is_some() {
                self.stable_playback_since = None;
            }
            return;
        }

        let is_stalled_buffering = self.playback.buffering
            || (self.watch.is_some() && self.playback.video_h == 0);

        if is_stalled_buffering {
            self.stable_playback_since = None;
            if (self.playback.time_pos - self.last_abr_progress_pos).abs() > 0.25 {
                self.last_abr_progress_pos = self.playback.time_pos;
                self.buffering_since = Some(Instant::now());
                return;
            }
            let stalled_for = self
                .buffering_since
                .get_or_insert_with(Instant::now)
                .elapsed();
            let cooldown_ok = self
                .last_abr_switch_at
                .is_none_or(|t| t.elapsed() >= ABR_SWITCH_COOLDOWN);
            if stalled_for >= PROLONGED_BUFFER_WAIT && cooldown_ok {
                self.try_abr_fallback();
            }
            return;
        }

        self.buffering_since = None;
        self.last_abr_progress_pos = self.playback.time_pos;
        let stable_for = self
            .stable_playback_since
            .get_or_insert_with(Instant::now)
            .elapsed();

        if self.abr_downgraded
            && self.abr_upgrade_attempts < 2
            && stable_for >= UPGRADE_STABLE_WAIT
            && self
                .last_abr_switch_at
                .is_none_or(|t| t.elapsed() >= UPGRADE_COOLDOWN)
        {
            self.try_abr_upgrade();
        }
    }

    pub(super) fn try_abr_fallback(&mut self) {
        if self.quality_mode == crate::model::QualitySelectionMode::Locked {
            return;
        }
        let Some(w) = self.watch.as_ref() else {
            return;
        };
        if let Some(cur_idx) = self.selected_format_idx {
            self.abr_tried_formats.insert(cur_idx);
            if self.abr_initial_format_idx.is_none() {
                self.abr_initial_format_idx = Some(cur_idx);
            }
            if self.abr_target_height.is_none() {
                if let Some(cur_fmt) = w.video_formats.get(cur_idx) {
                    self.abr_target_height = Some(cur_fmt.height);
                }
            }
        } else if self.abr_target_height.is_none() {
            self.abr_target_height = Some(self.preferred_quality.max_height());
        }

        let action = pick_abr_fallback_action(
            &w.video_formats,
            self.selected_format_idx,
            &self.abr_tried_formats,
            w.hls_url.is_some(),
            self.playing_hls_master,
        );
        let Some(action) = action else {
            return;
        };

        self.buffering_since = None;
        self.stable_playback_since = None;
        self.last_abr_switch_at = Some(Instant::now());

        match action {
            AbrFallbackAction::SwitchFormat {
                idx,
                same_height_codec_swap,
            } => {
                let (label, next_h) = {
                    let f = &w.video_formats[idx];
                    (f.label(), f.height)
                };
                if !same_height_codec_swap
                    || self.abr_target_height.is_some_and(|th| next_h < th)
                {
                    self.abr_downgraded = true;
                }
                self.switch_quality_inner(idx, false, false);
                let msg = if same_height_codec_swap {
                    format!("Buffering >5s — switched to {label}")
                } else {
                    format!("Buffering >5s — Auto lowered to {label}")
                };
                self.toast(msg);
            }
            AbrFallbackAction::SwitchHlsAuto => {
                self.abr_downgraded = true;
                self.switch_quality_auto_inner(false, false);
                self.toast("Buffering >5s — switched to Auto");
            }
        }
    }

    pub(super) fn try_abr_upgrade(&mut self) {
        let Some(target_h) = self.abr_target_height else {
            return;
        };
        let Some(w) = self.watch.as_ref() else {
            return;
        };
        let cur_h = self
            .selected_format_idx
            .and_then(|i| w.video_formats.get(i))
            .map(|f| f.height)
            .unwrap_or(0);
        if self.selected_format_idx.is_some() && cur_h >= target_h {
            self.abr_downgraded = false;
            return;
        }

        let allow_retried = self
            .last_abr_switch_at
            .is_some_and(|t| t.elapsed() >= Duration::from_secs(24));
        let next_idx = pick_abr_recovery_idx(
            &w.video_formats,
            target_h,
            self.abr_initial_format_idx,
            &self.abr_tried_formats,
            allow_retried,
        )
        .or_else(|| {
            pick_abr_recovery_idx(
                &w.video_formats,
                target_h,
                self.abr_initial_format_idx,
                &self.abr_tried_formats,
                true,
            )
            .filter(|_| self.measured_network_bps() >= default_bitrate_for_height(target_h) * 4)
        });
        let Some(idx) = next_idx else {
            return;
        };
        let target_fmt = &w.video_formats[idx];
        if target_fmt.height <= cur_h && self.selected_format_idx.is_some() {
            return;
        }

        let measured_bps = self.measured_network_bps();
        if !should_upgrade_to_target(target_fmt, measured_bps, self.playback.cache_duration) {
            return;
        }

        let label = target_fmt.label();
        self.abr_upgrade_attempts += 1;
        self.abr_downgraded = false;
        self.abr_tried_formats.clear();
        self.buffering_since = None;
        self.stable_playback_since = None;
        self.last_abr_switch_at = Some(Instant::now());
        self.switch_quality_inner(idx, false, false);
        if measured_bps >= 1_000_000 {
            let mbps = measured_bps as f64 / 1_000_000.0;
            self.toast(format!("Fast network ({mbps:.0} Mbps) — restored {label}"));
        } else {
            self.toast(format!("Network recovered — restored {label}"));
        }
    }

    pub(super) fn update_resume_from_active(&mut self) {
        if self.incognito_mode
            || self.watch_loading
            || self.playback.duration <= 15.0
            || self.playback.time_pos <= 2.0
        {
            return;
        }
        let Some(w) = self.watch.as_ref().map(|w| w.id.clone()) else {
            return;
        };
        let pos = self.playback.time_pos;
        let finished = self.playback.eof || pos >= self.playback.duration * 0.94;
        let pct = if finished {
            1.0
        } else {
            (pos / self.playback.duration).clamp(0.01, 1.0) as f32
        };
        if finished {
            self.resume_positions.remove(&w);
        } else {
            self.resume_positions.insert(w.clone(), pos);
        }
        let update_list = |list: &mut [VideoItem]| {
            for it in list.iter_mut().filter(|x| x.id == w) {
                it.resume_secs = if finished { None } else { Some(pos) };
                it.watched_percent = Some(if finished { 1.0 } else { pct });
            }
        };
        update_list(&mut self.history);
        update_list(&mut self.remote_history);
        update_list(&mut self.home_items);
        update_list(&mut self.subs_items);
        update_list(&mut self.playlist_items);
        update_list(&mut self.channel_items);
        update_list(&mut self.search_items);
        update_list(&mut self.saved);
    }

    pub(super) fn poll_playback_and_sponsorblock(&mut self, ctx: &egui::Context) {
        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::PollSleepTimer);
        match self.sleep_timer {
            SleepTimer::Until(deadline) => {
                let now = Instant::now();
                if now >= deadline {
                    self.pause_all_for_sleep("Sleep timer ended — playback paused");
                } else {
                    let rem = deadline.saturating_duration_since(now).as_secs_f64();
                    if self.sleep_fade_enabled && rem <= 10.0 {
                        self.sleep_fade_active = true;
                        self.apply_sleep_fade_volume(sleep_fade_gain(rem, 10.0));
                        ctx.request_repaint_after(Duration::from_millis(80));
                    } else {
                        self.restore_sleep_volume();
                        ctx.request_repaint_after(Duration::from_millis(500));
                    }
                }
            }
            SleepTimer::EndOfVideo => {
                let is_live = self.watch.as_ref().is_some_and(|w| w.is_live);
                let dur = self.playback.duration;
                let pos = self.playback.time_pos;
                if self.sleep_fade_enabled
                    && !is_live
                    && !self.playback.paused
                    && dur > 15.0
                    && pos > 1.0
                    && (dur - pos) > 0.0
                    && (dur - pos) <= 8.0
                {
                    self.sleep_fade_active = true;
                    self.apply_sleep_fade_volume(sleep_fade_gain(dur - pos, 8.0));
                    ctx.request_repaint_after(Duration::from_millis(80));
                } else {
                    self.restore_sleep_volume();
                }
            }
            SleepTimer::Off => {
                self.restore_sleep_volume();
            }
        }
        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::PollShorts);
        if self.page != Page::Shorts || self.shorts_grid_view {
            if self.shorts_slot.watch.is_some() && !self.shorts_slot.playback.paused {
                if let Some(mpv) = &self.shorts_slot.mpv {
                    mpv.set_paused(true);
                }
            }
            if self.page != Page::Shorts && self.shorts_slot.mpv.is_some() {
                if let Some(mpv) = &self.shorts_slot.mpv {
                    mpv.set_video_enabled(false);
                }
                let left_at = *self.shorts_left_at.get_or_insert_with(Instant::now);
                if left_at.elapsed() >= Duration::from_secs(1) {
                    self.cancel_stream_pair(&self.shorts_slot.active_stream_urls);
                    self.shorts_slot.active_stream_urls = (String::new(), None);
                    self.backend.cancel_idle_proxy_sessions();
                    let old_mpv = self.shorts_slot.mpv.take();
                    self.retire_mpv(old_mpv);
                    self.shorts_slot.watch = None;
                    self.shorts_slot.active_watch_id = None;
                    self.shorts_slot.watch_loading = false;
                    self.shorts_slot.playback = PlaybackState::default();
                    self.shorts_left_at = None;
                }
            }
        } else {
            self.shorts_left_at = None;
        }
        if self.shorts_slot.watch.is_some() && self.shorts_slot.mpv.is_some() {
            let mut slot = Box::new(PlayerSlot::new(1.0));
            std::mem::swap(&mut self.shorts_slot, &mut slot);
            self.swap_active_with(&mut slot);
            self.poll_active_stream_health(false);
            let playing_short =
                self.page == Page::Shorts && !self.shorts_grid_view && !self.playback.paused;
            self.swap_active_with(&mut slot);
            std::mem::swap(&mut self.shorts_slot, &mut slot);
            if playing_short {
                ctx.request_repaint_after(Duration::from_millis(200));
            }
        }

        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::PollBgTabs);
        let sync_resume_due = self.last_resume_sync_at.elapsed() >= Duration::from_millis(1500);
        let bg_count = self.bg_player_tabs.len();
        let mut any_bg_playing = false;
        for idx in 0..bg_count {
            let mut bg = self.bg_player_tabs.remove(idx);
            if bg.watch.is_some() && bg.mpv.is_some() {
                self.swap_active_with(&mut bg);
                self.poll_active_stream_health(true);
                if sync_resume_due {
                    self.update_resume_from_active();
                }
                if !self.playback.paused {
                    any_bg_playing = true;
                }
                self.swap_active_with(&mut bg);
            }
            self.bg_player_tabs.insert(idx, bg);
        }
        if any_bg_playing {
            ctx.request_repaint_after(Duration::from_millis(400));
        }
        self.sync_background_tab_video_decoders();

        if self.watch.is_none() || self.mpv.is_none() {
            if sync_resume_due {
                self.last_resume_sync_at = Instant::now();
            }
            crate::diag::set_ui_subphase(crate::diag::UiSubPhase::PollOsMedia);
            if let Some(om) = &mut self.os_media {
                om.sync_playback(false, true, 0.0);
            }
            return;
        }
        let was_eof = self.playback.eof;
        self.poll_active_stream_health(false);
        let eof_reached_now = self.playback.eof && !was_eof;
        if !self.watch_loading {
            crate::diag::set_ui_subphase(crate::diag::UiSubPhase::PollFlushDisk);
            if eof_reached_now {
                let final_pos = self.playback.duration.max(self.playback.time_pos);
                self.backend.cursor.mark_completed(final_pos);
            } else {
                self.backend
                    .cursor
                    .update(self.playback.time_pos, self.playback.paused);
            }
            if sync_resume_due || eof_reached_now {
                self.update_resume_from_active();
                self.last_resume_sync_at = Instant::now();
            }
            if eof_reached_now || self.last_watch_saved_at.elapsed() >= Duration::from_secs(4) {
                self.flush_last_watched_now();
            }
        }

        if !self.playback.paused && self.page == Page::Watch {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::PollLiveChat);
        if self.page == Page::Watch || (self.page == Page::Shorts && !self.shorts_grid_view) {
            self.maybe_check_dropboard(false);
        }

        if self.page == Page::Watch && self.right_tab == RightTab::LiveChat {
            if let Some(w) = &self.watch {
                if self.live_chat_is_replay {
                    let pos = self.playback.time_pos.max(0.0);
                    let jumped = (pos - self.live_chat_last_replay_pos).abs() > 10.0;
                    if jumped {
                        if let Some(init_tok) = self.live_chat_replay_initial_token.clone() {
                            self.live_chat.clear();
                            self.live_chat_token = Some(init_tok.clone());
                            self.live_chat_last_replay_pos = pos;
                            self.live_chat_next_poll =
                                Some(Instant::now() + Duration::from_secs(3));
                            let _ = self.backend.tx.send(Request::LoadLiveChat {
                                video_id: w.id.clone(),
                                continuation: init_tok,
                                replay_offset_ms: Some((pos * 1000.0) as u64),
                            });
                        }
                    } else if !self.playback.paused {
                        if let (Some(tok), Some(due)) =
                            (&self.live_chat_token, self.live_chat_next_poll)
                        {
                            if Instant::now() >= due {
                                self.live_chat_last_replay_pos = pos;
                                self.live_chat_next_poll =
                                    Some(Instant::now() + Duration::from_secs(3));
                                let _ = self.backend.tx.send(Request::LoadLiveChat {
                                    video_id: w.id.clone(),
                                    continuation: tok.clone(),
                                    replay_offset_ms: Some((pos * 1000.0) as u64),
                                });
                            } else {
                                ctx.request_repaint_after(Duration::from_secs(1));
                            }
                        }
                    }
                } else if let (Some(tok), Some(due)) =
                    (&self.live_chat_token, self.live_chat_next_poll)
                {
                    if Instant::now() >= due {
                        self.live_chat_next_poll =
                            Some(Instant::now() + Duration::from_millis(1800));
                        let _ = self.backend.tx.send(Request::LoadLiveChat {
                            video_id: w.id.clone(),
                            continuation: tok.clone(),
                            replay_offset_ms: None,
                        });
                    } else {
                        ctx.request_repaint_after(Duration::from_millis(350));
                    }
                }
            }
        }

        // Expire Undo SponsorBlock pill after 6.5 seconds
        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::PollSponsorBlock);
        if self
            .last_sponsor_skip
            .is_some_and(|s| s.at.elapsed() >= Duration::from_secs_f32(6.5))
        {
            self.last_sponsor_skip = None;
        }

        if self.sponsorblock_enabled && !self.playback.paused {
            let whitelisted = self.watch.as_ref().is_some_and(|w| {
                self.is_channel_whitelisted_for_sb(w.channel_id.as_deref(), &w.channel)
            });
            if !whitelisted {
                let pos = self.playback.time_pos;
                let dur = self.playback.duration;
                if let Some(seg) = self
                    .sponsor_segments
                    .iter()
                    .copied()
                    .find(|s| {
                        !s.is_poi
                            && self.sponsor_action(s.category) == SponsorAction::AutoSkip
                            && s.fits(dur)
                            && pos >= s.start
                            && pos < s.end - 0.35
                            && !is_segment_unskipped(&self.sponsor_unskipped, s)
                    })
                {
                    if (seg.end - self.last_skipped_end).abs() > 0.35 {
                        self.skip_sponsor_segment(seg, pos, dur, true);
                    }
                }
            }
        }

        // Also auto-skip SponsorBlock segments in unpaused background tabs (e.g. music/podcasts)
        if self.sponsorblock_enabled && self.sponsorblock_skip_bg {
            let rules = &self.sponsorblock_rules;
            let whitelist = &self.sponsorblock_whitelist;
            for slot in &mut self.bg_player_tabs {
                if slot.playback.paused || slot.sponsor_segments.is_empty() {
                    continue;
                }
                let whitelisted = slot.watch.as_ref().is_some_and(|w| {
                    let cid = w.channel_id.as_deref().unwrap_or("").trim();
                    let cname = w.channel.trim();
                    whitelist.iter().any(|e| {
                        let e = e.trim();
                        !e.is_empty()
                            && ((!cid.is_empty() && e.eq_ignore_ascii_case(cid))
                                || (!cname.is_empty() && e.eq_ignore_ascii_case(cname)))
                    })
                });
                if whitelisted {
                    continue;
                }
                let pos = slot.playback.time_pos;
                let dur = slot.playback.duration;
                if let Some(seg) = slot.sponsor_segments.iter().copied().find(|s| {
                    let act = rules
                        .get(&s.category)
                        .copied()
                        .unwrap_or_else(|| s.category.default_action());
                    !s.is_poi
                        && act == SponsorAction::AutoSkip
                        && s.fits(dur)
                        && pos >= s.start
                        && pos < s.end - 0.35
                        && !is_segment_unskipped(&slot.sponsor_unskipped, s)
                }) {
                    if (seg.end - slot.last_skipped_end).abs() > 0.35 {
                        slot.last_skipped_end = seg.end;
                        let target = clamp_sponsor_skip_target(seg, dur);
                        if let Some(mpv) = &slot.mpv {
                            mpv.seek_abs(target);
                        }
                    }
                }
            }
        }

        self.tick_autocut(ctx);

        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::PollAutoplay);
        let is_live = self.watch.as_ref().is_some_and(|w| w.is_live);
        if cfg!(windows)
            && !self.watch_loading
            && !self.playback.paused
            && !self.playback.idle
            && self.playback.current_ao == "null"
            && self.audio_reload_pending_at.is_none()
        {
            self.audio_reload_pending_at = Some(Instant::now() + Duration::from_millis(250));
        }
        let sleep_eof_triggered = if !is_live
            && self.sleep_timer == SleepTimer::EndOfVideo
            && self.playback.eof
            && !was_eof
            && self.playback.duration > 1.0
            && self
                .watch_started_at
                .is_some_and(|t| t.elapsed() >= Duration::from_secs(2))
        {
            self.pause_all_for_sleep("Sleep timer: paused at end of video");
            true
        } else {
            false
        };
        if !sleep_eof_triggered
            && !is_live
            && self.autoplay_next
            && self.playback.eof
            && !was_eof
            && self.playback.duration > 1.0
            && self
                .watch_started_at
                .is_some_and(|t| t.elapsed() >= Duration::from_secs(2))
        {
            let next_opt = if !self.queue.is_empty() {
                let next = self.queue.remove(0);
                self.persist_queue();
                Some(next)
            } else {
                let mut picked = self.watch.as_ref().and_then(|w| {
                    w.related
                        .iter()
                        .find(|it| {
                            !it.is_short()
                                && it.id != w.id
                                && !self.autoplay_played_ids.contains(&it.id)
                                && !self.is_video_hidden(it, true)
                        })
                        .cloned()
                });
                if picked.is_none() {
                    if let Some(w) = &self.watch {
                        picked = w
                            .related
                            .iter()
                            .find(|it| {
                                !it.is_short()
                                    && it.id != w.id
                                    && !self.is_video_hidden(it, true)
                            })
                            .cloned();
                        if picked.is_some() {
                            self.autoplay_played_ids.clear();
                            self.autoplay_played_ids.insert(w.id.clone());
                        }
                    }
                }
                picked
            };
            if let Some(next) = next_opt {
                let stay_in_pip = self.page != Page::Watch || self.watch_scrolled_into_pip;
                let saved_page = self.page;
                let saved_pip = self.watch_scrolled_into_pip;
                self.force_start_from_zero = true;
                self.open_video(next);
                if stay_in_pip {
                    self.page = saved_page;
                    self.watch_scrolled_into_pip = saved_pip;
                    self.scroll_watch_to_top = false;
                }
            }
        }

        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::PollOsMedia);
        if let Some(om) = &mut self.os_media {
            if let Some(w) = &self.watch {
                let cover = (!w.id.starts_with("local:"))
                    .then(|| format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", w.id));
                let dur = if w.duration_secs > 0.0 {
                    w.duration_secs
                } else {
                    self.playback.duration
                };
                om.set_track(&w.id, &w.title, &w.channel, cover.as_deref(), dur);
                om.sync_duration_if_unset(self.playback.duration);
                om.sync_playback(true, self.playback.paused, self.playback.time_pos);
            } else {
                om.sync_playback(false, true, 0.0);
            }
        }
    }

    pub(super) fn skip_sponsor_segment(
        &mut self,
        seg: SponsorSegment,
        from_pos: f64,
        dur: f64,
        from_auto: bool,
    ) {
        let target = clamp_sponsor_skip_target(seg, dur);
        self.last_skipped_end = seg.end;
        if let Some(mpv) = &self.mpv {
            mpv.seek_abs(target);
        }
        self.last_sponsor_skip = Some(LastSponsorSkip {
            seg_start: seg.start,
            seg_end: seg.end,
            from_pos,
            category: seg.category,
            at: Instant::now(),
        });
        if !self.sponsorblock_show_undo || self.page != Page::Watch || self.win_pip_mode {
            let verb = if from_auto { "Skipped" } else { "Jumped past" };
            self.toast(format!("{verb} {}", seg.category.short_label()));
        }
    }

    pub(super) fn undo_last_sponsor_skip(&mut self) {
        let Some(skip) = self.last_sponsor_skip.take() else {
            return;
        };
        if !self
            .sponsor_unskipped
            .iter()
            .any(|&(s, e)| (s - skip.seg_start).abs() < 0.5 && (e - skip.seg_end).abs() < 0.5)
        {
            self.sponsor_unskipped.push((skip.seg_start, skip.seg_end));
        }
        self.last_skipped_end = -1.0;
        if let Some(mpv) = &self.mpv {
            mpv.seek_abs(skip.from_pos.max(0.0));
        }
        self.toast(format!("Unskipped {}", skip.category.short_label()));
    }
}

pub(super) fn is_segment_unskipped(unskipped: &[(f64, f64)], seg: &SponsorSegment) -> bool {
    unskipped
        .iter()
        .any(|&(s, e)| (s - seg.start).abs() < 0.5 && (e - seg.end).abs() < 0.5)
}

pub(super) fn clamp_sponsor_skip_target(seg: SponsorSegment, dur: f64) -> f64 {
    if dur > 1.0 {
        seg.end.min((dur - 0.15).max(seg.start))
    } else {
        seg.end
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AbrFallbackAction {
    SwitchFormat {
        idx: usize,
        same_height_codec_swap: bool,
    },
    SwitchHlsAuto,
}

fn default_bitrate_for_height(height: u32) -> u64 {
    match height {
        2160.. => 18_000_000,
        1440.. => 9_000_000,
        1080.. => 4_500_000,
        720.. => 2_500_000,
        480.. => 1_200_000,
        _ => 700_000,
    }
}

pub(super) fn pick_abr_fallback_action(
    formats: &[crate::model::VideoFormat],
    current_idx: Option<usize>,
    tried: &HashSet<usize>,
    has_hls: bool,
    playing_hls_master: bool,
) -> Option<AbrFallbackAction> {
    if let Some(cur_idx) = current_idx {
        if let Some(cur) = formats.get(cur_idx) {
            let cur_codec = cur.codec_family();
            if let Some((alt_idx, _)) = formats
                .iter()
                .enumerate()
                .filter(|(i, f)| {
                    *i != cur_idx
                        && !tried.contains(i)
                        && f.height == cur.height
                        && f.codec_family() != cur_codec
                        && f.has_audio == cur.has_audio
                })
                .min_by_key(|(_, f)| {
                    let fps_diff = (f.fps as i32 - cur.fps as i32).abs();
                    let codec_prio = match f.codec_family() {
                        "VP9" => 0,
                        "H.264" => 1,
                        "AV1" => 2,
                        _ => 3,
                    };
                    (fps_diff, codec_prio)
                })
            {
                return Some(AbrFallbackAction::SwitchFormat {
                    idx: alt_idx,
                    same_height_codec_swap: true,
                });
            }

            if let Some((low_idx, _)) = formats
                .iter()
                .enumerate()
                .filter(|(i, f)| *i != cur_idx && !tried.contains(i) && f.height < cur.height)
                .max_by_key(|(_, f)| {
                    let codec_prio = match f.codec_family() {
                        "H.264" => 3,
                        "VP9" => 2,
                        "AV1" => 1,
                        _ => 0,
                    };
                    (f.height, !f.has_audio, codec_prio, f.fps)
                })
            {
                return Some(AbrFallbackAction::SwitchFormat {
                    idx: low_idx,
                    same_height_codec_swap: false,
                });
            }
        }
    } else if has_hls && playing_hls_master {
        if let Some((low_idx, _)) = formats
            .iter()
            .enumerate()
            .filter(|(i, f)| !tried.contains(i) && f.height <= 480)
            .max_by_key(|(_, f)| (f.height, !f.has_audio))
            .or_else(|| {
                formats
                    .iter()
                    .enumerate()
                    .filter(|(i, f)| !tried.contains(i) && f.height <= 720)
                    .max_by_key(|(_, f)| (f.height, !f.has_audio))
            })
        {
            return Some(AbrFallbackAction::SwitchFormat {
                idx: low_idx,
                same_height_codec_swap: false,
            });
        }
    }

    if has_hls && !playing_hls_master {
        return Some(AbrFallbackAction::SwitchHlsAuto);
    }
    None
}

pub(super) fn pick_abr_recovery_idx(
    formats: &[crate::model::VideoFormat],
    target_height: u32,
    initial_idx: Option<usize>,
    tried: &HashSet<usize>,
    allow_retried: bool,
) -> Option<usize> {
    if let Some(init_i) = initial_idx {
        if formats.get(init_i).is_some_and(|f| f.height == target_height)
            && (allow_retried || !tried.contains(&init_i))
        {
            return Some(init_i);
        }
    }
    formats
        .iter()
        .enumerate()
        .filter(|(i, f)| f.height <= target_height && (allow_retried || !tried.contains(i)))
        .max_by_key(|(_, f)| (f.height, !f.has_audio, f.fps))
        .map(|(i, _)| i)
}

pub(super) fn should_upgrade_to_target(
    target_fmt: &crate::model::VideoFormat,
    measured_bps: u64,
    cache_duration: f64,
) -> bool {
    let req_bps = target_fmt
        .bitrate
        .max(default_bitrate_for_height(target_fmt.height));
    if measured_bps > 0 {
        measured_bps >= req_bps.saturating_mul(2) && cache_duration >= 5.0
    } else {
        cache_duration >= 18.0
    }
}

pub(super) fn is_genuine_frame_stall(
    elapsed_secs: f64,
    advanced_secs: f64,
    speed: f64,
    recently_seeked: bool,
) -> bool {
    if recently_seeked || elapsed_secs < 5.0 || advanced_secs < 3.0 {
        return false;
    }
    // Real stall advances near real-time playback speed; larger leaps are seek jumps.
    advanced_secs <= elapsed_secs * (speed.max(1.0) * 1.8) + 1.5
}

pub(super) fn clamped_live_seek_target(pos: f64, dur: f64, delta: f64) -> Option<f64> {
    const LIVE_EDGE_MARGIN_SECS: f64 = 6.0;
    let safe_edge = (dur - LIVE_EDGE_MARGIN_SECS).max(0.0);
    if pos >= safe_edge - 0.5 {
        return None;
    }
    Some((pos + delta).min(safe_edge))
}

pub(super) fn accumulate_seekbar_delta(
    prev: Option<(i32, Instant)>,
    delta_secs: i32,
    now: Instant,
) -> i32 {
    if let Some((prev_delta, at)) = prev {
        if now.saturating_duration_since(at) < Duration::from_millis(850)
            && prev_delta.signum() == delta_secs.signum()
        {
            return (prev_delta + delta_secs).clamp(-999, 999);
        }
    }
    delta_secs
}


pub(super) fn sleep_fade_gain(rem_secs: f64, window_secs: f64) -> f64 {
    if window_secs <= 0.0 {
        return 1.0;
    }
    let t = (rem_secs / window_secs).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
