use egui::{
    Align, Color32, CursorIcon, Frame, Margin, Rect, RichText, ScrollArea, Sense, Stroke, Vec2,
    pos2, vec2,
};

use crate::ai_cut::AiCutPreset;
use crate::autocut::{AutoCutKind, AutoCutMode, AutoCutPreset, AutoCutSource, AutoRunMode};
use crate::stt::{STT_LANGUAGE_CHOICES, SttEngine, WhisperBackend, WhisperModelPreset};
use crate::i18n;
use crate::theme::{self, icon};
use crate::ui::cards::icon_circle_button;
use crate::ui::state::{Page, SettingsTab};
use crate::ui::{HudIcon, YtApp, format_duration};
use crate::video_ai::{
    AiOutputLanguage, AnswerSegment, VideoAiTab, format_chapters_as_text, format_summary_as_text,
    format_timestamp, parse_answer_segments,
};

#[derive(Clone, Default)]
struct TranscriptRowCache {
    width_px: i32,
    query_key: String,
    heights: Vec<f32>,
    filtered_indices: Vec<usize>,
}

pub(in crate::ui) fn clear_transcript_row_cache(ctx: &egui::Context) {
    let cache_id = egui::Id::unique("watch_transcript_row_cache");
    ctx.data_mut(|d| {
        d.remove_temp::<TranscriptRowCache>(cache_id);
    });
}

fn render_ai_text_with_timestamps(
    ui: &mut egui::Ui,
    text: &str,
    text_color: Color32,
    ts_color: Color32,
    font_size: f32,
    seek_out: &mut Option<f64>,
) {
    let segs = parse_answer_segments(text);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
        for seg in segs {
            match seg {
                AnswerSegment::Text(t) => {
                    for line in t.split_inclusive(' ') {
                        ui.label(
                            RichText::new(line)
                                .font(theme::regular(font_size))
                                .color(text_color),
                        );
                    }
                }
                AnswerSegment::Timestamp { label, secs } => {
                    let resp = ui
                        .add(
                            egui::Label::new(
                                RichText::new(format!("[{label}]"))
                                    .font(theme::semibold(font_size))
                                    .color(ts_color),
                            )
                            .sense(Sense::click()),
                        )
                        .on_hover_text(i18n::tf(
                            "watch.transcript.ai_jump_to",
                            &[("time", &label)],
                        ));
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        *seek_out = Some(secs);
                    }
                }
            }
        }
    });
}

