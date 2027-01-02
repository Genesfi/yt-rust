use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, Frame, Layout, Margin, Rect, RichText,
    ScrollArea, Sense, Stroke, Vec2, pos2, vec2,
};

use crate::backend::Request;
use crate::i18n;
use crate::model::{
    ChannelNotificationParams, NotificationLevel, PlaylistHistoryEntry, PlaylistOption, VideoItem,
};
use crate::mpv::MpvRenderHandle;
use crate::theme::{self, icon};

use super::state::PlaylistHistoryAction;
use super::{YtApp, format_duration};

#[derive(Clone, Default)]
pub(super) struct HoverPreviewInput {
    pub enabled: bool,
    pub active_id: Option<String>,
    pub loading_id: Option<String>,
    pub muted: bool,
    pub time_pos: f64,
    pub duration: f64,
    pub has_frame: bool,
    pub render_handle: Option<MpvRenderHandle>,
}

#[derive(Clone, Default)]
pub(super) struct HoverPreviewOutput {
    pub hovered_id: Option<String>,
    pub toggle_mute: bool,
    pub seek_to: Option<f64>,
    pub dragging_seek: bool,
}

pub(super) fn hover_input_id() -> egui::Id {
    egui::Id::unique("hover_preview_bridge_input")
}

pub(super) fn hover_output_id() -> egui::Id {
    egui::Id::unique("hover_preview_bridge_output")
}

pub(super) fn has_active_watch_id() -> egui::Id {
    egui::Id::unique("has_active_watch_flag")
}

pub(super) fn is_watch_active(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(has_active_watch_id()).unwrap_or(false))
}

/// Draws a small YouTube-style "Add to queue" icon button in the top-right corner of a thumbnail.
/// Returns `(hovered_or_clicked, clicked)`.
pub(super) fn draw_thumbnail_queue_btn(
    ui: &mut egui::Ui,
    thumb_rect: Rect,
    item: &VideoItem,
    alpha: f32,
    shift_left_for_mute: bool,
    compact: bool,
) -> (bool, bool) {
    let sz = if compact { 24.0 } else { 28.0 };
    let pad = if compact { 6.0 } else { 8.0 };
    let right_off = if shift_left_for_mute {
        pad + 28.0 + 6.0
    } else {
        pad
    };
    let btn_rect = Rect::from_min_size(
        pos2(thumb_rect.right() - right_off - sz, thumb_rect.top() + pad),
        Vec2::splat(sz),
    );
    let resp = ui
        .interact(
            btn_rect,
            ui.scope_id().with(("thumb_add_queue", &item.id)),
            Sense::click(),
        )
        .on_hover_cursor(CursorIcon::PointingHand);
    let bg_a = ((if resp.hovered() { 225.0 } else { 175.0 }) * alpha).round() as u8;
    ui.painter()
        .rect_filled(btn_rect, 6.0, Color32::from_black_alpha(bg_a));
    ui.painter().rect_stroke(
        btn_rect,
        6.0,
        Stroke::new(1.0, Color32::from_white_alpha((40.0 * alpha).round() as u8)),
        egui::StrokeKind::Inside,
    );
    theme::draw_icon_centered(
        ui.painter(),
        btn_rect.center(),
        icon::LIST_PLUS,
        if compact { 13.0 } else { 15.0 },
        Color32::from_white_alpha((245.0 * alpha).round() as u8),
    );
    let resp = resp.on_hover_text(i18n::t("cards.add_to_queue"));
    let hot = resp.hovered() || resp.clicked();
    let clicked = resp.clicked();
    (hot, clicked)
}

#[derive(Clone, Default)]
pub(super) struct DeArrowCardOverlay {
    pub active: bool,
    pub titles: bool,
    pub thumbnails: bool,
    pub map: std::sync::Arc<
        std::collections::HashMap<String, (Option<String>, Option<String>)>,
    >,
}

impl DeArrowCardOverlay {
    pub(super) fn title<'a>(&'a self, video_id: &str, original: &'a str) -> (&'a str, bool) {
        if self.active && self.titles {
            if let Some((Some(t), _)) = self.map.get(video_id) {
                if !t.is_empty() && t != original {
                    return (t.as_str(), true);
                }
            }
        }
        (original, false)
    }

    pub(super) fn thumbnail<'a>(&'a self, video_id: &str, original: &'a str) -> &'a str {
        if self.active && self.thumbnails {
            if let Some((_, Some(thumb))) = self.map.get(video_id) {
                if !thumb.is_empty() {
                    return thumb.as_str();
                }
            }
        }
        original
    }

    pub(super) fn should_request(&self, item: &VideoItem) -> bool {
        self.active
            && !item.id.is_empty()
            && !item.id.starts_with("local:")
            && item.playlist_browse_id.is_none()
            && item.mix_playlist_id.is_none()
            && !self.map.contains_key(&item.id)
    }
}

pub(super) fn dearrow_overlay_id() -> egui::Id {
    egui::Id::unique("dearrow_card_overlay_input")
}

pub(super) fn dearrow_misses_id() -> egui::Id {
    egui::Id::unique("dearrow_card_misses_output")
}

pub(super) fn read_dearrow_overlay(ctx: &egui::Context) -> DeArrowCardOverlay {
    ctx.data(|d| d.get_temp::<DeArrowCardOverlay>(dearrow_overlay_id()))
        .unwrap_or_default()
}

pub(super) fn record_dearrow_miss(ctx: &egui::Context, video_id: &str) {
    ctx.data_mut(|d| {
        let mut misses = d
            .get_temp::<Vec<String>>(dearrow_misses_id())
            .unwrap_or_default();
        if misses.len() < 16 && !misses.iter().any(|x| x == video_id) {
            misses.push(video_id.to_owned());
            d.insert_temp(dearrow_misses_id(), misses);
        }
    });
}

pub(super) enum GridAction {
    Open(VideoItem),
    OpenInSecondTab(VideoItem),
    OpenChannel { channel_id: String, name: String },
    PlayNext(VideoItem),
    AddQueue(VideoItem),
    ToggleWatchLater(VideoItem),
    ToggleReminder(VideoItem),
    OpenPlaylistPicker(VideoItem),
    Download { item: VideoItem, audio_only: bool },
    CopyUrl(String),
    NotInterested(VideoItem),
    DontRecommendChannel(VideoItem),
    BlockChannel(VideoItem),
    RemoveFromHistory(VideoItem),
    RemoveFromPlaylist(VideoItem),
    LoadMore,
}

impl YtApp {
    pub(super) fn draw_playlist_picker_modal(&mut self, ctx: &egui::Context) {
        let Some(video) = self.playlist_modal_video.clone() else {
            return;
        };
        let mut open = true;
        let mut close_now = false;
        let win_resp = egui::Window::new(i18n::t("cards.save_video_to"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(370.0, 410.0))
            .frame(
                Frame::new()
                    .fill(theme::surface())
                    .stroke(Stroke::new(1.0, theme::border()))
                    .corner_radius(14)
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 8],
                        blur: 20,
                        spread: 2,
                        color: Color32::from_black_alpha(160),
                    })
                    .inner_margin(Margin::same(16)),
            )
            .show(ctx, |ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(&video.title)
                            .font(theme::medium(12.5))
                            .color(theme::text_dim()),
                    )
                    .truncate(),
                );
                ui.add_space(10.0);

                let in_wl = self.saved.iter().any(|x| x.id == video.id);
                let (wl_rect, wl_resp) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), 36.0),
                    Sense::click(),
                );
                if wl_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let wl_fill = if in_wl {
                    theme::yt_blue().gamma_multiply(0.18)
                } else if wl_resp.hovered() {
                    theme::chip_hover()
                } else {
                    theme::chip()
                };
                ui.painter().rect_filled(wl_rect, 9.0, wl_fill);
                let wl_ico = if in_wl { icon::CHECK } else { icon::LIBRARY };
                let wl_col = if in_wl { theme::yt_blue() } else { theme::text() };
                theme::draw_icon_centered(
                    ui.painter(),
                    pos2(wl_rect.left() + 20.0, wl_rect.center().y),
                    wl_ico,
                    15.0,
                    wl_col,
                );
                ui.painter().text(
                    pos2(wl_rect.left() + 38.0, wl_rect.center().y),
                    Align2::LEFT_CENTER,
                    if in_wl {
                        i18n::t("cards.watch_later_saved")
                    } else {
                        i18n::t("nav.watch_later")
                    },
                    theme::medium(13.0),
                    theme::text(),
                );
                if wl_resp.clicked() {
                    if self.signed_in {
                        let _ = self.backend.tx.send(Request::SetWatchLater {
                            video_id: video.id.clone(),
                            add: !in_wl,
                        });
                    }
                    if in_wl {
                        self.saved.retain(|x| x.id != video.id);
                        self.toast(i18n::t("cards.removed_watch_later"));
                    } else {
                        self.saved.insert(0, video.clone());
                        self.toast(i18n::t("cards.saved_watch_later"));
                    }
                }

                ui.add_space(8.0);
                if self.signed_in {
                    ui.add_sized(
                        Vec2::new(ui.available_width(), 28.0),
                        egui::TextEdit::singleline(&mut self.playlist_filter)
                            .hint_text(i18n::t("cards.search_playlists")),
                    );
                    ui.add_space(6.0);
                    if self.playlist_options_loading {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(
                                RichText::new(i18n::t("cards.loading_playlists"))
                                    .font(theme::regular(12.5))
                                    .color(theme::text_dim()),
                            );
                        });
                        ui.add_space(6.0);
                    }
                    let q_filter = self.playlist_filter.trim().to_ascii_lowercase();
                    ScrollArea::vertical()
                        .id_salt("playlist_picker_list")
                        .max_height(195.0)
                        .show(ui, |ui| {
                            let non_wl: Vec<(usize, PlaylistOption)> = self
                                .playlist_options
                                .iter()
                                .enumerate()
                                .filter(|(_, p)| {
                                    p.id != "WL"
                                        && (q_filter.is_empty()
                                            || p.title.to_ascii_lowercase().contains(&q_filter))
                                })
                                .map(|(i, p)| (i, p.clone()))
                                .collect();
                            if non_wl.is_empty() && !self.playlist_options_loading {
                                ui.label(
                                    RichText::new(i18n::t("cards.no_matching_playlists"))
                                        .font(theme::regular(12.5))
                                        .color(theme::text_dim()),
                                );
                            }
                            for (idx, opt) in non_wl {
                                let row_w = ui.available_width();
                                let (rect, resp) = ui.allocate_exact_size(
                                    Vec2::new(row_w, 38.0),
                                    Sense::click(),
                                );
                                let fill = if opt.is_added {
                                    theme::yt_blue().gamma_multiply(0.18)
                                } else if resp.hovered() {
                                    theme::chip_hover()
                                } else {
                                    theme::chip()
                                };
                                ui.painter().rect_filled(rect, 8.0, fill);

                                let thumb_rect = Rect::from_min_size(
                                    pos2(rect.left() + 6.0, rect.center().y - 13.0),
                                    Vec2::new(46.0, 26.0),
                                );
                                ui.painter().rect_filled(
                                    thumb_rect,
                                    5.0,
                                    Color32::from_rgb(38, 38, 44),
                                );
                                if let Some(u) = &opt.thumbnail_url {
                                    theme::paint_image_rounded(ui, u, thumb_rect, 5);
                                } else {
                                    theme::draw_icon_centered(
                                        ui.painter(),
                                        thumb_rect.center(),
                                        icon::LIST_MUSIC,
                                        13.0,
                                        theme::text_dim(),
                                    );
                                }

                                let ico = if opt.is_added {
                                    icon::CHECK
                                } else {
                                    icon::LIST_PLUS
                                };
                                theme::draw_icon_centered(
                                    ui.painter(),
                                    pos2(rect.right() - 18.0, rect.center().y),
                                    ico,
                                    15.0,
                                    if opt.is_added {
                                        theme::yt_blue()
                                    } else {
                                        theme::text_dim()
                                    },
                                );

                                let title_rect = Rect::from_min_max(
                                    pos2(thumb_rect.right() + 10.0, rect.top() + 4.0),
                                    pos2(rect.right() - 34.0, rect.bottom() - 4.0),
                                );
                                let mut t_ui =
                                    ui.new_child(egui::UiBuilder::new().max_rect(title_rect));
                                let clip = t_ui.clip_rect().intersect(title_rect);
                                t_ui.set_clip_rect(clip);
                                t_ui.with_layout(
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&opt.title)
                                                    .font(theme::medium(13.0))
                                                    .color(theme::text()),
                                            )
                                            .truncate(),
                                        );
                                    },
                                );

                                if resp.clicked() {
                                    let new_added = !opt.is_added;
                                    self.playlist_options[idx].is_added = new_added;
                                    let _ = self.backend.tx.send(Request::EditPlaylist {
                                        playlist_id: opt.id,
                                        playlist_title: opt.title,
                                        video_id: video.id.clone(),
                                        add: new_added,
                                    });
                                }
                                ui.add_space(4.0);
                            }
                        });

                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(i18n::t("cards.create_new_playlist"))
                            .font(theme::semibold(12.5))
                            .color(theme::text_dim()),
                    );
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(i18n::t("cards.visibility"))
                                .font(theme::regular(11.5))
                                .color(theme::text_dim()),
                        );
                        for vis in crate::model::PlaylistPrivacy::ALL {
                            let selected = self.new_playlist_privacy == vis;
                            if ui
                                .selectable_label(
                                    selected,
                                    RichText::new(vis.label())
                                        .font(theme::semibold(11.5))
                                        .color(if selected {
                                            theme::yt_blue()
                                        } else {
                                            theme::text_dim()
                                        }),
                                )
                                .clicked()
                            {
                                self.new_playlist_privacy = vis;
                            }
                        }
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let resp = ui.add_sized(
                            Vec2::new((ui.available_width() - 78.0).max(120.0), 32.0),
                            egui::TextEdit::singleline(&mut self.new_playlist_title)
                                .hint_text(i18n::t("cards.playlist_title_placeholder")),
                        );
                        let submit = ui
                            .add_sized(
                                Vec2::new(68.0, 32.0),
                                egui::Button::new(
                                    RichText::new(i18n::t("common.create"))
                                        .font(theme::semibold(12.5))
                                        .color(theme::on_accent()),
                                )
                                .fill(theme::yt_blue())
                                .corner_radius(8),
                            )
                            .clicked()
                            || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                        if submit {
                            let title = self.new_playlist_title.trim().to_owned();
                            if !title.is_empty() {
                                let _ = self.backend.tx.send(Request::CreatePlaylist {
                                    title,
                                    description: None,
                                    privacy: self.new_playlist_privacy,
                                    video_ids: vec![video.id.clone()],
                                });
                                self.new_playlist_title.clear();
                                close_now = true;
                            }
                        }
                    });
                } else {
                    ui.label(
                        RichText::new(i18n::t("cards.sign_in_to_save_playlists"))
                            .font(theme::regular(12.5))
                            .color(theme::text_dim()),
                    );
                }
            });
        let clicked_outside = self
            .playlist_modal_opened_at
            .is_some_and(|t| t.elapsed() > std::time::Duration::from_millis(120))
            && ctx.input(|i| i.pointer.any_pressed())
            && win_resp.as_ref().is_some_and(|r| {
                ctx.input(|i| i.pointer.interact_pos())
                    .is_some_and(|p| !r.response.rect.contains(p))
            });
        if !open || close_now || clicked_outside {
            self.playlist_modal_video = None;
            self.playlist_modal_opened_at = None;
        }
    }
}

pub(super) fn draw_video_grid(
    ui: &mut egui::Ui,
    heading: &str,
    items: &[VideoItem],
    loading: bool,
    has_more: bool,
) -> Option<GridAction> {
    draw_video_grid_opts(ui, heading, items, loading, has_more, false)
}

pub(super) fn draw_video_grid_opts(
    ui: &mut egui::Ui,
    heading: &str,
    items: &[VideoItem],
    loading: bool,
    has_more: bool,
    show_remove_history: bool,
) -> Option<GridAction> {
    draw_video_grid_with_flags(
        ui,
        heading,
        items,
        loading,
        has_more,
        show_remove_history,
        false,
    )
}

