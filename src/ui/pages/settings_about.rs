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
            Some("Application info, links, and GitHub Releases update checker."),
            |ui| {
                let mut count = 0usize;

                if m_about {
                    count += 1;
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(10.0, 4.0);
                        ui.label(
                            RichText::new(format!("yt-rust v{ver}"))
                                .font(theme::semibold(15.0))
                                .color(Color32::WHITE),
                        );
                        ui.label(
                            RichText::new(format!("· {platform} · GPL-3.0-or-later"))
                                .font(theme::regular(12.5))
                                .color(theme::TEXT_DIM),
                        );
                    });
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(
                            "Lightweight native desktop YouTube client in Rust with egui and libmpv.",
                        )
                        .font(theme::regular(12.5))
                        .color(theme::TEXT_DIM),
                    );
                    ui.add_space(10.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                        if settings_pill_btn(ui, "GitHub", Some(icon::LINK)).clicked() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(REPO_URL));
                        }
                        if settings_pill_btn(ui, "Releases", Some(icon::DOWNLOAD)).clicked() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(RELEASES_URL));
                        }
                        if settings_pill_btn(ui, "Report Issue", Some(icon::LINK)).clicked() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(ISSUES_URL));
                        }
                        if settings_pill_btn(ui, "Copy Version Info", Some(icon::COPY)).clicked() {
                            ui.ctx().copy_text(format!("yt-rust v{ver} ({platform})"));
                            self.toast("Copied version info");
                        }
                    });
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("Open-source project by Genesfi & contributors.")
                            .font(theme::regular(11.5))
                            .color(theme::TEXT_FAINT),
                    );
                }

                if m_update {
                    if count > 0 {
                        settings_divider(ui);
                    }

                    settings_row(
                        ui,
                        "Check for updates on startup",
                        Some("Automatically check GitHub Releases once when yt-rust launches."),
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
                            RichText::new("Updates")
                                .font(theme::semibold(13.5))
                                .color(Color32::WHITE),
                        );
                        if self.update_checking {
                            ui.spinner();
                            ui.label(
                                RichText::new("Checking GitHub Releases...")
                                    .font(theme::regular(12.5))
                                    .color(theme::TEXT_DIM),
                            );
                        } else if let Some(info) = &self.update_info {
                            if info.is_newer {
                                ui.label(
                                    RichText::new(format!("Update available: {}", info.tag_name))
                                        .font(theme::semibold(12.5))
                                        .color(theme::YT_BLUE),
                                );
                            } else {
                                ui.label(
                                    RichText::new(format!("Up to date ({})", info.tag_name))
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
                                && settings_pill_btn(ui, "Check for updates", Some(icon::RADIO))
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
                                        RichText::new(format!("Latest release: {}", info.tag_name))
                                            .font(theme::semibold(13.0))
                                            .color(Color32::WHITE),
                                    );
                                    if !info.published_at.is_empty() {
                                        ui.label(
                                            RichText::new(format!("· {}", info.published_at))
                                                .font(theme::regular(12.0))
                                                .color(theme::TEXT_DIM),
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
                                                .color(theme::TEXT_FAINT),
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
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                                    if info.is_newer {
                                        if let (Some(url), Some(fname)) =
                                            (info.asset_url.clone(), info.asset_name.clone())
                                        {
                                            let label = if self.update_downloading {
                                                "Downloading..."
                                            } else {
                                                "Download Update"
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
                                                let dest_dir = self.effective_download_dir();
                                                let _ = self.backend.tx.send(
                                                    Request::DownloadUpdate {
                                                        url,
                                                        dest_dir,
                                                        file_name: fname,
                                                    },
                                                );
                                            }
                                        }
                                    }
                                    if let Some(path) = self.update_downloaded_path.clone() {
                                        #[cfg(windows)]
                                        if settings_pill_btn(
                                            ui,
                                            "Install & Restart",
                                            Some(icon::CHECK),
                                        )
                                        .clicked()
                                        {
                                            match crate::updater::install_downloaded_update(&path) {
                                                Ok(()) => {
                                                    self.quitting_from_tray = true;
                                                    ui.ctx().send_viewport_cmd(
                                                        egui::ViewportCommand::Close,
                                                    );
                                                }
                                                Err(e) => {
                                                    self.toast(format!("Auto-install failed: {e}"));
                                                }
                                            }
                                        }
                                        if settings_pill_btn(
                                            ui,
                                            "Open Downloaded Folder",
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
                                        "Open Release Page",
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
                    .color(Color32::WHITE),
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
                .color(theme::TEXT_DIM),
        );
    }
}

fn strip_inline_markdown(s: &str) -> String {
    s.replace("**", "").replace('`', "")
}
