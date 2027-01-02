use std::time::{Duration, Instant};

use egui::{
    Align, Align2, Color32, CursorIcon, Frame, Layout, Margin, Rect, RichText,
    ScrollArea, Sense, Stroke, Vec2, pos2, vec2,
};

use crate::i18n;
use crate::theme::{self, icon};
use crate::ui::{PlayerMenu, RepeatMode, SleepTimer, YtApp, format_duration};

impl YtApp {
    fn draw_bookmarks(&mut self, ui: &mut egui::Ui, height: f32) {
        let Some(watch) = self.watch.as_ref().filter(|w| !w.is_live && !self.incognito_mode) else {
            self.player_menu = PlayerMenu::None;
            return;
        };
        let id = &watch.id;
        let second = self.playback.time_pos.max(0.0) as u64;
        let label = format!("+ {}  ·  {}", i18n::t("watch.popovers.add_bookmark"), format_duration(second as f64));
        if ui.button(label).clicked() {
            self.bookmarks.entry(id.clone()).or_default().entry(second).or_default();
        }
        let Some(entries) = self.bookmarks.get_mut(id) else { return };
        let mut remove = None;
        let mut seek = None;
        ScrollArea::vertical().id_salt(("bookmarks", id)).max_height(height).show(ui, |ui| {
            for (&time, note) in entries.iter_mut() {
                ui.push_id((id, time), |ui| {
                    ui.horizontal(|ui| {
                        if ui.button(format_duration(time as f64)).clicked() {
                            seek = Some(time);
                        }
                        let width = (ui.available_width() - 36.).max(50.);
                        ui.add(egui::TextEdit::singleline(note).desired_width(width)
                            .hint_text(i18n::t("watch.popovers.note")).char_limit(240));
                        if ui.small_button("×").on_hover_text(i18n::t("watch.popovers.delete_bookmark")).clicked() {
                            remove = Some(time);
                        }
                    });
                });
            }
        });
        if let Some(time) = remove {
            entries.remove(&time);
            if entries.is_empty() {
                self.bookmarks.remove(id);
            }
        }
        if let (Some(time), Some(mpv)) = (seek, &self.mpv) {
            mpv.seek_abs(time as f64);
            self.player_menu = PlayerMenu::None;
        }
    }