pub(super) fn draw_video_grid_with_flags(
    ui: &mut egui::Ui,
    heading: &str,
    items: &[VideoItem],
    loading: bool,
    has_more: bool,
    show_remove_history: bool,
    show_remove_playlist: bool,
) -> Option<GridAction> {
    draw_feed_grid_inner(
        ui,
        heading,
        items,
        None,
        false,
        loading,
        has_more,
        show_remove_history,
        show_remove_playlist,
        false,
    )
}

/// Renders a mixed feed (like Home) that separates `Short` entries into a dedicated
/// horizontal portrait Shorts shelf after the first row of regular 16:9 videos.
pub(super) fn draw_home_mixed_grid(
    ui: &mut egui::Ui,
    heading: &str,
    items: &[VideoItem],
    prioritized_shorts: &[VideoItem],
    scroll_to_top: bool,
    loading: bool,
    has_more: bool,
) -> Option<GridAction> {
    draw_feed_grid_inner(
        ui,
        heading,
        items,
        Some(prioritized_shorts),
        scroll_to_top,
        loading,
        has_more,
        false,
        false,
        true,
    )
}

pub(super) fn draw_history_feed(
    ui: &mut egui::Ui,
    heading: &str,
    items: &[VideoItem],
    playlist_history: &[PlaylistHistoryEntry],
    playlist_clear_confirm: &mut bool,
    filter: &mut super::HistoryFilter,
    loading: bool,
    has_more: bool,
    playlist_action: &mut Option<PlaylistHistoryAction>,
) -> Option<GridAction> {
    let mut action = None;
    let (shorts, videos): (Vec<&VideoItem>, Vec<&VideoItem>) =
        items.iter().partition(|it| it.is_short());

    ui.horizontal(|ui| {
        ui.label(RichText::new(heading).font(theme::bold(20.0)));
        if loading {
            ui.add_space(8.0);
            ui.spinner();
        }
    });
    ui.add_space(10.0);

    // Filter chips (All | Videos | Shorts | Playlists)
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let opts = [
            (super::HistoryFilter::All, i18n::tf("cards.history_all", &[("count", &items.len().to_string())])),
            (super::HistoryFilter::Videos, i18n::tf("cards.history_videos", &[("count", &videos.len().to_string())])),
            (super::HistoryFilter::Shorts, i18n::tf("cards.history_shorts", &[("count", &shorts.len().to_string())])),
            (super::HistoryFilter::Playlists, i18n::tf("cards.history_playlists", &[("count", &playlist_history.len().to_string())])),
        ];
        for (opt, lbl) in opts {
            let active = *filter == opt;
            let fill = if active {
                Color32::from_rgb(241, 241, 241)
            } else if theme::is_translucent() {
                Color32::from_rgba_unmultiplied(255, 255, 255, 16)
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
                        RichText::new(lbl).font(theme::medium(13.0)).color(text_col),
                    )
                    .fill(fill)
                    .corner_radius(16)
                    .min_size(Vec2::new(62.0, 30.0)),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                *filter = opt;
            }
        }
    });
    ui.add_space(12.0);

    if items.is_empty() && playlist_history.is_empty() && !loading {
        ui.label(
            RichText::new(i18n::t("cards.history_empty"))
                .font(theme::regular(14.0))
                .color(theme::text_dim()),
        );
        return None;
    }

    let auto = begin_middle_autoscroll(ui.ctx(), ("history_feed_scroll", heading));
    let sa = auto.apply_to(
        ScrollArea::vertical()
            .id_salt(("history_feed_scroll", heading))
            .wheel_scroll_multiplier(Vec2::new(1.0, 2.4))
            .auto_shrink([false, false]),
    );
    let scroll_out = sa.show(ui, |ui| {
            let avail = (ui.available_width() - 18.0).max(200.0);
            match *filter {
                super::HistoryFilter::All => {
                    if !playlist_history.is_empty() {
                        draw_playlist_history_shelf(
                            ui,
                            avail,
                            playlist_history,
                            filter,
                            playlist_action,
                        );
                        ui.add_space(16.0);
                    }
                    if !shorts.is_empty() {
                        draw_shorts_shelf(ui, "history_shorts", &shorts, &mut action);
                        ui.add_space(16.0);
                        if !videos.is_empty() {
                            ui.label(
                                RichText::new(i18n::t("common.videos"))
                                    .font(theme::bold(17.5))
                                    .color(theme::text()),
                            );
                            ui.add_space(10.0);
                        }
                    }
                    if !videos.is_empty() {
                        draw_history_video_rows(ui, avail, &videos, &mut action);
                    }
                }
                super::HistoryFilter::Videos => {
                    if videos.is_empty() && !loading {
                        ui.label(
                            RichText::new(i18n::t("cards.history_no_videos"))
                                .font(theme::regular(14.0))
                                .color(theme::text_dim()),
                        );
                    } else {
                        draw_history_video_rows(ui, avail, &videos, &mut action);
                    }
                }
                super::HistoryFilter::Shorts => {
                    if shorts.is_empty() && !loading {
                        ui.label(
                            RichText::new(i18n::t("cards.history_no_shorts"))
                                .font(theme::regular(14.0))
                                .color(theme::text_dim()),
                        );
                    } else {
                        let cols = ((avail / 188.0).floor() as usize).clamp(2, 7);
                        let spacing = 14.0;
                        let card_w = ((avail - spacing * (cols as f32 - 1.0)) / cols as f32)
                            .clamp(150.0, 210.0);
                        let thumb_h = (card_w * 16.0 / 9.0).round();
                        for row in shorts.chunks(cols) {
                            ui.horizontal_top(|ui| {
                                for (idx, item) in row.iter().enumerate() {
                                    draw_short_portrait_card(
                                        ui,
                                        item,
                                        card_w,
                                        thumb_h,
                                        false,
                                        &mut action,
                                    );
                                    if idx + 1 < row.len() {
                                        ui.add_space(spacing);
                                    }
                                }
                            });
                            ui.add_space(16.0);
                        }
                    }
                }
                super::HistoryFilter::Playlists => {
                    draw_playlist_history_tab(
                        ui,
                        avail,
                        playlist_history,
                        playlist_clear_confirm,
                        playlist_action,
                    );
                }
            }

            if *filter != super::HistoryFilter::Playlists && has_more && !loading {
                ui.add_space(8.0);
                if ui
                    .add(
                        egui::Button::new(RichText::new(i18n::t("common.load_more")).font(theme::medium(13.0)))
                            .fill(theme::chip())
                            .corner_radius(18),
                    )
                    .clicked()
                {
                    action = Some(GridAction::LoadMore);
                }
            }
        });
    auto.finish(ui.ctx(), &scroll_out);

    if *filter != super::HistoryFilter::Playlists && has_more && !loading && action.is_none() {
        let remaining = scroll_out.content_size.y
            - (scroll_out.state.clamped_offset().y + scroll_out.inner_rect.height());
        if remaining < 450.0 {
            action = Some(GridAction::LoadMore);
        }
    }

    action
}

fn format_playlist_history_age(last_played_unix: u64) -> String {
    if last_played_unix == 0 {
        return String::new();
    }
    let now = super::unix_now_secs() as u64;
    let diff = now.saturating_sub(last_played_unix);
    let raw = if diff < 60 {
        format!("{} seconds ago", diff.max(1))
    } else if diff < 3600 {
        let m = diff / 60;
        if m == 1 { "1 minute ago".to_owned() } else { format!("{m} minutes ago") }
    } else if diff < 86400 {
        let h = diff / 3600;
        if h == 1 { "1 hour ago".to_owned() } else { format!("{h} hours ago") }
    } else if diff < 86400 * 7 {
        let d = diff / 86400;
        if d == 1 { "1 day ago".to_owned() } else { format!("{d} days ago") }
    } else if diff < 86400 * 30 {
        let w = diff / (86400 * 7);
        if w == 1 { "1 week ago".to_owned() } else { format!("{w} weeks ago") }
    } else {
        let mo = diff / (86400 * 30);
        if mo == 1 { "1 month ago".to_owned() } else { format!("{mo} months ago") }
    };
    crate::region::localize_yt_meta(&raw)
}

fn draw_playlist_history_shelf(
    ui: &mut egui::Ui,
    avail: f32,
    playlists: &[PlaylistHistoryEntry],
    filter: &mut super::HistoryFilter,
    playlist_action: &mut Option<PlaylistHistoryAction>,
) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(i18n::t("pages.history.playlist_section_title"))
                .font(theme::bold(17.5))
                .color(theme::text()),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(i18n::t("common.show_all"))
                            .font(theme::medium(12.5))
                            .color(theme::yt_blue()),
                    )
                    .fill(Color32::TRANSPARENT)
                    .corner_radius(14),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                *filter = super::HistoryFilter::Playlists;
            }
        });
    });
    ui.add_space(8.0);
    let card_w = (avail * 0.28).clamp(220.0, 260.0);
    let thumb_h = (card_w * 9.0 / 16.0).round();
    ScrollArea::horizontal()
        .id_salt("history_playlists_shelf")
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                for pl in playlists.iter().take(12) {
                    draw_playlist_history_card(ui, pl, card_w, thumb_h, playlist_action);
                }
            });
        });
}

fn draw_playlist_history_tab(
    ui: &mut egui::Ui,
    avail: f32,
    playlists: &[PlaylistHistoryEntry],
    clear_confirm: &mut bool,
    playlist_action: &mut Option<PlaylistHistoryAction>,
) {
    if playlists.is_empty() {
        ui.label(
            RichText::new(i18n::t("cards.history_no_playlists"))
                .font(theme::regular(14.0))
                .color(theme::text_dim()),
        );
        return;
    }

    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(i18n::t("pages.history.playlist_section_title"))
                .font(theme::bold(17.5))
                .color(theme::text()),
        );
        ui.add_space(8.0);
        if !*clear_confirm
            && ui
                .add(
                    egui::Button::new(
                        RichText::new(format!(
                            "{}  {}",
                            icon::TRASH_2,
                            i18n::t("pages.history.playlist_clear_btn")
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
            *clear_confirm = true;
        }
    });

    if *clear_confirm {
        ui.add_space(8.0);
        Frame::new()
            .fill(theme::surface())
            .stroke(Stroke::new(1.0, theme::YT_RED.gamma_multiply(0.6)))
            .corner_radius(10)
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(i18n::t("pages.history.playlist_confirm_clear"))
                            .font(theme::medium(13.0))
                            .color(Color32::WHITE),
                    );
                    ui.add_space(8.0);
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(i18n::t("pages.history.confirm_clear_btn"))
                                    .font(theme::semibold(12.5))
                                    .color(Color32::WHITE),
                            )
                            .fill(theme::YT_RED)
                            .corner_radius(16),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        *playlist_action = Some(PlaylistHistoryAction::RequestClearAll);
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(i18n::t("common.cancel"))
                                    .font(theme::medium(12.5))
                                    .color(theme::text()),
                            )
                            .fill(theme::chip())
                            .corner_radius(16),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        *clear_confirm = false;
                    }
                });
            });
    }

    ui.add_space(12.0);
    let cols = ((avail / 270.0).floor() as usize).clamp(1, 5);
    let spacing = 16.0;
    let card_w = ((avail - spacing * (cols as f32 - 1.0)) / cols as f32)
        .max(160.0)
        .min(avail);
    let thumb_h = (card_w * 9.0 / 16.0).round();
    for row in playlists.chunks(cols) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = spacing;
            for pl in row {
                draw_playlist_history_card(ui, pl, card_w, thumb_h, playlist_action);
            }
        });
        ui.add_space(16.0);
    }
}

fn draw_playlist_history_card(
    ui: &mut egui::Ui,
    pl: &PlaylistHistoryEntry,
    card_w: f32,
    thumb_h: f32,
    playlist_action: &mut Option<PlaylistHistoryAction>,
) {
    let card_h = thumb_h + 76.0;
    let (card_rect, card_resp) = ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
    let hovered = card_resp.hovered() || ui.rect_contains_pointer(card_rect);
    let hover_t = ui.ctx().animate_bool_with_time(
        egui::Id::unique(("pl_hist_hover", &pl.browse_id)),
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
            Color32::from_rgba_unmultiplied(40, 34, 32, (210.0 * hover_t) as u8),
        );
    }

    let mut sub_interacted = false;
    let mut card_ui = ui.new_child(egui::UiBuilder::new().max_rect(card_rect));
    let cclip = card_ui.clip_rect().intersect(card_rect);
    card_ui.set_clip_rect(cclip);
    card_ui.vertical(|ui| {
        ui.add_space(5.0);
        let (trect, _) = ui.allocate_exact_size(Vec2::new(card_w, thumb_h - 5.0), Sense::hover());
        let stack_bar = Rect::from_min_max(
            pos2(trect.left() + 12.0, trect.top() - 4.5),
            pos2(trect.right() - 12.0, trect.top() - 1.5),
        );
        ui.painter().rect_filled(
            stack_bar,
            egui::CornerRadius {
                nw: 4,
                ne: 4,
                sw: 0,
                se: 0,
            },
            if theme::is_dark() {
                Color32::from_rgb(66, 66, 74)
            } else {
                Color32::from_rgb(198, 198, 206)
            },
        );
        let fallback_thumb = pl
            .last_video_id
            .as_deref()
            .filter(|id| !id.is_empty() && !id.starts_with("local:"))
            .map(|id| format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"));
        let painted = theme::paint_image_cover_rounded_fallback(
            ui,
            pl.thumbnail_url.as_deref(),
            fallback_thumb.as_deref(),
            trect,
            12,
        );
        if !painted {
            ui.painter()
                .rect_filled(trect, 12.0, Color32::from_rgb(32, 32, 38));
            theme::draw_icon_centered(
                ui.painter(),
                trect.center(),
                icon::LIST_MUSIC,
                30.0,
                theme::text_dim(),
            );
        }

        // Bottom-right count / Mix badge
        let badge_label = if pl.is_mix {
            "Mix".to_owned()
        } else if !pl.video_count_text.is_empty() {
            crate::region::localize_yt_meta(&pl.video_count_text)
        } else {
            "Playlist".to_owned()
        };
        let galley = ui
            .painter()
            .layout_no_wrap(badge_label, theme::medium(11.0), Color32::WHITE);
        let badge_w = (galley.size().x + 30.0).max(58.0);
        let badge_sz = vec2(badge_w, 22.0);
        let badge = Rect::from_min_size(trect.max - badge_sz - vec2(7.0, 7.0), badge_sz);
        ui.painter()
            .rect_filled(badge, 5.0, Color32::from_black_alpha(210));
        theme::draw_icon_centered(
            ui.painter(),
            pos2(badge.left() + 13.0, badge.center().y),
            icon::LIST_MUSIC,
            11.0,
            Color32::WHITE,
        );
        ui.painter().galley(
            pos2(badge.left() + 23.0, badge.center().y - galley.size().y * 0.5),
            galley,
            Color32::WHITE,
        );

        // Bottom-left quick Resume / Play pill button
        let play_lbl = if pl.last_video_id.is_some() {
            i18n::t("cards.playlist_resume")
        } else {
            i18n::t("common.play")
        };
        let pgalley = ui
            .painter()
            .layout_no_wrap(play_lbl.to_owned(), theme::semibold(11.5), Color32::WHITE);
        let p_w = (pgalley.size().x + 30.0).max(66.0);
        let p_rect = Rect::from_min_size(
            pos2(trect.left() + 7.0, trect.bottom() - 24.0 - 7.0),
            vec2(p_w, 24.0),
        );
        let p_resp = ui.interact(
            p_rect,
            egui::Id::unique(("pl_hist_play", &pl.browse_id)),
            Sense::click(),
        );
        if p_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let p_fill = if p_resp.hovered() {
            theme::yt_red_or_accent()
        } else {
            Color32::from_rgba_unmultiplied(15, 15, 18, 220)
        };
        let p_fg = if p_resp.hovered() {
            theme::on_yt_red_or_accent()
        } else {
            Color32::WHITE
        };
        ui.painter().rect_filled(p_rect, 12.0, p_fill);
        theme::draw_icon_centered(
            ui.painter(),
            pos2(p_rect.left() + 14.0, p_rect.center().y),
            icon::PLAY,
            10.5,
            p_fg,
        );
        ui.painter().text(
            pos2(p_rect.left() + 22.0, p_rect.center().y),
            Align2::LEFT_CENTER,
            play_lbl,
            theme::semibold(11.5),
            p_fg,
        );
        if p_resp.clicked() {
            sub_interacted = true;
            *playlist_action = Some(PlaylistHistoryAction::Play {
                entry: pl.clone(),
                resume: true,
                shuffle: false,
            });
        } else if p_resp.hovered() {
            sub_interacted = true;
        }

        ui.add_space(7.0);
        ui.horizontal_top(|ui| {
            let text_w = (card_w - 30.0).max(100.0);
            ui.vertical(|ui| {
                ui.set_max_width(text_w);
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.add(
                    egui::Label::new(
                        RichText::new(&pl.title)
                            .font(theme::semibold(13.5))
                            .color(theme::text()),
                    )
                    .truncate(),
                );
                let age = format_playlist_history_age(pl.last_played_unix);
                let meta_line = match (!pl.owner_name.trim().is_empty(), !age.is_empty()) {
                    (true, true) => format!("{}  ·  {age}", pl.owner_name.trim()),
                    (true, false) => pl.owner_name.trim().to_owned(),
                    (false, true) => age,
                    (false, false) => String::new(),
                };
                if !meta_line.is_empty() {
                    ui.add(
                        egui::Label::new(
                            RichText::new(meta_line)
                                .font(theme::regular(12.0))
                                .color(theme::text_dim()),
                        )
                        .truncate(),
                    );
                }
                if let Some(last_title) = pl.last_video_title.as_deref().filter(|s| !s.is_empty())
                {
                    ui.add(
                        egui::Label::new(
                            RichText::new(i18n::tf(
                                "cards.playlist_last_track",
                                &[("title", last_title)],
                            ))
                            .font(theme::regular(11.5))
                            .color(theme::text_dim()),
                        )
                        .truncate(),
                    );
                }
            });
            ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                let (mrect, mresp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
                if mresp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    ui.painter().circle_filled(
                        mrect.center(),
                        11.0,
                        Color32::from_white_alpha(24),
                    );
                }
                theme::draw_icon_centered(
                    ui.painter(),
                    mrect.center(),
                    icon::ELLIPSIS_VERTICAL,
                    14.0,
                    theme::text_dim(),
                );
                mresp.context_menu(|ui| {
                    draw_playlist_history_menu(ui, pl, playlist_action);
                });
                if mresp.clicked() {
                    egui::Popup::toggle_id(ui.ctx(), mresp.id);
                    sub_interacted = true;
                }
                egui::Popup::menu(&mresp).show(|ui| {
                    draw_playlist_history_menu(ui, pl, playlist_action);
                });
                if mresp.hovered() {
                    sub_interacted = true;
                }
            });
        });
    });

    card_resp.context_menu(|ui| {
        draw_playlist_history_menu(ui, pl, playlist_action);
    });

    if card_resp.clicked() && !sub_interacted && playlist_action.is_none() {
        *playlist_action = Some(PlaylistHistoryAction::Open {
            browse_id: pl.browse_id.clone(),
            title: pl.title.clone(),
            is_mix: pl.is_mix,
            last_video_id: pl.last_video_id.clone(),
            thumbnail_url: pl.thumbnail_url.clone(),
        });
    }
}

