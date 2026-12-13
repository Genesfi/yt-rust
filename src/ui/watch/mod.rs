mod panels;
mod pip;
mod player;
mod popovers;
mod shorts;
mod transcript;

use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, Frame, Layout, Margin, Rect, RichText, ScrollArea,
    Sense, Stroke, Vec2, pos2, vec2,
};

use crate::backend::Request;
use crate::i18n;
use crate::model::{VideoItem, WatchData};
use crate::theme::{self, icon};

use super::cards::draw_members_badge;
use super::{HudIcon, Page, RightTab, YtApp, format_duration};

use panels::{RichTextAction, draw_rich_text};
use pip::draw_pip_dock_placeholder;

impl YtApp {
    pub(super) fn draw_watch_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.fullscreen {
            crate::diag::set_ui_subphase(crate::diag::UiSubPhase::WatchVideoSurface);
            let avail = ui.available_size();
            self.draw_video_surface(ui, ctx, avail, true, false);
            return;
        }

        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::WatchTabBar);
        self.draw_player_tab_bar(ui);

        let wide = ui.available_width() >= 920.0 && !self.theater_mode;
        if wide {
            let total_w = ui.available_width();
            let splitter_w = 10.0_f32;
            let default_right_w = (total_w * 0.29).clamp(310.0, 410.0);
            let max_right_w = (total_w - 460.0 - splitter_w).clamp(300.0, 560.0);
            let right_w = self
                .watch_right_panel_w
                .unwrap_or(default_right_w)
                .clamp(290.0, max_right_w);
            let left_w = (total_w - right_w - splitter_w).max(460.0);
            let avail_h = ui.available_height();
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.allocate_ui_with_layout(
                    Vec2::new(left_w, avail_h),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let auto_left =
                            super::cards::begin_middle_autoscroll(ctx, "watch_left_scroll");
                        let mut sa = auto_left.apply_to(
                            ScrollArea::vertical()
                                .id_salt("watch_left_scroll")
                                .wheel_scroll_multiplier(Vec2::new(1.0, 2.2))
                                .scroll_bar_visibility(
                                    egui::scroll_area::ScrollBarVisibility::AlwaysHidden,
                                ),
                        );
                        if self.scroll_watch_to_top {
                            sa = sa.vertical_scroll_offset(0.0);
                            self.scroll_watch_to_top = false;
                            self.watch_scrolled_into_pip = false;
                        }
                        let content_w = (left_w - 4.0).max(420.0);
                        let mut last_video_h = 360.0_f32;
                        let scroll_out = sa.show(ui, |ui| {
                            ui.set_max_width(content_w);
                            let video_h =
                                (content_w * 9.0 / 16.0).min(ctx.content_rect().height() * 0.74);
                            last_video_h = video_h;
                            if self.watch_scrolled_into_pip && self.watch.is_some() {
                                if draw_pip_dock_placeholder(ui, Vec2::new(content_w, video_h), 12.0) {
                                    self.watch_scrolled_into_pip = false;
                                    self.scroll_watch_to_top = true;
                                }
                            } else {
                                crate::diag::set_ui_subphase(
                                    crate::diag::UiSubPhase::WatchVideoSurface,
                                );
                                self.draw_video_surface(
                                    ui,
                                    ctx,
                                    Vec2::new(content_w, video_h),
                                    false,
                                    false,
                                );
                            }
                            ui.add_space(12.0);
                            crate::diag::set_ui_subphase(crate::diag::UiSubPhase::WatchMetadata);
                            self.draw_watch_metadata(ui);
                        });
                        auto_left.finish(ctx, &scroll_out);
                        let sy = scroll_out.state.clamped_offset().y;
                        let max_scroll =
                            (scroll_out.content_size.y - scroll_out.inner_rect.height()).max(0.0);
                        let enter_sy = (last_video_h * 0.65).max(160.0);
                        let exit_sy = (last_video_h * 0.40).max(80.0);
                        if !self.watch_scrolled_into_pip
                            && self.watch.is_some()
                            && max_scroll > (last_video_h * 0.55).max(140.0)
                            && sy > enter_sy
                        {
                            self.watch_scrolled_into_pip = true;
                        } else if self.watch_scrolled_into_pip && sy <= exit_sy {
                            self.watch_scrolled_into_pip = false;
                        }
                    },
                );
                // Interactive vertical drag splitter to resize Live Chat / Up Next panel smoothly
                let (sp_rect, sp_resp) =
                    ui.allocate_exact_size(Vec2::new(splitter_w, avail_h), Sense::click_and_drag());
                let sp_hot = sp_resp.hovered() || sp_resp.dragged();
                if sp_hot {
                    ctx.set_cursor_icon(CursorIcon::ResizeHorizontal);
                }
                let sp_t = ctx.animate_bool_with_time(
                    egui::Id::unique("watch_right_splitter_anim"),
                    sp_hot,
                    0.12,
                );
                if sp_t > 0.01 {
                    let pill_h = 56.0_f32.min(avail_h * 0.4);
                    let handle = Rect::from_center_size(sp_rect.center(), vec2(3.0, pill_h));
                    ui.painter().rect_filled(
                        handle,
                        1.5,
                        Color32::from_white_alpha((110.0 * sp_t).round() as u8),
                    );
                }
                if sp_resp.dragged() {
                    let next_w = (right_w - sp_resp.drag_delta().x).clamp(290.0, max_right_w);
                    self.watch_right_panel_w = Some(next_w);
                } else if sp_resp.double_clicked() {
                    self.watch_right_panel_w = None;
                }
                let _ = sp_resp.on_hover_text(i18n::t("watch.resize_panel_tip"));
                ui.allocate_ui_with_layout(
                    Vec2::new(right_w, avail_h),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        self.draw_related_panel(ui, ctx, true);
                    },
                );
            });
        } else {
            let auto_theater = super::cards::begin_middle_autoscroll(ctx, "watch_theater_scroll");
            let mut sa = auto_theater.apply_to(
                ScrollArea::vertical()
                    .id_salt("watch_theater_scroll")
                    .wheel_scroll_multiplier(Vec2::new(1.0, 2.2))
                    .auto_shrink([false, false]),
            );
            if self.scroll_watch_to_top {
                sa = sa.vertical_scroll_offset(0.0);
                self.scroll_watch_to_top = false;
                self.watch_scrolled_into_pip = false;
            }
            let mut last_video_h = 360.0_f32;
            let scroll_out = sa.show(ui, |ui| {
                let content_w = (ui.available_width() - 16.0).max(320.0);
                ui.set_max_width(content_w);
                let video_h = if self.theater_mode {
                    (ctx.content_rect().height() * 0.76).max(340.0)
                } else {
                    (content_w * 9.0 / 16.0).min(580.0)
                };
                last_video_h = video_h;
                if self.watch_scrolled_into_pip && self.watch.is_some() {
                    let dock_radius = if self.theater_mode { 0.0 } else { 12.0 };
                    if draw_pip_dock_placeholder(ui, Vec2::new(content_w, video_h), dock_radius) {
                        self.watch_scrolled_into_pip = false;
                        self.scroll_watch_to_top = true;
                    }
                } else {
                    crate::diag::set_ui_subphase(crate::diag::UiSubPhase::WatchVideoSurface);
                    self.draw_video_surface(ui, ctx, Vec2::new(content_w, video_h), false, false);
                }
                ui.add_space(12.0);
                if self.theater_mode && content_w >= 860.0 {
                    let gap = 18.0_f32;
                    let default_right_w = (content_w * 0.30).clamp(320.0, 410.0);
                    let max_right_w = (content_w - 460.0 - gap).clamp(300.0, 520.0);
                    let right_w = self
                        .watch_right_panel_w
                        .unwrap_or(default_right_w)
                        .clamp(300.0, max_right_w);
                    let left_w = (content_w - right_w - gap).max(460.0);
                    let right_h = if self.right_tab == RightTab::UpNext {
                        0.0
                    } else {
                        (ctx.content_rect().height() - 120.0).clamp(480.0, 860.0)
                    };
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        ui.allocate_ui_with_layout(
                            Vec2::new(left_w, 0.0),
                            Layout::top_down(Align::LEFT),
                            |ui| {
                                ui.set_min_width(left_w);
                                ui.set_max_width(left_w);
                                crate::diag::set_ui_subphase(
                                    crate::diag::UiSubPhase::WatchMetadata,
                                );
                                self.draw_watch_metadata(ui);
                            },
                        );
                        ui.allocate_ui_with_layout(
                            Vec2::new(right_w, right_h),
                            Layout::top_down(Align::LEFT),
                            |ui| {
                                ui.set_min_width(right_w);
                                ui.set_max_width(right_w);
                                self.draw_related_panel(ui, ctx, false);
                            },
                        );
                    });
                } else {
                    crate::diag::set_ui_subphase(crate::diag::UiSubPhase::WatchMetadata);
                    self.draw_watch_metadata(ui);
                    ui.add_space(16.0);
                    self.draw_related_panel(ui, ctx, false);
                }
            });
            auto_theater.finish(ctx, &scroll_out);
            let sy = scroll_out.state.clamped_offset().y;
            let max_scroll =
                (scroll_out.content_size.y - scroll_out.inner_rect.height()).max(0.0);
            let enter_sy = (last_video_h * 0.65).max(160.0);
            let exit_sy = (last_video_h * 0.40).max(80.0);
            if !self.watch_scrolled_into_pip
                && self.watch.is_some()
                && max_scroll > (last_video_h * 0.55).max(140.0)
                && sy > enter_sy
            {
                self.watch_scrolled_into_pip = true;
            } else if self.watch_scrolled_into_pip && sy <= exit_sy {
                self.watch_scrolled_into_pip = false;
            }
        }
    }

    pub(super) fn draw_player_tab_bar(&mut self, ui: &mut egui::Ui) {
        let has_active = self.watch.is_some() || self.watch_loading;
        let has_bg = !self.bg_player_tabs.is_empty();
        if !has_active && !has_bg {
            return;
        }
        let total_tabs = self.total_player_tabs();
        let max_title_chars = match total_tabs {
            1..=2 => 26,
            3..=4 => 18,
            _ => 13,
        };
        let mut switch_to_tab: Option<usize> = None;
        let mut add_new_tab = false;
        let mut close_idx: Option<usize> = None;

        ScrollArea::horizontal()
            .id_salt("player_tabs_scroll")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for tab_idx in 0..total_tabs {
                        let is_active = self.active_player_tab == tab_idx;
                        let bg_idx = self.bg_slot_index_for_tab(tab_idx);
                        let tab_title: String = if is_active {
                            self.watch
                                .as_ref()
                                .map(|w| self.dearrow_effective_title(&w.id, &w.title).0.to_owned())
                                .unwrap_or_else(|| {
                                    if self.watch_loading {
                                        i18n::t("common.loading").to_owned()
                                    } else {
                                        i18n::t("watch.tabs.empty_picks").to_owned()
                                    }
                                })
                        } else if let Some(b) = bg_idx.and_then(|i| self.bg_player_tabs.get(i)) {
                            b.watch
                                .as_ref()
                                .map(|w| self.dearrow_effective_title(&w.id, &w.title).0.to_owned())
                                .unwrap_or_else(|| {
                                    if b.watch_loading {
                                        i18n::t("common.loading").to_owned()
                                    } else {
                                        i18n::t("watch.tabs.empty_tab").to_owned()
                                    }
                                })
                        } else {
                            continue;
                        };
                        let full_title = tab_title.clone();
                        let short_title: String = if tab_title.chars().count() > max_title_chars {
                            let s: String =
                                tab_title.chars().take(max_title_chars.saturating_sub(1)).collect();
                            format!("{s}…")
                        } else {
                            tab_title
                        };
                        let tab_num = (tab_idx + 1).to_string();
                        let label_text = i18n::tf(
                            "watch.tabs.label",
                            &[("num", &tab_num), ("title", &short_title)],
                        );

                        let (fill, stroke, text_col) = if is_active {
                            (
                                theme::chip_hover(),
                                Stroke::new(1.0, theme::hover_overlay(45)),
                                theme::text(),
                            )
                        } else {
                            (
                                theme::surface(),
                                Stroke::new(1.0, theme::border()),
                                theme::text_dim(),
                            )
                        };

                        Frame::new()
                            .fill(fill)
                            .stroke(stroke)
                            .corner_radius(14)
                            .inner_margin(Margin::symmetric(10, 4))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    let btn = ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(label_text)
                                                    .font(if is_active {
                                                        theme::semibold(12.0)
                                                    } else {
                                                        theme::medium(12.0)
                                                    })
                                                    .color(text_col),
                                            )
                                            .fill(Color32::TRANSPARENT)
                                            .frame(false),
                                        )
                                        .on_hover_text(if total_tabs > 1 {
                                            i18n::tf(
                                                "watch.tabs.close_tip_mid",
                                                &[("title", &full_title)],
                                            )
                                        } else {
                                            full_title
                                        });
                                    if btn.hovered() {
                                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                    }
                                    if btn.middle_clicked() && total_tabs > 1 {
                                        close_idx = Some(tab_idx);
                                    } else if btn.clicked() && !is_active {
                                        switch_to_tab = Some(tab_idx);
                                    }
                                    if let Some(bi) = bg_idx {
                                        if let Some(bg) = self.bg_player_tabs.get_mut(bi) {
                                            if bg.watch.is_some() {
                                                let p_ico = if bg.playback.paused {
                                                    icon::PLAY
                                                } else {
                                                    icon::PAUSE
                                                };
                                                if ui
                                                    .add(
                                                        egui::Button::new(
                                                            RichText::new(p_ico.to_string())
                                                                .font(theme::icon_font(12.0))
                                                                .color(theme::text()),
                                                        )
                                                        .fill(Color32::TRANSPARENT)
                                                        .frame(false),
                                                    )
                                                    .on_hover_text(i18n::t("watch.tabs.play_pause_bg"))
                                                    .clicked()
                                                {
                                                    if let Some(m) = &bg.mpv {
                                                        m.toggle_pause();
                                                    }
                                                }
                                                let m_ico = if bg.muted {
                                                    icon::VOLUME_X
                                                } else {
                                                    icon::VOLUME_2
                                                };
                                                if ui
                                                    .add(
                                                        egui::Button::new(
                                                            RichText::new(m_ico.to_string())
                                                                .font(theme::icon_font(12.0))
                                                                .color(if bg.muted {
                                                                    theme::YT_RED
                                                                } else {
                                                                    theme::text_dim()
                                                                }),
                                                        )
                                                        .fill(Color32::TRANSPARENT)
                                                        .frame(false),
                                                    )
                                                    .on_hover_text(i18n::t("watch.tabs.mute_bg"))
                                                    .clicked()
                                                {
                                                    bg.muted = !bg.muted;
                                                    if let Some(m) = &bg.mpv {
                                                        m.set_mute(bg.muted);
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    if total_tabs > 1
                                        && ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new(icon::X.to_string())
                                                        .font(theme::icon_font(11.0))
                                                        .color(theme::text_dim()),
                                                )
                                                .fill(Color32::TRANSPARENT)
                                                .frame(false),
                                            )
                                            .on_hover_text(i18n::t("watch.tabs.close_tab"))
                                            .clicked()
                                    {
                                        close_idx = Some(tab_idx);
                                    }
                                });
                            });
                    }

                    if total_tabs < YtApp::MAX_PLAYER_TABS && (has_active || has_bg) {
                        let plus_lbl = if total_tabs == 1 {
                            i18n::t("watch.tabs.new_tab")
                        } else {
                            "+"
                        };
                        let plus = ui.add(
                            egui::Button::new(
                                RichText::new(plus_lbl)
                                    .font(theme::medium(11.5))
                                    .color(theme::text_dim()),
                            )
                            .fill(theme::surface())
                            .stroke(Stroke::new(1.0, theme::border()))
                            .corner_radius(14),
                        );
                        if plus.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if plus
                            .on_hover_text(i18n::tf(
                                "watch.tabs.new_tab_tip",
                                &[("max", &YtApp::MAX_PLAYER_TABS.to_string())],
                            ))
                            .clicked()
                        {
                            add_new_tab = true;
                        }
                    }
                });
            });
        ui.add_space(6.0);

        if let Some(ci) = close_idx {
            self.close_player_tab_at(ci);
        } else if let Some(target) = switch_to_tab {
            self.switch_player_tab_to(target);
        } else if add_new_tab && self.add_new_player_tab() {
            let num = (self.active_player_tab + 1).to_string();
            self.toast(i18n::tf("watch.tabs.ready_toast", &[("num", &num)]));
        }
    }

    pub(super) fn draw_watch_metadata(&mut self, ui: &mut egui::Ui) {
        let Some(w) = self.watch.clone() else {
            if self.watch_loading {
                ui.spinner();
            } else if let Some(bg) = self.bg_player_tabs.iter().find(|b| b.watch.is_some()) {
                if let Some(bg_w) = &bg.watch {
                    Frame::new()
                        .fill(theme::surface())
                        .stroke(Stroke::new(1.0, theme::border()))
                        .corner_radius(12)
                        .inner_margin(Margin::same(16))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(i18n::t("watch.tabs.ready_heading"))
                                    .font(theme::semibold(16.0))
                                    .color(theme::text()),
                            );
                            ui.add_space(4.0);
                            let state = if bg.playback.paused {
                                i18n::t("watch.tabs.other_paused")
                            } else {
                                i18n::t("watch.tabs.other_playing")
                            };
                            ui.label(
                                RichText::new(i18n::tf(
                                    "watch.tabs.ready_sub",
                                    &[("title", &bg_w.title), ("state", state)],
                                ))
                                .font(theme::regular(13.0))
                                .color(theme::text_dim()),
                            );
                            ui.add_space(10.0);
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(i18n::t("watch.tabs.browse_home"))
                                            .font(theme::semibold(12.5))
                                            .color(Color32::from_rgb(15, 15, 15)),
                                    )
                                    .fill(theme::yt_blue())
                                    .corner_radius(16),
                                )
                                .clicked()
                            {
                                self.page = Page::Home;
                            }
                        });
                }
            }
            return;
        };

        if w.is_members_only {
            draw_members_badge(ui);
            ui.add_space(6.0);
        }
        let has_da_title = self.dearrow_has_title(&w.id, &w.title);
        let (effective_title, showing_da_title) = self.dearrow_effective_title(&w.id, &w.title);
        let effective_title = effective_title.to_owned();
        ui.label(
            RichText::new(&effective_title)
                .font(theme::bold(20.0))
                .color(theme::text()),
        );
        if has_da_title {
            ui.add_space(5.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (pill_text, pill_bg, pill_stroke, pill_fg, tip) = if showing_da_title {
                    (
                        i18n::t("watch.meta.dearrow_show_orig"),
                        Color32::from_rgba_unmultiplied(40, 140, 255, 34),
                        Color32::from_rgba_unmultiplied(62, 166, 255, 110),
                        theme::yt_blue(),
                        i18n::tf("watch.meta.dearrow_orig_tip", &[("title", &w.title)]),
                    )
                } else {
                    let da_title = self
                        .dearrow_cache
                        .get(&w.id)
                        .and_then(|(t, _)| t.as_deref())
                        .unwrap_or(&w.title);
                    (
                        i18n::t("watch.meta.orig_show_dearrow"),
                        Color32::from_white_alpha(14),
                        Color32::from_white_alpha(32),
                        theme::text_dim(),
                        i18n::tf("watch.meta.dearrow_restore_tip", &[("title", da_title)]),
                    )
                };
                let btn = ui
                    .add(
                        egui::Button::new(
                            RichText::new(pill_text)
                                .font(theme::semibold(11.0))
                                .color(pill_fg),
                        )
                        .fill(pill_bg)
                        .stroke(Stroke::new(1.0, pill_stroke))
                        .corner_radius(12)
                        .min_size(Vec2::new(0.0, 22.0)),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(tip);
                if btn.clicked() {
                    if self.dearrow_show_original.contains(&w.id) {
                        self.dearrow_show_original.remove(&w.id);
                    } else {
                        self.dearrow_show_original.insert(w.id.clone());
                    }
                }
            });
        }
        ui.add_space(10.0);

        let meta_w = ui.available_width();
        let like_label = if w.likes_text.is_empty() {
            if w.is_liked {
                i18n::t("watch.actions.liked")
            } else {
                i18n::t("watch.actions.like")
            }
        } else {
            w.likes_text.as_str()
        };
        let like_text_w = ui
            .painter()
            .layout_no_wrap(like_label.to_owned(), theme::medium(12.5), theme::text())
            .size()
            .x;
        let like_w = (34.0 + like_text_w + 12.0).max(68.0);
        let dislike_w = w
            .dislikes_text
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|t| {
                let dw = ui
                    .painter()
                    .layout_no_wrap(t.to_owned(), theme::medium(12.5), theme::text())
                    .size()
                    .x;
                (34.0 + dw + 12.0).max(58.0)
            })
            .unwrap_or(42.0);
        // Like/Dislike + Share(78) + Download(104) + Save(76) + More(34) + 4*6px gaps
        let actions_needed_w = like_w + dislike_w + 78.0 + 104.0 + 76.0 + 34.0 + 24.0 + 8.0;
        let ch_title_w = ui
            .painter()
            .layout_no_wrap(w.channel.clone(), theme::semibold(15.0), theme::text())
            .size()
            .x;
        let ch_sub_w = if w.subscribers_text.is_empty() {
            0.0
        } else {
            ui.painter()
                .layout_no_wrap(
                    w.subscribers_text.clone(),
                    theme::regular(12.0),
                    theme::text_dim(),
                )
                .size()
                .x
        };
        let name_natural_w = ch_title_w.max(ch_sub_w);
        let sub_pill_w = if w.channel_id.is_some() {
            if w.is_subscribed { 130.0 } else { 104.0 }
        } else {
            0.0
        };
        let sub_gap = if w.channel_id.is_some() { 14.0 } else { 0.0 };
        let channel_min_w = 40.0 + 10.0 + name_natural_w.min(115.0).max(56.0) + sub_gap + sub_pill_w;
        let channel_natural_w = 40.0 + 10.0 + name_natural_w.min(240.0).max(56.0) + sub_gap + sub_pill_w;

        if meta_w >= channel_min_w + actions_needed_w + 14.0 {
            let channel_w = (meta_w - actions_needed_w - 10.0)
                .clamp(channel_min_w, channel_natural_w.max(channel_min_w));
            ui.allocate_ui_with_layout(
                Vec2::new(meta_w, 42.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.allocate_ui_with_layout(
                        Vec2::new(channel_w, 42.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            self.draw_channel_row(ui, &w);
                        },
                    );
                    self.draw_actions_row(ui, &w, true);
                },
            );
        } else {
            ui.allocate_ui_with_layout(
                Vec2::new(meta_w, 42.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    self.draw_channel_row(ui, &w);
                },
            );
            ui.add_space(6.0);
            self.draw_actions_row(ui, &w, false);
        }

        ui.add_space(10.0);

        let desc_card_w = ui.available_width().max(120.0);
        Frame::new()
            .fill(theme::surface())
            .corner_radius(12)
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                let inner_w = (desc_card_w - 28.0).max(80.0);
                ui.set_width(inner_w);
                ui.set_max_width(inner_w);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let has_views = !w.views_text.trim().is_empty();
                    let has_pub = !w.published_text.trim().is_empty();
                    if has_views {
                        ui.label(
                            RichText::new(w.views_text.trim())
                                .font(theme::semibold(13.0))
                                .color(theme::text()),
                        );
                    }
                    if has_views && has_pub {
                        ui.label(
                            RichText::new("·")
                                .font(theme::semibold(13.0))
                                .color(theme::text_dim()),
                        );
                    }
                    if has_pub {
                        ui.label(
                            RichText::new(w.published_text.trim())
                                .font(theme::semibold(13.0))
                                .color(theme::text()),
                        );
                    }
                    if self.used_ytdlp {
                        if has_views || has_pub {
                            ui.label(
                                RichText::new("·")
                                    .font(theme::regular(12.0))
                                    .color(theme::text_dim()),
                            );
                        }
                        ui.label(
                            RichText::new(i18n::t("watch.meta.via_ytdlp"))
                                .font(theme::regular(12.0))
                                .color(theme::yt_blue()),
                        );
                    }
                    let sb_visible_count = if self.sponsorblock_enabled {
                        self.sponsor_segments
                            .iter()
                            .filter(|s| self.sponsor_action(s.category).show_on_seekbar())
                            .count()
                    } else {
                        0
                    };
                    if sb_visible_count > 0 {
                        if has_views || has_pub || self.used_ytdlp {
                            ui.label(
                                RichText::new("·")
                                    .font(theme::regular(12.0))
                                    .color(theme::text_dim()),
                            );
                        }
                        let whitelisted = self.is_channel_whitelisted_for_sb(w.channel_id.as_deref(), &w.channel);
                        let sb_count_str = sb_visible_count.to_string();
                        let badge = if whitelisted {
                            i18n::tf("watch.meta.sb_whitelisted", &[("count", &sb_count_str)])
                        } else if sb_visible_count == 1 {
                            i18n::t("watch.meta.sb_one").to_owned()
                        } else {
                            i18n::tf("watch.meta.sb_many", &[("count", &sb_count_str)])
                        };
                        ui.label(
                            RichText::new(badge)
                                .font(theme::regular(12.0))
                                .color(if whitelisted {
                                    theme::text_dim()
                                } else {
                                    Color32::from_rgb(120, 220, 140)
                                }),
                        );
                    }
                });
                if !w.description.is_empty() {
                    ui.add_space(6.0);
                    let desc = if self.show_description || w.description.len() <= 240 {
                        w.description.as_str()
                    } else {
                        let end = w
                            .description
                            .char_indices()
                            .nth(240)
                            .map_or(w.description.len(), |(i, _)| i);
                        &w.description[..end]
                    };
                    let dur_limit = if self.playback.duration > 0.0 {
                        self.playback.duration
                    } else {
                        w.duration_secs
                    };
                    let max_seek = (!w.is_live && dur_limit > 0.0).then_some(dur_limit);
                    if let Some(action) = draw_rich_text(
                        ui,
                        desc,
                        13.0,
                        theme::text(),
                        max_seek,
                    ) {
                        self.handle_rich_text_action(ui.ctx(), action);
                    }
                    if w.description.len() > 240 {
                        ui.add_space(4.0);
                        let btn = if self.show_description {
                            i18n::t("common.show_less")
                        } else {
                            i18n::t("watch.meta.more_dots")
                        };
                        if ui.link(RichText::new(btn).font(theme::semibold(12.5))).clicked() {
                            self.show_description = !self.show_description;
                        }
                    }
                }
            });

        if !w.chapters.is_empty() {
            ui.add_space(10.0);
            Frame::new()
                .fill(theme::surface())
                .corner_radius(12)
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(i18n::tf(
                                "watch.meta.chapters_count",
                                &[("count", &w.chapters.len().to_string())],
                            ))
                            .font(theme::semibold(14.0)),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let label = if self.show_chapters {
                                i18n::t("common.hide")
                            } else {
                                i18n::t("common.show_all")
                            };
                            if ui.small_button(label).clicked() {
                                self.show_chapters = !self.show_chapters;
                            }
                        });
                    });
                    if self.show_chapters {
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            for ch in &w.chapters {
                                let active = self.playback.time_pos >= ch.start_secs
                                    && w.chapters
                                        .iter()
                                        .find(|n| n.start_secs > ch.start_secs)
                                        .is_none_or(|n| self.playback.time_pos < n.start_secs);
                                let fill = if active {
                                    theme::yt_blue().gamma_multiply(0.25)
                                } else {
                                    theme::chip()
                                };
                                let btn = egui::Button::new(
                                    RichText::new(format!(
                                        "{}  {}",
                                        format_duration(ch.start_secs),
                                        ch.title
                                    ))
                                    .font(theme::medium(12.0)),
                                )
                                .fill(fill)
                                .corner_radius(14);
                                if ui.add(btn).clicked() {
                                    if let Some(mpv) = &self.mpv {
                                        mpv.seek_abs(ch.start_secs);
                                    }
                                }
                            }
                        });
                    }
                });
        }

        // Comments section
        ui.add_space(14.0);
        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::WatchComments);
        self.draw_comments(ui, &w);
    }

    fn handle_rich_text_action(&mut self, ctx: &egui::Context, action: RichTextAction) {
        match action {
            RichTextAction::Seek(secs) => {
                if let Some(mpv) = &self.mpv {
                    mpv.seek_abs(secs);
                    if self.playback.eof {
                        mpv.set_paused(false);
                    }
                    self.trigger_hud(HudIcon::SeekForward, format_duration(secs));
                }
            }
            RichTextAction::OpenUrl(url) => {
                if let Some(vid) = crate::innertube::extract_video_id(&url) {
                    self.open_video_id(&vid);
                } else {
                    ctx.open_url(egui::OpenUrl::new_tab(url));
                }
            }
            RichTextAction::SearchHashtag(tag) => {
                self.search_input = tag;
                self.submit_search();
            }
        }
    }

    fn draw_channel_row(&mut self, ui: &mut egui::Ui, w: &WatchData) {
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let (av_rect, av_resp) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::click());
            super::cards::paint_avatar_at(
                ui,
                av_rect,
                w.channel_avatar_url.as_deref(),
                &w.channel,
            );
            if av_resp.hovered() && w.channel_id.is_some() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if av_resp.clicked() {
                if let Some(cid) = w.channel_id.clone() {
                    self.open_channel(cid, w.channel.clone());
                }
            }

            ui.add_space(10.0);

            let sub_reserve = if w.channel_id.is_some() {
                if w.is_subscribed { 142.0 } else { 114.0 }
            } else {
                0.0
            };
            let name_max_w = (ui.available_width() - sub_reserve).clamp(64.0, 240.0);
            let raw_title_galley = ui.painter().layout_no_wrap(
                w.channel.clone(),
                theme::semibold(15.0),
                theme::text(),
            );
            let sub_galley = (!w.subscribers_text.is_empty()).then(|| {
                ui.painter().layout_no_wrap(
                    w.subscribers_text.clone(),
                    theme::regular(12.0),
                    theme::text_dim(),
                )
            });
            let natural_w = raw_title_galley
                .size()
                .x
                .max(sub_galley.as_ref().map_or(0.0, |g| g.size().x));
            let name_w = natural_w.min(name_max_w).max(40.0);
            let title_truncated = raw_title_galley.size().x > name_w + 0.5;
            let title_galley = if title_truncated {
                let mut s = w.channel.clone();
                while s.chars().count() > 2 {
                    s.pop();
                    let cand = format!("{}…", s.trim_end());
                    let g = ui.painter().layout_no_wrap(
                        cand,
                        theme::semibold(15.0),
                        theme::text(),
                    );
                    if g.size().x <= name_w {
                        s = g.text().to_owned();
                        break;
                    }
                }
                ui.painter()
                    .layout_no_wrap(s, theme::semibold(15.0), theme::text())
            } else {
                raw_title_galley
            };

            let (name_rect, mut name_resp) =
                ui.allocate_exact_size(Vec2::new(name_w, 40.0), Sense::click());
            if title_truncated {
                name_resp = name_resp.on_hover_text(&w.channel);
            }
            if name_resp.hovered() && w.channel_id.is_some() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if name_resp.clicked() {
                if let Some(cid) = w.channel_id.clone() {
                    self.open_channel(cid, w.channel.clone());
                }
            }
            let title_h = title_galley.size().y;
            let sub_h = sub_galley.as_ref().map_or(0.0, |g| g.size().y);
            let total_h = if sub_galley.is_some() {
                title_h + 1.0 + sub_h
            } else {
                title_h
            };
            let y0 = name_rect.center().y - total_h * 0.5;
            let text_painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(name_rect));
            text_painter.galley(pos2(name_rect.left(), y0), title_galley, theme::text());
            if let Some(sg) = sub_galley {
                text_painter.galley(
                    pos2(name_rect.left(), y0 + title_h + 1.0),
                    sg,
                    theme::text_dim(),
                );
            }

            if let Some(cid) = w.channel_id.clone() {
                ui.add_space(14.0);
                super::cards::draw_subscribe_bell_button(
                    ui,
                    cid,
                    w.is_subscribed,
                    &w.notifications,
                    &self.backend.tx,
                );
            }
        });
    }

    fn draw_actions_row(&mut self, ui: &mut egui::Ui, w: &WatchData, rtl: bool) {
        let layout = if rtl {
            Layout::right_to_left(Align::Center)
        } else {
            Layout::left_to_right(Align::Center)
        };
        ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), 42.0), layout, |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.spacing_mut().button_padding = Vec2::new(11.0, 5.0);
            let watch_url = format!("https://www.youtube.com/watch?v={}", w.id);
            let is_saved = self.saved.iter().any(|x| x.id == w.id);

            let draw_more_menu = |ui: &mut egui::Ui, app: &mut Self| {
                let (mrect, mresp) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
                let mhov = ui
                    .ctx()
                    .animate_bool_with_time(mresp.id, mresp.hovered(), 0.12);
                if mresp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let fill = theme::lerp_color(theme::chip(), theme::chip_hover(), mhov);
                ui.painter().circle_filled(mrect.center(), 17.0, fill);
                theme::draw_icon_centered(
                    ui.painter(),
                    mrect.center(),
                    icon::ELLIPSIS_VERTICAL,
                    15.0,
                    theme::text(),
                );
                egui::Popup::menu(&mresp).show(|ui| {
                    ui.set_width(248.0);
                    ui.set_max_width(248.0);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    if super::cards::draw_menu_action_row(
                        ui,
                        icon::LINK,
                        i18n::t("watch.actions.open_browser"),
                        false,
                    ) {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(&watch_url));
                        ui.close();
                    }
                    if super::cards::draw_menu_action_row(
                        ui,
                        icon::HEADPHONES,
                        i18n::t("watch.actions.download_audio"),
                        false,
                    ) {
                        app.start_download(w.id.clone(), w.title.clone(), true);
                        ui.close();
                    }
                    super::cards::draw_menu_divider(ui);
                    if super::cards::draw_menu_action_row(
                        ui,
                        if app.audio_only_mode {
                            icon::PLAY
                        } else {
                            icon::VOLUME_2
                        },
                        if app.audio_only_mode {
                            i18n::t("watch.actions.restore_video")
                        } else {
                            i18n::t("watch.actions.audio_only")
                        },
                        false,
                    ) {
                        app.toggle_audio_only_mode();
                        ui.close();
                    }
                    if super::cards::draw_menu_action_row(
                        ui,
                        icon::LIST_MUSIC,
                        i18n::t("watch.actions.show_transcript"),
                        false,
                    ) {
                        app.right_tab = RightTab::Transcript;
                        if app.transcript.is_empty() && !app.transcript_loading {
                            app.request_transcript(None);
                        }
                        ui.close();
                    }
                    if super::cards::draw_menu_action_row(
                        ui,
                        icon::DOWNLOAD,
                        i18n::t("watch.actions.snapshot"),
                        false,
                    ) {
                        app.save_video_snapshot_file();
                        ui.close();
                    }
                    super::cards::draw_menu_divider(ui);
                    if super::cards::draw_menu_action_row(
                        ui,
                        icon::HISTORY,
                        i18n::t("watch.actions.reload_stream_f5"),
                        false,
                    ) {
                        app.reload_active_stream();
                        ui.close();
                    }
                    if super::cards::draw_menu_action_row_ex(
                        ui,
                        Some(icon::SETTINGS),
                        i18n::t("watch.actions.stats_ctrl_i"),
                        app.show_stats_for_nerds,
                        true,
                        false,
                    ) {
                        app.show_stats_for_nerds = !app.show_stats_for_nerds;
                        ui.close();
                    }
                });
            };

            let draw_save_pill = |ui: &mut egui::Ui, app: &mut Self| {
                if super::cards::pill_button(
                    ui,
                    if is_saved { icon::CHECK } else { icon::LIST_PLUS },
                    if is_saved {
                        i18n::t("watch.actions.saved")
                    } else {
                        i18n::t("watch.actions.save")
                    },
                )
                .clicked()
                {
                    app.open_playlist_picker(VideoItem {
                        id: w.id.clone(),
                        title: w.title.clone(),
                        channel: w.channel.clone(),
                        channel_id: w.channel_id.clone(),
                        channel_avatar_url: w.channel_avatar_url.clone(),
                        views_text: w.views_text.clone(),
                        published_text: w.published_text.clone(),
                        duration_text: format_duration(w.duration_secs),
                        thumbnail_url: format!("https://i.ytimg.com/vi/{}/mqdefault.jpg", w.id),
                        is_live: w.is_live,
                        is_new: false,
                        is_members_only: w.is_members_only,
                        watched_percent: None,
                        resume_secs: None,
                        playlist_browse_id: None,
                        mix_playlist_id: None,
                        playlist_set_video_id: None,
                        ..Default::default()
                    });
                }
            };

            let draw_download_pill = |ui: &mut egui::Ui, app: &mut Self| {
                if super::cards::pill_button(ui, icon::DOWNLOAD, i18n::t("common.download"))
                    .on_hover_text(i18n::tf(
                        "watch.actions.download_mp4_tip",
                        &[("quality", app.preferred_quality.label())],
                    ))
                    .clicked()
                {
                    app.start_download(w.id.clone(), w.title.clone(), false);
                }
            };

            let draw_share_pill = |ui: &mut egui::Ui, app: &mut Self| {
                let share_lbl = i18n::t("common.share");
                let share_w = ui
                    .painter()
                    .layout_no_wrap(share_lbl.to_owned(), theme::medium(12.5), theme::text())
                    .size()
                    .x;
                let pill_w = (31.0 + share_w + 14.0).max(78.0);
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(pill_w, 34.0), Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                ui.painter().rect_filled(
                    rect,
                    17.0,
                    if resp.hovered() {
                        theme::chip_hover()
                    } else {
                        theme::chip()
                    },
                );
                theme::draw_share_icon(
                    ui.painter(),
                    pos2(rect.left() + 18.0, rect.center().y),
                    15.0,
                    theme::text(),
                );
                ui.painter().text(
                    pos2(rect.left() + 31.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    share_lbl,
                    theme::medium(12.5),
                    theme::text(),
                );
                if resp.on_hover_text(i18n::t("watch.actions.copy_url_tip")).clicked() {
                    ui.ctx().copy_text(watch_url.clone());
                    app.toast(i18n::t("watch.actions.link_copied"));
                }
            };

            let draw_like_dislike_pill = |ui: &mut egui::Ui, app: &mut Self| {
                let like_text = if w.likes_text.is_empty() {
                    if w.is_liked {
                        i18n::t("watch.actions.liked").to_owned()
                    } else {
                        i18n::t("watch.actions.like").to_owned()
                    }
                } else {
                    w.likes_text.clone()
                };
                let text_galley = ui.painter().layout_no_wrap(
                    like_text.clone(),
                    theme::medium(12.5),
                    theme::text(),
                );
                let like_w = (34.0 + text_galley.size().x + 12.0).max(68.0);
                let dislike_label = w.dislikes_text.as_deref().filter(|s| !s.is_empty());
                let dislike_galley = dislike_label.map(|t| {
                    ui.painter()
                        .layout_no_wrap(t.to_owned(), theme::medium(12.5), theme::text())
                });
                let dislike_w = match &dislike_galley {
                    Some(g) => (34.0 + g.size().x + 12.0).max(58.0),
                    None => 42.0,
                };
                let total_w = like_w + dislike_w;

                let (pill_rect, _) =
                    ui.allocate_exact_size(Vec2::new(total_w, 34.0), Sense::hover());
                let like_rect = Rect::from_min_max(
                    pill_rect.min,
                    pos2(pill_rect.left() + like_w, pill_rect.bottom()),
                );
                let dislike_rect = Rect::from_min_max(
                    pos2(pill_rect.left() + like_w, pill_rect.top()),
                    pill_rect.max,
                );

                let like_resp =
                    ui.interact(like_rect, ui.scope_id().with("yt_like_seg"), Sense::click());
                let dislike_resp = ui.interact(
                    dislike_rect,
                    ui.scope_id().with("yt_dislike_seg"),
                    Sense::click(),
                );
                if like_resp.hovered() || dislike_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }

                // Base pill background + individual hover segment highlights
                ui.painter().rect_filled(pill_rect, 17.0, theme::chip());
                if like_resp.hovered() || w.is_liked {
                    let col = if w.is_liked {
                        theme::yt_blue().gamma_multiply(0.22)
                    } else {
                        theme::chip_hover()
                    };
                    ui.painter().rect_filled(
                        like_rect,
                        CornerRadius {
                            nw: 17,
                            sw: 17,
                            ne: 0,
                            se: 0,
                        },
                        col,
                    );
                }
                if dislike_resp.hovered() || w.is_disliked {
                    let col = if w.is_disliked {
                        theme::YT_RED.gamma_multiply(0.22)
                    } else {
                        theme::chip_hover()
                    };
                    ui.painter().rect_filled(
                        dislike_rect,
                        CornerRadius {
                            nw: 0,
                            sw: 0,
                            ne: 17,
                            se: 17,
                        },
                        col,
                    );
                }

                // Vertical divider between Like and Dislike (matches YouTube!)
                ui.painter().line_segment(
                    [
                        pos2(like_rect.right(), pill_rect.top() + 7.0),
                        pos2(like_rect.right(), pill_rect.bottom() - 7.0),
                    ],
                    Stroke::new(1.0, Color32::from_white_alpha(36)),
                );

                let like_col = if w.is_liked { theme::yt_blue() } else { theme::text() };
                theme::draw_thumbs_up(
                    ui.painter(),
                    pos2(like_rect.left() + 20.0, like_rect.center().y),
                    16.0,
                    like_col,
                    w.is_liked,
                );
                ui.painter().text(
                    pos2(like_rect.left() + 34.0, like_rect.center().y),
                    Align2::LEFT_CENTER,
                    like_text,
                    theme::medium(12.5),
                    like_col,
                );

                let dislike_col = if w.is_disliked {
                    theme::YT_RED
                } else {
                    theme::text()
                };
                if let Some(d_txt) = dislike_label {
                    theme::draw_icon_centered(
                        ui.painter(),
                        pos2(dislike_rect.left() + 18.0, dislike_rect.center().y),
                        icon::THUMBS_DOWN,
                        15.0,
                        dislike_col,
                    );
                    ui.painter().text(
                        pos2(dislike_rect.left() + 31.0, dislike_rect.center().y),
                        Align2::LEFT_CENTER,
                        d_txt,
                        theme::medium(12.5),
                        dislike_col,
                    );
                } else {
                    theme::draw_icon_centered(
                        ui.painter(),
                        dislike_rect.center(),
                        icon::THUMBS_DOWN,
                        15.0,
                        dislike_col,
                    );
                }

                if like_resp.clicked() {
                    let _ = app.backend.tx.send(Request::SetLike {
                        video_id: w.id.clone(),
                        like: !w.is_liked,
                    });
                }
                if dislike_resp.on_hover_text(i18n::t("watch.actions.dislike_tip")).clicked() {
                    let _ = app.backend.tx.send(Request::SetDislike {
                        video_id: w.id.clone(),
                        dislike: !w.is_disliked,
                    });
                }
            };

            if rtl {
                draw_more_menu(ui, self);
                draw_save_pill(ui, self);
                draw_download_pill(ui, self);
                draw_share_pill(ui, self);
                draw_like_dislike_pill(ui, self);
            } else {
                draw_like_dislike_pill(ui, self);
                draw_share_pill(ui, self);
                draw_download_pill(ui, self);
                draw_save_pill(ui, self);
                draw_more_menu(ui, self);
            }
        });
    }
}