    pub(super) fn draw_player_popovers(
        &mut self,
        ctx: &egui::Context,
        video_rect: Rect,
        just_toggled: bool,
    ) -> bool {
        let cursor_key = egui::Id::unique("watch_player_menu_cursor_pos");
        if self.player_menu == PlayerMenu::None {
            ctx.data_mut(|d| d.remove::<egui::Pos2>(cursor_key));
            return false;
        }
        if just_toggled {
            ctx.data_mut(|d| d.remove::<egui::Pos2>(cursor_key));
        }
        let cursor_anchor = ctx.data(|d| d.get_temp::<egui::Pos2>(cursor_key));
        let mut interacted = false;
        let is_yt_settings = self.player_menu.is_settings_family();
        let target_w: f32 = if self.player_menu == PlayerMenu::SettingsEqualizer { 418.0 } else if is_yt_settings { 286.0 } else { 352.0 };
        let menu_w = target_w.min((video_rect.width() - 24.0).max(248.0));
        let max_pop_h = (video_rect.height() - 96.0).clamp(200.0, 560.0);
        let anchor_bottom_right = pos2(
            (video_rect.right() - 14.0).max(video_rect.left() + menu_w + 8.0),
            (video_rect.bottom() - 68.0).max(video_rect.top() + 80.0),
        );
        let (pivot, anchor_pos) = match cursor_anchor {
            Some(p) => (Align2::LEFT_TOP, p),
            None => (Align2::RIGHT_BOTTOM, anchor_bottom_right),
        };
        let bounds = ctx.content_rect().shrink(6.0);

        let area_resp = egui::Area::new(egui::Id::unique("watch_player_popover"))
            .pivot(pivot)
            .fixed_pos(anchor_pos)
            .constrain_to(bounds)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                let margin_x: i8 = if is_yt_settings { 6 } else { 12 };
                let margin_y: i8 = if is_yt_settings { 8 } else { 12 };
                Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(24, 24, 27, 242))
                    .stroke(Stroke::new(1.0, Color32::from_white_alpha(26)))
                    .corner_radius(12)
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 8],
                        blur: 24,
                        spread: 2,
                        color: Color32::from_black_alpha(185),
                    })
                    .inner_margin(Margin::symmetric(margin_x, margin_y))
                    .show(ui, |ui| {
                        let inner_w = menu_w - (margin_x as f32) * 2.0;
                        ui.set_width(inner_w);
                        match self.player_menu {
                            PlayerMenu::Settings => {
                                ScrollArea::vertical().id_salt("player_settings").max_height(max_pop_h).show(ui, |ui| {
                                    // YouTube-style compact main settings menu
                                    let audio_only_val = if self.audio_only_mode {
                                        i18n::t("common.on")
                                    } else {
                                        i18n::t("common.off")
                                    };
                                    if popover_yt_menu_row(
                                        ui,
                                        YtMenuIcon::AudioOnly,
                                        i18n::t("watch.popovers.audio_only_bg"),
                                        audio_only_val,
                                        self.audio_only_mode,
                                    ) {
                                        self.toggle_audio_only_mode();
                                        interacted = true;
                                    }

                                    let eq_val = if self.eq_preset == crate::model::EqPreset::Flat
                                        && !self.loudnorm_enabled
                                    {
                                        i18n::t("common.off").to_owned()
                                    } else if self.eq_preset == crate::model::EqPreset::Flat {
                                        i18n::t("watch.popovers.norm").to_owned()
                                    } else {
                                        self.eq_preset.label().to_owned()
                                    };
                                    if popover_yt_menu_row(
                                        ui,
                                        YtMenuIcon::Equalizer,
                                        i18n::t("watch.popovers.equalizer"),
                                        &eq_val,
                                        self.eq_preset != crate::model::EqPreset::Flat,
                                    ) {
                                        self.player_menu = PlayerMenu::SettingsEqualizer;
                                        interacted = true;
                                    }

                                    if popover_yt_menu_row(
                                        ui,
                                        YtMenuIcon::Aspect,
                                        i18n::t("watch.popovers.aspect_ratio"),
                                        self.aspect_mode.label(),
                                        self.aspect_mode != crate::model::AspectMode::Original,
                                    ) {
                                        self.player_menu = PlayerMenu::SettingsAspect;
                                        interacted = true;
                                    }

                                    let amb_val = if self.ambient_glow {
                                        i18n::t("common.on")
                                    } else {
                                        i18n::t("common.off")
                                    };
                                    if popover_yt_menu_row(
                                        ui,
                                        YtMenuIcon::Ambient,
                                        i18n::t("watch.popovers.ambient_mode"),
                                        amb_val,
                                        self.ambient_glow,
                                    ) {
                                        self.ambient_glow = !self.ambient_glow;
                                        interacted = true;
                                    }

                                    if let Some(w) = &self.watch {
                                        if w.audio_tracks.len() > 1 {
                                            let tr_lbl = w
                                                .audio_tracks
                                                .get(self.selected_audio_idx)
                                                .map(|t| {
                                                    let s = t.label.trim();
                                                    if s.chars().count() > 14 {
                                                        format!(
                                                            "{}…",
                                                            s.chars().take(13).collect::<String>()
                                                        )
                                                    } else {
                                                        s.to_owned()
                                                    }
                                                })
                                                .unwrap_or_else(|| i18n::t("common.default").to_owned());
                                            if popover_yt_menu_row(
                                                ui,
                                                YtMenuIcon::AudioTrack,
                                                i18n::t("watch.popovers.audio_track"),
                                                &tr_lbl,
                                                false,
                                            ) {
                                                self.player_menu = PlayerMenu::SettingsAudioTrack;
                                                interacted = true;
                                            }
                                        }
                                        if !w.captions.is_empty() {
                                            let cc_val = self
                                                .selected_caption_idx
                                                .and_then(|i| w.captions.get(i))
                                                .map(|c| c.language_code.to_uppercase())
                                                .unwrap_or_else(|| i18n::t("common.off").to_owned());
                                            if popover_yt_menu_row(
                                                ui,
                                                YtMenuIcon::Captions,
                                                i18n::t("watch.popovers.subtitles_cc"),
                                                &cc_val,
                                                self.selected_caption_idx.is_some(),
                                            ) {
                                                self.player_menu = PlayerMenu::Captions;
                                                interacted = true;
                                            }
                                        }
                                    }

                                    // Clean formatting like "Normal", "1.25x", "1.5x", "2x"
                                    let speed_val = if (self.speed - 1.0).abs() < 0.01 {
                                        i18n::t("watch.popovers.normal").to_owned()
                                    } else {
                                        let s = format!("{:.2}", self.speed);
                                        let trimmed = s.trim_end_matches('0').trim_end_matches('.');
                                        format!("{trimmed}x")
                                    };
                                    if popover_yt_menu_row(
                                        ui,
                                        YtMenuIcon::Speed,
                                        i18n::t("watch.popovers.playback_speed"),
                                        &speed_val,
                                        (self.speed - 1.0).abs() >= 0.01,
                                    ) {
                                        self.player_menu = PlayerMenu::SettingsSpeed;
                                        interacted = true;
                                    }

                                    let qual_val = if let Some(f) = self
                                        .selected_format_idx
                                        .and_then(|i| self.watch.as_ref()?.video_formats.get(i))
                                    {
                                        let (lbl, badge) = f.yt_label();
                                        match badge {
                                            Some("4K") => format!("{lbl} 4K"),
                                            _ => lbl,
                                        }
                                    } else if self.playback.video_h > 0 {
                                        let h = self.playback.video_h;
                                        let cls = if h >= 2100 {
                                            2160
                                        } else if h >= 1400 {
                                            1440
                                        } else if h >= 1000 {
                                            1080
                                        } else if h >= 680 {
                                            720
                                        } else if h >= 440 {
                                            480
                                        } else if h >= 320 {
                                            360
                                        } else if h >= 210 {
                                            240
                                        } else {
                                            144
                                        };
                                        i18n::tf("watch.popovers.auto_res", &[("res", &cls.to_string())])
                                    } else {
                                        i18n::t("watch.popovers.auto").to_owned()
                                    };
                                    if popover_yt_menu_row(
                                        ui,
                                        YtMenuIcon::Quality,
                                        i18n::t("watch.popovers.quality"),
                                        &qual_val,
                                        false,
                                    ) {
                                        self.player_menu = PlayerMenu::SettingsQuality;
                                        interacted = true;
                                    }

                                    if !self.watch.as_ref().is_some_and(|w| w.is_live) {
                                        let (rep_icon, rep_val) = match self.repeat_mode {
                                            RepeatMode::Off => {
                                                (YtMenuIcon::Repeat, i18n::t("common.off"))
                                            }
                                            RepeatMode::All => (
                                                YtMenuIcon::Repeat,
                                                i18n::t("playback.repeat_all"),
                                            ),
                                            RepeatMode::One => (
                                                YtMenuIcon::RepeatOne,
                                                i18n::t("playback.repeat_one"),
                                            ),
                                        };
                                        if popover_yt_menu_row(
                                            ui,
                                            rep_icon,
                                            i18n::t("playback.loop_label"),
                                            rep_val,
                                            self.repeat_mode != RepeatMode::Off,
                                        ) {
                                            self.cycle_repeat_mode();
                                            interacted = true;
                                        }
                                    }

                                    let ab_val = match (self.ab_loop_a, self.ab_loop_b) {
                                        (Some(_), Some(_)) => i18n::t("common.active"),
                                        (Some(_), None) => i18n::t("watch.popovers.a_set"),
                                        _ => i18n::t("common.off"),
                                    };
                                    if popover_yt_menu_row(
                                        ui,
                                        YtMenuIcon::Loop,
                                        i18n::t("watch.popovers.ab_loop_frame"),
                                        ab_val,
                                        self.ab_loop_a.is_some(),
                                    ) {
                                        self.player_menu = PlayerMenu::SettingsTools;
                                        interacted = true;
                                    }

                                    if self.can_toggle_native_window() && popover_yt_menu_row(
                                        ui,
                                        YtMenuIcon::Aspect,
                                        i18n::t("watch.popovers.d3d_window"),
                                        if self.playback.native_window { i18n::t("common.on") } else { i18n::t("common.off") },
                                        self.playback.native_window,
                                    ) {
                                        self.toggle_native_window();
                                        self.player_menu = PlayerMenu::None;
                                        interacted = true;
                                    }
                                    let stats_val = if self.show_stats_for_nerds {
                                        i18n::t("common.on")
                                    } else {
                                        i18n::t("common.off")
                                    };
                                    if popover_yt_menu_row(
                                        ui,
                                        YtMenuIcon::Stats,
                                        i18n::t("watch.popovers.stats_for_nerds"),
                                        stats_val,
                                        self.show_stats_for_nerds,
                                    ) {
                                        self.show_stats_for_nerds = !self.show_stats_for_nerds;
                                        self.player_menu = PlayerMenu::None;
                                        interacted = true;
                                    }
                                    if !self.incognito_mode && let Some(w) = self.watch.as_ref().filter(|w| !w.is_live) {
                                        let count = self.bookmarks.get(&w.id).map_or(0, |b| b.len());
                                        if popover_yt_menu_row(ui, YtMenuIcon::Bookmark,
                                            i18n::t("watch.popovers.bookmarks"), &count.to_string(), count > 0)
                                        {
                                            self.player_menu = PlayerMenu::SettingsBookmarks;
                                            interacted = true;
                                        }
                                    }
                                });
                            }
                            PlayerMenu::SettingsQuality => {
                                if popover_submenu_header(ui, i18n::t("watch.popovers.quality")) {
                                    self.player_menu = PlayerMenu::Settings;
                                    interacted = true;
                                }
                                let mut picked_qual = None;
                                let mut picked_auto = false;
                                if let Some(w) = &self.watch {
                                    let active_tier = self
                                        .selected_format_idx
                                        .and_then(|i| w.video_formats.get(i))
                                        .map(|f| (f.quality_class(), f.fps > 45));
                                    let tiers = dedup_quality_tiers(&w.video_formats);
                                    ScrollArea::vertical()
                                        .id_salt("popover_yt_quality_scroll")
                                        .max_height((max_pop_h - 56.0).min(340.0))
                                        .show(ui, |ui| {
                                            for (orig_idx, qc, hfps) in tiers {
                                                let f = &w.video_formats[orig_idx];
                                                let (lbl, badge) = f.yt_label();
                                                let active = active_tier == Some((qc, hfps));
                                                let tip = if f.bitrate > 0 {
                                                    format!(
                                                        "{} · {:.1} Mbps",
                                                        f.codec_family(),
                                                        f.bitrate as f64 / 1_000_000.0
                                                    )
                                                } else {
                                                    f.codec_family().to_owned()
                                                };
                                                if popover_quality_row(ui, &lbl, badge, active, &tip)
                                                {
                                                    picked_qual = Some(orig_idx);
                                                }
                                            }
                                            if w.hls_url.is_some() {
                                                let auto_lbl = if self.selected_format_idx.is_none()
                                                    && self.playback.video_h > 0
                                                {
                                                    i18n::tf(
                                                        "watch.popovers.auto_res",
                                                        &[("res", &self.playback.video_h.to_string())],
                                                    )
                                                } else {
                                                    i18n::t("watch.popovers.auto").to_owned()
                                                };
                                                if popover_quality_row(
                                                    ui,
                                                    &auto_lbl,
                                                    None,
                                                    self.selected_format_idx.is_none(),
                                                    i18n::t("watch.popovers.adaptive_hls"),
                                                ) {
                                                    picked_auto = true;
                                                }
                                            }
                                        });
                                }
                                if picked_auto {
                                    self.switch_quality_auto();
                                    self.player_menu = PlayerMenu::None;
                                    interacted = true;
                                }
                                if let Some(idx) = picked_qual {
                                    self.switch_quality(idx);
                                    self.player_menu = PlayerMenu::None;
                                    interacted = true;
                                }
                            }
                            PlayerMenu::SettingsSpeed => {
                                if popover_submenu_header(ui, i18n::t("watch.popovers.playback_speed")) {
                                    self.player_menu = PlayerMenu::Settings;
                                    interacted = true;
                                }
                                let speeds = [0.25_f64, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0];
                                for s in speeds {
                                    let active = (self.speed - s).abs() < 0.01;
                                    let label = if (s - 1.0).abs() < 0.01 {
                                        i18n::t("watch.popovers.normal").to_owned()
                                    } else {
                                        let raw = format!("{s:.2}");
                                        let trimmed = raw.trim_end_matches('0').trim_end_matches('.');
                                        format!("{trimmed}x")
                                    };
                                    if popover_quality_row(ui, &label, None, active, "") {
                                        self.speed = s;
                                        if let Some(mpv) = &self.mpv {
                                            mpv.set_speed(s);
                                        }
                                        self.player_menu = PlayerMenu::None;
                                        interacted = true;
                                    }
                                }
                            }
                            PlayerMenu::SettingsAudioTrack => {
                                if popover_submenu_header(ui, i18n::t("watch.popovers.audio_track")) {
                                    self.player_menu = PlayerMenu::Settings;
                                    interacted = true;
                                }
                                let mut picked_audio = None;
                                if let Some(w) = &self.watch {
                                    for (i, tr) in w.audio_tracks.iter().enumerate() {
                                        let active = self.selected_audio_idx == i;
                                        if popover_quality_row(ui, &tr.label, None, active, "") {
                                            picked_audio = Some(i);
                                        }
                                    }
                                }
                                if let Some(idx) = picked_audio {
                                    self.switch_audio_track(idx);
                                    self.player_menu = PlayerMenu::None;
                                    interacted = true;
                                }
                            }
                            PlayerMenu::SettingsEqualizer => {
                                if popover_submenu_header(ui, i18n::t("watch.popovers.equalizer")) {
                                    self.player_menu = PlayerMenu::Settings;
                                    interacted = true;
                                }
                                ScrollArea::vertical().id_salt("audio_settings").max_height(max_pop_h - 40.0).show(ui, |ui| {
                                    if popover_toggle_row(
                                        ui,
                                        i18n::t("watch.popovers.loudness_norm"),
                                        self.loudnorm_enabled,
                                    ) {
                                        self.loudnorm_enabled = !self.loudnorm_enabled;
                                        self.apply_audio_filters_all();
                                        self.toast(if self.loudnorm_enabled {
                                            i18n::t("watch.popovers.loudnorm_on")
                                        } else {
                                            i18n::t("watch.popovers.loudnorm_off")
                                        });
                                        interacted = true;
                                    }
                                    ui.add_space(4.0);
                                    ui.separator();
                                    ui.add_space(4.0);
                                    egui::Frame::new().inner_margin(Margin::symmetric(9, 2)).show(ui, |ui| {
                                        self.draw_audio_tuning(ui, true);
                                    });
                                });
                            }
                            PlayerMenu::SettingsBookmarks => {
                                if popover_submenu_header(ui, i18n::t("watch.popovers.bookmarks")) {
                                    self.player_menu = PlayerMenu::Settings;
                                    interacted = true;
                                }
                                self.draw_bookmarks(ui, max_pop_h - 80.0);
                            }
                            PlayerMenu::SettingsAspect => {
                                if popover_submenu_header(ui, i18n::t("watch.popovers.aspect_ratio")) {
                                    self.player_menu = PlayerMenu::Settings;
                                    interacted = true;
                                }
                                for &mode in &crate::model::AspectMode::ALL {
                                    let active = self.aspect_mode == mode;
                                    if popover_quality_row(
                                        ui,
                                        mode.label(),
                                        None,
                                        active,
                                        i18n::t("watch.popovers.shortcut_z"),
                                    ) {
                                        self.aspect_mode = mode;
                                        if let Some(m) = &self.mpv {
                                            m.set_aspect_mode(mode);
                                        }
                                        self.player_menu = PlayerMenu::None;
                                        interacted = true;
                                    }
                                }
                            }
                            PlayerMenu::SettingsTools => {
                                if popover_submenu_header(ui, i18n::t("watch.popovers.ab_loop_frame_title")) {
                                    self.player_menu = PlayerMenu::Settings;
                                    interacted = true;
                                }
                                ui.add_space(4.0);
                                let ab_desc = match (self.ab_loop_a, self.ab_loop_b) {
                                    (Some(a), Some(b)) => i18n::tf(
                                        "watch.popovers.loop_range",
                                        &[
                                            ("a", &format_duration(a)),
                                            ("b", &format_duration(b)),
                                        ],
                                    ),
                                    (Some(a), None) => i18n::tf(
                                        "watch.popovers.point_a",
                                        &[("a", &format_duration(a))],
                                    ),
                                    _ => i18n::tf(
                                        "watch.popovers.press_key_ab",
                                        &[("key", &self.shortcuts.ab_loop.display())],
                                    ),
                                };
                                ui.horizontal(|ui| {
                                    ui.add_space(8.0);
                                    ui.label(
                                        RichText::new(ab_desc)
                                            .font(theme::medium(11.5))
                                            .color(theme::text_dim()),
                                    );
                                });
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.add_space(8.0);
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    let set_a_lbl = i18n::t("watch.popovers.set_a");
                                    let set_b_lbl = i18n::t("watch.popovers.set_b");
                                    let clear_lbl = i18n::t("common.clear");
                                    let painter = ui.painter().clone();
                                    let pill_w = |s: &str, min_w: f32| -> f32 {
                                        let tw = painter
                                            .layout_no_wrap(s.to_owned(), theme::semibold(11.0), Color32::WHITE)
                                            .size()
                                            .x;
                                        (tw + 20.0).max(min_w)
                                    };
                                    let set_a_w = pill_w(set_a_lbl, 62.0);
                                    let set_b_w = pill_w(set_b_lbl, 62.0);
                                    let clear_w = pill_w(clear_lbl, 54.0);
                                    if popover_pill_button(
                                        ui,
                                        vec2(set_a_w, 28.0),
                                        set_a_lbl,
                                        false,
                                        false,
                                    ) {
                                        self.set_ab_loop_a(self.playback.time_pos);
                                        interacted = true;
                                    }
                                    if popover_pill_button(
                                        ui,
                                        vec2(set_b_w, 28.0),
                                        set_b_lbl,
                                        false,
                                        false,
                                    ) {
                                        self.set_ab_loop_b(self.playback.time_pos);
                                        interacted = true;
                                    }
                                    if (self.ab_loop_a.is_some() || self.ab_loop_b.is_some())
                                        && popover_pill_button(
                                            ui,
                                            vec2(clear_w, 28.0),
                                            clear_lbl,
                                            false,
                                            true,
                                        )
                                    {
                                        self.clear_ab_loop();
                                        interacted = true;
                                    }
                                });
                                ui.add_space(8.0);
                                ui.separator();
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.add_space(8.0);
                                    ui.label(
                                        RichText::new(i18n::t("watch.popovers.frame_step"))
                                            .font(theme::medium(11.5))
                                            .color(theme::text_dim()),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.add_space(8.0);
                                        if popover_pill_button(ui, vec2(48.0, 26.0), "+1f", false, false)
                                        {
                                            if let Some(m) = &self.mpv {
                                                m.frame_step();
                                            }
                                            interacted = true;
                                        }
                                        if popover_pill_button(ui, vec2(48.0, 26.0), "-1f", false, false)
                                        {
                                            if let Some(m) = &self.mpv {
                                                m.frame_back_step();
                                            }
                                            interacted = true;
                                        }
                                    });
                                });
                                ui.add_space(4.0);
                            }
                            PlayerMenu::Captions => {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(i18n::t("watch.popovers.dual_subs_title"))
                                            .font(theme::semibold(13.5))
                                            .color(Color32::WHITE),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if popover_close_btn(ui) {
                                            self.player_menu = PlayerMenu::None;
                                        }
                                    });
                                });
                                ui.add_space(6.0);
                                ScrollArea::vertical()
                                    .id_salt("popover_cc_scroll_outer")
                                    .max_height(max_pop_h)
                                    .show(ui, |ui| {
                                        let mut subs_changed = false;
                                        if let Some(w) = self.watch.clone() {
                                            ui.label(
                                                RichText::new(i18n::t("watch.popovers.primary_sub"))
                                                    .font(theme::medium(11.5))
                                                    .color(theme::text_dim()),
                                            );
                                            ui.add_space(3.0);
                                            if popover_option_row(
                                                ui,
                                                i18n::t("common.off"),
                                                self.selected_caption_idx.is_none(),
                                            ) {
                                                self.selected_caption_idx = None;
                                                subs_changed = true;
                                                interacted = true;
                                            }
                                            for (i, c) in w.captions.iter().enumerate() {
                                                let suffix = if c.is_auto {
                                                    i18n::t("watch.popovers.auto_suffix")
                                                } else {
                                                    ""
                                                };
                                                let lang = if c.language_code.is_empty() {
                                                    String::new()
                                                } else {
                                                    format!(" [{}]", c.language_code.to_uppercase())
                                                };
                                                if popover_option_row(
                                                    ui,
                                                    &format!("{}{lang}{suffix}", c.name),
                                                    self.selected_caption_idx == Some(i),
                                                ) {
                                                    self.selected_caption_idx = Some(i);
                                                    subs_changed = true;
                                                    interacted = true;
                                                }
                                            }

                                            if self.selected_caption_idx.is_some() {
                                                ui.add_space(4.0);
                                                ui.label(
                                                    RichText::new(i18n::t("watch.popovers.primary_tlang"))
                                                        .font(theme::medium(11.0))
                                                        .color(theme::text_dim()),
                                                );
                                                ui.add_space(3.0);
                                                let langs = build_tlang_options(&w.translation_languages);
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                                                    let orig_active = self.selected_caption_tlang.is_none();
                                                    if tlang_chip(ui, i18n::t("watch.popovers.original"), orig_active) {
                                                        self.selected_caption_tlang = None;
                                                        subs_changed = true;
                                                        interacted = true;
                                                    }
                                                    for (code, label) in &langs {
                                                        let act = self.selected_caption_tlang.as_deref()
                                                            == Some(code.as_str());
                                                        if tlang_chip(ui, label, act) {
                                                            self.selected_caption_tlang = Some(code.clone());
                                                            subs_changed = true;
                                                            interacted = true;
                                                        }
                                                    }
                                                });
                                            }

                                            ui.add_space(8.0);
                                            ui.separator();
                                            ui.add_space(6.0);
                                            ui.label(
                                                RichText::new(i18n::t("watch.popovers.secondary_sub"))
                                                    .font(theme::medium(11.5))
                                                    .color(theme::text_dim()),
                                            );
                                            ui.add_space(3.0);
                                            if popover_option_row(
                                                ui,
                                                i18n::t("common.off"),
                                                self.secondary_caption_idx.is_none(),
                                            ) {
                                                self.secondary_caption_idx = None;
                                                subs_changed = true;
                                                interacted = true;
                                            }
                                            for (i, c) in w.captions.iter().enumerate() {
                                                let suffix = if c.is_auto {
                                                    i18n::t("watch.popovers.auto_suffix")
                                                } else {
                                                    ""
                                                };
                                                let lang = if c.language_code.is_empty() {
                                                    String::new()
                                                } else {
                                                    format!(" [{}]", c.language_code.to_uppercase())
                                                };
                                                if popover_option_row(
                                                    ui,
                                                    &format!("{}{lang}{suffix}", c.name),
                                                    self.secondary_caption_idx == Some(i),
                                                ) {
                                                    self.secondary_caption_idx = Some(i);
                                                    subs_changed = true;
                                                    interacted = true;
                                                }
                                            }
                                            if self.secondary_caption_idx.is_some() {
                                                ui.add_space(4.0);
                                                ui.label(
                                                    RichText::new(i18n::t("watch.popovers.secondary_tlang"))
                                                        .font(theme::medium(11.0))
                                                        .color(theme::text_dim()),
                                                );
                                                ui.add_space(3.0);
                                                let langs = build_tlang_options(&w.translation_languages);
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                                                    let orig_active = self.secondary_caption_tlang.is_none();
                                                    if tlang_chip(ui, i18n::t("watch.popovers.original"), orig_active) {
                                                        self.secondary_caption_tlang = None;
                                                        subs_changed = true;
                                                        interacted = true;
                                                    }
                                                    for (code, label) in &langs {
                                                        let act = self.secondary_caption_tlang.as_deref()
                                                            == Some(code.as_str());
                                                        if tlang_chip(ui, label, act) {
                                                            self.secondary_caption_tlang = Some(code.clone());
                                                            subs_changed = true;
                                                            interacted = true;
                                                        }
                                                    }
                                                });
                                            }
                                        }
                                        if subs_changed {
                                            self.apply_active_subtitles();
                                        }

                                        ui.add_space(8.0);
                                        ui.separator();
                                        ui.add_space(4.0);
                                        let mut style_changed = false;
                                        ui.label(
                                            RichText::new(i18n::tf(
                                                "watch.popovers.primary_size",
                                                &[("px", &self.sub_font_size.to_string())],
                                            ))
                                            .font(theme::medium(11.5))
                                            .color(theme::text_dim()),
                                        );
                                        if ui
                                            .add(
                                                egui::Slider::new(&mut self.sub_font_size, 24..=80)
                                                    .show_value(false),
                                            )
                                            .changed()
                                        {
                                            style_changed = true;
                                            interacted = true;
                                        }
                                        let mut pct = (self.sub_bg_opacity * 100.0).round() as u32;
                                        ui.label(
                                            RichText::new(i18n::tf(
                                                "watch.popovers.primary_backdrop",
                                                &[("pct", &pct.to_string())],
                                            ))
                                            .font(theme::medium(11.5))
                                            .color(theme::text_dim()),
                                        );
                                        if ui
                                            .add(egui::Slider::new(&mut pct, 0..=100).show_value(false))
                                            .changed()
                                        {
                                            self.sub_bg_opacity = pct as f32 / 100.0;
                                            style_changed = true;
                                            interacted = true;
                                        }
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                                            for col in crate::model::SubtitleColorPreset::ALL {
                                                if tlang_chip(ui, col.label(), self.sub_color == col) {
                                                    self.sub_color = col;
                                                    style_changed = true;
                                                    interacted = true;
                                                }
                                            }
                                        });

                                        ui.add_space(6.0);
                                        ui.label(
                                            RichText::new(i18n::tf(
                                                "watch.popovers.secondary_size",
                                                &[("px", &self.sec_sub_font_size.to_string())],
                                            ))
                                            .font(theme::medium(11.5))
                                            .color(theme::text_dim()),
                                        );
                                        if ui
                                            .add(
                                                egui::Slider::new(&mut self.sec_sub_font_size, 20..=72)
                                                    .show_value(false),
                                            )
                                            .changed()
                                        {
                                            style_changed = true;
                                            interacted = true;
                                        }
                                        let mut sec_pct = (self.sec_sub_bg_opacity * 100.0).round() as u32;
                                        ui.label(
                                            RichText::new(i18n::tf(
                                                "watch.popovers.secondary_backdrop",
                                                &[("pct", &sec_pct.to_string())],
                                            ))
                                            .font(theme::medium(11.5))
                                            .color(theme::text_dim()),
                                        );
                                        if ui
                                            .add(egui::Slider::new(&mut sec_pct, 0..=100).show_value(false))
                                            .changed()
                                        {
                                            self.sec_sub_bg_opacity = sec_pct as f32 / 100.0;
                                            style_changed = true;
                                            interacted = true;
                                        }
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                                            for col in crate::model::SubtitleColorPreset::ALL {
                                                if tlang_chip(ui, col.label(), self.sec_sub_color == col) {
                                                    self.sec_sub_color = col;
                                                    style_changed = true;
                                                    interacted = true;
                                                }
                                            }
                                        });
                                        if style_changed {
                                            self.apply_subtitle_style_all();
                                        }
                                    });
                            }
                            PlayerMenu::SleepTimer => {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(i18n::t("watch.player.sleep_timer"))
                                            .font(theme::semibold(13.5))
                                            .color(Color32::WHITE),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if popover_close_btn(ui) {
                                            self.sleep_editing_seg = None;
                                            self.player_menu = PlayerMenu::None;
                                        }
                                    });
                                });
                                if let Some(rem) = self.sleep_timer_remaining_label() {
                                    ui.add_space(6.0);
                                    Frame::new()
                                        .fill(Color32::from_rgba_unmultiplied(62, 166, 255, 24))
                                        .stroke(Stroke::new(1.0, theme::yt_blue().gamma_multiply(0.45)))
                                        .corner_radius(8)
                                        .inner_margin(Margin::symmetric(10, 6))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                let fade_tag = if self.sleep_fade_active {
                                                    i18n::t("watch.popovers.fading_tag")
                                                } else {
                                                    ""
                                                };
                                                ui.label(
                                                    RichText::new(i18n::tf(
                                                        "watch.popovers.active_rem",
                                                        &[("rem", &rem), ("fade", fade_tag)],
                                                    ))
                                                    .font(theme::medium(12.0))
                                                    .color(theme::yt_blue()),
                                                );
                                                ui.with_layout(
                                                    Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        if ui
                                                            .add(
                                                                egui::Button::new(
                                                                    RichText::new(i18n::t("watch.popovers.turn_off"))
                                                                        .font(theme::medium(11.0))
                                                                        .color(Color32::WHITE),
                                                                )
                                                                .fill(Color32::from_white_alpha(26))
                                                                .corner_radius(6),
                                                            )
                                                            .clicked()
                                                        {
                                                            self.sleep_timer = SleepTimer::Off;
                                                            self.sync_loop_file();
                                                            self.restore_sleep_volume();
                                                            self.toast(i18n::t("watch.popovers.sleep_off_toast"));
                                                            interacted = true;
                                                        }
                                                    },
                                                );
                                            });
                                        });
                                }

                                ui.add_space(8.0);
                                let preset_gap = 6.0_f32;
                                let preset_w = (inner_w - preset_gap * 3.0) / 4.0;
                                // 0 = Off, >0 = minutes, -1 = End of video
                                let p10 = i18n::tf("watch.popovers.sleep_preset_min", &[("mins", "10")]);
                                let p15 = i18n::tf("watch.popovers.sleep_preset_min", &[("mins", "15")]);
                                let p20 = i18n::tf("watch.popovers.sleep_preset_min", &[("mins", "20")]);
                                let p30 = i18n::tf("watch.popovers.sleep_preset_min", &[("mins", "30")]);
                                let p45 = i18n::tf("watch.popovers.sleep_preset_min", &[("mins", "45")]);
                                let p60 = i18n::tf("watch.popovers.sleep_preset_min", &[("mins", "60")]);
                                let rows: [[(&str, i32); 4]; 2] = [
                                    [
                                        (i18n::t("common.off"), 0),
                                        (&p10, 10),
                                        (&p15, 15),
                                        (&p20, 20),
                                    ],
                                    [
                                        (&p30, 30),
                                        (&p45, 45),
                                        (&p60, 60),
                                        (i18n::t("watch.popovers.sleep_end_video"), -1),
                                    ],
                                ];
                                for row in rows {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = preset_gap;
                                        for (lbl, mins) in row {
                                            let active = match mins {
                                                0 => self.sleep_timer == SleepTimer::Off,
                                                -1 => self.sleep_timer == SleepTimer::EndOfVideo,
                                                _ => false,
                                            };
                                            if popover_pill_button(
                                                ui,
                                                vec2(preset_w, 27.0),
                                                lbl,
                                                active,
                                                false,
                                            ) {
                                                self.sleep_editing_seg = None;
                                                self.restore_sleep_volume();
                                                match mins {
                                                    0 => {
                                                        self.sleep_timer = SleepTimer::Off;
                                                        self.toast(i18n::t("watch.popovers.sleep_off_toast"));
                                                    }
                                                    -1 => {
                                                        self.sleep_timer = SleepTimer::EndOfVideo;
                                                        self.toast(i18n::t("watch.popovers.sleep_end_toast"));
                                                    }
                                                    m => {
                                                        let m_u = m as u32;
                                                        self.sleep_pick_h = m_u / 60;
                                                        self.sleep_pick_m = m_u % 60;
                                                        self.sleep_pick_s = 0;
                                                        self.sleep_timer = SleepTimer::Until(
                                                            Instant::now()
                                                                + Duration::from_secs(m as u64 * 60),
                                                        );
                                                        self.toast(i18n::tf(
                                                            "watch.popovers.sleep_min_toast",
                                                            &[("mins", &m.to_string())],
                                                        ));
                                                    }
                                                }
                                                self.sync_loop_file();
                                                self.player_menu = PlayerMenu::None;
                                                interacted = true;
                                            }
                                        }
                                    });
                                    ui.add_space(5.0);
                                }

                                ui.add_space(2.0);
                                ui.separator();
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(i18n::t("watch.popovers.custom_timer"))
                                            .font(theme::medium(11.5))
                                            .color(theme::text_dim()),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.label(
                                            RichText::new(i18n::t("watch.popovers.custom_timer_hint"))
                                                .font(theme::regular(10.5))
                                                .color(theme::text_dim().gamma_multiply(0.8)),
                                        );
                                    });
                                });
                                ui.add_space(6.0);

                                let seg_specs: [(&str, u32); 3] = [
                                    (i18n::t("watch.popovers.unit_hr"), 23),
                                    (i18n::t("watch.popovers.unit_min"), 59),
                                    (i18n::t("watch.popovers.unit_sec"), 59),
                                ];
                                let mut seg_vals =
                                    [self.sleep_pick_h, self.sleep_pick_m, self.sleep_pick_s];
                                let mut nav_move: i32 = 0;
                                let mut confirm_enter = false;
                                if let Some(active_seg) = self.sleep_editing_seg {
                                    ctx.input(|i| {
                                        for ev in &i.events {
                                            if let egui::Event::Text(txt) = ev {
                                                for ch in txt.chars() {
                                                    if ch.is_ascii_digit() {
                                                        self.sleep_seg_buf.push(ch);
                                                        if self.sleep_seg_buf.len() > 2 {
                                                            let start = self.sleep_seg_buf.len() - 2;
                                                            self.sleep_seg_buf =
                                                                self.sleep_seg_buf[start..].to_owned();
                                                        }
                                                        if let Ok(v) = self.sleep_seg_buf.parse::<u32>() {
                                                            seg_vals[active_seg as usize] =
                                                                v.min(seg_specs[active_seg as usize].1);
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        if i.key_pressed(egui::Key::Backspace) {
                                            self.sleep_seg_buf.pop();
                                            seg_vals[active_seg as usize] =
                                                self.sleep_seg_buf.parse::<u32>().unwrap_or(0);
                                        }
                                        if i.key_pressed(egui::Key::ArrowUp) {
                                            let max_v = seg_specs[active_seg as usize].1;
                                            seg_vals[active_seg as usize] =
                                                step_timer_segment(seg_vals[active_seg as usize], 1, max_v);
                                        }
                                        if i.key_pressed(egui::Key::ArrowDown) {
                                            let max_v = seg_specs[active_seg as usize].1;
                                            seg_vals[active_seg as usize] =
                                                step_timer_segment(seg_vals[active_seg as usize], -1, max_v);
                                        }
                                        if i.key_pressed(egui::Key::Tab)
                                            || i.key_pressed(egui::Key::ArrowRight)
                                        {
                                            nav_move = 1;
                                        } else if i.key_pressed(egui::Key::ArrowLeft) {
                                            nav_move = -1;
                                        }
                                        if i.key_pressed(egui::Key::Enter) {
                                            confirm_enter = true;
                                        } else if i.key_pressed(egui::Key::Escape) {
                                            self.sleep_editing_seg = None;
                                        }
                                    });
                                    if nav_move != 0 {
                                        let next = (active_seg as i32 + nav_move).rem_euclid(3) as u8;
                                        self.sleep_editing_seg = Some(next);
                                        self.sleep_seg_buf.clear();
                                    }
                                    if confirm_enter {
                                        self.sleep_editing_seg = None;
                                        self.sleep_seg_buf.clear();
                                    }
                                }

                                // Draw HH : MM : SS columns centered symmetrically across full inner_w
                                let seg_box_w = 64.0_f32;
                                let colon_w = 22.0_f32;
                                let group_w = seg_box_w * 3.0 + colon_w * 2.0;
                                let side_pad = ((inner_w - group_w) * 0.5).floor().max(0.0);

                                // Up chevron row
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 0.0;
                                    ui.add_space(side_pad);
                                    for idx in 0..3 {
                                        if idx > 0 {
                                            ui.add_space(colon_w);
                                        }
                                        if timer_arrow_button(ui, ("sleep_up", idx), seg_box_w, true) {
                                            self.sleep_editing_seg = None;
                                            seg_vals[idx] =
                                                step_timer_segment(seg_vals[idx], 1, seg_specs[idx].1);
                                            interacted = true;
                                        }
                                    }
                                    ui.add_space(side_pad);
                                });
                                ui.add_space(4.0);

                                // Framed digit readout with pill-drag + scroll + click-to-type
                                Frame::new()
                                    .fill(Color32::from_rgb(32, 32, 37))
                                    .stroke(Stroke::new(1.0, Color32::from_white_alpha(24)))
                                    .corner_radius(10)
                                    .inner_margin(Margin::symmetric(0, 6))
                                    .show(ui, |ui| {
                                        ui.allocate_ui_with_layout(
                                            vec2(inner_w, 46.0),
                                            Layout::left_to_right(Align::Center),
                                            |ui| {
                                                ui.spacing_mut().item_spacing.x = 0.0;
                                                ui.add_space(side_pad);
                                                for idx in 0..3 {
                                                    if idx > 0 {
                                                        let (crect, _) = ui.allocate_exact_size(
                                                            vec2(colon_w, 46.0),
                                                            Sense::hover(),
                                                        );
                                                        ui.painter().text(
                                                            crect.center() - vec2(0.0, 2.0),
                                                            Align2::CENTER_CENTER,
                                                            ":",
                                                            egui::FontId::proportional(24.0),
                                                            theme::text_dim(),
                                                        );
                                                    }
                                                    let changed = draw_timer_segment_box(
                                                        ui,
                                                        ctx,
                                                        idx as u8,
                                                        seg_box_w,
                                                        &mut seg_vals[idx],
                                                        seg_specs[idx].1,
                                                        &mut self.sleep_editing_seg,
                                                        &mut self.sleep_seg_buf,
                                                    );
                                                    if changed {
                                                        interacted = true;
                                                    }
                                                }
                                                ui.add_space(side_pad);
                                            },
                                        );
                                    });

                                ui.add_space(4.0);
                                // Down chevron row
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 0.0;
                                    ui.add_space(side_pad);
                                    for idx in 0..3 {
                                        if idx > 0 {
                                            ui.add_space(colon_w);
                                        }
                                        if timer_arrow_button(ui, ("sleep_dn", idx), seg_box_w, false) {
                                            self.sleep_editing_seg = None;
                                            seg_vals[idx] =
                                                step_timer_segment(seg_vals[idx], -1, seg_specs[idx].1);
                                            interacted = true;
                                        }
                                    }
                                    ui.add_space(side_pad);
                                });
                                // Subtle unit labels (hr / min / sec)
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 0.0;
                                    ui.add_space(side_pad);
                                    for (idx, (unit, _)) in seg_specs.iter().enumerate() {
                                        if idx > 0 {
                                            ui.add_space(colon_w);
                                        }
                                        let (lrect, _) =
                                            ui.allocate_exact_size(vec2(seg_box_w, 14.0), Sense::hover());
                                        ui.painter().text(
                                            lrect.center(),
                                            Align2::CENTER_CENTER,
                                            *unit,
                                            theme::regular(10.5),
                                            theme::text_dim().gamma_multiply(0.75),
                                        );
                                    }
                                    ui.add_space(side_pad);
                                });

                                self.sleep_pick_h = seg_vals[0];
                                self.sleep_pick_m = seg_vals[1];
                                self.sleep_pick_s = seg_vals[2];

                                ui.add_space(8.0);
                                let total_secs = segments_to_secs(
                                    self.sleep_pick_h,
                                    self.sleep_pick_m,
                                    self.sleep_pick_s,
                                );
                                let start_label = if total_secs == 0 {
                                    i18n::t("watch.popovers.set_duration_above").to_owned()
                                } else {
                                    i18n::tf(
                                        "watch.popovers.start_timer",
                                        &[("dur", &format_duration(total_secs as f64))],
                                    )
                                };
                                let (btn_rect, btn_resp) = ui.allocate_exact_size(
                                    vec2(inner_w, 34.0),
                                    if total_secs > 0 {
                                        Sense::click()
                                    } else {
                                        Sense::hover()
                                    },
                                );
                                if total_secs > 0 && btn_resp.hovered() {
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                }
                                let btn_fill = if total_secs == 0 {
                                    theme::chip()
                                } else if btn_resp.hovered() {
                                    Color32::from_rgb(92, 182, 255)
                                } else {
                                    theme::yt_blue()
                                };
                                ui.painter().rect_filled(btn_rect, 8.0, btn_fill);
                                ui.painter().text(
                                    btn_rect.center(),
                                    Align2::CENTER_CENTER,
                                    &start_label,
                                    theme::semibold(12.5),
                                    if total_secs > 0 {
                                        Color32::from_rgb(15, 15, 15)
                                    } else {
                                        theme::text_dim()
                                    },
                                );
                                if btn_resp.clicked() && total_secs > 0 {
                                    self.sleep_editing_seg = None;
                                    self.restore_sleep_volume();
                                    self.sleep_timer = SleepTimer::Until(
                                        Instant::now() + Duration::from_secs(total_secs),
                                    );
                                    self.sync_loop_file();
                                    self.player_menu = PlayerMenu::None;
                                    self.toast(i18n::tf(
                                        "watch.popovers.sleep_set_for",
                                        &[("dur", &format_duration(total_secs as f64))],
                                    ));
                                    interacted = true;
                                }

                                ui.add_space(6.0);
                                ui.separator();
                                ui.add_space(4.0);
                                if popover_toggle_row(
                                    ui,
                                    i18n::t("watch.popovers.fade_audio_gentle"),
                                    self.sleep_fade_enabled,
                                ) {
                                    self.sleep_fade_enabled = !self.sleep_fade_enabled;
                                    if !self.sleep_fade_enabled {
                                        self.restore_sleep_volume();
                                    }
                                    interacted = true;
                                }
                            }
                            PlayerMenu::None => {}
                        }
                    });
            });

        // Close popover cleanly when clicking outside (ignore drag releases whose press began inside)
        let started_inside = ctx
            .input(|i| i.pointer.press_origin())
            .is_some_and(|o| area_resp.response.rect.contains(o));
        let clicked_outside = !just_toggled
            && !started_inside
            && !egui::Popup::is_any_open(ctx)
            && ctx.input(|i| i.pointer.any_released())
            && ctx
                .input(|i| i.pointer.interact_pos())
                .is_none_or(|p| !area_resp.response.rect.contains(p));
        if clicked_outside {
            self.sleep_editing_seg = None;
            self.player_menu = PlayerMenu::None;
            interacted = true;
        }

        interacted || area_resp.response.hovered() || area_resp.response.clicked()
    }
}

