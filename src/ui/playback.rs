use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use egui::ViewportCommand;

use crate::backend::Request;
use crate::i18n;
use crate::innertube;
use crate::model::{
    HwdecMode, LiveChatMessage, PreferredQuality, SponsorAction, SponsorSegment, UpNextFilterMode,
    VideoItem, WatchData,
};
use crate::mpv::{MpvPlayer, PlaybackState};
use crate::ui::state::{
    HudIcon, LastSponsorSkip, MAIN_WIN_MIN_SIZE, Page, PlayerMenu, PlayerSlot, RepeatMode,
    RightTab, SleepTimer, WIN_PIP_DEFAULT_SIZE, WIN_PIP_MAX_SIZE, WIN_PIP_MIN_SIZE,
};
use crate::ui::{YtApp, format_duration, shuffle_vec};

const WAITING_ROOM_RETRY_INTERVAL: Duration = Duration::from_secs(20);

fn waiting_room_retry_in(elapsed: Option<Duration>) -> Duration {
    elapsed.map_or(Duration::ZERO, |elapsed| {
        WAITING_ROOM_RETRY_INTERVAL.saturating_sub(elapsed)
    })
}

#[test]
fn waiting_room_retry_tracks_the_remaining_delay() {
    assert_eq!(waiting_room_retry_in(None), Duration::ZERO);
    assert_eq!(
        waiting_room_retry_in(Some(Duration::ZERO)),
        WAITING_ROOM_RETRY_INTERVAL
    );
    assert_eq!(
        waiting_room_retry_in(Some(Duration::from_secs(19))),
        Duration::from_secs(1)
    );
    assert_eq!(waiting_room_retry_in(Some(Duration::from_secs(20))), Duration::ZERO);
    assert_eq!(waiting_room_retry_in(Some(Duration::from_secs(60))), Duration::ZERO);
}

// A DVR quality switch can finish entirely in the seek path. Match the
// libmpv output to the requested tracks before committing the new DVR anchor.
fn prepare_dvr_load(
    audio_only: bool,
    video: String,
    audio: Option<String>,
    ensure_player: impl FnOnce(bool) -> bool,
) -> Option<(String, Option<String>)> {
    if !ensure_player(audio_only) {
        return None;
    }
    Some(if audio_only {
        (audio.unwrap_or(video), None)
    } else {
        (video, audio)
    })
}

#[test]
fn dvr_audio_round_trip_reopens_video_before_loading_both_tracks() {
    let mut player_is_audio = false;
    for requested in [true, false] {
        let tracks = prepare_dvr_load(requested, "v".into(), Some("a".into()), |audio| {
            player_is_audio = audio;
            true
        });
        assert_eq!(player_is_audio, requested);
        let expected = if requested { ("a".into(), None) } else { ("v".into(), Some("a".into())) };
        assert_eq!(tracks, Some(expected));
    }
    assert!(prepare_dvr_load(false, "v".into(), Some("a".into()), |_| false).is_none());
}

impl YtApp {
    pub(super) fn live_dvr_timeline(&self) -> Option<(f64, f64)> {
        let dvr = self.active_live_dvr.as_ref()?;
        let win = self.backend.live_dvr_window(dvr.session_id)?;
        let start_time_secs = (win.start_time_us as f64) / 1_000_000.0;
        let pos = yt_core::live_dvr::resolve_dvr_display_pos_with_origin(
            self.playback.time_pos,
            dvr.seek_base_secs,
            win.total_secs,
            start_time_secs,
            dvr.anchor_mpv_pos,
        );
        Some((pos, win.total_secs))
    }

    pub(super) fn current_live_dvr_sq(&self) -> Option<u64> {
        let dvr = self.active_live_dvr.as_ref()?;
        let win = self.backend.live_dvr_window(dvr.session_id)?;
        let start_time_secs = (win.start_time_us as f64) / 1_000_000.0;
        let pos = yt_core::live_dvr::resolve_dvr_display_pos_with_origin(
            self.playback.time_pos,
            dvr.seek_base_secs,
            win.total_secs,
            start_time_secs,
            dvr.anchor_mpv_pos,
        );
        Some(win.sq_for_offset_secs(pos))
    }

    pub(super) fn seek_live_dvr_to_sq(&mut self, target_sq: u64) -> bool {
        let Some(mut dvr) = self.active_live_dvr.clone() else {
            return false;
        };
        let Some(win) = self.backend.live_dvr_window(dvr.session_id) else {
            return false;
        };
        let clamped_sq = target_sq.clamp(win.start_sq, win.head_sq);
        let Some(vid_url) =
            self.backend
                .live_dvr_lcat_url(dvr.session_id, &dvr.video_track_id, clamped_sq)
        else {
            return false;
        };
        let audio = dvr.audio_track_id.as_deref().and_then(|aid| {
            self.backend.live_dvr_lcat_url(dvr.session_id, aid, clamped_sq)
        });
        let Some((load_v, aud_url)) = prepare_dvr_load(
            self.audio_only_mode, vid_url, audio, |audio_only| self.ensure_active_mpv(audio_only),
        ) else {
            return false;
        };
        dvr.start_sq = clamped_sq;
        dvr.seek_base_secs = win.offset_secs_for_sq(clamped_sq);
        dvr.anchor_mpv_pos = None;
        dvr.seek_load_at = Instant::now();
        dvr.cache_pause = None;
        log::info!(
            "Live DVR seek: sid={} target_sq={} range=[{}..={}] seek_base={:.1}s total={:.1}s",
            dvr.session_id,
            clamped_sq,
            win.start_sq,
            win.head_sq,
            dvr.seek_base_secs,
            win.total_secs
        );
        self.active_live_dvr = Some(dvr);
        self.active_stream_urls = (load_v.clone(), aud_url.clone());
        self.watch_started_at = Some(Instant::now());
        self.buffering_since = None;
        self.stall_since = None;
        self.live_seek_edge_pending = false;
        if let Some(mpv) = &self.mpv {
            mpv.set_live_stream_tuning(false);
            mpv.load_stream(&load_v, aud_url.as_deref(), None);
            mpv.set_video_enabled(!self.audio_only_mode);
            mpv.set_speed(self.speed);
            if self.playback.paused {
                mpv.set_paused(false);
            }
            self.apply_active_subtitles();
        }
        self.playback.time_pos = 0.0;
        true
    }

