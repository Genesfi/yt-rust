use egui::{
    Align, Color32, CursorIcon, Frame, Layout, Margin, Rect, RichText, ScrollArea,
    Sense, Stroke, Vec2, pos2,
};

use crate::backend::Request;
use crate::i18n;
use crate::model::{
    AmbientMode, HwdecMode, PoTokenMode, PreferredQuality, ShortsFeedMode, SponsorAction,
    SponsorCategory, WindowMaterial,
};
use crate::theme::{self, icon};
use crate::ytdlp;
use crate::ui::{SettingsTab, TabGlow, YtApp};

impl YtApp {
    pub(in crate::ui) fn draw_settings_page(&mut self, ui: &mut egui::Ui) {
        let total_w = ui.available_width();
        let wide = total_w >= 740.0;

        if wide {
            let rail_w = (total_w * 0.24).clamp(204.0, 248.0);
            let total_h = ui.available_height();
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(rail_w, total_h),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        Frame::new()
                            .fill(theme::card_fill())
                            .stroke(Stroke::new(1.0, theme::card_stroke()))
                            .corner_radius(14)
                            .inner_margin(Margin::symmetric(12, 14))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                self.draw_settings_nav(ui, true);
                            });
                    },
                );
                ui.add_space(18.0);
                let avail_content_w = (ui.available_width() - 4.0).max(300.0);
                let max_body_w = (avail_content_w - 14.0).clamp(280.0, 920.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(avail_content_w, total_h),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ScrollArea::vertical()
                            .id_salt("settings_content_scroll")
                            .wheel_scroll_multiplier(Vec2::new(1.0, 2.2))
                            .show(ui, |ui| {
                                ui.set_width(max_body_w);
                                self.draw_settings_groups(ui);
                                ui.add_space(12.0);
                            });
                    },
                );
            });
        } else {
            self.draw_settings_nav(ui, false);
            ui.add_space(10.0);
            let body_w = (ui.available_width() - 16.0).max(240.0);
            ScrollArea::vertical()
                .id_salt("settings_content_scroll_narrow")
                .wheel_scroll_multiplier(Vec2::new(1.0, 2.2))
                .show(ui, |ui| {
                    ui.set_width(body_w);
                    self.draw_settings_groups(ui);
                    ui.add_space(24.0);
                });
        }
    }

    fn draw_settings_nav(&mut self, ui: &mut egui::Ui, vertical: bool) {
        ui.label(
            RichText::new(i18n::t("settings.title"))
                .font(theme::bold(if vertical { 22.0 } else { 24.0 }))
                .color(theme::text()),
        );
        ui.add_space(10.0);

        // Search input pill
        let search_h = 34.0;
        let search_w = if vertical {
            ui.available_width()
        } else {
            ui.available_width().min(420.0)
        };
        let (srect, sresp) = ui.allocate_exact_size(Vec2::new(search_w, search_h), Sense::click());
        let search_fill = if theme::is_translucent() {
            Color32::from_rgba_unmultiplied(255, 255, 255, 16)
        } else {
            Color32::from_rgb(20, 20, 23)
        };
        ui.painter()
            .rect_filled(srect, search_h * 0.5, search_fill);
        ui.painter().rect_stroke(
            srect,
            search_h * 0.5,
            Stroke::new(1.0, theme::card_stroke()),
            egui::StrokeKind::Inside,
        );
        theme::draw_icon_centered(
            ui.painter(),
            pos2(srect.left() + 16.0, srect.center().y),
            icon::SEARCH,
            13.5,
            theme::text_dim(),
        );
        let clearable = !self.settings_query.is_empty();
        let inner = Rect::from_min_max(
            pos2(srect.left() + 32.0, srect.center().y - 10.0),
            pos2(
                srect.right() - if clearable { 30.0 } else { 12.0 },
                srect.center().y + 10.0,
            ),
        );
        let mut input_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::left_to_right(Align::Center)),
        );
        let edit = input_ui.add_sized(
            inner.size(),
            egui::TextEdit::singleline(&mut self.settings_query)
                .hint_text(
                    RichText::new(i18n::t("settings.search_placeholder"))
                        .font(theme::regular(12.5))
                        .color(theme::text_faint()),
                )
                .font(theme::regular(12.5))
                .frame(Frame::NONE)
                .align(egui::Align2::LEFT_CENTER)
                .desired_width(inner.width()),
        );
        if clearable {
            let x_rect = Rect::from_center_size(
                pos2(srect.right() - 16.0, srect.center().y),
                Vec2::splat(22.0),
            );
            let x_resp = ui
                .interact(x_rect, egui::Id::unique("settings_search_clear"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            if x_resp.hovered() {
                ui.painter().circle_filled(
                    x_rect.center(),
                    10.0,
                    Color32::from_white_alpha(20),
                );
            }
            theme::draw_icon_centered(
                ui.painter(),
                x_rect.center(),
                icon::X,
                12.5,
                theme::text_dim(),
            );
            if x_resp.clicked() {
                self.settings_query.clear();
                edit.request_focus();
            }
        }
        if sresp.clicked() {
            edit.request_focus();
        }
        if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.settings_query.clear();
        }

        // Per-group vs all-groups search toggle
        if !self.settings_query.trim().is_empty() {
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                for (in_group, lbl) in [
                    (false, i18n::t("settings.search_all_groups")),
                    (true, self.settings_tab.label()),
                ] {
                    let active = self.settings_search_in_group == in_group;
                    let fill = if active {
                        theme::yt_blue().gamma_multiply(0.24)
                    } else if theme::is_translucent() {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 14)
                    } else {
                        theme::chip()
                    };
                    let col = if active { theme::text() } else { theme::text_dim() };
                    let btn = egui::Button::new(
                        RichText::new(lbl).font(theme::medium(11.5)).color(col),
                    )
                    .fill(fill)
                    .stroke(Stroke::new(
                        1.0,
                        if active {
                            theme::yt_blue().gamma_multiply(0.65)
                        } else {
                            theme::card_stroke()
                        },
                    ))
                    .corner_radius(12);
                    if ui.add(btn).clicked() {
                        self.settings_search_in_group = in_group;
                    }
                }
            });
        }

        ui.add_space(10.0);
        let filtering = !self.settings_query.trim().is_empty();
        if vertical {
            ui.spacing_mut().item_spacing.y = 3.0;
            for tab in SettingsTab::ALL {
                let selected = (!filtering || self.settings_search_in_group) && self.settings_tab == tab;
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 38.0), Sense::click());
                let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                let hover_t = ui.ctx().animate_bool_with_time(
                    egui::Id::unique(("settings_nav_h", tab as usize)),
                    resp.hovered(),
                    0.14,
                );
                let sel_t = ui.ctx().animate_bool_with_time(
                    egui::Id::unique(("settings_nav_s", tab as usize)),
                    selected,
                    0.16,
                );
                if hover_t + sel_t > 0.01 {
                    let bg = if sel_t > 0.05 {
                        Color32::from_rgba_unmultiplied(
                            62,
                            166,
                            255,
                            (28.0 * sel_t + 10.0 * hover_t).round() as u8,
                        )
                    } else {
                        Color32::from_white_alpha((16.0 * hover_t).round() as u8)
                    };
                    ui.painter().rect_filled(rect, 9.0, bg);
                }
                if sel_t > 0.05 {
                    let accent = Rect::from_min_size(
                        pos2(rect.left() + 3.0, rect.center().y - 9.0 * sel_t),
                        Vec2::new(3.0, 18.0 * sel_t),
                    );
                    ui.painter().rect_filled(accent, 1.5, theme::yt_blue());
                }
                let ico_col = if selected {
                    theme::yt_blue()
                } else if resp.hovered() {
                    theme::text()
                } else {
                    theme::text_dim()
                };
                theme::draw_icon_centered(
                    ui.painter(),
                    pos2(rect.left() + 21.0, rect.center().y),
                    settings_tab_icon(tab),
                    15.0,
                    ico_col,
                );
                let text_col = if selected || resp.hovered() {
                    theme::text()
                } else {
                    theme::text_dim()
                };
                ui.painter().text(
                    pos2(rect.left() + 38.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    tab.label(),
                    if selected {
                        theme::semibold(13.0)
                    } else {
                        theme::medium(13.0)
                    },
                    text_col,
                );
                if resp.clicked() {
                    self.settings_tab = tab;
                    if filtering && !self.settings_search_in_group {
                        self.settings_query.clear();
                    }
                }
            }
        } else {
            #[derive(Clone, Copy, Default)]
            struct SettingsNavScrollState {
                scroll_x: f32,
                target_x: f32,
                dragging: bool,
                drag_dist: f32,
                max_scroll: f32,
            }

            let pan_id = ui.make_persistent_id("settings_nav_chips_pan");
            let mut state = ui
                .ctx()
                .data(|d| d.get_temp::<SettingsNavScrollState>(pan_id))
                .unwrap_or_default();

            let diff = state.target_x - state.scroll_x;
            if diff.abs() > 0.5 && !state.dragging {
                let dt = ui.input(|i| i.stable_dt).clamp(0.001, 0.05);
                let alpha = 1.0 - (-16.0 * dt).exp();
                state.scroll_x += diff * alpha;
                ui.ctx().request_repaint();
            } else if !state.dragging {
                state.scroll_x = state.target_x;
            }

            let drag_blocked = state.drag_dist >= 5.0;
            let overflows = state.max_scroll > 1.0;
            let can_left = state.scroll_x > 1.0;
            let can_right = state.scroll_x < state.max_scroll - 1.0;

            let draw_nav_arrow = |ui: &mut egui::Ui, ico: char, enabled: bool, tip: &str| -> bool {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(26.0, 34.0), Sense::click());
                let hover_t = if enabled {
                    ui.ctx()
                        .animate_bool_with_time(resp.id, resp.hovered(), 0.12)
                } else {
                    0.0
                };
                if enabled && resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if hover_t > 0.01 {
                    ui.painter().circle_filled(
                        rect.center(),
                        13.0,
                        Color32::from_white_alpha((24.0 * hover_t) as u8),
                    );
                }
                let col = if enabled {
                    if resp.hovered() {
                        theme::text()
                    } else {
                        theme::text_dim()
                    }
                } else {
                    theme::text_faint().gamma_multiply(0.55)
                };
                theme::draw_icon_centered(ui.painter(), rect.center(), ico, 14.0, col);
                if enabled {
                    resp.on_hover_text(tip).clicked()
                } else {
                    false
                }
            };

            let mut step_left = false;
            let mut step_right = false;

            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), 34.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if overflows {
                        step_left = draw_nav_arrow(ui, icon::CHEVRON_LEFT, can_left, "Scroll left");
                    }
                    let right_reserve = if overflows { 30.0 } else { 0.0 };
                    let avail_bar_w = (ui.available_width() - right_reserve).max(120.0);
                    let bar_out = ui.allocate_ui_with_layout(
                        Vec2::new(avail_bar_w, 34.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            let bar_clip = ui.clip_rect().intersect(ui.max_rect());
                            ui.set_clip_rect(bar_clip);
                            ScrollArea::horizontal()
                                .id_salt("settings_nav_chips_scroll")
                                .horizontal_scroll_offset(state.scroll_x)
                                .scroll_bar_visibility(
                                    egui::scroll_area::ScrollBarVisibility::AlwaysHidden,
                                )
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    for tab in SettingsTab::ALL {
                                        let selected = (!filtering
                                            || self.settings_search_in_group)
                                            && self.settings_tab == tab;
                                        let fill = if selected {
                                            theme::yt_blue().gamma_multiply(0.22)
                                        } else if theme::is_translucent() {
                                            Color32::from_rgba_unmultiplied(255, 255, 255, 14)
                                        } else {
                                            theme::chip()
                                        };
                                        let lbl = format!(
                                            "{}  {}",
                                            settings_tab_icon(tab),
                                            tab.label()
                                        );
                                        let btn = egui::Button::new(
                                            RichText::new(lbl)
                                                .font(if selected {
                                                    theme::semibold(12.0)
                                                } else {
                                                    theme::medium(12.0)
                                                })
                                                .color(if selected {
                                                    theme::text()
                                                } else {
                                                    theme::text_dim()
                                                }),
                                        )
                                        .fill(fill)
                                        .stroke(Stroke::new(
                                            1.0,
                                            if selected {
                                                theme::yt_blue().gamma_multiply(0.65)
                                            } else {
                                                theme::card_stroke()
                                            },
                                        ))
                                        .corner_radius(15)
                                        .min_size(Vec2::new(0.0, 30.0));
                                        let resp = ui.add(btn);
                                        if resp.hovered() && !drag_blocked {
                                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                        }
                                        if resp.clicked() && !drag_blocked {
                                            self.settings_tab = tab;
                                            if filtering && !self.settings_search_in_group {
                                                self.settings_query.clear();
                                            }
                                        }
                                    }
                                })
                        },
                    );
                    if overflows {
                        step_right = draw_nav_arrow(
                            ui,
                            icon::CHEVRON_RIGHT,
                            can_right,
                            "Scroll right (or drag)",
                        );
                    }

                    let scroll_out = bar_out.inner;
                    let bar_rect = bar_out.response.rect;
                    let max_scroll =
                        (scroll_out.content_size.x - scroll_out.inner_rect.width()).max(0.0);
                    if (max_scroll > 1.0) != overflows {
                        ui.ctx().request_repaint();
                    }
                    state.max_scroll = max_scroll;
                    state.scroll_x = state.scroll_x.clamp(0.0, max_scroll);
                    state.target_x = state.target_x.clamp(0.0, max_scroll);

                    if step_left {
                        state.target_x = (state.target_x - 180.0).clamp(0.0, max_scroll);
                        ui.ctx().request_repaint();
                    }
                    if step_right {
                        state.target_x = (state.target_x + 180.0).clamp(0.0, max_scroll);
                        ui.ctx().request_repaint();
                    }

                    let hovered_bar = ui.rect_contains_pointer(bar_rect);
                    let (primary_down, primary_pressed, secondary_down, delta_x, wheel_x, wheel_y) =
                        ui.ctx().input(|i| {
                            (
                                i.pointer.primary_down(),
                                i.pointer.primary_pressed(),
                                i.pointer.secondary_down(),
                                i.pointer.delta().x,
                                i.smooth_scroll_delta.x,
                                i.smooth_scroll_delta.y,
                            )
                        });
                    if hovered_bar && primary_pressed {
                        state.dragging = true;
                        state.drag_dist = 0.0;
                    }
                    if state.dragging && primary_down {
                        state.drag_dist += delta_x.abs();
                        let cur = (state.scroll_x - delta_x).clamp(0.0, max_scroll);
                        state.scroll_x = cur;
                        state.target_x = cur;
                        if state.drag_dist >= 5.0 {
                            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                        }
                        if delta_x.abs() > 0.1 {
                            ui.ctx().request_repaint();
                        }
                    } else if !primary_down {
                        state.dragging = false;
                        state.drag_dist = 0.0;
                    }
                    if hovered_bar {
                        if secondary_down && delta_x.abs() > 0.1 {
                            let cur = (state.scroll_x - delta_x).clamp(0.0, max_scroll);
                            state.scroll_x = cur;
                            state.target_x = cur;
                            ui.ctx().request_repaint();
                        }
                        let wheel = if wheel_x.abs() > 0.1 {
                            wheel_x
                        } else {
                            wheel_y
                        };
                        if wheel.abs() > 0.1 {
                            state.target_x = (state.target_x - wheel * 1.4).clamp(0.0, max_scroll);
                            ui.ctx().request_repaint();
                        }
                    }
                },
            );

            ui.ctx().data_mut(|d| d.insert_temp(pan_id, state));
        }
    }

    fn draw_settings_groups(&mut self, ui: &mut egui::Ui) {
        let raw_query = self.settings_query.trim().to_lowercase();
        let words: Vec<String> = raw_query
            .split_whitespace()
            .filter(|w| !w.is_empty())
            .map(str::to_owned)
            .collect();
        let filtering = !words.is_empty();

        let tabs_to_render: Vec<SettingsTab> = if !filtering || self.settings_search_in_group {
            vec![self.settings_tab]
        } else {
            SettingsTab::ALL.to_vec()
        };

        let mut shown_groups = 0usize;
        for tab in tabs_to_render {
            let group_name = tab.label();
            let rendered = match tab {
                SettingsTab::General => self.draw_settings_general_group(ui, group_name, &words),
                SettingsTab::Account => self.draw_settings_account_group(ui, group_name, &words),
                SettingsTab::Playback => self.draw_settings_playback_group(ui, group_name, &words),
                SettingsTab::Ai => self.draw_settings_ai_group(ui, group_name, &words),
                SettingsTab::Appearance => self.draw_settings_appearance_group(ui, group_name, &words),
                SettingsTab::Engine => self.draw_settings_engine_group(ui, group_name, &words),
                SettingsTab::Connections => self.draw_settings_connections_group(ui, group_name, &words),
                SettingsTab::Privacy => self.draw_settings_privacy_group(ui, group_name, &words),
                SettingsTab::Data => self.draw_settings_data_group(ui, group_name, &words),
                SettingsTab::Shortcuts => self.draw_settings_shortcuts_group(ui, group_name, &words),
                SettingsTab::Diagnostics => self.draw_settings_diagnostics_group(ui, group_name, &words),
                SettingsTab::About => self.draw_settings_about_group(ui, group_name, &words),
            };
            if rendered {
                shown_groups += 1;
                if filtering && !self.settings_search_in_group {
                    ui.add_space(18.0);
                }
            }
        }

        if filtering && shown_groups == 0 {
            settings_group_frame(ui, i18n::t("settings.no_matches_title"), None, |ui| {
                ui.horizontal(|ui| {
                    let msg = if self.settings_search_in_group {
                        i18n::tf(
                            "settings.no_matches_body_in_group",
                            &[
                                ("query", self.settings_query.trim()),
                                ("group", self.settings_tab.label()),
                            ],
                        )
                    } else {
                        i18n::tf(
                            "settings.no_matches_body",
                            &[("query", self.settings_query.trim())],
                        )
                    };
                    ui.label(
                        RichText::new(msg)
                            .font(theme::regular(13.0))
                            .color(theme::text_dim()),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if settings_pill_btn(ui, i18n::t("settings.clear_search"), Some(icon::X)).clicked() {
                            self.settings_query.clear();
                        }
                    });
                });
            });
        }
    }

    #[cfg(windows)]
    fn draw_link_settings(&mut self, ui: &mut egui::Ui) {
        let links = self
            .link_integration
            .get_or_insert_with(crate::links::Integration::load);
        if links
            .last_checked_at
            .is_none_or(|t| t.elapsed() >= std::time::Duration::from_secs(1))
        {
            links.refresh_status();
        }
        let fully_active = links.registered && links.http_active && links.https_active;
        if links.registered && !fully_active {
            // Poll gently while user switches HTTP/HTTPS inside Windows Settings.
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs(1));
        }

        let green = Color32::from_rgb(63, 185, 80);
        let amber = Color32::from_rgb(210, 153, 34);
        let muted = theme::text_dim();

        let (badge_label, badge_color) = if fully_active {
            (i18n::t("settings.general.links_status_active"), green)
        } else if links.registered {
            (i18n::t("settings.general.links_status_pending"), amber)
        } else {
            (i18n::t("settings.general.links_status_off"), muted)
        };

        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(i18n::t("settings.general.links_title")).strong());
            Frame::new()
                .fill(badge_color.gamma_multiply(0.16))
                .stroke(Stroke::new(1.0, badge_color.gamma_multiply(0.45)))
                .corner_radius(10)
                .inner_margin(Margin::symmetric(8, 2))
                .show(ui, |ui| {
                    ui.label(RichText::new(badge_label).size(11.0).strong().color(badge_color));
                });
        });
        ui.add_space(2.0);
        ui.label(RichText::new(i18n::t("settings.general.links_desc")).color(theme::text_dim()));
        ui.add_space(8.0);

        let mut prefs_changed = false;
        if let Some((_, label)) = links
            .choices
            .iter()
            .find(|(key, _)| key == &links.selected)
            .cloned()
        {
            let prev_browser = links.selected.clone();
            settings_row(ui, i18n::t("settings.general.links_browser"), None, |ui| {
                settings_dropdown_str(
                    ui,
                    "link_browser",
                    190.0,
                    &mut links.selected,
                    &label,
                    &links.choices,
                );
            });
            if links.selected != prev_browser {
                prefs_changed = true;
            }
            let prev_tab = links.new_tab;
            settings_row(ui, i18n::t("settings.general.links_tab"), None, |ui| {
                settings_toggle(ui, &mut links.new_tab, "link_tab");
            });
            if links.new_tab != prev_tab {
                prefs_changed = true;
            }
        } else {
            ui.label(i18n::t("settings.general.links_missing"));
        }

        let mut notice = None;
        if prefs_changed && links.registered && links.save_prefs().is_err() {
            notice = Some("settings.general.links_error");
        }

        // Compact 3-step visual setup guide for non-technical users.
        ui.add_space(6.0);
        Frame::new()
            .fill(theme::chip())
            .stroke(Stroke::new(1.0, theme::card_stroke()))
            .corner_radius(10)
            .inner_margin(Margin::symmetric(12, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let step_row = |ui: &mut egui::Ui, num: &str, text: &str, done: bool| {
                    ui.horizontal_wrapped(|ui| {
                        let (mark, col) = if done { ("✓", green) } else { (num, theme::text_dim()) };
                        ui.label(RichText::new(mark).strong().color(col));
                        ui.label(
                            RichText::new(text)
                                .size(12.0)
                                .color(if done { theme::text_dim() } else { theme::text() }),
                        );
                    });
                };
                step_row(
                    ui,
                    "1.",
                    i18n::t("settings.general.links_step_1"),
                    !links.selected.is_empty(),
                );
                ui.add_space(3.0);
                step_row(
                    ui,
                    "2.",
                    i18n::t("settings.general.links_step_2"),
                    links.registered,
                );
                ui.add_space(3.0);
                step_row(
                    ui,
                    "3.",
                    i18n::t("settings.general.links_step_3"),
                    fully_active,
                );
                if links.registered {
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        for (name, active) in [
                            ("HTTP", links.http_active),
                            ("HTTPS", links.https_active),
                        ] {
                            let (sym, col) = if active { ("✓", green) } else { ("!", amber) };
                            Frame::new()
                                .fill(col.gamma_multiply(0.14))
                                .stroke(Stroke::new(1.0, col.gamma_multiply(0.4)))
                                .corner_radius(8)
                                .inner_margin(Margin::symmetric(7, 2))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(format!("{sym} {name}"))
                                            .size(11.0)
                                            .strong()
                                            .color(col),
                                    );
                                });
                        }
                    });
                }
            });

        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            let action = if fully_active {
                "settings.general.links_open_defaults"
            } else if links.registered {
                "settings.general.links_finish"
            } else {
                "settings.general.links_register"
            };
            if !links.selected.is_empty() && settings_pill_btn(ui, i18n::t(action), None).clicked() {
                if links.register().is_ok() {
                    open_path_in_os(std::path::Path::new(crate::links::DEFAULT_APPS_URI));
                } else {
                    notice = Some("settings.general.links_error");
                }
            }
            if links.registered {
                if settings_pill_btn(ui, i18n::t("settings.general.links_bookmark"), None).clicked() {
                    ui.ctx().copy_text(crate::links::BOOKMARKLET.to_owned());
                    notice = Some("settings.general.links_copied");
                }
                if settings_pill_btn(ui, i18n::t("settings.general.links_remove"), None).clicked() {
                    notice = Some(match links.unregister() {
                        Ok(true) => "settings.general.links_removed",
                        Ok(false) => {
                            open_path_in_os(std::path::Path::new(crate::links::DEFAULT_APPS_URI));
                            "settings.general.links_restore"
                        }
                        Err(_) => "settings.general.links_error",
                    });
                }
            }
        });
        if links.registered {
            ui.add_space(4.0);
            ui.label(
                RichText::new(i18n::t("settings.general.links_warning"))
                    .size(11.5)
                    .color(theme::text_dim()),
            );
        }
        if let Some(key) = notice {
            self.toast(i18n::t(key));
        }
    }

    fn draw_settings_general_group(
        &mut self,
        ui: &mut egui::Ui,
        group: &str,
        words: &[String],
    ) -> bool {
        let m_lang = settings_match_keys(
            words,
            group,
            &[
                "settings.general.language",
                "settings.general.language_desc",
                "settings.general.language_open_folder",
                "settings.general.language_help_translate",
            ],
            "Language bahasa indonesia english locale translation",
        );
        let m_loc = settings_match_keys(
            words,
            group,
            &[
                "settings.general.location",
                "settings.general.location_desc",
            ],
            "Location region country negara lokasi youtube gl trending",
        );
        let m_aot = settings_match_keys(
            words,
            group,
            &[
                "settings.general.always_on_top",
                "settings.general.always_on_top_desc",
            ],
            "Always on Top window pin",
        );
        let m_close_tray = settings_match_keys(
            words,
            group,
            &[
                "settings.general.close_to_tray",
                "settings.general.close_to_tray_desc",
            ],
            "Close button system tray",
        );
        let m_min_tray = settings_match_keys(
            words,
            group,
            &[
                "settings.general.minimize_to_tray",
                "settings.general.minimize_to_tray_desc",
            ],
            "Minimize button system tray",
        );

        let m_links = cfg!(windows) && settings_match_keys(
            words, group,
            &["settings.general.links_title", "settings.general.links_desc"],
            "Windows browser link protocol handler bookmarklet tautan",
        );
        if !m_lang && !m_loc && !m_aot && !m_close_tray && !m_min_tray && !m_links {
            return false;
        }

        let mut reset_clicked = false;
        settings_group_frame_ex(
            ui,
            group,
            None,
            Some(i18n::t("common.reset_defaults")),
            &mut reset_clicked,
            |ui| {
                let mut count = 0usize;
                if m_lang {
                    count += 1;
                    let locales = i18n::available_locales();
                    let sys_lang = i18n::system_resolved_locale_name();
                    let auto_label = i18n::tf("settings.general.language_auto", &[("lang", &sys_lang)]);
                    let mut items: Vec<(String, String, Option<String>)> =
                        Vec::with_capacity(locales.len() + 1);
                    items.push(("auto".to_owned(), auto_label.clone(), None));
                    for loc in &locales {
                        let credit = i18n::community_translators_label(loc).map(|names| {
                            i18n::tf(
                                "settings.general.language_translators",
                                &[("translators", &names)],
                            )
                        });
                        items.push((loc.code.clone(), i18n::locale_display_label(loc), credit));
                    }

                    let current_label = if self.language.eq_ignore_ascii_case("auto") {
                        auto_label
                    } else {
                        locales
                            .iter()
                            .find(|l| l.code.eq_ignore_ascii_case(&self.language))
                            .map(i18n::locale_display_label)
                            .unwrap_or_else(|| self.language.clone())
                    };

                    let prev_lang = self.language.clone();
                    settings_row(
                        ui,
                        i18n::t("settings.general.language"),
                        Some(i18n::t("settings.general.language_desc")),
                        |ui| {
                            settings_dropdown_subtitles(
                                ui,
                                "settings_language",
                                268.0,
                                &mut self.language,
                                &current_label,
                                &items,
                            );
                        },
                    );
                    if self.language != prev_lang {
                        i18n::set_locale(&self.language);
                        let active = i18n::active_locale_info();
                        self.toast(i18n::tf(
                            "settings.general.language_switched",
                            &[("lang", &active.native_name)],
                        ));
                    }

                    let active_info = i18n::active_locale_info();
                    if !active_info.translators.is_empty() && active_info.code != "en" {
                        ui.add_space(4.0);
                        let translators = active_info.translators.join(", ");
                        ui.label(
                            RichText::new(i18n::tf(
                                "settings.general.language_translators",
                                &[("translators", &translators)],
                            ))
                            .font(theme::regular(11.5))
                            .color(theme::text_faint()),
                        );
                    }

                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                        if settings_pill_btn(
                            ui,
                            i18n::t("settings.general.language_open_folder"),
                            Some(icon::FOLDER_OPEN),
                        )
                        .clicked()
                        {
                            let dir = i18n::custom_locales_dir()
                                .unwrap_or_else(|| self.backend.data_dir.join("locales"));
                            let _ = std::fs::create_dir_all(&dir);
                            open_path_in_os(&dir);
                        }
                        if settings_pill_btn(
                            ui,
                            i18n::t("settings.general.language_reload"),
                            Some(icon::RADIO),
                        )
                        .clicked()
                        {
                            let count = i18n::reload();
                            self.toast(i18n::tf(
                                "settings.general.language_reloaded",
                                &[("count", &count.to_string())],
                            ));
                        }
                        if settings_pill_btn(
                            ui,
                            i18n::t("settings.general.language_help_translate"),
                            Some(icon::LINK),
                        )
                        .clicked()
                        {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(
                                "https://github.com/Genesfi/yt-rust/blob/main/TRANSLATING.md",
                            ));
                        }
                    });
                }

                if m_loc {
                    if count > 0 {
                        settings_divider(ui);
                    }
                    count += 1;
                    let detected_name =
                        crate::region::location_short_name(&self.detected_yt_location);
                    let auto_loc_label = i18n::tf(
                        "settings.general.location_auto",
                        &[("country", &detected_name)],
                    );
                    let mut loc_items: Vec<(String, String)> =
                        Vec::with_capacity(crate::region::YOUTUBE_LOCATIONS.len() + 1);
                    loc_items.push(("auto".to_owned(), auto_loc_label.clone()));
                    for loc in crate::region::YOUTUBE_LOCATIONS {
                        loc_items.push((
                            loc.code.to_owned(),
                            crate::region::location_display_label(loc),
                        ));
                    }
                    let current_loc_label = if self.youtube_location.eq_ignore_ascii_case("auto") {
                        auto_loc_label.clone()
                    } else if let Some(loc) =
                        crate::region::location_by_code(&self.youtube_location)
                    {
                        crate::region::location_display_label(loc)
                    } else {
                        self.youtube_location.clone()
                    };
                    let prev_loc = self.youtube_location.clone();
                    settings_row(
                        ui,
                        i18n::t("settings.general.location"),
                        Some(i18n::t("settings.general.location_desc")),
                        |ui| {
                            settings_searchable_dropdown_str(
                                ui,
                                "settings_yt_location",
                                268.0,
                                &mut self.youtube_location,
                                &current_loc_label,
                                &loc_items,
                                &mut self.location_search_query,
                                i18n::t("settings.general.location_search"),
                            );
                        },
                    );
                    if self.youtube_location != prev_loc {
                        self.location_search_query.clear();
                        let _ = self
                            .backend
                            .tx
                            .send(Request::SetLocation(self.youtube_location.clone()));
                        self.search_suggestions.clear();
                        self.last_suggest_query.clear();
                        self.search_suggest_idx = None;
                        let auth_epoch = self.backend.auth_epoch();
                        self.home_loading = true;
                        let _ = self.backend.tx.send(Request::LoadHome {
                            requested_chip: None,
                            params: None,
                            continuation: None,
                            append: false,
                            auth_epoch,
                        });
                        if !self.trending_items.is_empty()
                            || self.page == crate::ui::Page::Trending
                        {
                            self.trending_items.clear();
                            self.trending_loading = true;
                            let _ = self.backend.tx.send(Request::LoadExplore {
                                category: self.explore_category,
                            });
                        }
                        let toast_country = if self.youtube_location.eq_ignore_ascii_case("auto") {
                            auto_loc_label
                        } else {
                            crate::region::location_short_name(&self.youtube_location)
                        };
                        self.toast(i18n::tf(
                            "settings.general.location_switched",
                            &[("country", &toast_country)],
                        ));
                    }
                }

                if m_aot {
                    if count > 0 {
                        settings_divider(ui);
                    }
                    count += 1;
                    let mut aot = self.always_on_top;
                    let ctx = ui.ctx().clone();
                    settings_row(
                        ui,
                        i18n::t("settings.general.always_on_top"),
                        Some(i18n::t("settings.general.always_on_top_desc")),
                        |ui| {
                            if settings_toggle(ui, &mut aot, "always_on_top") {
                                self.set_always_on_top(&ctx, aot);
                            }
                        },
                    );
                }

                if m_close_tray {
                    if count > 0 {
                        settings_divider(ui);
                    }
                    count += 1;
                    settings_row(
                        ui,
                        i18n::t("settings.general.close_to_tray"),
                        Some(i18n::t("settings.general.close_to_tray_desc")),
                        |ui| {
                            settings_toggle(ui, &mut self.close_to_tray, "close_to_tray");
                        },
                    );
                }

                #[cfg(windows)]
                if m_links {
                    if count > 0 {
                        settings_divider(ui);
                    }
                    count += 1;
                    self.draw_link_settings(ui);
                }
                if m_min_tray {
                    if count > 0 {
                        settings_divider(ui);
                    }
                    settings_row(
                        ui,
                        i18n::t("settings.general.minimize_to_tray"),
                        Some(i18n::t("settings.general.minimize_to_tray_desc")),
                        |ui| {
                            settings_toggle(ui, &mut self.minimize_to_tray, "minimize_to_tray");
                        },
                    );
                }
            },
        );

        if reset_clicked {
            let ctx = ui.ctx().clone();
            self.language = "auto".to_owned();
            i18n::set_locale("auto");
            if self.youtube_location != "auto" {
                self.youtube_location = "auto".to_owned();
                let _ = self.backend.tx.send(Request::SetLocation("auto".to_owned()));
                self.search_suggestions.clear();
                self.last_suggest_query.clear();
                self.search_suggest_idx = None;
            }
            self.close_to_tray = false;
            self.minimize_to_tray = false;
            self.set_always_on_top(&ctx, false);
            self.toast(i18n::t("settings.general.reset_toast"));
        }
        true
    }

    fn draw_settings_account_group(
        &mut self,
        ui: &mut egui::Ui,
        group: &str,
        words: &[String],
    ) -> bool {
        let mut any = false;
        let show_auth = settings_match(
            words,
            group,
            "Google account sign in sign out YouTube feed subscriptions channel",
        );
        let show_browser_login = settings_match(
            words,
            group,
            "Saved browser login cache remember switch clear forget cookies account",
        );
        let show_tv_link = settings_match(
            words,
            group,
            "TV playback link OAuth device code anti-bot activate TVHTML5 fast",
        );
        let show_sync =
            self.signed_in && settings_match(words, group, "Sync watch history playback progress");
        let show_topbar_name = self.signed_in
            && settings_match(words, group, "Show account name topbar header pill hide");
        if !show_auth
            && !show_browser_login
            && !show_tv_link
            && !show_sync
            && !show_topbar_name
        {
            return false;
        }
        let mut reset_clicked = false;
        settings_group_frame_ex(
            ui,
            group,
            None,
            if self.signed_in {
                Some(i18n::t("common.reset_defaults"))
            } else {
                None
            },
            &mut reset_clicked,
            |ui| {
            if show_auth {
                any = true;
                if self.signed_in {
                    let name = self
                        .account_name
                        .as_deref()
                        .unwrap_or_else(|| i18n::t("topbar.google_account"))
                        .to_owned();
                    let own_cid = self.account_channel_id.clone();
                    settings_row_ex(
                        ui,
                        &name,
                        Some(i18n::t("settings.account.signed_in_desc")),
                        580.0,
                        280.0,
                        |ui| {
                            if let Some(cid) = own_cid {
                                if settings_pill_btn(
                                    ui,
                                    i18n::t("settings.account.view_channel"),
                                    Some(icon::USER),
                                )
                                .clicked()
                                {
                                    self.open_channel(cid, name.clone());
                                }
                            }
                            if settings_pill_btn(
                                ui,
                                i18n::t("topbar.sign_out"),
                                Some(icon::LOG_OUT),
                            )
                            .clicked()
                            {
                                self.sign_out_modal_open = true;
                            }
                        },
                    );
                } else {
                    let first_saved = self.saved_accounts.first().cloned();
                    let has_saved = first_saved.is_some();
                    settings_row_ex(
                        ui,
                        i18n::t("settings.account.not_signed_in"),
                        Some(i18n::t("settings.account.not_signed_in_desc")),
                        if has_saved { 680.0 } else { 460.0 },
                        if has_saved { 365.0 } else { 175.0 },
                        |ui| {
                            if let Some(acct) = first_saved {
                                let short = truncate_label(&acct.name, 16);
                                if settings_pill_btn(
                                    ui,
                                    &i18n::tf(
                                        "settings.account.continue_as",
                                        &[("name", &short)],
                                    ),
                                    Some(icon::CIRCLE_USER),
                                )
                                .clicked()
                                {
                                    self.signing_in = true;
                                    let _ = self.backend.tx.send(Request::QuickSignIn {
                                        channel_id: acct.channel_id,
                                        name: Some(acct.name),
                                    });
                                }
                            }
                            if settings_pill_btn(
                                ui,
                                i18n::t("settings.account.sign_in_browser"),
                                Some(icon::LINK),
                            )
                            .clicked()
                            {
                                self.start_sign_in();
                            }
                        },
                    );
                }
            }
            if show_browser_login {
                if any {
                    settings_divider(ui);
                }
                any = true;
                let has_any =
                    self.has_saved_browser_login || !self.saved_accounts.is_empty();
                let desc = if has_any {
                    i18n::t("settings.account.saved_accounts_some_desc")
                } else {
                    i18n::t("settings.account.saved_accounts_empty_desc")
                };
                settings_row(
                    ui,
                    i18n::t("settings.account.saved_accounts_title"),
                    Some(desc),
                    |ui| {
                        if self.clearing_browser_login {
                            ui.spinner();
                        } else if has_any {
                            if settings_pill_btn(
                                ui,
                                i18n::t("settings.account.clear_all_saved"),
                                Some(icon::TRASH_2),
                            )
                            .clicked()
                            {
                                self.clearing_browser_login = true;
                                let _ = self.backend.tx.send(Request::ForgetLoginBrowser);
                            }
                        } else {
                            ui.label(
                                RichText::new(i18n::t("settings.account.cleared"))
                                    .font(theme::medium(12.0))
                                    .color(theme::text_dim()),
                            );
                        }
                    },
                );
                if !self.saved_accounts.is_empty() {
                    ui.add_space(6.0);
                    let accts = self.saved_accounts.clone();
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                        for acct in accts {
                            let chip = ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(format!(
                                            "{}  ×",
                                            truncate_label(&acct.name, 22)
                                        ))
                                        .font(theme::medium(11.5))
                                        .color(theme::text()),
                                    )
                                    .fill(Color32::from_white_alpha(14))
                                    .stroke(Stroke::new(1.0, Color32::from_white_alpha(24)))
                                    .corner_radius(14)
                                    .min_size(Vec2::new(0.0, 24.0)),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text(i18n::t("topbar.remove_saved_account"));
                            if chip.clicked() {
                                let _ = self.backend.tx.send(Request::RemoveSavedAccount {
                                    channel_id: acct.channel_id,
                                    name: Some(acct.name),
                                });
                            }
                        }
                    });
                }
            }
            if show_tv_link {
                if any {
                    settings_divider(ui);
                }
                any = true;
                if self.tv_auth_linked {
                    settings_row(
                        ui,
                        i18n::t("settings.account.tv_active_title"),
                        Some(i18n::t("settings.account.tv_active_desc")),
                        |ui| {
                            if settings_pill_btn(
                                ui,
                                i18n::t("settings.account.unlink"),
                                Some(icon::X),
                            )
                            .clicked()
                            {
                                let _ = self.backend.tx.send(Request::UnlinkTvAuth);
                            }
                        },
                    );
                } else if self.tv_link_pending {
                    let code_opt = self.tv_link_code.clone();
                    let url_opt = self.tv_link_url.clone();
                    settings_row_ex(
                        ui,
                        i18n::t("settings.account.tv_linking_title"),
                        Some(i18n::t("settings.account.tv_linking_desc")),
                        660.0,
                        360.0,
                        |ui| {
                            ui.spinner();
                            if let Some(ref code) = code_opt {
                                if settings_pill_btn(ui, code, Some(icon::COPY))
                                    .on_hover_text(i18n::t("settings.account.copy_code_tip"))
                                    .clicked()
                                {
                                    ui.ctx().copy_text(code.clone());
                                    self.toast(i18n::t("settings.account.copied_code_toast"));
                                }
                            }
                            if let Some(ref url) = url_opt {
                                if settings_pill_btn(
                                    ui,
                                    i18n::t("settings.account.open_page"),
                                    Some(icon::LINK),
                                )
                                .clicked()
                                {
                                    ui.ctx().open_url(egui::OpenUrl::new_tab(url.clone()));
                                }
                            }
                            if settings_pill_btn(ui, i18n::t("common.cancel"), Some(icon::X))
                                .clicked()
                            {
                                self.tv_link_pending = false;
                                self.tv_link_code = None;
                                self.tv_link_url = None;
                                let _ = self.backend.tx.send(Request::CancelTvLink);
                            }
                        },
                    );
                } else {
                    let sub = self.tv_link_error.clone().unwrap_or_else(|| {
                        i18n::t("settings.account.tv_desc").to_owned()
                    });
                    settings_row(
                        ui,
                        i18n::t("settings.account.tv_title"),
                        Some(&sub),
                        |ui| {
                            if settings_pill_btn(
                                ui,
                                i18n::t("settings.account.link_tv_btn"),
                                Some(icon::RADIO),
                            )
                            .clicked()
                            {
                                self.tv_link_pending = true;
                                self.tv_link_error = None;
                                let _ = self.backend.tx.send(Request::StartTvLink);
                            }
                        },
                    );
                }
            }
            if show_topbar_name {
                if any {
                    settings_divider(ui);
                }
                any = true;
                settings_row(
                    ui,
                    i18n::t("settings.account.show_topbar_name"),
                    Some(i18n::t("settings.account.show_topbar_name_desc")),
                    |ui| {
                        settings_toggle(
                            ui,
                            &mut self.show_topbar_account_name,
                            "show_topbar_account_name",
                        );
                    },
                );
            }
            if show_sync {
                if any {
                    settings_divider(ui);
                }
                any = true;
                settings_row(
                    ui,
                    i18n::t("settings.account.sync_history"),
                    Some(i18n::t("settings.account.sync_history_desc")),
                    |ui| {
                        settings_toggle(ui, &mut self.sync_history, "sync_history");
                    },
                );
            }
        });
        if reset_clicked {
            self.show_topbar_account_name = false;
            self.sync_history = true;
            self.toast(i18n::t("settings.account.reset_toast"));
        }
        any
    }

    fn draw_settings_playback_group(
        &mut self,
        ui: &mut egui::Ui,
        group: &str,
        words: &[String],
    ) -> bool {
        let m_quality = settings_match(words, group, "Preferred max quality resolution 4k 1080p 720p");
        let m_audio_dev = settings_match(
            words,
            group,
            "Audio output device speaker headphone wasapi default switch",
        );
        let m_loudnorm = settings_match(
            words,
            group,
            "Volume boost loudness normalization loudnorm equalizer eq bass voice music custom",
        );
        let m_hover = settings_match(
            words,
            group,
            "Hover video preview inline beranda home thumbnail 360p 480p 720p mute",
        );
        let m_autoplay = settings_match(words, group, "Autoplay next Up Next video");
        let m_audio_default = settings_match(
            words,
            group,
            "Audio-only mode default spectrum startup background",
        );
        let m_shorts_mode = settings_match(
            words,
            group,
            "Shorts feed recommendations algorithm subscriptions for you doomscroll",
        );
        let m_resume = settings_match(words, group, "Auto-resume last watched video tabs startup");
        let m_pot = settings_match(
            words,
            group,
            "BotGuard PO Token auto on off yt-dlp blocked 403 webview",
        );
        if !m_quality
            && !m_audio_dev
            && !m_loudnorm
            && !m_hover
            && !m_autoplay
            && !m_audio_default
            && !m_shorts_mode
            && !m_resume
            && !m_pot
        {
            return false;
        }
        let mut reset_clicked = false;
        settings_group_frame_ex(
            ui,
            group,
            None,
            Some(i18n::t("common.reset_defaults")),
            &mut reset_clicked,
            |ui| {
            let mut count = 0usize;
            if m_quality {
                count += 1;
                settings_row(
                    ui,
                    i18n::t("settings.playback.preferred_quality"),
                    Some(i18n::t("settings.playback.preferred_quality_desc")),
                    |ui| {
                        settings_dropdown(
                            ui,
                            "settings_quality",
                            164.0,
                            &mut self.preferred_quality,
                            PreferredQuality::ALL,
                            PreferredQuality::label,
                        );
                    },
                );
                settings_divider(ui);
                let mode_desc = match self.quality_mode {
                    crate::model::QualitySelectionMode::Auto => {
                        i18n::t("settings.playback.quality_mode_auto_desc")
                    }
                    crate::model::QualitySelectionMode::RememberLast => {
                        i18n::t("settings.playback.quality_mode_remember_desc")
                    }
                    crate::model::QualitySelectionMode::Locked => {
                        i18n::t("settings.playback.quality_mode_locked_desc")
                    }
                };
                settings_row(
                    ui,
                    i18n::t("settings.playback.quality_mode"),
                    Some(mode_desc),
                    |ui| {
                        settings_dropdown(
                            ui,
                            "settings_quality_mode",
                            214.0,
                            &mut self.quality_mode,
                            crate::model::QualitySelectionMode::ALL,
                            crate::model::QualitySelectionMode::label,
                        );
                    },
                );
            }
            if m_hover {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                let prev_hover = self.hover_preview_quality;
                settings_row(
                    ui,
                    i18n::t("settings.playback.hover_preview"),
                    Some(i18n::t("settings.playback.hover_preview_desc")),
                    |ui| {
                        settings_dropdown(
                            ui,
                            "settings_hover_preview",
                            164.0,
                            &mut self.hover_preview_quality,
                            crate::model::HoverPreviewQuality::ALL,
                            crate::model::HoverPreviewQuality::label,
                        );
                    },
                );
                if self.hover_preview_quality != prev_hover
                    && self.hover_preview_quality == crate::model::HoverPreviewQuality::Off
                {
                    self.stop_hover_preview();
                }
            }
            if m_autoplay {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                settings_row(
                    ui,
                    i18n::t("settings.playback.autoplay_next"),
                    Some(i18n::t("settings.playback.autoplay_next_desc")),
                    |ui| {
                        settings_toggle(ui, &mut self.autoplay_next, "autoplay_next");
                    },
                );
            }
            if m_audio_default {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                let prev_dao = self.default_audio_only;
                settings_row(
                    ui,
                    i18n::t("settings.playback.audio_only_default"),
                    Some(i18n::t("settings.playback.audio_only_default_desc")),
                    |ui| {
                        settings_toggle(ui, &mut self.default_audio_only, "default_audio_only");
                    },
                );
                if self.default_audio_only != prev_dao && self.default_audio_only && !self.audio_only_mode {
                    if self.watch.is_some() {
                        self.toggle_audio_only_mode();
                    } else {
                        self.audio_only_mode = true;
                    }
                }
            }
            if m_shorts_mode {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                let mut picked_mode = self.shorts_feed_mode;
                settings_row(
                    ui,
                    i18n::t("settings.playback.shorts_feed"),
                    Some(i18n::t("settings.playback.shorts_feed_desc")),
                    |ui| {
                        settings_dropdown(
                            ui,
                            "settings_shorts_feed_mode",
                            196.0,
                            &mut picked_mode,
                            ShortsFeedMode::ALL,
                            ShortsFeedMode::label,
                        );
                    },
                );
                if picked_mode != self.shorts_feed_mode {
                    self.set_shorts_feed_mode(picked_mode);
                }
            }
            if m_resume {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                settings_row(
                    ui,
                    i18n::t("settings.playback.auto_resume"),
                    Some(i18n::t("settings.playback.auto_resume_desc")),
                    |ui| {
                        settings_toggle(
                            ui,
                            &mut self.auto_resume_on_start,
                            "auto_resume_on_start",
                        );
                    },
                );
            }
            if m_pot {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                let prev_pot = self.po_token_mode;
                settings_row(
                    ui,
                    i18n::t("settings.playback.po_token"),
                    Some(i18n::t("settings.playback.po_token_desc")),
                    |ui| {
                        settings_dropdown(
                            ui,
                            "settings_potoken_mode",
                            196.0,
                            &mut self.po_token_mode,
                            PoTokenMode::ALL,
                            PoTokenMode::label,
                        );
                    },
                );
                if self.po_token_mode != prev_pot {
                    let _ = self
                        .backend
                        .tx
                        .send(Request::SetPoTokenMode(self.po_token_mode));
                    self.toast(i18n::tf(
                        "settings.playback.po_token_toast",
                        &[("mode", self.po_token_mode.label())],
                    ));
                }
            }
            if m_audio_dev {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                let devices = self
                    .mpv
                    .as_ref()
                    .map(|m| m.audio_devices())
                    .unwrap_or_default();
                let current_label = devices
                    .iter()
                    .find(|(name, _)| name == &self.audio_device)
                    .map(|(_, desc)| desc.clone())
                    .unwrap_or_else(|| {
                        if self.audio_device == "auto" {
                            i18n::t("settings.playback.audio_device_auto").to_owned()
                        } else {
                            self.audio_device.clone()
                        }
                    });
                let mut dev_options: Vec<(String, String)> = Vec::with_capacity(devices.len() + 1);
                dev_options.push((
                    "auto".to_owned(),
                    i18n::t("settings.playback.audio_device_auto").to_owned(),
                ));
                for (name, desc) in &devices {
                    if name != "auto" {
                        dev_options.push((name.clone(), desc.clone()));
                    }
                }
                let prev_dev = self.audio_device.clone();
                settings_row(
                    ui,
                    i18n::t("settings.playback.audio_device"),
                    Some(i18n::t("settings.playback.audio_device_desc")),
                    |ui| {
                        settings_dropdown_str(
                            ui,
                            "settings_audio_device",
                            232.0,
                            &mut self.audio_device,
                            &current_label,
                            &dev_options,
                        );
                        if settings_pill_btn(ui, i18n::t("common.reload"), None)
                            .on_hover_text(i18n::t("settings.playback.audio_device_reload_tip"))
                            .clicked()
                        {
                            self.reload_audio_devices_all();
                            self.toast(i18n::t("settings.playback.audio_device_reloaded_toast"));
                        }
                    },
                );
                if self.audio_device != prev_dev {
                    self.reload_audio_devices_all();
                    self.toast(i18n::t("settings.playback.audio_device_updated_toast"));
                }
            }
            if m_loudnorm {
                if count > 0 {
                    settings_divider(ui);
                }
                let prev_ln = self.loudnorm_enabled;
                settings_row(
                    ui,
                    i18n::t("settings.playback.loudnorm"),
                    Some(i18n::t("settings.playback.loudnorm_desc")),
                    |ui| {
                        settings_toggle(ui, &mut self.loudnorm_enabled, "loudnorm_enabled");
                    },
                );
                settings_divider(ui);
                ui.label(egui::RichText::new(i18n::t("settings.playback.eq_preset")).font(theme::bold(14.0)));
                ui.label(egui::RichText::new(i18n::t("settings.playback.eq_preset_desc")).color(theme::text_dim()));
                ui.add_space(6.0);
                self.draw_audio_tuning(ui, false);
                if self.loudnorm_enabled != prev_ln {
                    self.apply_audio_filters_all();
                    let ln_state = if self.loudnorm_enabled {
                        i18n::t("common.on")
                    } else {
                        i18n::t("common.off")
                    };
                    self.toast(i18n::tf(
                        "settings.playback.audio_toast",
                        &[("eq", self.eq_preset.label()), ("state", ln_state)],
                    ));
                }
            }
        });
        if reset_clicked {
            self.preferred_quality = PreferredQuality::P1080;
            self.quality_mode = crate::model::QualitySelectionMode::RememberLast;
            self.hover_preview_quality = crate::model::HoverPreviewQuality::P480;
            self.autoplay_next = true;
            self.default_audio_only = false;
            self.auto_resume_on_start = false;
            self.po_token_mode = PoTokenMode::Auto;
            let _ = self
                .backend
                .tx
                .send(Request::SetPoTokenMode(self.po_token_mode));
            if self.shorts_feed_mode != ShortsFeedMode::Recommended {
                self.set_shorts_feed_mode(ShortsFeedMode::Recommended);
            }
            let audio_changed = self.audio_device != "auto";
            self.audio_device = "auto".to_owned();
            if audio_changed {
                self.reload_audio_devices_all();
            }
            self.loudnorm_enabled = false;
            self.eq_preset = crate::model::EqPreset::Flat;
            self.audio_tuning = Default::default();
            self.apply_audio_filters_all();
            self.toast(i18n::t("settings.playback.reset_toast"));
        }
        true
    }

    fn draw_settings_appearance_group(
        &mut self,
        ui: &mut egui::Ui,
        group: &str,
        words: &[String],
    ) -> bool {
        let m_theme = settings_match(
            words,
            group,
            "Theme appearance dark light oled pure black follow system windows mode",
        );
        let m_accent = settings_match(
            words,
            group,
            "Accent color preset custom hex blue red emerald purple amber pink cyan thumbnail playing",
        );
        let m_logo = settings_match(
            words,
            group,
            "App logo icon gear rust classic badge taskbar",
        );
        let m_brand_text = settings_match(
            words,
            group,
            "Top bar brand text YTrs logo only hide",
        );
        let backdrop_supported = crate::win_shell::windows_backdrop_supported();
        let m_mat = backdrop_supported
            && settings_match(words, group, "Window material theme acrylic mica solid dark glass");
        let m_amb = settings_match(
            words,
            group,
            "Ambient mode background video ambilight live blur soft tiled repeat wallpaper",
        );
        let m_amb_op = self.ambient_mode != AmbientMode::Off
            && settings_match(words, group, "Ambient background strength opacity intensity");
        let m_tab_effect = settings_match_keys(
            words,
            group,
            &["settings.appearance.tab_effect", "settings.appearance.tab_effect_desc", "settings.appearance.playing_tab_glow", "settings.appearance.tab_glow_desc", "settings.appearance.tab_glow_all", "settings.appearance.tab_player_glow", "settings.appearance.tab_glow_intensity"],
            "Player tab lighting ambient joined classic glass bottom glow aurora accent custom color hex warna aksen background mirror reflection soft blur efek tab cermin pantulan buram",
        );
        let m_glow = settings_match(
            words,
            group,
            "Player ambient light cinema glow behind video watch",
        );
        let m_spec = settings_match(
            words,
            group,
            "Audio-only spectrum visualizer theme bars neon wave led audio",
        );
        let m_sub_sz = settings_match(words, group, "Caption font size subtitles");
        let m_sub_op = settings_match(words, group, "Caption background opacity subtitles");

        if !m_theme
            && !m_accent
            && !m_logo
            && !m_brand_text
            && !m_mat
            && !m_amb
            && !m_amb_op
            && !m_tab_effect
            && !m_glow
            && !m_spec
            && !m_sub_sz
            && !m_sub_op
        {
            return false;
        }

        let mut reset_clicked = false;
        settings_group_frame_ex(
            ui,
            group,
            None,
            Some(i18n::t("common.reset_defaults")),
            &mut reset_clicked,
            |ui| {
            let mut count = 0usize;
            if m_theme {
                count += 1;
                let prev = self.theme_mode;
                settings_row(
                    ui,
                    i18n::t("settings.appearance.theme"),
                    Some(i18n::t("settings.appearance.theme_desc")),
                    |ui| {
                        settings_dropdown(
                            ui,
                            "settings_theme_mode",
                            164.0,
                            &mut self.theme_mode,
                            crate::model::ThemeMode::ALL,
                            crate::model::ThemeMode::label,
                        );
                    },
                );
                if self.theme_mode != prev {
                    self.sync_theme_and_accent(ui.ctx());
                    self.toast(i18n::tf(
                        "settings.appearance.theme_toast",
                        &[("theme", self.theme_mode.label())],
                    ));
                }
            }
            if m_accent {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                let ctx = ui.ctx().clone();
                let dark = theme::is_dark();
                ui.label(
                    RichText::new(i18n::t("settings.appearance.accent_color"))
                        .font(theme::medium(13.5))
                        .color(theme::text()),
                );
                ui.add_space(2.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(i18n::t("settings.appearance.accent_color_desc"))
                            .font(theme::regular(12.0))
                            .color(theme::text_dim()),
                    )
                    .wrap(),
                );
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                    for preset in crate::model::AccentPreset::ALL {
                        let active = self.accent_preset == preset;
                        let [sr, sg, sb] = preset.swatch_rgb(dark, self.custom_accent_rgb);
                        let swatch_col = Color32::from_rgb(sr, sg, sb);
                        let is_swatch_only = !matches!(
                            preset,
                            crate::model::AccentPreset::Default | crate::model::AccentPreset::Custom
                        );

                        let resp = if is_swatch_only {
                            let (rect, resp) =
                                ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
                            let resp = resp
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text(preset.label());
                            let bg_fill = if active {
                                swatch_col.gamma_multiply(0.22)
                            } else if resp.hovered() {
                                if theme::is_translucent() {
                                    theme::hover_overlay(24)
                                } else {
                                    theme::chip_hover()
                                }
                            } else if theme::is_translucent() {
                                theme::hover_overlay(12)
                            } else {
                                theme::chip()
                            };
                            ui.painter().circle_filled(rect.center(), 15.0, bg_fill);
                            if active {
                                ui.painter().circle_stroke(
                                    rect.center(),
                                    15.0,
                                    Stroke::new(1.75, swatch_col),
                                );
                            } else if resp.hovered() {
                                ui.painter().circle_stroke(
                                    rect.center(),
                                    15.0,
                                    Stroke::new(1.0, theme::card_stroke()),
                                );
                            }
                            ui.painter().circle_filled(rect.center(), 9.5, swatch_col);
                            ui.painter().circle_stroke(
                                rect.center(),
                                9.5,
                                Stroke::new(1.0, theme::hover_overlay(48)),
                            );
                            if active {
                                let luma = (0.299 * sr as f32 + 0.587 * sg as f32 + 0.114 * sb as f32)
                                    / 255.0;
                                let chk_col = if luma > 0.55 {
                                    Color32::from_rgb(15, 15, 15)
                                } else {
                                    Color32::WHITE
                                };
                                theme::draw_icon_centered(
                                    ui.painter(),
                                    rect.center(),
                                    icon::CHECK,
                                    10.5,
                                    chk_col,
                                );
                            }
                            resp
                        } else {
                            let lbl = preset.label();
                            let galley = ui.painter().layout_no_wrap(
                                lbl.to_owned(),
                                if active {
                                    theme::semibold(12.0)
                                } else {
                                    theme::medium(12.0)
                                },
                                if active {
                                    theme::text()
                                } else {
                                    theme::text_dim()
                                },
                            );
                            let is_default = preset == crate::model::AccentPreset::Default;
                            let w = if is_default {
                                (galley.size().x + 26.0).ceil()
                            } else {
                                (14.0 + 8.0 + galley.size().x + 22.0).ceil()
                            };
                            let (rect, resp) =
                                ui.allocate_exact_size(Vec2::new(w, 32.0), Sense::click());
                            let mut resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                            if is_default {
                                resp = resp.on_hover_text(i18n::t(
                                    "settings.appearance.accent_default_tip",
                                ));
                            }
                            let fill = if active {
                                if is_default {
                                    theme::hover_overlay(28)
                                } else {
                                    swatch_col.gamma_multiply(0.18)
                                }
                            } else if resp.hovered() {
                                if theme::is_translucent() {
                                    theme::hover_overlay(24)
                                } else {
                                    theme::chip_hover()
                                }
                            } else if theme::is_translucent() {
                                theme::hover_overlay(12)
                            } else {
                                theme::chip()
                            };
                            let stroke_col = if active {
                                if is_default {
                                    theme::text_dim()
                                } else {
                                    swatch_col
                                }
                            } else {
                                theme::card_stroke()
                            };
                            ui.painter().rect_filled(rect, 10.0, fill);
                            ui.painter().rect_stroke(
                                rect,
                                10.0,
                                Stroke::new(if active { 1.5 } else { 1.0 }, stroke_col),
                                egui::StrokeKind::Inside,
                            );
                            if is_default {
                                ui.painter().galley(
                                    pos2(
                                        rect.center().x - galley.size().x * 0.5,
                                        rect.center().y - galley.size().y * 0.5,
                                    ),
                                    galley,
                                    if active {
                                        theme::text()
                                    } else {
                                        theme::text_dim()
                                    },
                                );
                            } else {
                                let dot_center = pos2(rect.left() + 16.0, rect.center().y);
                                ui.painter().circle_filled(dot_center, 6.5, swatch_col);
                                ui.painter().circle_stroke(
                                    dot_center,
                                    6.5,
                                    Stroke::new(1.0, theme::hover_overlay(48)),
                                );
                                ui.painter().galley(
                                    pos2(
                                        rect.left() + 29.0,
                                        rect.center().y - galley.size().y * 0.5,
                                    ),
                                    galley,
                                    if active {
                                        theme::text()
                                    } else {
                                        theme::text_dim()
                                    },
                                );
                            }
                            resp
                        };

                        if resp.clicked() {
                            self.accent_preset = preset;
                            self.sync_theme_and_accent(&ctx);
                            self.toast(i18n::tf(
                                "settings.appearance.accent_color_toast",
                                &[("accent", preset.label())],
                            ));
                        }
                    }
                });
                if self.accent_preset == crate::model::AccentPreset::Custom {
                    ui.add_space(10.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(ui.available_width(), 32.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            ui.label(
                                RichText::new(i18n::t("settings.appearance.custom_accent_hex"))
                                    .font(theme::medium(12.5))
                                    .color(theme::text_dim()),
                            );
                            ui.scope(|ui| {
                                ui.spacing_mut().interact_size = Vec2::new(40.0, 28.0);
                                let prev_rgb = self.custom_accent_rgb;
                                if ui.color_edit_button_srgb(&mut self.custom_accent_rgb).changed()
                                    && self.custom_accent_rgb != prev_rgb
                                {
                                    self.custom_accent_hex =
                                        crate::model::format_hex_rgb(self.custom_accent_rgb);
                                    self.sync_theme_and_accent(&ctx);
                                }
                            });
                            let (hex_rect, _) = ui.allocate_exact_size(
                                Vec2::new(94.0, 28.0),
                                Sense::hover(),
                            );
                            ui.painter().rect_filled(hex_rect, 8.0, theme::chip());
                            ui.painter().rect_stroke(
                                hex_rect,
                                8.0,
                                Stroke::new(1.0, theme::card_stroke()),
                                egui::StrokeKind::Inside,
                            );
                            let inner = Rect::from_min_max(
                                pos2(hex_rect.left() + 8.0, hex_rect.center().y - 9.0),
                                pos2(hex_rect.right() - 8.0, hex_rect.center().y + 9.0),
                            );
                            let mut hex_ui = ui.new_child(
                                egui::UiBuilder::new()
                                    .max_rect(inner)
                                    .layout(Layout::left_to_right(Align::Center)),
                            );
                            let te = hex_ui.add_sized(
                                inner.size(),
                                egui::TextEdit::singleline(&mut self.custom_accent_hex)
                                    .char_limit(7)
                                    .frame(Frame::NONE)
                                    .margin(Margin::ZERO)
                                    .align(egui::Align2::CENTER_CENTER)
                                    .hint_text("#3EA6FF")
                                    .font(theme::medium(12.5))
                                    .desired_width(inner.width()),
                            );
                            if te.changed() {
                                if let Some(rgb) =
                                    crate::model::parse_hex_rgb(&self.custom_accent_hex)
                                {
                                    self.custom_accent_rgb = rgb;
                                    self.sync_theme_and_accent(&ctx);
                                }
                            }
                            if te.lost_focus() {
                                self.custom_accent_hex =
                                    crate::model::format_hex_rgb(self.custom_accent_rgb);
                            }
                        },
                    );
                }
                settings_divider(ui);
                let prev_thumb = self.accent_from_thumbnail;
                let active_thumb_col = self.playing_video_id_for_accent().and_then(|vid| {
                    self.playing_accent.as_ref().and_then(|(k, d, l)| {
                        (k == vid).then(|| {
                            let [r, g, b] = if dark { *d } else { *l };
                            Color32::from_rgb(r, g, b)
                        })
                    })
                });
                settings_row(
                    ui,
                    i18n::t("settings.appearance.accent_from_thumbnail"),
                    Some(i18n::t("settings.appearance.accent_from_thumbnail_desc")),
                    |ui| {
                        if let Some(col) = active_thumb_col.filter(|_| self.accent_from_thumbnail) {
                            let (dot_rect, _) =
                                ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                            ui.painter().circle_filled(dot_rect.center(), 6.5, col);
                            ui.painter().circle_stroke(
                                dot_rect.center(),
                                6.5,
                                Stroke::new(1.0, theme::border()),
                            );
                        }
                        settings_toggle(
                            ui,
                            &mut self.accent_from_thumbnail,
                            "accent_from_thumbnail",
                        );
                    },
                );
                if self.accent_from_thumbnail != prev_thumb {
                    self.sync_theme_and_accent(&ctx);
                }
            }
            if m_logo {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                ui.label(
                    RichText::new(i18n::t("settings.appearance.app_logo"))
                        .font(theme::medium(13.5))
                        .color(theme::text()),
                );
                ui.add_space(2.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(i18n::t("settings.appearance.app_logo_desc"))
                            .font(theme::regular(12.0))
                            .color(theme::text_dim()),
                    )
                    .wrap(),
                );
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                    let ctx = ui.ctx().clone();
                    for logo in crate::model::AppLogo::ALL {
                        let active = self.app_logo == logo;
                        let lbl = logo.label();
                        let galley = ui.painter().layout_no_wrap(
                            lbl.to_owned(),
                            if active { theme::semibold(12.0) } else { theme::medium(12.0) },
                            if active { theme::text() } else { theme::text_dim() },
                        );
                        let w = (28.0 + 8.0 + galley.size().x + 20.0).ceil();
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 34.0), Sense::click());
                        let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                        let fill = if active {
                            theme::yt_blue().gamma_multiply(0.18)
                        } else if resp.hovered() {
                            if theme::is_translucent() {
                                theme::hover_overlay(24)
                            } else {
                                theme::chip_hover()
                            }
                        } else if theme::is_translucent() {
                            theme::hover_overlay(12)
                        } else {
                            theme::chip()
                        };
                        let stroke_col = if active {
                            theme::yt_blue()
                        } else {
                            theme::card_stroke()
                        };
                        ui.painter().rect_filled(rect, 10.0, fill);
                        ui.painter().rect_stroke(
                            rect,
                            10.0,
                            Stroke::new(if active { 1.5 } else { 1.0 }, stroke_col),
                            egui::StrokeKind::Inside,
                        );
                        let badge = Rect::from_min_size(
                            pos2(rect.left() + 10.0, rect.center().y - 10.0),
                            Vec2::new(28.0, 20.0),
                        );
                        theme::draw_app_logo(ui.painter(), badge, logo);
                        ui.painter().galley(
                            pos2(badge.right() + 8.0, rect.center().y - galley.size().y * 0.5),
                            galley,
                            if active { theme::text() } else { theme::text_dim() },
                        );
                        if resp.clicked() {
                            self.set_app_logo(&ctx, logo);
                        }
                    }
                });
            }
            if m_brand_text {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                settings_row(
                    ui,
                    i18n::t("settings.appearance.topbar_brand"),
                    Some(i18n::t("settings.appearance.topbar_brand_desc")),
                    |ui| {
                        settings_toggle(
                            ui,
                            &mut self.show_topbar_brand_text,
                            "show_topbar_brand_text",
                        );
                    },
                );
            }
            if m_mat {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                let prev = self.window_material;
                settings_row(
                    ui,
                    i18n::t("settings.appearance.window_material"),
                    Some(i18n::t("settings.appearance.window_material_desc")),
                    |ui| {
                        settings_dropdown(
                            ui,
                            "settings_window_material",
                            164.0,
                            &mut self.window_material,
                            WindowMaterial::ALL,
                            WindowMaterial::label,
                        );
                    },
                );
                if self.window_material != prev {
                    self.toast(i18n::tf(
                        "settings.appearance.window_material_toast",
                        &[("material", self.window_material.label())],
                    ));
                }
            }
            if m_amb {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                settings_row(
                    ui,
                    i18n::t("settings.appearance.ambient_bg"),
                    Some(i18n::t("settings.appearance.ambient_bg_desc")),
                    |ui| {
                        settings_dropdown(
                            ui,
                            "settings_ambient_mode",
                            176.0,
                            &mut self.ambient_mode,
                            AmbientMode::ALL,
                            AmbientMode::label,
                        );
                    },
                );
            }
            if m_amb_op {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                settings_row(
                    ui,
                    i18n::t("settings.appearance.ambient_intensity"),
                    Some(i18n::t("settings.appearance.ambient_intensity_desc")),
                    |ui| {
                        let mut pct = (self.ambient_opacity * 100.0).round() as u32;
                        if settings_slider_u32(
                            ui,
                            "settings_ambient_opacity",
                            &mut pct,
                            5..=70,
                            148.0,
                            "%",
                        ) {
                            self.ambient_opacity = pct as f32 / 100.0;
                        }
                    },
                );
            }
            if m_tab_effect {
                use crate::mpv::TabEffect;
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                settings_row(
                    ui,
                    i18n::t("settings.appearance.tab_effect"),
                    Some(i18n::t("settings.appearance.tab_effect_desc")),
                    |ui| {
                        settings_dropdown(
                            ui,
                            "settings_tab_effect",
                            176.0,
                            &mut self.tab_effect,
                            [TabEffect::Off, TabEffect::Mirror, TabEffect::MirrorBlur, TabEffect::SoftBlur],
                            |mode| i18n::t(match mode {
                                TabEffect::Off => "settings.appearance.tab_off",
                                TabEffect::Mirror => "settings.appearance.tab_mirror",
                                TabEffect::MirrorBlur => "settings.appearance.tab_mirror_blur",
                                TabEffect::SoftBlur => "settings.appearance.tab_soft_blur",
                            }),
                        );
                    },
                );
                settings_divider(ui);
                settings_row(
                    ui,
                    i18n::t("settings.appearance.playing_tab_glow"),
                    Some(i18n::t("settings.appearance.tab_glow_desc")),
                    |ui| {
                        settings_toggle(ui, &mut self.tab_glow.enabled, "tab_lighting_enabled");
                    },
                );
                if self.tab_glow.enabled {
                    ui.add_space(10.0);
                    tab_style_cards(ui, &mut self.tab_glow);
                    if self.tab_glow.style != crate::ui::TabStyle::Classic {
                        settings_divider(ui);
                        tab_colors(ui, &mut self.tab_glow);
                        settings_divider(ui);
                        settings_row(ui, i18n::t("settings.appearance.tab_glow_all"),
                            Some(i18n::t("settings.appearance.tab_glow_scope_desc")), |ui| {
                                settings_toggle(ui, &mut self.tab_glow.all_playing, "tab_lighting_all");
                            });
                        settings_divider(ui);
                        settings_row(ui, i18n::t("settings.appearance.tab_player_glow"),
                            Some(i18n::t("settings.appearance.tab_player_glow_desc")), |ui| {
                                settings_toggle(ui, &mut self.tab_glow.player_glow, "tab_player_glow");
                            });
                        settings_divider(ui);
                        settings_row(ui, i18n::t("settings.appearance.tab_glow_intensity"), None, |ui| {
                            settings_slider_u32(ui, "tab_light_strength", &mut self.tab_glow.intensity, 1..=100, 132.0, "%");
                        });
                    }
                }
            }
            if m_glow {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                settings_row(
                    ui,
                    i18n::t("settings.appearance.player_ambient_light"),
                    Some(i18n::t("settings.appearance.player_ambient_light_desc")),
                    |ui| {
                        settings_toggle(ui, &mut self.ambient_glow, "ambient_glow");
                    },
                );
            }
            if m_spec {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                settings_row(
                    ui,
                    i18n::t("settings.appearance.spectrum_viz"),
                    Some(i18n::t("settings.appearance.spectrum_viz_desc")),
                    |ui| {
                        settings_toggle(ui, &mut self.audio_spectrum_enabled, "audio_spectrum_enabled");
                    },
                );
                if self.audio_spectrum_enabled {
                    settings_divider(ui);
                    count += 1;
                    settings_row(
                        ui,
                        i18n::t("settings.appearance.spectrum_theme"),
                        Some(i18n::t("settings.appearance.spectrum_theme_desc")),
                        |ui| {
                            settings_dropdown(
                                ui,
                                "settings_spectrum_theme",
                                164.0,
                                &mut self.audio_spectrum_theme,
                                crate::model::SpectrumTheme::ALL,
                                crate::model::SpectrumTheme::label,
                            );
                        },
                    );
                }
            }
            let mut sub_changed = false;
            if m_sub_sz {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                settings_row(
                    ui,
                    i18n::t("settings.appearance.caption_font_size"),
                    None,
                    |ui| {
                        if settings_slider_u32(
                            ui,
                            "settings_sub_font_size",
                            &mut self.sub_font_size,
                            24..=80,
                            148.0,
                            " px",
                        ) {
                            sub_changed = true;
                        }
                    },
                );
            }
            if m_sub_op {
                if count > 0 {
                    settings_divider(ui);
                }
                settings_row(
                    ui,
                    i18n::t("settings.appearance.caption_bg_opacity"),
                    None,
                    |ui| {
                        let mut pct = (self.sub_bg_opacity * 100.0).round() as u32;
                        if settings_slider_u32(
                            ui,
                            "settings_sub_bg_opacity",
                            &mut pct,
                            0..=100,
                            148.0,
                            "%",
                        ) {
                            self.sub_bg_opacity = pct as f32 / 100.0;
                            sub_changed = true;
                        }
                    },
                );
                settings_divider(ui);
                let prev_c1 = self.sub_color;
                settings_row(
                    ui,
                    i18n::t("settings.appearance.primary_caption_color"),
                    None,
                    |ui| {
                        settings_dropdown(
                            ui,
                            "settings_sub_color",
                            152.0,
                            &mut self.sub_color,
                            crate::model::SubtitleColorPreset::ALL,
                            crate::model::SubtitleColorPreset::label,
                        );
                    },
                );
                if self.sub_color != prev_c1 {
                    sub_changed = true;
                }
                settings_divider(ui);
                settings_row(
                    ui,
                    i18n::t("settings.appearance.sec_caption_font_size"),
                    None,
                    |ui| {
                        if settings_slider_u32(
                            ui,
                            "settings_sec_sub_font_size",
                            &mut self.sec_sub_font_size,
                            20..=72,
                            148.0,
                            " px",
                        ) {
                            sub_changed = true;
                        }
                    },
                );
                settings_divider(ui);
                let prev_c2 = self.sec_sub_color;
                settings_row(
                    ui,
                    i18n::t("settings.appearance.sec_caption_color_bg"),
                    None,
                    |ui| {
                        settings_dropdown(
                            ui,
                            "settings_sec_sub_color",
                            140.0,
                            &mut self.sec_sub_color,
                            crate::model::SubtitleColorPreset::ALL,
                            crate::model::SubtitleColorPreset::label,
                        );
                        let mut sec_pct = (self.sec_sub_bg_opacity * 100.0).round() as u32;
                        if settings_slider_u32(
                            ui,
                            "settings_sec_sub_bg_opacity",
                            &mut sec_pct,
                            0..=100,
                            110.0,
                            "%",
                        ) {
                            self.sec_sub_bg_opacity = sec_pct as f32 / 100.0;
                            sub_changed = true;
                        }
                    },
                );
                if self.sec_sub_color != prev_c2 {
                    sub_changed = true;
                }
            }
            if sub_changed {
                self.apply_subtitle_style_all();
            }
        });
        if reset_clicked {
            let ctx = ui.ctx().clone();
            self.theme_mode = crate::model::ThemeMode::System;
            self.accent_preset = crate::model::AccentPreset::default();
            self.custom_accent_rgb = crate::model::AccentPreset::DEFAULT_CUSTOM_RGB;
            self.custom_accent_hex =
                crate::model::format_hex_rgb(crate::model::AccentPreset::DEFAULT_CUSTOM_RGB);
            self.accent_from_thumbnail = false;
            self.sync_theme_and_accent(&ctx);
            self.set_app_logo(&ctx, crate::model::AppLogo::default());
            self.show_topbar_brand_text = true;
            self.window_material = WindowMaterial::None;
            self.tab_glow = TabGlow::default();
            self.tab_effect = crate::mpv::TabEffect::default();
            self.ambient_mode = AmbientMode::SoftBlur;
            self.ambient_opacity = 0.28;
            self.ambient_glow = true;
            self.audio_spectrum_enabled = true;
            self.audio_spectrum_theme = crate::model::SpectrumTheme::NeonBars;
            self.sub_font_size = 46;
            self.sub_bg_opacity = 0.70;
            self.sub_color = crate::model::SubtitleColorPreset::White;
            self.sec_sub_font_size = 38;
            self.sec_sub_bg_opacity = 0.70;
            self.sec_sub_color = crate::model::SubtitleColorPreset::Yellow;
            self.apply_subtitle_style_all();
            self.toast(i18n::t("settings.appearance.reset_toast"));
        }
        true
    }

    fn draw_settings_engine_group(
        &mut self,
        ui: &mut egui::Ui,
        group: &str,
        words: &[String],
    ) -> bool {
        let m_dl = settings_match(words, group, "Download folder offline directory open reset");
        let m_hw = settings_match(
            words,
            group,
            "Hardware decoding hwdec libmpv video engine auto-copy software renderer D3D11 OpenGL render otomatis nvidia nvdec dxva2 preferred codec H.264 VP9 AV1",
        );
        let m_mpv = settings_match(words, group, "libmpv-2.dll status download video engine");
        let m_tools = settings_match(
            words,
            group,
            "yt-dlp ejs cipher solver update fallback playback engine",
        );
        if !m_dl && !m_hw && !m_mpv && !m_tools {
            return false;
        }
        #[cfg(windows)]
        let previous_renderer = self.renderer.shared(self.hwdec_mode);
        let mut reset_clicked = false;
        settings_group_frame_ex(
            ui,
            group,
            None,
            Some(i18n::t("common.reset_defaults")),
            &mut reset_clicked,
            |ui| {
            let mut count = 0usize;
            if m_dl {
                count += 1;
                let default_dir = ytdlp::default_downloads_dir(&self.backend.data_dir);
                let active_dir = self.effective_download_dir();
                ui.label(
                    RichText::new(i18n::t("settings.engine.download_folder"))
                        .font(theme::medium(13.5))
                        .color(theme::text()),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new(i18n::t("settings.engine.download_folder_desc"))
                        .font(theme::regular(12.0))
                        .color(theme::text_dim()),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let has_custom = !self.download_dir.trim().is_empty();
                    let btn_reserve = if has_custom { 235.0 } else { 145.0 };
                    let edit_w = (ui.available_width() - btn_reserve).max(160.0);
                    let input_fill = if theme::is_translucent() {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 14)
                    } else {
                        Color32::from_rgb(20, 20, 23)
                    };
                    Frame::new()
                        .fill(input_fill)
                        .stroke(Stroke::new(1.0, theme::card_stroke()))
                        .corner_radius(10)
                        .inner_margin(Margin::symmetric(10, 5))
                        .show(ui, |ui| {
                            ui.add_sized(
                                Vec2::new((edit_w - 20.0).max(120.0), 22.0),
                                egui::TextEdit::singleline(&mut self.download_dir)
                                    .frame(Frame::NONE)
                                    .font(theme::regular(12.5))
                                    .hint_text(
                                        RichText::new(default_dir.display().to_string())
                                            .font(theme::regular(12.5))
                                            .color(theme::text_faint()),
                                    ),
                            );
                        });
                    if has_custom && settings_pill_btn(ui, i18n::t("common.reset"), None).clicked() {
                        self.download_dir.clear();
                    }
                    if settings_pill_btn(ui, i18n::t("common.open_folder"), Some(icon::FOLDER_OPEN))
                        .clicked()
                    {
                        let _ = std::fs::create_dir_all(&active_dir);
                        open_path_in_os(&active_dir);
                    }
                });
            }
            if m_hw {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                let prev = self.hwdec_mode;
                #[cfg(windows)]
                {
                    use crate::decoder::{self, Renderer};
                    use yt_core::codec::PreferredCodec;
                    let nvidia = decoder::nvidia_available();
                    settings_row(ui, i18n::t("settings.engine.renderer"),
                        Some(i18n::t("settings.engine.renderer_desc")), |ui| {
                            if settings_dropdown(ui, "video_renderer", 218.0, &mut self.renderer,
                                Renderer::ALL, Renderer::label)
                            {
                                self.hwdec_mode = decoder::validated(self.renderer, self.hwdec_mode);
                            }
                        });
                    settings_divider(ui);
                    let renderer = self.renderer;
                    settings_row(ui, i18n::t("settings.engine.hwdec"),
                        Some(i18n::t("settings.engine.decoder_desc")), |ui| {
                            settings_dropdown_checked(ui, "settings_hwdec", 218.0,
                                &mut self.hwdec_mode, &decoder::MODES,
                                |m| if m == HwdecMode::AutoCopy { "Auto" } else { m.label() },
                                |m| decoder::incompatible(renderer, m, nvidia));
                        });
                    settings_divider(ui);
                    settings_row(ui, i18n::t("settings.engine.codec"),
                        Some(i18n::t("settings.engine.codec_desc")), |ui| {
                            if settings_dropdown(ui, "preferred_codec", 218.0, &mut self.preferred_codec,
                                PreferredCodec::ALL, PreferredCodec::label)
                            {
                                self.preferred_codec.apply();
                                log::info!("Preferred codec changed to {:?}", self.preferred_codec);
                            }
                        });
                    if self.renderer.shared(self.hwdec_mode) != self.shared_renderer_at_start {
                        settings_divider(ui);
                        let update = self.update_downloaded_path.clone()
                            .filter(|_| self.install_update_on_exit);
                        let label = if update.is_some() {
                            i18n::t("settings.about.install_restart")
                        } else {
                            i18n::t("settings.about.restart_now")
                        };
                        settings_row(ui, i18n::t("settings.engine.renderer_restart"), None, |ui| {
                            if settings_pill_btn(ui, label, None).clicked() {
                                if let Some(path) = update {
                                    // Let the updater be the only process that relaunches us.
                                    self.trigger_install_and_restart(&path, ui.ctx());
                                } else {
                                    crate::RESTART_REQUESTED.store(true, std::sync::atomic::Ordering::Release);
                                    self.quitting_from_tray = true;
                                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                                }
                            }
                        });
                    }
                }
                #[cfg(not(windows))]
                settings_row(ui, i18n::t("settings.engine.hwdec"),
                    Some(i18n::t("settings.engine.hwdec_desc")), |ui| {
                        settings_dropdown(ui, "settings_hwdec", 252.0, &mut self.hwdec_mode,
                            [HwdecMode::AutoCopy, HwdecMode::Software], HwdecMode::label);
                    });
                if self.hwdec_mode != prev {
                    self.apply_decoder_to_players();
                    self.toast(format!("hwdec: {}", self.hwdec_mode.mpv_value()));
                }
            }
            if m_mpv {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                let discovered_dll = crate::mpv::find_libmpv(&self.backend.data_dir);
                let mpv_ready = self.mpv.is_some() || discovered_dll.is_some();
                let status_desc = if let Some(mpv) = &self.mpv {
                    let p = mpv.dll_path.display().to_string();
                    if mpv.is_audio_only() {
                        i18n::tf("settings.engine.libmpv_active_audio", &[("path", &p)])
                    } else {
                        i18n::tf("settings.engine.libmpv_active", &[("path", &p)])
                    }
                } else if let Some(path) = discovered_dll {
                    let p = path.display().to_string();
                    i18n::tf("settings.engine.libmpv_standby", &[("path", &p)])
                } else if self.downloading_mpv {
                    self.libmpv_download_progress_ui().1
                } else {
                    self.mpv_error.as_deref().map(str::to_owned).unwrap_or_else(|| {
                        if crate::mpv::LIBMPV_AUTO_DOWNLOAD {
                            i18n::t("settings.engine.libmpv_not_installed").to_owned()
                        } else {
                            crate::mpv::libmpv_install_hint().to_owned()
                        }
                    })
                };
                settings_row(
                    ui,
                    i18n::t("settings.engine.libmpv_engine"),
                    Some(&status_desc),
                    |ui| {
                        if mpv_ready {
                            settings_status_badge(
                                ui,
                                i18n::t("settings.engine.ready"),
                                crate::diag::HealthLevel::Ok,
                            );
                        } else if self.downloading_mpv {
                            let (_, _, compact_lbl) = self.libmpv_download_progress_ui();
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(
                                    RichText::new(compact_lbl)
                                        .font(theme::medium(12.0))
                                        .color(theme::text_dim()),
                                );
                            });
                        } else if !crate::mpv::LIBMPV_AUTO_DOWNLOAD {
                            settings_status_badge(
                                ui,
                                i18n::t("settings.engine.not_found"),
                                crate::diag::HealthLevel::Warn,
                            );
                        } else if settings_pill_btn(
                            ui,
                            i18n::t("settings.engine.download_libmpv"),
                            Some(icon::DOWNLOAD),
                        )
                        .clicked()
                        {
                            self.start_libmpv_download();
                        }
                    },
                );
            }
            if m_tools {
                if count > 0 {
                    settings_divider(ui);
                }
                let tools_desc = self
                    .stream_tools_status
                    .clone()
                    .unwrap_or_else(|| {
                        let ejs = crate::jsc::Solver::active_version_label(&self.backend.data_dir);
                        let ytdlp_lbl = ytdlp::installed_ytdlp_label(&self.backend.data_dir);
                        i18n::tf(
                            "settings.engine.stream_solver_desc",
                            &[("ejs", &ejs), ("ytdlp", &ytdlp_lbl)],
                        )
                    });
                settings_row(
                    ui,
                    i18n::t("settings.engine.stream_solver"),
                    Some(&tools_desc),
                    |ui| {
                        if self.updating_stream_tools {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(
                                    RichText::new(i18n::t("settings.engine.updating"))
                                        .font(theme::regular(12.0))
                                        .color(theme::text_dim()),
                                );
                            });
                        } else if settings_pill_btn(
                            ui,
                            i18n::t("settings.engine.update_tools"),
                            Some(icon::DOWNLOAD),
                        )
                        .clicked()
                        {
                            self.updating_stream_tools = true;
                            self.stream_tools_status =
                                Some(i18n::t("settings.engine.updating_tools_status").to_owned());
                            let _ = self.backend.tx.send(Request::UpdateStreamTools);
                        }
                    },
                );
            }
        });
        if reset_clicked {
            self.download_dir.clear();
            self.hwdec_mode = HwdecMode::AutoCopy;
            self.renderer = Default::default();
            self.preferred_codec = Default::default();
            self.preferred_codec.apply();
            self.apply_decoder_to_players();
            self.toast(i18n::t("settings.engine.reset_toast"));
        }
        #[cfg(windows)]
        if self.renderer.shared(self.hwdec_mode) != previous_renderer {
            self.toast(i18n::t(if self.renderer.shared(self.hwdec_mode) == self.shared_renderer_at_start {
                "settings.engine.renderer_restored"
            } else {
                "settings.engine.renderer_restart"
            }));
        }
        true
    }

    fn draw_settings_connections_group(
        &mut self,
        ui: &mut egui::Ui,
        group: &str,
        words: &[String],
    ) -> bool {
        let m_sb = settings_match(
            words,
            group,
            "SponsorBlock auto-skip sponsor intro outro interaction preview filler music highlight whitelist undo",
        );
        let m_da = settings_match(
            words,
            group,
            "DeArrow clickbait titles thumbnails branding feed cards original",
        );
        let m_ryd = settings_match(words, group, "Return YouTube Dislike counts RYD");
        if !m_sb && !m_da && !m_ryd {
            return false;
        }
        let mut reset_clicked = false;
        settings_group_frame_ex(
            ui,
            group,
            Some(i18n::t("settings.connections.subtitle")),
            Some(i18n::t("common.reset_defaults")),
            &mut reset_clicked,
            |ui| {
                let mut count = 0usize;
                if m_sb {
                    count += 1;
                    let active_watch_id = self
                        .watch
                        .as_ref()
                        .map(|w| w.id.clone())
                        .filter(|id| !id.starts_with("local:"));
                    let status_sub = if !self.sponsorblock_enabled {
                        i18n::t("settings.connections.sb_off_desc").to_owned()
                    } else {
                        let api_hint = match self.sponsorblock_last_ok {
                            Some(true) => i18n::t("settings.connections.sb_api_connected"),
                            Some(false) => i18n::t("settings.connections.sb_api_failed"),
                            None => i18n::t("settings.engine.ready"),
                        };
                        let active_rules = SponsorCategory::ALL
                            .iter()
                            .filter(|&&c| self.sponsor_action(c) != SponsorAction::Off)
                            .count();
                        let rules_s = active_rules.to_string();
                        if active_watch_id.is_some() {
                            let segs_s = self.sponsor_segments.len().to_string();
                            i18n::tf(
                                "settings.connections.sb_status_watch",
                                &[("api", api_hint), ("rules", &rules_s), ("segs", &segs_s)],
                            )
                        } else {
                            i18n::tf(
                                "settings.connections.sb_status_idle",
                                &[("api", api_hint), ("rules", &rules_s)],
                            )
                        }
                    };

                    let mut sb_toggled = false;
                    let mut sb_retry = false;
                    settings_row(ui, "SponsorBlock", Some(&status_sub), |ui| {
                        sb_toggled = settings_toggle(ui, &mut self.sponsorblock_enabled, "sb_enabled");
                        if self.sponsorblock_enabled && active_watch_id.is_some() {
                            ui.add_space(6.0);
                            if settings_pill_btn(ui, i18n::t("common.retry"), None).clicked() {
                                sb_retry = true;
                            }
                        }
                    });
                    if (sb_toggled && self.sponsorblock_enabled) || sb_retry {
                        if let Some(vid) = active_watch_id.as_deref() {
                            self.request_community_meta(vid, true, false);
                            if sb_retry {
                                self.toast(i18n::t("settings.connections.sb_refresh_toast"));
                            }
                        }
                    }

                    if self.sponsorblock_enabled {
                        ui.add_space(10.0);
                        Frame::new()
                            .fill(Color32::from_white_alpha(7))
                            .stroke(Stroke::new(1.0, Color32::from_white_alpha(18)))
                            .corner_radius(12)
                            .inner_margin(Margin::symmetric(12, 10))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                // Header + quick presets
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new(i18n::t("settings.connections.sb_category_rules"))
                                            .font(theme::semibold(12.5))
                                            .color(theme::text()),
                                    );
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(i18n::t("settings.connections.sb_colors_hint"))
                                            .font(theme::regular(11.0))
                                            .color(theme::text_dim()),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        if sb_preset_chip(
                                            ui,
                                            i18n::t("settings.connections.sb_preset_seekbar"),
                                        ) {
                                            for &cat in SponsorCategory::ALL {
                                                self.sponsorblock_rules
                                                    .insert(cat, SponsorAction::SeekbarOnly);
                                            }
                                        }
                                        if sb_preset_chip(
                                            ui,
                                            i18n::t("settings.connections.sb_preset_all_auto"),
                                        ) {
                                            for &cat in SponsorCategory::ALL {
                                                self.sponsorblock_rules.insert(
                                                    cat,
                                                    if cat.is_poi() {
                                                        SponsorAction::SeekbarOnly
                                                    } else {
                                                        SponsorAction::AutoSkip
                                                    },
                                                );
                                            }
                                        }
                                        if sb_preset_chip(
                                            ui,
                                            i18n::t("settings.connections.sb_preset_recommended"),
                                        ) {
                                            self.sponsorblock_rules =
                                                SponsorCategory::default_rules();
                                        }
                                    });
                                });

                                ui.add_space(8.0);
                                let narrow = ui.available_width() < 520.0;
                                for (idx, &cat) in SponsorCategory::ALL.iter().enumerate() {
                                    if idx > 0 {
                                        ui.add_space(5.0);
                                        let (sep_rect, _) = ui.allocate_exact_size(
                                            Vec2::new(ui.available_width(), 1.0),
                                            Sense::hover(),
                                        );
                                        ui.painter().rect_filled(
                                            sep_rect,
                                            0.0,
                                            Color32::from_white_alpha(12),
                                        );
                                        ui.add_space(5.0);
                                    }
                                    let cur = self.sponsor_action(cat);
                                    let [r, g, b] = cat.color_rgb();
                                    let dot_col = Color32::from_rgb(r, g, b);
                                    let allowed = SponsorAction::allowed_for(cat);

                                    let draw_cat_info = |ui: &mut egui::Ui| {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 8.0;
                                            let (dot_rect, _) = ui.allocate_exact_size(
                                                Vec2::new(10.0, 14.0),
                                                Sense::hover(),
                                            );
                                            let dim = if cur == SponsorAction::Off { 0.35 } else { 1.0 };
                                            ui.painter().circle_filled(
                                                dot_rect.center(),
                                                4.5,
                                                dot_col.gamma_multiply(dim),
                                            );
                                            ui.vertical(|ui| {
                                                ui.spacing_mut().item_spacing.y = 1.0;
                                                ui.label(
                                                    RichText::new(cat.label())
                                                        .font(theme::medium(12.5))
                                                        .color(if cur == SponsorAction::Off {
                                                            theme::text_dim()
                                                        } else {
                                                            theme::text()
                                                        }),
                                                );
                                                ui.label(
                                                    RichText::new(cat.description())
                                                        .font(theme::regular(11.0))
                                                        .color(theme::text_dim()),
                                                );
                                            });
                                        });
                                    };

                                    let mut next_action = cur;
                                    let draw_segmented = |ui: &mut egui::Ui, selected: &mut SponsorAction| {
                                        Frame::new()
                                            .fill(Color32::from_black_alpha(68))
                                            .stroke(Stroke::new(1.0, Color32::from_white_alpha(18)))
                                            .corner_radius(8)
                                            .inner_margin(Margin::symmetric(3, 2))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 2.0;
                                                    for &opt in allowed {
                                                        let active = *selected == opt;
                                                        let fill = if active {
                                                            if opt == SponsorAction::Off {
                                                                Color32::from_white_alpha(28)
                                                            } else {
                                                                Color32::from_rgba_unmultiplied(
                                                                    r, g, b, 52,
                                                                )
                                                            }
                                                        } else {
                                                            Color32::TRANSPARENT
                                                        };
                                                        let stroke = if active {
                                                            if opt == SponsorAction::Off {
                                                                Stroke::new(
                                                                    1.0,
                                                                    Color32::from_white_alpha(55),
                                                                )
                                                            } else {
                                                                Stroke::new(
                                                                    1.0,
                                                                    dot_col.gamma_multiply(0.85),
                                                                )
                                                            }
                                                        } else {
                                                            Stroke::NONE
                                                        };
                                                        let txt_col = if active {
                                                            Color32::WHITE
                                                        } else {
                                                            theme::text_dim()
                                                        };
                                                        let btn = ui
                                                            .add(
                                                                egui::Button::new(
                                                                    RichText::new(opt.short_label())
                                                                        .font(if active {
                                                                            theme::semibold(11.0)
                                                                        } else {
                                                                            theme::medium(11.0)
                                                                        })
                                                                        .color(txt_col),
                                                                )
                                                                .fill(fill)
                                                                .stroke(stroke)
                                                                .corner_radius(6)
                                                                .min_size(Vec2::new(44.0, 22.0)),
                                                            )
                                                            .on_hover_cursor(
                                                                CursorIcon::PointingHand,
                                                            )
                                                            .on_hover_text(opt.label());
                                                        if btn.clicked() {
                                                            *selected = opt;
                                                        }
                                                    }
                                                });
                                            });
                                    };

                                    if narrow {
                                        draw_cat_info(ui);
                                        ui.add_space(4.0);
                                        ui.horizontal(|ui| {
                                            ui.add_space(18.0);
                                            draw_segmented(ui, &mut next_action);
                                        });
                                    } else {
                                        ui.horizontal(|ui| {
                                            draw_cat_info(ui);
                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    draw_segmented(ui, &mut next_action);
                                                },
                                            );
                                        });
                                    }
                                    if next_action != cur {
                                        self.sponsorblock_rules.insert(cat, next_action);
                                    }
                                }
                            });

                        ui.add_space(10.0);
                        settings_row(
                            ui,
                            i18n::t("settings.connections.sb_skip_bg"),
                            Some(i18n::t("settings.connections.sb_skip_bg_desc")),
                            |ui| {
                                settings_toggle(ui, &mut self.sponsorblock_skip_bg, "sb_skip_bg");
                            },
                        );
                        ui.add_space(6.0);
                        settings_row(
                            ui,
                            i18n::t("settings.connections.sb_show_undo"),
                            Some(i18n::t("settings.connections.sb_show_undo_desc")),
                            |ui| {
                                settings_toggle(
                                    ui,
                                    &mut self.sponsorblock_show_undo,
                                    "sb_show_undo",
                                );
                            },
                        );

                        // Channel whitelist controls
                        ui.add_space(8.0);
                        let cur_channel = self
                            .watch
                            .as_ref()
                            .filter(|w| !w.id.starts_with("local:") && !w.channel.trim().is_empty())
                            .map(|w| (w.channel_id.clone(), w.channel.clone()));
                        settings_row(
                            ui,
                            i18n::t("settings.connections.sb_whitelist"),
                            Some(i18n::t("settings.connections.sb_whitelist_desc")),
                            |ui| {
                                if let Some((cid, cname)) = &cur_channel {
                                    let cid_str = cid.as_deref().unwrap_or("");
                                    let already =
                                        self.is_channel_whitelisted_for_sb(cid.as_deref(), cname);
                                    let short_name = truncate_label(cname, 18);
                                    if already {
                                        if settings_pill_btn(
                                            ui,
                                            &i18n::tf(
                                                "settings.connections.sb_unwhitelist",
                                                &[("name", &short_name)],
                                            ),
                                            Some(icon::X),
                                        )
                                        .clicked()
                                        {
                                            self.sponsorblock_whitelist.retain(|e| {
                                                !e.eq_ignore_ascii_case(cname)
                                                    && (cid_str.is_empty()
                                                        || !e.eq_ignore_ascii_case(cid_str))
                                            });
                                        }
                                    } else if settings_pill_btn(
                                        ui,
                                        &i18n::tf(
                                            "settings.connections.sb_add_whitelist",
                                            &[("name", &short_name)],
                                        ),
                                        None,
                                    )
                                    .clicked()
                                    {
                                        self.sponsorblock_whitelist.push(cname.clone());
                                    }
                                }
                            },
                        );
                        if !self.sponsorblock_whitelist.is_empty() {
                            ui.add_space(4.0);
                            let mut remove_idx: Option<usize> = None;
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                                for (idx, name) in self.sponsorblock_whitelist.iter().enumerate() {
                                    let chip = ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(format!("{name}  ×"))
                                                    .font(theme::medium(11.5))
                                                    .color(theme::text()),
                                            )
                                            .fill(Color32::from_white_alpha(14))
                                            .stroke(Stroke::new(
                                                1.0,
                                                Color32::from_white_alpha(24),
                                            ))
                                            .corner_radius(14)
                                            .min_size(Vec2::new(0.0, 24.0)),
                                        )
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .on_hover_text(i18n::t("settings.connections.sb_remove_whitelist_tip"));
                                    if chip.clicked() {
                                        remove_idx = Some(idx);
                                    }
                                }
                            });
                            if let Some(i) = remove_idx {
                                self.sponsorblock_whitelist.remove(i);
                            }
                        }
                    }
                }
                if m_da {
                    if count > 0 {
                        settings_divider(ui);
                    }
                    count += 1;
                    let mut changed = false;
                    let mut refresh_da = false;
                    let cur_vid = self
                        .watch
                        .as_ref()
                        .filter(|w| !w.id.starts_with("local:"))
                        .map(|w| (w.id.clone(), w.title.clone()));
                    let da_sub = if self.dearrow_enabled {
                        if let Some((vid, orig_title)) = &cur_vid {
                            if self.dearrow_inflight.contains(vid) {
                                i18n::t("settings.connections.da_fetching").to_owned()
                            } else if self.dearrow_has_title(vid, orig_title) {
                                if self.dearrow_show_original.contains(vid) {
                                    i18n::t("settings.connections.da_showing_original").to_owned()
                                } else {
                                    i18n::t("settings.connections.da_replaced").to_owned()
                                }
                            } else if !self.dearrow_cache.is_empty() {
                                let c = self.dearrow_cache.len().to_string();
                                i18n::tf("settings.connections.da_cached", &[("count", &c)])
                            } else {
                                i18n::t("settings.connections.da_desc").to_owned()
                            }
                        } else if !self.dearrow_cache.is_empty() {
                            let c = self.dearrow_cache.len().to_string();
                            i18n::tf("settings.connections.da_cached", &[("count", &c)])
                        } else {
                            i18n::t("settings.connections.da_desc").to_owned()
                        }
                    } else {
                        i18n::t("settings.connections.da_desc").to_owned()
                    };
                    settings_row(ui, "DeArrow", Some(&da_sub), |ui| {
                        changed = settings_toggle(ui, &mut self.dearrow_enabled, "dearrow");
                        if self.dearrow_enabled && cur_vid.is_some() {
                            ui.add_space(6.0);
                            if settings_pill_btn(ui, i18n::t("common.refresh"), None).clicked() {
                                refresh_da = true;
                            }
                        }
                    });
                    if self.dearrow_enabled {
                        ui.add_space(6.0);
                        let mut sub_changed = false;
                        settings_row(
                            ui,
                            i18n::t("settings.connections.da_replace_titles"),
                            Some(i18n::t("settings.connections.da_replace_titles_desc")),
                            |ui| {
                                sub_changed |=
                                    settings_toggle(ui, &mut self.dearrow_titles, "dearrow_titles");
                            },
                        );
                        ui.add_space(4.0);
                        settings_row(
                            ui,
                            i18n::t("settings.connections.da_replace_thumbs"),
                            Some(i18n::t("settings.connections.da_replace_thumbs_desc")),
                            |ui| {
                                sub_changed |= settings_toggle(
                                    ui,
                                    &mut self.dearrow_thumbnails,
                                    "dearrow_thumbnails",
                                );
                            },
                        );
                        ui.add_space(4.0);
                        settings_row(
                            ui,
                            i18n::t("settings.connections.da_feed_cards"),
                            Some(i18n::t("settings.connections.da_feed_cards_desc")),
                            |ui| {
                                sub_changed |= settings_toggle(
                                    ui,
                                    &mut self.dearrow_feed_cards,
                                    "dearrow_feed_cards",
                                );
                            },
                        );
                        if (changed || sub_changed || refresh_da) && self.dearrow_any_active() {
                            if let Some((vid, _)) = cur_vid {
                                self.request_community_meta_ex(&vid, false, refresh_da, false);
                            }
                        }
                    }
                }
                if m_ryd {
                    if count > 0 {
                        settings_divider(ui);
                    }
                    let mut changed = false;
                    let mut refresh_ryd = false;
                    let cur_vid = self
                        .watch
                        .as_ref()
                        .map(|w| (w.id.clone(), w.dislikes_text.clone()))
                        .filter(|(id, _)| !id.starts_with("local:"));
                    let ryd_sub = if self.ryd_enabled {
                        if let Some((vid, cur_dislikes)) = &cur_vid {
                            if let Some(d) = cur_dislikes {
                                i18n::tf("settings.connections.ryd_current", &[("count", d)])
                            } else if self.ryd_inflight.contains(vid) {
                                i18n::t("settings.connections.ryd_fetching").to_owned()
                            } else {
                                i18n::t("settings.connections.ryd_desc_on").to_owned()
                            }
                        } else {
                            i18n::t("settings.connections.ryd_desc_on").to_owned()
                        }
                    } else {
                        i18n::t("settings.connections.ryd_desc_off").to_owned()
                    };
                    settings_row(ui, "Return YouTube Dislike", Some(&ryd_sub), |ui| {
                        changed = settings_toggle(ui, &mut self.ryd_enabled, "ryd");
                        if self.ryd_enabled && cur_vid.is_some() {
                            ui.add_space(6.0);
                            if settings_pill_btn(ui, i18n::t("common.refresh"), None).clicked() {
                                refresh_ryd = true;
                            }
                        }
                    });
                    if changed || refresh_ryd {
                        if self.ryd_enabled {
                            let mut open_ids: Vec<String> = Vec::new();
                            if let Some(w) = &mut self.watch {
                                if !w.id.starts_with("local:") {
                                    if !refresh_ryd {
                                        if let Some(cached) = self.ryd_cache.get(&w.id) {
                                            w.dislikes_text = Some(cached.clone());
                                        } else {
                                            open_ids.push(w.id.clone());
                                        }
                                    } else {
                                        self.ryd_cache.remove(&w.id);
                                        self.ryd_inflight.remove(&w.id);
                                        open_ids.push(w.id.clone());
                                    }
                                }
                            }
                            for slot in &mut self.bg_player_tabs {
                                if let Some(w) = &mut slot.watch {
                                    if !w.id.starts_with("local:") {
                                        if let Some(cached) = self.ryd_cache.get(&w.id) {
                                            w.dislikes_text = Some(cached.clone());
                                        } else {
                                            open_ids.push(w.id.clone());
                                        }
                                    }
                                }
                            }
                            if let Some(w) = &mut self.shorts_slot.watch {
                                if !w.id.starts_with("local:") {
                                    if let Some(cached) = self.ryd_cache.get(&w.id) {
                                        w.dislikes_text = Some(cached.clone());
                                    } else {
                                        open_ids.push(w.id.clone());
                                    }
                                }
                            }
                            for vid in open_ids {
                                self.request_community_meta(&vid, false, true);
                            }
                            if refresh_ryd {
                                self.toast(i18n::t("settings.connections.ryd_refresh_toast"));
                            }
                        } else {
                            if let Some(w) = &mut self.watch {
                                w.dislikes_text = None;
                            }
                            for slot in &mut self.bg_player_tabs {
                                if let Some(w) = &mut slot.watch {
                                    w.dislikes_text = None;
                                }
                            }
                            if let Some(w) = &mut self.shorts_slot.watch {
                                w.dislikes_text = None;
                            }
                        }
                    }
                }
            },
        );
        if reset_clicked {
            self.sponsorblock_enabled = true;
            self.sponsorblock_rules = SponsorCategory::default_rules();
            self.sponsorblock_skip_bg = true;
            self.sponsorblock_show_undo = true;
            self.sponsorblock_whitelist.clear();
            self.dearrow_enabled = false;
            self.dearrow_titles = true;
            self.dearrow_thumbnails = true;
            self.dearrow_feed_cards = true;
            self.ryd_enabled = false;
            if let Some(w) = &mut self.watch {
                w.dislikes_text = None;
            }
            for slot in &mut self.bg_player_tabs {
                if let Some(w) = &mut slot.watch {
                    w.dislikes_text = None;
                }
            }
            if let Some(w) = &mut self.shorts_slot.watch {
                w.dislikes_text = None;
            }
            self.toast(i18n::t("settings.connections.reset_toast"));
        }
        true
    }

    fn draw_settings_privacy_group(
        &mut self,
        ui: &mut egui::Ui,
        group: &str,
        words: &[String],
    ) -> bool {
        let m_incog = settings_match(
            words,
            group,
            "Incognito Mode privacy history search resume watchtime pings",
        );
        let m_shorts = settings_match(
            words,
            group,
            "Hide Shorts globally shorts shelf cards home subscriptions search up next",
        );
        let m_spoilers = settings_match(
            words,
            group,
            "Title keyword spoiler filters block keywords hide titles",
        );
        let m_blocked = settings_match(
            words,
            group,
            "Blocked channels blocklist local hide channel unblock",
        );
        if !m_incog && !m_shorts && !m_spoilers && !m_blocked {
            return false;
        }
        let mut reset_clicked = false;
        settings_group_frame_ex(
            ui,
            group,
            Some(i18n::t("settings.privacy.subtitle")),
            Some(i18n::t("settings.privacy.reset_filters")),
            &mut reset_clicked,
            |ui| {
                let mut count = 0usize;
                if m_incog {
                    count += 1;
                    let mut next = self.incognito_mode;
                    settings_row(
                        ui,
                        i18n::t("settings.privacy.incognito_session"),
                        Some(i18n::t("settings.privacy.incognito_session_desc")),
                        |ui| {
                            if settings_toggle(ui, &mut next, "privacy_incognito") {
                                self.incognito_mode = next;
                                if next {
                                    self.toast(i18n::t("settings.privacy.incognito_on"));
                                } else {
                                    self.toast(i18n::t("settings.privacy.incognito_off"));
                                }
                            }
                        },
                    );
                }
                if m_shorts {
                    if count > 0 {
                        settings_divider(ui);
                    }
                    count += 1;
                    settings_row(
                        ui,
                        i18n::t("settings.privacy.hide_shorts"),
                        Some(i18n::t("settings.privacy.hide_shorts_desc")),
                        |ui| {
                            if settings_toggle(ui, &mut self.hide_shorts, "privacy_hide_shorts") {
                                if self.hide_shorts {
                                    self.toast(i18n::t("settings.privacy.shorts_hidden_toast"));
                                } else {
                                    self.toast(i18n::t("settings.privacy.shorts_visible_toast"));
                                }
                            }
                        },
                    );
                }
                if m_spoilers {
                    if count > 0 {
                        settings_divider(ui);
                    }
                    count += 1;
                    settings_row(
                        ui,
                        i18n::t("settings.privacy.spoiler_filters"),
                        Some(i18n::t("settings.privacy.spoiler_filters_desc")),
                        |ui| {
                            let mut submit = false;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                let resp = Frame::new()
                                    .fill(theme::surface())
                                    .stroke(Stroke::new(1.0, theme::card_stroke()))
                                    .corner_radius(8)
                                    .inner_margin(Margin::symmetric(8, 5))
                                    .show(ui, |ui| {
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.title_filter_input)
                                                .hint_text(i18n::t("settings.privacy.spoiler_hint"))
                                                .desired_width(176.0)
                                                .frame(Frame::NONE),
                                        )
                                    })
                                    .inner;
                                if resp.lost_focus()
                                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                                {
                                    submit = true;
                                }
                                if settings_pill_btn(ui, i18n::t("common.add"), None).clicked() {
                                    submit = true;
                                }
                            });
                            if submit {
                                let parsed = crate::model::parse_filter_keywords(
                                    &self.title_filter_input,
                                );
                                let mut added = 0usize;
                                for kw in parsed {
                                    if !self
                                        .title_filter_keywords
                                        .iter()
                                        .any(|k| k.eq_ignore_ascii_case(&kw))
                                    {
                                        self.title_filter_keywords.push(kw);
                                        added += 1;
                                    }
                                }
                                self.title_filter_input.clear();
                                if added > 0 {
                                    let c = added.to_string();
                                    let key = if added == 1 {
                                        "settings.privacy.added_keywords_one"
                                    } else {
                                        "settings.privacy.added_keywords_many"
                                    };
                                    self.toast(i18n::tf(key, &[("count", &c)]));
                                }
                            }
                        },
                    );
                    if !self.title_filter_keywords.is_empty() {
                        ui.add_space(6.0);
                        let mut remove_idx: Option<usize> = None;
                        let mut clear_all = false;
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                            for (idx, kw) in self.title_filter_keywords.iter().enumerate() {
                                let chip = ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(format!("{kw}  ×"))
                                                .font(theme::medium(11.5))
                                                .color(theme::text()),
                                        )
                                        .fill(Color32::from_white_alpha(14))
                                        .stroke(Stroke::new(1.0, Color32::from_white_alpha(24)))
                                        .corner_radius(14)
                                        .min_size(Vec2::new(0.0, 24.0)),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text(i18n::t("settings.privacy.remove_keyword_tip"));
                                if chip.clicked() {
                                    remove_idx = Some(idx);
                                }
                            }
                            if self.title_filter_keywords.len() >= 2
                                && settings_pill_btn(
                                    ui,
                                    i18n::t("common.clear_all"),
                                    Some(icon::TRASH_2),
                                )
                                .clicked()
                            {
                                clear_all = true;
                            }
                        });
                        if clear_all {
                            self.title_filter_keywords.clear();
                            self.toast(i18n::t("settings.privacy.cleared_keywords_toast"));
                        } else if let Some(i) = remove_idx {
                            self.title_filter_keywords.remove(i);
                        }
                    }
                }
                if m_blocked {
                    if count > 0 {
                        settings_divider(ui);
                    }
                    settings_row(
                        ui,
                        i18n::t("settings.privacy.blocked_channels"),
                        Some(i18n::t("settings.privacy.blocked_channels_desc")),
                        |ui| {
                            let mut submit = false;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                let resp = Frame::new()
                                    .fill(theme::surface())
                                    .stroke(Stroke::new(1.0, theme::card_stroke()))
                                    .corner_radius(8)
                                    .inner_margin(Margin::symmetric(8, 5))
                                    .show(ui, |ui| {
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.block_channel_input)
                                                .hint_text(i18n::t("settings.privacy.blocked_hint"))
                                                .desired_width(176.0)
                                                .frame(Frame::NONE),
                                        )
                                    })
                                    .inner;
                                if resp.lost_focus()
                                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                                {
                                    submit = true;
                                }
                                if settings_pill_btn(ui, i18n::t("common.block"), None).clicked() {
                                    submit = true;
                                }
                            });
                            if submit {
                                let raw = self.block_channel_input.trim().to_string();
                                if !raw.is_empty() {
                                    let looks_like_id = raw.starts_with("UC")
                                        && raw.len() >= 20
                                        && !raw.contains(char::is_whitespace);
                                    let entry = crate::model::BlockedChannel {
                                        channel_id: if looks_like_id {
                                            Some(raw.clone())
                                        } else {
                                            None
                                        },
                                        name: raw,
                                    };
                                    self.block_channel_input.clear();
                                    self.block_channel_entry(entry);
                                }
                            }
                        },
                    );
                    ui.add_space(6.0);
                    if self.blocked_channels.is_empty() {
                        ui.label(
                            RichText::new(i18n::t("settings.privacy.no_blocked_yet"))
                                .font(theme::regular(11.5))
                                .color(theme::text_dim()),
                        );
                    } else {
                        let mut remove_idx: Option<usize> = None;
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                            for (idx, ch) in self.blocked_channels.iter().enumerate() {
                                let label = format!("{}  ×", truncate_label(&ch.name, 26));
                                let display = match &ch.channel_id {
                                    Some(cid) => format!("{} ({cid})", ch.name),
                                    None => ch.name.clone(),
                                };
                                let tip = i18n::tf(
                                    "settings.privacy.unblock_tip",
                                    &[("name", &display)],
                                );
                                let chip = ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(label)
                                                .font(theme::medium(11.5))
                                                .color(theme::text()),
                                        )
                                        .fill(Color32::from_white_alpha(14))
                                        .stroke(Stroke::new(1.0, Color32::from_white_alpha(24)))
                                        .corner_radius(14)
                                        .min_size(Vec2::new(0.0, 24.0)),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text(tip);
                                if chip.clicked() {
                                    remove_idx = Some(idx);
                                }
                            }
                        });
                        if let Some(i) = remove_idx {
                            let removed = self.blocked_channels.remove(i);
                            self.toast(i18n::tf(
                                "settings.privacy.unblocked_toast",
                                &[("name", &removed.name)],
                            ));
                        }
                    }
                }
            },
        );
        if reset_clicked {
            self.incognito_mode = false;
            self.hide_shorts = false;
            self.title_filter_keywords.clear();
            self.title_filter_input.clear();
            self.blocked_channels.clear();
            self.block_channel_input.clear();
            self.toast(i18n::t("settings.privacy.reset_toast"));
        }
        true
    }

    fn draw_settings_shortcuts_group(
        &mut self,
        ui: &mut egui::Ui,
        group: &str,
        words: &[String],
    ) -> bool {
        let slots: Vec<crate::model::ShortcutSlot> = crate::model::ShortcutSlot::ALL
            .iter()
            .copied()
            .filter(|slot| {
                let hay = format!(
                    "{} {}",
                    slot.label(),
                    self.shortcuts.get(*slot).display()
                );
                settings_match(words, group, &hay)
            })
            .collect();
        if slots.is_empty() {
            return false;
        }
        let mut reset_clicked = false;
        settings_group_frame_ex(
            ui,
            group,
            Some(i18n::t("settings.shortcuts.subtitle")),
            Some(i18n::t("common.reset_defaults")),
            &mut reset_clicked,
            |ui| {
                for (idx, slot) in slots.into_iter().enumerate() {
                    if idx > 0 {
                        settings_divider(ui);
                    }
                    let listening = self.rebinding_shortcut == Some(slot);
                    settings_row_compact(ui, slot.label(), None, |ui| {
                        let label = if listening {
                            i18n::t("settings.shortcuts.press_key").to_owned()
                        } else {
                            self.shortcuts.get(slot).display()
                        };
                        let btn = egui::Button::new(
                            RichText::new(label)
                                .font(theme::medium(12.5))
                                .color(if listening {
                                    Color32::WHITE
                                } else {
                                    theme::text()
                                }),
                        )
                        .min_size(Vec2::new(118.0, 30.0))
                        .fill(if listening {
                            theme::yt_blue()
                        } else if theme::is_translucent() {
                            Color32::from_rgba_unmultiplied(255, 255, 255, 20)
                        } else {
                            theme::chip()
                        })
                        .stroke(Stroke::new(
                            1.0,
                            if listening {
                                theme::yt_blue()
                            } else {
                                theme::card_stroke()
                            },
                        ))
                        .corner_radius(10);
                        if ui.add(btn).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            self.rebinding_shortcut = if listening { None } else { Some(slot) };
                        }
                    });
                }
            },
        );
        if reset_clicked {
            self.shortcuts = crate::model::ShortcutConfig::default();
            self.rebinding_shortcut = None;
            self.toast(i18n::t("settings.shortcuts.reset_toast"));
        }
        true
    }

    fn draw_settings_diagnostics_group(
        &mut self,
        ui: &mut egui::Ui,
        group: &str,
        words: &[String],
    ) -> bool {
        let matched = settings_match(
            words,
            group,
            "Health Diagnostics status libmpv yt-dlp QuickJS EJS WebView2 PO Token SponsorBlock API cache storage logs copy report",
        );
        if !matched {
            return false;
        }
        if self.diagnostics_snapshot.is_none() && !self.diagnostics_loading {
            self.diagnostics_loading = true;
            let _ = self.backend.tx.send(Request::RunDiagnostics);
        }

        let mut rerun_clicked = false;
        let platform = format!("{}/{}", std::env::consts::OS, std::env::consts::ARCH);
        let sub = match &self.diagnostics_snapshot {
            Some(snap) => i18n::tf(
                "settings.diagnostics.subtitle_checked",
                &[
                    ("ver", env!("CARGO_PKG_VERSION")),
                    ("platform", &platform),
                    ("at", &snap.checked_at),
                ],
            ),
            None => i18n::tf(
                "settings.diagnostics.subtitle_checking",
                &[("ver", env!("CARGO_PKG_VERSION")), ("platform", &platform)],
            ),
        };

        settings_group_frame_ex(
            ui,
            group,
            Some(&sub),
            if self.diagnostics_loading {
                None
            } else {
                Some(i18n::t("settings.diagnostics.rerun"))
            },
            &mut rerun_clicked,
            |ui| {
                if self.diagnostics_loading && self.diagnostics_snapshot.is_none() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(i18n::t("settings.diagnostics.running"))
                                .font(theme::regular(13.0))
                                .color(theme::text_dim()),
                        );
                    });
                    return;
                }

                let Some(snap) = self.diagnostics_snapshot.clone() else {
                    return;
                };

                // Enrich libmpv & WebView checks with live UI runtime state
                let mut mpv_item = snap.libmpv.clone();
                if let Some(mpv) = &self.mpv {
                    mpv_item.status = if mpv.is_audio_only() {
                        i18n::t("settings.diagnostics.mpv_active_audio").into()
                    } else {
                        i18n::t("settings.diagnostics.mpv_active").into()
                    };
                    mpv_item.detail = format!(
                        "{} · hwdec={}",
                        mpv.dll_path.display(),
                        self.hwdec_mode.mpv_value()
                    );
                    mpv_item.level = crate::diag::HealthLevel::Ok;
                } else if mpv_item.level == crate::diag::HealthLevel::Ok {
                    mpv_item.status = i18n::t("settings.diagnostics.mpv_standby").into();
                    mpv_item.detail = format!(
                        "{} · hwdec={}",
                        mpv_item.detail,
                        self.hwdec_mode.mpv_value()
                    );
                    mpv_item.level = crate::diag::HealthLevel::Info;
                }

                let mut wv_item = snap.webview.clone();
                wv_item.detail = i18n::tf(
                    "settings.diagnostics.wv_pot_mode",
                    &[
                        ("detail", &wv_item.detail),
                        ("mode", self.po_token_mode.label()),
                    ],
                );

                let checks = [
                    mpv_item,
                    snap.ytdlp.clone(),
                    snap.quickjs.clone(),
                    wv_item,
                    snap.sponsorblock.clone(),
                ];

                for (idx, item) in checks.iter().enumerate() {
                    if idx > 0 {
                        settings_divider(ui);
                    }
                    settings_row_compact(ui, &item.name, Some(&item.detail), |ui| {
                        settings_status_badge(ui, &item.status, item.level);
                    });
                }

                settings_divider(ui);

                // Cache & Storage Usage card
                let cache = &snap.cache;
                let total_sz = crate::diag::format_bytes(cache.total_bytes);
                let cache_sub = i18n::tf(
                    "settings.diagnostics.cache_sub",
                    &[("size", &total_sz)],
                );
                settings_row_ex(
                    ui,
                    i18n::t("settings.diagnostics.cache_storage"),
                    Some(&cache_sub),
                    620.0,
                    315.0,
                    |ui| {
                    if settings_pill_btn(
                        ui,
                        i18n::t("settings.diagnostics.open_data_folder"),
                        Some(icon::FOLDER_OPEN),
                    )
                    .clicked()
                    {
                        open_path_in_os(&self.backend.data_dir);
                    }
                    if self.diagnostics_clearing_cache {
                        ui.spinner();
                    } else if settings_pill_btn(
                        ui,
                        i18n::t("settings.diagnostics.clear_temp_cache"),
                        Some(icon::TRASH_2),
                    )
                    .on_hover_text(i18n::t("settings.diagnostics.clear_temp_cache_tip"))
                    .clicked()
                    {
                        self.diagnostics_clearing_cache = true;
                        let _ = self.backend.tx.send(Request::ClearTempCaches);
                    }
                });

                ui.add_space(10.0);
                Frame::new()
                    .fill(Color32::from_white_alpha(7))
                    .stroke(Stroke::new(1.0, Color32::from_white_alpha(18)))
                    .corner_radius(12)
                    .inner_margin(Margin::symmetric(12, 10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let log_sz = crate::diag::format_bytes(cache.logs_bytes);
                        let stalls_s = cache.hang_log_lines.to_string();
                        let crash_s = if cache.crash_log_exists {
                            i18n::t("settings.diagnostics.crash_present")
                        } else {
                            ""
                        };
                        let rows = [
                            (
                                i18n::t("settings.diagnostics.row_playback_cache"),
                                crate::diag::format_bytes(cache.playback_cache_bytes),
                            ),
                            (
                                i18n::t("settings.diagnostics.row_ytdlp_cache"),
                                crate::diag::format_bytes(cache.ytdlp_cache_bytes),
                            ),
                            (
                                i18n::t("settings.diagnostics.row_ejs"),
                                crate::diag::format_bytes(cache.ejs_bytes),
                            ),
                            (
                                i18n::t("settings.diagnostics.row_webview"),
                                crate::diag::format_bytes(cache.webview_bytes),
                            ),
                            (
                                i18n::t("settings.diagnostics.row_logs"),
                                i18n::tf(
                                    "settings.diagnostics.logs_value",
                                    &[
                                        ("size", &log_sz),
                                        ("stalls", &stalls_s),
                                        ("crash", crash_s),
                                    ],
                                ),
                            ),
                        ];
                        for (i, (label, value)) in rows.iter().enumerate() {
                            if i > 0 {
                                ui.add_space(5.0);
                                let (sep_rect, _) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 1.0),
                                    Sense::hover(),
                                );
                                ui.painter()
                                    .rect_filled(sep_rect, 0.0, Color32::from_white_alpha(12));
                                ui.add_space(5.0);
                            }
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(*label)
                                        .font(theme::medium(12.5))
                                        .color(theme::text()),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(value)
                                                .font(theme::medium(12.0))
                                                .color(theme::text_dim()),
                                        )
                                        .truncate(),
                                    );
                                });
                            });
                        }
                    });

                settings_divider(ui);

                // Logs & 1-click Copy Report
                let log_path = self.backend.data_dir.join("app.log");
                let log_sub = if cache.app_log_exists {
                    let lp = log_path.display().to_string();
                    i18n::tf("settings.diagnostics.log_file", &[("path", &lp)])
                } else {
                    i18n::t("settings.diagnostics.no_app_log").to_owned()
                };
                settings_row_ex(
                    ui,
                    i18n::t("settings.diagnostics.report_logs"),
                    Some(&log_sub),
                    740.0,
                    425.0,
                    |ui| {
                    if settings_pill_btn(
                        ui,
                        i18n::t("settings.diagnostics.copy_report"),
                        Some(icon::COPY),
                    )
                    .clicked()
                    {
                        let open_tabs =
                            usize::from(self.watch.is_some()) + self.bg_player_tabs.len();
                        let runtime = vec![
                            (i18n::t("settings.diagnostics.signed_in"), self.signed_in.to_string()),
                            (i18n::t("settings.diagnostics.tv_link"), self.tv_auth_linked.to_string()),
                            (i18n::t("settings.diagnostics.active_tabs"), open_tabs.to_string()),
                            ("hwdec", self.hwdec_mode.mpv_value().to_owned()),
                            #[cfg(windows)]
                            ("Renderer preference", self.renderer.label().to_owned()),
                            #[cfg(windows)]
                            ("Active renderer", self.mpv.as_ref().map_or("—", |m| m.renderer_label(self.playback.native_window)).to_owned()),
                            #[cfg(windows)]
                            ("Active decoder", self.playback.hwdec.clone()),
                            #[cfg(windows)]
                            ("Preferred codec", self.preferred_codec.label().to_owned()),
                            #[cfg(windows)]
                            ("Active codec", self.playback.video_codec.clone()),
                            (i18n::t("settings.diagnostics.po_token_mode"), self.po_token_mode.label().to_owned()),
                            (
                                i18n::t("settings.diagnostics.row_sb_da_ryd"),
                                format!(
                                    "{} / {} / {}",
                                    self.sponsorblock_enabled,
                                    self.dearrow_enabled,
                                    self.ryd_enabled
                                ),
                            ),
                        ];
                        let report = crate::diag::build_diagnostics_report(&snap, &runtime);
                        ui.ctx().copy_text(report);
                        self.toast(i18n::t("settings.diagnostics.copied_report_toast"));
                    }
                    if cache.app_log_exists
                        && settings_pill_btn(
                            ui,
                            i18n::t("settings.diagnostics.open_app_log"),
                            Some(icon::LINK),
                        )
                        .clicked()
                    {
                        open_path_in_os(&log_path);
                    }
                    let log_toggle_lbl = if self.diagnostics_show_logs {
                        i18n::t("settings.diagnostics.hide_logs")
                    } else {
                        i18n::t("settings.diagnostics.preview_logs")
                    };
                    if settings_pill_btn(ui, log_toggle_lbl, None).clicked() {
                        self.diagnostics_show_logs = !self.diagnostics_show_logs;
                    }
                });

                if self.diagnostics_show_logs {
                    ui.add_space(10.0);
                    let log_h = (ui.available_height() - 18.0).clamp(260.0, 520.0);
                    Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(12, 12, 14, 224))
                        .stroke(Stroke::new(1.0, Color32::from_white_alpha(20)))
                        .corner_radius(10)
                        .inner_margin(Margin {
                            left: 12,
                            right: 4,
                            top: 8,
                            bottom: 8,
                        })
                        .show(ui, |ui| {
                            let inner_w = ui.available_width().max(200.0);
                            ui.set_width(inner_w);
                            ScrollArea::vertical()
                                .id_salt("diagnostics_log_preview")
                                .auto_shrink([false, false])
                                .min_scrolled_height(log_h)
                                .max_height(log_h)
                                .stick_to_bottom(true)
                                .show(ui, |ui| {
                                    ui.set_width((inner_w - 14.0).max(160.0));
                                    let text = if snap.recent_log_tail.trim().is_empty() {
                                        i18n::t("settings.diagnostics.no_recent_logs")
                                    } else {
                                        snap.recent_log_tail.trim()
                                    };
                                    crate::ui::cards::draw_selectable_label(
                                        ui,
                                        "diag_recent_logs",
                                        text,
                                        egui::FontId::monospace(11.0),
                                        theme::text_dim(),
                                    );
                                });
                        });
                }
            },
        );

        if rerun_clicked {
            self.diagnostics_loading = true;
            let _ = self.backend.tx.send(Request::RunDiagnostics);
            self.toast(i18n::t("settings.diagnostics.refreshing_toast"));
        }
        true
    }
}

