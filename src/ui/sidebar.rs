use egui::{
    Align, Align2, Color32, Frame, Layout, Margin, Rect, RichText, ScrollArea, Sense, Vec2, pos2,
};

use crate::backend::Request;
use crate::i18n;
use crate::theme::{self, icon};

use super::state::DownloadState;
use super::{Page, YtApp};

const SIDEBAR_DEFAULT_W: f32 = 208.0;
const SIDEBAR_MIN_W: f32 = 180.0;
const SIDEBAR_MAX_W: f32 = 360.0;

impl YtApp {
    pub(super) fn draw_sidebar(&mut self, ui: &mut egui::Ui) {
        let raw_t = ui.ctx().animate_bool_with_time(
            egui::Id::unique("sidebar_expand_anim"),
            self.sidebar_expanded,
            0.22,
        );
        let expand_t = theme::ease_out_cubic(raw_t);
        let screen_w = ui.ctx().content_rect().width();
        let max_allowed_w = (screen_w * 0.38).clamp(SIDEBAR_MIN_W, SIDEBAR_MAX_W);
        let expanded_w = self.sidebar_width.clamp(SIDEBAR_MIN_W, max_allowed_w);
        let width = 68.0 + (expanded_w - 68.0) * expand_t;

        let margin_right: i8 = if expand_t > 0.5 { 2 } else { 8 };
        let panel_resp = egui::Panel::left("sidebar")
            .resizable(false)
            .exact_size(width)
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(theme::chrome_bg())
                    .inner_margin(Margin {
                        left: 8,
                        right: margin_right,
                        top: 6,
                        bottom: 6,
                    }),
            )
            .show(ui, |ui| {
                let inner_w = (width - 8.0 - margin_right as f32).max(44.0);
                ui.set_width(inner_w);
                let clip = ui.clip_rect().intersect(ui.max_rect());
                ui.set_clip_rect(clip);

                // Keep the exact same subtle floating translucent scrollbar style as the rest of
                // the app, while allocating a 10px right lane so it never overlaps live badges.
                let mut inlist_subs_less_visible = false;
                let mut inlist_pl_less_visible = false;
                let scroll_scope = ui.scope(|ui| {
                    if expand_t > 0.5 {
                        let s = &mut ui.style_mut().spacing.scroll;
                        s.floating = true;
                        s.bar_width = 5.0;
                        s.floating_width = 6.0;
                        s.floating_allocated_width = 0.0;
                        s.bar_inner_margin = 3.0;
                        s.bar_outer_margin = 2.0;
                    }
                    ScrollArea::vertical()
                        .id_salt("sidebar_nav_scroll")
                        .auto_shrink([false, false])
                        .scroll_bar_visibility(if expand_t > 0.5 {
                            egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded
                        } else {
                            egui::scroll_area::ScrollBarVisibility::AlwaysHidden
                        })
                        .max_height((ui.available_height() - 32.0).max(160.0))
                        .show(ui, |ui| {
                            let scroll_clip = ui.clip_rect();
                            if expand_t > 0.5 {
                                let content_w = (inner_w - 12.0).max(44.0);
                                ui.set_width(content_w);
                            }
                        // Top primary navigation
                        if sidebar_item(
                            ui,
                            icon::HOUSE,
                            i18n::t("nav.home"),
                            i18n::t("nav.home_short"),
                            self.page == Page::Home,
                            expand_t,
                        ) {
                            self.navigate_home();
                            if self.home_items.is_empty() && !self.home_loading {
                                self.home_loading = true;
                                let _ = self.backend.tx.send(Request::LoadHome {
                                    requested_chip: None,
                                    params: None,
                                    continuation: None,
                                    append: false,
                                    auth_epoch: self.backend.auth_epoch(),
                                });
                            }
                        }

                        if (!self.hide_shorts || self.page == Page::Shorts)
                            && sidebar_item_painted(
                                ui,
                                i18n::t("nav.shorts"),
                                i18n::t("nav.shorts_short"),
                                self.page == Page::Shorts,
                                expand_t,
                                1.0,
                                |p, c, s, col| theme::draw_shorts_icon(p, c, s, col),
                            )
                        {
                            self.open_shorts_page();
                        }

                        if sidebar_item(
                            ui,
                            icon::RADIO,
                            i18n::t("nav.subscriptions"),
                            i18n::t("nav.subscriptions_short"),
                            self.page == Page::Subscriptions,
                            expand_t,
                        ) {
                            self.open_subscriptions_group(None);
                        }

                        if sidebar_item(
                            ui,
                            icon::COMPASS,
                            i18n::t("nav.trending"),
                            i18n::t("nav.trending_short"),
                            self.page == Page::Trending,
                            expand_t,
                        ) {
                            self.page = Page::Trending;
                            if self.trending_items.is_empty() && !self.trending_loading {
                                self.trending_loading = true;
                                let _ = self.backend.tx.send(Request::LoadExplore {
                                    category: self.explore_category,
                                });
                            }
                        }

                        let has_playing = self.watch.is_some() || self.has_any_bg_watch();
                        let tab_count = self.total_player_tabs();
                        let playing_lbl = if tab_count > 1 {
                            i18n::tf("nav.now_playing_tabs", &[("count", &tab_count.to_string())])
                        } else {
                            i18n::t("nav.now_playing").to_owned()
                        };
                        if has_playing
                            && sidebar_item(
                                ui,
                                icon::PLAY,
                                &playing_lbl,
                                i18n::t("nav.now_playing_short"),
                                self.page == Page::Watch,
                                expand_t,
                            )
                        {
                            if self.watch.is_none() {
                                if let Some(target_tab) = self.first_bg_watch_tab_idx() {
                                    self.switch_player_tab_to(target_tab);
                                }
                            }
                            self.page = Page::Watch;
                        }

                        // Collapsible Subscriptions section (like YouTube's "Subscription >")
                        if expand_t > 0.12 {
                            let sec_alpha = ((expand_t - 0.12) / 0.88).clamp(0.0, 1.0);
                            ui.add_space(6.0);
                            ui.separator();
                            ui.add_space(6.0);

                            let (open_all_subs, toggle_subs) = sidebar_section_header(
                                ui,
                                i18n::t("nav.subscriptions"),
                                self.page == Page::AllSubscriptions,
                                self.subs_list_open,
                                sec_alpha,
                                i18n::t("nav.manage_all_subscriptions"),
                                if self.subs_list_open {
                                    i18n::t("nav.hide_channels")
                                } else {
                                    i18n::t("nav.show_channels")
                                },
                            );
                            if open_all_subs {
                                self.open_all_subscriptions_page();
                            }
                            if toggle_subs {
                                self.subs_list_open = !self.subs_list_open;
                            }

                            let subs_anim = ui.ctx().animate_bool_with_time(
                                egui::Id::unique("sidebar_subs_list_anim"),
                                self.subs_list_open,
                                0.20,
                            );
                            let n_folders = if self.signed_in {
                                self.channel_groups.len()
                            } else {
                                0
                            };
                            if subs_anim > 0.01
                                && self.signed_in
                                && (!self.guide_channels.is_empty() || n_folders > 0)
                            {
                                let eased = theme::ease_out_cubic(subs_anim);
                                let list_alpha = sec_alpha * eased;
                                let limit = if self.subs_sidebar_expanded {
                                    self.guide_channels.len()
                                } else {
                                    7.min(self.guide_channels.len())
                                };
                                let has_more = self.guide_channels.len() > 7;
                                let folders_h = if n_folders > 0 {
                                    n_folders as f32 * 38.0 + 8.0
                                } else {
                                    0.0
                                };
                                let full_h = folders_h
                                    + limit as f32 * 38.0
                                    + if has_more { 42.0 } else { 0.0 };
                                let cur_h = full_h * eased;
                                let (acc_rect, _) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), cur_h),
                                    Sense::hover(),
                                );
                                let mut acc_ui =
                                    ui.new_child(egui::UiBuilder::new().max_rect(acc_rect));
                                let acc_clip = acc_ui.clip_rect().intersect(acc_rect);
                                acc_ui.set_clip_rect(acc_clip);
                                acc_ui.spacing_mut().item_spacing.y = 4.0;
                                acc_ui.add_space(2.0);

                                if n_folders > 0 {
                                    let folders: Vec<(String, String, usize)> = self
                                        .channel_groups
                                        .iter()
                                        .map(|g| (g.id.clone(), g.name.clone(), g.channels.len()))
                                        .collect();
                                    for (gid, name, count) in folders {
                                        let active = self.page == Page::Subscriptions
                                            && self.subs_group.as_deref() == Some(gid.as_str());
                                        if sidebar_folder_row(
                                            &mut acc_ui,
                                            &name,
                                            count,
                                            active,
                                            list_alpha,
                                        ) {
                                            self.open_subscriptions_group(Some(gid));
                                        }
                                    }
                                    acc_ui.add_space(4.0);
                                }

                                let chans: Vec<_> = self.guide_channels[..limit].to_vec();
                                for ch in chans {
                                    let active = self.page == Page::Channel
                                        && self.channel_id.as_deref()
                                            == Some(ch.browse_id.as_str());
                                    if sidebar_channel_row(
                                        &mut acc_ui,
                                        &ch.name,
                                        ch.avatar_url.as_deref(),
                                        ch.is_live,
                                        active,
                                        list_alpha,
                                    ) {
                                        self.open_channel(ch.browse_id, ch.name);
                                    }
                                }
                                if has_more {
                                    let row_top = acc_ui.cursor().top();
                                    if self.subs_sidebar_expanded
                                        && row_top >= scroll_clip.top() - 4.0
                                        && row_top + 28.0 <= scroll_clip.bottom()
                                    {
                                        inlist_subs_less_visible = true;
                                    }
                                    let toggle_lbl = if self.subs_sidebar_expanded {
                                        i18n::t("common.show_less")
                                    } else {
                                        i18n::t("common.show_more")
                                    };
                                    let toggle_ico = if self.subs_sidebar_expanded {
                                        icon::CHEVRON_UP
                                    } else {
                                        icon::CHEVRON_DOWN
                                    };
                                    if sidebar_item_alpha(
                                        &mut acc_ui,
                                        toggle_ico,
                                        toggle_lbl,
                                        "",
                                        false,
                                        expand_t,
                                        list_alpha,
                                    ) {
                                        self.subs_sidebar_expanded = !self.subs_sidebar_expanded;
                                    }
                                }
                            }

                            // Collapsible "You >" section (like YouTube's "Anda >")
                            ui.add_space(6.0);
                            ui.separator();
                            ui.add_space(6.0);

                            let (you_clicked, toggle_you) = sidebar_section_header(
                                ui,
                                i18n::t("nav.you"),
                                false,
                                self.you_section_open,
                                sec_alpha,
                                i18n::t("nav.toggle_you_menu"),
                                if self.you_section_open {
                                    i18n::t("nav.collapse_you")
                                } else {
                                    i18n::t("nav.expand_you")
                                },
                            );
                            if you_clicked || toggle_you {
                                self.you_section_open = !self.you_section_open;
                            }

                            let you_anim = ui.ctx().animate_bool_with_time(
                                egui::Id::unique("sidebar_you_anim"),
                                self.you_section_open,
                                0.20,
                            );
                            let pl_anim = ui.ctx().animate_bool_with_time(
                                egui::Id::unique("sidebar_playlists_anim"),
                                self.playlists_section_open,
                                0.18,
                            );
                            if you_anim > 0.01 {
                                let you_eased = theme::ease_out_cubic(you_anim);
                                let you_alpha = sec_alpha * you_eased;
                                let has_playlists = self.signed_in;
                                let has_playlist_items = !self.guide_playlists.is_empty();
                                let pl_limit = if self.playlists_sidebar_expanded {
                                    self.guide_playlists.len()
                                } else {
                                    4.min(self.guide_playlists.len())
                                };
                                let pl_has_more = self.guide_playlists.len() > 4;
                                let pl_full_h = if has_playlist_items {
                                    pl_limit as f32 * 40.0 + if pl_has_more { 42.0 } else { 0.0 }
                                } else {
                                    0.0
                                };
                                let pl_cur_h = if pl_anim > 0.01 {
                                    pl_full_h * theme::ease_out_cubic(pl_anim)
                                } else {
                                    0.0
                                };
                                let base_rows = 3usize
                                    + usize::from(self.signed_in)
                                    + usize::from(has_playlists);
                                let full_h = base_rows as f32 * 42.0 + pl_cur_h + 2.0;
                                let cur_h = full_h * you_eased;

                                let (acc_rect, _) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), cur_h),
                                    Sense::hover(),
                                );
                                let mut acc_ui =
                                    ui.new_child(egui::UiBuilder::new().max_rect(acc_rect));
                                let acc_clip = acc_ui.clip_rect().intersect(acc_rect);
                                acc_ui.set_clip_rect(acc_clip);
                                acc_ui.spacing_mut().item_spacing.y = 4.0;
                                acc_ui.add_space(2.0);

                                if sidebar_item_alpha(
                                    &mut acc_ui,
                                    icon::HISTORY,
                                    i18n::t("nav.history"),
                                    i18n::t("nav.history_short"),
                                    self.page == Page::History,
                                    expand_t,
                                    you_alpha,
                                ) {
                                    self.open_history_page();
                                }

                                if has_playlists {
                                    let pl_header_active = self.page == Page::Playlists
                                        || (self.page == Page::Playlist
                                            && self.active_playlist_id.as_deref() != Some("VLWL")
                                            && self.active_playlist_id.as_deref() != Some("VLLL"));
                                    let (open_pl_page, toggle_pl_list) = if has_playlist_items {
                                        sidebar_expandable_item(
                                            &mut acc_ui,
                                            icon::LIST_MUSIC,
                                            i18n::t("nav.playlists"),
                                            pl_header_active,
                                            self.playlists_section_open,
                                            you_alpha,
                                        )
                                    } else {
                                        (
                                            sidebar_item_alpha(
                                                &mut acc_ui,
                                                icon::LIST_MUSIC,
                                                i18n::t("nav.playlists"),
                                                i18n::t("nav.playlists_short"),
                                                pl_header_active,
                                                expand_t,
                                                you_alpha,
                                            ),
                                            false,
                                        )
                                    };
                                    if open_pl_page {
                                        self.page = Page::Playlists;
                                        let _ = self.backend.tx.send(Request::RefreshGuide);
                                    }
                                    if toggle_pl_list {
                                        self.playlists_section_open = !self.playlists_section_open;
                                    }

                                    if pl_anim > 0.01 {
                                        let pl_eased = theme::ease_out_cubic(pl_anim);
                                        let pl_alpha = you_alpha * pl_eased;
                                        let (pl_rect, _) = acc_ui.allocate_exact_size(
                                            Vec2::new(acc_ui.available_width(), pl_cur_h),
                                            Sense::hover(),
                                        );
                                        let mut pl_ui = acc_ui
                                            .new_child(egui::UiBuilder::new().max_rect(pl_rect));
                                        let pl_clip = pl_ui.clip_rect().intersect(pl_rect);
                                        pl_ui.set_clip_rect(pl_clip);
                                        pl_ui.spacing_mut().item_spacing.y = 4.0;

                                        let pls: Vec<_> =
                                            self.guide_playlists[..pl_limit].to_vec();
                                        for pl in pls {
                                            let active = self.page == Page::Playlist
                                                && self.active_playlist_id.as_deref()
                                                    == Some(pl.browse_id.as_str());
                                            if sidebar_playlist_item(
                                                &mut pl_ui,
                                                &pl.title,
                                                &pl.subtitle,
                                                pl.thumbnail_url.as_deref(),
                                                active,
                                                pl_alpha,
                                            ) {
                                                self.open_playlist(pl.browse_id, pl.title);
                                            }
                                        }
                                        if pl_has_more {
                                            let row_top = pl_ui.cursor().top();
                                            if self.playlists_sidebar_expanded
                                                && row_top >= scroll_clip.top() - 4.0
                                                && row_top + 28.0 <= scroll_clip.bottom()
                                            {
                                                inlist_pl_less_visible = true;
                                            }
                                            let toggle_lbl = if self.playlists_sidebar_expanded {
                                                i18n::t("common.show_less")
                                            } else {
                                                i18n::t("common.show_more")
                                            };
                                            let toggle_ico = if self.playlists_sidebar_expanded {
                                                icon::CHEVRON_UP
                                            } else {
                                                icon::CHEVRON_DOWN
                                            };
                                            if sidebar_item_alpha(
                                                &mut pl_ui,
                                                toggle_ico,
                                                toggle_lbl,
                                                "",
                                                false,
                                                expand_t,
                                                pl_alpha,
                                            ) {
                                                self.playlists_sidebar_expanded =
                                                    !self.playlists_sidebar_expanded;
                                            }
                                        }
                                    }
                                }

                                let wl_active = self.page == Page::Saved
                                    || (self.page == Page::Playlist
                                        && self.active_playlist_id.as_deref() == Some("VLWL"));
                                if sidebar_item_alpha(
                                    &mut acc_ui,
                                    icon::LIBRARY,
                                    i18n::t("nav.watch_later"),
                                    i18n::t("nav.watch_later_short"),
                                    wl_active,
                                    expand_t,
                                    you_alpha,
                                ) {
                                    if self.signed_in {
                                        self.open_playlist(
                                            "VLWL".to_owned(),
                                            i18n::t("nav.watch_later").to_owned(),
                                        );
                                    } else {
                                        self.page = Page::Saved;
                                    }
                                }

                                if self.signed_in {
                                    let liked_active = self.page == Page::Playlist
                                        && self.active_playlist_id.as_deref() == Some("VLLL");
                                    if sidebar_item_alpha(
                                        &mut acc_ui,
                                        icon::HEART,
                                        i18n::t("nav.liked_videos"),
                                        i18n::t("nav.liked_videos_short"),
                                        liked_active,
                                        expand_t,
                                        you_alpha,
                                    ) {
                                        self.open_playlist(
                                            "VLLL".to_owned(),
                                            i18n::t("nav.liked_videos").to_owned(),
                                        );
                                    }
                                }

                                let pending_dl_count = self
                                    .active_downloads
                                    .iter()
                                    .filter(|d| {
                                        matches!(
                                            d.state,
                                            DownloadState::Queued
                                                | DownloadState::Downloading
                                                | DownloadState::Paused
                                        )
                                    })
                                    .count();
                                let dl_label = if pending_dl_count == 0 {
                                    i18n::t("nav.downloads").to_owned()
                                } else {
                                    i18n::tf(
                                        "nav.downloads_active",
                                        &[("count", &pending_dl_count.to_string())],
                                    )
                                };
                                if sidebar_item_alpha(
                                    &mut acc_ui,
                                    icon::DOWNLOAD,
                                    &dl_label,
                                    i18n::t("nav.downloads_short"),
                                    self.page == Page::Downloads,
                                    expand_t,
                                    you_alpha,
                                ) {
                                    self.page = Page::Downloads;
                                }
                            }
                        } else {
                            // Collapsed mini-sidebar essentials
                            if sidebar_item(
                                ui,
                                icon::HISTORY,
                                i18n::t("nav.history"),
                                i18n::t("nav.history_short"),
                                self.page == Page::History,
                                expand_t,
                            ) {
                                self.open_history_page();
                            }
                            if self.signed_in
                                && sidebar_item(
                                    ui,
                                    icon::LIST_MUSIC,
                                    i18n::t("nav.playlists"),
                                    i18n::t("nav.playlists_short"),
                                    self.page == Page::Playlists,
                                    expand_t,
                                )
                            {
                                self.page = Page::Playlists;
                                let _ = self.backend.tx.send(Request::RefreshGuide);
                            }
                            let wl_active = self.page == Page::Saved
                                || (self.page == Page::Playlist
                                    && self.active_playlist_id.as_deref() == Some("VLWL"));
                            if sidebar_item(
                                ui,
                                icon::LIBRARY,
                                i18n::t("nav.watch_later"),
                                i18n::t("nav.watch_later_short"),
                                wl_active,
                                expand_t,
                            ) {
                                if self.signed_in {
                                    self.open_playlist(
                                        "VLWL".to_owned(),
                                        i18n::t("nav.watch_later").to_owned(),
                                    );
                                } else {
                                    self.page = Page::Saved;
                                }
                            }
                            if sidebar_item(
                                ui,
                                icon::DOWNLOAD,
                                i18n::t("nav.downloads"),
                                i18n::t("nav.downloads_short"),
                                self.page == Page::Downloads,
                                expand_t,
                            ) {
                                self.page = Page::Downloads;
                            }
                        }

