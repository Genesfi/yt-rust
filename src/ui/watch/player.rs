use std::time::{Duration, Instant};

use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, Frame, Layout, Margin, Rect, RichText,
    Sense, Stroke, Vec2, pos2, vec2,
};

use crate::audio_viz::NUM_BANDS;
use crate::autocut::{AutoCutKind, AutoCutSource};
use crate::backend::Request;
use crate::i18n;
use crate::model::{SpectrumTheme, SponsorAction};
use crate::mpv::{AMB_GRID_H, AMB_GRID_W, LiveAmbientSnapshot};
use crate::theme::{self, icon};
use crate::ui::cards::{clamp_two_lines, draw_avatar, draw_members_badge};
use crate::ui::state::RightTab;
use crate::ui::{HudIcon, PlayerMenu, SleepTimer, YtApp, format_duration};

use super::popovers::popover_pill_button;
use super::shorts::draw_shorts_bottom_shimmer;

impl YtApp {
    pub(super) fn draw_video_surface(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        size: Vec2,
        is_fullscreen: bool,
        is_shorts: bool,
    ) {
        let _ = self.draw_video_surface_inner(ui, ctx, size, is_fullscreen, is_shorts);
    }

    pub(super) fn draw_video_surface_inner(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        size: Vec2,
        is_fullscreen: bool,
        is_shorts: bool,
    ) -> Option<(String, String)> {
        let mut open_channel: Option<(String, String)> = None;
        let is_sliding_short = is_shorts && self.shorts_slide_anim.is_some();
        let radius = if is_fullscreen || (!is_shorts && self.theater_mode) {
            0.0
        } else if is_shorts {
            14.0
        } else {
            12.0
        };
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        if !is_sliding_short {
            if let Some((access, checking)) = self.video_access_overlay() {
                let id = self.active_watch_id.as_deref()
                    .or_else(|| self.watch.as_ref().map(|w| w.id.as_str()));
                if access.draw(ui, rect, radius, id, false, checking) && !checking {
                    self.reload_active_stream();
                }
                if resp.double_clicked() && !is_shorts {
                    self.toggle_fullscreen(ctx);
                }
                return open_channel;
            }
        }
        let use_video_ambilight = !self.playback.native_window && self.ambient_mode == crate::model::AmbientMode::VideoAmbilight
            && self.ambient_glow
            && !is_fullscreen
            && !is_shorts
            && !is_sliding_short
            && !self.audio_only_mode
            && self.watch.is_some();
        if let Some(mpv) = &self.mpv {
            if use_video_ambilight {
                mpv.set_ambient_capture(true);
            } else {
                mpv.set_tab_ambient_capture(!self.playback.native_window && !is_fullscreen && !is_shorts && !self.audio_only_mode
                    && self.watch.is_some() && super::tab_ambient::player_enabled(self.tab_glow)
                    && super::tab_ambient::needs_video(self.tab_glow));
            }
        }
        if !is_fullscreen && self.ambient_glow && self.watch.is_some() && !is_sliding_short {
            let live_snap = if use_video_ambilight {
                self.mpv.as_ref().and_then(|m| m.live_ambient_snapshot())
            } else {
                None
            };
            if let Some(snap) = &live_snap {
                paint_video_ambilight_glow(
                    ui.painter(),
                    ctx,
                    rect,
                    snap,
                    self.ambient_opacity,
                    self.playback.paused,
                );
            } else {
                paint_smooth_ambient_glow(
                    ui.painter(),
                    ctx,
                    rect,
                    radius,
                    self.ambient_palette,
                    self.ambient_prev_palette,
                    self.ambient_changed_at,
                    self.ambient_opacity,
                    self.playback.paused,
                );
            }
        }
        ui.painter().rect_filled(rect, radius, Color32::BLACK);

        let mut audio_overlay_hit = false;
        let waiting_msg = (!is_shorts)
            .then(|| {
                self.watch
                    .as_ref()
                    .and_then(|w| w.upcoming_waiting_message.clone())
            })
            .flatten();
        if let Some(msg) = waiting_msg {
            let active_vid = self
                .active_watch_id
                .as_deref()
                .or_else(|| self.watch.as_ref().map(|w| w.id.as_str()))
                .map(str::to_owned);
            if let Some(vid) = active_vid
                .as_deref()
                .filter(|v| !v.is_empty() && !v.starts_with("local:"))
            {
                let thumb_url = format!("https://i.ytimg.com/vi/{vid}/hqdefault.jpg");
                theme::paint_image_cover_rounded(ui, &thumb_url, rect, radius.round() as u8);
            }
            let manual_check = draw_waiting_room_overlay(ui, ctx, rect, radius, &msg);
            if manual_check && self.check_waiting_room() {
                self.toast(i18n::t("watch.player.checking_stream"));
                ctx.request_repaint();
            }
            return open_channel;
        }
        if let Some(mpv) = &self.mpv {
            let has_fresh_frame = mpv.has_fresh_frame();
            if is_shorts && (is_sliding_short || self.watch.is_none() || !has_fresh_frame) {
                let thumb = self.shorts_queue.get(self.shorts_idx).map(|q| {
                    if !q.thumbnail_url.is_empty() {
                        q.thumbnail_url.clone()
                    } else {
                        format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", q.id)
                    }
                });
                if let Some(thumb) = thumb {
                    theme::paint_image_cover_rounded(ui, &thumb, rect, radius.round() as u8);
                }
            } else if !is_shorts
                && !self.audio_only_mode
                && (self.watch_loading || !has_fresh_frame)
            {
                let active_vid = self
                    .active_watch_id
                    .as_deref()
                    .or_else(|| self.watch.as_ref().map(|w| w.id.as_str()));
                if let Some(vid) = active_vid.filter(|v| !v.is_empty() && !v.starts_with("local:"))
                {
                    let thumb_url = format!("https://i.ytimg.com/vi/{vid}/hqdefault.jpg");
                    theme::paint_image_cover_rounded(ui, &thumb_url, rect, radius.round() as u8);
                }
            }
            if self.playback.native_window && !is_shorts {
                ui.painter().rect_filled(rect, radius, Color32::from_rgb(16, 16, 18));
                ui.painter().text(
                    rect.center(), Align2::CENTER_CENTER, i18n::t("watch.popovers.d3d_notice"),
                    theme::semibold(14.0), Color32::WHITE,
                );
            } else if self.watch.is_some() && !self.watch_loading && !self.audio_only_mode {
                // Always run the GL callback so mpv decodes & uploads frame #1 immediately
                // (render_into_egui clears the FBO on every load and suppresses blitting until fresh_frame_ready).
                // Only remove the corner where the first tab actually meets the video.
                let joined = !is_fullscreen && !is_shorts && ctx.data(|d| {
                    d.get_temp::<super::TabBarScrollState>(egui::Id::unique("player_tabs_scroll_state"))
                        .and_then(|state| state.joined_corner)
                        .is_some_and(|corner| corner.distance(rect.min) < 1.5)
                });
                ui.painter().add(mpv.render_handle().paint_video(rect, radius, radius, joined));
                // Subtle dip-to-dark fade during Transcript Auto-Cut / AI Cut seeks so jump-cuts feel smooth
                if !is_shorts
                    && self.autocut.is_active()
                    && self.autocut_config.visual_fade
                    && self.autocut.visual_dim > 0.005
                {
                    let dim_a =
                        (self.autocut.visual_dim.clamp(0.0, 1.0) * 0.68 * 255.0).round() as u8;
                    ui.painter()
                        .rect_filled(rect, radius, Color32::from_black_alpha(dim_a));
                }
            }
            if !is_shorts && self.audio_only_mode {
                if let Some(w) = self.watch.clone() {
                    if !w.id.starts_with("local:") {
                        let thumb_url = format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", w.id);
                        theme::paint_image_cover_rounded(ui, &thumb_url, rect, radius.round() as u8);
                    }
                    ui.painter().rect_filled(
                        rect,
                        radius,
                        Color32::from_rgba_unmultiplied(8, 10, 14, 184),
                    );
                    if self.audio_spectrum_enabled {
                        let (bands, wave) = self.audio_spectrum.snapshot(self.playback.paused);
                        if !self.playback.paused
                            || bands.iter().any(|&b| b > 0.01)
                            || wave.iter().any(|&v| v > 0.01)
                        {
                            ctx.request_repaint_after(Duration::from_millis(16));
                        }
                        paint_audio_spectrum(
                            ui,
                            ctx,
                            rect,
                            radius,
                            &bands,
                            &wave,
                            self.audio_spectrum_theme,
                            self.ambient_palette,
                        );
                    }
                    // Compact floating top bar so center artwork + visualizer stay unobstructed
                    let bar_rect = Rect::from_min_max(
                        pos2(rect.left() + 12.0, rect.top() + 12.0),
                        pos2((rect.right() - 12.0).max(rect.left() + 200.0), rect.top() + 44.0),
                    );
                    if ctx
                        .input(|i| i.pointer.hover_pos())
                        .is_some_and(|p| bar_rect.contains(p))
                    {
                        audio_overlay_hit = true;
                    }
                    let mut top_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(bar_rect)
                            .layout(Layout::left_to_right(Align::Center)),
                    );
                    top_ui.set_clip_rect(top_ui.clip_rect().intersect(rect));
                    let codec_lbl = if self.playback.audio_codec.is_empty() {
                        i18n::t("watch.player.audio_only").to_owned()
                    } else {
                        i18n::tf(
                            "watch.player.audio_codec",
                            &[("codec", &self.playback.audio_codec)],
                        )
                    };
                    let info_pill = Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(16, 18, 24, 195))
                        .stroke(Stroke::new(1.0, Color32::from_white_alpha(26)))
                        .corner_radius(14)
                        .inner_margin(Margin::symmetric(10, 5))
                        .show(&mut top_ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                theme::draw_icon(ui, icon::HEADPHONES, 13.0, theme::yt_blue());
                                ui.label(
                                    RichText::new(codec_lbl)
                                        .font(theme::semibold(11.5))
                                        .color(Color32::WHITE),
                                );
                            });
                        });
                    if info_pill.response.hovered() {
                        top_ui.ctx().set_cursor_icon(CursorIcon::Default);
                    }

                    top_ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let vm_lbl = i18n::t("watch.player.video_mode");
                        let vm_tw = ui
                            .painter()
                            .layout_no_wrap(
                                vm_lbl.to_owned(),
                                theme::semibold(11.0),
                                Color32::from_rgb(15, 15, 15),
                            )
                            .size()
                            .x;
                        let restore_btn = ui.add_sized(
                            vec2((vm_tw + 24.0).max(92.0), 28.0),
                            egui::Button::new(
                                RichText::new(vm_lbl)
                                    .font(theme::semibold(11.0))
                                    .color(Color32::from_rgb(15, 15, 15)),
                            )
                            .fill(Color32::from_rgb(241, 241, 241))
                            .corner_radius(14),
                        );
                        if restore_btn.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if restore_btn.clicked() {
                            self.toggle_audio_only_mode();
                            audio_overlay_hit = true;
                        }
                        if self.audio_spectrum_enabled {
                            let st_lbl = self.audio_spectrum_theme.label();
                            let st_tw = ui
                                .painter()
                                .layout_no_wrap(st_lbl.to_owned(), theme::semibold(11.0), Color32::WHITE)
                                .size()
                                .x;
                            if popover_pill_button(
                                ui,
                                vec2((st_tw + 24.0).max(96.0), 28.0),
                                st_lbl,
                                false,
                                false,
                            ) {
                                self.audio_spectrum_theme = self.audio_spectrum_theme.next();
                                self.toast(i18n::tf(
                                    "watch.player.spectrum_theme",
                                    &[("theme", self.audio_spectrum_theme.label())],
                                ));
                                audio_overlay_hit = true;
                            }
                        }
                        let spec_lbl = if self.audio_spectrum_enabled {
                            i18n::t("watch.player.wave_on")
                        } else {
                            i18n::t("watch.player.wave_off")
                        };
                        let spec_tw = ui
                            .painter()
                            .layout_no_wrap(spec_lbl.to_owned(), theme::semibold(11.0), Color32::WHITE)
                            .size()
                            .x;
                        if popover_pill_button(
                            ui,
                            vec2((spec_tw + 22.0).max(76.0), 28.0),
                            spec_lbl,
                            self.audio_spectrum_enabled,
                            false,
                        ) {
                            self.audio_spectrum_enabled = !self.audio_spectrum_enabled;
                            audio_overlay_hit = true;
                        }
                    });
                }
            }
        } else if !is_shorts
            && !self.watch_loading
            && self.stream_recovering.is_none()
            && self.hibernated_pos.is_some()
            && self.watch.is_some()
        {
            let saved_pos = self.hibernated_pos.unwrap_or(0.0);
            let active_vid = self
                .active_watch_id
                .as_deref()
                .or_else(|| self.watch.as_ref().map(|w| w.id.as_str()));
            if let Some(vid) = active_vid.filter(|v| !v.is_empty() && !v.starts_with("local:")) {
                let thumb_url = format!("https://i.ytimg.com/vi/{vid}/hqdefault.jpg");
                theme::paint_image_cover_rounded(ui, &thumb_url, rect, radius.round() as u8);
            }
            ui.painter()
                .rect_filled(rect, radius, Color32::from_black_alpha(140));
            let center = rect.center();
            let hovered = resp.hovered();
            if hovered {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let btn_r = if hovered { 34.0 } else { 31.0 };
            ui.painter().circle_filled(
                center,
                btn_r,
                if hovered {
                    theme::YT_RED
                } else {
                    Color32::from_rgba_unmultiplied(15, 15, 18, 215)
                },
            );
            ui.painter().circle_stroke(
                center,
                btn_r,
                Stroke::new(1.2, Color32::from_white_alpha(60)),
            );
            theme::draw_icon_centered(
                ui.painter(),
                pos2(center.x + 2.0, center.y),
                icon::PLAY,
                24.0,
                Color32::WHITE,
            );
            let badge_txt = if saved_pos > 1.0 {
                format!("Tab sleeping (0 MB RAM) · Resume at {}", format_duration(saved_pos))
            } else {
                "Tab sleeping (0 MB RAM) · Click to resume".to_owned()
            };
            let galley = ui
                .painter()
                .layout_no_wrap(badge_txt, theme::semibold(12.0), Color32::WHITE);
            let pill_size = vec2(galley.size().x + 22.0, galley.size().y + 12.0);
            let pill_rect = Rect::from_center_size(
                pos2(center.x, center.y + btn_r + 24.0),
                pill_size,
            );
            ui.painter()
                .rect_filled(pill_rect, 14.0, Color32::from_rgba_unmultiplied(15, 15, 18, 205));
            ui.painter().rect_stroke(
                pill_rect,
                14.0,
                Stroke::new(1.0, Color32::from_white_alpha(32)),
                egui::StrokeKind::Inside,
            );
            ui.painter().galley(
                pos2(
                    pill_rect.center().x - galley.size().x * 0.5,
                    pill_rect.center().y - galley.size().y * 0.5,
                ),
                galley,
                Color32::WHITE,
            );
            if resp.clicked() {
                self.wake_hibernated_active_tab();
            }
            return open_channel;
        } else if !self.watch_loading
            && self.stream_recovering.is_none()
            && self.is_stream_error_active()
        {
            let err_msg = self.last_error.clone().unwrap_or_default();
            let show_tv_btn = !self.tv_auth_linked && !self.tv_link_pending;
            match draw_stream_error_overlay(ui, rect, radius, &err_msg, self.net_online, show_tv_btn)
            {
                StreamOverlayAction::Reload => self.reload_active_stream(),
                StreamOverlayAction::LinkTv => {
                    self.tv_link_pending = true;
                    self.tv_link_error = None;
                    let _ = self.backend.tx.send(Request::StartTvLink);
                }
                StreamOverlayAction::None => {}
            }
            return open_channel;
        } else if !is_shorts && self.watch.is_none() && !self.watch_loading {
            ui.painter().rect_filled(rect, radius, theme::surface());
            return open_channel;
        } else if (self.watch_loading || self.libmpv_installed)
            && self.mpv_error.is_none()
        {
            if self.watch_loading || (is_shorts && !self.shorts_queue.is_empty()) {
                ctx.request_repaint_after(Duration::from_millis(33));
            }
            if is_shorts {
                if let Some(thumb) = self
                    .shorts_queue
                    .get(self.shorts_idx)
                    .map(|q| q.thumbnail_url.clone())
                    .filter(|u| !u.is_empty())
                {
                    theme::paint_image_cover_rounded(ui, &thumb, rect, radius.round() as u8);
                }
            }
            let label = if self.watch_loading {
                i18n::t("watch.player.resolving_stream")
            } else {
                i18n::t("watch.player.loading_shorts")
            };
            let show_reload = !is_shorts
                && self
                    .watch_loading_since
                    .is_some_and(|t| t.elapsed() >= Duration::from_secs(6));
            if draw_buffering_overlay_with_reload(ui, ctx, rect, radius, label, show_reload) {
                self.reload_active_stream();
            }
            if is_shorts && radius > 0.5 {
                ui.painter().rect_stroke(
                    rect,
                    radius,
                    Stroke::new(1.0, Color32::from_white_alpha(22)),
                    egui::StrokeKind::Inside,
                );
            }
            return open_channel;
        } else {
            let mut msg_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(rect.shrink(24.0))
                    .layout(Layout::top_down(Align::Center)),
            );
            msg_ui.centered_and_justified(|ui| {
                ui.vertical_centered(|ui| {
                    theme::draw_icon(ui, icon::DOWNLOAD, 34.0, theme::yt_blue());
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(if crate::mpv::LIBMPV_AUTO_DOWNLOAD {
                            i18n::t("settings.engine.libmpv_req_win")
                        } else {
                            i18n::t("settings.engine.libmpv_req_other")
                        })
                        .font(theme::semibold(16.0)),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(if crate::mpv::LIBMPV_AUTO_DOWNLOAD {
                            i18n::tf(
                                "settings.engine.libmpv_place_hint",
                                &[("path", &self.backend.data_dir.display().to_string())],
                            )
                        } else {
                            crate::mpv::libmpv_install_hint().to_owned()
                        })
                        .font(theme::regular(12.5))
                        .color(theme::text_dim()),
                    );
                    ui.add_space(12.0);
                    if !crate::mpv::LIBMPV_AUTO_DOWNLOAD {
                        // Installed through the system package manager, nothing to download.
                    } else if self.downloading_mpv {
                        let (frac, full_lbl, _) = self.libmpv_download_progress_ui();
                        if let Some(p) = frac {
                            ui.add(
                                egui::ProgressBar::new(p)
                                    .desired_width(240.0)
                                    .desired_height(6.0)
                                    .fill(theme::yt_blue())
                                    .corner_radius(3),
                            );
                            ui.add_space(6.0);
                        } else {
                            ui.spinner();
                        }
                        ui.label(
                            RichText::new(full_lbl)
                                .font(theme::medium(12.5))
                                .color(theme::text()),
                        );
                    } else if ui
                        .add(
                            egui::Button::new(
                                RichText::new(i18n::t("settings.engine.download_libmpv_auto"))
                                    .font(theme::semibold(13.0))
                                    .color(theme::on_accent()),
                            )
                            .fill(theme::yt_blue())
                            .corner_radius(18),
                        )
                        .clicked()
                    {
                        self.start_libmpv_download();
                    }
                });
            });
            return open_channel;
        }

        // Track pointer movement to wake/auto-hide the YouTube-style overlay controls
        let pointer_pos = ctx.input(|i| i.pointer.hover_pos());
        let pointer_in_video = pointer_pos.is_some_and(|p| rect.contains(p));
        if let Some(p) = pointer_pos {
            if rect.contains(p) && self.last_pointer_pos != Some(p) {
                self.last_pointer_pos = Some(p);
                self.last_pointer_move = Instant::now();
            }
        }
        let controls_zone = Rect::from_min_max(
            pos2(rect.left(), (rect.bottom() - 84.0).max(rect.top())),
            rect.max,
        );
        let pointer_in_controls = pointer_pos.is_some_and(|p| controls_zone.contains(p));

        let idle_elapsed = self.last_pointer_move.elapsed();
        let controls_should_show = self.playback.paused
            || self.seeking_pos.is_some()
            || self.player_menu != PlayerMenu::None
            || pointer_in_controls
            || self
                .seekbar_delta_badge
                .is_some_and(|(_, at)| at.elapsed() < Duration::from_millis(900))
            || (pointer_in_video && idle_elapsed < Duration::from_secs_f32(2.3));

        if controls_should_show && !self.playback.paused && self.player_menu == PlayerMenu::None {
            ctx.request_repaint_after(Duration::from_millis(350));
        }

        let overlay_alpha = ctx.animate_bool_with_time(
            egui::Id::unique("watch_controls_overlay_alpha"),
            controls_should_show,
            0.18,
        );

        // Buffering / Stream Error overlays (never show buffering spinner once a terminal stream error is active)
        let is_recovering = self.stream_recovering.is_some();
        let has_stream_err =
            self.is_stream_error_active() && !self.watch_loading && !is_recovering;
        let is_initial_wait = self.watch.is_some()
            && !self.audio_only_mode
            && (self.playback.video_h == 0
                || self.mpv.as_ref().is_some_and(|m| !m.has_fresh_frame()))
            && !self.playback.paused
            && !self.playback.idle;
        let shorts_grace = is_shorts
            && self
                .shorts_opened_at
                .is_some_and(|t| t.elapsed() < Duration::from_millis(550))
            && !self.playback.buffering;
        let is_live_watch = !is_shorts && self.watch.as_ref().is_some_and(|w| w.is_live);
        let live_buf_id = egui::Id::unique("live_edge_buffering_since");
        let show_buffering_spinner = if !self.playback.buffering {
            ctx.data_mut(|d| d.remove::<Instant>(live_buf_id));
            false
        } else if is_live_watch && self.playback.video_h > 0 && !self.watch_loading && !is_recovering
        {
            let since = ctx.data_mut(|d| {
                let s = d
                    .get_temp::<Instant>(live_buf_id)
                    .unwrap_or_else(Instant::now);
                d.insert_temp(live_buf_id, s);
                s
            });
            if since.elapsed() >= Duration::from_millis(1800) {
                true
            } else {
                ctx.request_repaint_after(Duration::from_millis(120));
                false
            }
        } else {
            true
        };
        let seek_buf_id = egui::Id::unique("mpv_seeking_since");
        let show_seeking_spinner = if is_shorts || self.playback.buffering || !self.playback.seeking
        {
            ctx.data_mut(|d| d.remove::<Instant>(seek_buf_id));
            false
        } else {
            let since = ctx.data_mut(|d| {
                let s = d
                    .get_temp::<Instant>(seek_buf_id)
                    .unwrap_or_else(Instant::now);
                d.insert_temp(seek_buf_id, s);
                s
            });
            if since.elapsed() >= Duration::from_millis(450) {
                true
            } else {
                ctx.request_repaint_after(Duration::from_millis(120));
                false
            }
        };
        if has_stream_err && !is_sliding_short {
            let err_msg = self.last_error.clone().unwrap_or_default();
            let show_tv_btn = !is_shorts && !self.tv_auth_linked && !self.tv_link_pending;
            match draw_stream_error_overlay(ui, rect, radius, &err_msg, self.net_online, show_tv_btn)
            {
                StreamOverlayAction::Reload => self.reload_active_stream(),
                StreamOverlayAction::LinkTv => {
                    self.tv_link_pending = true;
                    self.tv_link_error = None;
                    let _ = self.backend.tx.send(Request::StartTvLink);
                }
                StreamOverlayAction::None => {}
            }
        } else if (self.watch_loading
            || is_recovering
            || show_buffering_spinner
            || show_seeking_spinner
            || is_initial_wait)
            && !is_sliding_short
        {
            ctx.request_repaint_after(Duration::from_millis(33));
            if shorts_grace {
                draw_shorts_bottom_shimmer(ui, ctx, rect);
            } else {
                let label = if self.watch_loading {
                    i18n::t("watch.player.resolving_stream").to_owned()
                } else if is_recovering {
                    i18n::t("watch.player.reloading_stream").to_owned()
                } else if show_seeking_spinner && !self.playback.buffering {
                    i18n::t("common.loading").to_owned()
                } else if self.playback.cache_duration > 0.05 {
                    i18n::tf(
                        "watch.player.buffering_secs",
                        &[("secs", &format!("{:.1}", self.playback.cache_duration))],
                    )
                } else {
                    i18n::t("watch.player.buffering").to_owned()
                };
                let show_reload = !is_shorts
                    && !self.watch_loading
                    && !is_recovering
                    && self
                        .stall_since
                        .is_some_and(|t| t.elapsed() >= Duration::from_secs(4));
                if draw_buffering_overlay_with_reload(ui, ctx, rect, radius, &label, show_reload) {
                    self.reload_active_stream();
                }
            }
        }

        // Center HUD feedback (Play/Pause/Seek pulse)
        self.draw_hud_feedback(ui, ctx, rect);

        // Hold-to-2x Speed badge at top-center (YouTube style)
        if self.hold_boost_restore_speed.is_some() {
            let pill = Rect::from_center_size(
                pos2(rect.center().x, rect.top() + 30.0),
                vec2(92.0, 28.0),
            );
            ui.painter()
                .rect_filled(pill, 14.0, Color32::from_black_alpha(195));
            ui.painter().rect_stroke(
                pill,
                14.0,
                Stroke::new(1.0, Color32::from_white_alpha(38)),
                egui::StrokeKind::Inside,
            );
            ui.painter().text(
                pill.center(),
                Align2::CENTER_CENTER,
                "2x  >>",
                theme::semibold(12.5),
                Color32::WHITE,
            );
        }

        // Stats for Nerds floating card (top-left)
        if self.show_stats_for_nerds {
            self.draw_stats_for_nerds(ui, rect);
        }

        // Fullscreen top title scrim
        if is_fullscreen && overlay_alpha > 0.01 {
            if let Some(w) = &self.watch {
                let top_scrim = Rect::from_min_max(
                    rect.min,
                    pos2(rect.right(), (rect.top() + 86.0).min(rect.bottom())),
                );
                paint_vertical_gradient(
                    ui.painter(),
                    top_scrim,
                    Color32::from_black_alpha((195.0 * overlay_alpha).round() as u8),
                    Color32::TRANSPARENT,
                );
                let (fs_title, _) = self.dearrow_effective_title(&w.id, &w.title);
                ui.painter().text(
                    pos2(rect.left() + 24.0, rect.top() + 26.0),
                    Align2::LEFT_CENTER,
                    fs_title,
                    theme::semibold(16.0),
                    Color32::from_white_alpha((245.0 * overlay_alpha).round() as u8),
                );
                ui.painter().text(
                    pos2(rect.left() + 24.0, rect.top() + 48.0),
                    Align2::LEFT_CENTER,
                    &w.channel,
                    theme::regular(12.5),
                    Color32::from_white_alpha((185.0 * overlay_alpha).round() as u8),
                );
            }
        }

        // Overlaid bottom gradient + YouTube controls + Shorts bottom-left channel/title overlay
        let mut clicked_overlay = audio_overlay_hit;
        let mut toggled_menu = false;
        if is_shorts {
            let base_scrim_h = 148.0_f32.min(rect.height() * 0.45);
            let base_scrim = Rect::from_min_max(
                pos2(rect.left(), rect.bottom() - base_scrim_h),
                rect.max,
            );
            paint_vertical_gradient_rounded(
                ui.painter(),
                base_scrim,
                Color32::TRANSPARENT,
                Color32::from_black_alpha(175),
                radius,
            );
            if let Some(w) = self.watch.clone() {
                let lift_y = overlay_alpha * 54.0;
                let info_rect = Rect::from_min_max(
                    pos2(rect.left() + 14.0, (rect.bottom() - 150.0 - lift_y).max(rect.top() + 12.0)),
                    pos2(rect.right() - 14.0, (rect.bottom() - 12.0 - lift_y).max(rect.top() + 36.0)),
                );
                if pointer_pos.is_some_and(|p| info_rect.contains(p)) {
                    clicked_overlay = true;
                }
                let mut iui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(info_rect)
                        .layout(Layout::bottom_up(Align::LEFT)),
                );
                iui.set_clip_rect(iui.clip_rect().intersect(rect));
                let (short_title, short_is_da) = self.dearrow_effective_title(&w.id, &w.title);
                let title_display =
                    clamp_two_lines(&iui, short_title, theme::semibold(13.5), info_rect.width());
                let short_tip = if short_is_da {
                    format!("{short_title}\n\nDeArrow · Original: {}", w.title)
                } else {
                    short_title.to_owned()
                };
                iui.add(
                    egui::Label::new(
                        RichText::new(title_display)
                            .font(theme::semibold(13.5))
                            .color(Color32::WHITE),
                    )
                    .wrap(),
                )
                .on_hover_text(short_tip);
                if w.is_members_only {
                    iui.add_space(4.0);
                    draw_members_badge(&mut iui);
                }
                iui.add_space(6.0);
                iui.allocate_ui_with_layout(
                    Vec2::new(info_rect.width(), 34.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let av_resp = ui
                            .horizontal(|ui| {
                                draw_avatar(ui, w.channel_avatar_url.as_deref(), &w.channel, 30.0);
                            })
                            .response
                            .interact(Sense::click());
                        if av_resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if av_resp.clicked() {
                            if let Some(cid) = w.channel_id.clone() {
                                open_channel = Some((cid, w.channel.clone()));
                            }
                            clicked_overlay = true;
                        }
                        let sub_reserve = if !w.is_subscribed {
                            104.0
                        } else if w.notifications.level == crate::model::NotificationLevel::Personalized {
                            134.0
                        } else {
                            96.0
                        };
                        let name_max_w = (info_rect.width() - 30.0 - 16.0 - sub_reserve).max(70.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(name_max_w, 34.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                let ch_btn = ui
                                    .add(
                                        egui::Label::new(
                                            RichText::new(&w.channel)
                                                .font(theme::semibold(13.5))
                                                .color(Color32::WHITE),
                                        )
                                        .truncate()
                                        .sense(Sense::click()),
                                    )
                                    .on_hover_text(&w.channel);
                                if ch_btn.hovered() && w.channel_id.is_some() {
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                }
                                if ch_btn.clicked() {
                                    if let Some(cid) = w.channel_id.clone() {
                                        open_channel = Some((cid, w.channel.clone()));
                                    }
                                    clicked_overlay = true;
                                }
                            },
                        );
                        if let Some(cid) = w.channel_id.clone() {
                            crate::ui::cards::draw_subscribe_bell_button(
                                ui,
                                cid,
                                w.is_subscribed,
                                &w.notifications,
                                &self.backend.tx,
                            );
                        }
                    },
                );
            } else if let Some(q) = self.shorts_queue.get(self.shorts_idx).cloned() {
                let lift_y = overlay_alpha * 54.0;
                let info_rect = Rect::from_min_max(
                    pos2(rect.left() + 14.0, (rect.bottom() - 150.0 - lift_y).max(rect.top() + 12.0)),
                    pos2(rect.right() - 14.0, (rect.bottom() - 12.0 - lift_y).max(rect.top() + 36.0)),
                );
                let mut iui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(info_rect)
                        .layout(Layout::bottom_up(Align::LEFT)),
                );
                iui.set_clip_rect(iui.clip_rect().intersect(rect));
                let title_display =
                    clamp_two_lines(&iui, &q.title, theme::semibold(13.5), info_rect.width());
                iui.add(
                    egui::Label::new(
                        RichText::new(title_display)
                            .font(theme::semibold(13.5))
                            .color(Color32::WHITE),
                    )
                    .wrap(),
                );
                if !q.channel.is_empty() {
                    iui.add_space(6.0);
                    iui.horizontal(|ui| {
                        draw_avatar(ui, q.channel_avatar_url.as_deref(), &q.channel, 30.0);
                        ui.add_space(8.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(&q.channel)
                                    .font(theme::semibold(13.5))
                                    .color(Color32::WHITE),
                            )
                            .truncate(),
                        );
                    });
                }
            }
        }
        if overlay_alpha > 0.01 {
            let scrim_h = 104.0_f32.min(rect.height() * 0.55);
            let scrim_rect = Rect::from_min_max(
                pos2(rect.left(), rect.bottom() - scrim_h),
                rect.max,
            );
            paint_vertical_gradient_rounded(
                ui.painter(),
                scrim_rect,
                Color32::TRANSPARENT,
                Color32::from_black_alpha((220.0 * overlay_alpha).round() as u8),
                radius,
            );
            let (interacted, toggled) =
                self.draw_overlaid_controls(ui, ctx, rect, overlay_alpha, is_shorts);
            clicked_overlay |= interacted;
            toggled_menu = toggled;
        }

        if is_shorts && radius > 0.5 {
            ui.painter().rect_stroke(
                rect,
                radius,
                Stroke::new(1.0, Color32::from_white_alpha(22)),
                egui::StrokeKind::Inside,
            );
        }

        // Floating SponsorBlock Undo / Manual-Skip pill (works even when controls auto-hide)
        if !is_shorts
            && self.draw_sponsorblock_overlay_pill(ui, ctx, rect, overlay_alpha > 0.05)
        {
            clicked_overlay = true;
        }

        // Subtle floating Auto-Cut / AI Cut status pill while actively fading/speeding past a segment
        if !is_shorts && self.autocut.is_active() {
            if let Some((label, source)) = self.autocut.active_overlay_label() {
                let text = format!("{} {label}", icon::SPARKLES);
                let (fg, bg, border) = match source {
                    AutoCutSource::Ai => (
                        Color32::from_rgb(240, 232, 255),
                        Color32::from_rgba_unmultiplied(24, 16, 38, 212),
                        Color32::from_rgba_unmultiplied(168, 132, 255, 155),
                    ),
                    AutoCutSource::Silence => (
                        Color32::from_rgb(230, 250, 245),
                        Color32::from_rgba_unmultiplied(12, 22, 20, 205),
                        Color32::from_rgba_unmultiplied(56, 208, 176, 130),
                    ),
                };
                let galley = ui
                    .painter()
                    .layout_no_wrap(text, theme::semibold(11.5), fg);
                let pill_w = galley.size().x + 20.0;
                let pill_h = 26.0;
                let pill_rect = Rect::from_center_size(
                    pos2(rect.center().x, rect.top() + 26.0),
                    vec2(pill_w, pill_h),
                );
                ui.painter().rect_filled(pill_rect, 13.0, bg);
                ui.painter().rect_stroke(
                    pill_rect,
                    13.0,
                    Stroke::new(1.0, border),
                    egui::StrokeKind::Inside,
                );
                ui.painter().galley(
                    pos2(
                        pill_rect.center().x - galley.size().x * 0.5,
                        pill_rect.center().y - galley.size().y * 0.5,
                    ),
                    galley,
                    fg,
                );
            }
        }

        // Floating Settings / CC popovers above the bottom-right controls
        let popup_open = self.player_menu != PlayerMenu::None;
        let popup_hit = self.draw_player_popovers(ctx, rect, toggled_menu);

        // Video surface press-and-hold (2x speed), click (toggle pause) & double click (fullscreen)
        let primary_down = ctx.input(|i| i.pointer.primary_down());
        let surface_clear = !pointer_in_controls && !clicked_overlay && !popup_hit;
        if surface_clear && !popup_open && resp.is_pointer_button_down_on() && primary_down {
            let since = *self.hold_boost_mouse_since.get_or_insert_with(Instant::now);
            if since.elapsed() >= Duration::from_millis(260) {
                if self.hold_boost_restore_speed.is_none()
                    && !self.playback.paused
                    && self.watch.as_ref().is_some_and(|w| !w.is_live)
                {
                    self.hold_boost_restore_speed = Some(self.speed);
                    self.hold_boost_suppress_click = true;
                    if let Some(mpv) = &self.mpv {
                        mpv.set_speed(2.0);
                    }
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(60));
            }
        } else if !primary_down && self.hold_boost_mouse_since.take().is_some() {
            if self.hold_boost_space_since.is_none() {
                if let Some(prev) = self.hold_boost_restore_speed.take() {
                    if let Some(mpv) = &self.mpv {
                        mpv.set_speed(prev);
                    }
                }
            }
        }

        if surface_clear {
            if resp.secondary_clicked() {
                self.hold_boost_suppress_click = false;
                let click_pos = resp
                    .interact_pointer_pos()
                    .or_else(|| ctx.input(|i| i.pointer.interact_pos()))
                    .unwrap_or_else(|| rect.center());
                ctx.data_mut(|d| {
                    d.insert_temp(egui::Id::unique("watch_player_menu_cursor_pos"), click_pos);
                });
                self.player_menu = PlayerMenu::Settings;
                self.last_pointer_move = Instant::now();
            } else if !is_shorts && resp.double_clicked() {
                self.hold_boost_suppress_click = false;
                self.toggle_fullscreen(ctx);
                self.last_pointer_move = Instant::now();
            } else if resp.clicked() {
                if self.hold_boost_suppress_click {
                    self.hold_boost_suppress_click = false;
                } else if popup_open {
                    self.player_menu = PlayerMenu::None;
                } else {
                    self.toggle_play_pause();
                }
                self.last_pointer_move = Instant::now();
            }
        }
        open_channel
    }

    pub(super) fn draw_overlaid_controls(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        video_rect: Rect,
        alpha: f32,
        is_shorts: bool,
    ) -> (bool, bool) {
        let mut any_interacted = false;
        let mut toggled_menu = false;
        let live_dvr_tl = self.live_dvr_timeline();
        let is_live = self.watch.as_ref().is_some_and(|w| w.is_live);
        let watch_dur = self.watch.as_ref().map_or(0.0, |w| w.duration_secs);
        let raw_dur = if let Some((_, dvr_dur)) = live_dvr_tl {
            dvr_dur
        } else if self.playback.duration > 0.0 {
            self.playback.duration
        } else {
            0.0
        };
        let raw_pos = live_dvr_tl.map_or(self.playback.time_pos, |(p, _)| p);
        let cur_vid = self.watch.as_ref().map(|w| w.id.as_str()).unwrap_or("");
        let smooth_key = egui::Id::unique((
            "live_premiere_timeline",
            cur_vid,
            live_dvr_tl.is_some(),
        ));
        let key_seek_id = smooth_key.with("last_key_seek");
        let cur_key_seek = self
            .last_key_seek
            .as_ref()
            .filter(|(id, _, _)| id == cur_vid)
            .map(|(_, t, at)| (*t, *at));
        let cur_key_seek_at = cur_key_seek.map(|(_, at)| at);
        let is_seeking = self.seeking_pos.is_some() || self.pending_key_seek.is_some();
        let (stable_pos, dur) = if is_live {
            let prev = ctx.data(|d| d.get_temp::<(f64, f64)>(smooth_key));
            let prev_key_seek_at = ctx.data(|d| d.get_temp::<Instant>(key_seek_id));
            let key_seek_changed = cur_key_seek_at.is_some() && cur_key_seek_at != prev_key_seek_at;
            let next = if is_seeking || key_seek_changed {
                let kept_dur = if raw_dur > 0.0 {
                    raw_dur
                } else {
                    prev.map(|(_, d)| d).filter(|&d| d > 0.0).unwrap_or(watch_dur)
                };
                let next_pos = if let Some((target, _)) = cur_key_seek.filter(|_| key_seek_changed && !is_seeking) {
                    if kept_dur > 0.0 {
                        target.clamp(0.0, kept_dur)
                    } else {
                        target.max(0.0)
                    }
                } else {
                    raw_pos
                };
                (next_pos, kept_dur)
            } else {
                yt_core::live_dvr::stabilize_live_timeline(raw_pos, raw_dur, watch_dur, prev)
            };
            ctx.data_mut(|d| {
                d.insert_temp(smooth_key, next);
                if let Some(at) = cur_key_seek_at {
                    d.insert_temp(key_seek_id, at);
                } else {
                    d.remove::<Instant>(key_seek_id);
                }
            });
            next
        } else {
            (raw_pos, if raw_dur > 0.0 { raw_dur } else { watch_dur })
        };
        let mut pos = self
            .seeking_pos
            .or_else(|| self.pending_key_seek.as_ref().map(|(_, t, _)| *t))
            .unwrap_or(stable_pos);
        let live_behind = (dur - pos).max(0.0);
        // YouTube HLS live playback with `live_start_index=-3` naturally trails the manifest
        // tip by ~10-20s depending on segment length & multi-tab switching; treat <= 28s as
        // live edge so the red Live indicator doesn't flicker to `-0:25` on normal jitter.
        let at_live_edge =
            is_live && self.seeking_pos.is_none() && (dur <= 0.0 || live_behind <= 28.0);

        let pad_x = 14.0;
        let controls_h = 52.0;
        let controls_rect = Rect::from_min_max(
            pos2(
                video_rect.left() + pad_x,
                (video_rect.bottom() - controls_h - 4.0).max(video_rect.top()),
            ),
            pos2(video_rect.right() - pad_x, video_rect.bottom() - 4.0),
        );

        let mut cui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(controls_rect)
                .layout(Layout::top_down(Align::LEFT)),
        );
        cui.spacing_mut().item_spacing.y = 0.0;
        let cclip = cui.clip_rect().intersect(video_rect);
        cui.set_clip_rect(cclip);

        // 1. Slim interactive seekbar (animates thickness & knob on hover/drag)
        let bar_w = controls_rect.width();
        let (bar_rect, bar_resp) =
            cui.allocate_exact_size(Vec2::new(bar_w, 12.0), Sense::click_and_drag());
        let bar_hot = bar_resp.hovered() || bar_resp.dragged();
        if bar_hot {
            any_interacted = true;
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        let bar_hot_t = ctx.animate_bool_with_time(
            egui::Id::unique("seekbar_hot_anim"),
            bar_hot,
            0.12,
        );
        let h = 3.0 + 2.8 * bar_hot_t;
        let track = Rect::from_center_size(bar_rect.center(), Vec2::new(bar_rect.width(), h));

        // Most Replayed heatmap curve right above the seekbar (YouTube style)
        if !is_live && dur > 5.0 {
            if let Some(heatmap) = self
                .watch
                .as_ref()
                .map(|w| w.heatmap.as_slice())
                .filter(|hm| hm.len() >= 2)
            {
                let hm_painter = ui.painter().with_clip_rect(video_rect);
                draw_seekbar_heatmap(&hm_painter, track, dur, heatmap, bar_hot_t, alpha);
            }
        }

        cui.painter().rect_filled(
            track,
            h * 0.5,
            Color32::from_white_alpha((55.0 * alpha).round() as u8),
        );

        if dur > 0.0 || is_live {
            if !is_live && dur > 0.0 && self.playback.cache_duration > 0.0 {
                let buf_pos = self.playback.time_pos.max(0.0);
                let buf_frac =
                    ((buf_pos + self.playback.cache_duration) / dur).clamp(0.0, 1.0) as f32;
                let buf_rect = Rect::from_min_max(
                    track.min,
                    pos2(track.left() + track.width() * buf_frac, track.bottom()),
                );
                cui.painter().rect_filled(
                    buf_rect,
                    h * 0.5,
                    Color32::from_white_alpha((145.0 * alpha).round() as u8),
                );
            }

            let frac = if at_live_edge {
                1.0
            } else if dur > 0.0 {
                (pos / dur).clamp(0.0, 1.0) as f32
            } else {
                0.0
            };
            let fill = Rect::from_min_max(
                track.min,
                pos2(track.left() + track.width() * frac, track.bottom()),
            );
            cui.painter()
                .rect_filled(fill, h * 0.5, theme::yt_red_or_accent().gamma_multiply(alpha));

            // Transcript Auto-Cut & AI Cut markers (rendered subtly under SponsorBlock markers)
            if self.autocut.is_active() && !is_live && dur > 0.0 && !self.autocut.segments.is_empty()
            {
                for seg in &self.autocut.segments {
                    let x0 = track.left() + (seg.start / dur).clamp(0.0, 1.0) as f32 * track.width();
                    let x1 = track.left() + (seg.end / dur).clamp(0.0, 1.0) as f32 * track.width();
                    let col = match (seg.source, seg.kind) {
                        (AutoCutSource::Ai, _) => {
                            Color32::from_rgba_unmultiplied(168, 132, 255, 185).gamma_multiply(alpha)
                        }
                        (AutoCutSource::Silence, AutoCutKind::FadeCut) => {
                            Color32::from_rgba_unmultiplied(56, 208, 176, 165).gamma_multiply(alpha)
                        }
                        (AutoCutSource::Silence, AutoCutKind::SpeedUp) => {
                            Color32::from_rgba_unmultiplied(56, 208, 176, 95).gamma_multiply(alpha)
                        }
                    };
                    let seg_rect = Rect::from_min_max(
                        pos2(x0, track.top()),
                        pos2(x1.max(x0 + 1.5), track.bottom()),
                    );
                    cui.painter().rect_filled(seg_rect, 1.0, col);
                }
            }

            // SponsorBlock segment markers rendered on top of played bar so they stay clearly visible
            if self.sponsorblock_enabled && !is_live && dur > 0.0 {
                for seg in &self.sponsor_segments {
                    if !seg.fits(dur) || !self.sponsor_action(seg.category).show_on_seekbar() {
                        continue;
                    }
                    let [r, g, b] = seg.category.color_rgb();
                    let color = Color32::from_rgb(r, g, b).gamma_multiply(alpha);
                    if seg.is_poi {
                        let px =
                            track.left() + (seg.start / dur).clamp(0.0, 1.0) as f32 * track.width();
                        let py = track.center().y;
                        let rad = (h * 0.95).clamp(3.8, 5.8);
                        let diamond = vec![
                            pos2(px, py - rad),
                            pos2(px + rad, py),
                            pos2(px, py + rad),
                            pos2(px - rad, py),
                        ];
                        cui.painter().add(egui::Shape::convex_polygon(
                            diamond,
                            color,
                            Stroke::new(
                                1.0,
                                Color32::from_black_alpha((180.0 * alpha).round() as u8),
                            ),
                        ));
                    } else {
                        let x0 =
                            track.left() + (seg.start / dur).clamp(0.0, 1.0) as f32 * track.width();
                        let x1 =
                            track.left() + (seg.end / dur).clamp(0.0, 1.0) as f32 * track.width();
                        let seg_rect = Rect::from_min_max(
                            pos2(x0, track.top()),
                            pos2(x1.max(x0 + 2.5), track.bottom()),
                        );
                        cui.painter().rect_filled(seg_rect, 1.5, color);
                    }
                }
            }

            // Subtle chapter dividers along the seekbar
            if !is_live && dur > 0.0 {
                if let Some(w) = &self.watch {
                    for ch in &w.chapters {
                        if ch.start_secs > 1.0 && ch.start_secs < dur {
                            let cx = track.left() + (ch.start_secs / dur) as f32 * track.width();
                            cui.painter().line_segment(
                                [pos2(cx, track.top()), pos2(cx, track.bottom())],
                                Stroke::new(2.0, Color32::from_black_alpha((200.0 * alpha) as u8)),
                            );
                        }
                    }
                }
                if self.show_ai_seekbar_parts && !self.autocut.ai_keep_spans.is_empty() {
                    let div_col = Color32::from_rgba_unmultiplied(
                        206,
                        184,
                        255,
                        (165.0 * alpha).round() as u8,
                    );
                    for k in &self.autocut.ai_keep_spans {
                        if k.start > 1.0 && k.start < dur {
                            let kx = track.left() + (k.start / dur) as f32 * track.width();
                            cui.painter().line_segment(
                                [pos2(kx, track.top()), pos2(kx, track.bottom())],
                                Stroke::new(1.5, div_col),
                            );
                        }
                    }
                }
            }

            // A-B Loop span & markers along seekbar
            if !is_live && dur > 0.0 && (self.ab_loop_a.is_some() || self.ab_loop_b.is_some()) {
                let loop_col = Color32::from_rgb(76, 217, 175).gamma_multiply(alpha);
                if let (Some(a), Some(b)) = (self.ab_loop_a, self.ab_loop_b) {
                    let x0 = track.left() + (a / dur).clamp(0.0, 1.0) as f32 * track.width();
                    let x1 = track.left() + (b / dur).clamp(0.0, 1.0) as f32 * track.width();
                    if x1 > x0 {
                        cui.painter().rect_filled(
                            Rect::from_min_max(pos2(x0, track.top()), pos2(x1, track.bottom())),
                            h * 0.5,
                            loop_col,
                        );
                    }
                }
                for (lbl, t_opt) in [("A", self.ab_loop_a), ("B", self.ab_loop_b)] {
                    if let Some(t) = t_opt {
                        let mx = track.left() + (t / dur).clamp(0.0, 1.0) as f32 * track.width();
                        cui.painter().line_segment(
                            [pos2(mx, track.top() - 4.0), pos2(mx, track.bottom() + 3.0)],
                            Stroke::new(2.0, loop_col),
                        );
                        cui.painter().text(
                            pos2(mx, track.top() - 10.0),
                            Align2::CENTER_CENTER,
                            lbl,
                            theme::bold(9.5),
                            loop_col,
                        );
                    }
                }
            }

            let knob_x = track.left() + track.width() * frac;
            let mut drew_delta_knob = false;
            if let Some((delta, at)) = self.seekbar_delta_badge {
                let elapsed = at.elapsed().as_secs_f32();
                const TOTAL_SECS: f32 = 0.85;
                if elapsed >= TOTAL_SECS {
                    self.seekbar_delta_badge = None;
                } else {
                    ctx.request_repaint();
                    let pop_t = if elapsed < 0.09 {
                        theme::ease_out_cubic((elapsed / 0.09).clamp(0.0, 1.0))
                    } else if elapsed < 0.62 {
                        1.0
                    } else {
                        1.0 - theme::ease_out_cubic(((elapsed - 0.62) / (TOTAL_SECS - 0.62)).clamp(0.0, 1.0))
                    };
                    if pop_t > 0.02 {
                        drew_delta_knob = true;
                        let label = if delta > 0 {
                            format!("+{delta}")
                        } else {
                            format!("{delta}")
                        };
                        let knob_painter = ui.painter().with_clip_rect(video_rect);
                        let text_col = theme::on_yt_red_or_accent().gamma_multiply(pop_t * alpha);
                        let galley = knob_painter.layout_no_wrap(
                            label,
                            theme::bold(12.5),
                            text_col,
                        );
                        let bounds = if galley.mesh_bounds.is_positive() {
                            galley.mesh_bounds
                        } else {
                            galley.rect
                        };
                        let base_r = 3.5 + 3.2 * bar_hot_t;
                        let target_h = 28.0;
                        let target_w = (bounds.width() + 14.0).max(target_h);
                        let pill_h = base_r * 2.0 + (target_h - base_r * 2.0) * pop_t;
                        let pill_w = base_r * 2.0 + (target_w - base_r * 2.0) * pop_t;
                        let clamped_x = knob_x.clamp(
                            track.left() + pill_w * 0.5,
                            (track.right() - pill_w * 0.5).max(track.left() + pill_w * 0.5),
                        );
                        let center = pos2(clamped_x, track.center().y);
                        let pill = Rect::from_center_size(center, vec2(pill_w, pill_h));
                        knob_painter.rect_filled(
                            pill.expand(1.5),
                            pill_h * 0.5 + 1.5,
                            Color32::from_black_alpha((90.0 * pop_t * alpha).round() as u8),
                        );
                        knob_painter.rect_filled(
                            pill,
                            pill_h * 0.5,
                            theme::yt_red_or_accent().gamma_multiply(alpha),
                        );
                        if pop_t > 0.25 {
                            knob_painter.galley(
                                center - bounds.center().to_vec2(),
                                galley,
                                text_col,
                            );
                        }
                    }
                }
            }
            if !drew_delta_knob {
                let knob_r = 3.5 + 3.2 * bar_hot_t;
                cui.painter().circle_filled(
                    pos2(knob_x, track.center().y),
                    knob_r,
                    theme::yt_red_or_accent().gamma_multiply(alpha),
                );
            }

            if bar_hot && dur > 0.0 {
                if let Some(ptr) = ctx.input(|i| i.pointer.hover_pos()) {
                    let hf = ((ptr.x - track.left()) / track.width()).clamp(0.0, 1.0) as f64;
                    let h_secs = hf * dur;
                    let mut tip_job = egui::text::LayoutJob::default();
                    tip_job.wrap = egui::text::TextWrapping {
                        max_width: (track.width() - 24.0).max(160.0),
                        max_rows: 2,
                        break_anywhere: false,
                        overflow_character: Some('…'),
                    };
                    let base_fmt = egui::TextFormat {
                        font_id: theme::medium(11.5),
                        color: Color32::WHITE,
                        ..Default::default()
                    };
                    if is_live {
                        let behind = (dur - h_secs).max(0.0);
                        let live_txt = if behind <= 5.0 {
                            "Live".to_owned()
                        } else {
                            format!("-{}", format_duration(behind))
                        };
                        tip_job.append(&live_txt, 0.0, base_fmt);
                    } else {
                        let ch_title = self.watch.as_ref().and_then(|w| {
                            w.chapters
                                .iter()
                                .rfind(|c| c.start_secs <= h_secs)
                                .map(|c| c.title.as_str())
                        });
                        let sb_tag = if self.sponsorblock_enabled {
                            self.sponsor_segments.iter().find_map(|seg| {
                                if !seg.fits(dur)
                                    || !self.sponsor_action(seg.category).show_on_seekbar()
                                {
                                    return None;
                                }
                                let hit = if seg.is_poi {
                                    (h_secs - seg.start).abs() <= (dur * 0.012).clamp(1.5, 6.0)
                                } else {
                                    h_secs >= seg.start && h_secs <= seg.end
                                };
                                hit.then_some(seg.category.label())
                            })
                        } else {
                            None
                        };
                        let base_txt = match (ch_title, sb_tag) {
                            (Some(t), Some(sb)) => format!("{} · {t} [{sb}]", format_duration(h_secs)),
                            (Some(t), None) => format!("{} · {t}", format_duration(h_secs)),
                            (None, Some(sb)) => format!("{} · {sb}", format_duration(h_secs)),
                            (None, None) => format_duration(h_secs),
                        };
                        tip_job.append(&base_txt, 0.0, base_fmt);

                        if self.show_ai_seekbar_parts {
                            if let Some(part) = self.autocut.ai_seekbar_part_at(h_secs, dur) {
                                tip_job.append(
                                    " · ",
                                    0.0,
                                    egui::TextFormat {
                                        font_id: theme::medium(11.5),
                                        color: Color32::from_white_alpha(175),
                                        ..Default::default()
                                    },
                                );
                                tip_job.append(
                                    &format!("{} ", icon::SPARKLES),
                                    0.0,
                                    egui::TextFormat {
                                        font_id: theme::medium(11.5),
                                        color: Color32::from_rgb(186, 156, 255),
                                        ..Default::default()
                                    },
                                );
                                let part_txt = if part.is_cut {
                                    format!(
                                        "{} · {}",
                                        i18n::t("watch.transcript.aicut_title"),
                                        part.label
                                    )
                                } else {
                                    part.label
                                };
                                let part_col = if part.is_cut {
                                    Color32::from_rgb(192, 164, 255)
                                } else {
                                    Color32::from_rgb(232, 222, 255)
                                };
                                tip_job.append(
                                    &part_txt,
                                    0.0,
                                    egui::TextFormat {
                                        font_id: theme::medium(11.5),
                                        color: part_col,
                                        ..Default::default()
                                    },
                                );
                            }
                        }
                    };
                    let galley = cui.painter().layout_job(tip_job);
                    let pad = vec2(8.0, 4.0);
                    let box_sz = galley.size() + pad * 2.0;
                    let tip_x = ptr.x.clamp(
                        track.left() + box_sz.x * 0.5,
                        (track.right() - box_sz.x * 0.5).max(track.left() + box_sz.x * 0.5),
                    );
                    let tip_rect = Rect::from_min_size(
                        pos2(tip_x - box_sz.x * 0.5, track.top() - box_sz.y - 10.0),
                        box_sz,
                    );
                    cui.painter()
                        .rect_filled(tip_rect, 6.0, Color32::from_black_alpha(225));
                    cui.painter()
                        .galley(tip_rect.min + pad, galley, Color32::WHITE);

                    if let Some(sb) = self.watch.as_ref().and_then(|w| w.storyboard.as_ref()) {
                        if let Some((sheet_url, uv)) = sb.frame_at(h_secs, dur) {
                            let prev_w = 160.0;
                            let prev_h = if sb.width > 0 && sb.height > 0 {
                                (prev_w * (sb.height as f32 / sb.width as f32)).clamp(60.0, 140.0)
                            } else {
                                90.0
                            };
                            let prev_sz = vec2(prev_w, prev_h);
                            let prev_x = ptr.x.clamp(
                                track.left() + prev_sz.x * 0.5,
                                (track.right() - prev_sz.x * 0.5)
                                    .max(track.left() + prev_sz.x * 0.5),
                            );
                            let prev_rect = Rect::from_min_size(
                                pos2(prev_x - prev_sz.x * 0.5, tip_rect.top() - prev_sz.y - 6.0),
                                prev_sz,
                            );
                            cui.painter()
                                .rect_filled(prev_rect.expand(2.0), 8.0, Color32::BLACK);
                            egui::Image::new(sheet_url)
                                .show_loading_spinner(false)
                                .uv(Rect::from_min_max(pos2(uv[0], uv[1]), pos2(uv[2], uv[3])))
                                .corner_radius(CornerRadius::same(6))
                                .fit_to_exact_size(prev_sz)
                                .paint_at(&cui, prev_rect);
                            cui.painter().rect_stroke(
                                prev_rect,
                                6.0,
                                Stroke::new(1.5, Color32::from_white_alpha(85)),
                                egui::StrokeKind::Outside,
                            );
                        }
                    }
                }
            }

            if bar_resp.dragged() || bar_resp.clicked() {
                if let Some(ptr) = bar_resp.interact_pointer_pos() {
                    let f = ((ptr.x - track.left()) / track.width()).clamp(0.0, 1.0) as f64;
                    pos = f * dur;
                    self.seeking_pos = Some(pos);
                    self.last_pointer_move = Instant::now();
                }
            }
            if bar_resp.drag_stopped() || bar_resp.clicked() {
                if let Some(target) = self.seeking_pos.take() {
                    let seek_bound = if is_live && raw_dur > 0.0 {
                        raw_dur
                    } else {
                        dur
                    };
                    let seek_to = if is_live {
                        crate::ui::playback::clamp_live_seekbar_target(target, seek_bound)
                    } else if seek_bound > 2.0 && target >= (seek_bound - 0.25) {
                        (seek_bound - 0.25).max(0.0)
                    } else {
                        target
                    };
                    ctx.data_mut(|d| d.insert_temp(smooth_key, (seek_to, seek_bound)));
                    if let Some(dvr) = self.active_live_dvr.as_ref() {
                        if let Some(win) = self.backend.live_dvr_window(dvr.session_id) {
                            let target_sq = if is_live && seek_bound > 10.0 && seek_to >= (seek_bound - 12.0) {
                                win.head_sq.saturating_sub(2).max(win.start_sq)
                            } else {
                                win.sq_for_offset_secs(seek_to)
                            };
                            self.seek_live_dvr_to_sq(target_sq);
                        }
                    } else if let Some(mpv) = &self.mpv {
                        if is_live && seek_bound > 10.0 && seek_to >= (seek_bound - 12.0) {
                            mpv.seek_live_edge(seek_to);
                        } else if is_live {
                            mpv.seek_abs_keyframe(seek_to);
                        } else {
                            mpv.seek_abs(seek_to);
                        }
                        if self.playback.eof {
                            mpv.set_paused(false);
                        }
                    }
                }
            }
        }

        // 2. Clean YouTube control row
        cui.add_space(2.0);
        let row_w = cui.available_width();
        let (row_rect, _) = cui.allocate_exact_size(Vec2::new(row_w, 36.0), Sense::hover());
        let jump_ahead_target = if !is_shorts && !is_live && dur > 20.0 && row_w >= 540.0 {
            let heatmap = self
                .watch
                .as_ref()
                .map(|w| w.heatmap.as_slice())
                .unwrap_or(&[]);
            find_jump_ahead_target(pos, dur, heatmap, &self.sponsor_segments)
        } else {
            None
        };
        let right_w = if is_shorts && !self.fullscreen {
            156.0_f32.min(row_w * 0.48)
        } else if jump_ahead_target.is_some() {
            420.0_f32.min(row_w * 0.68)
        } else {
            312.0_f32.min(row_w * 0.56)
        };
        let left_w = (row_w - right_w - 6.0).max(80.0);

        let left_rect = Rect::from_min_max(row_rect.min, pos2(row_rect.left() + left_w, row_rect.max.y));
        let right_rect =
            Rect::from_min_max(pos2(row_rect.right() - right_w, row_rect.top()), row_rect.max);

        let white = Color32::from_white_alpha((255.0 * alpha).round() as u8);
        let dim = Color32::from_white_alpha((195.0 * alpha).round() as u8);

        // Left controls: Play/Pause, Next, Volume (with smooth expanding slider), Timestamp, Chapter
        let mut left_ui = cui.new_child(
            egui::UiBuilder::new()
                .max_rect(left_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        let lclip = left_ui.clip_rect().intersect(left_rect);
        left_ui.set_clip_rect(lclip);
        left_ui.horizontal_centered(|ui| {
            let play_ico = if self.playback.paused || self.is_stream_error_active() {
                icon::PLAY
            } else {
                icon::PAUSE
            };
            if overlay_icon_btn(ui, play_ico, 18.0, white, i18n::t("watch.player.play_pause_tip")) {
                any_interacted = true;
                if self.is_stream_error_active() {
                    self.reload_active_stream();
                } else {
                    self.toggle_play_pause();
                }
            }

            if !is_shorts {
                let next_item = self
                    .queue
                    .first()
                    .cloned()
                    .or_else(|| self.watch.as_ref().and_then(|w| w.related.first().cloned()));
                if let Some(next_vid) = next_item {
                    let (nrect, nresp) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
                    let nhov = ui
                        .ctx()
                        .animate_bool_with_time(nresp.id, nresp.hovered(), 0.12);
                    if nhov > 0.01 {
                        ui.painter().circle_filled(
                            nrect.center(),
                            16.0,
                            Color32::from_white_alpha((28.0 * nhov * alpha) as u8),
                        );
                    }
                    if nresp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    theme::draw_next_icon(ui.painter(), nrect.center(), 17.0, white);
                    if nresp
                        .on_hover_text(i18n::tf(
                            "watch.player.next_tip",
                            &[("title", &next_vid.title)],
                        ))
                        .clicked()
                    {
                        any_interacted = true;
                        if let Some(v) = self.advance_queue_at(0) {
                            self.open_video(v);
                        } else {
                            self.remember_before_recommendation(&next_vid);
                            self.open_video(next_vid);
                        }
                    }
                }
            }

            // Volume icon + smooth hover-expanding slider (only expand when hovering the icon or
            // the currently visible slider itself so adjacent `Live` / timestamp pills aren't hijacked).
            let vol_ico = if self.muted || self.volume < 0.5 {
                icon::VOLUME_X
            } else if self.volume < 50.0 {
                icon::VOLUME_1
            } else {
                icon::VOLUME_2
            };
            let vol_state_id = egui::Id::unique("player_vol_hover_state");
            let vol_scroll_pop_id = egui::Id::unique("player_vol_scroll_pop_at");
            let (prev_rect, prev_dragging) = ui
                .ctx()
                .data(|d| d.get_temp::<(Option<Rect>, bool)>(vol_state_id))
                .unwrap_or((None, false));
            let vol_scroll_pop_at = ui
                .ctx()
                .data(|d| d.get_temp::<Instant>(vol_scroll_pop_id));
            let vol_scroll_pop_active = vol_scroll_pop_at
                .is_some_and(|t| t.elapsed() < Duration::from_millis(1050));
            let vol_area_hovered = prev_dragging
                || vol_scroll_pop_active
                || prev_rect.map_or_else(
                    || ui.rect_contains_pointer(Rect::from_min_size(ui.cursor().min, vec2(34.0, 34.0))),
                    |r| ui.rect_contains_pointer(r),
                );
            let vol_pointer_over = prev_dragging
                || prev_rect.map_or_else(
                    || ui.rect_contains_pointer(Rect::from_min_size(ui.cursor().min, vec2(34.0, 34.0))),
                    |r| ui.rect_contains_pointer(r),
                );
            if vol_pointer_over {
                let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
                if scroll_y.abs() > 0.5 {
                    let new_vol = apply_volume_scroll(self.volume, scroll_y);
                    self.volume = new_vol;
                    self.muted = false;
                    if let Some(mpv) = &self.mpv {
                        mpv.set_mute(false);
                        mpv.set_volume(new_vol);
                    }
                    ui.input_mut(|i| i.smooth_scroll_delta.y = 0.0);
                    ui.ctx()
                        .data_mut(|d| d.insert_temp(vol_scroll_pop_id, Instant::now()));
                    any_interacted = true;
                }
            }
            let vol_scroll_pop_active = ui
                .ctx()
                .data(|d| d.get_temp::<Instant>(vol_scroll_pop_id))
                .is_some_and(|t| t.elapsed() < Duration::from_millis(1050));
            if vol_scroll_pop_active {
                ui.ctx().request_repaint_after(Duration::from_millis(60));
            }
            let vol_expand_t = ui.ctx().animate_bool_with_time(
                egui::Id::unique("player_vol_expand"),
                vol_area_hovered || vol_scroll_pop_active,
                0.16,
            );
            let (vol_rect, vol_resp) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
            paint_hover_circle(ui, vol_rect, &vol_resp, alpha);
            theme::draw_icon_centered(ui.painter(), vol_rect.center(), vol_ico, 17.0, white);
            if vol_resp.on_hover_text(i18n::t("watch.player.mute_tip")).clicked() {
                any_interacted = true;
                self.muted = !self.muted;
                if let Some(mpv) = &self.mpv {
                    mpv.set_mute(self.muted);
                }
            }
            let slider_w = 58.0 * theme::ease_out_cubic(vol_expand_t);
            let mut slider_rect_opt: Option<Rect> = None;
            let mut slider_dragging = false;
            let mut pop_anchor: Option<(f32, f32)> = None;
            let mut show_vol_pop = vol_scroll_pop_active;
            if slider_w > 2.0 {
                let (srect, sresp) =
                    ui.allocate_exact_size(Vec2::new(slider_w, 24.0), Sense::click_and_drag());
                slider_rect_opt = Some(srect);
                slider_dragging = sresp.dragged();
                let track_y = srect.center().y;
                let tr = Rect::from_min_max(
                    pos2(srect.left() + 4.0, track_y - 1.5),
                    pos2(srect.right() - 4.0, track_y + 1.5),
                );
                ui.painter().rect_filled(
                    tr,
                    1.5,
                    Color32::from_white_alpha((75.0 * alpha).round() as u8),
                );
                let vf = if self.muted {
                    0.0
                } else {
                    (self.volume / 100.0).clamp(0.0, 1.0) as f32
                };
                let vx = tr.left() + tr.width() * vf;
                ui.painter().rect_filled(
                    Rect::from_min_max(tr.min, pos2(vx, tr.max.y)),
                    1.5,
                    white,
                );
                ui.painter().circle_filled(pos2(vx, track_y), 5.0, white);
                if sresp.hovered() || sresp.dragged() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if sresp.dragged() || sresp.clicked() {
                    any_interacted = true;
                    if let Some(p) = sresp.interact_pointer_pos() {
                        let new_vol =
                            (((p.x - tr.left()) / tr.width().max(1.0)).clamp(0.0, 1.0) * 100.0)
                                as f64;
                        self.volume = new_vol;
                        self.muted = false;
                        if let Some(mpv) = &self.mpv {
                            mpv.set_mute(false);
                            mpv.set_volume(new_vol);
                        }
                    }
                }
                if sresp.hovered() || sresp.dragged() || sresp.clicked() {
                    show_vol_pop = true;
                }
                let pop_vx = tr.left()
                    + tr.width()
                        * if self.muted {
                            0.0
                        } else {
                            (self.volume / 100.0).clamp(0.0, 1.0) as f32
                        };
                pop_anchor = Some((pop_vx, srect.top() - 4.0));
            }
            let vol_pop_t = ui.ctx().animate_bool_with_time(
                egui::Id::unique("player_vol_pop_anim"),
                show_vol_pop,
                0.12,
            );
            if vol_pop_t > 0.01 {
                let (ax, ay) = pop_anchor.unwrap_or((vol_rect.center().x, vol_rect.top() - 4.0));
                let vol_pct = if self.muted {
                    0
                } else {
                    self.volume.round() as i32
                };
                paint_volume_percent_pop(
                    ui.ctx(),
                    ax,
                    ay,
                    row_rect.left(),
                    row_rect.right(),
                    vol_pct,
                    vol_pop_t * alpha,
                );
            }
            let next_hover_rect = match slider_rect_opt {
                Some(sr) => vol_rect.union(sr).expand2(vec2(2.0, 4.0)),
                None => vol_rect,
            };
            ui.ctx()
                .data_mut(|d| d.insert_temp(vol_state_id, (Some(next_hover_rect), slider_dragging)));

            ui.add_space(4.0);
            if is_live {
                let dot_col = if at_live_edge {
                    theme::YT_RED.gamma_multiply(alpha)
                } else {
                    dim
                };
                let live_label = if at_live_edge {
                    i18n::t("common.live").to_owned()
                } else {
                    i18n::tf(
                        "watch.player.live_behind",
                        &[("dur", &format_duration(live_behind))],
                    )
                };
                let text_galley = ui.painter().layout_no_wrap(
                    live_label.clone(),
                    theme::semibold(12.2),
                    white,
                );
                let pill_w = 24.0 + text_galley.size().x;
                let (lrect, lresp) =
                    ui.allocate_exact_size(Vec2::new(pill_w, 24.0), Sense::click());
                if lresp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if lresp.hovered() || !at_live_edge {
                    ui.painter().rect_filled(
                        lrect,
                        12.0,
                        Color32::from_white_alpha((26.0 * alpha).round() as u8),
                    );
                }
                ui.painter()
                    .circle_filled(pos2(lrect.left() + 10.0, lrect.center().y), 3.6, dot_col);
                ui.painter().text(
                    pos2(lrect.left() + 18.0, lrect.center().y),
                    Align2::LEFT_CENTER,
                    live_label,
                    theme::semibold(12.2),
                    white,
                );
                if lresp
                    .on_hover_text(if at_live_edge {
                        i18n::t("watch.player.watching_live")
                    } else {
                        i18n::t("watch.player.jump_back_live")
                    })
                    .clicked()
                    && dur > 2.0
                {
                    any_interacted = true;
                    let vid = self.active_watch_id.as_deref().unwrap_or("");
                    let jump_id = egui::Id::unique(("live_jump_at", vid));
                    let soft_reload_id = egui::Id::unique(("live_soft_reload_at", vid));
                    let recent_jump = !at_live_edge
                        && ui
                            .ctx()
                            .data(|d| d.get_temp::<Instant>(jump_id))
                            .is_some_and(|t| t.elapsed() < Duration::from_secs(6));
                    let recent_soft_reload = !at_live_edge
                        && ui
                            .ctx()
                            .data(|d| d.get_temp::<Instant>(soft_reload_id))
                            .is_some_and(|t| t.elapsed() < Duration::from_secs(6));

                    let is_hlive = self.active_stream_urls.0.contains("/hlive/");
                    if let Some(dvr) = self.active_live_dvr.as_ref() {
                        if let Some(win) = self.backend.live_dvr_window(dvr.session_id) {
                            let edge_sq = win.head_sq.saturating_sub(2).max(win.start_sq);
                            self.seek_live_dvr_to_sq(edge_sq);
                        }
                    } else if recent_soft_reload {
                        ui.ctx().data_mut(|d| {
                            d.remove::<Instant>(jump_id);
                            d.remove::<Instant>(soft_reload_id);
                        });
                        self.reload_active_stream();
                        self.toast(i18n::t("watch.player.resync_live_toast"));
                    } else if (recent_jump || is_hlive) && !self.active_stream_urls.0.is_empty() {
                        ui.ctx().data_mut(|d| {
                            d.insert_temp(soft_reload_id, Instant::now());
                            d.insert_temp(jump_id, Instant::now());
                        });
                        self.live_seek_edge_pending = true;
                        if let Some(mpv) = &self.mpv {
                            mpv.set_live_stream_tuning(true);
                            mpv.load_stream(
                                &self.active_stream_urls.0,
                                self.active_stream_urls.1.as_deref(),
                                None,
                            );
                            mpv.set_paused(false);
                        }
                    } else {
                        ui.ctx().data_mut(|d| d.insert_temp(jump_id, Instant::now()));
                        self.live_seek_edge_pending = false;
                        if let Some(mpv) = &self.mpv {
                            mpv.seek_live_edge((dur - 8.0).max(0.0));
                            if self.playback.paused {
                                mpv.set_paused(false);
                            }
                        }
                    }
                }
            } else {
                ui.label(
                    RichText::new(format!(
                        "{} / {}",
                        format_duration(pos),
                        format_duration(dur)
                    ))
                    .font(theme::medium(12.2))
                    .color(white),
                );
            }

            let ch_title = self.watch.as_ref().and_then(|w| {
                w.chapters
                    .iter()
                    .rfind(|c| c.start_secs <= pos)
                    .map(|c| c.title.clone())
            });
            if let Some(ch_title) = &ch_title {
                let rem = ui.available_width();
                if rem > 60.0 {
                    let ch_resp = ui
                        .allocate_ui_with_layout(
                            Vec2::new(rem, 22.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(format!("• {ch_title}  ›"))
                                            .font(theme::medium(12.0))
                                            .color(dim),
                                    )
                                    .truncate()
                                    .sense(Sense::click()),
                                )
                            },
                        )
                        .inner;
                    if ch_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if ch_resp.clicked() {
                        any_interacted = true;
                        self.show_chapters = !self.show_chapters;
                    }
                }
            }

            if !is_shorts
                && !is_live
                && (!self.autocut.ai_segments.is_empty() || !self.autocut.ai_keep_spans.is_empty())
            {
                let rem = ui.available_width();
                if rem > 28.0 {
                    ui.add_space(4.0);
                    let active = self.show_ai_seekbar_parts;
                    let (btn_rect, btn_resp) =
                        ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                    let hov_t = ui
                        .ctx()
                        .animate_bool_with_time(btn_resp.id, btn_resp.hovered(), 0.12);
                    if btn_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if hov_t > 0.01 {
                        ui.painter().circle_filled(
                            btn_rect.center(),
                            11.5,
                            Color32::from_white_alpha((30.0 * hov_t * alpha).round() as u8),
                        );
                    }
                    let ico_col = if active {
                        Color32::from_rgb(186, 156, 255).gamma_multiply(alpha)
                    } else {
                        dim.gamma_multiply(0.75)
                    };
                    theme::draw_seekbar_tag_icon(
                        ui.painter(),
                        btn_rect.center(),
                        13.5,
                        ico_col,
                        active,
                    );
                    let tip = if active {
                        i18n::t("watch.player.ai_seekbar_parts_on_tip")
                    } else {
                        i18n::t("watch.player.ai_seekbar_parts_off_tip")
                    };
                    if btn_resp.on_hover_text(tip).clicked() {
                        any_interacted = true;
                        self.show_ai_seekbar_parts = !self.show_ai_seekbar_parts;
                    }
                }

                if self.show_ai_seekbar_parts && ch_title.is_none() {
                    if let Some(part) = self.autocut.ai_seekbar_part_at(pos, dur) {
                        let rem = ui.available_width();
                        if rem > 50.0 {
                            let part_col = if part.is_cut {
                                Color32::from_rgb(186, 156, 255).gamma_multiply(alpha * 0.9)
                            } else {
                                Color32::from_rgb(225, 212, 255).gamma_multiply(alpha)
                            };
                            let lbl_text = format!("{} {}", icon::SPARKLES, part.label);
                            let p_resp = ui
                                .allocate_ui_with_layout(
                                    Vec2::new(rem, 22.0),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(lbl_text)
                                                    .font(theme::medium(12.0))
                                                    .color(part_col),
                                            )
                                            .truncate()
                                            .sense(Sense::click()),
                                        )
                                    },
                                )
                                .inner;
                            let range_tip = if part.end.is_finite() && part.end > part.start {
                                format!(
                                    "{}-{} · {}",
                                    format_duration(part.start),
                                    format_duration(part.end),
                                    part.label
                                )
                            } else {
                                part.label.clone()
                            };
                            let p_resp = p_resp.on_hover_text(range_tip);
                            if p_resp.hovered() {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            if p_resp.clicked() {
                                any_interacted = true;
                                self.right_tab = RightTab::Transcript;
                                self.autocut.ai_panel_open = true;
                            }
                        }
                    }
                }
            }
        });

        // Right controls: Autoplay toggle, CC, Settings Gear, Theater, Fullscreen
        let mut right_ui = cui.new_child(
            egui::UiBuilder::new()
                .max_rect(right_rect)
                .layout(Layout::right_to_left(Align::Center)),
        );
        let rclip = right_ui.clip_rect().intersect(right_rect);
        right_ui.set_clip_rect(rclip);
        right_ui.spacing_mut().item_spacing.x = 3.0;
        {
            let ui = &mut right_ui;

            // Fullscreen
            let (fs_rect, fs_resp) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
            paint_hover_circle(ui, fs_rect, &fs_resp, alpha);
            theme::draw_fullscreen_icon(ui.painter(), fs_rect.center(), 17.0, white, self.fullscreen);
            if fs_resp
                .on_hover_text(if self.fullscreen {
                    i18n::t("watch.player.exit_fullscreen_f")
                } else {
                    i18n::t("watch.player.fullscreen_f")
                })
                .clicked()
            {
                any_interacted = true;
                self.toggle_fullscreen(ctx);
            }

            // Windows PiP (borderless always-on-top video-only window)
            if !is_shorts {
                let (pip_rect, pip_resp) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
                paint_hover_circle(ui, pip_rect, &pip_resp, alpha);
                draw_win_pip_icon(ui.painter(), pip_rect.center(), 16.0, white);
                if pip_resp
                    .on_hover_text(i18n::t("watch.player.win_pip_tip"))
                    .clicked()
                {
                    any_interacted = true;
                    self.toggle_win_pip(ctx);
                }
            }

            // Screenshot (sends to DropBoard when running, otherwise copies to Windows clipboard)
            let (ss_rect, ss_resp) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
            paint_hover_circle(ui, ss_rect, &ss_resp, alpha);
            theme::draw_camera_icon(
                ui.painter(),
                ss_rect.center(),
                17.0,
                white,
                self.dropboard_online,
            );
            let ss_key = self.shortcuts.screenshot.display();
            let ss_tip = if self.dropboard_online {
                i18n::tf("watch.player.screenshot_dropboard_tip", &[("key", &ss_key)])
            } else {
                i18n::tf("watch.player.screenshot_clipboard_tip", &[("key", &ss_key)])
            };
            if ss_resp.on_hover_text(ss_tip).clicked() {
                any_interacted = true;
                self.capture_video_screenshot();
            }

            // Theater mode (hidden in fullscreen and Shorts mode)
            if !self.fullscreen && !is_shorts {
                let (th_rect, th_resp) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
                paint_hover_circle(ui, th_rect, &th_resp, alpha);
                theme::draw_theater_icon(
                    ui.painter(),
                    th_rect.center(),
                    17.0,
                    white,
                    self.theater_mode,
                );
                if th_resp.on_hover_text(i18n::t("watch.player.theater_tip")).clicked() {
                    any_interacted = true;
                    self.theater_mode = !self.theater_mode;
                }
            }

            // Fullscreen Live Chat toggle (shown in fullscreen when video has live chat / replay)
            if self.fullscreen && !is_shorts && self.has_live_chat() {
                let chat_open = self.fullscreen_live_chat_open;
                let (ch_rect, ch_resp) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
                paint_hover_circle(ui, ch_rect, &ch_resp, alpha);
                let ch_col = if chat_open {
                    theme::yt_blue().gamma_multiply(alpha)
                } else {
                    white
                };
                theme::draw_comment_icon(ui.painter(), ch_rect.center(), 17.0, ch_col);
                if chat_open {
                    ui.painter().line_segment(
                        [
                            pos2(ch_rect.center().x - 8.0, ch_rect.bottom() - 4.5),
                            pos2(ch_rect.center().x + 8.0, ch_rect.bottom() - 4.5),
                        ],
                        Stroke::new(2.0, theme::yt_blue().gamma_multiply(alpha)),
                    );
                }
                let is_live_chat = self.watch.as_ref().is_some_and(|w| w.is_live);
                let ch_tip = match (is_live_chat, chat_open) {
                    (true, true) => i18n::t("watch.player.hide_live_chat"),
                    (true, false) => i18n::t("watch.player.show_live_chat"),
                    (false, true) => i18n::t("watch.player.hide_chat_replay"),
                    (false, false) => i18n::t("watch.player.show_chat_replay"),
                };
                if ch_resp.on_hover_text(ch_tip).clicked() {
                    any_interacted = true;
                    self.toggle_fullscreen_live_chat();
                }
            }

            // Sleep timer quick toggle button
            let sleep_active = self.sleep_timer != SleepTimer::Off;
            let (sl_rect, sl_resp) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
            paint_hover_circle(ui, sl_rect, &sl_resp, alpha);
            theme::draw_sleep_timer_icon(
                ui.ctx(),
                ui.painter(),
                sl_rect.center(),
                17.0,
                if sleep_active || self.player_menu == PlayerMenu::SleepTimer {
                    theme::yt_blue().gamma_multiply(alpha)
                } else {
                    white
                },
            );
            if sleep_active {
                let dot_r = Rect::from_min_size(
                    pos2(sl_rect.right() - 10.0, sl_rect.top() + 6.0),
                    vec2(6.0, 6.0),
                );
                ui.painter().circle_filled(
                    dot_r.center(),
                    3.0,
                    theme::yt_blue().gamma_multiply(alpha),
                );
            }
            let sleep_tip = match self.sleep_timer_remaining_label() {
                Some(rem) => i18n::tf("watch.player.sleep_timer_rem", &[("rem", &rem)]),
                None => i18n::t("watch.player.sleep_timer").to_owned(),
            };
            if sl_resp.on_hover_text(sleep_tip).clicked() {
                any_interacted = true;
                toggled_menu = true;
                self.player_menu = if self.player_menu == PlayerMenu::SleepTimer {
                    PlayerMenu::None
                } else {
                    PlayerMenu::SleepTimer
                };
            }

            // Settings Gear button (YouTube-style submenu popover)
            let (gear_rect, gear_resp) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
            paint_hover_circle(ui, gear_rect, &gear_resp, alpha);
            theme::draw_icon_centered(
                ui.painter(),
                gear_rect.center(),
                icon::SETTINGS,
                17.0,
                if self.player_menu.is_settings_family() {
                    theme::yt_red_or_accent().gamma_multiply(alpha)
                } else {
                    white
                },
            );
            // Tiny 4K / HD badge on gear when active quality >= 720p
            let active_h = self
                .selected_format_idx
                .and_then(|i| self.watch.as_ref()?.video_formats.get(i))
                .map(|f| f.quality_class())
                .unwrap_or_else(|| self.playback.video_h.max(0) as u32);
            let qual_badge = if active_h >= 2160 {
                Some("4K")
            } else if active_h >= 720 {
                Some("HD")
            } else {
                None
            };
            if let Some(badge_txt) = qual_badge {
                let hd_rect = Rect::from_min_size(
                    pos2(gear_rect.right() - 15.0, gear_rect.top() + 4.0),
                    vec2(14.0, 9.0),
                );
                ui.painter().rect_filled(
                    hd_rect,
                    2.0,
                    theme::yt_red_or_accent().gamma_multiply(alpha),
                );
                ui.painter().text(
                    hd_rect.center(),
                    Align2::CENTER_CENTER,
                    badge_txt,
                    theme::bold(6.5),
                    theme::on_yt_red_or_accent().gamma_multiply(alpha),
                );
            }
            if gear_resp.on_hover_text(i18n::t("nav.settings")).clicked() {
                any_interacted = true;
                toggled_menu = true;
                self.player_menu = if self.player_menu.is_settings_family() {
                    PlayerMenu::None
                } else {
                    PlayerMenu::Settings
                };
            }

            // Captions (CC) button (hidden in compact Shorts bar unless active)
            let has_cc = !is_shorts
                && self
                    .watch
                    .as_ref()
                    .is_some_and(|w| !w.captions.is_empty());
            if has_cc {
                let (cc_rect, cc_resp) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
                paint_hover_circle(ui, cc_rect, &cc_resp, alpha);
                let box_r = Rect::from_center_size(cc_rect.center(), vec2(22.0, 16.0));
                ui.painter().rect_stroke(
                    box_r,
                    3.0,
                    Stroke::new(1.5, white),
                    egui::StrokeKind::Middle,
                );
                ui.painter().text(
                    box_r.center(),
                    Align2::CENTER_CENTER,
                    "CC",
                    theme::bold(8.5),
                    white,
                );
                if self.selected_caption_idx.is_some() || self.secondary_caption_idx.is_some() {
                    ui.painter().line_segment(
                        [
                            pos2(box_r.left() + 2.0, box_r.bottom() + 2.5),
                            pos2(box_r.right() - 2.0, box_r.bottom() + 2.5),
                        ],
                        Stroke::new(2.0, theme::yt_red_or_accent().gamma_multiply(alpha)),
                    );
                }
                if cc_resp.on_hover_text(i18n::t("watch.player.captions_tip")).clicked() {
                    any_interacted = true;
                    toggled_menu = true;
                    self.player_menu = if self.player_menu == PlayerMenu::Captions {
                        PlayerMenu::None
                    } else {
                        PlayerMenu::Captions
                    };
                }
            }

            if !is_shorts {
                // YouTube-style Autoplay pill switch
                let (ap_rect, ap_resp) =
                    ui.allocate_exact_size(Vec2::new(34.0, 24.0), Sense::click());
                let ap_t = ui.ctx().animate_bool_with_time(
                    egui::Id::unique("player_autoplay_switch"),
                    self.autoplay_next,
                    0.15,
                );
                if ap_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let pill = Rect::from_center_size(ap_rect.center(), vec2(26.0, 12.0));
                ui.painter().rect_filled(
                    pill,
                    6.0,
                    Color32::from_white_alpha(((60.0 + 70.0 * ap_t) * alpha).round() as u8),
                );
                let knob_x = pill.left() + 6.0 + 14.0 * ap_t;
                let knob_c = pos2(knob_x, pill.center().y);
                ui.painter().circle_filled(knob_c, 7.0, white);
                let glyph_col = Color32::from_black_alpha((220.0 * alpha).round() as u8);
                if self.autoplay_next {
                    let tri = vec![
                        pos2(knob_c.x - 2.0, knob_c.y - 3.0),
                        pos2(knob_c.x + 3.0, knob_c.y),
                        pos2(knob_c.x - 2.0, knob_c.y + 3.0),
                    ];
                    ui.painter()
                        .add(egui::Shape::convex_polygon(tri, glyph_col, Stroke::NONE));
                } else {
                    for dx in [-1.8f32, 1.2] {
                        ui.painter().rect_filled(
                            Rect::from_min_size(pos2(knob_c.x + dx, knob_c.y - 2.8), vec2(1.4, 5.6)),
                            0.4,
                            glyph_col,
                        );
                    }
                }
                if ap_resp
                    .on_hover_text(if self.autoplay_next {
                        i18n::t("watch.player.autoplay_on_tip")
                    } else {
                        i18n::t("watch.player.autoplay_off_tip")
                    })
                    .clicked()
                {
                    any_interacted = true;
                    self.autoplay_next = !self.autoplay_next;
                }

                // YouTube "Jump ahead" pill (skips ahead to next Most Replayed peak or past sponsor)
                if let Some((jump_to, reason)) = jump_ahead_target {
                    let ja_lbl = i18n::t("watch.player.jump_ahead");
                    let ja_tw = ui
                        .painter()
                        .layout_no_wrap(ja_lbl.to_owned(), theme::semibold(11.5), white)
                        .size()
                        .x;
                    let ja_w = (26.0 + ja_tw + 14.0).max(104.0);
                    if ui.available_width() >= ja_w + 4.0 {
                        ui.add_space(4.0);
                        let (ja_rect, ja_resp) =
                            ui.allocate_exact_size(Vec2::new(ja_w, 28.0), Sense::click());
                        let ja_hover = ui.ctx().animate_bool_with_time(
                            ja_resp.id,
                            ja_resp.hovered(),
                            0.12,
                        );
                        if ja_resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        let pill_bg = Color32::from_rgba_unmultiplied(
                            30,
                            30,
                            34,
                            ((195.0 + 40.0 * ja_hover) * alpha).round() as u8,
                        );
                        ui.painter().rect_filled(ja_rect, 14.0, pill_bg);
                        ui.painter().rect_stroke(
                            ja_rect,
                            14.0,
                            Stroke::new(
                                1.0,
                                Color32::from_white_alpha(((38.0 + 42.0 * ja_hover) * alpha).round() as u8),
                            ),
                            egui::StrokeKind::Inside,
                        );
                        // Small double-arrow fast-forward glyph
                        let gx = ja_rect.left() + 14.0;
                        let gy = ja_rect.center().y;
                        for dx in [-2.5_f32, 2.5_f32] {
                            let tri = vec![
                                pos2(gx + dx - 2.2, gy - 3.6),
                                pos2(gx + dx + 2.6, gy),
                                pos2(gx + dx - 2.2, gy + 3.6),
                            ];
                            ui.painter().add(egui::Shape::convex_polygon(tri, white, Stroke::NONE));
                        }
                        ui.painter().text(
                            pos2(ja_rect.left() + 26.0, gy),
                            Align2::LEFT_CENTER,
                            ja_lbl,
                            theme::semibold(11.5),
                            white,
                        );
                        let tip = format!("{reason} ({})", format_duration(jump_to));
                        if ja_resp.on_hover_text(tip).clicked() {
                            any_interacted = true;
                            if let Some(m) = &self.mpv {
                                m.seek_abs(jump_to);
                                self.playback.time_pos = jump_to;
                                self.trigger_hud(
                                    HudIcon::SeekForward,
                                    i18n::tf(
                                        "watch.player.jumped_to_toast",
                                        &[("time", &format_duration(jump_to))],
                                    ),
                                );
                            }
                        }
                    }
                }
            }
        }

        (any_interacted, toggled_menu)
    }

    pub(super) fn draw_stats_for_nerds(&mut self, ui: &mut egui::Ui, video_rect: Rect) {
        let vid_id = self
            .watch
            .as_ref()
            .map_or("-", |w| w.id.as_str());
        let fmt_lbl = self
            .selected_format_idx
            .and_then(|i| self.watch.as_ref()?.video_formats.get(i))
            .map(|f| f.label())
            .unwrap_or_else(|| i18n::t("watch.popovers.auto").to_owned());
        let res_str = if self.playback.video_w > 0 {
            format!(
                "{}x{} @ {:.1} fps ({fmt_lbl})",
                self.playback.video_w, self.playback.video_h, self.playback.fps
            )
        } else {
            fmt_lbl
        };
        let codecs_str = match (
            self.playback.video_codec.is_empty(),
            self.playback.audio_codec.is_empty(),
        ) {
            (false, false) => format!(
                "{} / {}",
                self.playback.video_codec, self.playback.audio_codec
            ),
            (false, true) => self.playback.video_codec.clone(),
            _ => i18n::t("watch.player.resolving").to_owned(),
        };
        let hwdec_str = match self.playback.hwdec.as_str() {
            "no" => crate::model::HwdecMode::Software.label().to_owned(),
            "" => "—".to_owned(),
            active => active.to_owned(),
        };
        #[cfg(windows)]
        let renderer = self.mpv.as_ref()
            .map_or("—", |m| m.renderer_label(self.playback.native_window));
        let rows = [
            (i18n::t("watch.player.stats_video_id"), vid_id.to_owned()),
            (
                i18n::t("watch.player.stats_viewport"),
                format!(
                    "{}x{}",
                    video_rect.width().round() as i32,
                    video_rect.height().round() as i32
                ),
            ),
            (i18n::t("watch.player.stats_stream"), res_str),
            (i18n::t("watch.player.stats_codecs"), codecs_str),
            #[cfg(windows)]
            (i18n::t("settings.engine.renderer"), renderer.to_owned()),
            (i18n::t("watch.player.stats_hwdec"), hwdec_str),
            (
                i18n::t("watch.player.stats_buffer"),
                i18n::tf(
                    "watch.player.stats_buffer_val",
                    &[("secs", &format!("{:.1}", self.playback.cache_duration))],
                ),
            ),
            (
                i18n::t("watch.player.stats_dropped"),
                i18n::tf(
                    "watch.player.stats_dropped_val",
                    &[("count", &self.playback.dropped_frames.to_string())],
                ),
            ),
            (
                i18n::t("watch.player.stats_source"),
                {
                    let base = if !self.stream_source.is_empty() {
                        self.stream_source.as_str()
                    } else if self.used_ytdlp {
                        i18n::t("watch.player.stats_ytdlp")
                    } else {
                        i18n::t("watch.player.stats_innertube")
                    };
                    if self.active_stream_urls.0.starts_with("http://127.0.0.1") {
                        i18n::tf("watch.player.stats_range_proxy", &[("base", base)])
                    } else {
                        base.to_owned()
                    }
                },
            ),
        ];

        let max_w = 340.0_f32.min((video_rect.width() - 28.0).max(180.0));
        let max_h = (video_rect.height() - 28.0).max(80.0);
        let avail_rect = Rect::from_min_size(
            video_rect.min + vec2(14.0, 14.0),
            vec2(max_w, max_h),
        );
        let mut close_stats = false;
        let mut container = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(avail_rect)
                .layout(Layout::top_down(Align::Min)),
        );
        Frame::new()
            .fill(Color32::from_rgba_unmultiplied(16, 16, 20, 224))
            .stroke(Stroke::new(1.0, Color32::from_white_alpha(34)))
            .corner_radius(10.0)
            .inner_margin(Margin::symmetric(12, 10))
            .show(&mut container, |ui| {
                ui.set_width((max_w - 24.0).max(140.0));
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(i18n::t("watch.player.stats_title"))
                            .font(theme::semibold(12.5))
                            .color(Color32::WHITE),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button(icon::X.to_string()).clicked() {
                            close_stats = true;
                        }
                    });
                });
                ui.add_space(2.0);
                let label_col_w = 90.0_f32.min((max_w - 24.0) * 0.42);
                for (k, v) in rows {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.add_sized(
                            vec2(label_col_w, 16.0),
                            egui::Label::new(
                                RichText::new(format!("{k}:"))
                                    .font(theme::semibold(11.0))
                                    .color(theme::text_dim()),
                            )
                            .truncate(),
                        );
                        crate::ui::cards::draw_selectable_label_truncated(
                            ui,
                            ("sfn", k),
                            &v,
                            theme::regular(11.0),
                            Color32::WHITE,
                            (max_w - 24.0 - label_col_w - 10.0).max(60.0),
                        );
                    });
                }
            });
        if close_stats {
            self.show_stats_for_nerds = false;
        }
    }

    pub(super) fn draw_hud_feedback(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, rect: Rect) {
        let Some((hud_ico, msg, at)) = &self.hud_feedback else {
            return;
        };
        let elapsed = at.elapsed().as_secs_f32();
        if elapsed > 0.60 {
            self.hud_feedback = None;
            return;
        }
        ctx.request_repaint();
        let progress = (elapsed / 0.60).clamp(0.0, 1.0);
        let alpha = (1.0 - progress).powf(1.25).clamp(0.0, 1.0);
        let fg = Color32::from_white_alpha((245.0 * alpha).round() as u8);
        let bg = Color32::from_black_alpha((155.0 * alpha).round() as u8);

        // Clean YouTube-style circular icon-only pulse for Play / Pause (no text clutter)
        if matches!(hud_ico, HudIcon::Play | HudIcon::Pause) || msg.is_empty() {
            let radius = 26.0 + 10.0 * progress;
            let c = rect.center();
            ui.painter().circle_filled(c, radius, bg);
            let scale = 1.0 + 0.16 * progress;
            match hud_ico {
                HudIcon::Play => {
                    let tri = vec![
                        pos2(c.x - 5.5 * scale, c.y - 9.0 * scale),
                        pos2(c.x + 9.5 * scale, c.y),
                        pos2(c.x - 5.5 * scale, c.y + 9.0 * scale),
                    ];
                    ui.painter()
                        .add(egui::Shape::convex_polygon(tri, fg, Stroke::NONE));
                }
                HudIcon::Pause => {
                    let bar_w = 4.6 * scale;
                    let bar_h = 16.5 * scale;
                    let gap = 3.2 * scale;
                    for dx in [-(bar_w + gap * 0.5), gap * 0.5] {
                        ui.painter().rect_filled(
                            Rect::from_min_size(
                                pos2(c.x + dx, c.y - bar_h * 0.5),
                                vec2(bar_w, bar_h),
                            ),
                            1.4,
                            fg,
                        );
                    }
                }
                _ => {}
            }
            return;
        }

        let galley = ui
            .painter()
            .layout_no_wrap(msg.clone(), theme::semibold(13.5), fg);
        let pill_w = (galley.size().x + 56.0).clamp(112.0, (rect.width() - 32.0).max(112.0));
        let pill = Rect::from_center_size(rect.center(), vec2(pill_w, 42.0));
        ui.painter().rect_filled(pill, 21.0, bg);
        let ico_center = pos2(pill.left() + 24.0, pill.center().y);
        match hud_ico {
            HudIcon::SeekBack => {
                for ox in [-5.0f32, 2.0] {
                    let tri = vec![
                        pos2(ico_center.x + ox + 4.0, ico_center.y - 5.0),
                        pos2(ico_center.x + ox - 2.0, ico_center.y),
                        pos2(ico_center.x + ox + 4.0, ico_center.y + 5.0),
                    ];
                    ui.painter()
                        .add(egui::Shape::convex_polygon(tri, fg, Stroke::NONE));
                }
            }
            HudIcon::SeekForward => {
                for ox in [-3.0f32, 4.0] {
                    let tri = vec![
                        pos2(ico_center.x + ox - 4.0, ico_center.y - 5.0),
                        pos2(ico_center.x + ox + 2.0, ico_center.y),
                        pos2(ico_center.x + ox - 4.0, ico_center.y + 5.0),
                    ];
                    ui.painter()
                        .add(egui::Shape::convex_polygon(tri, fg, Stroke::NONE));
                }
            }
            HudIcon::VolumeOn => {
                theme::draw_icon_centered(ui.painter(), ico_center, icon::VOLUME_2, 16.0, fg);
            }
            HudIcon::VolumeMuted => {
                theme::draw_icon_centered(ui.painter(), ico_center, icon::VOLUME_X, 16.0, fg);
            }
            HudIcon::Play | HudIcon::Pause => {}
        }
        ui.painter().galley(
            pos2(pill.left() + 42.0, pill.center().y - galley.size().y * 0.5),
            galley,
            fg,
        );
    }

    fn draw_sponsorblock_overlay_pill(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        video_rect: Rect,
        controls_visible: bool,
    ) -> bool {
        let dur = self.playback.duration;
        let pos = self.playback.time_pos;
        let bottom_offset = if controls_visible { 78.0 } else { 20.0 };

        // 1. Recent skip Undo pill
        if self.sponsorblock_show_undo {
            if let Some(skip) = self.last_sponsor_skip {
                let elapsed = skip.at.elapsed().as_secs_f32();
                if elapsed < 6.5 {
                    ctx.request_repaint_after(Duration::from_millis(60));
                    let fade = if elapsed > 5.6 {
                        ((6.5 - elapsed) / 0.9).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    let [r, g, b] = skip.category.color_rgb();
                    let dot_col = Color32::from_rgb(r, g, b).gamma_multiply(fade);
                    let msg = i18n::tf(
                        "watch.player.sb_skipped",
                        &[("cat", skip.category.short_label())],
                    );
                    let msg_galley = ui.painter().layout_no_wrap(
                        msg,
                        theme::medium(12.0),
                        Color32::WHITE.gamma_multiply(fade),
                    );
                    let undo_galley = ui.painter().layout_no_wrap(
                        i18n::t("watch.player.sb_undo").to_owned(),
                        theme::semibold(12.0),
                        theme::yt_blue().gamma_multiply(fade),
                    );
                    let pill_h = 32.0;
                    let pill_w = 14.0
                        + 8.0
                        + 8.0
                        + msg_galley.size().x
                        + 12.0
                        + 1.0
                        + 10.0
                        + undo_galley.size().x
                        + 14.0;
                    let pill_rect = Rect::from_min_size(
                        pos2(
                            (video_rect.right() - pill_w - 16.0).max(video_rect.left() + 12.0),
                            (video_rect.bottom() - bottom_offset - pill_h)
                                .max(video_rect.top() + 12.0),
                        ),
                        vec2(pill_w, pill_h),
                    );
                    let bg = Color32::from_rgba_unmultiplied(
                        18,
                        18,
                        22,
                        (228.0 * fade).round() as u8,
                    );
                    ui.painter().rect_filled(pill_rect, 16.0, bg);
                    ui.painter().rect_stroke(
                        pill_rect,
                        16.0,
                        Stroke::new(
                            1.0,
                            Color32::from_white_alpha((44.0 * fade).round() as u8),
                        ),
                        egui::StrokeKind::Inside,
                    );
                    let mut x = pill_rect.left() + 14.0;
                    let cy = pill_rect.center().y;
                    ui.painter().circle_filled(pos2(x + 4.0, cy), 4.0, dot_col);
                    x += 16.0;
                    ui.painter().galley(
                        pos2(x, cy - msg_galley.size().y * 0.5),
                        msg_galley.clone(),
                        Color32::WHITE.gamma_multiply(fade),
                    );
                    x += msg_galley.size().x + 12.0;
                    ui.painter().line_segment(
                        [
                            pos2(x, pill_rect.top() + 7.0),
                            pos2(x, pill_rect.bottom() - 7.0),
                        ],
                        Stroke::new(
                            1.0,
                            Color32::from_white_alpha((35.0 * fade).round() as u8),
                        ),
                    );
                    let undo_rect =
                        Rect::from_min_max(pos2(x + 2.0, pill_rect.top()), pill_rect.max);
                    let undo_resp = ui.interact(
                        undo_rect,
                        ui.scope_id().with("sb_undo_btn"),
                        Sense::click(),
                    );
                    if undo_resp.hovered() {
                        ctx.set_cursor_icon(CursorIcon::PointingHand);
                        ui.painter().rect_filled(
                            undo_rect.shrink2(vec2(3.0, 3.0)),
                            13.0,
                            Color32::from_white_alpha((24.0 * fade).round() as u8),
                        );
                    }
                    ui.painter().galley(
                        pos2(
                            undo_rect.center().x - undo_galley.size().x * 0.5,
                            cy - undo_galley.size().y * 0.5,
                        ),
                        undo_galley,
                        theme::yt_blue().gamma_multiply(fade),
                    );
                    let pill_resp = ui.interact(
                        pill_rect,
                        ui.scope_id().with("sb_undo_pill"),
                        Sense::hover(),
                    );
                    if undo_resp.clicked() {
                        self.undo_last_sponsor_skip();
                        return true;
                    }
                    return pill_resp.hovered() || undo_resp.hovered();
                }
            }
        }

        // 2. Manual-Skip pill when playback is inside a ManualSkip segment
        if !self.sponsorblock_enabled || dur <= 0.0 {
            return false;
        }
        let whitelisted = self
            .watch
            .as_ref()
            .is_some_and(|w| self.is_channel_whitelisted_for_sb(w.channel_id.as_deref(), &w.channel));
        if whitelisted {
            return false;
        }
        let active_manual = self.sponsor_segments.iter().copied().find(|s| {
            !s.is_poi
                && self.sponsor_action(s.category) == SponsorAction::ManualSkip
                && s.fits(dur)
                && pos >= s.start
                && pos < s.end - 0.35
                && !crate::ui::playback::is_segment_unskipped(&self.sponsor_unskipped, s)
        });
        let Some(seg) = active_manual else {
            return false;
        };
        let [r, g, b] = seg.category.color_rgb();
        let dot_col = Color32::from_rgb(r, g, b);
        let label = i18n::tf(
            "watch.player.sb_skip",
            &[("cat", seg.category.short_label())],
        );
        let galley = ui
            .painter()
            .layout_no_wrap(label, theme::semibold(12.0), Color32::WHITE);
        let pill_h = 32.0;
        let pill_w = 14.0 + 8.0 + 8.0 + galley.size().x + 8.0 + 12.0 + 12.0;
        let pill_rect = Rect::from_min_size(
            pos2(
                (video_rect.right() - pill_w - 16.0).max(video_rect.left() + 12.0),
                (video_rect.bottom() - bottom_offset - pill_h).max(video_rect.top() + 12.0),
            ),
            vec2(pill_w, pill_h),
        );
        let resp = ui.interact(
            pill_rect,
            ui.scope_id().with("sb_manual_skip_pill"),
            Sense::click(),
        );
        let hov = ctx.animate_bool_with_time(resp.id, resp.hovered(), 0.12);
        if resp.hovered() {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        ui.painter().rect_filled(
            pill_rect,
            16.0,
            Color32::from_rgba_unmultiplied(20, 20, 24, (220.0 + 28.0 * hov).round() as u8),
        );
        ui.painter().rect_stroke(
            pill_rect,
            16.0,
            Stroke::new(1.2, dot_col.gamma_multiply(0.75 + 0.25 * hov)),
            egui::StrokeKind::Inside,
        );
        let cy = pill_rect.center().y;
        let mut x = pill_rect.left() + 14.0;
        ui.painter().circle_filled(pos2(x + 4.0, cy), 4.0, dot_col);
        x += 16.0;
        ui.painter().galley(
            pos2(x, cy - galley.size().y * 0.5),
            galley.clone(),
            Color32::WHITE,
        );
        x += galley.size().x + 10.0;
        let gx = x + 4.0;
        for dx in [-2.5_f32, 2.5_f32] {
            let tri = vec![
                pos2(gx + dx - 2.2, cy - 3.6),
                pos2(gx + dx + 2.6, cy),
                pos2(gx + dx - 2.2, cy + 3.6),
            ];
            ui.painter()
                .add(egui::Shape::convex_polygon(tri, Color32::WHITE, Stroke::NONE));
        }
        let hovered = resp.hovered();
        if resp
            .on_hover_text(i18n::tf(
                "watch.player.sb_skip_to",
                &[("time", &format_duration(seg.end))],
            ))
            .clicked()
        {
            self.skip_sponsor_segment(seg, pos, dur, false);
            return true;
        }
        hovered
    }
}

pub(super) fn overlay_icon_btn(
    ui: &mut egui::Ui,
    ico: char,
    size: f32,
    color: Color32,
    tooltip: &str,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
    let alpha = color.a() as f32 / 255.0;
    paint_hover_circle(ui, rect, &resp, alpha);
    theme::draw_icon_centered(ui.painter(), rect.center(), ico, size, color);
    resp.on_hover_text(tooltip).clicked()
}

pub(super) fn paint_hover_circle(ui: &egui::Ui, rect: Rect, resp: &egui::Response, alpha: f32) {
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if hover_t > 0.01 {
        ui.painter().circle_filled(
            rect.center(),
            16.0,
            Color32::from_white_alpha((30.0 * hover_t * alpha).round() as u8),
        );
    }
}

pub(super) fn paint_vertical_gradient_rounded(
    painter: &egui::Painter,
    rect: Rect,
    top_col: Color32,
    bottom_col: Color32,
    bottom_radius: f32,
) {
    let r = bottom_radius.min(rect.width() * 0.5).min(rect.height());
    if r <= 0.5 {
        paint_vertical_gradient(painter, rect, top_col, bottom_col);
        return;
    }
    let split_y = rect.bottom() - r;
    let frac = ((split_y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
    let lerp_col = |t: f32| -> Color32 {
        Color32::from_rgba_premultiplied(
            ((top_col.r() as f32) + ((bottom_col.r() as f32) - (top_col.r() as f32)) * t).round()
                as u8,
            ((top_col.g() as f32) + ((bottom_col.g() as f32) - (top_col.g() as f32)) * t).round()
                as u8,
            ((top_col.b() as f32) + ((bottom_col.b() as f32) - (top_col.b() as f32)) * t).round()
                as u8,
            ((top_col.a() as f32) + ((bottom_col.a() as f32) - (top_col.a() as f32)) * t).round()
                as u8,
        )
    };
    let mid_col = lerp_col(frac);
    let top_band = Rect::from_min_max(rect.min, pos2(rect.right(), split_y));
    paint_vertical_gradient(painter, top_band, top_col, mid_col);

    // Bottom rounded band using horizontal strips so alpha gradient & rounded corners both match cleanly
    let strips = 8usize;
    for s in 0..strips {
        let t0 = s as f32 / strips as f32;
        let t1 = (s + 1) as f32 / strips as f32;
        let y0 = split_y + r * t0;
        let y1 = split_y + r * t1;
        let dy = ((y0 + y1) * 0.5) - split_y;
        let x_span = (r * r - dy * dy).max(0.0).sqrt();
        let inset = r - x_span;
        let band = Rect::from_min_max(pos2(rect.left() + inset, y0), pos2(rect.right() - inset, y1));
        let col0 = lerp_col(frac + (1.0 - frac) * t0);
        let col1 = lerp_col(frac + (1.0 - frac) * t1);
        paint_vertical_gradient(painter, band, col0, col1);
    }
}

pub(super) fn paint_vertical_gradient(
    painter: &egui::Painter,
    rect: Rect,
    top_col: Color32,
    bottom_col: Color32,
) {
    let mut mesh = egui::epaint::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top_col);
    mesh.colored_vertex(rect.right_top(), top_col);
    mesh.colored_vertex(rect.right_bottom(), bottom_col);
    mesh.colored_vertex(rect.left_bottom(), bottom_col);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
}

pub(super) fn draw_buffering_overlay_with_reload(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    rect: Rect,
    radius: f32,
    _label: &str,
    show_reload: bool,
) -> bool {
    // Clean minimal YouTube-style loading ring (no dark pill box, no text clutter)
    ui.painter()
        .rect_filled(rect, radius, Color32::from_black_alpha(48));

    let compact = rect.width() < 280.0 || rect.height() < 160.0;
    let c = rect.center();
    let t = ctx.input(|i| i.time) as f32;
    ctx.request_repaint_after(Duration::from_millis(33));

    let r = if compact { 12.0 } else { 22.0 };
    let stroke_w = if compact { 2.6 } else { 3.6 };
    let spin_center = if show_reload {
        pos2(c.x, c.y - if compact { 12.0 } else { 18.0 })
    } else {
        c
    };
    let start_angle = t * 4.8;
    let sweep = std::f32::consts::PI * (1.28 + 0.34 * (t * 2.2).sin());

    let steps = 28;
    let pts: Vec<egui::Pos2> = (0..=steps)
        .map(|k| {
            let a = start_angle + sweep * (k as f32 / steps as f32);
            pos2(spin_center.x + r * a.cos(), spin_center.y + r * a.sin())
        })
        .collect();
    ui.painter()
        .add(egui::Shape::line(pts, Stroke::new(stroke_w, Color32::WHITE)));

    if show_reload {
        let font = theme::semibold(if compact { 10.5 } else { 11.5 });
        let galley = ui
            .painter()
            .layout_no_wrap(i18n::t("common.reload").to_owned(), font, Color32::WHITE);
        let ico_sz = if compact { 10.5 } else { 11.5 };
        let gap = 6.0;
        let content_w = ico_sz + gap + galley.size().x;
        let btn_w = (content_w + if compact { 24.0 } else { 28.0 }).max(if compact { 78.0 } else { 90.0 });
        let btn_h = if compact { 24.0 } else { 28.0 };
        let btn_rect = Rect::from_center_size(
            pos2(c.x, spin_center.y + r + btn_h * 0.5 + 14.0),
            vec2(btn_w, btn_h),
        );
        let resp = ui.interact(
            btn_rect,
            egui::Id::unique("buffering_reload_btn"),
            Sense::click(),
        );
        if resp.hovered() {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        let bg = if resp.hovered() {
            Color32::from_rgba_unmultiplied(36, 36, 40, 232)
        } else {
            Color32::from_rgba_unmultiplied(20, 20, 24, 204)
        };
        ui.painter().rect_filled(btn_rect, btn_h * 0.5, bg);
        ui.painter().rect_stroke(
            btn_rect,
            btn_h * 0.5,
            Stroke::new(1.0, Color32::from_white_alpha(48)),
            egui::StrokeKind::Inside,
        );
        let start_x = btn_rect.center().x - content_w * 0.5;
        theme::draw_refresh_icon(
            ui.painter(),
            pos2(start_x + ico_sz * 0.5, btn_rect.center().y),
            ico_sz,
            Color32::WHITE,
        );
        ui.painter().galley(
            pos2(
                start_x + ico_sz + gap,
                btn_rect.center().y - galley.size().y * 0.5,
            ),
            galley,
            Color32::WHITE,
        );
        return resp.clicked();
    }
    false
}

pub(super) fn draw_waiting_room_overlay(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    rect: Rect,
    radius: f32,
    message: &str,
) -> bool {
    ui.painter()
        .rect_filled(rect, radius, Color32::from_black_alpha(128));
    let compact = rect.width() < 340.0 || rect.height() < 190.0;
    let card_w = if compact {
        (rect.width() - 24.0).clamp(160.0, 290.0)
    } else {
        (rect.width() - 48.0).clamp(280.0, 440.0)
    };
    let card_h = if compact { 86.0 } else { 132.0 };
    let card_rect = Rect::from_center_size(rect.center(), vec2(card_w, card_h));
    ui.painter()
        .rect_filled(card_rect, 14.0, Color32::from_rgba_unmultiplied(18, 20, 26, 232));
    ui.painter().rect_stroke(
        card_rect,
        14.0,
        Stroke::new(1.0, Color32::from_white_alpha(32)),
        egui::StrokeKind::Inside,
    );

    let mut clicked_check = false;
    let mut cui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(card_rect.shrink(if compact { 10.0 } else { 16.0 }))
            .layout(Layout::top_down(Align::Center)),
    );
    cui.spacing_mut().item_spacing.y = if compact { 6.0 } else { 10.0 };
    if !compact {
        cui.horizontal(|ui| {
            let lbl = format!("{}  {}", icon::RADIO, i18n::t("watch.player.upcoming_live"));
            let galley = ui
                .painter()
                .layout_no_wrap(lbl.clone(), theme::semibold(14.0), Color32::WHITE);
            let pad = ((ui.available_width() - galley.size().x) * 0.5).max(0.0);
            if pad > 0.0 {
                ui.add_space(pad);
            }
            ui.label(
                RichText::new(lbl)
                    .font(theme::semibold(14.0))
                    .color(Color32::WHITE),
            );
        });
    }
    cui.add(
        egui::Label::new(
            RichText::new(message)
                .font(theme::regular(if compact { 11.5 } else { 13.0 }))
                .color(Color32::from_rgb(214, 222, 234)),
        )
        .truncate(),
    );

    let btn_label = if compact {
        i18n::t("common.refresh")
    } else {
        i18n::t("watch.player.check_now")
    };
    let btn_font = theme::semibold(if compact { 11.0 } else { 12.5 });
    let btn_galley = cui
        .painter()
        .layout_no_wrap(btn_label.to_owned(), btn_font, Color32::WHITE);
    let ico_sz = if compact { 11.5 } else { 13.0 };
    let gap = 7.0;
    let content_w = ico_sz + gap + btn_galley.size().x;
    let btn_w = (content_w + if compact { 26.0 } else { 32.0 }).max(if compact { 92.0 } else { 122.0 });
    let btn_h = if compact { 26.0 } else { 32.0 };
    let (brect, bresp) = cui.allocate_exact_size(vec2(btn_w, btn_h), Sense::click());
    if bresp.hovered() {
        ctx.set_cursor_icon(CursorIcon::PointingHand);
    }
    let fill = if bresp.hovered() {
        Color32::from_white_alpha(46)
    } else {
        Color32::from_white_alpha(28)
    };
    cui.painter().rect_filled(brect, btn_h * 0.5, fill);
    let start_x = brect.center().x - content_w * 0.5;
    theme::draw_refresh_icon(
        cui.painter(),
        pos2(start_x + ico_sz * 0.5, brect.center().y),
        ico_sz,
        Color32::WHITE,
    );
    cui.painter().galley(
        pos2(
            start_x + ico_sz + gap,
            brect.center().y - btn_galley.size().y * 0.5,
        ),
        btn_galley,
        Color32::WHITE,
    );
    if bresp.clicked() {
        clicked_check = true;
    }
    clicked_check
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StreamOverlayAction {
    None,
    Reload,
    LinkTv,
}

pub(super) fn draw_stream_error_overlay(
    ui: &mut egui::Ui,
    rect: Rect,
    radius: f32,
    message: &str,
    net_online: Option<bool>,
    allow_tv_link: bool,
) -> StreamOverlayAction {
    use crate::ui::{StreamNoticeKind, classify_stream_notice};

    ui.painter()
        .rect_filled(rect, radius, Color32::from_black_alpha(165));
    let info = classify_stream_notice(message, net_online);
    let compact = rect.width() < 320.0 || rect.height() < 180.0;
    let show_tv_btn =
        !compact && rect.width() >= 380.0 && allow_tv_link && info.kind == StreamNoticeKind::SessionExpired;
    let card_w = if compact {
        (rect.width() - 24.0).clamp(150.0, 270.0)
    } else {
        (rect.width() - 48.0).clamp(if show_tv_btn { 340.0 } else { 260.0 }, 430.0)
    };
    let card_h = if compact {
        86.0
    } else {
        132.0
    };
    let card_rect = Rect::from_center_size(rect.center(), vec2(card_w, card_h));
    let (card_bg, border_col, title_col, detail_col, pill_bg, pill_hover, pill_fg) = match info.kind
    {
        StreamNoticeKind::Network => {
            let border = if net_online == Some(false) {
                Color32::from_rgba_unmultiplied(245, 185, 90, 95)
            } else {
                theme::yt_blue().gamma_multiply(0.45)
            };
            let tcol = if net_online == Some(false) {
                Color32::from_rgb(248, 212, 145)
            } else {
                theme::text()
            };
            (
                Color32::from_rgba_unmultiplied(20, 24, 30, 242),
                border,
                tcol,
                Color32::from_rgb(188, 198, 212),
                Color32::from_rgb(241, 241, 241),
                Color32::WHITE,
                Color32::from_rgb(15, 15, 15),
            )
        }
        StreamNoticeKind::SessionExpired => (
            Color32::from_rgba_unmultiplied(24, 24, 28, 242),
            Color32::from_rgba_unmultiplied(245, 185, 90, 85),
            Color32::WHITE,
            theme::text_dim(),
            Color32::from_rgb(241, 241, 241),
            Color32::WHITE,
            Color32::from_rgb(15, 15, 15),
        ),
        StreamNoticeKind::Playback => (
            Color32::from_rgba_unmultiplied(24, 20, 22, 242),
            Color32::from_rgba_unmultiplied(235, 110, 110, 80),
            Color32::WHITE,
            Color32::from_rgb(225, 188, 188),
            theme::chip_hover(),
            Color32::from_rgb(76, 76, 80),
            Color32::WHITE,
        ),
    };
    ui.painter().rect_filled(card_rect, 12.0, card_bg);
    ui.painter().rect_stroke(
        card_rect,
        12.0,
        Stroke::new(1.0, border_col),
        egui::StrokeKind::Inside,
    );

    let mut action = StreamOverlayAction::None;
    let mut cui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(card_rect.shrink(if compact { 8.0 } else { 14.0 }))
            .layout(Layout::top_down(Align::Center)),
    );
    cui.spacing_mut().item_spacing.y = if compact { 6.0 } else { 9.0 };
    if !compact {
        cui.label(
            RichText::new(info.title)
                .font(theme::semibold(14.0))
                .color(title_col),
        );
    }
    cui.add(
        egui::Label::new(
            RichText::new(&info.detail)
                .font(theme::regular(if compact { 11.0 } else { 12.0 }))
                .color(detail_col),
        )
        .wrap(),
    );

    let btn_label = if compact {
        i18n::t("common.retry")
    } else if info.kind == StreamNoticeKind::Network {
        i18n::t("watch.player.retry_connection")
    } else {
        i18n::t("watch.player.reload_stream")
    };
    let btn_font = theme::semibold(if compact { 11.0 } else { 12.5 });
    let btn_galley = cui
        .painter()
        .layout_no_wrap(btn_label.to_owned(), btn_font, pill_fg);
    let ico_sz = if compact { 11.5 } else { 13.0 };
    let gap = 7.0;
    let content_w = ico_sz + gap + btn_galley.size().x;
    let btn_w =
        (content_w + if compact { 26.0 } else { 32.0 }).max(if compact { 96.0 } else { 136.0 });
    let btn_h = if compact { 26.0 } else { 32.0 };
    let tv_label = format!("{}  {}", theme::icon::RADIO, i18n::t("watch.player.link_tv_playback"));
    let tv_btn_w = if show_tv_btn {
        let g = cui.painter().layout_no_wrap(
            tv_label.clone(),
            theme::semibold(12.0),
            Color32::from_rgb(15, 15, 15),
        );
        (g.size().x + 28.0).max(136.0)
    } else {
        0.0
    };
    cui.horizontal(|ui| {
        let total_w = if show_tv_btn {
            btn_w + 8.0 + tv_btn_w
        } else {
            btn_w
        };
        let pad = ((ui.available_width() - total_w) * 0.5).max(0.0);
        if pad > 0.0 {
            ui.add_space(pad);
        }
        let (brect, bresp) = ui.allocate_exact_size(vec2(btn_w, btn_h), Sense::click());
        if bresp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let fill = if bresp.hovered() { pill_hover } else { pill_bg };
        ui.painter().rect_filled(brect, btn_h * 0.5, fill);
        let start_x = brect.center().x - content_w * 0.5;
        theme::draw_refresh_icon(
            ui.painter(),
            pos2(start_x + ico_sz * 0.5, brect.center().y),
            ico_sz,
            pill_fg,
        );
        ui.painter().galley(
            pos2(
                start_x + ico_sz + gap,
                brect.center().y - btn_galley.size().y * 0.5,
            ),
            btn_galley,
            pill_fg,
        );
        if bresp.clicked() {
            action = StreamOverlayAction::Reload;
        }
        if show_tv_btn {
            ui.add_space(8.0);
            let tv = ui
                .add(
                    egui::Button::new(
                        RichText::new(tv_label)
                            .font(theme::semibold(12.0))
                            .color(theme::on_accent()),
                    )
                    .fill(theme::yt_blue())
                    .corner_radius((btn_h * 0.5) as u8)
                    .min_size(vec2(tv_btn_w, btn_h)),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(i18n::t("watch.player.link_tv_tip"));
            if tv.clicked() {
                action = StreamOverlayAction::LinkTv;
            }
        }
    });
    action
}

fn sample_heatmap_intensity(heatmap: &[(f64, f64, f32)], t_secs: f64) -> f32 {
    if heatmap.is_empty() {
        return 0.0;
    }
    // Smooth cosine interpolation between bucket centers (start_secs, end_secs, intensity)
    let idx = heatmap.partition_point(|&(s, e, _)| (s + e) * 0.5 < t_secs);
    if idx == 0 {
        return heatmap[0].2;
    }
    if idx >= heatmap.len() {
        return heatmap[heatmap.len() - 1].2;
    }
    let (s0, e0, v0) = heatmap[idx - 1];
    let (s1, e1, v1) = heatmap[idx];
    let c0 = (s0 + e0) * 0.5;
    let c1 = (s1 + e1) * 0.5;
    let span = (c1 - c0).max(0.001);
    let frac = ((t_secs - c0) / span).clamp(0.0, 1.0) as f32;
    let smooth = 0.5 - 0.5 * (frac * std::f32::consts::PI).cos();
    v0 + (v1 - v0) * smooth
}

fn draw_seekbar_heatmap(
    painter: &egui::Painter,
    track: Rect,
    dur: f64,
    heatmap: &[(f64, f64, f32)],
    hot_t: f32,
    alpha: f32,
) {
    if dur <= 0.0 || heatmap.len() < 2 || track.width() < 24.0 || alpha <= 0.02 {
        return;
    }
    let samples = ((track.width() / 5.0).round() as usize).clamp(48, 160);
    let base_y = track.top() - 1.0;
    let max_h = 22.0 * (0.42 + 0.58 * hot_t);
    let top_col = Color32::from_white_alpha(((74.0 + 54.0 * hot_t) * alpha).round() as u8);
    let bot_col = Color32::from_white_alpha(((18.0 + 18.0 * hot_t) * alpha).round() as u8);
    let line_col = Color32::from_white_alpha(((110.0 + 75.0 * hot_t) * alpha).round() as u8);

    let mut mesh = egui::epaint::Mesh::default();
    let mut top_pts = Vec::with_capacity(samples + 1);
    for i in 0..=samples {
        let frac = i as f32 / samples as f32;
        let x = track.left() + frac * track.width();
        let t_secs = frac as f64 * dur;
        let v = sample_heatmap_intensity(heatmap, t_secs).clamp(0.0, 1.0);
        let y_top = base_y - v * max_h;
        top_pts.push(pos2(x, y_top));

        let base_idx = mesh.vertices.len() as u32;
        mesh.colored_vertex(pos2(x, y_top), top_col);
        mesh.colored_vertex(pos2(x, base_y), bot_col);
        if i > 0 {
            mesh.add_triangle(base_idx - 2, base_idx, base_idx - 1);
            mesh.add_triangle(base_idx - 1, base_idx, base_idx + 1);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
    painter.add(egui::Shape::line(top_pts, Stroke::new(1.15, line_col)));
}

pub(super) fn find_jump_ahead_target(
    pos: f64,
    dur: f64,
    heatmap: &[(f64, f64, f32)],
    segments: &[crate::model::SponsorSegment],
) -> Option<(f64, &'static str)> {
    if dur <= 15.0 {
        return None;
    }
    // 1. Upcoming or active SponsorBlock segment (or upcoming Highlight POI)
    for seg in segments {
        if seg.is_poi {
            if seg.start <= dur && seg.start > pos + 4.0 && seg.start < dur - 2.0 {
                return Some((seg.start, i18n::t("watch.player.jump_highlight")));
            }
            continue;
        }
        if seg.end <= dur && pos >= seg.start - 4.0 && pos < seg.end - 2.0 && seg.end > pos + 2.0 {
            return Some((seg.end, i18n::t("watch.player.skip_segment")));
        }
    }
    // 2. Next Most Replayed heatmap peak ahead of current position
    if heatmap.len() < 4 {
        return None;
    }
    let min_t = pos + 8.0;
    let max_t = (pos + (dur * 0.45).clamp(45.0, 240.0)).min(dur - 2.0);
    if min_t >= max_t {
        return None;
    }
    // If viewer is already inside a peak, require dipping below 0.50 first
    let cur_intensity = sample_heatmap_intensity(heatmap, pos);
    let mut left_current_peak = cur_intensity < 0.55;
    let mut i = 0;
    while i < heatmap.len() {
        let (start, end, intensity) = heatmap[i];
        let center = (start + end) * 0.5;
        if center <= pos {
            i += 1;
            continue;
        }
        if !left_current_peak {
            if intensity < 0.50 {
                left_current_peak = true;
            }
            i += 1;
            continue;
        }
        if start > max_t {
            break;
        }
        if start >= min_t && intensity >= 0.65 {
            // Find the local maximum of this peak cluster
            let mut best_t = start;
            let mut best_v = intensity;
            let mut j = i + 1;
            while j < heatmap.len() && heatmap[j].2 >= 0.50 && heatmap[j].0 <= max_t + 15.0 {
                if heatmap[j].2 > best_v {
                    best_v = heatmap[j].2;
                    best_t = heatmap[j].0;
                }
                j += 1;
            }
            return Some((
                best_t.min(dur - 1.0),
                i18n::t("watch.player.jump_most_replayed"),
            ));
        }
        i += 1;
    }
    None
}

fn lerp_rgb(a: [u8; 3], b: [u8; 3], t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let r = (a[0] as f32 + (b[0] as f32 - a[0] as f32) * t).round() as u8;
    let g = (a[1] as f32 + (b[1] as f32 - a[1] as f32) * t).round() as u8;
    let bl = (a[2] as f32 + (b[2] as f32 - a[2] as f32) * t).round() as u8;
    Color32::from_rgb(r, g, bl)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint_smooth_ambient_glow(
    painter: &egui::Painter,
    ctx: &egui::Context,
    rect: Rect,
    radius: f32,
    palette: [[u8; 3]; 4],
    prev_palette: [[u8; 3]; 4],
    changed_at: Option<Instant>,
    opacity_setting: f32,
    paused: bool,
) {
    let fade_t = changed_at
        .map(|t| (t.elapsed().as_secs_f32() / 1.4).clamp(0.0, 1.0))
        .unwrap_or(1.0);
    let animated = !paused;
    if fade_t < 1.0 {
        ctx.request_repaint_after(Duration::from_millis(50));
    }
    let time = if animated {
        ctx.input(|i| i.time) as f32
    } else {
        0.0
    };
    let strength = (opacity_setting.clamp(0.05, 0.70) * 1.65).clamp(0.24, 1.0);
    let base_alpha = 112.0 * strength;

    // The next paint is an opaque player background. Keep the rounded corners
    // and two physical pixels for edge antialiasing. Never cull during fades.
    let covered = if painter.opacity() == 1.0 {
        rect.shrink(radius + 2.0 / painter.pixels_per_point())
    } else {
        Rect::NOTHING
    };
    let mesh = smooth_glow_mesh(rect, covered, palette, prev_palette, fade_t, time, base_alpha);
    if mesh.indices.is_empty() {
        return;
    }
    let scroll_clip = painter.clip_rect();
    let glow_clip = Rect::from_min_max(
        pos2(scroll_clip.left() - 140.0, scroll_clip.top() - 18.0),
        pos2(scroll_clip.right() + 140.0, scroll_clip.bottom() + 140.0),
    )
    .intersect(ctx.content_rect());
    painter
        .with_clip_rect(glow_clip)
        .add(egui::Shape::mesh(mesh));
}

fn smooth_glow_mesh(
    rect: Rect,
    covered: Rect,
    palette: [[u8; 3]; 4],
    prev_palette: [[u8; 3]; 4],
    fade_t: f32,
    time: f32,
    base_alpha: f32,
) -> egui::Mesh {
    let anchors = [
        pos2(rect.left() + rect.width() * 0.24, rect.top() + rect.height() * 0.26),
        pos2(rect.left() + rect.width() * 0.76, rect.top() + rect.height() * 0.24),
        pos2(rect.left() + rect.width() * 0.26, rect.top() + rect.height() * 0.76),
        pos2(rect.left() + rect.width() * 0.74, rect.top() + rect.height() * 0.74),
    ];
    let phases = [0.0_f32, 1.55, 3.1, 4.65];
    let rx_base = (rect.width() * 0.48).clamp(180.0, 480.0);
    let ry_base = (rect.height() * 0.62).clamp(150.0, 380.0);

    let mut mesh = egui::Mesh::default();
    const RINGS: [f32; 4] = [0.28, 0.54, 0.78, 1.0];
    const SEGS: usize = 28;
    const VERTICES: usize = 1 + RINGS.len() * SEGS;
    static DIRECTIONS: std::sync::LazyLock<[(f32, f32); SEGS]> = std::sync::LazyLock::new(|| {
        std::array::from_fn(|s| {
            let angle = (s as f32 / SEGS as f32) * std::f32::consts::TAU;
            (angle.cos(), angle.sin())
        })
    });
    mesh.reserve_vertices(anchors.len() * VERTICES);
    mesh.reserve_triangles(anchors.len() * SEGS * (2 * RINGS.len() - 1));

    for i in 0..4 {
        let col = lerp_rgb(prev_palette[i], palette[i], fade_t);
        let ph = phases[i];
        let drift_x = (time * 0.42 + ph).sin() * rect.width() * 0.045;
        let drift_y = (time * 0.31 + ph * 1.3).cos() * rect.height() * 0.045;
        let pulse = 1.0 + 0.065 * (time * 0.55 + ph * 0.8).sin();
        let alpha_pulse = 0.88 + 0.12 * (time * 0.62 + ph).cos();

        let center = anchors[i] + vec2(drift_x, drift_y);
        let rx = rx_base * pulse;
        let ry = ry_base * (2.0 - pulse * 0.96);
        let peak_a = (base_alpha * alpha_pulse).clamp(12.0, 128.0);

        let base_idx = mesh.vertices.len() as u32;
        mesh.colored_vertex(
            center,
            Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), peak_a.round() as u8),
        );

        for (ring_i, &t) in RINGS.iter().enumerate() {
            // Cosine-squared falloff gives C^1 smoothness with zero visible ring edges
            let w = 0.5 + 0.5 * (t * std::f32::consts::PI).cos();
            let a = if ring_i + 1 == RINGS.len() {
                0
            } else {
                (peak_a * w * w).round() as u8
            };
            let ring_col = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), a);
            for &(cos, sin) in DIRECTIONS.iter() {
                let pos = pos2(center.x + cos * rx * t, center.y + sin * ry * t);
                mesh.colored_vertex(pos, ring_col);
            }
        }

        // A rectangle is convex, so all three vertices must be inside it
        // before the triangle can be omitted without changing visible pixels.
        let mut hidden = [false; VERTICES];
        for (flag, vertex) in hidden.iter_mut().zip(&mesh.vertices[base_idx as usize..]) {
            *flag = covered.contains(vertex.pos);
        }
        let mut emit = |a: usize, b: usize, c: usize| {
            if !(hidden[a] && hidden[b] && hidden[c]) {
                mesh.add_triangle(base_idx + a as u32, base_idx + b as u32, base_idx + c as u32);
            }
        };
        for s in 0..SEGS {
            emit(0, 1 + s, 1 + (s + 1) % SEGS);
        }
        for ring_i in 0..(RINGS.len() - 1) {
            let r0 = 1 + ring_i * SEGS;
            let r1 = r0 + SEGS;
            for s in 0..SEGS {
                let next = (s + 1) % SEGS;
                emit(r0 + s, r1 + s, r1 + next);
                emit(r0 + s, r1 + next, r0 + next);
            }
        }
    }
    mesh
}

#[test]
fn smooth_glow_only_skips_triangles_behind_the_player() {
    let palette = [[70, 90, 130]; 4];
    for (size, inset) in [
        (vec2(1280.0, 720.0), 14.0),
        (vec2(360.0, 640.0), 15.0),
        (vec2(1920.0, 1080.0), 2.0),
        (vec2(3840.0, 2160.0), 14.0),
        (vec2(20.0, 12.0), 16.0),
    ] {
        let rect = Rect::from_min_size(pos2(35.5, 83.25), size);
        let covered = rect.shrink(inset);
        for time in [0.0, 3.5, 12.25] {
            let build = |mask| smooth_glow_mesh(rect, mask, palette, [[0; 3]; 4], 0.5, time, 80.0);
            let full = build(Rect::NOTHING);
            let clipped = build(covered);
            assert_eq!(full.indices.len(), 4 * 28 * 7 * 3);
            assert_eq!(clipped.vertices, full.vertices);
            let expected = full.indices.chunks_exact(3).filter(|tri| {
                tri.iter().any(|&v| !covered.contains(full.vertices[v as usize].pos))
            });
            assert!(clipped.indices.chunks_exact(3).eq(expected));
            if size.x >= 1280.0 {
                assert!(clipped.indices.len() < full.indices.len());
            }
        }
    }
}

fn sample_perimeter_ambilight(grid: &[[u8; 3]; AMB_GRID_W * AMB_GRID_H], angle: f32) -> Color32 {
    // Project ray from unit square center at `angle` onto the nearest video border and sample 2-deep
    let (s, c) = angle.sin_cos();
    let scale = 1.0 / c.abs().max(s.abs()).max(1e-4);
    let u = (0.5 + 0.45 * c * scale).clamp(0.0, 1.0);
    let v = (0.5 + 0.45 * s * scale).clamp(0.0, 1.0);
    let fx = u * (AMB_GRID_W - 1) as f32;
    let fy = v * (AMB_GRID_H - 1) as f32;
    let x0 = (fx.floor() as usize).min(AMB_GRID_W - 1);
    let x1 = (x0 + 1).min(AMB_GRID_W - 1);
    let y0 = (fy.floor() as usize).min(AMB_GRID_H - 1);
    let y1 = (y0 + 1).min(AMB_GRID_H - 1);
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;

    let c00 = grid[y0 * AMB_GRID_W + x0];
    let c10 = grid[y0 * AMB_GRID_W + x1];
    let c01 = grid[y1 * AMB_GRID_W + x0];
    let c11 = grid[y1 * AMB_GRID_W + x1];
    let mut out = [0u8; 3];
    for ch in 0..3 {
        let top = c00[ch] as f32 * (1.0 - tx) + c10[ch] as f32 * tx;
        let bot = c01[ch] as f32 * (1.0 - tx) + c11[ch] as f32 * tx;
        out[ch] = (top * (1.0 - ty) + bot * ty).round().clamp(0.0, 255.0) as u8;
    }
    Color32::from_rgb(out[0], out[1], out[2])
}

/// Real-time YouTube-Ambilight perimeter bloom driven directly by live decoded video frames.
pub(super) fn paint_video_ambilight_glow(
    painter: &egui::Painter,
    ctx: &egui::Context,
    rect: Rect,
    snap: &LiveAmbientSnapshot,
    opacity_setting: f32,
    paused: bool,
) {
    let _ = paused;
    let strength = (opacity_setting.clamp(0.05, 0.70) * 1.60).clamp(0.24, 0.92);
    let peak_alpha = 112.0 * strength;
    let spread_x = (rect.width() * 0.28).clamp(130.0, 250.0);
    let spread_y = (rect.height() * 0.34).clamp(110.0, 220.0);
    let hw = rect.width() * 0.5;
    let hh = rect.height() * 0.5;
    let center = rect.center();

    const SEGS: usize = 48;
    const RINGS: [f32; 5] = [0.0, 0.24, 0.52, 0.78, 1.0];

    #[derive(Clone, PartialEq, Eq)]
    struct AmbMeshKey {
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        generation: u64,
        opacity_q: i32,
    }
    let key = AmbMeshKey {
        x: (rect.min.x * 2.0).round() as i32,
        y: (rect.min.y * 2.0).round() as i32,
        w: (rect.width() * 2.0).round() as i32,
        h: (rect.height() * 2.0).round() as i32,
        generation: snap.generation,
        opacity_q: (opacity_setting * 1000.0).round() as i32,
    };
    let cache_id = egui::Id::unique("video_ambilight_mesh_cache");
    let mesh: std::sync::Arc<egui::Mesh> = if let Some(cached) = ctx.data(|d| {
        d.get_temp::<(AmbMeshKey, std::sync::Arc<egui::Mesh>)>(cache_id)
            .and_then(|(k, m)| (k == key).then_some(m))
    }) {
        cached
    } else {
        // Precompute perimeter direction vectors and sampled colors once for all 5 rings
        // (avoids 5x redundant sin/cos, powf, and bilinear grid sampling).
        let mut ring_dirs = [(0.0_f32, 0.0_f32, Color32::TRANSPARENT); SEGS];
        for (s, slot) in ring_dirs.iter_mut().enumerate() {
            let ang = (s as f32 / SEGS as f32) * std::f32::consts::TAU;
            let (sa, ca) = ang.sin_cos();
            // Superellipse n=4 blends cleanly around rounded player corners
            let norm = (ca.abs().powi(4) + sa.abs().powi(4)).powf(-0.25);
            let edge = sample_perimeter_ambilight(&snap.grid, ang);
            *slot = (ca * norm, sa * norm, edge);
        }

        let mut built = egui::Mesh::default();
        built.vertices.reserve(RINGS.len() * SEGS);
        built.indices.reserve((RINGS.len() - 1) * SEGS * 6);
        for (ri, &t) in RINGS.iter().enumerate() {
            let w = 0.5 + 0.5 * (t * std::f32::consts::PI).cos();
            let ring_a = if ri + 1 == RINGS.len() {
                0
            } else {
                (peak_alpha * w * w).round().clamp(0.0, 165.0) as u8
            };
            let rx = (hw - 4.0) + (spread_x + 4.0) * t;
            let ry = (hh - 4.0) + (spread_y + 4.0) * t;
            for &(dx, dy, edge) in &ring_dirs {
                let pos = pos2(center.x + dx * rx, center.y + dy * ry);
                let col = Color32::from_rgba_unmultiplied(edge.r(), edge.g(), edge.b(), ring_a);
                built.colored_vertex(pos, col);
            }
        }
        for ri in 0..(RINGS.len() - 1) {
            let r0 = (ri * SEGS) as u32;
            let r1 = ((ri + 1) * SEGS) as u32;
            for s in 0..SEGS {
                let next = (s + 1) % SEGS;
                let a = r0 + s as u32;
                let b = r0 + next as u32;
                let c = r1 + s as u32;
                let d = r1 + next as u32;
                built.add_triangle(a, c, d);
                built.add_triangle(a, d, b);
            }
        }
        let arc = std::sync::Arc::new(built);
        ctx.data_mut(|d| d.insert_temp(cache_id, (key, arc.clone())));
        arc
    };

    let scroll_clip = painter.clip_rect();
    let glow_clip = Rect::from_min_max(
        pos2(scroll_clip.left() - 180.0, scroll_clip.top() - 28.0),
        pos2(scroll_clip.right() + 180.0, scroll_clip.bottom() + 180.0),
    )
    .intersect(ctx.content_rect());
    painter
        .with_clip_rect(glow_clip)
        .add(egui::Shape::Mesh(mesh));
}

fn lerp_color32(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgba_unmultiplied(
        (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t).round() as u8,
        (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t).round() as u8,
        (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t).round() as u8,
        (a.a() as f32 + (b.a() as f32 - a.a() as f32) * t).round() as u8,
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint_audio_spectrum(
    ui: &egui::Ui,
    ctx: &egui::Context,
    rect: Rect,
    radius: f32,
    bands: &[f32; NUM_BANDS],
    wave: &[f32; NUM_BANDS],
    theme_mode: SpectrumTheme,
    palette: [[u8; 3]; 4],
) {
    let p = ui.painter().with_clip_rect(rect.shrink(radius.min(4.0) * 0.25));
    let time = ctx.input(|i| i.time) as f32;
    let col_a = Color32::from_rgb(
        palette[0][0].max(62),
        palette[0][1].max(145),
        palette[0][2].max(220),
    );
    let col_b = Color32::from_rgb(
        palette[1][0].max(185),
        palette[1][1].max(72),
        palette[1][2].max(175),
    );

    match theme_mode {
        SpectrumTheme::WaveBars => {
            // Symmetrical sleek wave bars centered vertically across the canvas (ref: screenshot 4)
            let pad_x = 32.0_f32;
            let inner_w = (rect.width() - pad_x * 2.0).max(100.0);
            let step_w = inner_w / NUM_BANDS as f32;
            let bar_w = (step_w * 0.56).clamp(2.5, 6.0);
            let half_max = rect.height() * 0.38;
            let cy = rect.center().y + 6.0;

            p.line_segment(
                [pos2(rect.left() + pad_x, cy), pos2(rect.right() - pad_x, cy)],
                Stroke::new(1.0, Color32::from_white_alpha(32)),
            );
            for i in 0..NUM_BANDS {
                let b_mir = if i < NUM_BANDS / 2 {
                    bands[NUM_BANDS / 2 - 1 - i]
                } else {
                    bands[i - NUM_BANDS / 2]
                };
                let amp = (0.55 * wave[i] + 0.45 * b_mir).clamp(0.0, 1.0);
                let half_h = (amp * half_max).max(3.0);
                let x = rect.left() + pad_x + i as f32 * step_w + (step_w - bar_w) * 0.5;
                let bar_rect = Rect::from_min_max(pos2(x, cy - half_h), pos2(x + bar_w, cy + half_h));
                p.rect_filled(
                    bar_rect.expand2(vec2(1.5, 2.0)),
                    bar_w,
                    Color32::from_white_alpha(20),
                );
                p.rect_filled(
                    bar_rect,
                    bar_w * 0.5,
                    Color32::from_rgba_unmultiplied(245, 248, 255, 232),
                );
            }
        }
        SpectrumTheme::SynthHorizon => {
            // Luminous center glow + mirror horizon frequency spikes + water reflection (ref: screenshot 5)
            let pad_x = 24.0_f32;
            let inner_w = (rect.width() - pad_x * 2.0).max(100.0);
            let horizon_y = rect.top() + rect.height() * 0.56;
            let up_max = rect.height() * 0.38;
            let down_max = rect.height() * 0.28;
            let step_w = inner_w / NUM_BANDS as f32;
            let bar_w = (step_w * 0.62).clamp(2.0, 5.0);

            // Soft horizon center glow
            let energy: f32 = bands.iter().take(16).sum::<f32>() / 16.0;
            let halo_r = (rect.height() * (0.28 + energy * 0.14)).clamp(70.0, 210.0);
            p.circle_filled(
                pos2(rect.center().x, horizon_y),
                halo_r,
                col_b.gamma_multiply(0.14 + energy * 0.14),
            );
            p.line_segment(
                [
                    pos2(rect.left() + pad_x, horizon_y),
                    pos2(rect.right() - pad_x, horizon_y),
                ],
                Stroke::new(1.2, Color32::from_rgba_unmultiplied(255, 220, 245, 110)),
            );

            for i in 0..NUM_BANDS {
                // Mirror low frequencies smoothly on both sides / outer flanks + detail across center
                let edge_dist = ((i as f32 / (NUM_BANDS - 1) as f32) - 0.5).abs() * 2.0;
                let idx = ((edge_dist * (NUM_BANDS - 1) as f32).round() as usize).min(NUM_BANDS - 1);
                let amp = (bands[idx] * 0.72 + wave[i] * 0.28).clamp(0.0, 1.0);
                let uh = (amp * up_max).max(1.5);
                let dh = (amp * down_max).max(1.0);
                let x = rect.left() + pad_x + i as f32 * step_w + (step_w - bar_w) * 0.5;
                let tint = lerp_color32(Color32::from_rgb(255, 242, 252), col_b, 0.22);

                let top_rect =
                    Rect::from_min_max(pos2(x, horizon_y - uh), pos2(x + bar_w, horizon_y));
                p.rect_filled(top_rect.expand2(vec2(1.5, 2.5)), 2.0, col_b.gamma_multiply(0.24));
                p.rect_filled(top_rect, 1.5, tint.gamma_multiply(0.94));

                let ref_rect =
                    Rect::from_min_max(pos2(x, horizon_y + 1.0), pos2(x + bar_w, horizon_y + dh));
                p.rect_filled(ref_rect, 1.5, col_b.gamma_multiply(0.32));
            }
        }
        SpectrumTheme::NeonBars => {
            let pad_x = 24.0_f32;
            let inner_w = (rect.width() - pad_x * 2.0).max(80.0);
            let step_w = inner_w / NUM_BANDS as f32;
            let bar_w = (step_w * 0.68).max(2.5);
            let max_h = rect.height() * 0.56;
            let base_y = rect.bottom() - 22.0;

            let peak_id = ui.make_persistent_id("spec_neon_peaks");
            let mut peaks = ui
                .data(|d| d.get_temp::<[f32; NUM_BANDS]>(peak_id))
                .unwrap_or([0.0; NUM_BANDS]);

            for i in 0..NUM_BANDS {
                let v = bands[i].clamp(0.0, 1.0);
                peaks[i] = (peaks[i] - 0.012).max(v).clamp(0.0, 1.0);
                let bh = (v * max_h).max(3.0);
                let x = rect.left() + pad_x + i as f32 * step_w + (step_w - bar_w) * 0.5;
                let frac = i as f32 / (NUM_BANDS - 1) as f32;
                let c = lerp_color32(col_a, col_b, frac);

                let bar_rect = Rect::from_min_max(pos2(x, base_y - bh), pos2(x + bar_w, base_y));
                let glow_rect = bar_rect.expand2(vec2(2.0, 3.0));
                p.rect_filled(glow_rect, 3.0, c.gamma_multiply(0.18));
                p.rect_filled(bar_rect, (bar_w * 0.45).min(4.0), c.gamma_multiply(0.90));

                let cap_y = base_y - peaks[i] * max_h - 3.0;
                p.rect_filled(
                    Rect::from_min_max(pos2(x, cap_y - 2.0), pos2(x + bar_w, cap_y + 1.0)),
                    1.5,
                    Color32::from_rgba_unmultiplied(245, 248, 255, 205),
                );
            }
            ui.data_mut(|d| d.insert_temp(peak_id, peaks));
        }
        SpectrumTheme::RadialHalo => {
            let center = rect.center() + vec2(0.0, 8.0);
            let base_r = (rect.height().min(rect.width()) * 0.24).clamp(58.0, 130.0);
            let max_len = (rect.height().min(rect.width()) * 0.22).clamp(48.0, 125.0);
            let bass = (bands[0] + bands[1] + bands[2] + bands[3]) * 0.25;
            p.circle_filled(
                center,
                base_r * (0.94 + bass * 0.10),
                col_a.gamma_multiply(0.10 + bass * 0.12),
            );
            p.circle_stroke(
                center,
                base_r * (0.96 + bass * 0.08),
                Stroke::new(2.0, col_a.gamma_multiply(0.55)),
            );
            let count = NUM_BANDS;
            for i in 0..count {
                let ang = (i as f32 / count as f32) * std::f32::consts::TAU + time * 0.20;
                let (sa, ca) = ang.sin_cos();
                let amp = bands[i].clamp(0.0, 1.0);
                let r0 = base_r + 2.0;
                let r1 = r0 + 2.0 + amp * max_len;
                let frac = i as f32 / (NUM_BANDS - 1) as f32;
                let c = lerp_color32(col_a, col_b, frac).gamma_multiply(0.92);
                p.line_segment(
                    [
                        pos2(center.x + ca * r0, center.y + sa * r0),
                        pos2(center.x + ca * r1, center.y + sa * r1),
                    ],
                    Stroke::new(3.0, c),
                );
            }
        }
        SpectrumTheme::AuroraRibbon => {
            let layers = [
                (col_a.gamma_multiply(0.36), 0.56, 0.0_f32),
                (lerp_color32(col_a, col_b, 0.5).gamma_multiply(0.34), 0.44, 1.4),
                (col_b.gamma_multiply(0.32), 0.34, 2.8),
            ];
            let base_y = rect.bottom() - 8.0;
            for (fill_col, scale_h, phase) in layers {
                let mut mesh = egui::Mesh::default();
                let top_clear = Color32::from_rgba_unmultiplied(fill_col.r(), fill_col.g(), fill_col.b(), 165);
                let bot_col = Color32::from_rgba_unmultiplied(fill_col.r(), fill_col.g(), fill_col.b(), 12);
                let pts = 72usize;
                for i in 0..=pts {
                    let u = i as f32 / pts as f32;
                    let bf = u * (NUM_BANDS - 1) as f32;
                    let b0 = bf.floor() as usize;
                    let b1 = (b0 + 1).min(NUM_BANDS - 1);
                    let frac = bf - b0 as f32;
                    let amp = (bands[b0] * 0.65 + wave[b0] * 0.35) * (1.0 - frac)
                        + (bands[b1] * 0.65 + wave[b1] * 0.35) * frac;
                    let wave_mod = 0.05 * (u * 8.0 + time * 1.4 + phase).sin();
                    let h = ((amp + wave_mod).max(0.04) * rect.height() * scale_h).min(rect.height() * 0.74);
                    let x = rect.left() + u * rect.width();
                    mesh.colored_vertex(pos2(x, base_y - h), top_clear);
                    mesh.colored_vertex(pos2(x, base_y), bot_col);
                }
                for i in 0..pts {
                    let a = (i * 2) as u32;
                    mesh.add_triangle(a, a + 1, a + 3);
                    mesh.add_triangle(a, a + 3, a + 2);
                }
                p.add(egui::Shape::mesh(mesh));
            }
        }
        SpectrumTheme::DotMatrix => {
            let pad_x = 26.0_f32;
            let inner_w = (rect.width() - pad_x * 2.0).max(80.0);
            let cols = 40usize;
            let rows = 18usize;
            let step_x = inner_w / cols as f32;
            let cell_w = (step_x * 0.66).max(3.0);
            let max_h = rect.height() * 0.58;
            let step_y = max_h / rows as f32;
            let cell_h = (step_y * 0.66).max(2.5);
            let base_y = rect.bottom() - 20.0;

            for c_idx in 0..cols {
                let band_idx = (c_idx * NUM_BANDS) / cols;
                let lit_rows = (bands[band_idx].clamp(0.0, 1.0) * rows as f32).round() as usize;
                let x = rect.left() + pad_x + c_idx as f32 * step_x + (step_x - cell_w) * 0.5;
                for r_idx in 0..rows {
                    let y1 = base_y - r_idx as f32 * step_y;
                    let cell_rect = Rect::from_min_max(pos2(x, y1 - cell_h), pos2(x + cell_w, y1));
                    if r_idx < lit_rows {
                        let lvl = r_idx as f32 / (rows - 1) as f32;
                        let col = if lvl > 0.78 {
                            theme::YT_RED
                        } else if lvl > 0.48 {
                            col_b
                        } else {
                            theme::yt_blue()
                        };
                        p.rect_filled(cell_rect, 2.0, col.gamma_multiply(0.92));
                    } else {
                        p.rect_filled(cell_rect, 2.0, Color32::from_white_alpha(12));
                    }
                }
            }
        }
    }
}

/// Diagonal outward arrows icon (`⤢`) for expanding from PiP back to the full Watch player.
pub(super) fn draw_expand_icon(painter: &egui::Painter, center: egui::Pos2, size: f32, color: Color32) {
    let half = size * 0.42;
    let arm = size * 0.28;
    let gap = size * 0.12;
    let stroke = Stroke::new(1.6, color);

    // Top-right outward arrow
    let tr = pos2(center.x + half, center.y - half);
    painter.line_segment([pos2(center.x + gap, center.y - gap), tr], stroke);
    painter.line_segment([tr, pos2(tr.x - arm, tr.y)], stroke);
    painter.line_segment([tr, pos2(tr.x, tr.y + arm)], stroke);

    // Bottom-left outward arrow
    let bl = pos2(center.x - half, center.y + half);
    painter.line_segment([pos2(center.x - gap, center.y + gap), bl], stroke);
    painter.line_segment([bl, pos2(bl.x + arm, bl.y)], stroke);
    painter.line_segment([bl, pos2(bl.x, bl.y - arm)], stroke);
}

/// Pop-out window frame with diagonal external arrow (`↗`) for borderless Windows PiP.
pub(super) fn draw_win_pip_icon(painter: &egui::Painter, center: egui::Pos2, size: f32, color: Color32) {
    let half = size * 0.42;
    let stroke = Stroke::new(1.5, color);
    let x0 = center.x - half;
    let y0 = center.y - half * 0.78;
    let x1 = center.x + half * 0.78;
    let y1 = center.y + half;
    let r = 2.0_f32;

    // Open-top-right rounded window frame (top-left -> left -> bottom -> right-mid)
    let pts = vec![
        pos2(center.x + half * 0.05, y0),
        pos2(x0 + r, y0),
        pos2(x0, y0 + r),
        pos2(x0, y1 - r),
        pos2(x0 + r, y1),
        pos2(x1 - r, y1),
        pos2(x1, y1 - r),
        pos2(x1, center.y - half * 0.05),
    ];
    painter.add(egui::Shape::line(pts, stroke));

    // Pop-out diagonal arrow pointing out to the top-right corner
    let tip = pos2(center.x + half, center.y - half);
    let stem = pos2(center.x - half * 0.05, center.y + half * 0.05);
    let head = size * 0.28;
    painter.line_segment([stem, tip], stroke);
    painter.line_segment([tip, pos2(tip.x - head, tip.y)], stroke);
    painter.line_segment([tip, pos2(tip.x, tip.y + head)], stroke);
}

pub(super) fn apply_volume_scroll(current: f64, scroll_y: f32) -> f64 {
    if scroll_y.abs() <= 0.5 {
        return current.clamp(0.0, 100.0);
    }
    (current + f64::from(scroll_y) * 0.1).clamp(0.0, 100.0)
}

pub(super) fn paint_volume_percent_pop(
    ctx: &egui::Context,
    anchor_x: f32,
    anchor_y: f32,
    min_x: f32,
    max_x: f32,
    vol_pct: i32,
    pop_alpha: f32,
) {
    let a = pop_alpha.clamp(0.0, 1.0);
    if a <= 0.01 {
        return;
    }
    let eased = theme::ease_out_cubic(a);
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        egui::Id::unique("player_volume_percent_pop"),
    ));
    let text_col = Color32::from_white_alpha((255.0 * eased).round() as u8);
    let galley = painter.layout_no_wrap(format!("{vol_pct}%"), theme::semibold(11.0), text_col);
    let pad = vec2(6.0, 3.0);
    let size = galley.size() + pad * 2.0;
    let half_w = size.x * 0.5;
    let lo = min_x + half_w + 4.0;
    let hi = (max_x - half_w - 4.0).max(lo);
    let cx = anchor_x.clamp(lo, hi);
    let y_off = 5.0 * (1.0 - eased);
    let bottom = anchor_y + y_off;
    let pill = Rect::from_min_max(pos2(cx - half_w, bottom - size.y), pos2(cx + half_w, bottom));
    painter.rect_filled(
        pill,
        6.0,
        Color32::from_rgba_unmultiplied(18, 18, 22, (232.0 * eased).round() as u8),
    );
    painter.rect_stroke(
        pill,
        6.0,
        Stroke::new(
            1.0,
            Color32::from_white_alpha((44.0 * eased).round() as u8),
        ),
        egui::StrokeKind::Inside,
    );
    painter.galley(pill.min + pad, galley, text_col);
}

#[cfg(test)]
mod volume_scroll_tests {
    use super::apply_volume_scroll;

    #[test]
    fn scrolls_volume_and_clamps_bounds() {
        assert_eq!(apply_volume_scroll(50.0, 50.0), 55.0);
        assert_eq!(apply_volume_scroll(50.0, -50.0), 45.0);
        assert_eq!(apply_volume_scroll(98.0, 50.0), 100.0);
        assert_eq!(apply_volume_scroll(2.0, -50.0), 0.0);
        assert_eq!(apply_volume_scroll(50.0, 0.2), 50.0);
    }
}
