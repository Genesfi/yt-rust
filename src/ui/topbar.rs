use std::time::{Duration, Instant};

use egui::{
    Align, Align2, Color32, CornerRadius, Frame, Key, Layout, Margin, Rect, RichText, Sense,
    Stroke, Vec2, pos2,
};

use crate::backend::Request;
use crate::i18n;
use crate::innertube;
use crate::model::{NotificationMenuItem, VideoItem};
use crate::theme::{self, icon};

use super::cards::{
    GridAction, draw_avatar, draw_thumbnail, draw_video_context_menu, icon_circle_button,
};
use super::{NotifFilter, Page, YtApp};

impl YtApp {
    pub(super) fn draw_top_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("top_bar")
            .default_size(58.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(theme::chrome_bg())
                    .inner_margin(Margin::symmetric(16, 10)),
            )
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    // Hamburger menu button with smooth hover circle
                    let (menu_rect, menu_resp) =
                        ui.allocate_exact_size(Vec2::splat(36.0), Sense::click());
                    let menu_hover = ui.ctx().animate_bool_with_time(
                        egui::Id::unique("topbar_menu_hover"),
                        menu_resp.hovered(),
                        0.14,
                    );
                    if menu_hover > 0.01 {
                        ui.painter().circle_filled(
                            menu_rect.center(),
                            17.0,
                            theme::chip().gamma_multiply(menu_hover),
                        );
                    }
                    if menu_resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    for dy in [-5.0f32, 0.0, 5.0] {
                        let y = menu_rect.center().y + dy;
                        ui.painter().line_segment(
                            [
                                pos2(menu_rect.center().x - 8.5, y),
                                pos2(menu_rect.center().x + 8.5, y),
                            ],
                            Stroke::new(1.6, theme::text()),
                        );
                    }
                    if menu_resp.clicked() {
                        self.sidebar_expanded = !self.sidebar_expanded;
                    }

                    ui.add_space(6.0);

                    if (!self.nav_back.is_empty()
                        || self.page == Page::Watch
                        || self.page == Page::Shorts)
                        && icon_circle_button(ui, icon::CHEVRON_LEFT, 18.0, i18n::t("topbar.back_tip"))
                    {
                        self.nav_go_back();
                    }
                    if !self.nav_forward.is_empty()
                        && icon_circle_button(
                            ui,
                            icon::CHEVRON_RIGHT,
                            18.0,
                            i18n::t("topbar.forward_tip"),
                        )
                    {
                        self.nav_go_forward();
                    }
                    if !self.nav_back.is_empty()
                        || !self.nav_forward.is_empty()
                        || self.page == Page::Watch
                        || self.page == Page::Shorts
                    {
                        ui.add_space(4.0);
                    }

                    // App brand badge
                    let badge_w = 28.0;
                    let badge_gap = 7.0;
                    let rs_gap = 2.5;
                    let yt_galley = ui.painter().layout_no_wrap(
                        "YT".to_owned(),
                        theme::bold(17.5),
                        theme::text(),
                    );
                    let rs_galley = ui.painter().layout_no_wrap(
                        "rs".to_owned(),
                        theme::semibold(10.0),
                        theme::text_dim(),
                    );
                    let logo_w = if self.show_topbar_brand_text {
                        (badge_w
                            + badge_gap
                            + yt_galley.size().x
                            + rs_gap
                            + rs_galley.size().x
                            + 4.0)
                            .ceil()
                    } else {
                        badge_w + 4.0
                    };
                    let (logo_rect, logo_resp) =
                        ui.allocate_exact_size(Vec2::new(logo_w, 28.0), Sense::click());
                    if logo_resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    let badge = Rect::from_min_size(
                        pos2(logo_rect.left(), logo_rect.center().y - 10.0),
                        Vec2::new(badge_w, 20.0),
                    );
                    theme::draw_app_logo(ui.painter(), badge, self.app_logo);
                    if self.show_topbar_brand_text {
                        let yt_pos = pos2(
                            badge.right() + badge_gap,
                            logo_rect.center().y - yt_galley.size().y * 0.5,
                        );
                        let rs_pos = pos2(
                            yt_pos.x + yt_galley.size().x + rs_gap,
                            logo_rect.center().y - 5.0 - rs_galley.size().y * 0.5,
                        );
                        ui.painter().galley(yt_pos, yt_galley, theme::text());
                        ui.painter().galley(rs_pos, rs_galley, theme::text_dim());
                    }
                    if logo_resp.clicked() {
                        self.page = Page::Home;
                    }

                    // Centered pill Search bar
                    let total_avail = ui.available_width();
                    let incog_reserve = if self.incognito_mode { 98.0 } else { 38.0 };
                    let right_reserve = if self.signed_in {
                        if self.show_topbar_account_name {
                            280.0
                        } else {
                            132.0
                        }
                    } else {
                        148.0
                    } + incog_reserve;
                    let search_w = (total_avail - right_reserve - 16.0).clamp(120.0, 560.0);
                    let left_pad = ((total_avail - right_reserve - search_w) * 0.5).max(8.0);
                    ui.add_space(left_pad);

                    let pill_h = 38.0;
                    let (pill_rect, _) =
                        ui.allocate_exact_size(Vec2::new(search_w, pill_h), Sense::hover());

                    let search_id = ui.scope_id().with("search_input_box");
                    let search_focused = ui.ctx().memory(|m| m.has_focus(search_id));
                    let focus_t = ui.ctx().animate_bool_with_time(
                        egui::Id::unique("search_focus_anim"),
                        search_focused,
                        0.16,
                    );

                    ui.painter().rect_filled(
                        pill_rect,
                        CornerRadius::same(19),
                        if theme::is_dark() {
                            Color32::from_rgb(18, 18, 18)
                        } else {
                            Color32::WHITE
                        },
                    );
                    let border_col = theme::lerp_color(
                        theme::border(),
                        Color32::from_rgb(28, 98, 185),
                        focus_t,
                    );
                    ui.painter().rect_stroke(
                        pill_rect,
                        CornerRadius::same(19),
                        Stroke::new(1.0 + 0.4 * focus_t, border_col),
                        egui::StrokeKind::Inside,
                    );

                    // Search button cap on right of pill
                    let btn_w = 56.0;
                    let btn_rect = Rect::from_min_max(
                        pos2(pill_rect.right() - btn_w, pill_rect.top()),
                        pill_rect.max,
                    );
                    let btn_resp =
                        ui.interact(btn_rect, ui.scope_id().with("search_btn"), Sense::click());
                    let btn_hover_t = ui.ctx().animate_bool_with_time(
                        egui::Id::unique("search_btn_hover"),
                        btn_resp.hovered(),
                        0.12,
                    );
                    if btn_resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    let btn_fill = theme::lerp_color(
                        theme::chip(),
                        theme::chip_hover(),
                        btn_hover_t,
                    );
                    ui.painter().rect_filled(
                        btn_rect,
                        CornerRadius {
                            nw: 0,
                            sw: 0,
                            ne: 19,
                            se: 19,
                        },
                        btn_fill,
                    );
                    ui.painter().line_segment(
                        [btn_rect.left_top(), btn_rect.left_bottom()],
                        Stroke::new(1.0, theme::border()),
                    );
                    theme::draw_icon_centered(
                        ui.painter(),
                        btn_rect.center(),
                        icon::SEARCH,
                        16.0,
                        theme::text(),
                    );
                    if btn_resp.clicked() {
                        self.submit_search();
                    }

