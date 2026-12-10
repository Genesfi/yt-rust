use egui::{
    Align, Color32, CursorIcon, Frame, Layout, Margin, Rect, RichText, ScrollArea,
    Sense, Stroke, Vec2, pos2,
};

use crate::ai_cut::{AiCutConfig, AiCutPreset, AiProvider};
use crate::autocut::{AutoCutConfig, AutoCutMode, AutoCutPreset};
use crate::backend::Request;
use crate::model::{
    AmbientMode, HwdecMode, PoTokenMode, PreferredQuality, ShortsFeedMode, SponsorAction,
    SponsorCategory, WindowMaterial,
};
use crate::theme::{self, icon};
use crate::ytdlp;
use crate::ui::{SettingsTab, YtApp};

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
                let avail_content_w = (ui.available_width() - 4.0).max(320.0);
                let max_body_w = avail_content_w.min(920.0);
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
            let body_w = (ui.available_width() - 4.0).max(260.0);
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
            RichText::new("Settings")
                .font(theme::bold(if vertical { 22.0 } else { 24.0 }))
                .color(Color32::WHITE),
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
            theme::TEXT_DIM,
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
                    RichText::new("Search settings")
                        .font(theme::regular(12.5))
                        .color(theme::TEXT_FAINT),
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
                theme::TEXT_DIM,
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
                    (false, "All groups"),
                    (true, self.settings_tab.label()),
                ] {
                    let active = self.settings_search_in_group == in_group;
                    let fill = if active {
                        theme::YT_BLUE.gamma_multiply(0.24)
                    } else if theme::is_translucent() {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 14)
                    } else {
                        theme::CHIP
                    };
                    let col = if active { Color32::WHITE } else { theme::TEXT_DIM };
                    let btn = egui::Button::new(
                        RichText::new(lbl).font(theme::medium(11.5)).color(col),
                    )
                    .fill(fill)
                    .stroke(Stroke::new(
                        1.0,
                        if active {
                            theme::YT_BLUE.gamma_multiply(0.65)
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
                    ui.painter().rect_filled(accent, 1.5, theme::YT_BLUE);
                }
                let ico_col = if selected {
                    theme::YT_BLUE
                } else if resp.hovered() {
                    Color32::WHITE
                } else {
                    theme::TEXT_DIM
                };
                theme::draw_icon_centered(
                    ui.painter(),
                    pos2(rect.left() + 21.0, rect.center().y),
                    settings_tab_icon(tab),
                    15.0,
                    ico_col,
                );
                let text_col = if selected || resp.hovered() {
                    Color32::WHITE
                } else {
                    theme::TEXT_DIM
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
                        Color32::WHITE
                    } else {
                        theme::TEXT_DIM
                    }
                } else {
                    theme::TEXT_FAINT.gamma_multiply(0.55)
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
                                            theme::YT_BLUE.gamma_multiply(0.22)
                                        } else if theme::is_translucent() {
                                            Color32::from_rgba_unmultiplied(255, 255, 255, 14)
                                        } else {
                                            theme::CHIP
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
                                                    Color32::WHITE
                                                } else {
                                                    theme::TEXT_DIM
                                                }),
                                        )
                                        .fill(fill)
                                        .stroke(Stroke::new(
                                            1.0,
                                            if selected {
                                                theme::YT_BLUE.gamma_multiply(0.65)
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
        let raw_query = self.settings_query.trim().to_ascii_lowercase();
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
                SettingsTab::Account => self.draw_settings_account_group(ui, group_name, &words),
                SettingsTab::Playback => self.draw_settings_playback_group(ui, group_name, &words),
                SettingsTab::Ai => self.draw_settings_ai_group(ui, group_name, &words),
                SettingsTab::Appearance => self.draw_settings_appearance_group(ui, group_name, &words),
                SettingsTab::Engine => self.draw_settings_engine_group(ui, group_name, &words),
                SettingsTab::Connections => self.draw_settings_connections_group(ui, group_name, &words),
                SettingsTab::Privacy => self.draw_settings_privacy_group(ui, group_name, &words),
                SettingsTab::Shortcuts => self.draw_settings_shortcuts_group(ui, group_name, &words),
                SettingsTab::Diagnostics => self.draw_settings_diagnostics_group(ui, group_name, &words),
            };
            if rendered {
                shown_groups += 1;
                if filtering && !self.settings_search_in_group {
                    ui.add_space(18.0);
                }
            }
        }

        if filtering && shown_groups == 0 {
            settings_group_frame(ui, "No matching settings", None, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "No settings found matching \"{}\"{}.",
                            self.settings_query.trim(),
                            if self.settings_search_in_group {
                                format!(" in {}", self.settings_tab.label())
                            } else {
                                String::new()
                            }
                        ))
                        .font(theme::regular(13.0))
                        .color(theme::TEXT_DIM),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if settings_pill_btn(ui, "Clear search", Some(icon::X)).clicked() {
                            self.settings_query.clear();
                        }
                    });
                });
            });
        }
    }

    fn draw_settings_ai_group(
        &mut self,
        ui: &mut egui::Ui,
        group: &str,
        words: &[String],
    ) -> bool {
        let m_provider = settings_match(
            words,
            group,
            "AI Cut provider Gemini OpenAI OpenRouter Groq DeepSeek Ollama API key model base URL",
        );
        let m_preset = settings_match(
            words,
            group,
            "AI Cut preset storytelling donations banter highlights custom prompt",
        );
        let m_silence = settings_match(
            words,
            group,
            "Silence Auto-Cut hybrid fade-cut pause threshold fade duration visual dip non-speech",
        );
        if !m_provider && !m_preset && !m_silence {
            return false;
        }

        let mut reset_clicked = false;
        let mut silence_changed = false;
        let accent = Color32::from_rgb(168, 132, 255);
        let teal = Color32::from_rgb(56, 208, 176);

        settings_group_frame_ex(
            ui,
            group,
            Some("Configure AI transcript cutting (storytelling mode) and silence Auto-Cut."),
            Some("Reset defaults"),
            &mut reset_clicked,
            |ui| {
                let mut count = 0usize;
                if m_provider {
                    count += 1;
                    ui.label(
                        RichText::new("AI Provider")
                            .font(theme::medium(13.5))
                            .color(Color32::WHITE),
                    );
                    ui.add_space(2.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "API keys are stored locally only and sent directly to your chosen provider.",
                            )
                            .font(theme::regular(12.0))
                            .color(theme::TEXT_DIM),
                        )
                        .wrap(),
                    );
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                        for prov in AiProvider::ALL {
                            let active = self.ai_cut_config.provider == prov;
                            let btn = egui::Button::new(
                                RichText::new(prov.label())
                                    .font(theme::medium(12.0))
                                    .color(if active {
                                        Color32::from_rgb(18, 14, 28)
                                    } else {
                                        theme::TEXT
                                    }),
                            )
                            .fill(if active { accent } else { theme::CHIP })
                            .corner_radius(8);
                            if ui.add(btn).clicked() && !active {
                                self.ai_cut_config.provider = prov;
                                self.ai_fetched_models.clear();
                                self.ai_models_error = None;
                            }
                        }
                    });

                    ui.add_space(10.0);
                    let input_fill = if theme::is_translucent() {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 14)
                    } else {
                        Color32::from_rgb(20, 20, 23)
                    };

                    match self.ai_cut_config.provider {
                        AiProvider::Gemini => {
                            ui.label(
                                RichText::new("Google Gemini API Key")
                                    .font(theme::medium(13.0))
                                    .color(Color32::WHITE),
                            );
                            ui.add_space(2.0);
                            ui.label(
                                RichText::new(
                                    "Get a free or paid key from Google AI Studio. Gemini's 1M context handles 2-3 hour VODs in a single pass.",
                                )
                                .font(theme::regular(11.5))
                                .color(theme::TEXT_DIM),
                            );
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                let edit_w = (ui.available_width() - 78.0).max(160.0);
                                Frame::new()
                                    .fill(input_fill)
                                    .stroke(Stroke::new(1.0, theme::card_stroke()))
                                    .corner_radius(10)
                                    .inner_margin(Margin::symmetric(10, 5))
                                    .show(ui, |ui| {
                                        ui.add_sized(
                                            Vec2::new(edit_w, 22.0),
                                            egui::TextEdit::singleline(
                                                &mut self.ai_cut_config.gemini_api_key,
                                            )
                                            .password(!self.ai_api_key_revealed)
                                            .hint_text("AIza...")
                                            .frame(Frame::NONE),
                                        );
                                    });
                                let toggle_lbl = if self.ai_api_key_revealed {
                                    "Hide"
                                } else {
                                    "Show"
                                };
                                if settings_pill_btn(ui, toggle_lbl, None).clicked() {
                                    self.ai_api_key_revealed = !self.ai_api_key_revealed;
                                }
                            });

                            ui.add_space(10.0);
                            ui.label(
                                RichText::new("Gemini Model")
                                    .font(theme::medium(13.0))
                                    .color(Color32::WHITE),
                            );
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                                let model_w = (ui.available_width() - 140.0).clamp(140.0, 220.0);
                                Frame::new()
                                    .fill(input_fill)
                                    .stroke(Stroke::new(1.0, theme::card_stroke()))
                                    .corner_radius(10)
                                    .inner_margin(Margin::symmetric(10, 5))
                                    .show(ui, |ui| {
                                        ui.add_sized(
                                            Vec2::new(model_w, 22.0),
                                            egui::TextEdit::singleline(
                                                &mut self.ai_cut_config.gemini_model,
                                            )
                                            .hint_text("gemini-4-hydrogen")
                                            .frame(Frame::NONE),
                                        );
                                    });
                                if self.ai_models_loading {
                                    ui.spinner();
                                } else if settings_pill_btn(ui, "Fetch models", Some(icon::SEARCH))
                                    .on_hover_text("Query live models available to your API key")
                                    .clicked()
                                {
                                    self.ai_models_loading = true;
                                    self.ai_models_error = None;
                                    let _ = self.backend.tx.send(Request::FetchAiModels {
                                        config: self.ai_cut_config.clone(),
                                    });
                                }
                                for preset_model in [
                                    "gemini-4-hydrogen",
                                    "gemini-4-neon",
                                    "gemini-3.5-flash-lite",
                                    "gemini-2.5-flash",
                                ] {
                                    let active =
                                        self.ai_cut_config.gemini_model.trim() == preset_model;
                                    let btn = egui::Button::new(
                                        RichText::new(preset_model)
                                            .font(theme::medium(11.0))
                                            .color(if active {
                                                Color32::from_rgb(18, 14, 28)
                                            } else {
                                                theme::TEXT_DIM
                                            }),
                                    )
                                    .fill(if active { accent } else { theme::CHIP })
                                    .corner_radius(8);
                                    if ui.add(btn).clicked() {
                                        self.ai_cut_config.gemini_model = preset_model.to_owned();
                                    }
                                }
                            });
                            if let Some(err) = &self.ai_models_error {
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(err)
                                        .font(theme::regular(11.0))
                                        .color(Color32::from_rgb(255, 128, 128)),
                                );
                            }
                            if !self.ai_fetched_models.is_empty() {
                                ui.add_space(6.0);
                                let combo_w = (ui.available_width() - 8.0).clamp(180.0, 320.0);
                                egui::ComboBox::from_id_salt("ai_gemini_fetched_models")
                                    .width(combo_w)
                                    .selected_text(format!(
                                        "Live models ({}) — {}",
                                        self.ai_fetched_models.len(),
                                        self.ai_cut_config.gemini_model.trim()
                                    ))
                                    .show_ui(ui, |ui| {
                                        for m in &self.ai_fetched_models {
                                            if ui
                                                .selectable_label(
                                                    self.ai_cut_config.gemini_model.trim()
                                                        == m.as_str(),
                                                    m,
                                                )
                                                .clicked()
                                            {
                                                self.ai_cut_config.gemini_model = m.clone();
                                            }
                                        }
                                    });
                            }
                        }
                        AiProvider::OpenAiCompatible => {
                            ui.label(
                                RichText::new("Quick Endpoint Presets")
                                    .font(theme::medium(12.5))
                                    .color(theme::TEXT_DIM),
                            );
                            ui.add_space(5.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                                for (name, url, model) in [
                                    ("OpenAI", "https://api.openai.com/v1", "gpt-4o-mini"),
                                    (
                                        "OpenRouter",
                                        "https://openrouter.ai/api/v1",
                                        "google/gemini-4-hydrogen",
                                    ),
                                    (
                                        "Groq",
                                        "https://api.groq.com/openai/v1",
                                        "llama-3.3-70b-versatile",
                                    ),
                                    ("DeepSeek", "https://api.deepseek.com/v1", "deepseek-chat"),
                                    ("Ollama (Local)", "http://127.0.0.1:11434/v1", "qwen2.5:7b"),
                                ] {
                                    let btn = egui::Button::new(
                                        RichText::new(name)
                                            .font(theme::medium(11.0))
                                            .color(theme::TEXT),
                                    )
                                    .fill(theme::CHIP)
                                    .corner_radius(8);
                                    if ui.add(btn).clicked() {
                                        self.ai_cut_config.openai_base_url = url.to_owned();
                                        self.ai_cut_config.openai_model = model.to_owned();
                                    }
                                }
                            });

                            ui.add_space(10.0);
                            ui.label(
                                RichText::new("Base URL")
                                    .font(theme::medium(13.0))
                                    .color(Color32::WHITE),
                            );
                            ui.add_space(4.0);
                            Frame::new()
                                .fill(input_fill)
                                .stroke(Stroke::new(1.0, theme::card_stroke()))
                                .corner_radius(10)
                                .inner_margin(Margin::symmetric(10, 5))
                                .show(ui, |ui| {
                                    ui.add_sized(
                                        Vec2::new((ui.available_width() - 8.0).max(160.0), 22.0),
                                        egui::TextEdit::singleline(
                                            &mut self.ai_cut_config.openai_base_url,
                                        )
                                        .hint_text("https://api.openai.com/v1")
                                        .frame(Frame::NONE),
                                    );
                                });

                            ui.add_space(8.0);
                            ui.label(
                                RichText::new("API Key (optional for local Ollama / LM Studio)")
                                    .font(theme::medium(13.0))
                                    .color(Color32::WHITE),
                            );
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                let edit_w = (ui.available_width() - 78.0).max(160.0);
                                Frame::new()
                                    .fill(input_fill)
                                    .stroke(Stroke::new(1.0, theme::card_stroke()))
                                    .corner_radius(10)
                                    .inner_margin(Margin::symmetric(10, 5))
                                    .show(ui, |ui| {
                                        ui.add_sized(
                                            Vec2::new(edit_w, 22.0),
                                            egui::TextEdit::singleline(
                                                &mut self.ai_cut_config.openai_api_key,
                                            )
                                            .password(!self.ai_api_key_revealed)
                                            .hint_text("sk-...")
                                            .frame(Frame::NONE),
                                        );
                                    });
                                let toggle_lbl = if self.ai_api_key_revealed {
                                    "Hide"
                                } else {
                                    "Show"
                                };
                                if settings_pill_btn(ui, toggle_lbl, None).clicked() {
                                    self.ai_api_key_revealed = !self.ai_api_key_revealed;
                                }
                            });

                            ui.add_space(8.0);
                            ui.label(
                                RichText::new("Model")
                                    .font(theme::medium(13.0))
                                    .color(Color32::WHITE),
                            );
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                let edit_w = (ui.available_width() - 130.0).max(160.0);
                                Frame::new()
                                    .fill(input_fill)
                                    .stroke(Stroke::new(1.0, theme::card_stroke()))
                                    .corner_radius(10)
                                    .inner_margin(Margin::symmetric(10, 5))
                                    .show(ui, |ui| {
                                        ui.add_sized(
                                            Vec2::new(edit_w, 22.0),
                                            egui::TextEdit::singleline(
                                                &mut self.ai_cut_config.openai_model,
                                            )
                                            .hint_text("gpt-4o-mini")
                                            .frame(Frame::NONE),
                                        );
                                    });
                                if self.ai_models_loading {
                                    ui.spinner();
                                } else if settings_pill_btn(ui, "Fetch models", Some(icon::SEARCH))
                                    .on_hover_text("Query live models from this endpoint")
                                    .clicked()
                                {
                                    self.ai_models_loading = true;
                                    self.ai_models_error = None;
                                    let _ = self.backend.tx.send(Request::FetchAiModels {
                                        config: self.ai_cut_config.clone(),
                                    });
                                }
                            });
                            if let Some(err) = &self.ai_models_error {
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(err)
                                        .font(theme::regular(11.0))
                                        .color(Color32::from_rgb(255, 128, 128)),
                                );
                            }
                            if !self.ai_fetched_models.is_empty() {
                                ui.add_space(6.0);
                                let combo_w = (ui.available_width() - 8.0).clamp(180.0, 320.0);
                                egui::ComboBox::from_id_salt("ai_openai_fetched_models")
                                    .width(combo_w)
                                    .selected_text(format!(
                                        "Live models ({}) — {}",
                                        self.ai_fetched_models.len(),
                                        self.ai_cut_config.openai_model.trim()
                                    ))
                                    .show_ui(ui, |ui| {
                                        for m in &self.ai_fetched_models {
                                            if ui
                                                .selectable_label(
                                                    self.ai_cut_config.openai_model.trim()
                                                        == m.as_str(),
                                                    m,
                                                )
                                                .clicked()
                                            {
                                                self.ai_cut_config.openai_model = m.clone();
                                            }
                                        }
                                    });
                            }
                        }
                    }
                    ui.add_space(10.0);
                    settings_row_compact(
                        ui,
                        "Auto-rotate models on high demand",
                        Some("Automatically fall back to another model if the primary hits 503 high demand or 429 rate limits."),
                        |ui| {
                            settings_toggle(
                                ui,
                                &mut self.ai_cut_config.auto_rotate_models,
                                "ai_auto_rotate_models",
                            );
                        },
                    );
                    if self.ai_cut_config.auto_rotate_models {
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("Custom fallback models (optional, comma-separated)")
                                .font(theme::medium(12.5))
                                .color(theme::TEXT_DIM),
                        );
                        ui.add_space(4.0);
                        Frame::new()
                            .fill(input_fill)
                            .stroke(Stroke::new(1.0, theme::card_stroke()))
                            .corner_radius(10)
                            .inner_margin(Margin::symmetric(10, 5))
                            .show(ui, |ui| {
                                ui.add_sized(
                                    Vec2::new((ui.available_width() - 8.0).max(140.0), 22.0),
                                    egui::TextEdit::singleline(
                                        &mut self.ai_cut_config.fallback_models,
                                    )
                                    .hint_text(
                                        "Leave empty for built-in fallbacks (gemini-3.5-flash-lite, gemini-3.8-flash, ...)",
                                    )
                                    .frame(Frame::NONE),
                                );
                            });
                    }
                }

                if m_preset {
                    if count > 0 {
                        settings_divider(ui);
                    }
                    count += 1;
                    ui.label(
                        RichText::new("Default AI Cut Preset")
                            .font(theme::medium(13.5))
                            .color(Color32::WHITE),
                    );
                    ui.add_space(2.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "Choose what the AI should keep or cut when analyzing a VOD transcript.",
                            )
                            .font(theme::regular(12.0))
                            .color(theme::TEXT_DIM),
                        )
                        .wrap(),
                    );
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                        for preset in AiCutPreset::ALL {
                            let active = self.ai_cut_config.preset == preset;
                            let btn = egui::Button::new(
                                RichText::new(preset.short_label())
                                    .font(theme::medium(11.5))
                                    .color(if active {
                                        Color32::from_rgb(18, 14, 28)
                                    } else {
                                        theme::TEXT
                                    }),
                            )
                            .fill(if active { accent } else { theme::CHIP })
                            .corner_radius(8);
                            if ui.add(btn).clicked() {
                                self.ai_cut_config.preset = preset;
                            }
                        }
                    });
                    if self.ai_cut_config.preset == AiCutPreset::Custom {
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("Custom AI Cut Instruction")
                                .font(theme::medium(12.5))
                                .color(theme::TEXT_DIM),
                        );
                        ui.add_space(4.0);
                        ui.add(
                            egui::TextEdit::multiline(&mut self.ai_cut_config.custom_prompt)
                                .desired_rows(2)
                                .desired_width(f32::INFINITY)
                                .hint_text("Describe what to keep and what to cut out..."),
                        );
                    }
                }

                if m_silence {
                    if count > 0 {
                        settings_divider(ui);
                    }
                    ui.label(
                        RichText::new("Silence Auto-Cut Mode")
                            .font(theme::medium(13.5))
                            .color(Color32::WHITE),
                    );
                    ui.add_space(2.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "Hybrid speeds through short pauses and fade-cuts long silences.",
                            )
                            .font(theme::regular(12.0))
                            .color(theme::TEXT_DIM),
                        )
                        .wrap(),
                    );
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                        for mode in AutoCutMode::ALL {
                            let active = self.autocut_config.mode == mode;
                            let btn = egui::Button::new(
                                RichText::new(mode.label())
                                    .font(theme::medium(11.5))
                                    .color(if active {
                                        Color32::from_rgb(14, 20, 18)
                                    } else {
                                        theme::TEXT
                                    }),
                            )
                            .fill(if active { teal } else { theme::CHIP })
                            .corner_radius(8);
                            if ui.add(btn).on_hover_text(mode.description()).clicked() {
                                self.autocut_config.mode = mode;
                                silence_changed = true;
                            }
                        }
                    });
                    settings_divider(ui);
                    ui.label(
                        RichText::new("Minimum Pause Threshold")
                            .font(theme::medium(13.5))
                            .color(Color32::WHITE),
                    );
                    ui.add_space(2.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "How long a silence gap must last before Auto-Cut acts on it.",
                            )
                            .font(theme::regular(12.0))
                            .color(theme::TEXT_DIM),
                        )
                        .wrap(),
                    );
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                        for preset in AutoCutPreset::ALL {
                            let active = self.autocut_config.preset == preset;
                            let btn = egui::Button::new(
                                RichText::new(preset.label())
                                    .font(theme::medium(11.5))
                                    .color(if active {
                                        Color32::from_rgb(14, 20, 18)
                                    } else {
                                        theme::TEXT
                                    }),
                            )
                            .fill(if active { teal } else { theme::CHIP })
                            .corner_radius(8);
                            if ui.add(btn).clicked() {
                                self.autocut_config.preset = preset;
                                silence_changed = true;
                            }
                        }
                    });
                    settings_divider(ui);
                    settings_row_ex(
                        ui,
                        "Fade Transition Duration",
                        Some("Audio & visual fade-out / fade-in ramp length in milliseconds."),
                        500.0,
                        215.0,
                        |ui| {
                            let mut ms = self.autocut_config.fade_ms as f32;
                            if ui
                                .add(
                                    egui::Slider::new(&mut ms, 80.0..=360.0)
                                        .step_by(20.0)
                                        .suffix(" ms"),
                                )
                                .changed()
                            {
                                self.autocut_config.fade_ms = ms.round() as u32;
                            }
                        },
                    );
                    settings_divider(ui);
                    settings_row_compact(
                        ui,
                        "Soft visual fade dip",
                        Some("Briefly dim the video frame during fade-cuts to mask keyframe seeks."),
                        |ui| {
                            settings_toggle(
                                ui,
                                &mut self.autocut_config.visual_fade,
                                "autocut_visual_fade",
                            );
                        },
                    );
                }
            },
        );

        if reset_clicked {
            let keep_gemini_key = self.ai_cut_config.gemini_api_key.clone();
            let keep_openai_key = self.ai_cut_config.openai_api_key.clone();
            self.ai_cut_config = AiCutConfig {
                gemini_api_key: keep_gemini_key,
                openai_api_key: keep_openai_key,
                ..AiCutConfig::default()
            };
            self.autocut_config = AutoCutConfig::default();
            silence_changed = true;
            self.toast("AI & Auto-Cut settings reset (API keys preserved)");
        }
        if silence_changed && !self.transcript.is_empty() {
            if self.autocut.is_transitioning() {
                self.cancel_autocut_transition(true);
            }
            self.rebuild_autocut();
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
            if self.signed_in { Some("Reset defaults") } else { None },
            &mut reset_clicked,
            |ui| {
            if show_auth {
                any = true;
                if self.signed_in {
                    let name = self
                        .account_name
                        .as_deref()
                        .unwrap_or("Google Account")
                        .to_owned();
                    let own_cid = self.account_channel_id.clone();
                    settings_row_ex(
                        ui,
                        &name,
                        Some("Signed in with Google. Home feed, subscriptions, playlists and likes come from this account."),
                        560.0,
                        265.0,
                        |ui| {
                            if let Some(cid) = own_cid {
                                if settings_pill_btn(ui, "View channel", Some(icon::USER)).clicked() {
                                    self.open_channel(cid, name.clone());
                                }
                            }
                            if settings_pill_btn(ui, "Sign out", Some(icon::LOG_OUT)).clicked() {
                                self.sign_out_modal_open = true;
                            }
                        },
                    );
                } else {
                    let first_saved = self.saved_accounts.first().cloned();
                    settings_row_ex(
                        ui,
                        "Not signed in",
                        Some("Sign in with Google to access your Home feed, Subscriptions and synced history."),
                        580.0,
                        280.0,
                        |ui| {
                            if let Some(acct) = first_saved {
                                if settings_pill_btn(
                                    ui,
                                    &format!("Continue as {}", truncate_label(&acct.name, 16)),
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
                            if settings_pill_btn(ui, "Sign in (Browser)", Some(icon::LINK)).clicked()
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
                    "Saved account sessions & Google browser login data stay stored for 1-click re-login after Sign out. Clear to switch Google accounts or sign in fresh."
                } else {
                    "No saved accounts or browser login data. Next Sign in will prompt for your Google email and password."
                };
                settings_row(ui, "Saved accounts & browser login", Some(desc), |ui| {
                    if self.clearing_browser_login {
                        ui.spinner();
                    } else if has_any {
                        if settings_pill_btn(ui, "Clear all saved", Some(icon::TRASH_2)).clicked() {
                            self.clearing_browser_login = true;
                            let _ = self.backend.tx.send(Request::ForgetLoginBrowser);
                        }
                    } else {
                        ui.label(
                            RichText::new("Cleared")
                                .font(theme::medium(12.0))
                                .color(theme::TEXT_DIM),
                        );
                    }
                });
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
                                        .color(theme::TEXT),
                                    )
                                    .fill(Color32::from_white_alpha(14))
                                    .stroke(Stroke::new(1.0, Color32::from_white_alpha(24)))
                                    .corner_radius(14)
                                    .min_size(Vec2::new(0.0, 24.0)),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text("Click to remove saved account");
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
                        "TV Playback Link (Active)",
                        Some("Fast in-process TVHTML5 playback is linked — skips bot-checks and yt-dlp on VODs & live streams."),
                        |ui| {
                            if settings_pill_btn(ui, "Unlink", Some(icon::X)).clicked() {
                                let _ = self.backend.tx.send(Request::UnlinkTvAuth);
                            }
                        },
                    );
                } else if self.tv_link_pending {
                    let code_opt = self.tv_link_code.clone();
                    let url_opt = self.tv_link_url.clone();
                    settings_row_ex(
                        ui,
                        "Linking TV Playback...",
                        Some("Approve the code at youtube.com/activate in your browser."),
                        660.0,
                        360.0,
                        |ui| {
                            ui.spinner();
                            if let Some(ref code) = code_opt {
                                if settings_pill_btn(ui, code, Some(icon::COPY))
                                    .on_hover_text("Copy activation code")
                                    .clicked()
                                {
                                    ui.ctx().copy_text(code.clone());
                                    self.toast("Copied TV activation code");
                                }
                            }
                            if let Some(ref url) = url_opt {
                                if settings_pill_btn(ui, "Open page", Some(icon::LINK)).clicked() {
                                    ui.ctx().open_url(egui::OpenUrl::new_tab(url.clone()));
                                }
                            }
                            if settings_pill_btn(ui, "Cancel", Some(icon::X)).clicked() {
                                self.tv_link_pending = false;
                                self.tv_link_code = None;
                                self.tv_link_url = None;
                                let _ = self.backend.tx.send(Request::CancelTvLink);
                            }
                        },
                    );
                } else {
                    let sub = self.tv_link_error.clone().unwrap_or_else(|| {
                        "Optional companion TV device-code link (youtube.com/activate) for fast in-process VOD & live playback on bot-checked IPs.".to_owned()
                    });
                    settings_row(
                        ui,
                        "TV Playback Link (Anti-Bot)",
                        Some(&sub),
                        |ui| {
                            if settings_pill_btn(ui, "Link TV Playback", Some(icon::RADIO))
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
                    "Show account name in top bar",
                    Some("Display your profile name next to the avatar pill in the top bar."),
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
                    "Sync watch history",
                    Some("Report playback progress and watch history back to YouTube."),
                    |ui| {
                        settings_toggle(ui, &mut self.sync_history, "sync_history");
                    },
                );
            }
        });
        if reset_clicked {
            self.show_topbar_account_name = false;
            self.sync_history = true;
            self.toast("Account preferences reset to defaults");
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
            "Volume loudness normalization loudnorm equalizer eq bass voice music",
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
            Some("Reset defaults"),
            &mut reset_clicked,
            |ui| {
            let mut count = 0usize;
            if m_quality {
                count += 1;
                settings_row(
                    ui,
                    "Preferred quality",
                    Some("Default resolution target when opening or auto-playing videos."),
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
                        "Adapts quality automatically on buffering up to your preferred cap."
                    }
                    crate::model::QualitySelectionMode::RememberLast => {
                        "Remembers the last resolution you pick in the player for subsequent & auto-play videos."
                    }
                    crate::model::QualitySelectionMode::Locked => {
                        "Strictly enforces your preferred quality on every video and disables automatic downgrade."
                    }
                };
                settings_row(ui, "Quality mode", Some(mode_desc), |ui| {
                    settings_dropdown(
                        ui,
                        "settings_quality_mode",
                        214.0,
                        &mut self.quality_mode,
                        crate::model::QualitySelectionMode::ALL,
                        crate::model::QualitySelectionMode::label,
                    );
                });
            }
            if m_hover {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                let prev_hover = self.hover_preview_quality;
                settings_row(
                    ui,
                    "Hover video preview",
                    Some("Play an inline preview when hovering video cards on feeds (with mute/unmute toggle)."),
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
                    "Autoplay next video",
                    Some("Automatically play the next queued or Up Next video when playback ends."),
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
                    "Start playback in Audio-Only mode",
                    Some("Automatically start and keep normal videos in Audio-Only mode with the spectrum visualizer."),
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
                    "Shorts recommendation feed",
                    Some("Choose between YouTube's evolving recommendation algorithm (For You) or subscribed channels first."),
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
                    "Auto-resume on startup",
                    Some("Reopen your last watched tab(s) and timestamps automatically when yt-rust starts."),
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
                let prev_pot = self.po_token_mode;
                settings_row(
                    ui,
                    "BotGuard PO Token",
                    Some("Mint Proof-of-Origin tokens on demand via hidden WebView2 when yt-dlp fallback hits bot checks or 403."),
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
                    self.toast(format!("BotGuard PO Token: {}", self.po_token_mode.label()));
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
                            "System Default (Auto)".to_owned()
                        } else {
                            self.audio_device.clone()
                        }
                    });
                let mut dev_options: Vec<(String, String)> = Vec::with_capacity(devices.len() + 1);
                dev_options.push(("auto".to_owned(), "System Default (Auto)".to_owned()));
                for (name, desc) in &devices {
                    if name != "auto" {
                        dev_options.push((name.clone(), desc.clone()));
                    }
                }
                let prev_dev = self.audio_device.clone();
                settings_row(
                    ui,
                    "Audio output device",
                    Some("Follows Windows default output automatically when set to System Default (Auto)."),
                    |ui| {
                        settings_dropdown_str(
                            ui,
                            "settings_audio_device",
                            232.0,
                            &mut self.audio_device,
                            &current_label,
                            &dev_options,
                        );
                        if settings_pill_btn(ui, "Reload", None)
                            .on_hover_text("Rebind audio output to current Windows device")
                            .clicked()
                        {
                            self.reload_audio_devices_all();
                            self.toast("Audio output reloaded");
                        }
                    },
                );
                if self.audio_device != prev_dev {
                    self.reload_audio_devices_all();
                    self.toast("Audio output updated");
                }
            }
            if m_loudnorm {
                if count > 0 {
                    settings_divider(ui);
                }
                let prev_ln = self.loudnorm_enabled;
                let prev_eq = self.eq_preset;
                settings_row(
                    ui,
                    "Loudness normalization (loudnorm)",
                    Some("Balance quiet speech and loud videos using libmpv EBU R128 loudness normalization."),
                    |ui| {
                        settings_toggle(ui, &mut self.loudnorm_enabled, "loudnorm_enabled");
                    },
                );
                settings_divider(ui);
                settings_row(
                    ui,
                    "Equalizer preset",
                    Some("Multi-band audio EQ applied live across playback tabs."),
                    |ui| {
                        settings_dropdown(
                            ui,
                            "settings_eq_preset",
                            176.0,
                            &mut self.eq_preset,
                            crate::model::EqPreset::ALL,
                            crate::model::EqPreset::label,
                        );
                    },
                );
                if self.loudnorm_enabled != prev_ln || self.eq_preset != prev_eq {
                    self.apply_audio_filters_all();
                    self.toast(format!(
                        "Audio: {} · Loudnorm {}",
                        self.eq_preset.label(),
                        if self.loudnorm_enabled { "On" } else { "Off" }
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
            self.apply_audio_filters_all();
            self.toast("Playback settings reset to defaults");
        }
        true
    }

    fn draw_settings_appearance_group(
        &mut self,
        ui: &mut egui::Ui,
        group: &str,
        words: &[String],
    ) -> bool {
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
        let m_aot = settings_match(words, group, "Always on Top window pin");
        let m_close_tray = settings_match(words, group, "Close button system tray");
        let m_min_tray = settings_match(words, group, "Minimize button system tray");

        if !m_mat
            && !m_amb
            && !m_amb_op
            && !m_glow
            && !m_spec
            && !m_sub_sz
            && !m_sub_op
            && !m_aot
            && !m_close_tray
            && !m_min_tray
        {
            return false;
        }

        let mut reset_clicked = false;
        settings_group_frame_ex(
            ui,
            group,
            None,
            Some("Reset defaults"),
            &mut reset_clicked,
            |ui| {
            let mut count = 0usize;
            if m_mat {
                count += 1;
                let prev = self.window_material;
                settings_row(
                    ui,
                    "Window material",
                    Some("Windows 11 translucent backdrop style (Acrylic / Mica) applied live."),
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
                    self.toast(format!("Theme material: {}", self.window_material.label()));
                }
            }
            if m_amb {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                settings_row(
                    ui,
                    "Ambient background",
                    Some("Video Ambilight syncs live to playing video frames; Soft Blur & Tiled use smooth artwork."),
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
                    "Ambient intensity",
                    Some("How subtly the blurred artwork blends into the app backdrop."),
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
            if m_glow {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                settings_row(
                    ui,
                    "Player ambient light",
                    Some("Soft animated YouTube-style ambient light bleeding smoothly behind the video player."),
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
                    "Audio-only spectrum visualizer",
                    Some("Real-time audio spectrum visualizer over the dimmed thumbnail in Audio-Only mode."),
                    |ui| {
                        settings_toggle(ui, &mut self.audio_spectrum_enabled, "audio_spectrum_enabled");
                    },
                );
                if self.audio_spectrum_enabled {
                    settings_divider(ui);
                    count += 1;
                    settings_row(
                        ui,
                        "Audio spectrum theme",
                        Some("Visual style of the reactive spectrum in Audio-Only mode."),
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
                settings_row(ui, "Caption font size", None, |ui| {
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
                });
            }
            if m_sub_op {
                if count > 0 {
                    settings_divider(ui);
                }
                count += 1;
                settings_row(ui, "Caption background opacity", None, |ui| {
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
                });
                settings_divider(ui);
                let prev_c1 = self.sub_color;
                settings_row(ui, "Primary caption color", None, |ui| {
                    settings_dropdown(
                        ui,
                        "settings_sub_color",
                        152.0,
                        &mut self.sub_color,
                        crate::model::SubtitleColorPreset::ALL,
                        crate::model::SubtitleColorPreset::label,
                    );
                });
                if self.sub_color != prev_c1 {
                    sub_changed = true;
                }
                settings_divider(ui);
                settings_row(ui, "Secondary caption font size (dual subs)", None, |ui| {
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
                });
                settings_divider(ui);
                let prev_c2 = self.sec_sub_color;
                settings_row(ui, "Secondary caption color & backdrop", None, |ui| {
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
                });
                if self.sec_sub_color != prev_c2 {
                    sub_changed = true;
                }
            }
            if sub_changed {
                self.apply_subtitle_style_all();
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
                    "Keep window Always on Top",
                    Some("Pin the main yt-rust window above all other windows."),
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
                    "Close to system tray",
                    Some("Close button hides window to tray (use tray menu -> Quit to exit)."),
                    |ui| {
                        settings_toggle(ui, &mut self.close_to_tray, "close_to_tray");
                    },
                );
            }
            if m_min_tray {
                if count > 0 {
                    settings_divider(ui);
                }
                settings_row(
                    ui,
                    "Minimize to system tray",
                    Some("Minimize button sends window to the Windows notification area."),
                    |ui| {
                        settings_toggle(ui, &mut self.minimize_to_tray, "minimize_to_tray");
                    },
                );
            }
        });
        if reset_clicked {
            let ctx = ui.ctx().clone();
            self.window_material = WindowMaterial::None;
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
            self.close_to_tray = false;
            self.minimize_to_tray = false;
            self.set_always_on_top(&ctx, false);
            self.apply_subtitle_style_all();
            self.toast("Appearance settings reset to defaults");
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
            "Hardware decoding hwdec libmpv video engine auto-copy software",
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
        let mut reset_clicked = false;
        settings_group_frame_ex(
            ui,
            group,
            None,
            Some("Reset defaults"),
            &mut reset_clicked,
            |ui| {
            let mut count = 0usize;
            if m_dl {
                count += 1;
                let default_dir = ytdlp::default_downloads_dir(&self.backend.data_dir);
                let active_dir = self.effective_download_dir();
                ui.label(
                    RichText::new("Download folder")
                        .font(theme::medium(13.5))
                        .color(Color32::WHITE),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new("Leave empty to use the default app downloads directory.")
                        .font(theme::regular(12.0))
                        .color(theme::TEXT_DIM),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let has_custom = !self.download_dir.trim().is_empty();
                    let btn_reserve = if has_custom { 222.0 } else { 130.0 };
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
                                            .color(theme::TEXT_FAINT),
                                    ),
                            );
                        });
                    if has_custom && settings_pill_btn(ui, "Reset", None).clicked() {
                        self.download_dir.clear();
                    }
                    if settings_pill_btn(ui, "Open folder", Some(icon::FOLDER_OPEN)).clicked() {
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
                settings_row(
                    ui,
                    "Hardware decoding (hwdec)",
                    Some("Use GPU decoding when supported or fall back to CPU stability."),
                    |ui| {
                        const HWDEC_MODES: [HwdecMode; 2] =
                            [HwdecMode::AutoCopy, HwdecMode::Software];
                        settings_dropdown(
                            ui,
                            "settings_hwdec",
                            252.0,
                            &mut self.hwdec_mode,
                            &HWDEC_MODES,
                            HwdecMode::label,
                        );
                    },
                );
                if self.hwdec_mode != prev {
                    if let Some(mpv) = &self.mpv {
                        mpv.set_hwdec(self.hwdec_mode);
                    }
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
                    if mpv.is_audio_only() {
                        format!("Active (Audio-Only headless): {}", mpv.dll_path.display())
                    } else {
                        format!("Active: {}", mpv.dll_path.display())
                    }
                } else if let Some(path) = discovered_dll {
                    format!("Standby (loaded on demand): {}", path.display())
                } else if self.downloading_mpv {
                    self.libmpv_download_progress_ui().1
                } else {
                    self.mpv_error.as_deref().map(str::to_owned).unwrap_or_else(|| {
                        if crate::mpv::LIBMPV_AUTO_DOWNLOAD {
                            "libmpv-2.dll is not installed yet.".to_owned()
                        } else {
                            crate::mpv::libmpv_install_hint().to_owned()
                        }
                    })
                };
                settings_row(ui, "libmpv Engine", Some(&status_desc), |ui| {
                    if mpv_ready {
                        settings_status_badge(ui, "Ready", crate::diag::HealthLevel::Ok);
                    } else if self.downloading_mpv {
                        let (_, _, compact_lbl) = self.libmpv_download_progress_ui();
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(
                                RichText::new(compact_lbl)
                                    .font(theme::medium(12.0))
                                    .color(theme::TEXT_DIM),
                            );
                        });
                    } else if !crate::mpv::LIBMPV_AUTO_DOWNLOAD {
                        settings_status_badge(ui, "Not found", crate::diag::HealthLevel::Warn);
                    } else if settings_pill_btn(ui, "Download libmpv-2.dll", Some(icon::DOWNLOAD))
                        .clicked()
                    {
                        self.start_libmpv_download();
                    }
                });
            }
            if m_tools {
                if count > 0 {
                    settings_divider(ui);
                }
                let tools_desc = self
                    .stream_tools_status
                    .clone()
                    .unwrap_or_else(|| {
                        format!(
                            "EJS solver: {} · yt-dlp: {}",
                            crate::jsc::Solver::active_version_label(&self.backend.data_dir),
                            ytdlp::installed_ytdlp_label(&self.backend.data_dir)
                        )
                    });
                settings_row(
                    ui,
                    "Stream Solver & yt-dlp",
                    Some(&tools_desc),
                    |ui| {
                        if self.updating_stream_tools {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(
                                    RichText::new("Updating...")
                                        .font(theme::regular(12.0))
                                        .color(theme::TEXT_DIM),
                                );
                            });
                        } else if settings_pill_btn(
                            ui,
                            "Update yt-dlp & Solver",
                            Some(icon::DOWNLOAD),
                        )
                        .clicked()
                        {
                            self.updating_stream_tools = true;
                            self.stream_tools_status =
                                Some("Downloading latest yt-dlp/ejs solver and yt-dlp...".to_owned());
                            let _ = self.backend.tx.send(Request::UpdateStreamTools);
                        }
                    },
                );
            }
        });
        if reset_clicked {
            self.download_dir.clear();
            self.hwdec_mode = HwdecMode::AutoCopy;
            if let Some(mpv) = &self.mpv {
                mpv.set_hwdec(self.hwdec_mode);
            }
            self.toast("Downloads & Engine settings reset to defaults");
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
            Some("Optional privacy-friendly third-party enhancements."),
            Some("Reset defaults"),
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
                        "Skip or highlight crowd-sourced sponsors, intros, outros, and reminders."
                            .to_owned()
                    } else {
                        let api_hint = match self.sponsorblock_last_ok {
                            Some(true) => "API connected",
                            Some(false) => "Last API fetch failed (click Retry)",
                            None => "Ready",
                        };
                        let active_rules = SponsorCategory::ALL
                            .iter()
                            .filter(|&&c| self.sponsor_action(c) != SponsorAction::Off)
                            .count();
                        if active_watch_id.is_some() {
                            format!(
                                "{api_hint} · {active_rules} categories active · {} segments on current video",
                                self.sponsor_segments.len()
                            )
                        } else {
                            format!("{api_hint} · {active_rules} categories active")
                        }
                    };

                    let mut sb_toggled = false;
                    let mut sb_retry = false;
                    settings_row(ui, "SponsorBlock", Some(&status_sub), |ui| {
                        sb_toggled = settings_toggle(ui, &mut self.sponsorblock_enabled, "sb_enabled");
                        if self.sponsorblock_enabled && active_watch_id.is_some() {
                            ui.add_space(6.0);
                            if settings_pill_btn(ui, "Retry", None).clicked() {
                                sb_retry = true;
                            }
                        }
                    });
                    if (sb_toggled && self.sponsorblock_enabled) || sb_retry {
                        if let Some(vid) = active_watch_id.as_deref() {
                            self.request_community_meta(vid, true, false);
                            if sb_retry {
                                self.toast("Refreshing SponsorBlock segments...");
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
                                        RichText::new("Category rules")
                                            .font(theme::semibold(12.5))
                                            .color(theme::TEXT),
                                    );
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new("Colors match seekbar markers")
                                            .font(theme::regular(11.0))
                                            .color(theme::TEXT_DIM),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        if sb_preset_chip(ui, "Seekbar only") {
                                            for &cat in SponsorCategory::ALL {
                                                self.sponsorblock_rules
                                                    .insert(cat, SponsorAction::SeekbarOnly);
                                            }
                                        }
                                        if sb_preset_chip(ui, "All auto") {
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
                                        if sb_preset_chip(ui, "Recommended") {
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
                                                            theme::TEXT_DIM
                                                        } else {
                                                            theme::TEXT
                                                        }),
                                                );
                                                ui.label(
                                                    RichText::new(cat.description())
                                                        .font(theme::regular(11.0))
                                                        .color(theme::TEXT_DIM),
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
                                                            theme::TEXT_DIM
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
                            "Skip in background tabs",
                            Some("Auto-skip matching segments in unpaused background tabs (podcasts & music)."),
                            |ui| {
                                settings_toggle(ui, &mut self.sponsorblock_skip_bg, "sb_skip_bg");
                            },
                        );
                        ui.add_space(6.0);
                        settings_row(
                            ui,
                            "On-player skip notice with Undo",
                            Some("Show a floating Undo pill after skipping so you can jump back with one click."),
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
                            "Whitelisted channels",
                            Some("Skip nothing on channels you want to support directly."),
                            |ui| {
                                if let Some((cid, cname)) = &cur_channel {
                                    let cid_str = cid.as_deref().unwrap_or("");
                                    let already =
                                        self.is_channel_whitelisted_for_sb(cid.as_deref(), cname);
                                    if already {
                                        if settings_pill_btn(
                                            ui,
                                            &format!("Unwhitelist {}", truncate_label(cname, 18)),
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
                                        &format!("+ Whitelist {}", truncate_label(cname, 18)),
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
                                                    .color(theme::TEXT),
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
                                        .on_hover_text("Click to remove from whitelist");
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
                                "Crowd-sourced non-clickbait branding · Fetching current video..."
                                    .to_owned()
                            } else if self.dearrow_has_title(vid, orig_title) {
                                if self.dearrow_show_original.contains(vid) {
                                    "Active · Showing original title for current video".to_owned()
                                } else {
                                    "Active · Current video title replaced by DeArrow".to_owned()
                                }
                            } else if !self.dearrow_cache.is_empty() {
                                format!(
                                    "Crowd-sourced non-clickbait branding · {} cached lookups",
                                    self.dearrow_cache.len()
                                )
                            } else {
                                "Replace clickbait video titles & thumbnails via crowd-sourced branding."
                                    .to_owned()
                            }
                        } else if !self.dearrow_cache.is_empty() {
                            format!(
                                "Crowd-sourced non-clickbait branding · {} cached lookups",
                                self.dearrow_cache.len()
                            )
                        } else {
                            "Replace clickbait video titles & thumbnails via crowd-sourced branding."
                                .to_owned()
                        }
                    } else {
                        "Replace clickbait video titles & thumbnails via crowd-sourced branding."
                            .to_owned()
                    };
                    settings_row(ui, "DeArrow", Some(&da_sub), |ui| {
                        changed = settings_toggle(ui, &mut self.dearrow_enabled, "dearrow");
                        if self.dearrow_enabled && cur_vid.is_some() {
                            ui.add_space(6.0);
                            if settings_pill_btn(ui, "Refresh", None).clicked() {
                                refresh_da = true;
                            }
                        }
                    });
                    if self.dearrow_enabled {
                        ui.add_space(6.0);
                        let mut sub_changed = false;
                        settings_row(
                            ui,
                            "Replace titles",
                            Some("Use crowd-sourced non-clickbait titles on Watch, tabs, and feeds."),
                            |ui| {
                                sub_changed |=
                                    settings_toggle(ui, &mut self.dearrow_titles, "dearrow_titles");
                            },
                        );
                        ui.add_space(4.0);
                        settings_row(
                            ui,
                            "Replace thumbnails",
                            Some("Swap clickbait thumbnails with real video frames from DeArrow."),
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
                            "Apply on feed cards",
                            Some("Look up DeArrow branding for visible cards on Home, Subscriptions, Search & Up Next."),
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
                                format!("Showing estimated dislike counts · Current video: {d}")
                            } else if self.ryd_inflight.contains(vid) {
                                "Showing estimated dislike counts · Fetching current video..."
                                    .to_owned()
                            } else {
                                "Show estimated dislike counts beside the Dislike button (works on Watch, Tabs & Shorts).".to_owned()
                            }
                        } else {
                            "Show estimated dislike counts beside the Dislike button (works on Watch, Tabs & Shorts).".to_owned()
                        }
                    } else {
                        "Show estimated dislike counts beside the Dislike button.".to_owned()
                    };
                    settings_row(ui, "Return YouTube Dislike", Some(&ryd_sub), |ui| {
                        changed = settings_toggle(ui, &mut self.ryd_enabled, "ryd");
                        if self.ryd_enabled && cur_vid.is_some() {
                            ui.add_space(6.0);
                            if settings_pill_btn(ui, "Refresh", None).clicked() {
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
                                self.toast("Refreshing dislike count...");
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
            self.toast("Connections settings reset to defaults");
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
            Some("Content filters, local channel blocklist & session Incognito Mode."),
            Some("Reset filters"),
            &mut reset_clicked,
            |ui| {
                let mut count = 0usize;
                if m_incog {
                    count += 1;
                    let mut next = self.incognito_mode;
                    settings_row(
                        ui,
                        "Incognito Mode (session)",
                        Some("Pause local watch history, search history, resume positions, last-watched persistence & YouTube watchtime pings."),
                        |ui| {
                            if settings_toggle(ui, &mut next, "privacy_incognito") {
                                self.incognito_mode = next;
                                if next {
                                    self.toast("Incognito Mode ON — history & pings paused");
                                } else {
                                    self.toast("Incognito Mode OFF — normal history resumed");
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
                        "Hide Shorts globally",
                        Some("Hide Shorts shelves, sidebar link & Short cards across Home, Subscriptions, Trending, Search, Channel feeds, and Up Next."),
                        |ui| {
                            if settings_toggle(ui, &mut self.hide_shorts, "privacy_hide_shorts") {
                                if self.hide_shorts {
                                    self.toast("Shorts hidden globally");
                                } else {
                                    self.toast("Shorts visible again");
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
                        "Title keyword spoiler filters",
                        Some("Hide videos whose title matches any keyword (case-insensitive, comma-separated)."),
                        |ui| {
                            let mut submit = false;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                let resp = Frame::new()
                                    .fill(theme::SURFACE)
                                    .stroke(Stroke::new(1.0, theme::card_stroke()))
                                    .corner_radius(8)
                                    .inner_margin(Margin::symmetric(8, 5))
                                    .show(ui, |ui| {
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.title_filter_input)
                                                .hint_text("e.g. finale, spoiler, leaked")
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
                                if settings_pill_btn(ui, "Add", None).clicked() {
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
                                    self.toast(format!(
                                        "Added {added} spoiler keyword filter{}",
                                        if added == 1 { "" } else { "s" }
                                    ));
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
                                                .color(theme::TEXT),
                                        )
                                        .fill(Color32::from_white_alpha(14))
                                        .stroke(Stroke::new(1.0, Color32::from_white_alpha(24)))
                                        .corner_radius(14)
                                        .min_size(Vec2::new(0.0, 24.0)),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text("Click to remove keyword filter");
                                if chip.clicked() {
                                    remove_idx = Some(idx);
                                }
                            }
                            if self.title_filter_keywords.len() >= 2
                                && settings_pill_btn(ui, "Clear all", Some(icon::TRASH_2)).clicked()
                            {
                                clear_all = true;
                            }
                        });
                        if clear_all {
                            self.title_filter_keywords.clear();
                            self.toast("Cleared title keyword filters");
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
                        "Blocked channels",
                        Some("Locally blocked channels are hidden on Home, Subscriptions, Trending, Search, and Up Next (or use ⋮ on any video card)."),
                        |ui| {
                            let mut submit = false;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                let resp = Frame::new()
                                    .fill(theme::SURFACE)
                                    .stroke(Stroke::new(1.0, theme::card_stroke()))
                                    .corner_radius(8)
                                    .inner_margin(Margin::symmetric(8, 5))
                                    .show(ui, |ui| {
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.block_channel_input)
                                                .hint_text("Channel name or UC... ID")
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
                                if settings_pill_btn(ui, "Block", None).clicked() {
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
                            RichText::new("No blocked channels yet — right-click or open ⋮ on any card -> \"Block channel locally\".")
                                .font(theme::regular(11.5))
                                .color(theme::TEXT_DIM),
                        );
                    } else {
                        let mut remove_idx: Option<usize> = None;
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                            for (idx, ch) in self.blocked_channels.iter().enumerate() {
                                let label = format!("{}  ×", truncate_label(&ch.name, 26));
                                let tip = match &ch.channel_id {
                                    Some(cid) => format!("{} ({cid}) — click to unblock", ch.name),
                                    None => format!("{} — click to unblock", ch.name),
                                };
                                let chip = ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(label)
                                                .font(theme::medium(11.5))
                                                .color(theme::TEXT),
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
                            self.toast(format!("Unblocked {}", removed.name));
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
            self.toast("Filters & privacy settings reset");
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
            Some("Click any shortcut pill and press a key combination (Esc cancels)."),
            Some("Reset defaults"),
            &mut reset_clicked,
            |ui| {
                for (idx, slot) in slots.into_iter().enumerate() {
                    if idx > 0 {
                        settings_divider(ui);
                    }
                    let listening = self.rebinding_shortcut == Some(slot);
                    settings_row_compact(ui, slot.label(), None, |ui| {
                        let label = if listening {
                            "Press key...".to_owned()
                        } else {
                            self.shortcuts.get(slot).display()
                        };
                        let btn = egui::Button::new(
                            RichText::new(label)
                                .font(theme::medium(12.5))
                                .color(if listening {
                                    Color32::WHITE
                                } else {
                                    theme::TEXT
                                }),
                        )
                        .min_size(Vec2::new(118.0, 30.0))
                        .fill(if listening {
                            theme::YT_BLUE
                        } else if theme::is_translucent() {
                            Color32::from_rgba_unmultiplied(255, 255, 255, 20)
                        } else {
                            theme::CHIP
                        })
                        .stroke(Stroke::new(
                            1.0,
                            if listening {
                                theme::YT_BLUE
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
            self.toast("Keyboard shortcuts reset to defaults");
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
        let sub = match &self.diagnostics_snapshot {
            Some(snap) => format!(
                "yt-rust v{} ({}/{}) · Last checked {}",
                env!("CARGO_PKG_VERSION"),
                std::env::consts::OS,
                std::env::consts::ARCH,
                snap.checked_at
            ),
            None => format!(
                "yt-rust v{} ({}/{}) · Checking local components & APIs...",
                env!("CARGO_PKG_VERSION"),
                std::env::consts::OS,
                std::env::consts::ARCH,
            ),
        };

        settings_group_frame_ex(
            ui,
            group,
            Some(&sub),
            if self.diagnostics_loading {
                None
            } else {
                Some("Re-run checks")
            },
            &mut rerun_clicked,
            |ui| {
                if self.diagnostics_loading && self.diagnostics_snapshot.is_none() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("Running component & connectivity checks...")
                                .font(theme::regular(13.0))
                                .color(theme::TEXT_DIM),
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
                        "Active (Audio-Only)".into()
                    } else {
                        "Active".into()
                    };
                    mpv_item.detail = format!(
                        "{} · hwdec={}",
                        mpv.dll_path.display(),
                        self.hwdec_mode.mpv_value()
                    );
                    mpv_item.level = crate::diag::HealthLevel::Ok;
                } else if mpv_item.level == crate::diag::HealthLevel::Ok {
                    mpv_item.status = "Standby".into();
                    mpv_item.detail = format!(
                        "{} · hwdec={}",
                        mpv_item.detail,
                        self.hwdec_mode.mpv_value()
                    );
                    mpv_item.level = crate::diag::HealthLevel::Info;
                }

                let mut wv_item = snap.webview.clone();
                wv_item.detail = format!(
                    "{} · PO Token mode: {}",
                    wv_item.detail,
                    self.po_token_mode.label()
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
                let cache_sub = format!(
                    "Total app cache & logs: {} (excludes offline downloads folder)",
                    crate::diag::format_bytes(cache.total_bytes)
                );
                settings_row_ex(ui, "Cache & Storage", Some(&cache_sub), 620.0, 315.0, |ui| {
                    if settings_pill_btn(ui, "Open data folder", Some(icon::FOLDER_OPEN)).clicked() {
                        open_path_in_os(&self.backend.data_dir);
                    }
                    if self.diagnostics_clearing_cache {
                        ui.spinner();
                    } else if settings_pill_btn(ui, "Clear temp cache", Some(icon::TRASH_2))
                        .on_hover_text("Clears playback-cache and yt-dlp cache without signing you out")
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
                        let rows = [
                            ("Playback cache", crate::diag::format_bytes(cache.playback_cache_bytes)),
                            ("yt-dlp cache", crate::diag::format_bytes(cache.ytdlp_cache_bytes)),
                            ("EJS cipher solver", crate::diag::format_bytes(cache.ejs_bytes)),
                            ("WebView profiles", crate::diag::format_bytes(cache.webview_bytes)),
                            (
                                "Logs (app / hang / crash)",
                                format!(
                                    "{} · {} stall(s){}",
                                    crate::diag::format_bytes(cache.logs_bytes),
                                    cache.hang_log_lines,
                                    if cache.crash_log_exists {
                                        " · crash.log present"
                                    } else {
                                        ""
                                    }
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
                                        .color(theme::TEXT),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(value)
                                                .font(theme::medium(12.0))
                                                .color(theme::TEXT_DIM),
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
                    format!("Log file: {}", log_path.display())
                } else {
                    "No app.log written yet.".to_owned()
                };
                settings_row_ex(
                    ui,
                    "Diagnostics Report & Logs",
                    Some(&log_sub),
                    740.0,
                    425.0,
                    |ui| {
                    if settings_pill_btn(ui, "Copy report & logs", Some(icon::COPY)).clicked() {
                        let open_tabs =
                            usize::from(self.watch.is_some()) + self.bg_player_tabs.len();
                        let runtime = vec![
                            ("Signed in", self.signed_in.to_string()),
                            ("TV Playback Link", self.tv_auth_linked.to_string()),
                            ("Active player tabs", open_tabs.to_string()),
                            ("hwdec", self.hwdec_mode.mpv_value().to_owned()),
                            ("PO Token mode", self.po_token_mode.label().to_owned()),
                            (
                                "SponsorBlock / DeArrow / RYD",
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
                        self.toast("Copied diagnostics report & recent logs");
                    }
                    if cache.app_log_exists
                        && settings_pill_btn(ui, "Open app.log", Some(icon::LINK)).clicked()
                    {
                        open_path_in_os(&log_path);
                    }
                    let log_toggle_lbl = if self.diagnostics_show_logs {
                        "Hide logs"
                    } else {
                        "Preview logs"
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
                                        "(No recent log entries in app.log)"
                                    } else {
                                        snap.recent_log_tail.trim()
                                    };
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(text)
                                                .font(egui::FontId::monospace(11.0))
                                                .color(theme::TEXT_DIM),
                                        )
                                        .wrap()
                                        .selectable(true),
                                    );
                                });
                        });
                }
            },
        );

        if rerun_clicked {
            self.diagnostics_loading = true;
            let _ = self.backend.tx.send(Request::RunDiagnostics);
            self.toast("Refreshing diagnostics...");
        }
        true
    }
}

fn open_path_in_os(path: &std::path::Path) {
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
    let hay = format!("{} {}", group.to_ascii_lowercase(), text.to_ascii_lowercase());
    words.iter().all(|w| hay.contains(w.as_str()))
}

fn settings_tab_icon(tab: SettingsTab) -> char {
    match tab {
        SettingsTab::Account => icon::CIRCLE_USER,
        SettingsTab::Playback => icon::PLAY,
        SettingsTab::Ai => icon::SPARKLES,
        SettingsTab::Appearance => icon::SPARKLES,
        SettingsTab::Engine => icon::SETTINGS,
        SettingsTab::Connections => icon::LINK,
        SettingsTab::Privacy => icon::HISTORY,
        SettingsTab::Shortcuts => icon::COMPASS,
        SettingsTab::Diagnostics => icon::RADIO,
    }
}

fn settings_group_icon(title: &str) -> char {
    match title {
        "Account" => icon::CIRCLE_USER,
        "Playback" => icon::PLAY,
        "AI & Auto-Cut" => icon::SPARKLES,
        "Appearance" => icon::SPARKLES,
        "Downloads & Engine" | "Engine & Storage" | "Engine" => icon::SETTINGS,
        "Connections" => icon::LINK,
        "Filters & Privacy" => icon::HISTORY,
        "Keyboard shortcuts" | "Shortcuts" => icon::COMPASS,
        "Health & Diagnostics" => icon::RADIO,
        _ => icon::SETTINGS,
    }
}

fn settings_group_frame(
    ui: &mut egui::Ui,
    title: &str,
    subtitle: Option<&str>,
    add: impl FnOnce(&mut egui::Ui),
) {
    let mut ignored = false;
    settings_group_frame_ex(ui, title, subtitle, None, &mut ignored, add);
}

fn settings_group_frame_ex(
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
            let text_w = (card_inner_w - 46.0 - action_reserve).max(110.0);
            ui.horizontal_top(|ui| {
                let (badge_rect, _) =
                    ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                ui.painter().rect_filled(
                    badge_rect,
                    8.0,
                    theme::YT_BLUE.gamma_multiply(0.16),
                );
                theme::draw_icon_centered(
                    ui.painter(),
                    badge_rect.center(),
                    settings_group_icon(title),
                    15.0,
                    theme::YT_BLUE,
                );
                ui.add_space(6.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(text_w, 0.0),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.add(
                            egui::Label::new(
                                RichText::new(title)
                                    .font(theme::semibold(15.5))
                                    .color(Color32::WHITE),
                            )
                            .wrap(),
                        );
                        if let Some(sub) = subtitle {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(sub)
                                        .font(theme::regular(12.0))
                                        .color(theme::TEXT_DIM),
                                )
                                .wrap(),
                            );
                        }
                    },
                );
                if let Some(act_lbl) = header_action {
                    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(act_lbl)
                                        .font(theme::medium(11.5))
                                        .color(theme::TEXT_DIM),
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

fn settings_divider(ui: &mut egui::Ui) {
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

fn settings_row(
    ui: &mut egui::Ui,
    title: &str,
    desc: Option<&str>,
    control: impl FnOnce(&mut egui::Ui),
) {
    settings_row_ex(ui, title, desc, 420.0, 205.0, control);
}

fn settings_row_compact(
    ui: &mut egui::Ui,
    title: &str,
    desc: Option<&str>,
    control: impl FnOnce(&mut egui::Ui),
) {
    settings_row_ex(ui, title, desc, 280.0, 148.0, control);
}

fn settings_row_ex(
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
                        .color(Color32::WHITE),
                )
                .wrap(),
            );
            if let Some(d) = desc {
                ui.add_space(2.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(d)
                            .font(theme::regular(12.0))
                            .color(theme::TEXT_DIM),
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
                            .color(Color32::WHITE),
                    )
                    .wrap(),
                );
                if let Some(d) = desc {
                    ui.add_space(2.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(d)
                                .font(theme::regular(12.0))
                                .color(theme::TEXT_DIM),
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

fn settings_toggle(ui: &mut egui::Ui, value: &mut bool, id_salt: &str) -> bool {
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
        theme::CHIP_HOVER
    };
    let on_col = theme::YT_BLUE;
    let fill = Color32::from_rgb(
        (off_col.r() as f32 + (on_col.r() as f32 - off_col.r() as f32) * t).round() as u8,
        (off_col.g() as f32 + (on_col.g() as f32 - off_col.g() as f32) * t).round() as u8,
        (off_col.b() as f32 + (on_col.b() as f32 - off_col.b() as f32) * t).round() as u8,
    );
    ui.painter().rect_filled(rect, 11.0, fill);
    let knob_x = rect.left() + 11.0 + t * (rect.width() - 22.0);
    ui.painter()
        .circle_filled(pos2(knob_x, rect.center().y), 8.0, Color32::WHITE);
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
        theme::CHIP
    };
    ui.add(
        egui::Button::new(RichText::new(text).font(theme::medium(12.5)).color(Color32::WHITE))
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
        Color32::from_white_alpha(28)
    } else if resp.hovered() {
        if theme::is_translucent() {
            Color32::from_rgba_unmultiplied(255, 255, 255, 28)
        } else {
            theme::CHIP_HOVER
        }
    } else if theme::is_translucent() {
        Color32::from_rgba_unmultiplied(255, 255, 255, 16)
    } else {
        theme::CHIP
    };
    let stroke_col = if resp.hovered() {
        Color32::from_white_alpha(48)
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
        Color32::WHITE,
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
        Color32::WHITE,
    );
    theme::draw_icon_centered(
        ui.painter(),
        pos2(rect.right() - 15.0, rect.center().y),
        icon::CHEVRON_DOWN,
        12.5,
        theme::TEXT_DIM,
    );
    resp
}

fn settings_dropdown<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    id_salt: &str,
    width: f32,
    current: &mut T,
    items: impl AsRef<[T]>,
    label_fn: impl Fn(T) -> &'static str,
) -> bool {
    let mut changed = false;
    let items = items.as_ref();
    ui.push_id(id_salt, |ui| {
        let trigger = paint_dropdown_trigger(ui, width, label_fn(*current));
        let menu_w = width.max(196.0);
        egui::Popup::menu(&trigger).show(|ui| {
            ui.set_width(menu_w);
            ui.set_max_width(menu_w);
            ui.spacing_mut().item_spacing.y = 2.0;
            for &item in items {
                let selected = *current == item;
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
        let menu_w = width.max(248.0);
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

fn settings_slider_u32(
    ui: &mut egui::Ui,
    id_salt: &str,
    value: &mut u32,
    range: std::ops::RangeInclusive<u32>,
    track_width: f32,
    suffix: &str,
) -> bool {
    let min_v = *range.start();
    let max_v = *range.end().max(&min_v);
    let span = (max_v - min_v).max(1) as f32;
    let mut changed = false;
    let badge_w = 50.0;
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
                    let next = min_v + (frac * span).round() as u32;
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
                theme::CHIP_HOVER
            };
            ui.painter().rect_filled(track_rect, 2.5, track_bg);

            let thumb_x = bar_left + frac * bar_w;
            let fill_rect = Rect::from_min_max(pos2(bar_left, cy - 2.5), pos2(thumb_x, cy + 2.5));
            ui.painter().rect_filled(fill_rect, 2.5, theme::YT_BLUE);

            let active_t = ui.ctx().animate_bool_with_time(
                egui::Id::unique(("settings_slider_thumb", id_salt)),
                resp.hovered() || resp.dragged(),
                0.12,
            );
            if active_t > 0.02 {
                ui.painter().circle_filled(
                    pos2(thumb_x, cy),
                    10.5 * active_t,
                    theme::YT_BLUE.gamma_multiply(0.24 * active_t),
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
                theme::TEXT,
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
            theme::YT_BLUE,
            theme::YT_BLUE.gamma_multiply(0.16),
            theme::YT_BLUE.gamma_multiply(0.45),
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
                .color(theme::TEXT),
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
