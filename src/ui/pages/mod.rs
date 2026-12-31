mod channel;
mod downloads;
pub(super) mod playlists;
mod search;
mod settings;
mod settings_about;
mod settings_ai;
mod settings_backup;
mod subs_groups;

use egui::{
    Align, Color32, CornerRadius, CursorIcon, Frame, Layout, Margin, RichText, ScrollArea,
    Sense, Stroke, Vec2, pos2,
};

use crate::backend::Request;
use crate::model::{
    PlaylistHistoryEntry, SearchFilter, ShortsFeedMode, SubscribedChannel, SubscriptionsSort,
    VideoItem,
};
use crate::theme::{self, icon};

use super::cards::{draw_history_feed, draw_thumbnail, draw_video_grid, icon_circle_button};
use super::state::PlaylistHistoryAction;
use super::{GUEST_TOPICS, Page, SubsFilter, YtApp, format_duration};
use settings::settings_pill_btn;

impl YtApp {
    pub(super) fn navigate_home(&mut self) {
        self.scroll_home_to_top = self.page == Page::Home;
        self.page = Page::Home;
    }

    pub(super) fn draw_home_page(&mut self, ui: &mut egui::Ui) {
        // Filter chips bar with smooth animated < / > scrolling, wheel scroll, and drag panning
        let drag_blocked_click = self.chips_drag_dist >= 6.0;
        let mut clicked_remote: Option<usize> = None;
        let mut clicked_guest: Option<(usize, Option<&'static str>)> = None;

        // Smoothly ease chips_scroll_x toward chips_scroll_target
        let diff = self.chips_scroll_target - self.chips_scroll_x;
        if diff.abs() > 0.5 && !self.chips_dragging {
            let dt = ui.input(|i| i.stable_dt).clamp(0.001, 0.05);
            let alpha = 1.0 - (-16.0 * dt).exp();
            self.chips_scroll_x += diff * alpha;
            ui.ctx().request_repaint();
        } else if !self.chips_dragging {
            self.chips_scroll_x = self.chips_scroll_target;
        }

        let reload_label = if self.home_loading {
            crate::i18n::t("common.loading")
        } else {
            crate::i18n::t("common.reload")
        };
        let reload_w = reload_pill_width(ui, self.home_loading, reload_label);
        ui.horizontal(|ui| {
            let left_clicked = icon_circle_button(
                ui,
                icon::CHEVRON_LEFT,
                15.0,
                crate::i18n::t("pages.home.scroll_left"),
            );
            let reload_reserve = reload_w + 10.0;
            let avail_bar_w = (ui.available_width() - 40.0 - reload_reserve).max(140.0);
            let bar_out = ui.allocate_ui_with_layout(
                Vec2::new(avail_bar_w, 34.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    let bar_clip = ui.clip_rect().intersect(ui.max_rect());
                    ui.set_clip_rect(bar_clip);
                    ScrollArea::horizontal()
                        .id_salt("home_chips")
                        .horizontal_scroll_offset(self.chips_scroll_x)
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                        .show(ui, |ui| {
                            if !self.home_chips.is_empty() {
                                for (idx, chip) in self.home_chips.iter().enumerate() {
                                    let fill = if chip.selected {
                                        Color32::from_rgb(241, 241, 241)
                                    } else {
                                        theme::chip()
                                    };
                                    let text_col = if chip.selected {
                                        Color32::from_rgb(15, 15, 15)
                                    } else {
                                        theme::text()
                                    };
                                    let btn = egui::Button::new(
                                        RichText::new(&chip.title)
                                            .font(theme::medium(13.0))
                                            .color(text_col),
                                    )
                                    .fill(fill)
                                    .corner_radius(CornerRadius::same(8));
                                    if ui.add(btn).clicked()
                                        && !drag_blocked_click
                                        && !self.home_loading
                                        && !chip.selected
                                    {
                                        clicked_remote = Some(idx);
                                    }
                                }
                            } else {
                                for (idx, &(title_key, query)) in GUEST_TOPICS.iter().enumerate() {
                                    let selected = self.selected_topic_chip == idx;
                                    let fill = if selected {
                                        Color32::from_rgb(241, 241, 241)
                                    } else {
                                        theme::chip()
                                    };
                                    let text_col = if selected {
                                        Color32::from_rgb(15, 15, 15)
                                    } else {
                                        theme::text()
                                    };
                                    let btn = egui::Button::new(
                                        RichText::new(crate::i18n::t(title_key))
                                            .font(theme::medium(13.0))
                                            .color(text_col),
                                    )
                                    .fill(fill)
                                    .corner_radius(CornerRadius::same(8));
                                    if ui.add(btn).clicked() && !drag_blocked_click {
                                        clicked_guest = Some((idx, query));
                                    }
                                }
                            }
                        })
                },
            );
            let scroll_out = bar_out.inner;
            let bar_rect = bar_out.response.rect;
            let max_scroll =
                (scroll_out.content_size.x - scroll_out.inner_rect.width()).max(0.0);
            let mut next_target = self.chips_scroll_target.clamp(0.0, max_scroll);
            if left_clicked {
                next_target = (next_target - 240.0).clamp(0.0, max_scroll);
            }

            let hovered_bar = ui.rect_contains_pointer(bar_rect);
            let (primary_down, primary_pressed, secondary_down, delta_x, wheel_y) =
                ui.ctx().input(|i| {
                    (
                        i.pointer.primary_down(),
                        i.pointer.primary_pressed(),
                        i.pointer.secondary_down(),
                        i.pointer.delta().x,
                        i.smooth_scroll_delta.y,
                    )
                });
            if hovered_bar && primary_pressed {
                self.chips_dragging = true;
                self.chips_drag_dist = 0.0;
            }
            if self.chips_dragging && primary_down {
                self.chips_drag_dist += delta_x.abs();
                let cur = (scroll_out.state.clamped_offset().x - delta_x).clamp(0.0, max_scroll);
                self.chips_scroll_x = cur;
                next_target = cur;
                if self.chips_drag_dist >= 6.0 {
                    ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                }
            } else if !primary_down {
                self.chips_dragging = false;
                self.chips_drag_dist = 0.0;
            }
            if hovered_bar {
                if secondary_down {
                    let cur =
                        (scroll_out.state.clamped_offset().x - delta_x).clamp(0.0, max_scroll);
                    self.chips_scroll_x = cur;
                    next_target = cur;
                }
                if wheel_y.abs() > 0.1 {
                    next_target = (next_target - wheel_y * 1.4).clamp(0.0, max_scroll);
                }
            }

            let right_clicked = icon_circle_button(
                ui,
                icon::CHEVRON_RIGHT,
                15.0,
                crate::i18n::t("pages.home.scroll_right"),
            );
            if right_clicked {
                next_target = (next_target + 240.0).clamp(0.0, max_scroll);
            }
            self.chips_scroll_target = next_target.clamp(0.0, max_scroll);

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if draw_reload_pill(
                    ui,
                    self.home_loading,
                    reload_w,
                    reload_label,
                    crate::i18n::t("pages.home.reload_tip"),
                ) {
                    self.reload_home_feed();
                }
            });
        });

        if let Some(idx) = clicked_remote {
            let chip = &self.home_chips[idx];
            let params = chip.params.clone();
            let continuation = chip.continuation.clone();
            self.home_loading = true;
            let _ = self.backend.tx.send(Request::LoadHome {
                requested_chip: Some(idx),
                params,
                continuation,
                append: false,
                auth_epoch: self.backend.auth_epoch(),
            });
        } else if let Some((idx, query)) = clicked_guest {
            self.selected_topic_chip = idx;
            match query {
                None => {
                    self.home_loading = true;
                    let _ = self.backend.tx.send(Request::LoadHome {
                        requested_chip: None,
                        params: None,
                        continuation: None,
                        append: false,
                        auth_epoch: self.backend.auth_epoch(),
                    });
                }
                Some(q) => {
                    let _ = self.backend.tx.send(Request::Search {
                        query: q.to_owned(),
                        params: None,
                        continuation: None,
                        incognito: self.incognito_mode,
                    });
                    self.active_query = q.to_owned();
                    self.page = Page::Search;
                    self.search_filter = SearchFilter::default();
                    self.search_filters_open = false;
                    self.search_channels.clear();
                    self.search_items.clear();
                    self.search_loading = true;
                    self.home_loading = false;
                }
            }
        }
        ui.add_space(10.0);

