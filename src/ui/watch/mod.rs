mod equalizer;
mod panels;
mod pip;
mod player;
mod popovers;
mod shorts;
pub(super) mod tab_ambient;
mod transcript;

pub(in crate::ui) use transcript::clear_transcript_row_cache;

use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, Frame, Layout, Margin, Rect, RichText, ScrollArea,
    Sense, Stroke, Vec2, pos2, vec2,
};

use crate::backend::Request;
use crate::i18n;
use crate::model::{VideoItem, WatchData};
use crate::theme::{self, icon};

use super::cards::draw_members_badge;
use super::{HudIcon, Page, RightTab, YtApp, format_duration};

use panels::{RichTextAction, draw_rich_text};
use pip::draw_pip_dock_placeholder;

#[derive(Clone, Copy, Default)]
struct TabBarScrollState {
    joined_corner: Option<egui::Pos2>,
    scroll_x: f32,
    scroll_target: f32,
    last_content_w: f32,
    last_active_tab: Option<usize>,
    last_total_tabs: usize,
    scroll_to_active: bool,
    reorder_tab: Option<usize>,
    reorder_press_x: f32,
    reorder_grab_offset_x: f32,
    reorder_active: bool,
    reorder_moved: bool,
    panning: bool,
    prev_bar_span: (f32, f32),
    prev_pill_spans: [(f32, f32); 8],
}

struct DraggedTabGhost {
    label: std::sync::Arc<egui::Galley>,
    bg_icons: Option<(char, char, bool)>,
    show_close: bool,
    rect: Rect,
}

pub(super) const JOINED_TAB_GAP: i8 = 2;
const JOINED_ROW_H: f32 = 36.0;
const TAB_BAR_BTN_SIZE: f32 = 28.0;

// Size against the full strip so overflow arrows cannot change the tab widths.
fn player_tab_width(available: f32, count: usize, spacing: f32) -> f32 {
    ((available + spacing) / count.max(1) as f32 - spacing).clamp(158.0, 264.0)
}

/// Computes whether overflow arrows should appear and the maximum viewport width for the tab strip.
/// Compares `last_content_w` against the width without arrows so toggling arrows never oscillates.
fn compute_tab_bar_scroll_layout(
    total_avail_w: f32,
    plus_reserve: f32,
    last_content_w: f32,
    arrow_btn_w: f32,
    spacing: f32,
) -> (bool, f32) {
    let no_arrows_w = (total_avail_w - plus_reserve).max(80.0);
    let show_arrows = last_content_w > no_arrows_w + 1.0;
    let arrows_reserve = if show_arrows {
        arrow_btn_w * 2.0 + spacing * 2.0
    } else {
        0.0
    };
    let scroll_max_w = (no_arrows_w - arrows_reserve).max(80.0);
    (show_arrows, scroll_max_w)
}

/// Adjusts a horizontal scroll target so `[item_left, item_right]` stays within the visible viewport.
fn scroll_target_to_reveal_span(
    cur_target: f32,
    viewport_w: f32,
    max_scroll: f32,
    item_left: f32,
    item_right: f32,
    pad: f32,
) -> f32 {
    if max_scroll <= 0.0 || viewport_w <= 0.0 {
        return 0.0;
    }
    let mut next = cur_target.clamp(0.0, max_scroll);
    if item_left < next + pad {
        next = (item_left - pad).max(0.0);
    } else if item_right > next + viewport_w - pad {
        next = (item_right - viewport_w + pad).clamp(0.0, max_scroll);
    }
    next
}

/// Returns the adjacent visual tab index to swap `drag_idx` with when `pointer_x` crosses a
/// neighbor pill's midpoint, keeping asymmetric-width swaps free of jitter.
fn compute_tab_reorder_target(
    drag_idx: usize,
    pointer_x: f32,
    pill_rects: &[(usize, Rect)],
) -> Option<usize> {
    if drag_idx > 0 {
        if let Some((_, prev_rect)) = pill_rects.iter().find(|(idx, _)| *idx == drag_idx - 1) {
            if pointer_x < prev_rect.center().x {
                return Some(drag_idx - 1);
            }
        }
    }
    if let Some((_, next_rect)) = pill_rects.iter().find(|(idx, _)| *idx == drag_idx + 1) {
        if pointer_x > next_rect.center().x {
            return Some(drag_idx + 1);
        }
    }
    None
}

/// Paints a smooth two-segment alpha feather on clipped edges of the scrolling tab strip so
/// partially scrolled tabs dissolve softly instead of showing a sharp vertical cut.
fn paint_tab_bar_edge_fade(
    painter: &egui::Painter,
    rect: Rect,
    fade_left: bool,
    fade_right: bool,
) {
    let base = if theme::is_translucent() {
        theme::chrome_bg()
    } else {
        theme::bg()
    };
    let max_alpha = if theme::is_translucent() { 225 } else { 250 };
    let mid_alpha = if theme::is_translucent() { 115 } else { 145 };
    let fade_w = 28.0_f32.min(rect.width() * 0.25);
    if fade_w < 4.0 {
        return;
    }
    let paint_strip = |strip: Rect, left_to_right: bool| {
        let solid = Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), max_alpha);
        let mid = Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), mid_alpha);
        let clear = Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), 0);
        let (c0, c1, c2) = if left_to_right {
            (solid, mid, clear)
        } else {
            (clear, mid, solid)
        };
        let mid_x = if left_to_right {
            strip.min.x + strip.width() * 0.42
        } else {
            strip.max.x - strip.width() * 0.42
        };
        let mut mesh = egui::Mesh::default();
        let v = |x: f32, y: f32, color: Color32| egui::epaint::Vertex {
            pos: pos2(x, y),
            uv: egui::epaint::WHITE_UV,
            color,
        };
        mesh.vertices.extend_from_slice(&[
            v(strip.min.x, strip.min.y, c0),
            v(strip.min.x, strip.max.y, c0),
            v(mid_x, strip.min.y, c1),
            v(mid_x, strip.max.y, c1),
            v(strip.max.x, strip.min.y, c2),
            v(strip.max.x, strip.max.y, c2),
        ]);
        mesh.indices
            .extend_from_slice(&[0, 1, 2, 2, 1, 3, 2, 3, 4, 4, 3, 5]);
        painter.add(egui::Shape::mesh(mesh));
    };
    if fade_left {
        paint_strip(
            Rect::from_min_max(rect.min, pos2(rect.min.x + fade_w, rect.max.y)),
            true,
        );
    }
    if fade_right {
        paint_strip(
            Rect::from_min_max(pos2(rect.max.x - fade_w, rect.min.y), rect.max),
            false,
        );
    }
}

fn tab_bar_scroll_button(ui: &mut egui::Ui, ico: char, enabled: bool, tooltip: &str) -> bool {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(TAB_BAR_BTN_SIZE), sense);
    let hovered = enabled && resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let fill = if hovered {
        theme::chip_hover()
    } else {
        theme::surface()
    };
    let stroke_col = if hovered {
        theme::hover_overlay(45)
    } else {
        theme::border()
    };
    let ico_col = if enabled {
        theme::text()
    } else {
        theme::text_dim().gamma_multiply(0.38)
    };
    ui.painter().circle(
        rect.center(),
        TAB_BAR_BTN_SIZE * 0.5 - 0.5,
        fill,
        Stroke::new(1.0, stroke_col),
    );
    theme::draw_icon_centered(ui.painter(), rect.center(), ico, 13.0, ico_col);
    if enabled {
        resp.on_hover_text(tooltip).clicked()
    } else {
        false
    }
}

