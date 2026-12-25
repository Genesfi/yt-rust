use egui::{
    Align, Color32, CornerRadius, CursorIcon, Frame, Layout, Margin, RichText, ScrollArea,
    Sense, Stroke, Vec2,
};

use crate::backend::Request;
use crate::innertube;
use crate::model::{
    SearchDateFilter, SearchDurationFilter, SearchFilter, SearchSortBy, SearchTypeFilter,
};
use crate::theme::{self, icon};
use crate::ui::cards::draw_avatar;
use crate::ui::YtApp;

impl YtApp {
    pub(in crate::ui) fn draw_search_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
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
                    (theme::chip(), theme::text())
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
                    let c = adv_count.to_string();
                    format!(
                        "{}  {}",
                        icon::SETTINGS,
                        crate::i18n::tf("pages.search.filters_count", &[("count", &c)])
                    )
                } else {
                    format!("{}  {}", icon::SETTINGS, crate::i18n::t("pages.search.filters"))
                };
                let (f_fill, f_col) = if self.search_filters_open || adv_count > 0 {
                    (theme::chip_hover(), Color32::WHITE)
                } else {
                    (Color32::TRANSPARENT, theme::text())
                };
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(filter_label)
                                .font(theme::medium(13.0))
                                .color(f_col),
                        )
                        .fill(f_fill)
                        .stroke(Stroke::new(1.0, theme::border()))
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
                                RichText::new(crate::i18n::t("common.reset"))
                                    .font(theme::medium(12.5))
                                    .color(theme::yt_blue()),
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
                .fill(theme::surface())
                .stroke(Stroke::new(1.0, theme::border()))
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
                                    RichText::new(crate::i18n::t("pages.search.upload_date"))
                                        .font(theme::semibold(11.0))
                                        .color(theme::text_dim()),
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
                                                        theme::text_dim()
                                                    }),
                                            )
                                            .fill(if active {
                                                theme::chip()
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
                                    RichText::new(crate::i18n::t("pages.search.type"))
                                        .font(theme::semibold(11.0))
                                        .color(theme::text_dim()),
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
                                                        theme::text_dim()
                                                    }),
                                            )
                                            .fill(if active {
                                                theme::chip()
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
                                    RichText::new(crate::i18n::t("pages.search.duration"))
                                        .font(theme::semibold(11.0))
                                        .color(theme::text_dim()),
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
                                                        theme::text_dim()
                                                    }),
                                            )
                                            .fill(if active {
                                                theme::chip()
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
                                    RichText::new(crate::i18n::t("pages.search.sort_by"))
                                        .font(theme::semibold(11.0))
                                        .color(theme::text_dim()),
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
                                                        theme::text_dim()
                                                    }),
                                            )
                                            .fill(if active {
                                                theme::chip()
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

        let heading = crate::i18n::tf(
            "pages.search.results_for",
            &[("query", &self.active_query)],
        );
        let channels: Vec<crate::model::SearchChannelResult> = self
            .search_channels
            .iter()
            .filter(|ch| {
                !self.is_channel_blocked(Some(&ch.id), &ch.title)
                    && !crate::model::matches_spoiler_keyword(
                        &self.title_filter_keywords,
                        &ch.title,
                    )
            })
            .cloned()
            .collect();
        let items = self.filter_visible_videos(&self.search_items, true);
        let loading = self.search_loading;
        let cont = self.search_continuation.clone();
        let mut grid_action: Option<crate::ui::cards::GridAction> = None;
        let mut open_channel: Option<(String, String)> = None;
        let mut toggle_sub: Option<(String, bool)> = None;
        let expand_ch_id = egui::Id::unique("search_expand_channels");
        let (prev_q, prev_expanded) = ctx
            .data_mut(|d| d.get_temp::<(String, bool)>(expand_ch_id))
            .unwrap_or_default();
        let query_changed = prev_q != self.active_query;
        let mut channels_expanded = if query_changed { false } else { prev_expanded };
        if query_changed {
            ctx.data_mut(|d| {
                d.insert_temp(expand_ch_id, (self.active_query.clone(), false));
            });
        }
        let max_inline_channels = if self.search_filter.kind == SearchTypeFilter::All
            && !items.is_empty()
            && !channels_expanded
        {
            3
        } else {
            channels.len()
        };

        let mut search_sa = ScrollArea::vertical()
            .id_salt("search_results_scroll")
            .wheel_scroll_multiplier(Vec2::new(1.0, 2.4));
        if query_changed {
            search_sa = search_sa.vertical_scroll_offset(0.0);
        }
        let scroll_out = search_sa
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
                            let info_w = (inner.width() - 220.0).max(120.0);
                            ui.allocate_ui_with_layout(
                                Vec2::new(info_w, 60.0),
                                Layout::top_down(Align::LEFT),
                                |ui| {
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&ch.title)
                                                .font(theme::semibold(15.5))
                                                .color(theme::text()),
                                        )
                                        .truncate(),
                                    );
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
                                    if !ch.description_snippet.is_empty() {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&ch.description_snippet)
                                                    .font(theme::regular(11.8))
                                                    .color(theme::text_faint()),
                                            )
                                            .truncate(),
                                        );
                                    }
                                },
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let (fill, text_col, label) = if is_sub {
                                    (theme::chip(), theme::text(), crate::i18n::t("common.subscribed"))
                                } else {
                                    (
                                        Color32::from_rgb(241, 241, 241),
                                        Color32::from_rgb(15, 15, 15),
                                        crate::i18n::t("common.subscribe"),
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
                                crate::i18n::t("pages.search.show_fewer_channels").to_owned()
                            } else {
                                let count = channels.len().to_string();
                                crate::i18n::tf(
                                    "pages.search.show_all_channels",
                                    &[("count", &count)],
                                )
                            };
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(label)
                                            .font(theme::medium(12.5))
                                            .color(theme::yt_blue()),
                                    )
                                    .fill(theme::chip())
                                    .corner_radius(14),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                channels_expanded = !channels_expanded;
                                ctx.data_mut(|d| {
                                    d.insert_temp(
                                        expand_ch_id,
                                        (self.active_query.clone(), channels_expanded),
                                    )
                                });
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
                        RichText::new(crate::i18n::t("pages.search.no_results"))
                            .font(theme::regular(14.0))
                            .color(theme::text_dim()),
                    );
                } else if !items.is_empty() {
                    grid_action = crate::ui::cards::draw_video_grid_body_with_shorts(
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
                    if ui.button(crate::i18n::t("common.load_more")).clicked() {
                        grid_action = Some(crate::ui::cards::GridAction::LoadMore);
                    }
                }
            });

        if cont.is_some() && !loading && grid_action.is_none() {
            let remaining = scroll_out.content_size.y
                - (scroll_out.state.clamped_offset().y + scroll_out.inner_rect.height());
            if remaining < 450.0 {
                grid_action = Some(crate::ui::cards::GridAction::LoadMore);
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
                    incognito: app.incognito_mode,
                });
            });
        }
    }
}