fn draw_playlist_history_menu(
    ui: &mut egui::Ui,
    pl: &PlaylistHistoryEntry,
    playlist_action: &mut Option<PlaylistHistoryAction>,
) {
    ui.set_width(228.0);
    ui.spacing_mut().item_spacing.y = 2.0;
    if pl.last_video_id.is_some() {
        if draw_menu_action_row(ui, icon::PLAY, i18n::t("cards.playlist_resume"), false) {
            *playlist_action = Some(PlaylistHistoryAction::Play {
                entry: pl.clone(),
                resume: true,
                shuffle: false,
            });
            ui.close();
        }
        if !pl.is_mix
            && draw_menu_action_row(
                ui,
                icon::HISTORY,
                i18n::t("cards.playlist_play_start"),
                false,
            )
        {
            *playlist_action = Some(PlaylistHistoryAction::Play {
                entry: pl.clone(),
                resume: false,
                shuffle: false,
            });
            ui.close();
        }
    } else if draw_menu_action_row(ui, icon::PLAY, i18n::t("common.play"), false) {
        *playlist_action = Some(PlaylistHistoryAction::Play {
            entry: pl.clone(),
            resume: false,
            shuffle: false,
        });
        ui.close();
    }
    if !pl.is_mix {
        if draw_menu_action_row(ui, icon::SPARKLES, i18n::t("common.shuffle"), false) {
            *playlist_action = Some(PlaylistHistoryAction::Play {
                entry: pl.clone(),
                resume: false,
                shuffle: true,
            });
            ui.close();
        }
        if draw_menu_action_row(ui, icon::LIST_MUSIC, i18n::t("cards.playlist_open"), false) {
            *playlist_action = Some(PlaylistHistoryAction::Open {
                browse_id: pl.browse_id.clone(),
                title: pl.title.clone(),
                is_mix: false,
                last_video_id: pl.last_video_id.clone(),
                thumbnail_url: pl.thumbnail_url.clone(),
            });
            ui.close();
        }
        if draw_menu_action_row(ui, icon::LIST_PLUS, i18n::t("cards.add_to_queue"), false) {
            *playlist_action = Some(PlaylistHistoryAction::AddToQueue {
                browse_id: pl.browse_id.clone(),
                title: pl.title.clone(),
            });
            ui.close();
        }
    }
    if let Some(cid) = pl.owner_channel_id.as_deref().filter(|s| !s.is_empty()) {
        if draw_menu_action_row(ui, icon::USER, i18n::t("cards.go_to_channel"), false) {
            *playlist_action = Some(PlaylistHistoryAction::OpenChannel {
                channel_id: cid.to_owned(),
                name: if pl.owner_name.is_empty() {
                    "Channel".to_owned()
                } else {
                    pl.owner_name.clone()
                },
            });
            ui.close();
        }
    }
    if draw_menu_action_row(ui, icon::COPY, i18n::t("common.copy_link"), false) {
        *playlist_action = Some(PlaylistHistoryAction::CopyLink {
            browse_id: pl.browse_id.clone(),
            is_mix: pl.is_mix,
        });
        ui.close();
    }
    draw_menu_divider(ui);
    if draw_menu_action_row(
        ui,
        icon::TRASH_2,
        i18n::t("cards.remove_from_playlist_history"),
        true,
    ) {
        *playlist_action = Some(PlaylistHistoryAction::Remove {
            browse_id: pl.browse_id.clone(),
        });
        ui.close();
    }
}

fn draw_history_video_rows(
    ui: &mut egui::Ui,
    avail: f32,
    videos: &[&VideoItem],
    action: &mut Option<GridAction>,
) {
    let cols = ((avail / 305.0).floor() as usize).clamp(1, 5);
    let spacing = 16.0;
    let card_w = ((avail - spacing * (cols as f32 - 1.0)) / cols as f32).max(180.0);
    let thumb_h = card_w * 9.0 / 16.0;
    for row in videos.chunks(cols) {
        draw_video_card_row(
            ui,
            row,
            card_w,
            thumb_h,
            spacing,
            true,
            false,
            false,
            action,
        );
        ui.add_space(18.0);
    }
}

pub(super) fn draw_shorts_portrait_grid(
    ui: &mut egui::Ui,
    heading: &str,
    items: &[VideoItem],
    loading: bool,
) -> Option<GridAction> {
    let mut action = None;
    if draw_grid_header_or_loading(ui, heading, items.is_empty(), loading, false) {
        return None;
    }
    if items.is_empty() && !loading {
        ui.label(
            RichText::new(i18n::t("cards.no_shorts_found"))
                .font(theme::regular(14.0))
                .color(theme::text_dim()),
        );
        return None;
    }
    let auto = begin_middle_autoscroll(ui.ctx(), ("shorts_grid", heading));
    let scroll_out = auto
        .apply_to(
            ScrollArea::vertical()
                .id_salt(("shorts_grid", heading))
                .wheel_scroll_multiplier(Vec2::new(1.0, 2.4))
                .auto_shrink([false, false]),
        )
        .show(ui, |ui| {
            draw_shorts_portrait_rows(ui, items, loading, false, &mut action);
        });
    auto.finish(ui.ctx(), &scroll_out);
    action
}

pub(super) fn draw_shorts_portrait_grid_body(
    ui: &mut egui::Ui,
    heading: &str,
    items: &[VideoItem],
    loading: bool,
    has_more: bool,
) -> Option<GridAction> {
    let mut action = None;
    if draw_grid_header_or_loading(ui, heading, items.is_empty(), loading, false) {
        return None;
    }
    if items.is_empty() && !loading {
        ui.label(
            RichText::new(i18n::t("cards.no_shorts_found"))
                .font(theme::regular(14.0))
                .color(theme::text_dim()),
        );
        return None;
    }
    draw_shorts_portrait_rows(ui, items, loading, has_more, &mut action);
    action
}

fn draw_shorts_portrait_rows(
    ui: &mut egui::Ui,
    items: &[VideoItem],
    loading: bool,
    has_more: bool,
    action: &mut Option<GridAction>,
) {
    let avail = (ui.available_width() - 18.0).max(200.0);
    let cols = ((avail / 188.0).floor() as usize).clamp(2, 7);
    let spacing = 14.0;
    let card_w = ((avail - spacing * (cols as f32 - 1.0)) / cols as f32).clamp(150.0, 210.0);
    let thumb_h = (card_w * 16.0 / 9.0).round();
    for row in items.chunks(cols) {
        ui.horizontal_top(|ui| {
            for (idx, item) in row.iter().enumerate() {
                draw_short_portrait_card(ui, item, card_w, thumb_h, false, action);
                if idx + 1 < row.len() {
                    ui.add_space(spacing);
                }
            }
        });
        ui.add_space(16.0);
    }
    if loading && !items.is_empty() {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.spinner();
            ui.add_space(6.0);
            ui.label(
                RichText::new(i18n::t("common.loading_more"))
                    .font(theme::regular(12.5))
                    .color(theme::text_dim()),
            );
        });
    } else if has_more && !loading {
        ui.add_space(8.0);
        if ui
            .add(
                egui::Button::new(RichText::new(i18n::t("common.load_more")).font(theme::medium(13.0)))
                    .fill(theme::chip())
                    .corner_radius(18),
            )
            .clicked()
        {
            *action = Some(GridAction::LoadMore);
        }
    }
}

pub(super) fn draw_video_grid_body_with_shorts(
    ui: &mut egui::Ui,
    heading: &str,
    items: &[VideoItem],
    loading: bool,
    has_more: bool,
    split_shorts_shelf: bool,
    shorts_shelf_salt: &str,
) -> Option<GridAction> {
    let mut action = None;
    if draw_grid_header_or_loading(ui, heading, items.is_empty(), loading, false) {
        return None;
    }

    if items.is_empty() && !loading {
        ui.label(
            RichText::new(i18n::t("cards.no_videos_found"))
                .font(theme::regular(14.0))
                .color(theme::text_dim()),
        );
        return None;
    }

    draw_feed_grid_body_inner(
        ui,
        shorts_shelf_salt,
        items,
        None,
        loading,
        has_more,
        false,
        false,
        split_shorts_shelf,
        split_shorts_shelf,
        &mut action,
    );
    action
}

#[allow(clippy::too_many_arguments)]
fn draw_feed_grid_body_inner(
    ui: &mut egui::Ui,
    heading: &str,
    items: &[VideoItem],
    prioritized_shorts: Option<&[VideoItem]>,
    loading: bool,
    has_more: bool,
    show_remove_history: bool,
    show_remove_playlist: bool,
    split_shorts_shelf: bool,
    show_feed_feedback: bool,
    action: &mut Option<GridAction>,
) {
    let avail = (ui.available_width() - 18.0).max(200.0);
    let cols = ((avail / 305.0).floor() as usize).clamp(1, 5);
    let spacing = 16.0;
    let card_w = ((avail - spacing * (cols as f32 - 1.0)) / cols as f32).max(180.0);
    let thumb_h = card_w * 9.0 / 16.0;

    let (regulars, fallback_shorts): (Vec<&VideoItem>, Vec<&VideoItem>) = if split_shorts_shelf {
        items.iter().partition(|it| !it.is_short())
    } else {
        (items.iter().collect(), Vec::new())
    };
    let shorts: Vec<&VideoItem> = match prioritized_shorts {
        Some(ov) if !ov.is_empty() => ov.iter().collect(),
        _ => fallback_shorts,
    };

    let split_at = if !shorts.is_empty() {
        cols.min(regulars.len())
    } else {
        regulars.len()
    };

    for row in regulars[..split_at].chunks(cols) {
        draw_video_card_row(
            ui,
            row,
            card_w,
            thumb_h,
            spacing,
            show_remove_history,
            show_remove_playlist,
            show_feed_feedback,
            action,
        );
        ui.add_space(18.0);
    }

    if !shorts.is_empty() {
        draw_shorts_shelf(ui, heading, &shorts, action);
        ui.add_space(20.0);
    }

    for row in regulars[split_at..].chunks(cols) {
        draw_video_card_row(
            ui,
            row,
            card_w,
            thumb_h,
            spacing,
            show_remove_history,
            show_remove_playlist,
            show_feed_feedback,
            action,
        );
        ui.add_space(18.0);
    }

    if loading && !items.is_empty() {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.spinner();
            ui.add_space(6.0);
            ui.label(
                RichText::new(i18n::t("common.loading_more"))
                    .font(theme::regular(12.5))
                    .color(theme::text_dim()),
            );
        });
    } else if has_more && !loading {
        ui.add_space(8.0);
        if ui
            .add(
                egui::Button::new(RichText::new(i18n::t("common.load_more")).font(theme::medium(13.0)))
                    .fill(theme::chip())
                    .corner_radius(18),
            )
            .clicked()
        {
            *action = Some(GridAction::LoadMore);
        }
    }
}

#[derive(Clone, Default)]
struct MiddleAutoScroll {
    anchor: Option<egui::Pos2>,
    pressed_at: Option<std::time::Instant>,
    active: bool,
    scroll_y: f32,
    max_scroll_y: f32,
    viewport_rect: Option<Rect>,
}

pub(super) struct MiddleAutoScrollFrame {
    id: egui::Id,
    state: MiddleAutoScroll,
    active_dy: f32,
}

fn middle_autoscroll_suppress_frame_id() -> egui::Id {
    egui::Id::unique("middle_autoscroll_suppress_frame_nr")
}

pub(super) fn middle_autoscroll_suppressed(ctx: &egui::Context) -> bool {
    let cur = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| d.get_temp::<u64>(middle_autoscroll_suppress_frame_id()))
        .is_some_and(|f| f == cur)
}

pub(super) fn begin_middle_autoscroll(
    ctx: &egui::Context,
    salt: impl std::hash::Hash + std::fmt::Debug,
) -> MiddleAutoScrollFrame {
    let id = egui::Id::unique(("mid_autoscroll", salt));
    let mut state = ctx
        .data_mut(|d| d.get_temp::<MiddleAutoScroll>(id))
        .unwrap_or_default();

    let (mid_pressed, mid_down, mid_released, ptr_pos, dt) = ctx.input(|i| {
        (
            i.pointer.button_pressed(egui::PointerButton::Middle),
            i.pointer.button_down(egui::PointerButton::Middle),
            i.pointer.button_released(egui::PointerButton::Middle),
            i.pointer.interact_pos().or_else(|| i.pointer.hover_pos()),
            i.stable_dt,
        )
    });

    if mid_pressed {
        if let Some(p) = ptr_pos {
            if state.viewport_rect.is_some_and(|r| r.contains(p)) {
                state.anchor = Some(p);
                state.pressed_at = Some(std::time::Instant::now());
                state.active = false;
            }
        }
    }

    let mut active_dy = 0.0f32;
    let mut suppress = false;
    if mid_down {
        if let (Some(anc), Some(p)) = (state.anchor, ptr_pos) {
            let dist = (p - anc).length();
            let held = state
                .pressed_at
                .is_some_and(|t| t.elapsed() >= std::time::Duration::from_millis(150));
            if !state.active && (dist >= 6.0 || held) {
                state.active = true;
            }
            if state.active {
                suppress = true;
                active_dy = p.y - anc.y;
                let step = compute_autoscroll_step(active_dy, dt);
                if step.abs() > 0.001 {
                    state.scroll_y = (state.scroll_y + step).clamp(0.0, state.max_scroll_y);
                }
                ctx.set_cursor_icon(CursorIcon::ResizeVertical);
                ctx.request_repaint();
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(32));
            }
        }
    } else {
        if mid_released && state.active {
            suppress = true;
        }
        state.anchor = None;
        state.pressed_at = None;
        state.active = false;
    }

    if suppress {
        let cur = ctx.cumulative_frame_nr();
        ctx.data_mut(|d| d.insert_temp(middle_autoscroll_suppress_frame_id(), cur));
    }

    MiddleAutoScrollFrame {
        id,
        state,
        active_dy,
    }
}