                        ui.add_space(8.0);
                        ui.separator();
                        ui.add_space(8.0);

                        if sidebar_item(
                            ui,
                            icon::SETTINGS,
                            i18n::t("nav.settings"),
                            i18n::t("nav.settings_short"),
                            self.page == Page::Settings,
                            expand_t,
                        ) {
                            self.page = Page::Settings;
                        }
                    })
                });
                let scroll_viewport = scroll_scope.inner.inner_rect;
                let need_float_subs = expand_t > 0.65
                    && self.signed_in
                    && self.subs_list_open
                    && self.subs_sidebar_expanded
                    && self.guide_channels.len() > 7
                    && !inlist_subs_less_visible;
                let need_float_pl = expand_t > 0.65
                    && self.signed_in
                    && self.you_section_open
                    && self.playlists_section_open
                    && self.playlists_sidebar_expanded
                    && self.guide_playlists.len() > 7
                    && !inlist_pl_less_visible;
                let show_float_less = need_float_subs || need_float_pl;
                let float_t = ui.ctx().animate_bool_with_time(
                    egui::Id::unique("sidebar_floating_show_less_anim"),
                    show_float_less,
                    0.16,
                );
                if float_t > 0.01 && show_float_less {
                    let show_less_lbl = i18n::t("common.show_less");
                    let sl_tw = ui
                        .painter()
                        .layout_no_wrap(
                            show_less_lbl.to_owned(),
                            theme::semibold(12.0),
                            theme::text(),
                        )
                        .size()
                        .x;
                    let pill_w = (sl_tw + 44.0)
                        .max(108.0)
                        .min((scroll_viewport.width() - 16.0).max(84.0));
                    let pill_h = 28.0;
                    let pill_rect = Rect::from_center_size(
                        pos2(
                            scroll_viewport.center().x - 3.0,
                            (scroll_viewport.bottom() - 18.0 + (1.0 - float_t) * 10.0)
                                .max(scroll_viewport.top() + 20.0),
                        ),
                        Vec2::new(pill_w, pill_h),
                    );
                    let resp = ui.interact(
                        pill_rect,
                        egui::Id::unique("sidebar_floating_show_less_btn"),
                        Sense::click(),
                    );
                    let hov = ui.ctx().animate_bool_with_time(
                        egui::Id::unique("sidebar_floating_show_less_hov"),
                        resp.hovered(),
                        0.12,
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    let bg_a = ((228.0 + 22.0 * hov) * float_t).round() as u8;
                    ui.painter().rect_filled(
                        pill_rect.expand(1.5),
                        15.5,
                        Color32::from_black_alpha((95.0 * float_t).round() as u8),
                    );
                    ui.painter().rect_filled(
                        pill_rect,
                        14.0,
                        Color32::from_rgba_unmultiplied(38, 38, 42, bg_a),
                    );
                    ui.painter().rect_stroke(
                        pill_rect,
                        14.0,
                        egui::Stroke::new(
                            1.0,
                            Color32::from_white_alpha(((34.0 + 36.0 * hov) * float_t).round() as u8),
                        ),
                        egui::StrokeKind::Inside,
                    );
                    let fg = theme::text().gamma_multiply(float_t);
                    theme::draw_icon_centered(
                        ui.painter(),
                        pos2(pill_rect.left() + 18.0, pill_rect.center().y),
                        icon::CHEVRON_UP,
                        13.0,
                        fg,
                    );
                    let max_sl_w = (pill_rect.width() - 39.0).max(20.0);
                    let disp_sl = truncate_text(ui, show_less_lbl, theme::semibold(12.0), max_sl_w);
                    ui.painter().text(
                        pos2(pill_rect.left() + 31.0, pill_rect.center().y),
                        Align2::LEFT_CENTER,
                        disp_sl,
                        theme::semibold(12.0),
                        fg,
                    );
                    let tip = if need_float_subs {
                        i18n::t("nav.collapse_subs_list")
                    } else {
                        i18n::t("nav.collapse_playlists_list")
                    };
                    if resp.on_hover_text(tip).clicked() {
                        if need_float_subs {
                            self.subs_sidebar_expanded = false;
                        }
                        if need_float_pl {
                            self.playlists_sidebar_expanded = false;
                        }
                    }
                }

                if self.mpv.is_none() && !self.libmpv_installed && crate::mpv::LIBMPV_AUTO_DOWNLOAD {
                    ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                        if expand_t > 0.35 {
                            let a = ((expand_t - 0.35) / 0.65).clamp(0.0, 1.0);
                            let label = if self.downloading_mpv {
                                let (_, _, compact_lbl) = self.libmpv_download_progress_ui();
                                format!(
                                    "● {}",
                                    i18n::tf("nav.installing_libmpv", &[("progress", &compact_lbl)])
                                )
                            } else {
                                format!("● {}", i18n::t("nav.install_libmpv"))
                            };
                            let r = ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(label)
                                            .font(theme::medium(11.5))
                                            .color(
                                                Color32::from_rgb(255, 185, 85).gamma_multiply(a),
                                            ),
                                    )
                                    .fill(Color32::from_rgb(38, 30, 18).gamma_multiply(a)),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                            if r.clicked() && !self.downloading_mpv {
                                self.start_libmpv_download();
                            }
                        }
                    });
                }
            });

        // Subtle draggable resize handle along the right edge of the expanded sidebar
        // (matches the Watch right-panel pill splitter — no full-height blue border line).
        if self.sidebar_expanded && expand_t > 0.95 {
            let panel_rect = panel_resp.response.rect;
            egui::Area::new(egui::Id::unique("sidebar_resize_handle"))
                .order(egui::Order::Foreground)
                .fixed_pos(pos2(panel_rect.right() - 2.0, panel_rect.top()))
                .interactable(true)
                .show(ui.ctx(), |ui| {
                    let (handle_rect, resp) = ui.allocate_exact_size(
                        Vec2::new(6.0, panel_rect.height().max(40.0)),
                        Sense::click_and_drag(),
                    );
                    let hot = resp.hovered() || resp.dragged();
                    if hot {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                    }
                    let pill_t = ui.ctx().animate_bool_with_time(
                        egui::Id::unique("sidebar_resize_pill_anim"),
                        hot,
                        0.12,
                    );
                    if pill_t > 0.01 {
                        let pill_h = 48.0_f32.min(handle_rect.height() * 0.35);
                        let pill =
                            Rect::from_center_size(handle_rect.center(), Vec2::new(3.0, pill_h));
                        let alpha = if resp.dragged() { 140.0 } else { 95.0 };
                        ui.painter().rect_filled(
                            pill,
                            1.5,
                            Color32::from_white_alpha((alpha * pill_t).round() as u8),
                        );
                    }
                    if resp.dragged() {
                        if let Some(ptr) = ui.ctx().pointer_interact_pos() {
                            self.sidebar_width =
                                (ptr.x - panel_rect.left()).clamp(SIDEBAR_MIN_W, max_allowed_w);
                        }
                    }
                    if resp.double_clicked() {
                        self.sidebar_width = SIDEBAR_DEFAULT_W;
                    }
                    let _ = resp.on_hover_text(i18n::t("nav.resize_sidebar_tip"));
                });
        }
    }

    pub(super) fn open_subscriptions_feed(&mut self) {
        self.page = Page::Subscriptions;
        if self.signed_in && self.subs_items.is_empty() && !self.subs_loading {
            self.subs_loading = true;
            let _ = self
                .backend
                .tx
                .send(Request::LoadSubscriptions { continuation: None });
        }
    }

    pub(super) fn open_all_subscriptions_page(&mut self) {
        self.page = Page::AllSubscriptions;
        if self.signed_in && self.all_subs_channels.is_empty() && !self.all_subs_loading {
            self.all_subs_loading = true;
            let _ = self.backend.tx.send(Request::LoadSubscribedChannels {
                params: None,
                continuation: None,
                append: false,
            });
        }
    }

    pub(super) fn open_history_page(&mut self) {
        self.page = Page::History;
        if self.signed_in && self.sync_history && !self.remote_history_loading {
            self.remote_history_loading = true;
            let _ = self.backend.tx.send(Request::LoadHistory {
                query: None,
                continuation: None,
            });
        }
    }
}