fn popover_close_btn(ui: &mut egui::Ui) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if hover_t > 0.01 {
        ui.painter().circle_filled(
            rect.center(),
            12.0,
            Color32::from_white_alpha((28.0 * hover_t) as u8),
        );
    }
    theme::draw_icon_centered(
        ui.painter(),
        rect.center(),
        icon::X,
        13.0,
        if resp.hovered() {
            Color32::WHITE
        } else {
            theme::text_dim()
        },
    );
    resp.clicked()
}

fn popover_option_row(ui: &mut egui::Ui, label: &str, selected: bool) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 30.0), Sense::click());
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let fill = if selected {
        theme::yt_blue().gamma_multiply(0.16)
    } else if hover_t > 0.01 {
        Color32::from_white_alpha((20.0 * hover_t) as u8)
    } else {
        Color32::TRANSPARENT
    };
    if fill != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, 7.0, fill);
    }
    if selected {
        theme::draw_icon_centered(
            ui.painter(),
            pos2(rect.left() + 14.0, rect.center().y),
            icon::CHECK,
            13.0,
            theme::yt_blue(),
        );
    }
    let text_col = if selected {
        Color32::WHITE
    } else {
        theme::text()
    };
    ui.painter().text(
        pos2(rect.left() + 28.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        if selected {
            theme::semibold(12.5)
        } else {
            theme::medium(12.5)
        },
        text_col,
    );
    resp.clicked()
}

