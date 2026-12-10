use std::time::{Duration, Instant};

use egui::{
    Align, Align2, Color32, CursorIcon, Frame, Layout, Margin, Rect, RichText,
    ScrollArea, Sense, Stroke, Vec2, pos2, vec2,
};

use crate::ai_cut::AiCutPreset;
use crate::autocut::{AutoCutKind, AutoCutMode, AutoCutPreset, AutoCutSource};
use crate::backend::Request;
use crate::model::{LiveChatKind, LiveChatRun, VideoItem, WatchData};
use crate::theme::{self, icon};
use crate::ui::cards::{
    GridAction, clamp_two_lines, draw_avatar, draw_thumbnail,
    draw_video_context_menu, icon_circle_button, join_meta,
};
use crate::ui::emoji::{EmojiPick, draw_emoji_picker_panel};
use crate::ui::state::{Page, SettingsTab};
use crate::ui::{HudIcon, RightTab, YtApp, format_duration};

impl YtApp {
    pub(super) fn draw_comments(&mut self, ui: &mut egui::Ui, w: &crate::model::WatchData) {
        self.draw_comments_header(ui, w, false);
        ui.add_space(8.0);
        self.draw_comment_composer(ui, w);
        self.draw_comments_list(ui, w);
    }

    pub(super) fn draw_comments_header(
        &mut self,
        ui: &mut egui::Ui,
        w: &crate::model::WatchData,
        show_close_shorts: bool,
    ) {
        let mut load_sort: Option<(usize, String)> = None;
        let compact = show_close_shorts;
        let title_text = if self.comments.is_empty() {
            "Comments".to_owned()
        } else {
            format!("Comments ({})", self.comments.len())
        };
        let stack_sort_row = compact && ui.available_width() < 380.0;

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(&title_text)
                    .font(theme::semibold(if compact { 15.0 } else { 16.0 })),
            );
            if !stack_sort_row && !self.comment_sort_options.is_empty() {
                ui.add_space(if compact { 4.0 } else { 8.0 });
                for (idx, (label, tok)) in self.comment_sort_options.iter().enumerate() {
                    let active = idx == self.selected_comment_sort;
                    let (fill, col) = if active {
                        (Color32::from_rgb(241, 241, 241), Color32::from_rgb(15, 15, 15))
                    } else {
                        (theme::CHIP, theme::TEXT)
                    };
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(label)
                                    .font(theme::medium(if compact { 11.5 } else { 12.0 }))
                                    .color(col),
                            )
                            .fill(fill)
                            .corner_radius(8),
                        )
                        .clicked()
                        && !active
                    {
                        load_sort = Some((idx, tok.clone()));
                    }
                }
            }
            if self.comments_loading {
                ui.add_space(6.0);
                ui.spinner();
            }
            if show_close_shorts {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_circle_button(ui, icon::X, 15.0, "Close comments") {
                        self.shorts_comments_open = false;
                    }
                });
            }
        });
        if stack_sort_row && !self.comment_sort_options.is_empty() {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for (idx, (label, tok)) in self.comment_sort_options.iter().enumerate() {
                    let active = idx == self.selected_comment_sort;
                    let (fill, col) = if active {
                        (Color32::from_rgb(241, 241, 241), Color32::from_rgb(15, 15, 15))
                    } else {
                        (theme::CHIP, theme::TEXT)
                    };
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(label)
                                    .font(theme::medium(11.5))
                                    .color(col),
                            )
                            .fill(fill)
                            .corner_radius(8),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                        && !active
                    {
                        load_sort = Some((idx, tok.clone()));
                    }
                }
            });
        }
        if let Some((idx, tok)) = load_sort {
            self.selected_comment_sort = idx;
            self.comments.clear();
            self.comments_next_token = None;
            self.comments_loading = true;
            let _ = self.backend.tx.send(Request::LoadComments {
                video_id: w.id.clone(),
                continuation: tok,
                append: false,
            });
        }
    }

    fn merged_comment_emotes(&self) -> Vec<crate::model::LiveChatEmote> {
        let mut out = self.comment_emotes.clone();
        for em in &self.yt_global_emotes {
            if !out.iter().any(|x| x.emoji_id == em.emoji_id) {
                out.push(em.clone());
            }
        }
        out
    }

    pub(super) fn comment_emoji_picker_is_open(&self, ctx: &egui::Context, video_id: &str) -> bool {
        let picker_id = egui::Id::unique(("watch_comment_emoji", video_id));
        ctx.data(|d| d.get_temp::<(bool, u8, String)>(picker_id))
            .is_some_and(|(open, _, _)| open)
    }

    pub(super) fn draw_comment_composer(&mut self, ui: &mut egui::Ui, w: &crate::model::WatchData) {
        self.draw_comment_composer_with_picker_pos(ui, w, false, 172.0);
    }

    pub(super) fn draw_comment_composer_with_picker_pos(
        &mut self,
        ui: &mut egui::Ui,
        w: &crate::model::WatchData,
        picker_above: bool,
        picker_scroll_h: f32,
    ) {
        if !self.signed_in {
            return;
        }
        let Some(params) = self.comment_create_params.clone() else {
            return;
        };
        let picker_emotes = self.merged_comment_emotes();
        let picker_id = egui::Id::unique(("watch_comment_emoji", &w.id));
        let (mut picker_open, mut picker_tab, mut picker_search) = ui
            .ctx()
            .data(|d| d.get_temp::<(bool, u8, String)>(picker_id))
            .unwrap_or((false, 0, String::new()));

        if picker_open && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            picker_open = false;
        }

        if picker_above && picker_open {
            if let Some(pick) = draw_emoji_picker_panel(
                ui,
                "watch_comment_emoji_picker",
                &picker_emotes,
                &mut picker_tab,
                &mut picker_search,
                picker_scroll_h,
            ) {
                apply_emoji_pick(&mut self.comment_draft, pick, true);
            }
            ui.add_space(6.0);
        }

        let enter_pressed_no_shift = ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.shift);
        let mut submit = false;
        ui.horizontal_top(|ui| {
            let btn_w = if picker_above { 76.0 } else { 82.0 };
            let input_w = (ui.available_width() - (btn_w + 46.0)).max(84.0);
            Frame::new()
                .fill(Color32::from_rgb(20, 20, 24))
                .stroke(Stroke::new(1.0, Color32::from_white_alpha(26)))
                .corner_radius(10)
                .inner_margin(Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    let inner_w = (input_w - 16.0).max(68.0);
                    ui.set_width(inner_w);
                    if picker_above {
                        ScrollArea::vertical()
                            .id_salt(("shorts_comment_draft_scroll", &w.id))
                            .max_height(38.0)
                            .show(ui, |ui| {
                                let te_out = draw_inline_emote_text_edit(
                                    ui,
                                    &mut self.comment_draft,
                                    &picker_emotes,
                                    inner_w,
                                    "Add a comment...",
                                );
                                if te_out.response.changed() {
                                    collapse_typed_emotes_to_pua(
                                        &mut self.comment_draft,
                                        &picker_emotes,
                                    );
                                }
                                if te_out.response.has_focus() && enter_pressed_no_shift {
                                    submit = true;
                                }
                            });
                    } else {
                        let te_out = draw_inline_emote_text_edit(
                            ui,
                            &mut self.comment_draft,
                            &picker_emotes,
                            inner_w,
                            "Add a comment...",
                        );
                        if te_out.response.changed() {
                            collapse_typed_emotes_to_pua(&mut self.comment_draft, &picker_emotes);
                        }
                        if te_out.response.has_focus() && enter_pressed_no_shift {
                            submit = true;
                        }
                    }
                });
            if draw_emoji_toggle_button(ui, picker_open, "Add emoji") {
                picker_open = !picker_open;
            }
            let can_post = !self.comment_draft.trim().is_empty();
            if ui
                .add_enabled(
                    can_post,
                    egui::Button::new(
                        RichText::new("Comment")
                            .font(theme::semibold(12.5))
                            .color(if can_post {
                                Color32::from_rgb(15, 15, 15)
                            } else {
                                theme::TEXT_DIM
                            }),
                    )
                    .fill(if can_post {
                        theme::YT_BLUE
                    } else {
                        theme::CHIP
                    })
                    .corner_radius(16)
                    .min_size(Vec2::new(btn_w, 32.0)),
                )
                .clicked()
            {
                submit = true;
            }
        });

        if !picker_above && picker_open {
            ui.add_space(6.0);
            if let Some(pick) = draw_emoji_picker_panel(
                ui,
                "watch_comment_emoji_picker",
                &picker_emotes,
                &mut picker_tab,
                &mut picker_search,
                172.0,
            ) {
                apply_emoji_pick(&mut self.comment_draft, pick, true);
            }
        }

        if submit {
            let expanded = expand_pua_draft_for_send(&self.comment_draft, &picker_emotes);
            let body = expanded.trim().to_owned();
            if !body.is_empty() {
                let reload_tok = self
                    .comment_sort_options
                    .get(self.selected_comment_sort)
                    .map(|(_, t)| t.clone())
                    .or_else(|| w.comments_token.clone());
                let _ = self.backend.tx.send(Request::PostComment {
                    video_id: w.id.clone(),
                    text: body,
                    params,
                    reload_continuation: reload_tok,
                });
                self.comment_draft.clear();
                picker_open = false;
            }
        }

        ui.ctx()
            .data_mut(|d| d.insert_temp(picker_id, (picker_open, picker_tab, picker_search)));
        ui.add_space(6.0);
    }

    pub(super) fn draw_comments_list(&mut self, ui: &mut egui::Ui, w: &crate::model::WatchData) {
        let dur_limit = if self.playback.duration > 0.0 {
            self.playback.duration
        } else {
            w.duration_secs
        };
        let max_seek = (!w.is_live && dur_limit > 0.0).then_some(dur_limit);
        let backend_tx = self.backend.tx.clone();
        let comment_emotes = self.merged_comment_emotes();
        let text_action = draw_comments_thread_ui(
            ui,
            &w.id,
            self.signed_in,
            &mut self.comments,
            &mut self.comments_loading,
            &mut self.comments_next_token,
            None,
            &mut String::new(),
            None,
            &mut self.comment_reply_target_id,
            &mut self.comment_reply_target_author,
            &mut self.comment_reply_draft,
            &comment_emotes,
            &backend_tx,
            max_seek,
            "Comments are unavailable for this video.",
            w.comments_token.clone(),
            false,
        );
        if let Some(action) = text_action {
            self.handle_rich_text_action(ui.ctx(), action);
        }
    }

    pub(in crate::ui) fn draw_post_comments_section(
        &mut self,
        ui: &mut egui::Ui,
        post_id: &str,
    ) {
        let backend_tx = self.backend.tx.clone();
        let create_params = self.post_comment_create_params.clone();
        let comment_emotes = self.yt_global_emotes.clone();
        if let Some(action) = draw_comments_thread_ui(
            ui,
            post_id,
            self.signed_in,
            &mut self.post_comments,
            &mut self.post_comments_loading,
            &mut self.post_comments_next_token,
            create_params.as_deref(),
            &mut self.post_comment_draft,
            None,
            &mut self.post_reply_target_id,
            &mut self.post_reply_target_author,
            &mut self.post_reply_draft,
            &comment_emotes,
            &backend_tx,
            None,
            "No comments yet.",
            None,
            true,
        ) {
            self.handle_rich_text_action(ui.ctx(), action);
        }
    }

    pub(super) fn draw_related_panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, own_scroll: bool) {
        let Some(w) = self.watch.as_ref() else {
            return;
        };
        let is_live = w.is_live;
        let has_chat = w.live_chat_token.is_some() || !self.live_chat.is_empty();
        let has_queue = !self.queue.is_empty();
        let has_transcript = !w.id.starts_with("local:")
            && (w.transcript_params.is_some() || !w.captions.is_empty());
        let mut load_transcript = false;
        if has_chat || has_queue || has_transcript {
            let draw_panel_tab = |ui: &mut egui::Ui, label: &str, selected: bool| -> bool {
                let font = theme::semibold(12.5);
                let text_col = if selected {
                    Color32::WHITE
                } else {
                    theme::TEXT_DIM
                };
                let galley = ui.painter().layout_no_wrap(label.to_owned(), font, text_col);
                let tab_w = (galley.size().x + 18.0).ceil();
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(tab_w, 28.0), Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let fill = if selected {
                    theme::YT_BLUE.gamma_multiply(0.26)
                } else if resp.hovered() {
                    Color32::from_white_alpha(22)
                } else {
                    Color32::from_white_alpha(10)
                };
                ui.painter().rect_filled(rect, 8.0, fill);
                if selected {
                    ui.painter().rect_stroke(
                        rect,
                        8.0,
                        Stroke::new(1.0, theme::YT_BLUE.gamma_multiply(0.55)),
                        egui::StrokeKind::Inside,
                    );
                }
                let text_pos = pos2(
                    rect.center().x - galley.size().x * 0.5,
                    rect.center().y - galley.size().y * 0.5,
                );
                ui.painter().galley(
                    text_pos,
                    galley,
                    if selected || resp.hovered() {
                        Color32::WHITE
                    } else {
                        theme::TEXT_DIM
                    },
                );
                resp.clicked()
            };
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                if draw_panel_tab(ui, "Up Next", self.right_tab == RightTab::UpNext) {
                    self.right_tab = RightTab::UpNext;
                }
                if has_queue
                    && draw_panel_tab(
                        ui,
                        &format!("Queue ({})", self.queue.len()),
                        self.right_tab == RightTab::Queue,
                    )
                {
                    self.right_tab = RightTab::Queue;
                }
                if has_chat
                    && draw_panel_tab(
                        ui,
                        if is_live { "Live Chat" } else { "Chat Replay" },
                        self.right_tab == RightTab::LiveChat,
                    )
                {
                    self.right_tab = RightTab::LiveChat;
                }
                if has_transcript
                    && draw_panel_tab(ui, "Transcript", self.right_tab == RightTab::Transcript)
                {
                    self.right_tab = RightTab::Transcript;
                    if self.transcript.is_empty() && !self.transcript_loading {
                        load_transcript = true;
                    }
                }
            });
            ui.add_space(8.0);
        } else {
            ui.label(RichText::new("Up Next").font(theme::semibold(15.5)));
            ui.add_space(8.0);
        }

        if load_transcript {
            self.request_transcript(None);
        }
        if has_transcript && self.right_tab == RightTab::Transcript {
            crate::diag::set_ui_subphase(crate::diag::UiSubPhase::WatchRelatedTranscript);
            self.draw_transcript_panel(ui, ctx);
            return;
        }
        let Some(w) = self.watch.as_ref() else {
            return;
        };

        if has_queue && self.right_tab == RightTab::Queue {
            crate::diag::set_ui_subphase(crate::diag::UiSubPhase::WatchRelatedQueue);
            let mut clear_queue = false;
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), 26.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.label(
                        RichText::new(format!("{} queued", self.queue.len()))
                            .font(theme::semibold(12.5))
                            .color(theme::TEXT_DIM),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let (crect, cresp) =
                            ui.allocate_exact_size(Vec2::new(66.0, 26.0), Sense::click());
                        let chov = ui
                            .ctx()
                            .animate_bool_with_time(cresp.id, cresp.hovered(), 0.12);
                        if cresp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        ui.painter().rect_filled(
                            crect,
                            8.0,
                            theme::lerp_color(theme::CHIP, theme::CHIP_HOVER, chov),
                        );
                        theme::draw_icon_centered(
                            ui.painter(),
                            pos2(crect.left() + 15.0, crect.center().y),
                            icon::TRASH_2,
                            12.5,
                            theme::TEXT,
                        );
                        ui.painter().text(
                            pos2(crect.left() + 26.0, crect.center().y),
                            Align2::LEFT_CENTER,
                            "Clear",
                            theme::medium(12.0),
                            theme::TEXT,
                        );
                        if cresp.clicked() {
                            clear_queue = true;
                        }

                        if self.signed_in {
                            let (srect, sresp) =
                                ui.allocate_exact_size(Vec2::new(64.0, 26.0), Sense::click());
                            let shov = ui
                                .ctx()
                                .animate_bool_with_time(sresp.id, sresp.hovered(), 0.12);
                            if sresp.hovered() {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            let sfill = if self.save_queue_open {
                                theme::YT_BLUE.gamma_multiply(0.22)
                            } else {
                                theme::lerp_color(theme::CHIP, theme::CHIP_HOVER, shov)
                            };
                            let scol = if self.save_queue_open {
                                theme::YT_BLUE
                            } else {
                                theme::TEXT
                            };
                            ui.painter().rect_filled(srect, 8.0, sfill);
                            theme::draw_icon_centered(
                                ui.painter(),
                                pos2(srect.left() + 15.0, srect.center().y),
                                icon::LIST_PLUS,
                                13.0,
                                scol,
                            );
                            ui.painter().text(
                                pos2(srect.left() + 27.0, srect.center().y),
                                Align2::LEFT_CENTER,
                                "Save",
                                theme::medium(12.0),
                                scol,
                            );
                            if sresp.on_hover_text("Save queue as playlist").clicked() {
                                self.save_queue_open = !self.save_queue_open;
                                if self.save_queue_open && self.save_queue_title.is_empty() {
                                    self.save_queue_title = "Saved Queue".to_owned();
                                }
                            }
                        }
                    });
                },
            );
            if clear_queue {
                self.queue.clear();
                self.active_mix_id = None;
                self.active_mix_title.clear();
                self.active_mix_continuation = None;
                self.active_mix_loading = false;
                self.queue_drag_idx = None;
                self.queue_drag_origin = None;
                self.queue_drag_active = false;
                self.save_queue_open = false;
                self.persist_queue();
                self.right_tab = RightTab::UpNext;
                return;
            }
            if self.active_mix_id.is_some() {
                ui.add_space(4.0);
                Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(36, 48, 78, 130))
                    .stroke(Stroke::new(1.0, theme::YT_BLUE.gamma_multiply(0.35)))
                    .corner_radius(8)
                    .inner_margin(Margin::symmetric(8, 5))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            theme::draw_icon(ui, icon::RADIO, 13.5, theme::YT_BLUE);
                            ui.add_space(4.0);
                            let lbl = if self.active_mix_title.is_empty() {
                                "Mix Radio · Auto-refill".to_owned()
                            } else {
                                format!("{} · Auto-refill", self.active_mix_title)
                            };
                            ui.add(
                                egui::Label::new(
                                    RichText::new(lbl)
                                        .font(theme::medium(11.5))
                                        .color(Color32::WHITE),
                                )
                                .truncate(),
                            );
                            if self.active_mix_loading {
                                ui.spinner();
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if icon_circle_button(ui, icon::X, 11.5, "Stop Mix auto-refill") {
                                    self.active_mix_id = None;
                                    self.active_mix_continuation = None;
                                    self.active_mix_loading = false;
                                }
                            });
                        });
                    });
            }
            if self.save_queue_open && self.signed_in {
                ui.add_space(6.0);
                Frame::new()
                    .fill(theme::SURFACE)
                    .stroke(Stroke::new(1.0, theme::BORDER))
                    .corner_radius(10)
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let input_w = (ui.available_width() - 92.0).max(90.0);
                            let te = ui.add_sized(
                                Vec2::new(input_w, 28.0),
                                egui::TextEdit::singleline(&mut self.save_queue_title)
                                    .hint_text("Playlist title..."),
                            );
                            let submit = ui
                                .add_sized(
                                    Vec2::new(56.0, 28.0),
                                    egui::Button::new(
                                        RichText::new("Save")
                                            .font(theme::semibold(12.0))
                                            .color(Color32::from_rgb(15, 15, 15)),
                                    )
                                    .fill(theme::YT_BLUE)
                                    .corner_radius(7),
                                )
                                .clicked()
                                || (te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                            if submit {
                                let title = self.save_queue_title.trim().to_owned();
                                if !title.is_empty() {
                                    let mut seen = std::collections::HashSet::new();
                                    let mut video_ids = Vec::new();
                                    for item in &self.queue {
                                        if !item.id.starts_with("local:")
                                            && seen.insert(item.id.clone())
                                        {
                                            video_ids.push(item.id.clone());
                                        }
                                    }
                                    if !video_ids.is_empty() {
                                        let _ = self.backend.tx.send(Request::CreatePlaylist {
                                            title,
                                            description: None,
                                            privacy: self.save_queue_privacy,
                                            video_ids,
                                        });
                                        self.save_queue_title.clear();
                                        self.save_queue_open = false;
                                    } else {
                                        self.toast("No YouTube videos in queue to save");
                                    }
                                }
                            }
                            if icon_circle_button(ui, icon::X, 13.0, "Cancel") {
                                self.save_queue_open = false;
                            }
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Visibility:")
                                    .font(theme::regular(11.0))
                                    .color(theme::TEXT_DIM),
                            );
                            for vis in crate::model::PlaylistPrivacy::ALL {
                                let selected = self.save_queue_privacy == vis;
                                if ui
                                    .selectable_label(
                                        selected,
                                        RichText::new(vis.label())
                                            .font(theme::semibold(11.0))
                                            .color(if selected {
                                                theme::YT_BLUE
                                            } else {
                                                theme::TEXT_DIM
                                            }),
                                    )
                                    .clicked()
                                {
                                    self.save_queue_privacy = vis;
                                }
                            }
                        });
                    });
            }
            ui.add_space(6.0);
            let q_items = self.queue.clone();
            let mut play_idx = None;
            let mut remove_idx = None;
            let mut move_top_idx = None;
            let mut queue_reordered = false;
            let mut row_rects: Vec<(usize, Rect)> = Vec::with_capacity(q_items.len());
            let (prim_pressed, prim_down, ptr_pos) = ui.ctx().input(|i| {
                (
                    i.pointer.primary_pressed(),
                    i.pointer.primary_down(),
                    i.pointer.interact_pos(),
                )
            });
            let q_da = crate::ui::cards::read_dearrow_overlay(ctx);
            ScrollArea::vertical().id_salt("queue_scroll").show(ui, |ui| {
                for (qi, item) in q_items.iter().enumerate() {
                    let (row_rect, row_resp) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 82.0),
                        Sense::click_and_drag(),
                    );
                    if ui.is_rect_visible(row_rect) && q_da.should_request(item) {
                        crate::ui::cards::record_dearrow_miss(ctx, &item.id);
                    }
                    let (q_title, _) = q_da.title(&item.id, &item.title);
                    let q_thumb = q_da.thumbnail(&item.id, &item.thumbnail_url);
                    row_rects.push((qi, row_rect));

                    let inner = row_rect.shrink(6.0);
                    let num_w = 18.0;
                    let remove_w = 28.0;
                    let x_rect = Rect::from_center_size(
                        pos2(inner.right() - remove_w * 0.5, inner.center().y),
                        Vec2::splat(remove_w),
                    );
                    if prim_pressed
                        && ptr_pos.is_some_and(|p| row_rect.contains(p) && !x_rect.contains(p))
                    {
                        self.queue_drag_idx = Some(qi);
                        self.queue_drag_origin = ptr_pos.map(|p| (p, Instant::now()));
                        self.queue_drag_active = false;
                    }
                    let is_dragging = self.queue_drag_idx == Some(qi) && self.queue_drag_active;
                    let hover_t = ui
                        .ctx()
                        .animate_bool_with_time(row_resp.id, row_resp.hovered(), 0.12);
                    if is_dragging {
                        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                    } else if row_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }

                    let row_fill = if is_dragging {
                        theme::CHIP
                    } else if hover_t > 0.01 {
                        theme::SURFACE.gamma_multiply(hover_t)
                    } else {
                        Color32::TRANSPARENT
                    };
                    if row_fill != Color32::TRANSPARENT {
                        ui.painter().rect_filled(row_rect, 10.0, row_fill);
                    }
                    if is_dragging {
                        ui.painter().rect_stroke(
                            row_rect,
                            10.0,
                            Stroke::new(1.5, theme::YT_BLUE),
                            egui::StrokeKind::Inside,
                        );
                    }

                    let thumb_w = 122.0;
                    let thumb_h = 68.0;
                    let idx_pos = pos2(inner.left() + num_w * 0.5, inner.center().y);
                    ui.painter().text(
                        idx_pos,
                        Align2::CENTER_CENTER,
                        format!("{}", qi + 1),
                        theme::semibold(11.5),
                        if qi == 0 {
                            theme::YT_BLUE
                        } else {
                            theme::TEXT_DIM
                        },
                    );

                    let thumb_rect = Rect::from_min_size(
                        pos2(inner.left() + num_w + 4.0, inner.center().y - thumb_h * 0.5),
                        Vec2::new(thumb_w, thumb_h),
                    );
                    let mut thumb_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(thumb_rect)
                            .layout(Layout::left_to_right(Align::Center)),
                    );
                    draw_thumbnail(
                        &mut thumb_ui,
                        q_thumb,
                        &item.duration_text,
                        Vec2::new(thumb_w, thumb_h),
                        7.0,
                        item.watched_percent,
                    );

                    let x_resp = ui.interact(
                        x_rect,
                        ui.scope_id().with(("q_rm", qi, &item.id)),
                        Sense::click(),
                    );
                    let x_hov = ui
                        .ctx()
                        .animate_bool_with_time(x_resp.id, x_resp.hovered(), 0.12);
                    if x_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if x_hov > 0.01 {
                        ui.painter().circle_filled(
                            x_rect.center(),
                            13.0,
                            Color32::from_white_alpha((26.0 * x_hov) as u8),
                        );
                    }
                    theme::draw_icon_centered(
                        ui.painter(),
                        x_rect.center(),
                        icon::X,
                        13.5,
                        if x_resp.hovered() {
                            Color32::WHITE
                        } else {
                            theme::TEXT_DIM
                        },
                    );
                    let x_hovered = x_resp.hovered();
                    if x_resp.on_hover_text("Remove from queue").clicked() {
                        remove_idx = Some(qi);
                    }

                    let text_rect = Rect::from_min_max(
                        pos2(thumb_rect.right() + 8.0, inner.top() + 8.0),
                        pos2(x_rect.left() - 6.0, inner.bottom() - 4.0),
                    );
                    let mut text_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(text_rect)
                            .layout(Layout::top_down(Align::LEFT)),
                    );
                    let tclip = text_ui.clip_rect().intersect(text_rect);
                    text_ui.set_clip_rect(tclip);
                    text_ui.spacing_mut().item_spacing.y = 4.0;
                    let clamped = clamp_two_lines(
                        &text_ui,
                        q_title,
                        theme::medium(12.5),
                        (text_rect.width() - 4.0).max(40.0),
                    );
                    text_ui.add(
                        egui::Label::new(
                            RichText::new(clamped)
                                .font(theme::medium(12.5))
                                .color(theme::TEXT),
                        )
                        .wrap(),
                    );
                    text_ui.add(
                        egui::Label::new(
                            RichText::new(&item.channel)
                                .font(theme::regular(11.5))
                                .color(theme::TEXT_DIM),
                        )
                        .truncate(),
                    );

                    row_resp.context_menu(|ui| {
                        ui.set_width(204.0);
                        ui.set_max_width(204.0);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        if crate::ui::cards::draw_menu_action_row(ui, icon::PLAY, "Play now", false)
                        {
                            play_idx = Some(qi);
                            ui.close();
                        }
                        if qi > 0
                            && crate::ui::cards::draw_menu_action_row(
                                ui,
                                icon::CHEVRON_UP,
                                "Move to top",
                                false,
                            )
                        {
                            move_top_idx = Some(qi);
                            ui.close();
                        }
                        crate::ui::cards::draw_menu_divider(ui);
                        if crate::ui::cards::draw_menu_action_row(
                            ui,
                            icon::TRASH_2,
                            "Remove from queue",
                            true,
                        ) {
                            remove_idx = Some(qi);
                            ui.close();
                        }
                    });
                    if row_resp.clicked() && !x_hovered && !self.queue_drag_active {
                        play_idx = Some(qi);
                    }
                    ui.add_space(4.0);
                }
            });

            // Live left-click hold & drag reordering across Queue items
            if prim_down {
                if let (Some(drag_i), Some(pos)) = (self.queue_drag_idx, ptr_pos) {
                    if !self.queue_drag_active {
                        if let Some((orig, started_at)) = self.queue_drag_origin {
                            if orig.distance(pos) >= 6.0
                                || started_at.elapsed() >= Duration::from_millis(180)
                            {
                                self.queue_drag_active = true;
                            } else {
                                ui.ctx().request_repaint_after(Duration::from_millis(30));
                            }
                        }
                    }
                    if self.queue_drag_active {
                        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                        if let Some(&(target_i, _)) = row_rects.iter().find(|&&(i, r)| {
                            i != drag_i && pos.y >= r.top() + 4.0 && pos.y <= r.bottom() - 4.0
                        }) {
                            if drag_i < self.queue.len() && target_i < self.queue.len() {
                                let moved = self.queue.remove(drag_i);
                                self.queue.insert(target_i, moved);
                                self.queue_drag_idx = Some(target_i);
                                queue_reordered = true;
                            }
                        }
                    }
                }
            } else if self.queue_drag_idx.is_some() || self.queue_drag_active {
                self.queue_drag_idx = None;
                self.queue_drag_origin = None;
                self.queue_drag_active = false;
            }

            if queue_reordered {
                self.persist_queue();
            }
            if let Some(i) = move_top_idx {
                if i < self.queue.len() {
                    let item = self.queue.remove(i);
                    self.queue.insert(0, item);
                    self.persist_queue();
                }
            }
            if let Some(i) = remove_idx {
                self.queue.remove(i);
                self.queue_drag_idx = None;
                self.queue_drag_origin = None;
                self.queue_drag_active = false;
                self.persist_queue();
                if self.queue.is_empty() {
                    self.right_tab = RightTab::UpNext;
                }
            } else if let Some(i) = play_idx {
                let next = self.queue.remove(i);
                self.queue_drag_idx = None;
                self.queue_drag_origin = None;
                self.queue_drag_active = false;
                self.persist_queue();
                self.maybe_refill_mix_queue();
                self.open_video(next);
            }
            return;
        }

        if has_chat && self.right_tab == RightTab::LiveChat {
            crate::diag::set_ui_subphase(crate::diag::UiSubPhase::WatchRelatedLiveChat);
            let can_send = !self.live_chat_is_replay
                && self.signed_in
                && self.live_chat_send_params.is_some();
            let show_restricted_bar = !can_send
                && !self.live_chat_is_replay
                && (!self.signed_in
                    || self.live_chat_restricted_msg.is_some()
                    || !self.live_chat.is_empty());
            let draft_lines = self.live_chat_draft.lines().count().clamp(1, 4) as f32;
            let draft_wrap_est =
                ((self.live_chat_draft.chars().count() as f32 / 34.0).ceil()).clamp(1.0, 4.0);
            let restricted_is_detailed = self
                .live_chat_restricted_msg
                .as_deref()
                .is_some_and(|s| s.chars().count() > 36);
            let composer_h = if can_send {
                86.0 + (draft_lines.max(draft_wrap_est) - 1.0) * 16.0
            } else if show_restricted_bar {
                if restricted_is_detailed { 84.0 } else { 50.0 }
            } else {
                0.0
            };
            let mut switch_view_idx: Option<usize> = None;
            let mut live_poll_vote: Option<(usize, String, serde_json::Value)> = None;
            let mut live_poll_toast: Option<&'static str> = None;
            let mut toggle_poll_collapse = false;

            let frame_target_h = if own_scroll {
                ui.available_height().max(260.0)
            } else {
                520.0
            };
            Frame::new()
                .fill(theme::SURFACE)
                .stroke(Stroke::new(1.0, theme::BORDER))
                .corner_radius(12)
                .inner_margin(Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let inner_top = ui.cursor().top();
                    // 1. Live Chat Header: Top Chat / Live Chat selector + Viewer Membership Badge
                    let active_view_title = self
                        .live_chat_view_options
                        .iter()
                        .find(|o| o.selected)
                        .map(|o| o.title.clone())
                        .unwrap_or_else(|| {
                            if self.live_chat_is_replay {
                                "Chat replay".to_owned()
                            } else {
                                "Top chat".to_owned()
                            }
                        });
                    let has_view_opts = self.live_chat_view_options.len() > 1;
                    let mut view_btn_rect = Rect::NOTHING;
                    ui.horizontal(|ui| {
                        let lbl = if has_view_opts {
                            format!("{active_view_title}  {}", icon::CHEVRON_DOWN)
                        } else {
                            active_view_title.clone()
                        };
                        let vbtn = ui.add(
                            egui::Button::new(
                                RichText::new(lbl)
                                    .font(theme::semibold(13.0))
                                    .color(Color32::WHITE),
                            )
                            .fill(if self.live_chat_view_menu_open {
                                theme::CHIP_HOVER
                            } else {
                                Color32::TRANSPARENT
                            })
                            .corner_radius(8),
                        );
                        view_btn_rect = vbtn.rect;
                        if has_view_opts {
                            if vbtn.hovered() {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            if vbtn.clicked() {
                                self.live_chat_view_menu_open = !self.live_chat_view_menu_open;
                            }
                        }

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if self.live_chat_viewer_is_member == Some(true) {
                                let green = Color32::from_rgb(43, 166, 64);
                                Frame::new()
                                    .fill(Color32::from_rgba_unmultiplied(43, 166, 64, 34))
                                    .stroke(Stroke::new(
                                        1.0,
                                        Color32::from_rgba_unmultiplied(43, 166, 64, 110),
                                    ))
                                    .corner_radius(10)
                                    .inner_margin(Margin::symmetric(7, 2))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 4.0;
                                            if let Some(ref bu) = self.live_chat_viewer_badge_url {
                                                let img = egui::Image::new(bu)
                                                    .show_loading_spinner(false)
                                                    .fit_to_exact_size(vec2(13.0, 13.0));
                                                ui.add(img);
                                            } else {
                                                theme::draw_icon(ui, icon::SPARKLES, 11.0, green);
                                            }
                                            ui.label(
                                                RichText::new("Member")
                                                    .font(theme::semibold(11.0))
                                                    .color(Color32::from_rgb(120, 232, 148)),
                                            );
                                        });
                                    });
                            }
                        });
                    });

                    // View selector dropdown overlay (Top chat vs Live chat)
                    if self.live_chat_view_menu_open && has_view_opts {
                        let pop_pos = pos2(view_btn_rect.left(), view_btn_rect.bottom() + 4.0);
                        let pop_w = ui.available_width().clamp(230.0, 310.0);
                        let area_resp = egui::Area::new(egui::Id::unique("live_chat_view_menu"))
                            .fixed_pos(pop_pos)
                            .order(egui::Order::Foreground)
                            .show(ctx, |ui| {
                                Frame::new()
                                    .fill(Color32::from_rgb(28, 28, 32))
                                    .stroke(Stroke::new(1.0, Color32::from_white_alpha(28)))
                                    .corner_radius(10)
                                    .shadow(egui::epaint::Shadow {
                                        offset: [0, 6],
                                        blur: 18,
                                        spread: 1,
                                        color: Color32::from_black_alpha(180),
                                    })
                                    .inner_margin(Margin::same(6))
                                    .show(ui, |ui| {
                                        ui.set_width(pop_w);
                                        for (i, opt) in self.live_chat_view_options.iter().enumerate()
                                        {
                                            let row_h = if opt.subtitle.is_empty() { 34.0 } else { 52.0 };
                                            let (r, resp) = ui.allocate_exact_size(
                                                vec2(pop_w, row_h),
                                                Sense::click(),
                                            );
                                            if resp.hovered() {
                                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                            }
                                            let bg = if opt.selected {
                                                Color32::from_white_alpha(24)
                                            } else if resp.hovered() {
                                                Color32::from_white_alpha(14)
                                            } else {
                                                Color32::TRANSPARENT
                                            };
                                            if bg != Color32::TRANSPARENT {
                                                ui.painter().rect_filled(r, 7.0, bg);
                                            }
                                            let mut text_ui = ui.new_child(
                                                egui::UiBuilder::new()
                                                    .max_rect(r.shrink2(vec2(10.0, 6.0)))
                                                    .layout(Layout::top_down(Align::LEFT)),
                                            );
                                            text_ui.spacing_mut().item_spacing.y = 2.0;
                                            text_ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new(&opt.title)
                                                        .font(theme::semibold(12.5))
                                                        .color(Color32::WHITE),
                                                );
                                                if opt.selected {
                                                    ui.with_layout(
                                                        Layout::right_to_left(Align::Center),
                                                        |ui| {
                                                            theme::draw_icon(
                                                                ui,
                                                                icon::CHECK,
                                                                13.0,
                                                                theme::YT_BLUE,
                                                            );
                                                        },
                                                    );
                                                }
                                            });
                                            if !opt.subtitle.is_empty() {
                                                text_ui.label(
                                                    RichText::new(&opt.subtitle)
                                                        .font(theme::regular(11.0))
                                                        .color(theme::TEXT_DIM),
                                                );
                                            }
                                            if resp.clicked() {
                                                switch_view_idx = Some(i);
                                            }
                                        }
                                    });
                            });
                        let outside_click = ctx.input(|i| i.pointer.any_pressed())
                            && !area_resp.response.rect.contains(
                                ctx.input(|i| i.pointer.interact_pos().unwrap_or(pos2(-999.0, -999.0))),
                            )
                            && !view_btn_rect.contains(
                                ctx.input(|i| i.pointer.interact_pos().unwrap_or(pos2(-999.0, -999.0))),
                            );
                        if outside_click {
                            self.live_chat_view_menu_open = false;
                        }
                    }

                    ui.add_space(4.0);
                    let sep_y = ui.cursor().top();
                    ui.painter().line_segment(
                        [
                            pos2(ui.min_rect().left(), sep_y),
                            pos2(ui.min_rect().left() + ui.available_width(), sep_y),
                        ],
                        Stroke::new(1.0, Color32::from_white_alpha(18)),
                    );
                    ui.add_space(6.0);

                    // 1b. Pinned Live Chat Poll Card (if active)
                    if let Some(ref poll) = self.live_chat_poll {
                        let any_selected = poll.choices.iter().any(|c| c.selected);
                        Frame::new()
                            .fill(Color32::from_rgb(30, 30, 36))
                            .stroke(Stroke::new(1.0, Color32::from_white_alpha(24)))
                            .corner_radius(12)
                            .inner_margin(Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                // Poll Header: creator avatar + metadata + collapse toggle
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    if let Some(ref av) = poll.author_avatar_url {
                                        draw_avatar(ui, Some(av.as_str()), "Poll", 20.0);
                                    } else {
                                        theme::draw_icon(ui, icon::SPARKLES, 13.0, theme::YT_BLUE);
                                    }
                                    let hdr_txt = if !poll.metadata_text.is_empty() {
                                        poll.metadata_text.as_str()
                                    } else if poll.closed {
                                        "Live poll · Ended"
                                    } else {
                                        "Live poll"
                                    };
                                    ui.label(
                                        RichText::new(hdr_txt)
                                            .font(theme::medium(11.0))
                                            .color(theme::TEXT_DIM),
                                    );
                                    ui.with_layout(
                                        Layout::right_to_left(Align::Center),
                                        |ui| {
                                            let (crect, cresp) = ui.allocate_exact_size(
                                                vec2(22.0, 22.0),
                                                Sense::click(),
                                            );
                                            if cresp.hovered() {
                                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                                ui.painter().circle_filled(
                                                    crect.center(),
                                                    11.0,
                                                    Color32::from_white_alpha(20),
                                                );
                                            }
                                            theme::draw_icon_centered(
                                                ui.painter(),
                                                crect.center(),
                                                if self.live_chat_poll_collapsed {
                                                    icon::CHEVRON_DOWN
                                                } else {
                                                    icon::CHEVRON_UP
                                                },
                                                13.0,
                                                theme::TEXT_DIM,
                                            );
                                            if cresp
                                                .on_hover_text(if self.live_chat_poll_collapsed {
                                                    "Expand live poll"
                                                } else {
                                                    "Minimize live poll"
                                                })
                                                .clicked()
                                            {
                                                toggle_poll_collapse = true;
                                            }
                                        },
                                    );
                                });

                                if !self.live_chat_poll_collapsed {
                                    if !poll.question.is_empty() {
                                        ui.add_space(5.0);
                                        ui.label(
                                            RichText::new(&poll.question)
                                                .font(theme::semibold(13.0))
                                                .color(Color32::WHITE),
                                        );
                                    }
                                    ui.add_space(7.0);
                                    for (idx, choice) in poll.choices.iter().enumerate() {
                                        let can_vote = !poll.closed && !self.live_chat_is_replay;
                                        let (rect, resp) = ui.allocate_exact_size(
                                            vec2(ui.available_width(), 32.0),
                                            if can_vote { Sense::click() } else { Sense::hover() },
                                        );
                                        if can_vote && resp.hovered() {
                                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                        }
                                        let base_fill = if choice.selected {
                                            theme::YT_BLUE.gamma_multiply(0.18)
                                        } else if can_vote && resp.hovered() {
                                            Color32::from_rgb(52, 52, 60)
                                        } else {
                                            Color32::from_rgb(42, 42, 48)
                                        };
                                        let border_col = if choice.selected {
                                            theme::YT_BLUE.gamma_multiply(0.75)
                                        } else {
                                            Color32::from_white_alpha(26)
                                        };
                                        ui.painter().rect_filled(rect, 16.0, base_fill);

                                        let show_results = any_selected || poll.closed;
                                        if show_results {
                                            if let Some(ratio) = choice.vote_ratio {
                                                let fill_w = (rect.width() * ratio).max(0.0);
                                                if fill_w > 1.0 {
                                                    let bar_rect = Rect::from_min_size(
                                                        rect.min,
                                                        vec2(fill_w, rect.height()),
                                                    );
                                                    let bar_col = if choice.selected {
                                                        theme::YT_BLUE.gamma_multiply(0.32)
                                                    } else {
                                                        Color32::from_white_alpha(22)
                                                    };
                                                    ui.painter()
                                                        .with_clip_rect(rect)
                                                        .rect_filled(bar_rect, 16.0, bar_col);
                                                }
                                            }
                                        }
                                        ui.painter().rect_stroke(
                                            rect,
                                            16.0,
                                            Stroke::new(1.0, border_col),
                                            egui::StrokeKind::Inside,
                                        );

                                        // Right indicator: percentage (when voted/closed) + radio circle
                                        let radio_center = pos2(rect.right() - 16.0, rect.center().y);
                                        let pct_reserve =
                                            if show_results && !choice.vote_percentage.is_empty() {
                                                ui.painter().text(
                                                    pos2(radio_center.x - 14.0, rect.center().y),
                                                    Align2::RIGHT_CENTER,
                                                    &choice.vote_percentage,
                                                    theme::semibold(11.5),
                                                    if choice.selected {
                                                        Color32::WHITE
                                                    } else {
                                                        theme::TEXT_DIM
                                                    },
                                                );
                                                56.0
                                            } else {
                                                30.0
                                            };

                                        if choice.selected {
                                            ui.painter().circle_filled(
                                                radio_center,
                                                7.5,
                                                theme::YT_BLUE,
                                            );
                                            theme::draw_icon_centered(
                                                ui.painter(),
                                                radio_center,
                                                icon::CHECK,
                                                10.0,
                                                Color32::from_rgb(15, 15, 15),
                                            );
                                        } else {
                                            ui.painter().circle_stroke(
                                                radio_center,
                                                7.5,
                                                Stroke::new(1.3, Color32::from_white_alpha(110)),
                                            );
                                        }

                                        let text_max_w = (rect.width() - pct_reserve - 16.0).max(40.0);
                                        let galley = ui.fonts_mut(|f| {
                                            let mut job = egui::text::LayoutJob::single_section(
                                                choice.text.clone(),
                                                egui::TextFormat {
                                                    font_id: if choice.selected {
                                                        theme::semibold(12.0)
                                                    } else {
                                                        theme::medium(12.0)
                                                    },
                                                    color: Color32::WHITE,
                                                    ..Default::default()
                                                },
                                            );
                                            job.wrap.max_width = text_max_w;
                                            job.wrap.max_rows = 1;
                                            job.wrap.break_anywhere = true;
                                            f.layout_job(job)
                                        });
                                        let text_pos = pos2(
                                            rect.left() + 12.0,
                                            rect.center().y - galley.size().y * 0.5,
                                        );
                                        ui.painter()
                                            .with_clip_rect(rect)
                                            .galley(text_pos, galley, Color32::WHITE);

                                        if can_vote && resp.clicked() {
                                            if !self.signed_in {
                                                live_poll_toast =
                                                    Some("Sign in to vote in live polls");
                                            } else if choice.selected {
                                                // Already selected; avoid duplicate vote POSTs
                                            } else if let Some(ref vp) = choice.vote_payload {
                                                let ep = choice
                                                    .vote_endpoint
                                                    .clone()
                                                    .unwrap_or_else(|| {
                                                        "live_chat/live_chat_action".to_owned()
                                                    });
                                                live_poll_vote = Some((idx, ep, vp.clone()));
                                            } else {
                                                live_poll_toast =
                                                    Some("Voting is not available on this poll option");
                                            }
                                        }
                                        if idx + 1 < poll.choices.len() {
                                            ui.add_space(5.0);
                                        }
                                    }
                                }
                            });
                        ui.add_space(6.0);
                    }

                    // 2. Chat Messages Feed
                    // Measure exact height already consumed by the header + poll card above so the
                    // outer Live Chat frame stays steady and the composer never clips off the bottom
                    // when both a poll and the emoji picker are open in a compact window.
                    let used_above = (ui.cursor().top() - inner_top).max(0.0);
                    let inner_total_h = (frame_target_h - 18.0).max(220.0);
                    let avail_for_feed_and_picker =
                        (inner_total_h - used_above - composer_h - 10.0).max(100.0);
                    let picker_scroll_h = if can_send && self.live_chat_emote_picker_open {
                        let max_picker_total = (avail_for_feed_and_picker - 44.0).max(148.0);
                        (max_picker_total - 92.0).clamp(56.0, 164.0)
                    } else {
                        0.0
                    };
                    let feed_h = if can_send && self.live_chat_emote_picker_open {
                        (avail_for_feed_and_picker - (picker_scroll_h + 92.0)).max(44.0)
                    } else {
                        avail_for_feed_and_picker.max(120.0)
                    };
                    let metrics_id = ui.make_persistent_id(("live_chat_feed_metrics", &w.id));
                    let prev_metrics = ctx.data(|d| d.get_temp::<(f32, f32, f32)>(metrics_id));
                    let mut sa = ScrollArea::vertical()
                        .id_salt("live_chat_scroll")
                        .stick_to_bottom(true)
                        .auto_shrink([false, false])
                        .min_scrolled_height(feed_h)
                        .max_height(feed_h);
                    if let Some((prev_h, prev_off, prev_content_h)) = prev_metrics {
                        if (feed_h - prev_h).abs() > 0.5 {
                            let max_off = (prev_content_h - feed_h).max(0.0);
                            let adj_off = (prev_off + (prev_h - feed_h)).clamp(0.0, max_off);
                            sa = sa.vertical_scroll_offset(adj_off);
                        }
                    }
                    let chat_scroll_out = sa.show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            if self.live_chat.is_empty() {
                                let wait_msg = if self.live_chat_is_replay {
                                    "Waiting for chat replay messages..."
                                } else {
                                    "Waiting for live chat messages..."
                                };
                                ui.label(
                                    RichText::new(wait_msg)
                                        .font(theme::regular(12.5))
                                        .color(theme::TEXT_DIM),
                                );
                            }
                            for m in &self.live_chat {
                                match &m.kind {
                                    LiveChatKind::SuperChat { amount, bg_color } => {
                                        let r = ((*bg_color >> 16) & 0xFF) as u8;
                                        let g = ((*bg_color >> 8) & 0xFF) as u8;
                                        let b = (*bg_color & 0xFF) as u8;
                                        let accent = Color32::from_rgb(r, g, b);
                                        let body_bg = Color32::from_rgba_unmultiplied(r, g, b, 55);
                                        Frame::new()
                                            .fill(body_bg)
                                            .stroke(Stroke::new(1.0, accent))
                                            .corner_radius(8)
                                            .inner_margin(Margin::symmetric(8, 6))
                                            .show(ui, |ui| {
                                                ui.set_width(ui.available_width());
                                                ui.horizontal(|ui| {
                                                    draw_avatar(
                                                        ui,
                                                        m.avatar_url.as_deref(),
                                                        &m.author,
                                                        20.0,
                                                    );
                                                    ui.label(
                                                        RichText::new(&m.author)
                                                            .font(theme::semibold(12.0))
                                                            .color(Color32::WHITE),
                                                    );
                                                    draw_live_chat_inline_badge(ui, m);
                                                    ui.with_layout(
                                                        Layout::right_to_left(Align::Center),
                                                        |ui| {
                                                            Frame::new()
                                                                .fill(accent)
                                                                .corner_radius(6)
                                                                .inner_margin(Margin::symmetric(
                                                                    6, 2,
                                                                ))
                                                                .show(ui, |ui| {
                                                                    let lum = 0.299 * f32::from(r)
                                                                        + 0.587 * f32::from(g)
                                                                        + 0.114 * f32::from(b);
                                                                    let fg = if lum > 155.0 {
                                                                        Color32::BLACK
                                                                    } else {
                                                                        Color32::WHITE
                                                                    };
                                                                    ui.label(
                                                                        RichText::new(amount)
                                                                            .font(theme::bold(11.5))
                                                                            .color(fg),
                                                                    );
                                                                });
                                                        },
                                                    );
                                                });
                                                if !m.runs.is_empty() || !m.text.is_empty() {
                                                    ui.add_space(3.0);
                                                    draw_live_chat_message_runs(ui, m);
                                                }
                                            });
                                    }
                                    LiveChatKind::Membership { header } => {
                                        let green = Color32::from_rgb(15, 157, 88);
                                        Frame::new()
                                            .fill(Color32::from_rgba_unmultiplied(15, 157, 88, 38))
                                            .stroke(Stroke::new(1.0, green))
                                            .corner_radius(8)
                                            .inner_margin(Margin::symmetric(8, 6))
                                            .show(ui, |ui| {
                                                ui.set_width(ui.available_width());
                                                ui.horizontal(|ui| {
                                                    draw_avatar(
                                                        ui,
                                                        m.avatar_url.as_deref(),
                                                        &m.author,
                                                        20.0,
                                                    );
                                                    if m.badge_url.is_some() {
                                                        draw_live_chat_inline_badge(ui, m);
                                                    } else {
                                                        theme::draw_icon(
                                                            ui,
                                                            icon::SPARKLES,
                                                            13.0,
                                                            green,
                                                        );
                                                    }
                                                    ui.vertical(|ui| {
                                                        ui.label(
                                                            RichText::new(&m.author)
                                                                .font(theme::semibold(12.0))
                                                                .color(Color32::WHITE),
                                                        );
                                                        ui.label(
                                                            RichText::new(header)
                                                                .font(theme::medium(11.5))
                                                                .color(Color32::from_rgb(
                                                                    120, 230, 175,
                                                                )),
                                                        );
                                                    });
                                                });
                                                if !m.runs.is_empty() || !m.text.is_empty() {
                                                    ui.add_space(3.0);
                                                    draw_live_chat_message_runs(ui, m);
                                                }
                                            });
                                    }
                                    LiveChatKind::Normal => {
                                        draw_live_chat_normal_message(ui, m);
                                    }
                                }
                                ui.add_space(5.0);
                            }
                        });
                    ctx.data_mut(|d| {
                        d.insert_temp(
                            metrics_id,
                            (
                                feed_h,
                                chat_scroll_out.state.clamped_offset().y,
                                chat_scroll_out.content_size.y,
                            ),
                        );
                    });

                    // 3. Categorized Emoji Picker + Multiline Auto-Growing Composer (or Restricted Banner)
                    if !self.live_chat_is_replay && self.signed_in {
                        if let Some(params) = self.live_chat_send_params.clone() {
                            if self.live_chat_emote_picker_open {
                                ui.add_space(6.0);
                                if let Some(pick) = draw_emoji_picker_panel(
                                    ui,
                                    "live_chat_emote_picker",
                                    &self.live_chat_emotes,
                                    &mut self.live_chat_emote_tab,
                                    &mut self.live_chat_emote_search,
                                    picker_scroll_h,
                                ) {
                                    apply_emoji_pick(&mut self.live_chat_draft, pick, true);
                                }
                            }

                            ui.add_space(6.0);
                            let char_count = self.live_chat_draft.chars().count();
                            let over_limit = char_count > 200;
                            let enter_pressed_no_shift = ui.input(|i| {
                                i.key_pressed(egui::Key::Enter) && !i.modifiers.shift
                            });

                            Frame::new()
                                .fill(Color32::from_rgb(20, 20, 24))
                                .stroke(Stroke::new(
                                    1.0,
                                    if over_limit {
                                        theme::YT_RED
                                    } else {
                                        Color32::from_white_alpha(26)
                                    },
                                ))
                                .corner_radius(12)
                                .inner_margin(Margin::symmetric(8, 6))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    let mut enter_submit = false;
                                    ui.horizontal_top(|ui| {
                                        let own_name = self
                                            .account_name
                                            .as_deref()
                                            .unwrap_or("You");
                                        draw_avatar(
                                            ui,
                                            self.account_avatar.as_deref(),
                                            own_name,
                                            24.0,
                                        );
                                        ui.add_space(4.0);
                                        let box_w = (ui.available_width() - 42.0).max(80.0);
                                        ScrollArea::vertical()
                                            .id_salt("live_chat_composer_scroll")
                                            .max_height(74.0)
                                            .show(ui, |ui| {
                                                let te_out = draw_inline_emote_text_edit(
                                                    ui,
                                                    &mut self.live_chat_draft,
                                                    &self.live_chat_emotes,
                                                    box_w,
                                                    "Say something...",
                                                );

                                                if te_out.response.changed() {
                                                    collapse_typed_emotes_to_pua(
                                                        &mut self.live_chat_draft,
                                                        &self.live_chat_emotes,
                                                    );
                                                }
                                                if te_out.response.has_focus()
                                                    && enter_pressed_no_shift
                                                {
                                                    enter_submit = true;
                                                }
                                            });
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Min),
                                            |ui| {
                                                let cnt_col = if over_limit {
                                                    theme::YT_RED
                                                } else if char_count >= 165 {
                                                    Color32::from_rgb(255, 196, 64)
                                                } else {
                                                    theme::TEXT_FAINT
                                                };
                                                ui.label(
                                                    RichText::new(format!("{char_count}/200"))
                                                        .font(theme::medium(10.0))
                                                        .color(cnt_col),
                                                );
                                            },
                                        );
                                    });

                                    ui.add_space(4.0);
                                    let mut clicked_send = false;
                                    ui.horizontal(|ui| {
                                        let tip = if self.live_chat_emotes.is_empty() {
                                            "Emojis".to_owned()
                                        } else {
                                            format!(
                                                "Emojis & Channel Emotes ({})",
                                                self.live_chat_emotes.len()
                                            )
                                        };
                                        if draw_emoji_toggle_button(
                                            ui,
                                            self.live_chat_emote_picker_open,
                                            &tip,
                                        ) {
                                            self.live_chat_emote_picker_open =
                                                !self.live_chat_emote_picker_open;
                                        }
                                        ui.label(
                                            RichText::new("Enter to send")
                                                .font(theme::regular(10.5))
                                                .color(theme::TEXT_FAINT),
                                        );
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                let can_post = !self.live_chat_draft.trim().is_empty()
                                                    && !over_limit;
                                                let send_btn = ui.add_enabled(
                                                    can_post,
                                                    egui::Button::new(
                                                        RichText::new("Send")
                                                            .font(theme::semibold(11.5))
                                                            .color(if can_post {
                                                                Color32::from_rgb(15, 15, 15)
                                                            } else {
                                                                theme::TEXT_DIM
                                                            }),
                                                    )
                                                    .fill(if can_post {
                                                        theme::YT_BLUE
                                                    } else {
                                                        theme::CHIP
                                                    })
                                                    .corner_radius(13)
                                                    .min_size(vec2(52.0, 24.0)),
                                                );
                                                if can_post && send_btn.hovered() {
                                                    ui.ctx()
                                                        .set_cursor_icon(CursorIcon::PointingHand);
                                                }
                                                if send_btn.clicked() {
                                                    clicked_send = true;
                                                }
                                            },
                                        );
                                    });

                                    if (clicked_send || enter_submit) && !over_limit {
                                        let expanded = expand_pua_draft_for_send(
                                            &self.live_chat_draft,
                                            &self.live_chat_emotes,
                                        );
                                        let msg = expanded.replace('\r', "").trim().to_owned();
                                        if !msg.is_empty() {
                                            let _ = self.backend.tx.send(Request::SendLiveChat {
                                                video_id: w.id.clone(),
                                                params,
                                                message: msg,
                                                emotes: self.live_chat_emotes.clone(),
                                            });
                                            self.live_chat_draft.clear();
                                            self.live_chat_emote_picker_open = false;
                                        } else if enter_submit {
                                            self.live_chat_draft.clear();
                                        }
                                    }
                                });
                        } else if self.live_chat_restricted_msg.is_some()
                            || !self.live_chat.is_empty()
                        {
                            let restricted = self.live_chat_restricted_msg.clone().unwrap_or_else(
                                || {
                                    if !w.is_subscribed {
                                        "Subscribers-only or restricted chat".to_owned()
                                    } else {
                                        "Chat is currently restricted (wait timer or members-only)"
                                            .to_owned()
                                    }
                                },
                            );
                            ui.add_space(6.0);
                            Frame::new()
                                .fill(Color32::from_rgb(20, 20, 24))
                                .stroke(Stroke::new(1.0, Color32::from_white_alpha(22)))
                                .corner_radius(10)
                                .inner_margin(Margin::symmetric(10, 8))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    let low = restricted.to_ascii_lowercase();
                                    let is_members_only =
                                        low.contains("member") || low.contains("anggota");
                                    let show_sub_btn = !w.is_subscribed
                                        && w.channel_id.is_some()
                                        && !is_members_only;
                                    let draw_actions = |ui: &mut egui::Ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        let ref_btn = ui.add(
                                            egui::Button::new(
                                                RichText::new("Refresh")
                                                    .font(theme::medium(11.0))
                                                    .color(theme::TEXT_DIM),
                                            )
                                            .fill(theme::CHIP)
                                            .corner_radius(12)
                                            .min_size(vec2(58.0, 26.0)),
                                        );
                                        if ref_btn.hovered() {
                                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                        }
                                        if ref_btn
                                            .on_hover_text(
                                                "Fetch fresh live chat state (unlocks after subscribing)",
                                            )
                                            .clicked()
                                        {
                                            let _ = self.backend.tx.send(
                                                Request::RefreshLiveChat {
                                                    video_id: w.id.clone(),
                                                },
                                            );
                                            self.status_toast = Some((
                                                "Refreshing live chat...".to_owned(),
                                                Instant::now(),
                                            ));
                                        }
                                        if show_sub_btn {
                                            if let Some(cid) = w.channel_id.clone() {
                                                let sub_btn = ui.add(
                                                    egui::Button::new(
                                                        RichText::new("Subscribe")
                                                            .font(theme::semibold(11.0))
                                                            .color(Color32::from_rgb(15, 15, 15)),
                                                    )
                                                    .fill(Color32::from_rgb(241, 241, 241))
                                                    .corner_radius(12)
                                                    .min_size(vec2(74.0, 26.0)),
                                                );
                                                if sub_btn.hovered() {
                                                    ui.ctx()
                                                        .set_cursor_icon(CursorIcon::PointingHand);
                                                }
                                                if sub_btn.clicked() {
                                                    let _ = self.backend.tx.send(
                                                        Request::SetSubscribe {
                                                            channel_id: cid,
                                                            subscribe: true,
                                                        },
                                                    );
                                                }
                                            }
                                        }
                                    };

                                    if restricted.chars().count() > 36 {
                                        // Detailed YouTube restriction message (e.g. "...subscribed for 1 minute or longer")
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&restricted)
                                                    .font(theme::regular(11.5))
                                                    .color(theme::TEXT_DIM),
                                            )
                                            .wrap(),
                                        );
                                        ui.add_space(6.0);
                                        ui.allocate_ui_with_layout(
                                            vec2(ui.available_width(), 26.0),
                                            Layout::right_to_left(Align::Center),
                                            draw_actions,
                                        );
                                    } else {
                                        // Single-line compact bar: exact vertical center alignment with buttons
                                        ui.horizontal(|ui| {
                                            let right_reserve =
                                                if show_sub_btn { 148.0 } else { 68.0 };
                                            let msg_w =
                                                (ui.available_width() - right_reserve).max(90.0);
                                            let mut job = egui::text::LayoutJob::default();
                                            job.wrap.max_width = msg_w;
                                            job.append(
                                                &restricted,
                                                0.0,
                                                egui::TextFormat {
                                                    font_id: theme::medium(11.5),
                                                    color: theme::TEXT_DIM,
                                                    ..Default::default()
                                                },
                                            );
                                            let galley = ui.fonts_mut(|f| f.layout_job(job));
                                            let row_h = galley.size().y.max(26.0);
                                            let (trect, _) = ui.allocate_exact_size(
                                                vec2(msg_w, row_h),
                                                Sense::hover(),
                                            );
                                            let ty =
                                                trect.center().y - galley.size().y * 0.5;
                                            ui.painter().galley(
                                                pos2(trect.left(), ty),
                                                galley,
                                                theme::TEXT_DIM,
                                            );
                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                draw_actions,
                                            );
                                        });
                                    }
                                });
                        }
                    } else if !self.live_chat_is_replay && !self.signed_in {
                        ui.add_space(6.0);
                        Frame::new()
                            .fill(Color32::from_rgb(20, 20, 24))
                            .stroke(Stroke::new(1.0, Color32::from_white_alpha(22)))
                            .corner_radius(10)
                            .inner_margin(Margin::symmetric(10, 7))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(
                                    RichText::new("Sign in to participate in live chat")
                                        .font(theme::medium(11.5))
                                        .color(theme::TEXT_DIM),
                                );
                            });
                    }
                });

            let chat_vid = w.id.clone();
            if toggle_poll_collapse {
                self.live_chat_poll_collapsed = !self.live_chat_poll_collapsed;
                ctx.request_repaint();
            }
            if let Some(msg) = live_poll_toast {
                self.toast(msg);
            }
            if let Some((choice_idx, endpoint, payload)) = live_poll_vote {
                let mut poll_snap = None;
                if let Some(ref mut poll) = self.live_chat_poll {
                    for (i, c) in poll.choices.iter_mut().enumerate() {
                        c.selected = i == choice_idx;
                    }
                    poll_snap = Some(poll.clone());
                }
                if let Some(p) = poll_snap {
                    self.record_live_poll_vote(&chat_vid, &p);
                }
                let _ = self.backend.tx.send(Request::VoteLiveChatPoll {
                    video_id: chat_vid.clone(),
                    endpoint,
                    payload,
                });
            }

            if let Some(idx) = switch_view_idx {
                self.live_chat_view_menu_open = false;
                if let Some(opt) = self.live_chat_view_options.get(idx).cloned() {
                    for (i, o) in self.live_chat_view_options.iter_mut().enumerate() {
                        o.selected = i == idx;
                    }
                    self.live_chat.clear();
                    self.live_chat_token = Some(opt.continuation.clone());
                    self.live_chat_next_poll =
                        Some(Instant::now() + Duration::from_millis(1800));
                    let _ = self.backend.tx.send(Request::LoadLiveChat {
                        video_id: chat_vid,
                        continuation: opt.continuation,
                        replay_offset_ms: None,
                    });
                }
            }
            return;
        }

        crate::diag::set_ui_subphase(crate::diag::UiSubPhase::WatchRelatedUpNext);
        let chips = build_up_next_chips(w);
        let mut clicked_chip: Option<(usize, crate::model::UpNextFilterMode, String, Option<String>)> =
            None;
        if !chips.is_empty() {
            let pan_id = ui.make_persistent_id("up_next_chips_pan");
            let (mut scroll_x, mut dragging, mut drag_dist) = ui
                .data(|d| d.get_temp::<(f32, bool, f32)>(pan_id))
                .unwrap_or((0.0, false, 0.0));
            let drag_blocked = drag_dist >= 5.0;

            let bar_out = ui.scope(|ui| {
                ScrollArea::horizontal()
                    .id_salt("up_next_chips_scroll")
                    .horizontal_scroll_offset(scroll_x)
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.spacing_mut().button_padding = vec2(10.0, 4.0);
                            for (idx, (mode, title, cont)) in chips.iter().enumerate() {
                                let selected = if self.up_next_active_chip < chips.len() {
                                    idx == self.up_next_active_chip
                                } else {
                                    *mode == self.up_next_mode
                                };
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
                                        .font(theme::medium(12.0))
                                        .color(text_col),
                                )
                                .fill(fill)
                                .corner_radius(8)
                                .min_size(vec2(0.0, 28.0));
                                let resp = ui.add(btn);
                                if resp.hovered() && !drag_blocked {
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                }
                                if resp.clicked() && !drag_blocked {
                                    clicked_chip =
                                        Some((idx, *mode, title.clone(), cont.clone()));
                                }
                            }
                        });
                    })
            });
            let scroll_out = bar_out.inner;
            let bar_rect = bar_out.response.rect;
            let max_scroll =
                (scroll_out.content_size.x - scroll_out.inner_rect.width()).max(0.0);
            scroll_x = scroll_out.state.clamped_offset().x.clamp(0.0, max_scroll);

            let hovered_bar = ui.rect_contains_pointer(bar_rect);
            let (primary_down, primary_pressed, delta_x, wheel_y) = ui.ctx().input(|i| {
                (
                    i.pointer.primary_down(),
                    i.pointer.primary_pressed(),
                    i.pointer.delta().x,
                    i.smooth_scroll_delta.y,
                )
            });
            if hovered_bar && primary_pressed {
                dragging = true;
                drag_dist = 0.0;
            }
            if dragging && primary_down {
                drag_dist += delta_x.abs();
                scroll_x = (scroll_x - delta_x).clamp(0.0, max_scroll);
                if drag_dist >= 5.0 {
                    ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                }
            } else if !primary_down {
                dragging = false;
                drag_dist = 0.0;
            }
            if hovered_bar && wheel_y.abs() > 0.1 {
                scroll_x = (scroll_x - wheel_y * 1.25).clamp(0.0, max_scroll);
            }
            ui.data_mut(|d| d.insert_temp(pan_id, (scroll_x, dragging, drag_dist)));
            ui.add_space(6.0);
        }
        if self.up_next_loading {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(
                    RichText::new("Updating recommendations...")
                        .font(theme::regular(11.5))
                        .color(theme::TEXT_DIM),
                );
            });
            ui.add_space(4.0);
        }

        let related_vid = w.id.clone();
        let related_cont = w.related_continuation.clone();
        let related_loading = self.up_next_loading;
        let related: Vec<VideoItem> = w
            .related
            .iter()
            .filter(|it| !it.is_short() && !self.is_video_hidden(it, true))
            .cloned()
            .collect();
        let mut right_action: Option<GridAction> = None;
        let mut load_more_related = false;
        let row_inset = if own_scroll { 10.0 } else { 0.0 };
        let da = crate::ui::cards::read_dearrow_overlay(ctx);
        let mut draw_related_rows = |ui: &mut egui::Ui| {
            for item in &related {
                let row_w = (ui.available_width() - row_inset).max(200.0);
                let (row_rect, row_resp) =
                    ui.allocate_exact_size(Vec2::new(row_w, 94.0), Sense::click());
                if ui.is_rect_visible(row_rect) && da.should_request(item) {
                    crate::ui::cards::record_dearrow_miss(ctx, &item.id);
                }
                let (rel_title, is_da_title) = da.title(&item.id, &item.title);
                let rel_thumb = da.thumbnail(&item.id, &item.thumbnail_url);
                let hover_t = ui
                    .ctx()
                    .animate_bool_with_time(row_resp.id, row_resp.hovered(), 0.12);
                if row_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if hover_t > 0.01 {
                    ui.painter().rect_filled(
                        row_rect,
                        8.0,
                        theme::SURFACE.gamma_multiply(hover_t),
                    );
                }
                let inner = row_rect.shrink(4.0);
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
                let rclip = child.clip_rect().intersect(inner);
                child.set_clip_rect(rclip);
                child.horizontal(|ui| {
                    let thumb_size = Vec2::new(152.0, 86.0);
                    draw_thumbnail(
                        ui,
                        rel_thumb,
                        &item.duration_text,
                        thumb_size,
                        8.0,
                        item.watched_percent,
                    );
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        let text_w = (inner.width() - 166.0).max(60.0);
                        ui.set_max_width(text_w);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let clamped_title =
                            clamp_two_lines(ui, rel_title, theme::medium(12.8), text_w - 4.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(clamped_title)
                                    .font(theme::medium(12.8))
                                    .color(theme::TEXT),
                            )
                            .wrap(),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(&item.channel)
                                    .font(theme::regular(11.5))
                                    .color(theme::TEXT_DIM),
                            )
                            .truncate(),
                        );
                        let meta = join_meta(&item.views_text, &item.published_text);
                        if !meta.is_empty() {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(meta)
                                        .font(theme::regular(11.5))
                                        .color(theme::TEXT_DIM),
                                )
                                .truncate(),
                            );
                        }
                    });
                });
                row_resp.context_menu(|ui| {
                    draw_video_context_menu(ui, item, &mut right_action, true, true);
                });
                let row_hover_resp = if is_da_title {
                    row_resp.on_hover_text(format!(
                        "{rel_title}\n\nDeArrow · Original: {}",
                        item.title
                    ))
                } else if rel_title.chars().count() > 28 {
                    row_resp.on_hover_text(rel_title)
                } else {
                    row_resp
                };
                let suppress_mid = crate::ui::cards::middle_autoscroll_suppressed(ctx);
                if row_hover_resp.middle_clicked() && !suppress_mid && right_action.is_none() {
                    right_action = Some(GridAction::OpenInSecondTab(item.clone()));
                } else if row_hover_resp.clicked() && right_action.is_none() {
                    right_action = Some(GridAction::Open(item.clone()));
                }
                ui.add_space(4.0);
            }
            if related_cont.is_some() {
                ui.add_space(6.0);
                if related_loading {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("Loading more...")
                                .font(theme::regular(12.0))
                                .color(theme::TEXT_DIM),
                        );
                    });
                } else {
                    let btn_resp = ui.add(
                        egui::Button::new(
                            RichText::new("Show more")
                                .font(theme::medium(12.5))
                                .color(theme::TEXT),
                        )
                        .fill(theme::CHIP)
                        .corner_radius(16),
                    );
                    if btn_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if btn_resp.clicked()
                        || btn_resp.rect.top() <= ui.clip_rect().bottom() + 260.0
                    {
                        load_more_related = true;
                    }
                }
            }
        };
        if own_scroll {
            let auto_rel = crate::ui::cards::begin_middle_autoscroll(ctx, "related_scroll");
            let rel_out = auto_rel
                .apply_to(
                    ScrollArea::vertical()
                        .id_salt("related_scroll")
                        .auto_shrink([false, false]),
                )
                .show(ui, |ui| {
                    draw_related_rows(ui);
                });
            auto_rel.finish(ctx, &rel_out);
        } else {
            draw_related_rows(ui);
        }
        if let Some((idx, mode, title, cont)) = clicked_chip {
            self.select_up_next_chip(idx, mode, title, cont);
        } else if load_more_related {
            if let Some(tok) = related_cont {
                self.up_next_loading = true;
                let _ = self.backend.tx.send(Request::LoadMoreRelated {
                    video_id: related_vid,
                    continuation: tok,
                });
            }
        }
        if let Some(act) = right_action {
            self.handle_grid_action(ctx, act, |_| {});
        }
    }

    pub(super) fn draw_transcript_panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let Some(w) = self.watch.clone() else {
            return;
        };
        Frame::new()
            .fill(theme::SURFACE)
            .stroke(Stroke::new(1.0, theme::BORDER))
            .corner_radius(12)
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let input_w = (ui.available_width() - 82.0).max(90.0);
                    ui.add_sized(
                        Vec2::new(input_w, 28.0),
                        egui::TextEdit::singleline(&mut self.transcript_query)
                            .hint_text("Search transcript..."),
                    );
                    if !self.transcript_query.is_empty() && icon_circle_button(ui, icon::X, 12.0, "Clear") {
                        self.transcript_query.clear();
                    }
                    let follow_btn = egui::Button::new(
                        RichText::new("Follow")
                            .font(theme::medium(11.5))
                            .color(if self.transcript_auto_scroll {
                                Color32::from_rgb(15, 15, 15)
                            } else {
                                theme::TEXT
                            }),
                    )
                    .fill(if self.transcript_auto_scroll {
                        theme::YT_BLUE
                    } else {
                        theme::CHIP
                    })
                    .corner_radius(8);
                    if ui
                        .add(follow_btn)
                        .on_hover_text("Auto-scroll transcript with current playback time")
                        .clicked()
                    {
                        self.transcript_auto_scroll = !self.transcript_auto_scroll;
                        if self.transcript_auto_scroll {
                            self.transcript_last_active_idx = None;
                        }
                    }
                });

                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(5.0, 4.0);
                    if w.captions.len() > 1 {
                        let cur_name = w
                            .captions
                            .get(self.transcript_caption_idx)
                            .map(|c| c.name.as_str())
                            .unwrap_or("Track");
                        let mut switch_cap: Option<usize> = None;
                        egui::ComboBox::from_id_salt("transcript_lang_pick")
                            .width(120.0)
                            .selected_text(cur_name)
                            .show_ui(ui, |ui| {
                                for (idx, c) in w.captions.iter().enumerate() {
                                    if ui
                                        .selectable_label(
                                            self.transcript_caption_idx == idx,
                                            &c.name,
                                        )
                                        .clicked()
                                    {
                                        switch_cap = Some(idx);
                                    }
                                }
                            });
                        if let Some(idx) = switch_cap {
                            self.request_transcript(Some(idx));
                        }
                    }
                    if !self.transcript.is_empty() {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Copy").font(theme::medium(11.0)),
                                )
                                .fill(theme::CHIP)
                                .corner_radius(7),
                            )
                            .clicked()
                        {
                            ctx.copy_text(crate::innertube::format_transcript_txt(
                                &self.transcript,
                            ));
                            self.toast("Copied transcript to clipboard");
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Export .txt").font(theme::medium(11.0)),
                                )
                                .fill(theme::CHIP)
                                .corner_radius(7),
                            )
                            .clicked()
                        {
                            self.export_transcript_file(&w.title, false);
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Export .srt").font(theme::medium(11.0)),
                                )
                                .fill(theme::CHIP)
                                .corner_radius(7),
                            )
                            .clicked()
                        {
                            self.export_transcript_file(&w.title, true);
                        }
                    } else if !self.transcript_loading
                        && ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Reload").font(theme::medium(11.0)),
                                )
                                .fill(theme::CHIP)
                                .corner_radius(7),
                            )
                            .clicked()
                    {
                        self.request_transcript(None);
                    }
                });

                if !w.is_live && !self.transcript.is_empty() {
                    if !self.autocut.segments_built {
                        // Compute preview stats once when transcript is available.
                        self.rebuild_autocut();
                    }
                    ui.add_space(6.0);
                    let accent = Color32::from_rgb(56, 208, 176);
                    let ai_accent = Color32::from_rgb(168, 132, 255);
                    let mut toggle_autocut: Option<bool> = None;
                    let mut toggle_ai_cut: Option<bool> = None;
                    let mut trigger_ai_analyze: Option<bool> = None;
                    let mut open_ai_settings = false;
                    let mut config_changed = false;
                    let mut ai_segments_changed = false;
                    let mut ai_preview_seek: Option<f64> = None;

                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(5.0, 4.0);
                        let est = self.autocut.silence_saved_secs;
                        let lbl = if est >= 5.0 {
                            format!(
                                "{} Auto-Cut · -{}",
                                icon::SPARKLES,
                                format_duration(est)
                            )
                        } else {
                            format!("{} Auto-Cut", icon::SPARKLES)
                        };
                        let cut_btn = egui::Button::new(
                            RichText::new(lbl)
                                .font(theme::semibold(11.0))
                                .color(if self.autocut.enabled {
                                    Color32::from_rgb(14, 20, 18)
                                } else {
                                    theme::TEXT
                                }),
                        )
                        .fill(if self.autocut.enabled {
                            accent
                        } else {
                            theme::CHIP
                        })
                        .corner_radius(7);
                        let hover_tip = if self.autocut.enabled {
                            "Silence Auto-Cut is ON — skips or speeds through silent pauses"
                        } else {
                            "Turn on Silence Auto-Cut to fade-cut or speed past silent pauses"
                        };
                        let resp = ui.add(cut_btn).on_hover_text(hover_tip);
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if resp.clicked() {
                            toggle_autocut = Some(!self.autocut.enabled);
                        }

                        // AI Cut pill (Storytelling / Skip Donations / Custom)
                        let has_ai = !self.autocut.ai_segments.is_empty();
                        let ai_lbl = if self.autocut.ai_loading {
                            format!("{} AI Cutting...", icon::SPARKLES)
                        } else if has_ai && self.autocut.ai_saved_secs >= 1.0 {
                            format!(
                                "{} AI Cut · -{}",
                                icon::SPARKLES,
                                format_duration(self.autocut.ai_saved_secs)
                            )
                        } else {
                            format!("{} AI Cut", icon::SPARKLES)
                        };
                        let ai_btn = egui::Button::new(
                            RichText::new(ai_lbl)
                                .font(theme::semibold(11.0))
                                .color(if self.autocut.ai_enabled {
                                    Color32::from_rgb(18, 14, 28)
                                } else {
                                    theme::TEXT
                                }),
                        )
                        .fill(if self.autocut.ai_enabled {
                            ai_accent
                        } else if self.autocut.ai_panel_open {
                            Color32::from_rgba_unmultiplied(168, 132, 255, 34)
                        } else {
                            theme::CHIP
                        })
                        .corner_radius(7);
                        let ai_tip = "Use an AI API (Gemini / OpenAI-compatible) to keep storytelling and cut donations or off-topic chat";
                        let ai_resp = ui.add(ai_btn).on_hover_text(ai_tip);
                        if ai_resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if ai_resp.clicked() {
                            self.autocut.ai_panel_open = !self.autocut.ai_panel_open;
                            if self.autocut.ai_panel_open {
                                self.autocut.settings_open = false;
                            }
                        }

                        let tune_lbl = format!(
                            "{} {} · {:.1}s",
                            icon::SETTINGS,
                            self.autocut_config.mode.label(),
                            self.autocut_config.preset.min_gap_secs()
                        );
                        let tune_btn = egui::Button::new(
                            RichText::new(tune_lbl)
                                .font(theme::medium(10.5))
                                .color(if self.autocut.settings_open {
                                    accent
                                } else {
                                    theme::TEXT_DIM
                                }),
                        )
                        .fill(if self.autocut.settings_open {
                            Color32::from_rgba_unmultiplied(56, 208, 176, 26)
                        } else {
                            theme::CHIP
                        })
                        .corner_radius(7);
                        let tune_resp = ui
                            .add(tune_btn)
                            .on_hover_text("Configure Silence Auto-Cut mode, sensitivity, and fade");
                        if tune_resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if tune_resp.clicked() {
                            self.autocut.settings_open = !self.autocut.settings_open;
                            if self.autocut.settings_open {
                                self.autocut.ai_panel_open = false;
                            }
                        }
                    });

                    if let Some(next) = toggle_autocut {
                        self.set_autocut_enabled(next);
                    }

                    if self.autocut.ai_panel_open {
                        ui.add_space(6.0);
                        Frame::new()
                            .fill(Color32::from_rgba_unmultiplied(168, 132, 255, 14))
                            .stroke(Stroke::new(
                                1.0,
                                Color32::from_rgba_unmultiplied(168, 132, 255, 65),
                            ))
                            .corner_radius(8)
                            .inner_margin(Margin::same(8))
                            .show(ui, |ui| {
                                ui.set_width((ui.available_width() - 4.0).max(80.0));
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                                    for preset in AiCutPreset::ALL {
                                        let active = self.ai_cut_config.preset == preset;
                                        let r = ui.add(
                                            egui::Button::new(
                                                RichText::new(preset.short_label())
                                                    .font(theme::medium(10.5))
                                                    .color(if active {
                                                        Color32::from_rgb(18, 14, 28)
                                                    } else {
                                                        theme::TEXT
                                                    }),
                                            )
                                            .fill(if active { ai_accent } else { theme::CHIP })
                                            .corner_radius(6),
                                        );
                                        if r.clicked() {
                                            self.ai_cut_config.preset = preset;
                                        }
                                    }
                                });

                                if self.ai_cut_config.preset == AiCutPreset::Custom {
                                    ui.add_space(5.0);
                                    ui.add(
                                        egui::TextEdit::multiline(
                                            &mut self.ai_cut_config.custom_prompt,
                                        )
                                        .desired_rows(2)
                                        .desired_width(f32::INFINITY)
                                        .hint_text(
                                            "e.g. Keep only the main story; cut donations and chat...",
                                        ),
                                    );
                                }

                                ui.add_space(6.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = vec2(5.0, 4.0);
                                    if self.autocut.ai_loading {
                                        ui.spinner();
                                        ui.label(
                                            RichText::new(format!(
                                                "Analyzing with {}...",
                                                self.ai_cut_config.active_model()
                                            ))
                                            .font(theme::medium(11.0))
                                            .color(ai_accent),
                                        );
                                    } else {
                                        let configured = self.ai_cut_config.is_configured();
                                        let has_results = !self.autocut.ai_segments.is_empty();
                                        let run_lbl = if has_results {
                                            "Re-analyze"
                                        } else {
                                            "Analyze with AI"
                                        };
                                        let run_btn = egui::Button::new(
                                            RichText::new(format!("{} {run_lbl}", icon::SPARKLES))
                                                .font(theme::semibold(11.0))
                                                .color(if configured {
                                                    Color32::from_rgb(18, 14, 28)
                                                } else {
                                                    theme::TEXT_DIM
                                                }),
                                        )
                                        .fill(if configured { ai_accent } else { theme::CHIP })
                                        .corner_radius(7);
                                        let run_resp = ui.add_enabled(configured, run_btn);
                                        if run_resp.clicked() {
                                            trigger_ai_analyze = Some(has_results);
                                        }

                                        if has_results {
                                            let en = self.autocut.ai_enabled;
                                            let active_btn = egui::Button::new(
                                                RichText::new(if en {
                                                    "Active: ON"
                                                } else {
                                                    "Active: OFF"
                                                })
                                                .font(theme::medium(10.5))
                                                .color(if en {
                                                    Color32::from_rgb(14, 20, 18)
                                                } else {
                                                    theme::TEXT
                                                }),
                                            )
                                            .fill(if en { accent } else { theme::CHIP })
                                            .corner_radius(7);
                                            if ui.add(active_btn).clicked() {
                                                toggle_ai_cut = Some(!en);
                                            }
                                        }

                                        let key_lbl = if configured {
                                            format!("{} API", icon::SETTINGS)
                                        } else {
                                            format!("{} Set API Key", icon::SETTINGS)
                                        };
                                        let key_btn = egui::Button::new(
                                            RichText::new(key_lbl)
                                                .font(theme::medium(10.5))
                                                .color(theme::TEXT_DIM),
                                        )
                                        .fill(theme::CHIP)
                                        .corner_radius(7);
                                        if ui
                                            .add(key_btn)
                                            .on_hover_text("Open Settings -> AI & Auto-Cut")
                                            .clicked()
                                        {
                                            open_ai_settings = true;
                                        }
                                    }
                                });

                                if let Some(err) = &self.autocut.ai_error {
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(err)
                                            .font(theme::regular(10.5))
                                            .color(Color32::from_rgb(255, 128, 128)),
                                    );
                                } else if !self.ai_cut_config.is_configured() {
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(
                                            "Add a Gemini or OpenAI-compatible API key in Settings -> AI & Auto-Cut.",
                                        )
                                        .font(theme::regular(10.5))
                                        .color(theme::TEXT_DIM),
                                    );
                                }

                                if !self.autocut.ai_segments.is_empty() {
                                    ui.add_space(5.0);
                                    let active_cnt = self
                                        .autocut
                                        .ai_segments
                                        .iter()
                                        .filter(|s| s.enabled)
                                        .count();
                                    let total_cnt = self.autocut.ai_segments.len();
                                    let model_str = self
                                        .autocut
                                        .ai_model_used
                                        .as_deref()
                                        .unwrap_or("AI");
                                    let cache_tag = if self.autocut.ai_from_cache {
                                        " · cached"
                                    } else {
                                        ""
                                    };
                                    ui.label(
                                        RichText::new(format!(
                                            "{active_cnt}/{total_cnt} cuts active · -{} ({model_str}{cache_tag})",
                                            format_duration(self.autocut.ai_saved_secs)
                                        ))
                                        .font(theme::regular(10.5))
                                        .color(theme::TEXT_DIM),
                                    );
                                    ui.add_space(4.0);
                                    ScrollArea::vertical()
                                        .id_salt("ai_cut_segments_list")
                                        .max_height(132.0)
                                        .show(ui, |ui| {
                                            for seg in &mut self.autocut.ai_segments {
                                                let dur_s = (seg.end - seg.start).max(0.0);
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 5.0;
                                                    if ui.checkbox(&mut seg.enabled, "").changed() {
                                                        ai_segments_changed = true;
                                                    }
                                                    let range_txt = format!(
                                                        "{}-{}",
                                                        format_duration(seg.start),
                                                        format_duration(seg.end)
                                                    );
                                                    let ts_resp = ui
                                                        .add(
                                                            egui::Label::new(
                                                                RichText::new(range_txt)
                                                                    .font(theme::semibold(10.5))
                                                                    .color(if seg.enabled {
                                                                        ai_accent
                                                                    } else {
                                                                        theme::TEXT_FAINT
                                                                    }),
                                                            )
                                                            .sense(Sense::click()),
                                                        )
                                                        .on_hover_text("Jump to segment start");
                                                    if ts_resp.hovered() {
                                                        ui.ctx().set_cursor_icon(
                                                            CursorIcon::PointingHand,
                                                        );
                                                    }
                                                    if ts_resp.clicked() {
                                                        ai_preview_seek = Some(seg.start);
                                                    }
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(format!(
                                                                "{} (-{})",
                                                                seg.reason,
                                                                format_duration(dur_s)
                                                            ))
                                                            .font(theme::regular(10.5))
                                                            .color(if seg.enabled {
                                                                theme::TEXT
                                                            } else {
                                                                theme::TEXT_FAINT
                                                            }),
                                                        )
                                                        .truncate(),
                                                    );
                                                });
                                            }
                                        });
                                }
                            });
                    }

                    if let Some(force) = trigger_ai_analyze {
                        self.request_ai_cut(force);
                    }
                    if let Some(next) = toggle_ai_cut {
                        self.set_ai_cut_enabled(next);
                    }
                    if ai_segments_changed {
                        if self.autocut.is_transitioning() {
                            self.cancel_autocut_transition(true);
                        }
                        self.recompute_autocut_effective();
                    }
                    if let Some(secs) = ai_preview_seek {
                        if self.autocut.is_transitioning() {
                            self.cancel_autocut_transition(true);
                        }
                        self.autocut.bypass_segment = self
                            .autocut
                            .find_segment_at(secs)
                            .map(|s| (s.start, s.end));
                        self.autocut.last_observed_pos = secs;
                        if let Some(mpv) = &self.mpv {
                            mpv.seek_abs(secs);
                            self.trigger_hud(HudIcon::SeekForward, format_duration(secs));
                        }
                    }
                    if open_ai_settings {
                        self.settings_tab = SettingsTab::Ai;
                        self.page = Page::Settings;
                    }

                    if self.autocut.settings_open {
                        ui.add_space(6.0);
                        Frame::new()
                            .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 10))
                            .stroke(Stroke::new(1.0, theme::BORDER))
                            .corner_radius(8)
                            .inner_margin(Margin::same(8))
                            .show(ui, |ui| {
                                ui.set_width((ui.available_width() - 4.0).max(80.0));
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                                    ui.label(
                                        RichText::new("Mode:")
                                            .font(theme::medium(11.0))
                                            .color(theme::TEXT_DIM),
                                    );
                                    for mode in AutoCutMode::ALL {
                                        let active = self.autocut_config.mode == mode;
                                        let r = ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new(mode.label())
                                                        .font(theme::medium(10.5))
                                                        .color(if active {
                                                            Color32::from_rgb(14, 20, 18)
                                                        } else {
                                                            theme::TEXT
                                                        }),
                                                )
                                                .fill(if active { accent } else { theme::CHIP })
                                                .corner_radius(6),
                                            )
                                            .on_hover_text(mode.description());
                                        if r.clicked() && !active {
                                            self.autocut_config.mode = mode;
                                            config_changed = true;
                                        }
                                    }
                                });
                                ui.add_space(4.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                                    ui.label(
                                        RichText::new("Pause:")
                                            .font(theme::medium(11.0))
                                            .color(theme::TEXT_DIM),
                                    );
                                    for preset in AutoCutPreset::ALL {
                                        let active = self.autocut_config.preset == preset;
                                        let r = ui.add(
                                            egui::Button::new(
                                                RichText::new(preset.label())
                                                    .font(theme::medium(10.5))
                                                    .color(if active {
                                                        Color32::from_rgb(14, 20, 18)
                                                    } else {
                                                        theme::TEXT
                                                    }),
                                            )
                                            .fill(if active { accent } else { theme::CHIP })
                                            .corner_radius(6),
                                        );
                                        if r.clicked() && !active {
                                            self.autocut_config.preset = preset;
                                            config_changed = true;
                                        }
                                    }
                                });
                                ui.add_space(4.0);
                                if ui
                                    .checkbox(
                                        &mut self.autocut_config.skip_non_speech_cues,
                                        RichText::new("Skip non-speech tags ([Music], [Applause], ...)")
                                            .font(theme::regular(11.0))
                                            .color(theme::TEXT),
                                    )
                                    .changed()
                                {
                                    config_changed = true;
                                }
                                ui.checkbox(
                                    &mut self.autocut_config.visual_fade,
                                    RichText::new("Soft visual fade dip during cut")
                                        .font(theme::regular(11.0))
                                        .color(theme::TEXT),
                                );
                                ui.add_space(3.0);
                                let seg_count = self.autocut.silence_segments.len();
                                let fade_count = self
                                    .autocut
                                    .silence_segments
                                    .iter()
                                    .filter(|s| s.kind == AutoCutKind::FadeCut)
                                    .count();
                                let speed_count = seg_count.saturating_sub(fade_count);
                                let mut summary = if seg_count == 0 {
                                    "No pauses above threshold detected".to_owned()
                                } else if speed_count > 0 {
                                    format!(
                                        "{seg_count} pauses ({fade_count} fade-cut, {speed_count} speed-up) · est. -{}",
                                        format_duration(self.autocut.silence_saved_secs)
                                    )
                                } else {
                                    format!(
                                        "{seg_count} fade-cuts · est. -{}",
                                        format_duration(self.autocut.silence_saved_secs)
                                    )
                                };
                                if self.autocut.cuts_done > 0 {
                                    summary.push_str(&format!(
                                        " · saved {}",
                                        format_duration(self.autocut.saved_so_far_secs)
                                    ));
                                }
                                ui.label(
                                    RichText::new(summary)
                                        .font(theme::regular(10.5))
                                        .color(theme::TEXT_DIM),
                                );
                            });
                    }

                    if config_changed {
                        if self.autocut.is_transitioning() {
                            self.cancel_autocut_transition(true);
                        }
                        self.rebuild_autocut();
                    }
                }

                ui.add_space(6.0);
                ui.separator();
                ui.add_space(4.0);

                if self.transcript_loading {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            RichText::new("Loading transcript...")
                                .font(theme::regular(12.5))
                                .color(theme::TEXT_DIM),
                        );
                    });
                    return;
                }
                if let Some(err) = &self.transcript_error {
                    ui.label(
                        RichText::new(err)
                            .font(theme::regular(12.0))
                            .color(theme::TEXT_DIM),
                    );
                    return;
                }
                if self.transcript.is_empty() {
                    ui.label(
                        RichText::new("No transcript available for this video.")
                            .font(theme::regular(12.5))
                            .color(theme::TEXT_DIM),
                    );
                    return;
                }

                let q = self.transcript_query.trim().to_ascii_lowercase();
                let pos = self.playback.time_pos.max(0.0);
                // O(log N) lookup for active cue instead of scanning all 5,000+ cues every frame.
                let active_idx = {
                    let upper = self.transcript.partition_point(|c| c.start_secs <= pos);
                    let search_start = upper.saturating_sub(12);
                    (search_start..upper)
                        .rev()
                        .find(|&i| pos <= self.transcript[i].end_secs + 0.5)
                };
                let should_scroll = self.transcript_auto_scroll
                    && q.is_empty()
                    && active_idx.is_some()
                    && active_idx != self.transcript_last_active_idx;
                if should_scroll {
                    self.transcript_last_active_idx = active_idx;
                }

                // Viewport-virtualized list: only builds widgets for ~15-25 visible cues,
                // keeping 60+ FPS even on 3-hour VODs with 8,000+ transcript cues.
                #[derive(Clone, Default)]
                struct TranscriptRowCache {
                    width_px: i32,
                    query_key: String,
                    heights: Vec<f32>,
                    filtered_indices: Vec<usize>,
                }

                let avail_w = (ui.available_width() - 6.0).max(80.0);
                let width_px = avail_w.round() as i32;
                let cache_id = egui::Id::unique("watch_transcript_row_cache");
                let mut cache = ui
                    .ctx()
                    .data(|d| d.get_temp::<TranscriptRowCache>(cache_id))
                    .unwrap_or_default();

                let total_cues = self.transcript.len();
                let query_changed = cache.query_key != q;
                let expected_len = if q.is_empty() {
                    total_cues
                } else {
                    if query_changed || cache.filtered_indices.iter().any(|&i| i >= total_cues) {
                        cache.filtered_indices = self
                            .transcript
                            .iter()
                            .enumerate()
                            .filter(|(_, c)| c.text.to_ascii_lowercase().contains(&q))
                            .map(|(i, _)| i)
                            .collect();
                    }
                    cache.filtered_indices.len()
                };
                if query_changed {
                    cache.query_key = q.clone();
                    if q.is_empty() {
                        cache.filtered_indices.clear();
                    }
                }
                if cache.heights.len() != expected_len || (cache.width_px - width_px).abs() > 6 {
                    cache.width_px = width_px;
                    cache.heights = vec![38.0; expected_len];
                }

                let mut seek_to: Option<f64> = None;
                let max_h = (ui.available_height() - 8.0).clamp(240.0, 560.0);
                let autocut_active = self.autocut.is_active();
                let skip_non_speech =
                    self.autocut.enabled && self.autocut_config.skip_non_speech_cues;

                ScrollArea::vertical()
                    .id_salt("watch_transcript_scroll")
                    .max_height(max_h)
                    .show_viewport(ui, |ui, viewport| {
                        let prev_spacing_y = ui.spacing().item_spacing.y;
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let origin = ui.cursor().min;

                        // Fast float-only prefix scan to find visible slice & exact spacers.
                        let overscan = 160.0_f32;
                        let vis_top = (viewport.min.y - overscan).max(0.0);
                        let vis_bot = viewport.max.y + overscan;
                        let mut y = 0.0_f32;
                        let mut first_vis = expected_len;
                        let mut last_vis = 0usize;
                        let mut top_spacer = 0.0_f32;
                        let mut vis_end_y = 0.0_f32;
                        let mut active_scroll_rect: Option<Rect> = None;

                        for (row_i, &h) in cache.heights.iter().enumerate() {
                            let row_end = y + h;
                            if should_scroll && q.is_empty() && active_idx == Some(row_i) {
                                active_scroll_rect = Some(Rect::from_min_size(
                                    pos2(origin.x, origin.y + y),
                                    vec2(avail_w, h),
                                ));
                            }
                            if first_vis == expected_len && row_end >= vis_top {
                                first_vis = row_i;
                                top_spacer = y;
                            }
                            if y <= vis_bot {
                                last_vis = row_i;
                                vis_end_y = row_end;
                            }
                            y = row_end;
                        }
                        let total_h = y;

                        if let Some(target_rect) = active_scroll_rect {
                            ui.scroll_to_rect(target_rect, Some(Align::Center));
                        }

                        if first_vis < expected_len && last_vis >= first_vis {
                            if top_spacer > 0.0 {
                                ui.allocate_space(vec2(avail_w, top_spacer));
                            }
                            for row_i in first_vis..=last_vis {
                                let idx = if q.is_empty() {
                                    row_i
                                } else {
                                    cache.filtered_indices[row_i]
                                };
                                let cue = &self.transcript[idx];
                                let row_start_y = ui.cursor().top();

                                let is_skipped_tag = skip_non_speech
                                    && self
                                        .autocut
                                        .cue_is_non_speech
                                        .get(idx)
                                        .copied()
                                        .unwrap_or(false);
                                if autocut_active && q.is_empty() && !is_skipped_tag {
                                    if let Some(seg_idx) =
                                        self.autocut.cue_cut_before.get(idx).copied().flatten()
                                    {
                                        if let Some(seg) = self.autocut.segments.get(seg_idx) {
                                            let (badge_txt, badge_col) = match seg.source {
                                                AutoCutSource::Ai => {
                                                    let reason = seg
                                                        .reason
                                                        .as_deref()
                                                        .unwrap_or("AI Cut");
                                                    (
                                                        format!(
                                                            "{} AI Cut · {reason} (-{})",
                                                            icon::SPARKLES,
                                                            format_duration(seg.duration())
                                                        ),
                                                        Color32::from_rgb(168, 132, 255),
                                                    )
                                                }
                                                AutoCutSource::Silence => {
                                                    let kind_str = match seg.kind {
                                                        AutoCutKind::FadeCut => "fade-cut",
                                                        AutoCutKind::SpeedUp => "speed-up",
                                                    };
                                                    let secs =
                                                        seg.duration().round().max(1.0) as u64;
                                                    (
                                                        format!(
                                                            "{} {secs}s pause · {kind_str}",
                                                            icon::SPARKLES
                                                        ),
                                                        Color32::from_rgb(56, 208, 176),
                                                    )
                                                }
                                            };
                                            ui.horizontal(|ui| {
                                                ui.add_space(8.0);
                                                ui.label(
                                                    RichText::new(badge_txt)
                                                        .font(theme::medium(10.0))
                                                        .color(badge_col),
                                                );
                                            });
                                            ui.add_space(2.0);
                                        }
                                    }
                                }

                                let is_active = active_idx == Some(idx);
                                let row_fill = if is_active {
                                    Color32::from_rgba_unmultiplied(62, 166, 255, 34)
                                } else {
                                    Color32::TRANSPARENT
                                };
                                let frame_resp = Frame::new()
                                    .fill(row_fill)
                                    .corner_radius(7)
                                    .inner_margin(Margin::symmetric(8, 5))
                                    .show(ui, |ui| {
                                        ui.set_width(avail_w);
                                        ui.horizontal_top(|ui| {
                                            let ts_col = if is_active {
                                                theme::YT_BLUE
                                            } else if is_skipped_tag {
                                                theme::TEXT_FAINT
                                            } else {
                                                theme::TEXT_DIM
                                            };
                                            ui.label(
                                                RichText::new(format_duration(cue.start_secs))
                                                    .font(theme::semibold(11.5))
                                                    .color(ts_col),
                                            );
                                            ui.add_space(4.0);
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&cue.text)
                                                        .font(if is_active {
                                                            theme::semibold(12.5)
                                                        } else {
                                                            theme::regular(12.5)
                                                        })
                                                        .color(if is_active {
                                                            Color32::WHITE
                                                        } else if is_skipped_tag {
                                                            theme::TEXT_FAINT
                                                        } else {
                                                            theme::TEXT
                                                        }),
                                                )
                                                .wrap(),
                                            );
                                        });
                                    })
                                    .response
                                    .interact(Sense::click());
                                if frame_resp.hovered() {
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                }
                                if frame_resp.clicked() {
                                    seek_to = Some(cue.start_secs);
                                }
                                ui.add_space(2.0);
                                let measured_h = (ui.cursor().top() - row_start_y).max(22.0);
                                cache.heights[row_i] = measured_h;
                            }
                            let bottom_spacer = (total_h - vis_end_y).max(0.0);
                            if bottom_spacer > 0.0 {
                                ui.allocate_space(vec2(avail_w, bottom_spacer));
                            }
                        } else if total_h > 0.0 {
                            ui.allocate_space(vec2(avail_w, total_h));
                        }

                        ui.spacing_mut().item_spacing.y = prev_spacing_y;
                    });
                ui.ctx().data_mut(|d| d.insert_temp(cache_id, cache));
                if let Some(secs) = seek_to {
                    if self.autocut.is_transitioning() {
                        self.cancel_autocut_transition(true);
                    }
                    self.autocut.bypass_segment = self
                        .autocut
                        .find_segment_at(secs)
                        .map(|s| (s.start, s.end));
                    self.autocut.last_observed_pos = secs;
                    if let Some(mpv) = &self.mpv {
                        mpv.seek_abs(secs);
                        if self.playback.eof {
                            mpv.set_paused(false);
                        }
                        self.trigger_hud(HudIcon::SeekForward, format_duration(secs));
                    }
                }
            });
    }

    fn export_transcript_file(&mut self, title: &str, as_srt: bool) {
        let dir = self.effective_download_dir();
        if let Err(e) = std::fs::create_dir_all(&dir) {
            self.toast(format!("Export failed: {e}"));
            return;
        }
        let clean = crate::ui::sanitize_filename(title);
        let ext = if as_srt { "srt" } else { "txt" };
        let path = dir.join(format!("{clean}.{ext}"));
        let content = if as_srt {
            crate::innertube::format_transcript_srt(&self.transcript)
        } else {
            crate::innertube::format_transcript_txt(&self.transcript)
        };
        match std::fs::write(&path, content) {
            Ok(()) => self.toast(format!(
                "Exported {}",
                path.file_name().and_then(|s| s.to_str()).unwrap_or(ext)
            )),
            Err(e) => self.toast(format!("Export failed: {e}")),
        }
    }
}