                    // Input vertically centered inside left portion of pill
                    let clear_w = if self.search_input.is_empty() { 0.0 } else { 28.0 };
                    let input_rect = Rect::from_min_max(
                        pos2(pill_rect.left() + 16.0, pill_rect.center().y - 10.0),
                        pos2(btn_rect.left() - clear_w - 4.0, pill_rect.center().y + 10.0),
                    );
                    let mut input_ui =
                        ui.new_child(egui::UiBuilder::new().max_rect(input_rect));
                    let edit_resp = input_ui.add_sized(
                        input_rect.size(),
                        egui::TextEdit::singleline(&mut self.search_input)
                            .id(search_id)
                            .frame(Frame::NONE)
                            .font(theme::regular(14.0))
                            .hint_text(
                                RichText::new(i18n::t("topbar.search_placeholder"))
                                    .color(theme::text_faint()),
                            ),
                    );
                    if edit_resp.gained_focus()
                        && (!self.search_input.trim().is_empty() || !self.search_history.is_empty())
                    {
                        self.search_popup_open = true;
                    }
                    if edit_resp.changed() {
                        let q = self.search_input.trim().to_owned();
                        if q.is_empty() {
                            self.search_suggestions.clear();
                            self.last_suggest_edit = None;
                            self.search_popup_open = !self.search_history.is_empty();
                        } else if innertube::extract_video_id(&q).is_some() {
                            self.search_suggestions.clear();
                            self.search_popup_open = false;
                            self.last_suggest_edit = None;
                        } else {
                            self.search_popup_open = true;
                            self.last_suggest_edit = Some(Instant::now());
                        }
                    }
                    if let Some(edited_at) = self.last_suggest_edit {
                        if edited_at.elapsed() >= Duration::from_millis(180) {
                            self.last_suggest_edit = None;
                            let q = self.search_input.trim().to_owned();
                            if !q.is_empty() && q != self.last_suggest_query {
                                self.last_suggest_query = q.clone();
                                let _ = self.backend.tx.send(Request::SearchSuggest { query: q });
                            }
                        } else {
                            ui.ctx().request_repaint_after(Duration::from_millis(60));
                        }
                    }
                    if edit_resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        self.search_popup_open = false;
                        self.submit_search();
                    }
                    if self.search_popup_open
                        && !edit_resp.has_focus()
                        && ui.input(|i| i.key_pressed(Key::Escape))
                    {
                        self.search_popup_open = false;
                    }
                    if !self.search_input.is_empty() {
                        let clear_rect = Rect::from_min_max(
                            pos2(btn_rect.left() - clear_w, pill_rect.top()),
                            pos2(btn_rect.left(), pill_rect.bottom()),
                        );
                        let clr = ui.interact(
                            clear_rect,
                            ui.scope_id().with("clr_search"),
                            Sense::click(),
                        );
                        theme::draw_icon_centered(
                            ui.painter(),
                            clear_rect.center(),
                            icon::X,
                            14.0,
                            if clr.hovered() {
                                theme::text()
                            } else {
                                theme::text_dim()
                            },
                        );
                        if clr.clicked() {
                            self.search_input.clear();
                            self.search_suggestions.clear();
                            self.search_popup_open = !self.search_history.is_empty();
                        }
                    }

                    let show_history_mode = self.search_input.trim().is_empty();
                    let popup_items: Vec<String> = if show_history_mode {
                        self.search_history.iter().take(12).cloned().collect()
                    } else if !self.search_suggestions.is_empty() {
                        self.search_suggestions.clone()
                    } else {
                        let ql = self.search_input.trim().to_ascii_lowercase();
                        self.search_history
                            .iter()
                            .filter(|h| h.to_ascii_lowercase().contains(&ql))
                            .take(8)
                            .cloned()
                            .collect()
                    };
                    let showing_history = show_history_mode || self.search_suggestions.is_empty();

                    if self.search_popup_open && !popup_items.is_empty() {
                        let mut picked_suggestion = None;
                        let mut remove_history_entry: Option<String> = None;
                        let popup_pos = pos2(pill_rect.left() + 6.0, pill_rect.bottom() + 6.0);
                        let popup_w = (pill_rect.width() - 12.0).max(200.0);
                        let area_resp = egui::Area::new(egui::Id::unique("search_suggest_popup"))
                            .fixed_pos(popup_pos)
                            .order(egui::Order::Foreground)
                            .show(ui.ctx(), |ui| {
                                Frame::new()
                                    .fill(theme::surface())
                                    .stroke(Stroke::new(1.0, theme::border()))
                                    .corner_radius(14)
                                    .shadow(egui::epaint::Shadow {
                                        offset: [0, 8],
                                        blur: 20,
                                        spread: 2,
                                        color: Color32::from_black_alpha(165),
                                    })
                                    .inner_margin(Margin::symmetric(6, 6))
                                    .show(ui, |ui| {
                                        ui.set_width(popup_w - 12.0);
                                        let row_ico = if showing_history {
                                            icon::HISTORY
                                        } else {
                                            icon::SEARCH
                                        };
                                        for (idx, s) in popup_items.iter().enumerate() {
                                            let row_w = ui.available_width();
                                            let (r, resp) = ui.allocate_exact_size(
                                                Vec2::new(row_w, 36.0),
                                                Sense::click(),
                                            );
                                            let row_hov = resp.hovered() || ui.rect_contains_pointer(r);
                                            if row_hov {
                                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                ui.painter().rect_filled(
                                                    r,
                                                    8.0,
                                                    theme::hover_overlay(18),
                                                );
                                            }
                                            theme::draw_icon_centered(
                                                ui.painter(),
                                                pos2(r.left() + 18.0, r.center().y),
                                                row_ico,
                                                14.0,
                                                theme::text_dim(),
                                            );
                                            let text_right_pad = if showing_history { 42.0 } else { 14.0 };
                                            let text_rect = Rect::from_min_max(
                                                pos2(r.left() + 38.0, r.top()),
                                                pos2((r.right() - text_right_pad).max(r.left() + 60.0), r.bottom()),
                                            );
                                            ui.painter().with_clip_rect(text_rect).text(
                                                pos2(text_rect.left(), r.center().y),
                                                egui::Align2::LEFT_CENTER,
                                                s,
                                                theme::regular(13.0),
                                                theme::text(),
                                            );
                                            let mut rm_clicked = false;
                                            if showing_history {
                                                let x_rect = Rect::from_center_size(
                                                    pos2(r.right() - 20.0, r.center().y),
                                                    Vec2::splat(26.0),
                                                );
                                                let x_resp = ui
                                                    .interact(
                                                        x_rect,
                                                        ui.scope_id().with(("rm_search_hist", idx, s.as_str())),
                                                        Sense::click(),
                                                    )
                                                    .on_hover_text(i18n::t("topbar.remove_search_history"))
                                                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                                                if x_resp.hovered() {
                                                    ui.painter().circle_filled(
                                                        x_rect.center(),
                                                        13.0,
                                                        theme::hover_overlay(24),
                                                    );
                                                }
                                                theme::draw_icon_centered(
                                                    ui.painter(),
                                                    x_rect.center(),
                                                    icon::X,
                                                    11.5,
                                                    if x_resp.hovered() {
                                                        theme::text()
                                                    } else {
                                                        theme::text_dim()
                                                    },
                                                );
                                                if x_resp.clicked() {
                                                    rm_clicked = true;
                                                }
                                            }
                                            if rm_clicked {
                                                remove_history_entry = Some(s.clone());
                                            } else if resp.clicked() {
                                                picked_suggestion = Some(s.clone());
                                            }
                                        }
                                    });
                            });
                        if let Some(rem) = remove_history_entry {
                            self.search_history.retain(|h| h != &rem);
                            if self.search_history.is_empty() && show_history_mode {
                                self.search_popup_open = false;
                            }
                        } else if let Some(s) = picked_suggestion {
                            self.search_input = s;
                            self.search_popup_open = false;
                            self.submit_search();
                        } else if ui.ctx().input(|i| i.pointer.any_pressed())
                            && ui.ctx().input(|i| i.pointer.interact_pos()).is_some_and(|p| {
                                !pill_rect.contains(p) && !area_resp.response.rect.contains(p)
                            })
                        {
                            self.search_popup_open = false;
                        }
                    }

                    // Right side: Account Sign-in / Avatar pill + Notifications Bell + Pin + Incognito
                    let mut bell_anchor: Option<(Rect, bool)> = None;
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if self.signed_in {
                            let label = self
                                .account_name
                                .as_deref()
                                .unwrap_or(i18n::t("topbar.account"))
                                .to_owned();
                            let avatar = self.account_avatar.clone();
                            let own_cid = self.account_channel_id.clone();
                            let draw_account_menu =
                                |ui: &mut egui::Ui, app: &mut YtApp| {
                                    ui.set_width(248.0);
                                    ui.set_max_width(248.0);
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    let sub_id = egui::Id::unique("topbar_acct_switch_sub");
                                    let in_switch = ui
                                        .ctx()
                                        .data(|d| d.get_temp::<bool>(sub_id))
                                        .unwrap_or(false);
                                    if in_switch {
                                        if super::cards::draw_menu_action_row(
                                            ui,
                                            icon::CHEVRON_LEFT,
                                            i18n::t("topbar.switch_account"),
                                            false,
                                        ) {
                                            ui.ctx().data_mut(|d| d.insert_temp(sub_id, false));
                                        }
                                        super::cards::draw_menu_divider(ui);
                                        let saved = app.saved_accounts.clone();
                                        let cur_cid = app.account_channel_id.clone();
                                        let cur_name = app.account_name.clone();
                                        if saved.is_empty() {
                                            super::cards::draw_menu_account_header(
                                                ui,
                                                avatar.as_deref(),
                                                &label,
                                                i18n::t("topbar.active_account"),
                                            );
                                        } else {
                                            for acct in &saved {
                                                let is_current = match (&acct.channel_id, &cur_cid) {
                                                    (Some(a), Some(b)) if !a.is_empty() && !b.is_empty() => a == b,
                                                    _ => cur_name
                                                        .as_deref()
                                                        .is_some_and(|n| n.eq_ignore_ascii_case(&acct.name)),
                                                };
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 6.0;
                                                    let trailing_w = if is_current { 24.0 } else { 26.0 };
                                                    let row_w = (ui.available_width() - trailing_w).max(120.0);
                                                    let (row_rect, row_resp) = ui.allocate_exact_size(
                                                        Vec2::new(row_w, 36.0),
                                                        Sense::click(),
                                                    );
                                                    if is_current {
                                                        ui.painter().rect_filled(
                                                            row_rect,
                                                            8.0,
                                                            theme::yt_blue().gamma_multiply(0.16),
                                                        );
                                                    } else if row_resp.hovered() {
                                                        ui.ctx().set_cursor_icon(
                                                            egui::CursorIcon::PointingHand,
                                                        );
                                                        ui.painter().rect_filled(
                                                            row_rect,
                                                            8.0,
                                                            theme::chip(),
                                                        );
                                                    }
                                                    let av_rect = Rect::from_center_size(
                                                        pos2(row_rect.left() + 18.0, row_rect.center().y),
                                                        Vec2::splat(26.0),
                                                    );
                                                    super::cards::paint_avatar_at(
                                                        ui,
                                                        av_rect,
                                                        acct.avatar.as_deref(),
                                                        &acct.name,
                                                    );
                                                    ui.painter().text(
                                                        pos2(row_rect.left() + 38.0, row_rect.center().y),
                                                        Align2::LEFT_CENTER,
                                                        &acct.name,
                                                        theme::medium(13.0),
                                                        theme::text(),
                                                    );
                                                    if !is_current && row_resp.clicked() {
                                                        ui.ctx().data_mut(|d| d.insert_temp(sub_id, false));
                                                        ui.close();
                                                        app.signing_in = true;
                                                        let _ = app.backend.tx.send(Request::QuickSignIn {
                                                            channel_id: acct.channel_id.clone(),
                                                            name: Some(acct.name.clone()),
                                                        });
                                                    }
                                                    if is_current {
                                                        let (chk_rect, _) = ui.allocate_exact_size(
                                                            Vec2::splat(22.0),
                                                            Sense::hover(),
                                                        );
                                                        theme::draw_icon_centered(
                                                            ui.painter(),
                                                            chk_rect.center(),
                                                            icon::CHECK,
                                                            13.0,
                                                            theme::yt_blue(),
                                                        );
                                                    } else {
                                                        let (rm_rect, rm_resp) = ui.allocate_exact_size(
                                                            Vec2::splat(24.0),
                                                            Sense::click(),
                                                        );
                                                        if rm_resp.hovered() {
                                                            ui.ctx().set_cursor_icon(
                                                                egui::CursorIcon::PointingHand,
                                                            );
                                                            ui.painter().circle_filled(
                                                                rm_rect.center(),
                                                                11.0,
                                                                theme::chip(),
                                                            );
                                                        }
                                                        theme::draw_icon_centered(
                                                            ui.painter(),
                                                            rm_rect.center(),
                                                            icon::X,
                                                            12.0,
                                                            theme::text_dim(),
                                                        );
                                                        if rm_resp
                                                            .on_hover_text(i18n::t("topbar.remove_saved_account"))
                                                            .clicked()
                                                        {
                                                            let _ = app.backend.tx.send(
                                                                Request::RemoveSavedAccount {
                                                                    channel_id: acct.channel_id.clone(),
                                                                    name: Some(acct.name.clone()),
                                                                },
                                                            );
                                                        }
                                                    }
                                                });
                                            }
                                        }
                                        super::cards::draw_menu_divider(ui);
                                        if super::cards::draw_menu_action_row(
                                            ui,
                                            icon::CIRCLE_USER,
                                            i18n::t("topbar.add_account_browser"),
                                            false,
                                        ) {
                                            ui.ctx().data_mut(|d| d.insert_temp(sub_id, false));
                                            ui.close();
                                            app.start_add_account();
                                        }
                                        return;
                                    }

                                    super::cards::draw_menu_account_header(
                                        ui,
                                        avatar.as_deref(),
                                        &label,
                                        i18n::t("topbar.google_account"),
                                    );
                                    super::cards::draw_menu_divider(ui);
                                    if let Some(cid) = own_cid.clone() {
                                        if super::cards::draw_menu_action_row(
                                            ui,
                                            icon::USER,
                                            i18n::t("topbar.view_your_channel"),
                                            false,
                                        ) {
                                            ui.close();
                                            app.open_channel(cid, label.clone());
                                        }
                                    }
                                    let switch_lbl = if app.saved_accounts.len() > 1 {
                                        format!(
                                            "{}  ›",
                                            i18n::tf(
                                                "topbar.switch_account_count",
                                                &[("count", &app.saved_accounts.len().to_string())]
                                            )
                                        )
                                    } else {
                                        format!("{}  ›", i18n::t("topbar.switch_account"))
                                    };
                                    if super::cards::draw_menu_action_row(
                                        ui,
                                        icon::CIRCLE_USER,
                                        &switch_lbl,
                                        false,
                                    ) {
                                        ui.ctx().data_mut(|d| d.insert_temp(sub_id, true));
                                    }
                                    let name_toggle = if app.show_topbar_account_name {
                                        i18n::t("topbar.hide_topbar_name")
                                    } else {
                                        i18n::t("topbar.show_topbar_name")
                                    };
                                    if super::cards::draw_menu_action_row(
                                        ui,
                                        icon::CIRCLE_USER,
                                        name_toggle,
                                        false,
                                    ) {
                                        app.show_topbar_account_name =
                                            !app.show_topbar_account_name;
                                        ui.close();
                                    }
                                    if super::cards::draw_menu_action_row(
                                        ui,
                                        icon::SETTINGS,
                                        i18n::t("nav.settings"),
                                        false,
                                    ) {
                                        ui.close();
                                        app.page = Page::Settings;
                                    }
                                    super::cards::draw_menu_divider(ui);
                                    if super::cards::draw_menu_action_row(
                                        ui,
                                        icon::LOG_OUT,
                                        i18n::t("topbar.sign_out"),
                                        true,
                                    ) {
                                        ui.ctx().data_mut(|d| d.insert_temp(sub_id, false));
                                        ui.close();
                                        app.sign_out_modal_open = true;
                                    }
                                };
                            if self.show_topbar_account_name {
                                let galley = ui.painter().layout_no_wrap(
                                    label.clone(),
                                    theme::medium(13.0),
                                    theme::text(),
                                );
                                let text_w = galley.size().x.min(130.0);
                                let pill_w = 8.0 + 26.0 + 8.0 + text_w + 6.0 + 14.0 + 10.0;
                                let (pill_rect, pill_resp) = ui.allocate_exact_size(
                                    Vec2::new(pill_w, 34.0),
                                    Sense::click(),
                                );
                                let pill_resp = pill_resp
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text(i18n::tf(
                                        "topbar.account_menu_tip",
                                        &[("name", &label)],
                                    ));
                                let pill_fill = if pill_resp.is_pointer_button_down_on() {
                                    theme::hover_overlay(28)
                                } else if pill_resp.hovered() {
                                    theme::chip_hover()
                                } else if theme::is_translucent() {
                                    theme::hover_overlay(16)
                                } else {
                                    theme::chip()
                                };
                                ui.painter().rect_filled(pill_rect, 17.0, pill_fill);
                                ui.painter().rect_stroke(
                                    pill_rect,
                                    17.0,
                                    Stroke::new(1.0, theme::card_stroke()),
                                    egui::StrokeKind::Inside,
                                );
                                let av_rect = Rect::from_min_size(
                                    pos2(pill_rect.left() + 4.0, pill_rect.center().y - 13.0),
                                    Vec2::splat(26.0),
                                );
                                super::cards::paint_avatar_at(
                                    ui,
                                    av_rect,
                                    avatar.as_deref(),
                                    &label,
                                );
                                let clip = Rect::from_min_max(
                                    pos2(av_rect.right() + 7.0, pill_rect.top()),
                                    pos2(pill_rect.right() - 24.0, pill_rect.bottom()),
                                );
                                ui.painter().with_clip_rect(clip).galley(
                                    pos2(clip.left(), pill_rect.center().y - galley.size().y * 0.5),
                                    galley,
                                    theme::text(),
                                );
                                theme::draw_icon_centered(
                                    ui.painter(),
                                    pos2(pill_rect.right() - 13.0, pill_rect.center().y),
                                    icon::CHEVRON_DOWN,
                                    12.0,
                                    theme::text_dim(),
                                );
                                if pill_resp.clicked() {
                                    ui.ctx().data_mut(|d| {
                                        d.insert_temp(
                                            egui::Id::unique("topbar_acct_switch_sub"),
                                            false,
                                        );
                                    });
                                }
                                egui::Popup::menu(&pill_resp)
                                    .close_behavior(
                                        egui::PopupCloseBehavior::CloseOnClickOutside,
                                    )
                                    .show(|ui| {
                                        draw_account_menu(ui, self);
                                    });
                            } else {
                                let (av_outer, av_resp) =
                                    ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
                                if av_resp.hovered() {
                                    ui.painter().circle_filled(
                                        av_outer.center(),
                                        16.5,
                                        theme::chip(),
                                    );
                                }
                                let av_rect =
                                    Rect::from_center_size(av_outer.center(), Vec2::splat(28.0));
                                super::cards::paint_avatar_at(
                                    ui,
                                    av_rect,
                                    avatar.as_deref(),
                                    &label,
                                );
                                let av_resp = av_resp
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text(i18n::tf(
                                        "topbar.account_menu_tip",
                                        &[("name", &label)],
                                    ));
                                if av_resp.clicked() {
                                    ui.ctx().data_mut(|d| {
                                        d.insert_temp(
                                            egui::Id::unique("topbar_acct_switch_sub"),
                                            false,
                                        );
                                    });
                                }
                                egui::Popup::menu(&av_resp)
                                    .close_behavior(
                                        egui::PopupCloseBehavior::CloseOnClickOutside,
                                    )
                                    .show(|ui| {
                                        draw_account_menu(ui, self);
                                    });
                            }

                            ui.add_space(2.0);
                            let (brect, bresp) =
                                ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
                            let b_hov = ui.ctx().animate_bool_with_time(
                                egui::Id::unique("topbar_notif_bell_hover"),
                                bresp.hovered() || self.notifications_open,
                                0.14,
                            );
                            if b_hov > 0.01 {
                                ui.painter().circle_filled(
                                    brect.center(),
                                    16.0,
                                    theme::chip().gamma_multiply(b_hov),
                                );
                            }
                            if bresp.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            theme::draw_bell(
                                ui.painter(),
                                brect.center(),
                                18.0,
                                if self.notifications_open {
                                    theme::text()
                                } else {
                                    theme::text()
                                },
                            );
                            if self.unread_notifications > 0 {
                                let badge_txt = if self.unread_notifications > 9 {
                                    "9+".to_owned()
                                } else {
                                    self.unread_notifications.to_string()
                                };
                                let badge_rect = Rect::from_min_size(
                                    pos2(brect.right() - 16.0, brect.top() + 3.0),
                                    Vec2::new(if self.unread_notifications > 9 { 18.0 } else { 15.0 }, 13.0),
                                );
                                ui.painter().rect_filled(badge_rect, 6.5, theme::YT_RED);
                                ui.painter().text(
                                    badge_rect.center(),
                                    Align2::CENTER_CENTER,
                                    badge_txt,
                                    theme::bold(8.5),
                                    Color32::WHITE,
                                );
                            }
                            let mut toggled = false;
                            if bresp.on_hover_text(i18n::t("topbar.notifications")).clicked() {
                                self.notifications_open = !self.notifications_open;
                                toggled = true;
                                if self.notifications_open {
                                    let stale = self
                                        .notifications_loaded_at
                                        .is_none_or(|t| t.elapsed() > Duration::from_secs(5));
                                    if !self.notifications_loading && (self.notifications.is_empty() || stale) {
                                        self.notifications_loading = true;
                                        let _ = self.backend.tx.send(Request::LoadNotifications);
                                    } else if self.unread_notifications > 0 {
                                        if let Some(p) = self.notifications_seen_params.clone() {
                                            let _ = self
                                                .backend
                                                .tx
                                                .send(Request::MarkNotificationsSeen { params: p });
                                        } else {
                                            for n in &self.notifications {
                                                if let Some(vid) = &n.video_id {
                                                    self.seen_fallback_notif_ids.insert(vid.clone());
                                                }
                                            }
                                            self.unread_notifications = 0;
                                        }
                                    }
                                }
                            }
                            bell_anchor = Some((brect, toggled));
                        } else {
                            let btn_text = if self.signing_in {
                                i18n::t("topbar.signing_in").to_owned()
                            } else {
                                format!("{}  {}", icon::CIRCLE_USER, i18n::t("topbar.sign_in"))
                            };
                            let sign_btn = egui::Button::new(
                                RichText::new(btn_text)
                                    .font(theme::medium(13.0))
                                    .color(theme::yt_blue()),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::new(1.0, theme::border()))
                            .corner_radius(CornerRadius::same(18));
                            let sign_resp = ui.add_enabled(!self.signing_in, sign_btn);
                            if self.saved_accounts.is_empty() {
                                if sign_resp.clicked() {
                                    self.start_sign_in();
                                }
                            } else {
                                let saved = self.saved_accounts.clone();
                                egui::Popup::menu(&sign_resp)
                                    .close_behavior(
                                        egui::PopupCloseBehavior::CloseOnClickOutside,
                                    )
                                    .show(|ui| {
                                    ui.set_width(252.0);
                                    ui.set_max_width(252.0);
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    ui.label(
                                        RichText::new(i18n::t("topbar.choose_account"))
                                            .font(theme::semibold(12.0))
                                            .color(theme::text_dim()),
                                    );
                                    super::cards::draw_menu_divider(ui);
                                    for acct in &saved {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            let row_w = (ui.available_width() - 28.0).max(120.0);
                                            let (row_rect, row_resp) = ui.allocate_exact_size(
                                                Vec2::new(row_w, 36.0),
                                                Sense::click(),
                                            );
                                            if row_resp.hovered() {
                                                ui.ctx().set_cursor_icon(
                                                    egui::CursorIcon::PointingHand,
                                                );
                                                ui.painter().rect_filled(
                                                    row_rect,
                                                    8.0,
                                                    theme::chip(),
                                                );
                                            }
                                            let av_rect = Rect::from_center_size(
                                                pos2(row_rect.left() + 18.0, row_rect.center().y),
                                                Vec2::splat(26.0),
                                            );
                                            super::cards::paint_avatar_at(
                                                ui,
                                                av_rect,
                                                acct.avatar.as_deref(),
                                                &acct.name,
                                            );
                                            ui.painter().text(
                                                pos2(row_rect.left() + 38.0, row_rect.center().y),
                                                Align2::LEFT_CENTER,
                                                &acct.name,
                                                theme::medium(13.0),
                                                theme::text(),
                                            );
                                            if row_resp.clicked() {
                                                ui.close();
                                                self.signing_in = true;
                                                let _ = self.backend.tx.send(Request::QuickSignIn {
                                                    channel_id: acct.channel_id.clone(),
                                                    name: Some(acct.name.clone()),
                                                });
                                            }
                                            let (rm_rect, rm_resp) = ui.allocate_exact_size(
                                                Vec2::splat(24.0),
                                                Sense::click(),
                                            );
                                            if rm_resp.hovered() {
                                                ui.ctx().set_cursor_icon(
                                                    egui::CursorIcon::PointingHand,
                                                );
                                                ui.painter().circle_filled(
                                                    rm_rect.center(),
                                                    11.0,
                                                    theme::chip(),
                                                );
                                            }
                                            theme::draw_icon_centered(
                                                ui.painter(),
                                                rm_rect.center(),
                                                icon::X,
                                                12.0,
                                                theme::text_dim(),
                                            );
                                            if rm_resp
                                                .on_hover_text(i18n::t("topbar.remove_saved_account"))
                                                .clicked()
                                            {
                                                let _ = self.backend.tx.send(
                                                    Request::RemoveSavedAccount {
                                                        channel_id: acct.channel_id.clone(),
                                                        name: Some(acct.name.clone()),
                                                    },
                                                );
                                            }
                                        });
                                    }
                                    super::cards::draw_menu_divider(ui);
                                    if super::cards::draw_menu_action_row(
                                        ui,
                                        icon::CIRCLE_USER,
                                        i18n::t("topbar.use_another_account_browser"),
                                        false,
                                    ) {
                                        ui.close();
                                        self.start_add_account();
                                    }
                                });
                            }
                        }

                        // Always-on-Top pin toggle (handy for mini-player / compact windows)
                        if !self.signed_in {
                            ui.add_space(2.0);
                        }
                        let (pin_rect, pin_resp) =
                            ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
                        let pin_hov = ui.ctx().animate_bool_with_time(
                            egui::Id::unique("topbar_pin_hover"),
                            pin_resp.hovered() || self.always_on_top,
                            0.14,
                        );
                        if pin_hov > 0.01 {
                            ui.painter().circle_filled(
                                pin_rect.center(),
                                16.0,
                                if self.always_on_top {
                                    theme::YT_RED.gamma_multiply(0.22 * pin_hov)
                                } else {
                                    theme::chip().gamma_multiply(pin_hov)
                                },
                            );
                        }
                        if pin_resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        theme::draw_pin_icon(
                            ui.painter(),
                            pin_rect.center(),
                            16.0,
                            if self.always_on_top {
                                theme::YT_RED
                            } else {
                                theme::text_dim()
                            },
                        );
                        let pin_tip = if self.always_on_top {
                            i18n::t("topbar.keep_on_top_active_tip")
                        } else {
                            i18n::t("topbar.keep_on_top")
                        };
                        if pin_resp.on_hover_text(pin_tip).clicked() {
                            let next = !self.always_on_top;
                            self.set_always_on_top(ui.ctx(), next);
                        }

                        // One-click Incognito Mode toggle
                        let incog_label = i18n::t("topbar.incognito");
                        let incog_galley = ui.painter().layout_no_wrap(
                            incog_label.to_owned(),
                            theme::semibold(12.0),
                            theme::text(),
                        );
                        let incog_size = if self.incognito_mode {
                            Vec2::new((38.0 + incog_galley.size().x).ceil().max(92.0), 30.0)
                        } else {
                            Vec2::splat(34.0)
                        };
                        let (incog_rect, incog_resp) =
                            ui.allocate_exact_size(incog_size, Sense::click());
                        let incog_hov = ui.ctx().animate_bool_with_time(
                            egui::Id::unique("topbar_incognito_hover"),
                            incog_resp.hovered() || self.incognito_mode,
                            0.14,
                        );
                        let incog_accent = Color32::from_rgb(174, 140, 255);
                        if self.incognito_mode {
                            let fill = Color32::from_rgb(124, 78, 224)
                                .gamma_multiply(if incog_resp.hovered() { 0.36 } else { 0.24 });
                            ui.painter().rect_filled(incog_rect, 15.0, fill);
                            ui.painter().rect_stroke(
                                incog_rect,
                                15.0,
                                Stroke::new(1.0, incog_accent.gamma_multiply(0.85)),
                                egui::StrokeKind::Inside,
                            );
                            theme::draw_incognito_icon(
                                ui.painter(),
                                pos2(incog_rect.left() + 15.5, incog_rect.center().y),
                                15.0,
                                theme::text(),
                            );
                            ui.painter().galley(
                                pos2(
                                    incog_rect.left() + 28.0,
                                    incog_rect.center().y - incog_galley.size().y * 0.5,
                                ),
                                incog_galley,
                                theme::text(),
                            );
                        } else {
                            if incog_hov > 0.01 {
                                ui.painter().circle_filled(
                                    incog_rect.center(),
                                    16.0,
                                    theme::chip().gamma_multiply(incog_hov),
                                );
                            }
                            theme::draw_incognito_icon(
                                ui.painter(),
                                incog_rect.center(),
                                17.0,
                                theme::text_dim(),
                            );
                        }
                        if incog_resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        let incog_tip = if self.incognito_mode {
                            i18n::t("topbar.incognito_active_tip")
                        } else {
                            i18n::t("topbar.incognito_inactive_tip")
                        };
                        if incog_resp.on_hover_text(incog_tip).clicked() {
                            self.incognito_mode = !self.incognito_mode;
                            if self.incognito_mode {
                                self.toast(i18n::t("topbar.incognito_on_toast"));
                            } else {
                                self.toast(i18n::t("topbar.incognito_off_toast"));
                            }
                        }
                    });
                    if self.notifications_open {
                        if let Some((brect, toggled)) = bell_anchor {
                            self.draw_notifications_popup(ui.ctx(), brect, toggled);
                        }
                    }
                });
            });
    }

    fn draw_notifications_popup(
        &mut self,
        ctx: &egui::Context,
        bell_rect: Rect,
        just_toggled: bool,
    ) {
        let screen = ctx.content_rect();
        let avail_popup_w = (screen.width() - 24.0).max(160.0);
        let popup_w = 420.0_f32.min(avail_popup_w);
        let min_x = screen.left() + popup_w + 12.0;
        let max_x = (screen.right() - 12.0).max(min_x);
        let anchor = pos2(
            (bell_rect.right()).clamp(min_x, max_x),
            bell_rect.bottom() + 8.0,
        );
        let mut open_video: Option<String> = None;
        let mut open_channel: Option<String> = None;
        let mut clicked_idx: Option<usize> = None;
        let mut ctx_action: Option<GridAction> = None;
        let mut ctx_menu_open = egui::Popup::is_any_open(ctx);

        let area_resp = egui::Area::new(egui::Id::unique("topbar_notifications_popup"))
            .pivot(Align2::RIGHT_TOP)
            .fixed_pos(anchor)
            .constrain_to(screen.shrink(6.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(theme::surface())
                    .stroke(Stroke::new(1.0, theme::border()))
                    .corner_radius(12)
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 10],
                        blur: 28,
                        spread: 2,
                        color: Color32::from_black_alpha(190),
                    })
                    .inner_margin(Margin::symmetric(0, 10))
                    .show(ui, |ui| {
                        ui.set_width(popup_w);
                        let (hdr_rect, _) =
                            ui.allocate_exact_size(Vec2::new(popup_w, 32.0), Sense::hover());
                        let mut hdr_ui = ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(hdr_rect.shrink2(Vec2::new(14.0, 0.0)))
                                .layout(Layout::left_to_right(Align::Center)),
                        );
                        hdr_ui.label(
                            RichText::new(i18n::t("topbar.notifications"))
                                .font(theme::semibold(15.0))
                                .color(theme::text()),
                        );
                        if self.notifications_loading && !self.notifications.is_empty() {
                            hdr_ui.add_space(6.0);
                            hdr_ui.add(egui::Spinner::new().size(13.0));
                        }
                        hdr_ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icon_circle_button(ui, icon::X, 14.0, i18n::t("common.close")) {
                                self.notifications_open = false;
                            }
                            if ui
                                .add_enabled(
                                    !self.notifications_loading,
                                    egui::Button::new(
                                        RichText::new(if self.notifications_loading {
                                            i18n::t("topbar.notifications_syncing")
                                        } else {
                                            i18n::t("common.refresh")
                                        })
                                        .font(theme::medium(12.0))
                                        .color(theme::yt_blue()),
                                    )
                                    .fill(Color32::TRANSPARENT)
                                    .corner_radius(14),
                                )
                                .clicked()
                            {
                                self.notifications_loading = true;
                                let _ = self.backend.tx.send(Request::LoadNotifications);
                            }
                        });
                        ui.add_space(6.0);
                        ui.painter().line_segment(
                            [
                                pos2(ui.min_rect().left(), ui.cursor().top()),
                                pos2(ui.min_rect().left() + popup_w, ui.cursor().top()),
                            ],
                            Stroke::new(1.0, theme::border()),
                        );
                        ui.add_space(6.0);

                        if !self.notifications.is_empty() {
                            let n_all = self.notifications.len();
                            let n_live = self.notifications.iter().filter(|n| n.is_live).count();
                            let n_vid = n_all.saturating_sub(n_live);
                            ui.horizontal(|ui| {
                                ui.add_space(14.0);
                                ui.spacing_mut().item_spacing.x = 6.0;
                                for (opt, lbl) in [
                                    (NotifFilter::All, i18n::tf("topbar.notifications_all", &[("count", &n_all.to_string())])),
                                    (NotifFilter::Live, i18n::tf("topbar.notifications_live", &[("count", &n_live.to_string())])),
                                    (NotifFilter::Videos, i18n::tf("topbar.notifications_videos", &[("count", &n_vid.to_string())])),
                                ] {
                                    let active = self.notif_filter == opt;
                                    let fill = if active {
                                        Color32::from_rgb(241, 241, 241)
                                    } else {
                                        theme::chip()
                                    };
                                    let text_col = if active {
                                        Color32::from_rgb(15, 15, 15)
                                    } else {
                                        theme::text()
                                    };
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(lbl)
                                                    .font(theme::medium(12.0))
                                                    .color(text_col),
                                            )
                                            .fill(fill)
                                            .corner_radius(14)
                                            .min_size(Vec2::new(48.0, 24.0)),
                                        )
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        self.notif_filter = opt;
                                    }
                                }
                            });
                            ui.add_space(6.0);
                        }

                        let filtered_count = self
                            .notifications
                            .iter()
                            .filter(|n| match self.notif_filter {
                                NotifFilter::All => true,
                                NotifFilter::Live => n.is_live,
                                NotifFilter::Videos => !n.is_live,
                            })
                            .count();

                        if self.notifications_loading && self.notifications.is_empty() {
                            ui.add_space(28.0);
                            ui.vertical_centered(|ui| {
                                ui.spinner();
                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new(i18n::t("topbar.notifications_loading"))
                                        .font(theme::regular(13.0))
                                        .color(theme::text_dim()),
                                );
                            });
                            ui.add_space(28.0);
                        } else if self.notifications.is_empty() {
                            ui.add_space(28.0);
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new(i18n::t("topbar.notifications_empty_title"))
                                        .font(theme::medium(14.0))
                                        .color(theme::text()),
                                );
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(i18n::t("topbar.notifications_empty_sub"))
                                        .font(theme::regular(12.5))
                                        .color(theme::text_dim()),
                                );
                            });
                            ui.add_space(28.0);
                        } else if filtered_count == 0 {
                            ui.add_space(24.0);
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new(match self.notif_filter {
                                        NotifFilter::Live => i18n::t("topbar.notifications_empty_live"),
                                        NotifFilter::Videos => i18n::t("topbar.notifications_empty_videos"),
                                        NotifFilter::All => i18n::t("topbar.notifications_empty_all"),
                                    })
                                    .font(theme::regular(13.0))
                                    .color(theme::text_dim()),
                                );
                            });
                            ui.add_space(24.0);
                        } else {
                            let max_h = (screen.height() - 120.0).clamp(240.0, 520.0);
                            let target_h = (filtered_count as f32 * 82.0 + 36.0).clamp(150.0, max_h);
                            ui.allocate_ui(Vec2::new(popup_w, target_h), |ui| {
                                egui::ScrollArea::vertical()
                                    .id_salt("notifications_menu_scroll")
                                    .max_height(target_h)
                                    .min_scrolled_height(target_h)
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                    let mut last_section: Option<&str> = None;
                                    for (idx, item) in self.notifications.iter().enumerate() {
                                        let matches = match self.notif_filter {
                                            NotifFilter::All => true,
                                            NotifFilter::Live => item.is_live,
                                            NotifFilter::Videos => !item.is_live,
                                        };
                                        if !matches {
                                            continue;
                                        }
                                        if let Some(sec) = item.section.as_deref() {
                                            if last_section != Some(sec) {
                                                if last_section.is_some() {
                                                    ui.add_space(4.0);
                                                    let y = ui.cursor().top();
                                                    ui.painter().line_segment(
                                                        [
                                                            pos2(ui.min_rect().left() + 8.0, y),
                                                            pos2(ui.min_rect().left() + popup_w - 8.0, y),
                                                        ],
                                                        Stroke::new(1.0, theme::border()),
                                                    );
                                                    ui.add_space(6.0);
                                                }
                                                ui.horizontal(|ui| {
                                                    ui.add_space(16.0);
                                                    ui.label(
                                                        RichText::new(sec)
                                                            .font(theme::semibold(12.5))
                                                            .color(theme::text_dim()),
                                                    );
                                                });
                                                ui.add_space(2.0);
                                                last_section = Some(sec);
                                            }
                                        }

                                        let row_id = ui.make_persistent_id(("notif_row", idx));
                                        let row_h_id = ui.make_persistent_id((
                                            "notif_row_h",
                                            idx,
                                            popup_w.round() as i32,
                                        ));
                                        let cached_h = ui.ctx().data(|d| d.get_temp::<f32>(row_h_id));
                                        if let Some(h) = cached_h {
                                            let est_rect = Rect::from_min_size(
                                                ui.cursor().min,
                                                Vec2::new(popup_w - 8.0, h),
                                            );
                                            if !ui.is_rect_visible(est_rect) {
                                                ui.allocate_space(Vec2::new(popup_w - 8.0, h));
                                                continue;
                                            }
                                        }
                                        let hovered_prev = ui
                                            .ctx()
                                            .read_response(row_id)
                                            .is_some_and(|r| r.hovered());
                                        let row_fill = if hovered_prev {
                                            theme::chip()
                                        } else {
                                            Color32::TRANSPARENT
                                        };

                                        let frame_resp = Frame::new()
                                            .fill(row_fill)
                                            .corner_radius(8)
                                            .inner_margin(Margin::symmetric(10, 8))
                                            .outer_margin(Margin::symmetric(4, 1))
                                            .show(ui, |ui| {
                                                ui.set_width((popup_w - 28.0).max(200.0));
                                                ui.horizontal_top(|ui| {
                                                    let dot_x = ui.cursor().left() + 3.0;
                                                    let dot_y = ui.cursor().top() + 18.0;
                                                    if !item.read {
                                                        ui.painter().circle_filled(
                                                            pos2(dot_x, dot_y),
                                                            3.0,
                                                            theme::yt_blue(),
                                                        );
                                                    }
                                                    ui.add_space(9.0);
                                                    draw_avatar(
                                                        ui,
                                                        item.channel_avatar_url.as_deref(),
                                                        "N",
                                                        36.0,
                                                    );
                                                    ui.add_space(8.0);
                                                    let thumb_reserve =
                                                        if item.video_thumbnail_url.is_some() {
                                                            86.0
                                                        } else {
                                                            4.0
                                                        };
                                                    let text_w =
                                                        (ui.available_width() - thumb_reserve)
                                                            .max(120.0);
                                                    ui.vertical(|ui| {
                                                        ui.set_width(text_w);
                                                        ui.add(
                                                            egui::Label::new(
                                                                RichText::new(&item.message)
                                                                    .font(theme::regular(13.0))
                                                                    .color(theme::text()),
                                                            )
                                                            .wrap(),
                                                        );
                                                        if !item.sent_time_text.is_empty() {
                                                            ui.add_space(3.0);
                                                            ui.label(
                                                                RichText::new(
                                                                    crate::region::localize_yt_meta(
                                                                        &item.sent_time_text,
                                                                    ),
                                                                )
                                                                .font(theme::regular(11.5))
                                                                .color(theme::text_dim()),
                                                            );
                                                        }
                                                    });
                                                    if let Some(thumb) =
                                                        item.video_thumbnail_url.as_deref()
                                                    {
                                                        ui.with_layout(
                                                            Layout::right_to_left(Align::TOP),
                                                            |ui| {
                                                                draw_thumbnail(
                                                                    ui,
                                                                    thumb,
                                                                    "",
                                                                    Vec2::new(78.0, 44.0),
                                                                    6.0,
                                                                    None,
                                                                );
                                                            },
                                                        );
                                                    }
                                                });
                                            });
                                        let row_rect = frame_resp.response.rect;
                                        ui.ctx().data_mut(|d| {
                                            d.insert_temp(row_h_id, row_rect.height());
                                        });
                                        let row_resp =
                                            ui.interact(row_rect, row_id, Sense::click());
                                        if row_resp.hovered() {
                                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        if let Some(vid) = &item.video_id {
                                            if row_resp.middle_clicked() {
                                                clicked_idx = Some(idx);
                                                ctx_action = Some(GridAction::OpenInSecondTab(
                                                    notification_to_video_item(item, vid),
                                                ));
                                            }
                                            row_resp.context_menu(|ui| {
                                                ctx_menu_open = true;
                                                let v_item = notification_to_video_item(item, vid);
                                                draw_video_context_menu(ui, &v_item, &mut ctx_action, true, false);
                                            });
                                            if row_resp.context_menu_opened() {
                                                ctx_menu_open = true;
                                            }
                                        }
                                        if row_resp.clicked() {
                                            clicked_idx = Some(idx);
                                            if let Some(vid) = &item.video_id {
                                                open_video = Some(vid.clone());
                                            } else if let Some(cid) = &item.channel_id {
                                                open_channel = Some(cid.clone());
                                            }
                                        }
                                    }
                                });
                            });
                        }
                    });
            });

        if let Some(idx) = clicked_idx {
            if let Some(n) = self.notifications.get_mut(idx) {
                n.read = true;
                if let Some(vid) = &n.video_id {
                    self.seen_fallback_notif_ids.insert(vid.clone());
                }
            }
            self.unread_notifications = self.unread_notifications.saturating_sub(1);
            if ctx_action.is_none() {
                self.notifications_open = false;
            }
        }
        if let Some(act) = ctx_action {
            let close_popup = matches!(
                act,
                GridAction::Open(_)
                    | GridAction::OpenChannel { .. }
                    | GridAction::OpenPlaylistPicker(_)
            );
            self.handle_grid_action(ctx, act, |_| {});
            if close_popup {
                self.notifications_open = false;
            }
            return;
        }
        if let Some(vid) = open_video {
            self.open_video_id(&vid);
            return;
        }
        if let Some(cid) = open_channel {
            self.open_channel(cid, "Channel".to_owned());
            return;
        }

        let clicked_outside = !just_toggled
            && !ctx_menu_open
            && !egui::Popup::is_any_open(ctx)
            && ctx.input(|i| i.pointer.any_released())
            && ctx.input(|i| i.pointer.interact_pos()).is_none_or(|p| {
                !area_resp.response.rect.contains(p) && !bell_rect.contains(p)
            });
        if clicked_outside {
            self.notifications_open = false;
        }
    }

    pub(super) fn draw_toast_snackbar(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        let active = self.status_toast.as_ref().is_some_and(|(_, at)| {
            now.saturating_duration_since(*at) < Duration::from_secs(3)
        });
        let anim_t = ctx.animate_bool_with_time(
            egui::Id::unique("snackbar_toast_anim"),
            active,
            0.18,
        );
        if !active && anim_t <= 0.01 {
            self.status_toast = None;
            return;
        }
        let Some((msg, _)) = &self.status_toast else {
            return;
        };
        if active {
            ctx.request_repaint_after(Duration::from_millis(120));
        }

        let eased = theme::ease_out_cubic(anim_t);
        let slide_y = (1.0 - eased) * 12.0;
        let alpha = (eased * 246.0).round() as u8;
        let screen = ctx.content_rect();
        let left_x = if self.fullscreen {
            24.0
        } else if self.sidebar_expanded {
            224.0
        } else {
            84.0
        };
        let pos = pos2(
            (screen.left() + left_x).min(screen.right() - 200.0),
            screen.bottom() - 22.0 + slide_y,
        );
        let max_text_w = (screen.right() - pos.x - 88.0).clamp(180.0, 440.0);

        let lower = msg.to_ascii_lowercase();
        let (badge_icon, accent) = if lower.contains("failed")
            || lower.contains("error")
            || lower.contains("gagal")
            || lower.contains("kesalahan")
        {
            (icon::X, theme::YT_RED)
        } else if lower.starts_with("queued")
            || lower.starts_with("added")
            || lower.starts_with("playing next")
            || lower.starts_with("masuk antrean")
            || lower.starts_with("menambahkan")
            || lower.starts_with("diputar berikutnya")
        {
            (icon::LIST_MUSIC, theme::yt_blue())
        } else {
            (icon::CHECK, Color32::from_rgb(76, 195, 138))
        };

        egui::Area::new(egui::Id::unique("youtube_toast_snackbar"))
            .pivot(Align2::LEFT_BOTTOM)
            .fixed_pos(pos)
            .interactable(false)
            .order(egui::Order::Tooltip)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(30, 31, 36, alpha))
                    .stroke(Stroke::new(
                        1.0,
                        Color32::from_rgba_unmultiplied(78, 80, 90, alpha),
                    ))
                    .corner_radius(10)
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 6],
                        blur: 18,
                        spread: 1,
                        color: Color32::from_black_alpha((eased * 165.0) as u8),
                    })
                    .inner_margin(Margin::symmetric(14, 9))
                    .show(ui, |ui| {
                        let font = theme::medium(13.0);
                        let text_col = Color32::from_rgba_unmultiplied(244, 244, 246, alpha);
                        let measured_w = ui
                            .painter()
                            .layout_no_wrap(msg.clone(), font.clone(), text_col)
                            .size()
                            .x
                            .ceil()
                            .clamp(60.0, max_text_w);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            let (dot_r, _) =
                                ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                            ui.painter().circle_filled(
                                dot_r.center(),
                                10.0,
                                accent.gamma_multiply(eased * 0.20),
                            );
                            theme::draw_icon_centered(
                                ui.painter(),
                                dot_r.center(),
                                badge_icon,
                                12.0,
                                accent.gamma_multiply(eased),
                            );
                            ui.add_sized(
                                Vec2::new(measured_w, 20.0),
                                egui::Label::new(RichText::new(msg).font(font).color(text_col))
                                    .truncate(),
                            );
                        });
                    });
            });
    }
}