fn popover_toggle_row(ui: &mut egui::Ui, label: &str, on: bool) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 30.0), Sense::click());
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if hover_t > 0.01 {
        ui.painter().rect_filled(
            rect,
            7.0,
            Color32::from_white_alpha((18.0 * hover_t) as u8),
        );
    }
    ui.painter().text(
        pos2(rect.left() + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        theme::medium(12.0),
        if on { Color32::WHITE } else { theme::text() },
    );

    let on_t = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("sw"), on, 0.14);
    let sw_rect = Rect::from_center_size(pos2(rect.right() - 22.0, rect.center().y), vec2(32.0, 18.0));
    let track_col = if on {
        theme::yt_blue()
    } else {
        Color32::from_white_alpha(38)
    };
    ui.painter().rect_filled(sw_rect, 9.0, track_col);
    let knob_x = sw_rect.left() + 9.0 + on_t * 14.0;
    ui.painter()
        .circle_filled(pos2(knob_x, sw_rect.center().y), 6.5, Color32::WHITE);

    resp.clicked()
}

#[derive(Clone, Copy)]
enum YtMenuIcon {
    AudioOnly,
    Equalizer,
    Bookmark,
    Aspect,
    Ambient,
    AudioTrack,
    Captions,
    Speed,
    Quality,
    Repeat,
    RepeatOne,
    Loop,
    Stats,
}