impl YtApp {
    pub(super) fn draw_transcript_panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let Some(w) = self.watch.clone() else {
            return;
        };
        Frame::new()
            .fill(theme::surface())
            .stroke(Stroke::new(1.0, theme::border()))
            .corner_radius(12)
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let input_w = (ui.available_width() - 82.0).max(90.0);
                    ui.add_sized(
                        Vec2::new(input_w, 28.0),
                        egui::TextEdit::singleline(&mut self.transcript_query)
                            .hint_text(i18n::t("watch.transcript.search_hint")),
                    );
                    if !self.transcript_query.is_empty()
                        && icon_circle_button(ui, icon::X, 12.0, i18n::t("common.clear"))
                    {
                        self.transcript_query.clear();
                    }
                    let follow_btn = egui::Button::new(
                        RichText::new(i18n::t("watch.transcript.follow"))
                            .font(theme::medium(11.5))
                            .color(if self.transcript_auto_scroll {
                                Color32::from_rgb(15, 15, 15)
                            } else {
                                theme::text()
                            }),
                    )
                    .fill(if self.transcript_auto_scroll {
                        theme::yt_blue()
                    } else {
                        theme::chip()
                    })
                    .corner_radius(8);
                    if ui
                        .add(follow_btn)
                        .on_hover_text(i18n::t("watch.transcript.follow_tip"))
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
                            .unwrap_or_else(|| i18n::t("watch.transcript.track_default"));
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
                                    RichText::new(i18n::t("common.copy")).font(theme::medium(11.0)),
                                )
                                .fill(theme::chip())
                                .corner_radius(7),
                            )
                            .clicked()
                        {
                            ctx.copy_text(crate::innertube::format_transcript_txt(
                                &self.transcript,
                            ));
                            self.toast(i18n::t("watch.transcript.copied_toast"));
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(i18n::t("watch.transcript.export_txt")).font(theme::medium(11.0)),
                                )
                                .fill(theme::chip())
                                .corner_radius(7),
                            )
                            .clicked()
                        {
                            self.export_transcript_file(&w.title, false);
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(i18n::t("watch.transcript.export_srt")).font(theme::medium(11.0)),
                                )
                                .fill(theme::chip())
                                .corner_radius(7),
                            )
                            .clicked()
                        {
                            self.export_transcript_file(&w.title, true);
                        }
                        if !w.is_live
                            && !self.stt.running
                            && (self.stt.engine_used.is_some() || self.stt.is_partial)
                        {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(format!(
                                            "{} {}",
                                            icon::SPARKLES,
                                            i18n::t("watch.transcript.stt_retranscribe")
                                        ))
                                        .font(theme::medium(11.0)),
                                    )
                                    .fill(theme::chip())
                                    .corner_radius(7),
                                )
                                .on_hover_text(i18n::t("watch.transcript.stt_retranscribe_tip"))
                                .clicked()
                            {
                                self.start_stt_transcription(true);
                            }
                        }
                    } else if !self.transcript_loading
                        && !self.stt.running
                        && ui
                            .add(
                                egui::Button::new(
                                    RichText::new(i18n::t("common.reload")).font(theme::medium(11.0)),
                                )
                                .fill(theme::chip())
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
                    let mut cancel_ai_cut = false;
                    let mut trigger_summary: Option<bool> = None;
                    let mut trigger_chapters: Option<bool> = None;
                    let mut trigger_ask: Option<String> = None;
                    let mut clear_ask = false;
                    let mut copy_toast: Option<(&'static str, String)> = None;
                    let mut open_ai_settings = false;
                    let mut config_changed = false;
                    let mut ai_segments_changed = false;
                    let mut ai_preview_seek: Option<f64> = None;

                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(5.0, 4.0);
                        let est = self.autocut.silence_saved_secs;
                        let lbl = if est >= 5.0 {
                            i18n::tf(
                                "watch.transcript.autocut_badge",
                                &[("saved", &format_duration(est))],
                            )
                        } else {
                            i18n::t("watch.transcript.autocut_title").to_owned()
                        };
                        let fg = if self.autocut.enabled {
                            Color32::from_rgb(14, 20, 18)
                        } else {
                            theme::text()
                        };
                        let fill = if self.autocut.enabled {
                            accent
                        } else {
                            theme::chip()
                        };
                        let galley = ui.painter().layout_no_wrap(lbl, theme::semibold(11.0), fg);
                        let icon_sz = 12.0;
                        let pad_x = 8.0;
                        let gap = 5.0;
                        let btn_size = vec2(
                            pad_x + icon_sz + gap + galley.size().x + pad_x,
                            22.0_f32.max(galley.size().y + 6.0),
                        );
                        let (btn_rect, raw_resp) = ui.allocate_exact_size(btn_size, Sense::click());
                        let hover_tip = if self.autocut.enabled {
                            i18n::t("watch.transcript.silence_on_tip")
                        } else {
                            i18n::t("watch.transcript.silence_off_tip")
                        };
                        let resp = raw_resp.on_hover_text(hover_tip);
                        let draw_fill = if resp.hovered() && !self.autocut.enabled {
                            theme::chip_hover()
                        } else {
                            fill
                        };
                        ui.painter().rect_filled(btn_rect, 7.0, draw_fill);
                        theme::draw_scissors_icon(
                            ui.painter(),
                            pos2(btn_rect.left() + pad_x + icon_sz * 0.5, btn_rect.center().y),
                            icon_sz,
                            fg,
                        );
                        ui.painter().galley(
                            pos2(
                                btn_rect.left() + pad_x + icon_sz + gap,
                                btn_rect.center().y - galley.size().y * 0.5,
                            ),
                            galley,
                            fg,
                        );
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if resp.clicked() {
                            toggle_autocut = Some(!self.autocut.enabled);
                        }

                        // AI Assistant pill (AI Cut / Summary / Timestamps / Ask)
                        let has_ai = !self.autocut.ai_segments.is_empty();
                        let ai_lbl = if self.autocut.ai_loading {
                            format!("{} {}", icon::SPARKLES, i18n::t("watch.transcript.ai_cutting"))
                        } else if has_ai && self.autocut.ai_saved_secs >= 1.0 {
                            format!(
                                "{} {}",
                                icon::SPARKLES,
                                i18n::tf(
                                    "watch.transcript.aicut_badge",
                                    &[("saved", &format_duration(self.autocut.ai_saved_secs))],
                                )
                            )
                        } else {
                            format!("{} {}", icon::SPARKLES, i18n::t("watch.transcript.aicut_title"))
                        };
                        let ai_btn = egui::Button::new(
                            RichText::new(ai_lbl)
                                .font(theme::semibold(11.0))
                                .color(if self.autocut.ai_enabled {
                                    Color32::from_rgb(18, 14, 28)
                                } else {
                                    theme::text()
                                }),
                        )
                        .fill(if self.autocut.ai_enabled {
                            ai_accent
                        } else if self.autocut.ai_panel_open {
                            Color32::from_rgba_unmultiplied(168, 132, 255, 34)
                        } else {
                            theme::chip()
                        })
                        .corner_radius(7);
                        let ai_tip = i18n::t("watch.transcript.ai_tip");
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
                                    theme::text_dim()
                                }),
                        )
                        .fill(if self.autocut.settings_open {
                            Color32::from_rgba_unmultiplied(56, 208, 176, 26)
                        } else {
                            theme::chip()
                        })
                        .corner_radius(7);
                        let tune_resp = ui
                            .add(tune_btn)
                            .on_hover_text(i18n::t("watch.transcript.configure_autocut_tip"));
                        if tune_resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if tune_resp.clicked() {
                            self.autocut.settings_open = !self.autocut.settings_open;
                            if self.autocut.settings_open {
                                self.autocut.ai_panel_open = false;
                            }
                        }

                        let auto_mode = self.autocut_config.auto_run;
                        let auto_active = auto_mode != AutoRunMode::Off;
                        let auto_btn = egui::Button::new(
                            RichText::new(auto_mode.pill_label())
                                .font(theme::medium(10.5))
                                .color(if auto_active {
                                    Color32::from_rgb(14, 20, 18)
                                } else {
                                    theme::text_dim()
                                }),
                        )
                        .fill(if auto_active { accent } else { theme::chip() })
                        .corner_radius(7);
                        let auto_resp = ui
                            .add(auto_btn)
                            .on_hover_text(i18n::t("watch.transcript.autorun_cycle_tip"));
                        if auto_resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if auto_resp.clicked() {
                            let next = auto_mode.next();
                            self.autocut_config.auto_run = next;
                            if next != AutoRunMode::Off {
                                self.autocut.auto_ran_for_video = false;
                                self.maybe_auto_run_autocut();
                            }
                            self.toast(i18n::tf(
                                "watch.transcript.autocut_toast",
                                &[("mode", next.label())],
                            ));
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
                                    for tab in VideoAiTab::ALL {
                                        let active = self.video_ai.active_tab == tab;
                                        let tab_lbl = i18n::t(match tab {
                                            VideoAiTab::Cut => "watch.transcript.ai_tab_cut",
                                            VideoAiTab::Summary => "watch.transcript.ai_tab_summary",
                                            VideoAiTab::Chapters => "watch.transcript.ai_tab_chapters",
                                            VideoAiTab::Ask => "watch.transcript.ai_tab_ask",
                                        });
                                        let r = ui.add(
                                            egui::Button::new(
                                                RichText::new(tab_lbl)
                                                    .font(theme::semibold(10.5))
                                                    .color(if active {
                                                        Color32::from_rgb(18, 14, 28)
                                                    } else {
                                                        theme::text()
                                                    }),
                                            )
                                            .fill(if active { ai_accent } else { theme::chip() })
                                            .corner_radius(6),
                                        );
                                        if r.clicked() {
                                            self.video_ai.active_tab = tab;
                                            if self.ai_cut_config.has_any_provider_configured() {
                                                let desired = self.ai_cut_config.output_language;
                                                match tab {
                                                    VideoAiTab::Summary
                                                        if self.video_ai.summary.is_some()
                                                            && !self.video_ai.summary_loading
                                                            && self.video_ai.summary_error.is_none()
                                                            && self.video_ai.summary_lang != Some(desired) =>
                                                    {
                                                        trigger_summary = Some(false);
                                                    }
                                                    VideoAiTab::Chapters
                                                        if self.video_ai.chapters.is_some()
                                                            && !self.video_ai.chapters_loading
                                                            && self.video_ai.chapters_error.is_none()
                                                            && self.video_ai.chapters_lang != Some(desired) =>
                                                    {
                                                        trigger_chapters = Some(false);
                                                    }
                                                    _ => {}
                                                }
                                            }
                                        }
                                    }
                                    if matches!(
                                        self.video_ai.active_tab,
                                        VideoAiTab::Summary | VideoAiTab::Chapters
                                    ) {
                                        let cur_lang = self.ai_cut_config.output_language;
                                        let mut picked_lang = cur_lang;
                                        let lang_busy = match self.video_ai.active_tab {
                                            VideoAiTab::Summary => self.video_ai.summary_loading,
                                            VideoAiTab::Chapters => self.video_ai.chapters_loading,
                                            _ => false,
                                        };
                                        ui.add_enabled_ui(!lang_busy, |ui| {
                                            egui::ComboBox::from_id_salt("ai_output_lang_pick")
                                                .selected_text(i18n::t(cur_lang.locale_key()))
                                                .width(104.0)
                                                .show_ui(ui, |ui| {
                                                    for lang in AiOutputLanguage::ALL {
                                                        ui.selectable_value(
                                                            &mut picked_lang,
                                                            lang,
                                                            i18n::t(lang.locale_key()),
                                                        );
                                                    }
                                                })
                                                .response
                                                .on_hover_text(i18n::t("watch.transcript.ai_output_lang_tip"));
                                        });
                                        if !lang_busy && picked_lang != cur_lang {
                                            self.ai_cut_config.output_language = picked_lang;
                                            if self.ai_cut_config.has_any_provider_configured() {
                                                match self.video_ai.active_tab {
                                                    VideoAiTab::Summary
                                                        if self.video_ai.summary.is_some() =>
                                                    {
                                                        trigger_summary = Some(false);
                                                    }
                                                    VideoAiTab::Chapters
                                                        if self.video_ai.chapters.is_some() =>
                                                    {
                                                        trigger_chapters = Some(false);
                                                    }
                                                    _ => {}
                                                }
                                            }
                                        }
                                    }
                                });
                                ui.add_space(5.0);

                                let configured = self.ai_cut_config.has_any_provider_configured();
                                match self.video_ai.active_tab {
                                    VideoAiTab::Cut => {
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
                                                        theme::text()
                                                    }),
                                            )
                                            .fill(if active { ai_accent } else { theme::chip() })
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
                                        .hint_text(i18n::t("watch.transcript.custom_prompt_hint")),
                                    );
                                }

                                ui.add_space(6.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = vec2(5.0, 4.0);
                                    if self.autocut.ai_loading {
                                        ui.spinner();
                                        ui.label(
                                            RichText::new(i18n::tf(
                                                "watch.transcript.analyzing_with",
                                                &[("model", self.ai_cut_config.active_model())],
                                            ))
                                            .font(theme::medium(11.0))
                                            .color(ai_accent),
                                        );
                                        let (rect, raw_resp) =
                                            ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
                                        let hovered = raw_resp.hovered();
                                        if hovered {
                                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                        }
                                        ui.painter().rect_filled(
                                            rect,
                                            6.0,
                                            if hovered {
                                                theme::chip_hover()
                                            } else {
                                                theme::chip()
                                            },
                                        );
                                        theme::draw_icon_centered(
                                            ui.painter(),
                                            rect.center(),
                                            icon::X,
                                            11.0,
                                            if hovered {
                                                theme::text()
                                            } else {
                                                theme::text_dim()
                                            },
                                        );
                                        if raw_resp.on_hover_text(i18n::t("common.cancel")).clicked()
                                        {
                                            cancel_ai_cut = true;
                                        }
                                    } else {
                                        let configured =
                                            self.ai_cut_config.has_any_provider_configured();
                                        let has_results = !self.autocut.ai_segments.is_empty();
                                        let run_lbl = if has_results {
                                            i18n::t("watch.transcript.reanalyze")
                                        } else {
                                            i18n::t("watch.transcript.analyze_ai")
                                        };
                                        let run_btn = egui::Button::new(
                                            RichText::new(format!("{} {run_lbl}", icon::SPARKLES))
                                                .font(theme::semibold(11.0))
                                                .color(if configured {
                                                    Color32::from_rgb(18, 14, 28)
                                                } else {
                                                    theme::text_dim()
                                                }),
                                        )
                                        .fill(if configured { ai_accent } else { theme::chip() })
                                        .corner_radius(7);
                                        let run_resp = ui.add_enabled(configured, run_btn);
                                        if run_resp.clicked() {
                                            trigger_ai_analyze = Some(
                                                has_results
                                                    || self.autocut.ai_model_used.is_some(),
                                            );
                                        }

                                        if has_results {
                                            let en = self.autocut.ai_enabled;
                                            let active_btn = egui::Button::new(
                                                RichText::new(if en {
                                                    i18n::t("watch.transcript.active_on")
                                                } else {
                                                    i18n::t("watch.transcript.active_off")
                                                })
                                                .font(theme::medium(10.5))
                                                .color(if en {
                                                    Color32::from_rgb(14, 20, 18)
                                                } else {
                                                    theme::text()
                                                }),
                                            )
                                            .fill(if en { accent } else { theme::chip() })
                                            .corner_radius(7);
                                            if ui.add(active_btn).clicked() {
                                                toggle_ai_cut = Some(!en);
                                            }
                                        }

                                        let key_lbl = if configured {
                                            format!("{} {}", icon::SETTINGS, i18n::t("watch.transcript.api_short"))
                                        } else {
                                            format!("{} {}", icon::SETTINGS, i18n::t("watch.transcript.set_api_key"))
                                        };
                                        let key_btn = egui::Button::new(
                                            RichText::new(key_lbl)
                                                .font(theme::medium(10.5))
                                                .color(theme::text_dim()),
                                        )
                                        .fill(theme::chip())
                                        .corner_radius(7);
                                        if ui
                                            .add(key_btn)
                                            .on_hover_text(i18n::t("watch.transcript.open_ai_settings_tip"))
                                            .clicked()
                                        {
                                            open_ai_settings = true;
                                        }

                                        if has_results {
                                            let show_parts = self.show_ai_seekbar_parts;
                                            let tip = if show_parts {
                                                i18n::t("watch.player.ai_seekbar_parts_on_tip")
                                            } else {
                                                i18n::t("watch.player.ai_seekbar_parts_off_tip")
                                            };
                                            let (tag_rect, tag_resp) = ui.allocate_exact_size(
                                                vec2(26.0, 22.0),
                                                Sense::click(),
                                            );
                                            let hov = tag_resp.hovered();
                                            if hov {
                                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                            }
                                            let fill = if show_parts {
                                                ai_accent
                                            } else if hov {
                                                theme::chip_hover()
                                            } else {
                                                theme::chip()
                                            };
                                            ui.painter().rect_filled(tag_rect, 7.0, fill);
                                            let ico_col = if show_parts {
                                                Color32::from_rgb(18, 14, 28)
                                            } else {
                                                theme::text_dim()
                                            };
                                            theme::draw_seekbar_tag_icon(
                                                ui.painter(),
                                                tag_rect.center(),
                                                13.0,
                                                ico_col,
                                                show_parts,
                                            );
                                            if tag_resp.on_hover_text(tip).clicked() {
                                                self.show_ai_seekbar_parts = !self.show_ai_seekbar_parts;
                                            }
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
                                } else if !self.ai_cut_config.has_any_provider_configured() {
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(i18n::t("watch.transcript.add_api_key_hint"))
                                            .font(theme::regular(10.5))
                                            .color(theme::text_dim()),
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
                                        i18n::t("watch.transcript.cached_tag")
                                    } else {
                                        ""
                                    };
                                    ui.label(
                                        RichText::new(i18n::tf(
                                            "watch.transcript.cuts_summary",
                                            &[
                                                ("active", &active_cnt.to_string()),
                                                ("total", &total_cnt.to_string()),
                                                ("saved", &format_duration(self.autocut.ai_saved_secs)),
                                                ("model", model_str),
                                                ("cache", cache_tag),
                                            ],
                                        ))
                                        .font(theme::regular(10.5))
                                        .color(theme::text_dim()),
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
                                                                        theme::text_faint()
                                                                    }),
                                                            )
                                                            .sense(Sense::click()),
                                                        )
                                                        .on_hover_text(i18n::t("watch.transcript.jump_segment_tip"));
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
                                                                theme::text()
                                                            } else {
                                                                theme::text_faint()
                                                            }),
                                                        )
                                                        .truncate(),
                                                    );
                                                });
                                            }
                                        });
                                }
                                    } // end VideoAiTab::Cut
                                    VideoAiTab::Summary => {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing = vec2(5.0, 4.0);
                                            if self.video_ai.summary_loading {
                                                ui.spinner();
                                                ui.label(
                                                    RichText::new(i18n::tf(
                                                        "watch.transcript.analyzing_with",
                                                        &[("model", self.ai_cut_config.active_model())],
                                                    ))
                                                    .font(theme::medium(11.0))
                                                    .color(ai_accent),
                                                );
                                            } else {
                                                let has_res = self.video_ai.summary.is_some();
                                                let lbl = i18n::t(if has_res {
                                                    "watch.transcript.ai_resummarize"
                                                } else {
                                                    "watch.transcript.ai_summarize"
                                                });
                                                let btn = egui::Button::new(
                                                    RichText::new(format!("{} {lbl}", icon::SPARKLES))
                                                        .font(theme::semibold(11.0))
                                                        .color(if configured {
                                                            Color32::from_rgb(18, 14, 28)
                                                        } else {
                                                            theme::text_dim()
                                                        }),
                                                )
                                                .fill(if configured { ai_accent } else { theme::chip() })
                                                .corner_radius(7);
                                                if ui.add_enabled(configured, btn).clicked() {
                                                    trigger_summary = Some(has_res);
                                                }
                                                let summary_lang_mismatch = self
                                                    .video_ai
                                                    .summary
                                                    .as_ref()
                                                    .is_some_and(|r| {
                                                        !r.language.is_empty()
                                                            && !r.language.eq_ignore_ascii_case(
                                                                &self
                                                                    .ai_cut_config
                                                                    .output_language
                                                                    .cache_key_name(),
                                                            )
                                                    });
                                                if summary_lang_mismatch
                                                    && self.video_ai.summary_error.is_some()
                                                {
                                                    let retry_btn = egui::Button::new(
                                                        RichText::new(i18n::t("common.retry"))
                                                            .font(theme::medium(10.5))
                                                            .color(theme::text()),
                                                    )
                                                    .fill(theme::chip())
                                                    .corner_radius(7);
                                                    if ui.add_enabled(configured, retry_btn).clicked() {
                                                        trigger_summary = Some(false);
                                                    }
                                                }
                                                if let Some(res) = &self.video_ai.summary {
                                                    let copy_btn = egui::Button::new(
                                                        RichText::new(i18n::t("watch.transcript.ai_copy"))
                                                            .font(theme::medium(10.5))
                                                            .color(theme::text()),
                                                    )
                                                    .fill(theme::chip())
                                                    .corner_radius(7);
                                                    if ui.add(copy_btn).clicked() {
                                                        copy_toast = Some((
                                                            i18n::t("watch.transcript.ai_summary_copied"),
                                                            format_summary_as_text(res),
                                                        ));
                                                    }
                                                }
                                                let key_lbl = if configured {
                                                    format!("{} {}", icon::SETTINGS, i18n::t("watch.transcript.api_short"))
                                                } else {
                                                    format!("{} {}", icon::SETTINGS, i18n::t("watch.transcript.set_api_key"))
                                                };
                                                let key_btn = egui::Button::new(
                                                    RichText::new(key_lbl)
                                                        .font(theme::medium(10.5))
                                                        .color(theme::text_dim()),
                                                )
                                                .fill(theme::chip())
                                                .corner_radius(7);
                                                if ui.add(key_btn).clicked() {
                                                    open_ai_settings = true;
                                                }
                                            }
                                        });
                                        if let Some(err) = &self.video_ai.summary_error {
                                            ui.add_space(4.0);
                                            ui.label(
                                                RichText::new(err)
                                                    .font(theme::regular(10.5))
                                                    .color(Color32::from_rgb(255, 128, 128)),
                                            );
                                        } else if !configured {
                                            ui.add_space(4.0);
                                            ui.label(
                                                RichText::new(i18n::t("watch.transcript.add_api_key_hint"))
                                                    .font(theme::regular(10.5))
                                                    .color(theme::text_dim()),
                                            );
                                        }
                                        if let Some(res) = &self.video_ai.summary {
                                            ui.add_space(5.0);
                                            let lang_tag = if res.language.is_empty() {
                                                String::new()
                                            } else if res.language.eq_ignore_ascii_case("original") {
                                                format!(" · {}", i18n::t("models.ai_output_lang.original"))
                                            } else {
                                                format!(" · {}", res.language)
                                            };
                                            let cache_tag = if res.from_cache {
                                                i18n::t("watch.transcript.cached_tag")
                                            } else {
                                                ""
                                            };
                                            ui.label(
                                                RichText::new(format!("{}{}{}", res.model, lang_tag, cache_tag))
                                                    .font(theme::regular(10.0))
                                                    .color(theme::text_dim()),
                                            );
                                            ui.add_space(4.0);
                                            ScrollArea::vertical()
                                                .id_salt("video_ai_summary_scroll")
                                                .max_height(210.0)
                                                .show(ui, |ui| {
                                                    if !res.overview.is_empty() {
                                                        render_ai_text_with_timestamps(
                                                            ui,
                                                            &res.overview,
                                                            theme::text(),
                                                            ai_accent,
                                                            11.0,
                                                            &mut ai_preview_seek,
                                                        );
                                                    }
                                                    if !res.key_points.is_empty() {
                                                        ui.add_space(6.0);
                                                        for pt in &res.key_points {
                                                            ui.horizontal_top(|ui| {
                                                                ui.label(
                                                                    RichText::new("•")
                                                                        .font(theme::semibold(11.0))
                                                                        .color(ai_accent),
                                                                );
                                                                render_ai_text_with_timestamps(
                                                                    ui,
                                                                    pt,
                                                                    theme::text(),
                                                                    ai_accent,
                                                                    10.5,
                                                                    &mut ai_preview_seek,
                                                                );
                                                            });
                                                            ui.add_space(2.0);
                                                        }
                                                    }
                                                });
                                        }
                                    }
                                    VideoAiTab::Chapters => {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing = vec2(5.0, 4.0);
                                            if self.video_ai.chapters_loading {
                                                ui.spinner();
                                                ui.label(
                                                    RichText::new(i18n::tf(
                                                        "watch.transcript.analyzing_with",
                                                        &[("model", self.ai_cut_config.active_model())],
                                                    ))
                                                    .font(theme::medium(11.0))
                                                    .color(ai_accent),
                                                );
                                            } else {
                                                let has_res = self.video_ai.chapters.is_some();
                                                let lbl = i18n::t(if has_res {
                                                    "watch.transcript.ai_regenerate"
                                                } else {
                                                    "watch.transcript.ai_generate_chapters"
                                                });
                                                let btn = egui::Button::new(
                                                    RichText::new(format!("{} {lbl}", icon::SPARKLES))
                                                        .font(theme::semibold(11.0))
                                                        .color(if configured {
                                                            Color32::from_rgb(18, 14, 28)
                                                        } else {
                                                            theme::text_dim()
                                                        }),
                                                )
                                                .fill(if configured { ai_accent } else { theme::chip() })
                                                .corner_radius(7);
                                                if ui.add_enabled(configured, btn).clicked() {
                                                    trigger_chapters = Some(has_res);
                                                }
                                                let chapters_lang_mismatch = self
                                                    .video_ai
                                                    .chapters
                                                    .as_ref()
                                                    .is_some_and(|r| {
                                                        !r.language.is_empty()
                                                            && !r.language.eq_ignore_ascii_case(
                                                                &self
                                                                    .ai_cut_config
                                                                    .output_language
                                                                    .cache_key_name(),
                                                            )
                                                    });
                                                if chapters_lang_mismatch
                                                    && self.video_ai.chapters_error.is_some()
                                                {
                                                    let retry_btn = egui::Button::new(
                                                        RichText::new(i18n::t("common.retry"))
                                                            .font(theme::medium(10.5))
                                                            .color(theme::text()),
                                                    )
                                                    .fill(theme::chip())
                                                    .corner_radius(7);
                                                    if ui.add_enabled(configured, retry_btn).clicked() {
                                                        trigger_chapters = Some(false);
                                                    }
                                                }
                                                if let Some(res) = &self.video_ai.chapters {
                                                    let copy_btn = egui::Button::new(
                                                        RichText::new(i18n::t("watch.transcript.ai_copy"))
                                                            .font(theme::medium(10.5))
                                                            .color(theme::text()),
                                                    )
                                                    .fill(theme::chip())
                                                    .corner_radius(7);
                                                    if ui.add(copy_btn).clicked() {
                                                        copy_toast = Some((
                                                            i18n::t("watch.transcript.ai_chapters_copied"),
                                                            format_chapters_as_text(&res.chapters),
                                                        ));
                                                    }
                                                }
                                                let key_lbl = if configured {
                                                    format!("{} {}", icon::SETTINGS, i18n::t("watch.transcript.api_short"))
                                                } else {
                                                    format!("{} {}", icon::SETTINGS, i18n::t("watch.transcript.set_api_key"))
                                                };
                                                let key_btn = egui::Button::new(
                                                    RichText::new(key_lbl)
                                                        .font(theme::medium(10.5))
                                                        .color(theme::text_dim()),
                                                )
                                                .fill(theme::chip())
                                                .corner_radius(7);
                                                if ui.add(key_btn).clicked() {
                                                    open_ai_settings = true;
                                                }
                                            }
                                        });
                                        if let Some(err) = &self.video_ai.chapters_error {
                                            ui.add_space(4.0);
                                            ui.label(
                                                RichText::new(err)
                                                    .font(theme::regular(10.5))
                                                    .color(Color32::from_rgb(255, 128, 128)),
                                            );
                                        } else if !configured {
                                            ui.add_space(4.0);
                                            ui.label(
                                                RichText::new(i18n::t("watch.transcript.add_api_key_hint"))
                                                    .font(theme::regular(10.5))
                                                    .color(theme::text_dim()),
                                            );
                                        }
                                        if let Some(res) = &self.video_ai.chapters {
                                            ui.add_space(5.0);
                                            let lang_tag = if res.language.is_empty() {
                                                String::new()
                                            } else if res.language.eq_ignore_ascii_case("original") {
                                                format!(" · {}", i18n::t("models.ai_output_lang.original"))
                                            } else {
                                                format!(" · {}", res.language)
                                            };
                                            let model_with_lang = format!("{}{}", res.model, lang_tag);
                                            let cache_tag = if res.from_cache {
                                                i18n::t("watch.transcript.cached_tag")
                                            } else {
                                                ""
                                            };
                                            let count_str = res.chapters.len().to_string();
                                            ui.label(
                                                RichText::new(i18n::tf(
                                                    "watch.transcript.ai_topics_count",
                                                    &[
                                                        ("count", count_str.as_str()),
                                                        ("model", model_with_lang.as_str()),
                                                        ("cache", cache_tag),
                                                    ],
                                                ))
                                                .font(theme::regular(10.0))
                                                .color(theme::text_dim()),
                                            );
                                            ui.add_space(4.0);
                                            ScrollArea::vertical()
                                                .id_salt("video_ai_chapters_scroll")
                                                .max_height(210.0)
                                                .show(ui, |ui| {
                                                    for ch in &res.chapters {
                                                        ui.horizontal_top(|ui| {
                                                            ui.spacing_mut().item_spacing.x = 6.0;
                                                            let ts_resp = ui
                                                                .add(
                                                                    egui::Label::new(
                                                                        RichText::new(format_timestamp(ch.start))
                                                                            .font(theme::semibold(10.5))
                                                                            .color(ai_accent),
                                                                    )
                                                                    .sense(Sense::click()),
                                                                )
                                                                .on_hover_text(i18n::t("watch.transcript.jump_segment_tip"));
                                                            if ts_resp.hovered() {
                                                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                                            }
                                                            if ts_resp.clicked() {
                                                                ai_preview_seek = Some(ch.start);
                                                            }
                                                            ui.vertical(|ui| {
                                                                ui.spacing_mut().item_spacing.y = 1.0;
                                                                ui.label(
                                                                    RichText::new(&ch.title)
                                                                        .font(theme::semibold(10.5))
                                                                        .color(theme::text()),
                                                                );
                                                                if !ch.summary.is_empty() {
                                                                    ui.label(
                                                                        RichText::new(&ch.summary)
                                                                            .font(theme::regular(10.0))
                                                                            .color(theme::text_dim()),
                                                                    );
                                                                }
                                                            });
                                                        });
                                                        ui.add_space(3.0);
                                                    }
                                                });
                                        }
                                    }
                                    VideoAiTab::Ask => {
                                        if configured && self.video_ai.ask_messages.is_empty() {
                                            ui.horizontal_wrapped(|ui| {
                                                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                                                for prompt_key in [
                                                    "watch.transcript.ai_quick_summarize",
                                                    "watch.transcript.ai_quick_takeaways",
                                                    "watch.transcript.ai_quick_topics",
                                                    "watch.transcript.ai_quick_conclusion",
                                                ] {
                                                    let prompt = i18n::t(prompt_key);
                                                    let chip = egui::Button::new(
                                                        RichText::new(prompt)
                                                            .font(theme::regular(10.0))
                                                            .color(theme::text()),
                                                    )
                                                    .fill(theme::chip())
                                                    .corner_radius(6);
                                                    if ui.add(chip).clicked() {
                                                        trigger_ask = Some(prompt.to_owned());
                                                    }
                                                }
                                            });
                                            ui.add_space(5.0);
                                        }
                                        if !self.video_ai.ask_messages.is_empty() {
                                            ScrollArea::vertical()
                                                .id_salt("video_ai_ask_scroll")
                                                .max_height(190.0)
                                                .stick_to_bottom(true)
                                                .show(ui, |ui| {
                                                    for msg in &self.video_ai.ask_messages {
                                                        let is_user = msg.role != "assistant";
                                                        Frame::new()
                                                            .fill(if is_user {
                                                                Color32::from_rgba_unmultiplied(255, 255, 255, 10)
                                                            } else {
                                                                Color32::from_rgba_unmultiplied(168, 132, 255, 18)
                                                            })
                                                            .corner_radius(6)
                                                            .inner_margin(Margin::same(6))
                                                            .show(ui, |ui| {
                                                                ui.set_width((ui.available_width() - 4.0).max(60.0));
                                                                ui.label(
                                                                    RichText::new(if is_user {
                                                                        i18n::t("watch.transcript.ai_you")
                                                                    } else {
                                                                        "AI"
                                                                    })
                                                                        .font(theme::semibold(9.5))
                                                                        .color(if is_user { theme::text_dim() } else { ai_accent }),
                                                                );
                                                                if is_user {
                                                                    ui.label(
                                                                        RichText::new(&msg.content)
                                                                            .font(theme::regular(10.5))
                                                                            .color(theme::text()),
                                                                    );
                                                                } else {
                                                                    render_ai_text_with_timestamps(
                                                                        ui,
                                                                        &msg.content,
                                                                        theme::text(),
                                                                        ai_accent,
                                                                        10.5,
                                                                        &mut ai_preview_seek,
                                                                    );
                                                                }
                                                            });
                                                        ui.add_space(4.0);
                                                    }
                                                });
                                            ui.add_space(5.0);
                                        }
                                        let input_resp = ui.add(
                                            egui::TextEdit::multiline(&mut self.video_ai.ask_draft)
                                                .desired_rows(2)
                                                .desired_width(f32::INFINITY)
                                                .hint_text(i18n::t("watch.transcript.ai_ask_hint")),
                                        );
                                        let enter_send = input_resp.has_focus()
                                            && ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.shift);
                                        ui.add_space(4.0);
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing = vec2(5.0, 4.0);
                                            if self.video_ai.ask_loading {
                                                ui.spinner();
                                                ui.label(
                                                    RichText::new(i18n::t("watch.transcript.ai_thinking"))
                                                        .font(theme::medium(10.5))
                                                        .color(ai_accent),
                                                );
                                            } else {
                                                let can_send = configured
                                                    && !self.video_ai.ask_draft.trim().is_empty();
                                                let send_btn = egui::Button::new(
                                                    RichText::new(format!(
                                                        "{} {}",
                                                        icon::SPARKLES,
                                                        i18n::t("watch.transcript.ai_ask_btn")
                                                    ))
                                                        .font(theme::semibold(11.0))
                                                        .color(if can_send {
                                                            Color32::from_rgb(18, 14, 28)
                                                        } else {
                                                            theme::text_dim()
                                                        }),
                                                )
                                                .fill(if can_send { ai_accent } else { theme::chip() })
                                                .corner_radius(7);
                                                if ui.add_enabled(can_send, send_btn).clicked()
                                                    || (enter_send && can_send)
                                                {
                                                    let q = self.video_ai.ask_draft.trim().to_owned();
                                                    trigger_ask = Some(q);
                                                }
                                                if !self.video_ai.ask_messages.is_empty() {
                                                    let clr_btn = egui::Button::new(
                                                        RichText::new(i18n::t("watch.transcript.ai_clear"))
                                                            .font(theme::medium(10.5))
                                                            .color(theme::text_dim()),
                                                    )
                                                    .fill(theme::chip())
                                                    .corner_radius(7);
                                                    if ui.add(clr_btn).clicked() {
                                                        clear_ask = true;
                                                    }
                                                }
                                                let key_lbl = if configured {
                                                    format!("{} {}", icon::SETTINGS, i18n::t("watch.transcript.api_short"))
                                                } else {
                                                    format!("{} {}", icon::SETTINGS, i18n::t("watch.transcript.set_api_key"))
                                                };
                                                let key_btn = egui::Button::new(
                                                    RichText::new(key_lbl)
                                                        .font(theme::medium(10.5))
                                                        .color(theme::text_dim()),
                                                )
                                                .fill(theme::chip())
                                                .corner_radius(7);
                                                if ui.add(key_btn).clicked() {
                                                    open_ai_settings = true;
                                                }
                                            }
                                        });
                                        if let Some(err) = &self.video_ai.ask_error {
                                            ui.add_space(4.0);
                                            ui.label(
                                                RichText::new(err)
                                                    .font(theme::regular(10.5))
                                                    .color(Color32::from_rgb(255, 128, 128)),
                                            );
                                        } else if let Some(m) = &self.video_ai.ask_model_used {
                                            ui.add_space(3.0);
                                            ui.label(
                                                RichText::new(m)
                                                    .font(theme::regular(10.0))
                                                    .color(theme::text_dim()),
                                            );
                                        }
                                    }
                                }
                            });
                    }

                    if cancel_ai_cut {
                        self.cancel_ai_cut();
                    }
                    if let Some(force) = trigger_ai_analyze {
                        self.request_ai_cut(force);
                    }
                    if let Some(force) = trigger_summary {
                        self.request_video_summary(force);
                    }
                    if let Some(force) = trigger_chapters {
                        self.request_video_chapters(force);
                    }
                    if let Some(q) = trigger_ask {
                        self.request_video_ai_ask(q);
                    }
                    if clear_ask {
                        self.video_ai.ask_messages.clear();
                        self.video_ai.ask_req_id = None;
                        self.video_ai.ask_loading = false;
                        self.video_ai.ask_error = None;
                        self.video_ai.ask_model_used = None;
                    }
                    if let Some((msg, text)) = copy_toast {
                        ui.ctx().copy_text(text);
                        self.toast(msg);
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
                            .stroke(Stroke::new(1.0, theme::border()))
                            .corner_radius(8)
                            .inner_margin(Margin::same(8))
                            .show(ui, |ui| {
                                ui.set_width((ui.available_width() - 4.0).max(80.0));
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                                    ui.label(
                                        RichText::new(i18n::t("watch.transcript.mode_label"))
                                            .font(theme::medium(11.0))
                                            .color(theme::text_dim()),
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
                                                            theme::text()
                                                        }),
                                                )
                                                .fill(if active { accent } else { theme::chip() })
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
                                        RichText::new(i18n::t("watch.transcript.pause_label"))
                                            .font(theme::medium(11.0))
                                            .color(theme::text_dim()),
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
                                                        theme::text()
                                                    }),
                                            )
                                            .fill(if active { accent } else { theme::chip() })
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
                                        RichText::new(i18n::t("watch.transcript.skip_non_speech"))
                                            .font(theme::regular(11.0))
                                            .color(theme::text()),
                                    )
                                    .changed()
                                {
                                    config_changed = true;
                                }
                                ui.checkbox(
                                    &mut self.autocut_config.visual_fade,
                                    RichText::new(i18n::t("watch.transcript.visual_fade_dip"))
                                        .font(theme::regular(11.0))
                                        .color(theme::text()),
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
                                let saved_est = format_duration(self.autocut.silence_saved_secs);
                                let mut summary = if seg_count == 0 {
                                    i18n::t("watch.transcript.no_pauses").to_owned()
                                } else if speed_count > 0 {
                                    i18n::tf(
                                        "watch.transcript.pauses_hybrid",
                                        &[
                                            ("count", &seg_count.to_string()),
                                            ("fade", &fade_count.to_string()),
                                            ("speed", &speed_count.to_string()),
                                            ("saved", &saved_est),
                                        ],
                                    )
                                } else {
                                    i18n::tf(
                                        "watch.transcript.pauses_fadecut",
                                        &[("count", &seg_count.to_string()), ("saved", &saved_est)],
                                    )
                                };
                                if self.autocut.cuts_done > 0 {
                                    summary.push_str(&i18n::tf(
                                        "watch.transcript.saved_tag",
                                        &[("saved", &format_duration(self.autocut.saved_so_far_secs))],
                                    ));
                                }
                                ui.label(
                                    RichText::new(summary)
                                        .font(theme::regular(10.5))
                                        .color(theme::text_dim()),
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

                if self.stt.running {
                    let ai_accent = Color32::from_rgb(168, 132, 255);
                    Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(168, 132, 255, 16))
                        .stroke(Stroke::new(
                            1.0,
                            Color32::from_rgba_unmultiplied(168, 132, 255, 70),
                        ))
                        .corner_radius(8)
                        .inner_margin(Margin::same(8))
                        .show(ui, |ui| {
                            ui.set_width((ui.available_width() - 4.0).max(80.0));
                            ui.horizontal(|ui| {
                                ui.spinner();
                                let pct = (self.stt.progress * 100.0).round() as u32;
                                let status = if self.stt.status.is_empty() {
                                    i18n::t("watch.transcript.stt_running").to_owned()
                                } else {
                                    self.stt.status.clone()
                                };
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(format!("{status} ({pct}%)"))
                                            .font(theme::medium(11.5))
                                            .color(ai_accent),
                                    )
                                    .truncate(),
                                );
                                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(i18n::t("common.cancel"))
                                                    .font(theme::medium(10.5)),
                                            )
                                            .fill(theme::chip())
                                            .corner_radius(6),
                                        )
                                        .clicked()
                                    {
                                        self.cancel_stt_transcription();
                                    }
                                });
                            });
                            ui.add_space(4.0);
                            ui.add(
                                egui::ProgressBar::new(self.stt.progress.clamp(0.0, 1.0))
                                    .desired_height(4.0)
                                    .fill(ai_accent),
                            );
                        });
                    ui.add_space(6.0);
                } else if self.stt.is_partial && !self.transcript.is_empty() {
                    let ai_accent = Color32::from_rgb(168, 132, 255);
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
                            ui.horizontal(|ui| {
                                let notice_txt = if self.stt.error.is_some() {
                                    i18n::t("watch.transcript.stt_stopped_error")
                                } else {
                                    i18n::t("watch.transcript.stt_partial_notice")
                                };
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(notice_txt)
                                            .font(theme::regular(11.0))
                                            .color(theme::text_dim()),
                                    )
                                    .truncate(),
                                );
                                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(format!(
                                                    "{} {}",
                                                    icon::SPARKLES,
                                                    i18n::t("watch.transcript.stt_retranscribe")
                                                ))
                                                .font(theme::semibold(10.5))
                                                .color(Color32::from_rgb(18, 14, 28)),
                                            )
                                            .fill(ai_accent)
                                            .corner_radius(6),
                                        )
                                        .clicked()
                                    {
                                        self.start_stt_transcription(true);
                                    }
                                });
                            });
                            if let Some(err) = &self.stt.error {
                                ui.add_space(4.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(err)
                                            .font(theme::regular(10.5))
                                            .color(Color32::from_rgb(255, 128, 128)),
                                    )
                                    .wrap(),
                                );
                            }
                        });
                    ui.add_space(6.0);
                }

                if self.transcript_loading {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            RichText::new(i18n::t("watch.transcript.loading_transcript"))
                                .font(theme::regular(12.5))
                                .color(theme::text_dim()),
                        );
                    });
                    return;
                }
                if let Some(err) = &self.transcript_error {
                    ui.label(
                        RichText::new(err)
                            .font(theme::regular(12.0))
                            .color(theme::text_dim()),
                    );
                }
                if self.transcript.is_empty() && !self.stt.running {
                    let ai_accent = Color32::from_rgb(168, 132, 255);
                    if self.transcript_error.is_none() {
                        ui.label(
                            RichText::new(i18n::t("watch.transcript.no_transcript"))
                                .font(theme::regular(12.5))
                                .color(theme::text_dim()),
                        );
                        ui.add_space(8.0);
                    } else {
                        ui.add_space(6.0);
                    }
                    Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(168, 132, 255, 14))
                        .stroke(Stroke::new(
                            1.0,
                            Color32::from_rgba_unmultiplied(168, 132, 255, 65),
                        ))
                        .corner_radius(9)
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_width((ui.available_width() - 4.0).max(80.0));
                            ui.label(
                                RichText::new(format!(
                                    "{} {}",
                                    icon::SPARKLES,
                                    i18n::t("watch.transcript.stt_card_title")
                                ))
                                .font(theme::semibold(12.5))
                                .color(theme::text()),
                            );
                            ui.add_space(3.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(i18n::t("watch.transcript.stt_card_desc"))
                                        .font(theme::regular(11.0))
                                        .color(theme::text_dim()),
                                )
                                .wrap(),
                            );
                            ui.add_space(8.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                                for eng in SttEngine::ALL {
                                    let active = self.stt_config.engine == eng;
                                    let btn = egui::Button::new(
                                        RichText::new(eng.short_label())
                                            .font(theme::medium(10.5))
                                            .color(if active {
                                                Color32::from_rgb(18, 14, 28)
                                            } else {
                                                theme::text()
                                            }),
                                    )
                                    .fill(if active { ai_accent } else { theme::chip() })
                                    .corner_radius(6);
                                    if ui.add(btn).clicked() {
                                        self.stt_config.engine = eng;
                                    }
                                }
                            });
                            if self.stt_config.engine == SttEngine::LocalWhisper {
                                ui.add_space(6.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                                    egui::ComboBox::from_id_salt("stt_panel_whisper_model")
                                        .selected_text(self.stt_config.whisper_model.label())
                                        .width(170.0)
                                        .show_ui(ui, |ui| {
                                            for m in WhisperModelPreset::ALL {
                                                ui.selectable_value(
                                                    &mut self.stt_config.whisper_model,
                                                    m,
                                                    m.label(),
                                                );
                                            }
                                        });
                                    for backend in WhisperBackend::ALL {
                                        let active = self.stt_config.whisper_backend == backend;
                                        let short_lbl = match backend {
                                            WhisperBackend::Cpu => "CPU",
                                            WhisperBackend::NvidiaCuda => "CUDA",
                                        };
                                        let btn = egui::Button::new(
                                            RichText::new(short_lbl)
                                                .font(theme::medium(10.5))
                                                .color(if active {
                                                    Color32::from_rgb(18, 14, 28)
                                                } else {
                                                    theme::text()
                                                }),
                                        )
                                        .fill(if active { ai_accent } else { theme::chip() })
                                        .corner_radius(6);
                                        if ui.add(btn).on_hover_text(backend.label()).clicked() {
                                            self.stt_config.whisper_backend = backend;
                                        }
                                    }
                                });
                            }
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                                let cur_lang_lbl = STT_LANGUAGE_CHOICES
                                    .iter()
                                    .find(|(code, _)| {
                                        code.eq_ignore_ascii_case(&self.stt_config.language)
                                    })
                                    .map(|(_, l)| *l)
                                    .unwrap_or(self.stt_config.language.as_str());
                                egui::ComboBox::from_id_salt("stt_panel_lang_pick")
                                    .width(126.0)
                                    .selected_text(cur_lang_lbl)
                                    .show_ui(ui, |ui| {
                                        for (code, lbl) in STT_LANGUAGE_CHOICES {
                                            if ui
                                                .selectable_label(
                                                    self.stt_config.language == code,
                                                    lbl,
                                                )
                                                .clicked()
                                            {
                                                self.stt_config.language = code.to_owned();
                                            }
                                        }
                                    });
                                let start_btn = egui::Button::new(
                                    RichText::new(format!(
                                        "{} {}",
                                        icon::SPARKLES,
                                        i18n::t("watch.transcript.stt_generate_btn")
                                    ))
                                    .font(theme::semibold(11.5))
                                    .color(Color32::from_rgb(18, 14, 28)),
                                )
                                .fill(ai_accent)
                                .corner_radius(7);
                                if ui.add(start_btn).clicked() {
                                    self.start_stt_transcription(false);
                                }
                                if self.stt_config.engine != SttEngine::LocalWhisper {
                                    let cfg_btn = egui::Button::new(
                                        RichText::new(format!(
                                            "{} {}",
                                            icon::SETTINGS,
                                            i18n::t("watch.transcript.api_short")
                                        ))
                                        .font(theme::medium(10.5))
                                        .color(theme::text_dim()),
                                    )
                                    .fill(theme::chip())
                                    .corner_radius(7);
                                    if ui
                                        .add(cfg_btn)
                                        .on_hover_text(i18n::t("watch.transcript.open_ai_settings_tip"))
                                        .clicked()
                                    {
                                        self.settings_tab = SettingsTab::Ai;
                                        self.page = Page::Settings;
                                    }
                                }
                            });
                            if let Some(err) = &self.stt.error {
                                ui.add_space(6.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(err)
                                            .font(theme::regular(10.5))
                                            .color(Color32::from_rgb(255, 128, 128)),
                                    )
                                    .wrap(),
                                );
                            }
                        });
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
                                                        .unwrap_or_else(|| i18n::t("watch.transcript.aicut_title"));
                                                    (
                                                        format!(
                                                            "{} {} · {reason} (-{})",
                                                            icon::SPARKLES,
                                                            i18n::t("watch.transcript.aicut_title"),
                                                            format_duration(seg.duration())
                                                        ),
                                                        Color32::from_rgb(168, 132, 255),
                                                    )
                                                }
                                                AutoCutSource::Silence => {
                                                    let kind_str = match seg.kind {
                                                        AutoCutKind::FadeCut => i18n::t("watch.transcript.fade_cut_word"),
                                                        AutoCutKind::SpeedUp => i18n::t("watch.transcript.speed_up_word"),
                                                    };
                                                    let secs =
                                                        seg.duration().round().max(1.0) as u64;
                                                    (
                                                        format!(
                                                            "{} {}",
                                                            icon::SPARKLES,
                                                            i18n::tf(
                                                                "watch.transcript.pause_badge",
                                                                &[
                                                                    ("secs", &secs.to_string()),
                                                                    ("kind", kind_str),
                                                                ],
                                                            )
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
                                                theme::yt_blue()
                                            } else if is_skipped_tag {
                                                theme::text_faint()
                                            } else {
                                                theme::text_dim()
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
                                                            theme::text_faint()
                                                        } else {
                                                            theme::text()
                                                        }),
                                                )
                                                .wrap(),
                                            );
                                        });
                                    })
                                    .response
                                    .interact(Sense::click());
                                crate::ui::cards::draw_copy_context_menu(&frame_resp, &cue.text);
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
            self.toast(i18n::tf(
                "watch.transcript.export_failed",
                &[("err", &e.to_string())],
            ));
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
            Ok(()) => self.toast(i18n::tf(
                "watch.transcript.exported_toast",
                &[(
                    "file",
                    path.file_name().and_then(|s| s.to_str()).unwrap_or(ext),
                )],
            )),
            Err(e) => self.toast(i18n::tf(
                "watch.transcript.export_failed",
                &[("err", &e.to_string())],
            )),
        }
    }
}