fn build_up_next_chips(
    w: &WatchData,
) -> Vec<(crate::model::UpNextFilterMode, String, Option<String>)> {
    use crate::model::UpNextFilterMode;

    let find_tok = |target: UpNextFilterMode| -> Option<(String, Option<String>)> {
        w.related_chips
            .iter()
            .find(|c| UpNextFilterMode::classify_chip(&c.title, &w.channel) == Some(target))
            .map(|c| (c.title.clone(), c.continuation.clone()))
    };

    let mut out = Vec::new();
    let (all_title, all_tok) = find_tok(UpNextFilterMode::All)
        .unwrap_or_else(|| ("All".to_owned(), None));
    out.push((UpNextFilterMode::All, all_title, all_tok));

    if !w.channel.trim().is_empty() && w.channel != "Unknown" {
        let (ch_title, ch_tok) = find_tok(UpNextFilterMode::FromChannel)
            .unwrap_or_else(|| (format!("From {}", w.channel), None));
        out.push((UpNextFilterMode::FromChannel, ch_title, ch_tok));
    }

    let (rel_title, rel_tok) = find_tok(UpNextFilterMode::Related)
        .unwrap_or_else(|| ("Related".to_owned(), None));
    out.push((UpNextFilterMode::Related, rel_title, rel_tok));

    let (fy_title, fy_tok) = find_tok(UpNextFilterMode::ForYou)
        .unwrap_or_else(|| ("For you".to_owned(), None));
    out.push((UpNextFilterMode::ForYou, fy_title, fy_tok));

    for c in &w.related_chips {
        if UpNextFilterMode::classify_chip(&c.title, &w.channel).is_none()
            && c.continuation.is_some()
        {
            out.push((
                UpNextFilterMode::Related,
                c.title.clone(),
                c.continuation.clone(),
            ));
        }
    }
    out
}