pub(super) fn open_path_in_os(path: &std::path::Path) {
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(path).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(path).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(path).spawn();
}

pub(super) fn settings_match(words: &[String], group: &str, text: &str) -> bool {
    if words.is_empty() {
        return true;
    }
    let hay = format!("{} {}", group.to_lowercase(), text.to_lowercase());
    words.iter().all(|w| hay.contains(w.as_str()))
}

pub(super) fn settings_match_keys(
    words: &[String],
    group: &str,
    keys: &[&'static str],
    extra: &str,
) -> bool {
    if words.is_empty() {
        return true;
    }
    let mut hay = String::with_capacity(group.len() + extra.len() + keys.len() * 32);
    hay.push_str(&group.to_lowercase());
    for k in keys {
        hay.push(' ');
        hay.push_str(&i18n::t(k).to_lowercase());
        hay.push(' ');
        hay.push_str(&i18n::en_fallback(k).to_lowercase());
    }
    if !extra.is_empty() {
        hay.push(' ');
        hay.push_str(&extra.to_lowercase());
    }
    words.iter().all(|w| hay.contains(w.as_str()))
}

fn settings_tab_icon(tab: SettingsTab) -> char {
    match tab {
        SettingsTab::General => icon::SETTINGS,
        SettingsTab::Account => icon::CIRCLE_USER,
        SettingsTab::Playback => icon::PLAY,
        SettingsTab::Ai => icon::SPARKLES,
        SettingsTab::Appearance => icon::LIBRARY,
        SettingsTab::Engine => icon::DOWNLOAD,
        SettingsTab::Connections => icon::LINK,
        SettingsTab::Privacy => icon::HISTORY,
        SettingsTab::Data => icon::FOLDER_OPEN,
        SettingsTab::Shortcuts => icon::COMPASS,
        SettingsTab::Diagnostics => icon::RADIO,
        SettingsTab::About => icon::SPARKLES,
    }
}

fn settings_group_icon(title: &str) -> char {
    for tab in SettingsTab::ALL {
        if title == tab.label() {
            return settings_tab_icon(tab);
        }
    }
    match title {
        "General" => icon::SETTINGS,
        "Account" => icon::CIRCLE_USER,
        "Playback" => icon::PLAY,
        "AI & Auto-Cut" => icon::SPARKLES,
        "Appearance" => icon::LIBRARY,
        "Downloads & Engine" | "Engine & Storage" | "Engine" => icon::DOWNLOAD,
        "Connections" => icon::LINK,
        "Filters & Privacy" => icon::HISTORY,
        "Backup & Data" => icon::FOLDER_OPEN,
        "Keyboard shortcuts" | "Shortcuts" => icon::COMPASS,
        "Health & Diagnostics" => icon::RADIO,
        "About & Updates" => icon::SPARKLES,
        _ => icon::SETTINGS,
    }
}

pub(super) fn settings_group_frame(
    ui: &mut egui::Ui,
    title: &str,
    subtitle: Option<&str>,
    add: impl FnOnce(&mut egui::Ui),
) {
    let mut ignored = false;
    settings_group_frame_ex(ui, title, subtitle, None, &mut ignored, add);
}

pub(super) fn settings_group_frame_ex(
    ui: &mut egui::Ui,
    title: &str,
    subtitle: Option<&str>,
    header_action: Option<&str>,
    header_action_clicked: &mut bool,
    add: impl FnOnce(&mut egui::Ui),
) {
    Frame::new()
        .fill(theme::card_fill())
        .stroke(Stroke::new(1.0, theme::card_stroke()))
        .corner_radius(14)
        .inner_margin(Margin::symmetric(18, 16))
        .show(ui, |ui| {
            let card_inner_w = ui.available_width();
            ui.set_width(card_inner_w);
            let action_reserve = if header_action.is_some() { 122.0 } else { 0.0 };
            let text_w = (card_inner_w - 40.0 - action_reserve).max(80.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let (badge_rect, _) =
                    ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                ui.painter().rect_filled(
                    badge_rect,
                    8.0,
                    theme::yt_blue().gamma_multiply(0.16),
                );
                theme::draw_icon_centered(
                    ui.painter(),
                    badge_rect.center(),
                    settings_group_icon(title),
                    15.0,
                    theme::yt_blue(),
                );
                let title_layout = if subtitle.is_some() {
                    Layout::top_down(Align::LEFT)
                } else {
                    Layout::left_to_right(Align::Center)
                };
                ui.allocate_ui_with_layout(
                    Vec2::new(text_w, 30.0),
                    title_layout,
                    |ui| {
                        if subtitle.is_some() {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(title)
                                            .font(theme::semibold(15.5))
                                            .color(theme::text()),
                                    )
                                    .wrap(),
                                );
                                if let Some(sub) = subtitle {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(sub)
                                                .font(theme::regular(12.0))
                                                .color(theme::text_dim()),
                                        )
                                        .wrap(),
                                    );
                                }
                            });
                        } else {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(title)
                                        .font(theme::semibold(15.5))
                                        .color(theme::text()),
                                )
                                .wrap(),
                            );
                        }
                    },
                );
                if let Some(act_lbl) = header_action {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(act_lbl)
                                        .font(theme::medium(11.5))
                                        .color(theme::text_dim()),
                                )
                                .fill(Color32::from_white_alpha(10))
                                .stroke(Stroke::new(1.0, Color32::from_white_alpha(20)))
                                .corner_radius(14)
                                .min_size(Vec2::new(0.0, 26.0)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            *header_action_clicked = true;
                        }
                    });
                }
            });
            settings_divider(ui);
            add(ui);
        });
}

