use std::time::{Duration, Instant};

use egui::{Key, ViewportCommand};

use crate::i18n;
use crate::model::KeyBinding;
use crate::theme;
use crate::ui::state::{HudIcon, Page, PlayerMenu};
use crate::ui::{YtApp, clamped_live_seek_target, format_duration};
use crate::win_shell::ShellEvent;

impl YtApp {
    pub(super) fn can_toggle_native_window(&self) -> bool {
        cfg!(windows) && self.page == Page::Watch && self.watch.is_some()
            && !self.audio_only_mode && !self.watch_loading && self.mpv.is_some()
            && self.hwdec_mode == crate::model::HwdecMode::AutoCopy
    }

    pub(super) fn toggle_native_window(&mut self) {
        if self.can_toggle_native_window() {
            if let Some(mpv) = &self.mpv {
                mpv.set_native_window(!self.playback.native_window);
                self.frame_stall_since = None;
            }
        }
    }

    fn flush_pending_key_seek(&mut self, ctx: &egui::Context) {
        let Some((vid, target, flush_at)) = self.pending_key_seek.clone() else {
            return;
        };
        let active_id = self.watch.as_ref().map(|w| w.id.as_str());
        if self.page != Page::Watch || self.watch_loading || active_id != Some(vid.as_str()) {
            self.pending_key_seek = None;
            return;
        }
        let now = Instant::now();
        if now >= flush_at {
            self.pending_key_seek = None;
            if let Some(m) = &self.mpv {
                m.seek_abs(target);
            }
            self.last_key_seek = Some((vid, target, now));
        } else {
            ctx.request_repaint_after(
                flush_at
                    .saturating_duration_since(now)
                    .max(Duration::from_millis(16)),
            );
        }
    }