impl YtApp {
    pub(super) fn draw_watch_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.fullscreen {
            let avail = ui.available_size();
            if self.fullscreen_live_chat_open && self.has_live_chat() {
                if let Some((video_w, splitter_w, chat_w)) =
                    fullscreen_live_chat_layout(avail.x, self.watch_right_panel_w)
                {
                    let max_chat_w = (avail.x - 420.0 - splitter_w).clamp(280.0, 560.0);
                    let saved_spacing = ui.spacing().item_spacing;
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                        ui.allocate_ui_with_layout(
                            Vec2::new(video_w, avail.y),
                            Layout::top_down(Align::LEFT),
                            |ui| {
                                ui.spacing_mut().item_spacing = saved_spacing;
                                crate::diag::set_ui_subphase(
                                    crate::diag::UiSubPhase::WatchVideoSurface,
                                );
                                self.draw_video_surface(
                                    ui,
                                    ctx,
                                    Vec2::new(video_w, avail.y),
                                    true,
                                    false,
                                );
                            },
                        );
                        let (sp_rect, sp_resp) = ui.allocate_exact_size(
                            Vec2::new(splitter_w, avail.y),
                            Sense::click_and_drag(),
                        );
                        ui.painter()
                            .rect_filled(sp_rect, 0.0, Color32::from_rgb(10, 10, 12));
                        ui.painter().line_segment(
                            [
                                pos2(sp_rect.right() - 0.5, sp_rect.top()),
                                pos2(sp_rect.right() - 0.5, sp_rect.bottom()),
                            ],
                            Stroke::new(1.0, theme::border()),
                        );
                        let sp_hot = sp_resp.hovered() || sp_resp.dragged();
                        if sp_hot {
                            ctx.set_cursor_icon(CursorIcon::ResizeHorizontal);
                        }
                        let sp_t = ctx.animate_bool_with_time(
                            egui::Id::unique("fullscreen_chat_splitter_anim"),
                            sp_hot,
                            0.12,
                        );
                        if sp_t > 0.01 {
                            let pill_h = 56.0_f32.min(avail.y * 0.4);
                            let handle = Rect::from_center_size(sp_rect.center(), vec2(3.0, pill_h));
                            ui.painter().rect_filled(
                                handle,
                                1.5,
                                Color32::from_white_alpha((125.0 * sp_t).round() as u8),
                            );
                        }
                        if sp_resp.dragged() {
                            let next_w =
                                (chat_w - sp_resp.drag_delta().x).clamp(280.0, max_chat_w);
                            self.watch_right_panel_w = Some(next_w);
                        } else if sp_resp.double_clicked() {
                            self.watch_right_panel_w = None;
                        }
                        let _ = sp_resp.on_hover_text(i18n::t("watch.resize_panel_tip"));
                        ui.allocate_ui_with_layout(
                            Vec2::new(chat_w, avail.y),
                            Layout::top_down(Align::LEFT),
                            |ui| {
                                ui.spacing_mut().item_spacing = saved_spacing;
                                self.draw_live_chat_panel(ui, ctx, true, true);
                            },
                        );
                    });
                    return;
                }
            }
            crate::diag::set_ui_subphase(crate::diag::UiSubPhase::WatchVideoSurface);
            self.draw_video_surface(ui, ctx, avail, true, false);
            return;
        }

        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::WatchTabBar);

        self.draw_player_tab_bar(ui, true);
        let wide = ui.available_width() >= 920.0 && !self.theater_mode;
        if wide {
            let total_w = ui.available_width();
            let splitter_w = 10.0_f32;
            let default_right_w = (total_w * 0.29).clamp(310.0, 410.0);
            let max_right_w = (total_w - 460.0 - splitter_w).clamp(300.0, 560.0);
            let right_w = self
                .watch_right_panel_w
                .unwrap_or(default_right_w)
                .clamp(290.0, max_right_w);
            let left_w = (total_w - right_w - splitter_w).max(460.0);
            let avail_h = ui.available_height();
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.allocate_ui_with_layout(
                    Vec2::new(left_w, avail_h),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let auto_left =
                            super::cards::begin_middle_autoscroll(ctx, "watch_left_scroll");
                        let mut sa = auto_left.apply_to(
                            ScrollArea::vertical()
                                .id_salt("watch_left_scroll")
                                .wheel_scroll_multiplier(Vec2::new(1.0, 2.2))
                                .scroll_bar_visibility(
                                    egui::scroll_area::ScrollBarVisibility::AlwaysHidden,
                                ),
                        );
                        if self.scroll_watch_to_top {
                            sa = sa.vertical_scroll_offset(0.0);
                            self.scroll_watch_to_top = false;
                            self.watch_scrolled_into_pip = false;
                        }
                        let content_w = (left_w - 4.0).max(420.0);
                        let mut last_video_h = 360.0_f32;
                        let scroll_out = sa.show(ui, |ui| {
                            ui.set_max_width(content_w);
                            let video_h =
                                (content_w * 9.0 / 16.0).min(ctx.content_rect().height() * 0.74);
                            last_video_h = video_h;
                            if self.watch_scrolled_into_pip && self.watch.is_some() {
                                if draw_pip_dock_placeholder(ui, Vec2::new(content_w, video_h), 12.0) {
                                    self.watch_scrolled_into_pip = false;
                                    self.scroll_watch_to_top = true;
                                }
                            } else {
                                crate::diag::set_ui_subphase(
                                    crate::diag::UiSubPhase::WatchVideoSurface,
                                );
                                self.draw_video_surface(
                                    ui,
                                    ctx,
                                    Vec2::new(content_w, video_h),
                                    false,
                                    false,
                                );
                            }
                            ui.add_space(12.0);
                            crate::diag::set_ui_subphase(crate::diag::UiSubPhase::WatchMetadata);
                            self.draw_watch_metadata(ui);
                        });
                        auto_left.finish(ctx, &scroll_out);
                        let sy = scroll_out.state.clamped_offset().y;
                        let max_scroll =
                            (scroll_out.content_size.y - scroll_out.inner_rect.height()).max(0.0);
                        let enter_sy = (last_video_h * 0.65).max(160.0);
                        let exit_sy = (last_video_h * 0.40).max(80.0);
                        if !self.watch_scrolled_into_pip
                            && self.watch.is_some()
                            && max_scroll > (last_video_h * 0.55).max(140.0)
                            && sy > enter_sy
                        {
                            self.watch_scrolled_into_pip = true;
                        } else if self.watch_scrolled_into_pip && sy <= exit_sy {
                            self.watch_scrolled_into_pip = false;
                        }
                    },
                );
                // Interactive vertical drag splitter to resize Live Chat / Up Next panel smoothly
                let (sp_rect, sp_resp) =
                    ui.allocate_exact_size(Vec2::new(splitter_w, avail_h), Sense::click_and_drag());
                let sp_hot = sp_resp.hovered() || sp_resp.dragged();
                if sp_hot {
                    ctx.set_cursor_icon(CursorIcon::ResizeHorizontal);
                }
                let sp_t = ctx.animate_bool_with_time(
                    egui::Id::unique("watch_right_splitter_anim"),
                    sp_hot,
                    0.12,
                );
                if sp_t > 0.01 {
                    let pill_h = 56.0_f32.min(avail_h * 0.4);
                    let handle = Rect::from_center_size(sp_rect.center(), vec2(3.0, pill_h));
                    ui.painter().rect_filled(
                        handle,
                        1.5,
                        Color32::from_white_alpha((110.0 * sp_t).round() as u8),
                    );
                }
                if sp_resp.dragged() {
                    let next_w = (right_w - sp_resp.drag_delta().x).clamp(290.0, max_right_w);
                    self.watch_right_panel_w = Some(next_w);
                } else if sp_resp.double_clicked() {
                    self.watch_right_panel_w = None;
                }
                let _ = sp_resp.on_hover_text(i18n::t("watch.resize_panel_tip"));
                ui.allocate_ui_with_layout(
                    Vec2::new(right_w, avail_h),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        self.draw_related_panel(ui, ctx, true);
                    },
                );
            });
        } else {
            let auto_theater = super::cards::begin_middle_autoscroll(ctx, "watch_theater_scroll");
            let mut sa = auto_theater.apply_to(
                ScrollArea::vertical()
                    .id_salt("watch_theater_scroll")
                    .wheel_scroll_multiplier(Vec2::new(1.0, 2.2))
                    .auto_shrink([false, false]),
            );
            if self.scroll_watch_to_top {
                sa = sa.vertical_scroll_offset(0.0);
                self.scroll_watch_to_top = false;
                self.watch_scrolled_into_pip = false;
            }
            let mut last_video_h = 360.0_f32;
            let scroll_out = sa.show(ui, |ui| {
                let content_w = (ui.available_width() - 16.0).max(320.0);
                ui.set_max_width(content_w);
                let video_h = if self.theater_mode {
                    (ctx.content_rect().height() * 0.76).max(340.0)
                } else {
                    (content_w * 9.0 / 16.0).min(580.0)
                };
                last_video_h = video_h;
                if self.watch_scrolled_into_pip && self.watch.is_some() {
                    let dock_radius = if self.theater_mode { 0.0 } else { 12.0 };
                    if draw_pip_dock_placeholder(ui, Vec2::new(content_w, video_h), dock_radius) {
                        self.watch_scrolled_into_pip = false;
                        self.scroll_watch_to_top = true;
                    }
                } else {
                    crate::diag::set_ui_subphase(crate::diag::UiSubPhase::WatchVideoSurface);
                    self.draw_video_surface(ui, ctx, Vec2::new(content_w, video_h), false, false);
                }
                ui.add_space(12.0);
                if content_w >= 620.0 {
                    let roomy = content_w >= 860.0;
                    let gap = if roomy { 18.0_f32 } else { 14.0_f32 };
                    let min_left_w = if roomy { 460.0 } else { 340.0 };
                    let min_right_w = if roomy { 300.0 } else { 250.0 };
                    let default_right_w = if roomy {
                        (content_w * 0.30).clamp(320.0, 410.0)
                    } else {
                        (content_w * 0.36).clamp(250.0, 310.0)
                    };
                    let max_right_w = (content_w - min_left_w - gap).clamp(min_right_w, 520.0);
                    let right_w = self
                        .watch_right_panel_w
                        .unwrap_or(default_right_w)
                        .clamp(min_right_w, max_right_w);
                    let left_w = (content_w - right_w - gap).max(min_left_w);
                    let right_h = if self.right_tab == RightTab::UpNext {
                        0.0
                    } else {
                        (ctx.content_rect().height() - 120.0).clamp(420.0, 860.0)
                    };
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        ui.allocate_ui_with_layout(
                            Vec2::new(left_w, 0.0),
                            Layout::top_down(Align::LEFT),
                            |ui| {
                                ui.set_min_width(left_w);
                                ui.set_max_width(left_w);
                                crate::diag::set_ui_subphase(
                                    crate::diag::UiSubPhase::WatchMetadata,
                                );
                                self.draw_watch_metadata(ui);
                            },
                        );
                        ui.allocate_ui_with_layout(
                            Vec2::new(right_w, right_h),
                            Layout::top_down(Align::LEFT),
                            |ui| {
                                ui.set_min_width(right_w);
                                ui.set_max_width(right_w);
                                self.draw_related_panel(ui, ctx, false);
                            },
                        );
                    });
                } else {
                    crate::diag::set_ui_subphase(crate::diag::UiSubPhase::WatchMetadata);
                    self.draw_watch_metadata(ui);
                    ui.add_space(16.0);
                    self.draw_related_panel(ui, ctx, false);
                }
            });
            auto_theater.finish(ctx, &scroll_out);
            let sy = scroll_out.state.clamped_offset().y;
            let max_scroll =
                (scroll_out.content_size.y - scroll_out.inner_rect.height()).max(0.0);
            let enter_sy = (last_video_h * 0.65).max(160.0);
            let exit_sy = (last_video_h * 0.40).max(80.0);
            if !self.watch_scrolled_into_pip
                && self.watch.is_some()
                && max_scroll > (last_video_h * 0.55).max(140.0)
                && sy > enter_sy
            {
                self.watch_scrolled_into_pip = true;
            } else if self.watch_scrolled_into_pip && sy <= exit_sy {
                self.watch_scrolled_into_pip = false;
            }
        }
    }

    pub(super) fn draw_player_tab_bar(&mut self, ui: &mut egui::Ui, connected: bool) {
        let has_active = self.watch.is_some() || self.watch_loading;
        let has_bg = !self.bg_player_tabs.is_empty();
        if !has_active && !has_bg {
            return;
        }
        let total_tabs = self.total_player_tabs();
        let outer_clip = ui.clip_rect();
        // A notice may be laid out between the header and tabs. Never cover it.
        let join_header = !connected && self.join_home_tab()
            && (ui.cursor().top() - outer_clip.top()).abs() <= 6.0;
        let aligned = self.tab_glow.enabled && (connected || join_header);
        let row_h = if aligned { JOINED_ROW_H } else { 32.0 };
        let row_top = ui.cursor().top();
        // Share the transition across both pages. Only the backdrop fades, never
        // the text, hit targets or the player itself.
        let home_alpha = if aligned {
            let t = ui.ctx().animate_bool_with_time(
                egui::Id::unique("joined_home_backdrop"), !connected, 0.16,
            );
            t * t * (3.0 - 2.0 * t)
        } else if connected { 0.0 } else { 1.0 };
        let player_left = ui.cursor().left();
        let tab_effect = self.tab_effect;
        let tab_video = if connected && tab_effect != crate::mpv::TabEffect::Off && !self.audio_only_mode
            && self.watch.is_some() && !self.watch_loading && !self.watch_scrolled_into_pip
        {
            self.mpv.as_ref().filter(|mpv| mpv.has_fresh_frame()).map(|mpv| mpv.render_handle())
        } else {
            None
        };
        let mut switch_to_tab: Option<usize> = None;
        let mut toggle_bg = None;
        let mut add_new_tab = false;
        let mut close_idx: Option<usize> = None;

        let state_id = egui::Id::unique("player_tabs_scroll_state");
        let mut state: TabBarScrollState = ui
            .ctx()
            .data_mut(|d| d.get_temp::<TabBarScrollState>(state_id))
            .unwrap_or_default();

        if state.last_active_tab != Some(self.active_player_tab)
            || state.last_total_tabs != total_tabs
        {
            state.last_active_tab = Some(self.active_player_tab);
            state.last_total_tabs = total_tabs;
            state.scroll_to_active = true;
        }

        // Smoothly ease horizontal offset toward target when not actively dragging or panning.
        let diff = state.scroll_target - state.scroll_x;
        if diff.abs() > 0.5 && !state.reorder_active && !state.panning {
            let dt = ui.input(|i| i.stable_dt).clamp(0.001, 0.05);
            let alpha = 1.0 - (-16.0 * dt).exp();
            state.scroll_x += diff * alpha;
            ui.ctx().request_repaint();
        } else if !state.reorder_active && !state.panning {
            state.scroll_x = state.scroll_target;
        }

        let (
            primary_down,
            primary_pressed,
            secondary_clicked,
            middle_down,
            middle_pressed,
            pointer_pos,
            delta_x,
            wheel_x,
            wheel_y,
        ) = ui.ctx().input(|i| {
            (
                i.pointer.primary_down(),
                i.pointer.primary_pressed(),
                i.pointer.secondary_clicked(),
                i.pointer.button_down(egui::PointerButton::Middle),
                i.pointer.button_pressed(egui::PointerButton::Middle),
                i.pointer.interact_pos(),
                i.pointer.delta().x,
                i.smooth_scroll_delta.x,
                i.smooth_scroll_delta.y,
            )
        });

        let drag_blocked_click = state.reorder_active;
        let show_plus = total_tabs < YtApp::MAX_PLAYER_TABS && (has_active || has_bg);
        let plus_w = TAB_BAR_BTN_SIZE;
        let spacing = 6.0_f32;
        let plus_reserve = if show_plus { plus_w + spacing } else { 0.0 };
        let total_avail_w = ui.available_width();
        let (show_arrows, scroll_max_w) = compute_tab_bar_scroll_layout(
            total_avail_w,
            plus_reserve,
            state.last_content_w,
            TAB_BAR_BTN_SIZE,
            spacing,
        );
        let tab_w = player_tab_width(total_avail_w - plus_reserve, total_tabs, spacing);
        let mut active_span: Option<(f32, f32)> = None;
        let mut pill_rects: Vec<(usize, Rect)> = Vec::with_capacity(total_tabs);
        let mut dragged_ghost: Option<DraggedTabGhost> = None;
        let mut move_tab_op: Option<(usize, usize)> = None;
        let mut flush_reorder_save = false;

        let row = ui.allocate_ui_with_layout(
            Vec2::new(total_avail_w, row_h),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = spacing;

                let left_clicked = if show_arrows {
                    tab_bar_scroll_button(
                        ui,
                        icon::CHEVRON_LEFT,
                        state.scroll_target > 0.5,
                        i18n::t("pages.home.scroll_left"),
                    )
                } else {
                    false
                };

                let mut render_scroll_strip = |ui: &mut egui::Ui,
                                           pill_rects: &mut Vec<(usize, Rect)>,
                                           dragged_ghost: &mut Option<DraggedTabGhost>,
                                           active_span: &mut Option<(f32, f32)>,
                                           switch_to_tab: &mut Option<usize>,
                                           close_idx: &mut Option<usize>,
                                           state: &mut TabBarScrollState| {
                    ScrollArea::horizontal()
                        .id_salt("player_tabs_scroll")
                        .max_width(scroll_max_w)
                        .auto_shrink([!show_arrows, true])
                        .horizontal_scroll_offset(state.scroll_x)
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                        .show(ui, |ui| {
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                ui.set_min_height(row_h);
                                ui.spacing_mut().item_spacing.x = spacing;
                                    let row_origin_x = ui.cursor().left();
                                    let strip_clip = ui.clip_rect();
                                    for tab_idx in 0..total_tabs {
                                        let is_active = self.active_player_tab == tab_idx;
                                        let is_dragged = state.reorder_active
                                            && state.reorder_tab == Some(tab_idx);
                                        let bg_idx = self.bg_slot_index_for_tab(tab_idx);
                                        let tab_title: String = if is_active {
                                            self.watch
                                                .as_ref()
                                                .map(|w| {
                                                    self.dearrow_effective_title(&w.id, &w.title)
                                                        .0
                                                        .to_owned()
                                                })
                                                .unwrap_or_else(|| {
                                                    if self.watch_loading {
                                                        i18n::t("common.loading").to_owned()
                                                    } else {
                                                        i18n::t("watch.tabs.empty_tab").to_owned()
                                                    }
                                                })
                                        } else if let Some(b) =
                                            bg_idx.and_then(|i| self.bg_player_tabs.get(i))
                                        {
                                            b.watch
                                                .as_ref()
                                                .map(|w| {
                                                    self.dearrow_effective_title(&w.id, &w.title)
                                                        .0
                                                        .to_owned()
                                                })
                                                .unwrap_or_else(|| {
                                                    if b.watch_loading {
                                                        i18n::t("common.loading").to_owned()
                                                    } else {
                                                        i18n::t("watch.tabs.empty_tab").to_owned()
                                                    }
                                                })
                                        } else {
                                            continue;
                                        };
                                        let has_media = bg_idx
                                            .and_then(|i| self.bg_player_tabs.get(i))
                                            .is_some_and(|bg| bg.watch.is_some());
                                        let controls = usize::from(total_tabs > 1) + 2 * usize::from(has_media);
                                        let title_w = tab_w - 20.0 - controls as f32 * 24.0;
                                        let mut job = egui::text::LayoutJob::simple_singleline(
                                            tab_title.clone(),
                                            if is_active { theme::semibold(12.0) } else { theme::medium(12.0) },
                                            if is_active { theme::text() } else { theme::text_dim() },
                                        );
                                        job.wrap = egui::text::TextWrapping::truncate_at_width(title_w - 8.0);
                                        let label_text = ui.painter().layout_job(job);
                                        let radius = if is_active && connected {
                                            CornerRadius { nw: 10, ne: 10, sw: 0, se: 0 }
                                        } else {
                                            CornerRadius::same(8)
                                        };

                                        let mut action_btn_rects: [Option<Rect>; 3] = [None; 3];
                                        let mut ghost_bg_icons: Option<(char, char, bool)> = None;
                                        let ghost_label = label_text.clone();
                                        let backdrop = (is_active && !is_dragged && (connected || home_alpha < 1.0))
                                            .then(|| ui.painter().add(egui::Shape::Noop));
                                        let top_light = (connected && is_active && !is_dragged && home_alpha < 1.0
                                            && tab_ambient::player_enabled(self.tab_glow))
                                            .then(|| ui.painter().add(egui::Shape::Noop));
                                        let ambient = (home_alpha > 0.0 && !is_dragged && tab_ambient::enabled(self.tab_glow, is_active))
                                            .then(|| ui.painter().add(egui::Shape::Noop));
                                        let pill = ui.scope(|ui| {
                                            if is_dragged {
                                                // Reserve exact layout space while the real tab floats above.
                                                ui.set_opacity(0.0);
                                            } else if show_arrows
                                                && tab_idx < 8
                                                && state.prev_bar_span.1 > state.prev_bar_span.0
                                            {
                                                let (p_min_x, p_max_x) =
                                                    state.prev_pill_spans[tab_idx];
                                                let pill_w = p_max_x - p_min_x;
                                                if pill_w > 1.0 {
                                                    let (bar_min_x, bar_max_x) =
                                                        state.prev_bar_span;
                                                    let vis_w = (p_max_x.min(bar_max_x)
                                                        - p_min_x.max(bar_min_x))
                                                    .max(0.0);
                                                    if vis_w < pill_w - 0.5 {
                                                        let t = (vis_w / pill_w).clamp(0.0, 1.0);
                                                        let alpha = t * t * (3.0 - 2.0 * t);
                                                        ui.set_opacity(alpha);
                                                    }
                                                }
                                            }
                                            Frame::new()
                                                .fill(if is_active && !connected && ambient.is_none() && backdrop.is_none() { theme::chip_hover() } else { Color32::TRANSPARENT })
                                                .corner_radius(radius)
                                                .inner_margin(Margin::symmetric(10, 4))
                                                .show(ui, |ui| {
                                                    ui.horizontal(|ui| {
                                                        ui.spacing_mut().item_spacing.x = 6.0;
                                                        ui.spacing_mut().interact_size = vec2(18.0, 22.0);
                                                        ui.spacing_mut().button_padding = vec2(2.0, 1.0);
                                                        let btn = ui
                                                            .add_sized(
                                                                vec2(title_w, 22.0),
                                                                egui::Button::new(label_text).frame(false),
                                                            )
                                                            .on_hover_text(if total_tabs > 1 {
                                                                i18n::tf(
                                                                    "watch.tabs.close_tip_mid",
                                                                    &[("title", &tab_title)],
                                                                )
                                                            } else {
                                                                tab_title
                                                            });
                                                        if btn.hovered()
                                                            && !state.reorder_active
                                                            && !state.panning
                                                        {
                                                            ui.ctx().set_cursor_icon(
                                                                CursorIcon::PointingHand,
                                                            );
                                                        }
                                                        if btn.clicked()
                                                            && (!is_active
                                                                || self.page == Page::Shorts)
                                                            && !drag_blocked_click
                                                        {
                                                            *switch_to_tab = Some(tab_idx);
                                                        }
                                                        if let Some(bi) = bg_idx {
                                                            if let Some(bg) =
                                                                self.bg_player_tabs.get_mut(bi)
                                                            {
                                                                if bg.watch.is_some() {
                                                                    let p_ico =
                                                                        if bg.playback.paused {
                                                                            icon::PLAY
                                                                        } else {
                                                                            icon::PAUSE
                                                                        };
                                                                    let (p_rect, p_resp) = ui
                                                                        .allocate_exact_size(
                                                                            Vec2::splat(16.0),
                                                                            Sense::click(),
                                                                        );
                                                                    let p_resp = p_resp
                                                                        .on_hover_cursor(
                                                                            CursorIcon::PointingHand,
                                                                        )
                                                                        .on_hover_text(i18n::t(
                                                                            "watch.tabs.play_pause_bg",
                                                                        ));
                                                                    theme::draw_icon_centered(
                                                                        ui.painter(),
                                                                        p_rect.center(),
                                                                        p_ico,
                                                                        12.0,
                                                                        theme::text(),
                                                                    );
                                                                    action_btn_rects[0] =
                                                                        Some(p_resp.rect);
                                                                    if p_resp.clicked()
                                                                        && !drag_blocked_click
                                                                    {
                                                                        toggle_bg = Some(bi);
                                                                    }
                                                                    let m_ico = if bg.muted {
                                                                        icon::VOLUME_X
                                                                    } else {
                                                                        icon::VOLUME_2
                                                                    };
                                                                    ghost_bg_icons = Some((
                                                                        p_ico, m_ico, bg.muted,
                                                                    ));
                                                                    let m_resp = ui
                                                                        .add(
                                                                            egui::Button::new(
                                                                                RichText::new(
                                                                                    m_ico
                                                                                        .to_string(),
                                                                                )
                                                                                .font(
                                                                                    theme::icon_font(
                                                                                        12.0,
                                                                                    ),
                                                                                )
                                                                                .color(if bg.muted {
                                                                                    theme::YT_RED
                                                                                } else {
                                                                                    theme::text_dim()
                                                                                }),
                                                                            )
                                                                            .fill(
                                                                                Color32::TRANSPARENT,
                                                                            )
                                                                            .frame(false),
                                                                        )
                                                                        .on_hover_text(i18n::t(
                                                                            "watch.tabs.mute_bg",
                                                                        ));
                                                                    action_btn_rects[1] =
                                                                        Some(m_resp.rect);
                                                                    if m_resp.clicked()
                                                                        && !drag_blocked_click
                                                                    {
                                                                        bg.muted = !bg.muted;
                                                                        if let Some(m) = &bg.mpv {
                                                                            m.set_mute(bg.muted);
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                        if total_tabs > 1 {
                                                            let x_resp = ui
                                                                .add(
                                                                    egui::Button::new(
                                                                        RichText::new(
                                                                            icon::X.to_string(),
                                                                        )
                                                                        .font(theme::icon_font(
                                                                            11.0,
                                                                        ))
                                                                        .color(theme::text_dim()),
                                                                    )
                                                                    .fill(Color32::TRANSPARENT)
                                                                    .frame(false),
                                                                )
                                                                .on_hover_text(i18n::t(
                                                                    "watch.tabs.close_tab",
                                                                ));
                                                            action_btn_rects[2] = Some(x_resp.rect);
                                                            if x_resp.clicked()
                                                                && !drag_blocked_click
                                                            {
                                                                *close_idx = Some(tab_idx);
                                                            }
                                                        }
                                                    });
                                                })
                                        });
                                        let mut p_rect = pill.response.rect;
                                        if aligned && !is_dragged {
                                            p_rect.min.y = row_top;
                                            p_rect.max.y = row_top + row_h;
                                        }
                                        if let Some(idx) = backdrop {
                                            let mut bounds = p_rect;
                                            if !aligned {
                                                bounds.max.y = p_rect.center().y + row_h * 0.5;
                                            }
                                            let base = egui::Shape::rect_filled(bounds, radius, theme::chip_hover());
                                            let shape = if let Some(handle) = &tab_video {
                                                let image = handle.tab_background(
                                                    bounds, player_left, theme::is_dark(), tab_effect,
                                                );
                                                egui::Shape::Vec(vec![base, egui::Shape::Callback(image)])
                                            } else {
                                                base
                                            };
                                            let mut painter = ui.painter().clone();
                                            if !connected {
                                                painter.multiply_opacity(1.0 - home_alpha);
                                            }
                                            painter.set(idx, shape);
                                        } else if !is_active && tab_idx > 0 && tab_idx - 1 != self.active_player_tab {
                                            let x = p_rect.left() - spacing / 2.0;
                                            ui.painter().vline(x, p_rect.center().y - 8.0..=p_rect.center().y + 8.0,
                                                Stroke::new(1.0, theme::border()));
                                        }
                                        if let (Some(idx), Some(watch)) = (top_light, self.watch.as_ref()) {
                                            let mut painter = ui.painter().clone();
                                            let mut clip = outer_clip;
                                            clip.min.x = clip.min.x.max(strip_clip.min.x);
                                            clip.max.x = clip.max.x.min(strip_clip.max.x);
                                            painter.set_clip_rect(clip);
                                            painter.multiply_opacity(1.0 - home_alpha);
                                            painter.set(idx, tab_ambient::player_light(
                                                ui.ctx(), p_rect, tab_idx, &watch.id, self.mpv.as_ref(),
                                                !self.playback.paused && !self.watch_loading, self.tab_glow,
                                            ));
                                        }
                                        if let Some(idx) = ambient {
                                            let media = if is_active {
                                                self.watch.as_ref().map(|w| (&w.id, self.mpv.as_ref(), !self.playback.paused))
                                            } else {
                                                bg_idx.and_then(|i| self.bg_player_tabs.get(i)).and_then(|bg| {
                                                    bg.watch.as_ref().map(|w| (&w.id, bg.mpv.as_ref(), !bg.playback.paused))
                                                })
                                            };
                                            if ui.is_rect_visible(p_rect) {
                                                let mut painter = ui.painter().clone();
                                                let mut clip = outer_clip;
                                                if show_arrows {
                                                    clip.min.x = strip_clip.min.x;
                                                    clip.max.x = strip_clip.max.x;
                                                }
                                                painter.set_clip_rect(clip);
                                                painter.multiply_opacity(home_alpha);
                                                let mut p_rect = p_rect;
                                                if aligned && is_active {
                                                    p_rect.min.y = if join_header { outer_clip.top() } else { row_top };
                                                }
                                                let shape = match media {
                                                    Some((id, player, playing)) => tab_ambient::paint(
                                                        ui.ctx(), p_rect, tab_idx, id, player, playing, is_active, self.tab_glow, aligned,
                                                    ),
                                                    None => tab_ambient::surface(
                                                        p_rect, is_active, 0.0, [Color32::TRANSPARENT; 2], self.tab_glow, aligned,
                                                    ),
                                                };
                                                painter.set(idx, shape);
                                            }
                                        }
                                        if is_dragged {
                                            let slot_fill = if theme::is_dark() {
                                                Color32::from_white_alpha(10)
                                            } else {
                                                Color32::from_black_alpha(10)
                                            };
                                            ui.painter().rect(
                                                p_rect,
                                                14.0,
                                                slot_fill,
                                                Stroke::new(1.0, theme::hover_overlay(38)),
                                                egui::StrokeKind::Inside,
                                            );
                                            *dragged_ghost = Some(DraggedTabGhost {
                                                label: ghost_label,
                                                bg_icons: ghost_bg_icons,
                                                show_close: total_tabs > 1,
                                                rect: p_rect,
                                            });
                                        }
                                        pill_rects.push((tab_idx, p_rect));
                                        if total_tabs > 1 && secondary_clicked {
                                            if let Some(pos) = pointer_pos {
                                                if strip_clip.contains(pos) && p_rect.contains(pos)
                                                {
                                                    *close_idx = Some(tab_idx);
                                                }
                                            }
                                        }
                                        if total_tabs > 1
                                            && primary_pressed
                                            && state.reorder_tab.is_none()
                                        {
                                            if let Some(pos) = pointer_pos {
                                                if strip_clip.contains(pos)
                                                    && p_rect.contains(pos)
                                                    && !action_btn_rects
                                                        .iter()
                                                        .flatten()
                                                        .any(|r| r.contains(pos))
                                                {
                                                    state.reorder_tab = Some(tab_idx);
                                                    state.reorder_press_x = pos.x;
                                                    state.reorder_grab_offset_x = (pos.x
                                                        - p_rect.min.x)
                                                        .clamp(0.0, p_rect.width());
                                                    state.reorder_active = false;
                                                    state.reorder_moved = false;
                                                }
                                            }
                                        }
                                        if is_active {
                                            *active_span = Some((
                                                p_rect.min.x - row_origin_x,
                                                p_rect.max.x - row_origin_x,
                                            ));
                                        }
                                    }
                            });
                        })
                };

                let bar_out = if show_arrows {
                    ui.allocate_ui_with_layout(
                        Vec2::new(scroll_max_w, row_h),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            let bar_clip = ui.clip_rect().intersect(ui.max_rect());
                            ui.set_clip_rect(bar_clip);
                            render_scroll_strip(
                                ui,
                                &mut pill_rects,
                                &mut dragged_ghost,
                                &mut active_span,
                                &mut switch_to_tab,
                                &mut close_idx,
                                &mut state,
                            )
                        },
                    )
                } else {
                    ui.scope(|ui| {
                        ui.set_max_width(scroll_max_w);
                        ui.set_min_height(row_h);
                        render_scroll_strip(
                            ui,
                            &mut pill_rects,
                            &mut dragged_ghost,
                            &mut active_span,
                            &mut switch_to_tab,
                            &mut close_idx,
                            &mut state,
                        )
                    })
                };

                let scroll_out = bar_out.inner;
                let bar_rect = scroll_out.inner_rect;
                state.prev_bar_span = (bar_rect.min.x, bar_rect.max.x);
                state.prev_pill_spans = [(0.0, 0.0); 8];
                for &(idx, rect) in &pill_rects {
                    if idx < 8 {
                        state.prev_pill_spans[idx] = (rect.min.x, rect.max.x);
                    }
                }
                let max_scroll =
                    (scroll_out.content_size.x - scroll_out.inner_rect.width()).max(0.0);

                if show_arrows && max_scroll > 0.5 && !theme::is_translucent() {
                    paint_tab_bar_edge_fade(
                        ui.painter(),
                        bar_rect,
                        state.scroll_x > 1.0,
                        state.scroll_x < max_scroll - 1.0,
                    );
                }

                let prev_arrows = show_arrows;
                state.last_content_w = scroll_out.content_size.x;
                let (next_arrows, _) = compute_tab_bar_scroll_layout(
                    total_avail_w,
                    plus_reserve,
                    state.last_content_w,
                    TAB_BAR_BTN_SIZE,
                    spacing,
                );
                if next_arrows != prev_arrows {
                    ui.ctx().request_repaint();
                }

                let mut next_target = state.scroll_target.clamp(0.0, max_scroll);
                if state.scroll_to_active && !state.reorder_active {
                    if let Some((tab_l, tab_r)) = active_span {
                        next_target = scroll_target_to_reveal_span(
                            next_target,
                            scroll_out.inner_rect.width(),
                            max_scroll,
                            tab_l,
                            tab_r,
                            8.0,
                        );
                        state.scroll_to_active = false;
                        ui.ctx().request_repaint();
                    }
                }
                if left_clicked {
                    next_target = (next_target - 220.0).clamp(0.0, max_scroll);
                }

                if let Some(drag_idx) = state.reorder_tab {
                    if primary_down && drag_idx < total_tabs && total_tabs > 1 {
                        if let Some(pos) = pointer_pos {
                            if !state.reorder_active
                                && (pos.x - state.reorder_press_x).abs() >= 6.0
                            {
                                state.reorder_active = true;
                            }
                            if state.reorder_active {
                                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                                if let Some(target_idx) =
                                    compute_tab_reorder_target(drag_idx, pos.x, &pill_rects)
                                {
                                    move_tab_op = Some((drag_idx, target_idx));
                                    state.reorder_tab = Some(target_idx);
                                    state.reorder_moved = true;
                                    ui.ctx().request_repaint();
                                }
                                if max_scroll > 0.5 {
                                    let dt = ui.input(|i| i.stable_dt).clamp(0.001, 0.05);
                                    let edge = 30.0;
                                    if pos.x < bar_rect.min.x + edge {
                                        let factor = ((bar_rect.min.x + edge - pos.x) / edge)
                                            .clamp(0.25, 1.5);
                                        next_target =
                                            (next_target - 280.0 * factor * dt).clamp(0.0, max_scroll);
                                        state.scroll_x = next_target;
                                        ui.ctx().request_repaint();
                                    } else if pos.x > bar_rect.max.x - edge {
                                        let factor = ((pos.x - (bar_rect.max.x - edge)) / edge)
                                            .clamp(0.25, 1.5);
                                        next_target =
                                            (next_target + 280.0 * factor * dt).clamp(0.0, max_scroll);
                                        state.scroll_x = next_target;
                                        ui.ctx().request_repaint();
                                    }
                                }
                            }
                        }
                    } else {
                        if state.reorder_active && state.reorder_moved {
                            flush_reorder_save = true;
                        }
                        state.reorder_tab = None;
                        state.reorder_active = false;
                        state.reorder_moved = false;
                    }
                }

                let lift_t = ui.ctx().animate_bool_with_time(
                    egui::Id::unique("player_tab_drag_lift"),
                    state.reorder_active,
                    0.10,
                );
                if state.reorder_active {
                    if let (Some(ghost), Some(pos)) = (dragged_ghost, pointer_pos) {
                        let min_x = bar_rect.min.x - 6.0;
                        let max_x = (bar_rect.max.x - ghost.rect.width() + 6.0).max(min_x);
                        let float_x = (pos.x - state.reorder_grab_offset_x).clamp(min_x, max_x);
                        let float_y = ghost.rect.min.y - 3.5 * lift_t;
                        egui::Area::new(egui::Id::unique("player_tab_drag_ghost"))
                            .order(egui::Order::Foreground)
                            .interactable(false)
                            .fixed_pos(pos2(float_x, float_y))
                            .show(ui.ctx(), |ui| {
                                Frame::new()
                                    .fill(theme::chip_hover())
                                    .stroke(Stroke::new(1.25, theme::hover_overlay(125)))
                                    .corner_radius(9)
                                    .inner_margin(Margin::symmetric(10, 4))
                                    .shadow(egui::Shadow {
                                        offset: [0, (4.0 * lift_t).round() as i8],
                                        blur: (14.0 * lift_t).round() as u8,
                                        spread: 0,
                                        color: Color32::from_black_alpha(
                                            (125.0 * lift_t) as u8,
                                        ),
                                    })
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            ui.label(ghost.label.clone());
                                            if let Some((p_ico, m_ico, muted)) = ghost.bg_icons {
                                                theme::draw_icon(ui, p_ico, 12.0, theme::text());
                                                ui.label(
                                                    RichText::new(m_ico.to_string())
                                                        .font(theme::icon_font(12.0))
                                                        .color(if muted {
                                                            theme::YT_RED
                                                        } else {
                                                            theme::text_dim()
                                                        }),
                                                );
                                            }
                                            if ghost.show_close {
                                                ui.label(
                                                    RichText::new(icon::X.to_string())
                                                        .font(theme::icon_font(11.0))
                                                        .color(theme::text_dim()),
                                                );
                                            }
                                        });
                                    });
                            });
                    }
                }

                let hovered_bar = ui.rect_contains_pointer(bar_rect);
                if max_scroll > 0.5 && !state.reorder_active {
                    if hovered_bar && middle_pressed {
                        state.panning = true;
                    }
                    if state.panning && middle_down {
                        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                        let cur = (scroll_out.state.clamped_offset().x - delta_x * 1.35)
                            .clamp(0.0, max_scroll);
                        state.scroll_x = cur;
                        next_target = cur;
                        if delta_x.abs() > 0.1 {
                            ui.ctx().request_repaint();
                        }
                    } else if !middle_down {
                        state.panning = false;
                    }
                    if hovered_bar && !state.panning {
                        let wheel = if wheel_x.abs() > 0.1 {
                            wheel_x
                        } else {
                            wheel_y * 1.4
                        };
                        if wheel.abs() > 0.1 {
                            next_target = (next_target - wheel).clamp(0.0, max_scroll);
                        }
                    }
                } else {
                    state.panning = false;
                }

                if show_arrows
                    && tab_bar_scroll_button(
                        ui,
                        icon::CHEVRON_RIGHT,
                        next_target < max_scroll - 0.5,
                        i18n::t("pages.home.scroll_right"),
                    )
                {
                    next_target = (next_target + 220.0).clamp(0.0, max_scroll);
                }

                state.scroll_target = next_target.clamp(0.0, max_scroll);
                state.scroll_x = state.scroll_x.clamp(0.0, max_scroll);
                if (state.scroll_target - state.scroll_x).abs() > 0.5 {
                    ui.ctx().request_repaint();
                }

                if show_plus {
                    let plus = ui.add_sized(
                        Vec2::splat(TAB_BAR_BTN_SIZE),
                        egui::Button::new(RichText::new("+").font(theme::medium(18.0)))
                            .frame(false),
                    );
                    if plus.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if plus
                        .on_hover_text(i18n::tf(
                            "watch.tabs.new_tab_tip",
                            &[("max", &YtApp::MAX_PLAYER_TABS.to_string())],
                        ))
                        .clicked()
                    {
                        add_new_tab = true;
                    }
                }
            },
        );

        if let Some((from, to)) = move_tab_op {
            if self.move_player_tab(from, to) {
                state.last_active_tab = Some(self.active_player_tab);
            }
        }
        if flush_reorder_save {
            self.flush_last_watched_now();
        }

        let bottom = row.response.rect.bottom();
        state.joined_corner = (connected && !show_arrows && self.active_player_tab == 0
            && !state.reorder_active
            && pill_rects.first().is_some_and(|(_, rect)| (rect.left() - player_left).abs() < 1.0))
            .then_some(pos2(player_left, bottom));
        ui.ctx().data_mut(|d| d.insert_temp(state_id, state));
        if connected {
            ui.add_space(bottom - ui.cursor().top());
        } else {
            ui.add_space(if join_header { 12.0 } else { 6.0 });
        }

        if let Some(ci) = close_idx {
            self.close_player_tab_at(ci);
        } else if let Some(idx) = toggle_bg {
            self.with_background_slot(idx, |app| {
                if !app.advance_background_queue() {
                    if let Some(m) = &app.mpv {
                        m.toggle_pause();
                    }
                }
            });
        } else if let Some(target) = switch_to_tab {
            let from_shorts = self.page == Page::Shorts;
            if from_shorts {
                if let Some(m) = &self.shorts_slot.mpv {
                    m.set_paused(true);
                }
                self.shorts_paused_video = false;
            }
            self.switch_player_tab_to(target);
            if self.watch.is_none() && !self.watch_loading {
                if from_shorts || self.page == Page::Watch {
                    self.page = Page::Home;
                }
            } else if from_shorts {
                self.page = Page::Watch;
            }
        } else if add_new_tab && self.add_new_player_tab() {
            if self.page == Page::Shorts {
                if let Some(m) = &self.shorts_slot.mpv {
                    m.set_paused(true);
                }
                self.shorts_paused_video = false;
            }
            self.page = Page::Home;
            let num = (self.active_player_tab + 1).to_string();
            self.toast(i18n::tf("watch.tabs.ready_toast", &[("num", &num)]));
        }
    }

    pub(super) fn draw_watch_metadata(&mut self, ui: &mut egui::Ui) {
        let Some(w) = self.watch.clone() else {
            if self.watch_loading {
                ui.spinner();
            } else if let Some(bg) = self.bg_player_tabs.iter().find(|b| b.watch.is_some()) {
                if let Some(bg_w) = &bg.watch {
                    Frame::new()
                        .fill(theme::surface())
                        .stroke(Stroke::new(1.0, theme::border()))
                        .corner_radius(12)
                        .inner_margin(Margin::same(16))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(i18n::t("watch.tabs.ready_heading"))
                                    .font(theme::semibold(16.0))
                                    .color(theme::text()),
                            );
                            ui.add_space(4.0);
                            let state = if bg.playback.paused {
                                i18n::t("watch.tabs.other_paused")
                            } else {
                                i18n::t("watch.tabs.other_playing")
                            };
                            ui.label(
                                RichText::new(i18n::tf(
                                    "watch.tabs.ready_sub",
                                    &[("title", &bg_w.title), ("state", state)],
                                ))
                                .font(theme::regular(13.0))
                                .color(theme::text_dim()),
                            );
                            ui.add_space(10.0);
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(i18n::t("watch.tabs.browse_home"))
                                            .font(theme::semibold(12.5))
                                            .color(theme::on_accent()),
                                    )
                                    .fill(theme::yt_blue())
                                    .corner_radius(16),
                                )
                                .clicked()
                            {
                                self.page = Page::Home;
                            }
                        });
                }
            }
            return;
        };

        if w.is_members_only {
            draw_members_badge(ui);
            ui.add_space(6.0);
        }
        let has_da_title = self.dearrow_has_title(&w.id, &w.title);
        let (effective_title, showing_da_title) = self.dearrow_effective_title(&w.id, &w.title);
        let effective_title = effective_title.to_owned();
        crate::ui::cards::draw_selectable_label(
            ui,
            ("watch_title", &w.id),
            &effective_title,
            theme::bold(20.0),
            theme::text(),
        );
        if has_da_title {
            ui.add_space(5.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (pill_text, pill_bg, pill_stroke, pill_fg, tip) = if showing_da_title {
                    (
                        i18n::t("watch.meta.dearrow_show_orig"),
                        Color32::from_rgba_unmultiplied(40, 140, 255, 34),
                        Color32::from_rgba_unmultiplied(62, 166, 255, 110),
                        theme::yt_blue(),
                        i18n::tf("watch.meta.dearrow_orig_tip", &[("title", &w.title)]),
                    )
                } else {
                    let da_title = self
                        .dearrow_cache
                        .get(&w.id)
                        .and_then(|(t, _)| t.as_deref())
                        .unwrap_or(&w.title);
                    (
                        i18n::t("watch.meta.orig_show_dearrow"),
                        Color32::from_white_alpha(14),
                        Color32::from_white_alpha(32),
                        theme::text_dim(),
                        i18n::tf("watch.meta.dearrow_restore_tip", &[("title", da_title)]),
                    )
                };
                let btn = ui
                    .add(
                        egui::Button::new(
                            RichText::new(pill_text)
                                .font(theme::semibold(11.0))
                                .color(pill_fg),
                        )
                        .fill(pill_bg)
                        .stroke(Stroke::new(1.0, pill_stroke))
                        .corner_radius(12)
                        .min_size(Vec2::new(0.0, 22.0)),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(tip);
                if btn.clicked() {
                    if self.dearrow_show_original.contains(&w.id) {
                        self.dearrow_show_original.remove(&w.id);
                    } else {
                        self.dearrow_show_original.insert(w.id.clone());
                    }
                }
            });
        }
        ui.add_space(10.0);

        let meta_w = ui.available_width();
        let like_label = if w.likes_text.is_empty() {
            if w.is_liked {
                i18n::t("watch.actions.liked").to_owned()
            } else {
                i18n::t("watch.actions.like").to_owned()
            }
        } else {
            crate::region::localize_yt_count(&w.likes_text)
        };
        let like_text_w = ui
            .painter()
            .layout_no_wrap(like_label, theme::medium(12.5), theme::text())
            .size()
            .x;
        let like_w = (34.0 + like_text_w + 12.0).max(68.0);
        let dislike_w = w
            .dislikes_text
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|t| {
                let loc_t = crate::region::localize_yt_count(t);
                let dw = ui
                    .painter()
                    .layout_no_wrap(loc_t, theme::medium(12.5), theme::text())
                    .size()
                    .x;
                (34.0 + dw + 12.0).max(58.0)
            })
            .unwrap_or(42.0);
        // Like/Dislike + Share(78) + Download(104) + Save(76) + More(34) + 4*6px gaps
        let actions_needed_w = like_w + dislike_w + 78.0 + 104.0 + 76.0 + 34.0 + 24.0 + 8.0;
        let ch_title_w = ui
            .painter()
            .layout_no_wrap(super::cards::creator_byline(&w.creators, &w.channel), theme::semibold(15.0), theme::text())
            .size()
            .x;
        let ch_sub_w = if w.creators.len() >= 2 || w.subscribers_text.is_empty() {
            0.0
        } else {
            ui.painter()
                .layout_no_wrap(
                    crate::region::localize_yt_meta(&w.subscribers_text),
                    theme::regular(12.0),
                    theme::text_dim(),
                )
                .size()
                .x
        };
        let name_natural_w = ch_title_w.max(ch_sub_w);
        let sub_pill_w = if w.channel_id.is_some() {
            if w.is_subscribed { 130.0 } else { 104.0 }
        } else {
            0.0
        };
        let sub_gap = if w.channel_id.is_some() { 14.0 } else { 0.0 };
        let channel_min_w = 40.0 + 10.0 + name_natural_w.min(115.0).max(56.0) + sub_gap + sub_pill_w;
        let channel_natural_w = 40.0 + 10.0 + name_natural_w.min(240.0).max(56.0) + sub_gap + sub_pill_w;

        if meta_w >= channel_min_w + actions_needed_w + 14.0 {
            let channel_w = (meta_w - actions_needed_w - 10.0)
                .clamp(channel_min_w, channel_natural_w.max(channel_min_w));
            ui.allocate_ui_with_layout(
                Vec2::new(meta_w, 42.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.allocate_ui_with_layout(
                        Vec2::new(channel_w, 42.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            self.draw_channel_row(ui, &w);
                        },
                    );
                    self.draw_actions_row(ui, &w, true);
                },
            );
        } else {
            ui.allocate_ui_with_layout(
                Vec2::new(meta_w, 42.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    self.draw_channel_row(ui, &w);
                },
            );
            ui.add_space(6.0);
            self.draw_actions_row(ui, &w, false);
        }

        ui.add_space(10.0);

        let desc_card_w = ui.available_width().max(120.0);
        Frame::new()
            .fill(theme::surface())
            .corner_radius(12)
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                let inner_w = (desc_card_w - 28.0).max(80.0);
                ui.set_width(inner_w);
                ui.set_max_width(inner_w);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let has_views = !w.views_text.trim().is_empty();
                    let has_pub = !w.published_text.trim().is_empty();
                    if has_views {
                        ui.label(
                            RichText::new(crate::region::localize_yt_meta(w.views_text.trim()))
                                .font(theme::semibold(13.0))
                                .color(theme::text()),
                        );
                    }
                    if has_views && has_pub {
                        ui.label(
                            RichText::new("·")
                                .font(theme::semibold(13.0))
                                .color(theme::text_dim()),
                        );
                    }
                    if has_pub {
                        let pub_disp = if w.id.starts_with("local:") {
                            w.published_text.trim().to_owned()
                        } else {
                            crate::region::localize_yt_meta(w.published_text.trim())
                        };
                        ui.label(
                            RichText::new(pub_disp)
                                .font(theme::semibold(13.0))
                                .color(theme::text()),
                        );
                    }
                    if self.used_ytdlp {
                        if has_views || has_pub {
                            ui.label(
                                RichText::new("·")
                                    .font(theme::regular(12.0))
                                    .color(theme::text_dim()),
                            );
                        }
                        ui.label(
                            RichText::new(i18n::t("watch.meta.via_ytdlp"))
                                .font(theme::regular(12.0))
                                .color(theme::yt_blue()),
                        );
                    }
                    let sb_visible_count = if self.sponsorblock_enabled {
                        self.sponsor_segments
                            .iter()
                            .filter(|s| self.sponsor_action(s.category).show_on_seekbar())
                            .count()
                    } else {
                        0
                    };
                    if sb_visible_count > 0 {
                        if has_views || has_pub || self.used_ytdlp {
                            ui.label(
                                RichText::new("·")
                                    .font(theme::regular(12.0))
                                    .color(theme::text_dim()),
                            );
                        }
                        let whitelisted = self.is_channel_whitelisted_for_sb(w.channel_id.as_deref(), &w.channel);
                        let sb_count_str = sb_visible_count.to_string();
                        let badge = if whitelisted {
                            i18n::tf("watch.meta.sb_whitelisted", &[("count", &sb_count_str)])
                        } else if sb_visible_count == 1 {
                            i18n::t("watch.meta.sb_one").to_owned()
                        } else {
                            i18n::tf("watch.meta.sb_many", &[("count", &sb_count_str)])
                        };
                        ui.label(
                            RichText::new(badge)
                                .font(theme::regular(12.0))
                                .color(if whitelisted {
                                    theme::text_dim()
                                } else {
                                    Color32::from_rgb(120, 220, 140)
                                }),
                        );
                    }
                });
                if !w.description.is_empty() {
                    ui.add_space(6.0);
                    let desc = if self.show_description || w.description.len() <= 240 {
                        w.description.as_str()
                    } else {
                        let end = w
                            .description
                            .char_indices()
                            .nth(240)
                            .map_or(w.description.len(), |(i, _)| i);
                        &w.description[..end]
                    };
                    let dur_limit = if self.playback.duration > 0.0 {
                        self.playback.duration
                    } else {
                        w.duration_secs
                    };
                    let max_seek = (!w.is_live && dur_limit > 0.0).then_some(dur_limit);
                    if let Some(action) = draw_rich_text(
                        ui,
                        ("watch_desc", &w.id),
                        desc,
                        13.0,
                        theme::text(),
                        max_seek,
                    ) {
                        self.handle_rich_text_action(ui.ctx(), action);
                    }
                    if w.description.len() > 240 {
                        ui.add_space(4.0);
                        let btn = if self.show_description {
                            i18n::t("common.show_less")
                        } else {
                            i18n::t("watch.meta.more_dots")
                        };
                        if ui.link(RichText::new(btn).font(theme::semibold(12.5))).clicked() {
                            self.show_description = !self.show_description;
                        }
                    }
                }
            });

        if !w.chapters.is_empty() {
            ui.add_space(10.0);
            Frame::new()
                .fill(theme::surface())
                .corner_radius(12)
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(i18n::tf(
                                "watch.meta.chapters_count",
                                &[("count", &w.chapters.len().to_string())],
                            ))
                            .font(theme::semibold(14.0)),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let label = if self.show_chapters {
                                i18n::t("common.hide")
                            } else {
                                i18n::t("common.show_all")
                            };
                            if ui.small_button(label).clicked() {
                                self.show_chapters = !self.show_chapters;
                            }
                        });
                    });
                    if self.show_chapters {
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            for ch in &w.chapters {
                                let active = self.playback.time_pos >= ch.start_secs
                                    && w.chapters
                                        .iter()
                                        .find(|n| n.start_secs > ch.start_secs)
                                        .is_none_or(|n| self.playback.time_pos < n.start_secs);
                                let fill = if active {
                                    theme::yt_blue().gamma_multiply(0.25)
                                } else {
                                    theme::chip()
                                };
                                let btn = egui::Button::new(
                                    RichText::new(format!(
                                        "{}  {}",
                                        format_duration(ch.start_secs),
                                        ch.title
                                    ))
                                    .font(theme::medium(12.0)),
                                )
                                .fill(fill)
                                .corner_radius(14);
                                if ui.add(btn).clicked() {
                                    if let Some(mpv) = &self.mpv {
                                        mpv.seek_abs(ch.start_secs);
                                    }
                                }
                            }
                        });
                    }
                });
        }

        // Comments section
        ui.add_space(14.0);
        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::WatchComments);
        self.draw_comments(ui, &w);
    }

    fn handle_rich_text_action(&mut self, ctx: &egui::Context, action: RichTextAction) {
        match action {
            RichTextAction::Seek(secs) => {
                if let Some(mpv) = &self.mpv {
                    mpv.seek_abs(secs);
                    if self.playback.eof {
                        mpv.set_paused(false);
                    }
                    self.trigger_hud(HudIcon::SeekForward, format_duration(secs));
                }
            }
            RichTextAction::OpenUrl(url) => {
                if let Some(vid) = crate::innertube::extract_video_id(&url) {
                    self.open_video_id(&vid);
                } else {
                    ctx.open_url(egui::OpenUrl::new_tab(url));
                }
            }
            RichTextAction::SearchHashtag(tag) => {
                self.search_input = tag;
                self.submit_search();
            }
        }
    }

    fn draw_channel_row(&mut self, ui: &mut egui::Ui, w: &WatchData) {
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let (av_rect, av_resp) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::click());
            let collab = w.creators.len() >= 2;
            if collab {
                super::cards::paint_creators(ui, av_rect, &w.creators);
                if let Some(c) = super::cards::creator_menu(&av_resp, &w.creators) {
                    self.open_channel(c.id.clone(), c.name.clone());
                }
            } else {
                super::cards::paint_avatar_at(ui, av_rect, w.channel_avatar_url.as_deref(), &w.channel);
            }
            if av_resp.hovered() && (collab || w.channel_id.is_some()) {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if !collab && av_resp.clicked() {
                if let Some(cid) = w.channel_id.clone() {
                    self.open_channel(cid, w.channel.clone());
                }
            }

            ui.add_space(10.0);

            let sub_reserve = if w.channel_id.is_some() {
                if w.is_subscribed { 142.0 } else { 114.0 }
            } else {
                0.0
            };
            let name_max_w = (ui.available_width() - sub_reserve).clamp(64.0, 240.0);
            let raw_title_galley = ui.painter().layout_no_wrap(
                super::cards::creator_byline(&w.creators, &w.channel),
                theme::semibold(15.0),
                theme::text(),
            );
            let sub_galley = (!collab && !w.subscribers_text.is_empty()).then(|| {
                ui.painter().layout_no_wrap(
                    crate::region::localize_yt_meta(&w.subscribers_text),
                    theme::regular(12.0),
                    theme::text_dim(),
                )
            });
            let natural_w = raw_title_galley
                .size()
                .x
                .max(sub_galley.as_ref().map_or(0.0, |g| g.size().x));
            let name_w = natural_w.min(name_max_w).max(40.0);
            let title_truncated = raw_title_galley.size().x > name_w + 0.5;
            let full_title = title_truncated.then(|| raw_title_galley.text().to_owned());
            let title_galley = if title_truncated {
                let mut s = raw_title_galley.text().to_owned();
                while s.chars().count() > 2 {
                    s.pop();
                    let cand = format!("{}…", s.trim_end());
                    let g = ui.painter().layout_no_wrap(
                        cand,
                        theme::semibold(15.0),
                        theme::text(),
                    );
                    if g.size().x <= name_w {
                        s = g.text().to_owned();
                        break;
                    }
                }
                ui.painter()
                    .layout_no_wrap(s, theme::semibold(15.0), theme::text())
            } else {
                raw_title_galley
            };

            let (name_rect, mut name_resp) =
                ui.allocate_exact_size(Vec2::new(name_w, 40.0), Sense::click());
            if let Some(title) = full_title {
                name_resp = name_resp.on_hover_text(title);
            }
            if name_resp.hovered() && (collab || w.channel_id.is_some()) {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if collab {
                if let Some(c) = super::cards::creator_menu(&name_resp, &w.creators) {
                    self.open_channel(c.id.clone(), c.name.clone());
                }
            } else if name_resp.clicked() {
                if let Some(cid) = w.channel_id.clone() {
                    self.open_channel(cid, w.channel.clone());
                }
            }
            let title_h = title_galley.size().y;
            let sub_h = sub_galley.as_ref().map_or(0.0, |g| g.size().y);
            let total_h = if sub_galley.is_some() {
                title_h + 1.0 + sub_h
            } else {
                title_h
            };
            let y0 = name_rect.center().y - total_h * 0.5;
            let text_painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(name_rect));
            text_painter.galley(pos2(name_rect.left(), y0), title_galley, theme::text());
            if let Some(sg) = sub_galley {
                text_painter.galley(
                    pos2(name_rect.left(), y0 + title_h + 1.0),
                    sg,
                    theme::text_dim(),
                );
            }

            if let Some(cid) = w.channel_id.clone() {
                ui.add_space(14.0);
                super::cards::draw_subscribe_bell_button(
                    ui,
                    cid,
                    w.is_subscribed,
                    &w.notifications,
                    &self.backend.tx,
                );
            }
        });
    }

    fn draw_actions_row(&mut self, ui: &mut egui::Ui, w: &WatchData, rtl: bool) {
        let layout = if rtl {
            Layout::right_to_left(Align::Center)
        } else {
            Layout::left_to_right(Align::Center)
        };
        ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), 42.0), layout, |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.spacing_mut().button_padding = Vec2::new(11.0, 5.0);
            let watch_url = format!("https://www.youtube.com/watch?v={}", w.id);
            let is_saved = self.saved.iter().any(|x| x.id == w.id);

            let draw_more_menu = |ui: &mut egui::Ui, app: &mut Self| {
                let (mrect, mresp) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
                let mhov = ui
                    .ctx()
                    .animate_bool_with_time(mresp.id, mresp.hovered(), 0.12);
                if mresp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let fill = theme::lerp_color(theme::chip(), theme::chip_hover(), mhov);
                ui.painter().circle_filled(mrect.center(), 17.0, fill);
                theme::draw_icon_centered(
                    ui.painter(),
                    mrect.center(),
                    icon::ELLIPSIS_VERTICAL,
                    15.0,
                    theme::text(),
                );
                egui::Popup::menu(&mresp).show(|ui| {
                    ui.set_width(248.0);
                    ui.set_max_width(248.0);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    if super::cards::draw_menu_action_row(
                        ui,
                        icon::LINK,
                        i18n::t("watch.actions.open_browser"),
                        false,
                    ) {
                        super::open_watch_in_browser(ui.ctx(), &watch_url);
                        ui.close();
                    }
                    if super::cards::draw_menu_action_row(
                        ui,
                        icon::HEADPHONES,
                        i18n::t("watch.actions.download_audio"),
                        false,
                    ) {
                        app.open_download_modal(
                            w.id.clone(),
                            w.title.clone(),
                            true,
                            w.duration_secs,
                        );
                        ui.close();
                    }
                    super::cards::draw_menu_divider(ui);
                    if super::cards::draw_menu_action_row(
                        ui,
                        if app.audio_only_mode {
                            icon::PLAY
                        } else {
                            icon::VOLUME_2
                        },
                        if app.audio_only_mode {
                            i18n::t("watch.actions.restore_video")
                        } else {
                            i18n::t("watch.actions.audio_only")
                        },
                        false,
                    ) {
                        app.toggle_audio_only_mode();
                        ui.close();
                    }
                    if super::cards::draw_menu_action_row(
                        ui,
                        icon::LIST_MUSIC,
                        i18n::t("watch.actions.show_transcript"),
                        false,
                    ) {
                        app.right_tab = RightTab::Transcript;
                        if app.transcript.is_empty() && !app.transcript_loading {
                            app.request_transcript(None);
                        }
                        ui.close();
                    }
                    if super::cards::draw_menu_action_row(
                        ui,
                        icon::DOWNLOAD,
                        i18n::t("watch.actions.snapshot"),
                        false,
                    ) {
                        app.save_video_snapshot_file();
                        ui.close();
                    }
                    super::cards::draw_menu_divider(ui);
                    if super::cards::draw_menu_action_row(
                        ui,
                        icon::HISTORY,
                        i18n::t("watch.actions.reload_stream_f5"),
                        false,
                    ) {
                        app.reload_active_stream();
                        ui.close();
                    }
                    if super::cards::draw_menu_action_row_ex(
                        ui,
                        Some(icon::SETTINGS),
                        i18n::t("watch.actions.stats_ctrl_i"),
                        app.show_stats_for_nerds,
                        true,
                        false,
                    ) {
                        app.show_stats_for_nerds = !app.show_stats_for_nerds;
                        ui.close();
                    }
                });
            };

            let draw_save_pill = |ui: &mut egui::Ui, app: &mut Self| {
                if super::cards::pill_button(
                    ui,
                    if is_saved { icon::CHECK } else { icon::LIST_PLUS },
                    if is_saved {
                        i18n::t("watch.actions.saved")
                    } else {
                        i18n::t("watch.actions.save")
                    },
                )
                .clicked()
                {
                    app.open_playlist_picker(VideoItem {
                        id: w.id.clone(),
                        title: w.title.clone(),
                        channel: w.channel.clone(),
                        channel_id: w.channel_id.clone(),
                        channel_avatar_url: w.channel_avatar_url.clone(),
                        views_text: w.views_text.clone(),
                        published_text: w.published_text.clone(),
                        duration_text: format_duration(w.duration_secs),
                        thumbnail_url: format!("https://i.ytimg.com/vi/{}/mqdefault.jpg", w.id),
                        is_live: w.is_live,
                        is_new: false,
                        is_members_only: w.is_members_only,
                        watched_percent: None,
                        resume_secs: None,
                        playlist_browse_id: None,
                        mix_playlist_id: None,
                        playlist_set_video_id: None,
                        creators: w.creators.clone(),
                        ..Default::default()
                    });
                }
            };

            let draw_download_pill = |ui: &mut egui::Ui, app: &mut Self| {
                if super::cards::pill_button(ui, icon::DOWNLOAD, i18n::t("common.download"))
                    .on_hover_text(i18n::tf(
                        "watch.actions.download_mp4_tip",
                        &[("quality", app.preferred_quality.label())],
                    ))
                    .clicked()
                {
                    app.open_download_modal(
                        w.id.clone(),
                        w.title.clone(),
                        false,
                        w.duration_secs,
                    );
                }
            };

            let draw_share_pill = |ui: &mut egui::Ui, app: &mut Self| {
                let share_lbl = i18n::t("common.share");
                let share_w = ui
                    .painter()
                    .layout_no_wrap(share_lbl.to_owned(), theme::medium(12.5), theme::text())
                    .size()
                    .x;
                let pill_w = (31.0 + share_w + 14.0).max(78.0);
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(pill_w, 34.0), Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                ui.painter().rect_filled(
                    rect,
                    17.0,
                    if resp.hovered() {
                        theme::chip_hover()
                    } else {
                        theme::chip()
                    },
                );
                theme::draw_share_icon(
                    ui.painter(),
                    pos2(rect.left() + 18.0, rect.center().y),
                    15.0,
                    theme::text(),
                );
                ui.painter().text(
                    pos2(rect.left() + 31.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    share_lbl,
                    theme::medium(12.5),
                    theme::text(),
                );
                if resp.on_hover_text(i18n::t("watch.actions.copy_url_tip")).clicked() {
                    ui.ctx().copy_text(watch_url.clone());
                    app.toast(i18n::t("watch.actions.link_copied"));
                }
            };

            let draw_like_dislike_pill = |ui: &mut egui::Ui, app: &mut Self| {
                let like_text = if w.likes_text.is_empty() {
                    if w.is_liked {
                        i18n::t("watch.actions.liked").to_owned()
                    } else {
                        i18n::t("watch.actions.like").to_owned()
                    }
                } else {
                    crate::region::localize_yt_count(&w.likes_text)
                };
                let text_galley = ui.painter().layout_no_wrap(
                    like_text.clone(),
                    theme::medium(12.5),
                    theme::text(),
                );
                let like_w = (34.0 + text_galley.size().x + 12.0).max(68.0);
                let dislike_label = w
                    .dislikes_text
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .map(crate::region::localize_yt_count);
                let dislike_galley = dislike_label.as_deref().map(|t| {
                    ui.painter()
                        .layout_no_wrap(t.to_owned(), theme::medium(12.5), theme::text())
                });
                let dislike_w = match &dislike_galley {
                    Some(g) => (34.0 + g.size().x + 12.0).max(58.0),
                    None => 42.0,
                };
                let total_w = like_w + dislike_w;

                let (pill_rect, _) =
                    ui.allocate_exact_size(Vec2::new(total_w, 34.0), Sense::hover());
                let like_rect = Rect::from_min_max(
                    pill_rect.min,
                    pos2(pill_rect.left() + like_w, pill_rect.bottom()),
                );
                let dislike_rect = Rect::from_min_max(
                    pos2(pill_rect.left() + like_w, pill_rect.top()),
                    pill_rect.max,
                );

                let like_resp =
                    ui.interact(like_rect, ui.scope_id().with("yt_like_seg"), Sense::click());
                let dislike_resp = ui.interact(
                    dislike_rect,
                    ui.scope_id().with("yt_dislike_seg"),
                    Sense::click(),
                );
                if like_resp.hovered() || dislike_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }

                // Base pill background + individual hover segment highlights
                ui.painter().rect_filled(pill_rect, 17.0, theme::chip());
                if like_resp.hovered() || w.is_liked {
                    let col = if w.is_liked {
                        theme::yt_blue().gamma_multiply(0.22)
                    } else {
                        theme::chip_hover()
                    };
                    ui.painter().rect_filled(
                        like_rect,
                        CornerRadius {
                            nw: 17,
                            sw: 17,
                            ne: 0,
                            se: 0,
                        },
                        col,
                    );
                }
                if dislike_resp.hovered() || w.is_disliked {
                    let col = if w.is_disliked {
                        theme::YT_RED.gamma_multiply(0.22)
                    } else {
                        theme::chip_hover()
                    };
                    ui.painter().rect_filled(
                        dislike_rect,
                        CornerRadius {
                            nw: 0,
                            sw: 0,
                            ne: 17,
                            se: 17,
                        },
                        col,
                    );
                }

                // Vertical divider between Like and Dislike (matches YouTube!)
                ui.painter().line_segment(
                    [
                        pos2(like_rect.right(), pill_rect.top() + 7.0),
                        pos2(like_rect.right(), pill_rect.bottom() - 7.0),
                    ],
                    Stroke::new(1.0, Color32::from_white_alpha(36)),
                );

                let like_col = if w.is_liked { theme::yt_blue() } else { theme::text() };
                theme::draw_thumbs_up(
                    ui.painter(),
                    pos2(like_rect.left() + 20.0, like_rect.center().y),
                    16.0,
                    like_col,
                    w.is_liked,
                );
                ui.painter().text(
                    pos2(like_rect.left() + 34.0, like_rect.center().y),
                    Align2::LEFT_CENTER,
                    like_text,
                    theme::medium(12.5),
                    like_col,
                );

                let dislike_col = if w.is_disliked {
                    theme::YT_RED
                } else {
                    theme::text()
                };
                if let Some(d_txt) = dislike_label {
                    theme::draw_icon_centered(
                        ui.painter(),
                        pos2(dislike_rect.left() + 18.0, dislike_rect.center().y),
                        icon::THUMBS_DOWN,
                        15.0,
                        dislike_col,
                    );
                    ui.painter().text(
                        pos2(dislike_rect.left() + 31.0, dislike_rect.center().y),
                        Align2::LEFT_CENTER,
                        d_txt,
                        theme::medium(12.5),
                        dislike_col,
                    );
                } else {
                    theme::draw_icon_centered(
                        ui.painter(),
                        dislike_rect.center(),
                        icon::THUMBS_DOWN,
                        15.0,
                        dislike_col,
                    );
                }

                if like_resp.clicked() {
                    let _ = app.backend.tx.send(Request::SetLike {
                        video_id: w.id.clone(),
                        like: !w.is_liked,
                    });
                }
                if dislike_resp.on_hover_text(i18n::t("watch.actions.dislike_tip")).clicked() {
                    let _ = app.backend.tx.send(Request::SetDislike {
                        video_id: w.id.clone(),
                        dislike: !w.is_disliked,
                    });
                }
            };

            if rtl {
                draw_more_menu(ui, self);
                draw_save_pill(ui, self);
                draw_download_pill(ui, self);
                draw_share_pill(ui, self);
                draw_like_dislike_pill(ui, self);
            } else {
                draw_like_dislike_pill(ui, self);
                draw_share_pill(ui, self);
                draw_download_pill(ui, self);
                draw_save_pill(ui, self);
                draw_more_menu(ui, self);
            }
        });
    }
}

