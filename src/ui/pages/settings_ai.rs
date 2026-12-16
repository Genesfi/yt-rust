use egui::{Color32, Frame, Margin, RichText, Stroke, Vec2};

use crate::ai_cut::{AiCutConfig, AiCutPreset, AiProvider};
use crate::autocut::{AutoCutConfig, AutoCutMode, AutoCutPreset, AutoRunMode};
use crate::backend::Request;
use crate::stt::{STT_LANGUAGE_CHOICES, SttConfig, SttEngine, WhisperBackend, WhisperModelPreset};
use crate::theme::{self, icon};
use crate::ui::YtApp;

use super::settings::{
    settings_divider, settings_group_frame_ex, settings_match, settings_pill_btn,
    settings_row_compact, settings_row_ex, settings_slider_u32_stepped, settings_toggle,
};

impl YtApp {
    pub(super) fn draw_settings_ai_group(
        &mut self,
        ui: &mut egui::Ui,
        group: &str,
        words: &[String],
    ) -> bool {
        let m_provider = settings_match(
            words,
            group,
            "AI Cut provider Gemini OpenAI OpenRouter Groq DeepSeek Ollama API key model base URL",
        );
        let m_preset = settings_match(
            words,
            group,
            "AI Cut preset storytelling donations banter highlights custom prompt",
        );
        let m_silence = settings_match(
            words,
            group,
            "Silence Auto-Cut hybrid fade-cut pause threshold fade duration visual dip non-speech",
        );
        let m_stt = settings_match(
            words,
            group,
            "Speech-to-Text STT audio transcript whisper gemini ffmpeg subtitles captions",
        );
        if !m_provider && !m_preset && !m_silence && !m_stt {
            return false;
        }

        let mut reset_clicked = false;
        let mut silence_changed = false;
        let accent = Color32::from_rgb(168, 132, 255);
        let teal = Color32::from_rgb(56, 208, 176);

        settings_group_frame_ex(
            ui,
            group,
            Some(crate::i18n::t("settings.ai.subtitle")),
            Some(crate::i18n::t("common.reset_defaults")),
            &mut reset_clicked,
            |ui| {
                let mut count = 0usize;
                if m_provider {
                    count += 1;
                    ui.label(
                        RichText::new(crate::i18n::t("settings.ai.provider"))
                            .font(theme::medium(13.5))
                            .color(theme::text()),
                    );
                    ui.add_space(2.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(crate::i18n::t("settings.ai.provider_desc"))
                                .font(theme::regular(12.0))
                                .color(theme::text_dim()),
                        )
                        .wrap(),
                    );
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                        for prov in AiProvider::ALL {
                            let active = self.ai_cut_config.provider == prov;
                            let btn = egui::Button::new(
                                RichText::new(prov.label())
                                    .font(theme::medium(12.0))
                                    .color(if active {
                                        Color32::from_rgb(18, 14, 28)
                                    } else {
                                        theme::text()
                                    }),
                            )
                            .fill(if active { accent } else { theme::chip() })
                            .corner_radius(8);
                            if ui.add(btn).clicked() && !active {
                                self.ai_cut_config.provider = prov;
                                self.ai_fetched_models.clear();
                                self.ai_models_error = None;
                            }
                        }
                    });

                    ui.add_space(10.0);
                    let input_fill = if theme::is_translucent() {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 14)
                    } else {
                        Color32::from_rgb(20, 20, 23)
                    };