const EMOTE_PUA_BASE: u32 = 0xF0000;
const EMOTE_PUA_LIMIT: usize = 0xFF00;

fn encode_emote_pua(idx: usize) -> Option<char> {
    (idx < EMOTE_PUA_LIMIT)
        .then(|| char::from_u32(EMOTE_PUA_BASE + idx as u32))
        .flatten()
}

fn decode_emote_pua(ch: char) -> Option<usize> {
    let cp = ch as u32;
    if cp >= EMOTE_PUA_BASE && (cp - EMOTE_PUA_BASE) < EMOTE_PUA_LIMIT as u32 {
        Some((cp - EMOTE_PUA_BASE) as usize)
    } else {
        None
    }
}

pub(super) fn collapse_typed_emotes_to_pua(
    draft: &mut String,
    emotes: &[crate::model::LiveChatEmote],
) -> bool {
    if !draft.contains(':') || emotes.is_empty() {
        return false;
    }
    let mut changed = false;
    let mut out = String::with_capacity(draft.len());
    let mut rest = draft.as_str();
    while !rest.is_empty() {
        if rest.starts_with(':') {
            if let Some((idx, em)) = emotes
                .iter()
                .enumerate()
                .filter(|(_, e)| {
                    !e.is_locked
                        && e.url.is_some()
                        && e.shortcut.starts_with(':')
                        && e.shortcut.ends_with(':')
                        && e.shortcut.len() >= 3
                        && rest.starts_with(&e.shortcut)
                })
                .max_by_key(|(_, e)| e.shortcut.len())
            {
                if let Some(pua) = encode_emote_pua(idx) {
                    out.push(pua);
                    rest = &rest[em.shortcut.len()..];
                    changed = true;
                    continue;
                }
            }
        }
        if let Some(ch) = rest.chars().next() {
            out.push(ch);
            rest = &rest[ch.len_utf8()..];
        } else {
            break;
        }
    }
    if changed {
        *draft = out;
    }
    changed
}