impl MiddleAutoScrollFrame {
    pub(super) fn apply_to(&self, sa: ScrollArea) -> ScrollArea {
        if self.state.active {
            sa.vertical_scroll_offset(self.state.scroll_y)
        } else {
            sa
        }
    }

    pub(super) fn finish<R>(
        mut self,
        ctx: &egui::Context,
        scroll_out: &egui::scroll_area::ScrollAreaOutput<R>,
    ) {
        self.state.viewport_rect = Some(scroll_out.inner_rect);
        self.state.max_scroll_y =
            (scroll_out.content_size.y - scroll_out.inner_rect.height()).max(0.0);
        if !self.state.active {
            self.state.scroll_y = scroll_out.state.clamped_offset().y;
        } else if let Some(anc) = self.state.anchor {
            draw_autoscroll_indicator(ctx, anc, self.active_dy);
        }
        ctx.data_mut(|d| d.insert_temp(self.id, self.state));
    }
}

pub(super) fn compute_autoscroll_step(dy: f32, dt: f32) -> f32 {
    const DEADZONE: f32 = 10.0;
    let abs_dy = dy.abs();
    if abs_dy <= DEADZONE {
        return 0.0;
    }
    let excess = abs_dy - DEADZONE;
    let speed_px_per_sec = excess * 7.5 + (excess * excess) * 0.055;
    dy.signum() * speed_px_per_sec * dt.clamp(0.001, 0.05)
}

fn draw_autoscroll_indicator(ctx: &egui::Context, anchor: egui::Pos2, dy: f32) {
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::unique("middle_autoscroll_indicator"),
    ));
    let r = 15.0;
    painter.circle_filled(anchor, r, Color32::from_rgba_unmultiplied(24, 24, 28, 225));
    painter.circle_stroke(anchor, r, Stroke::new(1.2, Color32::from_white_alpha(150)));
    painter.circle_filled(anchor, 2.3, Color32::from_white_alpha(230));

    let up_col = if dy < -10.0 {
        Color32::WHITE
    } else {
        Color32::from_white_alpha(140)
    };
    let dn_col = if dy > 10.0 {
        Color32::WHITE
    } else {
        Color32::from_white_alpha(140)
    };
    let up_tri = vec![
        pos2(anchor.x, anchor.y - 10.5),
        pos2(anchor.x - 4.0, anchor.y - 5.5),
        pos2(anchor.x + 4.0, anchor.y - 5.5),
    ];
    let dn_tri = vec![
        pos2(anchor.x, anchor.y + 10.5),
        pos2(anchor.x - 4.0, anchor.y + 5.5),
        pos2(anchor.x + 4.0, anchor.y + 5.5),
    ];
    painter.add(egui::Shape::convex_polygon(up_tri, up_col, Stroke::NONE));
    painter.add(egui::Shape::convex_polygon(dn_tri, dn_col, Stroke::NONE));
}

fn feed_scroll_area(
    ctx: &egui::Context,
    heading: &str,
    scroll_to_top: bool,
) -> (MiddleAutoScrollFrame, ScrollArea) {
    let mut auto = begin_middle_autoscroll(ctx, ("feed_grid", heading));
    let area = ScrollArea::vertical()
        .id_salt(heading)
        .wheel_scroll_multiplier(Vec2::new(1.0, 2.4))
        .auto_shrink([false, false]);
    let area = if scroll_to_top {
        // Cancel middle-button motion so it cannot restore the old offset next frame.
        auto.state = MiddleAutoScroll::default();
        area.vertical_scroll_offset(0.0)
    } else {
        auto.apply_to(area)
    };
    (auto, area)
}

#[test]
fn home_scroll_reset_does_not_pin_subsequent_frames() {
    let ctx = egui::Context::default();
    let frame = |reset, offset: Option<f32>| {
        let mut y = 0.0;
        let mut output = ctx.run_ui(Default::default(), |ui| {
            let (auto, mut area) = feed_scroll_area(ui.ctx(), "home", reset);
            if let Some(value) = offset {
                area = area.vertical_scroll_offset(value);
            }
            let out = area.max_height(100.0).show(ui, |ui| ui.set_min_height(1000.0));
            y = out.state.clamped_offset().y;
            auto.finish(ui.ctx(), &out);
        });
        output.textures_delta.clear(); // No renderer consumes the font atlas in this test.
        y
    };
    frame(false, Some(350.0));
    assert_eq!(frame(false, None), 350.0);
    assert_eq!(frame(true, None), 0.0);
    frame(false, Some(125.0));
    assert_eq!(frame(false, None), 125.0);
}

fn draw_feed_grid_inner(
    ui: &mut egui::Ui,
    heading: &str,
    items: &[VideoItem],
    prioritized_shorts: Option<&[VideoItem]>,
    scroll_to_top: bool,
    loading: bool,
    has_more: bool,
    show_remove_history: bool,
    show_remove_playlist: bool,
    split_shorts_shelf: bool,
) -> Option<GridAction> {
    let mut action = None;
    let has_shorts_below = prioritized_shorts.is_some_and(|s| !s.is_empty());
    if draw_grid_header_or_loading(ui, heading, items.is_empty(), loading, has_shorts_below) {
        return None;
    }

    if items.is_empty() && !loading {
        ui.label(
            RichText::new(i18n::t("cards.no_videos_found"))
                .font(theme::regular(14.0))
                .color(theme::text_dim()),
        );
        return None;
    }

    let (auto, sa) = feed_scroll_area(ui.ctx(), heading, scroll_to_top);
    let scroll_out = sa.show(ui, |ui| {
        draw_feed_grid_body_inner(
            ui,
            heading,
            items,
            prioritized_shorts,
            loading,
            has_more,
            show_remove_history,
            show_remove_playlist,
            split_shorts_shelf,
            !show_remove_history && !show_remove_playlist,
            &mut action,
        );
    });
    auto.finish(ui.ctx(), &scroll_out);

    if has_more && !loading && action.is_none() {
        let remaining = scroll_out.content_size.y
            - (scroll_out.state.clamped_offset().y + scroll_out.inner_rect.height());
        if remaining < 450.0 {
            action = Some(GridAction::LoadMore);
        }
    }

    action
}

fn draw_grid_header_or_loading(
    ui: &mut egui::Ui,
    heading: &str,
    items_empty: bool,
    loading: bool,
    has_extra_below: bool,
) -> bool {
    let show_spinner = loading && items_empty;
    if !heading.is_empty() {
        ui.horizontal(|ui| {
            ui.label(RichText::new(heading).font(theme::bold(20.0)));
            if show_spinner && has_extra_below {
                ui.add_space(8.0);
                ui.spinner();
            }
        });
        ui.add_space(10.0);
    }
    if show_spinner && !has_extra_below {
        let top_pad = ((ui.available_height() - 56.0) * 0.38).max(32.0);
        ui.add_space(top_pad);
        ui.vertical_centered(|ui| {
            ui.spinner();
            ui.add_space(8.0);
            ui.label(
                RichText::new(i18n::t("cards.loading_videos"))
                    .font(theme::regular(13.0))
                    .color(theme::text_dim()),
            );
        });
        return true;
    }
    if show_spinner && heading.is_empty() && has_extra_below {
        ui.add_space(10.0);
        ui.vertical_centered(|ui| {
            ui.spinner();
        });
        ui.add_space(10.0);
    }
    false
}

#[derive(Clone, Default)]
struct ShortsShelfDrag {
    scroll_x: f32,
    max_scroll: f32,
    visible_w: f32,
    has_layout: bool,
    dragging: bool,
    drag_dist: f32,
    suppress_click: bool,
}

fn draw_shorts_shelf(
    ui: &mut egui::Ui,
    id_salt: &str,
    shorts: &[&VideoItem],
    action: &mut Option<GridAction>,
) {
    let drag_id = egui::Id::unique(("shorts_shelf_drag", id_salt));
    let mut drag_state = ui
        .ctx()
        .data_mut(|d| d.get_temp::<ShortsShelfDrag>(drag_id))
        .unwrap_or_default();
    let mut step_left = false;
    let mut step_right = false;

    ui.add_space(4.0);
    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), 34.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            let (irec, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
            theme::draw_shorts_icon(ui.painter(), irec.center(), 18.0, theme::YT_RED);
            ui.add_space(4.0);
            ui.label(
                RichText::new(i18n::t("nav.shorts"))
                    .font(theme::bold(19.0))
                    .color(theme::text()),
            );
            if let Some(first) = shorts.first() {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(format!("{}  {}", icon::PLAY, i18n::t("cards.play_shorts")))
                                    .font(theme::medium(12.5))
                                    .color(theme::text()),
                            )
                            .min_size(Vec2::new(0.0, 32.0))
                            .fill(theme::chip())
                            .corner_radius(16),
                        )
                        .clicked()
                    {
                        *action = Some(GridAction::Open((*first).clone()));
                    }
                    ui.add_space(6.0);
                    if icon_circle_button(ui, icon::CHEVRON_RIGHT, 15.0, i18n::t("cards.scroll_shorts_right")) {
                        step_right = true;
                    }
                    ui.add_space(2.0);
                    if icon_circle_button(ui, icon::CHEVRON_LEFT, 15.0, i18n::t("cards.scroll_shorts_left")) {
                        step_left = true;
                    }
                });
            }
        },
    );
    ui.add_space(10.0);

    let card_w = 172.0;
    let thumb_h = 304.0;
    let step_px = if drag_state.visible_w > 0.0 {
        (drag_state.visible_w * 0.75).max(368.0)
    } else {
        368.0
    };
    if step_left {
        drag_state.scroll_x = (drag_state.scroll_x - step_px).max(0.0);
        ui.ctx().request_repaint();
    }
    if step_right {
        drag_state.scroll_x = if drag_state.has_layout {
            (drag_state.scroll_x + step_px).min(drag_state.max_scroll)
        } else {
            drag_state.scroll_x + step_px
        };
        ui.ctx().request_repaint();
    }

    let drag_blocked = drag_state.suppress_click || (drag_state.dragging && drag_state.drag_dist >= 6.0);
    let mut sa = ScrollArea::horizontal().id_salt(("home_shorts_shelf", id_salt));
    if drag_state.dragging || step_left || step_right {
        sa = sa.horizontal_scroll_offset(drag_state.scroll_x);
    }
    let shelf_out = ui.scope(|ui| {
        sa.show(ui, |ui| {
            ui.horizontal_top(|ui| {
                for (idx, item) in shorts.iter().enumerate() {
                    draw_short_portrait_card(ui, item, card_w, thumb_h, drag_blocked, action);
                    if idx + 1 < shorts.len() {
                        ui.add_space(12.0);
                    }
                }
            });
        })
    });
    let scroll_out = shelf_out.inner;
    let shelf_rect = shelf_out.response.rect;
    let max_scroll = (scroll_out.content_size.x - scroll_out.inner_rect.width()).max(0.0);
    drag_state.max_scroll = max_scroll;
    drag_state.visible_w = scroll_out.inner_rect.width();
    drag_state.has_layout = true;

    let hovered_shelf = ui.rect_contains_pointer(shelf_rect);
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

    if !drag_state.dragging {
        drag_state.scroll_x = scroll_out.state.clamped_offset().x;
    }

    if hovered_shelf && primary_pressed {
        drag_state.dragging = true;
        drag_state.drag_dist = 0.0;
        drag_state.suppress_click = false;
    }
    if drag_state.dragging && primary_down {
        drag_state.drag_dist += delta_x.abs();
        drag_state.scroll_x =
            (scroll_out.state.clamped_offset().x - delta_x).clamp(0.0, max_scroll);
        if drag_state.drag_dist >= 6.0 {
            drag_state.suppress_click = true;
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }
        if delta_x.abs() > 0.1 {
            ui.ctx().request_repaint();
        }
    } else if !primary_down {
        drag_state.dragging = false;
        drag_state.drag_dist = 0.0;
        drag_state.suppress_click = false;
    }

    if hovered_shelf && secondary_down {
        drag_state.scroll_x =
            (scroll_out.state.clamped_offset().x - delta_x).clamp(0.0, max_scroll);
    }
    if hovered_shelf && wheel_y.abs() > 0.1 && drag_state.dragging {
        drag_state.scroll_x = (drag_state.scroll_x - wheel_y).clamp(0.0, max_scroll);
    }

    ui.ctx().data_mut(|d| d.insert_temp(drag_id, drag_state));
}

#[derive(Clone, Copy, Default)]
struct CoverAttempt {
    source: usize,
    pending_since: Option<f64>,
}

impl CoverAttempt {
    fn wait(&mut self, now: f64) -> bool {
        now - *self.pending_since.get_or_insert(now) < 2.0
    }

    fn advance(&mut self) {
        self.source += 1;
        self.pending_since = None;
    }
}

#[test]
fn stalled_cover_advances_once_and_gives_each_frame_its_own_timeout() {
    let mut attempt = CoverAttempt::default();
    assert!(attempt.wait(100.0));
    assert!(!attempt.wait(102.1));
    attempt.advance();
    assert!(attempt.wait(102.1));
    assert_eq!(attempt.source, 1);
}

// Keep a successful fallback selected instead of polling the failed URL every frame.
fn card_cover<'a>(
    ui: &egui::Ui,
    item: &'a VideoItem,
    primary: &'a str,
    size: Vec2,
) -> std::borrow::Cow<'a, str> {
    use std::borrow::Cow;
    if item.id.len() != 11 || item.playlist_browse_id.is_some() || item.mix_playlist_id.is_some() {
        return Cow::Borrowed(primary);
    }
    let key = egui::Id::new(("card_cover", &item.id, primary, &item.thumbnail_url));
    let mut attempt = ui.ctx().data(|d| d.get_temp::<CoverAttempt>(key)).unwrap_or_default();
    let now = ui.input(|i| i.time);
    loop {
        let url = match attempt.source {
            0 => Cow::Borrowed(primary),
            1 if primary != item.thumbnail_url => Cow::Borrowed(item.thumbnail_url.as_str()),
            1 => { attempt.advance(); continue; }
            2..=5 => {
                let frame = ["hqdefault", "mqdefault", "hq2", "hq3"][attempt.source - 2];
                Cow::Owned(format!("https://i.ytimg.com/vi/{}/{frame}.jpg", item.id))
            }
            _ => {
                // Retry after a network outage, without cycling broken images every frame.
                let start = *attempt.pending_since.get_or_insert(now);
                if now - start > 30.0 {
                    attempt = CoverAttempt::default();
                    continue;
                }
                ui.ctx().data_mut(|d| d.insert_temp(key, attempt));
                ui.ctx().request_repaint_after(std::time::Duration::from_secs(30));
                return Cow::Borrowed("");
            }
        };
        if !url.is_empty() {
            match egui::Image::new(url.as_ref()).load_for_size(ui.ctx(), size) {
                Ok(egui::load::TexturePoll::Ready { .. })
                    if !crate::images::thumbnail_is_blank(ui.ctx(), &url) =>
                {
                    if attempt.pending_since.is_some() || attempt.source != 0 {
                        attempt.pending_since = None;
                        ui.ctx().data_mut(|d| d.insert_temp(key, attempt));
                    }
                    return url;
                }
                Ok(egui::load::TexturePoll::Pending { .. }) if attempt.wait(now) => {
                    ui.ctx().data_mut(|d| d.insert_temp(key, attempt));
                    ui.ctx().request_repaint_after(std::time::Duration::from_secs(2));
                    return Cow::Borrowed("");
                }
                _ => {}
            }
        }
        attempt.advance();
    }
}