pub(super) fn draw_repeat_icon(painter: &egui::Painter, c: egui::Pos2, one: bool, col: Color32) {
    let st = Stroke::new(1.4, col);
    // Top rail pointing right
    painter.line_segment([pos2(c.x - 5.5, c.y - 3.0), pos2(c.x + 5.0, c.y - 3.0)], st);
    painter.line_segment([pos2(c.x + 2.5, c.y - 5.2), pos2(c.x + 5.2, c.y - 3.0)], st);
    painter.line_segment([pos2(c.x + 2.5, c.y - 0.8), pos2(c.x + 5.2, c.y - 3.0)], st);
    painter.line_segment([pos2(c.x - 5.5, c.y - 3.0), pos2(c.x - 5.5, c.y - 0.6)], st);
    // Bottom rail pointing left
    painter.line_segment([pos2(c.x + 5.5, c.y + 3.0), pos2(c.x - 5.0, c.y + 3.0)], st);
    painter.line_segment([pos2(c.x - 2.5, c.y + 0.8), pos2(c.x - 5.2, c.y + 3.0)], st);
    painter.line_segment([pos2(c.x - 2.5, c.y + 5.2), pos2(c.x - 5.2, c.y + 3.0)], st);
    painter.line_segment([pos2(c.x + 5.5, c.y + 3.0), pos2(c.x + 5.5, c.y + 0.6)], st);
    if one {
        painter.text(c, Align2::CENTER_CENTER, "1", theme::bold(6.8), col);
    }
}