pub(super) fn expand_pua_draft_for_send(draft: &str, emotes: &[crate::model::LiveChatEmote]) -> String {
    let mut out = String::with_capacity(draft.len());
    for ch in draft.chars() {
        if let Some(idx) = decode_emote_pua(ch) {
            if let Some(em) = emotes.get(idx) {
                if !em.shortcut.is_empty() {
                    out.push_str(&em.shortcut);
                } else {
                    out.push_str(&em.emoji_id);
                }
                continue;
            }
        }
        out.push(ch);
    }
    out
}

fn draw_emoji_toggle_button(ui: &mut egui::Ui, open: bool, tooltip: &str) -> bool {
    let (srect, sresp) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
    if sresp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if open || sresp.hovered() {
        ui.painter()
            .circle_filled(srect.center(), 13.5, theme::CHIP_HOVER);
    }
    theme::draw_smile_icon(
        ui.painter(),
        srect.center(),
        15.5,
        if open {
            theme::YT_BLUE
        } else {
            theme::TEXT_DIM
        },
    );
    sresp.on_hover_text(tooltip).clicked()
}

fn apply_emoji_pick(draft: &mut String, pick: EmojiPick, use_pua: bool) {
    match pick {
        EmojiPick::Custom {
            orig_idx,
            shortcut,
            has_url,
        } => {
            if use_pua && has_url {
                if let Some(pua) = encode_emote_pua(orig_idx) {
                    draft.push(pua);
                } else {
                    draft.push_str(&shortcut);
                }
            } else {
                if !draft.is_empty() && !draft.ends_with(' ') && !draft.ends_with('\n') {
                    draft.push(' ');
                }
                draft.push_str(&shortcut);
                draft.push(' ');
            }
        }
        EmojiPick::Unicode(ch) => {
            draft.push_str(ch);
        }
    }
}