pub(super) fn settings_divider(ui: &mut egui::Ui) {
    ui.add_space(10.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    let line_col = if theme::is_translucent() {
        Color32::from_white_alpha(20)
    } else {
        Color32::from_rgb(42, 42, 46)
    };
    ui.painter().rect_filled(rect, 0.0, line_col);
    ui.add_space(10.0);
}

fn tab_colors(ui: &mut egui::Ui, options: &mut TabGlow) {
    use crate::model::{AccentPreset, format_hex_rgb, parse_hex_rgb};
    use crate::ui::TabColor;
    ui.label(RichText::new(i18n::t("settings.appearance.tab_color")).font(theme::medium(13.5)));
    ui.horizontal_wrapped(|ui| {
        for (source, label) in [
            (TabColor::Video, "settings.appearance.tab_video"),
            (TabColor::Accent, "settings.appearance.tab_accent"),
            (TabColor::Custom, "settings.appearance.tab_custom"),
        ] {
            if ui.selectable_label(options.source == source, i18n::t(label)).clicked() {
                options.source = source;
            }
        }
    });
    if options.source != TabColor::Custom {
        return;
    }
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        let before = options.custom;
        for preset in AccentPreset::ALL {
            if matches!(preset, AccentPreset::Default | AccentPreset::Custom) {
                continue;
            }
            let rgb = preset.swatch_rgb(theme::is_dark(), options.custom);
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
            if response.clicked() {
                options.custom = rgb;
            }
            ui.painter().circle_filled(rect.center(), 10.0, Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
            if options.custom == rgb || response.hovered() || response.has_focus() {
                ui.painter().circle_stroke(rect.center(), 12.0, Stroke::new(1.5, theme::text()));
            }
            response.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(preset.label());
        }
        ui.color_edit_button_srgb(&mut options.custom);
        let id = ui.make_persistent_id("tab_color_hex");
        let mut hex = if before == options.custom && ui.memory(|m| m.has_focus(id)) {
            ui.data(|d| d.get_temp::<String>(id))
        } else {
            None
        }.unwrap_or_else(|| format_hex_rgb(options.custom));
        let edit = ui.add(egui::TextEdit::singleline(&mut hex).id(id).desired_width(84.0).char_limit(7));
        if edit.changed() && let Some(rgb) = parse_hex_rgb(&hex) {
            options.custom = rgb;
        }
        if edit.has_focus() {
            ui.data_mut(|d| d.insert_temp(id, hex));
        }
    });
}