pub(super) fn draw_shuffle_icon(painter: &egui::Painter, c: egui::Pos2, col: Color32) {
    let st = Stroke::new(1.4, col);
    // Crossing diagonal paths
    painter.line_segment([pos2(c.x - 5.5, c.y - 3.5), pos2(c.x - 1.5, c.y - 3.5)], st);
    painter.line_segment([pos2(c.x - 1.5, c.y - 3.5), pos2(c.x + 2.0, c.y + 3.5)], st);
    painter.line_segment([pos2(c.x + 2.0, c.y + 3.5), pos2(c.x + 5.5, c.y + 3.5)], st);
    painter.line_segment([pos2(c.x + 3.2, c.y + 1.5), pos2(c.x + 5.5, c.y + 3.5)], st);
    painter.line_segment([pos2(c.x + 3.2, c.y + 5.5), pos2(c.x + 5.5, c.y + 3.5)], st);

    painter.line_segment([pos2(c.x - 5.5, c.y + 3.5), pos2(c.x - 1.5, c.y + 3.5)], st);
    painter.line_segment([pos2(c.x - 1.5, c.y + 3.5), pos2(c.x + 2.0, c.y - 3.5)], st);
    painter.line_segment([pos2(c.x + 2.0, c.y - 3.5), pos2(c.x + 5.5, c.y - 3.5)], st);
    painter.line_segment([pos2(c.x + 3.2, c.y - 5.5), pos2(c.x + 5.5, c.y - 3.5)], st);
    painter.line_segment([pos2(c.x + 3.2, c.y - 1.5), pos2(c.x + 5.5, c.y - 3.5)], st);
}