/// Multiline text composer with uniform-width inline custom emote slots (no last-glyph shrinking).
fn draw_inline_emote_text_edit(
    ui: &mut egui::Ui,
    draft: &mut String,
    emotes: &[crate::model::LiveChatEmote],
    box_w: f32,
    hint: &str,
) -> egui::text_edit::TextEditOutput {
    let base_w = ui
        .fonts_mut(|f| f.glyph_width(&theme::regular(14.5), '\u{F0000}'))
        .max(5.0);
    let emote_font_size = (14.5 * (20.0 / base_w)).clamp(16.0, 38.0);
    let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
        let text = buf.as_str();
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = wrap_width;
        let normal_fmt = egui::TextFormat {
            font_id: theme::regular(12.5),
            color: theme::TEXT,
            valign: Align::Center,
            line_height: Some(21.0),
            ..Default::default()
        };
        let emote_fmt = egui::TextFormat {
            font_id: theme::regular(emote_font_size),
            extra_letter_spacing: 0.0,
            color: Color32::TRANSPARENT,
            valign: Align::Center,
            line_height: Some(21.0),
            ..Default::default()
        };
        let mut run_start = 0usize;
        for (byte_idx, ch) in text.char_indices() {
            let is_img_emote = decode_emote_pua(ch)
                .and_then(|idx| emotes.get(idx))
                .is_some_and(|em| em.url.is_some());
            if is_img_emote {
                if byte_idx > run_start {
                    job.append(&text[run_start..byte_idx], 0.0, normal_fmt.clone());
                }
                let next = byte_idx + ch.len_utf8();
                job.append(&text[byte_idx..next], 0.0, emote_fmt.clone());
                run_start = next;
            }
        }
        if run_start < text.len() {
            job.append(&text[run_start..], 0.0, normal_fmt);
        }
        ui.fonts_mut(|f| f.layout_job(job))
    };

    let te_out = egui::TextEdit::multiline(draft)
        .desired_width(box_w)
        .desired_rows(1)
        .frame(Frame::NONE)
        .font(theme::regular(12.5))
        .layouter(&mut layouter)
        .hint_text(hint)
        .show(ui);

    // Overlay crisp, uniformly sized 18x18 emoji images directly over each PUA slot.
    let icon_sz = 18.0_f32;
    for (char_idx, ch) in draft.chars().enumerate() {
        if let Some(url) = decode_emote_pua(ch)
            .and_then(|idx| emotes.get(idx))
            .and_then(|em| em.url.as_deref())
        {
            let r0 = te_out
                .galley
                .pos_from_cursor(egui::text::CCursor::new(char_idx));
            let r1 = te_out
                .galley
                .pos_from_cursor(egui::text::CCursor::new(char_idx + 1));
            let same_line = (r1.top() - r0.top()).abs() < 2.0 && r1.left() > r0.left() + 4.0;
            let cell_w = if same_line {
                (r1.left() - r0.left()).max(20.0)
            } else {
                20.0
            };
            let cx = te_out.galley_pos.x + r0.left() + cell_w * 0.5;
            let cy = te_out.galley_pos.y + r0.center().y;
            let icon_rect = Rect::from_center_size(pos2(cx, cy), vec2(icon_sz, icon_sz));
            egui::Image::new(url)
                .show_loading_spinner(false)
                .fit_to_exact_size(vec2(icon_sz, icon_sz))
                .paint_at(ui, icon_rect);
        }
    }

    te_out
}

