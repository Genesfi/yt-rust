use egui::{
    Align, Color32, CornerRadius, CursorIcon, Frame, Layout, Margin, Rect, RichText, ScrollArea,
    Sense, Stroke, Vec2, pos2,
};

use crate::backend::Request;
use crate::model::{ChannelInfo, VideoItem};
use crate::theme::{self, icon};
use crate::ui::cards::{draw_avatar, draw_thumbnail, icon_circle_button};
use crate::ui::YtApp;
use crate::ui::channel_sort::ChannelAction;
use super::settings::settings_pill_btn;

impl YtApp {
    pub(in crate::ui) fn draw_channel_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        #[derive(Clone)]
        struct ChannelStickyState {
            channel_id: String,
            header_h: f32,
            tab_bar_h: f32,
            scroll_y: f32,
            pending_scroll_y: Option<f32>,
        }
        impl Default for ChannelStickyState {
            fn default() -> Self {
                Self {
                    channel_id: String::new(),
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
        let sticky_id = egui::Id::unique("channel_sticky_state");
        let mut sticky = ctx
            .data_mut(|d| d.get_temp::<ChannelStickyState>(sticky_id))
            .unwrap_or_default();
        if sticky.channel_id != cid_key {
            sticky = ChannelStickyState {
                channel_id: cid_key.clone(),
                pending_scroll_y: Some(0.0),
                ..Default::default()
            };
        }
        const CHANNEL_TAB_BAR_H: f32 = 44.0;
        sticky.tab_bar_h = CHANNEL_TAB_BAR_H;

        let page_rect = ui.available_rect_before_wrap();
        let items = self.channel_items.clone();
        let loading = self.channel_requests.loading();
        let cont = self.channel_continuation.clone();
        let retry = self.channel_requests.retry && cont.is_some();
        let mut retry_clicked = false;
        let tab_params = self.channel_tab_params.clone();
        let search_active = self.channel_search_active.clone();
        let heading = if search_active.is_empty() {
            String::new()
        } else {
            crate::i18n::tf(
                "pages.channel.results_in_channel",
                &[("query", &search_active)],
            )
        };

        let mut grid_action: Option<crate::ui::cards::GridAction> = None;
        let mut clicked_channel_chip = None;
        let mut open_post_video: Option<VideoItem> = None;
        let mut open_home_short: Option<(VideoItem, Vec<VideoItem>)> = None;
        let mut open_home_channel: Option<(String, String)> = None;
        let mut open_home_playlist: Option<(String, String)> = None;
        let mut open_home_posts_tab = false;
        let mut vote_poll: Option<(String, usize, Option<String>)> = None;
        let mut like_post: Option<(String, String, bool)> = None;
        let mut toggle_post_comments: Option<crate::model::CommunityPost> = None;
        let mut measured_header_h = sticky.header_h;
        let active_tab_is_posts_tab = info.tabs.iter().any(|t| {
            (t.title.eq_ignore_ascii_case("Posts")
                || t.title.eq_ignore_ascii_case("Community")
                || t.title.eq_ignore_ascii_case("Postingan")
                || t.title.eq_ignore_ascii_case("Komunitas"))
                && match (&self.channel_tab_params, &t.params) {
                    (Some(cur), Some(p)) => cur == p,
                    (None, _) => t.selected,
                    _ => false,
                }
        });
        let active_is_posts = search_active.is_empty()
            && (active_tab_is_posts_tab
                || (items.is_empty()
                    && self.channel_home_sections.is_empty()
                    && !self.channel_posts.is_empty()));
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
        let video_tab = info.tabs.iter().find(|t| match (&tab_params, &t.params) {
            (Some(cur), Some(p)) => cur == p,
            (None, _) => t.selected,
            _ => false,
        });
        let sortable = search_active.is_empty()
            && !active_is_posts
            && self.channel_home_sections.is_empty()
            && (active_is_shorts || video_tab.map_or_else(
                || tab_params.as_deref().is_none_or(|p| {
                    p.starts_with("EgZ2aWRlb3") || p.starts_with("EgdzdHJlYW1z")
                }),
                |tab| matches!(tab.title.to_ascii_lowercase().as_str(), "videos" | "video" | "live" | "streams"),
            ));
        let items: Vec<VideoItem> = items
            .into_iter()
            .filter(|it| {
                !crate::model::should_hide_video_item(
                    it,
                    !active_is_shorts && self.hide_shorts,
                    &self.title_filter_keywords,
                    &[],
                )
            })
            .collect();

        let auto_channel = crate::ui::cards::begin_middle_autoscroll(ctx, "channel_page_scroll");
        let mut sa = auto_channel.apply_to(
            ScrollArea::vertical()
                .id_salt("channel_page_scroll")
                .wheel_scroll_multiplier(Vec2::new(1.0, 2.4))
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
                    theme::paint_image_cover_rounded(ui, banner, brect, 12);
                    ui.add_space(12.0);
                }

                ui.horizontal(|ui| {
                    draw_avatar(ui, info.avatar_url.as_deref(), &info.name, 72.0);
                    ui.add_space(12.0);
                    ui.vertical(|ui| {
                        crate::ui::cards::draw_selectable_label(
                            ui,
                            ("ch_name", &info.id),
                            &info.name,
                            theme::bold(22.0),
                            theme::text(),
                        );
                        let loc_subs = crate::region::localize_yt_meta(&info.subscribers_text);
                        let sub_line = match (info.handle.is_empty(), loc_subs.is_empty()) {
                            (false, false) => format!("{} · {}", info.handle, loc_subs),
                            (false, true) => info.handle.clone(),
                            (true, false) => loc_subs,
                            (true, true) => String::new(),
                        };
                        if !sub_line.is_empty() {
                            crate::ui::cards::draw_selectable_label(
                                ui,
                                ("ch_sub", &info.id),
                                &sub_line,
                                theme::regular(13.0),
                                theme::text_dim(),
                            );
                        }
                        ui.add_space(4.0);
                        if let Some(cid) = self.channel_id.clone() {
                            ui.horizontal_wrapped(|ui| {
                                crate::ui::cards::draw_subscribe_bell_button(
                                    ui,
                                    cid.clone(),
                                    info.is_subscribed,
                                    &info.notifications,
                                    &self.backend.tx,
                                );
                                if info.is_subscribed {
                                    let member = crate::model::ChannelGroupMember {
                                        channel_id: cid.clone(),
                                        name: info.name.clone(),
                                        avatar_url: info.avatar_url.clone(),
                                    };
                                    self.draw_folder_button(ui, member, false);
                                }
                                if items.iter()
                                    .any(|it| it.playlist_browse_id.is_none())
                                {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(format!(
                                                    "{}  {}",
                                                    icon::PLAY,
                                                    crate::i18n::t("common.play_all")
                                                ))
                                                .font(theme::medium(12.5))
                                                .color(theme::text()),
                                            )
                                            .fill(theme::chip())
                                            .corner_radius(18),
                                        )
                                        .clicked()
                                    {
                                        self.play_all(&items, false, None);
                                    }
                                    let sh_label = crate::i18n::t("common.shuffle");
                                    let sh_text_w = ui.fonts_mut(|f| {
                                        f.layout_no_wrap(
                                            sh_label.to_owned(),
                                            theme::medium(12.5),
                                            theme::text(),
                                        )
                                        .size()
                                        .x
                                    });
                                    let sh_w = (sh_text_w + 44.0).max(88.0);
                                    let (sh_rect, sh_resp) = ui.allocate_exact_size(
                                        Vec2::new(sh_w, 30.0),
                                        Sense::click(),
                                    );
                                    if sh_resp.hovered() {
                                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                    }
                                    ui.painter().rect_filled(
                                        sh_rect,
                                        15.0,
                                        if sh_resp.hovered() {
                                            theme::chip_hover()
                                        } else {
                                            theme::chip()
                                        },
                                    );
                                    theme::draw_shuffle_icon(
                                        ui.painter(),
                                        pos2(sh_rect.left() + 17.0, sh_rect.center().y),
                                        14.0,
                                        theme::text(),
                                    );
                                    ui.painter().text(
                                        pos2(sh_rect.left() + 30.0, sh_rect.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        sh_label,
                                        theme::medium(12.5),
                                        theme::text(),
                                    );
                                    if sh_resp.clicked() {
                                        self.play_all(&items, true, None);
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

            if sortable {
                clicked_channel_chip = self.channel_sort.controls(
                    ui, &self.channel_chips, &mut self.channel_items, loading, cont.is_some(),
                );
            } else if search_active.is_empty() && !self.channel_chips.is_empty() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    for (idx, chip) in self.channel_chips.iter().enumerate() {
                        let (fill, text_col) = if chip.selected {
                            (
                                Color32::from_rgb(241, 241, 241),
                                Color32::from_rgb(15, 15, 15),
                            )
                        } else {
                            (theme::chip(), theme::text())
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
                            clicked_channel_chip = Some(ChannelAction::Chip(idx));
                        }
                    }
                });
                ui.add_space(12.0);
            }

            let active_is_home = search_active.is_empty()
                && !active_is_posts
                && !active_is_shorts
                && !self.channel_home_sections.is_empty();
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
                    grid_action = Some(crate::ui::cards::GridAction::LoadMore);
                }
            } else if active_is_home {
                let sections = self.channel_home_sections.clone();
                Self::draw_channel_home_sections(
                    ui,
                    &sections,
                    &cid_key,
                    &mut open_post_video,
                    &mut open_home_short,
                    &mut open_home_channel,
                    &mut open_home_playlist,
                    &mut open_home_posts_tab,
                );
            } else if active_is_shorts {
                grid_action = crate::ui::cards::draw_shorts_portrait_grid_body(
                    ui,
                    &heading,
                    &items,
                    loading,
                    cont.is_some(),
                );
            } else {
                grid_action = crate::ui::cards::draw_video_grid_body_with_shorts(
                    ui,
                    &heading,
                    &items,
                    loading,
                    cont.is_some(),
                    search_active.is_empty(),
                    &cid_key,
                );
            }
            if retry {
                retry_clicked = settings_pill_btn(ui, crate::i18n::t("common.retry"), None).clicked();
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
            theme::bg()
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
                                            theme::text_dim()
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
                                    self.channel_sort = Default::default();
                                    self.channel_items.clear();
                                    self.channel_posts.clear();
                                    self.channel_home_sections.clear();
                                    self.expanded_post_id = None;
                                    self.post_comments.clear();
                                    self.post_comments_next_token = None;
                                    self.channel_continuation = None;
                                    if cur_scroll_y > measured_header_h {
                                        sticky.pending_scroll_y = Some(measured_header_h);
                                    }
                                    let _ = self.backend.tx.send(Request::LoadChannel {
                                        request_id: self.channel_requests.begin(),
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
                                && icon_circle_button(
                                    ui,
                                    icon::X,
                                    13.0,
                                    crate::i18n::t("pages.channel.clear_search_tip"),
                                )
                            {
                                clear_search_requested = true;
                            }
                            let search_clicked = icon_circle_button(
                                ui,
                                icon::SEARCH,
                                14.0,
                                crate::i18n::t("pages.channel.search_tip"),
                            );
                            let te = ui.add_sized(
                                Vec2::new(190.0_f32.min(ui.available_width().max(90.0)), 28.0),
                                egui::TextEdit::singleline(&mut self.channel_search_input)
                                    .hint_text(crate::i18n::t("pages.channel.search_hint")),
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
                                    self.channel_sort = Default::default();
                                    self.channel_items.clear();
                                    self.channel_continuation = None;
                                    if cur_scroll_y > measured_header_h {
                                        sticky.pending_scroll_y = Some(measured_header_h);
                                    }
                                    let _ = self.backend.tx.send(Request::SearchChannel {
                                        request_id: self.channel_requests.begin(),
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
                self.channel_sort = Default::default();
                self.channel_items.clear();
                self.channel_posts.clear();
                self.channel_home_sections.clear();
                self.channel_continuation = None;
                if cur_scroll_y > measured_header_h {
                    sticky.pending_scroll_y = Some(measured_header_h);
                }
                let _ = self.backend.tx.send(Request::LoadChannel {
                    request_id: self.channel_requests.begin(),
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
            Stroke::new(1.0, theme::border()),
        );

        sticky.header_h = measured_header_h;
        sticky.tab_bar_h = measured_tab_bar_h;
        sticky.scroll_y = cur_scroll_y;
        ctx.data_mut(|d| d.insert_temp(sticky_id, sticky));

        if let (Some(action), Some(cid)) = (clicked_channel_chip, self.channel_id.as_ref()) {
            let (params, continuation) = match action {
                ChannelAction::ResetAudience => {
                    // Reload the tab itself. A filter continuation can only return
                    // more of the restricted audience, even when no All chip exists.
                    self.channel_chips.clear();
                    (tab_params.clone(), None)
                }
                ChannelAction::Chip(idx) => {
                    for (i, c) in self.channel_chips.iter_mut().enumerate() {
                        c.selected = i == idx;
                    }
                    let chip = &self.channel_chips[idx];
                    (chip.params.clone(), chip.continuation.clone())
                }
            };
            self.channel_items.clear();
            self.channel_continuation = None;
            let _ = self.backend.tx.send(Request::LoadChannel {
                request_id: self.channel_requests.begin(),
                channel_id: cid.clone(),
                params,
                continuation,
                append: false,
            });
        }

        // Never append the previous filter's page after starting a replacement request.
        // A transient failure must not spin on the grid's automatic LoadMore.
        let paused = retry && !retry_clicked && !self.channel_sort.load_all;
        if (self.channel_requests.loading() || cont.is_none() || paused)
            && matches!(grid_action, Some(crate::ui::cards::GridAction::LoadMore))
        {
            grid_action = None;
        }
        if !paused && cont.is_some() && !self.channel_requests.loading() && grid_action.is_none() {
            let remaining = scroll_out.content_size.y
                - (scroll_out.state.clamped_offset().y + scroll_out.inner_rect.height());
            if retry_clicked || remaining < 450.0 || (sortable && self.channel_sort.load_all) {
                grid_action = Some(crate::ui::cards::GridAction::LoadMore);
            }
        }

        let is_shorts_tab =
            search_active.is_empty() && active_tab_title.eq_ignore_ascii_case("Shorts");
        if let Some(vid) = open_post_video {
            self.open_video(vid);
            return;
        }
        if let Some((short_item, shelf_items)) = open_home_short {
            self.open_short(short_item, shelf_items);
            return;
        }
        if let Some((target_cid, target_name)) = open_home_channel {
            self.open_channel(target_cid, target_name);
            return;
        }
        if let Some((browse_id, title)) = open_home_playlist {
            self.open_playlist(browse_id, title);
            return;
        }
        if open_home_posts_tab {
            if let (Some(cid), Some(posts_tab)) = (
                self.channel_id.clone(),
                tabs.iter()
                    .find(|t| {
                        t.title.eq_ignore_ascii_case("Posts")
                            || t.title.eq_ignore_ascii_case("Community")
                            || t.title.eq_ignore_ascii_case("Postingan")
                            || t.title.eq_ignore_ascii_case("Komunitas")
                    })
                    .cloned(),
            ) {
                self.channel_search_active.clear();
                self.channel_tab_params = posts_tab.params.clone();
                self.channel_chips.clear();
                self.channel_sort = Default::default();
                self.channel_items.clear();
                self.channel_posts.clear();
                self.channel_home_sections.clear();
                self.expanded_post_id = None;
                self.post_comments.clear();
                self.post_comments_next_token = None;
                self.channel_continuation = None;
                let _ = self.backend.tx.send(Request::LoadChannel {
                    request_id: self.channel_requests.begin(),
                    channel_id: cid,
                    params: posts_tab.params,
                    continuation: None,
                    append: false,
                });
                return;
            }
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
                if let crate::ui::cards::GridAction::Open(ref it) = act {
                    if it.playlist_browse_id.is_none() {
                        self.open_short(it.clone(), items);
                        return;
                    }
                }
            }
            self.handle_grid_action(ctx, act, |app| {
                if let Some(cid) = app.channel_id.clone() {
                    if search_active.is_empty() {
                        let _ = app.backend.tx.send(Request::LoadChannel {
                            request_id: app.channel_requests.begin(),
                            channel_id: cid,
                            params: tab_params,
                            continuation: cont,
                            append: true,
                        });
                    } else {
                        let _ = app.backend.tx.send(Request::SearchChannel {
                            request_id: app.channel_requests.begin(),
                            channel_id: cid,
                            query: search_active,
                            continuation: cont,
                        });
                    }
                }
            });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_channel_home_sections(
        ui: &mut egui::Ui,
        sections: &[crate::model::ChannelHomeSection],
        channel_key: &str,
        open_video: &mut Option<VideoItem>,
        open_short: &mut Option<(VideoItem, Vec<VideoItem>)>,
        open_channel: &mut Option<(String, String)>,
        open_playlist: &mut Option<(String, String)>,
        open_posts_tab: &mut bool,
    ) {
        use crate::model::ChannelHomeSectionKind;

        let scroll_step = 480.0_f32;
        for (sec_idx, section) in sections.iter().enumerate() {
            match &section.kind {
                ChannelHomeSectionKind::Featured(feat) => {
                    let avail = ui.available_width().max(320.0);
                    let thumb_w = (avail * 0.36).clamp(240.0, 360.0);
                    let thumb_h = (thumb_w * 9.0 / 16.0).round();
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 18.0;
                        let trect = draw_thumbnail(
                            ui,
                            &feat.video.thumbnail_url,
                            &feat.video.duration_text,
                            Vec2::new(thumb_w, thumb_h),
                            10.0,
                            feat.video.watched_percent,
                        );
                        let resp = ui.interact(
                            trect,
                            ui.scope_id().with(("ch_home_feat", channel_key, sec_idx)),
                            Sense::click(),
                        );
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            ui.painter().rect_filled(
                                trect,
                                CornerRadius::same(10),
                                Color32::from_rgba_unmultiplied(0, 0, 0, 72),
                            );
                            ui.painter().text(
                                trect.center(),
                                egui::Align2::CENTER_CENTER,
                                icon::PLAY,
                                theme::medium(26.0),
                                Color32::WHITE,
                            );
                        }
                        if resp.clicked() {
                            *open_video = Some(feat.video.clone());
                        }
                        ui.vertical(|ui| {
                            ui.set_max_width((avail - thumb_w - 28.0).max(160.0));
                            let title_resp = ui.add(
                                egui::Label::new(
                                    RichText::new(&feat.video.title)
                                        .font(theme::semibold(16.0))
                                        .color(theme::text()),
                                )
                                .sense(Sense::click()),
                            );
                            if title_resp.hovered() {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            if title_resp.clicked() {
                                *open_video = Some(feat.video.clone());
                            }
                            let mut meta_parts = Vec::new();
                            if !feat.video.views_text.is_empty() {
                                meta_parts.push(feat.video.views_text.as_str());
                            }
                            if !feat.video.published_text.is_empty() {
                                meta_parts.push(feat.video.published_text.as_str());
                            }
                            if !meta_parts.is_empty() {
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(meta_parts.join(" · "))
                                        .font(theme::regular(12.5))
                                        .color(theme::text_dim()),
                                );
                            }
                            if !feat.description.is_empty() {
                                ui.add_space(8.0);
                                let snippet: String =
                                    feat.description.chars().take(320).collect();
                                let snippet = if feat.description.chars().count() > 320 {
                                    format!("{snippet}…")
                                } else {
                                    snippet
                                };
                                crate::ui::cards::draw_selectable_label(
                                    ui,
                                    ("ch_feat_desc", channel_key, sec_idx),
                                    &snippet,
                                    theme::regular(12.5),
                                    theme::text_dim(),
                                );
                            }
                        });
                    });
                }

                ChannelHomeSectionKind::Videos {
                    items,
                    play_all_playlist_id,
                } => {
                    let shelf_id = egui::Id::unique(("ch_home_vid_scroll", channel_key, sec_idx));
                    let mut target_x: Option<f32> = None;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        if !section.title.is_empty() {
                            ui.label(
                                RichText::new(&section.title)
                                    .font(theme::semibold(16.0))
                                    .color(theme::text()),
                            );
                        }
                        if let Some(pid) = play_all_playlist_id {
                            let btn = ui.add(
                                egui::Button::new(
                                    RichText::new(format!("{} Play all", icon::PLAY))
                                        .font(theme::medium(12.5))
                                        .color(theme::text()),
                                )
                                .fill(Color32::TRANSPARENT)
                                .corner_radius(CornerRadius::same(16)),
                            );
                            if btn.hovered() {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            if btn.clicked() {
                                *open_playlist = Some((pid.clone(), section.title.clone()));
                            }
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icon_circle_button(ui, icon::CHEVRON_RIGHT, 14.0, "Scroll right") {
                                let cur = ui
                                    .ctx()
                                    .data(|d| d.get_temp::<f32>(shelf_id))
                                    .unwrap_or(0.0);
                                target_x = Some(cur + scroll_step);
                            }
                            if icon_circle_button(ui, icon::CHEVRON_LEFT, 14.0, "Scroll left") {
                                let cur = ui
                                    .ctx()
                                    .data(|d| d.get_temp::<f32>(shelf_id))
                                    .unwrap_or(0.0);
                                target_x = Some((cur - scroll_step).max(0.0));
                            }
                        });
                    });
                    if !section.subtitle.is_empty() {
                        ui.label(
                            RichText::new(&section.subtitle)
                                .font(theme::regular(12.0))
                                .color(theme::text_dim()),
                        );
                    }
                    ui.add_space(8.0);
                    let drag_id = shelf_id.with("drag_x");
                    if target_x.is_none() {
                        target_x = ui.ctx().data_mut(|d| d.remove_temp::<f32>(drag_id));
                    }
                    let mut sa = ScrollArea::horizontal()
                        .id_salt(shelf_id)
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
                    if let Some(tx) = target_x {
                        sa = sa.horizontal_scroll_offset(tx);
                    }
                    let mut card_drag_dx = 0.0_f32;
                    let mut card_dragging = false;
                    let out = sa.show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 12.0;
                            let card_w = 236.0_f32;
                            let thumb_h = (card_w * 9.0 / 16.0).round();
                            for (i, vid) in items.iter().enumerate() {
                                ui.vertical(|ui| {
                                    ui.set_width(card_w);
                                    let trect = draw_thumbnail(
                                        ui,
                                        &vid.thumbnail_url,
                                        &vid.duration_text,
                                        Vec2::new(card_w, thumb_h),
                                        8.0,
                                        vid.watched_percent,
                                    );
                                    let r = ui.interact(
                                        trect,
                                        ui.scope_id().with(("ch_hv", channel_key, sec_idx, i)),
                                        Sense::click_and_drag(),
                                    );
                                    if r.dragged() {
                                        card_dragging = true;
                                        card_drag_dx += r.drag_delta().x;
                                        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                                    } else if r.hovered() {
                                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                    }
                                    if r.clicked() && !card_dragging {
                                        *open_video = Some(vid.clone());
                                    }
                                    ui.add_space(6.0);
                                    let title_r = ui.add(
                                        egui::Label::new(
                                            RichText::new(&vid.title)
                                                .font(theme::medium(13.0))
                                                .color(theme::text()),
                                        )
                                        .truncate()
                                        .sense(Sense::click_and_drag()),
                                    );
                                    if title_r.dragged() {
                                        card_dragging = true;
                                        card_drag_dx += title_r.drag_delta().x;
                                        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                                    } else if title_r.hovered() {
                                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                    }
                                    if title_r.clicked() && !card_dragging {
                                        *open_video = Some(vid.clone());
                                    }
                                    let mut meta = Vec::new();
                                    if !vid.views_text.is_empty() {
                                        meta.push(vid.views_text.as_str());
                                    }
                                    if !vid.published_text.is_empty() {
                                        meta.push(vid.published_text.as_str());
                                    }
                                    if !meta.is_empty() {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(meta.join(" · "))
                                                    .font(theme::regular(11.5))
                                                    .color(theme::text_dim()),
                                            )
                                            .truncate(),
                                        );
                                    }
                                });
                            }
                        });
                    });
                    if card_dragging && card_drag_dx != 0.0 {
                        let max_x = (out.content_size.x - out.inner_rect.width()).max(0.0);
                        let next_x = (out.state.clamped_offset().x - card_drag_dx).clamp(0.0, max_x);
                        ui.ctx().data_mut(|d| d.insert_temp(drag_id, next_x));
                        ui.ctx().request_repaint();
                    }
                    ui.ctx()
                        .data_mut(|d| d.insert_temp(shelf_id, out.state.clamped_offset().x));
                }

                ChannelHomeSectionKind::Shorts { items } => {
                    let shelf_id = egui::Id::unique(("ch_home_short_scroll", channel_key, sec_idx));
                    let mut target_x: Option<f32> = None;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let (sh_rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                        theme::draw_shorts_icon(
                            ui.painter(),
                            sh_rect.center(),
                            15.0,
                            Color32::from_rgb(255, 0, 51),
                        );
                        ui.label(
                            RichText::new(if section.title.is_empty() {
                                "Shorts"
                            } else {
                                &section.title
                            })
                            .font(theme::semibold(16.0))
                            .color(theme::text()),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icon_circle_button(ui, icon::CHEVRON_RIGHT, 14.0, "Scroll right") {
                                let cur = ui
                                    .ctx()
                                    .data(|d| d.get_temp::<f32>(shelf_id))
                                    .unwrap_or(0.0);
                                target_x = Some(cur + scroll_step);
                            }
                            if icon_circle_button(ui, icon::CHEVRON_LEFT, 14.0, "Scroll left") {
                                let cur = ui
                                    .ctx()
                                    .data(|d| d.get_temp::<f32>(shelf_id))
                                    .unwrap_or(0.0);
                                target_x = Some((cur - scroll_step).max(0.0));
                            }
                        });
                    });
                    ui.add_space(8.0);
                    let drag_id = shelf_id.with("drag_x");
                    if target_x.is_none() {
                        target_x = ui.ctx().data_mut(|d| d.remove_temp::<f32>(drag_id));
                    }
                    let mut sa = ScrollArea::horizontal()
                        .id_salt(shelf_id)
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
                    if let Some(tx) = target_x {
                        sa = sa.horizontal_scroll_offset(tx);
                    }
                    let mut card_drag_dx = 0.0_f32;
                    let mut card_dragging = false;
                    let out = sa.show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 12.0;
                            let card_w = 156.0;
                            let thumb_h = 276.0;
                            for (i, vid) in items.iter().enumerate() {
                                ui.vertical(|ui| {
                                    ui.set_width(card_w);
                                    let trect = draw_thumbnail(
                                        ui,
                                        &vid.thumbnail_url,
                                        "",
                                        Vec2::new(card_w, thumb_h),
                                        10.0,
                                        None,
                                    );
                                    let r = ui.interact(
                                        trect,
                                        ui.scope_id().with(("ch_hs", channel_key, sec_idx, i)),
                                        Sense::click_and_drag(),
                                    );
                                    if r.dragged() {
                                        card_dragging = true;
                                        card_drag_dx += r.drag_delta().x;
                                        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                                    } else if r.hovered() {
                                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                    }
                                    if r.clicked() && !card_dragging {
                                        *open_short = Some((vid.clone(), items.clone()));
                                    }
                                    ui.add_space(6.0);
                                    let title_r = ui.add(
                                        egui::Label::new(
                                            RichText::new(&vid.title)
                                                .font(theme::medium(12.5))
                                                .color(theme::text()),
                                        )
                                        .truncate()
                                        .sense(Sense::click_and_drag()),
                                    );
                                    if title_r.dragged() {
                                        card_dragging = true;
                                        card_drag_dx += title_r.drag_delta().x;
                                        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                                    } else if title_r.hovered() {
                                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                    }
                                    if title_r.clicked() && !card_dragging {
                                        *open_short = Some((vid.clone(), items.clone()));
                                    }
                                    if !vid.views_text.is_empty() {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&vid.views_text)
                                                    .font(theme::regular(11.5))
                                                    .color(theme::text_dim()),
                                            )
                                            .truncate(),
                                        );
                                    }
                                });
                            }
                        });
                    });
                    if card_dragging && card_drag_dx != 0.0 {
                        let max_x = (out.content_size.x - out.inner_rect.width()).max(0.0);
                        let next_x = (out.state.clamped_offset().x - card_drag_dx).clamp(0.0, max_x);
                        ui.ctx().data_mut(|d| d.insert_temp(drag_id, next_x));
                        ui.ctx().request_repaint();
                    }
                    ui.ctx()
                        .data_mut(|d| d.insert_temp(shelf_id, out.state.clamped_offset().x));
                }

                ChannelHomeSectionKind::Channels { channels } => {
                    if !section.title.is_empty() {
                        ui.label(
                            RichText::new(&section.title)
                                .font(theme::semibold(16.0))
                                .color(theme::text()),
                        );
                        ui.add_space(10.0);
                    }
                    ScrollArea::horizontal()
                        .id_salt(("ch_home_chs", channel_key, sec_idx))
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 24.0;
                                for (i, ch) in channels.iter().enumerate() {
                                    let card_resp = ui
                                        .vertical_centered(|ui| {
                                            ui.set_width(132.0);
                                            draw_avatar(
                                                ui,
                                                ch.avatar_url.as_deref(),
                                                &ch.title,
                                                84.0,
                                            );
                                            ui.add_space(6.0);
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&ch.title)
                                                        .font(theme::medium(13.0))
                                                        .color(theme::text()),
                                                )
                                                .truncate(),
                                            );
                                            if !ch.subscribers_text.is_empty() {
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(&ch.subscribers_text)
                                                            .font(theme::regular(11.5))
                                                            .color(theme::text_dim()),
                                                    )
                                                    .truncate(),
                                                );
                                            }
                                        })
                                        .response;
                                    let resp = ui.interact(
                                        card_resp.rect,
                                        ui.scope_id().with(("ch_hc", channel_key, sec_idx, i)),
                                        Sense::click(),
                                    );
                                    if resp.hovered() {
                                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                    }
                                    if resp.clicked() {
                                        *open_channel = Some((ch.id.clone(), ch.title.clone()));
                                    }
                                }
                            });
                        });
                }

                ChannelHomeSectionKind::Posts { posts } => {
                    let shelf_id = egui::Id::unique(("ch_home_post_scroll", channel_key, sec_idx));
                    let mut target_x: Option<f32> = None;
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(if section.title.is_empty() {
                                "Posts"
                            } else {
                                &section.title
                            })
                            .font(theme::semibold(16.0))
                            .color(theme::text()),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icon_circle_button(ui, icon::CHEVRON_RIGHT, 14.0, "Scroll right") {
                                let cur = ui
                                    .ctx()
                                    .data(|d| d.get_temp::<f32>(shelf_id))
                                    .unwrap_or(0.0);
                                target_x = Some(cur + 360.0);
                            }
                            if icon_circle_button(ui, icon::CHEVRON_LEFT, 14.0, "Scroll left") {
                                let cur = ui
                                    .ctx()
                                    .data(|d| d.get_temp::<f32>(shelf_id))
                                    .unwrap_or(0.0);
                                target_x = Some((cur - 360.0).max(0.0));
                            }
                        });
                    });
                    ui.add_space(8.0);
                    let mut sa = ScrollArea::horizontal()
                        .id_salt(shelf_id)
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
                    if let Some(tx) = target_x {
                        sa = sa.horizontal_scroll_offset(tx);
                    }
                    let out = sa.show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 12.0;
                            for (i, post) in posts.iter().enumerate() {
                                let card_w = 340.0;
                                let frame = Frame::new()
                                    .fill(theme::surface())
                                    .stroke(Stroke::new(1.0, theme::border()))
                                    .corner_radius(CornerRadius::same(12))
                                    .inner_margin(Margin::same(12))
                                    .show(ui, |ui| {
                                        ui.set_width(card_w - 24.0);
                                        ui.set_min_height(132.0);
                                        ui.vertical(|ui| {
                                            ui.horizontal(|ui| {
                                                draw_avatar(
                                                    ui,
                                                    post.author_avatar_url.as_deref(),
                                                    &post.author,
                                                    24.0,
                                                );
                                                ui.label(
                                                    RichText::new(&post.author)
                                                        .font(theme::medium(12.0))
                                                        .color(theme::text()),
                                                );
                                                if !post.published_text.is_empty() {
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "· {}",
                                                            post.published_text
                                                        ))
                                                        .font(theme::regular(11.5))
                                                        .color(theme::text_dim()),
                                                    );
                                                }
                                            });
                                            ui.add_space(6.0);
                                            ui.horizontal(|ui| {
                                                let has_img = !post.images.is_empty();
                                                let text_w = if has_img {
                                                    card_w - 24.0 - 104.0
                                                } else {
                                                    card_w - 24.0
                                                };
                                                let preview: String =
                                                    post.content.chars().take(130).collect();
                                                let preview = if post.content.chars().count() > 130
                                                {
                                                    format!("{preview}…")
                                                } else {
                                                    preview
                                                };
                                                ui.allocate_ui(
                                                    Vec2::new(text_w.max(120.0), 82.0),
                                                    |ui| {
                                                        ui.label(
                                                            RichText::new(preview)
                                                                .font(theme::regular(12.5))
                                                                .color(theme::text()),
                                                        );
                                                    },
                                                );
                                                if let Some(img_url) = post.images.first() {
                                                    draw_thumbnail(
                                                        ui,
                                                        img_url,
                                                        "",
                                                        Vec2::new(92.0, 92.0),
                                                        8.0,
                                                        None,
                                                    );
                                                }
                                            });
                                            ui.add_space(6.0);
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 6.0;
                                                let (lrect, _) = ui.allocate_exact_size(
                                                    Vec2::splat(14.0),
                                                    Sense::hover(),
                                                );
                                                theme::draw_thumbs_up(
                                                    ui.painter(),
                                                    lrect.center(),
                                                    12.0,
                                                    theme::text_dim(),
                                                    post.is_liked,
                                                );
                                                ui.label(
                                                    RichText::new(&post.likes_text)
                                                        .font(theme::regular(11.5))
                                                        .color(theme::text_dim()),
                                                );
                                                ui.add_space(6.0);
                                                let (crect, _) = ui.allocate_exact_size(
                                                    Vec2::splat(14.0),
                                                    Sense::hover(),
                                                );
                                                theme::draw_comment_icon(
                                                    ui.painter(),
                                                    crect.center(),
                                                    12.0,
                                                    theme::text_dim(),
                                                );
                                                ui.label(
                                                    RichText::new(&post.comments_text)
                                                        .font(theme::regular(11.5))
                                                        .color(theme::text_dim()),
                                                );
                                            });
                                        });
                                    });
                                let resp = ui.interact(
                                    frame.response.rect,
                                    ui.scope_id().with(("ch_hp", channel_key, sec_idx, i)),
                                    Sense::click(),
                                );
                                if resp.hovered() {
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                }
                                if resp.clicked() {
                                    *open_posts_tab = true;
                                }
                            }
                        });
                    });
                    ui.ctx()
                        .data_mut(|d| d.insert_temp(shelf_id, out.state.clamped_offset().x));
                }
            }

            if sec_idx + 1 < sections.len() {
                ui.add_space(16.0);
                let div_y = ui.cursor().top();
                ui.painter().line_segment(
                    [
                        pos2(ui.available_rect_before_wrap().left(), div_y),
                        pos2(ui.available_rect_before_wrap().right(), div_y),
                    ],
                    Stroke::new(1.0, theme::border()),
                );
                ui.add_space(16.0);
            }
        }
    }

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
                RichText::new(crate::i18n::t("pages.channel.no_posts"))
                    .font(theme::regular(13.5))
                    .color(theme::text_dim()),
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
                        .fill(theme::surface())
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
                                        .color(theme::text()),
                                );
                                if !post.published_text.is_empty() {
                                    ui.label(
                                        RichText::new(crate::region::localize_yt_meta(
                                            &post.published_text,
                                        ))
                                        .font(theme::regular(12.0))
                                        .color(theme::text_dim()),
                                    );
                                }
                                if post.is_members_only {
                                    crate::ui::cards::draw_members_badge(ui);
                                }
                            });

                            if !post.content.is_empty() {
                                ui.add_space(8.0);
                                crate::ui::cards::draw_selectable_label(
                                    ui,
                                    ("ch_post_body", &post.id),
                                    &post.content,
                                    theme::regular(13.5),
                                    theme::text(),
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
                                        theme::chip_hover()
                                    } else {
                                        theme::chip()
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
                                                    .color(theme::text()),
                                            )
                                            .wrap(),
                                        );
                                        if !vid.channel.is_empty() {
                                            ui.label(
                                                RichText::new(&vid.channel)
                                                    .font(theme::regular(12.0))
                                                    .color(theme::text_dim()),
                                            );
                                        }
                                        let meta = crate::ui::cards::join_meta(
                                            &vid.views_text,
                                            &vid.published_text,
                                        );
                                        if !meta.is_empty() {
                                            ui.label(
                                                RichText::new(meta)
                                                    .font(theme::regular(11.5))
                                                    .color(theme::text_dim()),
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
                                        theme::yt_blue().gamma_multiply(0.18)
                                    } else if presp.hovered() {
                                        theme::chip_hover()
                                    } else {
                                        theme::chip()
                                    };
                                    let border = if ch.selected {
                                        theme::yt_blue()
                                    } else {
                                        theme::border()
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
                                                theme::yt_blue().gamma_multiply(if ch.selected {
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
                                                theme::yt_blue()
                                            } else {
                                                theme::text_dim()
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
                                            .color(theme::text_dim()),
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
                                    theme::yt_blue()
                                } else {
                                    theme::text_dim()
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
                                if can_like
                    && lresp
                        .on_hover_text(crate::i18n::t("pages.channel.like_post_tip"))
                        .clicked()
                {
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
                                        RichText::new(crate::region::localize_yt_count(
                                            &post.likes_text,
                                        ))
                                        .font(theme::regular(12.5))
                                        .color(like_col),
                                    );
                                }

                                let c_lbl = if post.comments_text.is_empty() {
                                    if is_expanded {
                                        crate::i18n::t("pages.channel.hide_comments").to_owned()
                                    } else {
                                        crate::i18n::t("pages.channel.comments").to_owned()
                                    }
                                } else {
                                    crate::i18n::tf(
                                        "pages.channel.comments_count",
                                        &[("count", &post.comments_text)],
                                    )
                                };
                                let fill = if is_expanded {
                                    theme::yt_blue().gamma_multiply(0.22)
                                } else {
                                    theme::chip()
                                };
                                let text_col = if is_expanded {
                                    theme::yt_blue()
                                } else {
                                    theme::text()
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
                    ui.vertical_centered(|ui| {
                        ui.add_space(8.0);
                        ui.spinner();
                    });
                } else if has_more
            && settings_pill_btn(ui, crate::i18n::t("pages.channel.load_more_posts"), None)
                .clicked()
        {
                    load_more = true;
                }
            });
        });
        load_more
    }
}
