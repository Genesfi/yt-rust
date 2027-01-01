use std::time::{Duration, Instant};

use egui::{
    Align, Align2, Color32, CursorIcon, Frame, Layout, Margin, Rect, RichText,
    ScrollArea, Sense, Stroke, Vec2, pos2, vec2,
};

use crate::backend::Request;
use crate::i18n;
use crate::model::ShortsFeedMode;
use crate::theme::{self, icon};
use crate::ui::{PlayerSlot, YtApp};

use super::player::paint_vertical_gradient_rounded;

impl YtApp {
    pub(in crate::ui) fn draw_shorts_player(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.shorts_slot.mpv.is_none() && self.mpv_error.is_none() {
            self.shorts_slot.ensure_short_mpv(
                &self.backend.data_dir,
                &self.get_proc_address,
                ctx,
                self.volume,
                self.hwdec_mode,
                self.sub_font_size,
                self.sub_bg_opacity,
            );
            if let Some(m) = &self.shorts_slot.mpv {
                m.set_cache_pause_wait(0.3);
            }
        }
        let resume_video_title = if self.fullscreen {
            self.watch
                .as_ref()
                .map(|w| w.title.clone())
                .or_else(|| {
                    self.bg_player_tabs
                        .iter()
                        .find_map(|b| b.watch.as_ref().map(|w| w.title.clone()))
                })
        } else {
            None
        };

        let mut slot = Box::new(PlayerSlot::new(1.0));
        std::mem::swap(&mut self.shorts_slot, &mut slot);
        self.swap_active_with(&mut slot);
        let action = self.draw_shorts_player_inner(ui, ctx, resume_video_title.as_deref());
        self.swap_active_with(&mut slot);
        std::mem::swap(&mut self.shorts_slot, &mut slot);

        match action {
            ShortsUiAction::None => {}
            ShortsUiAction::Step(delta) => self.step_short(delta),
            ShortsUiAction::ReturnToVideo => self.return_from_shorts_to_video(),
            ShortsUiAction::GridView => {
                if let Some(m) = &self.shorts_slot.mpv {
                    m.set_paused(true);
                }
                self.shorts_grid_view = true;
            }
            ShortsUiAction::OpenChannel(cid, name) => {
                if let Some(m) = &self.shorts_slot.mpv {
                    m.set_paused(true);
                }
                self.open_channel(cid, name);
            }
            ShortsUiAction::SetFeedMode(mode) => {
                self.set_shorts_feed_mode(mode);
            }
        }
    }

