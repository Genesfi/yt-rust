use egui::{Color32, Frame, Margin, RichText, Stroke, Vec2};

use crate::ai_cut::{AiCutConfig, AiCutPreset, AiProvider};
use crate::autocut::{AutoCutConfig, AutoCutMode, AutoCutPreset, AutoRunMode};
use crate::backend::Request;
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
        if !m_provider && !m_preset && !m_silence {
            return false;
        }

        let mut reset_clicked = false;
        let mut silence_changed = false;
        let accent = Color32::from_rgb(168, 132, 255);
        let teal = Color32::from_rgb(56, 208, 176);

        settings_group_frame_ex(
            ui,
            group,
            Some("Configure AI transcript cutting (storytelling mode) and silence Auto-Cut."),
            Some("Reset defaults"),
            &mut reset_clicked,
            |ui| {
                let mut count = 0usize;
                if m_provider {
                    count += 1;
                    ui.label(
                        RichText::new("AI Provider")
                            .font(theme::medium(13.5))
                            .color(theme::text()),
                    );
                    ui.add_space(2.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "API keys are stored locally only and sent directly to your chosen provider.",
                            )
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
                                RichText::new("Google Gemini API Key")
                                    .font(theme::medium(13.0))
                                    .color(theme::text()),
                            );
                            ui.add_space(2.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(
                                        "Get a free or paid key from Google AI Studio. Gemini's 1M context handles 2-3 hour VODs in a single pass.",
                                    )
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
                                    "Hide"
                                } else {
                                    "Show"
                                };
                                if settings_pill_btn(ui, toggle_lbl, None).clicked() {
                                    self.ai_api_key_revealed = !self.ai_api_key_revealed;
                                }
                            });

                            ui.add_space(10.0);
                            ui.label(
                                RichText::new("Gemini Model")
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
                                } else if settings_pill_btn(ui, "Fetch models", Some(icon::SEARCH))
                                    .on_hover_text("Query live models available to your API key")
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
                                egui::ComboBox::from_id_salt("ai_gemini_fetched_models")
                                    .width(combo_w)
                                    .selected_text(format!(
                                        "Live models ({}) — {}",
                                        self.ai_fetched_models.len(),
                                        self.ai_cut_config.gemini_model.trim()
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
                                RichText::new("Quick Endpoint Presets")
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
                                    ("Ollama (Local)", "http://127.0.0.1:11434/v1", "qwen2.5:7b"),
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
                                RichText::new("Base URL")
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
                                RichText::new("API Key (optional for local Ollama / LM Studio)")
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
                                    "Hide"
                                } else {
                                    "Show"
                                };
                                if settings_pill_btn(ui, toggle_lbl, None).clicked() {
                                    self.ai_api_key_revealed = !self.ai_api_key_revealed;
                                }
                            });

                            ui.add_space(8.0);
                            ui.label(
                                RichText::new("Model")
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
                                } else if settings_pill_btn(ui, "Fetch models", Some(icon::SEARCH))
                                    .on_hover_text("Query live models from this endpoint")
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
                                egui::ComboBox::from_id_salt("ai_openai_fetched_models")
                                    .width(combo_w)
                                    .selected_text(format!(
                                        "Live models ({}) — {}",
                                        self.ai_fetched_models.len(),
                                        self.ai_cut_config.openai_model.trim()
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
                        "Auto-rotate models on high demand",
                        Some("Automatically fall back to another model if the primary hits 503 high demand or 429 rate limits."),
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
                        "Fallback to secondary provider",
                        Some("If the primary provider fails completely, automatically try the other configured provider (Gemini <-> OpenAI-Compatible)."),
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
                                RichText::new("Custom fallback models (optional, comma-separated)")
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
                                    .hint_text(
                                        "Leave empty for built-in fallbacks (gemini-3.5-flash-lite, gemini-3.8-flash, ...)",
                                    )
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
                        RichText::new("Default AI Cut Preset")
                            .font(theme::medium(13.5))
                            .color(theme::text()),
                    );
                    ui.add_space(2.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "Choose what the AI should keep or cut when analyzing a VOD transcript.",
                            )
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
                            RichText::new("Custom AI Cut Instruction")
                                .font(theme::medium(12.5))
                                .color(theme::text_dim()),
                        );
                        ui.add_space(4.0);
                        ui.add(
                            egui::TextEdit::multiline(&mut self.ai_cut_config.custom_prompt)
                                .desired_rows(2)
                                .desired_width(f32::INFINITY)
                                .hint_text("Describe what to keep and what to cut out..."),
                        );
                    }
                }

                if m_silence {
                    if count > 0 {
                        settings_divider(ui);
                    }
                    ui.label(
                        RichText::new("Automatic Run Mode")
                            .font(theme::medium(13.5))
                            .color(theme::text()),
                    );
                    ui.add_space(2.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "Automatically fetch transcript and run Silence + AI Cut (if configured) on VODs.",
                            )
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
                        RichText::new("Silence Auto-Cut Mode")
                            .font(theme::medium(13.5))
                            .color(theme::text()),
                    );
                    ui.add_space(2.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "Hybrid speeds through short pauses and fade-cuts long silences.",
                            )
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
                        RichText::new("Minimum Pause Threshold")
                            .font(theme::medium(13.5))
                            .color(theme::text()),
                    );
                    ui.add_space(2.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "How long a silence gap must last before Auto-Cut acts on it.",
                            )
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
                        "Fade Transition Duration",
                        Some("Audio & visual fade-out / fade-in ramp length in milliseconds."),
                        440.0,
                        224.0,
                        |ui| {
                            settings_slider_u32_stepped(
                                ui,
                                "autocut_fade_ms",
                                &mut self.autocut_config.fade_ms,
                                80..=360,
                                148.0,
                                " ms",
                                20,
                            );
                        },
                    );
                    settings_divider(ui);
                    settings_row_compact(
                        ui,
                        "Soft visual fade dip",
                        Some("Briefly dim the video frame during fade-cuts to mask keyframe seeks."),
                        |ui| {
                            settings_toggle(
                                ui,
                                &mut self.autocut_config.visual_fade,
                                "autocut_visual_fade",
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
            silence_changed = true;
            self.toast("AI & Auto-Cut settings reset (API keys preserved)");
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