fn sidebar_section_header(
    ui: &mut egui::Ui,
    title: &str,
    active: bool,
    is_open: bool,
    alpha: f32,
    header_tip: &str,
    toggle_tip: &str,
) -> (bool, bool) {
    let w = ui.available_width();
    let (row_rect, _) = ui.allocate_exact_size(Vec2::new(w, 32.0), Sense::hover());
    let main_rect = Rect::from_min_max(row_rect.min, pos2(row_rect.right() - 28.0, row_rect.bottom()));
    let chev_rect = Rect::from_min_max(pos2(row_rect.right() - 28.0, row_rect.top()), row_rect.max);

    let main_resp = ui.interact(main_rect, ui.scope_id().with((title, "hdr")), Sense::click());
    let chev_resp = ui.interact(chev_rect, ui.scope_id().with((title, "chev")), Sense::click());

    let main_hov = ui
        .ctx()
        .animate_bool_with_time(main_resp.id, main_resp.hovered(), 0.12);
    let chev_hov = ui
        .ctx()
        .animate_bool_with_time(chev_resp.id, chev_resp.hovered(), 0.12);

    if main_resp.hovered() || chev_resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    if active {
        ui.painter().rect_filled(main_rect, 8.0, theme::chip());
    } else if main_hov > 0.01 {
        ui.painter().rect_filled(
            main_rect,
            8.0,
            theme::chip_hover().gamma_multiply(0.65).gamma_multiply(main_hov * alpha),
        );
    }
    if chev_hov > 0.01 {
        ui.painter().circle_filled(
            chev_rect.center(),
            12.0,
            theme::hover_overlay((24.0 * chev_hov * alpha) as u8),
        );
    }

    let text_col = if active { theme::text() } else { theme::text() }.gamma_multiply(alpha);
    let max_hdr_w = (main_rect.width() - 18.0).max(16.0);
    let disp_title = truncate_text(ui, title, theme::semibold(13.5), max_hdr_w);
    ui.painter().text(
        pos2(main_rect.left() + 10.0, main_rect.center().y),
        Align2::LEFT_CENTER,
        disp_title,
        theme::semibold(13.5),
        text_col,
    );

    let chev_ico = if is_open {
        icon::CHEVRON_DOWN
    } else {
        icon::CHEVRON_RIGHT
    };
    theme::draw_icon_centered(
        ui.painter(),
        chev_rect.center(),
        chev_ico,
        14.0,
        theme::text_dim().gamma_multiply(alpha),
    );

    let open_clicked = main_resp.on_hover_text(header_tip).clicked();
    let toggle_clicked = chev_resp.on_hover_text(toggle_tip).clicked();
    (open_clicked, toggle_clicked)
}