#[cfg(test)]
mod watch_timestamp_tests {
    use super::panels::{RichTextAction, collapse_typed_emotes_to_pua, expand_pua_draft_for_send, extract_rich_spans, extract_timestamp_spans};
    use super::player::find_jump_ahead_target;
    use super::popovers::{dedup_quality_tiers, segments_to_secs, step_timer_segment};

    #[test]
    fn extracts_valid_timestamps_and_ignores_invalid_tokens() {
        let txt = "0:15 intro (3:45) and 1:02:30-1:05:00, skip 12:75, 1:2, abc1:23, 1:2:3:4.";
        let spans = extract_timestamp_spans(txt, None);
        let got: Vec<(&str, f64)> = spans
            .iter()
            .map(|&(s, e, sec)| (&txt[s..e], sec))
            .collect();
        assert_eq!(
            got,
            vec![
                ("0:15", 15.0),
                ("3:45", 225.0),
                ("1:02:30", 3750.0),
                ("1:05:00", 3900.0),
            ]
        );
    }

    #[test]
    fn filters_timestamps_beyond_video_duration() {
        let txt = "0:30 early, 15:00 way past end";
        let spans = extract_timestamp_spans(txt, Some(300.0));
        assert_eq!(spans.len(), 1);
        assert_eq!(&txt[spans[0].0..spans[0].1], "0:30");
    }