fn tab_style_cards(ui: &mut egui::Ui, options: &mut TabGlow) {
    use crate::ui::TabStyle;
    use crate::ui::watch::tab_ambient;
    use egui::{Align2, vec2};
    let styles = [
        (TabStyle::Classic, "Classic"),
        (TabStyle::BottomGlow, "Bottom Glow"),
        (TabStyle::Glass, "Frosted Glass"),
        (TabStyle::Ambient, "Ambient"),
        (TabStyle::Aurora, "Aurora"),
    ];
    let width = ui.available_width();
    let columns = if width >= 642.0 {
        5
    } else if width >= 384.0 {
        3
    } else if width >= 250.0 {
        2
    } else {
        1
    };
    let card_w = ((width + 8.0) / columns as f32 - 8.0).floor();
    for row in styles.chunks(columns) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for &(style, name) in row {
                let (rect, response) = ui.allocate_exact_size(vec2(card_w, 84.0), Sense::click());
                let response = response.on_hover_cursor(CursorIcon::PointingHand);
                if response.clicked() {
                    options.style = style;
                }
                let selected = options.style == style;
                response.widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, name)
                });
                let painter = ui.painter();
                let accent = theme::yt_blue();
                let fill = if response.hovered() {
                    theme::chip_hover()
                } else {
                    theme::chip()
                };
                painter.rect_filled(rect, 10.0, fill);
                let stroke = if selected || response.has_focus() {
                    Stroke::new(1.5, accent)
                } else {
                    Stroke::new(1.0, theme::border())
                };
                painter.rect_stroke(rect, 10.0, stroke, egui::StrokeKind::Inside);
                let center = pos2(rect.center().x, rect.top() + 31.0);
                let tab =
                    Rect::from_center_size(center, vec2((card_w - 46.0).clamp(52.0, 120.0), 26.0));
                {
                    let bar = Rect::from_min_max(
                        pos2(rect.left() + 5.0, tab.top() - 10.0),
                        pos2(rect.right() - 5.0, tab.top()),
                    );
                    painter.rect_filled(bar, egui::CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 }, theme::joined_tab_bg());
                }
                let pair = [
                    Color32::from_rgb(48, 175, 255),
                    Color32::from_rgb(243, 91, 192),
                ];
                painter.add(tab_ambient::surface(
                    tab,
                    true,
                    1.0,
                    pair,
                    TabGlow { style, ..*options },
                    true,
                ));
                painter.rect_filled(
                    Rect::from_center_size(center - vec2(6.0, 0.0), vec2(tab.width() * 0.48, 3.0)),
                    2.0,
                    theme::text().gamma_multiply(0.72),
                );
                painter.text(
                    tab.right_center() - vec2(11.0, 0.0),
                    Align2::CENTER_CENTER,
                    icon::X,
                    theme::icon_font(10.0),
                    theme::text_dim(),
                );
                if selected {
                    let check = rect.right_top() + vec2(-13.0, 13.0);
                    painter.circle_filled(check, 7.0, accent);
                    painter.text(
                        check,
                        Align2::CENTER_CENTER,
                        icon::CHECK,
                        theme::icon_font(10.0),
                        theme::on_accent(),
                    );
                }
                painter.text(
                    pos2(center.x, rect.bottom() - 17.0),
                    Align2::CENTER_CENTER,
                    name,
                    theme::medium(12.0),
                    if selected {
                        theme::text()
                    } else {
                        theme::text_dim()
                    },
                );
            }
        });
    }
}