fn sidebar_expandable_item(
    ui: &mut egui::Ui,
    ico: char,
    label: &str,
    active: bool,
    is_open: bool,
    alpha: f32,
) -> (bool, bool) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 38.0), Sense::hover());
    let main_rect = Rect::from_min_max(rect.min, pos2(rect.right() - 28.0, rect.bottom()));
    let chev_rect = Rect::from_min_max(pos2(rect.right() - 28.0, rect.top()), rect.max);

    let main_resp = ui.interact(main_rect, ui.scope_id().with((label, "pl_main")), Sense::click());
    let chev_resp = ui.interact(chev_rect, ui.scope_id().with((label, "pl_chev")), Sense::click());

    let hover_t = ui
        .ctx()
        .animate_bool_with_time(main_resp.id, main_resp.hovered(), 0.12);
    let chev_hov = ui
        .ctx()
        .animate_bool_with_time(chev_resp.id, chev_resp.hovered(), 0.12);
    if main_resp.hovered() || chev_resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let fill = if active {
        theme::chip().gamma_multiply(alpha)
    } else if hover_t > 0.01 {
        theme::chip_hover().gamma_multiply(0.65).gamma_multiply(hover_t * alpha)
    } else {
        Color32::TRANSPARENT
    };
    if fill != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, 10.0, fill);
    }
    if chev_hov > 0.01 {
        ui.painter().circle_filled(
            chev_rect.center(),
            12.0,
            theme::hover_overlay((24.0 * chev_hov * alpha) as u8),
        );
    }
    let col = if active { theme::text() } else { theme::text() }.gamma_multiply(alpha);
    theme::draw_icon_centered(
        ui.painter(),
        pos2(rect.left() + 22.0, rect.center().y),
        ico,
        17.0,
        col,
    );
    let lbl_font = if active {
        theme::semibold(13.5)
    } else {
        theme::regular(13.5)
    };
    let max_lbl_w = (main_rect.width() - 52.0).max(16.0);
    let disp_lbl = truncate_text(ui, label, lbl_font.clone(), max_lbl_w);
    let was_truncated = disp_lbl != label;
    ui.painter().text(
        pos2(rect.left() + 46.0, rect.center().y),
        Align2::LEFT_CENTER,
        disp_lbl,
        lbl_font,
        col,
    );
    let chev = if is_open {
        icon::CHEVRON_DOWN
    } else {
        icon::CHEVRON_RIGHT
    };
    theme::draw_icon_centered(
        ui.painter(),
        chev_rect.center(),
        chev,
        13.0,
        theme::text_dim().gamma_multiply(alpha),
    );
    (
        if was_truncated {
            main_resp.on_hover_text(label).clicked()
        } else {
            main_resp.clicked()
        },
        chev_resp
            .on_hover_text(if is_open {
                "Collapse list"
            } else {
                "Expand list"
            })
            .clicked(),
    )
}