        if let Some(lw) = self.last_watched.clone() {
            let matches_primary = self.watch.as_ref().is_some_and(|w| w.id == lw.id);
            let matches_second = lw.second_tab.as_ref().is_none_or(|b| {
                self.bg_player_tabs
                    .iter()
                    .filter_map(|s| s.watch.as_ref())
                    .any(|w| w.id == b.id)
                    || self.watch.as_ref().is_some_and(|w| w.id == b.id)
            });
            let currently_playing_same = matches_primary && matches_second;
            if !currently_playing_same && (lw.position_secs > 2.0 || lw.second_tab.is_some()) {
                let mut resume_now = false;
                let mut dismiss_now = false;
                let card_hover_id = ui.scope_id().with("continue_watching_hover");
                let prev_hovered = ui
                    .ctx()
                    .data_mut(|d| d.get_temp::<bool>(card_hover_id))
                    .unwrap_or(false);
                let frame_fill = if prev_hovered {
                    theme::chip()
                } else {
                    theme::surface()
                };
                Frame::new()
                    .fill(frame_fill)
                    .stroke(Stroke::new(1.0, theme::border()))
                    .corner_radius(12)
                    .inner_margin(Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let left_resp = ui
                                .horizontal(|ui| {
                                    let pct = if lw.duration_secs > 10.0 {
                                        Some((lw.position_secs / lw.duration_secs).clamp(0.02, 1.0)
                                            as f32)
                                    } else {
                                        None
                                    };
                                    let lw_thumb = self
                                        .dearrow_effective_thumbnail(
                                            &lw.id,
                                            &lw.thumbnail_url,
                                            true,
                                        )
                                        .to_owned();
                                    let lw_title = self
                                        .dearrow_effective_title(&lw.id, &lw.title)
                                        .0
                                        .to_owned();
                                    if !lw_thumb.is_empty() {
                                        draw_thumbnail(
                                            ui,
                                            &lw_thumb,
                                            "",
                                            Vec2::new(88.0, 50.0),
                                            7.0,
                                            pct,
                                        );
                                        ui.add_space(10.0);
                                    } else {
                                        theme::draw_icon(ui, icon::PLAY, 22.0, theme::yt_blue());
                                        ui.add_space(8.0);
                                    }
                                    ui.vertical(|ui| {
                                        ui.set_max_width((ui.available_width() - 185.0).max(120.0));
                                        let pos_s = format_duration(lw.position_secs);
                                        let time_str = if lw.duration_secs > 1.0 {
                                            let dur_s = format_duration(lw.duration_secs);
                                            crate::i18n::tf(
                                                "pages.home.continue_watching_dur",
                                                &[("pos", &pos_s), ("dur", &dur_s)],
                                            )
                                        } else {
                                            crate::i18n::tf(
                                                "pages.home.continue_watching",
                                                &[("pos", &pos_s)],
                                            )
                                        };
                                        ui.label(
                                            RichText::new(time_str)
                                                .font(theme::semibold(11.5))
                                                .color(theme::yt_blue()),
                                        );
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&lw_title)
                                                    .font(theme::semibold(13.5))
                                                    .color(Color32::WHITE),
                                            )
                                            .truncate(),
                                        );
                                        let sub_line = if let Some(bg) = &lw.second_tab {
                                            if bg.position_secs > 2.0 {
                                                let pos_s = format_duration(bg.position_secs);
                                                crate::i18n::tf(
                                                    "pages.home.tab2_with_pos",
                                                    &[
                                                        ("channel", &lw.channel),
                                                        ("title", &bg.title),
                                                        ("pos", &pos_s),
                                                    ],
                                                )
                                            } else {
                                                crate::i18n::tf(
                                                    "pages.home.tab2",
                                                    &[("channel", &lw.channel), ("title", &bg.title)],
                                                )
                                            }
                                        } else {
                                            lw.channel.clone()
                                        };
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(sub_line)
                                                    .font(theme::regular(12.0))
                                                    .color(theme::text_dim()),
                                            )
                                            .truncate(),
                                        );
                                    });
                                })
                                .response
                                .interact(Sense::click())
                                .on_hover_cursor(CursorIcon::PointingHand);
                            ui.ctx()
                                .data_mut(|d| d.insert_temp(card_hover_id, left_resp.hovered()));
                            if left_resp.clicked() {
                                resume_now = true;
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if icon_circle_button(
                                    ui,
                                    icon::X,
                                    14.0,
                                    crate::i18n::t("pages.home.dismiss"),
                                ) {
                                    dismiss_now = true;
                                }
                                let btn_label = if lw.second_tab.is_some() {
                                    format!(
                                        "{}  {}",
                                        icon::PLAY,
                                        crate::i18n::t("pages.home.resume_2_tabs")
                                    )
                                } else {
                                    format!(
                                        "{}  {}",
                                        icon::PLAY,
                                        crate::i18n::t("pages.home.resume")
                                    )
                                };
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(btn_label)
                                                .font(theme::semibold(12.5))
                                                .color(Color32::from_rgb(15, 15, 15)),
                                        )
                                        .fill(Color32::from_rgb(241, 241, 241))
                                        .corner_radius(18),
                                    )
                                    .clicked()
                                {
                                    resume_now = true;
                                }
                            });
                        });
                    });
                ui.add_space(10.0);
                if resume_now {
                    let ctx = ui.ctx().clone();
                    self.resume_last_watched(&ctx);
                } else if dismiss_now {
                    self.clear_last_watched();
                }
            }
        }

        if !self.signed_in && self.home_is_fallback {
            Frame::new()
                .fill(theme::surface())
                .stroke(Stroke::new(1.0, theme::border()))
                .corner_radius(12)
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    let avail_w = ui.available_width();
                    ui.set_width(avail_w);
                    let sign_in_label = crate::i18n::t("topbar.sign_in");
                    let sign_in_w = ui
                        .fonts_mut(|f| {
                            f.layout_no_wrap(
                                sign_in_label.to_owned(),
                                theme::semibold(12.5),
                                Color32::WHITE,
                            )
                            .size()
                            .x
                        })
                        .max(52.0);
                    let btn_w = (sign_in_w + 26.0).max(72.0);
                    let btn_reserve = btn_w + 16.0;
                    let icon_box = 22.0;
                    let text_w = (avail_w - icon_box - btn_reserve - 20.0).max(120.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        let (ico_rect, _) =
                            ui.allocate_exact_size(Vec2::new(icon_box, 28.0), Sense::hover());
                        theme::draw_icon_centered(
                            ui.painter(),
                            ico_rect.center(),
                            icon::CIRCLE_USER,
                            16.5,
                            theme::yt_blue(),
                        );
                        ui.allocate_ui_with_layout(
                            Vec2::new(text_w, 28.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(crate::i18n::t("pages.home.guest_banner"))
                                            .font(theme::regular(13.0))
                                            .color(theme::text_dim()),
                                    )
                                    .wrap(),
                                );
                            },
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(sign_in_label)
                                            .font(theme::semibold(12.5))
                                            .color(theme::on_accent()),
                                    )
                                    .fill(theme::yt_blue())
                                    .corner_radius(16)
                                    .min_size(Vec2::new(btn_w, 28.0)),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                self.start_sign_in();
                            }
                        });
                    });
                });
            ui.add_space(12.0);
        }

        let members_chip_selected = self
            .home_chips
            .iter()
            .any(|c| c.selected && is_members_only_chip_title(&c.title));
        let visible_home = self.filter_visible_videos(&self.home_items, true);
        let items = if members_chip_selected {
            visible_home
        } else {
            limit_home_members_only(visible_home, MAX_HOME_MEMBERS_ONLY)
        };
        let reloading =
            self.home_loading && self.home_items.is_empty() && self.home_continuation.is_none();
        let home_shorts = if self.hide_shorts || reloading {
            Vec::new()
        } else {
            let visible_shorts = self.filter_visible_videos(&self.prioritized_home_shorts(), false);
            if members_chip_selected {
                visible_shorts
            } else {
                limit_home_members_only(visible_shorts, MAX_HOME_MEMBERS_ONLY)
            }
        };
        let loading = self.home_loading;
        let cont = self.home_continuation.clone();
        let title = if self.signed_in {
            ""
        } else {
            crate::i18n::t("pages.home.recommended_trending")
        };
        let ctx = ui.ctx().clone();
        if let Some(act) = super::cards::draw_home_mixed_grid(
            ui,
            title,
            &items,
            &home_shorts,
            std::mem::take(&mut self.scroll_home_to_top),
            loading,
            cont.is_some(),
        ) {
            self.handle_grid_action(&ctx, act, |app| {
                app.home_loading = true;
                let _ = app.backend.tx.send(Request::LoadHome {
                    requested_chip: None,
                    params: None,
                    continuation: cont,
                    append: true,
                    auth_epoch: app.backend.auth_epoch(),
                });
            });
        }
    }

    pub(super) fn draw_explore_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        use crate::model::ExploreCategory;

        let active_gl = if self.youtube_location.eq_ignore_ascii_case("auto") {
            self.detected_yt_location.as_str()
        } else {
            self.youtube_location.as_str()
        };
        let region_name = crate::region::location_short_name(active_gl);
        let region_badge = format!("{region_name} ({})", active_gl.to_ascii_uppercase());

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            ui.label(RichText::new(crate::i18n::t("nav.trending")).font(theme::bold(20.0)));
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(&region_badge)
                            .font(theme::medium(11.5))
                            .color(theme::text_dim()),
                    )
                    .fill(theme::chip())
                    .stroke(Stroke::new(1.0, theme::border()))
                    .corner_radius(12),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(crate::i18n::t("pages.explore.change_location_tip"))
                .clicked()
            {
                self.settings_tab = crate::ui::SettingsTab::General;
                self.page = crate::ui::Page::Settings;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(
                        !self.trending_loading,
                        egui::Button::new(
                            RichText::new(crate::i18n::t("common.refresh"))
                                .font(theme::medium(12.0))
                                .color(theme::text()),
                        )
                        .fill(theme::chip())
                        .corner_radius(14),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    self.trending_loading = true;
                    let _ = self.backend.tx.send(Request::LoadExplore {
                        category: self.explore_category,
                    });
                }
            });
        });

        ui.add_space(10.0);
        let mut next_cat: Option<ExploreCategory> = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
            for cat in ExploreCategory::ALL {
                let selected = self.explore_category == cat;
                let (fill, fg) = if selected {
                    if theme::is_dark() {
                        (Color32::from_rgb(241, 241, 241), Color32::from_rgb(15, 15, 15))
                    } else {
                        (Color32::from_rgb(15, 15, 15), Color32::from_rgb(255, 255, 255))
                    }
                } else {
                    (theme::chip(), theme::text())
                };
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(cat.label())
                                .font(if selected {
                                    theme::semibold(12.5)
                                } else {
                                    theme::medium(12.5)
                                })
                                .color(fg),
                        )
                        .fill(fill)
                        .stroke(Stroke::NONE)
                        .corner_radius(8)
                        .min_size(Vec2::new(0.0, 28.0)),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                    && !selected
                {
                    next_cat = Some(cat);
                }
            }
        });
        if let Some(cat) = next_cat {
            self.explore_category = cat;
            self.trending_items.clear();
            self.trending_loading = true;
            let _ = self.backend.tx.send(Request::LoadExplore { category: cat });
        }

        ui.add_space(10.0);
        let items = self.filter_visible_videos(&self.trending_items, true);
        let loading = self.trending_loading;
        if let Some(act) = super::cards::draw_video_grid(ui, "", &items, loading, false) {
            self.handle_grid_action(ctx, act, |_| {});
        }
    }

    pub(super) fn draw_shorts_page(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if !self.shorts_grid_view
            && (self.shorts_slot.watch.is_some()
                || self.shorts_slot.watch_loading
                || self.shorts_slot.active_watch_id.is_some())
        {
            self.draw_shorts_player(ui, &ctx);
            return;
        }
        if self.shorts_loading && self.shorts_items.is_empty() {
            if self.shorts_slot.mpv.is_none() && self.mpv_error.is_none() {
                self.shorts_slot.ensure_short_mpv(
                    &self.backend.data_dir,
                    &self.get_proc_address,
                    &ctx,
                    self.volume,
                    self.hwdec_mode,
                    self.sub_font_size,
                    self.sub_bg_opacity,
                );
                if let Some(m) = &self.shorts_slot.mpv {
                    m.set_cache_pause_wait(0.3);
                }
            }
            let top_pad = ((ui.available_height() - 58.0) * 0.42).max(24.0);
            ui.add_space(top_pad);
            ui.vertical_centered(|ui| {
                ui.spinner();
                ui.add_space(10.0);
                ui.label(
                    RichText::new(crate::i18n::t("pages.shorts.opening_reel"))
                        .font(theme::medium(14.0))
                        .color(theme::text_dim()),
                );
            });
            return;
        }
        ui.horizontal(|ui| {
            let (irec, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
            theme::draw_shorts_icon(ui.painter(), irec.center(), 18.0, theme::YT_RED);
            ui.add_space(4.0);
            ui.label(RichText::new(crate::i18n::t("nav.shorts")).font(theme::bold(20.0)));
            ui.add_space(10.0);
            let mut next_mode: Option<ShortsFeedMode> = None;
            Frame::new()
                .fill(theme::surface())
                .stroke(Stroke::new(1.0, theme::border()))
                .corner_radius(16)
                .inner_margin(Margin::same(2))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for mode in ShortsFeedMode::ALL {
                        let selected = self.shorts_feed_mode == mode;
                        let (fill, fg) = if selected {
                            (Color32::from_rgb(241, 241, 241), Color32::from_rgb(15, 15, 15))
                        } else {
                            (Color32::TRANSPARENT, theme::text_dim())
                        };
                        let tip = match mode {
                            ShortsFeedMode::Recommended => {
                                crate::i18n::t("pages.shorts.tip_recommended")
                            }
                            ShortsFeedMode::Subscriptions => {
                                crate::i18n::t("pages.shorts.tip_subscriptions")
                            }
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(mode.short_label())
                                        .font(theme::medium(12.0))
                                        .color(fg),
                                )
                                .fill(fill)
                                .stroke(Stroke::NONE)
                                .corner_radius(14),
                            )
                            .on_hover_text(tip)
                            .clicked()
                        {
                            next_mode = Some(mode);
                        }
                    }
                });
            if let Some(m) = next_mode {
                self.set_shorts_feed_mode(m);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(
                        !self.shorts_loading,
                        egui::Button::new(
                            RichText::new(if self.shorts_loading {
                                crate::i18n::t("common.refreshing")
                            } else {
                                crate::i18n::t("common.refresh")
                            })
                            .font(theme::medium(12.5))
                            .color(theme::text()),
                        )
                        .fill(theme::chip())
                        .corner_radius(16),
                    )
                    .clicked()
                {
                    self.shorts_loading = true;
                    let _ = self.backend.tx.send(Request::LoadShorts {
                        mode: self.shorts_feed_mode,
                        auth_epoch: self.backend.auth_epoch(),
                    });
                }
                if let Some(first) = self.shorts_items.first().cloned() {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(format!(
                                    "{}  {}",
                                    icon::PLAY,
                                    crate::i18n::t("cards.play_shorts")
                                ))
                                .font(theme::semibold(12.5))
                                .color(Color32::from_rgb(15, 15, 15)),
                            )
                            .fill(Color32::from_rgb(241, 241, 241))
                            .corner_radius(16),
                        )
                        .clicked()
                    {
                        self.shorts_grid_view = false;
                        let list = self.shorts_items.clone();
                        self.open_short(first, list);
                    }
                }
            });
        });
        ui.add_space(10.0);
        let items = self.shorts_items.clone();
        let loading = self.shorts_loading;
        if let Some(act) = super::cards::draw_shorts_portrait_grid(ui, "", &items, loading) {
            self.handle_grid_action(&ctx, act, |_| {});
        }
    }

    pub(super) fn draw_subscriptions_page(&mut self, ui: &mut egui::Ui) {
        if !self.signed_in {
            ui.centered_and_justified(|ui| {
                ui.vertical_centered(|ui| {
                    theme::draw_icon(ui, icon::RADIO, 42.0, theme::text_dim());
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(crate::i18n::t("pages.subs.guest_title"))
                            .font(theme::bold(20.0))
                            .color(Color32::WHITE),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(crate::i18n::t("pages.subs.guest_sub"))
                            .font(theme::regular(13.5))
                            .color(theme::text_dim()),
                    );
                    ui.add_space(12.0);
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(format!(
                                    "{}  {}",
                                    icon::CIRCLE_USER,
                                    crate::i18n::t("pages.subs.sign_in_google")
                                ))
                                .font(theme::semibold(13.5))
                                .color(theme::yt_blue()),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::new(1.0, theme::border()))
                            .corner_radius(18),
                        )
                        .clicked()
                    {
                        self.start_sign_in();
                    }
                });
            });
            return;
        }
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(crate::i18n::t("nav.subscriptions"))
                    .font(theme::bold(20.0))
                    .color(Color32::WHITE),
            );
            ui.add_space(16.0);
            let live_count = self.subs_items.iter().filter(|it| it.is_live).count();
            let filters = [
                (SubsFilter::All, crate::i18n::t("common.all").to_owned()),
                (
                    SubsFilter::Unwatched,
                    crate::i18n::t("pages.subs.unwatched").to_owned(),
                ),
                (
                    SubsFilter::Live,
                    if live_count > 0 {
                        let c = live_count.to_string();
                        crate::i18n::tf("pages.subs.live_now_count", &[("count", &c)])
                    } else {
                        crate::i18n::t("pages.subs.live_now").to_owned()
                    },
                ),
            ];
            for (kind, label) in filters {
                let selected = self.subs_filter == kind;
                let (fill, text_col) = if selected {
                    (Color32::from_rgb(241, 241, 241), Color32::from_rgb(15, 15, 15))
                } else {
                    (theme::chip(), theme::text())
                };
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(label)
                                .font(theme::medium(13.0))
                                .color(text_col),
                        )
                        .fill(fill)
                        .corner_radius(CornerRadius::same(8)),
                    )
                    .clicked()
                {
                    self.subs_filter = kind;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(format!(
                                "{}  {}",
                                icon::USER,
                                crate::i18n::t("pages.subs.all_subscriptions")
                            ))
                            .font(theme::semibold(12.5))
                            .color(theme::yt_blue()),
                        )
                        .fill(theme::yt_blue().gamma_multiply(0.14))
                        .stroke(Stroke::new(1.0, theme::yt_blue().gamma_multiply(0.35)))
                        .corner_radius(16),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(crate::i18n::t("pages.subs.manage_all_tip"))
                    .clicked()
                {
                    self.open_all_subscriptions_page();
                }
            });
        });
        ui.add_space(10.0);
        self.draw_subs_group_bar(ui);
        ui.add_space(10.0);

        let group = self
            .subs_group
            .as_deref()
            .and_then(|id| self.channel_group(id))
            .cloned();
        let items: Vec<VideoItem> = self
            .subs_items
            .iter()
            .filter(|it| {
                !self.is_video_hidden(it, true)
                    && group.as_ref().is_none_or(|g| g.matches_video(it))
                    && match self.subs_filter {
                        SubsFilter::All => true,
                        SubsFilter::Unwatched => !it.watched_percent.is_some_and(|p| p >= 0.85),
                        SubsFilter::Live => it.is_live,
                    }
            })
            .cloned()
            .collect();
        let loading = self.subs_loading;
        let cont = self.subs_continuation.clone();
        self.subs_group_autoload_tick(items.len());
        if let Some(g) = group.as_ref().filter(|g| g.channels.is_empty()) {
            let mut open_manage = false;
            Frame::new()
                .fill(theme::surface())
                .stroke(Stroke::new(1.0, theme::border()))
                .corner_radius(12)
                .inner_margin(Margin::symmetric(16, 14))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(crate::i18n::tf(
                                "pages.subs.folder_empty",
                                &[("name", &g.name)],
                            ))
                            .font(theme::regular(13.5))
                            .color(theme::text_dim()),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if settings_pill_btn(
                                ui,
                                crate::i18n::t("pages.subs.add_channels"),
                                Some(icon::LIST_PLUS),
                            )
                            .clicked()
                            {
                                open_manage = true;
                            }
                        });
                    });
                });
            if open_manage {
                self.open_manage_channel_group(g.id.clone());
            }
            return;
        }
        if items.is_empty() && !self.subs_items.is_empty() && !loading {
            Frame::new()
                .fill(theme::surface())
                .stroke(Stroke::new(1.0, theme::border()))
                .corner_radius(12)
                .inner_margin(Margin::symmetric(16, 12))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let empty_msg = match (self.subs_filter, group.is_some()) {
                            (_, true) if cont.is_some() => crate::i18n::t("pages.subs.empty_folder_cont"),
                            (_, true) => crate::i18n::t("pages.subs.empty_folder"),
                            (SubsFilter::Live, _) => crate::i18n::t("pages.subs.empty_live"),
                            (SubsFilter::Unwatched, _) => crate::i18n::t("pages.subs.empty_unwatched"),
                            (SubsFilter::All, _) => crate::i18n::t("pages.subs.empty_all"),
                        };
                        ui.label(
                            RichText::new(empty_msg)
                                .font(theme::regular(13.5))
                                .color(theme::text_dim()),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button(crate::i18n::t("pages.subs.show_all")).clicked() {
                                self.subs_filter = SubsFilter::All;
                                self.subs_group = None;
                            }
                        });
                    });
                });
            ui.add_space(10.0);
        }
        let ctx = ui.ctx().clone();
        if let Some(act) = draw_video_grid(ui, "", &items, loading, cont.is_some()) {
            self.handle_grid_action(&ctx, act, |app| {
                app.subs_loading = true;
                let _ = app.backend.tx.send(Request::LoadSubscriptions {
                    continuation: cont,
                });
            });
        }
    }

    pub(super) fn draw_all_subscriptions_page(&mut self, ui: &mut egui::Ui) {
        if !self.signed_in {
            ui.centered_and_justified(|ui| {
                ui.vertical_centered(|ui| {
                    theme::draw_icon(ui, icon::USER, 42.0, theme::text_dim());
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(crate::i18n::t("pages.subs.all_subs_guest_title"))
                            .font(theme::bold(20.0))
                            .color(Color32::WHITE),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(crate::i18n::t("pages.subs.all_subs_guest_sub"))
                            .font(theme::regular(13.5))
                            .color(theme::text_dim()),
                    );
                    ui.add_space(12.0);
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(format!(
                                    "{}  {}",
                                    icon::CIRCLE_USER,
                                    crate::i18n::t("pages.subs.sign_in_google")
                                ))
                                .font(theme::semibold(13.5))
                                .color(theme::yt_blue()),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::new(1.0, theme::border()))
                            .corner_radius(18),
                        )
                        .clicked()
                    {
                        self.start_sign_in();
                    }
                });
            });
            return;
        }

        let live_ids: std::collections::HashSet<String> = self
            .guide_channels
            .iter()
            .filter(|g| g.is_live)
            .map(|g| g.browse_id.clone())
            .collect();
        let filtered_indices = filter_and_sort_subscribed_channels(
            &self.all_subs_channels,
            &self.all_subs_search,
            self.all_subs_sort,
            &live_ids,
        );
        let filter_active = !self.all_subs_search.trim().is_empty();

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(crate::i18n::t("pages.subs.all_subscriptions"))
                    .font(theme::bold(22.0))
                    .color(Color32::WHITE),
            );
            if !self.all_subs_channels.is_empty() {
                let count_text = if filter_active {
                    let shown = filtered_indices.len().to_string();
                    let total = self.all_subs_channels.len().to_string();
                    crate::i18n::tf(
                        "pages.subs.count_filtered",
                        &[("shown", &shown), ("total", &total)],
                    )
                } else {
                    format!("({})", self.all_subs_channels.len())
                };
                ui.add_space(6.0);
                ui.label(
                    RichText::new(count_text)
                        .font(theme::medium(14.0))
                        .color(theme::text_dim()),
                );
            }
            if self.all_subs_loading {
                ui.add_space(8.0);
                ui.spinner();
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(12.0);
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(format!(
                                "{}  {}",
                                icon::RADIO,
                                crate::i18n::t("pages.subs.videos_feed")
                            ))
                            .font(theme::medium(12.5))
                            .color(theme::text()),
                        )
                        .fill(theme::chip())
                        .corner_radius(16),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    self.open_subscriptions_feed();
                }
            });
        });
        ui.add_space(10.0);

        let mut trigger_sort: Option<SubscriptionsSort> = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for sort in SubscriptionsSort::ALL {
                let selected = self.all_subs_sort == sort;
                let server_label = self
                    .all_subs_sort_options
                    .iter()
                    .find(|o| o.sort == sort && !o.label.is_empty())
                    .map(|o| o.label.as_str())
                    .unwrap_or_else(|| sort.label());
                let (fill, text_col) = if selected {
                    (Color32::from_rgb(241, 241, 241), Color32::from_rgb(15, 15, 15))
                } else {
                    (theme::chip(), theme::text())
                };
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(server_label)
                                .font(theme::medium(12.8))
                                .color(text_col),
                        )
                        .fill(fill)
                        .corner_radius(CornerRadius::same(8)),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                    && !selected
                {
                    trigger_sort = Some(sort);
                }
            }
            ui.add_space(10.0);
            let search_w = (ui.available_width() - 40.0).clamp(180.0, 320.0);
            ui.add_sized(
                Vec2::new(search_w, 28.0),
                egui::TextEdit::singleline(&mut self.all_subs_search)
                    .hint_text(crate::i18n::t("pages.subs.filter_hint")),
            );
            if filter_active
                && icon_circle_button(
                    ui,
                    icon::X,
                    13.0,
                    crate::i18n::t("pages.subs.clear_filter"),
                )
            {
                self.all_subs_search.clear();
            }
        });

        if let Some(sort) = trigger_sort {
            self.all_subs_sort = sort;
            if let Some(opt) = self.all_subs_sort_options.iter().find(|o| o.sort == sort) {
                if opt.continuation.is_some() || opt.params.is_some() {
                    self.all_subs_loading = true;
                    let _ = self.backend.tx.send(Request::LoadSubscribedChannels {
                        params: opt.params.clone(),
                        continuation: opt.continuation.clone(),
                        append: false,
                    });
                }
            }
        }

        ui.add_space(12.0);

        if self.all_subs_channels.is_empty() && self.all_subs_loading {
            let top_pad = ((ui.available_height() - 58.0) * 0.40).max(24.0);
            ui.add_space(top_pad);
            ui.vertical_centered(|ui| {
                ui.spinner();
                ui.add_space(8.0);
                ui.label(
                    RichText::new(crate::i18n::t("pages.subs.loading_subs"))
                        .font(theme::regular(13.0))
                        .color(theme::text_dim()),
                );
            });
            return;
        }

        if self.all_subs_channels.is_empty() && !self.all_subs_loading {
            ui.label(
                RichText::new(crate::i18n::t("pages.subs.no_channels_found"))
                    .font(theme::regular(14.0))
                    .color(theme::text_dim()),
            );
            return;
        }

        if filtered_indices.is_empty() && !self.all_subs_loading {
            ui.label(
                RichText::new(crate::i18n::tf(
                    "pages.subs.no_channels_matching",
                    &[("query", self.all_subs_search.trim())],
                ))
                .font(theme::regular(13.5))
                .color(theme::text_dim()),
            );
            return;
        }

        let channels: Vec<SubscribedChannel> = filtered_indices
            .into_iter()
            .map(|i| self.all_subs_channels[i].clone())
            .collect();
        let cont = self.all_subs_continuation.clone();
        let loading = self.all_subs_loading;
        let tx = self.backend.tx.clone();
        let mut open_channel: Option<(String, String)> = None;
        let mut load_more = false;

        let auto_subs = super::cards::begin_middle_autoscroll(ui.ctx(), "all_subscriptions_scroll");
        let scroll_out = auto_subs
            .apply_to(
                ScrollArea::vertical()
                    .id_salt("all_subscriptions_scroll")
                    .wheel_scroll_multiplier(Vec2::new(1.0, 2.4))
                    .auto_shrink([false, false]),
            )
            .show(ui, |ui| {
                let row_w = (ui.available_width() - 12.0).max(320.0);
                for ch in &channels {
                    let is_live = live_ids.contains(&ch.id);
                    let has_bio = !ch.description_snippet.trim().is_empty();
                    let row_h = if has_bio { 88.0 } else { 70.0 };
                    let (row_rect, row_resp) =
                        ui.allocate_exact_size(Vec2::new(row_w, row_h), Sense::click());
                    let hovered = row_resp.hovered() || ui.rect_contains_pointer(row_rect);
                    if hovered {
                        ui.painter().rect_filled(
                            row_rect,
                            12.0,
                            Color32::from_white_alpha(12),
                        );
                    }
                    let inner = row_rect.shrink2(Vec2::new(12.0, 8.0));
                    let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(inner));
                    let cclip = cui.clip_rect().intersect(inner);
                    cui.set_clip_rect(cclip);

                    let mut sub_zone_hovered = false;
                    cui.horizontal_centered(|ui| {
                        let (av_rect, av_resp) =
                            ui.allocate_exact_size(Vec2::splat(56.0), Sense::click());
                        super::cards::paint_avatar_at(
                            ui,
                            av_rect,
                            ch.avatar_url.as_deref(),
                            &ch.title,
                        );
                        if is_live {
                            ui.painter().circle_stroke(
                                av_rect.center(),
                                29.0,
                                Stroke::new(2.0, theme::YT_RED),
                            );
                        }
                        if av_resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if av_resp.clicked() {
                            open_channel = Some((ch.id.clone(), ch.title.clone()));
                        }

                        ui.add_space(14.0);
                        let right_reserve = 190.0;
                        let info_w = (inner.width() - 56.0 - 14.0 - right_reserve).max(120.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(info_w, row_h - 16.0),
                            Layout::top_down(Align::LEFT),
                            |ui| {
                                ui.spacing_mut().item_spacing.y = 3.0;
                                ui.horizontal(|ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&ch.title)
                                                .font(theme::semibold(14.5))
                                                .color(Color32::WHITE),
                                        )
                                        .truncate(),
                                    );
                                    if is_live {
                                        Frame::new()
                                            .fill(theme::YT_RED)
                                            .corner_radius(4)
                                            .inner_margin(Margin::symmetric(5, 1))
                                            .show(ui, |ui| {
                                                ui.label(
                                                    RichText::new(crate::i18n::t("common.live").to_uppercase())
                                                        .font(theme::bold(9.5))
                                                        .color(Color32::WHITE),
                                                );
                                            });
                                    }
                                });
                                let mut meta_parts: Vec<String> = Vec::new();
                                if !ch.handle.is_empty() {
                                    meta_parts.push(ch.handle.clone());
                                }
                                if !ch.subscribers_text.is_empty() {
                                    meta_parts.push(crate::region::localize_yt_meta(
                                        &ch.subscribers_text,
                                    ));
                                }
                                if !ch.video_count_text.is_empty() {
                                    meta_parts.push(crate::region::localize_yt_meta(
                                        &ch.video_count_text,
                                    ));
                                }
                                if !meta_parts.is_empty() {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(meta_parts.join(" · "))
                                                .font(theme::regular(12.2))
                                                .color(theme::text_dim()),
                                        )
                                        .truncate(),
                                    );
                                }
                                if has_bio {
                                    let clamped = super::cards::clamp_two_lines(
                                        ui,
                                        &ch.description_snippet,
                                        theme::regular(12.0),
                                        info_w - 4.0,
                                    );
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(clamped)
                                                .font(theme::regular(12.0))
                                                .color(theme::text_faint()),
                                        )
                                        .wrap(),
                                    );
                                }
                            },
                        );

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let member = crate::model::ChannelGroupMember {
                                channel_id: ch.id.clone(),
                                name: ch.title.clone(),
                                avatar_url: ch.avatar_url.clone(),
                            };
                            let folder_resp = ui
                                .push_id(("all_subs_folder", &ch.id), |ui| {
                                    self.draw_folder_button(ui, member, true)
                                })
                                .inner;
                            if ui.rect_contains_pointer(folder_resp.rect.expand(4.0)) {
                                sub_zone_hovered = true;
                            }
                            ui.add_space(8.0);
                            let sub_resp = ui
                                .push_id(("all_subs_bell", &ch.id), |ui| {
                                    super::cards::draw_subscribe_bell_button(
                                        ui,
                                        ch.id.clone(),
                                        ch.is_subscribed,
                                        &ch.notifications,
                                        &tx,
                                    );
                                })
                                .response;
                            if ui.rect_contains_pointer(sub_resp.rect.expand(4.0)) {
                                sub_zone_hovered = true;
                            }
                        });
                    });

                    if hovered && !sub_zone_hovered {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if row_resp.clicked() && !sub_zone_hovered && open_channel.is_none() {
                        open_channel = Some((ch.id.clone(), ch.title.clone()));
                    }
                    ui.add_space(4.0);
                }

                if loading && !channels.is_empty() {
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(crate::i18n::t("pages.subs.loading_more_channels"))
                                .font(theme::regular(12.5))
                                .color(theme::text_dim()),
                        );
                    });
                } else if cont.is_some() && !loading {
                    ui.add_space(8.0);
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(crate::i18n::t("common.load_more"))
                                    .font(theme::medium(13.0)),
                            )
                            .fill(theme::chip())
                            .corner_radius(18),
                        )
                        .clicked()
                    {
                        load_more = true;
                    }
                }
            });
        auto_subs.finish(ui.ctx(), &scroll_out);

        if cont.is_some() && !loading && !load_more {
            let remaining = scroll_out.content_size.y
                - (scroll_out.state.clamped_offset().y + scroll_out.inner_rect.height());
            if remaining < 400.0 {
                load_more = true;
            }
        }

        if let Some((cid, name)) = open_channel {
            self.open_channel(cid, name);
        } else if load_more {
            if let Some(tok) = cont {
                self.all_subs_loading = true;
                let _ = self.backend.tx.send(Request::LoadSubscribedChannels {
                    params: None,
                    continuation: Some(tok),
                    append: true,
                });
            }
        }
    }

    pub(super) fn draw_history_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let synced = self.signed_in && self.sync_history;
        ui.horizontal_wrapped(|ui| {
            let te = ui.add_sized(
                Vec2::new(ui.available_width().clamp(180.0, 300.0), 30.0),
                egui::TextEdit::singleline(&mut self.history_search_input)
                    .hint_text(crate::i18n::t("pages.history.search_hint")),
            );
            let submit_search =
                settings_pill_btn(ui, crate::i18n::t("common.search"), Some(icon::SEARCH))
                    .clicked()
                    || (te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
            if submit_search {
                let q = self.history_search_input.trim().to_owned();
                self.history_search_active = q.clone();
                if synced {
                    self.remote_history_loading = true;
                    let _ = self.backend.tx.send(Request::LoadHistory {
                        query: (!q.is_empty()).then_some(q),
                        continuation: None,
                    });
                }
            }
            if (!self.history_search_input.is_empty() || !self.history_search_active.is_empty())
                && icon_circle_button(
                    ui,
                    icon::X,
                    13.0,
                    crate::i18n::t("pages.history.clear_search_tip"),
                )
            {
                let was_active = !self.history_search_active.is_empty();
                self.history_search_input.clear();
                self.history_search_active.clear();
                if synced && was_active {
                    self.remote_history_loading = true;
                    let _ = self.backend.tx.send(Request::LoadHistory {
                        query: None,
                        continuation: None,
                    });
                }
            }
            ui.add_space(6.0);
            let pause_label = if self.history_paused {
                crate::i18n::t("pages.history.resume_history")
            } else {
                crate::i18n::t("pages.history.pause_history")
            };
            let pause_icon = if self.history_paused {
                icon::PLAY
            } else {
                icon::PAUSE
            };
            if settings_pill_btn(ui, pause_label, Some(pause_icon)).clicked() {
                if synced {
                    let _ = self.backend.tx.send(Request::TogglePauseWatchHistory {
                        pause: !self.history_paused,
                        feedback_token: self.history_pause_token.clone(),
                    });
                } else {
                    self.history_paused = !self.history_paused;
                    self.toast(if self.history_paused {
                        crate::i18n::t("pages.history.local_paused_toast")
                    } else {
                        crate::i18n::t("pages.history.local_resumed_toast")
                    });
                }
            }
            if settings_pill_btn(
                ui,
                crate::i18n::t("pages.history.clear_history"),
                Some(icon::TRASH_2),
            )
            .clicked()
            {
                self.history_clear_confirm = true;
            }
            if synced {
                let label = if self.remote_history_loading {
                    crate::i18n::t("common.loading")
                } else {
                    crate::i18n::t("common.reload")
                };
                let w = reload_pill_width(ui, self.remote_history_loading, label);
                if draw_reload_pill(
                    ui,
                    self.remote_history_loading,
                    w,
                    label,
                    crate::i18n::t("pages.history.reload_tip"),
                ) {
                    let q = (!self.history_search_active.trim().is_empty())
                        .then(|| self.history_search_active.trim().to_owned());
                    self.remote_history_loading = true;
                    let _ = self.backend.tx.send(Request::LoadHistory {
                        query: q,
                        continuation: None,
                    });
                }
            }
        });

        if self.history_paused {
            ui.add_space(6.0);
            ui.label(
                RichText::new(crate::i18n::t("pages.history.paused_banner"))
                    .font(theme::regular(12.5))
                    .color(theme::text_dim()),
            );
        }

        if self.history_clear_confirm {
            ui.add_space(8.0);
            Frame::new()
                .fill(theme::surface())
                .stroke(Stroke::new(1.0, theme::YT_RED.gamma_multiply(0.6)))
                .corner_radius(10)
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(if synced {
                                crate::i18n::t("pages.history.confirm_clear_synced")
                            } else {
                                crate::i18n::t("pages.history.confirm_clear_local")
                            })
                            .font(theme::medium(13.0))
                            .color(Color32::WHITE),
                        );
                        ui.add_space(8.0);
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(crate::i18n::t("pages.history.confirm_clear_btn"))
                                        .font(theme::semibold(12.5))
                                        .color(Color32::WHITE),
                                )
                                .fill(theme::YT_RED)
                                .corner_radius(16),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            if synced {
                                let _ = self.backend.tx.send(Request::ClearWatchHistory {
                                    feedback_token: self.history_clear_token.clone(),
                                });
                            } else {
                                self.history.clear();
                                self.history_clear_confirm = false;
                                self.toast(crate::i18n::t("pages.history.cleared_local_toast"));
                            }
                        }
                        if settings_pill_btn(ui, crate::i18n::t("common.cancel"), Some(icon::X))
                            .clicked()
                        {
                            self.history_clear_confirm = false;
                        }
                    });
                });
        }
        ui.add_space(8.0);

        let visible_playlists = filter_playlist_history(&self.playlist_history, &self.history_search_input);
        let mut playlist_action: Option<PlaylistHistoryAction> = None;

        if synced {
            let visible = filter_videos_by_query(&self.remote_history, &self.history_search_input);
            let loading = self.remote_history_loading;
            let cont = self.remote_history_continuation.clone();
            let q_active = (!self.history_search_active.trim().is_empty())
                .then(|| self.history_search_active.trim().to_owned());
            if let Some(act) = draw_history_feed(
                ui,
                crate::i18n::t("pages.history.title_synced"),
                &visible,
                &visible_playlists,
                &mut self.playlist_history_clear_confirm,
                &mut self.history_filter,
                loading,
                cont.is_some(),
                &mut playlist_action,
            ) {
                self.handle_grid_action(ctx, act, |app| {
                    app.remote_history_loading = true;
                    let _ = app.backend.tx.send(Request::LoadHistory {
                        query: q_active,
                        continuation: cont,
                    });
                });
            }
        } else {
            let visible = filter_videos_by_query(&self.history, &self.history_search_input);
            if let Some(act) = draw_history_feed(
                ui,
                crate::i18n::t("pages.history.title_local"),
                &visible,
                &visible_playlists,
                &mut self.playlist_history_clear_confirm,
                &mut self.history_filter,
                false,
                false,
                &mut playlist_action,
            ) {
                self.handle_grid_action(ctx, act, |_| {});
            }
        }

        if let Some(pl_act) = playlist_action {
            match pl_act {
                PlaylistHistoryAction::Open {
                    browse_id,
                    title,
                    is_mix,
                    last_video_id,
                    thumbnail_url,
                } => {
                    if is_mix {
                        let seed = last_video_id.map(|vid| VideoItem {
                            id: vid.clone(),
                            title: title.clone(),
                            thumbnail_url: thumbnail_url.unwrap_or_else(|| {
                                format!("https://i.ytimg.com/vi/{vid}/mqdefault.jpg")
                            }),
                            ..Default::default()
                        });
                        self.start_mix(browse_id, seed, title);
                    } else {
                        self.open_playlist(browse_id, title);
                    }
                }
                PlaylistHistoryAction::Play {
                    entry,
                    resume,
                    shuffle,
                } => {
                    self.play_playlist_history_entry(entry, resume, shuffle);
                }
                PlaylistHistoryAction::AddToQueue { browse_id, title } => {
                    self.toast(crate::i18n::tf(
                        "pages.playlists.loading_into_queue",
                        &[("title", &title)],
                    ));
                    let _ = self.backend.tx.send(Request::AddPlaylistToQueue { browse_id, title });
                }
                PlaylistHistoryAction::OpenChannel { channel_id, name } => {
                    self.open_channel(channel_id, name);
                }
                PlaylistHistoryAction::CopyLink { browse_id, is_mix } => {
                    let pid = browse_id.strip_prefix("VL").unwrap_or(&browse_id);
                    let url = if is_mix {
                        format!("https://www.youtube.com/watch?list={pid}")
                    } else {
                        format!("https://www.youtube.com/playlist?list={pid}")
                    };
                    ctx.copy_text(url);
                    self.toast(crate::i18n::t("pages.playlists.copied_link"));
                }
                PlaylistHistoryAction::Remove { browse_id } => {
                    self.remove_playlist_history(&browse_id);
                }
                PlaylistHistoryAction::RequestClearAll => {
                    self.clear_playlist_history();
                }
            }
        }
    }
}

