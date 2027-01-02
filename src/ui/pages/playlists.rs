use egui::{
    Align, Color32, CornerRadius, CursorIcon, Frame, Layout, Margin, Rect, RichText, ScrollArea,
    Sense, Stroke, Vec2, pos2,
};

use crate::backend::Request;
use crate::model::{
    PlaylistPrivacy, PlaylistSortMode, PlaylistSummary, PlaylistsLibraryFilter, VideoItem,
};
use crate::theme::{self, icon};
use crate::ui::cards::{draw_thumbnail, icon_circle_button};
use crate::ui::{Page, YtApp};
use super::settings::settings_pill_btn;

impl YtApp {
    pub(in crate::ui) fn draw_playlists_library_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let filtered = filter_playlists_library(
            &self.guide_playlists,
            self.playlists_filter,
            &self.playlists_search,
            self.account_name.as_deref(),
        );
        let search_active = !self.playlists_search.trim().is_empty();

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(crate::i18n::t("nav.playlists"))
                    .font(theme::bold(22.0))
                    .color(theme::text()),
            );
            ui.add_space(6.0);
            if !self.guide_playlists.is_empty() {
                let count_lbl = if search_active || self.playlists_filter != PlaylistsLibraryFilter::RecentlyAdded {
                    let shown = filtered.len().to_string();
                    let total = self.guide_playlists.len().to_string();
                    crate::i18n::tf(
                        "pages.subs.count_filtered",
                        &[("shown", &shown), ("total", &total)],
                    )
                } else {
                    format!("({})", self.guide_playlists.len())
                };
                ui.label(
                    RichText::new(count_lbl)
                        .font(theme::medium(14.0))
                        .color(theme::text_dim()),
                );
            }
            if self.signed_in {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(crate::i18n::t("pages.playlists.new_playlist_btn"))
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
                    ui.add_space(6.0);
                    let (rrect, rresp) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
                    let rhov = ui
                        .ctx()
                        .animate_bool_with_time(rresp.id, rresp.hovered(), 0.12);
                    if rresp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if rhov > 0.01 {
                        ui.painter().circle_filled(
                            rrect.center(),
                            15.5,
                            Color32::from_white_alpha((26.0 * rhov) as u8),
                        );
                    }
                    theme::draw_refresh_icon(ui.painter(), rrect.center(), 14.5, theme::text());
                    if rresp
                        .on_hover_text(crate::i18n::t("pages.playlists.refresh_tip"))
                        .clicked()
                    {
                        let _ = self.backend.tx.send(Request::RefreshGuide);
                        self.toast(crate::i18n::t("pages.playlists.refreshing_toast"));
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
                    (theme::chip(), theme::text())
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
                        RichText::new(format!(
                            "{}  {}",
                            icon::LIBRARY,
                            crate::i18n::t("nav.watch_later")
                        ))
                        .font(theme::medium(12.5)),
                    )
                    .fill(theme::chip())
                    .corner_radius(16),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                if self.signed_in {
                    self.open_playlist(
                        "VLWL".to_owned(),
                        crate::i18n::t("nav.watch_later").to_owned(),
                    );
                } else {
                    self.page = Page::Saved;
                }
            }
            if self.signed_in
                && ui
                    .add(
                        egui::Button::new(
                            RichText::new(format!(
                                "{}  {}",
                                icon::HEART,
                                crate::i18n::t("nav.liked_videos")
                            ))
                            .font(theme::medium(12.5)),
                        )
                        .fill(theme::chip())
                        .corner_radius(16),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
            {
                self.open_playlist(
                    "VLLL".to_owned(),
                    crate::i18n::t("nav.liked_videos").to_owned(),
                );
            }

            if self.signed_in && !self.guide_playlists.is_empty() {
                ui.add_space(6.0);
                ui.add_sized(
                    Vec2::new(200.0, 28.0),
                    egui::TextEdit::singleline(&mut self.playlists_search)
                        .hint_text(crate::i18n::t("pages.playlists.filter_hint")),
                );
                if search_active
                    && icon_circle_button(
                        ui,
                        icon::X,
                        13.0,
                        crate::i18n::t("pages.subs.clear_filter"),
                    )
                {
                    self.playlists_search.clear();
                }
            }
        });
        ui.add_space(14.0);

        if !self.signed_in {
            ui.label(
                RichText::new(crate::i18n::t("pages.playlists.guest_notice"))
                    .font(theme::regular(13.5))
                    .color(theme::text_dim()),
            );
            return;
        }
        if self.guide_playlists.is_empty() {
            ui.label(
                RichText::new(crate::i18n::t("pages.playlists.empty_library"))
                    .font(theme::regular(13.5))
                    .color(theme::text_dim()),
            );
            ui.add_space(10.0);
            if settings_pill_btn(ui, crate::i18n::t("common.refresh"), None)
                .on_hover_text(crate::i18n::t("pages.playlists.refresh_tip"))
                .clicked()
            {
                let _ = self.backend.tx.send(Request::RefreshGuide);
                self.toast(crate::i18n::t("pages.playlists.refreshing_toast"));
            }
            return;
        }
        if filtered.is_empty() {
            ui.label(
                RichText::new(crate::i18n::t("pages.playlists.empty_filtered"))
                    .font(theme::regular(13.5))
                    .color(theme::text_dim()),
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
            .wheel_scroll_multiplier(Vec2::new(1.0, 2.4))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let avail = (ui.available_width() - 12.0).max(160.0);
                let cols = ((avail / 270.0).floor() as usize).clamp(1, 5);
                let spacing = 16.0;
                let card_w = ((avail - spacing * (cols as f32 - 1.0)) / cols as f32)
                    .max(140.0)
                    .min(avail);
                let thumb_h = card_w * 9.0 / 16.0;

                for row in filtered.chunks(cols) {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = spacing;
                        for pl in row.iter() {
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
                                        theme::text_dim(),
                                    );
                                }
                                let badge_label = if !pl.video_count_text.is_empty() {
                                    crate::region::localize_yt_meta(&pl.video_count_text)
                                } else {
                                    "Playlist".to_owned()
                                };
                                let galley = ui.painter().layout_no_wrap(
                                    badge_label,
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
                                                    .color(theme::text()),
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
                                            meta_parts.push(crate::region::localize_yt_meta(
                                                &pl.video_count_text,
                                            ));
                                        } else if !pl.subtitle.is_empty() {
                                            meta_parts.push(pl.subtitle.clone());
                                        }
                                        if !pl.updated_text.is_empty() {
                                            meta_parts.push(crate::region::localize_yt_meta(
                                                &pl.updated_text,
                                            ));
                                        }
                                        if !meta_parts.is_empty() {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(meta_parts.join(" · "))
                                                        .font(theme::regular(11.8))
                                                        .color(theme::text_dim()),
                                                )
                                                .truncate(),
                                            );
                                        }
                                        ui.label(
                                            RichText::new(crate::i18n::t("pages.playlists.view_full"))
                                                .font(theme::medium(11.5))
                                                .color(theme::text_faint()),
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
                                                theme::text_faint(),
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
                                                if crate::ui::cards::draw_menu_action_row(
                                                    ui,
                                                    icon::LIST_PLUS,
                                                    crate::i18n::t("cards.add_to_queue"),
                                                    false,
                                                ) {
                                                    card_action = Some(PlCardAction::AddToQueue(
                                                        pl.browse_id.clone(),
                                                        pl.title.clone(),
                                                    ));
                                                    ui.close();
                                                }
                                                if is_owned
                                                    && crate::ui::cards::draw_menu_action_row(
                                                        ui,
                                                        icon::SETTINGS,
                                                        crate::i18n::t("common.edit"),
                                                        false,
                                                    )
                                                {
                                                    card_action =
                                                        Some(PlCardAction::Edit((*pl).clone()));
                                                    ui.close();
                                                }
                                                if crate::ui::cards::draw_menu_action_row(
                                                    ui,
                                                    icon::COPY,
                                                    crate::i18n::t("common.copy_link"),
                                                    false,
                                                ) {
                                                    card_action = Some(PlCardAction::CopyLink(
                                                        pl.browse_id.clone(),
                                                    ));
                                                    ui.close();
                                                }
                                                if is_owned {
                                                    crate::ui::cards::draw_menu_divider(ui);
                                                    if crate::ui::cards::draw_menu_action_row(
                                                        ui,
                                                        icon::TRASH_2,
                                                        crate::i18n::t("pages.playlists.delete_playlist"),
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
                                if crate::ui::cards::draw_menu_action_row(
                                    ui,
                                    icon::LIST_PLUS,
                                    crate::i18n::t("cards.add_to_queue"),
                                    false,
                                ) {
                                    card_action = Some(PlCardAction::AddToQueue(
                                        pl.browse_id.clone(),
                                        pl.title.clone(),
                                    ));
                                    ui.close();
                                }
                                if is_owned
                                    && crate::ui::cards::draw_menu_action_row(
                                        ui,
                                        icon::SETTINGS,
                                        crate::i18n::t("common.edit"),
                                        false,
                                    )
                                {
                                    card_action = Some(PlCardAction::Edit((*pl).clone()));
                                    ui.close();
                                }
                                if crate::ui::cards::draw_menu_action_row(
                                    ui,
                                    icon::COPY,
                                    crate::i18n::t("common.copy_link"),
                                    false,
                                ) {
                                    card_action =
                                        Some(PlCardAction::CopyLink(pl.browse_id.clone()));
                                    ui.close();
                                }
                                if is_owned {
                                    crate::ui::cards::draw_menu_divider(ui);
                                    if crate::ui::cards::draw_menu_action_row(
                                        ui,
                                        icon::TRASH_2,
                                        crate::i18n::t("pages.playlists.delete_playlist"),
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
                        }
                    });
                    ui.add_space(16.0);
                }
            });

        if let Some(act) = card_action {
            match act {
                PlCardAction::Open(bid, title) => self.open_playlist(bid, title),
                PlCardAction::AddToQueue(bid, title) => {
                    if let Some(pl) = self.guide_playlists.iter().find(|p| p.browse_id == bid).cloned() {
                        self.record_playlist_history(crate::model::PlaylistHistoryEntry {
                            browse_id: pl.browse_id,
                            title: pl.title,
                            owner_name: pl.owner_name,
                            owner_channel_id: None,
                            thumbnail_url: pl.thumbnail_url,
                            video_count_text: pl.video_count_text,
                            last_video_id: None,
                            last_video_title: None,
                            last_played_unix: crate::ui::unix_now_secs() as u64,
                            is_mix: false,
                        });
                    } else {
                        self.record_playlist_history(crate::model::PlaylistHistoryEntry {
                            browse_id: bid.clone(),
                            title: title.clone(),
                            last_played_unix: crate::ui::unix_now_secs() as u64,
                            ..Default::default()
                        });
                    }
                    self.toast(crate::i18n::tf(
                        "pages.playlists.loading_into_queue",
                        &[("title", &title)],
                    ));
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
                    self.toast(crate::i18n::t("pages.playlists.copied_link"));
                }
                PlCardAction::Delete(bid, title) => {
                    self.playlist_delete_confirm = Some((bid, title));
                }
            }
        }
    }

    pub(in crate::ui) fn draw_playlist_crud_modals(&mut self, ctx: &egui::Context) {
        if self.playlist_create_modal_open {
            let mut open = true;
            let mut close_now = false;
            egui::Window::new(crate::i18n::t("pages.playlists.modal_new"))
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .fixed_size(Vec2::new(380.0, 260.0))
                .frame(
                    Frame::new()
                        .fill(theme::surface())
                        .stroke(Stroke::new(1.0, theme::border()))
                        .corner_radius(14)
                        .inner_margin(Margin::same(16)),
                )
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new(crate::i18n::t("pages.playlists.field_title"))
                            .font(theme::medium(12.5))
                            .color(theme::text_dim()),
                    );
                    ui.add_space(4.0);
                    let title_resp = ui.add_sized(
                        Vec2::new(ui.available_width(), 30.0),
                        egui::TextEdit::singleline(&mut self.playlist_create_title)
                            .hint_text(crate::i18n::t("pages.playlists.title_hint")),
                    );
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(crate::i18n::t("pages.playlists.field_desc_opt"))
                            .font(theme::medium(12.5))
                            .color(theme::text_dim()),
                    );
                    ui.add_space(4.0);
                    ui.add(
                        egui::TextEdit::multiline(&mut self.playlist_create_desc)
                            .desired_rows(2)
                            .desired_width(ui.available_width())
                            .hint_text(crate::i18n::t("pages.playlists.desc_hint")),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(crate::i18n::t("cards.visibility"))
                                .font(theme::medium(12.5))
                                .color(theme::text_dim()),
                        );
                        for vis in PlaylistPrivacy::ALL {
                            let selected = self.playlist_create_privacy == vis;
                            if ui
                                .selectable_label(
                                    selected,
                                    RichText::new(vis.label())
                                        .font(theme::semibold(12.0))
                                        .color(if selected {
                                            theme::yt_blue()
                                        } else {
                                            theme::text_dim()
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
                                    RichText::new(crate::i18n::t("common.create"))
                                        .font(theme::semibold(13.0))
                                        .color(theme::on_accent()),
                                )
                                .fill(theme::yt_blue())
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
                                self.toast(crate::i18n::t("pages.playlists.empty_title_err"));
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
                        if settings_pill_btn(ui, crate::i18n::t("common.cancel"), None).clicked() {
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
            egui::Window::new(crate::i18n::t("pages.playlists.modal_edit"))
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .fixed_size(Vec2::new(380.0, 260.0))
                .frame(
                    Frame::new()
                        .fill(theme::surface())
                        .stroke(Stroke::new(1.0, theme::border()))
                        .corner_radius(14)
                        .inner_margin(Margin::same(16)),
                )
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new(crate::i18n::t("pages.playlists.field_title"))
                            .font(theme::medium(12.5))
                            .color(theme::text_dim()),
                    );
                    ui.add_space(4.0);
                    let title_resp = ui.add_sized(
                        Vec2::new(ui.available_width(), 30.0),
                        egui::TextEdit::singleline(&mut title)
                            .hint_text(crate::i18n::t("cards.playlist_title_placeholder")),
                    );
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(crate::i18n::t("pages.playlists.field_desc_opt"))
                            .font(theme::medium(12.5))
                            .color(theme::text_dim()),
                    );
                    ui.add_space(4.0);
                    ui.add(
                        egui::TextEdit::multiline(&mut desc)
                            .desired_rows(2)
                            .desired_width(ui.available_width())
                            .hint_text(crate::i18n::t("pages.playlists.desc_edit_hint")),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(crate::i18n::t("cards.visibility"))
                                .font(theme::medium(12.5))
                                .color(theme::text_dim()),
                        );
                        for vis in PlaylistPrivacy::ALL {
                            let selected = privacy == vis;
                            if ui
                                .selectable_label(
                                    selected,
                                    RichText::new(vis.label())
                                        .font(theme::semibold(12.0))
                                        .color(if selected {
                                            theme::yt_blue()
                                        } else {
                                            theme::text_dim()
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
                                    RichText::new(crate::i18n::t("common.save"))
                                        .font(theme::semibold(13.0))
                                        .color(theme::on_accent()),
                                )
                                .fill(theme::yt_blue())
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
                        if settings_pill_btn(ui, crate::i18n::t("common.cancel"), None).clicked() {
                            close_now = true;
                        }
                    });
                });
            if save_now {
                let clean_title = title.trim().to_owned();
                if clean_title.is_empty() {
                    self.toast(crate::i18n::t("pages.playlists.empty_title_err"));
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
            egui::Window::new(crate::i18n::t("pages.playlists.modal_delete"))
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .fixed_size(Vec2::new(360.0, 140.0))
                .frame(
                    Frame::new()
                        .fill(theme::surface())
                        .stroke(Stroke::new(1.0, theme::border()))
                        .corner_radius(14)
                        .inner_margin(Margin::same(16)),
                )
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new(crate::i18n::tf(
                            "pages.playlists.delete_confirm",
                            &[("title", &title)],
                        ))
                        .font(theme::regular(13.5))
                        .color(theme::text()),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(crate::i18n::t("pages.playlists.delete_warning"))
                            .font(theme::regular(12.0))
                            .color(theme::text_dim()),
                    );
                    ui.add_space(14.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(crate::i18n::t("common.delete"))
                                        .font(theme::semibold(13.0))
                                        .color(theme::text()),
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
                        if settings_pill_btn(ui, crate::i18n::t("common.cancel"), None).clicked() {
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

    pub(in crate::ui) fn draw_playlist_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let heading = self.active_playlist_title.clone();
        let browse_id = self.active_playlist_id.clone().unwrap_or_default();
        let items = self.playlist_items.clone();
        let loading = self.playlist_loading;
        let cont = self.playlist_continuation.clone();
        let editable = self.playlist_is_editable && self.signed_in;
        let can_delete = editable && browse_id != "VLWL" && browse_id != "VLLL" && !browse_id.is_empty();
        let filter_active = !self.playlist_search_query.trim().is_empty();
        let sorted_indices =
            sort_playlist_indices(&items, self.playlist_sort, self.playlist_sort_desc);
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
        let can_reorder = editable
            && self.playlist_sort == PlaylistSortMode::Manual
            && !self.playlist_sort_desc
            && !filter_active;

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
        let pl_cont = if filter_active
            || self.playlist_sort != PlaylistSortMode::Manual
            || self.playlist_sort_desc
        {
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
                    theme::text_dim(),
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
                        format!("{}  {}", icon::PLAY, crate::i18n::t("common.play_all")),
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
                        .color(theme::text()),
                )
                .wrap(),
            );
            inner_ui.add_space(6.0);

            if !owner_label.is_empty() {
                let owner_resp = inner_ui.add(
                    egui::Label::new(
                        RichText::new(&owner_label)
                            .font(theme::semibold(13.0))
                            .color(theme::text()),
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
                let n = items.len().to_string();
                let vid_str = if items.len() == 1 {
                    crate::i18n::tf("pages.playlists.video_count_one", &[("count", &n)])
                } else {
                    crate::i18n::tf("pages.playlists.video_count_many", &[("count", &n)])
                };
                meta_parts.push(vid_str);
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
                            .color(theme::text_dim()),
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
                            .color(theme::text_dim()),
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
                                RichText::new(format!(
                                    "{}  {}",
                                    icon::PLAY,
                                    crate::i18n::t("common.play_all")
                                ))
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
                        crate::i18n::t("common.shuffle").to_owned(),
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
            inner_ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                ui.spacing_mut().button_padding = Vec2::new(9.0, 4.0);
                if editable {
                    let active = app.playlist_meta_edit_open;
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(format!(
                                    "{} {}",
                                    icon::SETTINGS,
                                    if active {
                                        crate::i18n::t("common.close")
                                    } else {
                                        crate::i18n::t("common.edit")
                                    }
                                ))
                                .font(theme::medium(12.0))
                                .color(if active { theme::yt_blue() } else { Color32::WHITE }),
                            )
                            .fill(if active {
                                theme::yt_blue().gamma_multiply(0.22)
                            } else {
                                Color32::from_white_alpha(22)
                            })
                            .corner_radius(16)
                            .min_size(Vec2::new(0.0, 32.0)),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text(crate::i18n::t("pages.playlists.edit_tip"))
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
                            RichText::new(format!(
                                "{} {}",
                                icon::LINK,
                                crate::i18n::t("common.share")
                            ))
                            .font(theme::medium(12.0))
                            .color(theme::text()),
                        )
                        .fill(Color32::from_white_alpha(22))
                        .corner_radius(16)
                        .min_size(Vec2::new(0.0, 32.0)),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(crate::i18n::t("pages.playlists.copy_link_tip"))
                    .clicked()
                {
                    hero_copy_link = true;
                }

                if has_videos {
                    let dl_resp = ui
                        .add(
                            egui::Button::new(
                                RichText::new(format!(
                                    "{} {}",
                                    icon::DOWNLOAD,
                                    crate::i18n::t("common.download")
                                ))
                                .font(theme::medium(12.0))
                                .color(theme::text()),
                            )
                            .fill(Color32::from_white_alpha(22))
                            .corner_radius(16)
                            .min_size(Vec2::new(0.0, 32.0)),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand);
                    egui::Popup::menu(&dl_resp).show(|ui| {
                        ui.set_width(224.0);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        if crate::ui::cards::draw_menu_action_row(
                            ui,
                            icon::DOWNLOAD,
                            crate::i18n::t("pages.playlists.download_mp4"),
                            false,
                        ) {
                            hero_download_batch = Some(false);
                            ui.close();
                        }
                        if crate::ui::cards::draw_menu_action_row(
                            ui,
                            icon::HEADPHONES,
                            crate::i18n::t("pages.playlists.download_audio"),
                            false,
                        ) {
                            hero_download_batch = Some(true);
                            ui.close();
                        }
                    });
                }

                if let Some(bid) = app.active_playlist_id.clone() {
                    let (rrect, rresp) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
                    if rresp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    ui.painter().circle_filled(
                        rrect.center(),
                        16.0,
                        if rresp.hovered() {
                            Color32::from_white_alpha(38)
                        } else {
                            Color32::from_white_alpha(22)
                        },
                    );
                    theme::draw_refresh_icon(ui.painter(), rrect.center(), 14.0, Color32::WHITE);
                    if rresp
                        .on_hover_text(crate::i18n::t("common.reload"))
                        .clicked()
                    {
                        app.playlist_loading = true;
                        let _ = app.backend.tx.send(Request::LoadPlaylist {
                            browse_id: bid,
                            continuation: None,
                        });
                    }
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
                        && crate::ui::cards::draw_menu_action_row(
                            ui,
                            icon::LIST_PLUS,
                            crate::i18n::t("pages.playlists.add_all_queue"),
                            false,
                        )
                    {
                        hero_add_all_queue = true;
                        ui.close();
                    }
                    if crate::ui::cards::draw_menu_action_row(
                        ui,
                        icon::COPY,
                        crate::i18n::t("common.copy_link"),
                        false,
                    ) {
                        hero_copy_link = true;
                        ui.close();
                    }
                    if can_delete {
                        crate::ui::cards::draw_menu_divider(ui);
                        if crate::ui::cards::draw_menu_action_row(
                            ui,
                            icon::TRASH_2,
                            crate::i18n::t("pages.playlists.delete_playlist"),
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
                    RichText::new(crate::i18n::t("pages.playlists.field_title"))
                        .font(theme::medium(12.0))
                        .color(theme::text_dim()),
                );
                inner_ui.add_space(3.0);
                inner_ui.add_sized(
                    Vec2::new(thumb_w, 28.0),
                    egui::TextEdit::singleline(&mut app.playlist_edit_title)
                        .hint_text(crate::i18n::t("cards.playlist_title_placeholder")),
                );
                inner_ui.add_space(6.0);
                inner_ui.label(
                    RichText::new(crate::i18n::t("pages.playlists.field_desc"))
                        .font(theme::medium(12.0))
                        .color(theme::text_dim()),
                );
                inner_ui.add_space(3.0);
                inner_ui.add(
                    egui::TextEdit::multiline(&mut app.playlist_edit_desc)
                        .desired_rows(2)
                        .desired_width(thumb_w)
                        .hint_text(crate::i18n::t("pages.playlists.desc_add_hint")),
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
                                        theme::yt_blue()
                                    } else {
                                        theme::text_dim()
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
                                RichText::new(format!(
                                    "{}  {}",
                                    icon::CHECK,
                                    crate::i18n::t("common.save")
                                ))
                                    .font(theme::semibold(12.5))
                                    .color(theme::on_accent()),
                            )
                            .fill(theme::yt_blue())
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
                            app.toast(crate::i18n::t("pages.playlists.empty_title_err"));
                        }
                    }
                    if settings_pill_btn(ui, crate::i18n::t("common.cancel"), Some(icon::X))
                        .clicked()
                    {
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
                let sort_lbl = crate::i18n::tf(
                    "pages.playlists.sort_label",
                    &[("mode", app.playlist_sort.label())],
                );
                let sort_btn = ui
                    .add(
                        egui::Button::new(
                            RichText::new(format!("{sort_lbl}  {}", icon::CHEVRON_DOWN))
                                .font(theme::medium(12.5))
                                .color(theme::text()),
                        )
                        .fill(theme::chip())
                        .corner_radius(16)
                        .min_size(Vec2::new(112.0, 30.0)),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand);
                egui::Popup::menu(&sort_btn).show(|ui| {
                    ui.set_width(176.0);
                    ui.set_max_width(176.0);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for mode in PlaylistSortMode::ALL {
                        let active = app.playlist_sort == mode;
                        if crate::ui::cards::draw_menu_option_row(ui, mode.label(), active, true) {
                            if app.playlist_sort == mode {
                                app.playlist_sort_desc = !app.playlist_sort_desc;
                            } else {
                                app.playlist_sort = mode;
                                app.playlist_sort_desc = false;
                            }
                            if !browse_id.is_empty() {
                                app.playlist_sort_prefs.insert(
                                    browse_id.clone(),
                                    (app.playlist_sort, app.playlist_sort_desc),
                                );
                            }
                            ui.close();
                        }
                    }
                });

                let dir_icon = if app.playlist_sort_desc {
                    icon::CHEVRON_DOWN
                } else {
                    icon::CHEVRON_UP
                };
                let dir_btn = ui
                    .add(
                        egui::Button::new(
                            RichText::new(format!(
                                "{}  {}",
                                dir_icon,
                                app.playlist_sort.direction_label(app.playlist_sort_desc)
                            ))
                            .font(theme::medium(12.0))
                            .color(theme::text()),
                        )
                        .fill(theme::chip())
                        .corner_radius(16)
                        .min_size(Vec2::new(84.0, 30.0)),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(crate::i18n::t("pages.playlists.toggle_sort_tip"));
                if dir_btn.clicked() {
                    app.playlist_sort_desc = !app.playlist_sort_desc;
                    if !browse_id.is_empty() {
                        app.playlist_sort_prefs.insert(
                            browse_id.clone(),
                            (app.playlist_sort, app.playlist_sort_desc),
                        );
                    }
                }

                if !items.is_empty() {
                    let filter_w = (ui.available_width() - 260.0).clamp(140.0, 260.0);
                    ui.add_sized(
                        Vec2::new(filter_w, 28.0),
                        egui::TextEdit::singleline(&mut app.playlist_search_query)
                            .hint_text(crate::i18n::t("pages.playlists.filter_videos_hint")),
                    );
                    if filter_active
                        && icon_circle_button(
                            ui,
                            icon::X,
                            13.0,
                            crate::i18n::t("pages.subs.clear_filter"),
                        )
                    {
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
                    RichText::new(crate::i18n::t("pages.playlists.empty_videos"))
                        .font(theme::regular(14.0))
                        .color(theme::text_dim()),
                );
                return;
            }
            if visible_pairs.is_empty() && !items.is_empty() {
                ui.label(
                    RichText::new(crate::i18n::tf(
                        "pages.playlists.no_matching_videos",
                        &[("query", app.playlist_search_query.trim())],
                    ))
                    .font(theme::regular(13.5))
                    .color(theme::text_dim()),
                );
                return;
            }

            let mut row_rects: Vec<(usize, Rect)> = Vec::new();
            let mut dragged_card_info: Option<(Rect, VideoItem)> = None;
            let auto_pl =
                crate::ui::cards::begin_middle_autoscroll(ctx, ("playlist_detail_tracks", &browse_id));
            let scroll_out = auto_pl
                .apply_to(
                    ScrollArea::vertical()
                        .id_salt(("playlist_detail_tracks", &browse_id))
                        .wheel_scroll_multiplier(Vec2::new(1.0, 2.4))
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
                                Stroke::new(2.5, theme::yt_blue()),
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
                                    theme::text_dim()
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
                                    theme::text_dim(),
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
                                    let title_clamped = crate::ui::cards::clamp_two_lines(
                                        ui,
                                        &it.title,
                                        theme::semibold(13.5),
                                        text_w - 4.0,
                                    );
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(title_clamped)
                                                .font(theme::semibold(13.5))
                                                .color(theme::text()),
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
                                                    .color(theme::text_dim()),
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
                                        theme::text_faint()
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
                                        if crate::ui::cards::draw_menu_action_row(
                                            ui,
                                            icon::PLAY,
                                            crate::i18n::t("cards.play_next"),
                                            false,
                                        ) {
                                            row_action =
                                                Some(PlaylistRowAction::PlayNext(it.clone()));
                                            ui.close();
                                        }
                                        if crate::ui::cards::draw_menu_action_row(
                                            ui,
                                            icon::LIST_PLUS,
                                            crate::i18n::t("cards.add_to_queue"),
                                            false,
                                        ) {
                                            row_action =
                                                Some(PlaylistRowAction::AddQueue(it.clone()));
                                            ui.close();
                                        }
                                        if crate::ui::cards::draw_menu_action_row(
                                            ui,
                                            icon::LIBRARY,
                                            crate::i18n::t("cards.save_to_watch_later"),
                                            false,
                                        ) {
                                            row_action = Some(
                                                PlaylistRowAction::ToggleWatchLater(it.clone()),
                                            );
                                            ui.close();
                                        }
                                        if crate::ui::cards::draw_menu_action_row(
                                            ui,
                                            icon::LIST_MUSIC,
                                            crate::i18n::t("cards.save_to_playlist"),
                                            false,
                                        ) {
                                            row_action = Some(
                                                PlaylistRowAction::OpenPlaylistPicker(it.clone()),
                                            );
                                            ui.close();
                                        }
                                        if !it.is_short()
                                            && crate::ui::cards::draw_menu_action_row(
                                                ui,
                                                icon::PLAY,
                                                crate::i18n::t("cards.open_in_new_tab"),
                                                false,
                                            )
                                        {
                                            row_action = Some(PlaylistRowAction::OpenInSecondTab(
                                                it.clone(),
                                            ));
                                            ui.close();
                                        }
                                        crate::ui::cards::draw_menu_divider(ui);
                                        if crate::ui::cards::draw_menu_action_row(
                                            ui,
                                            icon::DOWNLOAD,
                                            crate::i18n::t("cards.download_mp4"),
                                            false,
                                        ) {
                                            row_action = Some(PlaylistRowAction::Download {
                                                item: it.clone(),
                                                audio_only: false,
                                            });
                                            ui.close();
                                        }
                                        if crate::ui::cards::draw_menu_action_row(
                                            ui,
                                            icon::HEADPHONES,
                                            crate::i18n::t("cards.download_audio"),
                                            false,
                                        ) {
                                            row_action = Some(PlaylistRowAction::Download {
                                                item: it.clone(),
                                                audio_only: true,
                                            });
                                            ui.close();
                                        }
                                        if crate::ui::cards::draw_menu_action_row(
                                            ui,
                                            icon::COPY,
                                            crate::i18n::t("common.copy_link"),
                                            false,
                                        ) {
                                            row_action =
                                                Some(PlaylistRowAction::CopyUrl(it.id.clone()));
                                            ui.close();
                                        }
                                        if editable {
                                            crate::ui::cards::draw_menu_divider(ui);
                                            if it.playlist_set_video_id.is_some() && *orig_idx > 0
                                                && crate::ui::cards::draw_menu_action_row(
                                                    ui,
                                                    icon::CHEVRON_UP,
                                                    crate::i18n::t("pages.playlists.move_top"),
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
                                                && crate::ui::cards::draw_menu_action_row(
                                                    ui,
                                                    icon::CHEVRON_DOWN,
                                                    crate::i18n::t("pages.playlists.move_bottom"),
                                                    false,
                                                )
                                            {
                                                row_action = Some(PlaylistRowAction::MoveItem(
                                                    *orig_idx,
                                                    total_items - 1,
                                                ));
                                                ui.close();
                                            }
                                            if crate::ui::cards::draw_menu_action_row(
                                                ui,
                                                icon::TRASH_2,
                                                crate::i18n::t("cards.remove_from_playlist"),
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
                        let suppress_mid = crate::ui::cards::middle_autoscroll_suppressed(ctx);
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
                                    RichText::new(crate::i18n::t("common.load_more"))
                                        .font(theme::medium(13.0)),
                                )
                                .fill(theme::chip())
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
                                    .stroke(Stroke::new(1.5, theme::yt_blue()))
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
                                                let pl_da =
                                                    crate::ui::cards::read_dearrow_overlay(ctx);
                                                if ui.is_rect_visible(ui.available_rect_before_wrap())
                                                    && pl_da.should_request(it)
                                                {
                                                    crate::ui::cards::record_dearrow_miss(
                                                        ctx, &it.id,
                                                    );
                                                }
                                                let (it_title, _) =
                                                    pl_da.title(&it.id, &it.title);
                                                let it_thumb =
                                                    pl_da.thumbnail(&it.id, &it.thumbnail_url);
                                                draw_thumbnail(
                                                    ui,
                                                    it_thumb,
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
                                                            crate::ui::cards::clamp_two_lines(
                                                                ui,
                                                                it_title,
                                                                theme::semibold(13.5),
                                                                text_w - 4.0,
                                                            );
                                                        ui.add(
                                                            egui::Label::new(
                                                                RichText::new(title_clamped)
                                                                    .font(theme::semibold(13.5))
                                                                    .color(theme::text()),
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
                                                                    .color(theme::text_dim()),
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
            let started = self.play_all(&visible_items, shuffle, pl_cont);
            if !browse_id.is_empty() {
                self.active_playing_playlist_id = Some(browse_id.clone());
                let thumb = cover_url.clone().or_else(|| {
                    started
                        .as_ref()
                        .filter(|v| !v.thumbnail_url.is_empty())
                        .map(|v| v.thumbnail_url.clone())
                });
                let count_txt = if !self.active_playlist_views.is_empty() {
                    self.active_playlist_views.clone()
                } else {
                    format!("{} videos", visible_items.len())
                };
                self.record_playlist_history(crate::model::PlaylistHistoryEntry {
                    browse_id: browse_id.clone(),
                    title: heading.clone(),
                    owner_name: owner_label.clone(),
                    owner_channel_id: owner_cid.clone(),
                    thumbnail_url: thumb,
                    video_count_text: count_txt,
                    last_video_id: started.as_ref().map(|v| v.id.clone()),
                    last_video_title: started.as_ref().map(|v| v.title.clone()),
                    last_played_unix: crate::ui::unix_now_secs() as u64,
                    is_mix: false,
                });
            }
        } else if hero_copy_link {
            let pid = browse_id.strip_prefix("VL").unwrap_or(&browse_id);
            ctx.copy_text(format!("https://www.youtube.com/playlist?list={pid}"));
            self.toast(crate::i18n::t("pages.playlists.copied_link"));
        } else if hero_add_all_queue {
            if !browse_id.is_empty() && !visible_items.is_empty() {
                let count_txt = if !self.active_playlist_views.is_empty() {
                    self.active_playlist_views.clone()
                } else {
                    format!("{} videos", visible_items.len())
                };
                self.record_playlist_history(crate::model::PlaylistHistoryEntry {
                    browse_id: browse_id.clone(),
                    title: heading.clone(),
                    owner_name: owner_label.clone(),
                    owner_channel_id: owner_cid.clone(),
                    thumbnail_url: cover_url.clone(),
                    video_count_text: count_txt,
                    last_video_id: None,
                    last_video_title: None,
                    last_played_unix: crate::ui::unix_now_secs() as u64,
                    is_mix: false,
                });
            }
            let mut added = 0usize;
            for it in &visible_items {
                if it.playlist_browse_id.is_none() && !self.queue.iter().any(|q| q.id == it.id) {
                    self.queue.push(it.clone());
                    added += 1;
                }
            }
            if added > 0 {
                self.persist_queue();
                let count_str = added.to_string();
                self.toast(crate::i18n::tf(
                    "pages.playlists.added_to_queue_toast",
                    &[("count", &count_str)],
                ));
            } else {
                self.toast(crate::i18n::t("pages.playlists.all_in_queue_toast"));
            }
        } else if let Some(audio_only) = hero_download_batch {
            let to_dl: Vec<VideoItem> = visible_items
                .iter()
                .filter(|it| it.playlist_browse_id.is_none())
                .cloned()
                .collect();
            if !to_dl.is_empty() {
                self.open_batch_download_modal(heading.clone(), to_dl, audio_only);
            }
        } else if hero_delete_clicked {
            self.playlist_delete_confirm = Some((browse_id.clone(), heading.clone()));
        }

        // Dispatch row actions
        if let Some(act) = row_action {
            match act {
                PlaylistRowAction::Open(it) => {
                    // Play clicked video and keep the full sorted playlist order in queue_history + queue
                    if let Some(pos) = visible_items.iter().position(|v| v.id == it.id) {
                        let mut head: Vec<VideoItem> = visible_items[..pos]
                            .iter()
                            .filter(|v| v.playlist_browse_id.is_none())
                            .cloned()
                            .collect();
                        if head.len() > 40 {
                            let drop_n = head.len() - 40;
                            head.drain(0..drop_n);
                        }
                        let tail: Vec<VideoItem> = visible_items[pos + 1..]
                            .iter()
                            .filter(|v| v.playlist_browse_id.is_none())
                            .cloned()
                            .collect();
                        self.queue_history = head;
                        self.queue = tail;
                        self.persist_queue();
                        if !self.queue.is_empty() || !self.queue_history.is_empty() {
                            self.right_tab = crate::ui::RightTab::Queue;
                        }
                    }
                    if !browse_id.is_empty() {
                        self.active_playing_playlist_id = Some(browse_id.clone());
                        self.opening_from_playlist = true;
                        let thumb = cover_url.clone().or_else(|| {
                            (!it.thumbnail_url.is_empty()).then(|| it.thumbnail_url.clone())
                        });
                        let count_txt = if !self.active_playlist_views.is_empty() {
                            self.active_playlist_views.clone()
                        } else {
                            format!("{} videos", visible_items.len())
                        };
                        self.record_playlist_history(crate::model::PlaylistHistoryEntry {
                            browse_id: browse_id.clone(),
                            title: heading.clone(),
                            owner_name: owner_label.clone(),
                            owner_channel_id: owner_cid.clone(),
                            thumbnail_url: thumb,
                            video_count_text: count_txt,
                            last_video_id: Some(it.id.clone()),
                            last_video_title: Some(it.title.clone()),
                            last_played_unix: crate::ui::unix_now_secs() as u64,
                            is_mix: false,
                        });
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
                    self.toast(crate::i18n::tf(
                        "pages.playlists.playing_next_toast",
                        &[("title", &title)],
                    ));
                }
                PlaylistRowAction::AddQueue(it) => {
                    if !self.queue.iter().any(|x| x.id == it.id) {
                        let title = it.title.clone();
                        self.queue.push(it);
                        self.persist_queue();
                        self.toast(crate::i18n::tf(
                            "pages.playlists.queued_toast",
                            &[("title", &title)],
                        ));
                    } else {
                        self.toast(crate::i18n::t("pages.playlists.already_in_queue_toast"));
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
                        self.toast(crate::i18n::t("cards.removed_watch_later"));
                    } else {
                        self.saved.insert(0, it);
                        self.toast(crate::i18n::t("cards.saved_watch_later"));
                    }
                }
                PlaylistRowAction::OpenPlaylistPicker(it) => self.open_playlist_picker(it),
                PlaylistRowAction::Download { item, audio_only } => {
                    let dur = crate::ytdlp::parse_duration_text_secs(&item.duration_text);
                    self.open_download_modal(item.id, item.title, audio_only, dur);
                }
                PlaylistRowAction::CopyUrl(id) => {
                    ctx.copy_text(format!("https://www.youtube.com/watch?v={id}"));
                    self.toast(crate::i18n::t("pages.playlists.copied_url_toast"));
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

pub(super) fn filter_playlists_library(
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

pub(super) fn parse_compact_views(views: &str) -> u64 {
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

pub(in crate::ui) fn sort_playlist_indices(
    items: &[VideoItem],
    sort: PlaylistSortMode,
    desc: bool,
) -> Vec<usize> {
    let mut indices: Vec<usize> = (0..items.len()).collect();
    match sort {
        PlaylistSortMode::Manual => {
            if desc {
                indices.reverse();
            }
        }
        PlaylistSortMode::DateAdded => {
            if !desc {
                indices.reverse();
            }
        }
        PlaylistSortMode::Name => {
            indices.sort_by(|&a, &b| {
                let cmp = items[a]
                    .title
                    .to_ascii_lowercase()
                    .cmp(&items[b].title.to_ascii_lowercase())
                    .then_with(|| a.cmp(&b));
                if desc { cmp.reverse() } else { cmp }
            });
        }
        PlaylistSortMode::Popular => {
            indices.sort_by(|&a, &b| {
                let cmp = if desc {
                    parse_compact_views(&items[a].views_text)
                        .cmp(&parse_compact_views(&items[b].views_text))
                } else {
                    parse_compact_views(&items[b].views_text)
                        .cmp(&parse_compact_views(&items[a].views_text))
                };
                cmp.then_with(|| a.cmp(&b))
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