pub(super) const FULLSCREEN_CHAT_MIN_VIEWPORT_W: f32 = 680.0;
const FULLSCREEN_CHAT_SPLITTER_W: f32 = 6.0;

pub(super) fn fullscreen_live_chat_layout(
    total_w: f32,
    saved_panel_w: Option<f32>,
) -> Option<(f32, f32, f32)> {
    if total_w < FULLSCREEN_CHAT_MIN_VIEWPORT_W {
        return None;
    }
    let splitter_w = FULLSCREEN_CHAT_SPLITTER_W;
    let default_chat_w = (total_w * 0.24).clamp(320.0, 420.0);
    let max_chat_w = (total_w - 420.0 - splitter_w).clamp(280.0, 560.0);
    let chat_w = saved_panel_w
        .unwrap_or(default_chat_w)
        .clamp(280.0, max_chat_w);
    let video_w = (total_w - chat_w - splitter_w).max(360.0);
    Some((video_w, splitter_w, chat_w))
}

#[cfg(test)]
mod watch_timestamp_tests {
    use super::panels::{
        RichTextAction, collapse_typed_emotes_to_pua, expand_pua_draft_for_send,
        extract_rich_spans, extract_timestamp_spans, slice_rich_text_with_emotes,
    };
    use super::player::find_jump_ahead_target;
    use super::popovers::{dedup_quality_tiers, segments_to_secs, step_timer_segment};

