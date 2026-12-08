use egui::{
    Align, Color32, CornerRadius, CursorIcon, Frame, Layout, Margin, Rect, RichText, ScrollArea,
    Sense, Stroke, Vec2, pos2,
};

use crate::backend::Request;
use crate::innertube;
use crate::model::{
    AmbientMode, ChannelInfo, HwdecMode, PlaylistPrivacy, PlaylistSortMode, PlaylistSummary,
    PlaylistsLibraryFilter, PoTokenMode, PreferredQuality, SearchDateFilter, SearchDurationFilter,
    SearchFilter, SearchSortBy, SearchTypeFilter, ShortsFeedMode, SubscribedChannel,
    SubscriptionsSort, VideoItem, WindowMaterial,
};
use crate::theme::{self, icon};
use crate::ytdlp;

use super::cards::{
    draw_avatar, draw_history_feed, draw_thumbnail, draw_video_grid, icon_circle_button,
};
use super::{GUEST_TOPICS, Page, SettingsTab, SubsFilter, YtApp, format_duration};

impl YtApp {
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

        ui.horizontal(|ui| {
            let left_clicked = icon_circle_button(ui, icon::CHEVRON_LEFT, 15.0, "Scroll left");
            let reload_reserve = 92.0;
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
                                        theme::CHIP
                                    };
                                    let text_col = if chip.selected {
                                        Color32::from_rgb(15, 15, 15)
                                    } else {
                                        theme::TEXT
                                    };
                                    let btn = egui::Button::new(
                                        RichText::new(&chip.title)
                                            .font(theme::medium(13.0))
                                            .color(text_col),
                                    )
                                    .fill(fill)
                                    .corner_radius(CornerRadius::same(8));
                                    if ui.add(btn).clicked() && !drag_blocked_click {
                                        clicked_remote = Some(idx);
                                    }
                                }
                            } else {
                                for (idx, &(title, query)) in GUEST_TOPICS.iter().enumerate() {
                                    let selected = self.selected_topic_chip == idx;
                                    let fill = if selected {
                                        Color32::from_rgb(241, 241, 241)
                                    } else {
                                        theme::CHIP
                                    };
                                    let text_col = if selected {
                                        Color32::from_rgb(15, 15, 15)
                                    } else {
                                        theme::TEXT
                                    };
                                    let btn = egui::Button::new(
                                        RichText::new(title)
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

            let right_clicked =
                icon_circle_button(ui, icon::CHEVRON_RIGHT, 15.0, "Scroll right (or drag)");
            if right_clicked {
                next_target = (next_target + 240.0).clamp(0.0, max_scroll);
            }
            self.chips_scroll_target = next_target.clamp(0.0, max_scroll);

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (rrect, rresp) =
                    ui.allocate_exact_size(Vec2::new(82.0, 30.0), Sense::click());
                let rhov = ui
                    .ctx()
                    .animate_bool_with_time(rresp.id, rresp.hovered(), 0.12);
                if rresp.hovered() && !self.home_loading {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                ui.painter().rect_filled(
                    rrect,
                    15.0,
                    theme::lerp_color(theme::CHIP, theme::CHIP_HOVER, rhov),
                );
                if self.home_loading {
                    ui.painter().text(
                        rrect.center(),
                        egui::Align2::CENTER_CENTER,
                        "Loading...",
                        theme::medium(11.5),
                        theme::TEXT_DIM,
                    );
                } else {
                    theme::draw_refresh_icon(
                        ui.painter(),
                        pos2(rrect.left() + 17.0, rrect.center().y),
                        13.5,
                        theme::TEXT,
                    );
                    ui.painter().text(
                        pos2(rrect.left() + 30.0, rrect.center().y),
                        egui::Align2::LEFT_CENTER,
                        "Reload",
                        theme::medium(12.0),
                        theme::TEXT,
                    );
                }
                if !self.home_loading
                    && rresp.on_hover_text("Reload Home recommendations (F5)").clicked()
                {
                    self.reload_home_feed();
                }
            });
        });

        if let Some(idx) = clicked_remote {
            let (params, continuation) = if let Some(chip) = self.home_chips.get(idx) {
                (chip.params.clone(), chip.continuation.clone())
            } else {
                (None, None)
            };
            for (i, c) in self.home_chips.iter_mut().enumerate() {
                c.selected = i == idx;
            }
            self.home_items.clear();
            self.home_continuation = None;
            self.home_loading = true;
            let _ = self.backend.tx.send(Request::LoadHome {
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
                    theme::CHIP
                } else {
                    theme::SURFACE
                };
                Frame::new()
                    .fill(frame_fill)
                    .stroke(Stroke::new(1.0, theme::BORDER))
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
                                    if !lw.thumbnail_url.is_empty() {
                                        draw_thumbnail(
                                            ui,
                                            &lw.thumbnail_url,
                                            "",
                                            Vec2::new(88.0, 50.0),
                                            7.0,
                                            pct,
                                        );
                                        ui.add_space(10.0);
                                    } else {
                                        theme::draw_icon(ui, icon::PLAY, 22.0, theme::YT_BLUE);
                                        ui.add_space(8.0);
                                    }
                                    ui.vertical(|ui| {
                                        ui.set_max_width((ui.available_width() - 185.0).max(120.0));
                                        let time_str = if lw.duration_secs > 1.0 {
                                            format!(
                                                "Continue watching · {} / {}",
                                                format_duration(lw.position_secs),
                                                format_duration(lw.duration_secs)
                                            )
                                        } else {
                                            format!(
                                                "Continue watching · {}",
                                                format_duration(lw.position_secs)
                                            )
                                        };
                                        ui.label(
                                            RichText::new(time_str)
                                                .font(theme::semibold(11.5))
                                                .color(theme::YT_BLUE),
                                        );
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&lw.title)
                                                    .font(theme::semibold(13.5))
                                                    .color(Color32::WHITE),
                                            )
                                            .truncate(),
                                        );
                                        let sub_line = if let Some(bg) = &lw.second_tab {
                                            if bg.position_secs > 2.0 {
                                                format!(
                                                    "{}  ·  + Tab 2: {} ({})",
                                                    lw.channel,
                                                    bg.title,
                                                    format_duration(bg.position_secs)
                                                )
                                            } else {
                                                format!("{}  ·  + Tab 2: {}", lw.channel, bg.title)
                                            }
                                        } else {
                                            lw.channel.clone()
                                        };
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(sub_line)
                                                    .font(theme::regular(12.0))
                                                    .color(theme::TEXT_DIM),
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
                                if icon_circle_button(ui, icon::X, 14.0, "Dismiss") {
                                    dismiss_now = true;
                                }
                                let btn_label = if lw.second_tab.is_some() {
                                    format!("{}  Resume 2 tabs", icon::PLAY)
                                } else {
                                    format!("{}  Resume", icon::PLAY)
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
                .fill(theme::SURFACE)
                .stroke(Stroke::new(1.0, theme::BORDER))
                .corner_radius(12)
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        theme::draw_icon(ui, icon::SPARKLES, 16.0, theme::YT_BLUE);
                        ui.label(
                            RichText::new(
                                "Showing Trending & Explore. Sign in with Google for your personalized YouTube Home feed & Subscriptions.",
                            )
                            .font(theme::regular(13.0))
                            .color(theme::TEXT_DIM),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Sign in")
                                            .font(theme::semibold(12.5))
                                            .color(Color32::from_rgb(15, 15, 15)),
                                    )
                                    .fill(theme::YT_BLUE)
                                    .corner_radius(16),
                                )
                                .clicked()
                            {
                                self.start_sign_in();
                            }
                        });
                    });
                });
            ui.add_space(12.0);
        }

        let items = self.home_items.clone();
        let home_shorts = self.prioritized_home_shorts();
        let loading = self.home_loading;
        let cont = self.home_continuation.clone();
        let title = if self.signed_in {
            ""
        } else {
            "Recommended & Trending"
        };
        let ctx = ui.ctx().clone();
        if let Some(act) = super::cards::draw_home_mixed_grid(
            ui,
            title,
            &items,
            &home_shorts,
            loading,
            cont.is_some(),
        ) {
            self.handle_grid_action(&ctx, act, |app| {
                app.home_loading = true;
                let _ = app.backend.tx.send(Request::LoadHome {
                    params: None,
                    continuation: cont,
                    append: true,
                    auth_epoch: app.backend.auth_epoch(),
                });
            });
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
            ui.centered_and_justified(|ui| {
                ui.vertical_centered(|ui| {
                    ui.spinner();
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new("Opening Shorts Reel...")
                            .font(theme::medium(14.0))
                            .color(theme::TEXT_DIM),
                    );
                });
            });
            return;
        }
        ui.horizontal(|ui| {
            let (irec, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
            theme::draw_shorts_icon(ui.painter(), irec.center(), 18.0, theme::YT_RED);
            ui.add_space(4.0);
            ui.label(RichText::new("Shorts").font(theme::bold(20.0)));
            ui.add_space(10.0);
            let mut next_mode: Option<ShortsFeedMode> = None;
            Frame::new()
                .fill(theme::SURFACE)
                .stroke(Stroke::new(1.0, theme::BORDER))
                .corner_radius(16)
                .inner_margin(Margin::same(2))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for mode in ShortsFeedMode::ALL {
                        let selected = self.shorts_feed_mode == mode;
                        let (fill, fg) = if selected {
                            (Color32::from_rgb(241, 241, 241), Color32::from_rgb(15, 15, 15))
                        } else {
                            (Color32::TRANSPARENT, theme::TEXT_DIM)
                        };
                        let tip = match mode {
                            ShortsFeedMode::Recommended => {
                                "YouTube Algorithm: evolving recommendations as you scroll"
                            }
                            ShortsFeedMode::Subscriptions => {
                                "Subscriptions: prioritize Shorts from channels you subscribe to"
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
                                "Refreshing..."
                            } else {
                                "Refresh"
                            })
                            .font(theme::medium(12.5))
                            .color(theme::TEXT),
                        )
                        .fill(theme::CHIP)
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
                                RichText::new(format!("{}  Play Shorts", icon::PLAY))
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
                    theme::draw_icon(ui, icon::RADIO, 42.0, theme::TEXT_DIM);
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new("Don't miss new videos")
                            .font(theme::bold(20.0))
                            .color(Color32::WHITE),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Sign in to see updates from your favorite YouTube channels")
                            .font(theme::regular(13.5))
                            .color(theme::TEXT_DIM),
                    );
                    ui.add_space(12.0);
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(format!("{}  Sign in with Google", icon::CIRCLE_USER))
                                    .font(theme::semibold(13.5))
                                    .color(theme::YT_BLUE),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::new(1.0, theme::BORDER))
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
                RichText::new("Subscriptions")
                    .font(theme::bold(20.0))
                    .color(Color32::WHITE),
            );
            ui.add_space(16.0);
            let live_count = self.subs_items.iter().filter(|it| it.is_live).count();
            let filters = [
                (SubsFilter::All, "All".to_owned()),
                (SubsFilter::Unwatched, "Unwatched".to_owned()),
                (
                    SubsFilter::Live,
                    if live_count > 0 {
                        format!("Live now ({live_count})")
                    } else {
                        "Live now".to_owned()
                    },
                ),
            ];
            for (kind, label) in filters {
                let selected = self.subs_filter == kind;
                let (fill, text_col) = if selected {
                    (Color32::from_rgb(241, 241, 241), Color32::from_rgb(15, 15, 15))
                } else {
                    (theme::CHIP, theme::TEXT)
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
                            RichText::new(format!("{}  All subscriptions", icon::USER))
                                .font(theme::semibold(12.5))
                                .color(theme::YT_BLUE),
                        )
                        .fill(theme::YT_BLUE.gamma_multiply(0.14))
                        .stroke(Stroke::new(1.0, theme::YT_BLUE.gamma_multiply(0.35)))
                        .corner_radius(16),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text("Manage all subscribed channels")
                    .clicked()
                {
                    self.open_all_subscriptions_page();
                }
            });
        });
        ui.add_space(10.0);

        let items: Vec<VideoItem> = self
            .subs_items
            .iter()
            .filter(|it| match self.subs_filter {
                SubsFilter::All => true,
                SubsFilter::Unwatched => !it.watched_percent.is_some_and(|p| p >= 0.85),
                SubsFilter::Live => it.is_live,
            })
            .cloned()
            .collect();
        let loading = self.subs_loading;
        let cont = self.subs_continuation.clone();
        if items.is_empty() && !self.subs_items.is_empty() && !loading {
            Frame::new()
                .fill(theme::SURFACE)
                .stroke(Stroke::new(1.0, theme::BORDER))
                .corner_radius(12)
                .inner_margin(Margin::symmetric(16, 12))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let empty_msg = match self.subs_filter {
                            SubsFilter::Live => "No live streams in loaded subscriptions.",
                            SubsFilter::Unwatched => "All loaded subscription videos have been watched.",
                            SubsFilter::All => "No subscription videos loaded yet.",
                        };
                        ui.label(
                            RichText::new(empty_msg)
                                .font(theme::regular(13.5))
                                .color(theme::TEXT_DIM),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button("Show all").clicked() {
                                self.subs_filter = SubsFilter::All;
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
                    theme::draw_icon(ui, icon::USER, 42.0, theme::TEXT_DIM);
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new("Manage your subscriptions")
                            .font(theme::bold(20.0))
                            .color(Color32::WHITE),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Sign in with Google to view and manage your subscribed channels")
                            .font(theme::regular(13.5))
                            .color(theme::TEXT_DIM),
                    );
                    ui.add_space(12.0);
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(format!("{}  Sign in with Google", icon::CIRCLE_USER))
                                    .font(theme::semibold(13.5))
                                    .color(theme::YT_BLUE),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::new(1.0, theme::BORDER))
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
                RichText::new("All subscriptions")
                    .font(theme::bold(22.0))
                    .color(Color32::WHITE),
            );
            if !self.all_subs_channels.is_empty() {
                let count_text = if filter_active {
                    format!(
                        "({} of {})",
                        filtered_indices.len(),
                        self.all_subs_channels.len()
                    )
                } else {
                    format!("({})", self.all_subs_channels.len())
                };
                ui.add_space(6.0);
                ui.label(
                    RichText::new(count_text)
                        .font(theme::medium(14.0))
                        .color(theme::TEXT_DIM),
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
                            RichText::new(format!("{}  Videos feed", icon::RADIO))
                                .font(theme::medium(12.5))
                                .color(theme::TEXT),
                        )
                        .fill(theme::CHIP)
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
                    (theme::CHIP, theme::TEXT)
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
                    .hint_text("Filter channels by name, @handle, or bio..."),
            );
            if filter_active && icon_circle_button(ui, icon::X, 13.0, "Clear filter") {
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

        if self.all_subs_channels.is_empty() && !self.all_subs_loading {
            ui.label(
                RichText::new("No subscribed channels found.")
                    .font(theme::regular(14.0))
                    .color(theme::TEXT_DIM),
            );
            return;
        }

        if filtered_indices.is_empty() && !self.all_subs_loading {
            ui.label(
                RichText::new(format!(
                    "No subscribed channels matching \"{}\".",
                    self.all_subs_search.trim()
                ))
                .font(theme::regular(13.5))
                .color(theme::TEXT_DIM),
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
                        let right_reserve = 148.0;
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
                                                    RichText::new("LIVE")
                                                        .font(theme::bold(9.5))
                                                        .color(Color32::WHITE),
                                                );
                                            });
                                    }
                                });
                                let mut meta_parts = Vec::new();
                                if !ch.handle.is_empty() {
                                    meta_parts.push(ch.handle.as_str());
                                }
                                if !ch.subscribers_text.is_empty() {
                                    meta_parts.push(ch.subscribers_text.as_str());
                                }
                                if !ch.video_count_text.is_empty() {
                                    meta_parts.push(ch.video_count_text.as_str());
                                }
                                if !meta_parts.is_empty() {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(meta_parts.join(" · "))
                                                .font(theme::regular(12.2))
                                                .color(theme::TEXT_DIM),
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
                                                .color(theme::TEXT_FAINT),
                                        )
                                        .wrap(),
                                    );
                                }
                            },
                        );

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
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
                            RichText::new("Loading more channels...")
                                .font(theme::regular(12.5))
                                .color(theme::TEXT_DIM),
                        );
                    });
                } else if cont.is_some() && !loading {
                    ui.add_space(8.0);
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Load more").font(theme::medium(13.0)))
                                .fill(theme::CHIP)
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

    pub(super) fn draw_channel_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        #[derive(Clone, Copy)]
        struct ChannelStickyState {
            header_h: f32,
            tab_bar_h: f32,
            scroll_y: f32,
            pending_scroll_y: Option<f32>,
        }
        impl Default for ChannelStickyState {
            fn default() -> Self {
                Self {
                    header_h: 180.0,
                    tab_bar_h: 46.0,
                    scroll_y: 0.0,
                    pending_scroll_y: None,
                }
            }
        }

        let info = self.channel_info.clone().unwrap_or_else(|| ChannelInfo {
            id: self.channel_id.clone().unwrap_or_default(),
            name: self.channel_name.clone(),
            ..Default::default()
        });
        let cid_key = self.channel_id.as_deref().unwrap_or("").to_owned();
        let sticky_id = egui::Id::unique(("channel_sticky_state", cid_key.as_str()));
        let mut sticky = ctx
            .data_mut(|d| d.get_temp::<ChannelStickyState>(sticky_id))
            .unwrap_or_default();
        const CHANNEL_TAB_BAR_H: f32 = 44.0;
        sticky.tab_bar_h = CHANNEL_TAB_BAR_H;

        let page_rect = ui.available_rect_before_wrap();
        let items = self.channel_items.clone();
        let loading = self.channel_loading;
        let cont = self.channel_continuation.clone();
        let tab_params = self.channel_tab_params.clone();
        let search_active = self.channel_search_active.clone();
        let heading = if search_active.is_empty() {
            String::new()
        } else {
            format!("Results in channel for \"{search_active}\"")
        };

        let mut grid_action: Option<super::cards::GridAction> = None;
        let mut clicked_channel_chip: Option<usize> = None;
        let mut open_post_video: Option<VideoItem> = None;
        let mut vote_poll: Option<(String, usize, Option<String>)> = None;
        let mut like_post: Option<(String, String, bool)> = None;
        let mut toggle_post_comments: Option<crate::model::CommunityPost> = None;
        let mut measured_header_h = sticky.header_h;
        let active_is_posts = search_active.is_empty()
            && (!self.channel_posts.is_empty()
                || info.tabs.iter().any(|t| {
                    (t.title.eq_ignore_ascii_case("Posts")
                        || t.title.eq_ignore_ascii_case("Community"))
                        && match (&self.channel_tab_params, &t.params) {
                            (Some(cur), Some(p)) => cur == p,
                            (None, _) => t.selected,
                            _ => false,
                        }
                }));
        let active_is_shorts = search_active.is_empty()
            && !active_is_posts
            && (info.tabs.iter().any(|t| {
                t.title.eq_ignore_ascii_case("Shorts")
                    && match (&self.channel_tab_params, &t.params) {
                        (Some(cur), Some(p)) => cur == p,
                        (None, _) => t.selected,
                        _ => false,
                    }
            }) || self.channel_tab_params.as_deref() == Some("EgZzaG9ydHPyBgUKA5oBAA%3D%3D")
                || (!items.is_empty() && items.iter().all(|it| it.is_short())));

        let auto_channel = super::cards::begin_middle_autoscroll(ctx, ("channel_page_scroll", cid_key.as_str()));
        let mut sa = auto_channel.apply_to(
            ScrollArea::vertical()
                .id_salt(("channel_page_scroll", cid_key.as_str()))
                .auto_shrink([false, false]),
        );
        if let Some(target_y) = sticky.pending_scroll_y.take() {
            sa = sa.vertical_scroll_offset(target_y);
        }
        let scroll_out = sa.show(ui, |ui| {
            let page_clip = ui.clip_rect().intersect(page_rect);
            ui.set_clip_rect(page_clip);
            ui.set_min_width(ui.available_width());
            let content_top = ui.cursor().top();
            let hdr_resp = ui.vertical(|ui| {
                if let Some(banner) = &info.banner_url {
                    let bw = (ui.available_width() - 8.0).max(200.0);
                    let bh = (bw * 0.145).clamp(72.0, 140.0);
                    let (brect, _) = ui.allocate_exact_size(Vec2::new(bw, bh), Sense::hover());
                    theme::paint_image_rounded(ui, banner, brect, 12);
                    ui.add_space(12.0);
                }

                ui.horizontal(|ui| {
                    draw_avatar(ui, info.avatar_url.as_deref(), &info.name, 72.0);
                    ui.add_space(12.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(&info.name)
                                .font(theme::bold(22.0))
                                .color(Color32::WHITE),
                        );
                        let sub_line = match (info.handle.is_empty(), info.subscribers_text.is_empty()) {
                            (false, false) => format!("{} · {}", info.handle, info.subscribers_text),
                            (false, true) => info.handle.clone(),
                            (true, false) => info.subscribers_text.clone(),
                            (true, true) => String::new(),
                        };
                        if !sub_line.is_empty() {
                            ui.label(
                                RichText::new(sub_line)
                                    .font(theme::regular(13.0))
                                    .color(theme::TEXT_DIM),
                            );
                        }
                        ui.add_space(4.0);
                        if let Some(cid) = self.channel_id.clone() {
                            ui.horizontal(|ui| {
                                super::cards::draw_subscribe_bell_button(
                                    ui,
                                    cid,
                                    info.is_subscribed,
                                    &info.notifications,
                                    &self.backend.tx,
                                );
                                if self
                                    .channel_items
                                    .iter()
                                    .any(|it| it.playlist_browse_id.is_none())
                                {
                                    let items_snap = self.channel_items.clone();
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(format!("{}  Play All", icon::PLAY))
                                                    .font(theme::medium(12.5))
                                                    .color(theme::TEXT),
                                            )
                                            .fill(theme::CHIP)
                                            .corner_radius(18),
                                        )
                                        .clicked()
                                    {
                                        self.play_all(&items_snap, false, None);
                                    }
                                    let (sh_rect, sh_resp) = ui.allocate_exact_size(
                                        Vec2::new(88.0, 30.0),
                                        Sense::click(),
                                    );
                                    if sh_resp.hovered() {
                                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                    }
                                    ui.painter().rect_filled(
                                        sh_rect,
                                        15.0,
                                        if sh_resp.hovered() {
                                            theme::CHIP_HOVER
                                        } else {
                                            theme::CHIP
                                        },
                                    );
                                    theme::draw_shuffle_icon(
                                        ui.painter(),
                                        pos2(sh_rect.left() + 17.0, sh_rect.center().y),
                                        14.0,
                                        theme::TEXT,
                                    );
                                    ui.painter().text(
                                        pos2(sh_rect.left() + 30.0, sh_rect.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        "Shuffle",
                                        theme::medium(12.5),
                                        theme::TEXT,
                                    );
                                    if sh_resp.clicked() {
                                        self.play_all(&items_snap, true, None);
                                    }
                                }
                            });
                        }
                    });
                });
                ui.add_space(10.0);
            });
            measured_header_h = (hdr_resp.response.rect.bottom() - content_top).max(0.0);

            // Reserve exact fixed flow height for the sticky tab + channel search bar rendered on top.
            let tab_slot_top = ui.cursor().top();
            ui.allocate_space(Vec2::new(ui.available_width(), CHANNEL_TAB_BAR_H));
            ui.add_space(8.0);

            // Hard-clip scrolled chips and video grid below the sticky tab bar using THIS frame's
            // exact cursor Y (eliminates 1-frame scroll lag / tearing glitches on channel grids).
            let live_tab_bottom_y = (page_rect.top() + CHANNEL_TAB_BAR_H)
                .max(tab_slot_top + CHANNEL_TAB_BAR_H)
                .min(page_rect.bottom());
            let below_tab_rect = Rect::from_min_max(
                pos2(page_rect.left(), live_tab_bottom_y),
                page_rect.max,
            );
            ui.set_clip_rect(page_clip.intersect(below_tab_rect));

            if search_active.is_empty() && !self.channel_chips.is_empty() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    for (idx, chip) in self.channel_chips.iter().enumerate() {
                        let (fill, text_col) = if chip.selected {
                            (
                                Color32::from_rgb(241, 241, 241),
                                Color32::from_rgb(15, 15, 15),
                            )
                        } else {
                            (theme::CHIP, theme::TEXT)
                        };
                        let resp = ui.add(
                            egui::Button::new(
                                RichText::new(&chip.title)
                                    .font(theme::medium(13.0))
                                    .color(text_col),
                            )
                            .fill(fill)
                            .corner_radius(CornerRadius::same(8)),
                        );
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if resp.clicked() && !chip.selected {
                            clicked_channel_chip = Some(idx);
                        }
                    }
                });
                ui.add_space(12.0);
            }

            if active_is_posts {
                let posts = self.channel_posts.clone();
                let load_more_posts = self.draw_channel_posts_feed(
                    ui,
                    &posts,
                    loading,
                    cont.is_some(),
                    &mut open_post_video,
                    &mut vote_poll,
                    &mut like_post,
                    &mut toggle_post_comments,
                );
                if load_more_posts {
                    grid_action = Some(super::cards::GridAction::LoadMore);
                }
            } else if active_is_shorts {
                grid_action = super::cards::draw_shorts_portrait_grid_body(
                    ui,
                    &heading,
                    &items,
                    loading,
                    cont.is_some(),
                );
            } else {
                grid_action = super::cards::draw_video_grid_body_with_shorts(
                    ui,
                    &heading,
                    &items,
                    loading,
                    cont.is_some(),
                    search_active.is_empty(),
                    &cid_key,
                );
            }
            ui.add_space(28.0);
        });
        auto_channel.finish(ctx, &scroll_out);

        let cur_scroll_y = scroll_out.state.clamped_offset().y;
        let tabs = if !info.tabs.is_empty() {
            info.tabs
        } else {
            vec![
                crate::model::ChannelTab {
                    title: "Home".to_owned(),
                    params: Some("EghmZWF0dXJlZPIGBAoCMgA%3D".to_owned()),
                    selected: false,
                },
                crate::model::ChannelTab {
                    title: "Videos".to_owned(),
                    params: Some("EgZ2aWRlb3PyBgQKAjoA".to_owned()),
                    selected: self.channel_tab_params.is_none(),
                },
                crate::model::ChannelTab {
                    title: "Shorts".to_owned(),
                    params: Some("EgZzaG9ydHPyBgUKA5oBAA%3D%3D".to_owned()),
                    selected: false,
                },
                crate::model::ChannelTab {
                    title: "Live".to_owned(),
                    params: Some("EgdzdHJlYW1z8gYECgJ6AA%3D%3D".to_owned()),
                    selected: false,
                },
                crate::model::ChannelTab {
                    title: "Playlists".to_owned(),
                    params: Some("EglwbGF5bGlzdHPyBgQKAkIA".to_owned()),
                    selected: false,
                },
            ]
        };
        let active_tab_title = tabs
            .iter()
            .find(|t| match (&self.channel_tab_params, &t.params) {
                (Some(cur), Some(p)) => cur == p,
                (None, _) => t.selected,
                _ => false,
            })
            .map(|t| t.title.clone())
            .unwrap_or_default();

        // Sticky tabs + channel search bar: slides up with the header until pinned at page top.
        let tab_top_y = page_rect.top() + (measured_header_h - cur_scroll_y).max(0.0);
        let tab_content_right = (scroll_out.inner_rect.right() - 12.0).min(page_rect.right());
        let tab_inner_rect = Rect::from_min_max(
            pos2(page_rect.left(), tab_top_y),
            pos2(tab_content_right.max(page_rect.left() + 200.0), tab_top_y + sticky.tab_bar_h + 24.0),
        );
        let full_left = page_rect.left() - 12.0;
        let full_right = page_rect.right() + 6.0;

        let sticky_bg = if cur_scroll_y <= 0.5 && theme::is_translucent() {
            Color32::TRANSPARENT
        } else if theme::is_translucent() {
            Color32::from_rgba_unmultiplied(16, 16, 20, 232)
        } else {
            theme::BG
        };
        let bg_shape_idx = ui.painter().add(egui::Shape::Noop);
        let pre_blocker_rect = Rect::from_min_max(
            pos2(full_left, tab_top_y),
            pos2(
                full_right,
                (tab_top_y + sticky.tab_bar_h).min(page_rect.bottom()),
            ),
        );
        // Block pointer clicks/hovers from hitting scrolled video cards underneath the sticky bar.
        ui.interact(
            pre_blocker_rect,
            ui.scope_id().with(("channel_sticky_blocker", cid_key.as_str())),
            Sense::click(),
        );

        let mut clear_search_requested = false;
        let mut sticky_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(tab_inner_rect)
                .layout(Layout::top_down(Align::LEFT)),
        );
        {
            let ui = &mut sticky_ui;
            ui.set_clip_rect(ui.clip_rect().intersect(page_rect));
            let bar_resp = ui.vertical(|ui| {
                    ui.add_space(2.0);
                    ui.horizontal(|ui| {
                        for tab in &tabs {
                            let is_active = self.channel_search_active.is_empty()
                                && match (&self.channel_tab_params, &tab.params) {
                                    (Some(cur), Some(p)) => cur == p,
                                    (None, _) => tab.selected,
                                    _ => false,
                                };
                            let resp = ui.add(
                                egui::Button::new(
                                    RichText::new(&tab.title)
                                        .font(if is_active {
                                            theme::semibold(14.0)
                                        } else {
                                            theme::medium(14.0)
                                        })
                                        .color(if is_active {
                                            Color32::WHITE
                                        } else {
                                            theme::TEXT_DIM
                                        }),
                                )
                                .fill(Color32::TRANSPARENT),
                            );
                            if is_active {
                                let r = resp.rect;
                                ui.painter().line_segment(
                                    [
                                        pos2(r.left() + 4.0, r.bottom()),
                                        pos2(r.right() - 4.0, r.bottom()),
                                    ],
                                    Stroke::new(2.0, Color32::WHITE),
                                );
                            }
                            if resp.clicked() && !is_active {
                                if let Some(cid) = self.channel_id.clone() {
                                    self.channel_search_active.clear();
                                    self.channel_tab_params = tab.params.clone();
                                    self.channel_chips.clear();
                                    self.channel_items.clear();
                                    self.channel_posts.clear();
                                    self.expanded_post_id = None;
                                    self.post_comments.clear();
                                    self.post_comments_next_token = None;
                                    self.channel_continuation = None;
                                    self.channel_loading = true;
                                    if cur_scroll_y > measured_header_h {
                                        sticky.pending_scroll_y = Some(measured_header_h);
                                    }
                                    let _ = self.backend.tx.send(Request::LoadChannel {
                                        channel_id: cid,
                                        params: tab.params.clone(),
                                        continuation: None,
                                        append: false,
                                    });
                                }
                            }
                            ui.add_space(6.0);
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if !self.channel_search_active.is_empty()
                                && icon_circle_button(ui, icon::X, 13.0, "Clear channel search")
                            {
                                clear_search_requested = true;
                            }
                            let search_clicked =
                                icon_circle_button(ui, icon::SEARCH, 14.0, "Search channel");
                            let te = ui.add_sized(
                                Vec2::new(190.0_f32.min(ui.available_width().max(90.0)), 28.0),
                                egui::TextEdit::singleline(&mut self.channel_search_input)
                                    .hint_text("Search channel..."),
                            );
                            if search_clicked
                                || (te.lost_focus()
                                    && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                            {
                                let q = self.channel_search_input.trim().to_owned();
                                if q.is_empty() {
                                    if !self.channel_search_active.is_empty() {
                                        clear_search_requested = true;
                                    }
                                } else if let Some(cid) = self.channel_id.clone() {
                                    self.channel_search_active = q.clone();
                                    self.channel_items.clear();
                                    self.channel_continuation = None;
                                    self.channel_loading = true;
                                    if cur_scroll_y > measured_header_h {
                                        sticky.pending_scroll_y = Some(measured_header_h);
                                    }
                                    let _ = self.backend.tx.send(Request::SearchChannel {
                                        channel_id: cid,
                                        query: q,
                                        continuation: None,
                                    });
                                }
                            }
                        });
                    });
                    ui.add_space(6.0);
            });
            let _ = bar_resp;
        }
        let measured_tab_bar_h = CHANNEL_TAB_BAR_H;
        if clear_search_requested {
            self.channel_search_input.clear();
            self.channel_search_active.clear();
            if let Some(cid) = self.channel_id.clone() {
                self.channel_chips.clear();
                self.channel_items.clear();
                self.channel_posts.clear();
                self.channel_continuation = None;
                self.channel_loading = true;
                if cur_scroll_y > measured_header_h {
                    sticky.pending_scroll_y = Some(measured_header_h);
                }
                let _ = self.backend.tx.send(Request::LoadChannel {
                    channel_id: cid,
                    params: self.channel_tab_params.clone(),
                    continuation: None,
                    append: false,
                });
            }
        }
        let bar_bottom_y = (tab_top_y + measured_tab_bar_h).min(page_rect.bottom());
        if sticky_bg != Color32::TRANSPARENT {
            let bg_top = if tab_top_y <= page_rect.top() + 0.5 {
                (tab_top_y - 4.0).max(page_rect.top() - 4.0)
            } else {
                tab_top_y
            };
            let exact_bg_rect = Rect::from_min_max(
                pos2(full_left, bg_top),
                pos2(full_right, bar_bottom_y),
            );
            ui.painter().set(
                bg_shape_idx,
                egui::Shape::rect_filled(exact_bg_rect, 0.0, sticky_bg),
            );
        }
        let sep_left = if cur_scroll_y > 0.5 { full_left } else { page_rect.left() };
        let sep_right = if cur_scroll_y > 0.5 { full_right } else { page_rect.right() };
        ui.painter().line_segment(
            [pos2(sep_left, bar_bottom_y), pos2(sep_right, bar_bottom_y)],
            Stroke::new(1.0, theme::BORDER),
        );

        sticky.header_h = measured_header_h;
        sticky.tab_bar_h = measured_tab_bar_h;
        sticky.scroll_y = cur_scroll_y;
        ctx.data_mut(|d| d.insert_temp(sticky_id, sticky));

        if let Some(chip_idx) = clicked_channel_chip {
            if let (Some(cid), Some(chip)) = (
                self.channel_id.clone(),
                self.channel_chips.get(chip_idx).cloned(),
            ) {
                for (i, c) in self.channel_chips.iter_mut().enumerate() {
                    c.selected = i == chip_idx;
                }
                self.channel_items.clear();
                self.channel_continuation = None;
                self.channel_loading = true;
                let _ = self.backend.tx.send(Request::LoadChannel {
                    channel_id: cid,
                    params: chip.params,
                    continuation: chip.continuation,
                    append: false,
                });
            }
        }

        if cont.is_some() && !loading && grid_action.is_none() {
            let remaining = scroll_out.content_size.y
                - (scroll_out.state.clamped_offset().y + scroll_out.inner_rect.height());
            if remaining < 450.0 {
                grid_action = Some(super::cards::GridAction::LoadMore);
            }
        }

        let is_shorts_tab =
            search_active.is_empty() && active_tab_title.eq_ignore_ascii_case("Shorts");
        if let Some(vid) = open_post_video {
            self.open_video(vid);
            return;
        }
        if let Some((post_id, choice_idx, action_params)) = vote_poll {
            if let Some(p) = self.channel_posts.iter_mut().find(|p| p.id == post_id) {
                for (i, ch) in p.poll_choices.iter_mut().enumerate() {
                    ch.selected = i == choice_idx;
                }
            }
            let _ = self.backend.tx.send(Request::VoteCommunityPoll {
                post_id,
                choice_idx,
                action_params,
            });
        }
        if let Some((post_id, act, liked)) = like_post {
            if let Some(p) = self.channel_posts.iter_mut().find(|p| p.id == post_id) {
                p.is_liked = liked;
            }
            let _ = self.backend.tx.send(Request::LikeCommunityPost {
                post_id,
                action_params: act,
                liked,
            });
        }
        if let Some(post) = toggle_post_comments {
            if self.expanded_post_id.as_deref() == Some(post.id.as_str()) {
                self.expanded_post_id = None;
                self.post_comments.clear();
                self.post_comments_next_token = None;
                self.post_comments_loading = false;
                self.post_comment_create_params = None;
                self.post_reply_target_id = None;
            } else {
                self.expanded_post_id = Some(post.id.clone());
                self.post_comments.clear();
                self.post_comments_next_token = None;
                self.post_comments_loading = true;
                self.post_comment_create_params = None;
                self.post_comment_draft.clear();
                self.post_reply_target_id = None;
                let _ = self.backend.tx.send(Request::LoadPostComments {
                    post_id: post.id,
                    browse_id: post.comments_browse_id,
                    params: post.comments_browse_params,
                    continuation: post.comments_token,
                    append: false,
                });
            }
        }
        if let Some(act) = grid_action {
            if is_shorts_tab {
                if let super::cards::GridAction::Open(ref it) = act {
                    if it.playlist_browse_id.is_none() {
                        self.open_short(it.clone(), items);
                        return;
                    }
                }
            }
            self.handle_grid_action(ctx, act, |app| {
                if let Some(cid) = app.channel_id.clone() {
                    app.channel_loading = true;
                    if search_active.is_empty() {
                        let _ = app.backend.tx.send(Request::LoadChannel {
                            channel_id: cid,
                            params: tab_params,
                            continuation: cont,
                            append: true,
                        });
                    } else {
                        let _ = app.backend.tx.send(Request::SearchChannel {
                            channel_id: cid,
                            query: search_active,
                            continuation: cont,
                        });
                    }
                }
            });
        }
    }

    pub(super) fn draw_search_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let mut filter_changed = false;

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for kind in [
                SearchTypeFilter::All,
                SearchTypeFilter::Videos,
                SearchTypeFilter::Channels,
                SearchTypeFilter::Playlists,
                SearchTypeFilter::Live,
            ] {
                let selected = self.search_filter.kind == kind;
                let (fill, text_col) = if selected {
                    (Color32::from_rgb(241, 241, 241), Color32::from_rgb(15, 15, 15))
                } else {
                    (theme::CHIP, theme::TEXT)
                };
                let resp = ui
                    .add(
                        egui::Button::new(
                            RichText::new(kind.label())
                                .font(theme::medium(13.0))
                                .color(text_col),
                        )
                        .fill(fill)
                        .corner_radius(CornerRadius::same(8)),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand);
                if resp.clicked() && !selected {
                    self.search_filter.kind = kind;
                    if matches!(kind, SearchTypeFilter::Channels | SearchTypeFilter::Playlists) {
                        self.search_filter.date = SearchDateFilter::Anytime;
                        self.search_filter.duration = SearchDurationFilter::Any;
                    }
                    filter_changed = true;
                }
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let adv_count = self.search_filter.active_advanced_count();
                let filter_label = if adv_count > 0 {
                    format!("{}  Filters ({adv_count})", icon::SETTINGS)
                } else {
                    format!("{}  Filters", icon::SETTINGS)
                };
                let (f_fill, f_col) = if self.search_filters_open || adv_count > 0 {
                    (theme::CHIP_HOVER, Color32::WHITE)
                } else {
                    (Color32::TRANSPARENT, theme::TEXT)
                };
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(filter_label)
                                .font(theme::medium(13.0))
                                .color(f_col),
                        )
                        .fill(f_fill)
                        .stroke(Stroke::new(1.0, theme::BORDER))
                        .corner_radius(16),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    self.search_filters_open = !self.search_filters_open;
                }
                if !self.search_filter.is_default()
                    && ui
                        .add(
                            egui::Button::new(
                                RichText::new("Reset")
                                    .font(theme::medium(12.5))
                                    .color(theme::YT_BLUE),
                            )
                            .fill(Color32::TRANSPARENT),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                {
                    self.search_filter = SearchFilter::default();
                    filter_changed = true;
                }
            });
        });

        if self.search_filters_open {
            ui.add_space(8.0);
            Frame::new()
                .fill(theme::SURFACE)
                .stroke(Stroke::new(1.0, theme::BORDER))
                .corner_radius(12)
                .inner_margin(Margin::symmetric(16, 12))
                .show(ui, |ui| {
                    let avail = ui.available_width();
                    let col_w = ((avail - 36.0) / 4.0).max(125.0);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;

                        ui.allocate_ui_with_layout(
                            Vec2::new(col_w, 10.0),
                            Layout::top_down(Align::LEFT),
                            |ui| {
                                ui.label(
                                    RichText::new("UPLOAD DATE")
                                        .font(theme::semibold(11.0))
                                        .color(theme::TEXT_DIM),
                                );
                                ui.add_space(4.0);
                                for d in [
                                    SearchDateFilter::Anytime,
                                    SearchDateFilter::LastHour,
                                    SearchDateFilter::Today,
                                    SearchDateFilter::ThisWeek,
                                    SearchDateFilter::ThisMonth,
                                    SearchDateFilter::ThisYear,
                                ] {
                                    let active = self.search_filter.date == d;
                                    let resp = ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(d.label())
                                                    .font(if active {
                                                        theme::semibold(12.5)
                                                    } else {
                                                        theme::regular(12.5)
                                                    })
                                                    .color(if active {
                                                        Color32::WHITE
                                                    } else {
                                                        theme::TEXT_DIM
                                                    }),
                                            )
                                            .fill(if active {
                                                theme::CHIP
                                            } else {
                                                Color32::TRANSPARENT
                                            })
                                            .corner_radius(6),
                                        )
                                        .on_hover_cursor(CursorIcon::PointingHand);
                                    if resp.clicked() && !active {
                                        self.search_filter.date = d;
                                        if matches!(
                                            self.search_filter.kind,
                                            SearchTypeFilter::Channels
                                                | SearchTypeFilter::Playlists
                                        ) {
                                            self.search_filter.kind = SearchTypeFilter::Videos;
                                        }
                                        filter_changed = true;
                                    }
                                }
                            },
                        );

                        ui.allocate_ui_with_layout(
                            Vec2::new(col_w, 10.0),
                            Layout::top_down(Align::LEFT),
                            |ui| {
                                ui.label(
                                    RichText::new("TYPE")
                                        .font(theme::semibold(11.0))
                                        .color(theme::TEXT_DIM),
                                );
                                ui.add_space(4.0);
                                for t in [
                                    SearchTypeFilter::All,
                                    SearchTypeFilter::Videos,
                                    SearchTypeFilter::Channels,
                                    SearchTypeFilter::Playlists,
                                    SearchTypeFilter::Live,
                                ] {
                                    let active = self.search_filter.kind == t;
                                    let resp = ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(t.label())
                                                    .font(if active {
                                                        theme::semibold(12.5)
                                                    } else {
                                                        theme::regular(12.5)
                                                    })
                                                    .color(if active {
                                                        Color32::WHITE
                                                    } else {
                                                        theme::TEXT_DIM
                                                    }),
                                            )
                                            .fill(if active {
                                                theme::CHIP
                                            } else {
                                                Color32::TRANSPARENT
                                            })
                                            .corner_radius(6),
                                        )
                                        .on_hover_cursor(CursorIcon::PointingHand);
                                    if resp.clicked() && !active {
                                        self.search_filter.kind = t;
                                        if matches!(
                                            t,
                                            SearchTypeFilter::Channels
                                                | SearchTypeFilter::Playlists
                                        ) {
                                            self.search_filter.date = SearchDateFilter::Anytime;
                                            self.search_filter.duration = SearchDurationFilter::Any;
                                        }
                                        filter_changed = true;
                                    }
                                }
                            },
                        );

                        ui.allocate_ui_with_layout(
                            Vec2::new(col_w, 10.0),
                            Layout::top_down(Align::LEFT),
                            |ui| {
                                ui.label(
                                    RichText::new("DURATION")
                                        .font(theme::semibold(11.0))
                                        .color(theme::TEXT_DIM),
                                );
                                ui.add_space(4.0);
                                for dur in [
                                    SearchDurationFilter::Any,
                                    SearchDurationFilter::Short,
                                    SearchDurationFilter::Medium,
                                    SearchDurationFilter::Long,
                                ] {
                                    let active = self.search_filter.duration == dur;
                                    let resp = ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(dur.label())
                                                    .font(if active {
                                                        theme::semibold(12.5)
                                                    } else {
                                                        theme::regular(12.5)
                                                    })
                                                    .color(if active {
                                                        Color32::WHITE
                                                    } else {
                                                        theme::TEXT_DIM
                                                    }),
                                            )
                                            .fill(if active {
                                                theme::CHIP
                                            } else {
                                                Color32::TRANSPARENT
                                            })
                                            .corner_radius(6),
                                        )
                                        .on_hover_cursor(CursorIcon::PointingHand);
                                    if resp.clicked() && !active {
                                        self.search_filter.duration = dur;
                                        if matches!(
                                            self.search_filter.kind,
                                            SearchTypeFilter::Channels
                                                | SearchTypeFilter::Playlists
                                        ) {
                                            self.search_filter.kind = SearchTypeFilter::Videos;
                                        }
                                        filter_changed = true;
                                    }
                                }
                            },
                        );

                        ui.allocate_ui_with_layout(
                            Vec2::new(col_w, 10.0),
                            Layout::top_down(Align::LEFT),
                            |ui| {
                                ui.label(
                                    RichText::new("SORT BY")
                                        .font(theme::semibold(11.0))
                                        .color(theme::TEXT_DIM),
                                );
                                ui.add_space(4.0);
                                for s in [
                                    SearchSortBy::Relevance,
                                    SearchSortBy::UploadDate,
                                    SearchSortBy::ViewCount,
                                    SearchSortBy::Rating,
                                ] {
                                    let active = self.search_filter.sort == s;
                                    let resp = ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(s.label())
                                                    .font(if active {
                                                        theme::semibold(12.5)
                                                    } else {
                                                        theme::regular(12.5)
                                                    })
                                                    .color(if active {
                                                        Color32::WHITE
                                                    } else {
                                                        theme::TEXT_DIM
                                                    }),
                                            )
                                            .fill(if active {
                                                theme::CHIP
                                            } else {
                                                Color32::TRANSPARENT
                                            })
                                            .corner_radius(6),
                                        )
                                        .on_hover_cursor(CursorIcon::PointingHand);
                                    if resp.clicked() && !active {
                                        self.search_filter.sort = s;
                                        filter_changed = true;
                                    }
                                }
                            },
                        );
                    });
                });
        }

        if filter_changed {
            self.trigger_filtered_search();
        }

        ui.add_space(10.0);

        let heading = format!("Results for \"{}\"", self.active_query);
        let channels = self.search_channels.clone();
        let items = self.search_items.clone();
        let loading = self.search_loading;
        let cont = self.search_continuation.clone();
        let mut grid_action: Option<super::cards::GridAction> = None;
        let mut open_channel: Option<(String, String)> = None;
        let mut toggle_sub: Option<(String, bool)> = None;
        let expand_ch_id = egui::Id::unique(("search_expand_channels", &self.active_query));
        let mut channels_expanded = ctx
            .data_mut(|d| d.get_temp::<bool>(expand_ch_id))
            .unwrap_or(false);
        let max_inline_channels = if self.search_filter.kind == SearchTypeFilter::All
            && !items.is_empty()
            && !channels_expanded
        {
            3
        } else {
            channels.len()
        };

        let scroll_out = ScrollArea::vertical()
            .id_salt(("search_results_scroll", &self.active_query))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&heading).font(theme::bold(20.0)));
                    if loading {
                        ui.add_space(8.0);
                        ui.spinner();
                    }
                });
                ui.add_space(10.0);

                if !channels.is_empty() {
                    let row_w = (ui.available_width() - 8.0).max(260.0);
                    let shown_channels = &channels[..channels.len().min(max_inline_channels)];
                    for ch in shown_channels {
                        let (row_rect, row_resp) =
                            ui.allocate_exact_size(Vec2::new(row_w, 82.0), Sense::click());
                        let hovered = row_resp.hovered() || ui.rect_contains_pointer(row_rect);
                        if hovered {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            ui.painter().rect_filled(
                                row_rect,
                                12.0,
                                Color32::from_white_alpha(12),
                            );
                        }
                        let inner = row_rect.shrink2(Vec2::new(12.0, 8.0));
                        let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(inner));
                        let mut sub_btn_clicked = false;
                        let is_sub = ch.is_subscribed
                            || self.guide_channels.iter().any(|g| g.browse_id == ch.id);
                        cui.horizontal_centered(|ui| {
                            draw_avatar(ui, ch.avatar_url.as_deref(), &ch.title, 60.0);
                            ui.add_space(14.0);
                            let info_w = (inner.width() - 208.0).max(120.0);
                            ui.allocate_ui_with_layout(
                                Vec2::new(info_w, 60.0),
                                Layout::top_down(Align::LEFT),
                                |ui| {
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&ch.title)
                                                .font(theme::semibold(15.5))
                                                .color(Color32::WHITE),
                                        )
                                        .truncate(),
                                    );
                                    let mut meta_parts = Vec::new();
                                    if !ch.handle.is_empty() {
                                        meta_parts.push(ch.handle.as_str());
                                    }
                                    if !ch.subscribers_text.is_empty() {
                                        meta_parts.push(ch.subscribers_text.as_str());
                                    }
                                    if !ch.video_count_text.is_empty() {
                                        meta_parts.push(ch.video_count_text.as_str());
                                    }
                                    if !meta_parts.is_empty() {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(meta_parts.join(" · "))
                                                    .font(theme::regular(12.2))
                                                    .color(theme::TEXT_DIM),
                                            )
                                            .truncate(),
                                        );
                                    }
                                    if !ch.description_snippet.is_empty() {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&ch.description_snippet)
                                                    .font(theme::regular(11.8))
                                                    .color(theme::TEXT_FAINT),
                                            )
                                            .truncate(),
                                        );
                                    }
                                },
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let (fill, text_col, label) = if is_sub {
                                    (theme::CHIP, theme::TEXT, "Subscribed")
                                } else {
                                    (
                                        Color32::from_rgb(241, 241, 241),
                                        Color32::from_rgb(15, 15, 15),
                                        "Subscribe",
                                    )
                                };
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(label)
                                                .font(theme::semibold(13.0))
                                                .color(text_col),
                                        )
                                        .fill(fill)
                                        .corner_radius(18),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    sub_btn_clicked = true;
                                }
                            });
                        });
                        if sub_btn_clicked {
                            toggle_sub = Some((ch.id.clone(), !is_sub));
                        } else if row_resp.clicked() {
                            open_channel = Some((ch.id.clone(), ch.title.clone()));
                        }
                        ui.add_space(4.0);
                    }
                    if channels.len() > 3
                        && self.search_filter.kind == SearchTypeFilter::All
                        && !items.is_empty()
                    {
                        ui.horizontal(|ui| {
                            let label = if channels_expanded {
                                "Show fewer channels".to_owned()
                            } else {
                                format!("Show all {} channels", channels.len())
                            };
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(label)
                                            .font(theme::medium(12.5))
                                            .color(theme::YT_BLUE),
                                    )
                                    .fill(theme::CHIP)
                                    .corner_radius(14),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                channels_expanded = !channels_expanded;
                                ctx.data_mut(|d| d.insert_temp(expand_ch_id, channels_expanded));
                            }
                        });
                        ui.add_space(6.0);
                    }
                    if !items.is_empty() {
                        ui.add_space(4.0);
                        ui.separator();
                        ui.add_space(12.0);
                    }
                }

                if channels.is_empty() && items.is_empty() && !loading {
                    ui.label(
                        RichText::new("No search results found.")
                            .font(theme::regular(14.0))
                            .color(theme::TEXT_DIM),
                    );
                } else if !items.is_empty() {
                    grid_action = super::cards::draw_video_grid_body_with_shorts(
                        ui,
                        "",
                        &items,
                        loading && channels.is_empty(),
                        cont.is_some(),
                        true,
                        "search_shorts",
                    );
                } else if cont.is_some() && !loading {
                    ui.add_space(8.0);
                    if ui.button("Load more").clicked() {
                        grid_action = Some(super::cards::GridAction::LoadMore);
                    }
                }
            });

        if cont.is_some() && !loading && grid_action.is_none() {
            let remaining = scroll_out.content_size.y
                - (scroll_out.state.clamped_offset().y + scroll_out.inner_rect.height());
            if remaining < 450.0 {
                grid_action = Some(super::cards::GridAction::LoadMore);
            }
        }

        if let Some((cid, subscribe)) = toggle_sub {
            let _ = self.backend.tx.send(Request::SetSubscribe {
                channel_id: cid,
                subscribe,
            });
        } else if let Some((cid, name)) = open_channel {
            self.open_channel(cid, name);
        } else if let Some(act) = grid_action {
            self.handle_grid_action(ctx, act, |app| {
                app.search_loading = true;
                let _ = app.backend.tx.send(Request::Search {
                    query: app.active_query.clone(),
                    params: innertube::encode_search_params(app.search_filter),
                    continuation: cont,
                });
            });
        }
    }

    pub(super) fn draw_settings_page(&mut self, ui: &mut egui::Ui) {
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
                            .show(ui, |ui| {
                                ui.set_width(max_body_w);
                                self.draw_settings_groups(ui);
                                ui.add_space(28.0);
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
                .show(ui, |ui| {
                    ui.set_width(body_w);
                    self.draw_settings_groups(ui);
                    ui.add_space(24.0);
                });
        }
    }

    fn draw_settings_nav(&mut self, ui: &mut egui::Ui, vertical: bool) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Settings")
                    .font(theme::bold(if vertical { 22.0 } else { 24.0 }))
                    .color(Color32::WHITE),
            );
            if !vertical {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(self.settings_tab.label())
                            .font(theme::medium(12.0))
                            .color(theme::TEXT_DIM),
                    );
                });
            }
        });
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
            ScrollArea::horizontal()
                .id_salt("settings_nav_chips_scroll")
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for tab in SettingsTab::ALL {
                            let selected =
                                (!filtering || self.settings_search_in_group) && self.settings_tab == tab;
                            let fill = if selected {
                                theme::YT_BLUE.gamma_multiply(0.22)
                            } else if theme::is_translucent() {
                                Color32::from_rgba_unmultiplied(255, 255, 255, 14)
                            } else {
                                theme::CHIP
                            };
                            let lbl = format!("{}  {}", settings_tab_icon(tab), tab.label());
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
                            .corner_radius(16)
                            .min_size(Vec2::new(0.0, 30.0));
                            if ui.add(btn).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                self.settings_tab = tab;
                                if filtering && !self.settings_search_in_group {
                                    self.settings_query.clear();
                                }
                            }
                        }
                    });
                });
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
                SettingsTab::Appearance => self.draw_settings_appearance_group(ui, group_name, &words),
                SettingsTab::Engine => self.draw_settings_engine_group(ui, group_name, &words),
                SettingsTab::Connections => self.draw_settings_connections_group(ui, group_name, &words),
                SettingsTab::Shortcuts => self.draw_settings_shortcuts_group(ui, group_name, &words),
            };
            if rendered {
                shown_groups += 1;
                ui.add_space(18.0);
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
                        if ui.button("Clear search").clicked() {
                            self.settings_query.clear();
                        }
                    });
                });
            });
        }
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
        let show_tv_link = settings_match(
            words,
            group,
            "TV playback link OAuth device code anti-bot activate TVHTML5 fast",
        );
        let show_sync =
            self.signed_in && settings_match(words, group, "Sync watch history playback progress");
        let show_topbar_name = self.signed_in
            && settings_match(words, group, "Show account name topbar header pill hide");
        if !show_auth && !show_tv_link && !show_sync && !show_topbar_name {
            return false;
        }
        settings_group_frame(ui, group, None, |ui| {
            if show_auth {
                any = true;
                if self.signed_in {
                    let name = self
                        .account_name
                        .as_deref()
                        .unwrap_or("Google Account")
                        .to_owned();
                    let own_cid = self.account_channel_id.clone();
                    settings_row(
                        ui,
                        &name,
                        Some("Signed in with Google. Home feed, subscriptions, playlists and likes come from this account."),
                        |ui| {
                            if let Some(cid) = own_cid {
                                if settings_pill_btn(ui, "View channel", Some(icon::USER)).clicked() {
                                    self.open_channel(cid, name.clone());
                                }
                            }
                            if settings_pill_btn(ui, "Sign out", Some(icon::LOG_OUT)).clicked() {
                                let _ = self.backend.tx.send(Request::SignOut);
                            }
                        },
                    );
                } else {
                    settings_row(
                        ui,
                        "Not signed in",
                        Some("Sign in with Google to access your Home feed, Subscriptions and synced history."),
                        |ui| {
                            if settings_pill_btn(ui, "Sign in", Some(icon::CIRCLE_USER)).clicked() {
                                self.start_sign_in();
                            }
                        },
                    );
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
                    settings_row(
                        ui,
                        "Linking TV Playback...",
                        Some("Approve the code at youtube.com/activate in your browser."),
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
        settings_group_frame(ui, group, None, |ui| {
            let mut count = 0usize;
            if m_quality {
                count += 1;
                settings_row(
                    ui,
                    "Preferred quality",
                    Some("Default resolution target when opening or auto-playing videos."),
                    |ui| {
                        egui::ComboBox::from_id_salt("settings_quality")
                            .selected_text(self.preferred_quality.label())
                            .show_ui(ui, |ui| {
                                for q in PreferredQuality::ALL {
                                    ui.selectable_value(&mut self.preferred_quality, q, q.label());
                                }
                            });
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
                    egui::ComboBox::from_id_salt("settings_quality_mode")
                        .width(210.0)
                        .selected_text(self.quality_mode.label())
                        .show_ui(ui, |ui| {
                            for m in crate::model::QualitySelectionMode::ALL {
                                ui.selectable_value(&mut self.quality_mode, m, m.label());
                            }
                        });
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
                        egui::ComboBox::from_id_salt("settings_hover_preview")
                            .selected_text(self.hover_preview_quality.label())
                            .show_ui(ui, |ui| {
                                for q in crate::model::HoverPreviewQuality::ALL {
                                    ui.selectable_value(
                                        &mut self.hover_preview_quality,
                                        q,
                                        q.label(),
                                    );
                                }
                            });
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
                        egui::ComboBox::from_id_salt("settings_shorts_feed_mode")
                            .width(190.0)
                            .selected_text(picked_mode.label())
                            .show_ui(ui, |ui| {
                                for m in ShortsFeedMode::ALL {
                                    ui.selectable_value(&mut picked_mode, m, m.label());
                                }
                            });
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
                        egui::ComboBox::from_id_salt("settings_potoken_mode")
                            .width(190.0)
                            .selected_text(self.po_token_mode.label())
                            .show_ui(ui, |ui| {
                                for mode in PoTokenMode::ALL {
                                    ui.selectable_value(
                                        &mut self.po_token_mode,
                                        mode,
                                        mode.label(),
                                    );
                                }
                            });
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
                let prev_dev = self.audio_device.clone();
                settings_row(
                    ui,
                    "Audio output device",
                    Some("Follows Windows default output automatically when set to System Default (Auto)."),
                    |ui| {
                        egui::ComboBox::from_id_salt("settings_audio_device")
                            .width(230.0)
                            .selected_text(current_label)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut self.audio_device,
                                    "auto".to_owned(),
                                    "System Default (Auto)",
                                );
                                for (name, desc) in &devices {
                                    if name == "auto" {
                                        continue;
                                    }
                                    ui.selectable_value(
                                        &mut self.audio_device,
                                        name.clone(),
                                        desc,
                                    );
                                }
                            });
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
                        egui::ComboBox::from_id_salt("settings_eq_preset")
                            .width(170.0)
                            .selected_text(self.eq_preset.label())
                            .show_ui(ui, |ui| {
                                for preset in crate::model::EqPreset::ALL {
                                    ui.selectable_value(
                                        &mut self.eq_preset,
                                        preset,
                                        preset.label(),
                                    );
                                }
                            });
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

        settings_group_frame(ui, group, None, |ui| {
            let mut count = 0usize;
            if m_mat {
                count += 1;
                let prev = self.window_material;
                settings_row(
                    ui,
                    "Window material",
                    Some("Windows 11 translucent backdrop style (Acrylic / Mica) applied live."),
                    |ui| {
                        egui::ComboBox::from_id_salt("settings_window_material")
                            .width(155.0)
                            .selected_text(self.window_material.label())
                            .show_ui(ui, |ui| {
                                for m in WindowMaterial::ALL {
                                    ui.selectable_value(&mut self.window_material, m, m.label());
                                }
                            });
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
                        egui::ComboBox::from_id_salt("settings_ambient_mode")
                            .width(155.0)
                            .selected_text(self.ambient_mode.label())
                            .show_ui(ui, |ui| {
                                for mode in AmbientMode::ALL {
                                    ui.selectable_value(&mut self.ambient_mode, mode, mode.label());
                                }
                            });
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
                        ui.label(
                            RichText::new(format!("{pct}%"))
                                .font(theme::medium(12.5))
                                .color(theme::TEXT_DIM),
                        );
                        if ui
                            .add(egui::Slider::new(&mut pct, 5..=70).show_value(false))
                            .changed()
                        {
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
                            egui::ComboBox::from_id_salt("settings_spectrum_theme")
                                .width(155.0)
                                .selected_text(self.audio_spectrum_theme.label())
                                .show_ui(ui, |ui| {
                                    for th in crate::model::SpectrumTheme::ALL {
                                        ui.selectable_value(
                                            &mut self.audio_spectrum_theme,
                                            th,
                                            th.label(),
                                        );
                                    }
                                });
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
                    ui.label(
                        RichText::new(format!("{} px", self.sub_font_size))
                            .font(theme::medium(12.5))
                            .color(theme::TEXT_DIM),
                    );
                    if ui
                        .add(egui::Slider::new(&mut self.sub_font_size, 24..=80).show_value(false))
                        .changed()
                    {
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
                    ui.label(
                        RichText::new(format!("{pct}%"))
                            .font(theme::medium(12.5))
                            .color(theme::TEXT_DIM),
                    );
                    if ui
                        .add(egui::Slider::new(&mut pct, 0..=100).show_value(false))
                        .changed()
                    {
                        self.sub_bg_opacity = pct as f32 / 100.0;
                        sub_changed = true;
                    }
                });
                settings_divider(ui);
                let prev_c1 = self.sub_color;
                settings_row(ui, "Primary caption color", None, |ui| {
                    egui::ComboBox::from_id_salt("settings_sub_color")
                        .width(140.0)
                        .selected_text(self.sub_color.label())
                        .show_ui(ui, |ui| {
                            for c in crate::model::SubtitleColorPreset::ALL {
                                ui.selectable_value(&mut self.sub_color, c, c.label());
                            }
                        });
                });
                if self.sub_color != prev_c1 {
                    sub_changed = true;
                }
                settings_divider(ui);
                settings_row(ui, "Secondary caption font size (dual subs)", None, |ui| {
                    ui.label(
                        RichText::new(format!("{} px", self.sec_sub_font_size))
                            .font(theme::medium(12.5))
                            .color(theme::TEXT_DIM),
                    );
                    if ui
                        .add(egui::Slider::new(&mut self.sec_sub_font_size, 20..=72).show_value(false))
                        .changed()
                    {
                        sub_changed = true;
                    }
                });
                settings_divider(ui);
                let prev_c2 = self.sec_sub_color;
                settings_row(ui, "Secondary caption color & backdrop", None, |ui| {
                    let mut sec_pct = (self.sec_sub_bg_opacity * 100.0).round() as u32;
                    if ui
                        .add(egui::Slider::new(&mut sec_pct, 0..=100).show_value(false))
                        .changed()
                    {
                        self.sec_sub_bg_opacity = sec_pct as f32 / 100.0;
                        sub_changed = true;
                    }
                    egui::ComboBox::from_id_salt("settings_sec_sub_color")
                        .width(130.0)
                        .selected_text(self.sec_sub_color.label())
                        .show_ui(ui, |ui| {
                            for c in crate::model::SubtitleColorPreset::ALL {
                                ui.selectable_value(&mut self.sec_sub_color, c, c.label());
                            }
                        });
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
        settings_group_frame(ui, group, None, |ui| {
            let mut count = 0usize;
            if m_dl {
                count += 1;
                let default_dir = ytdlp::default_downloads_dir(&self.backend.data_dir);
                let active_dir = self.effective_download_dir();
                ui.label(
                    RichText::new("Download folder")
                        .font(theme::medium(14.0))
                        .color(Color32::WHITE),
                );
                ui.label(
                    RichText::new("Leave empty to use the default app downloads directory.")
                        .font(theme::regular(12.0))
                        .color(theme::TEXT_DIM),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let edit_w = (ui.available_width() - 210.0).max(160.0);
                    ui.add_sized(
                        Vec2::new(edit_w, 30.0),
                        egui::TextEdit::singleline(&mut self.download_dir)
                            .hint_text(default_dir.display().to_string()),
                    );
                    if !self.download_dir.trim().is_empty() && ui.button("Reset").clicked() {
                        self.download_dir.clear();
                    }
                    if settings_pill_btn(ui, "Open folder", Some(icon::FOLDER_OPEN)).clicked() {
                        let _ = std::fs::create_dir_all(&active_dir);
                        #[cfg(windows)]
                        let _ = std::process::Command::new("explorer").arg(&active_dir).spawn();
                        #[cfg(target_os = "macos")]
                        let _ = std::process::Command::new("open").arg(&active_dir).spawn();
                        #[cfg(all(unix, not(target_os = "macos")))]
                        let _ = std::process::Command::new("xdg-open").arg(&active_dir).spawn();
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
                        egui::ComboBox::from_id_salt("settings_hwdec")
                            .width(260.0)
                            .selected_text(self.hwdec_mode.label())
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut self.hwdec_mode,
                                    HwdecMode::AutoCopy,
                                    HwdecMode::AutoCopy.label(),
                                );
                                ui.selectable_value(
                                    &mut self.hwdec_mode,
                                    HwdecMode::Software,
                                    HwdecMode::Software.label(),
                                );
                            });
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
                } else {
                    self.mpv_error
                        .as_deref()
                        .unwrap_or("libmpv-2.dll is not installed yet.")
                        .to_owned()
                };
                settings_row(ui, "libmpv Engine", Some(&status_desc), |ui| {
                    if mpv_ready {
                        ui.colored_label(Color32::from_rgb(110, 215, 135), "Ready");
                    } else if self.downloading_mpv {
                        ui.spinner();
                    } else if settings_pill_btn(ui, "Download libmpv-2.dll", Some(icon::DOWNLOAD))
                        .clicked()
                    {
                        self.downloading_mpv = true;
                        let _ = self.backend.tx.send(Request::DownloadLibmpv);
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
            "SponsorBlock auto-skip sponsor intro outro interaction",
        );
        let m_da = settings_match(
            words,
            group,
            "DeArrow clickbait titles thumbnails branding",
        );
        let m_ryd = settings_match(words, group, "Return YouTube Dislike counts RYD");
        if !m_sb && !m_da && !m_ryd {
            return false;
        }
        settings_group_frame(
            ui,
            group,
            Some("Optional privacy-friendly third-party enhancements."),
            |ui| {
                let mut count = 0usize;
                if m_sb {
                    count += 1;
                    settings_row(
                        ui,
                        "Auto-skip SponsorBlock segments",
                        Some("Skip sponsored segments, intros, outros, and reminders automatically."),
                        |ui| {
                            settings_toggle(ui, &mut self.sponsorblock_enabled, "sb_enabled");
                        },
                    );
                    if self.sponsorblock_enabled {
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                            for &cat in crate::model::SponsorCategory::ALL {
                                let mut on = self.sponsorblock_categories.contains(&cat);
                                if ui.checkbox(&mut on, cat.label()).changed() {
                                    if on {
                                        self.sponsorblock_categories.insert(cat);
                                    } else {
                                        self.sponsorblock_categories.remove(&cat);
                                    }
                                }
                            }
                        });
                    }
                }
                if m_da {
                    if count > 0 {
                        settings_divider(ui);
                    }
                    count += 1;
                    let mut changed = false;
                    settings_row(
                        ui,
                        "DeArrow",
                        Some("Replace clickbait video titles & thumbnails via crowd-sourced branding."),
                        |ui| {
                            changed = settings_toggle(ui, &mut self.dearrow_enabled, "dearrow");
                        },
                    );
                    if changed && self.dearrow_enabled {
                        if let Some(w) = &self.watch {
                            if !w.id.starts_with("local:") {
                                let _ = self.backend.tx.send(Request::LoadCommunityMeta {
                                    video_id: w.id.clone(),
                                    dearrow: true,
                                    ryd: false,
                                });
                            }
                        }
                    }
                }
                if m_ryd {
                    if count > 0 {
                        settings_divider(ui);
                    }
                    let mut changed = false;
                    settings_row(
                        ui,
                        "Return YouTube Dislike",
                        Some("Show estimated dislike counts beside the Dislike button."),
                        |ui| {
                            changed = settings_toggle(ui, &mut self.ryd_enabled, "ryd");
                        },
                    );
                    if changed {
                        if self.ryd_enabled {
                            if let Some(w) = &self.watch {
                                if !w.id.starts_with("local:") {
                                    let _ = self.backend.tx.send(Request::LoadCommunityMeta {
                                        video_id: w.id.clone(),
                                        dearrow: false,
                                        ryd: true,
                                    });
                                }
                            }
                        } else if let Some(w) = &mut self.watch {
                            w.dislikes_text = None;
                        }
                    }
                }
            },
        );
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
        settings_group_frame(
            ui,
            group,
            Some("Click any shortcut pill and press a key combination (Esc cancels)."),
            |ui| {
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if settings_pill_btn(ui, "Reset defaults", None).clicked() {
                            self.shortcuts = crate::model::ShortcutConfig::default();
                            self.rebinding_shortcut = None;
                            self.toast("Keyboard shortcuts reset to defaults");
                        }
                    });
                });
                ui.add_space(6.0);
                for (idx, slot) in slots.into_iter().enumerate() {
                    if idx > 0 {
                        settings_divider(ui);
                    }
                    let listening = self.rebinding_shortcut == Some(slot);
                    settings_row(ui, slot.label(), None, |ui| {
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
                        .min_size(Vec2::new(112.0, 28.0))
                        .fill(if listening {
                            theme::YT_BLUE
                        } else if theme::is_translucent() {
                            Color32::from_rgba_unmultiplied(255, 255, 255, 22)
                        } else {
                            theme::CHIP
                        })
                        .corner_radius(8);
                        if ui.add(btn).clicked() {
                            self.rebinding_shortcut = if listening { None } else { Some(slot) };
                        }
                    });
                }
            },
        );
        true
    }

    pub(super) fn draw_downloads_page(&mut self, ui: &mut egui::Ui) {
        let dir = self.effective_download_dir();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Downloads").font(theme::bold(20.0)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(format!("{}  Open folder", icon::FOLDER_OPEN))
                                .font(theme::medium(12.5)),
                        )
                        .fill(theme::CHIP)
                        .corner_radius(18),
                    )
                    .clicked()
                {
                    let _ = std::fs::create_dir_all(&dir);
                    #[cfg(windows)]
                    let _ = std::process::Command::new("explorer").arg(&dir).spawn();
                    #[cfg(target_os = "macos")]
                    let _ = std::process::Command::new("open").arg(&dir).spawn();
                    #[cfg(all(unix, not(target_os = "macos")))]
                    let _ = std::process::Command::new("xdg-open").arg(&dir).spawn();
                }
            });
        });
        ui.label(
            RichText::new(dir.display().to_string())
                .font(theme::regular(12.0))
                .color(theme::TEXT_DIM),
        );
        ui.add_space(12.0);

        if !self.active_downloads.is_empty() {
            ui.label(
                RichText::new(format!("Active Downloads ({})", self.active_downloads.len()))
                    .font(theme::semibold(15.0))
                    .color(Color32::WHITE),
            );
            ui.add_space(6.0);
            for dl in &self.active_downloads {
                let kind = if dl.audio_only { "M4A Audio" } else { "MP4 Video" };
                let ico = if dl.audio_only {
                    icon::HEADPHONES
                } else {
                    icon::DOWNLOAD
                };
                Frame::new()
                    .fill(theme::SURFACE)
                    .stroke(Stroke::new(1.0, theme::BORDER))
                    .corner_radius(10)
                    .inner_margin(Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            theme::draw_icon(ui, ico, 18.0, theme::YT_BLUE);
                            ui.add_space(6.0);
                            ui.vertical(|ui| {
                                ui.set_max_width((ui.available_width() - 95.0).max(140.0));
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&dl.title)
                                            .font(theme::medium(13.5))
                                            .color(Color32::WHITE),
                                    )
                                    .truncate(),
                                );
                                let mut meta = vec![kind.to_owned(), dl.status.clone()];
                                if !dl.speed.is_empty() {
                                    meta.push(dl.speed.clone());
                                }
                                if !dl.total_size.is_empty() {
                                    meta.push(dl.total_size.clone());
                                }
                                ui.label(
                                    RichText::new(meta.join(" · "))
                                        .font(theme::regular(11.5))
                                        .color(theme::TEXT_DIM),
                                );
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(format!("{:.0}%", dl.percent * 100.0))
                                        .font(theme::semibold(13.0))
                                        .color(theme::YT_BLUE),
                                );
                            });
                        });
                        ui.add_space(6.0);
                        let (bar_rect, _) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 5.0),
                            Sense::hover(),
                        );
                        ui.painter().rect_filled(bar_rect, 2.5, theme::CHIP);
                        let fill_w = (bar_rect.width() * dl.percent.clamp(0.02, 1.0)).max(6.0);
                        let fill_rect = Rect::from_min_size(
                            bar_rect.min,
                            Vec2::new(fill_w, bar_rect.height()),
                        );
                        ui.painter().rect_filled(fill_rect, 2.5, theme::YT_BLUE);
                    });
                ui.add_space(6.0);
            }
            ui.add_space(8.0);
        }

        let mut entries: Vec<(std::path::PathBuf, u64, std::time::SystemTime)> = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for ent in rd.flatten() {
                let p = ent.path();
                if !p.is_file() {
                    continue;
                }
                let ext = p
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if matches!(ext.as_str(), "mp4" | "m4a" | "webm" | "mkv" | "mp3" | "opus") {
                    if let Ok(meta) = ent.metadata() {
                        let mtime = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
                        entries.push((p, meta.len(), mtime));
                    }
                }
            }
        }
        entries.sort_by(|a, b| b.2.cmp(&a.2));

        if entries.is_empty() && self.active_downloads.is_empty() {
            Frame::new()
                .fill(theme::SURFACE)
                .stroke(Stroke::new(1.0, theme::BORDER))
                .corner_radius(12)
                .inner_margin(Margin::same(20))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| {
                        theme::draw_icon(ui, icon::DOWNLOAD, 30.0, theme::TEXT_DIM);
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("No offline downloads yet")
                                .font(theme::semibold(15.0))
                                .color(Color32::WHITE),
                        );
                        ui.label(
                            RichText::new("Download any video or audio to watch offline directly in yt-rust.")
                                .font(theme::regular(12.5))
                                .color(theme::TEXT_DIM),
                        );
                    });
                });
            return;
        }

        let mut play_path: Option<std::path::PathBuf> = None;
        let mut delete_path: Option<std::path::PathBuf> = None;
        ScrollArea::vertical().id_salt("downloads_scroll").show(ui, |ui| {
            for (path, size_bytes, _) in &entries {
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("Media");
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_ascii_uppercase();
                let mb = *size_bytes as f64 / (1024.0 * 1024.0);
                Frame::new()
                    .fill(theme::SURFACE)
                    .stroke(Stroke::new(1.0, theme::BORDER))
                    .corner_radius(10)
                    .inner_margin(Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let ico = if ext == "M4A" || ext == "MP3" || ext == "OPUS" {
                                icon::HEADPHONES
                            } else {
                                icon::PLAY
                            };
                            theme::draw_icon(ui, ico, 18.0, theme::YT_BLUE);
                            ui.add_space(6.0);
                            ui.vertical(|ui| {
                                ui.set_max_width((ui.available_width() - 165.0).max(120.0));
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(name)
                                            .font(theme::medium(13.5))
                                            .color(Color32::WHITE),
                                    )
                                    .truncate(),
                                );
                                ui.label(
                                    RichText::new(format!("{ext} · {mb:.1} MB"))
                                        .font(theme::regular(11.5))
                                        .color(theme::TEXT_DIM),
                                );
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(icon::TRASH_2.to_string())
                                                .font(theme::icon_font(14.0))
                                                .color(theme::TEXT_DIM),
                                        )
                                        .fill(theme::CHIP)
                                        .corner_radius(16),
                                    )
                                    .on_hover_text("Delete file")
                                    .clicked()
                                {
                                    delete_path = Some(path.clone());
                                }
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(format!("{}  Play", icon::PLAY))
                                                .font(theme::semibold(12.5))
                                                .color(Color32::from_rgb(15, 15, 15)),
                                        )
                                        .fill(Color32::from_rgb(241, 241, 241))
                                        .corner_radius(16),
                                    )
                                    .clicked()
                                {
                                    play_path = Some(path.clone());
                                }
                            });
                        });
                    });
                ui.add_space(6.0);
            }
        });

        if let Some(p) = play_path {
            self.open_local_file(&p);
        } else if let Some(p) = delete_path {
            match std::fs::remove_file(&p) {
                Ok(()) => self.toast("Deleted downloaded file"),
                Err(e) => self.last_error = Some(format!("Failed to delete file: {e}")),
            }
        }
    }

    pub(super) fn draw_playlists_library_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let filtered = filter_playlists_library(
            &self.guide_playlists,
            self.playlists_filter,
            &self.playlists_search,
            self.account_name.as_deref(),
        );
        let search_active = !self.playlists_search.trim().is_empty();

        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Playlists")
                    .font(theme::bold(22.0))
                    .color(Color32::WHITE),
            );
            ui.add_space(6.0);
            if !self.guide_playlists.is_empty() {
                let count_lbl = if search_active || self.playlists_filter != PlaylistsLibraryFilter::RecentlyAdded {
                    format!("({} of {})", filtered.len(), self.guide_playlists.len())
                } else {
                    format!("({})", self.guide_playlists.len())
                };
                ui.label(
                    RichText::new(count_lbl)
                        .font(theme::medium(14.0))
                        .color(theme::TEXT_DIM),
                );
            }
            if self.signed_in {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("+  New playlist")
                                    .font(theme::semibold(13.0))
                                    .color(Color32::from_rgb(15, 15, 15)),
                            )
                            .fill(Color32::from_rgb(241, 241, 241))
                            .corner_radius(18)
                            .min_size(Vec2::new(118.0, 32.0)),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        self.playlist_create_modal_open = true;
                        self.playlist_create_title.clear();
                        self.playlist_create_desc.clear();
                        self.playlist_create_privacy = PlaylistPrivacy::Private;
                    }
                });
            }
        });
        ui.add_space(10.0);

        // Filter/sort chips + Quick Library shortcuts + inline filter
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for f in PlaylistsLibraryFilter::ALL {
                let selected = self.playlists_filter == f;
                let (fill, text_col) = if selected {
                    (Color32::from_rgb(241, 241, 241), Color32::from_rgb(15, 15, 15))
                } else {
                    (theme::CHIP, theme::TEXT)
                };
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(f.label())
                                .font(theme::medium(12.8))
                                .color(text_col),
                        )
                        .fill(fill)
                        .corner_radius(CornerRadius::same(8)),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    self.playlists_filter = f;
                }
            }

            ui.add_space(6.0);
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(format!("{}  Watch Later", icon::LIBRARY))
                            .font(theme::medium(12.5)),
                    )
                    .fill(theme::CHIP)
                    .corner_radius(16),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                if self.signed_in {
                    self.open_playlist("VLWL".to_owned(), "Watch Later".to_owned());
                } else {
                    self.page = Page::Saved;
                }
            }
            if self.signed_in
                && ui
                    .add(
                        egui::Button::new(
                            RichText::new(format!("{}  Liked Videos", icon::HEART))
                                .font(theme::medium(12.5)),
                        )
                        .fill(theme::CHIP)
                        .corner_radius(16),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
            {
                self.open_playlist("VLLL".to_owned(), "Liked Videos".to_owned());
            }

            if self.signed_in && !self.guide_playlists.is_empty() {
                ui.add_space(6.0);
                ui.add_sized(
                    Vec2::new(200.0, 28.0),
                    egui::TextEdit::singleline(&mut self.playlists_search)
                        .hint_text("Filter playlists..."),
                );
                if search_active && icon_circle_button(ui, icon::X, 13.0, "Clear filter") {
                    self.playlists_search.clear();
                }
            }
        });
        ui.add_space(14.0);

        if !self.signed_in {
            ui.label(
                RichText::new("Sign in with Google to see your YouTube playlists.")
                    .font(theme::regular(13.5))
                    .color(theme::TEXT_DIM),
            );
            return;
        }
        if self.guide_playlists.is_empty() {
            ui.label(
                RichText::new("No playlists found yet. Click \"+ New playlist\" to create one.")
                    .font(theme::regular(13.5))
                    .color(theme::TEXT_DIM),
            );
            return;
        }
        if filtered.is_empty() {
            ui.label(
                RichText::new("No playlists match the current filter.")
                    .font(theme::regular(13.5))
                    .color(theme::TEXT_DIM),
            );
            return;
        }

        enum PlCardAction {
            Open(String, String),
            AddToQueue(String, String),
            Edit(PlaylistSummary),
            CopyLink(String),
            Delete(String, String),
        }

        let mut card_action: Option<PlCardAction> = None;
        let account_name = self.account_name.clone();
        ScrollArea::vertical()
            .id_salt("playlists_library_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let avail = (ui.available_width() - 8.0).max(200.0);
                let cols = ((avail / 270.0).floor() as usize).clamp(1, 5);
                let spacing = 16.0;
                let card_w = ((avail - spacing * (cols as f32 - 1.0)) / cols as f32).max(170.0);
                let thumb_h = card_w * 9.0 / 16.0;

                for row in filtered.chunks(cols) {
                    ui.horizontal_top(|ui| {
                        for (col_idx, pl) in row.iter().enumerate() {
                            let is_owned = is_playlist_owned(pl, account_name.as_deref());
                            let card_h = thumb_h + 74.0;
                            let (card_rect, card_resp) =
                                ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
                            let hovered =
                                card_resp.hovered() || ui.rect_contains_pointer(card_rect);
                            let hover_t = ui.ctx().animate_bool_with_time(
                                egui::Id::unique(("pl_card_hover", &pl.browse_id)),
                                hovered,
                                0.14,
                            );
                            if hovered {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            if hover_t > 0.01 {
                                ui.painter().rect_filled(
                                    card_rect.expand(5.0),
                                    13.0,
                                    Color32::from_rgba_unmultiplied(
                                        40,
                                        34,
                                        32,
                                        (210.0 * hover_t) as u8,
                                    ),
                                );
                            }

                            let mut menu_interacted = false;
                            let mut card_ui =
                                ui.new_child(egui::UiBuilder::new().max_rect(card_rect));
                            let cclip = card_ui.clip_rect().intersect(card_rect);
                            card_ui.set_clip_rect(cclip);
                            card_ui.vertical(|ui| {
                                ui.add_space(4.0);
                                let (trect, _) = ui.allocate_exact_size(
                                    Vec2::new(card_w, thumb_h - 4.0),
                                    Sense::hover(),
                                );
                                // Subtle stacked-deck accent bar above playlist card
                                let stack_bar = Rect::from_min_max(
                                    pos2(trect.left() + 10.0, trect.top() - 4.0),
                                    pos2(trect.right() - 10.0, trect.top()),
                                );
                                ui.painter().rect_filled(
                                    stack_bar,
                                    3.0,
                                    Color32::from_rgb(56, 56, 62),
                                );
                                if let Some(u) = &pl.thumbnail_url {
                                    theme::paint_image_rounded(ui, u, trect, 12);
                                } else {
                                    ui.painter().rect_filled(
                                        trect,
                                        12.0,
                                        Color32::from_rgb(32, 32, 38),
                                    );
                                    theme::draw_icon_centered(
                                        ui.painter(),
                                        trect.center(),
                                        icon::LIST_MUSIC,
                                        30.0,
                                        theme::TEXT_DIM,
                                    );
                                }
                                let badge_label = if !pl.video_count_text.is_empty() {
                                    pl.video_count_text.as_str()
                                } else {
                                    "Playlist"
                                };
                                let galley = ui.painter().layout_no_wrap(
                                    badge_label.to_owned(),
                                    theme::medium(11.0),
                                    Color32::WHITE,
                                );
                                let badge_w = (galley.size().x + 30.0).max(70.0);
                                let badge_sz = egui::vec2(badge_w, 22.0);
                                let badge = Rect::from_min_size(
                                    trect.max - badge_sz - egui::vec2(7.0, 7.0),
                                    badge_sz,
                                );
                                ui.painter().rect_filled(
                                    badge,
                                    5.0,
                                    Color32::from_black_alpha(208),
                                );
                                theme::draw_icon_centered(
                                    ui.painter(),
                                    pos2(badge.left() + 13.0, badge.center().y),
                                    icon::LIST_MUSIC,
                                    11.0,
                                    Color32::WHITE,
                                );
                                ui.painter().galley(
                                    pos2(
                                        badge.left() + 23.0,
                                        badge.center().y - galley.size().y * 0.5,
                                    ),
                                    galley,
                                    Color32::WHITE,
                                );

                                ui.add_space(8.0);
                                ui.horizontal_top(|ui| {
                                    let text_w = (card_w - 30.0).max(100.0);
                                    ui.vertical(|ui| {
                                        ui.set_max_width(text_w);
                                        ui.spacing_mut().item_spacing.y = 2.0;
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&pl.title)
                                                    .font(theme::semibold(13.8))
                                                    .color(Color32::WHITE),
                                            )
                                            .truncate(),
                                        );

                                        let mut meta_parts: Vec<String> = Vec::new();
                                        if let Some(priv_val) = pl.privacy {
                                            meta_parts.push(priv_val.label().to_owned());
                                        } else if !is_owned && !pl.owner_name.is_empty() {
                                            meta_parts.push(pl.owner_name.clone());
                                        }
                                        if !pl.video_count_text.is_empty() {
                                            meta_parts.push(pl.video_count_text.clone());
                                        } else if !pl.subtitle.is_empty() {
                                            meta_parts.push(pl.subtitle.clone());
                                        }
                                        if !pl.updated_text.is_empty() {
                                            meta_parts.push(pl.updated_text.clone());
                                        }
                                        if !meta_parts.is_empty() {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(meta_parts.join(" · "))
                                                        .font(theme::regular(11.8))
                                                        .color(theme::TEXT_DIM),
                                                )
                                                .truncate(),
                                            );
                                        }
                                        ui.label(
                                            RichText::new("View full playlist")
                                                .font(theme::medium(11.5))
                                                .color(theme::TEXT_FAINT),
                                        );
                                    });

                                    ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                                        ui.push_id(("pl_card_menu", &pl.browse_id), |ui| {
                                            let (mrect, mresp) = ui.allocate_exact_size(
                                                Vec2::splat(26.0),
                                                Sense::click(),
                                            );
                                            let mhov = ui.ctx().animate_bool_with_time(
                                                mresp.id,
                                                mresp.hovered(),
                                                0.12,
                                            );
                                            if mresp.hovered() {
                                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                            }
                                            if mhov > 0.01 {
                                                ui.painter().circle_filled(
                                                    mrect.center(),
                                                    13.0,
                                                    Color32::from_white_alpha((26.0 * mhov) as u8),
                                                );
                                            }
                                            let icon_col = theme::lerp_color(
                                                theme::TEXT_FAINT,
                                                Color32::WHITE,
                                                hover_t.max(mhov).clamp(0.0, 1.0),
                                            );
                                            theme::draw_icon_centered(
                                                ui.painter(),
                                                mrect.center(),
                                                icon::ELLIPSIS_VERTICAL,
                                                14.5,
                                                icon_col,
                                            );
                                            egui::Popup::menu(&mresp).show(|ui| {
                                                ui.set_width(224.0);
                                                ui.spacing_mut().item_spacing.y = 2.0;
                                                if super::cards::draw_menu_action_row(
                                                    ui,
                                                    icon::LIST_PLUS,
                                                    "Add to queue",
                                                    false,
                                                ) {
                                                    card_action = Some(PlCardAction::AddToQueue(
                                                        pl.browse_id.clone(),
                                                        pl.title.clone(),
                                                    ));
                                                    ui.close();
                                                }
                                                if is_owned
                                                    && super::cards::draw_menu_action_row(
                                                        ui,
                                                        icon::SETTINGS,
                                                        "Edit",
                                                        false,
                                                    )
                                                {
                                                    card_action =
                                                        Some(PlCardAction::Edit((*pl).clone()));
                                                    ui.close();
                                                }
                                                if super::cards::draw_menu_action_row(
                                                    ui,
                                                    icon::COPY,
                                                    "Copy link",
                                                    false,
                                                ) {
                                                    card_action = Some(PlCardAction::CopyLink(
                                                        pl.browse_id.clone(),
                                                    ));
                                                    ui.close();
                                                }
                                                if is_owned {
                                                    super::cards::draw_menu_divider(ui);
                                                    if super::cards::draw_menu_action_row(
                                                        ui,
                                                        icon::TRASH_2,
                                                        "Delete playlist",
                                                        true,
                                                    ) {
                                                        card_action = Some(PlCardAction::Delete(
                                                            pl.browse_id.clone(),
                                                            pl.title.clone(),
                                                        ));
                                                        ui.close();
                                                    }
                                                }
                                            });
                                            if mresp.hovered() || mresp.clicked() {
                                                menu_interacted = true;
                                            }
                                        });
                                    });
                                });
                            });

                            card_resp.context_menu(|ui| {
                                ui.set_width(224.0);
                                ui.spacing_mut().item_spacing.y = 2.0;
                                if super::cards::draw_menu_action_row(
                                    ui,
                                    icon::LIST_PLUS,
                                    "Add to queue",
                                    false,
                                ) {
                                    card_action = Some(PlCardAction::AddToQueue(
                                        pl.browse_id.clone(),
                                        pl.title.clone(),
                                    ));
                                    ui.close();
                                }
                                if is_owned
                                    && super::cards::draw_menu_action_row(
                                        ui,
                                        icon::SETTINGS,
                                        "Edit",
                                        false,
                                    )
                                {
                                    card_action = Some(PlCardAction::Edit((*pl).clone()));
                                    ui.close();
                                }
                                if super::cards::draw_menu_action_row(
                                    ui,
                                    icon::COPY,
                                    "Copy link",
                                    false,
                                ) {
                                    card_action =
                                        Some(PlCardAction::CopyLink(pl.browse_id.clone()));
                                    ui.close();
                                }
                                if is_owned {
                                    super::cards::draw_menu_divider(ui);
                                    if super::cards::draw_menu_action_row(
                                        ui,
                                        icon::TRASH_2,
                                        "Delete playlist",
                                        true,
                                    ) {
                                        card_action = Some(PlCardAction::Delete(
                                            pl.browse_id.clone(),
                                            pl.title.clone(),
                                        ));
                                        ui.close();
                                    }
                                }
                            });

                            if card_resp.clicked() && !menu_interacted && card_action.is_none() {
                                card_action = Some(PlCardAction::Open(
                                    pl.browse_id.clone(),
                                    pl.title.clone(),
                                ));
                            }
                            if col_idx + 1 < row.len() {
                                ui.add_space(spacing);
                            }
                        }
                    });
                    ui.add_space(16.0);
                }
            });

        if let Some(act) = card_action {
            match act {
                PlCardAction::Open(bid, title) => self.open_playlist(bid, title),
                PlCardAction::AddToQueue(bid, title) => {
                    self.toast(format!("Loading \"{title}\" into Queue..."));
                    let _ = self.backend.tx.send(Request::AddPlaylistToQueue {
                        browse_id: bid,
                        title,
                    });
                }
                PlCardAction::Edit(pl) => {
                    self.playlist_edit_modal = Some((
                        pl.browse_id,
                        pl.title,
                        String::new(),
                        pl.privacy.unwrap_or(PlaylistPrivacy::Private),
                    ));
                }
                PlCardAction::CopyLink(bid) => {
                    let pid = bid.strip_prefix("VL").unwrap_or(&bid);
                    ctx.copy_text(format!("https://www.youtube.com/playlist?list={pid}"));
                    self.toast("Copied playlist link");
                }
                PlCardAction::Delete(bid, title) => {
                    self.playlist_delete_confirm = Some((bid, title));
                }
            }
        }
    }

    pub(super) fn draw_playlist_crud_modals(&mut self, ctx: &egui::Context) {
        if self.playlist_create_modal_open {
            let mut open = true;
            let mut close_now = false;
            egui::Window::new("New playlist")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .fixed_size(Vec2::new(380.0, 260.0))
                .frame(
                    Frame::new()
                        .fill(theme::SURFACE)
                        .stroke(Stroke::new(1.0, theme::BORDER))
                        .corner_radius(14)
                        .inner_margin(Margin::same(16)),
                )
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new("Title")
                            .font(theme::medium(12.5))
                            .color(theme::TEXT_DIM),
                    );
                    ui.add_space(4.0);
                    let title_resp = ui.add_sized(
                        Vec2::new(ui.available_width(), 30.0),
                        egui::TextEdit::singleline(&mut self.playlist_create_title)
                            .hint_text("Choose a title"),
                    );
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new("Description (optional)")
                            .font(theme::medium(12.5))
                            .color(theme::TEXT_DIM),
                    );
                    ui.add_space(4.0);
                    ui.add(
                        egui::TextEdit::multiline(&mut self.playlist_create_desc)
                            .desired_rows(2)
                            .desired_width(ui.available_width())
                            .hint_text("Describe your playlist..."),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Visibility:")
                                .font(theme::medium(12.5))
                                .color(theme::TEXT_DIM),
                        );
                        for vis in PlaylistPrivacy::ALL {
                            let selected = self.playlist_create_privacy == vis;
                            if ui
                                .selectable_label(
                                    selected,
                                    RichText::new(vis.label())
                                        .font(theme::semibold(12.0))
                                        .color(if selected {
                                            theme::YT_BLUE
                                        } else {
                                            theme::TEXT_DIM
                                        }),
                                )
                                .clicked()
                            {
                                self.playlist_create_privacy = vis;
                            }
                        }
                    });
                    ui.add_space(14.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let submit = ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Create")
                                        .font(theme::semibold(13.0))
                                        .color(Color32::from_rgb(15, 15, 15)),
                                )
                                .fill(theme::YT_BLUE)
                                .corner_radius(16)
                                .min_size(Vec2::new(82.0, 32.0)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                            || (title_resp.lost_focus()
                                && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                        if submit {
                            let title = self.playlist_create_title.trim().to_owned();
                            if title.is_empty() {
                                self.toast("Playlist title cannot be empty");
                            } else {
                                let desc = (!self.playlist_create_desc.trim().is_empty())
                                    .then(|| self.playlist_create_desc.trim().to_owned());
                                let _ = self.backend.tx.send(Request::CreatePlaylist {
                                    title,
                                    description: desc,
                                    privacy: self.playlist_create_privacy,
                                    video_ids: Vec::new(),
                                });
                                close_now = true;
                            }
                        }
                        if settings_pill_btn(ui, "Cancel", None).clicked() {
                            close_now = true;
                        }
                    });
                });
            if !open || close_now {
                self.playlist_create_modal_open = false;
            }
        }

        if let Some((bid, mut title, mut desc, mut privacy)) = self.playlist_edit_modal.clone() {
            let mut open = true;
            let mut close_now = false;
            let mut save_now = false;
            egui::Window::new("Edit playlist")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .fixed_size(Vec2::new(380.0, 260.0))
                .frame(
                    Frame::new()
                        .fill(theme::SURFACE)
                        .stroke(Stroke::new(1.0, theme::BORDER))
                        .corner_radius(14)
                        .inner_margin(Margin::same(16)),
                )
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new("Title")
                            .font(theme::medium(12.5))
                            .color(theme::TEXT_DIM),
                    );
                    ui.add_space(4.0);
                    let title_resp = ui.add_sized(
                        Vec2::new(ui.available_width(), 30.0),
                        egui::TextEdit::singleline(&mut title).hint_text("Playlist title"),
                    );
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new("Description (optional)")
                            .font(theme::medium(12.5))
                            .color(theme::TEXT_DIM),
                    );
                    ui.add_space(4.0);
                    ui.add(
                        egui::TextEdit::multiline(&mut desc)
                            .desired_rows(2)
                            .desired_width(ui.available_width())
                            .hint_text("Leave blank to keep unchanged..."),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Visibility:")
                                .font(theme::medium(12.5))
                                .color(theme::TEXT_DIM),
                        );
                        for vis in PlaylistPrivacy::ALL {
                            let selected = privacy == vis;
                            if ui
                                .selectable_label(
                                    selected,
                                    RichText::new(vis.label())
                                        .font(theme::semibold(12.0))
                                        .color(if selected {
                                            theme::YT_BLUE
                                        } else {
                                            theme::TEXT_DIM
                                        }),
                                )
                                .clicked()
                            {
                                privacy = vis;
                            }
                        }
                    });
                    ui.add_space(14.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let submit = ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Save")
                                        .font(theme::semibold(13.0))
                                        .color(Color32::from_rgb(15, 15, 15)),
                                )
                                .fill(theme::YT_BLUE)
                                .corner_radius(16)
                                .min_size(Vec2::new(78.0, 32.0)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                            || (title_resp.lost_focus()
                                && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                        if submit {
                            save_now = true;
                        }
                        if settings_pill_btn(ui, "Cancel", None).clicked() {
                            close_now = true;
                        }
                    });
                });
            if save_now {
                let clean_title = title.trim().to_owned();
                if clean_title.is_empty() {
                    self.toast("Playlist title cannot be empty");
                    self.playlist_edit_modal = Some((bid, title, desc, privacy));
                } else {
                    let clean_desc = (!desc.trim().is_empty()).then(|| desc.trim().to_owned());
                    let _ = self.backend.tx.send(Request::UpdatePlaylistMeta {
                        playlist_id: bid,
                        title: Some(clean_title),
                        description: clean_desc,
                        privacy: Some(privacy),
                    });
                    self.playlist_edit_modal = None;
                }
            } else if !open || close_now {
                self.playlist_edit_modal = None;
            } else {
                self.playlist_edit_modal = Some((bid, title, desc, privacy));
            }
        }

        if let Some((bid, title)) = self.playlist_delete_confirm.clone() {
            let mut open = true;
            let mut close_now = false;
            let mut confirm_delete = false;
            egui::Window::new("Delete playlist")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .fixed_size(Vec2::new(360.0, 140.0))
                .frame(
                    Frame::new()
                        .fill(theme::SURFACE)
                        .stroke(Stroke::new(1.0, theme::BORDER))
                        .corner_radius(14)
                        .inner_margin(Margin::same(16)),
                )
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new(format!(
                            "Are you sure you want to permanently delete \"{title}\"?"
                        ))
                        .font(theme::regular(13.5))
                        .color(theme::TEXT),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Deleting playlists is a permanent action and cannot be undone.")
                            .font(theme::regular(12.0))
                            .color(theme::TEXT_DIM),
                    );
                    ui.add_space(14.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Delete")
                                        .font(theme::semibold(13.0))
                                        .color(Color32::WHITE),
                                )
                                .fill(Color32::from_rgb(204, 38, 48))
                                .corner_radius(16)
                                .min_size(Vec2::new(82.0, 32.0)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            confirm_delete = true;
                        }
                        if settings_pill_btn(ui, "Cancel", None).clicked() {
                            close_now = true;
                        }
                    });
                });
            if confirm_delete {
                let _ = self.backend.tx.send(Request::DeletePlaylist {
                    playlist_id: bid,
                    title,
                });
                self.playlist_delete_confirm = None;
            } else if !open || close_now {
                self.playlist_delete_confirm = None;
            }
        }
    }

    pub(super) fn draw_playlist_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let heading = self.active_playlist_title.clone();
        let browse_id = self.active_playlist_id.clone().unwrap_or_default();
        let items = self.playlist_items.clone();
        let loading = self.playlist_loading;
        let cont = self.playlist_continuation.clone();
        let editable = self.playlist_is_editable && self.signed_in;
        let can_delete = editable && browse_id != "VLWL" && browse_id != "VLLL" && !browse_id.is_empty();
        let filter_active = !self.playlist_search_query.trim().is_empty();
        let sorted_indices = sort_playlist_indices(&items, self.playlist_sort);
        let visible_pairs: Vec<(usize, VideoItem)> = sorted_indices
            .into_iter()
            .filter_map(|orig_idx| {
                let it = &items[orig_idx];
                if !filter_active || video_matches_query(it, &self.playlist_search_query) {
                    Some((orig_idx, it.clone()))
                } else {
                    None
                }
            })
            .collect();
        let visible_items: Vec<VideoItem> = visible_pairs.iter().map(|(_, v)| v.clone()).collect();
        let has_videos = visible_items.iter().any(|it| it.playlist_browse_id.is_none());
        let can_reorder = editable && self.playlist_sort == PlaylistSortMode::Manual && !filter_active;

        let cover_url = self
            .active_playlist_cover_url
            .clone()
            .or_else(|| items.first().map(|it| it.thumbnail_url.clone()));
        let owner_label = if !self.active_playlist_owner.is_empty() {
            self.active_playlist_owner.clone()
        } else if editable {
            self.account_name.clone().unwrap_or_default()
        } else {
            String::new()
        };
        let owner_cid = self.active_playlist_owner_id.clone();
        let pl_cont = if filter_active || self.playlist_sort != PlaylistSortMode::Manual {
            None
        } else {
            self.active_playlist_id.clone().zip(cont.clone())
        };

        enum PlaylistRowAction {
            Open(VideoItem),
            OpenInSecondTab(VideoItem),
            OpenChannel { channel_id: String, name: String },
            PlayNext(VideoItem),
            AddQueue(VideoItem),
            ToggleWatchLater(VideoItem),
            OpenPlaylistPicker(VideoItem),
            Download { item: VideoItem, audio_only: bool },
            CopyUrl(String),
            MoveItem(usize, usize),
            Remove(VideoItem),
            LoadMore,
        }

        let mut row_action: Option<PlaylistRowAction> = None;
        let mut hero_open_owner: Option<(String, String)> = None;
        let mut hero_play_all: Option<bool> = None;
        let mut hero_copy_link = false;
        let mut hero_add_all_queue = false;
        let mut hero_download_batch: Option<bool> = None;
        let mut hero_delete_clicked = false;

        let wide_layout = ui.available_width() >= 820.0;
        let hero_w = if wide_layout { 326.0 } else { ui.available_width().min(540.0) };
        let ambient_tint = playlist_ambient_tint(&browse_id, &heading);

        let mut draw_hero = |app: &mut Self, ui: &mut egui::Ui| {
            let hero_frame = Frame::new()
                .fill(Color32::from_rgb(22, 22, 26))
                .stroke(Stroke::new(1.0, Color32::from_white_alpha(20)))
                .corner_radius(16)
                .inner_margin(Margin::same(18));
            let mut prep = hero_frame.begin(ui);
            let inner_ui = &mut prep.content_ui;
            inner_ui.set_width((hero_w - 36.0).max(200.0));

            let top_tint_rect = Rect::from_min_size(
                inner_ui.min_rect().min - egui::vec2(18.0, 18.0),
                Vec2::new(hero_w, 240.0),
            );
            // Soft layered vertical gradient glow inside the hero card
            let steps = 10;
            for s in 0..steps {
                let frac = 1.0 - (s as f32 / steps as f32);
                let band_h = top_tint_rect.height() / steps as f32;
                let y0 = top_tint_rect.top() + s as f32 * band_h;
                let band = Rect::from_min_max(
                    pos2(top_tint_rect.left() + 1.0, y0),
                    pos2(top_tint_rect.right() - 1.0, y0 + band_h + 0.5),
                );
                let alpha = (68.0 * frac * frac).round() as u8;
                let corner = if s == 0 { 15.0 } else { 0.0 };
                inner_ui.painter().rect_filled(
                    band,
                    corner,
                    Color32::from_rgba_unmultiplied(
                        ambient_tint.r(),
                        ambient_tint.g(),
                        ambient_tint.b(),
                        alpha,
                    ),
                );
            }

            // Cover thumbnail (16:9)
            let thumb_w = (hero_w - 36.0).max(180.0);
            let thumb_h = (thumb_w * 9.0 / 16.0).round();
            let (trect, tresp) =
                inner_ui.allocate_exact_size(Vec2::new(thumb_w, thumb_h), Sense::click());
            if let Some(url) = &cover_url {
                theme::paint_image_rounded(&inner_ui, url, trect, 12);
            } else {
                inner_ui.painter().rect_filled(
                    trect,
                    12.0,
                    Color32::from_rgb(34, 34, 42),
                );
                theme::draw_icon_centered(
                    inner_ui.painter(),
                    trect.center(),
                    icon::LIST_MUSIC,
                    36.0,
                    theme::TEXT_DIM,
                );
            }
            if has_videos {
                let hov = tresp.hovered();
                if hov {
                    inner_ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    inner_ui.painter().rect_filled(
                        trect,
                        12.0,
                        Color32::from_black_alpha(135),
                    );
                    inner_ui.painter().text(
                        trect.center(),
                        egui::Align2::CENTER_CENTER,
                        format!("{}  Play all", icon::PLAY),
                        theme::semibold(14.0),
                        Color32::WHITE,
                    );
                }
                if tresp.clicked() {
                    hero_play_all = Some(false);
                }
            }

            inner_ui.add_space(14.0);
            inner_ui.add(
                egui::Label::new(
                    RichText::new(&heading)
                        .font(theme::bold(20.0))
                        .color(Color32::WHITE),
                )
                .wrap(),
            );
            inner_ui.add_space(6.0);

            if !owner_label.is_empty() {
                let owner_resp = inner_ui.add(
                    egui::Label::new(
                        RichText::new(&owner_label)
                            .font(theme::semibold(13.0))
                            .color(theme::TEXT),
                    )
                    .truncate()
                    .sense(Sense::click()),
                );
                if owner_cid.is_some() && owner_resp.hovered() {
                    inner_ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if owner_resp.clicked() {
                    if let Some(cid) = owner_cid.clone() {
                        hero_open_owner = Some((cid, owner_label.clone()));
                    }
                }
                inner_ui.add_space(4.0);
            }

            // Metadata line (Privacy · video count · views · updated)
            let mut meta_parts: Vec<String> = Vec::new();
            if let Some(priv_val) = app.active_playlist_privacy {
                meta_parts.push(priv_val.label().to_owned());
            }
            if !items.is_empty() {
                meta_parts.push(format!(
                    "{} video{}",
                    items.len(),
                    if items.len() == 1 { "" } else { "s" }
                ));
            }
            if !app.active_playlist_views.is_empty() {
                meta_parts.push(app.active_playlist_views.clone());
            }
            if !app.active_playlist_updated.is_empty() {
                meta_parts.push(app.active_playlist_updated.clone());
            }
            if !meta_parts.is_empty() {
                inner_ui.add(
                    egui::Label::new(
                        RichText::new(meta_parts.join(" · "))
                            .font(theme::regular(12.2))
                            .color(theme::TEXT_DIM),
                    )
                    .wrap(),
                );
            }

            if !app.active_playlist_description.is_empty() && !app.playlist_meta_edit_open {
                inner_ui.add_space(6.0);
                inner_ui.add(
                    egui::Label::new(
                        RichText::new(&app.active_playlist_description)
                            .font(theme::regular(12.2))
                            .color(theme::TEXT_DIM),
                    )
                    .wrap(),
                );
            }

            inner_ui.add_space(14.0);

            // Primary rounded Play All + Shuffle pills
            if has_videos {
                let half_w = ((thumb_w - 8.0) * 0.5).max(96.0);
                inner_ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(format!("{}  Play all", icon::PLAY))
                                    .font(theme::semibold(13.0))
                                    .color(Color32::from_rgb(15, 15, 15)),
                            )
                            .fill(Color32::from_rgb(241, 241, 241))
                            .corner_radius(18)
                            .min_size(Vec2::new(half_w, 36.0)),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        hero_play_all = Some(false);
                    }

                    let (sh_rect, sh_resp) =
                        ui.allocate_exact_size(Vec2::new(half_w, 36.0), Sense::click());
                    if sh_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    ui.painter().rect_filled(
                        sh_rect,
                        18.0,
                        if sh_resp.hovered() {
                            Color32::from_white_alpha(44)
                        } else {
                            Color32::from_white_alpha(26)
                        },
                    );
                    let sh_galley = ui.painter().layout_no_wrap(
                        "Shuffle".to_owned(),
                        theme::semibold(13.0),
                        Color32::WHITE,
                    );
                    let total_w = 16.0 + 7.0 + sh_galley.size().x;
                    let sx = sh_rect.center().x - total_w * 0.5;
                    theme::draw_shuffle_icon(
                        ui.painter(),
                        pos2(sx + 8.0, sh_rect.center().y),
                        14.0,
                        Color32::WHITE,
                    );
                    ui.painter().galley(
                        pos2(sx + 23.0, sh_rect.center().y - sh_galley.size().y * 0.5),
                        sh_galley,
                        Color32::WHITE,
                    );
                    if sh_resp.clicked() {
                        hero_play_all = Some(true);
                    }
                });
                inner_ui.add_space(10.0);
            }

            // Secondary rounded action buttons: Edit, Share, Download, ⋮ More/Delete
            inner_ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.spacing_mut().button_padding = Vec2::new(9.0, 4.0);
                if editable {
                    let active = app.playlist_meta_edit_open;
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(format!(
                                    "{} {}",
                                    icon::SETTINGS,
                                    if active { "Close" } else { "Edit" }
                                ))
                                .font(theme::medium(12.0))
                                .color(if active { theme::YT_BLUE } else { Color32::WHITE }),
                            )
                            .fill(if active {
                                theme::YT_BLUE.gamma_multiply(0.22)
                            } else {
                                Color32::from_white_alpha(22)
                            })
                            .corner_radius(16)
                            .min_size(Vec2::new(0.0, 32.0)),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text("Edit title, description & visibility")
                        .clicked()
                    {
                        app.playlist_meta_edit_open = !app.playlist_meta_edit_open;
                        if app.playlist_meta_edit_open {
                            app.playlist_edit_title = app.active_playlist_title.clone();
                            app.playlist_edit_desc = app.active_playlist_description.clone();
                            app.playlist_edit_privacy =
                                app.active_playlist_privacy.unwrap_or(PlaylistPrivacy::Private);
                        }
                    }
                }

                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(format!("{} Share", icon::LINK))
                                .font(theme::medium(12.0))
                                .color(Color32::WHITE),
                        )
                        .fill(Color32::from_white_alpha(22))
                        .corner_radius(16)
                        .min_size(Vec2::new(0.0, 32.0)),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text("Copy playlist link")
                    .clicked()
                {
                    hero_copy_link = true;
                }

                if has_videos {
                    let dl_resp = ui
                        .add(
                            egui::Button::new(
                                RichText::new(format!("{} Download", icon::DOWNLOAD))
                                    .font(theme::medium(12.0))
                                    .color(Color32::WHITE),
                            )
                            .fill(Color32::from_white_alpha(22))
                            .corner_radius(16)
                            .min_size(Vec2::new(0.0, 32.0)),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand);
                    egui::Popup::menu(&dl_resp).show(|ui| {
                        ui.set_width(224.0);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        if super::cards::draw_menu_action_row(
                            ui,
                            icon::DOWNLOAD,
                            "Download loaded (MP4)",
                            false,
                        ) {
                            hero_download_batch = Some(false);
                            ui.close();
                        }
                        if super::cards::draw_menu_action_row(
                            ui,
                            icon::HEADPHONES,
                            "Download loaded (Audio)",
                            false,
                        ) {
                            hero_download_batch = Some(true);
                            ui.close();
                        }
                    });
                }

                let (mrect, mresp) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
                if mresp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                ui.painter().circle_filled(
                    mrect.center(),
                    16.0,
                    if mresp.hovered() {
                        Color32::from_white_alpha(38)
                    } else {
                        Color32::from_white_alpha(22)
                    },
                );
                theme::draw_icon_centered(
                    ui.painter(),
                    mrect.center(),
                    icon::ELLIPSIS_VERTICAL,
                    15.0,
                    Color32::WHITE,
                );
                egui::Popup::menu(&mresp).show(|ui| {
                    ui.set_width(224.0);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    if has_videos
                        && super::cards::draw_menu_action_row(
                            ui,
                            icon::LIST_PLUS,
                            "Add all to queue",
                            false,
                        )
                    {
                        hero_add_all_queue = true;
                        ui.close();
                    }
                    if super::cards::draw_menu_action_row(ui, icon::COPY, "Copy link", false) {
                        hero_copy_link = true;
                        ui.close();
                    }
                    if can_delete {
                        super::cards::draw_menu_divider(ui);
                        if super::cards::draw_menu_action_row(
                            ui,
                            icon::TRASH_2,
                            "Delete playlist",
                            true,
                        ) {
                            hero_delete_clicked = true;
                            ui.close();
                        }
                    }
                });
            });

            // Inline editor inside hero card
            if editable && app.playlist_meta_edit_open {
                inner_ui.add_space(12.0);
                inner_ui.separator();
                inner_ui.add_space(8.0);
                inner_ui.label(
                    RichText::new("Title")
                        .font(theme::medium(12.0))
                        .color(theme::TEXT_DIM),
                );
                inner_ui.add_space(3.0);
                inner_ui.add_sized(
                    Vec2::new(thumb_w, 28.0),
                    egui::TextEdit::singleline(&mut app.playlist_edit_title)
                        .hint_text("Playlist title"),
                );
                inner_ui.add_space(6.0);
                inner_ui.label(
                    RichText::new("Description")
                        .font(theme::medium(12.0))
                        .color(theme::TEXT_DIM),
                );
                inner_ui.add_space(3.0);
                inner_ui.add(
                    egui::TextEdit::multiline(&mut app.playlist_edit_desc)
                        .desired_rows(2)
                        .desired_width(thumb_w)
                        .hint_text("Add a description..."),
                );
                inner_ui.add_space(6.0);
                inner_ui.horizontal(|ui| {
                    for vis in PlaylistPrivacy::ALL {
                        let selected = app.playlist_edit_privacy == vis;
                        if ui
                            .selectable_label(
                                selected,
                                RichText::new(vis.label())
                                    .font(theme::semibold(11.8))
                                    .color(if selected {
                                        theme::YT_BLUE
                                    } else {
                                        theme::TEXT_DIM
                                    }),
                            )
                            .clicked()
                        {
                            app.playlist_edit_privacy = vis;
                        }
                    }
                });
                inner_ui.add_space(8.0);
                inner_ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(format!("{}  Save", icon::CHECK))
                                    .font(theme::semibold(12.5))
                                    .color(Color32::from_rgb(15, 15, 15)),
                            )
                            .fill(theme::YT_BLUE)
                            .corner_radius(16),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        let new_title = app.playlist_edit_title.trim().to_owned();
                        if !new_title.is_empty() {
                            if let Some(bid) = app.active_playlist_id.clone() {
                                let _ = app.backend.tx.send(Request::UpdatePlaylistMeta {
                                    playlist_id: bid,
                                    title: (new_title != app.active_playlist_title)
                                        .then_some(new_title),
                                    description: (app.playlist_edit_desc
                                        != app.active_playlist_description)
                                        .then(|| app.playlist_edit_desc.clone()),
                                    privacy: (Some(app.playlist_edit_privacy)
                                        != app.active_playlist_privacy)
                                        .then_some(app.playlist_edit_privacy),
                                });
                                app.playlist_meta_edit_open = false;
                            }
                        } else {
                            app.toast("Playlist title cannot be empty");
                        }
                    }
                    if settings_pill_btn(ui, "Cancel", Some(icon::X)).clicked() {
                        app.playlist_meta_edit_open = false;
                    }
                });
            }

            prep.end(ui);
        };

        let ptr_down = ui.input(|i| i.pointer.primary_down());
        let ptr_pos = ui.input(|i| i.pointer.interact_pos());
        if !ptr_down {
            if self.playlist_drag_active {
                if let (Some(from), Some(to)) = (self.playlist_drag_idx, self.playlist_drag_hover_idx)
                {
                    if from != to {
                        row_action = Some(PlaylistRowAction::MoveItem(from, to));
                    }
                }
            }
            self.playlist_drag_idx = None;
            self.playlist_drag_hover_idx = None;
            self.playlist_drag_origin = None;
            self.playlist_drag_active = false;
        }

        let mut draw_tracks = |app: &mut Self, ui: &mut egui::Ui| {
            // Sort dropdown + Filter bar
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let sort_btn = ui
                    .add(
                        egui::Button::new(
                            RichText::new(format!(
                                "Sort: {}  {}",
                                app.playlist_sort.label(),
                                icon::CHEVRON_DOWN
                            ))
                            .font(theme::medium(12.5))
                            .color(theme::TEXT),
                        )
                        .fill(theme::CHIP)
                        .corner_radius(16)
                        .min_size(Vec2::new(112.0, 30.0)),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand);
                egui::Popup::menu(&sort_btn).show(|ui| {
                    ui.set_width(168.0);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for mode in PlaylistSortMode::ALL {
                        let active = app.playlist_sort == mode;
                        let ico = if active { icon::CHECK } else { ' ' };
                        if super::cards::draw_menu_action_row(ui, ico, mode.label(), false) {
                            app.playlist_sort = mode;
                            ui.close();
                        }
                    }
                });

                if !items.is_empty() {
                    let filter_w = (ui.available_width() - 160.0).clamp(150.0, 280.0);
                    ui.add_sized(
                        Vec2::new(filter_w, 28.0),
                        egui::TextEdit::singleline(&mut app.playlist_search_query)
                            .hint_text("Filter videos in playlist..."),
                    );
                    if filter_active && icon_circle_button(ui, icon::X, 13.0, "Clear filter") {
                        app.playlist_search_query.clear();
                    }
                }

                if loading {
                    ui.spinner();
                }
            });
            ui.add_space(10.0);

            if items.is_empty() && !loading {
                ui.label(
                    RichText::new("This playlist has no videos yet.")
                        .font(theme::regular(14.0))
                        .color(theme::TEXT_DIM),
                );
                return;
            }
            if visible_pairs.is_empty() && !items.is_empty() {
                ui.label(
                    RichText::new(format!(
                        "No videos matching \"{}\"",
                        app.playlist_search_query.trim()
                    ))
                    .font(theme::regular(13.5))
                    .color(theme::TEXT_DIM),
                );
                return;
            }

            let mut row_rects: Vec<(usize, Rect)> = Vec::new();
            let mut dragged_card_info: Option<(Rect, VideoItem)> = None;
            let auto_pl =
                super::cards::begin_middle_autoscroll(ctx, ("playlist_detail_tracks", &browse_id));
            let scroll_out = auto_pl
                .apply_to(
                    ScrollArea::vertical()
                        .id_salt(("playlist_detail_tracks", &browse_id))
                        .auto_shrink([false, false]),
                )
                .show(ui, |ui| {
                    let row_w = (ui.available_width() - 10.0).max(260.0);
                    let total_items = items.len();
                    for (vis_idx, (orig_idx, it)) in visible_pairs.iter().enumerate() {
                        let is_dragged =
                            app.playlist_drag_active && app.playlist_drag_idx == Some(*orig_idx);
                        let is_drop_target = app.playlist_drag_active
                            && app.playlist_drag_hover_idx == Some(*orig_idx)
                            && app.playlist_drag_idx != Some(*orig_idx);

                        let (row_rect, row_resp) =
                            ui.allocate_exact_size(Vec2::new(row_w, 86.0), Sense::click());
                        row_rects.push((*orig_idx, row_rect));
                        if is_dragged {
                            dragged_card_info = Some((row_rect, it.clone()));
                        }

                        let hovered = !app.playlist_drag_active
                            && (row_resp.hovered() || ui.rect_contains_pointer(row_rect));
                        if is_dragged {
                            ui.painter().rect_filled(
                                row_rect,
                                10.0,
                                Color32::from_white_alpha(8),
                            );
                            ui.painter().rect_stroke(
                                row_rect,
                                10.0,
                                Stroke::new(1.0, Color32::from_white_alpha(30)),
                                egui::StrokeKind::Inside,
                            );
                        } else if hovered {
                            ui.painter().rect_filled(
                                row_rect,
                                10.0,
                                Color32::from_white_alpha(14),
                            );
                        }
                        if is_drop_target {
                            let y = if app
                                .playlist_drag_idx
                                .is_some_and(|from| *orig_idx < from)
                            {
                                row_rect.top()
                            } else {
                                row_rect.bottom()
                            };
                            ui.painter().line_segment(
                                [pos2(row_rect.left() + 8.0, y), pos2(row_rect.right() - 8.0, y)],
                                Stroke::new(2.5, theme::YT_BLUE),
                            );
                        }

                        let inner = row_rect.shrink2(Vec2::new(8.0, 6.0));
                        let mut rui = ui.new_child(egui::UiBuilder::new().max_rect(inner));
                        if is_dragged {
                            rui.set_opacity(0.24);
                        }
                        let rclip = rui.clip_rect().intersect(inner);
                        rui.set_clip_rect(rclip);
                        let mut child_override = false;

                        rui.horizontal_centered(|ui| {
                            // Direct `=` drag handle or track index
                            let can_drag_row =
                                can_reorder && it.playlist_set_video_id.is_some();
                            let (hrect, hresp) = ui.allocate_exact_size(
                                Vec2::new(26.0, 64.0),
                                if can_drag_row {
                                    Sense::click_and_drag()
                                } else {
                                    Sense::hover()
                                },
                            );
                            if can_drag_row {
                                if hresp.hovered() || is_dragged {
                                    ui.ctx().set_cursor_icon(if is_dragged {
                                        CursorIcon::Grabbing
                                    } else {
                                        CursorIcon::Grab
                                    });
                                }
                                let bar_col = if is_dragged || hresp.hovered() {
                                    Color32::WHITE
                                } else {
                                    theme::TEXT_DIM
                                };
                                let cx = hrect.center().x;
                                let cy = hrect.center().y;
                                ui.painter().line_segment(
                                    [pos2(cx - 6.0, cy - 3.0), pos2(cx + 6.0, cy - 3.0)],
                                    Stroke::new(1.8, bar_col),
                                );
                                ui.painter().line_segment(
                                    [pos2(cx - 6.0, cy + 3.0), pos2(cx + 6.0, cy + 3.0)],
                                    Stroke::new(1.8, bar_col),
                                );
                                if hresp.is_pointer_button_down_on()
                                    || hresp.drag_started()
                                    || (hresp.hovered()
                                        && ui.input(|i| i.pointer.primary_pressed()))
                                {
                                    child_override = true;
                                    if app.playlist_drag_idx.is_none() {
                                        app.playlist_drag_idx = Some(*orig_idx);
                                        app.playlist_drag_hover_idx = Some(*orig_idx);
                                        app.playlist_drag_origin =
                                            ptr_pos.map(|p| (p, std::time::Instant::now()));
                                        app.playlist_drag_active = true;
                                    }
                                }
                                if hresp.hovered() {
                                    child_override = true;
                                }
                            } else {
                                ui.painter().text(
                                    hrect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    format!("{}", vis_idx + 1),
                                    theme::medium(12.2),
                                    theme::TEXT_DIM,
                                );
                            }

                            ui.add_space(4.0);
                            draw_thumbnail(
                                ui,
                                &it.thumbnail_url,
                                &it.duration_text,
                                Vec2::new(132.0, 74.0),
                                8.0,
                                it.watched_percent,
                            );
                            ui.add_space(12.0);

                            let text_w = (inner.width() - 26.0 - 4.0 - 132.0 - 12.0 - 38.0).max(110.0);
                            ui.allocate_ui_with_layout(
                                Vec2::new(text_w, 72.0),
                                Layout::top_down(Align::LEFT),
                                |ui| {
                                    ui.spacing_mut().item_spacing.y = 3.0;
                                    let title_clamped = super::cards::clamp_two_lines(
                                        ui,
                                        &it.title,
                                        theme::semibold(13.5),
                                        text_w - 4.0,
                                    );
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(title_clamped)
                                                .font(theme::semibold(13.5))
                                                .color(Color32::WHITE),
                                        )
                                        .wrap(),
                                    );

                                    let mut sub_parts = Vec::new();
                                    if !it.channel.is_empty() {
                                        sub_parts.push(it.channel.as_str());
                                    }
                                    if !it.views_text.is_empty() {
                                        sub_parts.push(it.views_text.as_str());
                                    }
                                    if !it.published_text.is_empty() {
                                        sub_parts.push(it.published_text.as_str());
                                    }
                                    if !sub_parts.is_empty() {
                                        let ch_resp = ui.add(
                                            egui::Label::new(
                                                RichText::new(sub_parts.join(" · "))
                                                    .font(theme::regular(12.0))
                                                    .color(theme::TEXT_DIM),
                                            )
                                            .truncate()
                                            .sense(Sense::click()),
                                        );
                                        if it.channel_id.is_some() && ch_resp.hovered() {
                                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                            child_override = true;
                                        }
                                        if ch_resp.clicked() {
                                            if let Some(cid) = it.channel_id.clone() {
                                                row_action = Some(PlaylistRowAction::OpenChannel {
                                                    channel_id: cid,
                                                    name: it.channel.clone(),
                                                });
                                                child_override = true;
                                            }
                                        }
                                    }
                                },
                            );

                            // Per-video ⋮ menu button
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.push_id(("pl_row_menu", &it.id, vis_idx), |ui| {
                                    let (mrect, mresp) =
                                        ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
                                    let mhov = ui.ctx().animate_bool_with_time(
                                        mresp.id,
                                        mresp.hovered(),
                                        0.12,
                                    );
                                    if mresp.hovered() {
                                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                    }
                                    if mhov > 0.01 {
                                        ui.painter().circle_filled(
                                            mrect.center(),
                                            14.0,
                                            Color32::from_white_alpha((26.0 * mhov) as u8),
                                        );
                                    }
                                    let icon_col = if hovered || mhov > 0.01 {
                                        Color32::WHITE
                                    } else {
                                        theme::TEXT_FAINT
                                    };
                                    theme::draw_icon_centered(
                                        ui.painter(),
                                        mrect.center(),
                                        icon::ELLIPSIS_VERTICAL,
                                        15.0,
                                        icon_col,
                                    );
                                    egui::Popup::menu(&mresp).show(|ui| {
                                        ui.set_width(224.0);
                                        ui.spacing_mut().item_spacing.y = 2.0;
                                        if super::cards::draw_menu_action_row(
                                            ui,
                                            icon::PLAY,
                                            "Play next",
                                            false,
                                        ) {
                                            row_action =
                                                Some(PlaylistRowAction::PlayNext(it.clone()));
                                            ui.close();
                                        }
                                        if super::cards::draw_menu_action_row(
                                            ui,
                                            icon::LIST_PLUS,
                                            "Add to queue",
                                            false,
                                        ) {
                                            row_action =
                                                Some(PlaylistRowAction::AddQueue(it.clone()));
                                            ui.close();
                                        }
                                        if super::cards::draw_menu_action_row(
                                            ui,
                                            icon::LIBRARY,
                                            "Save to Watch Later",
                                            false,
                                        ) {
                                            row_action = Some(
                                                PlaylistRowAction::ToggleWatchLater(it.clone()),
                                            );
                                            ui.close();
                                        }
                                        if super::cards::draw_menu_action_row(
                                            ui,
                                            icon::LIST_MUSIC,
                                            "Save to playlist...",
                                            false,
                                        ) {
                                            row_action = Some(
                                                PlaylistRowAction::OpenPlaylistPicker(it.clone()),
                                            );
                                            ui.close();
                                        }
                                        if !it.is_short()
                                            && super::cards::draw_menu_action_row(
                                                ui,
                                                icon::PLAY,
                                                "Open in 2nd Player Tab",
                                                false,
                                            )
                                        {
                                            row_action = Some(PlaylistRowAction::OpenInSecondTab(
                                                it.clone(),
                                            ));
                                            ui.close();
                                        }
                                        super::cards::draw_menu_divider(ui);
                                        if super::cards::draw_menu_action_row(
                                            ui,
                                            icon::DOWNLOAD,
                                            "Download MP4",
                                            false,
                                        ) {
                                            row_action = Some(PlaylistRowAction::Download {
                                                item: it.clone(),
                                                audio_only: false,
                                            });
                                            ui.close();
                                        }
                                        if super::cards::draw_menu_action_row(
                                            ui,
                                            icon::HEADPHONES,
                                            "Download Audio",
                                            false,
                                        ) {
                                            row_action = Some(PlaylistRowAction::Download {
                                                item: it.clone(),
                                                audio_only: true,
                                            });
                                            ui.close();
                                        }
                                        if super::cards::draw_menu_action_row(
                                            ui,
                                            icon::COPY,
                                            "Copy link",
                                            false,
                                        ) {
                                            row_action =
                                                Some(PlaylistRowAction::CopyUrl(it.id.clone()));
                                            ui.close();
                                        }
                                        if editable {
                                            super::cards::draw_menu_divider(ui);
                                            if it.playlist_set_video_id.is_some() && *orig_idx > 0
                                                && super::cards::draw_menu_action_row(
                                                    ui,
                                                    icon::CHEVRON_UP,
                                                    "Move to top",
                                                    false,
                                                )
                                            {
                                                row_action = Some(PlaylistRowAction::MoveItem(
                                                    *orig_idx, 0,
                                                ));
                                                ui.close();
                                            }
                                            if it.playlist_set_video_id.is_some()
                                                && *orig_idx + 1 < total_items
                                                && super::cards::draw_menu_action_row(
                                                    ui,
                                                    icon::CHEVRON_DOWN,
                                                    "Move to bottom",
                                                    false,
                                                )
                                            {
                                                row_action = Some(PlaylistRowAction::MoveItem(
                                                    *orig_idx,
                                                    total_items - 1,
                                                ));
                                                ui.close();
                                            }
                                            if super::cards::draw_menu_action_row(
                                                ui,
                                                icon::TRASH_2,
                                                "Remove from playlist",
                                                true,
                                            ) {
                                                row_action =
                                                    Some(PlaylistRowAction::Remove(it.clone()));
                                                ui.close();
                                            }
                                        }
                                    });
                                    if mresp.hovered() || mresp.clicked() {
                                        child_override = true;
                                    }
                                });
                            });
                        });

                        if hovered && !child_override && !app.playlist_drag_active {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        let suppress_mid = super::cards::middle_autoscroll_suppressed(ctx);
                        if row_resp.middle_clicked()
                            && !suppress_mid
                            && !child_override
                            && row_action.is_none()
                            && !it.is_short()
                        {
                            row_action = Some(PlaylistRowAction::OpenInSecondTab(it.clone()));
                        } else if row_resp.clicked() && !child_override && row_action.is_none() {
                            row_action = Some(PlaylistRowAction::Open(it.clone()));
                        }
                        ui.add_space(4.0);
                    }

                    if cont.is_some() && !loading {
                        ui.add_space(8.0);
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Load more").font(theme::medium(13.0)),
                                )
                                .fill(theme::CHIP)
                                .corner_radius(18),
                            )
                            .clicked()
                        {
                            row_action = Some(PlaylistRowAction::LoadMore);
                        }
                    }
                });
            auto_pl.finish(ctx, &scroll_out);

            if cont.is_some() && !loading && row_action.is_none() {
                let remaining = scroll_out.content_size.y
                    - (scroll_out.state.clamped_offset().y + scroll_out.inner_rect.height());
                if remaining < 400.0 {
                    row_action = Some(PlaylistRowAction::LoadMore);
                }
            }

            if app.playlist_drag_active {
                if let Some(p) = ptr_pos {
                    ctx.set_cursor_icon(CursorIcon::Grabbing);
                    ctx.request_repaint();
                    if let Some((target_idx, _)) = row_rects
                        .iter()
                        .find(|(_, r)| p.y >= r.top() - 4.0 && p.y <= r.bottom() + 4.0)
                    {
                        app.playlist_drag_hover_idx = Some(*target_idx);
                    } else if let Some((first_idx, first_r)) = row_rects.first() {
                        if p.y < first_r.top() {
                            app.playlist_drag_hover_idx = Some(*first_idx);
                        } else if let Some((last_idx, last_r)) = row_rects.last() {
                            if p.y > last_r.bottom() {
                                app.playlist_drag_hover_idx = Some(*last_idx);
                            }
                        }
                    }

                    // Elevated floating lifted card following pointer Y
                    let drag_item = dragged_card_info
                        .as_ref()
                        .map(|(_, it)| it)
                        .or_else(|| app.playlist_drag_idx.and_then(|i| items.get(i)));
                    if let Some(it) = drag_item {
                        let base_rect = dragged_card_info
                            .as_ref()
                            .map(|(r, _)| *r)
                            .unwrap_or_else(|| {
                                Rect::from_min_size(
                                    scroll_out.inner_rect.min,
                                    Vec2::new((scroll_out.inner_rect.width() - 10.0).max(260.0), 86.0),
                                )
                            });
                        let card_w = base_rect.width();
                        let card_h = 86.0;
                        let min_y = (scroll_out.inner_rect.top() - 12.0).max(ctx.content_rect().top());
                        let max_y = (scroll_out.inner_rect.bottom() - card_h + 12.0)
                            .max(min_y);
                        let ghost_y = (p.y - card_h * 0.5).clamp(min_y, max_y);
                        let ghost_x = base_rect.left() - 3.0;
                        egui::Area::new(egui::Id::unique(("playlist_drag_lifted_card", &browse_id)))
                            .order(egui::Order::Foreground)
                            .interactable(false)
                            .fixed_pos(pos2(ghost_x, ghost_y))
                            .show(ctx, |ui| {
                                Frame::new()
                                    .fill(Color32::from_rgba_unmultiplied(36, 39, 48, 246))
                                    .stroke(Stroke::new(1.5, theme::YT_BLUE))
                                    .corner_radius(11)
                                    .shadow(egui::epaint::Shadow {
                                        offset: [0, 12],
                                        blur: 26,
                                        spread: 2,
                                        color: Color32::from_black_alpha(185),
                                    })
                                    .inner_margin(Margin::symmetric(8, 6))
                                    .show(ui, |ui| {
                                        let inner_w = (card_w - 16.0).max(220.0);
                                        ui.allocate_ui_with_layout(
                                            Vec2::new(inner_w, card_h - 12.0),
                                            Layout::left_to_right(Align::Center),
                                            |ui| {
                                                let (hrect, _) = ui.allocate_exact_size(
                                                    Vec2::new(26.0, 64.0),
                                                    Sense::hover(),
                                                );
                                                let cx = hrect.center().x;
                                                let cy = hrect.center().y;
                                                ui.painter().line_segment(
                                                    [pos2(cx - 6.0, cy - 3.0), pos2(cx + 6.0, cy - 3.0)],
                                                    Stroke::new(1.8, Color32::WHITE),
                                                );
                                                ui.painter().line_segment(
                                                    [pos2(cx - 6.0, cy + 3.0), pos2(cx + 6.0, cy + 3.0)],
                                                    Stroke::new(1.8, Color32::WHITE),
                                                );
                                                ui.add_space(4.0);
                                                draw_thumbnail(
                                                    ui,
                                                    &it.thumbnail_url,
                                                    &it.duration_text,
                                                    Vec2::new(132.0, 74.0),
                                                    8.0,
                                                    it.watched_percent,
                                                );
                                                ui.add_space(12.0);
                                                let text_w =
                                                    (inner_w - 26.0 - 4.0 - 132.0 - 12.0 - 12.0)
                                                        .max(110.0);
                                                ui.allocate_ui_with_layout(
                                                    Vec2::new(text_w, 72.0),
                                                    Layout::top_down(Align::LEFT),
                                                    |ui| {
                                                        ui.spacing_mut().item_spacing.y = 3.0;
                                                        let title_clamped =
                                                            super::cards::clamp_two_lines(
                                                                ui,
                                                                &it.title,
                                                                theme::semibold(13.5),
                                                                text_w - 4.0,
                                                            );
                                                        ui.add(
                                                            egui::Label::new(
                                                                RichText::new(title_clamped)
                                                                    .font(theme::semibold(13.5))
                                                                    .color(Color32::WHITE),
                                                            )
                                                            .wrap(),
                                                        );
                                                        let mut sub_parts = Vec::new();
                                                        if !it.channel.is_empty() {
                                                            sub_parts.push(it.channel.as_str());
                                                        }
                                                        if !it.views_text.is_empty() {
                                                            sub_parts.push(it.views_text.as_str());
                                                        }
                                                        if !it.published_text.is_empty() {
                                                            sub_parts.push(it.published_text.as_str());
                                                        }
                                                        if !sub_parts.is_empty() {
                                                            ui.add(
                                                                egui::Label::new(
                                                                    RichText::new(
                                                                        sub_parts.join(" · "),
                                                                    )
                                                                    .font(theme::regular(12.0))
                                                                    .color(theme::TEXT_DIM),
                                                                )
                                                                .truncate(),
                                                            );
                                                        }
                                                    },
                                                );
                                            },
                                        );
                                    });
                            });
                    }
                }
            }
        };

        if wide_layout {
            let total_h = ui.available_height().max(260.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 20.0;
                ui.allocate_ui_with_layout(
                    Vec2::new(hero_w, total_h),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ScrollArea::vertical()
                            .id_salt(("playlist_hero_scroll", &browse_id))
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                draw_hero(self, ui);
                            });
                    },
                );
                let right_w = ui.available_width().max(280.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(right_w, total_h),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        draw_tracks(self, ui);
                    },
                );
            });
        } else {
            draw_hero(self, ui);
            ui.add_space(14.0);
            draw_tracks(self, ui);
        }

        // Dispatch hero actions
        if let Some((cid, name)) = hero_open_owner {
            self.open_channel(cid, name);
        } else if let Some(shuffle) = hero_play_all {
            self.play_all(&visible_items, shuffle, pl_cont);
        } else if hero_copy_link {
            let pid = browse_id.strip_prefix("VL").unwrap_or(&browse_id);
            ctx.copy_text(format!("https://www.youtube.com/playlist?list={pid}"));
            self.toast("Copied playlist link");
        } else if hero_add_all_queue {
            let mut added = 0usize;
            for it in &visible_items {
                if it.playlist_browse_id.is_none() && !self.queue.iter().any(|q| q.id == it.id) {
                    self.queue.push(it.clone());
                    added += 1;
                }
            }
            if added > 0 {
                self.persist_queue();
                self.toast(format!("Added {added} videos to Queue"));
            } else {
                self.toast("All videos already in Queue");
            }
        } else if let Some(audio_only) = hero_download_batch {
            let to_dl: Vec<VideoItem> = visible_items
                .iter()
                .filter(|it| it.playlist_browse_id.is_none())
                .take(15)
                .cloned()
                .collect();
            let count = to_dl.len();
            for it in to_dl {
                self.start_download(it.id, it.title, audio_only);
            }
            if count > 0 {
                self.toast(format!(
                    "Queued {count} playlist video{} for download",
                    if count == 1 { "" } else { "s" }
                ));
            }
        } else if hero_delete_clicked {
            self.playlist_delete_confirm = Some((browse_id, heading));
        }

        // Dispatch row actions
        if let Some(act) = row_action {
            match act {
                PlaylistRowAction::Open(it) => {
                    // Play clicked video and queue remaining playlist items after it
                    if let Some(pos) = visible_items.iter().position(|v| v.id == it.id) {
                        let tail: Vec<VideoItem> = visible_items[pos + 1..]
                            .iter()
                            .filter(|v| v.playlist_browse_id.is_none())
                            .cloned()
                            .collect();
                        if !tail.is_empty() {
                            self.queue = tail;
                            self.persist_queue();
                            self.right_tab = super::RightTab::Queue;
                        }
                    }
                    self.open_video(it);
                }
                PlaylistRowAction::OpenInSecondTab(it) => self.open_video_in_second_tab(ctx, it),
                PlaylistRowAction::OpenChannel { channel_id, name } => {
                    self.open_channel(channel_id, name);
                }
                PlaylistRowAction::PlayNext(it) => {
                    self.queue.retain(|x| x.id != it.id);
                    let title = it.title.clone();
                    self.queue.insert(0, it);
                    self.persist_queue();
                    self.toast(format!("Playing next: {title}"));
                }
                PlaylistRowAction::AddQueue(it) => {
                    if !self.queue.iter().any(|x| x.id == it.id) {
                        let title = it.title.clone();
                        self.queue.push(it);
                        self.persist_queue();
                        self.toast(format!("Queued: {title}"));
                    } else {
                        self.toast("Already in Queue");
                    }
                }
                PlaylistRowAction::ToggleWatchLater(it) => {
                    let is_saved = self.saved.iter().any(|x| x.id == it.id);
                    if self.signed_in {
                        let _ = self.backend.tx.send(Request::SetWatchLater {
                            video_id: it.id.clone(),
                            add: !is_saved,
                        });
                    }
                    if is_saved {
                        self.saved.retain(|x| x.id != it.id);
                        self.toast("Removed from Watch Later");
                    } else {
                        self.saved.insert(0, it);
                        self.toast("Saved to Watch Later");
                    }
                }
                PlaylistRowAction::OpenPlaylistPicker(it) => self.open_playlist_picker(it),
                PlaylistRowAction::Download { item, audio_only } => {
                    self.start_download(item.id, item.title, audio_only);
                }
                PlaylistRowAction::CopyUrl(id) => {
                    ctx.copy_text(format!("https://www.youtube.com/watch?v={id}"));
                    self.toast("Copied YouTube URL");
                }
                PlaylistRowAction::MoveItem(from, to) => self.move_playlist_item(from, to),
                PlaylistRowAction::Remove(it) => self.remove_playlist_item(&it),
                PlaylistRowAction::LoadMore => {
                    if let Some(bid) = self.active_playlist_id.clone() {
                        self.playlist_loading = true;
                        let _ = self.backend.tx.send(Request::LoadPlaylist {
                            browse_id: bid,
                            continuation: cont,
                        });
                    }
                }
            }
        }
    }

    pub(super) fn draw_history_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let synced = self.signed_in && self.sync_history;
        ui.horizontal_wrapped(|ui| {
            let te = ui.add_sized(
                Vec2::new(ui.available_width().clamp(180.0, 300.0), 30.0),
                egui::TextEdit::singleline(&mut self.history_search_input)
                    .hint_text("Search watch history..."),
            );
            let submit_search = settings_pill_btn(ui, "Search", Some(icon::SEARCH)).clicked()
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
                && icon_circle_button(ui, icon::X, 13.0, "Clear history search")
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
                "Resume watch history"
            } else {
                "Pause watch history"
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
                        "Local watch history paused"
                    } else {
                        "Local watch history resumed"
                    });
                }
            }
            if settings_pill_btn(ui, "Clear watch history", Some(icon::TRASH_2)).clicked() {
                self.history_clear_confirm = true;
            }
        });

        if self.history_paused {
            ui.add_space(6.0);
            ui.label(
                RichText::new("Watch history is paused. Newly watched videos won't be recorded.")
                    .font(theme::regular(12.5))
                    .color(theme::TEXT_DIM),
            );
        }

        if self.history_clear_confirm {
            ui.add_space(8.0);
            Frame::new()
                .fill(theme::SURFACE)
                .stroke(Stroke::new(1.0, theme::YT_RED.gamma_multiply(0.6)))
                .corner_radius(10)
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(if synced {
                                "Clear all YouTube and local watch history?"
                            } else {
                                "Clear local watch history?"
                            })
                            .font(theme::medium(13.0))
                            .color(Color32::WHITE),
                        );
                        ui.add_space(8.0);
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Confirm Clear")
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
                                self.toast("Cleared local watch history");
                            }
                        }
                        if settings_pill_btn(ui, "Cancel", Some(icon::X)).clicked() {
                            self.history_clear_confirm = false;
                        }
                    });
                });
        }
        ui.add_space(8.0);

        if synced {
            let visible = filter_videos_by_query(&self.remote_history, &self.history_search_input);
            let loading = self.remote_history_loading;
            let cont = self.remote_history_continuation.clone();
            let q_active = (!self.history_search_active.trim().is_empty())
                .then(|| self.history_search_active.trim().to_owned());
            if let Some(act) = draw_history_feed(
                ui,
                "Watch History (Synced with YouTube)",
                &visible,
                &mut self.history_filter,
                loading,
                cont.is_some(),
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
                "Watch History (Local)",
                &visible,
                &mut self.history_filter,
                false,
                false,
            ) {
                self.handle_grid_action(ctx, act, |_| {});
            }
        }
    }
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