fn draw_short_portrait_card(
    ui: &mut egui::Ui,
    item: &VideoItem,
    card_w: f32,
    thumb_h: f32,
    drag_blocked: bool,
    action: &mut Option<GridAction>,
) {
    let card_h = thumb_h + 76.0;
    let (card_rect, card_resp) =
        ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
    let hovered = card_resp.hovered() || ui.rect_contains_pointer(card_rect);
    let hover_t = ui.ctx().animate_bool_with_time(
        egui::Id::unique(("short_card_hover", &item.id)),
        hovered,
        0.15,
    );
    if hovered && !drag_blocked {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if hover_t > 0.01 {
        ui.painter().rect_filled(
            card_rect.expand(4.0),
            14.0,
            if theme::is_dark() {
                Color32::from_rgba_unmultiplied(40, 32, 29, (205.0 * hover_t) as u8)
            } else {
                Color32::from_rgba_unmultiplied(232, 234, 238, (220.0 * hover_t) as u8)
            },
        );
    }

    let da = read_dearrow_overlay(ui.ctx());
    if ui.is_rect_visible(card_rect) && da.should_request(item) {
        record_dearrow_miss(ui.ctx(), &item.id);
    }
    let (card_title, is_da_title) = da.title(&item.id, &item.title);
    let card_thumb = da.thumbnail(&item.id, &item.thumbnail_url);

    let mut card_ui = ui.new_child(egui::UiBuilder::new().max_rect(card_rect));
    let cclip = card_ui.clip_rect().intersect(card_rect);
    card_ui.set_clip_rect(cclip);
    let mut child_clicked_override = false;
    card_ui.vertical(|ui| {
        let (thumb_rect, _) =
            ui.allocate_exact_size(Vec2::new(card_w, thumb_h), Sense::hover());
        ui.painter().rect_filled(thumb_rect, 12.0, Color32::BLACK);
        if ui.is_rect_visible(thumb_rect) {
            let cover = card_cover(ui, item, card_thumb, thumb_rect.size());
            if !cover.is_empty() {
                theme::paint_image_cover_rounded(ui, &cover, thumb_rect, 12);
            }
        }

        // Top-left badges ("New", "Members only") matching YouTube Shorts shelf
        let mut badge_y = thumb_rect.top() + 8.0;
        if item.is_new {
            let galley = ui.painter().layout_no_wrap(
                "New".to_owned(),
                theme::semibold(10.5),
                Color32::WHITE,
            );
            let pad = vec2(7.0, 2.5);
            let bsz = galley.size() + pad * 2.0;
            let brect = Rect::from_min_size(pos2(thumb_rect.left() + 8.0, badge_y), bsz);
            ui.painter()
                .rect_filled(brect, 5.0, Color32::from_black_alpha(195));
            ui.painter()
                .galley(brect.min + pad, galley, Color32::WHITE);
            badge_y += bsz.y + 5.0;
        }
        if item.is_members_only {
            let text_col = Color32::from_rgb(72, 232, 148);
            let galley = ui.painter().layout_no_wrap(
                i18n::t("cards.members_only").to_owned(),
                theme::semibold(10.0),
                text_col,
            );
            let pad = vec2(6.5, 2.5);
            let bsz = galley.size() + pad * 2.0;
            let brect = Rect::from_min_size(pos2(thumb_rect.left() + 8.0, badge_y), bsz);
            ui.painter()
                .rect_filled(brect, 5.0, Color32::from_rgba_unmultiplied(12, 46, 30, 225));
            ui.painter()
                .galley(brect.min + pad, galley, text_col);
        }

        if hover_t > 0.02 {
            ui.painter().circle_filled(
                thumb_rect.center(),
                20.0,
                Color32::from_black_alpha((150.0 * hover_t) as u8),
            );
            theme::draw_icon_centered(
                ui.painter(),
                thumb_rect.center(),
                icon::PLAY,
                16.0,
                Color32::from_white_alpha((235.0 * hover_t) as u8),
            );
        }

        ui.add_space(7.0);
        ui.horizontal_top(|ui| {
            let text_w = (card_w - 30.0).max(90.0);
            ui.vertical(|ui| {
                ui.set_max_width(text_w);
                ui.spacing_mut().item_spacing.y = 3.0;
                let clamped = clamp_two_lines(ui, card_title, theme::semibold(13.0), text_w - 2.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(clamped)
                            .font(theme::semibold(13.0))
                            .color(theme::text()),
                    )
                    .wrap(),
                );
                let sub = match (item.channel.is_empty(), item.views_text.is_empty()) {
                    (false, false) => format!(
                        "{} · {}",
                        item.channel,
                        crate::region::localize_yt_meta(&item.views_text)
                    ),
                    (false, true) => item.channel.clone(),
                    (true, false) => crate::region::localize_yt_meta(&item.views_text),
                    (true, true) => String::new(),
                };
                if !sub.is_empty() {
                    ui.add(
                        egui::Label::new(
                            RichText::new(sub)
                                .font(theme::regular(11.5))
                                .color(theme::text_dim()),
                        )
                        .truncate(),
                    );
                }
            });
            ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                let menu_id = ui.scope_id().with(("short_menu", &item.id));
                ui.push_id(menu_id, |ui| {
                    let (mrect, mresp) =
                        ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                    let mhov =
                        ui.ctx()
                            .animate_bool_with_time(mresp.id, mresp.hovered(), 0.12);
                    if mresp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if mhov > 0.01 {
                        ui.painter().circle_filled(
                            mrect.center(),
                            13.0,
                            Color32::from_white_alpha((24.0 * mhov) as u8),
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
                        14.0,
                        icon_col,
                    );
                    egui::Popup::menu(&mresp).show(|ui| {
                        draw_video_context_menu(ui, item, action, false, true);
                    });
                    if mresp.hovered() || mresp.clicked() {
                        child_clicked_override = true;
                    }
                });
            });
        });
    });

    card_resp.context_menu(|ui| {
        draw_video_context_menu(ui, item, action, false, true);
    });
    let card_hover_resp = if is_da_title {
        card_resp.on_hover_text(format!("{card_title}\n\nDeArrow · Original: {}", item.title))
    } else if card_title.chars().count() > 38 {
        card_resp.on_hover_text(card_title)
    } else {
        card_resp
    };
    if card_hover_resp.clicked() && !child_clicked_override && !drag_blocked && action.is_none()
    {
        *action = Some(GridAction::Open(item.clone()));
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_video_card_row(
    ui: &mut egui::Ui,
    row: &[&VideoItem],
    card_w: f32,
    thumb_h: f32,
    spacing: f32,
    show_remove_history: bool,
    show_remove_playlist: bool,
    show_feed_feedback: bool,
    action: &mut Option<GridAction>,
) {
    let hover_in = ui
        .ctx()
        .data_mut(|d| d.get_temp::<HoverPreviewInput>(hover_input_id()))
        .unwrap_or_default();
    let da = read_dearrow_overlay(ui.ctx());
    let any_popup_open = egui::Popup::is_any_open(ui.ctx());

    let row_has_upcoming = row.iter().any(|it| it.is_upcoming);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = spacing;
        for item in row.iter() {
            let item = *item;
            let card_h = thumb_h + if row_has_upcoming { 150.0 } else { 92.0 };
            let (card_rect, card_resp) =
                ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
            let visible_rect = card_rect.intersect(ui.clip_rect());
            let hovered = card_resp.hovered()
                || (visible_rect.is_positive() && ui.rect_contains_pointer(visible_rect));
            let hover_t = ui.ctx().animate_bool_with_time(
                egui::Id::unique(("card_hover", &item.id)),
                hovered,
                0.15,
            );
            if hovered {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if hover_t > 0.01 {
                // Smooth YouTube-style ambient card glow
                ui.painter().rect_filled(
                    card_rect.expand(6.0),
                    14.0,
                    if theme::is_dark() {
                        Color32::from_rgba_unmultiplied(40, 32, 29, (215.0 * hover_t) as u8)
                    } else {
                        Color32::from_rgba_unmultiplied(232, 234, 238, (220.0 * hover_t) as u8)
                    },
                );
            }

            let can_hover_meta = !item.is_short()
                && !item.is_upcoming
                && item.playlist_browse_id.is_none()
                && item.mix_playlist_id.is_none()
                && !any_popup_open;
            let can_preview = hover_in.enabled && can_hover_meta;
            if can_hover_meta && hovered {
                ui.ctx().data_mut(|d| {
                    let mut out = d
                        .get_temp::<HoverPreviewOutput>(hover_output_id())
                        .unwrap_or_default();
                    out.hovered_id = Some(item.id.clone());
                    d.insert_temp(hover_output_id(), out);
                });
            }

            let is_preview_active =
                can_preview && hover_in.active_id.as_deref() == Some(item.id.as_str());
            let is_preview_loading =
                can_preview && hover_in.loading_id.as_deref() == Some(item.id.as_str());

            if ui.is_rect_visible(card_rect) && da.should_request(item) {
                record_dearrow_miss(ui.ctx(), &item.id);
            }
            let (card_title, is_da_title) = da.title(&item.id, &item.title);
            let card_thumb = da.thumbnail(&item.id, &item.thumbnail_url);

            let mut card_ui = ui.new_child(egui::UiBuilder::new().max_rect(card_rect));
            let cclip = card_ui.clip_rect().intersect(card_rect);
            card_ui.set_clip_rect(cclip);
            let mut child_clicked_override = false;
            card_ui.vertical(|ui| {
                let cover = if ui.is_rect_visible(card_rect) && !(is_preview_active && hover_in.has_frame) {
                    card_cover(ui, item, card_thumb, Vec2::new(card_w, thumb_h))
                } else {
                    std::borrow::Cow::Borrowed(card_thumb)
                };
                let thumb_rect = draw_thumbnail_with_hover(
                    ui,
                    &cover,
                    &item.duration_text,
                    Vec2::new(card_w, thumb_h),
                    12.0,
                    item.watched_percent,
                    hover_t,
                    if is_preview_active {
                        Some(&hover_in)
                    } else {
                        None
                    },
                    is_preview_loading,
                );
                let has_mute_btn = is_preview_active && hover_in.has_frame;
                if hover_t > 0.05 && is_watch_active(ui.ctx()) {
                    let (q_hot, q_clicked) = draw_thumbnail_queue_btn(
                        ui,
                        thumb_rect,
                        item,
                        hover_t,
                        has_mute_btn,
                        false,
                    );
                    if q_hot {
                        child_clicked_override = true;
                    }
                    if q_clicked {
                        *action = Some(GridAction::AddQueue(item.clone()));
                    }
                }
                if has_mute_btn {
                    let mute_rect = Rect::from_min_size(
                        pos2(thumb_rect.right() - 36.0, thumb_rect.top() + 8.0),
                        Vec2::splat(28.0),
                    );
                    let mute_resp = ui
                        .interact(
                            mute_rect,
                            ui.scope_id().with(("hover_mute", &item.id)),
                            Sense::click(),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand);
                    let bg_alpha = if mute_resp.hovered() { 220 } else { 175 };
                    ui.painter()
                        .circle_filled(mute_rect.center(), 14.0, Color32::from_black_alpha(bg_alpha));
                    theme::draw_icon_centered(
                        ui.painter(),
                        mute_rect.center(),
                        if hover_in.muted {
                            icon::VOLUME_X
                        } else {
                            icon::VOLUME_2
                        },
                        14.0,
                        Color32::WHITE,
                    );
                    let mute_tip = if hover_in.muted {
                        "Unmute preview"
                    } else {
                        "Mute preview"
                    };
                    let mute_resp = mute_resp.on_hover_text(mute_tip);
                    if mute_resp.hovered() || mute_resp.clicked() {
                        child_clicked_override = true;
                    }
                    if mute_resp.clicked() {
                        ui.ctx().data_mut(|d| {
                            let mut out = d
                                .get_temp::<HoverPreviewOutput>(hover_output_id())
                                .unwrap_or_default();
                            out.toggle_mute = true;
                            d.insert_temp(hover_output_id(), out);
                        });
                    }

                    // Scrubbable seekbar at bottom of hover preview thumbnail
                    if !item.is_live && hover_in.duration > 0.5 {
                        let seek_hit = Rect::from_min_max(
                            pos2(thumb_rect.left(), thumb_rect.bottom() - 16.0),
                            thumb_rect.max,
                        );
                        let seek_id = ui.scope_id().with(("hover_seek", &item.id));
                        let seek_resp = ui
                            .interact(seek_hit, seek_id, Sense::click_and_drag())
                            .on_hover_cursor(CursorIcon::PointingHand);
                        let hot = seek_resp.hovered() || seek_resp.dragged();
                        let drag_state_id = egui::Id::unique(("hover_seek_pos", &item.id));
                        let last_emit_id = egui::Id::unique(("hover_seek_emit", &item.id));
                        let mut display_pos = hover_in.time_pos.clamp(0.0, hover_in.duration);
                        let mut seek_target: Option<f64> = None;

                        if seek_resp.dragged() || seek_resp.clicked() {
                            if let Some(ptr) = seek_resp.interact_pointer_pos() {
                                let frac = ((ptr.x - thumb_rect.left()) / thumb_rect.width())
                                    .clamp(0.0, 1.0)
                                    as f64;
                                display_pos = frac * hover_in.duration;
                                ui.ctx().data_mut(|d| d.insert_temp(drag_state_id, display_pos));
                                if seek_resp.clicked() {
                                    seek_target = Some(display_pos);
                                } else {
                                    let now = ui.ctx().input(|i| i.time);
                                    let last = ui
                                        .ctx()
                                        .data_mut(|d| d.get_temp::<f64>(last_emit_id))
                                        .unwrap_or(-1.0);
                                    if now - last >= 0.11 {
                                        ui.ctx().data_mut(|d| d.insert_temp(last_emit_id, now));
                                        seek_target = Some(display_pos);
                                    }
                                }
                            }
                        } else if seek_resp.drag_stopped() {
                            if let Some(p) = ui
                                .ctx()
                                .data_mut(|d| d.get_temp::<f64>(drag_state_id))
                            {
                                display_pos = p;
                                seek_target = Some(p);
                            }
                            ui.ctx()
                                .data_mut(|d| d.remove::<f64>(drag_state_id));
                        } else {
                            ui.ctx()
                                .data_mut(|d| d.remove::<f64>(drag_state_id));
                        }

                        let bar_h = if hot { 5.5 } else { 3.5 };
                        let track = Rect::from_min_max(
                            pos2(thumb_rect.left(), thumb_rect.bottom() - bar_h),
                            thumb_rect.max,
                        );
                        ui.painter()
                            .rect_filled(track, 0.0, Color32::from_white_alpha(85));
                        let frac = (display_pos / hover_in.duration).clamp(0.0, 1.0) as f32;
                        let fill_x = (track.left() + track.width() * frac).max(track.left() + 3.0);
                        ui.painter().rect_filled(
                            Rect::from_min_max(track.min, pos2(fill_x, track.max.y)),
                            0.0,
                            theme::yt_red_or_accent(),
                        );

                        if hot {
                            let k_min = track.left() + 5.0;
                            let k_max = (track.right() - 5.0).max(k_min);
                            let knob_center = pos2(fill_x.clamp(k_min, k_max), track.center().y);
                            ui.painter().circle_filled(
                                knob_center,
                                6.0,
                                theme::yt_red_or_accent(),
                            );
                            ui.painter().circle_stroke(
                                knob_center,
                                6.0,
                                Stroke::new(1.2, Color32::from_white_alpha(200)),
                            );
                            if let Some(hpos) =
                                seek_resp.interact_pointer_pos().or_else(|| seek_resp.hover_pos())
                            {
                                let hf = ((hpos.x - thumb_rect.left()) / thumb_rect.width())
                                    .clamp(0.0, 1.0)
                                    as f64;
                                let tip = format_duration(hf * hover_in.duration);
                                let galley = ui.painter().layout_no_wrap(
                                    tip,
                                    theme::semibold(10.5),
                                    Color32::WHITE,
                                );
                                let pad = vec2(6.0, 2.5);
                                let tsz = galley.size() + pad * 2.0;
                                let tx_min = thumb_rect.left() + 4.0;
                                let tx_max = (thumb_rect.right() - tsz.x - 4.0).max(tx_min);
                                let tx = (hpos.x - tsz.x * 0.5).clamp(tx_min, tx_max);
                                let trect = Rect::from_min_size(
                                    pos2(tx, track.top() - tsz.y - 6.0),
                                    tsz,
                                );
                                ui.painter().rect_filled(
                                    trect,
                                    4.0,
                                    Color32::from_black_alpha(220),
                                );
                                ui.painter().galley(trect.min + pad, galley, Color32::WHITE);
                            }
                        }

                        if hot || seek_resp.clicked() || seek_resp.drag_stopped() {
                            child_clicked_override = true;
                        }
                        if seek_target.is_some() || seek_resp.dragged() {
                            ui.ctx().data_mut(|d| {
                                let mut out = d
                                    .get_temp::<HoverPreviewOutput>(hover_output_id())
                                    .unwrap_or_default();
                                out.hovered_id = Some(item.id.clone());
                                if seek_resp.dragged() {
                                    out.dragging_seek = true;
                                }
                                if let Some(t) = seek_target {
                                    out.seek_to = Some(t);
                                }
                                d.insert_temp(hover_output_id(), out);
                            });
                        }
                    }
                }
                if item.is_members_only {
                    let green = Color32::from_rgb(72, 232, 148);
                    let galley = ui.painter().layout_no_wrap(
                        i18n::t("cards.members_only").to_owned(),
                        theme::semibold(10.0),
                        green,
                    );
                    let pad = vec2(6.5, 2.0);
                    let bsz = galley.size() + pad * 2.0;
                    let has_bar = (is_preview_active && hover_in.has_frame)
                        || item.watched_percent.is_some_and(|p| p > 0.01);
                    let bottom_inset = if has_bar { 9.0 } else { 7.0 };
                    let brect = Rect::from_min_size(
                        pos2(thumb_rect.left() + 7.0, thumb_rect.bottom() - bsz.y - bottom_inset),
                        bsz,
                    );
                    ui.painter().rect_filled(
                        brect,
                        4.0,
                        Color32::from_rgba_unmultiplied(12, 46, 30, 225),
                    );
                    ui.painter().galley(brect.min + pad, galley, green);
                }
                ui.add_space(10.0);
                ui.horizontal_top(|ui| {
                    let is_mix_card = item.mix_playlist_id.is_some()
                        || item.duration_text.eq_ignore_ascii_case("Mix");
                    let avatar_r = ui
                        .horizontal(|ui| {
                            if item.creators.len() >= 2 {
                                let (rect, _) = ui.allocate_exact_size(Vec2::splat(34.), Sense::hover());
                                paint_creators(ui, rect, &item.creators);
                            } else if is_mix_card && item.channel_avatar_url.is_none() {
                                draw_mix_avatar(ui, 34.0);
                            } else {
                                draw_avatar(
                                    ui,
                                    item.channel_avatar_url.as_deref(),
                                    &item.channel,
                                    34.0,
                                );
                            }
                        })
                        .response;
                    if item.creators.len() >= 2 {
                        let trigger = avatar_r.interact(Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                        child_clicked_override |= trigger.clicked();
                        if let Some(c) = creator_menu(&trigger, &item.creators) {
                            *action = Some(GridAction::OpenChannel { channel_id: c.id.clone(), name: c.name.clone() });
                            child_clicked_override = true;
                        }
                    } else if item.channel_id.is_some()
                        && avatar_r.interact(Sense::click()).clicked()
                    {
                        if let Some(cid) = item.channel_id.clone() {
                            *action = Some(GridAction::OpenChannel {
                                channel_id: cid,
                                name: item.channel.clone(),
                            });
                            child_clicked_override = true;
                        }
                    }
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        let text_w = (card_w - 72.0).max(90.0);
                        ui.set_max_width(text_w);
                        let title_tip = if is_da_title {
                            format!("{card_title}\n\nDeArrow · Original: {}", item.title)
                        } else {
                            card_title.to_owned()
                        };
                        ui.add(two_line_label(
                            card_title,
                            theme::semibold(13.8),
                            theme::text(),
                            text_w - 2.0,
                        ))
                        .on_hover_text(title_tip);
                        ui.add_space(2.0);
                        let byline = if item.creators.len() >= 2 {
                            Some(creator_byline(&item.creators, &item.channel))
                        } else { None };
                        let ch_lbl = ui.add(
                            egui::Label::new(
                                RichText::new(byline.as_ref().unwrap_or(&item.channel))
                                    .font(theme::regular(12.2))
                                    .color(theme::text_dim()),
                            )
                            .truncate()
                            .sense(Sense::click()),
                        );
                        if ch_lbl.hovered() && (byline.is_some() || item.channel_id.is_some()) {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if byline.is_some() {
                            child_clicked_override |= ch_lbl.clicked();
                            if let Some(c) = creator_menu(&ch_lbl, &item.creators) {
                                *action = Some(GridAction::OpenChannel { channel_id: c.id.clone(), name: c.name.clone() });
                                child_clicked_override = true;
                            }
                        } else if ch_lbl.clicked() {
                            if let Some(cid) = item.channel_id.clone() {
                                *action = Some(GridAction::OpenChannel {
                                    channel_id: cid,
                                    name: item.channel.clone(),
                                });
                                child_clicked_override = true;
                            }
                        }
                        let meta = join_meta(&item.views_text, &item.published_text);
                        if !meta.is_empty() {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(meta)
                                        .font(theme::regular(12.0))
                                        .color(theme::text_dim()),
                                )
                                .truncate(),
                            );
                        }
                    });

                    ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                        let menu_id = ui.scope_id().with(&item.id);
                        ui.push_id(menu_id, |ui| {
                            let (mrect, mresp) = ui.allocate_exact_size(
                                Vec2::splat(28.0),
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
                                    14.0,
                                    Color32::from_white_alpha((24.0 * mhov) as u8),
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
                                15.0,
                                icon_col,
                            );
                            egui::Popup::menu(&mresp).show(|ui| {
                                draw_video_context_menu(
                                    ui,
                                    item,
                                    action,
                                    false,
                                    show_feed_feedback,
                                );
                                if show_remove_history || show_remove_playlist {
                                    draw_menu_divider(ui);
                                }
                                if show_remove_history
                                    && draw_menu_action_row(
                                        ui,
                                        icon::TRASH_2,
                                        i18n::t("cards.remove_from_history"),
                                        true,
                                    )
                                {
                                    *action = Some(GridAction::RemoveFromHistory(item.clone()));
                                    ui.close();
                                }
                                if show_remove_playlist
                                    && draw_menu_action_row(
                                        ui,
                                        icon::TRASH_2,
                                        i18n::t("cards.remove_from_playlist"),
                                        true,
                                    )
                                {
                                    *action = Some(GridAction::RemoveFromPlaylist(item.clone()));
                                    ui.close();
                                }
                            });
                            if mresp.hovered() || mresp.clicked() {
                                child_clicked_override = true;
                            }
                        });
                    });
                });

                if item.is_upcoming {
                    ui.add_space(6.0);
                    let (nrect, nresp) = ui.allocate_exact_size(
                        Vec2::new(card_w, 32.0),
                        Sense::click(),
                    );
                    let nhov = nresp.hovered();
                    if nhov {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    let (bg, fg, stroke) = if item.reminder_set {
                        (
                            if nhov {
                                Color32::from_rgba_unmultiplied(62, 166, 255, 52)
                            } else {
                                Color32::from_rgba_unmultiplied(62, 166, 255, 34)
                            },
                            theme::yt_blue(),
                            Stroke::new(1.0, theme::yt_blue().gamma_multiply(0.55)),
                        )
                    } else {
                        (
                            if nhov { theme::chip_hover() } else { theme::chip() },
                            theme::text(),
                            Stroke::new(1.0, theme::border()),
                        )
                    };
                    ui.painter().rect_filled(nrect, 16.0, bg);
                    ui.painter()
                        .rect_stroke(nrect, 16.0, stroke, egui::StrokeKind::Inside);
                    let label = if item.reminder_set {
                        i18n::t("cards.notification_on")
                    } else {
                        i18n::t("cards.notify_me")
                    };
                    let galley =
                        ui.painter()
                            .layout_no_wrap(label.to_owned(), theme::semibold(12.5), fg);
                    let total_w = 16.0 + 7.0 + galley.size().x;
                    let start_x = nrect.center().x - total_w * 0.5;
                    if item.reminder_set {
                        theme::draw_icon_centered(
                            ui.painter(),
                            pos2(start_x + 7.0, nrect.center().y),
                            icon::CHECK,
                            14.0,
                            fg,
                        );
                    } else {
                        theme::draw_bell(
                            ui.painter(),
                            pos2(start_x + 7.0, nrect.center().y),
                            13.5,
                            fg,
                        );
                    }
                    ui.painter().galley(
                        pos2(start_x + 21.0, nrect.center().y - galley.size().y * 0.5),
                        galley,
                        fg,
                    );
                    let tip = if item.reminder_set {
                        i18n::t("cards.click_turn_off_reminder")
                    } else {
                        i18n::t("cards.reminder_scheduled_tip")
                    };
                    let nresp = nresp.on_hover_text(tip);
                    if nresp.hovered() || nresp.clicked() {
                        child_clicked_override = true;
                    }
                    if nresp.clicked() {
                        *action = Some(GridAction::ToggleReminder(item.clone()));
                    }
                }
            });

            card_resp.context_menu(|ui| {
                draw_video_context_menu(ui, item, action, false, show_feed_feedback);
                if show_remove_history || show_remove_playlist {
                    draw_menu_divider(ui);
                }
                if show_remove_history
                    && draw_menu_action_row(ui, icon::TRASH_2, i18n::t("cards.remove_from_history"), true)
                {
                    *action = Some(GridAction::RemoveFromHistory(item.clone()));
                    ui.close();
                }
                if show_remove_playlist
                    && draw_menu_action_row(ui, icon::TRASH_2, i18n::t("cards.remove_from_playlist"), true)
                {
                    *action = Some(GridAction::RemoveFromPlaylist(item.clone()));
                    ui.close();
                }
            });

            // Title label above already carries `.on_hover_text(&item.title)`; avoid attaching
            // a redundant tooltip on the full card rect (which can interfere with hover-preview).
            let suppress_mid = middle_autoscroll_suppressed(ui.ctx());
            if card_resp.middle_clicked()
                && !suppress_mid
                && !child_clicked_override
                && action.is_none()
                && !item.is_short()
                && item.playlist_browse_id.is_none()
                && item.mix_playlist_id.is_none()
            {
                *action = Some(GridAction::OpenInSecondTab(item.clone()));
            } else if card_resp.clicked() && !child_clicked_override && action.is_none() {
                *action = Some(GridAction::Open(item.clone()));
            }
        }
    });
}

