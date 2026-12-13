use egui::{
    Align, Color32, Frame, Layout, Margin, Rect, RichText, ScrollArea, Sense,
    Stroke, Vec2,
};

use crate::theme::{self, icon};
use crate::ui::YtApp;

impl YtApp {
    pub(in crate::ui) fn draw_downloads_page(&mut self, ui: &mut egui::Ui) {
        let dir = self.effective_download_dir();
        ui.horizontal(|ui| {
            ui.label(RichText::new(crate::i18n::t("nav.downloads")).font(theme::bold(20.0)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(format!(
                                "{}  {}",
                                icon::FOLDER_OPEN,
                                crate::i18n::t("common.open_folder")
                            ))
                            .font(theme::medium(12.5)),
                        )
                        .fill(theme::chip())
                        .corner_radius(18),
                    )
                    .clicked()
                {
                    let _ = std::fs::create_dir_all(&dir);
                    #[cfg(windows)]
                    let _ = std::process::Command::new("explorer").arg(&dir).spawn();
                    #[cfg(target_os = "macos")]
                    let _ = std::process::Command::new("open").arg(&dir).spawn();
                    #[cfg(all(unix, not(target_os = "macos")))]
                    let _ = std::process::Command::new("xdg-open").arg(&dir).spawn();
                }
            });
        });
        ui.label(
            RichText::new(dir.display().to_string())
                .font(theme::regular(12.0))
                .color(theme::text_dim()),
        );
        ui.add_space(12.0);

        if !self.active_downloads.is_empty() {
            let active_count = self.active_downloads.len().to_string();
            ui.label(
                RichText::new(crate::i18n::tf(
                    "pages.downloads.active_count",
                    &[("count", &active_count)],
                ))
                .font(theme::semibold(15.0))
                .color(theme::text()),
            );
            ui.add_space(6.0);
            for dl in &self.active_downloads {
                let kind = if dl.audio_only {
                    crate::i18n::t("pages.downloads.m4a_audio")
                } else {
                    crate::i18n::t("pages.downloads.mp4_video")
                };
                let ico = if dl.audio_only {
                    icon::HEADPHONES
                } else {
                    icon::DOWNLOAD
                };
                Frame::new()
                    .fill(theme::surface())
                    .stroke(Stroke::new(1.0, theme::border()))
                    .corner_radius(10)
                    .inner_margin(Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            theme::draw_icon(ui, ico, 18.0, theme::yt_blue());
                            ui.add_space(6.0);
                            ui.vertical(|ui| {
                                ui.set_max_width((ui.available_width() - 95.0).max(140.0));
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&dl.title)
                                            .font(theme::medium(13.5))
                                            .color(theme::text()),
                                    )
                                    .truncate(),
                                );
                                let mut meta = vec![kind.to_owned(), dl.status.clone()];
                                if !dl.speed.is_empty() {
                                    meta.push(dl.speed.clone());
                                }
                                if !dl.total_size.is_empty() {
                                    meta.push(dl.total_size.clone());
                                }
                                ui.label(
                                    RichText::new(meta.join(" · "))
                                        .font(theme::regular(11.5))
                                        .color(theme::text_dim()),
                                );
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(format!("{:.0}%", dl.percent * 100.0))
                                        .font(theme::semibold(13.0))
                                        .color(theme::yt_blue()),
                                );
                            });
                        });
                        ui.add_space(6.0);
                        let (bar_rect, _) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 5.0),
                            Sense::hover(),
                        );
                        ui.painter().rect_filled(bar_rect, 2.5, theme::chip());
                        let fill_w = (bar_rect.width() * dl.percent.clamp(0.02, 1.0)).max(6.0);
                        let fill_rect = Rect::from_min_size(
                            bar_rect.min,
                            Vec2::new(fill_w, bar_rect.height()),
                        );
                        ui.painter().rect_filled(fill_rect, 2.5, theme::yt_blue());
                    });
                ui.add_space(6.0);
            }
            ui.add_space(8.0);
        }

        let mut entries: Vec<(std::path::PathBuf, u64, std::time::SystemTime)> = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for ent in rd.flatten() {
                let p = ent.path();
                if !p.is_file() {
                    continue;
                }
                let ext = p
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if matches!(ext.as_str(), "mp4" | "m4a" | "webm" | "mkv" | "mp3" | "opus") {
                    if let Ok(meta) = ent.metadata() {
                        let mtime = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
                        entries.push((p, meta.len(), mtime));
                    }
                }
            }
        }
        entries.sort_by(|a, b| b.2.cmp(&a.2));

        if entries.is_empty() && self.active_downloads.is_empty() {
            Frame::new()
                .fill(theme::surface())
                .stroke(Stroke::new(1.0, theme::border()))
                .corner_radius(12)
                .inner_margin(Margin::same(20))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| {
                        theme::draw_icon(ui, icon::DOWNLOAD, 30.0, theme::text_dim());
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(crate::i18n::t("pages.downloads.empty_title"))
                                .font(theme::semibold(15.0))
                                .color(theme::text()),
                        );
                        ui.label(
                            RichText::new(crate::i18n::t("pages.downloads.empty_sub"))
                                .font(theme::regular(12.5))
                                .color(theme::text_dim()),
                        );
                    });
                });
            return;
        }

        let mut play_path: Option<std::path::PathBuf> = None;
        let mut delete_path: Option<std::path::PathBuf> = None;
        ScrollArea::vertical()
            .id_salt("downloads_scroll")
            .wheel_scroll_multiplier(Vec2::new(1.0, 2.4))
            .show(ui, |ui| {
            for (path, size_bytes, _) in &entries {
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("Media");
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_ascii_uppercase();
                let mb = *size_bytes as f64 / (1024.0 * 1024.0);
                Frame::new()
                    .fill(theme::surface())
                    .stroke(Stroke::new(1.0, theme::border()))
                    .corner_radius(10)
                    .inner_margin(Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let ico = if ext == "M4A" || ext == "MP3" || ext == "OPUS" {
                                icon::HEADPHONES
                            } else {
                                icon::PLAY
                            };
                            theme::draw_icon(ui, ico, 18.0, theme::yt_blue());
                            ui.add_space(6.0);
                            ui.vertical(|ui| {
                                ui.set_max_width((ui.available_width() - 165.0).max(120.0));
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(name)
                                            .font(theme::medium(13.5))
                                            .color(theme::text()),
                                    )
                                    .truncate(),
                                );
                                ui.label(
                                    RichText::new(format!("{ext} · {mb:.1} MB"))
                                        .font(theme::regular(11.5))
                                        .color(theme::text_dim()),
                                );
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(icon::TRASH_2.to_string())
                                                .font(theme::icon_font(14.0))
                                                .color(theme::text_dim()),
                                        )
                                        .fill(theme::chip())
                                        .corner_radius(16),
                                    )
                                    .on_hover_text(crate::i18n::t("pages.downloads.delete_file_tip"))
                                    .clicked()
                                {
                                    delete_path = Some(path.clone());
                                }
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(format!(
                                                "{}  {}",
                                                icon::PLAY,
                                                crate::i18n::t("common.play")
                                            ))
                                            .font(theme::semibold(12.5))
                                            .color(Color32::from_rgb(15, 15, 15)),
                                        )
                                        .fill(Color32::from_rgb(241, 241, 241))
                                        .corner_radius(16),
                                    )
                                    .clicked()
                                {
                                    play_path = Some(path.clone());
                                }
                            });
                        });
                    });
                ui.add_space(6.0);
            }
        });

        if let Some(p) = play_path {
            self.open_local_file(&p);
        } else if let Some(p) = delete_path {
            match std::fs::remove_file(&p) {
                Ok(()) => self.toast(crate::i18n::t("pages.downloads.deleted_toast")),
                Err(e) => {
                    let err = e.to_string();
                    self.last_error = Some(crate::i18n::tf(
                        "pages.downloads.delete_failed",
                        &[("err", &err)],
                    ));
                }
            }
        }
    }
}
