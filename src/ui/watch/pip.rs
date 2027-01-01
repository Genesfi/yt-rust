use std::time::{Duration, Instant};

use egui::{
    Align, Align2, Color32, CursorIcon, Frame, Layout, Margin, Rect, RichText,
    ScrollArea, Sense, Stroke, Vec2, ViewportCommand, pos2, vec2,
};

use crate::i18n;
use crate::theme::{self, icon};
use crate::ui::cards::{draw_thumbnail, icon_circle_button};
use crate::ui::{Page, PlayerMenu, RightTab, SleepTimer, YtApp, format_duration};

use super::player::{
    StreamOverlayAction, draw_buffering_overlay_with_reload, draw_expand_icon,
    draw_stream_error_overlay, draw_win_pip_icon, paint_hover_circle, paint_vertical_gradient,
};

impl YtApp {
    pub(in crate::ui) fn draw_mini_player(&mut self, ctx: &egui::Context) {
        let media_tabs = self.mini_pip_media_tabs();
        let Some(target_tab) =
            super::super::tabs::pick_mini_pip_tab(self.active_player_tab, self.mini_pip_tab, &media_tabs)
        else {
            return;
        };
        if target_tab == self.active_player_tab && self.watch.is_some() {
            let action = self.draw_mini_player_inner(ctx, None, &media_tabs);
            if let MiniPlayerAction::SelectTab(next_tab) = action {
                self.mini_pip_tab = Some(next_tab);
                self.mini_player_dismissed = false;
                self.sync_background_tab_video_decoders();
            }
            return;
        }
        if let Some(bg_idx) = self.bg_slot_index_for_tab(target_tab) {
            let mut bg = self.bg_player_tabs.remove(bg_idx);
            self.swap_active_with(&mut bg);
            let action = self.draw_mini_player_inner(ctx, Some(target_tab), &media_tabs);
            self.swap_active_with(&mut bg);
            self.bg_player_tabs.insert(bg_idx, bg);
            match action {
                MiniPlayerAction::Expand => {
                    self.switch_player_tab_to(target_tab);
                    self.page = Page::Watch;
                    self.watch_scrolled_into_pip = false;
                    self.scroll_watch_to_top = true;
                }
                MiniPlayerAction::Close => {
                    if let Some(bg) = self.bg_player_tabs.get_mut(bg_idx) {
                        if let Some(m) = &bg.mpv {
                            m.set_paused(true);
                        }
                        if bg.watch_loading || bg.stream_recovering.is_some() {
                            bg.start_paused = true;
                        }
                        bg.playback.paused = true;
                    }
                    self.mini_player_dismissed = true;
                    self.sync_background_tab_video_decoders();
                }
                MiniPlayerAction::PopOutWinPip => {
                    self.switch_player_tab_to(target_tab);
                    self.enter_win_pip(ctx);
                }
                MiniPlayerAction::SelectTab(next_tab) => {
                    self.mini_pip_tab = Some(next_tab);
                    self.mini_player_dismissed = false;
                    self.sync_background_tab_video_decoders();
                }
                MiniPlayerAction::PlayHistory(hi) => {
                    self.switch_player_tab_to(target_tab);
                    self.play_from_queue_history(hi);
                }
                MiniPlayerAction::PlayQueue(pi) => {
                    self.switch_player_tab_to(target_tab);
                    if let Some(next) = self.advance_queue_at(pi) {
                        self.maybe_refill_mix_queue();
                        self.open_video(next);
                    }
                }
                MiniPlayerAction::PlayNext => {
                    self.switch_player_tab_to(target_tab);
                    if !self.queue.is_empty() {
                        self.play_next_video();
                    }
                }
                MiniPlayerAction::None => {}
            }
        }
    }