fn sidebar_playlist_item(
    ui: &mut egui::Ui,
    title: &str,
    subtitle: &str,
    thumbnail_url: Option<&str>,
    active: bool,
    alpha: f32,
) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 36.0), Sense::click());
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let bg = if active {
        theme::chip().gamma_multiply(alpha)
    } else if hover_t > 0.01 {
        theme::chip_hover().gamma_multiply(0.65).gamma_multiply(hover_t * alpha)
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, 10.0, bg);
    }

    let text_col = if active { theme::text() } else { theme::text() }.gamma_multiply(alpha);
    if let Some(thumb) = thumbnail_url.filter(|u| !u.is_empty()) {
        if alpha > 0.15 {
            let thumb_rect = Rect::from_min_size(
                pos2(rect.left() + 10.0, rect.center().y - 8.0),
                Vec2::new(24.0, 16.0),
            );
            theme::paint_image_rounded(ui, thumb, thumb_rect, 4);
            if alpha < 0.98 {
                ui.painter().rect_filled(
                    thumb_rect,
                    4.0,
                    theme::bg().gamma_multiply(1.0 - alpha),
                );
            }
        }
    } else {
        theme::draw_icon_centered(
            ui.painter(),
            pos2(rect.left() + 22.0, rect.center().y),
            icon::LIST_MUSIC,
            16.5,
            text_col,
        );
    }
    let max_text_w = (rect.width() - 52.0).max(20.0);
    let display = truncate_text(ui, title, theme::regular(13.0), max_text_w);
    ui.painter().text(
        pos2(rect.left() + 44.0, rect.center().y),
        Align2::LEFT_CENTER,
        display,
        if active {
            theme::semibold(13.0)
        } else {
            theme::regular(13.0)
        },
        text_col,
    );
    let tip = if subtitle.is_empty() {
        title.to_owned()
    } else {
        format!("{title} · {subtitle}")
    };
    resp.on_hover_text(tip).clicked()
}

