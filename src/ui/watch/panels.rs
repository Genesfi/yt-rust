use std::time::{Duration, Instant};

use egui::{
    Align, Align2, Color32, CursorIcon, Frame, Layout, Margin, Rect, RichText,
    ScrollArea, Sense, Stroke, Vec2, pos2, vec2,
};

use crate::backend::Request;
use crate::i18n;
use crate::model::{LiveChatKind, LiveChatRun, WatchData};
use crate::theme::{self, icon};
use crate::ui::cards::{
    GridAction, draw_avatar, draw_thumbnail,
    draw_video_context_menu, icon_circle_button, join_meta, two_line_label,
};
use crate::ui::emoji::{EmojiPick, draw_emoji_picker_panel};
use crate::ui::{RepeatMode, RightTab, YtApp, format_duration};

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
            i18n::t("watch.panels.comments").to_owned()
        } else {
            i18n::tf(
                "watch.panels.comments_count",
                &[("count", &self.comments.len().to_string())],
            )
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
                        (theme::chip(), theme::text())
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
                    if icon_circle_button(ui, icon::X, 15.0, i18n::t("watch.panels.close_comments")) {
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
                        (theme::chip(), theme::text())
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
        let picker_id = egui::Id::unique(("watch_comment_emoji", &w.id));
        let (mut picker_open, mut picker_tab, mut picker_search) = ui
            .ctx()
            .data(|d| d.get_temp::<(bool, u8, String)>(picker_id))
            .unwrap_or((false, 0, String::new()));

        if picker_open && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            picker_open = false;
        }
        let picker_emotes = if picker_open || !self.comment_draft.is_empty() {
            self.merged_comment_emotes()
        } else {
            Vec::new()
        };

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
                .fill(theme::surface())
                .stroke(Stroke::new(1.0, theme::border()))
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
                                    i18n::t("watch.panels.add_comment_hint"),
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
                            i18n::t("watch.panels.add_comment_hint"),
                        );
                        if te_out.response.changed() {
                            collapse_typed_emotes_to_pua(&mut self.comment_draft, &picker_emotes);
                        }
                        if te_out.response.has_focus() && enter_pressed_no_shift {
                            submit = true;
                        }
                    }
                });
            if draw_emoji_toggle_button(ui, picker_open, i18n::t("watch.panels.add_emoji")) {
                picker_open = !picker_open;
            }
            let can_post = !self.comment_draft.trim().is_empty();
            if ui
                .add_enabled(
                    can_post,
                    egui::Button::new(
                        RichText::new(i18n::t("watch.panels.comment_btn"))
                            .font(theme::semibold(12.5))
                            .color(if can_post {
                                Color32::from_rgb(15, 15, 15)
                            } else {
                                theme::text_dim()
                            }),
                    )
                    .fill(if can_post {
                        theme::yt_blue()
                    } else {
                        theme::chip()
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
            i18n::t("watch.panels.comments_unavail"),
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
            i18n::t("watch.panels.no_comments"),
            None,
            true,
        ) {
            self.handle_rich_text_action(ui.ctx(), action);
        }
    }

    pub(super) fn draw_related_panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, own_scroll: bool) {
        let Some(is_live) = self.watch.as_ref().map(|w| w.is_live) else {
            return;
        };
        let has_chat = self.has_live_chat();
        let has_queue = !self.queue.is_empty() || !self.queue_history.is_empty();
        let has_transcript = !is_live;
        let mut load_transcript = false;
        if has_chat || has_queue || has_transcript {
            let draw_panel_tab = |ui: &mut egui::Ui, label: &str, selected: bool| -> bool {
                let font = theme::semibold(12.5);
                let text_col = if selected {
                    theme::text()
                } else {
                    theme::text_dim()
                };
                let galley = ui.painter().layout_no_wrap(label.to_owned(), font, text_col);
                let tab_w = (galley.size().x + 18.0).ceil();
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(tab_w, 28.0), Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let fill = if selected {
                    theme::yt_blue().gamma_multiply(0.22)
                } else if resp.hovered() {
                    theme::hover_overlay(22)
                } else {
                    theme::hover_overlay(10)
                };
                ui.painter().rect_filled(rect, 8.0, fill);
                if selected {
                    ui.painter().rect_stroke(
                        rect,
                        8.0,
                        Stroke::new(1.0, theme::yt_blue().gamma_multiply(0.55)),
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
                        theme::text()
                    } else {
                        theme::text_dim()
                    },
                );
                resp.clicked()
            };
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                if draw_panel_tab(ui, i18n::t("watch.panels.up_next"), self.right_tab == RightTab::UpNext) {
                    self.right_tab = RightTab::UpNext;
                }
                if has_queue
                    && draw_panel_tab(
                        ui,
                        &if self.queue.is_empty() {
                            i18n::t("watch.panels.queue").to_owned()
                        } else {
                            i18n::tf(
                                "watch.panels.queue_count",
                                &[("count", &self.queue.len().to_string())],
                            )
                        },
                        self.right_tab == RightTab::Queue,
                    )
                {
                    self.right_tab = RightTab::Queue;
                }
                if has_chat
                    && draw_panel_tab(
                        ui,
                        if is_live {
                            i18n::t("watch.panels.live_chat")
                        } else {
                            i18n::t("watch.panels.chat_replay")
                        },
                        self.right_tab == RightTab::LiveChat,
                    )
                {
                    self.right_tab = RightTab::LiveChat;
                }
                if has_transcript
                    && draw_panel_tab(ui, i18n::t("watch.panels.transcript"), self.right_tab == RightTab::Transcript)
                {
                    self.right_tab = RightTab::Transcript;
                    if self.transcript.is_empty() && !self.transcript_loading && !self.stt.running {
                        load_transcript = true;
                    }
                }
            });
            ui.add_space(8.0);
        } else {
            ui.label(RichText::new(i18n::t("watch.panels.up_next")).font(theme::semibold(15.5)));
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
        if has_chat && self.right_tab == RightTab::LiveChat {
            self.draw_live_chat_panel(ui, ctx, own_scroll, false);
            return;
        }
        let Some(w) = self.watch.as_ref() else {
            return;
        };
        let now_id = w.id.clone();
        let now_title = w.title.clone();
        let now_channel = w.channel.clone();

        if has_queue && self.right_tab == RightTab::Queue {
            crate::diag::set_ui_subphase(crate::diag::UiSubPhase::WatchRelatedQueue);
            let mut clear_queue = false;
            let mut toggle_queue_auto = false;
            let queued_lbl = i18n::tf(
                "watch.panels.queued_count",
                &[("count", &self.queue.len().to_string())],
            );
            let queued_w = ui
                .painter()
                .layout_no_wrap(queued_lbl.clone(), theme::semibold(12.5), theme::text_dim())
                .size()
                .x;
            let clear_lbl = i18n::t("common.clear");
            let clear_tw = ui
                .painter()
                .layout_no_wrap(clear_lbl.to_owned(), theme::medium(12.0), theme::text())
                .size()
                .x;
            let clear_w = (26.0 + clear_tw + 10.0).max(66.0);
            let save_lbl = i18n::t("watch.actions.save");
            let save_w = if self.signed_in {
                let save_tw = ui
                    .painter()
                    .layout_no_wrap(save_lbl.to_owned(), theme::medium(12.0), theme::text())
                    .size()
                    .x;
                (27.0 + save_tw + 10.0).max(64.0)
            } else {
                0.0
            };
            let auto_on = self.autocut_config.auto_run != crate::autocut::AutoRunMode::Off;
            let auto_lbl = if self.autocut.ai_loading {
                i18n::t("watch.panels.ai_cutting")
            } else if auto_on {
                i18n::t("watch.panels.autocut_on")
            } else {
                i18n::t("watch.panels.autocut")
            };
            let teal = if theme::is_dark() {
                Color32::from_rgb(56, 208, 176)
            } else {
                Color32::from_rgb(13, 148, 136)
            };
            let acol = if auto_on { teal } else { theme::text() };
            let auto_galley = ui.painter().layout_no_wrap(
                auto_lbl.to_owned(),
                theme::medium(11.5),
                acol,
            );
            let auto_w = (auto_galley.size().x + 34.0).max(76.0);
            let icon_btn_w = 28.0_f32;
            let extra_controls_w = icon_btn_w * 2.0 + 6.0 * 2.0;
            let btn_count = if self.signed_in { 3.0 } else { 2.0 };
            let full_buttons_w =
                extra_controls_w + auto_w + save_w + clear_w + (btn_count - 1.0) * 6.0;
            let avail_w = ui.available_width();
            let compact_btns = queued_w + 10.0 + full_buttons_w > avail_w;
            let active_buttons_w = if compact_btns {
                extra_controls_w + btn_count * icon_btn_w + (btn_count - 1.0) * 6.0
            } else {
                full_buttons_w
            };
            let single_row = queued_w + 10.0 + active_buttons_w <= avail_w;

            let mut cycle_loop = false;
            let mut toggle_shuffle = false;
            let draw_loop_btn = |ui: &mut egui::Ui, cycle_loop: &mut bool| {
                let (lrect, lresp) =
                    ui.allocate_exact_size(Vec2::new(icon_btn_w, 26.0), Sense::click());
                let lhov = ui
                    .ctx()
                    .animate_bool_with_time(lresp.id, lresp.hovered(), 0.12);
                if lresp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let active = self.repeat_mode != RepeatMode::Off;
                let lfill = if active {
                    theme::yt_blue().gamma_multiply(0.22)
                } else {
                    theme::lerp_color(theme::chip(), theme::chip_hover(), lhov)
                };
                let lcol = if active {
                    theme::yt_blue()
                } else {
                    theme::text()
                };
                ui.painter().rect_filled(lrect, 8.0, lfill);
                super::popovers::draw_repeat_icon(
                    ui.painter(),
                    lrect.center(),
                    self.repeat_mode == RepeatMode::One,
                    lcol,
                );
                let tip = match self.repeat_mode {
                    RepeatMode::Off => i18n::t("watch.panels.queue_loop_off_tip"),
                    RepeatMode::All => i18n::t("watch.panels.queue_loop_all_tip"),
                    RepeatMode::One => i18n::t("watch.panels.queue_loop_one_tip"),
                };
                if lresp.on_hover_text(tip).clicked() {
                    *cycle_loop = true;
                }
            };

            let draw_shuffle_btn = |ui: &mut egui::Ui, toggle_shuffle: &mut bool| {
                let (shrect, shresp) =
                    ui.allocate_exact_size(Vec2::new(icon_btn_w, 26.0), Sense::click());
                let shhov = ui
                    .ctx()
                    .animate_bool_with_time(shresp.id, shresp.hovered(), 0.12);
                if shresp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let shfill = if self.queue_shuffle {
                    theme::yt_blue().gamma_multiply(0.22)
                } else {
                    theme::lerp_color(theme::chip(), theme::chip_hover(), shhov)
                };
                let shcol = if self.queue_shuffle {
                    theme::yt_blue()
                } else {
                    theme::text()
                };
                ui.painter().rect_filled(shrect, 8.0, shfill);
                super::popovers::draw_shuffle_icon(ui.painter(), shrect.center(), shcol);
                let tip = if self.queue_shuffle {
                    i18n::t("watch.panels.queue_shuffle_on_tip")
                } else {
                    i18n::t("watch.panels.queue_shuffle_off_tip")
                };
                if shresp.on_hover_text(tip).clicked() {
                    *toggle_shuffle = true;
                }
            };

            let draw_clear_btn = |ui: &mut egui::Ui, clear_queue: &mut bool| {
                let w = if compact_btns { icon_btn_w } else { clear_w };
                let (crect, cresp) =
                    ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::click());
                let chov = ui
                    .ctx()
                    .animate_bool_with_time(cresp.id, cresp.hovered(), 0.12);
                if cresp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                ui.painter().rect_filled(
                    crect,
                    8.0,
                    theme::lerp_color(theme::chip(), theme::chip_hover(), chov),
                );
                let icon_x = if compact_btns {
                    crect.center().x
                } else {
                    crect.left() + 15.0
                };
                theme::draw_icon_centered(
                    ui.painter(),
                    pos2(icon_x, crect.center().y),
                    icon::TRASH_2,
                    12.5,
                    theme::text(),
                );
                if !compact_btns {
                    ui.painter().text(
                        pos2(crect.left() + 26.0, crect.center().y),
                        Align2::LEFT_CENTER,
                        clear_lbl,
                        theme::medium(12.0),
                        theme::text(),
                    );
                }
                let clicked = if compact_btns {
                    cresp.on_hover_text(clear_lbl).clicked()
                } else {
                    cresp.clicked()
                };
                if clicked {
                    *clear_queue = true;
                }
            };

            let mut draw_save_btn = |ui: &mut egui::Ui| {
                let w = if compact_btns { icon_btn_w } else { save_w };
                let (srect, sresp) =
                    ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::click());
                let shov = ui
                    .ctx()
                    .animate_bool_with_time(sresp.id, sresp.hovered(), 0.12);
                if sresp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let sfill = if self.save_queue_open {
                    theme::yt_blue().gamma_multiply(0.22)
                } else {
                    theme::lerp_color(theme::chip(), theme::chip_hover(), shov)
                };
                let scol = if self.save_queue_open {
                    theme::yt_blue()
                } else {
                    theme::text()
                };
                ui.painter().rect_filled(srect, 8.0, sfill);
                let icon_x = if compact_btns {
                    srect.center().x
                } else {
                    srect.left() + 15.0
                };
                theme::draw_icon_centered(
                    ui.painter(),
                    pos2(icon_x, srect.center().y),
                    icon::LIST_PLUS,
                    13.0,
                    scol,
                );
                if !compact_btns {
                    ui.painter().text(
                        pos2(srect.left() + 27.0, srect.center().y),
                        Align2::LEFT_CENTER,
                        save_lbl,
                        theme::medium(12.0),
                        scol,
                    );
                }
                if sresp
                    .on_hover_text(i18n::t("watch.panels.save_queue_tip"))
                    .clicked()
                {
                    self.save_queue_open = !self.save_queue_open;
                    if self.save_queue_open && self.save_queue_title.is_empty() {
                        self.save_queue_title =
                            i18n::t("watch.panels.saved_queue_default").to_owned();
                    }
                }
            };

            let draw_auto_btn = |ui: &mut egui::Ui, toggle_queue_auto: &mut bool| {
                let w = if compact_btns { icon_btn_w } else { auto_w };
                let (arect, aresp) =
                    ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::click());
                let ahov = ui
                    .ctx()
                    .animate_bool_with_time(aresp.id, aresp.hovered(), 0.12);
                if aresp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let afill = if auto_on {
                    teal.gamma_multiply(0.24)
                } else {
                    theme::lerp_color(theme::chip(), theme::chip_hover(), ahov)
                };
                ui.painter().rect_filled(arect, 8.0, afill);
                let icon_x = if compact_btns {
                    arect.center().x
                } else {
                    arect.left() + 14.0
                };
                theme::draw_icon_centered(
                    ui.painter(),
                    pos2(icon_x, arect.center().y),
                    icon::SPARKLES,
                    12.0,
                    acol,
                );
                if !compact_btns {
                    ui.painter().galley(
                        pos2(
                            arect.left() + 24.0,
                            arect.center().y - auto_galley.size().y * 0.5,
                        ),
                        auto_galley.clone(),
                        acol,
                    );
                }
                let auto_tip = if auto_on {
                    i18n::t("watch.panels.queue_autocut_on_tip")
                } else {
                    i18n::t("watch.panels.queue_autocut_off_tip")
                };
                if aresp.on_hover_text(auto_tip).clicked() {
                    *toggle_queue_auto = true;
                }
            };

            if single_row {
                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_width(), 26.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.label(
                            RichText::new(&queued_lbl)
                                .font(theme::semibold(12.5))
                                .color(theme::text_dim()),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            draw_clear_btn(ui, &mut clear_queue);
                            if self.signed_in {
                                draw_save_btn(ui);
                            }
                            draw_auto_btn(ui, &mut toggle_queue_auto);
                            draw_shuffle_btn(ui, &mut toggle_shuffle);
                            draw_loop_btn(ui, &mut cycle_loop);
                        });
                    },
                );
            } else {
                ui.label(
                    RichText::new(&queued_lbl)
                        .font(theme::semibold(12.5))
                        .color(theme::text_dim()),
                );
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    draw_loop_btn(ui, &mut cycle_loop);
                    draw_shuffle_btn(ui, &mut toggle_shuffle);
                    draw_auto_btn(ui, &mut toggle_queue_auto);
                    if self.signed_in {
                        draw_save_btn(ui);
                    }
                    draw_clear_btn(ui, &mut clear_queue);
                });
            }
            if cycle_loop {
                self.cycle_repeat_mode();
            }
            if toggle_shuffle {
                self.toggle_queue_shuffle();
            }
            if toggle_queue_auto {
                use crate::autocut::AutoRunMode;
                if self.autocut_config.auto_run == AutoRunMode::Off {
                    self.autocut_config.auto_run = AutoRunMode::QueueOnly;
                    self.autocut.auto_ran_for_video = false;
                    self.maybe_auto_run_autocut();
                    self.toast(i18n::t("watch.panels.queue_autocut_on_toast"));
                } else {
                    self.autocut_config.auto_run = AutoRunMode::Off;
                    self.toast(i18n::t("watch.panels.queue_autocut_off_toast"));
                }
            }
            if clear_queue {
                self.queue.clear();
                self.queue_history.clear();
                self.queue_repeat_overflow.clear();
                self.queue_shuffle = false;
                self.active_mix_id = None;
                self.active_mix_title.clear();
                self.active_mix_continuation = None;
                self.active_mix_loading = false;
                self.queue_drag_idx = None;
                self.queue_drag_origin = None;
                self.queue_drag_active = false;
                self.save_queue_open = false;
                self.sync_loop_file();
                self.persist_queue();
                self.right_tab = RightTab::UpNext;
                return;
            }
            if self.active_mix_id.is_some() {
                ui.add_space(4.0);
                Frame::new()
                    .fill(theme::yt_blue().gamma_multiply(0.14))
                    .stroke(Stroke::new(1.0, theme::yt_blue().gamma_multiply(0.35)))
                    .corner_radius(8)
                    .inner_margin(Margin::symmetric(8, 5))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            theme::draw_icon(ui, icon::RADIO, 13.5, theme::yt_blue());
                            ui.add_space(4.0);
                            let lbl = if self.active_mix_title.is_empty() {
                                i18n::t("watch.panels.mix_radio_autorefill").to_owned()
                            } else {
                                i18n::tf(
                                    "watch.panels.mix_autorefill",
                                    &[("title", &self.active_mix_title)],
                                )
                            };
                            ui.add(
                                egui::Label::new(
                                    RichText::new(lbl)
                                        .font(theme::medium(11.5))
                                        .color(theme::text()),
                                )
                                .truncate(),
                            );
                            if self.active_mix_loading {
                                ui.spinner();
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if icon_circle_button(ui, icon::X, 11.5, i18n::t("watch.panels.stop_mix_tip")) {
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
                    .fill(theme::surface())
                    .stroke(Stroke::new(1.0, theme::border()))
                    .corner_radius(10)
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let input_w = (ui.available_width() - 92.0).max(90.0);
                            let te = ui.add_sized(
                                Vec2::new(input_w, 28.0),
                                egui::TextEdit::singleline(&mut self.save_queue_title)
                                    .hint_text(i18n::t("watch.panels.playlist_title_hint")),
                            );
                            let submit = ui
                                .add_sized(
                                    Vec2::new(66.0, 28.0),
                                    egui::Button::new(
                                        RichText::new(i18n::t("watch.actions.save"))
                                            .font(theme::semibold(12.0))
                                            .color(theme::on_accent()),
                                    )
                                    .fill(theme::yt_blue())
                                    .corner_radius(7),
                                )
                                .clicked()
                                || (te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                            if submit {
                                let title = self.save_queue_title.trim().to_owned();
                                if !title.is_empty() {
                                    let mut seen = std::collections::HashSet::new();
                                    let mut video_ids = Vec::new();
                                    for item in &self.queue_history {
                                        if !item.id.starts_with("local:")
                                            && seen.insert(item.id.clone())
                                        {
                                            video_ids.push(item.id.clone());
                                        }
                                    }
                                    if !now_id.starts_with("local:") && seen.insert(now_id.clone())
                                    {
                                        video_ids.push(now_id.clone());
                                    }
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
                                        self.toast(i18n::t("watch.panels.no_yt_in_queue"));
                                    }
                                }
                            }
                            if icon_circle_button(ui, icon::X, 13.0, i18n::t("common.cancel")) {
                                self.save_queue_open = false;
                            }
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(i18n::t("cards.visibility"))
                                    .font(theme::regular(11.0))
                                    .color(theme::text_dim()),
                            );
                            for vis in crate::model::PlaylistPrivacy::ALL {
                                let selected = self.save_queue_privacy == vis;
                                if ui
                                    .selectable_label(
                                        selected,
                                        RichText::new(vis.label())
                                            .font(theme::semibold(11.0))
                                            .color(if selected {
                                                theme::yt_blue()
                                            } else {
                                                theme::text_dim()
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
            let now_dur_text = if self.playback.duration > 1.0 {
                format_duration(self.playback.duration)
            } else {
                String::new()
            };
            let now_thumb_url = if !now_id.starts_with("local:") {
                format!("https://i.ytimg.com/vi/{now_id}/mqdefault.jpg")
            } else {
                String::new()
            };
            let now_watched = if self.playback.duration > 1.0 {
                Some((self.playback.time_pos / self.playback.duration).clamp(0.0, 1.0) as f32)
            } else {
                None
            };

            let mut play_hist_idx = None;
            let mut remove_hist_idx = None;
            let mut play_idx = None;
            let mut remove_idx = None;
            let mut move_top_idx = None;
            let mut drag_start: Option<(usize, egui::Pos2)> = None;
            let mut queue_reordered = false;
            let mut row_rects: Vec<(usize, Rect)> = Vec::with_capacity(16);
            let cur_drag_idx = self.queue_drag_idx;
            let cur_drag_active = self.queue_drag_active;
            let (prim_pressed, prim_down, ptr_pos) = ui.ctx().input(|i| {
                (
                    i.pointer.primary_pressed(),
                    i.pointer.primary_down(),
                    i.pointer.interact_pos(),
                )
            });
            let scroll_vid_key = egui::Id::unique("queue_panel_last_scroll_vid");
            let last_scroll_vid = ui.ctx().data(|d| d.get_temp::<String>(scroll_vid_key));
            let should_auto_scroll = !cur_drag_active
                && !now_id.is_empty()
                && last_scroll_vid.as_deref() != Some(now_id.as_str());
            let q_da = crate::ui::cards::read_dearrow_overlay(ctx);
            ScrollArea::vertical().id_salt("queue_scroll").show(ui, |ui| {
                let q_history_len = self.queue_history.len();
                for (hi, hitem) in self.queue_history.iter().enumerate() {
                    let combined_idx = hi;
                    let (hrect, hresp) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 82.0),
                        Sense::click_and_drag(),
                    );
                    if !ui.is_rect_visible(hrect) {
                        ui.add_space(4.0);
                        continue;
                    }
                    row_rects.push((combined_idx, hrect));
                    if prim_pressed && ptr_pos.is_some_and(|p| hrect.contains(p)) {
                        if let Some(p) = ptr_pos {
                            drag_start = Some((combined_idx, p));
                        }
                    }
                    let is_dragging = cur_drag_idx == Some(combined_idx) && cur_drag_active;
                    if is_dragging {
                        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                        ui.painter().rect_filled(hrect, 8.0, theme::chip());
                        ui.painter().rect_stroke(
                            hrect,
                            8.0,
                            Stroke::new(1.5, theme::yt_blue()),
                            egui::StrokeKind::Inside,
                        );
                    } else if hresp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        ui.painter().rect_filled(hrect, 8.0, theme::surface());
                    }
                    let (htitle, _) = q_da.title(&hitem.id, &hitem.title);
                    let hthumb = q_da.thumbnail(&hitem.id, &hitem.thumbnail_url);
                    let inner = hrect.shrink(6.0);
                    let num_w = 18.0;
                    let remove_w = 28.0;
                    let thumb_sz = Vec2::new(124.0, 70.0);
                    ui.painter().text(
                        pos2(inner.left() + num_w * 0.5, inner.center().y),
                        Align2::CENTER_CENTER,
                        format!("{}", hi + 1),
                        theme::semibold(11.5),
                        theme::text_faint(),
                    );
                    let thumb_x = inner.left() + num_w + 4.0;
                    let thumb_rect =
                        Rect::from_min_size(pos2(thumb_x, inner.top()), thumb_sz);
                    let mut thumb_ui = ui.new_child(egui::UiBuilder::new().max_rect(thumb_rect));
                    draw_thumbnail(
                        &mut thumb_ui,
                        hthumb,
                        &hitem.duration_text,
                        thumb_sz,
                        6.0,
                        hitem.watched_percent,
                    );
                    let text_left = thumb_x + thumb_sz.x + 8.0;
                    let text_right = (inner.right() - remove_w - 4.0).max(text_left + 40.0);
                    let text_rect = Rect::from_min_max(
                        pos2(text_left, inner.top()),
                        pos2(text_right, inner.bottom()),
                    );
                    let mut text_ui = ui.new_child(egui::UiBuilder::new().max_rect(text_rect));
                    text_ui.set_clip_rect(text_ui.clip_rect().intersect(text_rect));
                    text_ui.add(two_line_label(
                        htitle,
                        theme::medium(12.5),
                        theme::text_dim(),
                        text_rect.width(),
                    ));
                    text_ui.add(
                        egui::Label::new(
                            RichText::new(&hitem.channel)
                                .font(theme::regular(11.5))
                                .color(theme::text_faint()),
                        )
                        .truncate(),
                    );
                    let hx_rect = Rect::from_center_size(
                        pos2(inner.right() - remove_w * 0.5, inner.center().y),
                        Vec2::splat(26.0),
                    );
                    let hx_resp = ui.interact(
                        hx_rect,
                        ui.make_persistent_id(("queue_hist_rm", &hitem.id, hi)),
                        Sense::click(),
                    );
                    let hx_hov = ui.ctx().animate_bool_responsive(
                        ui.make_persistent_id(("queue_hist_rm_h", &hitem.id, hi)),
                        hx_resp.hovered(),
                    );
                    if hx_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if hx_hov > 0.01 {
                        ui.painter().circle_filled(
                            hx_rect.center(),
                            13.0,
                            theme::hover_overlay((26.0 * hx_hov) as u8),
                        );
                    }
                    theme::draw_icon_centered(
                        ui.painter(),
                        hx_rect.center(),
                        icon::X,
                        13.5,
                        if hx_resp.hovered() {
                            theme::text()
                        } else {
                            theme::text_dim()
                        },
                    );
                    let hx_hovered = hx_resp.hovered();
                    if hx_resp
                        .on_hover_text(i18n::t("watch.panels.remove_from_queue"))
                        .clicked()
                    {
                        remove_hist_idx = Some(hi);
                    }
                    if hresp.clicked() && !hx_hovered && !cur_drag_active {
                        play_hist_idx = Some(hi);
                    }
                    ui.add_space(4.0);
                }

                // Currently playing row (draggable across the full queue order)
                {
                    let combined_idx = q_history_len;
                    let (act_rect, act_resp) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 82.0),
                        Sense::click_and_drag(),
                    );
                    if should_auto_scroll {
                        ui.scroll_to_rect(act_rect, Some(Align::Center));
                        ui.ctx()
                            .data_mut(|d| d.insert_temp(scroll_vid_key, now_id.clone()));
                    }
                    if ui.is_rect_visible(act_rect) {
                        row_rects.push((combined_idx, act_rect));
                        if prim_pressed && ptr_pos.is_some_and(|p| act_rect.contains(p)) {
                            if let Some(p) = ptr_pos {
                                drag_start = Some((combined_idx, p));
                            }
                        }
                        let is_dragging = cur_drag_idx == Some(combined_idx) && cur_drag_active;
                        if is_dragging {
                            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                        } else if act_resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::Grab);
                        }
                        ui.painter().rect_filled(
                            act_rect,
                            8.0,
                            if is_dragging {
                                theme::chip()
                            } else if theme::is_dark() {
                                Color32::from_rgba_unmultiplied(64, 52, 42, 160)
                            } else {
                                theme::yt_blue().gamma_multiply(0.14)
                            },
                        );
                        if is_dragging {
                            ui.painter().rect_stroke(
                                act_rect,
                                8.0,
                                Stroke::new(1.5, theme::yt_blue()),
                                egui::StrokeKind::Inside,
                            );
                        }
                        let (now_title_da, _) = q_da.title(&now_id, &now_title);
                        let now_thumb_da = q_da.thumbnail(&now_id, &now_thumb_url);
                        let inner = act_rect.shrink(6.0);
                        let num_w = 18.0;
                        let remove_w = 28.0;
                        let thumb_sz = Vec2::new(124.0, 70.0);
                        theme::draw_icon_centered(
                            ui.painter(),
                            pos2(inner.left() + num_w * 0.5, inner.center().y),
                            if self.playback.paused {
                                icon::PAUSE
                            } else {
                                icon::PLAY
                            },
                            11.0,
                            theme::text(),
                        );
                        let thumb_x = inner.left() + num_w + 4.0;
                        let thumb_rect =
                            Rect::from_min_size(pos2(thumb_x, inner.top()), thumb_sz);
                        let mut thumb_ui = ui.new_child(egui::UiBuilder::new().max_rect(thumb_rect));
                        draw_thumbnail(
                            &mut thumb_ui,
                            now_thumb_da,
                            &now_dur_text,
                            thumb_sz,
                            6.0,
                            now_watched,
                        );
                        let text_left = thumb_x + thumb_sz.x + 8.0;
                        let text_right = (inner.right() - remove_w - 4.0).max(text_left + 40.0);
                        let text_rect = Rect::from_min_max(
                            pos2(text_left, inner.top()),
                            pos2(text_right, inner.bottom()),
                        );
                        let mut text_ui = ui.new_child(egui::UiBuilder::new().max_rect(text_rect));
                        text_ui.set_clip_rect(text_ui.clip_rect().intersect(text_rect));
                        text_ui.add(two_line_label(
                            now_title_da,
                            theme::semibold(12.5),
                            theme::text(),
                            text_rect.width(),
                        ));
                        text_ui.add(
                            egui::Label::new(
                                RichText::new(&now_channel)
                                    .font(theme::regular(11.5))
                                    .color(theme::text_dim()),
                            )
                            .truncate(),
                        );
                    }
                    ui.add_space(4.0);
                }

                for (qi, item) in self.queue.iter().enumerate() {
                    let combined_idx = q_history_len + 1 + qi;
                    let (row_rect, row_resp) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 82.0),
                        Sense::click_and_drag(),
                    );
                    if !ui.is_rect_visible(row_rect) {
                        ui.add_space(4.0);
                        continue;
                    }
                    if q_da.should_request(item) {
                        crate::ui::cards::record_dearrow_miss(ctx, &item.id);
                    }
                    let (q_title, _) = q_da.title(&item.id, &item.title);
                    let q_thumb = q_da.thumbnail(&item.id, &item.thumbnail_url);
                    row_rects.push((combined_idx, row_rect));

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
                        if let Some(p) = ptr_pos {
                            drag_start = Some((combined_idx, p));
                        }
                    }
                    let is_dragging = cur_drag_idx == Some(combined_idx) && cur_drag_active;
                    let hover_t = ui
                        .ctx()
                        .animate_bool_with_time(row_resp.id, row_resp.hovered(), 0.12);
                    if is_dragging {
                        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                    } else if row_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }

                    let row_fill = if is_dragging {
                        theme::chip()
                    } else if hover_t > 0.01 {
                        theme::surface().gamma_multiply(hover_t)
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
                            Stroke::new(1.5, theme::yt_blue()),
                            egui::StrokeKind::Inside,
                        );
                    }

                    let thumb_w = 122.0;
                    let thumb_h = 68.0;
                    let idx_pos = pos2(inner.left() + num_w * 0.5, inner.center().y);
                    ui.painter().text(
                        idx_pos,
                        Align2::CENTER_CENTER,
                        format!("{}", q_history_len + qi + 2),
                        theme::semibold(11.5),
                        if qi == 0 {
                            theme::yt_blue()
                        } else {
                            theme::text_dim()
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
                            theme::hover_overlay((26.0 * x_hov) as u8),
                        );
                    }
                    theme::draw_icon_centered(
                        ui.painter(),
                        x_rect.center(),
                        icon::X,
                        13.5,
                        if x_resp.hovered() {
                            theme::text()
                        } else {
                            theme::text_dim()
                        },
                    );
                    let x_hovered = x_resp.hovered();
                    if x_resp.on_hover_text(i18n::t("watch.panels.remove_from_queue")).clicked() {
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
                    text_ui.add(two_line_label(
                        q_title,
                        theme::medium(12.5),
                        theme::text(),
                        (text_rect.width() - 4.0).max(40.0),
                    ));
                    text_ui.add(
                        egui::Label::new(
                            RichText::new(&item.channel)
                                .font(theme::regular(11.5))
                                .color(theme::text_dim()),
                        )
                        .truncate(),
                    );

                    row_resp.context_menu(|ui| {
                        ui.set_width(204.0);
                        ui.set_max_width(204.0);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        if crate::ui::cards::draw_menu_action_row(ui, icon::PLAY, i18n::t("watch.panels.play_now"), false)
                        {
                            play_idx = Some(qi);
                            ui.close();
                        }
                        if qi > 0
                            && crate::ui::cards::draw_menu_action_row(
                                ui,
                                icon::CHEVRON_UP,
                                i18n::t("watch.panels.move_to_top"),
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
                            i18n::t("watch.panels.remove_from_queue"),
                            true,
                        ) {
                            remove_idx = Some(qi);
                            ui.close();
                        }
                    });
                    if row_resp.clicked() && !x_hovered && !cur_drag_active {
                        play_idx = Some(qi);
                    }
                    ui.add_space(4.0);
                }
            });
            if let Some((ci, p)) = drag_start {
                self.queue_drag_idx = Some(ci);
                self.queue_drag_origin = Some((p, Instant::now()));
                self.queue_drag_active = false;
            }

            // Live left-click hold & drag reordering across all Queue items (history, current, upcoming)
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
                            if reorder_combined_queue(
                                &mut self.queue_history,
                                &mut self.queue,
                                drag_i,
                                target_i,
                            ) {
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
            if let Some(hi) = remove_hist_idx {
                if hi < self.queue_history.len() {
                    self.queue_history.remove(hi);
                    self.queue_drag_idx = None;
                    self.queue_drag_origin = None;
                    self.queue_drag_active = false;
                    self.persist_queue();
                    if self.queue.is_empty() && self.queue_history.is_empty() {
                        self.right_tab = RightTab::UpNext;
                    }
                }
            } else if let Some(hi) = play_hist_idx {
                self.play_from_queue_history(hi);
            } else if let Some(i) = remove_idx {
                self.queue.remove(i);
                self.queue_drag_idx = None;
                self.queue_drag_origin = None;
                self.queue_drag_active = false;
                self.persist_queue();
                if self.queue.is_empty() && self.queue_history.is_empty() {
                    self.right_tab = RightTab::UpNext;
                }
            } else if let Some(i) = play_idx {
                self.queue_drag_idx = None;
                self.queue_drag_origin = None;
                self.queue_drag_active = false;
                if let Some(next) = self.advance_queue_at(i) {
                    self.maybe_refill_mix_queue();
                    self.open_video(next);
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
                                    theme::chip()
                                };
                                let text_col = if selected {
                                    Color32::from_rgb(15, 15, 15)
                                } else {
                                    theme::text()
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
                        .color(theme::text_dim()),
                );
            });
            ui.add_space(4.0);
        }

        let related_vid = w.id.clone();
        let related_cont = w.related_continuation.clone();
        let related_loading = self.up_next_loading;
        let related_indices: Vec<usize> = w
            .related
            .iter()
            .enumerate()
            .filter(|(_, it)| !it.is_short() && !self.is_video_hidden(it, true))
            .map(|(i, _)| i)
            .collect();
        let mut right_action: Option<GridAction> = None;
        let mut load_more_related = false;
        let row_inset = if own_scroll { 10.0 } else { 0.0 };
        let da = crate::ui::cards::read_dearrow_overlay(ctx);
        let mut draw_related_rows = |ui: &mut egui::Ui| {
            for &rel_idx in &related_indices {
                let item = &w.related[rel_idx];
                let row_w = (ui.available_width() - row_inset).max(200.0);
                let (row_rect, row_resp) =
                    ui.allocate_exact_size(Vec2::new(row_w, 94.0), Sense::click());
                if !ui.is_rect_visible(row_rect) {
                    ui.add_space(4.0);
                    continue;
                }
                if da.should_request(item) {
                    crate::ui::cards::record_dearrow_miss(ctx, &item.id);
                }
                let (rel_title, is_da_title) = da.title(&item.id, &item.title);
                let rel_thumb = da.thumbnail(&item.id, &item.thumbnail_url);
                let row_hovered = row_resp.hovered() || ui.rect_contains_pointer(row_rect);
                let hover_t = ui
                    .ctx()
                    .animate_bool_with_time(row_resp.id, row_hovered, 0.12);
                if row_hovered {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if hover_t > 0.01 {
                    ui.painter().rect_filled(
                        row_rect,
                        8.0,
                        theme::surface().gamma_multiply(hover_t),
                    );
                }
                let inner = row_rect.shrink(4.0);
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
                let rclip = child.clip_rect().intersect(inner);
                child.set_clip_rect(rclip);
                child.horizontal(|ui| {
                    let thumb_size = Vec2::new(152.0, 86.0);
                    let thumb_rect = draw_thumbnail(
                        ui,
                        rel_thumb,
                        &item.duration_text,
                        thumb_size,
                        8.0,
                        item.watched_percent,
                    );
                    if hover_t > 0.05 {
                        let (_, q_clicked) = crate::ui::cards::draw_thumbnail_queue_btn(
                            ui,
                            thumb_rect,
                            item,
                            hover_t,
                            false,
                            true,
                        );
                        if q_clicked {
                            right_action = Some(GridAction::AddQueue(item.clone()));
                        }
                    }
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        let text_w = (inner.width() - 166.0).max(60.0);
                        ui.set_max_width(text_w);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.add(two_line_label(
                            rel_title,
                            theme::medium(12.8),
                            theme::text(),
                            text_w - 4.0,
                        ));
                        ui.add(
                            egui::Label::new(
                                RichText::new(&item.channel)
                                    .font(theme::regular(11.5))
                                    .color(theme::text_dim()),
                            )
                            .truncate(),
                        );
                        let meta = join_meta(&item.views_text, &item.published_text);
                        if !meta.is_empty() {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(meta)
                                        .font(theme::regular(11.5))
                                        .color(theme::text_dim()),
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
                                .color(theme::text_dim()),
                        );
                    });
                } else {
                    let btn_resp = ui.add(
                        egui::Button::new(
                            RichText::new("Show more")
                                .font(theme::medium(12.5))
                                .color(theme::text()),
                        )
                        .fill(theme::chip())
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
                    chip_index: self.up_next_active_chip,
                    video_id: related_vid,
                    continuation: tok,
                });
            }
        }
        if let Some(act) = right_action {
            self.handle_grid_action(ctx, act, |_| {});
        }
    }


    pub(super) fn draw_live_chat_panel(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        own_scroll: bool,
        is_fullscreen: bool,
    ) {
        let Some(w) = self.watch.as_ref() else {
            return;
        };
        let chat_vid = w.id.clone();
        let watch_is_subscribed = w.is_subscribed;
        let watch_channel_id = w.channel_id.clone();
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
        let suggestions = if can_send {
            chat_suggestions(&self.live_chat_draft, self.live_chat.iter().rev().map(|m| m.author.as_str()))
        } else {
            Vec::new()
        };
        let composer_h = if can_send {
            86.0 + if suggestions.is_empty() { 0.0 } else { 36.0 } + (draft_lines.max(draft_wrap_est) - 1.0) * 16.0
        } else if show_restricted_bar {
            if restricted_is_detailed { 84.0 } else { 50.0 }
        } else {
            0.0
        };
        let mut switch_view_idx: Option<usize> = None;
        let mut live_poll_vote: Option<(usize, String, serde_json::Value)> = None;
        let mut live_poll_toast: Option<&'static str> = None;
        let mut toggle_poll_collapse = false;
        let mut close_fullscreen_chat = false;

        let frame_target_h = if own_scroll {
            ui.available_height().max(260.0)
        } else {
            520.0
        };
        let outer_frame = if is_fullscreen {
            Frame::new()
                .fill(theme::surface())
                .stroke(Stroke::NONE)
                .corner_radius(0)
                .inner_margin(Margin::symmetric(10, 10))
        } else {
            Frame::new()
                .fill(theme::surface())
                .stroke(Stroke::new(1.0, theme::border()))
                .corner_radius(12)
                .inner_margin(Margin::symmetric(10, 8))
        };
        outer_frame.show(ui, |ui| {
                ui.set_width(ui.available_width());
                if is_fullscreen {
                    ui.set_min_height((frame_target_h - 20.0).max(220.0));
                }
                let inner_top = ui.cursor().top();
                // 1. Live Chat Header: Top Chat / Live Chat selector + Viewer Membership Badge
                let active_view_title = self
                    .live_chat_view_options
                    .iter()
                    .find(|o| o.selected)
                    .map(|o| o.title.clone())
                    .unwrap_or_else(|| {
                        if self.live_chat_is_replay {
                            i18n::t("watch.panels.chat_replay_lower").to_owned()
                        } else {
                            i18n::t("watch.panels.top_chat").to_owned()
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
                                .color(theme::text()),
                        )
                        .fill(if self.live_chat_view_menu_open {
                            theme::chip_hover()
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
                        if is_fullscreen {
                            let (xrect, xresp) =
                                ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                            if xresp.hovered() {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                ui.painter().circle_filled(
                                    xrect.center(),
                                    13.0,
                                    theme::hover_overlay(28),
                                );
                            }
                            theme::draw_icon_centered(
                                ui.painter(),
                                xrect.center(),
                                icon::X,
                                14.0,
                                theme::text_dim(),
                            );
                            let close_tip = if self.live_chat_is_replay {
                                i18n::t("watch.player.hide_chat_replay")
                            } else {
                                i18n::t("watch.player.hide_live_chat")
                            };
                            if xresp.on_hover_text(close_tip).clicked() {
                                close_fullscreen_chat = true;
                            }
                            ui.add_space(4.0);
                        }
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
                                            RichText::new(i18n::t("watch.panels.member_badge"))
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
                    let pop_w = ui.available_width().clamp(230.0, 310.0);
                    let max_pop_x = (ctx.content_rect().right() - pop_w - 8.0).max(8.0);
                    let pop_pos = pos2(
                        view_btn_rect.left().clamp(8.0, max_pop_x),
                        view_btn_rect.bottom() + 4.0,
                    );
                    let area_resp = egui::Area::new(egui::Id::unique("live_chat_view_menu"))
                        .fixed_pos(pop_pos)
                        .order(egui::Order::Foreground)
                        .show(ctx, |ui| {
                            Frame::new()
                                .fill(theme::surface())
                                .stroke(Stroke::new(1.0, theme::border()))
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
                                        let row_h = if opt.subtitle.is_empty() { 34.0 } else { 58.0 };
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
                                        let tclip = text_ui.clip_rect().intersect(r);
                                        text_ui.set_clip_rect(tclip);
                                        text_ui.spacing_mut().item_spacing.y = 2.0;
                                        text_ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(&opt.title)
                                                    .font(theme::semibold(12.5))
                                                    .color(theme::text()),
                                            );
                                            if opt.selected {
                                                ui.with_layout(
                                                    Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        theme::draw_icon(
                                                            ui,
                                                            icon::CHECK,
                                                            13.0,
                                                            theme::yt_blue(),
                                                        );
                                                    },
                                                );
                                            }
                                        });
                                        if !opt.subtitle.is_empty() {
                                            text_ui.add(
                                                egui::Label::new(
                                                    RichText::new(&opt.subtitle)
                                                        .font(theme::regular(11.0))
                                                        .color(theme::text_dim()),
                                                )
                                                .wrap(),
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
                        .fill(theme::surface())
                        .stroke(Stroke::new(1.0, Color32::from_white_alpha(24)))
                        .corner_radius(12)
                        .inner_margin(Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            // Poll Header: creator avatar + metadata + collapse toggle
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                if let Some(ref av) = poll.author_avatar_url {
                                    draw_avatar(ui, Some(av.as_str()), i18n::t("watch.panels.poll"), 20.0);
                                } else {
                                    theme::draw_icon(ui, icon::SPARKLES, 13.0, theme::yt_blue());
                                }
                                let hdr_txt = if !poll.metadata_text.is_empty() {
                                    poll.metadata_text.as_str()
                                } else if poll.closed {
                                    i18n::t("watch.panels.live_poll_ended")
                                } else {
                                    i18n::t("watch.panels.live_poll")
                                };
                                ui.label(
                                    RichText::new(hdr_txt)
                                        .font(theme::medium(11.0))
                                        .color(theme::text_dim()),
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
                                            theme::text_dim(),
                                        );
                                        if cresp
                                            .on_hover_text(if self.live_chat_poll_collapsed {
                                                i18n::t("watch.panels.expand_poll")
                                            } else {
                                                i18n::t("watch.panels.minimize_poll")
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
                                            .color(theme::text()),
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
                                        theme::yt_blue().gamma_multiply(0.18)
                                    } else if can_vote && resp.hovered() {
                                        Color32::from_rgb(52, 52, 60)
                                    } else {
                                        Color32::from_rgb(42, 42, 48)
                                    };
                                    let border_col = if choice.selected {
                                        theme::yt_blue().gamma_multiply(0.75)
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
                                                    theme::yt_blue().gamma_multiply(0.32)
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
                                                    theme::text_dim()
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
                                            theme::yt_blue(),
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
                                                Some(i18n::t("watch.panels.sign_in_vote_poll"));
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
                                                Some(i18n::t("watch.panels.vote_unavail"));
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
                let inner_total_h = (frame_target_h - if is_fullscreen { 22.0 } else { 18.0 }).max(220.0);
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
                let metrics_id = ui.make_persistent_id(("live_chat_feed_metrics", &chat_vid));
                let jump_id = ui.make_persistent_id(("live_chat_jump_bottom", &chat_vid));
                let prev_metrics = ctx.data(|d| d.get_temp::<(f32, f32, f32)>(metrics_id));
                let jump_to_bottom = ctx.data_mut(|d| {
                    let v = d.get_temp::<bool>(jump_id).unwrap_or(false);
                    if v {
                        d.remove::<bool>(jump_id);
                    }
                    v
                });
                let mut sa = ScrollArea::vertical()
                    .id_salt("live_chat_scroll")
                    .stick_to_bottom(true)
                    .auto_shrink([false, false])
                    .min_scrolled_height(feed_h)
                    .max_height(feed_h);
                if jump_to_bottom {
                    let bottom_off = prev_metrics
                        .map(|(_, _, ch)| (ch - feed_h).max(0.0))
                        .unwrap_or(0.0);
                    sa = sa.vertical_scroll_offset(bottom_off);
                } else if let Some((prev_h, prev_off, prev_content_h)) = prev_metrics {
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
                                i18n::t("watch.panels.waiting_chat_replay")
                            } else {
                                i18n::t("watch.panels.waiting_live_chat")
                            };
                            ui.label(
                                RichText::new(wait_msg)
                                    .font(theme::regular(12.5))
                                    .color(theme::text_dim()),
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
                                                        .color(theme::text()),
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
                                                            .color(theme::text()),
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
                let max_off =
                    (chat_scroll_out.content_size.y - chat_scroll_out.inner_rect.height())
                        .max(0.0);
                let cur_off = chat_scroll_out.state.clamped_offset().y;
                ctx.data_mut(|d| {
                    d.insert_temp(
                        metrics_id,
                        (feed_h, cur_off, chat_scroll_out.content_size.y),
                    );
                });

                let scrolled_up = !self.live_chat.is_empty() && (max_off - cur_off) > 24.0;
                let float_t = ctx.animate_bool_with_time(
                    egui::Id::unique(("live_chat_jump_latest_anim", &chat_vid)),
                    scrolled_up,
                    0.16,
                );
                if float_t > 0.02 {
                    let fg = theme::text().gamma_multiply(float_t);
                    let label = i18n::t("watch.panels.jump_latest");
                    let galley = ui.painter().layout_no_wrap(
                        label.to_owned(),
                        theme::semibold(12.0),
                        fg,
                    );
                    let content_w = 13.0 + 6.0 + galley.size().x;
                    let max_pill_w = (chat_scroll_out.inner_rect.width() - 16.0).max(80.0);
                    let pill_w = (content_w + 28.0).ceil().min(max_pill_w);
                    let pill_h = 28.0;
                    let slide_y = (1.0 - float_t) * 8.0;
                    let pill_rect = Rect::from_min_size(
                        pos2(
                            chat_scroll_out.inner_rect.center().x - pill_w * 0.5,
                            chat_scroll_out.inner_rect.bottom() - pill_h - 10.0 + slide_y,
                        ),
                        Vec2::new(pill_w, pill_h),
                    );
                    let resp = ui.interact(
                        pill_rect,
                        egui::Id::unique(("live_chat_jump_latest_btn", &chat_vid)),
                        Sense::click(),
                    );
                    let hov = ctx.animate_bool_with_time(
                        egui::Id::unique(("live_chat_jump_latest_hov", &chat_vid)),
                        resp.hovered(),
                        0.12,
                    );
                    if resp.hovered() {
                        ctx.set_cursor_icon(CursorIcon::PointingHand);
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
                        Stroke::new(
                            1.0,
                            Color32::from_white_alpha(
                                ((34.0 + 36.0 * hov) * float_t).round() as u8,
                            ),
                        ),
                        egui::StrokeKind::Inside,
                    );
                    let clipped = ui
                        .painter()
                        .with_clip_rect(pill_rect.shrink2(Vec2::new(8.0, 0.0)));
                    let start_x =
                        (pill_rect.center().x - content_w * 0.5).max(pill_rect.left() + 10.0);
                    theme::draw_icon_centered(
                        &clipped,
                        pos2(start_x + 6.5, pill_rect.center().y),
                        icon::CHEVRON_DOWN,
                        13.0,
                        fg,
                    );
                    clipped.galley(
                        pos2(
                            start_x + 19.0,
                            pill_rect.center().y - galley.size().y * 0.5,
                        ),
                        galley,
                        fg,
                    );
                    if resp.on_hover_text(i18n::t("watch.panels.jump_latest_tip")).clicked() {
                        ctx.data_mut(|d| d.insert_temp(jump_id, true));
                        ctx.request_repaint();
                    }
                }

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
                        let mut picked = false;
                        if !suggestions.is_empty() {
                            let scroll_id = ui.make_persistent_id("chat_mentions_scroll_x");
                            let mut scroll_x = ui
                                .data(|d| d.get_temp::<f32>(scroll_id))
                                .unwrap_or(0.0);
                            let bar_out = ScrollArea::horizontal()
                                .id_salt("chat_mentions")
                                .max_height(28.0)
                                .horizontal_scroll_offset(scroll_x)
                                .scroll_bar_visibility(
                                    egui::scroll_area::ScrollBarVisibility::AlwaysHidden,
                                )
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        for name in &suggestions {
                                            if ui
                                                .button(
                                                    RichText::new(name)
                                                        .color(chat_word_color(name)),
                                                )
                                                .clicked()
                                            {
                                                if let Some(start) = self.live_chat_draft.rfind('@')
                                                {
                                                    self.live_chat_draft
                                                        .replace_range(start.., name);
                                                    self.live_chat_draft.push(' ');
                                                    picked = true;
                                                }
                                            }
                                        }
                                    });
                                });
                            scroll_x = bar_out.state.clamped_offset().x;
                            if ui.rect_contains_pointer(bar_out.inner_rect) {
                                let wheel_y = ui.input(|i| i.smooth_scroll_delta.y);
                                if wheel_y.abs() > 0.1 {
                                    let max_x = (bar_out.content_size.x - bar_out.inner_rect.width())
                                        .max(0.0);
                                    scroll_x = (scroll_x - wheel_y).clamp(0.0, max_x);
                                }
                            }
                            ui.data_mut(|d| d.insert_temp(scroll_id, scroll_x));
                            ui.add_space(4.0);
                        }
                        let char_count = self.live_chat_draft.chars().count();
                        let over_limit = char_count > 200;
                        let enter_pressed_no_shift = ui.input(|i| {
                            i.key_pressed(egui::Key::Enter) && !i.modifiers.shift
                        });

                        Frame::new()
                            .fill(theme::surface())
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
                                        .unwrap_or_else(|| i18n::t("watch.panels.you"));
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
                                            let te_out = draw_emote_editor(
                                                ui,
                                                true,
                                                &mut self.live_chat_draft,
                                                &self.live_chat_emotes,
                                                box_w,
                                                i18n::t("watch.panels.say_something"),
                                            );

                                            if picked {
                                                use egui::text::{CCursor, CCursorRange};
                                                let id = te_out.response.id;
                                                let mut state = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
                                                state.cursor.set_char_range(Some(CCursorRange::one(
                                                    CCursor::new(self.live_chat_draft.chars().count()),
                                                )));
                                                egui::TextEdit::store_state(ui.ctx(), id, state);
                                                te_out.response.request_focus();
                                            }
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
                                                theme::text_faint()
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
                                        i18n::t("watch.panels.emojis").to_owned()
                                    } else {
                                        i18n::tf(
                                            "emoji.button_tip_count",
                                            &[("count", &self.live_chat_emotes.len().to_string())],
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
                                            .color(theme::text_faint()),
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
                                                            theme::text_dim()
                                                        }),
                                                )
                                                .fill(if can_post {
                                                    theme::yt_blue()
                                                } else {
                                                    theme::chip()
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
                                            video_id: chat_vid.clone(),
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
                                if !watch_is_subscribed {
                                    "Subscribers-only or restricted chat".to_owned()
                                } else {
                                    "Chat is currently restricted (wait timer or members-only)"
                                        .to_owned()
                                }
                            },
                        );
                        ui.add_space(6.0);
                        Frame::new()
                            .fill(theme::surface())
                            .stroke(Stroke::new(1.0, Color32::from_white_alpha(22)))
                            .corner_radius(10)
                            .inner_margin(Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                let low = restricted.to_ascii_lowercase();
                                let is_members_only =
                                    low.contains("member") || low.contains("anggota");
                                let show_sub_btn = !watch_is_subscribed
                                    && watch_channel_id.is_some()
                                    && !is_members_only;
                                let draw_actions = |ui: &mut egui::Ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    let ref_btn = ui.add(
                                        egui::Button::new(
                                            RichText::new("Refresh")
                                                .font(theme::medium(11.0))
                                                .color(theme::text_dim()),
                                        )
                                        .fill(theme::chip())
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
                                                generation: self.live_chat_generation,
                                                video_id: chat_vid.clone(),
                                            },
                                        );
                                        self.status_toast = Some((
                                            "Refreshing live chat...".to_owned(),
                                            Instant::now(),
                                        ));
                                    }
                                    if show_sub_btn {
                                        if let Some(cid) = watch_channel_id.clone() {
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
                                                .color(theme::text_dim()),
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
                                                color: theme::text_dim(),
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
                                            theme::text_dim(),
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
                        .fill(theme::surface())
                        .stroke(Stroke::new(1.0, Color32::from_white_alpha(22)))
                        .corner_radius(10)
                        .inner_margin(Margin::symmetric(10, 7))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new("Sign in to participate in live chat")
                                    .font(theme::medium(11.5))
                                    .color(theme::text_dim()),
                            );
                        });
                }
            });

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
                self.live_chat_replay_pending.clear();
                self.live_chat_token = Some(opt.continuation.clone());
                self.live_chat_generation = self.live_chat_generation.wrapping_add(1);
                self.live_chat_in_flight = true;
                self.live_chat_next_poll = Some(Instant::now() + Duration::from_secs(10));
                let replay_offset_ms = if self.live_chat_is_replay {
                    let pos = self.playback.time_pos.max(0.0);
                    self.live_chat_replay_initial_token = Some(opt.continuation.clone());
                    self.live_chat_last_replay_pos = pos;
                    Some((pos * 1000.0) as u64)
                } else {
                    None
                };
                let _ = self.backend.tx.send(Request::LoadLiveChat {
                    video_id: chat_vid,
                    continuation: opt.continuation,
                    replay_offset_ms,
                    generation: self.live_chat_generation,
                });
            }
        }
        if close_fullscreen_chat {
            self.set_fullscreen_live_chat_open(false);
        }
    }
}