    fn draw_shorts_player_inner(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        resume_video_title: Option<&str>,
    ) -> ShortsUiAction {
        let page_rect = ui.available_rect_before_wrap();
        let full_rect = ctx.content_rect();
        let mut action = ShortsUiAction::None;
        let narrow_header = page_rect.width() < 640.0;

        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                if let Some(vtitle) = resume_video_title {
                    let btn_label = if narrow_header {
                        format!("{}  {}", icon::CHEVRON_LEFT, i18n::t("common.back"))
                    } else {
                        let short_v: String = if vtitle.chars().count() > 28 {
                            let s: String = vtitle.chars().take(27).collect();
                            format!("{s}…")
                        } else {
                            vtitle.to_owned()
                        };
                        format!(
                            "{}  {}",
                            icon::CHEVRON_LEFT,
                            i18n::tf("watch.shorts.back_to_video", &[("title", &short_v)])
                        )
                    };
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(btn_label)
                                    .font(theme::medium(if narrow_header { 12.0 } else { 12.5 }))
                                    .color(theme::text()),
                            )
                            .fill(theme::chip())
                            .corner_radius(16),
                        )
                        .on_hover_text(i18n::tf(
                            "watch.shorts.return_to_video_tip",
                            &[("title", vtitle)],
                        ))
                        .clicked()
                    {
                        action = ShortsUiAction::ReturnToVideo;
                    }
                    ui.add_space(if narrow_header { 4.0 } else { 6.0 });
                }
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(if narrow_header {
                                i18n::t("watch.shorts.grid")
                            } else {
                                i18n::t("watch.shorts.grid_view")
                            })
                            .font(theme::medium(12.0))
                            .color(theme::text_dim()),
                        )
                        .fill(theme::surface())
                        .stroke(Stroke::new(1.0, theme::border()))
                        .corner_radius(16),
                    )
                    .on_hover_text(i18n::t("watch.shorts.browse_grid_tip"))
                    .clicked()
                {
                    action = ShortsUiAction::GridView;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    Frame::new()
                        .fill(theme::surface())
                        .stroke(Stroke::new(1.0, theme::border()))
                        .corner_radius(16)
                        .inner_margin(Margin::same(2))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            for mode in [ShortsFeedMode::Subscriptions, ShortsFeedMode::Recommended] {
                                let selected = self.shorts_feed_mode == mode;
                                let (fill, fg) = if selected {
                                    (Color32::from_rgb(241, 241, 241), Color32::from_rgb(15, 15, 15))
                                } else {
                                    (Color32::TRANSPARENT, theme::text_dim())
                                };
                                let tip = match mode {
                                    ShortsFeedMode::Recommended => {
                                        i18n::t("pages.shorts.tip_recommended")
                                    }
                                    ShortsFeedMode::Subscriptions => {
                                        i18n::t("pages.shorts.tip_subscriptions")
                                    }
                                };
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(mode.short_label())
                                                .font(theme::medium(11.5))
                                                .color(fg),
                                        )
                                        .fill(fill)
                                        .stroke(Stroke::NONE)
                                        .corner_radius(14),
                                    )
                                    .on_hover_text(tip)
                                    .clicked()
                                {
                                    action = ShortsUiAction::SetFeedMode(mode);
                                }
                            }
                        });
                });
            });
            ui.add_space(8.0);

            let body_rect = ui.available_rect_before_wrap();
            let side_by_side_comments = body_rect.width() >= 760.0;
            let rail_w = if side_by_side_comments { 60.0_f32 } else { 56.0_f32 };
            let rail_gap = if side_by_side_comments { 12.0_f32 } else { 8.0_f32 };
            let drawer_right_pad = 10.0_f32;

            let can_prev = self.shorts_idx > 0;
            let can_next = (!self.shorts_queue.is_empty()
                && self.shorts_idx + 1 < self.shorts_queue.len())
                || self
                    .watch
                    .as_ref()
                    .is_some_and(|w| !w.related.is_empty());
            let has_nav = can_prev || can_next;

            let drawer_gap = 16.0_f32;
            let max_sh = (body_rect.height() - 12.0).clamp(320.0, 820.0);
            let comments_open_side = self.shorts_comments_open && side_by_side_comments;
            let avail_w_for_vid = (body_rect.width() - rail_w - rail_gap - 24.0).max(180.0);
            // Always preserve true 9:16 portrait aspect ratio so narrow/portrait windows never add black letterbox bars.
            let mut sw = (max_sh * 9.0 / 16.0).min(avail_w_for_vid);
            let mut sh = (sw * 16.0 / 9.0).min(max_sh);

            let min_vid_left = body_rect.left() + 8.0;
            let max_vid_left_unconstrained =
                (body_rect.right() - 8.0 - rail_w - rail_gap - sw).max(min_vid_left);
            let preferred_vid_left = if side_by_side_comments {
                // Keep video locked horizontally to the full window center so opening Comments
                // does not shift the video position when there is space on the right.
                full_rect.center().x - sw * 0.5
            } else {
                let group_w = sw + rail_gap + rail_w;
                body_rect.center().x - group_w * 0.5
            };
            let mut vid_left = preferred_vid_left.clamp(min_vid_left, max_vid_left_unconstrained);

            let (drawer_w, drawer_left) = if comments_open_side {
                let rail_right = vid_left + sw + rail_gap + rail_w;
                let max_drawer_right = body_rect.right() - drawer_right_pad;
                let right_space = max_drawer_right - (rail_right + drawer_gap);
                let min_drawer_w = 270.0_f32;
                if right_space >= min_drawer_w {
                    // Anchor Comments snugly right beside the action rail and fill to the right edge
                    // (capped at 440px on ultrawide screens) without moving the Shorts video.
                    let dw = right_space.min(440.0);
                    (dw, rail_right + drawer_gap)
                } else {
                    // Compact side-by-side window: shrink/nudge video only by the minimum needed.
                    let dw = (body_rect.width() * 0.33).clamp(min_drawer_w, 340.0);
                    let dl = max_drawer_right - dw;
                    let max_vid_area_w = (dl - drawer_gap - min_vid_left - rail_w - rail_gap).max(180.0);
                    if sw > max_vid_area_w {
                        sw = max_vid_area_w;
                        sh = (sw * 16.0 / 9.0).min(max_sh);
                    }
                    let max_vl = (dl - drawer_gap - rail_w - rail_gap - sw).max(min_vid_left);
                    vid_left = vid_left.min(max_vl);
                    (dw, dl)
                }
            } else {
                (0.0, body_rect.right())
            };
            let vid_top = body_rect.top() + ((body_rect.height() - sh) * 0.5).max(0.0);
            let base_vid_rect = Rect::from_min_size(pos2(vid_left, vid_top), Vec2::new(sw, sh));
            let travel = sh + 20.0;
            let anim_state = if let Some((dir, started)) = self.shorts_slide_anim {
                let t = (started.elapsed().as_secs_f32() / 0.28).clamp(0.0, 1.0);
                if t >= 1.0 {
                    self.shorts_slide_anim = None;
                    self.shorts_outgoing = None;
                    None
                } else {
                    ctx.request_repaint();
                    let ease = 1.0 - (1.0 - t).powi(3);
                    Some((dir, ease))
                }
            } else {
                None
            };

            let carousel_clip = Rect::from_min_max(
                pos2(base_vid_rect.left() - 2.0, body_rect.top()),
                pos2(base_vid_rect.right() + 2.0, body_rect.bottom()),
            );

            if let Some((dir, ease)) = anim_state {
                if let Some(out) = self.shorts_outgoing.clone() {
                    let out_offset_y = -(dir as f32) * ease * travel;
                    let out_rect = base_vid_rect.translate(vec2(0.0, out_offset_y));
                    if out_rect.intersects(carousel_clip) {
                        let mut out_ui = ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(out_rect)
                                .layout(Layout::top_down(Align::LEFT)),
                        );
                        out_ui.set_clip_rect(out_ui.clip_rect().intersect(carousel_clip));
                        out_ui.set_opacity((1.0 - ease * 0.25).clamp(0.0, 1.0));
                        draw_shorts_transition_card(&mut out_ui, out_rect, 14.0, &out);
                    }
                }
            }

            let slide_offset_y = anim_state
                .map(|(dir, ease)| (dir as f32) * (1.0 - ease) * travel)
                .unwrap_or(0.0);
            let vid_rect = base_vid_rect.translate(vec2(0.0, slide_offset_y));

            let mut vid_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(vid_rect)
                    .layout(Layout::top_down(Align::LEFT)),
            );
            vid_ui.set_clip_rect(vid_ui.clip_rect().intersect(carousel_clip));
            if let Some((_, ease)) = anim_state {
                vid_ui.set_opacity((0.75 + 0.25 * ease).clamp(0.0, 1.0));
            }
            if let Some((cid, cname)) =
                self.draw_video_surface_inner(&mut vid_ui, ctx, Vec2::new(sw, sh), false, true)
            {
                action = ShortsUiAction::OpenChannel(cid, cname);
            }
            let bottom_sheet_open = self.shorts_comments_open && !side_by_side_comments;
            if !bottom_sheet_open && ui.rect_contains_pointer(base_vid_rect) {
                let wy = ctx.input(|i| i.smooth_scroll_delta.y);
                let cooldown_ok = self
                    .shorts_last_wheel_at
                    .is_none_or(|t| t.elapsed() >= Duration::from_millis(320));
                if cooldown_ok && wy > 24.0 {
                    self.shorts_last_wheel_at = Some(Instant::now());
                    action = ShortsUiAction::Step(-1);
                } else if cooldown_ok && wy < -24.0 {
                    self.shorts_last_wheel_at = Some(Instant::now());
                    action = ShortsUiAction::Step(1);
                }
            }

            let rail_rect = Rect::from_min_size(
                pos2(base_vid_rect.right() + rail_gap, vid_top),
                Vec2::new(rail_w, sh),
            );
            let mut rail_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(rail_rect)
                    .layout(Layout::top_down(Align::Center)),
            );
            rail_ui.spacing_mut().item_spacing.y = 0.0;

            // Group Up/Down arrows directly above Like / Dislike / Comments / Share / Save
            // as one cohesive bottom-aligned vertical stack so Up/Down sit comfortably near
            // mid-height instead of stranded at the very top of tall videos.
            let nav_sz = if side_by_side_comments { 40.0 } else { 36.0 };
            let nav_sp = if side_by_side_comments { 8.0 } else { 6.0 };
            let nav_count = u8::from(can_prev) + u8::from(can_next);
            let nav_h = if nav_count == 0 {
                0.0
            } else {
                nav_count as f32 * nav_sz + if nav_count == 2 { nav_sp } else { 0.0 }
            };
            let has_watch_actions = self.watch.is_some();
            let compact_rail = sh - nav_h < 395.0;
            let item_gap = if compact_rail { 4.0 } else { 10.0 };
            let divider_h = if has_nav && has_watch_actions {
                if compact_rail { 12.0 } else { 20.0 }
            } else {
                0.0
            };
            let actions_h = if has_watch_actions {
                5.0 * 62.0 + 4.0 * item_gap + 10.0
            } else {
                0.0
            };
            let stack_h = nav_h + divider_h + actions_h;
            rail_ui.add_space((sh - stack_h).max(4.0));

            if has_nav {
                if can_prev
                    && shorts_nav_circle_sized(
                        &mut rail_ui,
                        icon::CHEVRON_UP,
                        i18n::t("watch.shorts.previous_up"),
                        nav_sz,
                    )
                {
                    action = ShortsUiAction::Step(-1);
                }
                if can_prev && can_next {
                    rail_ui.add_space(nav_sp);
                }
                if can_next
                    && shorts_nav_circle_sized(
                        &mut rail_ui,
                        icon::CHEVRON_DOWN,
                        i18n::t("watch.shorts.next_down"),
                        nav_sz,
                    )
                {
                    action = ShortsUiAction::Step(1);
                }
            }

            if let Some(w) = self.watch.clone() {
                if has_nav {
                    let (div_rect, _) =
                        rail_ui.allocate_exact_size(Vec2::new(rail_w, divider_h), Sense::hover());
                    let c = div_rect.center();
                    rail_ui.painter().line_segment(
                        [pos2(c.x - 10.0, c.y), pos2(c.x + 10.0, c.y)],
                        Stroke::new(1.0, Color32::from_white_alpha(32)),
                    );
                }

                let like_lbl = if w.likes_text.is_empty() {
                    i18n::t("watch.actions.like").to_owned()
                } else {
                    crate::region::localize_yt_count(&w.likes_text)
                };
                let liked = w.is_liked;
                if shorts_rail_button(
                    &mut rail_ui,
                    &like_lbl,
                    if liked {
                        i18n::t("watch.actions.unlike")
                    } else {
                        i18n::t("watch.actions.like")
                    },
                    liked,
                    |painter, c, col| {
                        theme::draw_thumbs_up(painter, c, 18.0, col, liked);
                    },
                ) {
                    let _ = self.backend.tx.send(Request::SetLike {
                        video_id: w.id.clone(),
                        like: !liked,
                    });
                }
                rail_ui.add_space(item_gap);

                let dislike_lbl = w
                    .dislikes_text
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .map(crate::region::localize_yt_count)
                    .unwrap_or_else(|| i18n::t("watch.actions.dislike").to_owned());
                if shorts_rail_button(
                    &mut rail_ui,
                    &dislike_lbl,
                    if w.is_disliked {
                        i18n::t("watch.actions.remove_dislike")
                    } else {
                        i18n::t("watch.actions.dislike")
                    },
                    w.is_disliked,
                    |painter, c, col| {
                        theme::draw_icon_centered(
                            painter,
                            c,
                            icon::THUMBS_DOWN,
                            18.0,
                            col,
                        );
                    },
                ) {
                    let _ = self.backend.tx.send(Request::SetDislike {
                        video_id: w.id.clone(),
                        dislike: !w.is_disliked,
                    });
                }
                rail_ui.add_space(item_gap);

                let c_label = if self.comments.is_empty() {
                    i18n::t("watch.panels.comments").to_owned()
                } else {
                    self.comments.len().to_string()
                };
                if shorts_rail_button(
                    &mut rail_ui,
                    &c_label,
                    i18n::t("watch.shorts.comments_replies"),
                    self.shorts_comments_open,
                    |painter, c, col| {
                        theme::draw_comment_icon(painter, c, 18.0, col);
                    },
                ) {
                    self.shorts_comments_open = !self.shorts_comments_open;
                    if self.shorts_comments_open
                        && self.comments.is_empty()
                        && !self.comments_loading
                    {
                        if let Some(tok) = w.comments_token.clone() {
                            self.comments_loading = true;
                            let _ = self.backend.tx.send(Request::LoadComments {
                                video_id: w.id.clone(),
                                continuation: tok,
                                append: false,
                            });
                        }
                    }
                }
                rail_ui.add_space(item_gap);

                if shorts_rail_button(
                    &mut rail_ui,
                    i18n::t("common.share"),
                    i18n::t("watch.shorts.copy_short_url"),
                    false,
                    |painter, c, col| {
                        theme::draw_share_icon(painter, c, 18.0, col);
                    },
                ) {
                    ctx.copy_text(format!("https://www.youtube.com/shorts/{}", w.id));
                    self.toast(i18n::t("watch.shorts.copied_url_toast"));
                }
                rail_ui.add_space(item_gap);

                if shorts_rail_button(
                    &mut rail_ui,
                    i18n::t("watch.actions.save"),
                    i18n::t("cards.download_mp4"),
                    false,
                    |painter, c, col| {
                        theme::draw_icon_centered(
                            painter,
                            c,
                            icon::DOWNLOAD,
                            18.0,
                            col,
                        );
                    },
                ) {
                    self.open_download_modal(w.id.clone(), w.title.clone(), false, w.duration_secs);
                }
            }

            // Wide mode: right-docked Comments drawer, strictly clipped to drawer_rect so long
            // comment text never expands the outer panel past the viewport right edge.
            if self.shorts_comments_open && side_by_side_comments {
                if let Some(w) = self.watch.clone() {
                    let drawer_h = (body_rect.height() - 12.0).clamp(360.0, 820.0);
                    let drawer_top =
                        body_rect.top() + ((body_rect.height() - drawer_h) * 0.5).max(0.0);
                    let drawer_rect = Rect::from_min_size(
                        pos2(drawer_left, drawer_top),
                        Vec2::new(drawer_w, drawer_h),
                    );
                    let mut dui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(drawer_rect)
                            .layout(Layout::top_down(Align::LEFT)),
                    );
                    dui.set_clip_rect(drawer_rect);
                    Frame::new()
                        .fill(theme::surface())
                        .stroke(Stroke::new(1.0, theme::border()))
                        .corner_radius(14)
                        .inner_margin(Margin::same(12))
                        .show(&mut dui, |ui| {
                            let inner_w = (drawer_w - 26.0).max(160.0);
                            let inner_h = (drawer_h - 26.0).max(200.0);
                            ui.set_min_width(inner_w);
                            ui.set_max_width(inner_w);
                            ui.set_min_height(inner_h);
                            ui.set_max_height(inner_h);
                            ui.vertical(|ui| {
                                ui.set_max_width(inner_w);
                                self.draw_comments_header(ui, &w, true);
                                ui.separator();
                                ui.add_space(4.0);
                                let has_composer =
                                    self.signed_in && self.comment_create_params.is_some();
                                let emoji_open = has_composer
                                    && self.comment_emoji_picker_is_open(ctx, &w.id);
                                let avail_h = ui.available_height();
                                let composer_row_h = 72.0;
                                let picker_chrome_h = 124.0;
                                let picker_scroll_h = if emoji_open {
                                    let max_picker_total =
                                        (avail_h - composer_row_h - 72.0).max(180.0);
                                    (max_picker_total - picker_chrome_h).clamp(56.0, 140.0)
                                } else {
                                    0.0
                                };
                                let composer_total_h = if !has_composer {
                                    0.0
                                } else if emoji_open {
                                    composer_row_h + picker_scroll_h + picker_chrome_h
                                } else {
                                    composer_row_h
                                };
                                let list_h = (avail_h - composer_total_h).max(48.0);
                                ui.allocate_ui_with_layout(
                                    Vec2::new(inner_w, list_h),
                                    Layout::top_down(Align::LEFT),
                                    |ui| {
                                        ScrollArea::vertical()
                                            .id_salt("shorts_comments_drawer")
                                            .auto_shrink([false, false])
                                            .min_scrolled_height(list_h.min(48.0))
                                            .max_height(list_h)
                                            .show(ui, |ui| {
                                                ui.set_max_width((inner_w - 14.0).max(120.0));
                                                self.draw_comments_list(ui, &w);
                                            });
                                    },
                                );
                                if has_composer {
                                    ui.separator();
                                    ui.add_space(4.0);
                                    self.draw_comment_composer_with_picker_pos(
                                        ui,
                                        &w,
                                        true,
                                        picker_scroll_h,
                                    );
                                }
                            });
                        });
                }
            }

            // Portrait / narrow mode: Comments open as a draggable Bottom Sheet overlay.
            if bottom_sheet_open {
                if let Some(w) = self.watch.clone() {
                    let frac_id = egui::Id::unique("shorts_sheet_height_frac");
                    let mut height_frac = ctx
                        .data(|d| d.get_temp::<f32>(frac_id))
                        .unwrap_or(0.62)
                        .clamp(0.22, 0.90);
                    let sheet_w = (body_rect.width() - 16.0).min(520.0).max(240.0);
                    let avail_h = (body_rect.height() - 16.0).max(220.0);
                    let sheet_h = (body_rect.height() * height_frac)
                        .clamp(180.0, avail_h);
                    let sheet_rect = Rect::from_min_size(
                        pos2(
                            body_rect.center().x - sheet_w * 0.5,
                            body_rect.bottom() - sheet_h - 6.0,
                        ),
                        Vec2::new(sheet_w, sheet_h),
                    );
                    egui::Area::new(egui::Id::unique("shorts_comments_bottom_sheet"))
                        .order(egui::Order::Foreground)
                        .fixed_pos(body_rect.min)
                        .show(ctx, |ui| {
                            ui.set_clip_rect(body_rect);
                            ui.painter().rect_filled(
                                body_rect,
                                0.0,
                                Color32::from_black_alpha(135),
                            );
                            // Clicking the dimmed backdrop outside the sheet (or pressing Esc) closes Comments.
                            let top_scrim = Rect::from_min_max(
                                body_rect.min,
                                pos2(body_rect.max.x, sheet_rect.top()),
                            );
                            let scrim_resp = ui.interact(
                                top_scrim,
                                egui::Id::unique("shorts_comments_scrim"),
                                Sense::click(),
                            );
                            let clicked_side_scrim = ui.input(|i| i.pointer.primary_clicked())
                                && ui.rect_contains_pointer(body_rect)
                                && !ui.rect_contains_pointer(sheet_rect);
                            let esc_pressed = ui.input(|i| i.key_pressed(egui::Key::Escape));
                            if scrim_resp.clicked() || clicked_side_scrim || esc_pressed {
                                self.shorts_comments_open = false;
                            }

                            let mut sui = ui.new_child(
                                egui::UiBuilder::new()
                                    .max_rect(sheet_rect)
                                    .layout(Layout::top_down(Align::LEFT)),
                            );
                            sui.set_clip_rect(sheet_rect);
                            Frame::new()
                                .fill(theme::surface())
                                .stroke(Stroke::new(1.0, theme::border()))
                                .corner_radius(egui::CornerRadius {
                                    nw: 16,
                                    ne: 16,
                                    sw: 12,
                                    se: 12,
                                })
                                .inner_margin(Margin::symmetric(12, 8))
                                .show(&mut sui, |ui| {
                                    let inner_w = (sheet_w - 26.0).max(160.0);
                                    let inner_h = (sheet_h - 18.0).max(150.0);
                                    ui.set_min_width(inner_w);
                                    ui.set_max_width(inner_w);
                                    ui.set_min_height(inner_h);
                                    ui.set_max_height(inner_h);
                                    ui.vertical(|ui| {
                                        ui.set_max_width(inner_w);
                                        // Interactive drag handle bar: drag up/down to resize, pull down to close,
                                        // double-click to toggle expanded/medium height.
                                        let (handle_row, handle_resp) = ui.allocate_exact_size(
                                            Vec2::new(inner_w, 18.0),
                                            Sense::click_and_drag(),
                                        );
                                        if handle_resp.hovered() || handle_resp.dragged() {
                                            ctx.set_cursor_icon(CursorIcon::ResizeVertical);
                                        }
                                        if handle_resp.dragged() {
                                            let dy = handle_resp.drag_delta().y;
                                            let bh = body_rect.height().max(300.0);
                                            height_frac =
                                                (height_frac - dy / bh).clamp(0.18, 0.90);
                                            ctx.data_mut(|d| d.insert_temp(frac_id, height_frac));
                                        } else if handle_resp.drag_stopped() {
                                            if height_frac < 0.28 {
                                                self.shorts_comments_open = false;
                                                ctx.data_mut(|d| d.insert_temp(frac_id, 0.62_f32));
                                            }
                                        } else if handle_resp.double_clicked() {
                                            height_frac = if height_frac > 0.75 { 0.62 } else { 0.88 };
                                            ctx.data_mut(|d| d.insert_temp(frac_id, height_frac));
                                        }
                                        let pill = Rect::from_center_size(
                                            handle_row.center(),
                                            Vec2::new(40.0, 4.5),
                                        );
                                        let pill_alpha = if handle_resp.dragged() {
                                            190
                                        } else if handle_resp.hovered() {
                                            145
                                        } else {
                                            85
                                        };
                                        ui.painter().rect_filled(
                                            pill,
                                            2.5,
                                            Color32::from_white_alpha(pill_alpha),
                                        );
                                        let _ = handle_resp
                                            .on_hover_text(i18n::t("watch.shorts.resize_drawer_tip"));
                                        ui.add_space(2.0);
                                        self.draw_comments_header(ui, &w, true);
                                        ui.separator();
                                        ui.add_space(4.0);
                                        let has_composer = self.signed_in
                                            && self.comment_create_params.is_some();
                                        let emoji_open = has_composer
                                            && self.comment_emoji_picker_is_open(ctx, &w.id);
                                        let avail_h = ui.available_height();
                                        let composer_row_h = 72.0;
                                        let picker_chrome_h = 124.0;
                                        let picker_scroll_h = if emoji_open {
                                            let max_picker_total =
                                                (avail_h - composer_row_h - 72.0).max(180.0);
                                            (max_picker_total - picker_chrome_h).clamp(56.0, 140.0)
                                        } else {
                                            0.0
                                        };
                                        let composer_total_h = if !has_composer {
                                            0.0
                                        } else if emoji_open {
                                            composer_row_h + picker_scroll_h + picker_chrome_h
                                        } else {
                                            composer_row_h
                                        };
                                        let list_h = (avail_h - composer_total_h).max(48.0);
                                        ui.allocate_ui_with_layout(
                                            Vec2::new(inner_w, list_h),
                                            Layout::top_down(Align::LEFT),
                                            |ui| {
                                                ScrollArea::vertical()
                                                    .id_salt("shorts_comments_sheet")
                                                    .auto_shrink([false, false])
                                                    .min_scrolled_height(list_h.min(48.0))
                                                    .max_height(list_h)
                                                    .show(ui, |ui| {
                                                        ui.set_max_width((inner_w - 14.0).max(120.0));
                                                        self.draw_comments_list(ui, &w);
                                                    });
                                            },
                                        );
                                        if has_composer {
                                            ui.separator();
                                            ui.add_space(4.0);
                                            self.draw_comment_composer_with_picker_pos(
                                                ui,
                                                &w,
                                                true,
                                                picker_scroll_h,
                                            );
                                        }
                                    });
                                });
                        });
                }
            }

            ui.allocate_space(Vec2::new(body_rect.width(), body_rect.height().max(sh)));
        });

        action
    }
}