    #[test]
    fn steps_and_wraps_sleep_timer_segments() {
        assert_eq!(step_timer_segment(0, -1, 59), 59);
        assert_eq!(step_timer_segment(59, 1, 59), 0);
        assert_eq!(step_timer_segment(23, 2, 23), 1);
        assert_eq!(step_timer_segment(1, -3, 23), 22);
        assert_eq!(segments_to_secs(1, 10, 5), 4205);
    }

    #[test]
    fn jump_ahead_finds_next_heatmap_peak_and_sponsor_skip() {
        let hm = vec![
            (0.0, 10.0, 0.2),
            (10.0, 25.0, 0.3),
            (25.0, 30.0, 0.72),
            (30.0, 35.0, 0.95),
            (35.0, 60.0, 0.45),
            (60.0, 90.0, 0.20),
        ];
        let hit = find_jump_ahead_target(5.0, 120.0, &hm, &[]);
        assert!(hit.is_some());
        let (target, _) = hit.unwrap();
        assert!((target - 30.0).abs() < 0.01);

        // Already at the peak -> should not immediately re-target the same peak
        assert!(find_jump_ahead_target(30.0, 120.0, &hm, &[]).is_none());

        // SponsorBlock segment takes priority
        let segs = vec![crate::model::SponsorSegment {
            start: 10.0,
            end: 22.0,
            category: crate::model::SponsorCategory::Sponsor,
            video_duration: 120.0,
            is_poi: false,
        }];
        let sb_hit = find_jump_ahead_target(12.0, 120.0, &hm, &segs).unwrap();
        assert!((sb_hit.0 - 22.0).abs() < 0.01);
    }