fn build_up_next_chips(
    w: &WatchData,
) -> Vec<(crate::model::UpNextFilterMode, String, Option<String>)> {
    crate::model::build_up_next_chips(&w.channel, &w.related_chips)
        .into_iter()
        .map(|c| (c.mode, c.title, c.continuation))
        .collect()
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
            .circle_filled(srect.center(), 13.5, theme::chip_hover());
    }
    theme::draw_smile_icon(
        ui.painter(),
        srect.center(),
        15.5,
        if open {
            theme::yt_blue()
        } else {
            theme::text_dim()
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
fn chat_suggestions<'a>(draft: &str, authors: impl Iterator<Item = &'a str>) -> Vec<String> {
    let token = draft.rsplit(char::is_whitespace).next().unwrap_or_default();
    let Some(prefix) = token.strip_prefix('@') else { return Vec::new() };
    let prefix = prefix.to_lowercase();
    let mut seen = std::collections::HashSet::new();
    authors.filter_map(|author| {
        let name = author.trim().trim_start_matches('@');
        if name.is_empty() || name.contains(char::is_whitespace) {
            return None;
        }
        let key = name.to_lowercase();
        (key.starts_with(&prefix) && seen.insert(key)).then(|| format!("@{name}"))
    }).take(6).collect()
}

fn chat_word_color(word: &str) -> Color32 {
    if word.starts_with('@') && word.chars().nth(1).is_some_and(char::is_alphanumeric) {
        if theme::is_dark() { Color32::from_rgb(84, 184, 255) } else { Color32::from_rgb(0, 94, 180) }
    } else {
        theme::text()
    }
}

fn append_chat_text(job: &mut egui::text::LayoutJob, text: &str, fmt: egui::TextFormat) {
    if !text.contains('@') {
        job.append(text, 0.0, fmt);
        return;
    }
    for word in text.split_inclusive(char::is_whitespace) {
        let mut style = fmt.clone();
        style.color = chat_word_color(word);
        job.append(word, 0.0, style);
    }
}

#[test]
fn live_suggestions_match_the_final_token_only() {
    let authors = ["@Alice", "alice", "Alfred", "Bob"];
    assert_eq!(chat_suggestions("hi @al", authors.into_iter()), ["@Alice", "@Alfred"]);
    assert!(chat_suggestions("user@al", authors.into_iter()).is_empty());
    assert!(chat_suggestions("@Alice ", authors.into_iter()).is_empty());
}

fn draw_inline_emote_text_edit(
    ui: &mut egui::Ui,
    draft: &mut String,
    emotes: &[crate::model::LiveChatEmote],
    box_w: f32,
    hint: &str,
) -> egui::text_edit::TextEditOutput {
    draw_emote_editor(ui, false, draft, emotes, box_w, hint)
}

fn draw_emote_editor(
    ui: &mut egui::Ui,
    live: bool,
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
            color: theme::text(),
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
                    if live { append_chat_text(&mut job, &text[run_start..byte_idx], normal_fmt.clone()); } else { job.append(&text[run_start..byte_idx], 0.0, normal_fmt.clone()); }
                }
                let next = byte_idx + ch.len_utf8();
                job.append(&text[byte_idx..next], 0.0, emote_fmt.clone());
                run_start = next;
            }
        }
        if run_start < text.len() {
            if live { append_chat_text(&mut job, &text[run_start..], normal_fmt); } else { job.append(&text[run_start..], 0.0, normal_fmt); }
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
            if ui.is_rect_visible(icon_rect) {
                egui::Image::new(url)
                    .show_loading_spinner(false)
                    .fit_to_exact_size(vec2(icon_sz, icon_sz))
                    .paint_at(ui, icon_rect);
            }
        }
    }

    te_out
}