fn draw_live_chat_inline_badge(ui: &mut egui::Ui, m: &crate::model::LiveChatMessage) {
    if let Some(ref bu) = m.badge_url {
        let img = egui::Image::new(bu)
            .show_loading_spinner(false)
            .fit_to_exact_size(vec2(14.0, 14.0));
        let resp = ui.add(img);
        if let Some(ref tip) = m.badge_tooltip {
            resp.on_hover_text(tip);
        }
    } else if m.is_member {
        let (r, resp) = ui.allocate_exact_size(vec2(13.0, 13.0), Sense::hover());
        theme::draw_icon_centered(
            ui.painter(),
            r.center(),
            icon::SPARKLES,
            11.5,
            Color32::from_rgb(43, 166, 64),
        );
        if let Some(ref tip) = m.badge_tooltip {
            resp.on_hover_text(tip);
        }
    } else if m.is_verified {
        let (r, resp) = ui.allocate_exact_size(vec2(13.0, 13.0), Sense::hover());
        ui.painter()
            .circle_filled(r.center(), 5.5, Color32::from_rgb(170, 170, 170));
        theme::draw_icon_centered(ui.painter(), r.center(), icon::CHECK, 8.5, Color32::BLACK);
        resp.on_hover_text("Verified");
    }
}

fn draw_live_chat_normal_message(ui: &mut egui::Ui, m: &crate::model::LiveChatMessage) {
    let author_col = if m.is_owner {
        Color32::from_rgb(255, 214, 0)
    } else if m.is_mod {
        Color32::from_rgb(94, 132, 241)
    } else if m.is_member {
        Color32::from_rgb(43, 166, 64)
    } else {
        theme::TEXT_DIM
    };
    let has_inline_emoji = m
        .runs
        .iter()
        .any(|r| matches!(r, LiveChatRun::Emoji { url: Some(_), .. }));
    let has_badge_widget = m.badge_url.is_some() || m.is_member || m.is_verified || m.is_owner;

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        draw_avatar(ui, m.avatar_url.as_deref(), &m.author, 22.0);
        let body_w = (ui.available_width() - 4.0).max(80.0);

        // Fast & cleanest path: single LayoutJob wraps line 2+ flush-left right under the author name!
        if !has_inline_emoji && !has_badge_widget {
            let mut job = egui::text::LayoutJob::default();
            job.wrap.max_width = body_w;
            job.append(
                &m.author,
                0.0,
                egui::TextFormat {
                    font_id: theme::semibold(12.2),
                    color: author_col,
                    ..Default::default()
                },
            );
            job.append(
                "  ",
                0.0,
                egui::TextFormat {
                    font_id: theme::regular(12.5),
                    color: theme::TEXT,
                    ..Default::default()
                },
            );
            job.append(
                &m.text,
                0.0,
                egui::TextFormat {
                    font_id: theme::regular(12.5),
                    color: theme::TEXT,
                    ..Default::default()
                },
            );
            let galley = ui.fonts_mut(|f| f.layout_job(job));
            let (rect, _) = ui.allocate_exact_size(
                vec2(body_w, galley.size().y.max(16.0)),
                Sense::hover(),
            );
            ui.painter().galley(rect.min, galley, theme::TEXT);
            return;
        }

        // Rich path (custom member badge / owner pill / inline custom emotes): word-wrapped flush-left!
        ui.allocate_ui_with_layout(
            vec2(body_w, 0.0),
            Layout::top_down(Align::LEFT),
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(3.5, 2.0);
                    if m.is_owner {
                        Frame::new()
                            .fill(Color32::from_rgb(255, 214, 0))
                            .corner_radius(4)
                            .inner_margin(Margin::symmetric(5, 0))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(&m.author)
                                        .font(theme::bold(11.5))
                                        .color(Color32::from_rgb(17, 17, 17)),
                                );
                            });
                    } else {
                        ui.label(
                            RichText::new(&m.author)
                                .font(theme::semibold(12.2))
                                .color(author_col),
                        );
                    }
                    draw_live_chat_inline_badge(ui, m);
                    ui.add_space(2.0);
                    draw_live_chat_runs_word_wrapped(ui, m);
                });
            },
        );
    });
}