fn sidebar_channel_row(
    ui: &mut egui::Ui,
    name: &str,
    avatar_url: Option<&str>,
    is_live: bool,
    active: bool,
    alpha: f32,
) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 34.0), Sense::click());
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let fill = if active {
        theme::chip()
    } else if hover_t > 0.01 {
        theme::chip_hover().gamma_multiply(0.65).gamma_multiply(hover_t)
    } else {
        Color32::TRANSPARENT
    };
    if fill != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, 9.0, fill);
    }
    let av_rect =
        Rect::from_center_size(pos2(rect.left() + 20.0, rect.center().y), Vec2::splat(22.0));
    if let Some(u) = avatar_url {
        theme::paint_image_rounded(ui, u, av_rect, 11);
    } else {
        let initial = name.chars().next().unwrap_or('Y').to_ascii_uppercase();
        ui.painter().circle_filled(
            av_rect.center(),
            11.0,
            Color32::from_rgb(56, 56, 64).gamma_multiply(alpha),
        );
        ui.painter().text(
            av_rect.center(),
            Align2::CENTER_CENTER,
            initial.to_string(),
            theme::semibold(10.0),
            Color32::WHITE.gamma_multiply(alpha),
        );
    }
    let max_text_w = (rect.width() - 58.0).max(24.0);
    let display = truncate_text(ui, name, theme::regular(12.8), max_text_w);
    ui.painter().text(
        pos2(rect.left() + 40.0, rect.center().y),
        Align2::LEFT_CENTER,
        display,
        if active {
            theme::semibold(12.8)
        } else {
            theme::regular(12.8)
        },
        if active { theme::text() } else { theme::text() }.gamma_multiply(alpha),
    );
    if is_live {
        theme::draw_icon_centered(
            ui.painter(),
            pos2(rect.right() - 12.0, rect.center().y),
            icon::RADIO,
            12.5,
            theme::YT_RED.gamma_multiply(alpha),
        );
    }
    resp.clicked()
}