fn draw_live_chat_inline_badge(ui: &mut egui::Ui, m: &crate::model::LiveChatMessage) {
    if let Some(ref bu) = m.badge_url {
        let (rect, resp) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
        if ui.is_rect_visible(rect) {
            egui::Image::new(bu)
                .show_loading_spinner(false)
                .fit_to_exact_size(vec2(14.0, 14.0))
                .paint_at(ui, rect);
        }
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
        theme::text_dim()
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
                    color: theme::text(),
                    ..Default::default()
                },
            );
            append_chat_text(
                &mut job,
                &m.text,
                egui::TextFormat {
                    font_id: theme::regular(12.5),
                    color: theme::text(),
                    ..Default::default()
                },
            );
            let galley = ui.fonts_mut(|f| f.layout_job(job));
            crate::ui::cards::draw_selectable_galley(
                ui,
                ("lc_msg", &m.id),
                galley,
                vec2(body_w, 16.0),
                theme::text(),
                &m.text,
                |g, r| r.slice_str(g.text()).to_owned(),
                |_, _, _, _, _| {},
            );
            return;
        }

        // Rich path (custom member badge / owner pill / inline custom emotes): word-wrapped flush-left!
        let wrap_resp = ui
            .allocate_ui_with_layout(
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
            )
            .response
            .interact(Sense::click());
        crate::ui::cards::draw_copy_context_menu(&wrap_resp, &m.text);
    });
}