const CONTEXT_MENU_WIDTH: f32 = 224.0;

fn paint_menu_label(
    painter: &egui::Painter,
    left_x: f32,
    center_y: f32,
    max_w: f32,
    label: &str,
    font: egui::FontId,
    color: Color32,
) {
    let mut job = egui::text::LayoutJob::simple_singleline(label.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping {
        max_width: max_w.max(24.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    let galley = painter.layout_job(job);
    let pos = pos2(left_x, center_y - galley.size().y * 0.5);
    painter.galley(pos, galley, color);
}

pub(super) fn draw_menu_account_header(
    ui: &mut egui::Ui,
    avatar_url: Option<&str>,
    name: &str,
    subtitle: &str,
) {
    let w = ui.available_width().max(180.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 50.0), Sense::hover());
    let av_rect = Rect::from_min_size(pos2(rect.left() + 10.0, rect.center().y - 17.0), Vec2::splat(34.0));
    paint_avatar_at(ui, av_rect, avatar_url, name);
    let text_x = av_rect.right() + 10.0;
    let max_w = (rect.right() - text_x - 10.0).max(40.0);
    paint_menu_label(
        ui.painter(),
        text_x,
        rect.center().y - 8.5,
        max_w,
        name,
        theme::semibold(13.5),
        theme::text(),
    );
    paint_menu_label(
        ui.painter(),
        text_x,
        rect.center().y + 9.0,
        max_w,
        subtitle,
        theme::regular(11.5),
        theme::text_dim(),
    );
}

pub(super) fn draw_menu_action_row(
    ui: &mut egui::Ui,
    ico: char,
    label: &str,
    danger: bool,
) -> bool {
    draw_menu_action_row_ex(ui, Some(ico), label, false, true, danger)
}

pub(super) fn draw_menu_option_row(
    ui: &mut egui::Ui,
    label: &str,
    selected: bool,
    enabled: bool,
) -> bool {
    draw_menu_action_row_ex(ui, None, label, selected, enabled, false)
}

pub(super) fn draw_menu_option_row_with_subtitle(
    ui: &mut egui::Ui,
    label: &str,
    subtitle: Option<&str>,
    selected: bool,
) -> bool {
    let Some(sub) = subtitle.filter(|s| !s.is_empty()) else {
        return draw_menu_option_row(ui, label, selected, true);
    };
    let w = ui.available_width().max(140.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 44.0), Sense::click());
    let hovered = resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if resp.is_pointer_button_down_on() {
        ui.painter()
            .rect_filled(rect, 8.0, theme::hover_overlay(28));
    } else if hovered {
        let fill = if selected {
            theme::yt_blue().gamma_multiply(0.24)
        } else {
            theme::hover_overlay(18)
        };
        ui.painter().rect_filled(rect, 8.0, fill);
    } else if selected {
        ui.painter()
            .rect_filled(rect, 8.0, theme::yt_blue().gamma_multiply(0.14));
    }
    if selected {
        theme::draw_icon_centered(
            ui.painter(),
            pos2(rect.left() + 18.0, rect.center().y),
            icon::CHECK,
            15.0,
            theme::yt_blue(),
        );
    }
    let text_x = rect.left() + 34.0;
    let max_text_w = (rect.right() - text_x - 10.0).max(40.0);
    let mut title_job = egui::text::LayoutJob::single_section(
        label.to_owned(),
        egui::TextFormat::simple(theme::regular(13.0), theme::text()),
    );
    title_job.wrap = egui::text::TextWrapping {
        max_width: max_text_w,
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    let title_g = ui.painter().layout_job(title_job);
    ui.painter()
        .galley(pos2(text_x, rect.top() + 7.0), title_g, theme::text());

    let mut sub_job = egui::text::LayoutJob::single_section(
        sub.to_owned(),
        egui::TextFormat::simple(theme::regular(10.5), theme::text_faint()),
    );
    sub_job.wrap = egui::text::TextWrapping {
        max_width: max_text_w,
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    let sub_g = ui.painter().layout_job(sub_job);
    ui.painter()
        .galley(pos2(text_x, rect.top() + 24.5), sub_g, theme::text_faint());
    if resp.clicked() {
        ui.close();
        true
    } else {
        false
    }
}

pub(super) fn draw_menu_action_row_custom(
    ui: &mut egui::Ui,
    label: &str,
    paint_icon: impl FnOnce(&egui::Painter, egui::Pos2, f32, Color32),
) -> bool {
    draw_menu_action_row_impl(ui, None, Some(paint_icon), label, false, true, false)
}

pub(super) fn draw_menu_action_row_ex(
    ui: &mut egui::Ui,
    ico: Option<char>,
    label: &str,
    selected: bool,
    enabled: bool,
    danger: bool,
) -> bool {
    let no_custom: Option<fn(&egui::Painter, egui::Pos2, f32, Color32)> = None;
    draw_menu_action_row_impl(ui, ico, no_custom, label, selected, enabled, danger)
}

fn draw_menu_action_row_impl(
    ui: &mut egui::Ui,
    ico: Option<char>,
    custom_icon: Option<impl FnOnce(&egui::Painter, egui::Pos2, f32, Color32)>,
    label: &str,
    selected: bool,
    enabled: bool,
    danger: bool,
) -> bool {
    let w = ui.available_width().max(140.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 34.0), sense);
    let hovered = enabled && resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if enabled && resp.is_pointer_button_down_on() {
        ui.painter()
            .rect_filled(rect, 8.0, theme::hover_overlay(28));
    } else if hovered {
        let fill = if danger {
            Color32::from_rgba_unmultiplied(255, 72, 72, 34)
        } else if selected {
            theme::yt_blue().gamma_multiply(0.24)
        } else {
            theme::hover_overlay(18)
        };
        ui.painter().rect_filled(rect, 8.0, fill);
    } else if selected {
        ui.painter()
            .rect_filled(rect, 8.0, theme::yt_blue().gamma_multiply(0.14));
    }

    let fg = if !enabled {
        theme::text_faint()
    } else if danger && hovered {
        if theme::is_dark() {
            Color32::from_rgb(255, 118, 118)
        } else {
            Color32::from_rgb(220, 38, 38)
        }
    } else if danger {
        if theme::is_dark() {
            Color32::from_rgb(240, 140, 140)
        } else {
            Color32::from_rgb(200, 40, 40)
        }
    } else if selected || hovered {
        theme::text()
    } else {
        theme::text()
    };

    let icon_col = if !enabled {
        theme::text_faint()
    } else if danger {
        fg
    } else if selected {
        theme::yt_blue()
    } else if hovered {
        theme::text()
    } else {
        theme::text_dim()
    };
    let icon_center = pos2(rect.left() + 18.0, rect.center().y);

    if let Some(paint) = custom_icon {
        paint(ui.painter(), icon_center, 15.0, icon_col);
    } else {
        let left_icon = match ico {
            Some(ch) if ch != ' ' => Some((ch, icon_col)),
            _ if selected => Some((
                icon::CHECK,
                if enabled {
                    theme::yt_blue()
                } else {
                    theme::text_faint()
                },
            )),
            _ => None,
        };
        if let Some((ch, col)) = left_icon {
            theme::draw_icon_centered(ui.painter(), icon_center, ch, 15.0, col);
        }
    }

    let has_right_check = ico.is_some_and(|c| c != ' ') && selected;
    let text_left = rect.left() + 40.0;
    let text_right = if has_right_check {
        rect.right() - 32.0
    } else {
        rect.right() - 10.0
    };
    paint_menu_label(
        ui.painter(),
        text_left,
        rect.center().y,
        (text_right - text_left).max(40.0),
        label,
        if selected {
            theme::semibold(13.2)
        } else {
            theme::medium(13.2)
        },
        fg,
    );

    if has_right_check {
        theme::draw_icon_centered(
            ui.painter(),
            pos2(rect.right() - 16.0, rect.center().y),
            icon::CHECK,
            14.0,
            theme::yt_blue(),
        );
    }

    enabled && resp.clicked()
}

pub(super) fn draw_menu_divider(ui: &mut egui::Ui) {
    let w = ui.available_width().max(120.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 9.0), Sense::hover());
    ui.painter().line_segment(
        [
            pos2(rect.left() + 8.0, rect.center().y),
            pos2(rect.right() - 8.0, rect.center().y),
        ],
        Stroke::new(1.0, theme::border()),
    );
}

pub(super) fn draw_video_context_menu(
    ui: &mut egui::Ui,
    item: &VideoItem,
    action: &mut Option<GridAction>,
    show_play_next: bool,
    show_feed_feedback: bool,
) {
    ui.set_width(CONTEXT_MENU_WIDTH);
    ui.set_max_width(CONTEXT_MENU_WIDTH);
    ui.spacing_mut().item_spacing.y = 2.0;
    if item.mix_playlist_id.is_some() {
        if draw_menu_action_row(ui, icon::RADIO, i18n::t("cards.start_radio_mix"), false) {
            *action = Some(GridAction::Open(item.clone()));
            ui.close();
        }
        return;
    }
    if item.is_upcoming {
        let lbl = if item.reminder_set {
            i18n::t("cards.turn_off_reminder")
        } else {
            i18n::t("cards.notify_me")
        };
        let ico = if item.reminder_set {
            icon::CHECK
        } else {
            icon::SPARKLES
        };
        if draw_menu_action_row(ui, ico, lbl, false) {
            *action = Some(GridAction::ToggleReminder(item.clone()));
            ui.close();
        }
        draw_menu_divider(ui);
    }
    if show_play_next && draw_menu_action_row(ui, icon::PLAY, i18n::t("cards.play_next"), false) {
        *action = Some(GridAction::PlayNext(item.clone()));
        ui.close();
    }
    if draw_menu_action_row(ui, icon::LIST_PLUS, i18n::t("cards.add_to_queue"), false) {
        *action = Some(GridAction::AddQueue(item.clone()));
        ui.close();
    }
    if draw_menu_action_row(ui, icon::LIBRARY, i18n::t("cards.save_to_watch_later"), false) {
        *action = Some(GridAction::ToggleWatchLater(item.clone()));
        ui.close();
    }
    if draw_menu_action_row(ui, icon::LIST_MUSIC, i18n::t("cards.save_to_playlist"), false) {
        *action = Some(GridAction::OpenPlaylistPicker(item.clone()));
        ui.close();
    }
    if !item.is_short()
        && item.playlist_browse_id.is_none()
        && draw_menu_action_row(ui, icon::PLAY, i18n::t("cards.open_in_new_tab"), false)
    {
        *action = Some(GridAction::OpenInSecondTab(item.clone()));
        ui.close();
    }
    if let Some(cid) = item.channel_id.clone() {
        if draw_menu_action_row(ui, icon::USER, i18n::t("cards.go_to_channel"), false) {
            *action = Some(GridAction::OpenChannel {
                channel_id: cid,
                name: item.channel.clone(),
            });
            ui.close();
        }
    }
    draw_menu_divider(ui);
    if draw_menu_action_row(ui, icon::DOWNLOAD, i18n::t("cards.download_mp4"), false) {
        *action = Some(GridAction::Download {
            item: item.clone(),
            audio_only: false,
        });
        ui.close();
    }
    if draw_menu_action_row(ui, icon::HEADPHONES, i18n::t("cards.download_audio"), false) {
        *action = Some(GridAction::Download {
            item: item.clone(),
            audio_only: true,
        });
        ui.close();
    }
    if draw_menu_action_row(ui, icon::COPY, i18n::t("common.copy_link"), false) {
        *action = Some(GridAction::CopyUrl(item.id.clone()));
        ui.close();
    }
    let can_feedback = show_feed_feedback
        && item.playlist_browse_id.is_none()
        && item.mix_playlist_id.is_none();
    let can_block = item.playlist_browse_id.is_none()
        && item.mix_playlist_id.is_none()
        && (!item.channel.trim().is_empty()
            || item
                .channel_id
                .as_deref()
                .is_some_and(|id| !id.trim().is_empty()));
    if can_feedback || can_block {
        draw_menu_divider(ui);
        if can_feedback {
            if draw_menu_action_row(ui, icon::THUMBS_DOWN, i18n::t("cards.not_interested"), false) {
                *action = Some(GridAction::NotInterested(item.clone()));
                ui.close();
            }
            if (!item.channel.is_empty()
                || item.channel_id.is_some()
                || item.dont_recommend_channel_token.is_some())
                && draw_menu_action_row(ui, icon::X, i18n::t("cards.dont_recommend_channel"), false)
            {
                *action = Some(GridAction::DontRecommendChannel(item.clone()));
                ui.close();
            }
        }
        if can_block
            && draw_menu_action_row(ui, icon::TRASH_2, i18n::t("cards.block_channel_locally"), true)
        {
            *action = Some(GridAction::BlockChannel(item.clone()));
            ui.close();
        }
    }
}

pub(super) fn pill_button(ui: &mut egui::Ui, ico: char, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(format!("{ico}  {label}")).font(theme::medium(12.5)))
            .min_size(Vec2::new(0.0, 34.0))
            .fill(theme::chip())
            .corner_radius(17),
    )
}