pub(super) fn settings_row(
    ui: &mut egui::Ui,
    title: &str,
    desc: Option<&str>,
    control: impl FnOnce(&mut egui::Ui),
) {
    settings_row_ex(ui, title, desc, 420.0, 205.0, control);
}

pub(super) fn settings_row_compact(
    ui: &mut egui::Ui,
    title: &str,
    desc: Option<&str>,
    control: impl FnOnce(&mut egui::Ui),
) {
    settings_row_ex(ui, title, desc, 280.0, 148.0, control);
}

pub(super) fn settings_row_ex(
    ui: &mut egui::Ui,
    title: &str,
    desc: Option<&str>,
    stack_below_w: f32,
    control_reserve: f32,
    control: impl FnOnce(&mut egui::Ui),
) {
    let total_w = ui.available_width();
    if total_w < stack_below_w {
        // Fluid vertical stack only when the card is genuinely too narrow for inline layout
        ui.vertical(|ui| {
            ui.set_width(total_w);
            ui.add(
                egui::Label::new(
                    RichText::new(title)
                        .font(theme::medium(13.5))
                        .color(theme::text()),
                )
                .wrap(),
            );
            if let Some(d) = desc {
                ui.add_space(2.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(d)
                            .font(theme::regular(12.0))
                            .color(theme::text_dim()),
                    )
                    .wrap(),
                );
            }
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                control(ui);
            });
        });
        return;
    }

    let label_w = (total_w - control_reserve).max(120.0);
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(label_w, 0.0),
            Layout::top_down(Align::LEFT),
            |ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(title)
                            .font(theme::medium(13.5))
                            .color(theme::text()),
                    )
                    .wrap(),
                );
                if let Some(d) = desc {
                    ui.add_space(2.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(d)
                                .font(theme::regular(12.0))
                                .color(theme::text_dim()),
                        )
                        .wrap(),
                    );
                }
            },
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            control(ui);
        });
    });
}