fn draw_live_chat_runs_word_wrapped(ui: &mut egui::Ui, m: &crate::model::LiveChatMessage) {
    if m.runs.is_empty() {
        for word in m.text.split_whitespace() {
            ui.label(
                RichText::new(word)
                    .font(theme::regular(12.5))
                    .color(chat_word_color(word)),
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
                            .color(chat_word_color(word)),
                    );
                }
            }
            LiveChatRun::Emoji { alt, url } => {
                if let Some(u) = url {
                    let (rect, eresp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                    if ui.is_rect_visible(rect) {
                        egui::Image::new(u)
                            .show_loading_spinner(false)
                            .fit_to_exact_size(vec2(18.0, 18.0))
                            .paint_at(ui, rect);
                    }
                    if !alt.is_empty() {
                        eresp.on_hover_text(alt);
                    }
                } else if !alt.is_empty() {
                    ui.label(
                        RichText::new(alt)
                            .font(theme::regular(12.5))
                            .color(theme::text()),
                    );
                }
            }
        }
    }
}

fn draw_live_chat_message_runs(ui: &mut egui::Ui, m: &crate::model::LiveChatMessage) {
    if m.runs.is_empty() {
        if !m.text.is_empty() {
            crate::ui::cards::draw_selectable_label(
                ui,
                ("lc_body", &m.id),
                &m.text,
                theme::regular(12.5),
                theme::text(),
            );
        }
        return;
    }
    let wrap_resp = ui
        .horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(3.5, 2.0);
            draw_live_chat_runs_word_wrapped(ui, m);
        })
        .response
        .interact(Sense::click());
    crate::ui::cards::draw_copy_context_menu(&wrap_resp, &m.text);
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