pub(super) fn icon_circle_button(
    ui: &mut egui::Ui,
    ico: char,
    size: f32,
    tooltip: &str,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if hover_t > 0.01 {
        ui.painter().circle_filled(
            rect.center(),
            16.0,
            Color32::from_white_alpha((26.0 * hover_t) as u8),
        );
    }
    theme::draw_icon_centered(ui.painter(), rect.center(), ico, size, Color32::WHITE);
    resp.on_hover_text(tooltip).clicked()
}

pub(super) fn paint_avatar_at(ui: &mut egui::Ui, rect: Rect, url: Option<&str>, name: &str) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let size = rect.width().min(rect.height());
    if let Some(u) = url {
        theme::paint_image_rounded(ui, u, rect, (size * 0.5).round() as u8);
    } else {
        let initial = name.chars().next().unwrap_or('Y').to_ascii_uppercase();
        ui.painter()
            .circle_filled(rect.center(), size * 0.5, Color32::from_rgb(56, 56, 64));
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            initial.to_string(),
            theme::semibold(size * 0.44),
            Color32::WHITE,
        );
    }
}

pub(super) fn creator_byline(creators: &[crate::model::VideoCreator], fallback: &str) -> String {
    let [first, second, rest @ ..] = creators else { return fallback.to_owned() };
    let mut label = i18n::tf("common.creator_pair", &[("first", &first.name), ("second", &second.name)]);
    if !rest.is_empty() {
        label.push_str(&format!(" +{}", rest.len()));
    }
    label
}

pub(super) fn paint_creators(ui: &mut egui::Ui, rect: Rect, creators: &[crate::model::VideoCreator]) {
    let size = rect.width() * 0.74;
    for (i, creator) in creators.iter().take(2).enumerate() {
        let offset = (rect.width() - size) * i as f32;
        let tile = Rect::from_min_size(rect.min + Vec2::splat(offset), Vec2::splat(size));
        ui.painter().circle_filled(tile.center(), size / 2.0 + 1.5, theme::bg());
        paint_avatar_at(ui, tile, creator.avatar.as_deref(), &creator.name);
    }
}

pub(super) fn creator_menu<'a>(
    trigger: &egui::Response,
    creators: &'a [crate::model::VideoCreator],
) -> Option<&'a crate::model::VideoCreator> {
    let mut selected = None;
    egui::Popup::menu(trigger).show(|ui| {
        ui.set_width(240.0);
        for creator in creators {
            let (rect, response) = ui.allocate_exact_size(vec2(240.0, 42.0), Sense::click());
            if response.hovered() {
                ui.painter().rect_filled(rect, 8.0, theme::chip_hover());
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let avatar = Rect::from_min_size(rect.min + vec2(7., 6.), Vec2::splat(30.));
            paint_avatar_at(ui, avatar, creator.avatar.as_deref(), &creator.name);
            ui.painter().with_clip_rect(rect).text(
                rect.left_center() + vec2(46., 0.), Align2::LEFT_CENTER,
                &creator.name, theme::semibold(13.), theme::text(),
            );
            if response.on_hover_text(&creator.name).clicked() {
                selected = Some(creator);
                ui.close();
            }
        }
    });
    selected
}

pub(super) fn draw_avatar(ui: &mut egui::Ui, url: Option<&str>, name: &str, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_avatar_at(ui, rect, url, name);
}

pub(super) fn draw_mix_avatar(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let radius = size * 0.5;
    ui.painter()
        .circle_filled(rect.center(), radius, Color32::from_rgb(36, 48, 78));
    ui.painter().circle_stroke(
        rect.center(),
        radius - 0.5,
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(140, 182, 255, 76)),
    );
    theme::draw_icon_centered(
        ui.painter(),
        rect.center(),
        icon::LIST_MUSIC,
        size * 0.50,
        Color32::from_rgb(214, 230, 255),
    );
}

pub(super) fn draw_thumbnail(
    ui: &mut egui::Ui,
    url: &str,
    duration: &str,
    size: Vec2,
    radius: f32,
    watched_percent: Option<f32>,
) -> Rect {
    draw_thumbnail_with_hover(ui, url, duration, size, radius, watched_percent, 0.0, None, false)
}

#[allow(clippy::too_many_arguments)]
fn draw_thumbnail_with_hover(
    ui: &mut egui::Ui,
    url: &str,
    duration: &str,
    size: Vec2,
    radius: f32,
    watched_percent: Option<f32>,
    hover_t: f32,
    preview: Option<&HoverPreviewInput>,
    preview_loading: bool,
) -> Rect {
    let (outer_rect, _) = ui.allocate_exact_size(size, Sense::hover());
    if !ui.is_rect_visible(outer_rect) {
        return outer_rect;
    }

    let is_mix_thumb = duration.eq_ignore_ascii_case("Mix");
    let rect = if is_mix_thumb && size.y > 70.0 {
        let large = size.y > 110.0;
        let stack_h = if large { 12.0 } else { 8.0 };
        let step = stack_h * 0.5;
        let gap = if large { 2.0 } else { 1.5 };
        let inset_back = (size.x * 0.085).clamp(12.0, 28.0);
        let inset_mid = inset_back * 0.5;

        let back_rect = Rect::from_min_max(
            pos2(outer_rect.left() + inset_back, outer_rect.top()),
            pos2(outer_rect.right() - inset_back, outer_rect.top() + step - gap),
        );
        ui.painter().rect_filled(
            back_rect,
            CornerRadius {
                nw: if large { 6 } else { 4 },
                ne: if large { 6 } else { 4 },
                sw: 0,
                se: 0,
            },
            Color32::from_rgba_unmultiplied(168, 186, 224, 78),
        );

        let mid_rect = Rect::from_min_max(
            pos2(outer_rect.left() + inset_mid, outer_rect.top() + step),
            pos2(
                outer_rect.right() - inset_mid,
                outer_rect.top() + stack_h - gap,
            ),
        );
        ui.painter().rect_filled(
            mid_rect,
            CornerRadius {
                nw: if large { 8 } else { 5 },
                ne: if large { 8 } else { 5 },
                sw: 0,
                se: 0,
            },
            Color32::from_rgba_unmultiplied(192, 208, 240, 132),
        );

        Rect::from_min_max(
            pos2(outer_rect.left(), outer_rect.top() + stack_h),
            outer_rect.max,
        )
    } else {
        outer_rect
    };

    // Slightly flatten radius on hover just like YouTube
    let cur_radius = (radius - 4.0 * hover_t).max(4.0);
    let playing_frame = preview.filter(|p| p.has_frame && p.render_handle.is_some());

    if let Some(p) = playing_frame {
        ui.painter().rect_filled(rect, cur_radius, Color32::BLACK);
        if let Some(handle) = &p.render_handle {
            ui.painter().add(handle.paint_callback(rect));
        }
    } else {
        let mut image_rect = rect;
        if duration == "Playlist" && rect.width() > rect.height() {
            if let Ok(egui::load::TexturePoll::Ready { texture }) =
                egui::Image::new(url).load_for_size(ui.ctx(), rect.size())
            {
                if (texture.size.x - texture.size.y).abs() <= 1.0 {
                    ui.painter().rect_filled(rect, cur_radius, theme::hover_overlay(25));
                    image_rect = Rect::from_center_size(rect.center(), Vec2::splat(rect.height()));
                }
            }
        }
        theme::paint_image_cover_rounded(ui, url, image_rect, cur_radius.round() as u8);
        if preview_loading {
            let pill = Rect::from_min_size(pos2(rect.right() - 34.0, rect.top() + 8.0), Vec2::splat(26.0));
            ui.painter()
                .circle_filled(pill.center(), 13.0, Color32::from_black_alpha(180));
            let mut spin_ui = ui.new_child(egui::UiBuilder::new().max_rect(pill.shrink(5.0)));
            spin_ui.add(egui::Spinner::new().size(14.0).color(Color32::WHITE));
        } else if hover_t > 0.02 {
            let badge_alpha = (hover_t * 210.0).round() as u8;
            let play_pill = Rect::from_center_size(rect.center(), vec2(44.0, 32.0));
            ui.painter().rect_filled(
                play_pill,
                16.0,
                Color32::from_black_alpha((hover_t * 175.0).round() as u8),
            );
            theme::draw_icon_centered(
                ui.painter(),
                play_pill.center(),
                icon::PLAY,
                16.0,
                Color32::from_white_alpha(badge_alpha),
            );
        }
    }

    // Interactive hover-preview cards draw their own scrubbable seekbar on top;
    // draw static progress bar only when not playing a seekable live hover preview.
    let active_pct = if playing_frame.is_some_and(|p| p.duration > 0.5 && !duration.eq_ignore_ascii_case("LIVE")) {
        None
    } else if let Some(p) = playing_frame {
        (p.duration > 0.0).then_some((p.time_pos / p.duration).clamp(0.0, 1.0) as f32)
    } else {
        watched_percent.filter(|&p| p > 0.01)
    };

    if let Some(pct) = active_pct {
        let bar_h = if playing_frame.is_some() { 3.5 } else { 4.0 };
        let track = Rect::from_min_max(
            pos2(rect.left(), rect.bottom() - bar_h),
            pos2(rect.right(), rect.bottom()),
        );
        ui.painter()
            .rect_filled(track, 0.0, Color32::from_white_alpha(75));
        let fill_w = (size.x * pct.clamp(0.0, 1.0)).max(3.0);
        let fill = Rect::from_min_size(track.min, Vec2::new(fill_w, bar_h));
        ui.painter().rect_filled(fill, 0.0, theme::yt_red_or_accent());
    }

    let badge_text = if let Some(p) = playing_frame {
        let is_live = duration.eq_ignore_ascii_case("LIVE");
        if is_live {
            duration.to_owned()
        } else if p.duration > 0.0 {
            format_duration((p.duration - p.time_pos).max(0.0))
        } else {
            duration.to_owned()
        }
    } else {
        duration.to_owned()
    };

    if !badge_text.is_empty() {
        let is_live = badge_text.eq_ignore_ascii_case("LIVE");
        let is_mix = badge_text.eq_ignore_ascii_case("Mix");
        let is_upcoming = badge_text.eq_ignore_ascii_case("Upcoming");
        let display_badge = if is_mix {
            format!("{} Mix", icon::RADIO)
        } else {
            badge_text
        };
        let bg = if is_live {
            theme::YT_RED
        } else if is_mix {
            Color32::from_rgba_unmultiplied(36, 48, 78, 232)
        } else if is_upcoming {
            Color32::from_rgba_unmultiplied(28, 30, 36, 232)
        } else {
            Color32::from_black_alpha(210)
        };
        let compact = size.y <= 54.0;
        let font = theme::semibold(if compact { 8.8 } else { 11.0 });
        let pad = if compact { vec2(3.5, 1.0) } else { vec2(6.0, 2.5) };
        let offset = if compact { vec2(3.0, 3.0) } else { vec2(7.0, 7.0) };
        let corner = if compact { 3.0 } else { 4.0 };
        let galley = ui.painter().layout_no_wrap(
            display_badge,
            font,
            Color32::WHITE,
        );
        let badge_size = galley.size() + pad * 2.0;
        let badge_rect =
            Rect::from_min_size(rect.max - badge_size - offset, badge_size);
        ui.painter().rect_filled(badge_rect, corner, bg);
        ui.painter()
            .galley(badge_rect.min + pad, galley, Color32::WHITE);
    }

    rect
}