impl YtApp {
    #[allow(clippy::too_many_arguments)]
    fn draw_channel_posts_feed(
        &mut self,
        ui: &mut egui::Ui,
        posts: &[crate::model::CommunityPost],
        loading: bool,
        has_more: bool,
        open_video: &mut Option<VideoItem>,
        vote_poll: &mut Option<(String, usize, Option<String>)>,
        like_post: &mut Option<(String, String, bool)>,
        toggle_comments: &mut Option<crate::model::CommunityPost>,
    ) -> bool {
        let mut load_more = false;
        if posts.is_empty() && !loading {
            ui.label(
                RichText::new("No community posts found on this channel.")
                    .font(theme::regular(13.5))
                    .color(theme::TEXT_DIM),
            );
            return false;
        }

        let avail_w = ui.available_width().max(260.0);
        let col_w = avail_w.min(720.0);
        let side_pad = ((avail_w - col_w) * 0.5).max(0.0);

        ui.horizontal_top(|ui| {
            ui.add_space(side_pad);
            ui.vertical(|ui| {
                ui.set_width(col_w);
                for post in posts {
                    let is_expanded = self.expanded_post_id.as_deref() == Some(post.id.as_str());
                    Frame::new()
                        .fill(theme::SURFACE)
                        .stroke(Stroke::new(1.0, theme::card_stroke()))
                        .corner_radius(12)
                        .inner_margin(Margin::same(14))
                        .show(ui, |ui| {
                            let inner_w = (col_w - 28.0).max(220.0);
                            ui.set_width(inner_w);
                            ui.horizontal(|ui| {
                                draw_avatar(
                                    ui,
                                    post.author_avatar_url.as_deref(),
                                    &post.author,
                                    32.0,
                                );
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new(&post.author)
                                        .font(theme::semibold(13.5))
                                        .color(Color32::WHITE),
                                );
                                if !post.published_text.is_empty() {
                                    ui.label(
                                        RichText::new(&post.published_text)
                                            .font(theme::regular(12.0))
                                            .color(theme::TEXT_DIM),
                                    );
                                }
                                if post.is_members_only {
                                    super::cards::draw_members_badge(ui);
                                }
                            });

                            if !post.content.is_empty() {
                                ui.add_space(8.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&post.content)
                                            .font(theme::regular(13.5))
                                            .color(theme::TEXT),
                                    )
                                    .wrap(),
                                );
                            }

                            if !post.images.is_empty() {
                                ui.add_space(10.0);
                                if post.images.len() == 1 {
                                    let img_w = inner_w.min(560.0);
                                    let img_h = (img_w * 0.62).clamp(160.0, 340.0);
                                    let (rect, _) = ui.allocate_exact_size(
                                        Vec2::new(img_w, img_h),
                                        Sense::hover(),
                                    );
                                    ui.painter().rect_filled(rect, 10.0, Color32::BLACK);
                                    theme::paint_image_cover_rounded(
                                        ui,
                                        &post.images[0],
                                        rect,
                                        10,
                                    );
                                } else {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::splat(8.0);
                                        for url in post.images.iter().take(4) {
                                            let (rect, _) = ui.allocate_exact_size(
                                                Vec2::new(160.0, 160.0),
                                                Sense::hover(),
                                            );
                                            ui.painter().rect_filled(rect, 10.0, Color32::BLACK);
                                            theme::paint_image_cover_rounded(ui, url, rect, 10);
                                        }
                                    });
                                }
                            }

                            if let Some(vid) = &post.attached_video {
                                ui.add_space(10.0);
                                let (vrect, vresp) = ui.allocate_exact_size(
                                    Vec2::new(inner_w, 100.0),
                                    Sense::click(),
                                );
                                if vresp.hovered() {
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                }
                                ui.painter().rect_filled(
                                    vrect,
                                    10.0,
                                    if vresp.hovered() {
                                        theme::CHIP_HOVER
                                    } else {
                                        theme::CHIP
                                    },
                                );
                                let mut vchild = ui.new_child(
                                    egui::UiBuilder::new().max_rect(vrect.shrink(6.0)),
                                );
                                vchild.horizontal(|ui| {
                                    draw_thumbnail(
                                        ui,
                                        &vid.thumbnail_url,
                                        &vid.duration_text,
                                        Vec2::new(156.0, 88.0),
                                        8.0,
                                        vid.watched_percent,
                                    );
                                    ui.add_space(10.0);
                                    ui.vertical(|ui| {
                                        ui.set_max_width((inner_w - 190.0).max(120.0));
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&vid.title)
                                                    .font(theme::semibold(13.0))
                                                    .color(Color32::WHITE),
                                            )
                                            .wrap(),
                                        );
                                        if !vid.channel.is_empty() {
                                            ui.label(
                                                RichText::new(&vid.channel)
                                                    .font(theme::regular(12.0))
                                                    .color(theme::TEXT_DIM),
                                            );
                                        }
                                        let meta =
                                            [vid.views_text.as_str(), vid.published_text.as_str()]
                                                .into_iter()
                                                .filter(|s| !s.is_empty())
                                                .collect::<Vec<_>>()
                                                .join(" · ");
                                        if !meta.is_empty() {
                                            ui.label(
                                                RichText::new(meta)
                                                    .font(theme::regular(11.5))
                                                    .color(theme::TEXT_DIM),
                                            );
                                        }
                                    });
                                });
                                if vresp.clicked() {
                                    *open_video = Some(vid.clone());
                                }
                            }