fn sidebar_folder_row(
    ui: &mut egui::Ui,
    name: &str,
    count: usize,
    active: bool,
    alpha: f32,
) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 34.0), Sense::click());
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let fill = if active {
        theme::chip()
    } else if hover_t > 0.01 {
        theme::chip_hover().gamma_multiply(0.65).gamma_multiply(hover_t)
    } else {
        Color32::TRANSPARENT
    };
    if fill != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, 9.0, fill.gamma_multiply(alpha));
    }
    theme::draw_icon_centered(
        ui.painter(),
        pos2(rect.left() + 20.0, rect.center().y),
        icon::FOLDER_OPEN,
        15.0,
        if active { theme::yt_blue() } else { theme::text_dim() }.gamma_multiply(alpha),
    );
    let count_txt = count.to_string();
    let count_w = ui
        .painter()
        .layout_no_wrap(count_txt.clone(), theme::medium(11.5), theme::text_dim())
        .size()
        .x;
    let max_text_w = (rect.width() - 58.0 - count_w).max(24.0);
    let display = truncate_text(ui, name, theme::regular(12.8), max_text_w);
    ui.painter().text(
        pos2(rect.left() + 40.0, rect.center().y),
        Align2::LEFT_CENTER,
        display,
        if active {
            theme::semibold(12.8)
        } else {
            theme::regular(12.8)
        },
        if active { theme::text() } else { theme::text() }.gamma_multiply(alpha),
    );
    ui.painter().text(
        pos2(rect.right() - 10.0, rect.center().y),
        Align2::RIGHT_CENTER,
        count_txt,
        theme::medium(11.5),
        theme::text_dim().gamma_multiply(alpha),
    );
    resp.on_hover_text(format!("{name} folder feed")).clicked()
}