pub(super) fn draw_members_badge(ui: &mut egui::Ui) {
    let green = Color32::from_rgb(45, 212, 128);
    Frame::new()
        .fill(Color32::from_rgba_unmultiplied(15, 157, 88, 38))
        .corner_radius(4)
        .inner_margin(Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                theme::draw_icon(ui, icon::SPARKLES, 10.5, green);
                ui.label(
                    RichText::new(i18n::t("cards.members_only"))
                        .font(theme::semibold(10.5))
                        .color(green),
                );
            });
        });
}

/// Single-pass 2-line ellipsized label using egui's native `LayoutJob` row clamping
/// (avoids iterative char-by-char re-layout + double shaping in `clamp_two_lines`).
pub(super) fn two_line_label(
    text: &str,
    font: egui::FontId,
    color: egui::Color32,
    max_w: f32,
) -> egui::Label {
    let mut job = egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat::simple(font, color),
    );
    job.wrap.max_width = max_w.max(24.0);
    job.wrap.max_rows = 2;
    job.wrap.overflow_character = Some('…');
    egui::Label::new(job)
}

pub(super) fn clamp_two_lines(
    ui: &egui::Ui,
    text: &str,
    font: egui::FontId,
    max_w: f32,
) -> String {
    let galley = ui
        .painter()
        .layout(text.to_owned(), font.clone(), theme::text(), max_w);
    if galley.rows.len() <= 2 {
        return text.to_owned();
    }
    let two_line_chars: usize = galley.rows[..2]
        .iter()
        .map(|r| r.glyphs.len())
        .sum();
    let mut out: String = text.chars().take(two_line_chars.saturating_sub(2)).collect();
    while !out.is_empty() {
        let cand = format!("{out}…");
        let g = ui.painter().layout(cand, font.clone(), theme::text(), max_w);
        if g.rows.len() <= 2 {
            break;
        }
        out.pop();
    }
    if out.is_empty() {
        "…".to_owned()
    } else {
        format!("{out}…")
    }
}

pub(super) fn join_meta(views: &str, published: &str) -> String {
    let v = crate::region::localize_yt_meta(views);
    let p = crate::region::localize_yt_meta(published);
    match (v.is_empty(), p.is_empty()) {
        (false, false) => format!("{v} · {p}"),
        (false, true) => v,
        (true, false) => p,
        (true, true) => String::new(),
    }
}

pub(super) fn draw_subscribe_bell_button(
    ui: &mut egui::Ui,
    channel_id: String,
    is_subscribed: bool,
    notifications: &ChannelNotificationParams,
    tx: &crossbeam_channel::Sender<Request>,
) {
    if !is_subscribed {
        let sub_label = i18n::t("common.subscribe");
        let sub_galley = ui.painter().layout_no_wrap(
            sub_label.to_owned(),
            theme::semibold(13.0),
            Color32::from_rgb(15, 15, 15),
        );
        let sub_w = (sub_galley.size().x + 28.0).ceil().max(96.0);
        let (srect, sresp) = ui.allocate_exact_size(Vec2::new(sub_w, 34.0), Sense::click());
        if sresp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let fill = if sresp.hovered() {
            Color32::from_rgb(217, 217, 217)
        } else {
            Color32::from_rgb(241, 241, 241)
        };
        ui.painter().rect_filled(srect, 17.0, fill);
        ui.painter().galley(
            pos2(
                srect.center().x - sub_galley.size().x * 0.5,
                srect.center().y - sub_galley.size().y * 0.5,
            ),
            sub_galley,
            Color32::from_rgb(15, 15, 15),
        );
        if sresp.clicked() {
            let _ = tx.send(Request::SetSubscribe {
                channel_id,
                subscribe: true,
            });
        }
        return;
    }

    let label = match notifications.level {
        NotificationLevel::All => i18n::t("common.all"),
        NotificationLevel::Personalized => i18n::t("common.subscribed"),
        NotificationLevel::None => i18n::t("common.off"),
    };
    let lbl_galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        theme::semibold(13.0),
        theme::text(),
    );
    let pill_w = (32.0 + lbl_galley.size().x + 24.0).ceil().max(88.0);
    let (srect, sresp) = ui.allocate_exact_size(Vec2::new(pill_w, 34.0), Sense::click());
    if sresp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let fill = if sresp.hovered() {
        theme::chip_hover()
    } else {
        theme::chip()
    };
    ui.painter().rect_filled(srect, 17.0, fill);
    let bell_col = match notifications.level {
        NotificationLevel::All => Color32::WHITE,
        NotificationLevel::Personalized => theme::text(),
        NotificationLevel::None => theme::text_dim(),
    };
    theme::draw_bell(
        ui.painter(),
        pos2(srect.left() + 18.0, srect.center().y),
        14.0,
        bell_col,
    );
    if notifications.level == NotificationLevel::None {
        ui.painter().line_segment(
            [
                pos2(srect.left() + 12.0, srect.center().y + 6.0),
                pos2(srect.left() + 24.0, srect.center().y - 6.0),
            ],
            Stroke::new(1.5, bell_col),
        );
    }
    ui.painter().galley(
        pos2(
            srect.left() + 32.0,
            srect.center().y - lbl_galley.size().y * 0.5,
        ),
        lbl_galley,
        theme::text(),
    );
    theme::draw_icon_centered(
        ui.painter(),
        pos2(srect.right() - 14.0, srect.center().y),
        icon::CHEVRON_DOWN,
        12.0,
        theme::text_dim(),
    );

    egui::Popup::menu(&sresp).show(|ui| {
        ui.set_width(196.0);
        ui.set_max_width(196.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        if notifications.has_controls() {
            for lvl in [
                NotificationLevel::All,
                NotificationLevel::Personalized,
                NotificationLevel::None,
            ] {
                let selected = notifications.level == lvl;
                let p_opt = notifications.params_for(lvl);
                if draw_menu_option_row(ui, lvl.label(), selected, p_opt.is_some()) {
                    if let Some(params) = p_opt {
                        let _ = tx.send(Request::SetChannelNotifications {
                            channel_id: channel_id.clone(),
                            level: lvl,
                            params: params.to_owned(),
                        });
                    }
                    ui.close();
                }
            }
            draw_menu_divider(ui);
        }
        if draw_menu_action_row(ui, icon::X, i18n::t("common.unsubscribe"), true) {
            let _ = tx.send(Request::SetSubscribe {
                channel_id: channel_id.clone(),
                subscribe: false,
            });
            ui.close();
        }
    });
}

#[derive(Clone, Debug, Default)]
struct ActiveTextSelection {
    owner: Option<egui::Id>,
    cursor: egui::text_selection::TextCursorState,
    menu_open_frame: u64,
}

fn active_text_selection_id() -> egui::Id {
    egui::Id::unique("yt_active_text_selection")
}

pub(crate) fn has_active_text_selection(ctx: &egui::Context) -> bool {
    ctx.data(|d| {
        d.get_temp::<ActiveTextSelection>(active_text_selection_id())
            .is_some_and(|s| s.owner.is_some() && !s.cursor.is_empty())
    })
}

pub(crate) fn clear_active_text_selection(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| {
        let state = d.get_temp_mut_or_default::<ActiveTextSelection>(active_text_selection_id());
        let had = state.owner.is_some() && !state.cursor.is_empty();
        state.owner = None;
        state.cursor = egui::text_selection::TextCursorState::default();
        had
    })
}

pub(crate) fn draw_copy_context_menu(resp: &egui::Response, text_to_copy: &str) {
    let copy_owned = text_to_copy.to_owned();
    resp.context_menu(|ui| {
        ui.set_width(168.0);
        ui.set_max_width(168.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        if draw_menu_action_row(ui, icon::COPY, i18n::t("common.copy"), false) {
            ui.ctx().copy_text(copy_owned.clone());
            ui.close();
        }
    });
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_selectable_galley<F, P>(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    mut galley: std::sync::Arc<egui::Galley>,
    min_size: Vec2,
    fallback_color: Color32,
    full_copy_text: &str,
    map_range: F,
    after_paint: P,
) -> (Rect, egui::Response, bool)
where
    F: Fn(&egui::Galley, &egui::text_selection::CCursorRange) -> String,
    P: FnOnce(&mut egui::Ui, Rect, &egui::Galley, &egui::Response, bool),
{
    let alloc_size = vec2(galley.size().x.max(min_size.x), galley.size().y.max(min_size.y));
    let (rect, resp) = ui
        .push_id(id_salt, |ui| ui.allocate_exact_size(alloc_size, Sense::click_and_drag()))
        .inner;
    let owner_id = resp.id;
    let cur_frame = ui.ctx().cumulative_frame_nr();

    let (primary_pressed, primary_down, escape_pressed, copy_event, pointer_pos) =
        ui.ctx().input(|i| {
            (
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.key_pressed(egui::Key::Escape),
                i.events
                    .iter()
                    .any(|e| matches!(e, egui::Event::Copy | egui::Event::Cut)),
                i.pointer.interact_pos().or_else(|| i.pointer.hover_pos()),
            )
        });

    let mut state = ui
        .ctx()
        .data(|d| d.get_temp::<ActiveTextSelection>(active_text_selection_id()))
        .unwrap_or_default();
    let mut state_dirty = false;

    let primary_clicked_here = resp.hovered() && primary_pressed;
    let primary_dragged = resp.dragged_by(egui::PointerButton::Primary);
    let primary_dbl = resp.double_clicked_by(egui::PointerButton::Primary);
    let primary_tpl = resp.triple_clicked_by(egui::PointerButton::Primary);
    let primary_active = primary_clicked_here || primary_dragged || primary_dbl || primary_tpl;
    let continuing_drag =
        state.owner == Some(owner_id) && primary_down && (primary_dragged || resp.is_pointer_button_down_on());

    if state.owner == Some(owner_id)
        && (escape_pressed
            || (primary_pressed
                && !resp.hovered()
                && cur_frame.saturating_sub(state.menu_open_frame) > 1))
    {
        state.owner = None;
        state.cursor = egui::text_selection::TextCursorState::default();
        state_dirty = true;
    }

    if (primary_active || continuing_drag) && pointer_pos.is_some() {
        if state.owner != Some(owner_id) {
            state.owner = Some(owner_id);
            state.cursor = egui::text_selection::TextCursorState::default();
        }
        let ptr = pointer_pos.unwrap_or(rect.min);
        let ccursor = galley.cursor_from_pos(ptr - rect.min);
        state.cursor.pointer_interaction(
            ui,
            &resp,
            ccursor,
            &galley,
            continuing_drag && primary_down,
        );
        state_dirty = true;
    }

    let selection_dragging = state.owner == Some(owner_id)
        && primary_down
        && (primary_dragged || resp.is_pointer_button_down_on());

    let active_range = (state.owner == Some(owner_id))
        .then(|| state.cursor.range(&galley).filter(|r| !r.is_empty()))
        .flatten();

    let selected_text = active_range.as_ref().map(|r| map_range(&galley, r));
    if copy_event {
        if let Some(ref txt) = selected_text {
            if !txt.is_empty() {
                ui.ctx().copy_text(txt.clone());
            }
        }
    }

    if state_dirty {
        ui.ctx()
            .data_mut(|d| d.insert_temp(active_text_selection_id(), state));
    }

    let galley_for_menu = galley.clone();
    if let Some(ref range) = active_range {
        egui::text_selection::visuals::paint_text_selection(&mut galley, ui.visuals(), range, None);
    }

    if selection_dragging || resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::Text);
    }

    ui.painter().galley(rect.min, galley.clone(), fallback_color);
    after_paint(ui, rect, &galley, &resp, selection_dragging);

    let full_copy_owned = full_copy_text.to_owned();
    let selected_for_menu = selected_text;
    resp.context_menu(|ui| {
        ui.ctx().data_mut(|d| {
            let st = d.get_temp_mut_or_default::<ActiveTextSelection>(active_text_selection_id());
            st.menu_open_frame = cur_frame;
        });
        ui.set_width(168.0);
        ui.set_max_width(168.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        if draw_menu_action_row(ui, icon::COPY, i18n::t("common.copy"), false) {
            let txt = selected_for_menu
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or(full_copy_owned.as_str());
            ui.ctx().copy_text(txt.to_owned());
            ui.close();
        }
        if draw_menu_action_row_custom(
            ui,
            i18n::t("common.select_all"),
            theme::draw_select_all_icon,
        ) {
            let all = egui::text_selection::CCursorRange::select_all(&galley_for_menu);
            ui.ctx().data_mut(|d| {
                let st =
                    d.get_temp_mut_or_default::<ActiveTextSelection>(active_text_selection_id());
                st.owner = Some(owner_id);
                st.cursor.set_char_range(Some(all));
                st.menu_open_frame = cur_frame;
            });
            ui.close();
        }
    });

    (rect, resp, selection_dragging)
}

pub(crate) fn draw_selectable_label(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    text: &str,
    font: egui::FontId,
    color: Color32,
) -> egui::Response {
    let max_w = ui.available_width().max(40.0);
    let mut job = egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat::simple(font, color),
    );
    job.wrap.max_width = max_w;
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    draw_selectable_galley(
        ui,
        id_salt,
        galley,
        Vec2::ZERO,
        color,
        text,
        |g, r| r.slice_str(g.text()).to_owned(),
        |_, _, _, _, _| {},
    )
    .1
}

pub(crate) fn draw_selectable_label_truncated(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    text: &str,
    font: egui::FontId,
    color: Color32,
    max_w: f32,
) -> egui::Response {
    let mut job = egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat::simple(font, color),
    );
    job.wrap.max_width = max_w.max(24.0);
    job.wrap.max_rows = 1;
    job.wrap.overflow_character = Some('…');
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    draw_selectable_galley(
        ui,
        id_salt,
        galley,
        Vec2::ZERO,
        color,
        text,
        |g, r| r.slice_str(g.text()).to_owned(),
        |_, _, _, _, _| {},
    )
    .1
}