fn draw_yt_menu_icon(painter: &egui::Painter, c: egui::Pos2, kind: YtMenuIcon, col: Color32) {
    let st = Stroke::new(1.45, col);
    match kind {
        YtMenuIcon::AudioOnly => {
            theme::draw_icon_centered(painter, c, icon::HEADPHONES, 15.0, col);
        }
        YtMenuIcon::Equalizer | YtMenuIcon::Quality => {
            // 3 horizontal slider bars with tiny knobs (matches YouTube Settings sliders)
            let rows = [(-4.2_f32, -2.5_f32), (0.0, 2.5), (4.2, -1.2)];
            for (dy, kx) in rows {
                let y = c.y + dy;
                painter.line_segment([pos2(c.x - 6.5, y), pos2(c.x + 6.5, y)], st);
                painter.circle_filled(pos2(c.x + kx, y), 2.1, col);
            }
        }
        YtMenuIcon::Aspect => {
            let r = Rect::from_center_size(c, vec2(13.0, 9.5));
            painter.rect_stroke(r, 2.0, st, egui::StrokeKind::Middle);
            let inner = Rect::from_center_size(c, vec2(8.5, 13.0));
            painter.rect_stroke(
                inner,
                1.5,
                Stroke::new(1.1, col.gamma_multiply(0.7)),
                egui::StrokeKind::Middle,
            );
        }
        YtMenuIcon::Ambient => {
            // Sunburst / ambient glow icon
            painter.circle_stroke(c, 3.2, st);
            for k in 0..8 {
                let a = (k as f32) * std::f32::consts::FRAC_PI_4;
                let p0 = pos2(c.x + a.cos() * 5.2, c.y + a.sin() * 5.2);
                let p1 = pos2(c.x + a.cos() * 7.0, c.y + a.sin() * 7.0);
                painter.line_segment([p0, p1], Stroke::new(1.3, col));
            }
        }
        YtMenuIcon::AudioTrack => {
            theme::draw_icon_centered(painter, c, icon::VOLUME_2, 15.0, col);
        }
        YtMenuIcon::Captions => {
            let r = Rect::from_center_size(c, vec2(14.5, 10.5));
            painter.rect_stroke(r, 2.0, st, egui::StrokeKind::Middle);
            painter.text(
                c,
                Align2::CENTER_CENTER,
                "CC",
                theme::bold(6.5),
                col,
            );
        }
        YtMenuIcon::Speed => {
            // Speedometer half-arc + needle
            let steps = 12;
            let pts: Vec<egui::Pos2> = (0..=steps)
                .map(|k| {
                    let a = std::f32::consts::PI * (1.0 + k as f32 / steps as f32);
                    pos2(c.x + 6.2 * a.cos(), c.y + 2.5 + 6.2 * a.sin())
                })
                .collect();
            painter.add(egui::Shape::line(pts, st));
            painter.line_segment([pos2(c.x, c.y + 2.5), pos2(c.x + 3.2, c.y - 2.2)], st);
            painter.circle_filled(pos2(c.x, c.y + 2.5), 1.5, col);
        }
        YtMenuIcon::Bookmark => {
            let points = [(-5., -7.), (5., -7.), (5., 7.), (0., 3.), (-5., 7.), (-5., -7.)];
            painter.add(egui::Shape::line(
                points.into_iter().map(|(x, y)| c + vec2(x, y)).collect(), st,
            ));
        }
        YtMenuIcon::Repeat => draw_repeat_icon(painter, c, false, col),
        YtMenuIcon::RepeatOne => draw_repeat_icon(painter, c, true, col),
        YtMenuIcon::Loop => {
            let r = Rect::from_center_size(c, vec2(13.0, 9.0));
            painter.rect_stroke(r, 3.5, st, egui::StrokeKind::Middle);
            painter.text(c, Align2::CENTER_CENTER, "AB", theme::bold(5.8), col);
        }
        YtMenuIcon::Stats => {
            // Mini bar-chart icon
            for (dx, h) in [(-4.2_f32, 5.0_f32), (0.0, 9.5), (4.2, 7.0)] {
                painter.line_segment(
                    [pos2(c.x + dx, c.y + 5.0), pos2(c.x + dx, c.y + 5.0 - h)],
                    Stroke::new(2.0, col),
                );
            }
        }
    }
}

fn popover_yt_menu_row(
    ui: &mut egui::Ui,
    ico: YtMenuIcon,
    label: &str,
    value: &str,
    accent: bool,
) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 36.0), Sense::click());
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if hover_t > 0.01 {
        ui.painter().rect_filled(
            rect,
            8.0,
            Color32::from_white_alpha((22.0 * hover_t) as u8),
        );
    }
    draw_yt_menu_icon(
        ui.painter(),
        pos2(rect.left() + 18.0, rect.center().y),
        ico,
        Color32::from_rgb(235, 235, 238),
    );
    ui.painter().text(
        pos2(rect.left() + 36.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        theme::medium(12.5),
        Color32::WHITE,
    );
    let chevron_x = rect.right() - 12.0;
    ui.painter().text(
        pos2(chevron_x - 10.0, rect.center().y),
        Align2::RIGHT_CENTER,
        value,
        theme::regular(12.0),
        if accent {
            Color32::WHITE
        } else {
            theme::text_dim()
        },
    );
    let cy = rect.center().y;
    let stroke = Stroke::new(1.5, theme::text_dim());
    ui.painter()
        .line_segment([pos2(chevron_x - 3.0, cy - 3.8), pos2(chevron_x + 1.2, cy)], stroke);
    ui.painter()
        .line_segment([pos2(chevron_x + 1.2, cy), pos2(chevron_x - 3.0, cy + 3.8)], stroke);
    resp.clicked()
}

fn popover_submenu_header(ui: &mut egui::Ui, title: &str) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 34.0), Sense::click());
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if hover_t > 0.01 {
        ui.painter().rect_filled(
            rect,
            8.0,
            Color32::from_white_alpha((20.0 * hover_t) as u8),
        );
    }
    let cx = rect.left() + 16.0;
    let cy = rect.center().y;
    let stroke = Stroke::new(1.7, Color32::WHITE);
    ui.painter()
        .line_segment([pos2(cx + 2.5, cy - 4.5), pos2(cx - 2.2, cy)], stroke);
    ui.painter()
        .line_segment([pos2(cx - 2.2, cy), pos2(cx + 2.5, cy + 4.5)], stroke);
    ui.painter().text(
        pos2(rect.left() + 34.0, cy),
        Align2::LEFT_CENTER,
        title,
        theme::semibold(13.0),
        Color32::WHITE,
    );
    ui.add_space(2.0);
    let sep_y = ui.cursor().top();
    ui.painter().line_segment(
        [pos2(rect.left(), sep_y), pos2(rect.right(), sep_y)],
        Stroke::new(1.0, Color32::from_white_alpha(24)),
    );
    ui.add_space(4.0);
    resp.clicked()
}