fn notification_to_video_item(item: &NotificationMenuItem, video_id: &str) -> VideoItem {
    let raw = item.message.trim();
    let stripped = raw.strip_prefix("🔴 ").unwrap_or(raw);
    let (channel, title) = if let Some((ch, rest)) = stripped.split_once(" is live: ") {
        (ch.trim().to_owned(), rest.trim().to_owned())
    } else if let Some((ch, rest)) = stripped.split_once(" uploaded: ") {
        (ch.trim().to_owned(), rest.trim().to_owned())
    } else if let Some((ch, rest)) = stripped.split_once(": ") {
        (ch.trim().to_owned(), rest.trim().to_owned())
    } else {
        (String::new(), stripped.to_owned())
    };
    let title = if title.is_empty() {
        stripped.to_owned()
    } else {
        title
    };
    VideoItem {
        id: video_id.to_owned(),
        title,
        channel,
        channel_id: item.channel_id.clone(),
        channel_avatar_url: item.channel_avatar_url.clone(),
        published_text: item.sent_time_text.clone(),
        duration_text: if item.is_live {
            "LIVE".to_owned()
        } else {
            String::new()
        },
        thumbnail_url: item
            .video_thumbnail_url
            .clone()
            .unwrap_or_else(|| format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")),
        is_live: item.is_live,
        ..Default::default()
    }
}