pub(super) fn settings_toggle(ui: &mut egui::Ui, value: &mut bool, id_salt: &str) -> bool {
    let desired = Vec2::new(40.0, 22.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let clicked = resp.clicked();
    if clicked {
        *value = !*value;
    }
    let t = ui.ctx().animate_bool_with_time(
        egui::Id::unique(("settings_switch", id_salt)),
        *value,
        0.16,
    );
    let off_col = if theme::is_translucent() {
        Color32::from_white_alpha(38)
    } else {
        theme::chip_hover()
    };
    let on_col = theme::yt_blue();
    let fill = Color32::from_rgb(
        (off_col.r() as f32 + (on_col.r() as f32 - off_col.r() as f32) * t).round() as u8,
        (off_col.g() as f32 + (on_col.g() as f32 - off_col.g() as f32) * t).round() as u8,
        (off_col.b() as f32 + (on_col.b() as f32 - off_col.b() as f32) * t).round() as u8,
    );
    ui.painter().rect_filled(rect, 11.0, fill);
    let knob_x = rect.left() + 11.0 + t * (rect.width() - 22.0);
    let knob_col = if t > 0.5 && theme::on_accent() != Color32::WHITE {
        let luma = (0.299 * on_col.r() as f32 + 0.587 * on_col.g() as f32 + 0.114 * on_col.b() as f32) / 255.0;
        if luma > 0.72 {
            Color32::from_rgb(20, 20, 22)
        } else {
            Color32::WHITE
        }
    } else {
        Color32::WHITE
    };
    ui.painter()
        .circle_filled(pos2(knob_x, rect.center().y), 8.0, knob_col);
    clicked
}

pub(super) fn settings_pill_btn(ui: &mut egui::Ui, label: &str, ico: Option<char>) -> egui::Response {
    let text = match ico {
        Some(c) => format!("{c}  {label}"),
        None => label.to_owned(),
    };
    let fill = if theme::is_translucent() {
        Color32::from_rgba_unmultiplied(255, 255, 255, 20)
    } else {
        theme::chip()
    };
    ui.add(
        egui::Button::new(RichText::new(text).font(theme::medium(12.5)).color(theme::text()))
            .fill(fill)
            .stroke(Stroke::new(1.0, theme::card_stroke()))
            .corner_radius(16)
            .min_size(Vec2::new(86.0, 30.0)),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
}

fn paint_dropdown_trigger(ui: &mut egui::Ui, width: f32, selected_label: &str) -> egui::Response {
    let w = width.min(ui.available_width().max(120.0));
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 32.0), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let fill = if resp.is_pointer_button_down_on() {
        theme::hover_overlay(28)
    } else if resp.hovered() {
        if theme::is_translucent() {
            theme::hover_overlay(28)
        } else {
            theme::chip_hover()
        }
    } else if theme::is_translucent() {
        theme::hover_overlay(16)
    } else {
        theme::chip()
    };
    let stroke_col = if resp.hovered() {
        theme::hover_overlay(48)
    } else {
        theme::card_stroke()
    };
    ui.painter().rect_filled(rect, 10.0, fill);
    ui.painter().rect_stroke(
        rect,
        10.0,
        Stroke::new(1.0, stroke_col),
        egui::StrokeKind::Inside,
    );
    let mut job = egui::text::LayoutJob::simple_singleline(
        selected_label.to_owned(),
        theme::medium(12.5),
        theme::text(),
    );
    job.wrap = egui::text::TextWrapping {
        max_width: (rect.width() - 36.0).max(40.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(
        pos2(rect.left() + 12.0, rect.center().y - galley.size().y * 0.5),
        galley,
        theme::text(),
    );
    theme::draw_icon_centered(
        ui.painter(),
        pos2(rect.right() - 15.0, rect.center().y),
        icon::CHEVRON_DOWN,
        12.5,
        theme::text_dim(),
    );
    resp
}

pub(super) fn settings_dropdown<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    id_salt: &str,
    width: f32,
    current: &mut T,
    items: impl AsRef<[T]>,
    label_fn: impl Fn(T) -> &'static str,
) -> bool {
    settings_dropdown_checked(ui, id_salt, width, current, items.as_ref(), label_fn, |_| None)
}

fn settings_dropdown_checked<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    id_salt: &str,
    width: f32,
    current: &mut T,
    items: &[T],
    label_fn: impl Fn(T) -> &'static str,
    disabled_reason: impl Fn(T) -> Option<&'static str>,
) -> bool {
    let mut changed = false;
    ui.push_id(id_salt, |ui| {
        let trigger = paint_dropdown_trigger(ui, width, label_fn(*current));
        let max_item_w = items
            .iter()
            .map(|&item| {
                ui.painter()
                    .layout_no_wrap(label_fn(item).to_owned(), theme::regular(13.0), theme::text())
                    .size()
                    .x
                    + 54.0
            })
            .fold(0.0_f32, f32::max);
        let menu_w = width.max(196.0).max(max_item_w).min(340.0);
        egui::Popup::menu(&trigger).show(|ui| {
            ui.set_width(menu_w);
            ui.set_max_width(menu_w);
            ui.spacing_mut().item_spacing.y = 2.0;
            for &item in items {
                let selected = *current == item;
                if let Some(reason) = disabled_reason(item) {
                    ui.scope(|ui| {
                        crate::ui::cards::draw_menu_option_row(ui, label_fn(item), selected, false);
                    }).response.on_hover_text(i18n::t(reason));
                    continue;
                }
                if crate::ui::cards::draw_menu_option_row(ui, label_fn(item), selected, true) {
                    if !selected {
                        *current = item;
                        changed = true;
                    }
                    ui.close();
                }
            }
        });
    });
    changed
}

fn settings_dropdown_str(
    ui: &mut egui::Ui,
    id_salt: &str,
    width: f32,
    current_key: &mut String,
    current_label: &str,
    items: &[(String, String)],
) -> bool {
    let mut changed = false;
    ui.push_id(id_salt, |ui| {
        let trigger = paint_dropdown_trigger(ui, width, current_label);
        let max_item_w = items
            .iter()
            .map(|(_, label)| {
                ui.painter()
                    .layout_no_wrap(label.clone(), theme::regular(13.0), theme::text())
                    .size()
                    .x
                    + 54.0
            })
            .fold(0.0_f32, f32::max);
        let menu_w = width.max(248.0).max(max_item_w).min(340.0);
        egui::Popup::menu(&trigger).show(|ui| {
            ui.set_width(menu_w);
            ui.set_max_width(menu_w);
            ui.spacing_mut().item_spacing.y = 2.0;
            ScrollArea::vertical()
                .id_salt(("settings_dd_scroll", id_salt))
                .max_height(280.0)
                .show(ui, |ui| {
                    ui.set_width(menu_w);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for (key, label) in items {
                        let selected = current_key == key;
                        if crate::ui::cards::draw_menu_option_row(ui, label, selected, true) {
                            if !selected {
                                *current_key = key.clone();
                                changed = true;
                            }
                            ui.close();
                        }
                    }
                });
        });
    });
    changed
}

fn settings_dropdown_subtitles(
    ui: &mut egui::Ui,
    id_salt: &str,
    width: f32,
    current_key: &mut String,
    current_label: &str,
    items: &[(String, String, Option<String>)],
) -> bool {
    let mut changed = false;
    ui.push_id(id_salt, |ui| {
        let trigger = paint_dropdown_trigger(ui, width, current_label);
        let max_item_w = items
            .iter()
            .map(|(_, label, subtitle)| {
                let lw = ui
                    .painter()
                    .layout_no_wrap(label.clone(), theme::regular(13.0), theme::text())
                    .size()
                    .x;
                let sw = subtitle
                    .as_ref()
                    .map_or(0.0, |s| {
                        ui.painter()
                            .layout_no_wrap(s.clone(), theme::regular(10.5), theme::text_faint())
                            .size()
                            .x
                    });
                lw.max(sw) + 54.0
            })
            .fold(0.0_f32, f32::max);
        let menu_w = width.max(248.0).max(max_item_w).min(360.0);
        egui::Popup::menu(&trigger).show(|ui| {
            ui.set_width(menu_w);
            ui.set_max_width(menu_w);
            ui.spacing_mut().item_spacing.y = 2.0;
            ScrollArea::vertical()
                .id_salt(("settings_dd_scroll", id_salt))
                .max_height(300.0)
                .show(ui, |ui| {
                    ui.set_width(menu_w);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for (key, label, subtitle) in items {
                        let selected = current_key == key;
                        if crate::ui::cards::draw_menu_option_row_with_subtitle(
                            ui,
                            label,
                            subtitle.as_deref(),
                            selected,
                        ) {
                            if !selected {
                                *current_key = key.clone();
                                changed = true;
                            }
                            ui.close();
                        }
                    }
                });
        });
    });
    changed
}

#[allow(clippy::too_many_arguments)]
fn settings_searchable_dropdown_str(
    ui: &mut egui::Ui,
    id_salt: &str,
    width: f32,
    current_key: &mut String,
    current_label: &str,
    items: &[(String, String)],
    search_query: &mut String,
    search_placeholder: &str,
) -> bool {
    let mut changed = false;
    ui.push_id(id_salt, |ui| {
        let trigger = paint_dropdown_trigger(ui, width, current_label);
        let menu_w = width.max(290.0).min(360.0);
        egui::Popup::menu(&trigger)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_width(menu_w);
                ui.set_max_width(menu_w);
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.add_sized(
                    Vec2::new(menu_w - 8.0, 28.0),
                    egui::TextEdit::singleline(search_query)
                        .hint_text(search_placeholder)
                        .margin(egui::Margin::symmetric(8, 4)),
                );
                let q = search_query.trim().to_ascii_lowercase();
                ScrollArea::vertical()
                    .id_salt(("settings_dd_search_scroll", id_salt))
                    .max_height(260.0)
                    .show(ui, |ui| {
                        ui.set_width(menu_w);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        for (key, label) in items {
                            if !q.is_empty()
                                && !label.to_ascii_lowercase().contains(&q)
                                && !key.to_ascii_lowercase().contains(&q)
                            {
                                continue;
                            }
                            let selected = current_key.eq_ignore_ascii_case(key);
                            if crate::ui::cards::draw_menu_option_row(ui, label, selected, true) {
                                if !selected {
                                    *current_key = key.clone();
                                    changed = true;
                                }
                                ui.close();
                            }
                        }
                    });
            });
    });
    changed
}