    pub(super) fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        self.flush_pending_key_seek(ctx);
        let (mouse_back, mouse_forward, alt_back, alt_forward) = ctx.input(|i| {
            (
                i.pointer.button_pressed(egui::PointerButton::Extra1),
                i.pointer.button_pressed(egui::PointerButton::Extra2),
                i.modifiers.alt && i.key_pressed(Key::ArrowLeft),
                i.modifiers.alt && i.key_pressed(Key::ArrowRight),
            )
        });
        if mouse_back {
            self.nav_go_back();
            return;
        }
        if mouse_forward {
            self.nav_go_forward();
            return;
        }
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        if self.can_toggle_native_window() && ctx.input_mut(|i| {
            i.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, Key::D)
        }) {
            self.toggle_native_window();
            return;
        }
        if alt_back {
            self.nav_go_back();
            return;
        }
        if alt_forward {
            self.nav_go_forward();
            return;
        }
        if let Some(slot) = self.rebinding_shortcut {
            let captured = ctx.input(|i| {
                if i.key_pressed(Key::Escape) {
                    return Some(None);
                }
                for ev in &i.events {
                    if let egui::Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } = ev
                    {
                        return Some(Some(KeyBinding {
                            key: KeyBinding::key_name(*key).to_owned(),
                            ctrl: modifiers.ctrl,
                            alt: modifiers.alt,
                            shift: modifiers.shift,
                        }));
                    }
                }
                None
            });
            if let Some(opt_bind) = captured {
                self.rebinding_shortcut = None;
                if let Some(bind) = opt_bind {
                    let label = bind.display();
                    self.shortcuts.set(slot, bind);
                    self.toast(format!("{}: {label}", slot.label()));
                }
            }
            return;
        }
        let mut hud_msg: Option<(HudIcon, &'static str)> = None;
        let mut seek_badge_delta: i32 = 0;
        let mut watch_seek_delta: f64 = 0.0;
        let mut watch_seek_badge: i32 = 0;
        let mut wake_controls = false;
        let mut toggle_player = false;
        let mut take_screenshot = false;
        let mut step_short_delta: isize = 0;
        let mut reload_home = false;
        let mut reload_stream = false;
        let mut exit_pip = false;
        let mut cycle_ab_loop = false;
        let mut cycle_aspect = false;
        let mut step_chapter_delta: i32 = 0;
        let mut step_speed_delta: i32 = 0;
        let mut set_fullscreen: Option<bool> = None;
        let had_text_sel = crate::ui::cards::has_active_text_selection(ctx);
        let mut clear_text_sel = false;
        ctx.input(|i| {
            if i.key_pressed(Key::Escape) {
                if self.notifications_open {
                    self.notifications_open = false;
                } else if self.player_menu != PlayerMenu::None {
                    self.player_menu = PlayerMenu::None;
                } else if self.live_chat_view_menu_open {
                    self.live_chat_view_menu_open = false;
                } else if self.live_chat_emote_picker_open {
                    self.live_chat_emote_picker_open = false;
                } else if had_text_sel {
                    clear_text_sel = true;
                } else if self.win_pip_mode {
                    exit_pip = true;
                } else if self.fullscreen {
                    self.fullscreen = false;
                    set_fullscreen = Some(false);
                }
            }
            if self.page == Page::Home && i.key_pressed(Key::F5) {
                reload_home = true;
            }
            if (self.page == Page::Watch || self.win_pip_mode)
                && (i.key_pressed(Key::F5) || (i.modifiers.ctrl && i.key_pressed(Key::R)))
            {
                reload_stream = true;
            }
            if self.page == Page::Shorts && !self.shorts_grid_view {
                if i.key_pressed(Key::ArrowUp) {
                    step_short_delta = -1;
                }
                if i.key_pressed(Key::ArrowDown) {
                    step_short_delta = 1;
                }
                if self.shortcuts.play_pause.matches(i) || self.shortcuts.play_pause_alt.matches(i)
                {
                    if let Some(m) = &self.shorts_slot.mpv {
                        m.toggle_pause();
                        hud_msg = Some(if self.shorts_slot.playback.paused {
                            (HudIcon::Play, i18n::t("playback.playing"))
                        } else {
                            (HudIcon::Pause, i18n::t("playback.paused"))
                        });
                        wake_controls = true;
                    }
                }
                if self.shortcuts.mute.matches(i) {
                    self.shorts_slot.muted = !self.shorts_slot.muted;
                    if let Some(m) = &self.shorts_slot.mpv {
                        m.set_mute(self.shorts_slot.muted);
                    }
                    hud_msg = Some(if self.shorts_slot.muted {
                        (HudIcon::VolumeMuted, i18n::t("playback.muted"))
                    } else {
                        (HudIcon::VolumeOn, i18n::t("playback.unmuted"))
                    });
                    wake_controls = true;
                }
                if self.shortcuts.seek_back.matches(i) {
                    if let Some(m) = &self.shorts_slot.mpv {
                        m.seek_rel(-5.0);
                        seek_badge_delta -= 5;
                        wake_controls = true;
                    }
                }
                if self.shortcuts.seek_forward.matches(i) {
                    if let Some(m) = &self.shorts_slot.mpv {
                        m.seek_rel(5.0);
                        seek_badge_delta += 5;
                        wake_controls = true;
                    }
                }
                if self.shortcuts.screenshot.matches(i) {
                    take_screenshot = true;
                }
                return;
            }
            if self.page != Page::Watch {
                return;
            }
            if self.shortcuts.screenshot.matches(i) {
                take_screenshot = true;
            }
            if self.shortcuts.stats_for_nerds.matches(i) {
                self.show_stats_for_nerds = !self.show_stats_for_nerds;
            }
            let space_is_play = self.shortcuts.play_pause == KeyBinding::simple("Space");
            if space_is_play {
                if i.key_pressed(Key::Space) && !i.modifiers.any() {
                    self.hold_boost_space_since = Some(Instant::now());
                }
                if i.key_down(Key::Space) {
                    if let Some(since) = self.hold_boost_space_since {
                        if since.elapsed() >= Duration::from_millis(240)
                            && self.hold_boost_restore_speed.is_none()
                            && !self.playback.paused
                            && self.watch.as_ref().is_some_and(|w| !w.is_live)
                        {
                            self.hold_boost_restore_speed = Some(self.speed);
                            if let Some(m) = &self.mpv {
                                m.set_speed(2.0);
                            }
                        }
                    }
                } else if self.hold_boost_space_since.take().is_some() {
                    if let Some(prev) = self.hold_boost_restore_speed.take() {
                        if let Some(m) = &self.mpv {
                            m.set_speed(prev);
                        }
                    } else {
                        toggle_player = true;
                    }
                }
                toggle_player |= self.shortcuts.play_pause_alt.matches(i);
            } else {
                toggle_player = self.shortcuts.play_pause.matches(i)
                    || self.shortcuts.play_pause_alt.matches(i);
            }
            if i.key_pressed(Key::Z) && !i.modifiers.any() {
                cycle_aspect = true;
                wake_controls = true;
            }
            if i.modifiers.ctrl && !i.modifiers.alt && i.key_pressed(Key::ArrowLeft) {
                step_chapter_delta = -1;
                wake_controls = true;
            }
            if i.modifiers.ctrl && !i.modifiers.alt && i.key_pressed(Key::ArrowRight) {
                step_chapter_delta = 1;
                wake_controls = true;
            }
            if (!i.modifiers.ctrl && !i.modifiers.alt)
                && ((i.modifiers.shift && i.key_pressed(Key::Comma))
                    || (!i.modifiers.shift && i.key_pressed(Key::Minus)))
            {
                step_speed_delta = -1;
                wake_controls = true;
            }
            if (!i.modifiers.ctrl && !i.modifiers.alt)
                && ((i.modifiers.shift && i.key_pressed(Key::Period))
                    || i.key_pressed(Key::Plus)
                    || i.key_pressed(Key::Equals))
            {
                step_speed_delta = 1;
                wake_controls = true;
            }
            if self.shortcuts.seek_back.matches(i) {
                watch_seek_delta -= 5.0;
                watch_seek_badge -= 5;
                wake_controls = true;
            }
            if self.shortcuts.seek_forward.matches(i) {
                watch_seek_delta += 5.0;
                watch_seek_badge += 5;
                wake_controls = true;
            }
            if self.shortcuts.seek_back_big.matches(i) {
                watch_seek_delta -= 10.0;
                watch_seek_badge -= 10;
                wake_controls = true;
            }
            if self.shortcuts.seek_forward_big.matches(i) {
                watch_seek_delta += 10.0;
                watch_seek_badge += 10;
                wake_controls = true;
            }
            if self.shortcuts.mute.matches(i) {
                self.muted = !self.muted;
                if let Some(m) = &self.mpv {
                    m.set_mute(self.muted);
                }
                hud_msg = Some(if self.muted {
                    (HudIcon::VolumeMuted, i18n::t("playback.muted"))
                } else {
                    (HudIcon::VolumeOn, i18n::t("playback.unmuted"))
                });
                wake_controls = true;
            }
            if self.shortcuts.theater.matches(i) && !self.fullscreen {
                self.theater_mode = !self.theater_mode;
            }
            if self.shortcuts.fullscreen.matches(i) {
                self.fullscreen = !self.fullscreen;
                set_fullscreen = Some(self.fullscreen);
                wake_controls = true;
            }
            if self.shortcuts.toggle_captions.matches(i) {
                if let Some(w) = &self.watch {
                    if !w.captions.is_empty() {
                        self.selected_caption_idx = if self.selected_caption_idx.is_some() {
                            None
                        } else {
                            Some(0)
                        };
                        self.apply_active_subtitles();
                        wake_controls = true;
                    }
                }
            }
            if self.shortcuts.frame_back.matches(i) {
                if let Some(m) = &self.mpv {
                    m.frame_back_step();
                }
            }
            if self.shortcuts.frame_forward.matches(i) {
                if let Some(m) = &self.mpv {
                    m.frame_step();
                }
            }
            if self.shortcuts.ab_loop.matches(i) {
                cycle_ab_loop = true;
                wake_controls = true;
            }
            if self.shortcuts.volume_up.matches(i) {
                self.volume = (self.volume + 5.0).min(100.0);
                if let Some(m) = &self.mpv {
                    m.set_volume(self.volume);
                }
                wake_controls = true;
            }
            if self.shortcuts.volume_down.matches(i) {
                self.volume = (self.volume - 5.0).max(0.0);
                if let Some(m) = &self.mpv {
                    m.set_volume(self.volume);
                }
                wake_controls = true;
            }
        });
        if toggle_player {
            self.toggle_play_pause();
            wake_controls = true;
        }
        if clear_text_sel {
            crate::ui::cards::clear_active_text_selection(ctx);
        }
        if exit_pip {
            self.exit_win_pip(ctx);
        }
        if let Some(fs) = set_fullscreen {
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(fs));
        }
        if reload_home {
            self.reload_home_feed();
        }
        if reload_stream {
            self.reload_active_stream();
        }
        if step_short_delta != 0 {
            self.step_short(step_short_delta);
        }
        if take_screenshot {
            self.capture_current_page_screenshot();
        }
        if cycle_ab_loop {
            self.cycle_ab_loop();
        }
        if cycle_aspect {
            self.cycle_aspect_mode();
        }
        if step_chapter_delta != 0 {
            self.step_chapter(step_chapter_delta);
        }
        if step_speed_delta != 0 {
            self.step_playback_speed(step_speed_delta > 0);
        }
        if self.hold_boost_space_since.is_some() && self.hold_boost_restore_speed.is_none() {
            ctx.request_repaint_after(Duration::from_millis(60));
        }
        if watch_seek_delta != 0.0 {
            if let (Some(dvr), Some((dvr_pos, dvr_dur))) =
                (self.active_live_dvr.as_ref(), self.live_dvr_timeline())
            {
                if let Some(win) = self.backend.live_dvr_window(dvr.session_id) {
                    let target = (dvr_pos + watch_seek_delta).clamp(0.0, dvr_dur);
                    let target_sq = if target + 8.0 >= dvr_dur {
                        win.head_sq.saturating_sub(2).max(win.start_sq)
                    } else {
                        win.sq_for_offset_secs(target)
                    };
                    self.pending_key_seek = None;
                    if self.seek_live_dvr_to_sq(target_sq) {
                        seek_badge_delta += watch_seek_badge;
                    }
                }
            } else {
            let is_live = self.watch.as_ref().is_some_and(|w| w.is_live);
            let watch_id = self.watch.as_ref().map(|w| w.id.clone());
            let dur = self.playback.duration;
            let pos = self.playback.time_pos;
            if let Some(m) = &self.mpv {
                if is_live && watch_seek_delta > 0.0 && dur > 6.0 {
                    self.pending_key_seek = None;
                    if let Some(target) = clamped_live_seek_target(pos, dur, watch_seek_delta) {
                        m.seek_abs(target);
                        seek_badge_delta += watch_seek_badge;
                    }
                } else if let Some(vid) = watch_id.filter(|_| dur > 0.0) {
                    let now = Instant::now();
                    let max_pos = if is_live { dur } else { (dur - 0.25).max(0.0) };
                    let rapid = self.pending_key_seek.is_some()
                        || m.recently_seeked(Duration::from_millis(280));
                    let base = self
                        .pending_key_seek
                        .as_ref()
                        .filter(|(id, _, _)| id == &vid)
                        .map(|(_, t, _)| *t)
                        .or_else(|| {
                            self.last_key_seek
                                .as_ref()
                                .filter(|(id, _, at)| {
                                    id == &vid && at.elapsed() < Duration::from_millis(600)
                                })
                                .map(|(_, t, _)| *t)
                        })
                        .unwrap_or(pos);
                    let target = (base + watch_seek_delta).clamp(0.0, max_pos);
                    if rapid {
                        // Coalesce rapid arrow-key repeats into a single exact `seek_abs`
                        // so we avoid both D3D11VA hr-seek flushes and `+keyframes` audio silence.
                        self.pending_key_seek =
                            Some((vid, target, now + Duration::from_millis(130)));
                        ctx.request_repaint_after(Duration::from_millis(130));
                    } else {
                        m.seek_abs(target);
                        self.last_key_seek = Some((vid, target, now));
                    }
                    seek_badge_delta += watch_seek_badge;
                } else {
                    m.seek_rel(watch_seek_delta);
                    seek_badge_delta += watch_seek_badge;
                }
            }
            }
        }
        if seek_badge_delta != 0 {
            self.trigger_seekbar_delta(seek_badge_delta);
        }
        if let Some((ico, msg)) = hud_msg {
            self.trigger_hud(ico, msg);
        }
        if wake_controls {
            self.last_pointer_move = Instant::now();
        }
    }

    pub(super) fn handle_win_shell(&mut self, ctx: &egui::Context) {
        let mut events = Vec::new();
        if let Some(ws) = &self.win_shell {
            while let Some(ev) = ws.try_recv() {
                events.push(ev);
            }
        }
        for ev in events {
            match ev {
                #[cfg(windows)]
                ShellEvent::OpenLink(target) => {
                    self.restore_from_tray(ctx);
                    self.open_external_link(ctx, target);
                }
                ShellEvent::ShowWindow => {
                    if self.hidden_to_tray {
                        self.restore_from_tray(ctx);
                    } else if self.close_to_tray || self.minimize_to_tray {
                        self.hide_to_tray(ctx);
                    } else {
                        self.restore_from_tray(ctx);
                    }
                }
                ShellEvent::TogglePlayPause => self.toggle_play_pause(),
                ShellEvent::Prev => self.play_previous_video(),
                ShellEvent::Next => self.play_next_video(),
                ShellEvent::ToggleAlwaysOnTop => self.set_always_on_top(ctx, !self.always_on_top),
                ShellEvent::AudioOutputChanged => {
                    // Default-device & endpoint-active reloads are dispatched directly from
                    // win_shell's IMMNotificationClient; notify spectrum visualizer here.
                    self.audio_spectrum.notify_device_changed();
                }
                ShellEvent::SystemResumed => {
                    self.audio_spectrum.notify_device_changed();
                    self.audio_reload_pending_at =
                        Some(Instant::now() + Duration::from_millis(750));
                }
                ShellEvent::DisplayChanged => {
                    if self.win_pip_mode {
                        self.ensure_pip_on_visible_monitor(ctx);
                        // Also schedule a follow-up check after Windows finishes settling display topology.
                        self.win_pip_monitor_check_at =
                            Some(Instant::now() + Duration::from_millis(450));
                        ctx.request_repaint_after(Duration::from_millis(450));
                    }
                }
                ShellEvent::Quit => {
                    self.quitting_from_tray = true;
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }

        let window_hidden = self.hidden_to_tray || self.was_minimized;
        let spec_active = !window_hidden
            && self.page == Page::Watch
            && self.audio_only_mode
            && self.audio_spectrum_enabled
            && self.watch.is_some()
            && !self.playback.paused;
        self.audio_spectrum.set_active(spec_active);

        if let Some(due) = self.audio_reload_pending_at {
            if Instant::now() >= due {
                self.audio_reload_pending_at = None;
                self.reload_audio_devices_all();
            } else {
                ctx.request_repaint_after(Duration::from_millis(60));
            }
        }

        // Intercept window Close / Minimize when tray options are enabled
        let close_requested = ctx.input(|i| i.viewport().close_requested());
        if close_requested && self.close_to_tray && !self.quitting_from_tray {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.hide_to_tray(ctx);
        }
        let minimized = ctx.input(|i| i.viewport().minimized) == Some(true);
        if minimized && !self.was_minimized && self.minimize_to_tray && !self.hidden_to_tray {
            self.hide_to_tray(ctx);
        }
        self.was_minimized = minimized;

        // Free video decode RAM & GPU load while window is minimized/hidden OR while on Shorts
        // (where the main Watch player & background tabs aren't rendered; audio still keeps playing).
        let window_hidden = (self.hidden_to_tray || self.was_minimized) && !self.win_pip_mode;
        // The native video window remains visible when its controls are minimized.
        let want_main_video_hidden = !self.playback.native_window
            && (window_hidden || self.page == Page::Shorts);
        if want_main_video_hidden != self.video_track_hidden {
            self.video_track_hidden = want_main_video_hidden;
            if let Some(mpv) = &self.mpv {
                mpv.set_render_wake_enabled(!want_main_video_hidden);
                if !self.audio_only_mode {
                    mpv.set_video_enabled(!want_main_video_hidden);
                }
            }
            self.sync_background_tab_video_decoders();
            if want_main_video_hidden {
                std::thread::spawn(crate::mpv::trim_process_memory);
            }
        }
        if let Some(mpv) = &self.shorts_slot.mpv {
            if window_hidden {
                mpv.set_video_enabled(false);
            } else if self.page == Page::Shorts {
                mpv.set_video_enabled(true);
            }
        }

        if let Some(ws) = &mut self.win_shell {
            let title = if self.page == Page::Watch {
                self.watch.as_ref().map(|w| w.title.as_str())
            } else {
                None
            };
            ws.sync_state(
                self.playback.paused,
                !self.hidden_to_tray,
                self.always_on_top,
                title,
            );
            ws.sync_window_material(
                self.window_material,
                self.win_pip_mode || self.fullscreen,
                theme::is_dark(),
            );
        }
    }

    pub(super) fn handle_os_media(&mut self) {
        #[cfg(any(windows, target_os = "linux"))]
        {
            use souvlaki::MediaControlEvent;
            let mut events = Vec::new();
            if let Some(om) = &self.os_media {
                while let Some(ev) = om.try_recv() {
                    events.push(ev);
                }
            }
            for ev in events {
                match ev {
                    MediaControlEvent::Play => {
                        if self.play_queued_at_eof() {
                            continue;
                        }
                        if let Some(m) = &self.mpv {
                            m.set_paused(false);
                            self.trigger_hud(HudIcon::Play, i18n::t("playback.playing"));
                        }
                    }
                    MediaControlEvent::Pause | MediaControlEvent::Stop => {
                        if let Some(m) = &self.mpv {
                            m.set_paused(true);
                            self.trigger_hud(HudIcon::Pause, i18n::t("playback.paused"));
                        }
                    }
                    MediaControlEvent::Toggle => self.toggle_play_pause(),
                    MediaControlEvent::Next => self.play_next_video(),
                    MediaControlEvent::Previous => self.play_previous_video(),
                    _ => {
                        if let Some(target) = crate::os_media::seek_target(
                            &ev,
                            self.playback.time_pos,
                            self.playback.duration,
                        ) {
                            if let Some(m) = &self.mpv {
                                let icon = if target >= self.playback.time_pos {
                                    HudIcon::SeekForward
                                } else {
                                    HudIcon::SeekBack
                                };
                                m.seek_abs(target);
                                self.trigger_hud(icon, format_duration(target));
                            }
                        }
                    }
                }
            }
        }
    }
}
