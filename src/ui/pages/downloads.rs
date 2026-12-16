use egui::{
    Align, Align2, Color32, CursorIcon, Frame, Layout, Margin, Rect, RichText, ScrollArea, Sense,
    Stroke, Vec2, pos2,
};

use crate::backend::Request;
use crate::i18n;
use crate::theme::{self, icon};
use crate::ui::YtApp;
use crate::ui::state::{DownloadModalTarget, DownloadState};
use crate::ytdlp::{
    DownloadOptions, estimate_bytes_for_duration, format_download_size,
};

const PRESET_HEIGHTS: &[u32] = &[2160, 1440, 1080, 720, 480, 360];

fn resolution_label(height: u32) -> String {
    match height {
        2160 => "2160p 4K".to_owned(),
        1440 => "1440p QHD".to_owned(),
        1080 => "1080p HD".to_owned(),
        720 => "720p HD".to_owned(),
        h => format!("{h}p"),
    }
}

fn short_res_label(height: u32) -> String {
    if height >= 2160 {
        "4K".to_owned()
    } else {
        format!("{height}p")
    }
}

fn format_duration_short(secs: f64) -> String {
    if secs <= 0.0 || !secs.is_finite() {
        return String::new();
    }
    let total = secs as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

fn draw_checkbox_row(ui: &mut egui::Ui, checked: &mut bool, label: &str, enabled: bool) {
    let text_col = if enabled {
        theme::text()
    } else {
        theme::text_dim().gamma_multiply(0.55)
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), Sense::click());
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if enabled && resp.clicked() {
        *checked = !*checked;
    }
    let box_rect = Rect::from_center_size(
        pos2(rect.left() + 10.0, rect.center().y),
        Vec2::splat(16.0),
    );
    let box_fill = if *checked && enabled {
        theme::yt_blue()
    } else if enabled && resp.hovered() {
        theme::chip_hover()
    } else {
        theme::chip()
    };
    ui.painter().rect_filled(box_rect, 4.0, box_fill);
    ui.painter().rect_stroke(
        box_rect,
        4.0,
        Stroke::new(
            1.0,
            if *checked && enabled {
                theme::yt_blue()
            } else {
                theme::border()
            },
        ),
        egui::StrokeKind::Inside,
    );
    if *checked {
        theme::draw_icon_centered(
            ui.painter(),
            box_rect.center(),
            icon::CHECK,
            11.0,
            if enabled {
                theme::on_accent()
            } else {
                theme::text_dim()
            },
        );
    }
    ui.painter().text(
        pos2(rect.left() + 26.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        theme::regular(12.5),
        text_col,
    );
}

fn draw_icon_pill(
    ui: &mut egui::Ui,
    ico: char,
    color: Color32,
    hover_tip: &str,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let fill = if resp.hovered() {
        theme::chip_hover()
    } else {
        theme::chip()
    };
    ui.painter().rect_filled(rect, 14.0, fill);
    theme::draw_icon_centered(ui.painter(), rect.center(), ico, 13.5, color);
    resp.on_hover_text(hover_tip).clicked()
}

impl YtApp {
    pub(in crate::ui) fn draw_download_modal(&mut self, ctx: &egui::Context) {
        if self.download_modal.is_none() {
            return;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.download_modal = None;
            return;
        }

        let is_batch = matches!(
            self.download_modal.as_ref().map(|m| &m.target),
            Some(DownloadModalTarget::Batch { .. })
        );
        let modal_title = if is_batch {
            i18n::t("pages.downloads.modal_batch_title")
        } else {
            i18n::t("pages.downloads.modal_title")
        };
        let modal_w = if is_batch { 540.0 } else { 440.0 };

        let mut open = true;
        let mut close_now = false;
        let mut confirm_single: Option<(String, String, DownloadOptions, Option<u64>)> = None;
        let mut confirm_batch: Option<(String, Vec<(String, String, Option<u64>)>, DownloadOptions)> =
            None;
        let mut resolve_batch_input: Option<String> = None;

        egui::Window::new(modal_title)
            .id(egui::Id::unique("download_options_modal"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(modal_w, if is_batch { 530.0 } else { 450.0 }))
            .frame(
                Frame::new()
                    .fill(theme::surface())
                    .stroke(Stroke::new(1.0, theme::border()))
                    .corner_radius(14)
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 8],
                        blur: 24,
                        spread: 2,
                        color: Color32::from_black_alpha(175),
                    })
                    .inner_margin(Margin::same(16)),
            )
            .show(ctx, |ui| {
                let Some(modal) = self.download_modal.as_mut() else {
                    return;
                };

                // Header subtitle (video title or batch heading)
                match &modal.target {
                    DownloadModalTarget::Single {
                        title,
                        duration_secs,
                        ..
                    } => {
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(title)
                                        .font(theme::medium(13.0))
                                        .color(theme::text()),
                                )
                                .truncate(),
                            );
                        });
                        let dur_txt = format_duration_short(*duration_secs);
                        if !dur_txt.is_empty() {
                            ui.label(
                                RichText::new(dur_txt)
                                    .font(theme::regular(11.5))
                                    .color(theme::text_dim()),
                            );
                        }
                    }
                    DownloadModalTarget::Batch { heading, items, .. } => {
                        let sel_count = items.iter().filter(|it| it.selected).count();
                        ui.horizontal(|ui| {
                            let h = if heading.is_empty() {
                                i18n::t("pages.downloads.batch_url_subtitle").to_owned()
                            } else {
                                heading.clone()
                            };
                            ui.add(
                                egui::Label::new(
                                    RichText::new(h)
                                        .font(theme::medium(13.0))
                                        .color(theme::text()),
                                )
                                .truncate(),
                            );
                            if !items.is_empty() {
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let s = sel_count.to_string();
                                    let t = items.len().to_string();
                                    ui.label(
                                        RichText::new(i18n::tf(
                                            "pages.downloads.batch_selected_count",
                                            &[("selected", &s), ("total", &t)],
                                        ))
                                        .font(theme::medium(11.5))
                                        .color(theme::yt_blue()),
                                    );
                                });
                            }
                        });
                    }
                }

                ui.add_space(10.0);

                // Mode switcher: Video + Audio (MP4) vs Audio Only (M4A)
                let seg_w = ui.available_width();
                let seg_h = 34.0;
                let (seg_rect, _) =
                    ui.allocate_exact_size(Vec2::new(seg_w, seg_h), Sense::hover());
                ui.painter().rect_filled(seg_rect, 10.0, theme::chip());
                let half_w = (seg_w - 6.0) * 0.5;
                let left_rect = Rect::from_min_size(
                    pos2(seg_rect.left() + 3.0, seg_rect.top() + 3.0),
                    Vec2::new(half_w, seg_h - 6.0),
                );
                let right_rect = Rect::from_min_size(
                    pos2(left_rect.right(), seg_rect.top() + 3.0),
                    Vec2::new(half_w, seg_h - 6.0),
                );

                for (rect, is_audio, ico, lbl) in [
                    (
                        left_rect,
                        false,
                        icon::PLAY,
                        i18n::t("pages.downloads.mode_video_audio"),
                    ),
                    (
                        right_rect,
                        true,
                        icon::HEADPHONES,
                        i18n::t("pages.downloads.mode_audio_only"),
                    ),
                ] {
                    let active = modal.audio_only == is_audio;
                    let resp = ui.interact(
                        rect,
                        ui.scope_id().with(("dl_mode", is_audio)),
                        Sense::click(),
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        modal.audio_only = is_audio;
                    }
                    if active {
                        ui.painter()
                            .rect_filled(rect, 8.0, theme::yt_blue().gamma_multiply(0.24));
                        ui.painter().rect_stroke(
                            rect,
                            8.0,
                            Stroke::new(1.0, theme::yt_blue().gamma_multiply(0.75)),
                            egui::StrokeKind::Inside,
                        );
                    } else if resp.hovered() {
                        ui.painter().rect_filled(rect, 8.0, theme::chip_hover());
                    }
                    let fg = if active { theme::text() } else { theme::text_dim() };
                    let text_galley =
                        ui.painter()
                            .layout_no_wrap(lbl.to_owned(), theme::medium(12.5), fg);
                    let total_w = 18.0 + text_galley.size().x;
                    let start_x = rect.center().x - total_w * 0.5;
                    theme::draw_icon_centered(
                        ui.painter(),
                        pos2(start_x + 7.0, rect.center().y),
                        ico,
                        13.5,
                        if active { theme::yt_blue() } else { fg },
                    );
                    ui.painter().galley(
                        pos2(
                            start_x + 18.0,
                            rect.center().y - text_galley.size().y * 0.5,
                        ),
                        text_galley,
                        fg,
                    );
                }

                ui.add_space(10.0);

                // Main body: Single format/size list OR Batch URL input + resolution chips + checklist
                let mut total_est_bytes: Option<u64> = None;

                match &mut modal.target {
                    DownloadModalTarget::Single {
                        video_id,
                        title,
                        duration_secs,
                        probe,
                        probing,
                        probe_error,
                    } => {
                        if modal.audio_only {
                            let audio_est = probe
                                .as_ref()
                                .and_then(|p| p.audio_est_bytes)
                                .or_else(|| estimate_bytes_for_duration(*duration_secs, true, 0));
                            let kbps = probe
                                .as_ref()
                                .and_then(|p| p.audio_bitrate_kbps)
                                .unwrap_or(128);
                            total_est_bytes = audio_est;
                            Frame::new()
                                .fill(theme::chip())
                                .stroke(Stroke::new(1.0, theme::yt_blue().gamma_multiply(0.55)))
                                .corner_radius(10)
                                .inner_margin(Margin::symmetric(12, 12))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        theme::draw_icon(ui, icon::HEADPHONES, 18.0, theme::yt_blue());
                                        ui.add_space(6.0);
                                        ui.vertical(|ui| {
                                            ui.label(
                                                RichText::new(i18n::t("pages.downloads.best_audio_m4a"))
                                                    .font(theme::semibold(13.0))
                                                    .color(theme::text()),
                                            );
                                            let sub = format!("~{kbps} kbps · M4A");
                                            ui.label(
                                                RichText::new(sub)
                                                    .font(theme::regular(11.5))
                                                    .color(theme::text_dim()),
                                            );
                                        });
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            let size_txt = match audio_est {
                                                Some(b) => format!("~{}", format_download_size(b)),
                                                None if *probing => {
                                                    i18n::t("pages.downloads.estimating").to_owned()
                                                }
                                                None => "—".to_owned(),
                                            };
                                            ui.label(
                                                RichText::new(size_txt)
                                                    .font(theme::semibold(13.0))
                                                    .color(theme::yt_blue()),
                                            );
                                        });
                                    });
                                });
                            ui.add_space(6.0);
                        } else {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(i18n::t("pages.downloads.choose_resolution"))
                                        .font(theme::semibold(12.5))
                                        .color(theme::text()),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if *probing {
                                        ui.label(
                                            RichText::new(i18n::t("pages.downloads.estimating"))
                                                .font(theme::regular(11.5))
                                                .color(theme::yt_blue()),
                                        );
                                    } else if probe_error.is_some() {
                                        ui.label(
                                            RichText::new(i18n::t("pages.downloads.size_approx_hint"))
                                                .font(theme::regular(11.0))
                                                .color(theme::text_dim()),
                                        );
                                    }
                                });
                            });
                            ui.add_space(4.0);

                            // Build selectable rows: probed exact tiers or fallback preset tiers
                            let rows: Vec<(u32, u32, Option<u64>)> =
                                if let Some(p) = probe.as_ref().filter(|p| !p.video_options.is_empty()) {
                                    p.video_options
                                        .iter()
                                        .map(|o| (o.height, o.fps, o.est_bytes))
                                        .collect()
                                } else {
                                    PRESET_HEIGHTS
                                        .iter()
                                        .map(|&h| {
                                            (
                                                h,
                                                30,
                                                estimate_bytes_for_duration(*duration_secs, false, h),
                                            )
                                        })
                                        .collect()
                                };

                            ScrollArea::vertical()
                                .id_salt("dl_single_res_list")
                                .max_height(188.0)
                                .show(ui, |ui| {
                                    for (h, fps, est) in &rows {
                                        let selected = modal.selected_height == *h;
                                        if selected {
                                            total_est_bytes = *est;
                                        }
                                        let (rect, resp) = ui.allocate_exact_size(
                                            Vec2::new(ui.available_width(), 34.0),
                                            Sense::click(),
                                        );
                                        if resp.hovered() {
                                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                        }
                                        if resp.clicked() {
                                            modal.selected_height = *h;
                                            total_est_bytes = *est;
                                        }
                                        let fill = if selected {
                                            theme::yt_blue().gamma_multiply(0.18)
                                        } else if resp.hovered() {
                                            theme::chip_hover()
                                        } else {
                                            theme::chip()
                                        };
                                        ui.painter().rect_filled(rect, 8.0, fill);
                                        if selected {
                                            ui.painter().rect_stroke(
                                                rect,
                                                8.0,
                                                Stroke::new(1.0, theme::yt_blue().gamma_multiply(0.65)),
                                                egui::StrokeKind::Inside,
                                            );
                                        }
                                        // Radio / check indicator
                                        let dot_c = pos2(rect.left() + 16.0, rect.center().y);
                                        if selected {
                                            ui.painter().circle_filled(dot_c, 7.0, theme::yt_blue());
                                            theme::draw_icon_centered(
                                                ui.painter(),
                                                dot_c,
                                                icon::CHECK,
                                                9.5,
                                                theme::on_accent(),
                                            );
                                        } else {
                                            ui.painter().circle_stroke(
                                                dot_c,
                                                6.5,
                                                Stroke::new(1.4, theme::text_dim()),
                                            );
                                        }
                                        let mut lbl = resolution_label(*h);
                                        if *fps >= 50 {
                                            lbl.push_str(&format!(" · {fps}fps"));
                                        }
                                        ui.painter().text(
                                            pos2(rect.left() + 32.0, rect.center().y),
                                            Align2::LEFT_CENTER,
                                            &lbl,
                                            if selected {
                                                theme::semibold(12.5)
                                            } else {
                                                theme::medium(12.5)
                                            },
                                            theme::text(),
                                        );
                                        let size_str = match est {
                                            Some(b) => format!("~{}", format_download_size(*b)),
                                            None if *probing => "...".to_owned(),
                                            None => "—".to_owned(),
                                        };
                                        ui.painter().text(
                                            pos2(rect.right() - 12.0, rect.center().y),
                                            Align2::RIGHT_CENTER,
                                            &size_str,
                                            theme::medium(12.0),
                                            if selected {
                                                theme::yt_blue()
                                            } else {
                                                theme::text_dim()
                                            },
                                        );
                                        ui.add_space(4.0);
                                    }
                                });
                            if total_est_bytes.is_none() {
                                total_est_bytes = rows
                                    .iter()
                                    .find(|(h, _, _)| *h <= modal.selected_height)
                                    .and_then(|(_, _, e)| *e);
                            }
                        }

                        // Extra options
                        ui.add_space(6.0);
                        draw_checkbox_row(
                            ui,
                            &mut modal.embed_subs,
                            i18n::t("pages.downloads.embed_subs"),
                            !modal.audio_only,
                        );
                        draw_checkbox_row(
                            ui,
                            &mut modal.embed_thumbnail,
                            i18n::t("pages.downloads.embed_thumbnail"),
                            true,
                        );

                        // Capture confirmation data
                        let opts = DownloadOptions {
                            audio_only: modal.audio_only,
                            max_height: modal.selected_height,
                            embed_subs: !modal.audio_only && modal.embed_subs,
                            embed_thumbnail: modal.embed_thumbnail,
                        };
                        let cap_vid = video_id.clone();
                        let cap_title = title.clone();
                        let cap_est = total_est_bytes;

                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if let Some(b) = cap_est {
                                ui.label(
                                    RichText::new(i18n::tf(
                                        "pages.downloads.est_size_label",
                                        &[("size", &format!("~{}", format_download_size(b)))],
                                    ))
                                    .font(theme::medium(12.0))
                                    .color(theme::text_dim()),
                                );
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let dl_btn_txt = format!(
                                    "{}  {}",
                                    icon::DOWNLOAD,
                                    i18n::t("common.download")
                                );
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(dl_btn_txt)
                                                .font(theme::semibold(12.5))
                                                .color(theme::on_accent()),
                                        )
                                        .fill(theme::yt_blue())
                                        .corner_radius(18)
                                        .min_size(Vec2::new(112.0, 34.0)),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    confirm_single = Some((cap_vid, cap_title, opts, cap_est));
                                    close_now = true;
                                }
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(i18n::t("common.cancel"))
                                                .font(theme::medium(12.5))
                                                .color(theme::text()),
                                        )
                                        .fill(theme::chip())
                                        .corner_radius(18)
                                        .min_size(Vec2::new(76.0, 34.0)),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    close_now = true;
                                }
                            });
                        });
                    }
                    DownloadModalTarget::Batch {
                        heading,
                        items,
                        url_input,
                        resolving,
                        resolve_error,
                        search_filter,
                    } => {
                        // Resolution chips when Video+Audio
                        if !modal.audio_only {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new(i18n::t("pages.downloads.resolution_label"))
                                        .font(theme::semibold(12.0))
                                        .color(theme::text_dim()),
                                );
                                for &h in PRESET_HEIGHTS {
                                    let active = modal.selected_height == h;
                                    let resp = ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(short_res_label(h))
                                                    .font(theme::medium(11.5))
                                                    .color(if active {
                                                        theme::on_accent()
                                                    } else {
                                                        theme::text()
                                                    }),
                                            )
                                            .fill(if active {
                                                theme::yt_blue()
                                            } else {
                                                theme::chip()
                                            })
                                            .corner_radius(14)
                                            .min_size(Vec2::new(0.0, 26.0)),
                                        )
                                        .on_hover_cursor(CursorIcon::PointingHand);
                                    if resp.clicked() {
                                        modal.selected_height = h;
                                    }
                                }
                            });
                            ui.add_space(6.0);
                        }

                        // Paste URLs / Playlist URL bar
                        ui.horizontal(|ui| {
                            let input_w = (ui.available_width() - 96.0).max(160.0);
                            Frame::new()
                                .fill(theme::chip())
                                .stroke(Stroke::new(1.0, theme::border()))
                                .corner_radius(8)
                                .inner_margin(Margin::symmetric(8, 5))
                                .show(ui, |ui| {
                                    ui.set_width(input_w);
                                    let resp = ui.add(
                                        egui::TextEdit::singleline(url_input)
                                            .hint_text(i18n::t("pages.downloads.batch_url_hint"))
                                            .frame(Frame::NONE)
                                            .desired_width(input_w)
                                            .font(theme::regular(12.0)),
                                    );
                                    if resp.lost_focus()
                                        && ui.input(|i| i.key_pressed(egui::Key::Enter))
                                        && !url_input.trim().is_empty()
                                        && !*resolving
                                    {
                                        resolve_batch_input = Some(url_input.clone());
                                    }
                                });
                            let load_lbl = if *resolving {
                                i18n::t("common.loading")
                            } else {
                                i18n::t("pages.downloads.batch_add_urls_btn")
                            };
                            if ui
                                .add_enabled(
                                    !*resolving && !url_input.trim().is_empty(),
                                    egui::Button::new(
                                        RichText::new(load_lbl)
                                            .font(theme::medium(12.0))
                                            .color(theme::text()),
                                    )
                                    .fill(theme::chip_hover())
                                    .corner_radius(8)
                                    .min_size(Vec2::new(82.0, 30.0)),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                resolve_batch_input = Some(url_input.clone());
                            }
                        });
                        if let Some(err) = resolve_error.as_deref() {
                            ui.label(
                                RichText::new(err)
                                    .font(theme::regular(11.5))
                                    .color(Color32::from_rgb(240, 100, 100)),
                            );
                        }
                        ui.add_space(6.0);

                        // Select all / deselect all + filter when items exist
                        if !items.is_empty() {
                            ui.horizontal(|ui| {
                                let fw = (ui.available_width() - 176.0).max(110.0);
                                Frame::new()
                                    .fill(theme::chip())
                                    .corner_radius(8)
                                    .inner_margin(Margin::symmetric(8, 3))
                                    .show(ui, |ui| {
                                        ui.set_width(fw);
                                        ui.add(
                                            egui::TextEdit::singleline(search_filter)
                                                .hint_text(i18n::t("pages.downloads.filter_placeholder"))
                                                .frame(Frame::NONE)
                                                .desired_width(fw)
                                                .font(theme::regular(11.5)),
                                        );
                                    });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(i18n::t("pages.downloads.select_none"))
                                                    .font(theme::medium(11.0))
                                                    .color(theme::text_dim()),
                                            )
                                            .fill(theme::chip())
                                            .corner_radius(12),
                                        )
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        for it in items.iter_mut() {
                                            it.selected = false;
                                        }
                                    }
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(i18n::t("pages.downloads.select_all"))
                                                    .font(theme::medium(11.0))
                                                    .color(theme::text()),
                                            )
                                            .fill(theme::chip())
                                            .corner_radius(12),
                                        )
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        for it in items.iter_mut() {
                                            it.selected = true;
                                        }
                                    }
                                });
                            });
                            ui.add_space(4.0);
                        }

                        // Batch video list with per-item size estimates
                        let filter_lc = search_filter.trim().to_ascii_lowercase();
                        let mut sum_bytes: u64 = 0;
                        let mut any_est = false;
                        let mut selected_list: Vec<(String, String, Option<u64>)> = Vec::new();
                        for it in items.iter() {
                            if it.selected {
                                let est = estimate_bytes_for_duration(
                                    it.duration_secs,
                                    modal.audio_only,
                                    modal.selected_height,
                                );
                                if let Some(b) = est {
                                    sum_bytes = sum_bytes.saturating_add(b);
                                    any_est = true;
                                }
                                selected_list.push((it.video_id.clone(), it.title.clone(), est));
                            }
                        }
                        total_est_bytes = any_est.then_some(sum_bytes);
                        let confirm_count = selected_list.len();
                        let can_confirm = confirm_count > 0;

                        Frame::new()
                            .fill(theme::chip().gamma_multiply(0.55))
                            .stroke(Stroke::new(1.0, theme::border()))
                            .corner_radius(10)
                            .inner_margin(Margin::same(6))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                if items.is_empty() {
                                    ui.set_min_height(145.0);
                                    ui.vertical_centered(|ui| {
                                        ui.add_space(42.0);
                                        ui.label(
                                            RichText::new(i18n::t("pages.downloads.batch_empty_hint"))
                                                .font(theme::regular(12.0))
                                                .color(theme::text_dim()),
                                        );
                                    });
                                } else {
                                    ScrollArea::vertical()
                                        .id_salt("dl_batch_items_scroll")
                                        .max_height(165.0)
                                        .show(ui, |ui| {
                                            for it in items.iter_mut() {
                                                if !filter_lc.is_empty()
                                                    && !it
                                                        .title
                                                        .to_ascii_lowercase()
                                                        .contains(&filter_lc)
                                                    && !it
                                                        .channel
                                                        .to_ascii_lowercase()
                                                        .contains(&filter_lc)
                                                {
                                                    continue;
                                                }
                                                let est = estimate_bytes_for_duration(
                                                    it.duration_secs,
                                                    modal.audio_only,
                                                    modal.selected_height,
                                                );
                                                let (rect, resp) = ui.allocate_exact_size(
                                                    Vec2::new(ui.available_width(), 30.0),
                                                    Sense::click(),
                                                );
                                                if resp.hovered() {
                                                    ui.ctx()
                                                        .set_cursor_icon(CursorIcon::PointingHand);
                                                    ui.painter().rect_filled(
                                                        rect,
                                                        6.0,
                                                        theme::chip_hover().gamma_multiply(0.65),
                                                    );
                                                }
                                                if resp.clicked() {
                                                    it.selected = !it.selected;
                                                }
                                                let box_r = Rect::from_center_size(
                                                    pos2(rect.left() + 12.0, rect.center().y),
                                                    Vec2::splat(15.0),
                                                );
                                                ui.painter().rect_filled(
                                                    box_r,
                                                    4.0,
                                                    if it.selected {
                                                        theme::yt_blue()
                                                    } else {
                                                        theme::surface()
                                                    },
                                                );
                                                ui.painter().rect_stroke(
                                                    box_r,
                                                    4.0,
                                                    Stroke::new(
                                                        1.0,
                                                        if it.selected {
                                                            theme::yt_blue()
                                                        } else {
                                                            theme::border()
                                                        },
                                                    ),
                                                    egui::StrokeKind::Inside,
                                                );
                                                if it.selected {
                                                    theme::draw_icon_centered(
                                                        ui.painter(),
                                                        box_r.center(),
                                                        icon::CHECK,
                                                        10.0,
                                                        theme::on_accent(),
                                                    );
                                                }
                                                let right_meta = match (
                                                    format_duration_short(it.duration_secs),
                                                    est,
                                                ) {
                                                    (d, Some(b)) if !d.is_empty() => {
                                                        format!("{d} · ~{}", format_download_size(b))
                                                    }
                                                    (_, Some(b)) => {
                                                        format!("~{}", format_download_size(b))
                                                    }
                                                    (d, None) => d,
                                                };
                                                let right_w = if right_meta.is_empty() {
                                                    10.0
                                                } else {
                                                    let g = ui.painter().layout_no_wrap(
                                                        right_meta.clone(),
                                                        theme::regular(11.0),
                                                        theme::text_dim(),
                                                    );
                                                    let w = g.size().x + 14.0;
                                                    ui.painter().galley(
                                                        pos2(
                                                            rect.right() - g.size().x - 8.0,
                                                            rect.center().y - g.size().y * 0.5,
                                                        ),
                                                        g,
                                                        theme::text_dim(),
                                                    );
                                                    w
                                                };
                                                let title_max_w =
                                                    (rect.width() - 34.0 - right_w).max(80.0);
                                                let mut title_job = egui::text::LayoutJob::single_section(
                                                    it.title.clone(),
                                                    egui::TextFormat {
                                                        font_id: theme::regular(12.0),
                                                        color: if it.selected {
                                                            theme::text()
                                                        } else {
                                                            theme::text_dim()
                                                        },
                                                        ..Default::default()
                                                    },
                                                );
                                                title_job.wrap = egui::text::TextWrapping {
                                                    max_width: title_max_w,
                                                    max_rows: 1,
                                                    break_anywhere: true,
                                                    overflow_character: Some('…'),
                                                };
                                                let tg = ui.painter().layout_job(title_job);
                                                ui.painter().galley(
                                                    pos2(
                                                        rect.left() + 28.0,
                                                        rect.center().y - tg.size().y * 0.5,
                                                    ),
                                                    tg,
                                                    theme::text(),
                                                );
                                            }
                                        });
                                }
                            });

                        // Extra options
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.allocate_ui_with_layout(
                                Vec2::new(ui.available_width() * 0.5, 28.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    draw_checkbox_row(
                                        ui,
                                        &mut modal.embed_subs,
                                        i18n::t("pages.downloads.embed_subs"),
                                        !modal.audio_only,
                                    );
                                },
                            );
                            ui.allocate_ui_with_layout(
                                Vec2::new(ui.available_width(), 28.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    draw_checkbox_row(
                                        ui,
                                        &mut modal.embed_thumbnail,
                                        i18n::t("pages.downloads.embed_thumbnail"),
                                        true,
                                    );
                                },
                            );
                        });

                        let opts = DownloadOptions {
                            audio_only: modal.audio_only,
                            max_height: modal.selected_height,
                            embed_subs: !modal.audio_only && modal.embed_subs,
                            embed_thumbnail: modal.embed_thumbnail,
                        };
                        let cap_heading = heading.clone();

                        ui.add_space(8.0);
                        ui.separator();
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if let Some(b) = total_est_bytes {
                                ui.label(
                                    RichText::new(i18n::tf(
                                        "pages.downloads.est_total_label",
                                        &[("size", &format!("~{}", format_download_size(b)))],
                                    ))
                                    .font(theme::medium(12.0))
                                    .color(theme::text_dim()),
                                );
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let count_s = confirm_count.to_string();
                                let btn_lbl = format!(
                                    "{}  {}",
                                    icon::DOWNLOAD,
                                    i18n::tf(
                                        "pages.downloads.queue_n_btn",
                                        &[("count", &count_s)],
                                    )
                                );
                                if ui
                                    .add_enabled(
                                        can_confirm,
                                        egui::Button::new(
                                            RichText::new(btn_lbl)
                                                .font(theme::semibold(12.5))
                                                .color(if can_confirm {
                                                    theme::on_accent()
                                                } else {
                                                    theme::text_dim()
                                                }),
                                        )
                                        .fill(if can_confirm {
                                            theme::yt_blue()
                                        } else {
                                            theme::chip()
                                        })
                                        .corner_radius(18)
                                        .min_size(Vec2::new(132.0, 34.0)),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    confirm_batch = Some((cap_heading, selected_list, opts));
                                    close_now = true;
                                }
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(i18n::t("common.cancel"))
                                                .font(theme::medium(12.5))
                                                .color(theme::text()),
                                        )
                                        .fill(theme::chip())
                                        .corner_radius(18)
                                        .min_size(Vec2::new(76.0, 34.0)),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    close_now = true;
                                }
                            });
                        });
                    }
                }
            });

        if let Some(raw) = resolve_batch_input {
            if let Some(modal) = self.download_modal.as_mut() {
                if let DownloadModalTarget::Batch {
                    ref mut resolving,
                    ref mut resolve_error,
                    ..
                } = modal.target
                {
                    *resolving = true;
                    *resolve_error = None;
                }
            }
            let _ = self
                .backend
                .tx
                .send(Request::ResolveBatchDownload { raw_input: raw });
        }

        if let Some((vid, title, opts, est)) = confirm_single {
            self.download_embed_subs = opts.embed_subs;
            self.download_embed_thumbnail = opts.embed_thumbnail;
            self.enqueue_download(vid, title, opts, est, None, true);
        } else if let Some((heading, list, opts)) = confirm_batch {
            self.download_embed_subs = opts.embed_subs;
            self.download_embed_thumbnail = opts.embed_thumbnail;
            let batch_lbl = (!heading.is_empty()).then_some(heading);
            let count = list.len();
            for (vid, title, est) in list {
                self.enqueue_download(vid, title, opts.clone(), est, batch_lbl.clone(), false);
            }
            if count > 0 {
                let c = count.to_string();
                let key = if count == 1 {
                    "pages.playlists.queued_download_one"
                } else {
                    "pages.playlists.queued_download_many"
                };
                self.toast(i18n::tf(key, &[("count", &c)]));
            }
        }

        if !open || close_now {
            self.download_modal = None;
        }
    }

    pub(in crate::ui) fn draw_downloads_page(&mut self, ui: &mut egui::Ui) {
        let dir = self.effective_download_dir();
        ui.horizontal(|ui| {
            ui.label(RichText::new(i18n::t("nav.downloads")).font(theme::bold(20.0)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(format!(
                                "{}  {}",
                                icon::FOLDER_OPEN,
                                i18n::t("common.open_folder")
                            ))
                            .font(theme::medium(12.5)),
                        )
                        .fill(theme::chip())
                        .corner_radius(18),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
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
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(format!(
                                "{}  {}",
                                icon::LIST_PLUS,
                                i18n::t("pages.downloads.batch_btn")
                            ))
                            .font(theme::semibold(12.5))
                            .color(theme::on_accent()),
                        )
                        .fill(theme::yt_blue())
                        .corner_radius(18),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    self.open_batch_url_download_modal();
                }
            });
        });
        ui.label(
            RichText::new(dir.display().to_string())
                .font(theme::regular(12.0))
                .color(theme::text_dim()),
        );
        ui.add_space(12.0);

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
                .inner_margin(Margin::same(24))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| {
                        theme::draw_icon(ui, icon::DOWNLOAD, 30.0, theme::text_dim());
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(i18n::t("pages.downloads.empty_title"))
                                .font(theme::semibold(15.0))
                                .color(theme::text()),
                        );
                        ui.label(
                            RichText::new(i18n::t("pages.downloads.empty_sub"))
                                .font(theme::regular(12.5))
                                .color(theme::text_dim()),
                        );
                    });
                });
            return;
        }

        let mut pause_id: Option<u64> = None;
        let mut resume_id: Option<u64> = None;
        let mut cancel_id: Option<u64> = None;
        let mut pause_all = false;
        let mut resume_all = false;
        let mut clear_finished = false;
        let mut new_concurrency: Option<usize> = None;
        let mut play_path: Option<std::path::PathBuf> = None;
        let mut delete_path: Option<std::path::PathBuf> = None;

        ScrollArea::vertical()
            .id_salt("downloads_scroll")
            .wheel_scroll_multiplier(Vec2::new(1.0, 2.4))
            .show(ui, |ui| {
                if !self.active_downloads.is_empty() {
                    let dl_total = self.active_downloads.len();
                    let running_n = self
                        .active_downloads
                        .iter()
                        .filter(|d| d.state == DownloadState::Downloading)
                        .count();
                    let queued_n = self
                        .active_downloads
                        .iter()
                        .filter(|d| d.state == DownloadState::Queued)
                        .count();
                    let paused_n = self
                        .active_downloads
                        .iter()
                        .filter(|d| d.state == DownloadState::Paused)
                        .count();
                    let finished_n = self
                        .active_downloads
                        .iter()
                        .filter(|d| {
                            matches!(d.state, DownloadState::Completed | DownloadState::Failed)
                        })
                        .count();

                    ui.horizontal_wrapped(|ui| {
                        let count_s = dl_total.to_string();
                        ui.label(
                            RichText::new(i18n::tf(
                                "pages.downloads.queue_count",
                                &[("count", &count_s)],
                            ))
                            .font(theme::semibold(15.0))
                            .color(theme::text()),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if finished_n > 0
                                && ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(i18n::t("pages.downloads.clear_finished"))
                                                .font(theme::medium(11.5))
                                                .color(theme::text_dim()),
                                        )
                                        .fill(theme::chip())
                                        .corner_radius(14),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                            {
                                clear_finished = true;
                            }
                            if paused_n > 0
                                && ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(format!(
                                                "{}  {}",
                                                icon::PLAY,
                                                i18n::t("pages.downloads.resume_all")
                                            ))
                                            .font(theme::medium(11.5))
                                            .color(theme::text()),
                                        )
                                        .fill(theme::chip())
                                        .corner_radius(14),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                            {
                                resume_all = true;
                            }
                            if (running_n > 0 || queued_n > 0)
                                && ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(format!(
                                                "{}  {}",
                                                icon::PAUSE,
                                                i18n::t("pages.downloads.pause_all")
                                            ))
                                            .font(theme::medium(11.5))
                                            .color(theme::text()),
                                        )
                                        .fill(theme::chip())
                                        .corner_radius(14),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                            {
                                pause_all = true;
                            }
                            // Concurrent slots toggle (1 / 2 / 3)
                            for c in [3usize, 2, 1] {
                                let active = self.download_concurrency == c;
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(format!("{c}x"))
                                                .font(theme::medium(11.0))
                                                .color(if active {
                                                    theme::on_accent()
                                                } else {
                                                    theme::text_dim()
                                                }),
                                        )
                                        .fill(if active {
                                            theme::yt_blue()
                                        } else {
                                            theme::chip()
                                        })
                                        .corner_radius(12)
                                        .min_size(Vec2::new(28.0, 22.0)),
                                    )
                                    .on_hover_text(i18n::t("pages.downloads.concurrency_tip"))
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    new_concurrency = Some(c);
                                }
                            }
                            ui.label(
                                RichText::new(i18n::t("pages.downloads.parallel_label"))
                                    .font(theme::regular(11.5))
                                    .color(theme::text_dim()),
                            );
                        });
                    });
                    ui.add_space(6.0);

                    for dl in &self.active_downloads {
                        let kind = if dl.audio_only {
                            i18n::t("pages.downloads.m4a_audio").to_owned()
                        } else {
                            format!(
                                "{} · {}",
                                i18n::t("pages.downloads.mp4_video"),
                                short_res_label(dl.max_height)
                            )
                        };
                        let ico = if dl.audio_only {
                            icon::HEADPHONES
                        } else {
                            icon::DOWNLOAD
                        };
                        let accent = match dl.state {
                            DownloadState::Downloading => theme::yt_blue(),
                            DownloadState::Queued => theme::text_dim(),
                            DownloadState::Paused => Color32::from_rgb(245, 180, 65),
                            DownloadState::Failed => Color32::from_rgb(235, 92, 92),
                            DownloadState::Completed => Color32::from_rgb(76, 195, 118),
                        };

                        Frame::new()
                            .fill(theme::surface())
                            .stroke(Stroke::new(1.0, theme::border()))
                            .corner_radius(10)
                            .inner_margin(Margin::symmetric(14, 10))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    theme::draw_icon(ui, ico, 18.0, accent);
                                    ui.add_space(6.0);
                                    ui.vertical(|ui| {
                                        ui.set_max_width((ui.available_width() - 145.0).max(140.0));
                                        ui.horizontal(|ui| {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&dl.title)
                                                        .font(theme::medium(13.5))
                                                        .color(theme::text()),
                                                )
                                                .truncate(),
                                            );
                                        });
                                        let mut meta = vec![kind];
                                        if dl.embed_subs {
                                            meta.push("SUB".to_owned());
                                        }
                                        if dl.embed_thumbnail {
                                            meta.push("THUMB".to_owned());
                                        }
                                        if let Some(ref b) = dl.batch_label {
                                            meta.push(b.clone());
                                        }
                                        if let Some(ref err) = dl.error {
                                            meta.push(err.clone());
                                        } else {
                                            meta.push(dl.status.clone());
                                        }
                                        if !dl.downloaded_size.is_empty()
                                            && !dl.total_size.is_empty()
                                        {
                                            meta.push(format!(
                                                "{} / {}",
                                                dl.downloaded_size, dl.total_size
                                            ));
                                        } else if !dl.total_size.is_empty() {
                                            meta.push(dl.total_size.clone());
                                        }
                                        if !dl.speed.is_empty() {
                                            meta.push(dl.speed.clone());
                                        }
                                        if !dl.eta.is_empty() {
                                            meta.push(format!("ETA {}", dl.eta));
                                        }
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(meta.join(" · "))
                                                    .font(theme::regular(11.5))
                                                    .color(if dl.state == DownloadState::Failed {
                                                        accent
                                                    } else {
                                                        theme::text_dim()
                                                    }),
                                            )
                                            .truncate(),
                                        );
                                    });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if draw_icon_pill(
                                            ui,
                                            icon::X,
                                            theme::text_dim(),
                                            if dl.state == DownloadState::Completed {
                                                i18n::t("pages.downloads.dismiss_tip")
                                            } else {
                                                i18n::t("pages.downloads.cancel_tip")
                                            },
                                        ) {
                                            cancel_id = Some(dl.id);
                                        }
                                        match dl.state {
                                            DownloadState::Downloading | DownloadState::Queued => {
                                                if draw_icon_pill(
                                                    ui,
                                                    icon::PAUSE,
                                                    theme::text(),
                                                    i18n::t("pages.downloads.pause_tip"),
                                                ) {
                                                    pause_id = Some(dl.id);
                                                }
                                            }
                                            DownloadState::Paused => {
                                                if draw_icon_pill(
                                                    ui,
                                                    icon::PLAY,
                                                    accent,
                                                    i18n::t("pages.downloads.resume_tip"),
                                                ) {
                                                    resume_id = Some(dl.id);
                                                }
                                            }
                                            DownloadState::Failed => {
                                                if draw_icon_pill(
                                                    ui,
                                                    icon::HISTORY,
                                                    accent,
                                                    i18n::t("pages.downloads.retry_tip"),
                                                ) {
                                                    resume_id = Some(dl.id);
                                                }
                                            }
                                            DownloadState::Completed => {
                                                if let Some(ref p) = dl.output_path {
                                                    if p.is_file()
                                                        && draw_icon_pill(
                                                            ui,
                                                            icon::PLAY,
                                                            accent,
                                                            i18n::t("common.play"),
                                                        )
                                                    {
                                                        play_path = Some(p.clone());
                                                    }
                                                }
                                            }
                                        }
                                        ui.add_space(4.0);
                                        let pct_text = match dl.state {
                                            DownloadState::Queued => {
                                                i18n::t("pages.downloads.status_queued").to_owned()
                                            }
                                            DownloadState::Paused => {
                                                format!("{:.0}%", dl.percent * 100.0)
                                            }
                                            DownloadState::Completed => "100%".to_owned(),
                                            DownloadState::Failed => "!".to_owned(),
                                            DownloadState::Downloading => {
                                                format!("{:.0}%", dl.percent * 100.0)
                                            }
                                        };
                                        ui.label(
                                            RichText::new(pct_text)
                                                .font(theme::semibold(12.5))
                                                .color(accent),
                                        );
                                    });
                                });
                                ui.add_space(6.0);
                                let (bar_rect, _) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 5.0),
                                    Sense::hover(),
                                );
                                ui.painter().rect_filled(bar_rect, 2.5, theme::chip());
                                let frac = match dl.state {
                                    DownloadState::Queued => 0.0,
                                    DownloadState::Completed => 1.0,
                                    _ => dl.percent.clamp(0.0, 1.0),
                                };
                                if frac > 0.0 || dl.state == DownloadState::Downloading {
                                    let fill_w = (bar_rect.width() * frac.max(0.02)).max(6.0);
                                    let fill_rect = Rect::from_min_size(
                                        bar_rect.min,
                                        Vec2::new(fill_w, bar_rect.height()),
                                    );
                                    ui.painter().rect_filled(fill_rect, 2.5, accent);
                                }
                            });
                        ui.add_space(6.0);
                    }
                    ui.add_space(10.0);
                }

                if !entries.is_empty() {
                    let total_disk_bytes: u64 = entries.iter().map(|(_, s, _)| *s).sum();
                    ui.horizontal(|ui| {
                        let count_s = entries.len().to_string();
                        ui.label(
                            RichText::new(i18n::tf(
                                "pages.downloads.saved_files_count",
                                &[("count", &count_s)],
                            ))
                            .font(theme::semibold(15.0))
                            .color(theme::text()),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format_download_size(total_disk_bytes))
                                    .font(theme::regular(12.0))
                                    .color(theme::text_dim()),
                            );
                        });
                    });
                    ui.add_space(6.0);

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
                                            RichText::new(format!(
                                                "{ext} · {}",
                                                format_download_size(*size_bytes)
                                            ))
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
                                            .on_hover_text(i18n::t(
                                                "pages.downloads.delete_file_tip",
                                            ))
                                            .on_hover_cursor(CursorIcon::PointingHand)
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
                                                        i18n::t("common.play")
                                                    ))
                                                    .font(theme::semibold(12.5))
                                                    .color(Color32::from_rgb(15, 15, 15)),
                                                )
                                                .fill(Color32::from_rgb(241, 241, 241))
                                                .corner_radius(16),
                                            )
                                            .on_hover_cursor(CursorIcon::PointingHand)
                                            .clicked()
                                        {
                                            play_path = Some(path.clone());
                                        }
                                    });
                                });
                            });
                        ui.add_space(6.0);
                    }
                }
            });

        if let Some(c) = new_concurrency {
            self.download_concurrency = c;
            self.pump_download_queue();
        }
        if pause_all {
            self.pause_all_downloads();
        } else if resume_all {
            self.resume_all_downloads();
        } else if clear_finished {
            self.clear_finished_downloads();
        }
        if let Some(id) = pause_id {
            self.pause_download(id);
        } else if let Some(id) = resume_id {
            self.resume_or_retry_download(id);
        } else if let Some(id) = cancel_id {
            self.cancel_download(id);
        }

        if let Some(p) = play_path {
            self.open_local_file(&p);
        } else if let Some(p) = delete_path {
            match std::fs::remove_file(&p) {
                Ok(()) => self.toast(i18n::t("pages.downloads.deleted_toast")),
                Err(e) => {
                    let err = e.to_string();
                    self.last_error = Some(i18n::tf(
                        "pages.downloads.delete_failed",
                        &[("err", &err)],
                    ));
                }
            }
        }
    }
}