fn sidebar_item(
    ui: &mut egui::Ui,
    ico: char,
    label: &str,
    short_label: &str,
    active: bool,
    expand_t: f32,
) -> bool {
    sidebar_item_alpha(ui, ico, label, short_label, active, expand_t, 1.0)
}

fn sidebar_item_alpha(
    ui: &mut egui::Ui,
    ico: char,
    label: &str,
    short_label: &str,
    active: bool,
    expand_t: f32,
    alpha: f32,
) -> bool {
    sidebar_item_painted(ui, label, short_label, active, expand_t, alpha, |p, c, s, col| {
        theme::draw_icon_centered(p, c, ico, s, col);
    })
}

fn sidebar_item_painted(
    ui: &mut egui::Ui,
    label: &str,
    short_label: &str,
    active: bool,
    expand_t: f32,
    alpha: f32,
    paint_icon: impl FnOnce(&egui::Painter, egui::Pos2, f32, Color32),
) -> bool {
    let w = ui.available_width();
    let h = 56.0 + (38.0 - 56.0) * expand_t;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let fill = if active {
        theme::chip().gamma_multiply(alpha)
    } else if hover_t > 0.01 {
        theme::chip_hover().gamma_multiply(0.65).gamma_multiply(hover_t * alpha)
    } else {
        Color32::TRANSPARENT
    };
    if fill != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, 10.0, fill);
    }

    let col = if active { theme::text() } else { theme::text() }.gamma_multiply(alpha);

    // Smoothly interpolate icon position from mini centered-top to expanded left-aligned
    let mini_x = rect.center().x;
    let exp_x = rect.left() + 22.0;
    let icon_x = mini_x + (exp_x - mini_x) * expand_t;

    let has_short = !short_label.is_empty();
    let mini_y = if has_short {
        rect.center().y - 7.0
    } else {
        rect.center().y
    };
    let exp_y = rect.center().y;
    let icon_y = mini_y + (exp_y - mini_y) * expand_t;
    let icon_size = 18.5 + (17.0 - 18.5) * expand_t;

    paint_icon(ui.painter(), pos2(icon_x, icon_y), icon_size, col);

    // Mini label underneath icon when collapsed
    if has_short && expand_t < 0.35 {
        let mini_alpha = (1.0 - expand_t / 0.35).clamp(0.0, 1.0);
        let disp_short = truncate_text(ui, short_label, theme::medium(9.8), (rect.width() - 4.0).max(14.0));
        ui.painter().text(
            pos2(rect.center().x, rect.center().y + 13.0),
            Align2::CENTER_CENTER,
            disp_short,
            theme::medium(9.8),
            col.gamma_multiply(mini_alpha),
        );
    }

    // Expanded label sliding and fading in smoothly
    let mut expanded_truncated = false;
    if expand_t > 0.18 {
        let label_alpha = ((expand_t - 0.18) / 0.65).clamp(0.0, 1.0);
        let lbl_font = if active {
            theme::semibold(13.5)
        } else {
            theme::regular(13.5)
        };
        let max_w = (rect.width() - 54.0).max(16.0);
        let disp = truncate_text(ui, label, lbl_font.clone(), max_w);
        expanded_truncated = disp != label;
        ui.painter().text(
            pos2(rect.left() + 46.0, rect.center().y),
            Align2::LEFT_CENTER,
            disp,
            lbl_font,
            col.gamma_multiply(label_alpha),
        );
    }

    if expand_t < 0.4 || expanded_truncated {
        resp.on_hover_text(label).clicked()
    } else {
        resp.clicked()
    }
}

fn truncate_text(ui: &egui::Ui, text: &str, font: egui::FontId, max_w: f32) -> String {
    let fits = |s: &str| {
        ui.painter()
            .layout_no_wrap(s.to_owned(), font.clone(), theme::text())
            .size()
            .x
            <= max_w
    };
    if fits(text) {
        return text.to_owned();
    }
    let mut display = text.to_owned();
    while display.chars().count() > 1 {
        display.pop();
        let cand = format!("{}…", display.trim_end());
        if fits(&cand) {
            return cand;
        }
    }
    let cand = format!("{}…", display.trim_end());
    if fits(&cand) {
        cand
    } else {
        "…".to_owned()
    }
}