fn popover_quality_row(
    ui: &mut egui::Ui,
    label: &str,
    badge: Option<&str>,
    selected: bool,
    tooltip: &str,
) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 34.0), Sense::click());
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if hover_t > 0.01 {
        ui.painter().rect_filled(
            rect,
            8.0,
            Color32::from_white_alpha((22.0 * hover_t) as u8),
        );
    }
    if selected {
        theme::draw_icon_centered(
            ui.painter(),
            pos2(rect.left() + 18.0, rect.center().y),
            icon::CHECK,
            14.5,
            Color32::WHITE,
        );
    }
    let font = if selected {
        theme::semibold(13.0)
    } else {
        theme::medium(13.0)
    };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, Color32::WHITE);
    let text_pos = pos2(rect.left() + 38.0, rect.center().y - galley.size().y * 0.5);
    let label_right = text_pos.x + galley.size().x;
    ui.painter().galley(text_pos, galley, Color32::WHITE);
    if let Some(b) = badge {
        ui.painter().text(
            pos2(label_right + 5.0, rect.center().y - 1.5),
            Align2::LEFT_CENTER,
            b,
            theme::bold(9.5),
            if b == "4K" {
                Color32::from_rgb(255, 220, 120)
            } else {
                theme::text_dim()
            },
        );
    }
    if !tooltip.is_empty() {
        resp.on_hover_text(tooltip).clicked()
    } else {
        resp.clicked()
    }
}

pub(super) fn dedup_quality_tiers(formats: &[crate::model::VideoFormat]) -> Vec<(usize, u32, bool)> {
    let mut tiers: Vec<(usize, u32, bool, u64)> = Vec::new();
    for (idx, f) in formats.iter().enumerate() {
        let qc = f.quality_class();
        if qc == 0 {
            continue;
        }
        let hfps = f.fps > 45;
        let score = f.bitrate.max(1);
        if let Some(slot) = tiers.iter_mut().find(|t| t.1 == qc && t.2 == hfps) {
            if score > slot.3 {
                slot.0 = idx;
                slot.3 = score;
            }
        } else {
            tiers.push((idx, qc, hfps, score));
        }
    }
    tiers.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.2.cmp(&a.2)));
    tiers.into_iter().map(|(i, qc, hfps, _)| (i, qc, hfps)).collect()
}

pub(super) fn step_timer_segment(val: u32, delta: i32, max_val: u32) -> u32 {
    let modulo = max_val as i32 + 1;
    (val as i32 + delta).rem_euclid(modulo) as u32
}

pub(super) fn segments_to_secs(h: u32, m: u32, s: u32) -> u64 {
    h as u64 * 3600 + m as u64 * 60 + s as u64
}

fn timer_arrow_button(ui: &mut egui::Ui, id_salt: (&str, usize), width: f32, up: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 20.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        ui.painter()
            .rect_filled(rect, 6.0, Color32::from_white_alpha(20));
    }
    let col = if resp.hovered() {
        Color32::WHITE
    } else {
        theme::text_dim()
    };
    let c = rect.center();
    let dy = if up { -2.5 } else { 2.5 };
    let stroke = Stroke::new(1.6, col);
    ui.painter().line_segment([c + vec2(-5.5, -dy), c + vec2(0.0, dy)], stroke);
    ui.painter().line_segment([c + vec2(0.0, dy), c + vec2(5.5, -dy)], stroke);
    let _ = id_salt;
    resp.clicked()
}

#[allow(clippy::too_many_arguments)]
fn draw_timer_segment_box(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    seg_idx: u8,
    width: f32,
    value: &mut u32,
    max_val: u32,
    editing_seg: &mut Option<u8>,
    seg_buf: &mut String,
) -> bool {
    let id = ui.make_persistent_id(("sleep_seg_box", seg_idx));
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 46.0), Sense::click_and_drag());
    let editing = *editing_seg == Some(seg_idx);
    let mut changed = false;

    if resp.dragged() {
        *editing_seg = None;
        ctx.set_cursor_icon(CursorIcon::ResizeVertical);
        let accum_id = id.with("drag_y");
        let dy = -resp.drag_delta().y;
        let step_px = 10.0_f32;
        let mut accum = ui.data(|d| d.get_temp::<f32>(accum_id)).unwrap_or(0.0) + dy;
        let steps = (accum / step_px).trunc() as i32;
        if steps != 0 {
            accum -= steps as f32 * step_px;
            *value = step_timer_segment(*value, steps, max_val);
            changed = true;
        }
        ui.data_mut(|d| d.insert_temp(accum_id, accum));
    } else {
        ui.data_mut(|d| d.insert_temp(id.with("drag_y"), 0.0_f32));
        if resp.hovered() {
            ctx.set_cursor_icon(CursorIcon::ResizeVertical);
        }
    }

    if resp.hovered() {
        let wheel_y = ctx.input(|i| i.smooth_scroll_delta.y);
        if wheel_y.abs() > 0.01 {
            *editing_seg = None;
            let s_id = id.with("wheel_y");
            let mut accum = ui.data(|d| d.get_temp::<f32>(s_id)).unwrap_or(0.0) + wheel_y;
            if accum.abs() >= 18.0 {
                let step = accum.signum() as i32;
                accum = 0.0;
                *value = step_timer_segment(*value, step, max_val);
                changed = true;
            }
            ui.data_mut(|d| d.insert_temp(s_id, accum));
        }
    }

    if resp.clicked() && !resp.drag_stopped() {
        if editing {
            *editing_seg = None;
            seg_buf.clear();
        } else {
            *editing_seg = Some(seg_idx);
            seg_buf.clear();
        }
        changed = true;
    }

    let bg = if editing {
        Color32::from_rgb(46, 48, 58)
    } else if resp.hovered() || resp.dragged() {
        Color32::from_rgb(42, 42, 49)
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, 7.0, bg);
    }
    if editing {
        ui.painter()
            .rect_stroke(rect, 7.0, Stroke::new(1.5, theme::yt_blue()), egui::StrokeKind::Inside);
    }

    let text_col = if editing || resp.hovered() || resp.dragged() {
        Color32::WHITE
    } else {
        Color32::from_rgb(205, 207, 214)
    };
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        format!("{:02}", *value),
        egui::FontId::proportional(25.0),
        text_col,
    );
    changed
}

pub(super) fn popover_pill_button(
    ui: &mut egui::Ui,
    size: Vec2,
    label: &str,
    active: bool,
    danger: bool,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let fill = if active {
        Color32::from_rgb(241, 241, 241)
    } else if resp.hovered() {
        Color32::from_rgb(56, 56, 64)
    } else {
        theme::chip()
    };
    ui.painter().rect_filled(rect, 7.0, fill);
    let col = if active {
        Color32::from_rgb(15, 15, 15)
    } else if danger {
        theme::YT_RED
    } else {
        theme::text()
    };
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        theme::medium(11.0),
        col,
    );
    resp.clicked()
}

fn tlang_chip(ui: &mut egui::Ui, label: &str, active: bool) -> bool {
    let resp = ui.add(
        egui::Button::new(
            RichText::new(label)
                .font(theme::medium(10.5))
                .color(if active {
                    Color32::from_rgb(15, 15, 15)
                } else {
                    theme::text()
                }),
        )
        .min_size(vec2(0.0, 22.0))
        .fill(if active {
            Color32::from_rgb(241, 241, 241)
        } else {
            theme::chip()
        })
        .corner_radius(6),
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn build_tlang_options(yt_langs: &[(String, String)]) -> Vec<(String, String)> {
    const COMMON: &[(&str, &str)] = &[
        ("en", "EN"),
        ("id", "ID"),
        ("ja", "JA"),
        ("ko", "KO"),
        ("es", "ES"),
        ("fr", "FR"),
        ("de", "DE"),
        ("pt", "PT"),
        ("zh-Hans", "ZH"),
        ("ar", "AR"),
        ("hi", "HI"),
        ("ru", "RU"),
    ];
    let mut out = Vec::new();
    for (code, short) in COMMON {
        out.push(((*code).to_owned(), (*short).to_owned()));
    }
    if yt_langs.is_empty() {
        return out;
    }
    // Keep common quick codes while ensuring only valid/known codes or extra top languages are reachable
    for (code, name) in yt_langs.iter().take(6) {
        if !out.iter().any(|(c, _)| c == code) {
            let short = name.chars().take(10).collect::<String>();
            out.push((code.clone(), short));
        }
    }
    out
}