    #[test]
    fn dedup_quality_tiers_orders_4k_down_to_144p() {
        let mk = |h: u32, fps: u32, mime: &str, br: u64| crate::model::VideoFormat {
            itag: 0,
            url: String::new(),
            mime: mime.to_owned(),
            width: h * 16 / 9,
            height: h,
            fps,
            bitrate: br,
            content_length: 0,
            has_audio: false,
        };
        let fmts = vec![
            mk(1080, 30, "video/mp4; codecs=\"avc1.640028\"", 2_000_000),
            mk(1080, 30, "video/mp4; codecs=\"av01.0.08M.08\"", 3_500_000),
            mk(2160, 60, "video/webm; codecs=\"vp9\"", 18_000_000),
            mk(144, 30, "video/mp4; codecs=\"avc1.4d400c\"", 200_000),
            mk(720, 60, "video/mp4; codecs=\"avc1.640020\"", 4_000_000),
        ];
        let tiers = dedup_quality_tiers(&fmts);
        let classes: Vec<u32> = tiers.iter().map(|t| t.1).collect();
        assert_eq!(classes, vec![2160, 1080, 720, 144]);
        // Picked higher-bitrate AV1 over H.264 for 1080p30
        assert_eq!(tiers[1].0, 1);
    }

    #[test]
    fn live_chat_pua_emotes_collapse_count_and_expand_cleanly() {
        let emotes = vec![
            crate::model::LiveChatEmote {
                emoji_id: "UC_1/face".to_owned(),
                shortcut: ":face-fuchsia-tongue-out:".to_owned(),
                url: Some("https://yt3.ggpht.com/face.png".to_owned()),
                category: crate::model::LiveChatEmoteCategory::YouTube,
                is_locked: false,
                search_terms: Vec::new(),
            },
            crate::model::LiveChatEmote {
                emoji_id: "UC_1/heart".to_owned(),
                shortcut: ":eyes-pink-heart-shape:".to_owned(),
                url: Some("https://yt3.ggpht.com/heart.png".to_owned()),
                category: crate::model::LiveChatEmoteCategory::YouTube,
                is_locked: false,
                search_terms: Vec::new(),
            },
        ];
        let mut draft = "halo :face-fuchsia-tongue-out::eyes-pink-heart-shape:!".to_owned();
        assert!(collapse_typed_emotes_to_pua(&mut draft, &emotes));
        // "halo " (5) + 2 inline emotes (2) + "!" (1) = 8 chars instead of 54!
        assert_eq!(draft.chars().count(), 8);
        assert_eq!(
            expand_pua_draft_for_send(&draft, &emotes),
            "halo :face-fuchsia-tongue-out::eyes-pink-heart-shape:!"
        );
    }

    #[test]
    fn extracts_urls_hashtags_and_timestamps_without_overlap() {
        let desc = "Saweria: https://saweria.co/heyoberry.\nJoin Discord: (https://discord.gg/uJcPTbXn7H)\nEps #172 at 1:23 #petitplanet https://example.com/a#frag";
        let spans = extract_rich_spans(desc, Some(600.0));
        assert_eq!(
            spans
                .iter()
                .map(|(_, _, a)| a.clone())
                .collect::<Vec<_>>(),
            vec![
                RichTextAction::OpenUrl("https://saweria.co/heyoberry".into()),
                RichTextAction::OpenUrl("https://discord.gg/uJcPTbXn7H".into()),
                RichTextAction::Seek(83.0),
                RichTextAction::SearchHashtag("#petitplanet".into()),
                RichTextAction::OpenUrl("https://example.com/a#frag".into()),
            ]
        );
    }
}