fn draw_shorts_transition_card(
    ui: &mut egui::Ui,
    rect: Rect,
    radius: f32,
    out: &crate::ui::ShortsOutgoing,
) {
    ui.painter().rect_filled(rect, radius, Color32::BLACK);
    if !out.thumbnail_url.is_empty() {
        theme::paint_image_cover_rounded(ui, &out.thumbnail_url, rect, radius.round() as u8);
    }
    let scrim_h = 148.0_f32.min(rect.height() * 0.45);
    let scrim = Rect::from_min_max(pos2(rect.left(), rect.bottom() - scrim_h), rect.max);
    paint_vertical_gradient_rounded(
        ui.painter(),
        scrim,
        Color32::TRANSPARENT,
        Color32::from_black_alpha(180),
        radius,
    );
    let text_painter = ui.painter().with_clip_rect(rect.shrink2(vec2(14.0, 8.0)));
    if !out.channel.is_empty() {
        text_painter.text(
            pos2(rect.left() + 14.0, (rect.bottom() - 44.0).max(rect.top() + 16.0)),
            Align2::LEFT_BOTTOM,
            &out.channel,
            theme::medium(12.5),
            Color32::from_white_alpha(210),
        );
    }
    if !out.title.is_empty() {
        text_painter.text(
            pos2(rect.left() + 14.0, (rect.bottom() - 18.0).max(rect.top() + 34.0)),
            Align2::LEFT_BOTTOM,
            &out.title,
            theme::semibold(13.5),
            Color32::WHITE,
        );
    }
    ui.painter().rect_stroke(
        rect,
        radius,
        Stroke::new(1.0, Color32::from_white_alpha(22)),
        egui::StrokeKind::Inside,
    );
}