fn draw_live_chat_runs_word_wrapped(ui: &mut egui::Ui, m: &crate::model::LiveChatMessage) {
    if m.runs.is_empty() {
        for word in m.text.split_whitespace() {
            ui.label(
                RichText::new(word)
                    .font(theme::regular(12.5))
                    .color(theme::TEXT),
            );
        }
        return;
    }
    for run in &m.runs {
        match run {
            LiveChatRun::Text(t) => {
                for word in t.split_whitespace() {
                    ui.label(
                        RichText::new(word)
                            .font(theme::regular(12.5))
                            .color(theme::TEXT),
                    );
                }
            }
            LiveChatRun::Emoji { alt, url } => {
                if let Some(u) = url {
                    let img = egui::Image::new(u)
                        .show_loading_spinner(false)
                        .fit_to_exact_size(vec2(18.0, 18.0));
                    let eresp = ui.add(img);
                    if !alt.is_empty() {
                        eresp.on_hover_text(alt);
                    }
                } else if !alt.is_empty() {
                    ui.label(
                        RichText::new(alt)
                            .font(theme::regular(12.5))
                            .color(theme::TEXT),
                    );
                }
            }
        }
    }
}

fn draw_live_chat_message_runs(ui: &mut egui::Ui, m: &crate::model::LiveChatMessage) {
    if m.runs.is_empty() {
        if !m.text.is_empty() {
            ui.label(
                RichText::new(&m.text)
                    .font(theme::regular(12.5))
                    .color(theme::TEXT),
            );
        }
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(3.5, 2.0);
        draw_live_chat_runs_word_wrapped(ui, m);
    });
}

fn is_ts_left_boundary(ch: char) -> bool {
    ch.is_whitespace()
        || matches!(
            ch,
            '(' | '[' | '{' | '-' | '/' | '•' | '|' | '–' | '—' | '"' | '\'' | '@'
        )
}

fn is_ts_right_boundary(ch: char) -> bool {
    ch.is_whitespace()
        || matches!(
            ch,
            ')' | ']' | '}' | ',' | '.' | '!' | '?' | ';' | ':' | '-' | '/' | '–' | '—' | '"' | '\''
        )
}

fn parse_timestamp_token(tok: &str) -> Option<f64> {
    let parts: Vec<&str> = tok.split(':').collect();
    if parts.len() != 2 && parts.len() != 3 {
        return None;
    }
    if parts.iter().any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    if parts.len() == 2 {
        if parts[0].len() > 3 || parts[1].len() != 2 {
            return None;
        }
        let m: u64 = parts[0].parse().ok()?;
        let s: u64 = parts[1].parse().ok()?;
        (s < 60).then_some((m * 60 + s) as f64)
    } else {
        if parts[0].len() > 2 || parts[1].len() != 2 || parts[2].len() != 2 {
            return None;
        }
        let h: u64 = parts[0].parse().ok()?;
        let m: u64 = parts[1].parse().ok()?;
        let s: u64 = parts[2].parse().ok()?;
        (m < 60 && s < 60).then_some((h * 3600 + m * 60 + s) as f64)
    }
}

/// Finds clickable timestamp byte ranges `(start, end, secs)` inside comment/description text.
pub(super) fn extract_timestamp_spans(text: &str, max_secs: Option<f64>) -> Vec<(usize, usize, f64)> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if !bytes[i].is_ascii_digit() {
            let ch_len = text[i..].chars().next().map_or(1, char::len_utf8);
            i += ch_len;
            continue;
        }
        let left_ok = i == 0
            || text[..i]
                .chars()
                .next_back()
                .is_some_and(is_ts_left_boundary);
        let start = i;
        let mut end = i;
        while end < bytes.len() && (bytes[end].is_ascii_digit() || bytes[end] == b':') {
            end += 1;
        }
        // Trim trailing ':' (e.g. "3:45: intro") so the timestamp token itself stays clean.
        while end > start && bytes[end - 1] == b':' {
            end -= 1;
        }
        let right_ok = end == bytes.len()
            || text[end..]
                .chars()
                .next()
                .is_some_and(is_ts_right_boundary);
        if left_ok && right_ok && end > start {
            if let Some(secs) = parse_timestamp_token(&text[start..end]) {
                let in_range = max_secs.is_none_or(|m| secs <= m + 1.0);
                if in_range {
                    out.push((start, end, secs));
                }
            }
        }
        i = end.max(i + 1);
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum RichTextAction {
    Seek(f64),
    OpenUrl(String),
    SearchHashtag(String),
}

fn trim_url_trailing_punct(raw: &str) -> &str {
    let mut s = raw;
    loop {
        let Some(last) = s.chars().last() else { break };
        let should_trim = match last {
            '.' | ',' | ';' | ':' | '!' | '?' | '>' | '"' | '\'' => true,
            ')' => {
                let opens = s.chars().filter(|&c| c == '(').count();
                let closes = s.chars().filter(|&c| c == ')').count();
                closes > opens
            }
            ']' => {
                let opens = s.chars().filter(|&c| c == '[').count();
                let closes = s.chars().filter(|&c| c == ']').count();
                closes > opens
            }
            '}' => {
                let opens = s.chars().filter(|&c| c == '{').count();
                let closes = s.chars().filter(|&c| c == '}').count();
                closes > opens
            }
            _ => false,
        };
        if should_trim {
            s = &s[..s.len() - last.len_utf8()];
        } else {
            break;
        }
    }
    s
}

/// Extracts non-overlapping clickable spans for URLs (`http://`, `https://`), `#hashtags`,
/// and timestamps (`MM:SS` / `H:MM:SS`), sorted by byte offset.
pub(super) fn extract_rich_spans(text: &str, max_secs: Option<f64>) -> Vec<(usize, usize, RichTextAction)> {
    let mut spans: Vec<(usize, usize, RichTextAction)> = Vec::new();
    let bytes = text.as_bytes();
    let len = bytes.len();

    // 1. URLs (highest priority so `#anchors` or `:80` inside URLs are not misparsed)
    let mut i = 0;
    while i < len {
        let rest = &text[i..];
        let scheme_len = if rest.starts_with("https://") {
            8
        } else if rest.starts_with("http://") {
            7
        } else {
            0
        };
        if scheme_len > 0 {
            let prev_ok = i == 0
                || text[..i]
                    .chars()
                    .next_back()
                    .is_some_and(|c| !c.is_alphanumeric());
            if prev_ok {
                let mut end = i + scheme_len;
                while end < len {
                    let ch = text[end..].chars().next().unwrap();
                    if ch.is_whitespace() || matches!(ch, '<' | '>') {
                        break;
                    }
                    end += ch.len_utf8();
                }
                let trimmed = trim_url_trailing_punct(&text[i..end]);
                if trimmed.len() > scheme_len + 2 && trimmed.contains('.') {
                    let real_end = i + trimmed.len();
                    spans.push((i, real_end, RichTextAction::OpenUrl(trimmed.to_owned())));
                    i = real_end;
                    continue;
                }
            }
        }
        let step = text[i..].chars().next().map_or(1, char::len_utf8);
        i += step;
    }

    let overlaps = |s: usize, e: usize, existing: &[(usize, usize, RichTextAction)]| {
        existing.iter().any(|&(es, ee, _)| s < ee && e > es)
    };

    // 2. Hashtags (`#petitplanet`, `#shorts`) — require at least one letter so `#1` / `#172` stay plain.
    let mut i = 0;
    while i < len {
        if bytes[i] == b'#' {
            let prev_ok = i == 0
                || text[..i]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_whitespace() || matches!(c, '(' | '[' | '{' | ',' | '/'));
            if prev_ok {
                let mut end = i + 1;
                let mut has_alpha = false;
                while end < len {
                    let ch = text[end..].chars().next().unwrap();
                    if ch.is_alphanumeric() || ch == '_' {
                        if ch.is_alphabetic() {
                            has_alpha = true;
                        }
                        end += ch.len_utf8();
                    } else {
                        break;
                    }
                }
                if has_alpha && end > i + 1 && !overlaps(i, end, &spans) {
                    spans.push((
                        i,
                        end,
                        RichTextAction::SearchHashtag(text[i..end].to_owned()),
                    ));
                    i = end;
                    continue;
                }
            }
        }
        let step = text[i..].chars().next().map_or(1, char::len_utf8);
        i += step;
    }

    // 3. Timestamps (skipped where overlapping URLs or hashtags)
    for (s, e, secs) in extract_timestamp_spans(text, max_secs) {
        if !overlaps(s, e, &spans) {
            spans.push((s, e, RichTextAction::Seek(secs)));
        }
    }

    spans.sort_by_key(|(s, _, _)| *s);
    spans
}