    #[test]
    fn extracts_valid_timestamps_and_ignores_invalid_tokens() {
        let txt = "0:15 intro (3:45) and 1:02:30-1:05:00, skip 12:75, 1:2, abc1:23, 1:2:3:4.";
        let spans = extract_timestamp_spans(txt, None);
        let got: Vec<(&str, f64)> = spans
            .iter()
            .map(|&(s, e, sec)| (&txt[s..e], sec))
            .collect();
        assert_eq!(
            got,
            vec![
                ("0:15", 15.0),
                ("3:45", 225.0),
                ("1:02:30", 3750.0),
                ("1:05:00", 3900.0),
            ]
        );
    }

    #[test]
    fn filters_timestamps_beyond_video_duration() {
        let txt = "0:30 early, 15:00 way past end";
        let spans = extract_timestamp_spans(txt, Some(300.0));
        assert_eq!(spans.len(), 1);
        assert_eq!(&txt[spans[0].0..spans[0].1], "0:30");
    }

    #[test]
    fn steps_and_wraps_sleep_timer_segments() {
        assert_eq!(step_timer_segment(0, -1, 59), 59);
        assert_eq!(step_timer_segment(59, 1, 59), 0);
        assert_eq!(step_timer_segment(23, 2, 23), 1);
        assert_eq!(step_timer_segment(1, -3, 23), 22);
        assert_eq!(segments_to_secs(1, 10, 5), 4205);
    }