pub(super) fn settings_slider_u32(
    ui: &mut egui::Ui,
    id_salt: &str,
    value: &mut u32,
    range: std::ops::RangeInclusive<u32>,
    track_width: f32,
    suffix: &str,
) -> bool {
    settings_slider_u32_stepped(ui, id_salt, value, range, track_width, suffix, 1)
}

pub(super) fn settings_slider_u32_stepped(
    ui: &mut egui::Ui,
    id_salt: &str,
    value: &mut u32,
    range: std::ops::RangeInclusive<u32>,
    track_width: f32,
    suffix: &str,
    step: u32,
) -> bool {
    let min_v = *range.start();
    let max_v = *range.end().max(&min_v);
    let span = (max_v - min_v).max(1) as f32;
    let step = step.max(1);
    let mut changed = false;
    let badge_w = if suffix.len() > 2 { 58.0 } else { 50.0 };
    let total_w = (track_width + 10.0 + badge_w).min(ui.available_width().max(130.0));
    let eff_track_w = (total_w - badge_w - 10.0).max(70.0);

    ui.allocate_ui_with_layout(
        Vec2::new(total_w, 28.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let (rect, resp) = ui.allocate_exact_size(
                Vec2::new(eff_track_w, 26.0),
                Sense::click_and_drag(),
            );
            let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
            let pad = 8.0;
            let bar_left = rect.left() + pad;
            let bar_right = (rect.right() - pad).max(bar_left + 1.0);
            let bar_w = bar_right - bar_left;

            if resp.clicked() || resp.dragged() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    let frac = ((pos.x - bar_left) / bar_w).clamp(0.0, 1.0);
                    let raw = (frac * span).round() as u32;
                    let snapped = ((raw + step / 2) / step) * step;
                    let next = min_v + snapped;
                    let clamped = next.clamp(min_v, max_v);
                    if clamped != *value {
                        *value = clamped;
                        changed = true;
                    }
                }
            }

            let frac = ((*value).clamp(min_v, max_v) - min_v) as f32 / span;
            let cy = rect.center().y;
            let track_rect = Rect::from_min_max(pos2(bar_left, cy - 2.5), pos2(bar_right, cy + 2.5));
            let track_bg = if theme::is_translucent() {
                Color32::from_white_alpha(34)
            } else {
                theme::chip_hover()
            };
            ui.painter().rect_filled(track_rect, 2.5, track_bg);

            let thumb_x = bar_left + frac * bar_w;
            let fill_rect = Rect::from_min_max(pos2(bar_left, cy - 2.5), pos2(thumb_x, cy + 2.5));
            ui.painter().rect_filled(fill_rect, 2.5, theme::yt_blue());

            let active_t = ui.ctx().animate_bool_with_time(
                egui::Id::unique(("settings_slider_thumb", id_salt)),
                resp.hovered() || resp.dragged(),
                0.12,
            );
            if active_t > 0.02 {
                ui.painter().circle_filled(
                    pos2(thumb_x, cy),
                    10.5 * active_t,
                    theme::yt_blue().gamma_multiply(0.24 * active_t),
                );
            }
            let thumb_r = 6.5 + 1.2 * active_t;
            ui.painter().circle_filled(pos2(thumb_x, cy), thumb_r, Color32::WHITE);

            let (badge_rect, _) = ui.allocate_exact_size(Vec2::new(badge_w, 24.0), Sense::hover());
            ui.painter().rect_filled(
                badge_rect,
                7.0,
                Color32::from_white_alpha(12),
            );
            ui.painter().rect_stroke(
                badge_rect,
                7.0,
                Stroke::new(1.0, Color32::from_white_alpha(18)),
                egui::StrokeKind::Inside,
            );
            ui.painter().text(
                badge_rect.center(),
                egui::Align2::CENTER_CENTER,
                format!("{}{suffix}", *value),
                theme::medium(11.5),
                theme::text(),
            );
        },
    );
    changed
}