                            if !post.poll_choices.is_empty() {
                                ui.add_space(10.0);
                                let any_selected = post.poll_choices.iter().any(|c| c.selected);
                                let poll_w = inner_w.min(540.0);
                                for (ci, ch) in post.poll_choices.iter().enumerate() {
                                    let (prect, presp) = ui.allocate_exact_size(
                                        Vec2::new(poll_w, 34.0),
                                        Sense::click(),
                                    );
                                    if presp.hovered() {
                                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                    }
                                    let bg = if ch.selected {
                                        theme::YT_BLUE.gamma_multiply(0.18)
                                    } else if presp.hovered() {
                                        theme::CHIP_HOVER
                                    } else {
                                        theme::CHIP
                                    };
                                    let border = if ch.selected {
                                        theme::YT_BLUE
                                    } else {
                                        theme::BORDER
                                    };
                                    ui.painter().rect(
                                        prect,
                                        8.0,
                                        bg,
                                        Stroke::new(1.0, border),
                                        egui::StrokeKind::Inside,
                                    );
                                    if any_selected || ch.vote_ratio.is_some() {
                                        if let Some(ratio) = ch.vote_ratio {
                                            let fill_w = (prect.width() * ratio).max(0.0);
                                            let fill_rect = Rect::from_min_size(
                                                prect.min,
                                                Vec2::new(fill_w, prect.height()),
                                            );
                                            ui.painter().rect_filled(
                                                fill_rect,
                                                8.0,
                                                theme::YT_BLUE.gamma_multiply(if ch.selected {
                                                    0.34
                                                } else {
                                                    0.16
                                                }),
                                            );
                                        }
                                    }
                                    let label = if ch.selected {
                                        format!("{}  {}", icon::CHECK, ch.text)
                                    } else {
                                        ch.text.clone()
                                    };
                                    ui.painter().text(
                                        pos2(prect.left() + 12.0, prect.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        label,
                                        theme::medium(12.5),
                                        Color32::WHITE,
                                    );
                                    if !ch.num_votes_text.is_empty() {
                                        ui.painter().text(
                                            pos2(prect.right() - 12.0, prect.center().y),
                                            egui::Align2::RIGHT_CENTER,
                                            &ch.num_votes_text,
                                            theme::semibold(12.0),
                                            if ch.selected {
                                                theme::YT_BLUE
                                            } else {
                                                theme::TEXT_DIM
                                            },
                                        );
                                    }
                                    if presp.clicked() {
                                        *vote_poll =
                                            Some((post.id.clone(), ci, ch.vote_params.clone()));
                                    }
                                    ui.add_space(4.0);
                                }
                                if !post.poll_total_votes.is_empty() {
                                    ui.label(
                                        RichText::new(&post.poll_total_votes)
                                            .font(theme::regular(11.5))
                                            .color(theme::TEXT_DIM),
                                    );
                                }
                            }

                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 10.0;
                                let can_like = self.signed_in
                                    && if post.is_liked {
                                        post.unlike_params.is_some()
                                    } else {
                                        post.like_params.is_some()
                                    };
                                let like_col = if post.is_liked {
                                    theme::YT_BLUE
                                } else {
                                    theme::TEXT_DIM
                                };
                                let (lrect, lresp) = ui.allocate_exact_size(
                                    Vec2::new(26.0, 26.0),
                                    if can_like {
                                        Sense::click()
                                    } else {
                                        Sense::hover()
                                    },
                                );
                                if can_like && lresp.hovered() {
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                }
                                theme::draw_thumbs_up(
                                    ui.painter(),
                                    lrect.center(),
                                    14.0,
                                    like_col,
                                    post.is_liked,
                                );
                                if can_like && lresp.on_hover_text("Like post").clicked() {
                                    if let Some(act) = if post.is_liked {
                                        post.unlike_params.clone()
                                    } else {
                                        post.like_params.clone()
                                    } {
                                        *like_post = Some((post.id.clone(), act, !post.is_liked));
                                    }
                                }
                                if !post.likes_text.is_empty() {
                                    ui.label(
                                        RichText::new(&post.likes_text)
                                            .font(theme::regular(12.5))
                                            .color(like_col),
                                    );
                                }

                                let c_lbl = if post.comments_text.is_empty() {
                                    if is_expanded {
                                        "Hide comments".to_owned()
                                    } else {
                                        "Comments".to_owned()
                                    }
                                } else {
                                    format!("Comments ({})", post.comments_text)
                                };
                                let fill = if is_expanded {
                                    theme::YT_BLUE.gamma_multiply(0.22)
                                } else {
                                    theme::CHIP
                                };
                                let text_col = if is_expanded {
                                    theme::YT_BLUE
                                } else {
                                    theme::TEXT
                                };
                                let (crect, cresp) =
                                    ui.allocate_exact_size(Vec2::new(136.0, 28.0), Sense::click());
                                if cresp.hovered() {
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                }
                                ui.painter().rect_filled(crect, 14.0, fill);
                                theme::draw_comment_icon(
                                    ui.painter(),
                                    pos2(crect.left() + 18.0, crect.center().y),
                                    13.5,
                                    text_col,
                                );
                                ui.painter().text(
                                    pos2(crect.left() + 34.0, crect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    &c_lbl,
                                    theme::medium(12.0),
                                    text_col,
                                );
                                if cresp.clicked() {
                                    *toggle_comments = Some(post.clone());
                                }
                            });