    #[test]
    fn jump_ahead_finds_next_heatmap_peak_and_sponsor_skip() {
        let hm = vec![
            (0.0, 10.0, 0.2),
            (10.0, 25.0, 0.3),
            (25.0, 30.0, 0.72),
            (30.0, 35.0, 0.95),
            (35.0, 60.0, 0.45),
            (60.0, 90.0, 0.20),
        ];
        let hit = find_jump_ahead_target(5.0, 120.0, &hm, &[]);
        assert!(hit.is_some());
        let (target, _) = hit.unwrap();
        assert!((target - 30.0).abs() < 0.01);

        // Already at the peak -> should not immediately re-target the same peak
        assert!(find_jump_ahead_target(30.0, 120.0, &hm, &[]).is_none());

        // SponsorBlock segment takes priority
        let segs = vec![crate::model::SponsorSegment {
            start: 10.0,
            end: 22.0,
            category: crate::model::SponsorCategory::Sponsor,
            video_duration: 120.0,
            is_poi: false,
        }];
        let sb_hit = find_jump_ahead_target(12.0, 120.0, &hm, &segs).unwrap();
        assert!((sb_hit.0 - 22.0).abs() < 0.01);
    }

    #[test]
    fn dedup_quality_tiers_orders_4k_down_to_144p() {
        let mk = |h: u32, fps: u32, mime: &str, br: u64| crate::model::VideoFormat {
            itag: 0,
            url: String::new(),
            mime: mime.to_owned(),
            width: h * 16 / 9,
            height: h,
            fps,
            bitrate: br,
            content_length: 0,
            has_audio: false,
        };
        let fmts = vec![
            mk(1080, 30, "video/mp4; codecs=\"avc1.640028\"", 2_000_000),
            mk(1080, 30, "video/mp4; codecs=\"av01.0.08M.08\"", 3_500_000),
            mk(2160, 60, "video/webm; codecs=\"vp9\"", 18_000_000),
            mk(144, 30, "video/mp4; codecs=\"avc1.4d400c\"", 200_000),
            mk(720, 60, "video/mp4; codecs=\"avc1.640020\"", 4_000_000),
        ];
        let tiers = dedup_quality_tiers(&fmts);
        let classes: Vec<u32> = tiers.iter().map(|t| t.1).collect();
        assert_eq!(classes, vec![2160, 1080, 720, 144]);
        // Picked higher-bitrate AV1 over H.264 for 1080p30
        assert_eq!(tiers[1].0, 1);
    }

