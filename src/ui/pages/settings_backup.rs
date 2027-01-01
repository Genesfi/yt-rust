use std::collections::HashSet;
use std::path::Path;

use egui::{Color32, Frame, Margin, RichText, Stroke, Vec2};

use crate::backend::Request;
use crate::backup::{
    BACKUP_FORMAT_ID, BACKUP_FORMAT_VERSION, BackupSettings, BackupSubscription, ExportFormat,
    YtRustBackup, export_newpipe_json, export_opml, parse_import_file, pick_export_file_async,
    pick_import_file_async, unix_now_secs,
};
use crate::model::{
    ChannelGroup, ChannelGroupMember, ShortsFeedMode, new_channel_group_id,
    normalize_channel_groups, sanitize_channel_group_name,
};
use crate::theme::{self, icon};
use crate::ui::YtApp;

use super::settings::{
    settings_divider, settings_dropdown, settings_group_frame, settings_match, settings_pill_btn,
    settings_row, settings_toggle,
};

impl YtApp {
    pub(super) fn draw_settings_data_group(
        &mut self,
        ui: &mut egui::Ui,
        group: &str,
        words: &[String],
    ) -> bool {
        self.poll_backup_dialogs(ui.ctx());

        let m_export = settings_match(
            words,
            group,
            "export backup json opml newpipe settings subscriptions folders watch later history",
        );
        let m_import = settings_match(
            words,
            group,
            "import restore backup json opml youtube takeout freetube newpipe csv db",
        );
        if !m_export && !m_import {
            return false;
        }

        let subs_list = self.collect_export_subscriptions();
        let subs_count = subs_list.len();
        let groups_count = self.channel_groups.len();
        let wl_count = self.saved.len();
        let hist_count = self.history.len();

        settings_group_frame(
            ui,
            group,
            Some(crate::i18n::t("settings.data.subtitle")),
            |ui| {
                let mut count = 0usize;

                if m_export {
                    count += 1;
                    settings_row(
                        ui,
                        crate::i18n::t("settings.data.export_format"),
                        Some(crate::i18n::t("settings.data.export_format_desc")),
                        |ui| {
                            settings_dropdown(
                                ui,
                                "backup_export_format",
                                280.0,
                                &mut self.export_format,
                                &ExportFormat::ALL,
                                ExportFormat::label,
                            );
                        },
                    );

                    if self.export_format == ExportFormat::YtRustJson {
                        ui.add_space(6.0);
                        settings_row(
                            ui,
                            crate::i18n::t("settings.data.include_settings"),
                            Some(crate::i18n::t("settings.data.include_settings_desc")),
                            |ui| {
                                settings_toggle(ui, &mut self.export_selection.settings, "backup_inc_settings");
                            },
                        );
                        settings_divider(ui);
                        settings_row(
                            ui,
                            crate::i18n::t("settings.data.include_subs"),
                            Some(crate::i18n::t("settings.data.include_subs_desc")),
                            |ui| {
                                settings_toggle(ui, &mut self.export_selection.subscriptions, "backup_inc_subs");
                            },
                        );
                        if self.export_selection.subscriptions {
                            self.export_selection.channel_groups = true;
                        } else {
                            settings_divider(ui);
                            settings_row(
                                ui,
                                crate::i18n::t("settings.data.include_folders_only"),
                                Some(crate::i18n::t("settings.data.include_folders_only_desc")),
                                |ui| {
                                    settings_toggle(ui, &mut self.export_selection.channel_groups, "backup_inc_groups");
                                },
                            );
                        }
                        settings_divider(ui);
                        settings_row(
                            ui,
                            crate::i18n::t("settings.data.include_wl"),
                            Some(crate::i18n::t("settings.data.include_wl_desc")),
                            |ui| {
                                settings_toggle(ui, &mut self.export_selection.watch_later, "backup_inc_wl");
                            },
                        );
                        settings_divider(ui);
                        settings_row(
                            ui,
                            crate::i18n::t("settings.data.include_history"),
                            Some(crate::i18n::t("settings.data.include_history_desc")),
                            |ui| {
                                settings_toggle(ui, &mut self.export_selection.history, "backup_inc_hist");
                            },
                        );
                        self.export_selection.search_history = self.export_selection.history;
                    }

                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                        let subs_s = subs_count.to_string();
                        let groups_s = groups_count.to_string();
                        let wl_s = wl_count.to_string();
                        let hist_s = hist_count.to_string();
                        ui.label(
                            RichText::new(crate::i18n::tf(
                                "settings.data.ready_summary",
                                &[
                                    ("subs", &subs_s),
                                    ("groups", &groups_s),
                                    ("wl", &wl_s),
                                    ("hist", &hist_s),
                                ],
                            ))
                            .font(theme::regular(11.5))
                            .color(theme::text_dim()),
                        );
                    });
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                        let picking = self.export_dialog_rx.is_some();
                        if settings_pill_btn(
                            ui,
                            if picking {
                                crate::i18n::t("settings.data.choosing_file")
                            } else {
                                crate::i18n::t("settings.data.export_btn")
                            },
                            Some(icon::DOWNLOAD),
                        )
                        .clicked()
                            && !picking
                        {
                            self.export_dialog_rx = Some(pick_export_file_async(
                                self.export_format.default_filename().to_owned(),
                                self.export_format.extension(),
                            ));
                        }
                        if settings_pill_btn(
                            ui,
                            crate::i18n::t("settings.data.quick_save"),
                            Some(icon::FOLDER_OPEN),
                        )
                        .clicked()
                        {
                            let dir = self.effective_download_dir();
                            let _ = std::fs::create_dir_all(&dir);
                            let dest = dir.join(self.export_format.default_filename());
                            self.write_export_to_path(&dest);
                        }
                    });
                }

                if m_import {
                    if count > 0 {
                        settings_divider(ui);
                    }
                    ui.label(
                        RichText::new(crate::i18n::t("settings.data.import_title"))
                            .font(theme::medium(13.5))
                            .color(theme::text()),
                    );
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(crate::i18n::t("settings.data.import_desc"))
                            .font(theme::regular(12.0))
                            .color(theme::text_dim()),
                    );
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                        let picking = self.import_dialog_rx.is_some();
                        if settings_pill_btn(
                            ui,
                            if picking {
                                crate::i18n::t("settings.data.choosing_file")
                            } else {
                                crate::i18n::t("settings.data.choose_import")
                            },
                            Some(icon::FOLDER_OPEN),
                        )
                        .clicked()
                            && !picking
                        {
                            self.import_dialog_rx = Some(pick_import_file_async());
                        }
                        if self.import_preview.is_some()
                            && settings_pill_btn(
                                ui,
                                crate::i18n::t("settings.data.clear_preview"),
                                Some(icon::X),
                            )
                            .clicked()
                        {
                            self.import_preview = None;
                        }
                    });

                    if let Some((done, total, subscribed, failed)) = self.batch_subscribe_progress {
                        ui.add_space(8.0);
                        let d = done.to_string();
                        let t = total.to_string();
                        let o = subscribed.to_string();
                        let f = failed.to_string();
                        ui.label(
                            RichText::new(crate::i18n::tf(
                                "settings.data.subscribing_progress",
                                &[("done", &d), ("total", &t), ("ok", &o), ("failed", &f)],
                            ))
                            .font(theme::medium(12.0))
                            .color(theme::yt_blue()),
                        );
                    }

                    if let Some(preview) = self.import_preview.clone() {
                        ui.add_space(10.0);
                        self.draw_import_preview_card(ui, &preview);
                    }
                }
            },
        );
        true
    }

    fn draw_import_preview_card(&mut self, ui: &mut egui::Ui, preview: &crate::backup::ImportPreview) {
        let card_bg = if theme::is_translucent() {
            Color32::from_rgba_unmultiplied(255, 255, 255, 10)
        } else {
            Color32::from_rgb(24, 24, 28)
        };
        Frame::new()
            .fill(card_bg)
            .stroke(Stroke::new(1.0, theme::card_stroke()))
            .corner_radius(12)
            .inner_margin(Margin::symmetric(14, 12))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(&preview.file_name)
                            .font(theme::semibold(13.5))
                            .color(theme::text()),
                    );
                    ui.label(
                        RichText::new(format!("· {}", preview.source_format.label()))
                            .font(theme::medium(12.0))
                            .color(theme::yt_blue()),
                    );
                });
                ui.add_space(6.0);

                let mut parts = Vec::new();
                if preview.settings.is_some() {
                    parts.push(crate::i18n::t("settings.title").to_owned());
                }
                if !preview.subscriptions.is_empty() {
                    let c = preview.subscriptions.len().to_string();
                    parts.push(crate::i18n::tf("settings.data.count_subs", &[("count", &c)]));
                }
                if !preview.channel_groups.is_empty() {
                    let c = preview.channel_groups.len().to_string();
                    parts.push(crate::i18n::tf("settings.data.count_folders", &[("count", &c)]));
                }
                if !preview.watch_later.is_empty() {
                    let c = preview.watch_later.len().to_string();
                    parts.push(crate::i18n::tf("settings.data.count_wl", &[("count", &c)]));
                }
                if !preview.history.is_empty() {
                    let c = preview.history.len().to_string();
                    parts.push(crate::i18n::tf("settings.data.count_hist", &[("count", &c)]));
                }
                if !preview.resume_positions.is_empty() {
                    let c = preview.resume_positions.len().to_string();
                    parts.push(crate::i18n::tf("settings.data.count_resume", &[("count", &c)]));
                }
                if !preview.search_history.is_empty() {
                    let c = preview.search_history.len().to_string();
                    parts.push(crate::i18n::tf("settings.data.count_search", &[("count", &c)]));
                }
                let summary = if parts.is_empty() {
                    crate::i18n::t("settings.data.none_detected").to_owned()
                } else {
                    let joined = parts.join(" · ");
                    crate::i18n::tf("settings.data.detected_summary", &[("parts", &joined)])
                };
                ui.label(
                    RichText::new(summary)
                        .font(theme::regular(12.0))
                        .color(theme::text_dim()),
                );

                for warn in &preview.warnings {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(warn)
                            .font(theme::regular(11.5))
                            .color(Color32::from_rgb(250, 204, 21)),
                    );
                }

                let has_local_data = preview.settings.is_some()
                    || !preview.channel_groups.is_empty()
                    || !preview.watch_later.is_empty()
                    || !preview.history.is_empty()
                    || !preview.resume_positions.is_empty()
                    || !preview.search_history.is_empty();

                if has_local_data {
                    ui.add_space(8.0);
                    settings_row(
                        ui,
                        crate::i18n::t("settings.data.replace_existing"),
                        Some(crate::i18n::t("settings.data.replace_existing_desc")),
                        |ui| {
                            settings_toggle(ui, &mut self.import_replace_existing, "backup_import_replace");
                        },
                    );
                    ui.add_space(6.0);
                    if settings_pill_btn(
                        ui,
                        crate::i18n::t("settings.data.apply_imported"),
                        Some(icon::CHECK),
                    )
                    .clicked()
                    {
                        self.apply_local_import_preview(preview);
                    }
                }

                if !preview.subscriptions.is_empty() {
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.label(
                            RichText::new(crate::i18n::t("settings.data.folder_name"))
                                .font(theme::regular(12.0))
                                .color(theme::text_dim()),
                        );
                        Frame::new()
                            .fill(Color32::from_rgb(18, 18, 21))
                            .stroke(Stroke::new(1.0, theme::card_stroke()))
                            .corner_radius(8)
                            .inner_margin(Margin::symmetric(8, 4))
                            .show(ui, |ui| {
                                ui.add_sized(
                                    Vec2::new(150.0, 20.0),
                                    egui::TextEdit::singleline(&mut self.import_folder_name)
                                        .frame(Frame::NONE)
                                        .font(theme::regular(12.0)),
                                );
                            });
                    });
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                        if settings_pill_btn(
                            ui,
                            crate::i18n::t("settings.data.import_to_folder"),
                            Some(icon::LIST_PLUS),
                        )
                        .clicked()
                        {
                            self.import_subscriptions_to_folder(&preview.subscriptions);
                        }
                        if self.signed_in && self.batch_subscribe_progress.is_none() {
                            if settings_pill_btn(
                                ui,
                                crate::i18n::t("settings.data.subscribe_yt"),
                                Some(icon::CHECK),
                            )
                            .clicked()
                            {
                                self.start_batch_subscribe_import(&preview.subscriptions);
                            }
                        } else if !self.signed_in {
                            ui.label(
                                RichText::new(crate::i18n::t("settings.data.sign_in_to_sub"))
                                    .font(theme::regular(11.5))
                                    .color(theme::text_faint()),
                            );
                        }
                    });
                }
            });
    }

    fn poll_backup_dialogs(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.export_dialog_rx {
            ctx.request_repaint();
            if let Ok(maybe_path) = rx.try_recv() {
                self.export_dialog_rx = None;
                if let Some(path) = maybe_path {
                    self.write_export_to_path(&path);
                }
            }
        }
        if let Some(rx) = &self.import_dialog_rx {
            ctx.request_repaint();
            if let Ok(maybe_path) = rx.try_recv() {
                self.import_dialog_rx = None;
                if let Some(path) = maybe_path {
                    match parse_import_file(&path) {
                        Ok(preview) => {
                            if !preview.has_any_data() {
                                self.toast(crate::i18n::t("settings.data.no_supported_items"));
                            }
                            self.import_preview = Some(preview);
                        }
                        Err(e) => {
                            let err = e.to_string();
                            self.toast(crate::i18n::tf(
                                "settings.data.import_failed",
                                &[("err", &err)],
                            ));
                        }
                    }
                }
            }
        }
    }

    fn collect_export_subscriptions(&self) -> Vec<BackupSubscription> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for ch in &self.all_subs_channels {
            let cid = ch.id.trim().to_owned();
            if cid.is_empty() || !seen.insert(cid.clone()) {
                continue;
            }
            out.push(BackupSubscription {
                channel_id: cid,
                name: ch.title.clone(),
                handle: (!ch.handle.is_empty()).then(|| ch.handle.clone()),
                avatar_url: ch.avatar_url.clone(),
            });
        }
        for g in &self.guide_channels {
            let cid = g.browse_id.trim().to_owned();
            if cid.is_empty() || !seen.insert(cid.clone()) {
                continue;
            }
            out.push(BackupSubscription {
                channel_id: cid,
                name: g.name.clone(),
                handle: None,
                avatar_url: g.avatar_url.clone(),
            });
        }
        out
    }

    fn build_backup_settings(&self) -> BackupSettings {
        BackupSettings {
            volume: self.volume,
            preferred_quality: self.preferred_quality,
            quality_mode: self.quality_mode,
            hover_preview_quality: self.hover_preview_quality,
            hover_preview_muted: self.hover_preview_muted,
            autoplay_next: self.autoplay_next,
            default_audio_only: self.default_audio_only,
            auto_resume_on_start: self.auto_resume_on_start,
            theater_mode: self.theater_mode,
            up_next_mode: self.up_next_mode,
            shorts_feed_mode: self.shorts_feed_mode.key().to_owned(),
            loudnorm_enabled: self.loudnorm_enabled,
            eq_preset: self.eq_preset,
            audio_tuning: self.audio_tuning,
            audio_device: self.audio_device.clone(),
            sub_font_size: self.sub_font_size,
            sub_bg_opacity: self.sub_bg_opacity,
            sub_color: self.sub_color,
            sec_sub_font_size: self.sec_sub_font_size,
            sec_sub_bg_opacity: self.sec_sub_bg_opacity,
            sec_sub_color: self.sec_sub_color,
            sleep_fade_enabled: self.sleep_fade_enabled,
            sponsorblock_enabled: self.sponsorblock_enabled,
            sponsorblock_rules: self.sponsorblock_rules.clone(),
            sponsorblock_skip_bg: self.sponsorblock_skip_bg,
            sponsorblock_show_undo: self.sponsorblock_show_undo,
            sponsorblock_whitelist: self.sponsorblock_whitelist.clone(),
            dearrow_enabled: self.dearrow_enabled,
            dearrow_titles: self.dearrow_titles,
            dearrow_thumbnails: self.dearrow_thumbnails,
            dearrow_feed_cards: self.dearrow_feed_cards,
            ryd_enabled: self.ryd_enabled,
            language: self.language.clone(),
            theme_mode: self.theme_mode,
            accent_preset: self.accent_preset,
            custom_accent: crate::model::format_hex_rgb(self.custom_accent_rgb),
            accent_from_thumbnail: self.accent_from_thumbnail,
            window_material: self.window_material,
            tab_lighting: Some(self.tab_glow),
            playing_tab_glow: self.tab_glow.enabled,
            tab_glow_mode: None,
            tab_effect: Some(self.tab_effect),
            ambient_mode: self.ambient_mode,
            ambient_opacity: self.ambient_opacity,
            ambient_glow: self.ambient_glow,
            audio_spectrum_enabled: self.audio_spectrum_enabled,
            audio_spectrum_theme: self.audio_spectrum_theme,
            always_on_top: self.always_on_top,
            close_to_tray: self.close_to_tray,
            minimize_to_tray: self.minimize_to_tray,
            sidebar_expanded: self.sidebar_expanded,
            sidebar_width: self.sidebar_width,
            show_topbar_account_name: self.show_topbar_account_name,
            shared_renderer_auto: self.renderer.shared(self.hwdec_mode),
            video_renderer: Some(self.renderer),
            preferred_codec: self.preferred_codec,
            hwdec_mode: self.hwdec_mode,
            po_token_mode: self.po_token_mode,
            download_dir: self.download_dir.clone(),
            sync_history: self.sync_history,
            sign_out_save_account: self.sign_out_save_account,
            hide_shorts: self.hide_shorts,
            title_filter_keywords: self.title_filter_keywords.clone(),
            blocked_channels: self.blocked_channels.clone(),
            shortcuts: self.shortcuts.clone(),
            autocut_config: self.autocut_config.clone(),
            ai_cut_config: self.ai_cut_config.without_secrets(),
        }
    }

    fn write_export_to_path(&mut self, path: &Path) {
        let subs = self.collect_export_subscriptions();
        let content_res = match self.export_format {
            ExportFormat::Opml => Ok(export_opml(&subs)),
            ExportFormat::NewPipeJson => export_newpipe_json(&subs),
            ExportFormat::YtRustJson => {
                let sel = self.export_selection;
                let backup = YtRustBackup {
                    format: BACKUP_FORMAT_ID.to_owned(),
                    version: BACKUP_FORMAT_VERSION,
                    exported_at_unix: unix_now_secs(),
                    app_version: env!("CARGO_PKG_VERSION").to_owned(),
                    settings: sel.settings.then(|| self.build_backup_settings()),
                    subscriptions: if sel.subscriptions { subs } else { Vec::new() },
                    channel_groups: if sel.channel_groups {
                        self.channel_groups.clone()
                    } else {
                        Vec::new()
                    },
                    watch_later: if sel.watch_later {
                        self.saved.clone()
                    } else {
                        Vec::new()
                    },
                    history: if sel.history {
                        self.history.clone()
                    } else {
                        Vec::new()
                    },
                    resume_positions: if sel.history {
                        self.resume_positions.clone()
                    } else {
                        Default::default()
                    },
                    search_history: if sel.search_history {
                        self.search_history.clone()
                    } else {
                        Vec::new()
                    },
                };
                serde_json::to_string_pretty(&backup).map_err(|e| {
                    let err = e.to_string();
                    crate::i18n::tf("settings.data.serialize_failed", &[("err", &err)])
                })
            }
        };

        match content_res.and_then(|text| {
            std::fs::write(path, text).map_err(|e| {
                let err = e.to_string();
                crate::i18n::tf("settings.data.write_failed", &[("err", &err)])
            })
        }) {
            Ok(()) => {
                let fname = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("backup");
                self.toast(crate::i18n::tf(
                    "settings.data.exported_toast",
                    &[("file", fname)],
                ));
            }
            Err(e) => self.toast(crate::i18n::tf(
                "settings.data.export_failed",
                &[("err", &e)],
            )),
        }
    }

    fn apply_local_import_preview(&mut self, preview: &crate::backup::ImportPreview) {
        let mut applied = Vec::new();
        if let Some(s) = &preview.settings {
            self.apply_backup_settings(s);
            applied.push(crate::i18n::t("settings.title"));
        }
        if !preview.channel_groups.is_empty() {
            if self.import_replace_existing {
                self.channel_groups = normalize_channel_groups(preview.channel_groups.clone());
            } else {
                let mut merged = self.channel_groups.clone();
                merged.extend(preview.channel_groups.clone());
                self.channel_groups = normalize_channel_groups(merged);
            }
            self.persist_channel_groups();
            applied.push(crate::i18n::t("nav.folders"));
        }
        if !preview.watch_later.is_empty() {
            if self.import_replace_existing {
                self.saved = preview.watch_later.clone();
            } else {
                let mut seen: HashSet<String> =
                    self.saved.iter().map(|v| v.id.clone()).collect();
                for v in &preview.watch_later {
                    if seen.insert(v.id.clone()) {
                        self.saved.push(v.clone());
                    }
                }
            }
            applied.push(crate::i18n::t("nav.watch_later"));
        }
        if !preview.history.is_empty() {
            if self.import_replace_existing {
                self.history = preview.history.clone();
            } else {
                let mut seen: HashSet<String> =
                    self.history.iter().map(|v| v.id.clone()).collect();
                for v in &preview.history {
                    if seen.insert(v.id.clone()) {
                        self.history.push(v.clone());
                    }
                }
            }
            applied.push(crate::i18n::t("nav.history"));
        }
        if !preview.resume_positions.is_empty() {
            if self.import_replace_existing {
                self.resume_positions = preview.resume_positions.clone();
            } else {
                for (k, v) in &preview.resume_positions {
                    self.resume_positions.entry(k.clone()).or_insert(*v);
                }
            }
            applied.push(crate::i18n::t("settings.data.applied_resume"));
        }
        if !preview.search_history.is_empty() {
            if self.import_replace_existing {
                self.search_history = preview.search_history.clone();
            } else {
                for q in &preview.search_history {
                    if !self.search_history.contains(q) {
                        self.search_history.push(q.clone());
                    }
                }
            }
            self.search_history.truncate(15);
            applied.push(crate::i18n::t("settings.data.applied_search"));
        }
        if applied.is_empty() {
            self.toast(crate::i18n::t("settings.data.nothing_to_apply"));
        } else {
            let joined = applied.join(", ");
            let message = crate::i18n::tf("settings.data.imported_toast", &[("items", &joined)]);
            #[cfg(windows)]
            let message = if preview.settings.is_some()
                && self.renderer.shared(self.hwdec_mode) != self.shared_renderer_at_start
            {
                format!("{message} {}", crate::i18n::t("settings.engine.renderer_restart"))
            } else {
                message
            };
            self.toast(message);
        }
    }

    fn apply_backup_settings(&mut self, s: &BackupSettings) {
        self.volume = s.volume.clamp(0.0, 100.0);
        self.preferred_quality = s.preferred_quality;
        self.quality_mode = s.quality_mode;
        self.hover_preview_quality = s.hover_preview_quality;
        self.hover_preview_muted = s.hover_preview_muted;
        self.autoplay_next = s.autoplay_next;
        self.default_audio_only = s.default_audio_only;
        self.auto_resume_on_start = s.auto_resume_on_start;
        self.theater_mode = s.theater_mode;
        self.up_next_mode = s.up_next_mode;
        self.shorts_feed_mode = ShortsFeedMode::from_key(&s.shorts_feed_mode);
        self.loudnorm_enabled = s.loudnorm_enabled;
        self.eq_preset = s.eq_preset;
        self.audio_tuning = s.audio_tuning.bounded();
        self.apply_audio_filters_all();
        self.audio_device = s.audio_device.clone();
        self.sub_font_size = s.sub_font_size.clamp(12, 48);
        self.sub_bg_opacity = s.sub_bg_opacity.clamp(0.0, 1.0);
        self.sub_color = s.sub_color;
        self.sec_sub_font_size = s.sec_sub_font_size.clamp(12, 48);
        self.sec_sub_bg_opacity = s.sec_sub_bg_opacity.clamp(0.0, 1.0);
        self.sec_sub_color = s.sec_sub_color;
        self.sleep_fade_enabled = s.sleep_fade_enabled;

        self.sponsorblock_enabled = s.sponsorblock_enabled;
        self.sponsorblock_rules = s.sponsorblock_rules.clone();
        self.sponsorblock_skip_bg = s.sponsorblock_skip_bg;
        self.sponsorblock_show_undo = s.sponsorblock_show_undo;
        self.sponsorblock_whitelist = s.sponsorblock_whitelist.clone();
        self.dearrow_enabled = s.dearrow_enabled;
        self.dearrow_titles = s.dearrow_titles;
        self.dearrow_thumbnails = s.dearrow_thumbnails;
        self.dearrow_feed_cards = s.dearrow_feed_cards;
        self.ryd_enabled = s.ryd_enabled;

        if !s.language.trim().is_empty() {
            self.language = s.language.clone();
            crate::i18n::set_locale(&self.language);
        }
        self.theme_mode = s.theme_mode;
        self.accent_preset = s.accent_preset;
        if let Some(rgb) = crate::model::parse_hex_rgb(&s.custom_accent) {
            self.custom_accent_rgb = rgb;
            self.custom_accent_hex = crate::model::format_hex_rgb(rgb);
        }
        self.accent_from_thumbnail = s.accent_from_thumbnail;
        self.window_material = s.window_material;
        self.tab_glow = crate::ui::TabGlow::restore(
            s.tab_lighting, s.tab_glow_mode.as_deref(), s.playing_tab_glow,
        );
        self.tab_effect = s.tab_effect
            .unwrap_or_else(|| crate::mpv::TabEffect::from_legacy_glow(s.ambient_glow));
        self.ambient_mode = s.ambient_mode;
        self.ambient_opacity = s.ambient_opacity.clamp(0.0, 1.0);
        self.ambient_glow = s.ambient_glow;
        self.audio_spectrum_enabled = s.audio_spectrum_enabled;
        self.audio_spectrum_theme = s.audio_spectrum_theme;
        self.always_on_top = s.always_on_top;
        self.close_to_tray = s.close_to_tray;
        self.minimize_to_tray = s.minimize_to_tray;
        self.sidebar_expanded = s.sidebar_expanded;
        self.sidebar_width = s.sidebar_width.clamp(180.0, 320.0);
        self.show_topbar_account_name = s.show_topbar_account_name;

        self.renderer = s.video_renderer.unwrap_or_else(|| {
            crate::decoder::Renderer::load(None, s.shared_renderer_auto)
        });
        self.preferred_codec = s.preferred_codec;
        #[cfg(windows)]
        self.preferred_codec.apply();
        self.hwdec_mode = crate::decoder::validated(self.renderer, s.hwdec_mode);
        self.po_token_mode = s.po_token_mode;
        self.download_dir = s.download_dir.clone();
        self.sync_history = s.sync_history;
        self.sign_out_save_account = s.sign_out_save_account;

        self.hide_shorts = s.hide_shorts;
        self.title_filter_keywords = s.title_filter_keywords.clone();
        self.blocked_channels = s.blocked_channels.clone();
        self.shortcuts = s.shortcuts.clone();
        self.autocut_config = s.autocut_config.clone();

        // Preserve any existing local AI API keys when importing non-secret AI settings.
        let gemini_key = self.ai_cut_config.gemini_api_key.clone();
        let openai_key = self.ai_cut_config.openai_api_key.clone();
        self.ai_cut_config = s.ai_cut_config.clone();
        self.ai_cut_config.gemini_api_key = gemini_key;
        self.ai_cut_config.openai_api_key = openai_key;

        self.apply_decoder_to_players();
        if let Some(mpv) = &self.mpv {
            mpv.set_volume(self.volume);
        }
    }

    fn import_subscriptions_to_folder(&mut self, subs: &[BackupSubscription]) {
        let name = sanitize_channel_group_name(&self.import_folder_name)
            .unwrap_or_else(|| crate::i18n::t("settings.data.imported_folder_default").to_owned());
        let members: Vec<ChannelGroupMember> = subs
            .iter()
            .filter(|s| !s.channel_id.trim().is_empty())
            .map(|s| ChannelGroupMember {
                channel_id: s.channel_id.trim().to_owned(),
                name: s.name.clone(),
                avatar_url: s.avatar_url.clone(),
            })
            .collect();
        if members.is_empty() {
            self.toast(crate::i18n::t("settings.data.no_valid_cids"));
            return;
        }
        let count = members.len();
        if let Some(existing) = self
            .channel_groups
            .iter_mut()
            .find(|g| g.name.eq_ignore_ascii_case(&name))
        {
            for m in members {
                if !existing.contains_channel(&m.channel_id) {
                    existing.channels.push(m);
                }
            }
        } else {
            let id = new_channel_group_id(&self.channel_groups);
            self.channel_groups.push(ChannelGroup {
                id,
                name: name.clone(),
                channels: members,
            });
        }
        self.channel_groups = normalize_channel_groups(std::mem::take(&mut self.channel_groups));
        self.persist_channel_groups();
        let count_s = count.to_string();
        self.toast(crate::i18n::tf(
            "settings.data.imported_folder_toast",
            &[("count", &count_s), ("name", &name)],
        ));
    }

    fn start_batch_subscribe_import(&mut self, subs: &[BackupSubscription]) {
        let mut already: HashSet<String> = self
            .all_subs_channels
            .iter()
            .map(|c| c.id.to_ascii_lowercase())
            .collect();
        for g in &self.guide_channels {
            already.insert(g.browse_id.to_ascii_lowercase());
        }
        let to_sub: Vec<String> = subs
            .iter()
            .map(|s| s.channel_id.trim().to_owned())
            .filter(|cid| !cid.is_empty() && !already.contains(&cid.to_ascii_lowercase()))
            .collect();
        if to_sub.is_empty() {
            self.toast(crate::i18n::t("settings.data.all_already_sub"));
            return;
        }
        let total = to_sub.len();
        self.batch_subscribe_progress = Some((0, total, 0, 0));
        let _ = self
            .backend
            .tx
            .send(Request::BatchSubscribe { channel_ids: to_sub });
        let total_s = total.to_string();
        self.toast(crate::i18n::tf(
            "settings.data.subscribing_toast",
            &[("count", &total_s)],
        ));
    }
}