pub(super) fn draw_rich_text(
    ui: &mut egui::Ui,
    text: &str,
    font_size: f32,
    base_color: Color32,
    max_secs: Option<f64>,
) -> Option<RichTextAction> {
    let spans = extract_rich_spans(text, max_secs);
    let max_w = ui.available_width().max(60.0);

    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = max_w;
    let normal_fmt = egui::TextFormat {
        font_id: theme::regular(font_size),
        color: base_color,
        ..Default::default()
    };
    let link_fmt = egui::TextFormat {
        font_id: theme::medium(font_size),
        color: theme::YT_BLUE,
        ..Default::default()
    };

    let mut cursor_byte = 0usize;
    let mut char_pos = 0usize;
    let mut char_spans: Vec<(usize, usize, RichTextAction)> = Vec::with_capacity(spans.len());

    for (s, e, action) in spans {
        if s > cursor_byte {
            let plain = &text[cursor_byte..s];
            job.append(plain, 0.0, normal_fmt.clone());
            char_pos += plain.chars().count();
        }
        let tok = &text[s..e];
        let tok_chars = tok.chars().count();
        job.append(tok, 0.0, link_fmt.clone());
        char_spans.push((char_pos, char_pos + tok_chars, action));
        char_pos += tok_chars;
        cursor_byte = e;
    }
    if cursor_byte < text.len() {
        job.append(&text[cursor_byte..], 0.0, normal_fmt);
    }

    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let sense = if char_spans.is_empty() {
        Sense::hover()
    } else {
        Sense::click()
    };
    let (rect, resp) = ui.allocate_exact_size(galley.size(), sense);

    let hovered_span = if char_spans.is_empty() {
        None
    } else {
        resp.hover_pos()
            .or_else(|| {
                if resp.clicked() {
                    resp.interact_pointer_pos()
                } else {
                    None
                }
            })
            .and_then(|ptr| {
                let rel = ptr - rect.min;
                let cidx = galley.cursor_from_pos(rel).index.0;
                char_spans.iter().find_map(|(cs, ce, action)| {
                    // Fast single-line rect check first for exact bounding & underline
                    let r0 = galley.pos_from_cursor(egui::text::CCursor::new(*cs));
                    let r1 = galley.pos_from_cursor(egui::text::CCursor::new(*ce));
                    if (r0.top() - r1.top()).abs() < 2.0 {
                        let hit = Rect::from_min_max(
                            pos2(rect.left() + r0.left() - 2.0, rect.top() + r0.top()),
                            pos2(rect.left() + r1.left() + 2.0, rect.top() + r0.bottom()),
                        );
                        hit.contains(ptr).then(|| (Some(hit), action.clone()))
                    } else if cidx >= *cs && cidx < *ce {
                        // Multi-line wrapped URL/span hit-test
                        let cur_r = galley.pos_from_cursor(egui::text::CCursor::new(cidx));
                        let line_y_ok = rel.y >= cur_r.top() - 2.0 && rel.y <= cur_r.bottom() + 2.0;
                        line_y_ok.then(|| (None, action.clone()))
                    } else {
                        None
                    }
                })
            })
    };

    ui.painter().galley(rect.min, galley, base_color);

    if let Some((hit_rect_opt, action)) = hovered_span {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        if let Some(hit_rect) = hit_rect_opt {
            ui.painter().line_segment(
                [
                    pos2(hit_rect.left() + 2.0, hit_rect.bottom() - 1.5),
                    pos2(hit_rect.right() - 2.0, hit_rect.bottom() - 1.5),
                ],
                Stroke::new(1.0, theme::YT_BLUE),
            );
        }
        let tip = match &action {
            RichTextAction::Seek(secs) => format!("Jump to {}", format_duration(*secs)),
            RichTextAction::OpenUrl(url) => {
                if crate::innertube::extract_video_id(url).is_some() {
                    format!("Open video in yt-rust\n{url}")
                } else {
                    format!("Open link in browser\n{url}")
                }
            }
            RichTextAction::SearchHashtag(tag) => format!("Search {tag}"),
        };
        let clicked = resp.on_hover_text(tip).clicked();
        if clicked {
            return Some(action);
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn draw_comments_thread_ui(
    ui: &mut egui::Ui,
    owner_id: &str,
    signed_in: bool,
    comments: &mut Vec<crate::model::CommentItem>,
    comments_loading: &mut bool,
    next_token: &mut Option<String>,
    create_params: Option<&str>,
    comment_draft: &mut String,
    reload_tok: Option<String>,
    reply_target_id: &mut Option<String>,
    reply_target_author: &mut String,
    reply_draft: &mut String,
    comment_emotes: &[crate::model::LiveChatEmote],
    backend_tx: &crossbeam_channel::Sender<Request>,
    max_seek: Option<f64>,
    empty_msg: &str,
    allow_load_btn: Option<String>,
    is_post: bool,
) -> Option<RichTextAction> {
    let mut expand_replies: Option<(String, String)> = None;
    let mut text_action: Option<RichTextAction> = None;

    if signed_in {
        if let Some(params) = create_params {
            let picker_id = ui.make_persistent_id(("thread_comment_emoji", owner_id));
            let (mut picker_open, mut picker_tab, mut picker_search) = ui
                .ctx()
                .data(|d| d.get_temp::<(bool, u8, String)>(picker_id))
                .unwrap_or((false, 0, String::new()));
            let enter_pressed_no_shift =
                ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.shift);
            let mut submit = false;
            ui.horizontal_top(|ui| {
                let input_w = (ui.available_width() - 126.0).max(110.0);
                Frame::new()
                    .fill(Color32::from_rgb(20, 20, 24))
                    .stroke(Stroke::new(1.0, Color32::from_white_alpha(26)))
                    .corner_radius(10)
                    .inner_margin(Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ui.set_width((input_w - 16.0).max(74.0));
                        let te_out = draw_inline_emote_text_edit(
                            ui,
                            comment_draft,
                            comment_emotes,
                            (input_w - 16.0).max(74.0),
                            "Add a comment...",
                        );
                        if te_out.response.changed() {
                            collapse_typed_emotes_to_pua(comment_draft, comment_emotes);
                        }
                        if te_out.response.has_focus() && enter_pressed_no_shift {
                            submit = true;
                        }
                    });
                if draw_emoji_toggle_button(ui, picker_open, "Add emoji") {
                    picker_open = !picker_open;
                }
                let can_post = !comment_draft.trim().is_empty();
                if ui
                    .add_enabled(
                        can_post,
                        egui::Button::new(
                            RichText::new("Comment")
                                .font(theme::semibold(12.5))
                                .color(if can_post {
                                    Color32::from_rgb(15, 15, 15)
                                } else {
                                    theme::TEXT_DIM
                                }),
                        )
                        .fill(if can_post {
                            theme::YT_BLUE
                        } else {
                            theme::CHIP
                        })
                        .corner_radius(15)
                        .min_size(Vec2::new(82.0, 30.0)),
                    )
                    .clicked()
                {
                    submit = true;
                }
            });
            if picker_open {
                ui.add_space(6.0);
                if let Some(pick) = draw_emoji_picker_panel(
                    ui,
                    "thread_comment_emoji_picker",
                    comment_emotes,
                    &mut picker_tab,
                    &mut picker_search,
                    160.0,
                ) {
                    apply_emoji_pick(comment_draft, pick, true);
                }
            }
            if submit {
                let expanded = expand_pua_draft_for_send(comment_draft, comment_emotes);
                let body = expanded.trim().to_owned();
                if !body.is_empty() {
                    let _ = backend_tx.send(Request::PostComment {
                        video_id: owner_id.to_owned(),
                        text: body,
                        params: params.to_owned(),
                        reload_continuation: reload_tok,
                    });
                    comment_draft.clear();
                    picker_open = false;
                }
            }
            ui.ctx().data_mut(|d| {
                d.insert_temp(picker_id, (picker_open, picker_tab, picker_search))
            });
            ui.add_space(6.0);
        }
    }

    if *comments_loading && comments.is_empty() {
        ui.add_space(18.0);
        ui.vertical_centered(|ui| {
            ui.spinner();
        });
        ui.add_space(18.0);
        return None;
    }

    if comments.is_empty() {
        if let Some(tok) = allow_load_btn {
            if ui.button("Load comments").clicked() {
                *comments_loading = true;
                let _ = backend_tx.send(Request::LoadComments {
                    video_id: owner_id.to_owned(),
                    continuation: tok,
                    append: false,
                });
            }
        } else {
            ui.label(
                RichText::new(empty_msg)
                    .font(theme::regular(13.0))
                    .color(theme::TEXT_DIM),
            );
        }
        return None;
    }

    let mut open_reply_for: Option<(String, String, Option<String>)> = None;
    let mut submit_reply: Option<(String, String, String, Option<String>)> = None;
    let mut cancel_reply = false;
    let mut toggle_like_comment: Option<(String, String, bool)> = None;
    let active_reply_id = reply_target_id.clone();

    let draw_reply_box = |ui: &mut egui::Ui,
                          draft: &mut String,
                          target_author: &str,
                          parent_cid: &str,
                          rp: String,
                          replies_tok: Option<String>,
                          submit_reply: &mut Option<(String, String, String, Option<String>)>,
                          cancel_reply: &mut bool| {
        let picker_id = ui.make_persistent_id(("reply_emoji_picker", parent_cid));
        let (mut picker_open, mut picker_tab, mut picker_search) = ui
            .ctx()
            .data(|d| d.get_temp::<(bool, u8, String)>(picker_id))
            .unwrap_or((false, 0, String::new()));
        let enter_pressed_no_shift =
            ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.shift);
        let mut send_clicked = false;
        ui.add_space(4.0);
        ui.horizontal_top(|ui| {
            let rw = (ui.available_width() - 174.0).max(110.0);
            Frame::new()
                .fill(Color32::from_rgb(20, 20, 24))
                .stroke(Stroke::new(1.0, Color32::from_white_alpha(26)))
                .corner_radius(10)
                .inner_margin(Margin::symmetric(8, 3))
                .show(ui, |ui| {
                    ui.set_width((rw - 16.0).max(74.0));
                    let te_out = draw_inline_emote_text_edit(
                        ui,
                        draft,
                        comment_emotes,
                        (rw - 16.0).max(74.0),
                        &format!("Replying to {target_author}..."),
                    );
                    if te_out.response.changed() {
                        collapse_typed_emotes_to_pua(draft, comment_emotes);
                    }
                    if te_out.response.has_focus() && enter_pressed_no_shift {
                        send_clicked = true;
                    }
                });
            if draw_emoji_toggle_button(ui, picker_open, "Add emoji") {
                picker_open = !picker_open;
            }
            if ui
                .add_sized(
                    Vec2::new(60.0, 28.0),
                    egui::Button::new(
                        RichText::new("Reply")
                            .font(theme::semibold(12.0))
                            .color(Color32::from_rgb(15, 15, 15)),
                    )
                    .fill(theme::YT_BLUE)
                    .corner_radius(14),
                )
                .clicked()
            {
                send_clicked = true;
            }
            if ui
                .add_sized(
                    Vec2::new(60.0, 28.0),
                    egui::Button::new(
                        RichText::new("Cancel")
                            .font(theme::medium(12.0))
                            .color(theme::TEXT_DIM),
                    )
                    .fill(theme::CHIP)
                    .corner_radius(14),
                )
                .clicked()
            {
                *cancel_reply = true;
                picker_open = false;
            }
        });
        if picker_open {
            ui.add_space(4.0);
            if let Some(pick) = draw_emoji_picker_panel(
                ui,
                "reply_comment_emoji_picker",
                comment_emotes,
                &mut picker_tab,
                &mut picker_search,
                148.0,
            ) {
                apply_emoji_pick(draft, pick, true);
            }
        }
        if send_clicked {
            let expanded = expand_pua_draft_for_send(draft, comment_emotes);
            let rtxt = expanded.trim().to_owned();
            if !rtxt.is_empty() {
                *submit_reply = Some((parent_cid.to_owned(), rtxt, rp, replies_tok));
                picker_open = false;
            }
        }
        ui.ctx()
            .data_mut(|d| d.insert_temp(picker_id, (picker_open, picker_tab, picker_search)));
    };

    for c in comments.iter() {
        ui.horizontal_top(|ui| {
            draw_avatar(ui, c.avatar_url.as_deref(), &c.author, 32.0);
            ui.add_space(10.0);
            ui.vertical(|ui| {
                if c.is_pinned {
                    ui.horizontal(|ui| {
                        let (prect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                        theme::draw_pin_icon(
                            ui.painter(),
                            prect.center(),
                            11.0,
                            theme::TEXT_DIM,
                        );
                        ui.label(
                            RichText::new("Pinned")
                                .font(theme::medium(11.0))
                                .color(theme::TEXT_DIM),
                        );
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(&c.author).font(theme::semibold(12.5)));
                    if !c.published.is_empty() {
                        ui.label(
                            RichText::new(&c.published)
                                .font(theme::regular(11.5))
                                .color(theme::TEXT_DIM),
                        );
                    }
                });
                if let Some(act) = draw_rich_text(ui, &c.text, 13.0, theme::TEXT, max_seek) {
                    text_action = Some(act);
                }
                ui.horizontal(|ui| {
                    let can_like = signed_in
                        && if c.is_liked {
                            c.unlike_action_params.is_some()
                        } else {
                            c.like_action_params.is_some()
                        };
                    let like_col = if c.is_liked {
                        theme::YT_BLUE
                    } else {
                        theme::TEXT_DIM
                    };
                    let (lrect, lresp) = ui.allocate_exact_size(
                        vec2(22.0, 22.0),
                        if can_like { Sense::click() } else { Sense::hover() },
                    );
                    if can_like && lresp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    theme::draw_thumbs_up(
                        ui.painter(),
                        lrect.center(),
                        13.0,
                        like_col,
                        c.is_liked,
                    );
                    if can_like && lresp.on_hover_text("Like comment").clicked() {
                        if let Some(act) = if c.is_liked {
                            c.unlike_action_params.clone()
                        } else {
                            c.like_action_params.clone()
                        } {
                            toggle_like_comment = Some((c.id.clone(), act, !c.is_liked));
                        }
                    }
                    if !c.likes.is_empty() {
                        ui.label(
                            RichText::new(&c.likes)
                                .font(theme::regular(11.5))
                                .color(like_col),
                        );
                    }
                    if c.has_creator_heart {
                        ui.add_space(4.0);
                        let (hrect, hresp) =
                            ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                        theme::draw_icon_centered(
                            ui.painter(),
                            hrect.center(),
                            icon::HEART,
                            12.5,
                            theme::YT_RED,
                        );
                        hresp.on_hover_text("Hearted by creator");
                    }
                    if signed_in && c.reply_params.is_some() {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Reply")
                                        .font(theme::semibold(11.5))
                                        .color(theme::TEXT_DIM),
                                )
                                .fill(Color32::TRANSPARENT),
                            )
                            .clicked()
                        {
                            open_reply_for = Some((c.id.clone(), c.author.clone(), None));
                        }
                    }
                });
                if active_reply_id.as_deref() == Some(c.id.as_str()) {
                    if let Some(rp) = c.reply_params.clone() {
                        draw_reply_box(
                            ui,
                            reply_draft,
                            reply_target_author,
                            &c.id,
                            rp,
                            c.replies_token.clone(),
                            &mut submit_reply,
                            &mut cancel_reply,
                        );
                    }
                }
                if !c.replies.is_empty() {
                    ui.add_space(6.0);
                    for r in &c.replies {
                        ui.horizontal_top(|ui| {
                            draw_avatar(ui, r.avatar_url.as_deref(), &r.author, 24.0);
                            ui.add_space(8.0);
                            ui.vertical(|ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new(&r.author).font(theme::semibold(12.0)),
                                    );
                                    if !r.published.is_empty() {
                                        ui.label(
                                            RichText::new(&r.published)
                                                .font(theme::regular(11.0))
                                                .color(theme::TEXT_DIM),
                                        );
                                    }
                                });
                                if let Some(act) = draw_rich_text(
                                    ui,
                                    &r.text,
                                    12.5,
                                    theme::TEXT,
                                    max_seek,
                                ) {
                                    text_action = Some(act);
                                }
                                ui.horizontal(|ui| {
                                    let can_like = signed_in
                                        && if r.is_liked {
                                            r.unlike_action_params.is_some()
                                        } else {
                                            r.like_action_params.is_some()
                                        };
                                    let like_col = if r.is_liked {
                                        theme::YT_BLUE
                                    } else {
                                        theme::TEXT_DIM
                                    };
                                    let (lrect, lresp) = ui.allocate_exact_size(
                                        vec2(20.0, 20.0),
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
                                        12.0,
                                        like_col,
                                        r.is_liked,
                                    );
                                    if can_like && lresp.on_hover_text("Like reply").clicked() {
                                        if let Some(act) = if r.is_liked {
                                            r.unlike_action_params.clone()
                                        } else {
                                            r.like_action_params.clone()
                                        } {
                                            toggle_like_comment =
                                                Some((r.id.clone(), act, !r.is_liked));
                                        }
                                    }
                                    if !r.likes.is_empty() {
                                        ui.label(
                                            RichText::new(&r.likes)
                                                .font(theme::regular(11.0))
                                                .color(like_col),
                                        );
                                    }
                                    if r.has_creator_heart {
                                        let (hrect, hresp) = ui.allocate_exact_size(
                                            vec2(16.0, 16.0),
                                            Sense::hover(),
                                        );
                                        theme::draw_icon_centered(
                                            ui.painter(),
                                            hrect.center(),
                                            icon::HEART,
                                            11.5,
                                            theme::YT_RED,
                                        );
                                        hresp.on_hover_text("Hearted by creator");
                                    }
                                    let r_params =
                                        r.reply_params.as_ref().or(c.reply_params.as_ref());
                                    if signed_in && r_params.is_some() {
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new("Reply")
                                                        .font(theme::semibold(11.0))
                                                        .color(theme::TEXT_DIM),
                                                )
                                                .fill(Color32::TRANSPARENT),
                                            )
                                            .clicked()
                                        {
                                            open_reply_for = Some((
                                                r.id.clone(),
                                                r.author.clone(),
                                                Some(format!("@{} ", r.author)),
                                            ));
                                        }
                                    }
                                });
                                if active_reply_id.as_deref() == Some(r.id.as_str()) {
                                    if let Some(rp) =
                                        r.reply_params.clone().or_else(|| c.reply_params.clone())
                                    {
                                        draw_reply_box(
                                            ui,
                                            reply_draft,
                                            reply_target_author,
                                            &c.id,
                                            rp,
                                            c.replies_token.clone(),
                                            &mut submit_reply,
                                            &mut cancel_reply,
                                        );
                                    }
                                }
                            });
                        });
                        ui.add_space(4.0);
                    }
                }
                if c.replies_loading {
                    ui.spinner();
                } else if let Some(rtok) = c.replies_token.clone() {
                    let label = if c.replies.is_empty() && !c.reply_count_text.is_empty() {
                        c.reply_count_text.clone()
                    } else if c.replies.is_empty() {
                        "View replies".to_owned()
                    } else {
                        "Load more replies".to_owned()
                    };
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(format!("{}  {label}", icon::CHEVRON_DOWN))
                                    .font(theme::semibold(12.0))
                                    .color(theme::YT_BLUE),
                            )
                            .fill(Color32::TRANSPARENT),
                        )
                        .clicked()
                    {
                        expand_replies = Some((c.id.clone(), rtok));
                    }
                }
            });
        });
        ui.add_space(10.0);
    }

    if let Some((cid, act, next_liked)) = toggle_like_comment {
        for c in comments.iter_mut() {
            if c.id == cid {
                c.is_liked = next_liked;
            }
            for r in &mut c.replies {
                if r.id == cid {
                    r.is_liked = next_liked;
                }
            }
        }
        let _ = backend_tx.send(Request::PerformCommentAction {
            video_id: owner_id.to_owned(),
            comment_id: cid,
            action_params: act,
            liked: next_liked,
        });
    }
    if let Some((cid, author, prefill)) = open_reply_for {
        *reply_target_id = Some(cid);
        *reply_target_author = author;
        *reply_draft = prefill.unwrap_or_default();
    } else if cancel_reply {
        *reply_target_id = None;
        reply_target_author.clear();
        reply_draft.clear();
    } else if let Some((cid, rtxt, rp, rtok)) = submit_reply {
        let _ = backend_tx.send(Request::PostCommentReply {
            video_id: owner_id.to_owned(),
            comment_id: cid,
            text: rtxt,
            params: rp,
            replies_continuation: rtok,
        });
        *reply_target_id = None;
        reply_target_author.clear();
        reply_draft.clear();
    }
    if let Some((cid, rtok)) = expand_replies {
        if let Some(c) = comments.iter_mut().find(|c| c.id == cid) {
            c.replies_loading = true;
        }
        let _ = backend_tx.send(Request::LoadCommentReplies {
            video_id: owner_id.to_owned(),
            comment_id: cid,
            continuation: rtok,
        });
    }
    if !*comments_loading {
        if let Some(tok) = next_token.clone() {
            if crate::ui::cards::pill_button(ui, icon::CHEVRON_DOWN, "Load more comments").clicked() {
                *comments_loading = true;
                if is_post {
                    let _ = backend_tx.send(Request::LoadPostComments {
                        post_id: owner_id.to_owned(),
                        browse_id: None,
                        params: None,
                        continuation: Some(tok),
                        append: true,
                    });
                } else {
                    let _ = backend_tx.send(Request::LoadComments {
                        video_id: owner_id.to_owned(),
                        continuation: tok,
                        append: true,
                    });
                }
            }
        }
    }
    text_action
}