    #[test]
    fn live_chat_pua_emotes_collapse_count_and_expand_cleanly() {
        let emotes = vec![
            crate::model::LiveChatEmote {
                emoji_id: "UC_1/face".to_owned(),
                shortcut: ":face-fuchsia-tongue-out:".to_owned(),
                url: Some("https://yt3.ggpht.com/face.png".to_owned()),
                category: crate::model::LiveChatEmoteCategory::YouTube,
                is_locked: false,
                search_terms: Vec::new(),
            },
            crate::model::LiveChatEmote {
                emoji_id: "UC_1/heart".to_owned(),
                shortcut: ":eyes-pink-heart-shape:".to_owned(),
                url: Some("https://yt3.ggpht.com/heart.png".to_owned()),
                category: crate::model::LiveChatEmoteCategory::YouTube,
                is_locked: false,
                search_terms: Vec::new(),
            },
        ];
        let mut draft = "halo :face-fuchsia-tongue-out::eyes-pink-heart-shape:!".to_owned();
        assert!(collapse_typed_emotes_to_pua(&mut draft, &emotes));
        // "halo " (5) + 2 inline emotes (2) + "!" (1) = 8 chars instead of 54!
        assert_eq!(draft.chars().count(), 8);
        assert_eq!(
            expand_pua_draft_for_send(&draft, &emotes),
            "halo :face-fuchsia-tongue-out::eyes-pink-heart-shape:!"
        );
    }