                            if is_expanded {
                                ui.add_space(10.0);
                                ui.separator();
                                ui.add_space(8.0);
                                self.draw_post_comments_section(ui, &post.id);
                            }
                        });
                    ui.add_space(12.0);
                }

                if loading {
                    ui.spinner();
                } else if has_more && settings_pill_btn(ui, "Load more posts", None).clicked() {
                    load_more = true;
                }
            });
        });
        load_more
    }
}

fn settings_match(words: &[String], group: &str, text: &str) -> bool {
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
        SettingsTab::Appearance => icon::SPARKLES,
        SettingsTab::Engine => icon::SETTINGS,
        SettingsTab::Connections => icon::LINK,
        SettingsTab::Shortcuts => icon::COMPASS,
    }
}

fn settings_group_icon(title: &str) -> char {
    match title {
        "Account" => icon::CIRCLE_USER,
        "Playback" => icon::PLAY,
        "Appearance" => icon::SPARKLES,
        "Engine & Storage" | "Engine" => icon::SETTINGS,
        "Connections" => icon::LINK,
        "Shortcuts" => icon::COMPASS,
        _ => icon::SETTINGS,
    }
}

fn settings_group_frame(
    ui: &mut egui::Ui,
    title: &str,
    subtitle: Option<&str>,
    add: impl FnOnce(&mut egui::Ui),
) {
    Frame::new()
        .fill(theme::card_fill())
        .stroke(Stroke::new(1.0, theme::card_stroke()))
        .corner_radius(14)
        .inner_margin(Margin::symmetric(18, 16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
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
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(
                        RichText::new(title)
                            .font(theme::semibold(15.5))
                            .color(Color32::WHITE),
                    );
                    if let Some(sub) = subtitle {
                        ui.label(
                            RichText::new(sub)
                                .font(theme::regular(12.0))
                                .color(theme::TEXT_DIM),
                        );
                    }
                });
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
    let total_w = ui.available_width();
    if total_w < 500.0 {
        // Fluid vertical stack on narrow windows so controls never clip or overlap
        ui.vertical(|ui| {
            ui.set_width(total_w);
            ui.label(
                RichText::new(title)
                    .font(theme::medium(13.5))
                    .color(Color32::WHITE),
            );
            if let Some(d) = desc {
                ui.add_space(2.0);
                ui.label(
                    RichText::new(d)
                        .font(theme::regular(12.0))
                        .color(theme::TEXT_DIM),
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

    let label_w = (total_w * 0.56).clamp(180.0, (total_w - 230.0).max(180.0));
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(label_w, 0.0),
            Layout::top_down(Align::LEFT),
            |ui| {
                ui.label(
                    RichText::new(title)
                        .font(theme::medium(13.5))
                        .color(Color32::WHITE),
                );
                if let Some(d) = desc {
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(d)
                            .font(theme::regular(12.0))
                            .color(theme::TEXT_DIM),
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

fn settings_pill_btn(ui: &mut egui::Ui, label: &str, ico: Option<char>) -> egui::Response {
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

fn is_playlist_owned(pl: &PlaylistSummary, account_name: Option<&str>) -> bool {
    if pl.is_owned {
        return true;
    }
    if let Some(acc) = account_name.map(str::trim).filter(|s| !s.is_empty()) {
        if !pl.owner_name.is_empty() && pl.owner_name.eq_ignore_ascii_case(acc) {
            return true;
        }
    }
    false
}

fn filter_playlists_library(
    playlists: &[PlaylistSummary],
    filter: PlaylistsLibraryFilter,
    query: &str,
    account_name: Option<&str>,
) -> Vec<PlaylistSummary> {
    let tokens: Vec<String> = query
        .split_whitespace()
        .map(|s| s.to_ascii_lowercase())
        .collect();
    let mut out: Vec<PlaylistSummary> = playlists
        .iter()
        .filter(|pl| {
            let owned = is_playlist_owned(pl, account_name);
            let filter_ok = match filter {
                PlaylistsLibraryFilter::RecentlyAdded | PlaylistsLibraryFilter::Playlists => true,
                PlaylistsLibraryFilter::Owned => owned,
                PlaylistsLibraryFilter::Saved => !owned,
            };
            if !filter_ok {
                return false;
            }
            if tokens.is_empty() {
                return true;
            }
            let hay = format!(
                "{} {} {}",
                pl.title.to_ascii_lowercase(),
                pl.owner_name.to_ascii_lowercase(),
                pl.subtitle.to_ascii_lowercase()
            );
            tokens.iter().all(|t| hay.contains(t.as_str()))
        })
        .cloned()
        .collect();

    if filter == PlaylistsLibraryFilter::Playlists {
        out.sort_by(|a, b| {
            a.title
                .to_ascii_lowercase()
                .cmp(&b.title.to_ascii_lowercase())
        });
    }
    out
}

fn video_matches_query(item: &VideoItem, query: &str) -> bool {
    let tokens: Vec<String> = query
        .split_whitespace()
        .map(|s| s.to_ascii_lowercase())
        .collect();
    if tokens.is_empty() {
        return true;
    }
    let hay = format!(
        "{} {}",
        item.title.to_ascii_lowercase(),
        item.channel.to_ascii_lowercase()
    );
    tokens.iter().all(|t| hay.contains(t.as_str()))
}

fn parse_compact_views(views: &str) -> u64 {
    let s = views.trim().to_ascii_uppercase();
    let num_token = s
        .split_whitespace()
        .find(|w| w.chars().any(|c| c.is_ascii_digit()))
        .unwrap_or("");
    if num_token.is_empty() {
        return 0;
    }
    let mult = if num_token.ends_with('B') {
        1_000_000_000.0
    } else if num_token.ends_with('M') {
        1_000_000.0
    } else if num_token.ends_with('K') {
        1_000.0
    } else {
        1.0
    };
    let cleaned: String = num_token
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    cleaned
        .parse::<f64>()
        .map(|n| (n * mult).round() as u64)
        .unwrap_or(0)
}

fn sort_playlist_indices(items: &[VideoItem], sort: PlaylistSortMode) -> Vec<usize> {
    let mut indices: Vec<usize> = (0..items.len()).collect();
    match sort {
        PlaylistSortMode::Manual => {}
        PlaylistSortMode::DateAdded => {
            indices.reverse();
        }
        PlaylistSortMode::Popular => {
            indices.sort_by(|&a, &b| {
                parse_compact_views(&items[b].views_text)
                    .cmp(&parse_compact_views(&items[a].views_text))
                    .then_with(|| a.cmp(&b))
            });
        }
    }
    indices
}

fn playlist_ambient_tint(browse_id: &str, title: &str) -> Color32 {
    if browse_id == "VLWL" {
        return Color32::from_rgb(72, 118, 178);
    }
    if browse_id == "VLLL" {
        return Color32::from_rgb(176, 62, 92);
    }
    let mut hash: u32 = 2166136261;
    for b in browse_id.bytes().chain(title.bytes()) {
        hash ^= b as u32;
        hash = hash.wrapping_mul(16777619);
    }
    const PALETTE: [Color32; 6] = [
        Color32::from_rgb(84, 112, 168),
        Color32::from_rgb(142, 82, 118),
        Color32::from_rgb(66, 134, 128),
        Color32::from_rgb(154, 104, 68),
        Color32::from_rgb(108, 86, 166),
        Color32::from_rgb(148, 72, 84),
    ];
    PALETTE[(hash as usize) % PALETTE.len()]
}

#[cfg(test)]
mod settings_tests {
    use std::collections::HashSet;

    use super::{
        filter_and_sort_subscribed_channels, filter_playlists_library, filter_videos_by_query,
        parse_compact_views, settings_match, sort_playlist_indices,
    };
    use crate::model::{
        PlaylistSortMode, PlaylistSummary, PlaylistsLibraryFilter, SubscribedChannel,
        SubscriptionsSort, VideoItem,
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
        assert_eq!(sort_playlist_indices(&items, PlaylistSortMode::Manual), vec![0, 1, 2]);
        assert_eq!(sort_playlist_indices(&items, PlaylistSortMode::DateAdded), vec![2, 1, 0]);
        assert_eq!(sort_playlist_indices(&items, PlaylistSortMode::Popular), vec![1, 2, 0]);
    }
}