pub(super) fn draw_shorts_bottom_shimmer(ui: &mut egui::Ui, ctx: &egui::Context, rect: Rect) {
    let t = (ctx.input(|i| i.time) as f32 * 1.8) % 1.0;
    let bar_y = rect.bottom() - 3.0;
    let bar_w = rect.width() * 0.36;
    let x0 = rect.left() - bar_w + (rect.width() + bar_w) * t;
    let bar = Rect::from_min_max(
        pos2(x0.max(rect.left()), bar_y),
        pos2((x0 + bar_w).min(rect.right()), rect.bottom()),
    );
    if bar.width() > 1.0 {
        ui.painter().rect_filled(bar, 1.5, theme::yt_red_or_accent());
    }
}

enum ShortsUiAction {
    None,
    Step(isize),
    ReturnToVideo,
    GridView,
    OpenChannel(String, String),
    SetFeedMode(ShortsFeedMode),
}

fn shorts_rail_button(
    ui: &mut egui::Ui,
    label: &str,
    tooltip: &str,
    active: bool,
    paint_icon: impl FnOnce(&egui::Painter, egui::Pos2, Color32),
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(60.0, 62.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let circle_center = pos2(rect.center().x, rect.top() + 21.0);
    let fill = if active {
        theme::yt_blue().gamma_multiply(0.24)
    } else if resp.hovered() {
        theme::chip_hover()
    } else {
        theme::chip()
    };
    ui.painter().circle_filled(circle_center, 21.0, fill);
    let col = if active { theme::yt_blue() } else { theme::text() };
    paint_icon(ui.painter(), circle_center, col);
    ui.painter().text(
        pos2(rect.center().x, rect.top() + 52.0),
        Align2::CENTER_CENTER,
        label,
        theme::medium(11.0),
        if active { theme::yt_blue() } else { theme::text_dim() },
    );
    resp.on_hover_text(tooltip).clicked()
}


fn shorts_nav_circle_sized(ui: &mut egui::Ui, ico: char, tooltip: &str, size: f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let fill = if resp.hovered() {
        theme::chip_hover()
    } else {
        theme::chip()
    };
    ui.painter().circle(
        rect.center(),
        size * 0.5,
        fill,
        Stroke::new(1.0, Color32::from_white_alpha(if resp.hovered() { 48 } else { 26 })),
    );
    theme::draw_icon_centered(ui.painter(), rect.center(), ico, size * 0.43, theme::text());
    resp.on_hover_text(tooltip).clicked()
}
