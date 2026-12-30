use egui::{Align, Color32, Frame, Layout, Margin, RichText, ScrollArea, Stroke, Vec2};

use crate::backend::Request;
use crate::diag::format_bytes;
use crate::theme::{self, icon};
use crate::ui::YtApp;
use crate::updater::{ISSUES_URL, RELEASES_URL, REPO_URL};

use super::settings::{
    open_path_in_os, settings_divider, settings_group_frame, settings_match, settings_pill_btn,
    settings_row, settings_toggle,
};

impl YtApp {
    pub(super) fn draw_settings_about_group(
        &mut self,
        ui: &mut egui::Ui,
        group: &str,
        words: &[String],
    ) -> bool {
        let m_about = settings_match(
            words,
            group,
            "about yt-rust version license github repository issues rust egui libmpv",
        );
        let m_update = settings_match(
            words,
            group,
            "update check latest release download github startup new version",
        );
        if !m_about && !m_update {
            return false;
        }

        let ver = env!("CARGO_PKG_VERSION");
        let platform = format!("{}/{}", std::env::consts::OS, std::env::consts::ARCH);

        settings_group_frame(
            ui,
            group,
            Some(crate::i18n::t("settings.about.subtitle")),
            |ui| {
                let mut count = 0usize;

                if m_about {
                    count += 1;
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(10.0, 4.0);
                        ui.label(
                            RichText::new(format!("yt-rust v{ver}"))
                                .font(theme::semibold(15.0))
                                .color(theme::text()),
                        );
                        ui.label(
                            RichText::new(format!("· {platform} · GPL-3.0-or-later"))
                                .font(theme::regular(12.5))
                                .color(theme::text_dim()),
                        );
                    });
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(crate::i18n::t("settings.about.tagline"))
                            .font(theme::regular(12.5))
                            .color(theme::text_dim()),
                    );
                    ui.add_space(10.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                        if settings_pill_btn(
                            ui,
                            crate::i18n::t("settings.about.github"),
                            Some(icon::LINK),
                        )
                        .clicked()
                        {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(REPO_URL));
                        }
                        if settings_pill_btn(
                            ui,
                            crate::i18n::t("settings.about.releases"),
                            Some(icon::DOWNLOAD),
                        )
                        .clicked()
                        {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(RELEASES_URL));
                        }
                        if settings_pill_btn(
                            ui,
                            crate::i18n::t("settings.about.report_issue"),
                            Some(icon::LINK),
                        )
                        .clicked()
                        {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(ISSUES_URL));
                        }
                        if settings_pill_btn(
                            ui,
                            crate::i18n::t("settings.about.copy_version"),
                            Some(icon::COPY),
                        )
                        .clicked()
                        {
                            ui.ctx().copy_text(format!("yt-rust v{ver} ({platform})"));
                            self.toast(crate::i18n::t("settings.about.copied_version_toast"));
                        }
                    });
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(crate::i18n::t("settings.about.credits"))
                            .font(theme::regular(11.5))
                            .color(theme::text_faint()),
                    );
                }

                if m_update {
                    if count > 0 {
                        settings_divider(ui);
                    }

                    settings_row(
                        ui,
                        crate::i18n::t("settings.about.check_startup"),
                        Some(crate::i18n::t("settings.about.check_startup_desc")),
                        |ui| {
                            settings_toggle(
                                ui,
                                &mut self.check_updates_on_startup,
                                "about_check_updates_startup",
                            );
                        },
                    );
                    settings_divider(ui);

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(10.0, 6.0);
                        ui.label(
                            RichText::new(crate::i18n::t("settings.about.updates"))
                                .font(theme::semibold(13.5))
                                .color(theme::text()),
                        );
                        if self.update_checking {
                            ui.spinner();
                            ui.label(
                                RichText::new(crate::i18n::t("settings.about.checking"))
                                    .font(theme::regular(12.5))
                                    .color(theme::text_dim()),
                            );
                        } else if let Some(info) = &self.update_info {
                            if info.is_newer {
                                ui.label(
                                    RichText::new(crate::i18n::tf(
                                        "settings.about.update_available",
                                        &[("tag", &info.tag_name)],
                                    ))
                                    .font(theme::semibold(12.5))
                                    .color(theme::yt_blue()),
                                );
                            } else {
                                ui.label(
                                    RichText::new(crate::i18n::tf(
                                        "settings.about.up_to_date",
                                        &[("tag", &info.tag_name)],
                                    ))
                                    .font(theme::medium(12.5))
                                    .color(Color32::from_rgb(74, 222, 128)),
                                );
                            }
                        } else if let Some(err) = &self.update_error {
                            ui.label(
                                RichText::new(err)
                                    .font(theme::regular(12.5))
                                    .color(Color32::from_rgb(248, 113, 113)),
                            );
                        }

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if !self.update_checking
                                && settings_pill_btn(
                                    ui,
                                    crate::i18n::t("settings.about.check_updates_btn"),
                                    Some(icon::RADIO),
                                )
                                .clicked()
                            {
                                self.update_checking = true;
                                self.update_error = None;
                                let _ = self.backend.tx.send(Request::CheckForUpdates);
                            }
                        });
                    });

                    if let Some(info) = self.update_info.clone() {
                        ui.add_space(10.0);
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
                                        RichText::new(crate::i18n::tf(
                                            "settings.about.latest_release",
                                            &[("tag", &info.tag_name)],
                                        ))
                                        .font(theme::semibold(13.0))
                                        .color(theme::text()),
                                    );
                                    if !info.published_at.is_empty() {
                                        ui.label(
                                            RichText::new(format!("· {}", info.published_at))
                                                .font(theme::regular(12.0))
                                                .color(theme::text_dim()),
                                        );
                                    }
                                    if let Some(name) = &info.asset_name {
                                        let size_s = if info.asset_size > 0 {
                                            format!(" ({})", format_bytes(info.asset_size))
                                        } else {
                                            String::new()
                                        };
                                        ui.label(
                                            RichText::new(format!("· {name}{size_s}"))
                                                .font(theme::regular(11.5))
                                                .color(theme::text_faint()),
                                        );
                                    }
                                });

                                if !info.body.trim().is_empty() {
                                    ui.add_space(8.0);
                                    ScrollArea::vertical()
                                        .id_salt("about_release_notes_scroll")
                                        .max_height(170.0)
                                        .show(ui, |ui| {
                                            draw_release_notes_markdown(ui, &info.body);
                                        });
                                }

                                ui.add_space(10.0);
                                if self.update_downloading {
                                    self.draw_update_progress_bar(ui);
                                    ui.add_space(8.0);
                                }
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                                    if info.is_newer {
                                        if let (Some(url), Some(fname)) =
                                            (info.asset_url.clone(), info.asset_name.clone())
                                        {
                                            let label = if self.update_downloading {
                                                crate::i18n::t("settings.about.downloading")
                                            } else {
                                                crate::i18n::t("settings.about.download_install")
                                            };
                                            if settings_pill_btn(
                                                ui,
                                                label,
                                                Some(icon::DOWNLOAD),
                                            )
                                            .clicked()
                                                && !self.update_downloading
                                            {
                                                self.update_downloading = true;
                                                self.update_download_progress = Some((0, info.asset_size));
                                                let dest_dir = self.effective_download_dir();
                                                let _ = self.backend.tx.send(
                                                    Request::DownloadUpdate {
                                                        url,
                                                        dest_dir,
                                                        file_name: fname,
                                                        total_hint: info.asset_size,
                                                    },
                                                );
                                            }
                                        }
                                    }
                                    if let Some(path) = self.update_downloaded_path.clone() {
                                        #[cfg(windows)]
                                        if settings_pill_btn(
                                            ui,
                                            crate::i18n::t("settings.about.install_restart"),
                                            Some(icon::CHECK),
                                        )
                                        .clicked()
                                        {
                                            self.trigger_install_and_restart(&path, ui.ctx());
                                        }
                                        if settings_pill_btn(
                                            ui,
                                            crate::i18n::t("settings.about.open_downloaded_folder"),
                                            Some(icon::FOLDER_OPEN),
                                        )
                                        .clicked()
                                        {
                                            let dir = path.parent().unwrap_or(&path);
                                            open_path_in_os(dir);
                                        }
                                    }
                                    if settings_pill_btn(
                                        ui,
                                        crate::i18n::t("settings.about.open_release_page"),
                                        Some(icon::LINK),
                                    )
                                    .clicked()
                                    {
                                        ui.ctx().open_url(egui::OpenUrl::new_tab(&info.html_url));
                                    }
                                });
                            });
                    }
                }
            },
        );
        true
    }

    fn draw_update_progress_bar(&self, ui: &mut egui::Ui) {
        let (dl, tot) = self.update_download_progress.unwrap_or((0, 0));
        let frac = if tot > 0 {
            (dl as f32 / tot as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let dl_str = format_bytes(dl);
        let label = if tot > 0 {
            let tot_str = format_bytes(tot);
            let pct_str = format!("{:.0}", frac * 100.0);
            crate::i18n::tf(
                "settings.about.downloading_progress",
                &[("dl", &dl_str), ("total", &tot_str), ("pct", &pct_str)],
            )
        } else {
            crate::i18n::tf(
                "settings.about.downloading_progress_indet",
                &[("dl", &dl_str)],
            )
        };
        ui.horizontal(|ui| {
            ui.spinner();
            ui.add_space(6.0);
            ui.label(
                RichText::new(label)
                    .font(theme::medium(12.0))
                    .color(theme::yt_blue()),
            );
        });
        ui.add_space(4.0);
        let (bar_rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 6.0), egui::Sense::hover());
        ui.painter()
            .rect_filled(bar_rect, 3.0, Color32::from_white_alpha(24));
        if frac > 0.0 {
            let fill_rect = egui::Rect::from_min_size(
                bar_rect.min,
                Vec2::new(bar_rect.width() * frac, bar_rect.height()),
            );
            ui.painter().rect_filled(fill_rect, 3.0, theme::yt_blue());
        }
    }

    pub(super) fn trigger_install_and_restart(&mut self, path: &std::path::Path, ctx: &egui::Context) {
        self.install_update_on_exit = false;
        match crate::updater::install_downloaded_update(path) {
            Ok(()) => {
                self.quitting_from_tray = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(e) => {
                let err = e.to_string();
                self.toast(crate::i18n::tf(
                    "settings.about.auto_install_failed",
                    &[("err", &err)],
                ));
            }
        }
    }

    pub(in crate::ui) fn draw_update_modals(&mut self, ctx: &egui::Context) {
        if self.update_restart_prompt_open {
            if let Some(path) = self.update_downloaded_path.clone() {
                let mut restart_now = false;
                let mut later = false;
                let mut open = true;
                let ver_label = self
                    .update_info
                    .as_ref()
                    .map(|i| i.tag_name.as_str())
                    .unwrap_or("Update");
                egui::Window::new(crate::i18n::t("settings.about.modal_ready_title"))
                    .open(&mut open)
                    .collapsible(false)
                    .resizable(false)
                    .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                    .fixed_size(Vec2::new(410.0, 170.0))
                    .frame(
                        Frame::new()
                            .fill(theme::surface())
                            .stroke(Stroke::new(1.0, theme::border()))
                            .corner_radius(14)
                            .inner_margin(Margin::same(18)),
                    )
                    .show(ctx, |ui| {
                        ui.label(
                            RichText::new(crate::i18n::tf(
                                "settings.about.modal_downloaded",
                                &[("tag", ver_label)],
                            ))
                            .font(theme::semibold(15.0))
                            .color(theme::text()),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(crate::i18n::t("settings.about.modal_restart_desc"))
                                .font(theme::regular(12.5))
                                .color(theme::text_dim()),
                        );
                        ui.add_space(16.0);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(crate::i18n::t("settings.about.restart_now"))
                                            .font(theme::semibold(12.5))
                                            .color(theme::on_accent()),
                                    )
                                    .fill(theme::yt_blue())
                                    .corner_radius(16)
                                    .min_size(Vec2::new(112.0, 32.0)),
                                )
                                .clicked()
                            {
                                restart_now = true;
                            }
                            if settings_pill_btn(
                                ui,
                                crate::i18n::t("settings.about.restart_later"),
                                None,
                            )
                            .clicked()
                            {
                                later = true;
                            }
                        });
                    });
                if restart_now {
                    self.update_restart_prompt_open = false;
                    self.trigger_install_and_restart(&path, ctx);
                } else if later || !open {
                    self.update_restart_prompt_open = false;
                    self.install_update_on_exit = true;
                    self.toast(crate::i18n::t("settings.about.install_on_exit_toast"));
                }
            } else {
                self.update_restart_prompt_open = false;
            }
            return;
        }

        if !self.update_prompt_open {
            return;
        }
        let Some(info) = self.update_info.clone() else {
            self.update_prompt_open = false;
            return;
        };
        if !info.is_newer {
            self.update_prompt_open = false;
            return;
        }

        let mut open = true;
        let mut update_now = false;
        let mut skip_ver = false;
        let mut later = false;

        egui::Window::new(crate::i18n::t("settings.about.modal_avail_title"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .fixed_size(Vec2::new(480.0, 320.0))
            .frame(
                Frame::new()
                    .fill(theme::surface())
                    .stroke(Stroke::new(1.0, theme::border()))
                    .corner_radius(14)
                    .inner_margin(Margin::same(18)),
            )
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(crate::i18n::tf(
                        "settings.about.modal_avail_header",
                        &[("tag", &info.tag_name), ("cur", env!("CARGO_PKG_VERSION"))],
                    ))
                    .font(theme::semibold(15.0))
                    .color(theme::text()),
                );
                if !info.published_at.is_empty() {
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(crate::i18n::tf(
                            "settings.about.released_at",
                            &[("date", &info.published_at)],
                        ))
                        .font(theme::regular(12.0))
                        .color(theme::text_dim()),
                    );
                }
                ui.add_space(10.0);
                if !info.body.trim().is_empty() {
                    Frame::new()
                        .fill(Color32::from_rgb(20, 20, 24))
                        .stroke(Stroke::new(1.0, theme::card_stroke()))
                        .corner_radius(10)
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ScrollArea::vertical()
                                .id_salt("modal_update_notes_scroll")
                                .max_height(155.0)
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    draw_release_notes_markdown(ui, &info.body);
                                });
                        });
                    ui.add_space(10.0);
                }

                if self.update_downloading {
                    self.draw_update_progress_bar(ui);
                    ui.add_space(8.0);
                }

                ui.horizontal(|ui| {
                    if !self.update_downloading
                        && settings_pill_btn(
                            ui,
                            crate::i18n::t("settings.about.skip_version"),
                            None,
                        )
                        .clicked()
                    {
                        skip_ver = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if info.asset_url.is_some() && !self.update_downloading {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(crate::i18n::t("settings.about.update_now"))
                                            .font(theme::semibold(12.5))
                                            .color(theme::on_accent()),
                                    )
                                    .fill(theme::yt_blue())
                                    .corner_radius(16)
                                    .min_size(Vec2::new(108.0, 32.0)),
                                )
                                .clicked()
                            {
                                update_now = true;
                            }
                        } else if !self.update_downloading
                            && settings_pill_btn(
                                ui,
                                crate::i18n::t("settings.about.open_release_page"),
                                Some(icon::LINK),
                            )
                            .clicked()
                        {
                            ctx.open_url(egui::OpenUrl::new_tab(&info.html_url));
                        }
                        if settings_pill_btn(
                            ui,
                            if self.update_downloading {
                                crate::i18n::t("common.hide")
                            } else {
                                crate::i18n::t("settings.about.remind_later")
                            },
                            None,
                        )
                        .clicked()
                        {
                            later = true;
                        }
                    });
                });
            });

        if update_now {
            if let (Some(url), Some(fname)) = (info.asset_url, info.asset_name) {
                self.update_downloading = true;
                self.update_download_progress = Some((0, info.asset_size));
                let dest_dir = self.effective_download_dir();
                let _ = self.backend.tx.send(Request::DownloadUpdate {
                    url,
                    dest_dir,
                    file_name: fname,
                    total_hint: info.asset_size,
                });
            }
        } else if skip_ver {
            self.skipped_update_version = info.tag_name;
            self.update_prompt_open = false;
        } else if later || !open {
            self.update_prompt_open = false;
        }
    }
}

fn draw_release_notes_markdown(ui: &mut egui::Ui, body: &str) {
    ui.spacing_mut().item_spacing.y = 4.0;
    for raw_line in body.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            ui.add_space(4.0);
            continue;
        }
        if line == "---" || line == "***" {
            settings_divider(ui);
            continue;
        }
        if let Some(heading) = line
            .strip_prefix("### ")
            .or_else(|| line.strip_prefix("## "))
            .or_else(|| line.strip_prefix("# "))
        {
            ui.add_space(2.0);
            ui.label(
                RichText::new(heading.trim())
                    .font(theme::semibold(12.5))
                    .color(theme::text()),
            );
            continue;
        }
        let cleaned = if let Some(rest) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* "))
        {
            format!("• {}", strip_inline_markdown(rest))
        } else {
            strip_inline_markdown(line)
        };
        ui.label(
            RichText::new(cleaned)
                .font(theme::regular(12.0))
                .color(theme::text_dim()),
        );
    }
}

fn strip_inline_markdown(s: &str) -> String {
    s.replace("**", "").replace('`', "")
}