pub(super) fn filter_playlist_history(
    entries: &[PlaylistHistoryEntry],
    query: &str,
) -> Vec<PlaylistHistoryEntry> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return entries.to_vec();
    }
    entries
        .iter()
        .filter(|e| {
            e.title.to_ascii_lowercase().contains(&q)
                || e.owner_name.to_ascii_lowercase().contains(&q)
                || e.last_video_title
                    .as_deref()
                    .is_some_and(|t| t.to_ascii_lowercase().contains(&q))
        })
        .cloned()
        .collect()
}

fn reload_pill_width(ui: &egui::Ui, loading: bool, label: &str) -> f32 {
    let font = if loading {
        theme::medium(11.5)
    } else {
        theme::medium(12.0)
    };
    let text_w = ui.fonts_mut(|f| {
        f.layout_no_wrap(label.to_owned(), font, theme::text())
            .size()
            .x
    });
    if loading {
        (text_w + 24.0).max(82.0)
    } else {
        (text_w + 42.0).max(82.0)
    }
}

fn draw_reload_pill(
    ui: &mut egui::Ui,
    loading: bool,
    width: f32,
    label: &str,
    hover_tip: &str,
) -> bool {
    let (rrect, rresp) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::click());
    let rhov = ui
        .ctx()
        .animate_bool_with_time(rresp.id, rresp.hovered(), 0.12);
    if rresp.hovered() && !loading {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    ui.painter().rect_filled(
        rrect,
        15.0,
        theme::lerp_color(theme::chip(), theme::chip_hover(), rhov),
    );
    if loading {
        ui.painter().text(
            rrect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            theme::medium(11.5),
            theme::text_dim(),
        );
    } else {
        theme::draw_refresh_icon(
            ui.painter(),
            pos2(rrect.left() + 17.0, rrect.center().y),
            13.5,
            theme::text(),
        );
        ui.painter().text(
            pos2(rrect.left() + 30.0, rrect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            theme::medium(12.0),
            theme::text(),
        );
    }
    !loading && rresp.on_hover_text(hover_tip).clicked()
}

pub(super) fn filter_videos_by_query(items: &[VideoItem], query: &str) -> Vec<VideoItem> {
    let words: Vec<String> = query
        .split_whitespace()
        .map(|w| w.to_ascii_lowercase())
        .collect();
    if words.is_empty() {
        return items.to_vec();
    }
    items
        .iter()
        .filter(|it| {
            let hay = format!(
                "{} {}",
                it.title.to_ascii_lowercase(),
                it.channel.to_ascii_lowercase()
            );
            words.iter().all(|w| hay.contains(w.as_str()))
        })
        .cloned()
        .collect()
}

fn filter_and_sort_subscribed_channels(
    channels: &[SubscribedChannel],
    query: &str,
    sort: SubscriptionsSort,
    live_ids: &std::collections::HashSet<String>,
) -> Vec<usize> {
    let tokens: Vec<String> = query
        .split_whitespace()
        .map(|s| s.to_ascii_lowercase())
        .collect();
    let mut indices: Vec<usize> = channels
        .iter()
        .enumerate()
        .filter(|(_, ch)| {
            if tokens.is_empty() {
                return true;
            }
            let hay = format!(
                "{} {} {}",
                ch.title.to_ascii_lowercase(),
                ch.handle.to_ascii_lowercase(),
                ch.description_snippet.to_ascii_lowercase()
            );
            tokens.iter().all(|t| hay.contains(t.as_str()))
        })
        .map(|(i, _)| i)
        .collect();

    match sort {
        SubscriptionsSort::MostRelevant => {}
        SubscriptionsSort::AZ => {
            indices.sort_by(|&a, &b| {
                channels[a]
                    .title
                    .to_ascii_lowercase()
                    .cmp(&channels[b].title.to_ascii_lowercase())
            });
        }
        SubscriptionsSort::NewActivity => {
            indices.sort_by_key(|&i| !live_ids.contains(&channels[i].id));
        }
    }
    indices
}

const MAX_HOME_MEMBERS_ONLY: usize = 3;

fn is_members_only_chip_title(title: &str) -> bool {
    let low = title.trim().to_ascii_lowercase();
    low.contains("members only")
        || low.contains("members-only")
        || low.contains("member-only")
        || low.contains("khusus pelanggan")
        || low.contains("khusus member")
        || low.contains("khusus anggota")
}

pub(super) fn limit_home_members_only(items: Vec<VideoItem>, max_members: usize) -> Vec<VideoItem> {
    let mut regular_members_seen = 0usize;
    let mut short_members_seen = 0usize;
    items
        .into_iter()
        .filter(|it| {
            if !it.is_members_only {
                return true;
            }
            let counter = if it.is_short() {
                &mut short_members_seen
            } else {
                &mut regular_members_seen
            };
            if *counter < max_members {
                *counter += 1;
                true
            } else {
                false
            }
        })
        .collect()
}

#[cfg(test)]
mod settings_tests {
    use std::collections::HashSet;

    use super::playlists::{filter_playlists_library, parse_compact_views, sort_playlist_indices};
    use super::settings::settings_match;
    use super::{
        filter_and_sort_subscribed_channels, filter_playlist_history, filter_videos_by_query,
        is_members_only_chip_title, limit_home_members_only,
    };
    use crate::model::{
        PlaylistHistoryEntry, PlaylistSortMode, PlaylistSummary, PlaylistsLibraryFilter,
        SubscribedChannel, SubscriptionsSort, VideoItem,
    };

    #[test]
    fn settings_match_filters_by_group_and_row() {
        let q = vec!["acrylic".to_owned()];
        assert!(settings_match(&q, "Appearance", "Window material Acrylic Mica"));
        assert!(!settings_match(&q, "Playback", "Preferred max quality"));

        let q_group = vec!["playback".to_owned(), "token".to_owned()];
        assert!(settings_match(&q_group, "Playback", "BotGuard PO Token"));
        assert!(!settings_match(&q_group, "Appearance", "Ambient background"));
    }

    #[test]
    fn filter_videos_by_query_matches_title_and_channel() {
        let make = |id: &str, title: &str, channel: &str| VideoItem {
            id: id.into(),
            title: title.into(),
            channel: channel.into(),
            ..Default::default()
        };
        let items = vec![
            make("1", "Rust Async Deep Dive", "Jon Gjengset"),
            make("2", "Anime OP Piano Cover", "Animenz"),
        ];
        assert_eq!(filter_videos_by_query(&items, "").len(), 2);
        let r = filter_videos_by_query(&items, "jon async");
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].id, "1");
        assert!(filter_videos_by_query(&items, "nonexistent").is_empty());
    }

    #[test]
    fn filters_and_sorts_subscribed_channels() {
        let channels = vec![
            SubscribedChannel {
                id: "UC_Z".into(),
                title: "Zeta Dev".into(),
                handle: "@zetadev".into(),
                description_snippet: "Rust tutorials".into(),
                is_subscribed: true,
                ..Default::default()
            },
            SubscribedChannel {
                id: "UC_A".into(),
                title: "Alpha Music".into(),
                handle: "@alphamusic".into(),
                description_snippet: "Live piano".into(),
                is_subscribed: true,
                ..Default::default()
            },
            SubscribedChannel {
                id: "UC_M".into(),
                title: "Midstream".into(),
                handle: "@mid".into(),
                description_snippet: "Gaming streams".into(),
                is_subscribed: true,
                ..Default::default()
            },
        ];
        let live: HashSet<String> = ["UC_M".to_owned()].into_iter().collect();

        let az = filter_and_sort_subscribed_channels(&channels, "", SubscriptionsSort::AZ, &live);
        assert_eq!(az, vec![1, 2, 0]);

        let new_act = filter_and_sort_subscribed_channels(
            &channels,
            "",
            SubscriptionsSort::NewActivity,
            &live,
        );
        assert_eq!(new_act[0], 2);

        let q = filter_and_sort_subscribed_channels(
            &channels,
            "@zetadev rust",
            SubscriptionsSort::MostRelevant,
            &live,
        );
        assert_eq!(q, vec![0]);
    }

    #[test]
    fn filters_playlists_library_by_chip_and_query() {
        let lists = vec![
            PlaylistSummary {
                title: "Zelda OST".into(),
                browse_id: "VLPL1".into(),
                is_owned: true,
                ..Default::default()
            },
            PlaylistSummary {
                title: "Ambient Study".into(),
                browse_id: "VLPL2".into(),
                owner_name: "Lofi Girl".into(),
                is_owned: false,
                ..Default::default()
            },
            PlaylistSummary {
                title: "Coding Mix".into(),
                browse_id: "VLPL3".into(),
                owner_name: "Genesfi".into(),
                is_owned: false,
                ..Default::default()
            },
        ];
        let owned = filter_playlists_library(
            &lists,
            PlaylistsLibraryFilter::Owned,
            "",
            Some("Genesfi"),
        );
        assert_eq!(owned.len(), 2);
        let saved = filter_playlists_library(
            &lists,
            PlaylistsLibraryFilter::Saved,
            "",
            Some("Genesfi"),
        );
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].title, "Ambient Study");

        let alpha = filter_playlists_library(
            &lists,
            PlaylistsLibraryFilter::Playlists,
            "",
            Some("Genesfi"),
        );
        assert_eq!(alpha[0].title, "Ambient Study");
        assert_eq!(alpha[1].title, "Coding Mix");
        assert_eq!(alpha[2].title, "Zelda OST");
    }

    #[test]
    fn parses_compact_views_and_sorts_playlist_items() {
        assert_eq!(parse_compact_views("1.2M views"), 1_200_000);
        assert_eq!(parse_compact_views("45K views"), 45_000);
        assert_eq!(parse_compact_views("850 views"), 850);
        assert_eq!(parse_compact_views("2.5B views"), 2_500_000_000);

        let items = vec![
            VideoItem {
                id: "a".into(),
                views_text: "12K views".into(),
                ..Default::default()
            },
            VideoItem {
                id: "b".into(),
                views_text: "3.4M views".into(),
                ..Default::default()
            },
            VideoItem {
                id: "c".into(),
                views_text: "400K views".into(),
                ..Default::default()
            },
        ];
        assert_eq!(sort_playlist_indices(&items, PlaylistSortMode::Manual, false), vec![0, 1, 2]);
        assert_eq!(sort_playlist_indices(&items, PlaylistSortMode::Manual, true), vec![2, 1, 0]);
        assert_eq!(sort_playlist_indices(&items, PlaylistSortMode::DateAdded, false), vec![2, 1, 0]);
        assert_eq!(sort_playlist_indices(&items, PlaylistSortMode::DateAdded, true), vec![0, 1, 2]);
        assert_eq!(sort_playlist_indices(&items, PlaylistSortMode::Name, false), vec![0, 1, 2]);
        assert_eq!(sort_playlist_indices(&items, PlaylistSortMode::Name, true), vec![2, 1, 0]);
        assert_eq!(sort_playlist_indices(&items, PlaylistSortMode::Popular, false), vec![1, 2, 0]);
        assert_eq!(sort_playlist_indices(&items, PlaylistSortMode::Popular, true), vec![0, 2, 1]);
    }

    #[test]
    fn filters_playlist_history_by_title_owner_and_last_track() {
        let entries = vec![
            PlaylistHistoryEntry {
                browse_id: "VLPL1".into(),
                title: "Horror Stories".into(),
                owner_name: "Channel A".into(),
                last_video_title: Some("Episode 12".into()),
                ..Default::default()
            },
            PlaylistHistoryEntry {
                browse_id: "VLPL2".into(),
                title: "Rust Async".into(),
                owner_name: "Jon Gjengset".into(),
                last_video_title: Some("Tokio Internals".into()),
                ..Default::default()
            },
        ];
        assert_eq!(filter_playlist_history(&entries, "").len(), 2);
        assert_eq!(filter_playlist_history(&entries, "channel a").len(), 1);
        assert_eq!(filter_playlist_history(&entries, "tokio")[0].browse_id, "VLPL2");
        assert_eq!(filter_playlist_history(&entries, "horror")[0].browse_id, "VLPL1");
    }

    #[test]
    fn limits_home_members_only_videos_preserving_order() {
        let mk = |id: &str, members: bool, short: bool| VideoItem {
            id: id.into(),
            is_members_only: members,
            duration_text: if short { "Short".into() } else { "10:00".into() },
            ..Default::default()
        };
        let items = vec![
            mk("m1", true, false),
            mk("r1", false, false),
            mk("ms1", true, true),
            mk("m2", true, false),
            mk("ms2", true, true),
            mk("m3", true, false),
            mk("m4", true, false),
            mk("ms3", true, true),
            mk("ms4", true, true),
            mk("r2", false, false),
            mk("rs1", false, true),
            mk("m5", true, false),
        ];
        let out = limit_home_members_only(items, 3);
        let ids: Vec<&str> = out.iter().map(|v| v.id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["m1", "r1", "ms1", "m2", "ms2", "m3", "ms3", "r2", "rs1"]
        );

        assert!(is_members_only_chip_title("Members only"));
        assert!(is_members_only_chip_title("Khusus pelanggan"));
        assert!(!is_members_only_chip_title("All"));
        assert!(!is_members_only_chip_title("Gaming"));
    }
}