pub(super) fn slice_rich_text_with_emotes(
    galley_text: &str,
    start_char: usize,
    end_char: usize,
    char_emotes: &[(usize, &str, &str)],
) -> String {
    let mut out = String::new();
    for (idx, ch) in galley_text.chars().enumerate() {
        if idx < start_char {
            continue;
        }
        if idx >= end_char {
            break;
        }
        if let Some((_, shortcut, _)) = char_emotes.iter().find(|(ci, _, _)| *ci == idx) {
            out.push_str(shortcut);
        } else {
            out.push(ch);
        }
    }
    out
}

pub(super) fn draw_rich_text(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    text: &str,
    font_size: f32,
    base_color: Color32,
    max_secs: Option<f64>,
) -> Option<RichTextAction> {
    draw_rich_text_with_emotes(ui, id_salt, text, font_size, base_color, max_secs, &[], false)
}

fn find_emote_spans<'a>(
    text: &str,
    emotes: &'a [crate::model::LiveChatEmote],
    blocked_ranges: &[(usize, usize)],
) -> Vec<(usize, usize, &'a str, &'a str)> {
    if !text.contains(':') || emotes.is_empty() {
        return Vec::new();
    }
    let mut sorted: Vec<(&str, &str)> = emotes
        .iter()
        .filter_map(|em| {
            let url = em.url.as_deref().filter(|u| !u.is_empty())?;
            if em.shortcut.len() >= 3
                && em.shortcut.starts_with(':')
                && em.shortcut.ends_with(':')
            {
                Some((em.shortcut.as_str(), url))
            } else {
                None
            }
        })
        .collect();
    if sorted.is_empty() {
        return Vec::new();
    }
    sorted.sort_unstable_by(|a, b| b.0.len().cmp(&a.0.len()));

    let mut out = Vec::new();
    let mut i = 0usize;
    let bytes = text.as_bytes();
    while i < bytes.len() {
        if let Some((_, blocked_end)) = blocked_ranges.iter().find(|(s, e)| i >= *s && i < *e) {
            i = *blocked_end;
            continue;
        }
        if bytes[i] == b':' {
            let rest = &text[i..];
            if let Some(&(shortcut, url)) = sorted.iter().find(|(sc, _)| {
                rest.starts_with(sc)
                    && !blocked_ranges
                        .iter()
                        .any(|(bs, be)| i < *be && i + sc.len() > *bs)
            }) {
                out.push((i, i + shortcut.len(), shortcut, url));
                i += shortcut.len();
                continue;
            }
        }
        if let Some(ch) = text[i..].chars().next() {
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_rich_text_with_emotes(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    text: &str,
    font_size: f32,
    base_color: Color32,
    max_secs: Option<f64>,
    emotes: &[crate::model::LiveChatEmote],
    has_reply_mention: bool,
) -> Option<RichTextAction> {
    let mut spans = extract_rich_spans(text, max_secs);
    if has_reply_mention {
        let clean = text.trim_start_matches([' ', '\u{200b}', '\u{feff}']);
        if let Some(handle) = clean.split_whitespace().next().filter(|h| h.starts_with('@') && !h.starts_with("@@")) {
            let start = text.len() - clean.len();
            let end = start + handle.len();
            if !spans.iter().any(|(s, e, _)| *s < end && *e > start) {
                spans.insert(0, (start, end, RichTextAction::OpenUrl(format!("https://www.youtube.com/{handle}"))));
            }
        }
    }
    let blocked: Vec<(usize, usize)> = spans.iter().map(|(s, e, _)| (*s, *e)).collect();
    let emote_spans = find_emote_spans(text, emotes, &blocked);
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
        color: theme::yt_blue(),
        ..Default::default()
    };

    let icon_sz = (font_size + 4.0).round();
    let emote_fmt = if !emote_spans.is_empty() {
        let nbsp_w = ui.fonts_mut(|f| {
            f.layout_no_wrap("\u{00A0}".to_string(), theme::regular(font_size), base_color)
                .size()
                .x
        });
        let pad = (icon_sz + 2.0 - nbsp_w).max(0.0);
        egui::TextFormat {
            font_id: theme::regular(font_size),
            color: Color32::TRANSPARENT,
            extra_letter_spacing: pad,
            valign: Align::Center,
            ..Default::default()
        }
    } else {
        normal_fmt.clone()
    };

    // Merge rich link spans and emote spans in ascending byte order.
    enum Segment<'a> {
        Rich(usize, usize, RichTextAction),
        Emote(usize, usize, &'a str, &'a str),
    }
    impl Segment<'_> {
        fn start(&self) -> usize {
            match self {
                Segment::Rich(s, _, _) | Segment::Emote(s, _, _, _) => *s,
            }
        }
    }
    let mut merged: Vec<Segment<'_>> = Vec::with_capacity(spans.len() + emote_spans.len());
    for (s, e, a) in spans {
        merged.push(Segment::Rich(s, e, a));
    }
    for (s, e, sc, url) in emote_spans {
        merged.push(Segment::Emote(s, e, sc, url));
    }
    merged.sort_unstable_by_key(|seg| seg.start());

    let mut cursor_byte = 0usize;
    let mut char_pos = 0usize;
    let mut char_spans: Vec<(usize, usize, RichTextAction)> = Vec::new();
    let mut char_emotes: Vec<(usize, &str, &str)> = Vec::new();

    for seg in merged {
        match seg {
            Segment::Rich(s, e, action) => {
                if s > cursor_byte {
                    let plain = &text[cursor_byte..s];
                    job.append(plain, 0.0, normal_fmt.clone());
                    char_pos += plain.chars().count();
                }
                let tok = &text[s..e];
                let tok_chars = tok.chars().count();
                let mut fmt = link_fmt.clone();
                if tok.starts_with('@') {
                    fmt.color = if theme::is_dark() { Color32::from_rgb(62, 166, 255) } else { Color32::from_rgb(0, 95, 184) };
                }
                job.append(tok, 0.0, fmt);
                char_spans.push((char_pos, char_pos + tok_chars, action));
                char_pos += tok_chars;
                cursor_byte = e;
            }
            Segment::Emote(s, e, shortcut, url) => {
                if s > cursor_byte {
                    let plain = &text[cursor_byte..s];
                    job.append(plain, 0.0, normal_fmt.clone());
                    char_pos += plain.chars().count();
                }
                job.append("\u{00A0}", 0.0, emote_fmt.clone());
                char_emotes.push((char_pos, shortcut, url));
                char_pos += 1;
                cursor_byte = e;
            }
        }
    }
    if cursor_byte < text.len() {
        job.append(&text[cursor_byte..], 0.0, normal_fmt);
    }

    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let mut clicked_action: Option<RichTextAction> = None;
    crate::ui::cards::draw_selectable_galley(
        ui,
        id_salt,
        galley,
        Vec2::ZERO,
        base_color,
        text,
        |g, r| {
            let [lo, hi] = r.sorted_cursors();
            slice_rich_text_with_emotes(g.text(), lo.index.0, hi.index.0, &char_emotes)
        },
        |ui, rect, galley, resp, selection_dragging| {
            let mut hovered_emote: Option<&str> = None;
            let ptr_opt = resp.hover_pos();
            for &(cidx, shortcut, url) in &char_emotes {
                let r0 = galley.pos_from_cursor(egui::text::CCursor::new(cidx));
                let r1 = galley.pos_from_cursor(egui::text::CCursor::new(cidx + 1));
                let same_line = (r1.top() - r0.top()).abs() < 2.0 && r1.left() > r0.left() + 2.0;
                let cell_w = if same_line {
                    (r1.left() - r0.left()).max(icon_sz)
                } else {
                    icon_sz + 2.0
                };
                let cx = rect.left() + r0.left() + cell_w * 0.5;
                let cy = rect.top() + r0.center().y;
                let icon_rect = Rect::from_center_size(pos2(cx, cy), vec2(icon_sz, icon_sz));
                if ui.is_rect_visible(icon_rect) {
                    egui::Image::new(url)
                        .show_loading_spinner(false)
                        .fit_to_exact_size(vec2(icon_sz, icon_sz))
                        .paint_at(ui, icon_rect);
                }
                if hovered_emote.is_none() && ptr_opt.is_some_and(|p| icon_rect.contains(p)) {
                    hovered_emote = Some(shortcut);
                }
            }

            let hovered_span = if selection_dragging || char_spans.is_empty() {
                None
            } else {
                resp.hover_pos()
                    .or_else(|| {
                        resp.clicked_by(egui::PointerButton::Primary)
                            .then(|| resp.interact_pointer_pos())
                            .flatten()
                    })
                    .and_then(|ptr| {
                        let rel = ptr - rect.min;
                        let cidx = galley.cursor_from_pos(rel).index.0;
                        char_spans.iter().find_map(|(cs, ce, action)| {
                            let r0 = galley.pos_from_cursor(egui::text::CCursor::new(*cs));
                            let r1 = galley.pos_from_cursor(egui::text::CCursor::new(*ce));
                            if (r0.top() - r1.top()).abs() < 2.0 {
                                let hit = Rect::from_min_max(
                                    pos2(rect.left() + r0.left() - 2.0, rect.top() + r0.top()),
                                    pos2(rect.left() + r1.left() + 2.0, rect.top() + r0.bottom()),
                                );
                                hit.contains(ptr).then(|| (Some(hit), action.clone()))
                            } else if cidx >= *cs && cidx < *ce {
                                let cur_r = galley.pos_from_cursor(egui::text::CCursor::new(cidx));
                                let line_y_ok =
                                    rel.y >= cur_r.top() - 2.0 && rel.y <= cur_r.bottom() + 2.0;
                                line_y_ok.then(|| (None, action.clone()))
                            } else {
                                None
                            }
                        })
                    })
            };

            if let Some((hit_rect_opt, action)) = hovered_span {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                if let Some(hit_rect) = hit_rect_opt {
                    ui.painter().line_segment(
                        [
                            pos2(hit_rect.left() + 2.0, hit_rect.bottom() - 1.5),
                            pos2(hit_rect.right() - 2.0, hit_rect.bottom() - 1.5),
                        ],
                        Stroke::new(1.0, theme::yt_blue()),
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
                resp.clone().on_hover_text(tip);
                if resp.clicked_by(egui::PointerButton::Primary) {
                    clicked_action = Some(action);
                }
            } else if let Some(shortcut) = hovered_emote {
                resp.clone().on_hover_text(shortcut);
            }
        },
    );
    clicked_action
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
                    .fill(theme::surface())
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
                                    theme::text_dim()
                                }),
                        )
                        .fill(if can_post {
                            theme::yt_blue()
                        } else {
                            theme::chip()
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
                    .color(theme::text_dim()),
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
                .fill(theme::surface())
                .stroke(Stroke::new(1.0, theme::border()))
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
                            .color(theme::on_accent()),
                    )
                    .fill(theme::yt_blue())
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
                            .color(theme::text_dim()),
                    )
                    .fill(theme::chip())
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

    // Cache measured top-level comment heights so below-the-fold comments skip
    // rich-text parsing, font shaping, and avatar drawing while watching the video.
    let c_avail_w = ui.available_width().max(120.0);
    let c_width_bucket = (c_avail_w / 8.0).round() as u32;
    let c_replies_sig: usize = comments
        .iter()
        .map(|c| c.replies.len() + usize::from(c.replies_loading))
        .sum();
    let c_cache_key = (c_width_bucket, comments.len(), c_replies_sig);
    let c_heights_id = egui::Id::unique(("comments_row_heights", owner_id));
    let mut cached_heights: Vec<f32> = ui
        .ctx()
        .data(|d| d.get_temp::<((u32, usize, usize), Vec<f32>)>(c_heights_id))
        .and_then(|(k, v)| (k == c_cache_key && v.len() == comments.len()).then_some(v))
        .unwrap_or_else(|| vec![0.0; comments.len()]);
    let c_vis_clip = ui.clip_rect().expand(240.0);
    let mut heights_changed = false;

    for (ci, c) in comments.iter().enumerate() {
        let row_top = ui.cursor().top();
        let is_replying_here = reply_target_id.as_deref() == Some(c.id.as_str());
        let cached_h = cached_heights[ci];
        if cached_h > 1.0 && !is_replying_here {
            let row_bot = row_top + cached_h;
            if row_bot < c_vis_clip.top() || row_top > c_vis_clip.bottom() {
                ui.allocate_space(vec2(c_avail_w, cached_h));
                continue;
            }
        }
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
                            theme::text_dim(),
                        );
                        ui.label(
                            RichText::new("Pinned")
                                .font(theme::medium(11.0))
                                .color(theme::text_dim()),
                        );
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(&c.author).font(theme::semibold(12.5)));
                    if !c.published.is_empty() {
                        ui.label(
                            RichText::new(crate::region::localize_yt_meta(&c.published))
                                .font(theme::regular(11.5))
                                .color(theme::text_dim()),
                        );
                    }
                });
                if let Some(act) = draw_rich_text_with_emotes(
                    ui,
                    ("comment", &c.id),
                    &c.text,
                    13.0,
                    theme::text(),
                    max_seek,
                    comment_emotes,
                    c.has_reply_mention,
                ) {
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
                        theme::yt_blue()
                    } else {
                        theme::text_dim()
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
                            RichText::new(crate::region::localize_yt_count(&c.likes))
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
                                        .color(theme::text_dim()),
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
                                            RichText::new(crate::region::localize_yt_meta(
                                                &r.published,
                                            ))
                                            .font(theme::regular(11.0))
                                            .color(theme::text_dim()),
                                        );
                                    }
                                });
                                if let Some(act) = draw_rich_text_with_emotes(
                                    ui,
                                    ("reply", &c.id, &r.id),
                                    &r.text,
                                    12.5,
                                    theme::text(),
                                    max_seek,
                                    comment_emotes,
                                    r.has_reply_mention,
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
                                        theme::yt_blue()
                                    } else {
                                        theme::text_dim()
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
                                            RichText::new(crate::region::localize_yt_count(
                                                &r.likes,
                                            ))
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
                                                        .color(theme::text_dim()),
                                                )
                                                .fill(Color32::TRANSPARENT),
                                            )
                                            .clicked()
                                        {
                                            open_reply_for = Some((
                                                r.id.clone(),
                                                r.author.clone(),
                                                r.author_handle.as_ref().map(|handle| format!("{handle} ")),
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
                                    .color(theme::yt_blue()),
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
        let measured_h = (ui.cursor().top() - row_top).max(1.0);
        if (measured_h - cached_heights[ci]).abs() > 1.5 {
            cached_heights[ci] = measured_h;
            heights_changed = true;
        }
    }
    if heights_changed {
        ui.ctx()
            .data_mut(|d| d.insert_temp(c_heights_id, (c_cache_key, cached_heights)));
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
        let mention_text = comments.iter()
            .find(|c| c.id == cid)
            .and_then(|c| c.replies.iter().find(|r| Some(r.id.as_str()) == reply_target_id.as_deref()))
            .and_then(|r| r.encode_reply_mention(&rtxt));
        let _ = backend_tx.send(Request::PostCommentReply {
            mention_text,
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

/// Reorders an item in the unified queue `[history..., CURRENT, queue...]`.
/// `CURRENT` is never removed or restarted; moving it shifts neighboring items
/// between `history` (above current) and `queue` (below current).
pub(super) fn reorder_combined_queue<T>(
    history: &mut Vec<T>,
    queue: &mut Vec<T>,
    from_combined: usize,
    to_combined: usize,
) -> bool {
    let total = history.len() + 1 + queue.len();
    if from_combined >= total || to_combined >= total || from_combined == to_combined {
        return false;
    }
    let mut slots: Vec<Option<T>> = Vec::with_capacity(total);
    slots.extend(history.drain(..).map(Some));
    slots.push(None);
    slots.extend(queue.drain(..).map(Some));
    let moved = slots.remove(from_combined);
    slots.insert(to_combined, moved);
    let cur_pos = slots
        .iter()
        .position(Option::is_none)
        .expect("current playing slot missing");
    let after = slots.split_off(cur_pos + 1);
    slots.pop();
    history.extend(slots.into_iter().flatten());
    queue.extend(after.into_iter().flatten());
    true
}

#[cfg(test)]
mod tests {
    use super::reorder_combined_queue;

    #[test]
    fn reorders_history_and_upcoming_across_current() {
        let mut h = vec!["h0", "h1"];
        let mut q = vec!["q0", "q1"];
        // Drag h0 (0) below current (to 3): [h1, C, q0, h0, q1]
        assert!(reorder_combined_queue(&mut h, &mut q, 0, 3));
        assert_eq!(h, vec!["h1"]);
        assert_eq!(q, vec!["q0", "h0", "q1"]);

        // Drag q1 (4) above current (to 0): [q1, h1, C, q0, h0]
        assert!(reorder_combined_queue(&mut h, &mut q, 4, 0));
        assert_eq!(h, vec!["q1", "h1"]);
        assert_eq!(q, vec!["q0", "h0"]);
    }

    #[test]
    fn reorders_currently_playing_slot_up_and_down() {
        let mut h = vec!["h0", "h1"];
        let mut q = vec!["q0", "q1"];
        // Drag current (2) to top (0): [C, h0, h1, q0, q1]
        assert!(reorder_combined_queue(&mut h, &mut q, 2, 0));
        assert!(h.is_empty());
        assert_eq!(q, vec!["h0", "h1", "q0", "q1"]);

        // Drag current (0) down to index 3: [h0, h1, q0, C, q1]
        assert!(reorder_combined_queue(&mut h, &mut q, 0, 3));
        assert_eq!(h, vec!["h0", "h1", "q0"]);
        assert_eq!(q, vec!["q1"]);
    }

    #[test]
    fn ignores_noop_and_oob_moves() {
        let mut h = vec!["h0"];
        let mut q = vec!["q0"];
        assert!(!reorder_combined_queue(&mut h, &mut q, 1, 1));
        assert!(!reorder_combined_queue(&mut h, &mut q, 0, 3));
        assert!(!reorder_combined_queue(&mut h, &mut q, 5, 0));
        assert_eq!(h, vec!["h0"]);
        assert_eq!(q, vec!["q0"]);
    }
}