                    match self.ai_cut_config.provider {
                        AiProvider::Gemini => {
                            ui.label(
                                RichText::new(crate::i18n::t("settings.ai.gemini_key"))
                                    .font(theme::medium(13.0))
                                    .color(theme::text()),
                            );
                            ui.add_space(2.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(crate::i18n::t("settings.ai.gemini_key_desc"))
                                        .font(theme::regular(11.5))
                                        .color(theme::text_dim()),
                                )
                                .wrap(),
                            );
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                let edit_w = (ui.available_width() - 118.0).max(100.0);
                                Frame::new()
                                    .fill(input_fill)
                                    .stroke(Stroke::new(1.0, theme::card_stroke()))
                                    .corner_radius(10)
                                    .inner_margin(Margin::symmetric(10, 5))
                                    .show(ui, |ui| {
                                        ui.add_sized(
                                            Vec2::new(edit_w, 22.0),
                                            egui::TextEdit::singleline(
                                                &mut self.ai_cut_config.gemini_api_key,
                                            )
                                            .password(!self.ai_api_key_revealed)
                                            .hint_text("AIza...")
                                            .frame(Frame::NONE),
                                        );
                                    });
                                let toggle_lbl = if self.ai_api_key_revealed {
                                    crate::i18n::t("common.hide")
                                } else {
                                    crate::i18n::t("common.show")
                                };
                                if settings_pill_btn(ui, toggle_lbl, None).clicked() {
                                    self.ai_api_key_revealed = !self.ai_api_key_revealed;
                                }
                            });

                            ui.add_space(10.0);
                            ui.label(
                                RichText::new(crate::i18n::t("settings.ai.gemini_model"))
                                    .font(theme::medium(13.0))
                                    .color(theme::text()),
                            );
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                                let model_w = (ui.available_width() - 140.0).clamp(120.0, 220.0);
                                Frame::new()
                                    .fill(input_fill)
                                    .stroke(Stroke::new(1.0, theme::card_stroke()))
                                    .corner_radius(10)
                                    .inner_margin(Margin::symmetric(10, 5))
                                    .show(ui, |ui| {
                                        ui.add_sized(
                                            Vec2::new(model_w, 22.0),
                                            egui::TextEdit::singleline(
                                                &mut self.ai_cut_config.gemini_model,
                                            )
                                            .hint_text("gemini-4-hydrogen")
                                            .frame(Frame::NONE),
                                        );
                                    });
                                if self.ai_models_loading {
                                    ui.spinner();
                                } else if settings_pill_btn(
                                    ui,
                                    crate::i18n::t("settings.ai.fetch_models"),
                                    Some(icon::SEARCH),
                                )
                                .on_hover_text(crate::i18n::t("settings.ai.fetch_models_tip"))
                                .clicked()
                                {
                                    self.ai_models_loading = true;
                                    self.ai_models_error = None;
                                    let _ = self.backend.tx.send(Request::FetchAiModels {
                                        config: self.ai_cut_config.clone(),
                                    });
                                }
                                for preset_model in [
                                    "gemini-4-hydrogen",
                                    "gemini-4-neon",
                                    "gemini-3.5-flash-lite",
                                    "gemini-2.5-flash",
                                ] {
                                    let active =
                                        self.ai_cut_config.gemini_model.trim() == preset_model;
                                    let btn = egui::Button::new(
                                        RichText::new(preset_model)
                                            .font(theme::medium(11.0))
                                            .color(if active {
                                                Color32::from_rgb(18, 14, 28)
                                            } else {
                                                theme::text_dim()
                                            }),
                                    )
                                    .fill(if active { accent } else { theme::chip() })
                                    .corner_radius(8);
                                    if ui.add(btn).clicked() {
                                        self.ai_cut_config.gemini_model = preset_model.to_owned();
                                    }
                                }
                            });
                            if let Some(err) = &self.ai_models_error {
                                ui.add_space(4.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(err)
                                            .font(theme::regular(11.0))
                                            .color(Color32::from_rgb(255, 128, 128)),
                                    )
                                    .wrap(),
                                );
                            }
                            if !self.ai_fetched_models.is_empty() {
                                ui.add_space(6.0);
                                let combo_w = (ui.available_width() - 8.0).clamp(140.0, 320.0);
                                let count_s = self.ai_fetched_models.len().to_string();
                                egui::ComboBox::from_id_salt("ai_gemini_fetched_models")
                                    .width(combo_w)
                                    .selected_text(crate::i18n::tf(
                                        "settings.ai.live_models_selected",
                                        &[
                                            ("count", &count_s),
                                            ("model", self.ai_cut_config.gemini_model.trim()),
                                        ],
                                    ))
                                    .show_ui(ui, |ui| {
                                        for m in &self.ai_fetched_models {
                                            if ui
                                                .selectable_label(
                                                    self.ai_cut_config.gemini_model.trim()
                                                        == m.as_str(),
                                                    m,
                                                )
                                                .clicked()
                                            {
                                                self.ai_cut_config.gemini_model = m.clone();
                                            }
                                        }
                                    });
                            }
                        }
                        AiProvider::OpenAiCompatible => {
                            ui.label(
                                RichText::new(crate::i18n::t("settings.ai.endpoint_presets"))
                                    .font(theme::medium(12.5))
                                    .color(theme::text_dim()),
                            );
                            ui.add_space(5.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                                for (name, url, model) in [
                                    ("OpenAI", "https://api.openai.com/v1", "gpt-4o-mini"),
                                    (
                                        "OpenRouter",
                                        "https://openrouter.ai/api/v1",
                                        "openrouter/free",
                                    ),
                                    (
                                        "Groq",
                                        "https://api.groq.com/openai/v1",
                                        "llama-3.3-70b-versatile",
                                    ),
                                    ("DeepSeek", "https://api.deepseek.com/v1", "deepseek-chat"),
                                    (
                                        crate::i18n::t("settings.ai.ollama_local"),
                                        "http://127.0.0.1:11434/v1",
                                        "qwen2.5:7b",
                                    ),
                                ] {
                                    let btn = egui::Button::new(
                                        RichText::new(name)
                                            .font(theme::medium(11.0))
                                            .color(theme::text()),
                                    )
                                    .fill(theme::chip())
                                    .corner_radius(8);
                                    if ui.add(btn).clicked() {
                                        self.ai_cut_config.openai_base_url = url.to_owned();
                                        self.ai_cut_config.openai_model = model.to_owned();
                                    }
                                }
                            });

                            ui.add_space(10.0);
                            ui.label(
                                RichText::new(crate::i18n::t("settings.ai.base_url"))
                                    .font(theme::medium(13.0))
                                    .color(theme::text()),
                            );
                            ui.add_space(4.0);
                            Frame::new()
                                .fill(input_fill)
                                .stroke(Stroke::new(1.0, theme::card_stroke()))
                                .corner_radius(10)
                                .inner_margin(Margin::symmetric(10, 5))
                                .show(ui, |ui| {
                                    ui.add_sized(
                                        Vec2::new((ui.available_width() - 24.0).max(120.0), 22.0),
                                        egui::TextEdit::singleline(
                                            &mut self.ai_cut_config.openai_base_url,
                                        )
                                        .hint_text("https://api.openai.com/v1")
                                        .frame(Frame::NONE),
                                    );
                                });

                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(crate::i18n::t("settings.ai.openai_key"))
                                    .font(theme::medium(13.0))
                                    .color(theme::text()),
                            );
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                let edit_w = (ui.available_width() - 118.0).max(100.0);
                                Frame::new()
                                    .fill(input_fill)
                                    .stroke(Stroke::new(1.0, theme::card_stroke()))
                                    .corner_radius(10)
                                    .inner_margin(Margin::symmetric(10, 5))
                                    .show(ui, |ui| {
                                        ui.add_sized(
                                            Vec2::new(edit_w, 22.0),
                                            egui::TextEdit::singleline(
                                                &mut self.ai_cut_config.openai_api_key,
                                            )
                                            .password(!self.ai_api_key_revealed)
                                            .hint_text("sk-...")
                                            .frame(Frame::NONE),
                                        );
                                    });
                                let toggle_lbl = if self.ai_api_key_revealed {
                                    crate::i18n::t("common.hide")
                                } else {
                                    crate::i18n::t("common.show")
                                };
                                if settings_pill_btn(ui, toggle_lbl, None).clicked() {
                                    self.ai_api_key_revealed = !self.ai_api_key_revealed;
                                }
                            });

                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(crate::i18n::t("settings.ai.model"))
                                    .font(theme::medium(13.0))
                                    .color(theme::text()),
                            );
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(8.0, 5.0);
                                let edit_w = (ui.available_width() - 155.0).clamp(110.0, 260.0);
                                Frame::new()
                                    .fill(input_fill)
                                    .stroke(Stroke::new(1.0, theme::card_stroke()))
                                    .corner_radius(10)
                                    .inner_margin(Margin::symmetric(10, 5))
                                    .show(ui, |ui| {
                                        ui.add_sized(
                                            Vec2::new(edit_w, 22.0),
                                            egui::TextEdit::singleline(
                                                &mut self.ai_cut_config.openai_model,
                                            )
                                            .hint_text("gpt-4o-mini")
                                            .frame(Frame::NONE),
                                        );
                                    });
                                if self.ai_models_loading {
                                    ui.spinner();
                                } else if settings_pill_btn(
                                    ui,
                                    crate::i18n::t("settings.ai.fetch_models"),
                                    Some(icon::SEARCH),
                                )
                                .on_hover_text(crate::i18n::t("settings.ai.fetch_models_endpoint_tip"))
                                .clicked()
                                {
                                    self.ai_models_loading = true;
                                    self.ai_models_error = None;
                                    let _ = self.backend.tx.send(Request::FetchAiModels {
                                        config: self.ai_cut_config.clone(),
                                    });
                                }
                            });
                            if let Some(err) = &self.ai_models_error {
                                ui.add_space(4.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(err)
                                            .font(theme::regular(11.0))
                                            .color(Color32::from_rgb(255, 128, 128)),
                                    )
                                    .wrap(),
                                );
                            }
                            if !self.ai_fetched_models.is_empty() {
                                ui.add_space(6.0);
                                let combo_w = (ui.available_width() - 8.0).clamp(140.0, 320.0);
                                let count_s = self.ai_fetched_models.len().to_string();
                                egui::ComboBox::from_id_salt("ai_openai_fetched_models")
                                    .width(combo_w)
                                    .selected_text(crate::i18n::tf(
                                        "settings.ai.live_models_selected",
                                        &[
                                            ("count", &count_s),
                                            ("model", self.ai_cut_config.openai_model.trim()),
                                        ],
                                    ))
                                    .show_ui(ui, |ui| {
                                        for m in &self.ai_fetched_models {
                                            if ui
                                                .selectable_label(
                                                    self.ai_cut_config.openai_model.trim()
                                                        == m.as_str(),
                                                    m,
                                                )
                                                .clicked()
                                            {
                                                self.ai_cut_config.openai_model = m.clone();
                                            }
                                        }
                                    });
                            }
                        }
                    }
                    ui.add_space(10.0);
                    settings_row_compact(
                        ui,
                        crate::i18n::t("settings.ai.auto_rotate"),
                        Some(crate::i18n::t("settings.ai.auto_rotate_desc")),
                        |ui| {
                            settings_toggle(
                                ui,
                                &mut self.ai_cut_config.auto_rotate_models,
                                "ai_auto_rotate_models",
                            );
                        },
                    );
                    ui.add_space(8.0);
                    settings_row_compact(
                        ui,
                        crate::i18n::t("settings.ai.fallback_provider"),
                        Some(crate::i18n::t("settings.ai.fallback_provider_desc")),
                        |ui| {
                            settings_toggle(
                                ui,
                                &mut self.ai_cut_config.fallback_secondary_provider,
                                "ai_fallback_secondary_provider",
                            );
                        },
                    );
                    if self.ai_cut_config.auto_rotate_models {
                        ui.add_space(8.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(crate::i18n::t("settings.ai.custom_fallback_models"))
                                    .font(theme::medium(12.5))
                                    .color(theme::text_dim()),
                            )
                            .wrap(),
                        );
                        ui.add_space(4.0);
                        Frame::new()
                            .fill(input_fill)
                            .stroke(Stroke::new(1.0, theme::card_stroke()))
                            .corner_radius(10)
                            .inner_margin(Margin::symmetric(10, 5))
                            .show(ui, |ui| {
                                ui.add_sized(
                                    Vec2::new((ui.available_width() - 24.0).max(120.0), 22.0),
                                    egui::TextEdit::singleline(
                                        &mut self.ai_cut_config.fallback_models,
                                    )
                                    .hint_text(crate::i18n::t("settings.ai.custom_fallback_hint"))
                                    .frame(Frame::NONE),
                                );
                            });
                    }
                }

                if m_preset {
                    if count > 0 {
                        settings_divider(ui);
                    }
                    count += 1;
                    ui.label(
                        RichText::new(crate::i18n::t("settings.ai.default_preset"))
                            .font(theme::medium(13.5))
                            .color(theme::text()),
                    );
                    ui.add_space(2.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(crate::i18n::t("settings.ai.default_preset_desc"))
                                .font(theme::regular(12.0))
                                .color(theme::text_dim()),
                        )
                        .wrap(),
                    );
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                        for preset in AiCutPreset::ALL {
                            let active = self.ai_cut_config.preset == preset;
                            let btn = egui::Button::new(
                                RichText::new(preset.short_label())
                                    .font(theme::medium(11.5))
                                    .color(if active {
                                        Color32::from_rgb(18, 14, 28)
                                    } else {
                                        theme::text()
                                    }),
                            )
                            .fill(if active { accent } else { theme::chip() })
                            .corner_radius(8);
                            if ui.add(btn).clicked() {
                                self.ai_cut_config.preset = preset;
                            }
                        }
                    });
                    if self.ai_cut_config.preset == AiCutPreset::Custom {
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(crate::i18n::t("settings.ai.custom_instruction"))
                                .font(theme::medium(12.5))
                                .color(theme::text_dim()),
                        );
                        ui.add_space(4.0);
                        ui.add(
                            egui::TextEdit::multiline(&mut self.ai_cut_config.custom_prompt)
                                .desired_rows(2)
                                .desired_width(f32::INFINITY)
                                .hint_text(crate::i18n::t("settings.ai.custom_instruction_hint")),
                        );
                    }
                }

                if m_silence {
                    if count > 0 {
                        settings_divider(ui);
                    }
                    ui.label(
                        RichText::new(crate::i18n::t("settings.ai.autorun_mode"))
                            .font(theme::medium(13.5))
                            .color(theme::text()),
                    );
                    ui.add_space(2.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(crate::i18n::t("settings.ai.autorun_mode_desc"))
                                .font(theme::regular(12.0))
                                .color(theme::text_dim()),
                        )
                        .wrap(),
                    );
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                        for mode in AutoRunMode::ALL {
                            let active = self.autocut_config.auto_run == mode;
                            let btn = egui::Button::new(
                                RichText::new(mode.label())
                                    .font(theme::medium(11.5))
                                    .color(if active {
                                        Color32::from_rgb(14, 20, 18)
                                    } else {
                                        theme::text()
                                    }),
                            )
                            .fill(if active { teal } else { theme::chip() })
                            .corner_radius(8);
                            if ui.add(btn).clicked() {
                                self.autocut_config.auto_run = mode;
                                if mode != AutoRunMode::Off {
                                    self.autocut.auto_ran_for_video = false;
                                    self.maybe_auto_run_autocut();
                                }
                            }
                        }
                    });
                    settings_divider(ui);
                    ui.label(
                        RichText::new(crate::i18n::t("settings.ai.silence_mode"))
                            .font(theme::medium(13.5))
                            .color(theme::text()),
                    );
                    ui.add_space(2.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(crate::i18n::t("settings.ai.silence_mode_desc"))
                                .font(theme::regular(12.0))
                                .color(theme::text_dim()),
                        )
                        .wrap(),
                    );
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                        for mode in AutoCutMode::ALL {
                            let active = self.autocut_config.mode == mode;
                            let btn = egui::Button::new(
                                RichText::new(mode.label())
                                    .font(theme::medium(11.5))
                                    .color(if active {
                                        Color32::from_rgb(14, 20, 18)
                                    } else {
                                        theme::text()
                                    }),
                            )
                            .fill(if active { teal } else { theme::chip() })
                            .corner_radius(8);
                            if ui.add(btn).on_hover_text(mode.description()).clicked() {
                                self.autocut_config.mode = mode;
                                silence_changed = true;
                            }
                        }
                    });
                    settings_divider(ui);
                    ui.label(
                        RichText::new(crate::i18n::t("settings.ai.min_pause"))
                            .font(theme::medium(13.5))
                            .color(theme::text()),
                    );
                    ui.add_space(2.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(crate::i18n::t("settings.ai.min_pause_desc"))
                                .font(theme::regular(12.0))
                                .color(theme::text_dim()),
                        )
                        .wrap(),
                    );
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                        for preset in AutoCutPreset::ALL {
                            let active = self.autocut_config.preset == preset;
                            let btn = egui::Button::new(
                                RichText::new(preset.label())
                                    .font(theme::medium(11.5))
                                    .color(if active {
                                        Color32::from_rgb(14, 20, 18)
                                    } else {
                                        theme::text()
                                    }),
                            )
                            .fill(if active { teal } else { theme::chip() })
                            .corner_radius(8);
                            if ui.add(btn).clicked() {
                                self.autocut_config.preset = preset;
                                silence_changed = true;
                            }
                        }
                    });
                    settings_divider(ui);
                    settings_row_ex(
                        ui,
                        crate::i18n::t("settings.ai.fade_duration"),
                        Some(crate::i18n::t("settings.ai.fade_duration_desc")),
                        440.0,
                        224.0,
                        |ui| {
                            settings_slider_u32_stepped(
                                ui,
                                "autocut_fade_ms",
                                &mut self.autocut_config.fade_ms,
                                80..=360,
                                148.0,
                                crate::i18n::t("settings.ai.fade_ms_suffix"),
                                20,
                            );
                        },
                    );
                    settings_divider(ui);
                    settings_row_compact(
                        ui,
                        crate::i18n::t("settings.ai.visual_fade"),
                        Some(crate::i18n::t("settings.ai.visual_fade_desc")),
                        |ui| {
                            settings_toggle(
                                ui,
                                &mut self.autocut_config.visual_fade,
                                "autocut_visual_fade",
                            );
                        },
                    );
                }
                if m_stt {
                    if count > 0 {
                        settings_divider(ui);
                    }
                    ui.label(
                        RichText::new(crate::i18n::t("settings.ai.stt_title"))
                            .font(theme::medium(13.5))
                            .color(theme::text()),
                    );
                    ui.add_space(2.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(crate::i18n::t("settings.ai.stt_desc"))
                                .font(theme::regular(12.0))
                                .color(theme::text_dim()),
                        )
                        .wrap(),
                    );
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                        for eng in SttEngine::ALL {
                            let active = self.stt_config.engine == eng;
                            let btn = egui::Button::new(
                                RichText::new(eng.label())
                                    .font(theme::medium(12.0))
                                    .color(if active {
                                        Color32::from_rgb(18, 14, 28)
                                    } else {
                                        theme::text()
                                    }),
                            )
                            .fill(if active { accent } else { theme::chip() })
                            .corner_radius(8);
                            if ui.add(btn).clicked() {
                                self.stt_config.engine = eng;
                            }
                        }
                    });
                    ui.add_space(8.0);
                    settings_row_compact(
                        ui,
                        crate::i18n::t("settings.ai.stt_language"),
                        Some(crate::i18n::t("settings.ai.stt_language_desc")),
                        |ui| {
                            let cur_lbl = STT_LANGUAGE_CHOICES
                                .iter()
                                .find(|(code, _)| {
                                    code.eq_ignore_ascii_case(&self.stt_config.language)
                                })
                                .map(|(_, l)| *l)
                                .unwrap_or(self.stt_config.language.as_str());
                            egui::ComboBox::from_id_salt("settings_stt_lang")
                                .width(170.0)
                                .selected_text(cur_lbl)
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
                        },
                    );
                    if self.stt_config.engine == SttEngine::OpenAiWhisper {
                        ui.add_space(6.0);
                        settings_row_compact(
                            ui,
                            crate::i18n::t("settings.ai.stt_openai_model"),
                            Some(crate::i18n::t("settings.ai.stt_openai_model_desc")),
                            |ui| {
                                Frame::new()
                                    .fill(if theme::is_translucent() {
                                        Color32::from_rgba_unmultiplied(255, 255, 255, 14)
                                    } else {
                                        Color32::from_rgb(20, 20, 23)
                                    })
                                    .stroke(Stroke::new(1.0, theme::border()))
                                    .corner_radius(8)
                                    .inner_margin(Margin::symmetric(8, 5))
                                    .show(ui, |ui| {
                                        ui.add(
                                            egui::TextEdit::singleline(
                                                &mut self.stt_config.openai_stt_model,
                                            )
                                            .desired_width(170.0)
                                            .hint_text("whisper-1 / whisper-large-v3-turbo"),
                                        );
                                    });
                            },
                        );
                    }
                    if self.stt_config.engine == SttEngine::LocalWhisper {
                        ui.add_space(6.0);
                        settings_row_compact(
                            ui,
                            crate::i18n::t("settings.ai.stt_whisper_backend"),
                            Some(crate::i18n::t("settings.ai.stt_whisper_backend_desc")),
                            |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    for bk in WhisperBackend::ALL {
                                        let active = self.stt_config.whisper_backend == bk;
                                        let btn = egui::Button::new(
                                            RichText::new(bk.label())
                                                .font(theme::medium(11.5))
                                                .color(if active {
                                                    Color32::from_rgb(18, 14, 28)
                                                } else {
                                                    theme::text()
                                                }),
                                        )
                                        .fill(if active { accent } else { theme::chip() })
                                        .corner_radius(7);
                                        if ui.add(btn).clicked() {
                                            self.stt_config.whisper_backend = bk;
                                        }
                                    }
                                });
                            },
                        );
                        ui.add_space(6.0);
                        settings_row_compact(
                            ui,
                            crate::i18n::t("settings.ai.stt_whisper_model"),
                            Some(crate::i18n::t("settings.ai.stt_whisper_model_desc")),
                            |ui| {
                                egui::ComboBox::from_id_salt("settings_stt_whisper_model")
                                    .width(195.0)
                                    .selected_text(self.stt_config.whisper_model.label())
                                    .show_ui(ui, |ui| {
                                        for m in WhisperModelPreset::ALL {
                                            if ui
                                                .selectable_label(
                                                    self.stt_config.whisper_model == m,
                                                    m.label(),
                                                )
                                                .clicked()
                                            {
                                                self.stt_config.whisper_model = m;
                                            }
                                        }
                                    });
                            },
                        );
                        ui.add_space(6.0);
                        let ffmpeg_ok =
                            crate::stt::find_ffmpeg(&self.backend.data_dir).is_some();
                        let whisper_ok = crate::stt::find_whisper_cli(
                            &self.backend.data_dir,
                            self.stt_config.whisper_backend,
                        )
                        .is_some();
                        let model_ok = crate::stt::is_whisper_model_installed(
                            &self.backend.data_dir,
                            self.stt_config.whisper_model,
                        );
                        let all_ready = ffmpeg_ok && whisper_ok && model_ok;
                        let status_desc = self.stt_tools_status.clone().unwrap_or_else(|| {
                            format!(
                                "ffmpeg: {} · whisper-cli: {} · model: {}",
                                if ffmpeg_ok { "OK" } else { "-" },
                                if whisper_ok { "OK" } else { "-" },
                                if model_ok { "OK" } else { "-" },
                            )
                        });
                        settings_row_compact(
                            ui,
                            crate::i18n::t("settings.ai.stt_local_assets"),
                            Some(&status_desc),
                            |ui| {
                                if self.stt_tools_downloading {
                                    ui.horizontal(|ui| {
                                        ui.spinner();
                                        ui.label(
                                            RichText::new(crate::i18n::t(
                                                "settings.engine.updating",
                                            ))
                                            .font(theme::regular(11.5))
                                            .color(theme::text_dim()),
                                        );
                                    });
                                } else if all_ready {
                                    ui.label(
                                        RichText::new(crate::i18n::t("settings.engine.ready"))
                                            .font(theme::semibold(11.5))
                                            .color(teal),
                                    );
                                } else if settings_pill_btn(
                                    ui,
                                    crate::i18n::t("settings.ai.stt_download_local"),
                                    Some(icon::DOWNLOAD),
                                )
                                .clicked()
                                {
                                    self.stt_tools_downloading = true;
                                    self.stt_tools_error = None;
                                    self.stt_tools_status = Some(
                                        crate::i18n::t("settings.engine.updating").to_owned(),
                                    );
                                    let _ = self.backend.tx.send(Request::DownloadSttTools {
                                        backend: self.stt_config.whisper_backend,
                                        model: self.stt_config.whisper_model,
                                    });
                                }
                            },
                        );
                        if let Some(err) = &self.stt_tools_error {
                            ui.label(
                                RichText::new(err)
                                    .font(theme::regular(11.0))
                                    .color(Color32::from_rgb(255, 128, 128)),
                            );
                        }
                    }
                    ui.add_space(6.0);
                    settings_row_compact(
                        ui,
                        crate::i18n::t("settings.ai.stt_auto_cc"),
                        Some(crate::i18n::t("settings.ai.stt_auto_cc_desc")),
                        |ui| {
                            settings_toggle(
                                ui,
                                &mut self.stt_config.auto_inject_cc,
                                "stt_auto_inject_cc",
                            );
                        },
                    );
                }
            },
        );

        if reset_clicked {
            let keep_gemini_key = self.ai_cut_config.gemini_api_key.clone();
            let keep_openai_key = self.ai_cut_config.openai_api_key.clone();
            self.ai_cut_config = AiCutConfig {
                gemini_api_key: keep_gemini_key,
                openai_api_key: keep_openai_key,
                ..AiCutConfig::default()
            };
            self.autocut_config = AutoCutConfig::default();
            self.stt_config = SttConfig::default();
            silence_changed = true;
            self.toast(crate::i18n::t("settings.ai.reset_toast"));
        }
        if silence_changed && !self.transcript.is_empty() {
            if self.autocut.is_transitioning() {
                self.cancel_autocut_transition(true);
            }
            self.rebuild_autocut();
        }
        true
    }

}