    #[test]
    fn extracts_urls_hashtags_and_timestamps_without_overlap() {
        let desc = "Saweria: https://saweria.co/heyoberry.\nJoin Discord: (https://discord.gg/uJcPTbXn7H)\nEps #172 at 1:23 #petitplanet https://example.com/a#frag";
        let spans = extract_rich_spans(desc, Some(600.0));
        assert_eq!(
            spans
                .iter()
                .map(|(_, _, a)| a.clone())
                .collect::<Vec<_>>(),
            vec![
                RichTextAction::OpenUrl("https://saweria.co/heyoberry".into()),
                RichTextAction::OpenUrl("https://discord.gg/uJcPTbXn7H".into()),
                RichTextAction::Seek(83.0),
                RichTextAction::SearchHashtag("#petitplanet".into()),
                RichTextAction::OpenUrl("https://example.com/a#frag".into()),
            ]
        );
    }

    #[test]
    fn player_tabs_share_width_and_preserve_room_for_controls() {
        assert_eq!(super::player_tab_width(1200.0, 1, 6.0), 264.0);
        assert_eq!(super::player_tab_width(612.0, 3, 6.0), 200.0);
        assert_eq!(super::player_tab_width(360.0, 8, 6.0), 158.0);
    }

    #[test]
    fn tab_bar_overflow_arrows_and_reveal_math_never_oscillate() {
        // Fits without arrows (450 <= 500 - 34 = 466)
        let (arrows, max_w) =
            super::compute_tab_bar_scroll_layout(500.0, 34.0, 450.0, 26.0, 6.0);
        assert!(!arrows);
        assert_eq!(max_w, 466.0);

        // Overflows (480 > 466) -> arrows appear and shrink viewport by 2 * (26 + 6) = 64
        let (arrows, max_w) =
            super::compute_tab_bar_scroll_layout(500.0, 34.0, 480.0, 26.0, 6.0);
        assert!(arrows);
        assert_eq!(max_w, 402.0);

        // Closing a tab brings content back to 430 (<= 466) -> arrows turn off cleanly
        let (arrows, max_w) =
            super::compute_tab_bar_scroll_layout(500.0, 34.0, 430.0, 26.0, 6.0);
        assert!(!arrows);
        assert_eq!(max_w, 466.0);

        // Reveal an offscreen tab to the right and to the left
        assert_eq!(
            super::scroll_target_to_reveal_span(0.0, 400.0, 200.0, 460.0, 580.0, 8.0),
            188.0
        );
        assert_eq!(
            super::scroll_target_to_reveal_span(188.0, 400.0, 200.0, 20.0, 140.0, 8.0),
            12.0
        );

        // Reorder midpoint checks with asymmetric tab widths (wide Tab 0 vs narrow Tab 1)
        let rects = vec![
            (0, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(200.0, 28.0))),
            (1, egui::Rect::from_min_max(egui::pos2(206.0, 0.0), egui::pos2(306.0, 28.0))),
            (2, egui::Rect::from_min_max(egui::pos2(312.0, 0.0), egui::pos2(452.0, 28.0))),
        ];
        // Dragging Tab 1 left past Tab 0's midpoint (100.0) swaps left; before midpoint stays
        assert_eq!(super::compute_tab_reorder_target(1, 105.0, &rects), None);
        assert_eq!(super::compute_tab_reorder_target(1, 95.0, &rects), Some(0));
        // Dragging Tab 1 right past Tab 2's midpoint (382.0) swaps right
        assert_eq!(super::compute_tab_reorder_target(1, 380.0, &rects), None);
        assert_eq!(super::compute_tab_reorder_target(1, 385.0, &rects), Some(2));
    }

    #[test]
    fn fullscreen_live_chat_layout_clamps_and_fills_viewport() {
        assert_eq!(super::fullscreen_live_chat_layout(600.0, None), None);

        let (v1080, s1080, c1080) = super::fullscreen_live_chat_layout(1920.0, None).unwrap();
        assert_eq!((v1080, s1080, c1080), (1494.0, 6.0, 420.0));
        assert_eq!(v1080 + s1080 + c1080, 1920.0);

        let (v720, s720, c720) = super::fullscreen_live_chat_layout(1280.0, None).unwrap();
        assert_eq!(c720, 320.0);
        assert_eq!(v720 + s720 + c720, 1280.0);

        let (_, _, c_max) = super::fullscreen_live_chat_layout(1920.0, Some(900.0)).unwrap();
        assert_eq!(c_max, 560.0);
        let (_, _, c_min) = super::fullscreen_live_chat_layout(1920.0, Some(100.0)).unwrap();
        assert_eq!(c_min, 280.0);
    }

    #[test]
    fn slices_rich_text_with_emotes_restoring_shortcuts() {
        assert_eq!(
            slice_rich_text_with_emotes("hello world", 0, 5, &[]),
            "hello"
        );
        let emotes = [(7usize, ":cool-cat:", "https://example.com/cat.png")];
        assert_eq!(
            slice_rich_text_with_emotes("Mantap \u{00A0} banget!", 0, 15, &emotes),
            "Mantap :cool-cat: banget"
        );
        assert_eq!(
            slice_rich_text_with_emotes("Mantap \u{00A0} banget!", 0, 6, &emotes),
            "Mantap"
        );
    }
}