    pub(super) fn fallback_live_dvr_to_hls(&mut self) -> bool {
        let Some(old_dvr) = self.active_live_dvr.take() else {
            return false;
        };
        self.backend.cancel_live_dvr(old_dvr.session_id);
        let Some(hls) = self.watch.as_ref().and_then(|w| w.hls_url.clone()) else {
            return false;
        };
        let max_h = self
            .selected_format_idx
            .and_then(|i| self.watch.as_ref()?.video_formats.get(i))
            .map(|f| f.height)
            .unwrap_or_else(|| self.preferred_quality.max_height());
        let proxied = self.backend.proxy_hls_url(&hls, max_h, true);
        self.cancel_stream_pair(&self.active_stream_urls);
        self.ensure_active_mpv(self.audio_only_mode);
        if let Some(mpv) = &self.mpv {
            mpv.set_live_stream_tuning(true);
            mpv.set_hls_bitrate(None);
            mpv.load_stream(&proxied, None, None);
            mpv.set_video_enabled(!self.audio_only_mode);
            mpv.set_speed(self.speed);
            self.apply_active_subtitles();
        }
        self.playing_hls_master = true;
        self.pending_hls_target_height = Some(max_h);
        self.active_stream_urls = (proxied, None);
        self.watch_started_at = Some(Instant::now());
        self.buffering_since = None;
        self.stall_since = None;
        self.last_error = None;
        log::info!("Live DVR fell back to HLS for {:?}", self.active_watch_id);
        true
    }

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
        let dvr_match_track = w
            .live_dvr
            .as_ref()
            .and_then(|d| d.pick_video_track(target_h))
            .map(|f| f.track_id.clone());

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
        if let Some(track_id) = dvr_match_track {
            if self.active_live_dvr.is_some() {
                let cur_sq = self.current_live_dvr_sq();
                if let (Some(dvr), Some(sq)) = (self.active_live_dvr.as_mut(), cur_sq) {
                    dvr.video_track_id = track_id;
                    if self.seek_live_dvr_to_sq(sq) {
                        self.selected_format_idx = Some(idx);
                        if notify_toast {
                            self.toast(i18n::tf("playback.quality_toast", &[("label", &label)]));
                        }
                        return;
                    }
                }
            }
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
                        self.toast(i18n::tf("playback.quality_toast", &[("label", &label)]));
                    }
                    return;
                }
            }
        }

        if (self.playing_hls_master && hls_url.is_some())
            || fmt_is_hls
            || (is_live && hls_url.is_some())
        {
            if let Some(old_dvr) = self.active_live_dvr.take() {
                self.backend.cancel_live_dvr(old_dvr.session_id);
            }
            let hls_src = hls_url.as_deref().unwrap_or(&fmt_url);
            let proxied = self.backend.proxy_hls_url(hls_src, target_h, is_live);
            self.cancel_stream_pair(&self.active_stream_urls);
            if let Some(mpv) = &self.mpv {
                mpv.set_live_stream_tuning(is_live);
                mpv.set_hls_bitrate((target_bps > 0).then_some(target_bps));
                mpv.load_stream(&proxied, None, (!is_live).then_some(pos));
                mpv.set_speed(self.speed);
                mpv.set_ab_loop(self.ab_loop_a, self.ab_loop_b);
                    mpv.set_loop_file(self.effective_loop_file(mpv.is_short()));
                self.apply_active_subtitles();
            }
            self.watch_started_at = Some(Instant::now());
            self.playing_hls_master = hls_url.is_some();
            self.pending_hls_target_height = hls_url.as_ref().map(|_| target_h);
            self.active_stream_urls = (proxied, None);
            self.selected_format_idx = Some(idx);
            if notify_toast {
                self.toast(i18n::tf("playback.quality_toast", &[("label", &label)]));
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
                    mpv.set_loop_file(self.effective_loop_file(mpv.is_short()));
            self.apply_active_subtitles();
        }
        self.watch_started_at = Some(Instant::now());
        self.playing_hls_master = false;
        self.pending_hls_target_height = None;
        self.active_stream_urls = (video_url, audio);
        self.selected_format_idx = Some(idx);
        if notify_toast {
            self.toast(i18n::tf("playback.quality_toast", &[("label", &label)]));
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
        if let Some(old_dvr) = self.active_live_dvr.take() {
            self.backend.cancel_live_dvr(old_dvr.session_id);
        }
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
                    mpv.set_loop_file(self.effective_loop_file(mpv.is_short()));
            self.apply_active_subtitles();
            self.watch_started_at = Some(Instant::now());
            self.playing_hls_master = true;
            self.active_stream_urls = (proxied_hls, None);
        }
        self.pending_hls_target_height = None;
        self.selected_format_idx = None;
        if notify_toast {
            self.toast(i18n::tf(
                "playback.quality_toast",
                &[("label", i18n::t("watch.popovers.auto"))],
            ));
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
                    mpv.set_loop_file(self.effective_loop_file(mpv.is_short()));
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
                    mpv.set_loop_file(self.effective_loop_file(mpv.is_short()));
                    self.apply_active_subtitles();
                }
                self.active_stream_urls = (video_url, Some(audio));
            }
        }
        self.toast(i18n::tf("playback.audio_toast", &[("label", &label)]));
    }

    pub(super) fn cycle_aspect_mode(&mut self) {
        self.aspect_mode = self.aspect_mode.next();
        if let Some(m) = &self.mpv {
            m.set_aspect_mode(self.aspect_mode);
        }
        self.toast(i18n::tf(
            "playback.aspect_toast",
            &[("label", self.aspect_mode.label())],
        ));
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
            i18n::t("playback.normal_1x").to_owned()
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
            self.toast(i18n::tf("playback.chapter_toast", &[("title", &title)]));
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
        mpv.set_audio_filters_with_loudness(self.loudnorm_enabled, self.eq_preset, self.audio_tuning, loudness);
        mpv.set_aspect_mode(self.aspect_mode);
        if self.audio_device != "auto" {
            mpv.reload_audio_device(&self.audio_device);
        }
    }

    pub(super) fn apply_audio_filters_all(&self) {
        if let Some(mpv) = &self.mpv {
            let l = self.watch.as_ref().and_then(|w| w.loudness_db);
            mpv.set_audio_filters_with_loudness(self.loudnorm_enabled, self.eq_preset, self.audio_tuning, l);
        }
        for bg in &self.bg_player_tabs {
            if let Some(mpv) = &bg.mpv {
                let l = bg.watch.as_ref().and_then(|w| w.loudness_db);
                mpv.set_audio_filters_with_loudness(self.loudnorm_enabled, self.eq_preset, self.audio_tuning, l);
            }
        }
        if let Some(mpv) = &self.shorts_slot.mpv {
            let l = self.shorts_slot.watch.as_ref().and_then(|w| w.loudness_db);
            mpv.set_audio_filters_with_loudness(self.loudnorm_enabled, self.eq_preset, self.audio_tuning, l);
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
        if !track.vtt_url.starts_with("http://") && !track.vtt_url.starts_with("https://") {
            return Some(track.vtt_url.clone());
        }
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
                    mpv.set_loop_file(self.effective_loop_file(mpv.is_short()));
                    if was_paused {
                        mpv.set_paused(true);
                    }
                }
            }
            self.toast(if next {
                i18n::t("playback.audio_only_on_toast")
            } else {
                i18n::t("playback.audio_only_off_toast")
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
        // Capture the sequence before replacing mpv resets its clock. Keep
        // both modes on the same DVR timeline, including a rewound live.
        if w.is_live && self.active_live_dvr.is_some() {
            let has_audio_track = self.active_live_dvr.as_ref()
                .is_some_and(|d| d.audio_track_id.is_some());
            if (!next || has_audio_track)
                && self.current_live_dvr_sq().is_some_and(|sq| self.seek_live_dvr_to_sq(sq))
            {
                if was_paused {
                    if let Some(mpv) = &self.mpv {
                        mpv.set_paused(true);
                    }
                }
                log::info!("Live DVR mode switched: audio_only={next} paused={was_paused}");
                self.toast(if next {
                    i18n::t("playback.audio_only_on_toast")
                } else {
                    i18n::t("playback.video_restored_toast")
                });
                return;
            }
            // A missing track or expired window must not leave an old DVR
            // clock attached to the HLS fallback.
            if let Some(old) = self.active_live_dvr.take() {
                self.backend.cancel_live_dvr(old.session_id);
            }
            if w.hls_url.is_none() {
                self.reload_active_stream();
                return;
            }
        }
        let start_at = (!w.is_live).then_some(pos);
        if next {
            // Cancel old video proxy sessions & retire OpenGL MpvPlayer -> switch to headless vo=null audio player.
            self.cancel_stream_pair(&self.active_stream_urls);
            self.active_stream_urls = (String::new(), None);
            self.cancel_orphaned_proxy_sessions();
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
                    mpv.set_loop_file(self.effective_loop_file(mpv.is_short()));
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
                    mpv.set_loop_file(self.effective_loop_file(mpv.is_short()));
                    if was_paused {
                        mpv.set_paused(true);
                    }
                }
                self.playing_hls_master = false;
                self.active_stream_urls = (proxied, None);
            }
            self.toast(i18n::t("playback.audio_only_on_toast"));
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
            self.toast(i18n::t("playback.video_restored_toast"));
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
        self.toast(i18n::tf(
            "playback.loop_a_toast",
            &[("time", &format_duration(a))],
        ));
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
            self.toast(i18n::t("playback.loop_b_after_a"));
            return;
        }
        self.ab_loop_b = Some(b);
        if let Some(mpv) = &self.mpv {
            mpv.set_ab_loop(Some(a), Some(b));
        }
        self.toast(i18n::tf(
            "playback.ab_loop_toast",
            &[("a", &format_duration(a)), ("b", &format_duration(b))],
        ));
    }

    pub(super) fn clear_ab_loop(&mut self) {
        self.ab_loop_a = None;
        self.ab_loop_b = None;
        if let Some(mpv) = &self.mpv {
            mpv.set_ab_loop(None, None);
        }
        self.toast(i18n::t("playback.ab_loop_cleared"));
    }

    pub(super) fn cycle_ab_loop(&mut self) {
        let pos = self.playback.time_pos.max(0.0);
        match (self.ab_loop_a, self.ab_loop_b) {
            (None, _) => self.set_ab_loop_a(pos),
            (Some(_), None) => self.set_ab_loop_b(pos),
            (Some(_), Some(_)) => self.clear_ab_loop(),
        }
    }

    pub(super) fn has_any_queue_items(&self) -> bool {
        !self.queue.is_empty()
            || !self.queue_history.is_empty()
            || !self.queue_repeat_overflow.is_empty()
    }

    pub(super) fn effective_loop_file_for_live(&self, is_shorts: bool, is_live: bool) -> bool {
        should_loop_file(
            is_shorts,
            is_live,
            self.sleep_timer == SleepTimer::EndOfVideo,
            self.repeat_mode,
            self.has_any_queue_items(),
        )
    }

    pub(super) fn effective_loop_file(&self, is_shorts: bool) -> bool {
        self.effective_loop_file_for_live(
            is_shorts,
            self.watch.as_ref().is_some_and(|w| w.is_live),
        )
    }

    pub(super) fn sync_loop_file(&self) {
        if let Some(mpv) = &self.mpv {
            mpv.set_loop_file(self.effective_loop_file(mpv.is_short()));
        }
    }

    pub(super) fn cycle_repeat_mode(&mut self) {
        if self.watch.as_ref().is_some_and(|w| w.is_live) {
            return;
        }
        let has_queue = self.has_any_queue_items();
        self.repeat_mode = self.repeat_mode.next(has_queue);
        self.sync_loop_file();
        let msg = match self.repeat_mode {
            RepeatMode::Off => i18n::t("playback.repeat_off_toast"),
            RepeatMode::All => i18n::t("playback.repeat_all_toast"),
            RepeatMode::One => i18n::t("playback.repeat_one_toast"),
        };
        self.toast(msg);
    }

    fn queue_shuffle_seed(&self) -> u64 {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64);
        nanos ^ ((self.queue.len() as u64) << 16) ^ ((self.queue_history.len() as u64) << 32)
    }

    pub(super) fn toggle_queue_shuffle(&mut self) {
        self.queue_shuffle = !self.queue_shuffle;
        if self.queue_shuffle && self.queue.len() > 1 {
            let seed = self.queue_shuffle_seed();
            shuffle_vec(&mut self.queue, seed);
            self.persist_queue();
        }
        let msg = if self.queue_shuffle {
            i18n::t("watch.panels.queue_shuffle_on_toast")
        } else {
            i18n::t("watch.panels.queue_shuffle_off_toast")
        };
        self.toast(msg);
    }

    pub(super) fn request_transcript(&mut self, caption_idx: Option<usize>) {
        let Some(w) = self.watch.clone() else {
            return;
        };
        let is_local = w.id.starts_with("local:");
        let chosen_idx = caption_idx
            .filter(|&i| i < w.captions.len())
            .unwrap_or_else(|| {
                self.selected_caption_idx
                    .filter(|&i| i < w.captions.len())
                    .unwrap_or(0)
            });
        self.transcript_caption_idx = chosen_idx;
        let use_inner = !is_local && caption_idx.is_none() && w.transcript_params.is_some();
        let params = if use_inner {
            w.transcript_params.clone()
        } else {
            None
        };
        let fallback_vtt = w
            .captions
            .get(chosen_idx)
            .map(|c| c.vtt_url.clone())
            .filter(|u| u.starts_with("http://") || u.starts_with("https://"));
        if is_local || (params.is_none() && fallback_vtt.is_none()) {
            if let Some(cached) = crate::stt::load_cached_stt(&self.backend.data_dir, &w.id) {
                let srt_path =
                    crate::stt::write_stt_srt(&self.backend.data_dir, &w.id, &cached.cues);
                self.video_ai.replace_transcript(&mut self.transcript, cached.cues);
                self.transcript_error = None;
                self.transcript_last_active_idx = None;
                self.stt.detected_lang = cached.detected_lang.clone();
                self.stt.engine_used = Some(cached.engine);
                self.stt.from_cache = true;
                self.rebuild_autocut();
                if self.stt_config.auto_inject_cc {
                    if let Some(srt) = srt_path {
                        self.attach_stt_subtitle_track(
                            &srt,
                            cached.detected_lang.as_deref(),
                        );
                    }
                }
                return;
            }
            self.video_ai.replace_transcript(&mut self.transcript, Vec::new());
            self.cancel_autocut_transition(true);
            self.autocut.reset_for_new_video();
            self.transcript_error = None;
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

    pub(super) fn start_stt_transcription(&mut self, force_refresh: bool) {
        let Some(w) = self.watch.clone() else {
            return;
        };
        if w.is_live {
            self.toast(i18n::t("watch.transcript.stt_vods_only"));
            return;
        }
        if self.stt.running {
            return;
        }
        let is_local = w.id.starts_with("local:");
        let audio_source = if is_local {
            self.active_stream_urls.0.clone()
        } else if let Some(aud) = self.active_stream_urls.1.as_ref().filter(|s| !s.is_empty()) {
            aud.clone()
        } else {
            self.active_stream_urls.0.clone()
        };
        let dur = if self.playback.duration > 1.0 {
            self.playback.duration
        } else {
            w.duration_secs
        };
        let cancel = Arc::new(AtomicBool::new(false));
        self.next_stt_job_id = self.next_stt_job_id.wrapping_add(1).max(1);
        let job_id = self.next_stt_job_id;
        if self.stt.is_partial || force_refresh {
            self.video_ai.replace_transcript(&mut self.transcript, Vec::new());
            self.transcript_last_active_idx = None;
            self.cancel_autocut_transition(true);
            self.autocut.reset_for_new_video();
        }
        self.stt.cancel_and_reset();
        self.stt.active_job_id = job_id;
        self.stt.running = true;
        self.stt.progress = 0.02;
        self.stt.status = i18n::t("watch.transcript.stt_preparing").to_owned();
        self.stt.error = None;
        self.stt.is_partial = false;
        self.stt.cancel = Some(cancel.clone());
        self.transcript_error = None;
        let req = crate::stt::SttRequest {
            job_id,
            video_id: w.id.clone(),
            video_title: w.title.clone(),
            video_duration: dur,
            audio_source,
            is_local_file: is_local,
            cookie: None,
            stt_config: self.stt_config.clone(),
            ai_config: self.ai_cut_config.clone(),
            force_refresh,
        };
        let _ = self
            .backend
            .tx
            .send(Request::GenerateTranscriptFromAudio { req, cancel });
    }

    pub(super) fn cancel_stt_transcription(&mut self) {
        if self.stt.running {
            let has_partial = !self.transcript.is_empty();
            self.stt.cancel_and_reset();
            self.stt.is_partial = has_partial;
            self.toast(i18n::t("watch.transcript.stt_cancelled"));
        }
    }

    pub(super) fn attach_stt_subtitle_track(&mut self, srt_path: &std::path::Path, lang: Option<&str>) {
        let path_str = srt_path.to_string_lossy().into_owned();
        let lang_code = lang
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("ai")
            .to_owned();
        let label = format!("AI ({lang_code})");
        let Some(w) = &mut self.watch else {
            return;
        };
        let idx = if let Some(pos) = w
            .captions
            .iter()
            .position(|c| c.vtt_url == path_str || c.name.starts_with("AI ("))
        {
            w.captions[pos].name = label;
            w.captions[pos].language_code = lang_code;
            w.captions[pos].vtt_url = path_str;
            pos
        } else {
            w.captions.push(crate::model::CaptionTrack {
                name: label,
                language_code: lang_code,
                vtt_url: path_str,
                is_auto: true,
            });
            w.captions.len() - 1
        };
        if self.selected_caption_idx.is_none() || self.selected_caption_idx == Some(idx) {
            self.selected_caption_idx = Some(idx);
            self.selected_caption_tlang = None;
            self.apply_active_subtitles();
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
            chip_index: idx,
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
            i18n::t("playback.keep_on_top_on")
        } else {
            i18n::t("playback.keep_on_top_off")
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

    pub(super) fn pip_video_aspect(&self) -> f64 {
        if !self.audio_only_mode {
            if self.playback.video_aspect.is_finite() && self.playback.video_aspect > 0.0 {
                return crate::win_shell::sanitize_pip_aspect(self.playback.video_aspect);
            }
            if self.playback.video_w > 0 && self.playback.video_h > 0 {
                return crate::win_shell::sanitize_pip_aspect(
                    self.playback.video_w as f64 / self.playback.video_h as f64,
                );
            }
        }
        16.0 / 9.0
    }

    pub(super) fn effective_pip_aspect_bounds(
        &self,
        ctx: &egui::Context,
    ) -> (f64, egui::Vec2, egui::Vec2) {
        let aspect = self.pip_video_aspect();
        let (min_box, max_box) = self.effective_pip_bounds(ctx);
        let ((min_w, min_h), (max_w, max_h)) = crate::win_shell::pip_size_bounds_for_aspect(
            aspect,
            (min_box.x, min_box.y),
            (max_box.x, max_box.y),
        );
        (aspect, egui::vec2(min_w, min_h), egui::vec2(max_w, max_h))
    }

    fn sync_win_pip_aspect_lock(
        &self,
        ctx: &egui::Context,
        aspect: f64,
        min_box: egui::Vec2,
        max_box: egui::Vec2,
    ) {
        if let Some(ws) = &self.win_shell {
            let ppp = ctx.pixels_per_point().max(0.5);
            ws.set_pip_aspect_lock(Some((
                aspect,
                (min_box.x * ppp).round().max(1.0) as i32,
                (min_box.y * ppp).round().max(1.0) as i32,
                (max_box.x * ppp).round().max(1.0) as i32,
                (max_box.y * ppp).round().max(1.0) as i32,
            )));
        }
    }

    fn fit_pip_size_for_ctx(&self, ctx: &egui::Context, size: egui::Vec2) -> egui::Vec2 {
        let aspect = self.pip_video_aspect();
        let (min_box, max_box) = self.effective_pip_bounds(ctx);
        let (w, h) = crate::win_shell::fit_pip_size_to_aspect(
            (size.x, size.y),
            aspect,
            (min_box.x, min_box.y),
            (max_box.x, max_box.y),
        );
        egui::vec2(w, h)
    }

    pub(super) fn enter_win_pip(&mut self, ctx: &egui::Context) {
        if self.win_pip_mode {
            return;
        }
        if self.watch.is_none() {
            if let Some(target_tab) = self.first_bg_watch_tab_idx() {
                self.switch_player_tab_to(target_tab);
            } else {
                self.toast(i18n::t("playback.play_video_first_pip"));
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

        let (raw_min_sz, raw_max_sz) = self.effective_pip_bounds(ctx);
        let (aspect, min_sz, max_sz) = self.effective_pip_aspect_bounds(ctx);
        let requested_size = self
            .win_pip_last_size
            .map(|[w, h]| egui::vec2(w, h))
            .unwrap_or(WIN_PIP_DEFAULT_SIZE);
        let pip_size = self.fit_pip_size_for_ctx(ctx, requested_size);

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
        self.win_pip_last_aspect = aspect as f32;
        self.win_pip_monitor_check_at = Some(Instant::now() + Duration::from_millis(700));
        self.sync_win_pip_aspect_lock(ctx, aspect, raw_min_sz, raw_max_sz);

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
                let fitted = self.fit_pip_size_for_ctx(ctx, sz);
                self.win_pip_last_size = Some([
                    fitted.x.clamp(WIN_PIP_MIN_SIZE.x, WIN_PIP_MAX_SIZE.x),
                    fitted.y.clamp(WIN_PIP_MIN_SIZE.y, WIN_PIP_MAX_SIZE.y),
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
            let (raw_min_sz, raw_max_sz) = self.effective_pip_bounds(ctx);
            let (aspect, min_sz, max_sz) = self.effective_pip_aspect_bounds(ctx);
            self.sync_win_pip_aspect_lock(ctx, aspect, raw_min_sz, raw_max_sz);
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(min_sz));
            ctx.send_viewport_cmd(ViewportCommand::MaxInnerSize(max_sz));
            if let Some([w, h]) = self.win_pip_last_size {
                let fitted = self.fit_pip_size_for_ctx(ctx, egui::vec2(w, h));
                if (fitted.x - w).abs() > 1.0 || (fitted.y - h).abs() > 1.0 {
                    self.win_pip_last_size = Some([fitted.x, fitted.y]);
                    ctx.send_viewport_cmd(ViewportCommand::InnerSize(fitted));
                }
            }
            self.toast(i18n::t("playback.pip_display_moved"));
        }
    }

    pub(super) fn sync_win_pip_window(&mut self, ctx: &egui::Context) {
        if !self.win_pip_mode {
            return;
        }
        let (raw_min_sz, raw_max_sz) = self.effective_pip_bounds(ctx);
        let (aspect, min_sz, max_sz) = self.effective_pip_aspect_bounds(ctx);
        self.sync_win_pip_aspect_lock(ctx, aspect, raw_min_sz, raw_max_sz);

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
        let aspect_f32 = aspect as f32;
        let ppp_changed = (ppp - self.win_pip_last_ppp).abs() > 0.01;
        let aspect_changed = (aspect_f32 - self.win_pip_last_aspect).abs() > 0.01;
        if ppp_changed || aspect_changed {
            self.win_pip_last_ppp = ppp;
            self.win_pip_last_aspect = aspect_f32;
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(min_sz));
            ctx.send_viewport_cmd(ViewportCommand::MaxInnerSize(max_sz));
        }

        let pointer_down = ctx.input(|i| i.pointer.primary_down());
        if !pointer_down {
            let now = Instant::now();
            let remaining = self
                .win_pip_monitor_check_at
                .map(|t| t.saturating_duration_since(now));
            let due = aspect_changed || remaining.is_none_or(|d| d.is_zero());
            if due {
                let mut resized = false;
                if let Some(ir) = ctx.input(|i| i.viewport().inner_rect) {
                    let cur = ir.size();
                    let expected_h = cur.x / aspect_f32;
                    let out_of_bounds = cur.x < min_sz.x - 4.0
                        || cur.x > max_sz.x + 4.0
                        || cur.y < min_sz.y - 4.0
                        || cur.y > max_sz.y + 4.0;
                    if (cur.y - expected_h).abs() > 4.0 || out_of_bounds {
                        let fitted = self.fit_pip_size_for_ctx(ctx, cur);
                        self.win_pip_last_size = Some([fitted.x, fitted.y]);
                        if let Some(ws) = &self.win_shell {
                            if let Some((l, t, _, _)) = ws.window_rect() {
                                let monitors = ws.monitor_work_areas();
                                let phys_size = (
                                    (fitted.x * ppp).round().max(1.0) as i32,
                                    (fitted.y * ppp).round().max(1.0) as i32,
                                );
                                if let Some((safe_x, safe_y)) =
                                    crate::win_shell::resolve_safe_window_pos(
                                        Some((l, t)),
                                        phys_size,
                                        None,
                                        &monitors,
                                    )
                                {
                                    if safe_x != l || safe_y != t {
                                        self.win_pip_last_pos = Some((safe_x, safe_y));
                                        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(
                                            egui::pos2(safe_x as f32 / ppp, safe_y as f32 / ppp),
                                        ));
                                    }
                                }
                            }
                        }
                        ctx.send_viewport_cmd(ViewportCommand::InnerSize(fitted));
                        resized = true;
                    }
                }
                if !resized {
                    self.snapshot_win_pip_geometry(ctx);
                    self.ensure_pip_on_visible_monitor(ctx);
                }
                self.win_pip_monitor_check_at = Some(now + Duration::from_millis(1200));
            } else if let Some(wait) = remaining {
                let needs_fit = ctx.input(|i| i.viewport().inner_rect).is_some_and(|ir| {
                    let cur = ir.size();
                    let expected_h = cur.x / aspect_f32;
                    let out_of_bounds = cur.x < min_sz.x - 4.0
                        || cur.x > max_sz.x + 4.0
                        || cur.y < min_sz.y - 4.0
                        || cur.y > max_sz.y + 4.0;
                    (cur.y - expected_h).abs() > 4.0 || out_of_bounds
                });
                if needs_fit {
                    ctx.request_repaint_after(wait);
                }
            }
        }
    }

    pub(super) fn exit_win_pip(&mut self, ctx: &egui::Context) {
        if !self.win_pip_mode {
            return;
        }
        self.snapshot_win_pip_geometry(ctx);
        if let Some(ws) = &self.win_shell {
            ws.set_pip_aspect_lock(None);
        }
        self.win_pip_mode = false;
        self.win_pip_pending_pos = None;
        self.win_pip_pending_frames = 0;
        self.win_pip_entered_at = None;
        self.win_pip_last_aspect = 0.0;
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
        let recover_timeout = if self.resolving_ytdlp {
            Duration::from_secs(48)
        } else {
            Duration::from_secs(36)
        };
        if let Some(id) = self.active_watch_id.as_deref().or_else(|| self.watch.as_ref().map(|w| w.id.as_str())) {
            let recovering_within_deadline = self.stream_recovering.as_deref() == Some(id)
                && self
                    .stream_recovering_since
                    .is_some_and(|t| t.elapsed() < recover_timeout);
            let loading_within_deadline = self.watch_loading
                && self.active_watch_id.as_deref() == Some(id)
                && self
                    .watch_loading_since
                    .is_some_and(|t| t.elapsed() < Duration::from_secs(30));
            if recovering_within_deadline || loading_within_deadline {
                return;
            }
        }
        let was_stream_error = self.is_stream_error_active();
        let preserve_paused = !was_stream_error && self.playback.paused;
        self.last_error = None;
        self.stream_recovery_attempts = 0;
        self.buffering_since = None;
        self.stall_since = None;
        self.stable_playback_since = None;
        self.abr_tried_formats.clear();
        self.abr_downgraded = false;
        self.start_paused = preserve_paused;

        if let Some(w) = self.watch.clone() {
            if w.id.starts_with("local:") {
                let path = self.active_stream_urls.0.clone();
                let pos = self.playback.time_pos.max(0.0);
                if let Some(mpv) = &self.mpv {
                    mpv.load_stream(&path, None, Some(pos));
                    mpv.set_speed(self.speed);
                    mpv.set_ab_loop(self.ab_loop_a, self.ab_loop_b);
                    mpv.set_loop_file(self.effective_loop_file(mpv.is_short()));
                    self.apply_active_subtitles();
                }
                self.watch_started_at = Some(Instant::now());
                self.toast(i18n::t("playback.reloaded_local"));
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
            let bypass_anon = was_stream_error
                && !self.used_ytdlp
                && !self.stream_source.contains("WEB")
                && !self.stream_source.contains("TVHTML5");
            log::info!(
                "Reloading active stream for {} at {:.1}s (preserve_paused={}, bypass_anon={})",
                w.id,
                resume_secs,
                preserve_paused,
                bypass_anon
            );
            if self.stream_source == "Restricted" {
                // Metadata-only restricted watch lacks description/duration/captions/chapters/storyboard.
                // Do a full Watch load while preserving access_notice so the checking card stays visible.
                self.watch_loading = true;
                self.watch_loading_since = Some(Instant::now());
                self.stream_recovering = None;
                self.stream_recovering_since = None;
                let _ = self.backend.tx.send(Request::Watch {
                    video_id: w.id.clone(),
                    quality: self.preferred_quality,
                    sync_history: !self.incognito_mode,
                });
                self.toast(i18n::t("watch.player.checking_access"));
                return;
            }
            let _ = self.backend.tx.send(Request::RecoverStream {
                video_id: w.id.clone(),
                quality: self.preferred_quality,
                preferred_height,
                preferred_audio_id,
                resume_secs,
                bypass_anon,
                ios_vod_denied: false,
            });
            self.toast(i18n::t("watch.player.reloading_stream"));
        } else if let Some(vid_id) = self.active_watch_id.clone() {
            if !vid_id.starts_with("local:") {
                let retry_link_start = self.link_start;
                self.open_video_id(&vid_id);
                self.link_start = retry_link_start;
                self.toast(i18n::t("playback.reloading_video"));
            }
        }
    }

    pub(super) fn sleep_timer_remaining_label(&self) -> Option<String> {
        match self.sleep_timer {
            SleepTimer::Off => None,
            SleepTimer::EndOfVideo => Some(i18n::t("watch.popovers.sleep_end_video").to_owned()),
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
        self.trigger_hud(HudIcon::Pause, i18n::t("playback.sleep_hud"));
    }

    pub(super) fn hide_to_tray(&mut self, ctx: &egui::Context) {
        self.hidden_to_tray = true;
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
    }

    pub(super) fn restore_from_tray(&mut self, ctx: &egui::Context) {
        let was_hidden = self.hidden_to_tray;
        let was_minimized = self.was_minimized;
        self.hidden_to_tray = false;
        self.was_minimized = false;
        if was_hidden {
            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        }
        if was_minimized {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        }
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
        let seed_title = seed_video.as_ref().map(|v| v.title.clone());
        let seed_thumb = seed_video
            .as_ref()
            .filter(|v| !v.thumbnail_url.is_empty())
            .map(|v| v.thumbnail_url.clone());
        let seed_owner = seed_video
            .as_ref()
            .map(|v| v.channel.clone())
            .unwrap_or_default();
        let seed_owner_id = seed_video.as_ref().and_then(|v| v.channel_id.clone());
        self.active_playing_playlist_id = Some(mix_id.clone());
        self.record_playlist_history(crate::model::PlaylistHistoryEntry {
            browse_id: mix_id.clone(),
            title: title.clone(),
            owner_name: seed_owner,
            owner_channel_id: seed_owner_id,
            thumbnail_url: seed_thumb,
            video_count_text: String::new(),
            last_video_id: seed_id.clone(),
            last_video_title: seed_title,
            last_played_unix: crate::ui::unix_now_secs() as u64,
            is_mix: true,
        });
        if let Some(seed) = seed_video {
            self.opening_from_playlist = true;
            self.open_video(seed);
            self.right_tab = RightTab::Queue;
        } else {
            self.toast(i18n::tf("playback.loading_title", &[("title", &title)]));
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

    fn current_watch_as_queue_item(&self) -> Option<VideoItem> {
        // A quick Back after Next can arrive before the new watch data.
        if let Some(id) = self.active_watch_id.as_deref() {
            if self.watch.as_ref().is_none_or(|w| w.id != id) {
                if !self.incognito_mode && !self.history_paused {
                    if let Some(item) = self.history.iter().find(|v| v.id == id) {
                        return Some(item.clone());
                    }
                }
                return Some(VideoItem {
                    id: id.to_owned(),
                    title: id.to_owned(),
                    ..Default::default()
                });
            }
        }
        let w = self.watch.as_ref()?;
        let dur_text = if self.playback.duration > 1.0 {
            format_duration(self.playback.duration)
        } else {
            String::new()
        };
        let thumb_url = if !w.id.starts_with("local:") {
            format!("https://i.ytimg.com/vi/{}/mqdefault.jpg", w.id)
        } else {
            String::new()
        };
        Some(VideoItem {
            id: w.id.clone(),
            title: w.title.clone(),
            channel: w.channel.clone(),
            channel_id: w.channel_id.clone(),
            channel_avatar_url: w.channel_avatar_url.clone(),
            duration_text: dur_text,
            thumbnail_url: thumb_url,
            is_live: w.is_live,
            ..Default::default()
        })
    }

    pub(super) fn advance_queue_at(&mut self, idx: usize) -> Option<VideoItem> {
        let cur = self.current_watch_as_queue_item();
        let next = advance_queue_in_place_with_overflow(
            &mut self.queue_repeat_overflow,
            &mut self.queue_history,
            &mut self.queue,
            cur,
            idx,
        )?;
        self.persist_queue();
        if self.active_playing_playlist_id.is_some() {
            self.opening_from_playlist = true;
            self.update_active_playlist_last_video(&next);
        }
        Some(next)
    }

    pub(super) fn play_from_queue_history(&mut self, hist_idx: usize) {
        let current = self.current_watch_as_queue_item();
        let Some(target) = rewind_queue_in_place(
            &mut self.queue_history,
            &mut self.queue,
            current,
            hist_idx,
        ) else {
            return;
        };
        self.queue_repeat_overflow.retain(|x| x.id != target.id);
        self.persist_queue();
        if self.active_playing_playlist_id.is_some() {
            self.opening_from_playlist = true;
            self.update_active_playlist_last_video(&target);
        }
        self.open_video(target);
    }

    // Recommendations continue an active queue or playlist timeline without creating a queue from standalone playback.
    pub(super) fn remember_before_recommendation(&mut self, next: &VideoItem) {
        let current = self.current_watch_as_queue_item();
        record_recommendation_if_in_queue(
            &mut self.queue_history,
            &self.queue,
            self.active_playing_playlist_id.is_some(),
            current,
            &next.id,
        );
    }

    pub(super) fn play_next_video(&mut self) {
        if let Some(next) = self.advance_queue_at(0) {
            self.maybe_refill_mix_queue();
            self.open_video(next);
        } else if self.repeat_mode == RepeatMode::All
            && (!self.queue_history.is_empty() || !self.queue_repeat_overflow.is_empty())
        {
            let cur = self.current_watch_as_queue_item();
            let seed = self.queue_shuffle_seed();
            if let Some(next) = wrap_queue_for_repeat(
                &mut self.queue_repeat_overflow,
                &mut self.queue_history,
                &mut self.queue,
                cur,
                self.queue_shuffle,
                seed,
            ) {
                self.persist_queue();
                if self.active_playing_playlist_id.is_some() {
                    self.opening_from_playlist = true;
                    self.update_active_playlist_last_video(&next);
                }
                self.force_start_from_zero = true;
                self.open_video(next);
            }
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
            self.remember_before_recommendation(&next);
            self.open_video(next);
        }
    }

    pub(super) fn play_previous_video(&mut self) {
        if let Some(idx) = self.queue_history.len().checked_sub(1) {
            self.play_from_queue_history(idx);
            return;
        }
        if self.playback.time_pos > 5.0 || self.history.len() < 2 {
            if let Some(m) = &self.mpv {
                m.seek_abs(0.0);
                self.trigger_hud(HudIcon::SeekBack, i18n::t("playback.restart_hud"));
            }
        } else {
            let prev = self.history[1].clone();
            self.open_video(prev);
        }
    }

    // Called while the queue's own slot is swapped in, before restoring the foreground.
    pub(super) fn advance_background_queue(&mut self) -> bool {
        if self.repeat_mode == RepeatMode::One || !self.queue_at_end() {
            return false;
        }
        // The on-disk queue and hover preview belong to the foreground tab.
        let current = self.current_watch_as_queue_item();
        let seed = self.queue_shuffle_seed();
        let next = advance_queue_in_place_with_overflow(
            &mut self.queue_repeat_overflow,
            &mut self.queue_history,
            &mut self.queue,
            current.clone(),
            0,
        )
        .or_else(|| {
            (self.repeat_mode == RepeatMode::All).then(|| {
                wrap_queue_for_repeat(
                    &mut self.queue_repeat_overflow,
                    &mut self.queue_history,
                    &mut self.queue,
                    current,
                    self.queue_shuffle,
                    seed,
                )
            })?
        });
        if let Some(next) = next {
            self.update_active_playlist_last_video(&next);
            self.record_history(next.clone());
            self.pending_resume = None;
            self.force_start_from_zero = true;
            self.load_watch_in_slot(&next.id);
            return true;
        }
        false
    }

    fn queue_at_end(&self) -> bool {
        let can_advance = !self.queue.is_empty()
            || (self.repeat_mode == RepeatMode::All
                && (!self.queue_history.is_empty() || !self.queue_repeat_overflow.is_empty()));
        queue_eof_ready(
            &self.playback,
            self.watch.as_ref().is_none_or(|w| w.is_live),
            self.watch_loading || self.stream_recovering.is_some(),
            can_advance,
        )
    }

    pub(super) fn play_queued_at_eof(&mut self) -> bool {
        if !self.queue_at_end() {
            return false;
        }
        self.force_start_from_zero = true;
        self.play_next_video();
        true
    }

    pub(super) fn toggle_play_pause(&mut self) {
        if self.play_queued_at_eof() {
            return;
        }
        if self.mpv.is_none() && self.hibernated_pos.is_some() {
            if self.wake_hibernated_active_tab() {
                self.trigger_hud(HudIcon::Play, i18n::t("playback.playing"));
            }
            return;
        }
        if let Some(m) = &self.mpv {
            m.toggle_pause();
            self.trigger_hud(
                if self.playback.paused {
                    HudIcon::Play
                } else {
                    HudIcon::Pause
                },
                if self.playback.paused {
                    i18n::t("playback.playing")
                } else {
                    i18n::t("playback.paused")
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
        log::warn!(
            "Triggering stream recovery #{}/2 for {} at {:.1}s (reason={}, bypass_anon={})",
            self.stream_recovery_attempts,
            w.id,
            resume_secs,
            toast_msg,
            bypass_anon
        );
        let _ = self.backend.tx.send(Request::RecoverStream {
            video_id: w.id.clone(),
            quality: self.preferred_quality,
            preferred_height,
            preferred_audio_id,
            resume_secs,
            bypass_anon,
            ios_vod_denied: bypass_anon && !w.is_live && !w.is_members_only
                && self.stream_source == "InnerTube (iOS)",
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
        log::warn!(
            "Stream failed for {:?} at {:.1}s: {}",
            self.active_watch_id,
            prev_pos,
            msg
        );
        let prev_urls = std::mem::replace(&mut self.active_stream_urls, (String::new(), None));
        self.cancel_stream_pair(&prev_urls);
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
            if let Some(orig) = self
                .access_notice
                .as_ref()
                .filter(|n| n.matches_video(self.active_watch_id.as_deref()))
                .map(|n| n.message().to_owned())
            {
                self.last_error = Some(orig);
            } else {
                self.fail_active_stream(i18n::t("playback.loading_timeout"));
            }
            return;
        }
        let recover_timeout = if self.resolving_ytdlp {
            Duration::from_secs(48)
        } else {
            Duration::from_secs(36)
        };
        if self.stream_recovering.is_some()
            && self
                .stream_recovering_since
                .is_some_and(|t| t.elapsed() >= recover_timeout)
        {
            if let Some(orig) = self
                .access_notice
                .as_ref()
                .filter(|n| n.matches_video(self.active_watch_id.as_deref()))
                .map(|n| n.message().to_owned())
            {
                self.stream_recovering = None;
                self.stream_recovering_since = None;
                self.resolving_ytdlp = false;
                self.last_error = Some(orig);
            } else {
                self.fail_active_stream(i18n::t("playback.reloading_timeout"));
            }
            return;
        }

        if self.watch.is_none() || self.mpv.is_none() {
            return;
        }
        let was_eof = self.playback.eof;
        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::PollMpvState);
        if let Some(mpv) = &self.mpv {
            self.playback = mpv.poll_state();
            if let Some(dvr) = self.active_live_dvr.as_mut() {
                let state = &self.playback;
                if state.idle || state.eof || state.seeking || state.paused {
                    dvr.cache_pause = None;
                } else if state.buffering && dvr.cache_pause.is_none() {
                    dvr.cache_pause = Some((Instant::now(), state.dropped_frames));
                    log::info!(
                        "Live DVR buffering sid={} vid={} bg={} cache={:.2}s speed={}B/s dropped={} since_load_ms={}",
                        dvr.session_id, self.active_watch_id.as_deref().unwrap_or("-"), is_bg_tab,
                        state.cache_duration, state.cache_speed_bps, state.dropped_frames,
                        dvr.seek_load_at.elapsed().as_millis()
                    );
                } else if !state.buffering {
                    if let Some((since, dropped)) = dvr.cache_pause.take() {
                        log::info!(
                            "Live DVR resumed sid={} wait_ms={} cache={:.2}s dropped_delta={}",
                            dvr.session_id, since.elapsed().as_millis(), state.cache_duration,
                            state.dropped_frames.saturating_sub(dropped).max(0)
                        );
                    }
                }
                if !self.playback.idle && self.playback.time_pos > 0.01 {
                    match dvr.anchor_mpv_pos {
                        None => {
                            dvr.anchor_mpv_pos = Some(self.playback.time_pos);
                        }
                        Some(anchor)
                            if (self.playback.time_pos - anchor).abs() > 60.0
                                && dvr.seek_load_at.elapsed() < Duration::from_secs(5) =>
                        {
                            // First real raw `tfdt` timestamp arrived after an initial placeholder.
                            dvr.anchor_mpv_pos = Some(self.playback.time_pos);
                        }
                        Some(_) => {}
                    }
                }
            }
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
        let recent_seek = self
            .mpv
            .as_ref()
            .is_some_and(|m| m.recently_seeked(Duration::from_secs(3)));
        let dvr_just_loaded = self
            .active_live_dvr
            .as_ref()
            .is_some_and(|d| d.seek_load_at.elapsed() < Duration::from_secs(5));
        let live_eof_drop = is_live
            && self.playback.eof
            && !was_eof
            && !self.playback.paused
            && !recent_seek
            && !dvr_just_loaded
            && self.live_rejoin_attempts < 3;

        if !self.watch_loading
            && is_remote_watch
            && self.stream_recovering.is_none()
            && !self.is_stream_error_active()
            && ((!self.playback.paused && proxy_failed) || start_stalled || mid_eof_drop || live_eof_drop)
        {
            if self.active_live_dvr.is_some()
                && (proxy_403 || start_stalled)
            {
                log::warn!(
                    "Live DVR triggering HLS fallback: proxy_403={proxy_403} start_stalled={start_stalled} idle={} vh={} dur={:.1} pos={:.1}",
                    self.playback.idle,
                    self.playback.video_h,
                    self.playback.duration,
                    self.playback.time_pos
                );
                if self.fallback_live_dvr_to_hls() {
                    return;
                }
            }
            if live_eof_drop {
                self.live_rejoin_attempts += 1;
                self.stream_recovery_attempts = 0;
                self.trigger_stream_recovery(i18n::t("playback.live_rejoining"), false);
                return;
            }
            let bypass_anon = proxy_403
                && !self.used_ytdlp
                && !self.stream_source.contains("WEB")
                && !self.stream_source.contains("TVHTML5");
            if !self.trigger_stream_recovery(i18n::t("playback.stream_refreshing"), bypass_anon) {
                log::warn!(
                    "stream failed: proxy_403={proxy_403} proxy_failed={proxy_failed} start_stalled={start_stalled} mid_eof={mid_eof_drop} idle={} vh={} dur={:.1} pos={:.1} src={}",
                    self.playback.idle,
                    self.playback.video_h,
                    self.playback.duration,
                    self.playback.time_pos,
                    self.stream_source
                );
                let msg = if proxy_403 {
                    i18n::t("playback.err_403")
                } else if start_stalled {
                    i18n::t("playback.err_start_timeout")
                } else {
                    i18n::t("playback.err_conn_interrupted")
                };
                self.fail_active_stream(msg);
            }
            return;
        }

        // Prevent infinite buffering: track continuous stalls for both VOD and Live streams.
        if !self.watch_loading
            && is_remote_watch
            && self.stream_recovering.is_none()
            && !self.is_stream_error_active()
            && self.seeking_pos.is_none()
            && !self.playback.paused
            && !self.playback.eof
            && !self.playback.idle
        {
            let stalled_now = self.playback.buffering
                || (!video_disabled && self.playback.video_h == 0);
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
                    let after_network_switch = self
                        .network_switched_at
                        .is_some_and(|t| t.elapsed() < Duration::from_secs(20));
                    if self.network_switched_at.is_some() && !after_network_switch {
                        self.network_switched_at = None;
                    }
                    let hard_limit = if after_network_switch {
                        Duration::from_millis(2000)
                    } else if abr_exhausted {
                        Duration::from_secs(9)
                    } else {
                        Duration::from_secs(14)
                    };
                    if stalled_for >= hard_limit {
                        self.network_switched_at = None;
                        if !self.trigger_stream_recovery(
                            i18n::t("playback.buffering_refresh"),
                            false,
                        )
                        {
                            self.fail_active_stream(i18n::t("playback.buffering_stalled"));
                        }
                        return;
                    }
                }
            } else {
                self.stall_since = None;
                self.stall_last_pos = self.playback.time_pos;
                // After steady playback resumes, restore auto-recovery budget for long videos.
                if (video_disabled || self.playback.video_h > 0)
                    && !self.playback.buffering
                    && !self.playback.idle
                {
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
        self.poll_adaptive_quality(is_remote_watch, is_live, is_bg_tab);
        // Background tabs aren't rendered to GL, so their `presented_frames` counter stays flat
        // while video decoding continues; never misclassify them as a frozen GPU decoder.
        if is_bg_tab || self.playback.native_window {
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
            || self.is_stream_error_active()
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
            self.fail_active_stream(i18n::t("playback.decoder_stalled"));
            return;
        }

        self.hwdec_fallback_tried = true;
        let (v_url, a_url) = self.active_stream_urls.clone();
        let pos = self.playback.time_pos.max(0.0);
        if !v_url.is_empty() {
            if let Some(m) = &self.mpv {
                log::warn!("Decoder watchdog switching to software after {:.1}s without presented frames (audio advanced {:.1}s)", elapsed.as_secs_f64(), advanced);
                m.set_hwdec(HwdecMode::Software);
                m.load_stream(&v_url, a_url.as_deref(), Some(pos));
                m.set_speed(self.speed);
                m.set_ab_loop(self.ab_loop_a, self.ab_loop_b);
                m.set_loop_file(self.effective_loop_file(m.is_short()));
            }
            self.apply_active_subtitles();
            self.watch_started_at = Some(Instant::now());
            self.toast(i18n::t("playback.gpu_freeze_sw"));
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

    pub(super) fn poll_adaptive_quality(
        &mut self,
        is_remote_watch: bool,
        is_live: bool,
        is_bg_tab: bool,
    ) {
        const PROLONGED_BUFFER_WAIT: Duration = Duration::from_millis(5500);
        const ABR_SWITCH_COOLDOWN: Duration = Duration::from_secs(6);
        const UPGRADE_STABLE_WAIT: Duration = Duration::from_secs(10);
        const UPGRADE_COOLDOWN: Duration = Duration::from_secs(12);

        if self.watch_loading
            || !is_remote_watch
            || is_live
            || self.stream_recovering.is_some()
            || self.is_stream_error_active()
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

        let video_disabled = self.audio_only_mode || is_bg_tab;
        let is_stalled_buffering = self.playback.buffering
            || (!video_disabled && self.watch.is_some() && self.playback.video_h == 0);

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
                    i18n::tf("playback.buf_switch_quality", &[("label", &label)])
                } else {
                    i18n::tf("playback.buf_auto_lower", &[("label", &label)])
                };
                self.toast(msg);
            }
            AbrFallbackAction::SwitchHlsAuto => {
                self.abr_downgraded = true;
                self.switch_quality_auto_inner(false, false);
                self.toast(i18n::t("playback.buf_auto"));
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
            self.toast(i18n::tf(
                "playback.fast_net_restore",
                &[("mbps", &format!("{mbps:.0}")), ("label", &label)],
            ));
        } else {
            self.toast(i18n::tf("playback.net_restore", &[("label", &label)]));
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

    fn sync_active_slot_history_cursor(&mut self, was_eof: bool) {
        if self.watch_loading {
            return;
        }
        let Some((vid, is_live, w_dur)) = self
            .watch
            .as_ref()
            .map(|w| (w.id.clone(), w.is_live, w.duration_secs))
        else {
            return;
        };
        if is_live || vid.starts_with("local:") {
            return;
        }
        let eof_reached_now = self.playback.eof && !was_eof;
        if eof_reached_now {
            let final_pos = self.playback.duration.max(self.playback.time_pos).max(w_dur);
            self.backend.cursor.mark_completed(&vid, final_pos);
        } else {
            self.backend
                .cursor
                .update_video(&vid, self.playback.time_pos, self.playback.paused);
            if !self.playback.paused
                && !self.playback.eof
                && self.signed_in
                && self.sync_history
                && !self.history_paused
                && !self.incognito_mode
                && !self.backend.cursor.is_tracking(&vid)
                && self
                    .history_sync_requested
                    .get(&vid)
                    .is_none_or(|t| t.elapsed() >= Duration::from_secs(30))
            {
                self.history_sync_requested.insert(vid.clone(), Instant::now());
                let _ = self
                    .backend
                    .tx
                    .send(Request::StartHistorySync { video_id: vid });
            }
        }
    }

    fn waiting_room_video_id(&self) -> Option<&str> {
        let watch = self.watch.as_ref()?;
        let id = watch.id.as_str();
        (watch.upcoming_waiting_message.is_some()
            && self.active_watch_id.as_deref() == Some(id)
            && !id.is_empty()
            && !id.starts_with("local:"))
        .then_some(id)
    }

    pub(super) fn check_waiting_room(&mut self) -> bool {
        if self.watch_loading {
            return false;
        }
        let Some(video_id) = self.waiting_room_video_id().map(str::to_owned) else {
            return false;
        };
        self.watch_started_at = Some(Instant::now());
        self.backend
            .tx
            .send(Request::Watch {
                video_id,
                quality: self.preferred_quality,
                sync_history: false,
            })
            .is_ok()
    }

    fn poll_waiting_room(&mut self, ctx: &egui::Context) {
        if self.page != Page::Watch || self.watch_loading || self.waiting_room_video_id().is_none() {
            return;
        }
        let elapsed = self.watch_started_at.map(|last_check| last_check.elapsed());
        let delay = waiting_room_retry_in(elapsed);
        if delay.is_zero() {
            self.check_waiting_room();
            // Keep the timer alive even if a request is coalesced or no reply wakes the UI.
            ctx.request_repaint_after(WAITING_ROOM_RETRY_INTERVAL);
        } else {
            ctx.request_repaint_after(delay);
        }
    }

    pub(super) fn poll_playback_and_sponsorblock(&mut self, ctx: &egui::Context) {
        #[cfg(windows)]
        if !self.watch_loading && self.watch.is_some()
            && self.mpv.as_ref().is_some_and(|m| m.shared_failed())
        {
            // Remote reload recreates the player. Local reload normally reuses it.
            if self.watch.as_ref().is_some_and(|w| w.id.starts_with("local:")) {
                let pos = self.playback.time_pos;
                let paused = self.playback.paused;
                let old = self.mpv.take();
                self.retire_mpv(old);
                if !self.ensure_active_mpv(false) {
                    return;
                }
                self.playback.time_pos = pos;
                self.playback.paused = paused;
            }
            self.reload_active_stream();
            return;
        }
        self.poll_waiting_room(ctx);
        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::PollSleepTimer);
        match self.sleep_timer {
            SleepTimer::Until(deadline) => {
                let now = Instant::now();
                if now >= deadline {
                    self.pause_all_for_sleep(i18n::t("playback.sleep_ended_paused"));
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
                let elapsed = left_at.elapsed();
                if elapsed >= Duration::from_secs(1) {
                    self.cancel_stream_pair(&self.shorts_slot.active_stream_urls);
                    self.shorts_slot.active_stream_urls = (String::new(), None);
                    self.cancel_orphaned_proxy_sessions();
                    self.backend.clear_hls_preload();
                    let old_mpv = self.shorts_slot.mpv.take();
                    self.retire_mpv(old_mpv);
                    self.shorts_slot.watch = None;
                    self.shorts_slot.active_watch_id = None;
                    self.shorts_slot.watch_loading = false;
                    self.shorts_slot.playback = PlaybackState::default();
                    self.shorts_slot.comments.clear();
                    self.shorts_slot.comment_emotes.clear();
                    self.shorts_slot.transcript.clear();
                    self.shorts_slot.video_ai.reset_for_new_video();
                    self.shorts_slot.related_base.clear();
                    self.shorts_slot.sponsor_segments.clear();
                    self.shorts_slot.sponsor_unskipped.clear();
                    self.shorts_slot.autocut.reset_for_new_video();
                    self.shorts_left_at = None;
                } else {
                    self.egui_ctx.request_repaint_after(
                        Duration::from_secs(1).saturating_sub(elapsed)
                            + Duration::from_millis(50),
                    );
                }
            }
        } else {
            self.shorts_left_at = None;
        }
        if self.shorts_slot.watch.is_some() && self.shorts_slot.mpv.is_some() {
            let mut slot = Box::new(PlayerSlot::new(1.0));
            std::mem::swap(&mut self.shorts_slot, &mut slot);
            self.swap_active_with(&mut slot);
            let short_was_eof = self.playback.eof;
            self.poll_active_stream_health(false);
            self.sync_active_slot_history_cursor(short_was_eof);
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
        let bg_poll_due = sync_resume_due
            || self
                .last_bg_poll_at
                .is_none_or(|t| t.elapsed() >= Duration::from_millis(200));
        if bg_poll_due {
            self.last_bg_poll_at = Some(Instant::now());
            let bg_count = self.bg_player_tabs.len();
            let mut any_bg_playing = false;
            let mut any_bg_ao_dead = false;
            for idx in 0..bg_count {
                let mut bg = self.bg_player_tabs.remove(idx);
                if bg.watch.is_some() && (bg.mpv.is_some() || bg.watch_loading || bg.stream_recovering.is_some()) {
                    self.swap_active_with(&mut bg);
                    let bg_was_eof = self.playback.eof;
                    self.poll_active_stream_health(true);
                    if self.mpv.is_some() {
                        self.sync_active_slot_history_cursor(bg_was_eof);
                        if self.playback.paused {
                            self.paused_since.get_or_insert_with(Instant::now);
                        } else {
                            self.paused_since = None;
                            any_bg_playing = true;
                            if cfg!(windows)
                                && !self.watch_loading
                                && !self.playback.idle
                                && self.playback.current_ao == "null"
                            {
                                any_bg_ao_dead = true;
                            }
                        }
                        if sync_resume_due {
                            self.update_resume_from_active();
                        }
                        if self.repeat_mode != RepeatMode::One
                            && background_autoplay_due(
                                bg_was_eof,
                                self.playback.eof,
                                self.autoplay_next
                                    || (self.repeat_mode == RepeatMode::All
                                        && self.has_any_queue_items()),
                                self.sleep_timer == SleepTimer::EndOfVideo,
                                self.watch_started_at.map(|t| t.elapsed()),
                            )
                        {
                            self.advance_background_queue();
                        }
                    }
                    self.swap_active_with(&mut bg);
                }
                self.bg_player_tabs.insert(idx, bg);
            }
            if any_bg_ao_dead
                && self.audio_reload_pending_at.is_none()
                && self
                    .last_ao_recovery_at
                    .is_none_or(|t| t.elapsed() >= Duration::from_secs(3))
            {
                self.last_ao_recovery_at = Some(Instant::now());
                self.audio_reload_pending_at = Some(Instant::now() + Duration::from_millis(250));
            }
            if any_bg_playing {
                ctx.request_repaint_after(Duration::from_millis(400));
            }
            self.hibernate_idle_bg_tabs();
            self.sync_background_tab_video_decoders();
        }

        if self.watch.is_none() || self.mpv.is_none() {
            if self.watch_loading || self.stream_recovering.is_some() {
                self.poll_active_stream_health(false);
            }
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
        if self.playback.paused {
            self.paused_since.get_or_insert_with(Instant::now);
        } else {
            self.paused_since = None;
        }
        let eof_reached_now = self.playback.eof && !was_eof;
        if !self.watch_loading {
            crate::diag::set_ui_subphase(crate::diag::UiSubPhase::PollFlushDisk);
            self.sync_active_slot_history_cursor(was_eof);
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
        if !self.fullscreen
            && (self.page == Page::Watch || (self.page == Page::Shorts && !self.shorts_grid_view))
        {
            self.maybe_check_dropboard(false);
        }

        if self.is_live_chat_visible() {
            if let Some(w) = &self.watch {
                if self.live_chat_is_replay {
                    let pos = self.playback.time_pos.max(0.0);
                    let pos_ms = (pos * 1000.0) as u64;
                    let seek_settled = self.seeking_pos.is_none() && self.watch_started_at.is_some();
                    let jumped =
                        seek_settled && (pos - self.live_chat_last_replay_pos).abs() > 8.0;
                    if jumped {
                        if let Some(init_tok) = self.live_chat_replay_initial_token.clone() {
                            self.live_chat.clear();
                            self.live_chat_replay_pending.clear();
                            self.live_chat_token = Some(init_tok.clone());
                            self.live_chat_last_replay_pos = pos;
                            self.live_chat_generation = self.live_chat_generation.wrapping_add(1);
                            self.live_chat_in_flight = true;
                            self.live_chat_next_poll =
                                Some(Instant::now() + Duration::from_secs(10));
                            let _ = self.backend.tx.send(Request::LoadLiveChat {
                                video_id: w.id.clone(),
                                continuation: init_tok,
                                replay_offset_ms: Some(pos_ms),
                                generation: self.live_chat_generation,
                            });
                        }
                    } else if seek_settled {
                        self.live_chat_last_replay_pos = pos;
                        if !self.playback.paused {
                            drain_due_replay_messages(
                                &mut self.live_chat,
                                &mut self.live_chat_replay_pending,
                                pos_ms,
                                500,
                            );
                            let furthest_pending_ms = self
                                .live_chat_replay_pending
                                .iter()
                                .filter_map(|m| m.offset_ms)
                                .max();
                            let buffer_low = furthest_pending_ms
                                .is_none_or(|max_ms| pos_ms.saturating_add(8_000) >= max_ms);
                            if let (Some(tok), Some(due)) =
                                (&self.live_chat_token, self.live_chat_next_poll)
                            {
                                let now = Instant::now();
                                let can_send =
                                    (!self.live_chat_in_flight && buffer_low && now >= due)
                                        || (self.live_chat_in_flight && now >= due);
                                if can_send {
                                    self.live_chat_in_flight = true;
                                    self.live_chat_next_poll =
                                        Some(now + Duration::from_secs(10));
                                    let _ = self.backend.tx.send(Request::LoadLiveChat {
                                        video_id: w.id.clone(),
                                        continuation: tok.clone(),
                                        replay_offset_ms: Some(pos_ms),
                                        generation: self.live_chat_generation,
                                    });
                                } else {
                                    let wake_ms = if !self.live_chat_replay_pending.is_empty() {
                                        500
                                    } else {
                                        1000
                                    };
                                    ctx.request_repaint_after(Duration::from_millis(wake_ms));
                                }
                            } else if !self.live_chat_replay_pending.is_empty() {
                                ctx.request_repaint_after(Duration::from_millis(500));
                            }
                        }
                    }
                } else if let (Some(tok), Some(due)) =
                    (&self.live_chat_token, self.live_chat_next_poll)
                {
                    if Instant::now() >= due {
                        self.live_chat_in_flight = true;
                        self.live_chat_next_poll =
                            Some(Instant::now() + Duration::from_millis(1800));
                        let _ = self.backend.tx.send(Request::LoadLiveChat {
                            video_id: w.id.clone(),
                            continuation: tok.clone(),
                            replay_offset_ms: None,
                            generation: self.live_chat_generation,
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
            && self
                .last_ao_recovery_at
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(3))
        {
            self.last_ao_recovery_at = Some(Instant::now());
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
            self.pause_all_for_sleep(i18n::t("playback.sleep_end_video_paused"));
            true
        } else {
            false
        };
        let repeat_all_active =
            self.repeat_mode == RepeatMode::All && self.has_any_queue_items();
        if !sleep_eof_triggered
            && !is_live
            && self.repeat_mode != RepeatMode::One
            && (self.autoplay_next || repeat_all_active)
            && self.playback.eof
            && !was_eof
            && self.playback.duration > 1.0
            && self
                .watch_started_at
                .is_some_and(|t| t.elapsed() >= Duration::from_secs(2))
        {
            let next_opt = if let Some(next) = self.advance_queue_at(0) {
                Some(next)
            } else if repeat_all_active {
                let cur = self.current_watch_as_queue_item();
                let seed = self.queue_shuffle_seed();
                let wrapped = wrap_queue_for_repeat(
                    &mut self.queue_repeat_overflow,
                    &mut self.queue_history,
                    &mut self.queue,
                    cur,
                    self.queue_shuffle,
                    seed,
                );
                if let Some(ref next) = wrapped {
                    self.persist_queue();
                    if self.active_playing_playlist_id.is_some() {
                        self.opening_from_playlist = true;
                        self.update_active_playlist_last_video(next);
                    }
                }
                wrapped
            } else if self.autoplay_next {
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
                if let Some(next) = &picked {
                    self.remember_before_recommendation(next);
                }
                picked
            } else {
                None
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
            let cat = seg.category.short_label();
            let msg = if from_auto {
                i18n::tf("watch.player.sb_skipped", &[("cat", cat)])
            } else {
                i18n::tf("playback.sb_jumped_past", &[("cat", cat)])
            };
            self.toast(msg);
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
        self.toast(i18n::tf(
            "playback.sb_unskipped",
            &[("cat", skip.category.short_label())],
        ));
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

/// Clamps a live-stream seekbar target away from both the unbuffered live tip
/// and the sliding-window start boundary (`0.0`) so FFmpeg's HLS demuxer does
/// not land on a just-evicted segment and trigger an EOF reload back to Live.
pub(super) fn clamp_live_seekbar_target(target: f64, dur: f64) -> f64 {
    if dur > 14.0 {
        target.clamp(4.0, dur - 10.0)
    } else if dur > 10.0 {
        target.clamp(0.0, dur - 10.0)
    } else {
        target.max(0.0)
    }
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

/// Advances the Desktop queue to `queue[idx]` without moving the chosen item upward:
/// `current` and any skipped items (`queue[0..idx]`) are appended to `history` in order,
/// while items after `idx` stay at the front of `queue` so playback continues downward.
fn background_autoplay_due(
    was_eof: bool,
    eof: bool,
    autoplay: bool,
    sleep_at_end: bool,
    elapsed: Option<Duration>,
) -> bool {
    eof && !was_eof && autoplay && !sleep_at_end
        && elapsed.is_some_and(|t| t >= Duration::from_secs(2))
}

fn should_loop_file(
    is_shorts: bool,
    is_live: bool,
    sleep_at_end: bool,
    repeat_mode: RepeatMode,
    has_queue: bool,
) -> bool {
    if is_shorts {
        return true;
    }
    if is_live || sleep_at_end {
        return false;
    }
    repeat_mode == RepeatMode::One || (repeat_mode == RepeatMode::All && !has_queue)
}

fn queue_eof_ready(state: &PlaybackState, live: bool, busy: bool, queued: bool) -> bool {
    queued && !live && !busy && state.eof && state.duration > 1.0
}

fn wrap_queue_for_repeat(
    overflow: &mut Vec<VideoItem>,
    history: &mut Vec<VideoItem>,
    queue: &mut Vec<VideoItem>,
    current: Option<VideoItem>,
    shuffle: bool,
    seed: u64,
) -> Option<VideoItem> {
    if !queue.is_empty() || (overflow.is_empty() && history.is_empty()) {
        return None;
    }
    let mut items = Vec::with_capacity(overflow.len() + history.len() + usize::from(current.is_some()));
    for item in overflow.drain(..).chain(history.drain(..)).chain(current) {
        if !items.iter().any(|x: &VideoItem| x.id == item.id) {
            items.push(item);
        }
    }
    if shuffle && items.len() > 1 {
        shuffle_vec(&mut items, seed);
    }
    let next = items.remove(0);
    *queue = items;
    Some(next)
}

fn rewind_queue_in_place(
    history: &mut Vec<VideoItem>,
    queue: &mut Vec<VideoItem>,
    current: Option<VideoItem>,
    idx: usize,
) -> Option<VideoItem> {
    if idx >= history.len() {
        return None;
    }
    let mut tail = history.split_off(idx);
    let target = tail.remove(0);
    history.retain(|v| v.id != target.id);
    queue.retain(|v| v.id != target.id);
    for item in tail.into_iter().chain(current).rev() {
        if item.id != target.id {
            queue.retain(|v| v.id != item.id);
            queue.insert(0, item);
        }
    }
    Some(target)
}

fn advance_queue_in_place_with_overflow(
    overflow: &mut Vec<VideoItem>,
    history: &mut Vec<VideoItem>,
    queue: &mut Vec<VideoItem>,
    current: Option<VideoItem>,
    idx: usize,
) -> Option<VideoItem> {
    if idx >= queue.len() {
        return None;
    }
    let next = queue.remove(idx);
    record_queue_transition_with_overflow(
        overflow,
        history,
        current.into_iter().chain(queue.drain(..idx)),
        &next.id,
    );
    Some(next)
}

#[cfg(test)]
fn advance_queue_in_place(
    history: &mut Vec<VideoItem>,
    queue: &mut Vec<VideoItem>,
    current: Option<VideoItem>,
    idx: usize,
) -> Option<VideoItem> {
    let mut overflow = Vec::new();
    advance_queue_in_place_with_overflow(&mut overflow, history, queue, current, idx)
}

fn record_queue_transition_with_overflow(
    overflow: &mut Vec<VideoItem>,
    history: &mut Vec<VideoItem>,
    previous: impl IntoIterator<Item = VideoItem>,
    next_id: &str,
) {
    for item in previous {
        overflow.retain(|x| x.id != item.id);
        history.retain(|x| x.id != item.id);
        history.push(item);
    }
    overflow.retain(|x| x.id != next_id);
    history.retain(|x| x.id != next_id);
    if history.len() > 40 {
        overflow.extend(history.drain(..history.len() - 40));
    }
}

fn record_queue_transition(
    history: &mut Vec<VideoItem>,
    previous: impl IntoIterator<Item = VideoItem>,
    next_id: &str,
) {
    let mut overflow = Vec::new();
    record_queue_transition_with_overflow(&mut overflow, history, previous, next_id);
}

fn record_recommendation_if_in_queue(
    history: &mut Vec<VideoItem>,
    queue: &[VideoItem],
    in_playlist: bool,
    current: Option<VideoItem>,
    next_id: &str,
) {
    if queue.is_empty() && history.is_empty() && !in_playlist {
        return;
    }
    record_queue_transition(history, current, next_id);
}

#[cfg(test)]
mod queue_tests {
    use super::{
        RepeatMode, advance_queue_in_place, advance_queue_in_place_with_overflow,
        background_autoplay_due, queue_eof_ready, record_queue_transition,
        record_recommendation_if_in_queue, rewind_queue_in_place, should_loop_file,
        wrap_queue_for_repeat,
    };
    use std::time::Duration;
    use crate::model::VideoItem;
    use crate::mpv::PlaybackState;

    #[test]
    fn repeat_mode_cycles_with_and_without_queue() {
        assert_eq!(RepeatMode::Off.next(true), RepeatMode::All);
        assert_eq!(RepeatMode::All.next(true), RepeatMode::One);
        assert_eq!(RepeatMode::One.next(true), RepeatMode::Off);
        assert_eq!(RepeatMode::Off.next(false), RepeatMode::One);
        assert_eq!(RepeatMode::One.next(false), RepeatMode::Off);
        assert_eq!(RepeatMode::All.next(false), RepeatMode::Off);
    }

    #[test]
    fn loop_file_policy_respects_live_shorts_and_sleep_timer() {
        assert!(should_loop_file(true, true, true, RepeatMode::Off, false));
        assert!(!should_loop_file(false, true, false, RepeatMode::One, false));
        assert!(!should_loop_file(false, false, true, RepeatMode::One, false));
        assert!(should_loop_file(false, false, false, RepeatMode::One, true));
        assert!(!should_loop_file(false, false, false, RepeatMode::All, true));
        assert!(should_loop_file(false, false, false, RepeatMode::All, false));
        assert!(!should_loop_file(false, false, false, RepeatMode::Off, false));
    }

    #[test]
    fn wrap_queue_restarts_from_history_and_optionally_shuffles() {
        let mut overflow = Vec::new();
        let mut history = vec![vid("A"), vid("B")];
        let mut queue = Vec::new();
        let next = wrap_queue_for_repeat(
            &mut overflow,
            &mut history,
            &mut queue,
            Some(vid("C")),
            false,
            42,
        )
        .unwrap();
        assert_eq!(next.id, "A");
        assert!(overflow.is_empty());
        assert!(history.is_empty());
        assert_eq!(queue.iter().map(|v| v.id.as_str()).collect::<Vec<_>>(), vec!["B", "C"]);

        // Non-empty queue or empty history/overflow must not wrap.
        assert!(
            wrap_queue_for_repeat(
                &mut Vec::new(),
                &mut vec![vid("A")],
                &mut vec![vid("B")],
                None,
                false,
                1
            )
            .is_none()
        );
        assert!(
            wrap_queue_for_repeat(
                &mut Vec::new(),
                &mut Vec::new(),
                &mut Vec::new(),
                Some(vid("A")),
                false,
                1
            )
            .is_none()
        );

        // Shuffled wrap preserves all unique items and clears history/overflow.
        let mut sh_overflow = Vec::new();
        let mut sh_hist = vec![vid("A"), vid("B"), vid("C"), vid("D")];
        let mut sh_queue = Vec::new();
        let first = wrap_queue_for_repeat(
            &mut sh_overflow,
            &mut sh_hist,
            &mut sh_queue,
            Some(vid("E")),
            true,
            1337,
        )
        .unwrap();
        assert!(sh_overflow.is_empty());
        assert!(sh_hist.is_empty());
        let mut all_ids = vec![first.id];
        all_ids.extend(sh_queue.into_iter().map(|v| v.id));
        all_ids.sort();
        assert_eq!(all_ids, vec!["A", "B", "C", "D", "E"]);
    }

    #[test]
    fn wrap_queue_preserves_full_playlist_beyond_40_history_cap() {
        let mut overflow = Vec::new();
        let mut history = Vec::new();
        let mut queue: Vec<VideoItem> = (2..=45).map(|n| vid(&format!("V{n}"))).collect();
        let mut current = Some(vid("V1"));

        while !queue.is_empty() {
            current = advance_queue_in_place_with_overflow(
                &mut overflow,
                &mut history,
                &mut queue,
                current.take(),
                0,
            );
        }
        assert_eq!(current.as_ref().map(|v| v.id.as_str()), Some("V45"));
        assert!(queue.is_empty());
        assert_eq!(history.len(), 40);
        assert_eq!(overflow.len(), 4);

        let wrapped = wrap_queue_for_repeat(
            &mut overflow,
            &mut history,
            &mut queue,
            current,
            false,
            0,
        )
        .unwrap();
        assert_eq!(wrapped.id, "V1");
        assert!(overflow.is_empty());
        assert!(history.is_empty());
        let expected: Vec<String> = (2..=45).map(|n| format!("V{n}")).collect();
        let actual: Vec<String> = queue.into_iter().map(|v| v.id).collect();
        assert_eq!(actual, expected);
    }

    #[test]
    fn paused_end_can_continue_but_an_ordinary_pause_cannot() {
        let mut state = PlaybackState { paused: true, duration: 120.0, ..Default::default() };
        assert!(!queue_eof_ready(&state, false, false, true));
        state.eof = true;
        assert!(queue_eof_ready(&state, false, false, true));
        assert!(!queue_eof_ready(&state, false, false, false));
        assert!(!queue_eof_ready(&state, false, true, true));
        assert!(!queue_eof_ready(&state, true, false, true));
    }

    #[test]
    fn background_queue_advances_once_and_respects_playback_settings() {
        let elapsed = Some(Duration::from_secs(60));
        assert!(background_autoplay_due(false, true, true, false, elapsed));
        assert!(!background_autoplay_due(true, true, true, false, elapsed));
        assert!(!background_autoplay_due(false, false, true, false, elapsed));
        assert!(!background_autoplay_due(false, true, false, false, elapsed));
        assert!(!background_autoplay_due(false, true, true, true, elapsed));
        assert!(!background_autoplay_due(false, true, true, false, None));
    }

    fn vid(id: &str) -> VideoItem {
        VideoItem {
            id: id.to_owned(),
            ..Default::default()
        }
    }

    fn ids(list: &[VideoItem]) -> Vec<&str> {
        list.iter().map(|v| v.id.as_str()).collect()
    }

    #[test]
    fn recommendations_after_queue_end_keep_back_and_forward_order() {
        let mut history = vec![];
        let mut queue = vec![vid("B")];
        let b = advance_queue_in_place(&mut history, &mut queue, Some(vid("A")), 0);
        assert!(queue.is_empty());
        record_queue_transition(&mut history, b, "C");
        record_queue_transition(&mut history, Some(vid("C")), "D");
        assert_eq!(ids(&history), vec!["A", "B", "C"]);

        let c = rewind_queue_in_place(&mut history, &mut queue, Some(vid("D")), 2);
        let b = rewind_queue_in_place(&mut history, &mut queue, c, 1);
        assert_eq!(b.as_ref().unwrap().id, "B");
        assert_eq!(ids(&history), vec!["A"]);
        assert_eq!(ids(&queue), vec!["C", "D"]);
        let c = advance_queue_in_place(&mut history, &mut queue, b, 0).unwrap();
        assert_eq!(c.id, "C");
        assert_eq!(ids(&history), vec!["A", "B"]);
        assert_eq!(ids(&queue), vec!["D"]);
    }

    #[test]
    fn recommendations_start_history_and_remove_a_repeated_target() {
        let mut history = vec![];
        record_queue_transition(&mut history, Some(vid("A")), "B");
        assert_eq!(ids(&history), vec!["A"]);
        record_queue_transition(&mut history, Some(vid("B")), "A");
        assert_eq!(ids(&history), vec!["B"]);
    }

    #[test]
    fn standalone_recommendation_does_not_create_queue_history() {
        let mut history = vec![];
        let queue = vec![];
        record_recommendation_if_in_queue(&mut history, &queue, false, Some(vid("A")), "B");
        assert!(history.is_empty());

        record_recommendation_if_in_queue(&mut history, &queue, true, Some(vid("A")), "B");
        assert_eq!(ids(&history), vec!["A"]);

        record_recommendation_if_in_queue(&mut history, &queue, false, Some(vid("B")), "C");
        assert_eq!(ids(&history), vec!["A", "B"]);
    }

    #[test]
    fn back_after_last_next_restores_forward_item_without_duplicating_current() {
        let mut history = vec![];
        let mut queue = vec![vid("B")];
        let b = advance_queue_in_place(&mut history, &mut queue, Some(vid("A")), 0);
        assert!(queue.is_empty());
        let a = rewind_queue_in_place(&mut history, &mut queue, b, 0).unwrap();
        assert_eq!(a.id, "A");
        assert!(history.is_empty());
        assert_eq!(ids(&queue), vec!["B"]);
        let b = advance_queue_in_place(&mut history, &mut queue, Some(a), 0).unwrap();
        assert_eq!(b.id, "B");
        assert_eq!(ids(&history), vec!["A"]);
        assert!(queue.is_empty());
    }

    #[test]
    fn rewind_keeps_intermediate_items_and_removes_stale_duplicates() {
        let mut history = vec![vid("A"), vid("B"), vid("C")];
        let mut queue = vec![vid("B"), vid("D"), vid("E")];
        let b = rewind_queue_in_place(&mut history, &mut queue, Some(vid("D")), 1).unwrap();
        assert_eq!(b.id, "B");
        assert_eq!(ids(&history), vec!["A"]);
        assert_eq!(ids(&queue), vec!["C", "D", "E"]);
    }

    #[test]
    fn selecting_middle_queue_item_keeps_order_and_continues_downward() {
        let mut history = vec![vid("A")];
        let current = Some(vid("B"));
        let mut queue = vec![vid("C"), vid("D"), vid("E"), vid("F"), vid("G")];

        let next = advance_queue_in_place(&mut history, &mut queue, current, 2).unwrap();
        assert_eq!(next.id, "E");
        assert_eq!(ids(&history), vec!["A", "B", "C", "D"]);
        assert_eq!(ids(&queue), vec!["F", "G"]);
    }

    #[test]
    fn selecting_first_queue_item_behaves_as_play_next() {
        let mut history = vec![vid("A")];
        let current = Some(vid("B"));
        let mut queue = vec![vid("C"), vid("D")];

        let next = advance_queue_in_place(&mut history, &mut queue, current, 0).unwrap();
        assert_eq!(next.id, "C");
        assert_eq!(ids(&history), vec!["A", "B"]);
        assert_eq!(ids(&queue), vec!["D"]);
    }

    #[test]
    fn out_of_bounds_index_leaves_queue_untouched() {
        let mut history = vec![vid("A")];
        let mut queue = vec![vid("C")];
        assert!(advance_queue_in_place(&mut history, &mut queue, Some(vid("B")), 3).is_none());
        assert_eq!(ids(&history), vec!["A"]);
        assert_eq!(ids(&queue), vec!["C"]);
    }
}

/// Splits newly fetched replay chat messages into immediately visible messages (within
/// `pos_ms + immediate_window_ms`) and future pending messages buffered until playback reaches them.
pub(super) fn ingest_replay_messages(
    live_chat: &mut Vec<LiveChatMessage>,
    pending: &mut Vec<LiveChatMessage>,
    incoming: Vec<LiveChatMessage>,
    pos_ms: u64,
    immediate_window_ms: u64,
) {
    let cutoff = pos_ms.saturating_add(immediate_window_ms);
    let mut added_pending = false;
    for m in incoming {
        if live_chat.iter().any(|x| x.id == m.id) || pending.iter().any(|x| x.id == m.id) {
            continue;
        }
        if m.offset_ms.is_none_or(|ms| ms <= cutoff) {
            live_chat.push(m);
        } else {
            pending.push(m);
            added_pending = true;
        }
    }
    if added_pending {
        pending.sort_by_key(|m| m.offset_ms.unwrap_or(0));
        if pending.len() > 2000 {
            pending.truncate(2000);
        }
    }
    if live_chat.len() > 250 {
        let drop_n = live_chat.len() - 250;
        live_chat.drain(..drop_n);
    }
}

/// Releases buffered replay chat messages whose `offset_ms <= pos_ms + grace_ms` into `live_chat`.
pub(super) fn drain_due_replay_messages(
    live_chat: &mut Vec<LiveChatMessage>,
    pending: &mut Vec<LiveChatMessage>,
    pos_ms: u64,
    grace_ms: u64,
) -> usize {
    if pending.is_empty() {
        return 0;
    }
    let cutoff = pos_ms.saturating_add(grace_ms);
    let mut due_count = 0usize;
    while due_count < pending.len() {
        if pending[due_count].offset_ms.is_none_or(|ms| ms <= cutoff) {
            due_count += 1;
        } else {
            break;
        }
    }
    if due_count == 0 {
        return 0;
    }
    let drained: Vec<LiveChatMessage> = pending.drain(..due_count).collect();
    let mut pushed = 0usize;
    for m in drained {
        if !live_chat.iter().any(|x| x.id == m.id) {
            live_chat.push(m);
            pushed += 1;
        }
    }
    if live_chat.len() > 250 {
        let drop_n = live_chat.len() - 250;
        live_chat.drain(..drop_n);
    }
    pushed
}

#[cfg(test)]
mod replay_chat_tests {
    use super::{drain_due_replay_messages, ingest_replay_messages};
    use crate::model::{LiveChatKind, LiveChatMessage};

    fn msg(id: &str, offset_ms: Option<u64>) -> LiveChatMessage {
        LiveChatMessage {
            id: id.to_owned(),
            author: "u".to_owned(),
            avatar_url: None,
            text: id.to_owned(),
            runs: Vec::new(),
            is_owner: false,
            is_mod: false,
            is_member: false,
            is_verified: false,
            badge_url: None,
            badge_tooltip: None,
            kind: LiveChatKind::Normal,
            offset_ms,
        }
    }

    fn ids(list: &[LiveChatMessage]) -> Vec<&str> {
        list.iter().map(|m| m.id.as_str()).collect()
    }

    #[test]
    fn buffers_future_replay_messages_and_drains_in_sync() {
        let mut live = Vec::new();
        let mut pending = Vec::new();
        ingest_replay_messages(
            &mut live,
            &mut pending,
            vec![
                msg("m_none", None),
                msg("m_10s", Some(10_000)),
                msg("m_60s", Some(60_000)),
                msg("m_25s", Some(25_000)),
                msg("m_10s", Some(10_000)),
            ],
            12_000,
            1_500,
        );
        assert_eq!(ids(&live), vec!["m_none", "m_10s"]);
        assert_eq!(ids(&pending), vec!["m_25s", "m_60s"]);

        assert_eq!(drain_due_replay_messages(&mut live, &mut pending, 20_000, 500), 0);
        assert_eq!(drain_due_replay_messages(&mut live, &mut pending, 24_800, 500), 1);
        assert_eq!(ids(&live), vec!["m_none", "m_10s", "m_25s"]);
        assert_eq!(ids(&pending), vec!["m_60s"]);

        assert_eq!(drain_due_replay_messages(&mut live, &mut pending, 60_000, 500), 1);
        assert_eq!(ids(&live), vec!["m_none", "m_10s", "m_25s", "m_60s"]);
        assert!(pending.is_empty());
    }
}