fn settings_status_badge(ui: &mut egui::Ui, label: &str, level: crate::diag::HealthLevel) {
    let (dot, bg, border, txt) = match level {
        crate::diag::HealthLevel::Ok => (
            Color32::from_rgb(82, 214, 122),
            Color32::from_rgba_unmultiplied(82, 214, 122, 24),
            Color32::from_rgba_unmultiplied(82, 214, 122, 72),
            Color32::from_rgb(154, 236, 178),
        ),
        crate::diag::HealthLevel::Warn => (
            Color32::from_rgb(245, 186, 66),
            Color32::from_rgba_unmultiplied(245, 186, 66, 24),
            Color32::from_rgba_unmultiplied(245, 186, 66, 72),
            Color32::from_rgb(252, 215, 130),
        ),
        crate::diag::HealthLevel::Error => (
            Color32::from_rgb(255, 96, 96),
            Color32::from_rgba_unmultiplied(255, 96, 96, 26),
            Color32::from_rgba_unmultiplied(255, 96, 96, 76),
            Color32::from_rgb(255, 152, 152),
        ),
        crate::diag::HealthLevel::Info => (
            theme::yt_blue(),
            theme::yt_blue().gamma_multiply(0.16),
            theme::yt_blue().gamma_multiply(0.45),
            Color32::WHITE,
        ),
    };
    Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(12)
        .inner_margin(Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (drect, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                ui.painter().circle_filled(drect.center(), 3.5, dot);
                ui.label(
                    RichText::new(label)
                        .font(theme::medium(12.0))
                        .color(txt),
                );
            });
        });
}

fn sb_preset_chip(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add(
        egui::Button::new(
            RichText::new(label)
                .font(theme::medium(11.0))
                .color(theme::text()),
        )
        .fill(Color32::from_white_alpha(12))
        .stroke(Stroke::new(1.0, Color32::from_white_alpha(22)))
        .corner_radius(10)
        .min_size(Vec2::new(0.0, 22.0)),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
    .clicked()
}

fn truncate_label(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let head: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}