    fn draw_mini_player_inner(
        &mut self,
        ctx: &egui::Context,
        previewing_bg_tab: Option<usize>,
        media_tabs: &[(usize, bool)],
    ) -> MiniPlayerAction {
        let Some(w) = self.watch.as_ref() else {
            return MiniPlayerAction::None;
        };
        let mut mini_action = MiniPlayerAction::None;
        let cur_id = w.id.clone();
        let raw_title = w.title.clone();
        let channel = w.channel.clone();
        let raw_thumb = format!("https://i.ytimg.com/vi/{}/mqdefault.jpg", w.id);
        let title = self
            .dearrow_effective_title(&cur_id, &raw_title)
            .0
            .to_owned();
        let cur_thumb = self
            .dearrow_effective_thumbnail(&cur_id, &raw_thumb, false)
            .to_owned();
        let dur = self.playback.duration.max(w.duration_secs).max(0.0);
        let mut pos = self.seeking_pos.unwrap_or(self.playback.time_pos).max(0.0);
        let is_live = w.is_live;

        let screen = ctx.content_rect();
        let default_x = (screen.right() - 360.0).max(20.0);
        let default_y = (screen.bottom() - 280.0).max(60.0);

        let mut snap_pos_this_frame: Option<egui::Pos2> = None;
        if let Some(target) = self.pip_snap_target {
            let cur = self.pip_pos.unwrap_or(pos2(default_x, default_y));
            let dt = ctx.input(|i| i.stable_dt).clamp(0.001, 0.05);
            let k = 1.0 - (-18.0 * dt).exp();
            let next = pos2(
                cur.x + (target.x - cur.x) * k,
                cur.y + (target.y - cur.y) * k,
            );
            if next.distance(target) < 0.75 {
                self.pip_pos = Some(target);
                snap_pos_this_frame = Some(target);
                self.pip_snap_target = None;
            } else {
                self.pip_pos = Some(next);
                snap_pos_this_frame = Some(next);
                ctx.request_repaint();
            }
        }

        let pip_seek_hot_id = egui::Id::unique("mini_pip_bar_hot");
        let pip_seek_emit_id = egui::Id::unique("mini_pip_bar_emit");
        let pip_queue_hot_id = egui::Id::unique("mini_pip_queue_hot");
        let pip_force_pos_id = egui::Id::unique("mini_pip_force_pos");
        let pip_collapsed_h_id = egui::Id::unique("mini_pip_collapsed_h");
        let pip_anchor_bottom_id = egui::Id::unique("mini_pip_anchor_bottom");
        let pip_bar_hot = ctx
            .data_mut(|d| d.get_temp::<bool>(pip_seek_hot_id))
            .unwrap_or(false);
        let pip_queue_hot = ctx
            .data_mut(|d| {
                let v = d.get_temp::<bool>(pip_queue_hot_id).unwrap_or(false);
                d.insert_temp(pip_queue_hot_id, false);
                v
            });
        let forced_pos = ctx.data_mut(|d| d.get_temp::<egui::Pos2>(pip_force_pos_id));
        let mut is_forcing_pos = false;
        if let Some(p) = forced_pos {
            self.pip_pos = Some(p);
            self.pip_snap_target = None;
            snap_pos_this_frame = Some(p);
            is_forcing_pos = true;
        }

        let mut area = egui::Area::new(egui::Id::unique("mini_player"))
            .default_pos(pos2(default_x, default_y))
            .movable(!pip_bar_hot && !pip_queue_hot && self.queue_drag_idx.is_none())
            .constrain(!is_forcing_pos)
            .order(egui::Order::Foreground);
        if let Some(p) = snap_pos_this_frame {
            area = area.current_pos(p);
        }

        let has_queue = !self.queue.is_empty() || !self.queue_history.is_empty();
        if !has_queue {
            self.pip_queue_open = false;
        }
        let remaining_q_count = self.queue.iter().filter(|q| q.id != cur_id).count();
        let hist_q_count = self.queue_history.len();
        let visible_q_rows = hist_q_count + 1 + remaining_q_count;
        let queue_scroll_h = ((visible_q_rows as f32) * 50.0 + 8.0).clamp(54.0, 210.0);
        let mut play_hist_idx: Option<usize> = None;
        let mut remove_hist_idx: Option<usize> = None;
        let mut play_queue_idx: Option<usize> = None;
        let mut remove_queue_idx: Option<usize> = None;
        let mut clear_queue_now = false;
        let mut play_next_now = false;
        let mut toggle_queue_open = false;

        let area_resp = area
            .show(ctx, |ui| {
                Frame::new()
                    .fill(theme::surface())
                    .stroke(Stroke::new(1.0, theme::border()))
                    .corner_radius(12)
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 8],
                        blur: 22,
                        spread: 2,
                        color: Color32::from_black_alpha(170),
                    })
                    .inner_margin(Margin::same(1))
                    .show(ui, |ui| {
                        let pip_w = 340.0;
                        let video_size = vec2(pip_w, 191.0);
                        ui.set_width(pip_w);

                        let (vrect, vresp) = ui.allocate_exact_size(video_size, Sense::click());
                        ui.painter().rect_filled(vrect, 11.0, Color32::BLACK);
                        if let Some((access, checking)) = self.video_access_overlay() {
                            access.draw(ui, vrect, 11.0, self.active_watch_id.as_deref(), true, checking);
                        } else if self.audio_only_mode {
                            if let Some(w) = &self.watch {
                                if !w.id.starts_with("local:") {
                                    let thumb_url =
                                        format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", w.id);
                                    theme::paint_image_cover_rounded(ui, &thumb_url, vrect, 11);
                                }
                            }
                            ui.painter().rect_filled(
                                vrect,
                                11.0,
                                Color32::from_rgba_unmultiplied(10, 12, 16, 170),
                            );
                            theme::draw_icon_centered(
                                ui.painter(),
                                vrect.center(),
                                icon::HEADPHONES,
                                28.0,
                                Color32::from_white_alpha(220),
                            );
                        } else if self.playback.native_window {
                            ui.painter().text(vrect.center(), Align2::CENTER_CENTER,
                                i18n::t("watch.popovers.d3d_window"), theme::semibold(13.0), Color32::WHITE);
                        } else if let Some(mpv) = &self.mpv {
                            if !matches!(self.page, Page::Watch | Page::Shorts) {
                                mpv.set_tab_ambient_capture(
                                    super::tab_ambient::needs_video(self.tab_glow)
                                        && super::tab_ambient::enabled(self.tab_glow, previewing_bg_tab.is_none()),
                                );
                            }
                            ui.painter().add(mpv.paint_callback_rounded(vrect, 11.0, 0.0));
                        }

                        let video_hovered =
                            vresp.hovered() || ui.rect_contains_pointer(vrect);
                        let hover_alpha = ctx.animate_bool_with_time(
                            egui::Id::unique("mini_pip_video_hover"),
                            video_hovered,
                            0.14,
                        );
                        if hover_alpha > 0.01 {
                            ui.painter().rect_filled(
                                vrect,
                                11.0,
                                Color32::from_black_alpha((95.0 * hover_alpha).round() as u8),
                            );
                        }

                        // Hover overlay controls on top of the mini-player video (Expand, Close X, Play/Pause/Next, Timestamp)
                        let mut overlay_clicked = false;
                        if hover_alpha > 0.02 || self.playback.paused {
                            let ctrl_alpha = if hover_alpha > 0.02 { hover_alpha } else { 0.88 };
                            let pill_bg = Color32::from_black_alpha((165.0 * ctrl_alpha).round() as u8);
                            let icon_fg = Color32::from_white_alpha((245.0 * ctrl_alpha).round() as u8);

                            // Top-left Expand (only on hover) + optional Tab badge
                            let mut left_badge_x = vrect.left() + 8.0;
                            if hover_alpha > 0.02 {
                                let exp_rect = Rect::from_min_size(
                                    pos2(vrect.left() + 8.0, vrect.top() + 8.0),
                                    Vec2::splat(30.0),
                                );
                                let exp_resp = ui
                                    .interact(
                                        exp_rect,
                                        ui.scope_id().with("mini_pip_hover_expand"),
                                        Sense::click(),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand);
                                let bg = if exp_resp.hovered() {
                                    Color32::from_black_alpha((215.0 * hover_alpha).round() as u8)
                                } else {
                                    pill_bg
                                };
                                ui.painter().circle_filled(exp_rect.center(), 15.0, bg);
                                draw_expand_icon(
                                    ui.painter(),
                                    exp_rect.center(),
                                    14.0,
                                    Color32::from_white_alpha((245.0 * hover_alpha).round() as u8),
                                );
                                if exp_resp.on_hover_text(i18n::t("watch.pip.expand_full_tip")).clicked() {
                                    overlay_clicked = true;
                                    if previewing_bg_tab.is_some() {
                                        mini_action = MiniPlayerAction::Expand;
                                    } else {
                                        self.page = Page::Watch;
                                        self.watch_scrolled_into_pip = false;
                                        self.scroll_watch_to_top = true;
                                    }
                                }
                                left_badge_x = exp_rect.right() + 6.0;
                            }

                            if !self.bg_player_tabs.is_empty() || previewing_bg_tab.is_some() {
                                let cur_tab = previewing_bg_tab.unwrap_or(self.active_player_tab);
                                if let Some(next_tab) = draw_mini_pip_tab_badge(
                                    ui,
                                    pos2(left_badge_x, vrect.top() + 13.0),
                                    cur_tab,
                                    media_tabs,
                                    true,
                                ) {
                                    overlay_clicked = true;
                                    mini_action = MiniPlayerAction::SelectTab(next_tab);
                                }
                            }

                            // Top-right Close (X) on hover
                            if hover_alpha > 0.02 {
                                let close_rect = Rect::from_min_size(
                                    pos2(vrect.right() - 38.0, vrect.top() + 8.0),
                                    Vec2::splat(30.0),
                                );
                                let close_resp = ui
                                    .interact(
                                        close_rect,
                                        ui.scope_id().with("mini_pip_hover_close"),
                                        Sense::click(),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand);
                                let bg = if close_resp.hovered() {
                                    Color32::from_black_alpha((215.0 * hover_alpha).round() as u8)
                                } else {
                                    pill_bg
                                };
                                ui.painter().circle_filled(close_rect.center(), 15.0, bg);
                                theme::draw_icon_centered(
                                    ui.painter(),
                                    close_rect.center(),
                                    icon::X,
                                    14.0,
                                    Color32::from_white_alpha((245.0 * hover_alpha).round() as u8),
                                );
                                if close_resp.on_hover_text(i18n::t("watch.pip.close_player_tip")).clicked() {
                                    overlay_clicked = true;
                                    if previewing_bg_tab.is_some() {
                                        mini_action = MiniPlayerAction::Close;
                                    } else {
                                        if let Some(m) = &self.mpv {
                                            m.set_paused(true);
                                        }
                                        if self.watch_loading || self.stream_recovering.is_some() {
                                            self.start_paused = true;
                                        }
                                        self.playback.paused = true;
                                        self.watch_scrolled_into_pip = false;
                                        self.mini_player_dismissed = true;
                                    }
                                }
                            }

                            // Center Play/Pause (+ Next when queue has items)
                            let play_rect =
                                Rect::from_center_size(vrect.center(), Vec2::splat(42.0));
                            let play_resp = ui
                                .interact(
                                    play_rect,
                                    ui.scope_id().with("mini_pip_hover_play"),
                                    Sense::click(),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand);
                            let play_bg = if play_resp.hovered() {
                                Color32::from_black_alpha((215.0 * ctrl_alpha).round() as u8)
                            } else {
                                pill_bg
                            };
                            ui.painter().circle_filled(play_rect.center(), 21.0, play_bg);
                            let play_ico = if self.playback.paused {
                                icon::PLAY
                            } else {
                                icon::PAUSE
                            };
                            theme::draw_icon_centered(
                                ui.painter(),
                                play_rect.center(),
                                play_ico,
                                18.0,
                                icon_fg,
                            );
                            if play_resp
                                .on_hover_text(if self.playback.paused {
                                    i18n::t("common.play")
                                } else {
                                    i18n::t("common.pause")
                                })
                                .clicked()
                            {
                                overlay_clicked = true;
                                self.toggle_play_pause();
                            }

                            if has_queue && hover_alpha > 0.02 {
                                let next_rect = Rect::from_center_size(
                                    pos2(play_rect.right() + 26.0, vrect.center().y),
                                    Vec2::splat(32.0),
                                );
                                let next_resp = ui
                                    .interact(
                                        next_rect,
                                        ui.scope_id().with("mini_pip_hover_next"),
                                        Sense::click(),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand);
                                let bg = if next_resp.hovered() {
                                    Color32::from_black_alpha((215.0 * hover_alpha).round() as u8)
                                } else {
                                    pill_bg
                                };
                                ui.painter().circle_filled(next_rect.center(), 16.0, bg);
                                theme::draw_next_icon(
                                    ui.painter(),
                                    next_rect.center(),
                                    14.0,
                                    Color32::from_white_alpha((245.0 * hover_alpha).round() as u8),
                                );
                                if next_resp.on_hover_text(i18n::t("watch.pip.play_next_tip")).clicked() {
                                    overlay_clicked = true;
                                    play_next_now = true;
                                }
                            }

                            // Bottom-left timestamp badge on hover
                            if hover_alpha > 0.02 {
                                let ts_text = if is_live {
                                    "LIVE".to_owned()
                                } else if dur > 0.5 {
                                    format!("{} / {}", format_duration(pos), format_duration(dur))
                                } else {
                                    format_duration(pos)
                                };
                                let galley = ui.painter().layout_no_wrap(
                                    ts_text,
                                    theme::medium(11.0),
                                    Color32::from_white_alpha((245.0 * hover_alpha).round() as u8),
                                );
                                let pad = vec2(6.0, 2.5);
                                let bsz = galley.size() + pad * 2.0;
                                let brect = Rect::from_min_size(
                                    pos2(vrect.left() + 8.0, vrect.bottom() - bsz.y - 8.0),
                                    bsz,
                                );
                                ui.painter().rect_filled(
                                    brect,
                                    4.0,
                                    if is_live {
                                        theme::YT_RED.gamma_multiply(hover_alpha)
                                    } else {
                                        Color32::from_black_alpha((175.0 * hover_alpha).round() as u8)
                                    },
                                );
                                ui.painter().galley(
                                    brect.min + pad,
                                    galley,
                                    Color32::from_white_alpha((245.0 * hover_alpha).round() as u8),
                                );
                            }
                        } else if !self.bg_player_tabs.is_empty() || previewing_bg_tab.is_some() {
                            let cur_tab = previewing_bg_tab.unwrap_or(self.active_player_tab);
                            if let Some(next_tab) = draw_mini_pip_tab_badge(
                                ui,
                                pos2(vrect.left() + 8.0, vrect.top() + 8.0),
                                cur_tab,
                                media_tabs,
                                false,
                            ) {
                                overlay_clicked = true;
                                mini_action = MiniPlayerAction::SelectTab(next_tab);
                            }
                        }

                        if vresp.clicked() && !overlay_clicked {
                            if previewing_bg_tab.is_some() {
                                mini_action = MiniPlayerAction::Expand;
                            } else {
                                self.page = Page::Watch;
                                self.watch_scrolled_into_pip = false;
                                self.scroll_watch_to_top = true;
                            }
                        }

                        // Interactive seek/progress bar directly under the PiP video
                        let mut bar_hot_this_frame = false;
                        if !is_live && dur > 0.5 {
                            let (bar_rect, bar_resp) = ui.allocate_exact_size(
                                Vec2::new(pip_w, 15.0),
                                Sense::click_and_drag(),
                            );
                            let bar_resp = bar_resp.on_hover_cursor(CursorIcon::PointingHand);
                            let hot = bar_resp.hovered()
                                || bar_resp.dragged()
                                || bar_resp.is_pointer_button_down_on();
                            bar_hot_this_frame = hot;
                            let bar_h = if hot { 5.5 } else { 3.5 };
                            let track = Rect::from_min_max(
                                pos2(bar_rect.left(), bar_rect.center().y - bar_h * 0.5),
                                pos2(bar_rect.right(), bar_rect.center().y + bar_h * 0.5),
                            );
                            ui.painter()
                                .rect_filled(track, 0.0, Color32::from_white_alpha(45));
                            let cache_frac =
                                ((self.playback.time_pos + self.playback.cache_duration) / dur)
                                    .clamp(0.0, 1.0) as f32;
                            ui.painter().rect_filled(
                                Rect::from_min_size(
                                    track.min,
                                    Vec2::new(track.width() * cache_frac, bar_h),
                                ),
                                0.0,
                                Color32::from_white_alpha(80),
                            );
                            if bar_resp.dragged() || bar_resp.clicked() {
                                if let Some(ptr) = bar_resp.interact_pointer_pos() {
                                    let f = ((ptr.x - track.left()) / track.width()).clamp(0.0, 1.0)
                                        as f64;
                                    pos = f * dur;
                                    self.seeking_pos = Some(pos);
                                    if bar_resp.dragged() && !bar_resp.clicked() {
                                        let now = ctx.input(|i| i.time);
                                        let last = ctx
                                            .data_mut(|d| d.get_temp::<f64>(pip_seek_emit_id))
                                            .unwrap_or(-1.0);
                                        if now - last >= 0.11 {
                                            ctx.data_mut(|d| d.insert_temp(pip_seek_emit_id, now));
                                            if let Some(mpv) = &self.mpv {
                                                mpv.seek_abs(pos);
                                                self.playback.time_pos = pos;
                                            }
                                        }
                                    }
                                }
                            }
                            if bar_resp.drag_stopped() || bar_resp.clicked() {
                                if let Some(target) = self.seeking_pos.take() {
                                    if let Some(mpv) = &self.mpv {
                                        mpv.seek_abs(target);
                                        self.playback.time_pos = target;
                                    }
                                }
                            }
                            let frac = (pos / dur).clamp(0.0, 1.0) as f32;
                            let fill_x = track.left() + track.width() * frac;
                            ui.painter().rect_filled(
                                Rect::from_min_max(track.min, pos2(fill_x, track.max.y)),
                                0.0,
                                theme::yt_red_or_accent(),
                            );
                            let k_min = track.left() + 5.5;
                            let k_max = (track.right() - 5.5).max(k_min);
                            if hot {
                                let knob_center = pos2(
                                    fill_x.clamp(k_min, k_max),
                                    track.center().y,
                                );
                                ui.painter().circle_filled(knob_center, 6.0, theme::yt_red_or_accent());
                                ui.painter().circle_stroke(
                                    knob_center,
                                    6.0,
                                    Stroke::new(1.2, Color32::from_white_alpha(210)),
                                );
                                if let Some(hpos) =
                                    bar_resp.interact_pointer_pos().or_else(|| bar_resp.hover_pos())
                                {
                                    let hf = ((hpos.x - track.left()) / track.width())
                                        .clamp(0.0, 1.0)
                                        as f64;
                                    let tip = format_duration(hf * dur);
                                    let galley = ui.painter().layout_no_wrap(
                                        tip,
                                        theme::semibold(10.5),
                                        Color32::WHITE,
                                    );
                                    let pad = vec2(6.0, 2.5);
                                    let tsz = galley.size() + pad * 2.0;
                                    let tx_min = track.left() + 4.0;
                                    let tx_max = (track.right() - tsz.x - 4.0).max(tx_min);
                                    let tx = (hpos.x - tsz.x * 0.5).clamp(tx_min, tx_max);
                                    let trect = Rect::from_min_size(
                                        pos2(tx, track.top() - tsz.y - 7.0),
                                        tsz,
                                    );
                                    ui.painter().rect_filled(
                                        trect,
                                        4.0,
                                        Color32::from_black_alpha(220),
                                    );
                                    ui.painter().galley(trect.min + pad, galley, Color32::WHITE);
                                }
                            }
                        } else if is_live {
                            let (bar_rect, _) =
                                ui.allocate_exact_size(Vec2::new(pip_w, 4.0), Sense::hover());
                            ui.painter().rect_filled(bar_rect, 0.0, theme::yt_red_or_accent());
                        }
                        ctx.data_mut(|d| d.insert_temp(pip_seek_hot_id, bar_hot_this_frame));

                        // Compact bottom metadata bar: Title + Queue/Channel info + Windows PiP + Queue toggle
                        Frame::new()
                            .inner_margin(Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                let inner_w = pip_w - 24.0;
                                let btns_w = if has_queue { 72.0 } else { 36.0 };
                                let text_w = (inner_w - btns_w - 8.0).max(120.0);
                                let sub_line = if has_queue {
                                    format!(
                                        "{} · {} / {}",
                                        i18n::t("watch.panels.queue"),
                                        hist_q_count + 1,
                                        hist_q_count + 1 + remaining_q_count
                                    )
                                } else if is_live {
                                    format!("LIVE · {channel}")
                                } else if dur > 0.5 {
                                    format!(
                                        "{} / {} · {channel}",
                                        format_duration(pos),
                                        format_duration(dur)
                                    )
                                } else {
                                    channel.clone()
                                };

                                ui.horizontal(|ui| {
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(text_w, 34.0),
                                        Layout::top_down(Align::LEFT),
                                        |ui| {
                                            let tclip = ui.clip_rect().intersect(ui.max_rect());
                                            ui.set_clip_rect(tclip);
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&title)
                                                        .font(theme::semibold(12.5))
                                                        .color(theme::text()),
                                                )
                                                .truncate(),
                                            );
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(sub_line)
                                                        .font(theme::regular(11.5))
                                                        .color(theme::text_dim()),
                                                )
                                                .truncate(),
                                            );
                                        },
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.spacing_mut().item_spacing.x = 2.0;
                                        if has_queue {
                                            let chevron = if self.pip_queue_open {
                                                icon::CHEVRON_DOWN
                                            } else {
                                                icon::CHEVRON_UP
                                            };
                                            let tip = if self.pip_queue_open {
                                                i18n::t("watch.pip.hide_queue")
                                            } else {
                                                i18n::t("watch.pip.show_queue")
                                            };
                                            if icon_circle_button(ui, chevron, 16.0, tip) {
                                                toggle_queue_open = true;
                                            }
                                        }
                                        let (wprect, wpresp) = ui.allocate_exact_size(
                                            Vec2::splat(34.0),
                                            Sense::click(),
                                        );
                                        paint_hover_circle(ui, wprect, &wpresp, 1.0);
                                        draw_win_pip_icon(
                                            ui.painter(),
                                            wprect.center(),
                                            15.0,
                                            Color32::WHITE,
                                        );
                                        if wpresp
                                            .on_hover_text(i18n::t("watch.pip.win_pip_tip"))
                                            .clicked()
                                        {
                                            mini_action = MiniPlayerAction::PopOutWinPip;
                                        }
                                    });
                                });
                            });

                        // Expandable Queue panel directly inside the mini-player
                        if has_queue && self.pip_queue_open {
                            ui.separator();
                            Frame::new()
                                .inner_margin(Margin::symmetric(10, 6))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(i18n::tf(
                                                "watch.pip.up_next_count",
                                                &[("count", &self.queue.len().to_string())],
                                            ))
                                            .font(theme::semibold(11.5))
                                            .color(theme::text_dim()),
                                        );
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                if ui
                                                    .add(
                                                        egui::Button::new(
                                                            RichText::new(i18n::t("common.clear"))
                                                                .font(theme::medium(11.0))
                                                                .color(theme::text_dim()),
                                                        )
                                                        .fill(theme::chip())
                                                        .corner_radius(10),
                                                    )
                                                    .clicked()
                                                {
                                                    clear_queue_now = true;
                                                }
                                                if self.signed_in
                                                    && ui
                                                        .add(
                                                            egui::Button::new(
                                                                RichText::new(format!(
                                                                    "{}  {}",
                                                                    icon::LIST_PLUS,
                                                                    i18n::t("watch.actions.save")
                                                                ))
                                                                .font(theme::medium(11.0))
                                                                .color(theme::text()),
                                                            )
                                                            .fill(theme::chip())
                                                            .corner_radius(10),
                                                        )
                                                        .clicked()
                                                {
                                                    self.right_tab = RightTab::Queue;
                                                    self.save_queue_open = true;
                                                    if self.save_queue_title.is_empty() {
                                                        self.save_queue_title =
                                                            i18n::t("watch.panels.saved_queue_default")
                                                                .to_owned();
                                                    }
                                                    if previewing_bg_tab.is_some() {
                                                        mini_action = MiniPlayerAction::Expand;
                                                    } else {
                                                        self.page = Page::Watch;
                                                        self.watch_scrolled_into_pip = false;
                                                        self.scroll_watch_to_top = true;
                                                    }
                                                }
                                            },
                                        );
                                    });
                                    ui.add_space(4.0);
                                    ScrollArea::vertical()
                                        .id_salt("mini_pip_queue_scroll")
                                        .auto_shrink([false, false])
                                        .min_scrolled_height(queue_scroll_h)
                                        .max_height(queue_scroll_h)
                                        .show(ui, |ui| {
                                            let hist_len = self.queue_history.len();
                                            let (ptr_pos, prim_down) = ui.ctx().input(|inp| {
                                                (inp.pointer.interact_pos(), inp.pointer.primary_down())
                                            });
                                            let cur_drag_idx = self.queue_drag_idx;
                                            let cur_drag_active = self.queue_drag_active;
                                            let mut drag_start: Option<(usize, egui::Pos2)> = None;
                                            let mut row_rects: Vec<(usize, egui::Rect)> = Vec::new();
                                            let mut queue_reordered = false;
                                            let mut any_queue_row_hot = cur_drag_idx.is_some();

                                            // Previously played queue items (click to go back, drag to reorder)
                                            let row_w = (ui.available_width() - 12.0).max(160.0);
                                            let text_col_w = (row_w - 134.0).max(70.0);
                                            for (hi, hitem) in self.queue_history.iter().enumerate() {
                                                let ci = hi;
                                                let is_dragged = cur_drag_active && cur_drag_idx == Some(ci);
                                                let (hrect, hresp) = ui.allocate_exact_size(
                                                    Vec2::new(row_w, 46.0),
                                                    Sense::click_and_drag(),
                                                );
                                                if !ui.is_rect_visible(hrect) {
                                                    ui.add_space(3.0);
                                                    continue;
                                                }
                                                row_rects.push((ci, hrect));
                                                let h_hov = hresp.hovered()
                                                    || ui.rect_contains_pointer(hrect);
                                                if h_hov {
                                                    any_queue_row_hot = true;
                                                }
                                                if hresp.drag_started() && cur_drag_idx.is_none() {
                                                    if let Some(p) = ptr_pos.or_else(|| hresp.interact_pointer_pos()) {
                                                        drag_start = Some((ci, p));
                                                    }
                                                }
                                                if is_dragged {
                                                    ui.painter().rect_filled(
                                                        hrect,
                                                        6.0,
                                                        Color32::from_white_alpha(28),
                                                    );
                                                } else if h_hov {
                                                    ui.ctx().set_cursor_icon(if cur_drag_active {
                                                        CursorIcon::Grabbing
                                                    } else {
                                                        CursorIcon::PointingHand
                                                    });
                                                    ui.painter()
                                                        .rect_filled(hrect, 6.0, theme::chip());
                                                }
                                                let (h_title, _) = self.dearrow_effective_title(
                                                    &hitem.id,
                                                    &hitem.title,
                                                );
                                                let h_thumb = self.dearrow_effective_thumbnail(
                                                    &hitem.id,
                                                    &hitem.thumbnail_url,
                                                    false,
                                                );
                                                let mut hui = ui.new_child(
                                                    egui::UiBuilder::new()
                                                        .max_rect(hrect.shrink(4.0)),
                                                );
                                                let mut rm_hist_clicked = false;
                                                hui.horizontal_centered(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 6.0;
                                                    let (num_slot, _) = ui.allocate_exact_size(
                                                        Vec2::new(14.0, 38.0),
                                                        Sense::hover(),
                                                    );
                                                    ui.painter().text(
                                                        num_slot.center(),
                                                        egui::Align2::CENTER_CENTER,
                                                        format!("{}", hi + 1),
                                                        theme::medium(10.0),
                                                        theme::text_faint(),
                                                    );
                                                    draw_thumbnail(
                                                        ui,
                                                        h_thumb,
                                                        &hitem.duration_text,
                                                        Vec2::new(68.0, 38.0),
                                                        5.0,
                                                        hitem.watched_percent,
                                                    );
                                                    ui.allocate_ui_with_layout(
                                                        Vec2::new(text_col_w, 34.0),
                                                        Layout::top_down(Align::LEFT),
                                                        |ui| {
                                                            ui.spacing_mut().item_spacing.y = 2.0;
                                                            ui.add(
                                                                egui::Label::new(
                                                                    RichText::new(h_title)
                                                                        .font(theme::medium(11.5))
                                                                        .color(theme::text_dim()),
                                                                )
                                                                .truncate(),
                                                            );
                                                            ui.add(
                                                                egui::Label::new(
                                                                    RichText::new(&hitem.channel)
                                                                        .font(theme::regular(10.5))
                                                                        .color(theme::text_faint()),
                                                                )
                                                                .truncate(),
                                                            );
                                                        },
                                                    );
                                                    if h_hov && !cur_drag_active {
                                                        ui.with_layout(
                                                            Layout::right_to_left(Align::Center),
                                                            |ui| {
                                                                if icon_circle_button(
                                                                    ui,
                                                                    icon::X,
                                                                    12.0,
                                                                    i18n::t("watch.panels.remove_from_queue"),
                                                                ) {
                                                                    rm_hist_clicked = true;
                                                                }
                                                            },
                                                        );
                                                    }
                                                });
                                                if rm_hist_clicked {
                                                    remove_hist_idx = Some(hi);
                                                } else if hresp.clicked() && !cur_drag_active {
                                                    play_hist_idx = Some(hi);
                                                }
                                                ui.add_space(3.0);
                                            }

                                            // Active playing row (drag to reorder without restarting playback)
                                            let act_ci = hist_len;
                                            let act_dragged = cur_drag_active && cur_drag_idx == Some(act_ci);
                                            let (act_rect, act_resp) = ui.allocate_exact_size(
                                                Vec2::new(row_w, 46.0),
                                                Sense::click_and_drag(),
                                            );
                                            row_rects.push((act_ci, act_rect));
                                            let act_hov = act_resp.hovered()
                                                || ui.rect_contains_pointer(act_rect);
                                            if act_hov {
                                                any_queue_row_hot = true;
                                            }
                                            if act_resp.drag_started() && cur_drag_idx.is_none() {
                                                if let Some(p) = ptr_pos.or_else(|| act_resp.interact_pointer_pos()) {
                                                    drag_start = Some((act_ci, p));
                                                }
                                            }
                                            if act_hov && !cur_drag_active {
                                                ui.ctx().set_cursor_icon(CursorIcon::Grab);
                                            }
                                            ui.painter().rect_filled(
                                                act_rect,
                                                6.0,
                                                if act_dragged {
                                                    Color32::from_rgba_unmultiplied(84, 68, 54, 210)
                                                } else {
                                                    Color32::from_rgba_unmultiplied(64, 52, 42, 160)
                                                },
                                            );
                                            let mut aui = ui.new_child(
                                                egui::UiBuilder::new().max_rect(act_rect.shrink(4.0)),
                                            );
                                            aui.horizontal_centered(|ui| {
                                                ui.spacing_mut().item_spacing.x = 6.0;
                                                let (icon_slot, _) = ui.allocate_exact_size(
                                                    Vec2::new(14.0, 38.0),
                                                    Sense::hover(),
                                                );
                                                theme::draw_icon_centered(
                                                    ui.painter(),
                                                    icon_slot.center(),
                                                    icon::PLAY,
                                                    10.0,
                                                    theme::text(),
                                                );
                                                draw_thumbnail(
                                                    ui,
                                                    &cur_thumb,
                                                    &if is_live {
                                                        "LIVE".to_owned()
                                                    } else if dur > 0.5 {
                                                        format_duration(dur)
                                                    } else {
                                                        String::new()
                                                    },
                                                    Vec2::new(68.0, 38.0),
                                                    5.0,
                                                    None,
                                                );
                                                ui.allocate_ui_with_layout(
                                                    Vec2::new(text_col_w, 34.0),
                                                    Layout::top_down(Align::LEFT),
                                                    |ui| {
                                                        ui.spacing_mut().item_spacing.y = 2.0;
                                                        ui.add(
                                                            egui::Label::new(
                                                                RichText::new(&title)
                                                                    .font(theme::semibold(11.5))
                                                                    .color(Color32::WHITE),
                                                            )
                                                            .truncate(),
                                                        );
                                                        ui.add(
                                                            egui::Label::new(
                                                                RichText::new(&channel)
                                                                    .font(theme::regular(10.5))
                                                                    .color(theme::text_dim()),
                                                            )
                                                            .truncate(),
                                                        );
                                                    },
                                                );
                                            });
                                            ui.add_space(3.0);

                                            for (qi, qitem) in self.queue.iter().enumerate() {
                                                if qitem.id == cur_id {
                                                    continue;
                                                }
                                                let ci = hist_len + 1 + qi;
                                                let is_dragged = cur_drag_active && cur_drag_idx == Some(ci);
                                                let (qrect, qresp) = ui.allocate_exact_size(
                                                    Vec2::new(row_w, 46.0),
                                                    Sense::click_and_drag(),
                                                );
                                                if !ui.is_rect_visible(qrect) {
                                                    ui.add_space(2.0);
                                                    continue;
                                                }
                                                row_rects.push((ci, qrect));
                                                let hovered = qresp.hovered()
                                                    || ui.rect_contains_pointer(qrect);
                                                if hovered {
                                                    any_queue_row_hot = true;
                                                }
                                                if qresp.drag_started() && cur_drag_idx.is_none() {
                                                    if let Some(p) = ptr_pos.or_else(|| qresp.interact_pointer_pos()) {
                                                        drag_start = Some((ci, p));
                                                    }
                                                }
                                                if is_dragged {
                                                    ui.painter().rect_filled(
                                                        qrect,
                                                        6.0,
                                                        Color32::from_white_alpha(28),
                                                    );
                                                } else if hovered {
                                                    ui.ctx().set_cursor_icon(if cur_drag_active {
                                                        CursorIcon::Grabbing
                                                    } else {
                                                        CursorIcon::PointingHand
                                                    });
                                                    ui.painter().rect_filled(
                                                        qrect,
                                                        6.0,
                                                        Color32::from_white_alpha(16),
                                                    );
                                                }
                                                let mut qui = ui.new_child(
                                                    egui::UiBuilder::new()
                                                        .max_rect(qrect.shrink(4.0)),
                                                );
                                                let mut rm_clicked = false;
                                                qui.horizontal_centered(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 6.0;
                                                    let _ = ui.allocate_exact_size(
                                                        Vec2::new(14.0, 38.0),
                                                        Sense::hover(),
                                                    );
                                                    let q_thumb = self.dearrow_effective_thumbnail(
                                                        &qitem.id,
                                                        &qitem.thumbnail_url,
                                                        true,
                                                    );
                                                    let (q_title, _) = self.dearrow_effective_title(
                                                        &qitem.id,
                                                        &qitem.title,
                                                    );
                                                    draw_thumbnail(
                                                        ui,
                                                        q_thumb,
                                                        &qitem.duration_text,
                                                        Vec2::new(68.0, 38.0),
                                                        5.0,
                                                        qitem.watched_percent,
                                                    );
                                                    ui.allocate_ui_with_layout(
                                                        Vec2::new(text_col_w, 34.0),
                                                        Layout::top_down(Align::LEFT),
                                                        |ui| {
                                                            ui.spacing_mut().item_spacing.y = 2.0;
                                                            ui.add(
                                                                egui::Label::new(
                                                                    RichText::new(q_title)
                                                                        .font(theme::medium(11.5))
                                                                        .color(theme::text()),
                                                                )
                                                                .truncate(),
                                                            );
                                                            ui.add(
                                                                egui::Label::new(
                                                                    RichText::new(&qitem.channel)
                                                                        .font(theme::regular(10.5))
                                                                        .color(theme::text_dim()),
                                                                )
                                                                .truncate(),
                                                            );
                                                        },
                                                    );
                                                    if hovered && !cur_drag_active {
                                                        ui.with_layout(
                                                            Layout::right_to_left(Align::Center),
                                                            |ui| {
                                                                if icon_circle_button(
                                                                    ui,
                                                                    icon::X,
                                                                    12.0,
                                                                    i18n::t("watch.panels.remove_from_queue"),
                                                                ) {
                                                                    rm_clicked = true;
                                                                }
                                                            },
                                                        );
                                                    }
                                                });
                                                if rm_clicked {
                                                    remove_queue_idx = Some(qi);
                                                } else if qresp.clicked() && !cur_drag_active {
                                                    play_queue_idx = Some(qi);
                                                }
                                                ui.add_space(2.0);
                                            }

                                            if let Some((ci, p)) = drag_start {
                                                self.queue_drag_idx = Some(ci);
                                                self.queue_drag_origin = Some((p, std::time::Instant::now()));
                                                self.queue_drag_active = false;
                                                any_queue_row_hot = true;
                                            }

                                            // Live left-click hold & drag reordering across all PiP Queue items
                                            if prim_down {
                                                if let (Some(drag_i), Some(pos)) = (self.queue_drag_idx, ptr_pos) {
                                                    if !self.queue_drag_active {
                                                        if let Some((orig, started_at)) = self.queue_drag_origin {
                                                            if orig.distance(pos) >= 6.0
                                                                || started_at.elapsed() >= std::time::Duration::from_millis(180)
                                                            {
                                                                self.queue_drag_active = true;
                                                            } else {
                                                                ui.ctx().request_repaint_after(std::time::Duration::from_millis(30));
                                                            }
                                                        }
                                                    }
                                                    if self.queue_drag_active {
                                                        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                                                        if let Some(&(target_i, _)) = row_rects.iter().find(|&&(i, r)| {
                                                            i != drag_i && pos.y >= r.top() + 4.0 && pos.y <= r.bottom() - 4.0
                                                        }) {
                                                            if super::panels::reorder_combined_queue(
                                                                &mut self.queue_history,
                                                                &mut self.queue,
                                                                drag_i,
                                                                target_i,
                                                            ) {
                                                                self.queue_drag_idx = Some(target_i);
                                                                queue_reordered = true;
                                                            }
                                                        }
                                                    }
                                                }
                                            } else if self.queue_drag_idx.is_some() || self.queue_drag_active {
                                                self.queue_drag_idx = None;
                                                self.queue_drag_origin = None;
                                                self.queue_drag_active = false;
                                            }

                                            if queue_reordered {
                                                self.persist_queue();
                                            }

                                            ui.ctx().data_mut(|d| {
                                                d.insert_temp(pip_queue_hot_id, any_queue_row_hot);
                                            });
                                        });
                                });
                        }
                    });
            });

        if is_forcing_pos {
            ctx.data_mut(|d| d.remove_temp::<egui::Pos2>(pip_force_pos_id));
        }

        if !self.pip_queue_open && !toggle_queue_open {
            ctx.data_mut(|d| d.insert_temp(pip_collapsed_h_id, area_resp.response.rect.height()));
            ctx.data_mut(|d| d.remove_temp::<f32>(pip_anchor_bottom_id));
        }

        let cached_collapsed_h = ctx
            .data_mut(|d| d.get_temp::<f32>(pip_collapsed_h_id))
            .filter(|h| *h > 100.0 && *h < 400.0);

        let snap_after_queue_close =
            |pre_pos: &mut Option<egui::Pos2>,
             pip_pos: &mut Option<egui::Pos2>,
             snap_target: &mut Option<egui::Pos2>,
             r: egui::Rect,
             drawer_total_h: f32| {
                let margin = 18.0;
                let collapsed_h = cached_collapsed_h
                    .unwrap_or_else(|| (r.height() - drawer_total_h).clamp(240.0, 270.0));
                let bottom_y = (screen.bottom() - collapsed_h - margin).max(screen.top() + 70.0);
                let anchored_bottom = ctx
                    .data_mut(|d| {
                        let v = d.get_temp::<f32>(pip_anchor_bottom_id);
                        d.remove_temp::<f32>(pip_anchor_bottom_id);
                        v
                    })
                    .filter(|b| *b >= screen.bottom() - 140.0);
                let parked_near_bottom =
                    anchored_bottom.is_some() || r.bottom() >= screen.bottom() - 140.0;
                let target_y = if parked_near_bottom {
                    pre_pos.take();
                    bottom_y
                } else if let Some(prev) = pre_pos.take() {
                    if prev.y >= screen.center().y - collapsed_h * 0.5 {
                        bottom_y
                    } else {
                        prev.y.clamp(screen.top() + 70.0, bottom_y)
                    }
                } else if r.top() <= screen.top() + 95.0 {
                    r.top()
                } else {
                    bottom_y
                };
                let target = pos2(r.left(), target_y);
                *pip_pos = Some(target);
                *snap_target = None;
                ctx.data_mut(|d| d.insert_temp(pip_force_pos_id, target));
                ctx.request_repaint();
            };

        let drawer_total_h = 46.0 + queue_scroll_h;
        if toggle_queue_open {
            self.pip_queue_open = !self.pip_queue_open;
            let r = area_resp.response.rect;
            let margin = 18.0;
            if self.pip_queue_open {
                ctx.data_mut(|d| d.insert_temp(pip_collapsed_h_id, r.height()));
                let est_h = r.height() + drawer_total_h;
                if r.center().y >= screen.center().y || r.top() + est_h + margin > screen.bottom() {
                    self.pip_pre_queue_pos = Some(r.min);
                    let anchor_b = r.bottom().min(screen.bottom() - margin);
                    ctx.data_mut(|d| d.insert_temp(pip_anchor_bottom_id, anchor_b));
                    let target_y = (anchor_b - est_h).max(screen.top() + 70.0);
                    let target = pos2(r.left(), target_y);
                    self.pip_pos = Some(target);
                    self.pip_snap_target = None;
                    ctx.data_mut(|d| d.insert_temp(pip_force_pos_id, target));
                    ctx.request_repaint();
                } else {
                    self.pip_pre_queue_pos = None;
                    ctx.data_mut(|d| d.remove_temp::<f32>(pip_anchor_bottom_id));
                }
            } else {
                snap_after_queue_close(
                    &mut self.pip_pre_queue_pos,
                    &mut self.pip_pos,
                    &mut self.pip_snap_target,
                    r,
                    drawer_total_h,
                );
            }
        } else if self.pip_queue_open && !area_resp.response.dragged() {
            let r = area_resp.response.rect;
            let margin = 18.0;
            let anchor_b = ctx.data_mut(|d| d.get_temp::<f32>(pip_anchor_bottom_id));
            if let Some(target_b) = anchor_b {
                let target_y = (target_b - r.height()).max(screen.top() + 70.0);
                if (r.top() - target_y).abs() > 1.5 {
                    let target = pos2(r.left(), target_y);
                    self.pip_pos = Some(target);
                    self.pip_snap_target = None;
                    ctx.data_mut(|d| d.insert_temp(pip_force_pos_id, target));
                    ctx.request_repaint();
                }
            } else if r.bottom() + 10.0 > screen.bottom() {
                let target_y = (screen.bottom() - r.height() - margin).max(screen.top() + 70.0);
                if (r.top() - target_y).abs() > 1.5 {
                    let target = pos2(r.left(), target_y);
                    self.pip_pos = Some(target);
                    self.pip_snap_target = None;
                    ctx.data_mut(|d| d.insert_temp(pip_force_pos_id, target));
                    ctx.request_repaint();
                }
            }
        }
        if clear_queue_now {
            let was_open = self.pip_queue_open;
            self.queue.clear();
            self.queue_history.clear();
            self.active_mix_id = None;
            self.active_mix_title.clear();
            self.active_mix_continuation = None;
            self.active_mix_loading = false;
            self.pip_queue_open = false;
            self.persist_queue();
            if was_open {
                snap_after_queue_close(
                    &mut self.pip_pre_queue_pos,
                    &mut self.pip_pos,
                    &mut self.pip_snap_target,
                    area_resp.response.rect,
                    drawer_total_h,
                );
            }
        } else if let Some(hi) = remove_hist_idx {
            if hi < self.queue_history.len() {
                let was_open = self.pip_queue_open;
                self.queue_history.remove(hi);
                if self.queue.is_empty() && self.queue_history.is_empty() {
                    self.pip_queue_open = false;
                    if was_open {
                        snap_after_queue_close(
                            &mut self.pip_pre_queue_pos,
                            &mut self.pip_pos,
                            &mut self.pip_snap_target,
                            area_resp.response.rect,
                            drawer_total_h,
                        );
                    }
                }
                self.persist_queue();
            }
        } else if let Some(ri) = remove_queue_idx {
            if ri < self.queue.len() {
                let was_open = self.pip_queue_open;
                self.queue.remove(ri);
                if self.queue.is_empty() && self.queue_history.is_empty() {
                    self.pip_queue_open = false;
                    if was_open {
                        snap_after_queue_close(
                            &mut self.pip_pre_queue_pos,
                            &mut self.pip_pos,
                            &mut self.pip_snap_target,
                            area_resp.response.rect,
                            drawer_total_h,
                        );
                    }
                }
                self.persist_queue();
            }
        } else if let Some(hi) = play_hist_idx {
            if previewing_bg_tab.is_some() {
                mini_action = MiniPlayerAction::PlayHistory(hi);
            } else {
                self.play_from_queue_history(hi);
            }
        } else if let Some(pi) = play_queue_idx {
            if previewing_bg_tab.is_some() {
                mini_action = MiniPlayerAction::PlayQueue(pi);
            } else if let Some(next) = self.advance_queue_at(pi) {
                self.maybe_refill_mix_queue();
                self.open_video(next);
            }
        } else if play_next_now && !self.queue.is_empty() {
            if previewing_bg_tab.is_some() {
                mini_action = MiniPlayerAction::PlayNext;
            } else {
                self.play_next_video();
            }
        }

        if mini_action == MiniPlayerAction::PopOutWinPip && previewing_bg_tab.is_none() {
            self.enter_win_pip(ctx);
            mini_action = MiniPlayerAction::None;
        }

        // Snap PiP gently to nearest screen corner when released near edges
        if !self.queue_drag_active && self.queue_drag_idx.is_none() {
            if area_resp.response.dragged() {
                self.pip_snap_target = None;
                self.pip_pre_queue_pos = None;
                self.pip_pos = Some(area_resp.response.rect.min);
                ctx.data_mut(|d| d.remove_temp::<f32>(pip_anchor_bottom_id));
            } else if area_resp.response.drag_stopped() {
            let r = area_resp.response.rect;
            self.pip_pos = Some(r.min);
            let margin = 18.0;
            let snap_x = if r.center().x < screen.center().x {
                screen.left() + margin
            } else {
                (screen.right() - r.width() - margin).max(screen.left() + margin)
            };
            let snap_y = if r.center().y < screen.center().y {
                screen.top() + 70.0
            } else {
                (screen.bottom() - r.height() - margin).max(screen.top() + 70.0)
            };
                if (r.left() - snap_x).abs() < 90.0 || (r.top() - snap_y).abs() < 90.0 {
                    self.pip_snap_target = Some(pos2(snap_x, snap_y));
                    ctx.request_repaint();
                }
            }
        }
        mini_action
    }

    pub(in crate::ui) fn draw_win_pip_view(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let Some(w) = self.watch.as_ref() else {
            return;
        };
        let dur = self.playback.duration.max(w.duration_secs).max(0.0);
        let mut pos = self.seeking_pos.unwrap_or(self.playback.time_pos).max(0.0);
        let is_live = w.is_live;

        let full_rect = ui.available_rect_before_wrap();
        let (vrect, vresp) = ui.allocate_exact_size(full_rect.size(), Sense::click_and_drag());
        ui.painter().rect_filled(vrect, 0.0, Color32::BLACK);
        if self.audio_only_mode {
            if !w.id.starts_with("local:") {
                let thumb_url = format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", w.id);
                theme::paint_image_cover_rounded(ui, &thumb_url, vrect, 0);
            }
            ui.painter().rect_filled(
                vrect,
                0.0,
                Color32::from_rgba_unmultiplied(10, 12, 16, 170),
            );
            theme::draw_icon_centered(
                ui.painter(),
                vrect.center(),
                icon::HEADPHONES,
                32.0,
                Color32::from_white_alpha(220),
            );
        } else if let Some(mpv) = &self.mpv {
            ui.painter().add(mpv.paint_callback(vrect));
        }

        // Subtle 1px dark border so the borderless floating window stands out cleanly over other apps
        ui.painter().rect_stroke(
            vrect.shrink(0.5),
            0.0,
            Stroke::new(1.0, Color32::from_white_alpha(38)),
            egui::StrokeKind::Inside,
        );

        let hovered = ui.rect_contains_pointer(vrect) || self.player_menu == PlayerMenu::SleepTimer;
        let overlay_alpha = ui.ctx().animate_bool_with_time(
            egui::Id::unique("win_pip_overlay_fade"),
            hovered || self.seeking_pos.is_some() || self.win_pip_vol_dragging,
            0.14,
        );

        let mut exit_pip = false;
        let mut close_video = false;
        let mut reload_stream = false;
        let mut any_control_hit = false;

        // Buffering / Stream Error indicator inside PiP so failures never look silently black or spin forever
        let pip_recovering = self.stream_recovering.is_some();
        let pip_has_err =
            self.is_stream_error_active() && !self.watch_loading && !pip_recovering;
        let pip_initial_wait = !self.audio_only_mode
            && self.playback.video_h == 0
            && !self.playback.paused
            && !self.playback.idle;
        if let Some((access, checking)) = self.video_access_overlay() {
            access.draw(ui, vrect, 0.0, self.active_watch_id.as_deref(), true, checking);
        } else if pip_has_err {
            let err_msg = self
                .last_error
                .as_deref()
                .unwrap_or_else(|| i18n::t("watch.pip.conn_interrupted"));
            if draw_stream_error_overlay(ui, vrect, 0.0, err_msg, self.net_online, false)
                == StreamOverlayAction::Reload
            {
                any_control_hit = true;
                reload_stream = true;
            }
        } else if self.watch_loading || pip_recovering || self.playback.buffering || pip_initial_wait
        {
            ctx.request_repaint_after(Duration::from_millis(33));
            let lbl = if self.watch_loading || pip_recovering {
                i18n::t("watch.player.reloading_stream")
            } else {
                i18n::t("watch.player.buffering")
            };
            let show_reload = !self.watch_loading
                && !pip_recovering
                && self
                    .stall_since
                    .is_some_and(|t| t.elapsed() >= Duration::from_secs(4));
            if draw_buffering_overlay_with_reload(ui, ctx, vrect, 0.0, lbl, show_reload) {
                any_control_hit = true;
                reload_stream = true;
            }
        }

        // Detect edge/corner resize zones (6px border) so user can resize smoothly from any side/corner
        let edge_resize_dir = ctx.input(|i| i.pointer.hover_pos()).and_then(|p| {
            if !vrect.contains(p) {
                return None;
            }
            let edge = 6.0_f32;
            let left = (p.x - vrect.left()) <= edge;
            let right = (vrect.right() - p.x) <= edge;
            let top = (p.y - vrect.top()) <= edge;
            let bottom = (vrect.bottom() - p.y) <= edge;
            match (left, right, top, bottom) {
                (true, _, true, _) => Some(egui::ResizeDirection::NorthWest),
                (_, true, true, _) => Some(egui::ResizeDirection::NorthEast),
                (true, _, _, true) => Some(egui::ResizeDirection::SouthWest),
                (_, true, _, true) => Some(egui::ResizeDirection::SouthEast),
                (true, _, _, _) => Some(egui::ResizeDirection::West),
                (_, true, _, _) => Some(egui::ResizeDirection::East),
                (_, _, true, _) => Some(egui::ResizeDirection::North),
                (_, _, _, true) => Some(egui::ResizeDirection::South),
                _ => None,
            }
        });

        if overlay_alpha > 0.01 {
            let white = Color32::from_white_alpha((245.0 * overlay_alpha).round() as u8);
            let bg_pill = Color32::from_black_alpha((165.0 * overlay_alpha).round() as u8);
            let compact = vrect.width() < 290.0;

            // Top gradient & top-right minimal action pills (Exit PiP / Sleep timer / Close)
            let top_grad = Rect::from_min_max(
                vrect.left_top(),
                pos2(vrect.right(), (vrect.top() + 52.0).min(vrect.bottom())),
            );
            paint_vertical_gradient(
                ui.painter(),
                top_grad,
                Color32::from_black_alpha((170.0 * overlay_alpha).round() as u8),
                Color32::TRANSPARENT,
            );

            let top_bar = Rect::from_min_max(
                pos2(vrect.left() + 8.0, vrect.top() + 8.0),
                pos2(vrect.right() - 8.0, vrect.top() + 36.0),
            );
            let mut top_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(top_bar)
                    .layout(Layout::right_to_left(Align::Center)),
            );
            top_ui.spacing_mut().item_spacing.x = 5.0;

            let btn_sz = if compact { 24.0 } else { 28.0 };
            let btn_r = btn_sz * 0.46;
            let (x_rect, x_resp) =
                top_ui.allocate_exact_size(Vec2::splat(btn_sz), Sense::click());
            top_ui.painter().circle_filled(x_rect.center(), btn_r, bg_pill);
            theme::draw_icon_centered(
                top_ui.painter(),
                x_rect.center(),
                icon::X,
                if compact { 11.5 } else { 13.0 },
                white,
            );
            if x_resp.hovered() {
                top_ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if x_resp.on_hover_text(i18n::t("watch.pip.close_player_tip")).clicked() {
                any_control_hit = true;
                close_video = true;
            }

            let (back_rect, back_resp) =
                top_ui.allocate_exact_size(Vec2::splat(btn_sz), Sense::click());
            top_ui.painter().circle_filled(back_rect.center(), btn_r, bg_pill);
            draw_expand_icon(
                top_ui.painter(),
                back_rect.center(),
                if compact { 12.0 } else { 13.5 },
                white,
            );
            if back_resp.hovered() {
                top_ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if back_resp
                .on_hover_text(i18n::t("watch.pip.back_full_tip"))
                .clicked()
            {
                any_control_hit = true;
                exit_pip = true;
            }

            if !compact {
                let (rl_rect, rl_resp) =
                    top_ui.allocate_exact_size(Vec2::splat(btn_sz), Sense::click());
                top_ui.painter().circle_filled(rl_rect.center(), btn_r, bg_pill);
                theme::draw_refresh_icon(top_ui.painter(), rl_rect.center(), 12.5, white);
                if rl_resp.hovered() {
                    top_ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if rl_resp.on_hover_text(i18n::t("watch.actions.reload_stream_f5")).clicked() {
                    any_control_hit = true;
                    reload_stream = true;
                }
            }

            if !compact {
                if let Some(rem) = self.sleep_timer_remaining_label() {
                    let txt = i18n::tf("watch.pip.sleep_rem_pill", &[("rem", &rem)]);
                    let tw = top_ui
                        .painter()
                        .layout_no_wrap(txt.clone(), theme::medium(11.0), theme::yt_blue())
                        .size()
                        .x;
                    let (srect, sresp) = top_ui
                        .allocate_exact_size(Vec2::new((tw + 20.0).max(88.0), 24.0), Sense::click());
                    top_ui.painter().rect_filled(
                        srect,
                        12.0,
                        Color32::from_rgba_unmultiplied(
                            24,
                            28,
                            36,
                            (200.0 * overlay_alpha).round() as u8,
                        ),
                    );
                    top_ui.painter().text(
                        srect.center(),
                        Align2::CENTER_CENTER,
                        txt,
                        theme::medium(11.0),
                        theme::yt_blue().gamma_multiply(overlay_alpha),
                    );
                    if sresp
                        .on_hover_text(i18n::t("watch.pip.click_turn_off_sleep"))
                        .clicked()
                    {
                        any_control_hit = true;
                        self.sleep_timer = SleepTimer::Off;
                        self.toast(i18n::t("watch.popovers.sleep_off_toast"));
                    }
                }
            }

            // Bottom gradient & playback bar (seek bar + Play/Pause + Mute + Volume slider + Time + Resize grip)
            let bot_h = 54.0_f32.min(vrect.height() * 0.48);
            let bot_grad = Rect::from_min_max(
                pos2(vrect.left(), vrect.bottom() - bot_h - 14.0),
                vrect.right_bottom(),
            );
            paint_vertical_gradient(
                ui.painter(),
                bot_grad,
                Color32::TRANSPARENT,
                Color32::from_black_alpha((205.0 * overlay_alpha).round() as u8),
            );

            // Resize grip in bottom-right corner
            let grip_r = Rect::from_min_max(
                pos2(vrect.right() - 18.0, vrect.bottom() - 18.0),
                vrect.right_bottom(),
            );
            let grip_resp = ui.interact(
                grip_r,
                egui::Id::unique("win_pip_resize_grip"),
                Sense::drag(),
            );
            if grip_resp.hovered() || grip_resp.dragged() {
                ctx.set_cursor_icon(CursorIcon::ResizeNwSe);
            }
            for off in [5.0_f32, 9.5] {
                ui.painter().line_segment(
                    [
                        pos2(vrect.right() - off - 2.0, vrect.bottom() - 3.0),
                        pos2(vrect.right() - 3.0, vrect.bottom() - off - 2.0),
                    ],
                    Stroke::new(
                        1.3,
                        Color32::from_white_alpha((150.0 * overlay_alpha).round() as u8),
                    ),
                );
            }
            if grip_resp.drag_started() {
                any_control_hit = true;
                ctx.send_viewport_cmd(ViewportCommand::BeginResize(
                    egui::ResizeDirection::SouthEast,
                ));
            }

            // Seek bar
            if !is_live && dur > 0.5 {
                let bar_rect = Rect::from_min_max(
                    pos2(vrect.left() + 8.0, vrect.bottom() - 42.0),
                    pos2(vrect.right() - 8.0, vrect.bottom() - 28.0),
                );
                let bar_resp = ui.interact(
                    bar_rect,
                    egui::Id::unique("win_pip_seek_bar"),
                    Sense::click_and_drag(),
                );
                let hot = bar_resp.hovered() || bar_resp.dragged();
                let track_h = if hot { 4.5 } else { 3.0 };
                let track = Rect::from_min_max(
                    pos2(bar_rect.left(), bar_rect.center().y - track_h * 0.5),
                    pos2(bar_rect.right(), bar_rect.center().y + track_h * 0.5),
                );
                ui.painter().rect_filled(
                    track,
                    1.5,
                    Color32::from_white_alpha((55.0 * overlay_alpha).round() as u8),
                );
                if self.playback.cache_duration > 0.0 {
                    let cache_frac = ((self.playback.time_pos.max(0.0)
                        + self.playback.cache_duration)
                        / dur)
                        .clamp(0.0, 1.0) as f32;
                    ui.painter().rect_filled(
                        Rect::from_min_size(
                            track.min,
                            Vec2::new(track.width() * cache_frac, track_h),
                        ),
                        1.5,
                        Color32::from_white_alpha((145.0 * overlay_alpha).round() as u8),
                    );
                }
                if bar_resp.dragged() || bar_resp.clicked() {
                    any_control_hit = true;
                    if let Some(ptr) = bar_resp.interact_pointer_pos() {
                        let f = ((ptr.x - track.left()) / track.width()).clamp(0.0, 1.0) as f64;
                        pos = f * dur;
                        self.seeking_pos = Some(pos);
                    }
                }
                if bar_resp.drag_stopped() || bar_resp.clicked() {
                    any_control_hit = true;
                    if let Some(target) = self.seeking_pos.take() {
                        if let Some(mpv) = &self.mpv {
                            mpv.seek_abs(target);
                        }
                    }
                }
                let frac = (pos / dur).clamp(0.0, 1.0) as f32;
                let fill_x = track.left() + track.width() * frac;
                ui.painter().rect_filled(
                    Rect::from_min_max(track.min, pos2(fill_x, track.max.y)),
                    1.5,
                    theme::yt_red_or_accent().gamma_multiply(overlay_alpha),
                );
                if hot {
                    ui.painter().circle_filled(
                        pos2(fill_x, track.center().y),
                        5.5,
                        theme::yt_red_or_accent().gamma_multiply(overlay_alpha),
                    );
                }
            }

            // Bottom controls row (Play/Pause + Mute + Volume Slider + Time)
            let ctrl_rect = Rect::from_min_max(
                pos2(vrect.left() + 6.0, vrect.bottom() - 30.0),
                pos2(vrect.right() - 20.0, vrect.bottom() - 4.0),
            );
            let mut cui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(ctrl_rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            cui.spacing_mut().item_spacing.x = 3.0;
            let ctrl_btn = if compact { 23.0 } else { 26.0 };
            let (prect, presp) = cui.allocate_exact_size(Vec2::splat(ctrl_btn), Sense::click());
            paint_hover_circle(&cui, prect, &presp, overlay_alpha);
            theme::draw_icon_centered(
                cui.painter(),
                prect.center(),
                if self.playback.paused {
                    icon::PLAY
                } else {
                    icon::PAUSE
                },
                if compact { 12.5 } else { 14.0 },
                white,
            );
            if presp.clicked() {
                any_control_hit = true;
                self.toggle_play_pause();
            }

            let (mrect, mresp) = cui.allocate_exact_size(Vec2::splat(ctrl_btn), Sense::click());
            paint_hover_circle(&cui, mrect, &mresp, overlay_alpha);
            theme::draw_icon_centered(
                cui.painter(),
                mrect.center(),
                if self.muted || self.volume <= 0.1 {
                    icon::VOLUME_X
                } else if self.volume < 50.0 {
                    icon::VOLUME_1
                } else {
                    icon::VOLUME_2
                },
                if compact { 12.5 } else { 14.0 },
                white,
            );
            if mresp.clicked() {
                any_control_hit = true;
                self.muted = !self.muted;
                if let Some(m) = &self.mpv {
                    m.set_mute(self.muted);
                }
            }

            // Interactive Volume Slider right inside PiP
            let vol_slider_w = (vrect.width() * 0.21).clamp(46.0, 74.0);
            let (vs_rect, vs_resp) =
                cui.allocate_exact_size(Vec2::new(vol_slider_w, 22.0), Sense::click_and_drag());
            let vs_hot = vs_resp.hovered() || vs_resp.dragged();
            let track_y = vs_rect.center().y;
            let track_h = if vs_hot { 3.5 } else { 2.8 };
            let tr = Rect::from_min_max(
                pos2(vs_rect.left() + 4.0, track_y - track_h * 0.5),
                pos2(vs_rect.right() - 4.0, track_y + track_h * 0.5),
            );
            cui.painter().rect_filled(
                tr,
                1.5,
                Color32::from_white_alpha((75.0 * overlay_alpha).round() as u8),
            );
            let vf = if self.muted {
                0.0
            } else {
                (self.volume / 100.0).clamp(0.0, 1.0) as f32
            };
            let vx = tr.left() + tr.width() * vf;
            cui.painter()
                .rect_filled(Rect::from_min_max(tr.min, pos2(vx, tr.max.y)), 1.5, white);
            cui.painter()
                .circle_filled(pos2(vx, track_y), if vs_hot { 5.0 } else { 4.2 }, white);
            if vs_hot {
                cui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if vs_resp.drag_started() || vs_resp.dragged() || vs_resp.clicked() {
                any_control_hit = true;
                self.win_pip_vol_dragging = vs_resp.dragged();
                if let Some(p) = vs_resp.interact_pointer_pos() {
                    let new_vol =
                        (((p.x - tr.left()) / tr.width().max(1.0)).clamp(0.0, 1.0) * 100.0) as f64;
                    self.volume = new_vol;
                    self.muted = false;
                    if let Some(m) = &self.mpv {
                        m.set_mute(false);
                        m.set_volume(new_vol);
                    }
                }
            } else if vs_resp.drag_stopped() {
                self.win_pip_vol_dragging = false;
            }
            let vol_pct = if self.muted {
                0
            } else {
                self.volume.round() as i32
            };
            let pip_vol_pop_id = egui::Id::unique("pip_vol_scroll_pop_at");
            let pip_vol_scroll_active = ctx
                .data(|d| d.get_temp::<Instant>(pip_vol_pop_id))
                .is_some_and(|t| t.elapsed() < Duration::from_millis(1050));
            if pip_vol_scroll_active {
                ctx.request_repaint_after(Duration::from_millis(60));
            }
            let pip_pop_t = ctx.animate_bool_with_time(
                egui::Id::unique("pip_vol_pop_anim"),
                vs_hot || vs_resp.clicked() || pip_vol_scroll_active,
                0.12,
            );
            if pip_pop_t > 0.01 {
                let pop_vx = tr.left() + tr.width() * vf;
                super::player::paint_volume_percent_pop(
                    ctx,
                    pop_vx,
                    vs_rect.top() - 4.0,
                    vrect.left(),
                    vrect.right(),
                    vol_pct,
                    pip_pop_t * overlay_alpha,
                );
            }
            vs_resp.on_hover_text(i18n::tf(
                "watch.pip.volume_tip",
                &[("pct", &vol_pct.to_string())],
            ));

            cui.add_space(4.0);
            let time_txt = if is_live {
                "LIVE".to_owned()
            } else if dur > 0.5 {
                if compact {
                    format_duration(pos)
                } else {
                    format!("{} / {}", format_duration(pos), format_duration(dur))
                }
            } else {
                String::new()
            };
            if !time_txt.is_empty() {
                cui.add(
                    egui::Label::new(
                        RichText::new(time_txt)
                            .font(theme::medium(if compact { 10.5 } else { 11.5 }))
                            .color(if is_live {
                                theme::YT_RED.gamma_multiply(overlay_alpha)
                            } else {
                                white
                            }),
                    )
                    .truncate(),
                );
            }
        } else {
            self.win_pip_vol_dragging = false;
        }

        // Video surface interactions: edge resize, drag to move window, click to play/pause, double-click to return
        if !any_control_hit {
            if let Some(dir) = edge_resize_dir {
                let cursor = match dir {
                    egui::ResizeDirection::North | egui::ResizeDirection::South => {
                        CursorIcon::ResizeVertical
                    }
                    egui::ResizeDirection::East | egui::ResizeDirection::West => {
                        CursorIcon::ResizeHorizontal
                    }
                    egui::ResizeDirection::NorthWest | egui::ResizeDirection::SouthEast => {
                        CursorIcon::ResizeNwSe
                    }
                    egui::ResizeDirection::NorthEast | egui::ResizeDirection::SouthWest => {
                        CursorIcon::ResizeNeSw
                    }
                };
                ctx.set_cursor_icon(cursor);
                if vresp.drag_started() {
                    ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
                }
            } else if vresp.drag_started() {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            } else if vresp.double_clicked() {
                exit_pip = true;
            } else if vresp.clicked() {
                self.toggle_play_pause();
            }
        }
        if vresp.hovered() {
            let scroll = ctx.input(|i| i.smooth_scroll_delta.y);
            if scroll.abs() > 1.0 {
                self.volume = super::player::apply_volume_scroll(self.volume, scroll);
                self.muted = false;
                if let Some(m) = &self.mpv {
                    m.set_mute(false);
                    m.set_volume(self.volume);
                }
                ctx.data_mut(|d| {
                    d.insert_temp(egui::Id::unique("pip_vol_scroll_pop_at"), Instant::now())
                });
            }
        }

        if reload_stream {
            self.reload_active_stream();
        } else if close_video {
            self.exit_win_pip(ctx);
            if let Some(m) = &self.mpv {
                m.set_paused(true);
            }
            if self.watch_loading || self.stream_recovering.is_some() {
                self.start_paused = true;
            }
            self.playback.paused = true;
            if self.win_pip_saved_page != Page::Watch {
                self.page = self.win_pip_saved_page;
                self.mini_player_dismissed = true;
            }
        } else if exit_pip {
            self.exit_win_pip(ctx);
        }
    }
}

#[derive(PartialEq, Eq)]
enum MiniPlayerAction {
    None,
    Expand,
    Close,
    PopOutWinPip,
    SelectTab(usize),
    PlayHistory(usize),
    PlayQueue(usize),
    PlayNext,
}

fn draw_mini_pip_tab_badge(
    ui: &mut egui::Ui,
    origin: egui::Pos2,
    cur_tab: usize,
    media_tabs: &[(usize, bool)],
    interactive: bool,
) -> Option<usize> {
    let tab_num = (cur_tab + 1).to_string();
    let multi = media_tabs.len() > 1;
    let tab_lbl = i18n::tf("watch.tabs.tab_num", &[("num", &tab_num)]);
    let tw = ui
        .painter()
        .layout_no_wrap(tab_lbl.clone(), theme::semibold(10.0), Color32::WHITE)
        .size()
        .x;
    let chip_r = Rect::from_min_size(origin, vec2((tw + 14.0).max(44.0), 20.0));
    let mut picked = None;
    let mut bg = Color32::from_black_alpha(180);
    if multi && interactive {
        let resp = ui
            .interact(
                chip_r,
                ui.scope_id().with("mini_pip_tab_switch"),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        if resp.hovered() {
            bg = Color32::from_black_alpha(225);
        }
        let pos_idx = media_tabs
            .iter()
            .position(|&(idx, _)| idx == cur_tab)
            .unwrap_or(0)
            + 1;
        let tip = i18n::tf(
            "watch.pip.switch_tab_tip",
            &[
                ("idx", &pos_idx.to_string()),
                ("total", &media_tabs.len().to_string()),
            ],
        );
        if resp.on_hover_text(tip).clicked() {
            picked = super::super::tabs::cycle_mini_pip_tab(cur_tab, media_tabs, 1);
        }
    }
    ui.painter().rect_filled(chip_r, 6.0, bg);
    ui.painter().text(
        chip_r.center(),
        Align2::CENTER_CENTER,
        tab_lbl,
        theme::semibold(10.0),
        Color32::WHITE,
    );
    picked
}

pub(super) fn draw_pip_dock_placeholder(ui: &mut egui::Ui, size: Vec2, radius: f32) -> bool {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let bg = if theme::is_translucent() {
        Color32::from_rgba_unmultiplied(18, 18, 22, 165)
    } else {
        Color32::from_rgb(18, 18, 22)
    };
    ui.painter().rect_filled(rect, radius, bg);
    ui.painter().rect_stroke(
        rect,
        radius,
        Stroke::new(1.0, theme::card_stroke()),
        egui::StrokeKind::Inside,
    );
    let mut dock_clicked = false;
    // Use `new_child` (not `scope_builder`) so the centered inner rect does not rewind
    // the parent Ui's cursor back into the middle of `rect` and overlap metadata below.
    let mut overlay_ui = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    overlay_ui.centered_and_justified(|ui| {
        ui.vertical_centered(|ui| {
            theme::draw_miniplayer_icon(
                ui.painter(),
                pos2(rect.center().x, rect.center().y - 24.0),
                28.0,
                theme::text_dim(),
            );
            ui.add_space(28.0);
            ui.label(
                RichText::new(i18n::t("watch.pip.playing_in_mini"))
                    .font(theme::semibold(14.0))
                    .color(theme::text_dim()),
            );
            ui.add_space(8.0);
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(i18n::t("watch.pip.back_to_player"))
                            .font(theme::semibold(12.5))
                            .color(Color32::from_rgb(15, 15, 15)),
                    )
                    .fill(Color32::from_rgb(241, 241, 241))
                    .corner_radius(16),
                )
                .clicked()
            {
                dock_clicked = true;
            }
        });
    });
    dock_clicked
}
