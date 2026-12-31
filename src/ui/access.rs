//! Access restrictions belong to the video, not to the app-wide error banner.
use crate::{i18n, theme};
use egui::{Color32, Rect, RichText, Stroke, pos2, vec2};

#[derive(Debug, PartialEq)]
pub(crate) enum Access<'a> {
    Private,
    Members(Option<&'a str>),
}

pub(crate) fn restriction(message: &str) -> Option<Access<'_>> {
    let lower = message.to_ascii_lowercase();
    if ![
        "members-only",
        "members only",
        "channel's members",
        "channel’s members",
        "join this channel to get access",
        "khusus member",
        "khusus pelanggan channel",
        "hanya tersedia untuk member",
        "hanya tersedia bagi member",
    ]
    .iter()
    .any(|s| lower.contains(s))
    {
        if [
            "private video",
            "video is private",
            "video ini pribadi",
            "video pribadi",
            "video privat",
        ]
        .iter()
        .any(|s| lower.contains(s))
        {
            return Some(Access::Private);
        }
        return None;
    }
    // Extract only the named tier, never the surrounding backend error or links.
    let tier = ["on level:", "at level:", "pada level:", "di level:"]
        .iter()
        .find_map(|marker| {
            let start = lower.find(marker)? + marker.len();
            let name = message[start..].split_once(" (")?.0.trim();
            (!name.is_empty()
                && name.chars().count() <= 48
                && !name.contains(['\n', '\r'])
                && !name.contains("://")
                && !name.starts_with("www."))
            .then_some(name)
        });
    Some(Access::Members(tier))
}

impl Access<'_> {
    fn copy(&self) -> (&'static str, String, Color32) {
        match self {
            Self::Private => (
                i18n::t("watch.player.private_title"),
                i18n::t("watch.player.private_detail").to_owned(),
                Color32::from_rgb(177, 178, 255),
            ),
            Self::Members(tier) => (
                i18n::t("watch.player.members_title"),
                match tier {
                    Some(name) => i18n::tf("watch.player.members_tier", &[("tier", name)]),
                    None => i18n::t("watch.player.members_detail").to_owned(),
                },
                Color32::from_rgb(105, 232, 183),
            ),
        }
    }

    // Keep the badge vector-based at every scale, including mini players.
    fn badge(&self, p: &egui::Painter, center: egui::Pos2, r: f32, tint: Color32) {
        let at = |x, y| center + vec2(x, y) * r;
        p.circle(
            center,
            r,
            tint.gamma_multiply(0.11),
            Stroke::new(1.0, tint.gamma_multiply(0.35)),
        );
        match self {
            Self::Members(_) => {
                theme::draw_icon_centered(p, center, theme::icon::SPARKLES, r, tint);
            }
            Self::Private => {
                let stroke = Stroke::new((r * 0.075).max(1.4), tint);
                let shackle = (0..=16)
                    .map(|i| {
                        let a = std::f32::consts::PI * i as f32 / 16.0;
                        at(0.25 * a.cos(), -0.17 - 0.31 * a.sin())
                    })
                    .collect();
                p.add(egui::Shape::line(shackle, stroke));
                p.rect_stroke(
                    Rect::from_min_max(at(-0.4, -0.17), at(0.4, 0.44)),
                    r * 0.1,
                    stroke,
                    egui::StrokeKind::Middle,
                );
                p.circle_filled(at(0.0, 0.12), r * 0.065, tint);
            }
        }
    }

    /// Returns true only for an explicit access recheck.
    pub(super) fn draw(
        &self,
        ui: &mut egui::Ui,
        rect: Rect,
        radius: f32,
        video_id: Option<&str>,
        mini: bool,
        checking: bool,
    ) -> bool {
        let (title, detail, tint) = self.copy();
        let p = ui.painter_at(rect);
        let video_id = video_id.filter(|id| {
            !id.is_empty()
                && !id.starts_with("local:")
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        });
        p.rect_filled(rect, radius, Color32::from_rgb(14, 15, 19));
        if let Some(id) = video_id {
            let thumb_url = format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg");
            theme::paint_image_cover_rounded(ui, &thumb_url, rect, radius.round() as u8);
            p.rect_filled(
                rect,
                radius,
                Color32::from_rgba_unmultiplied(10, 11, 15, 192),
            );
        }
        let compact = mini || rect.width() < 320.0 || rect.height() < 190.0;
        let large = !compact && rect.height() >= 340.0 && rect.width() >= 490.0;
        let r = if compact {
            18.0
        } else if large {
            34.0
        } else {
            23.0
        };
        let width = (rect.width() - 24.0).clamp(1.0, 440.0);
        let layout = |s: &str, font, color| {
            let mut job = egui::text::LayoutJob::simple(s.to_owned(), font, color, width);
            job.halign = egui::Align::Center;
            job.wrap.max_rows = 2;
            p.layout_job(job)
        };
        let heading = layout(
            title,
            theme::bold(if large {
                25.0
            } else if compact {
                14.0
            } else {
                18.0
            }),
            Color32::WHITE,
        );
        let sub = layout(
            &detail,
            theme::regular(if large { 15.0 } else { 12.0 }),
            Color32::from_rgb(194, 197, 206),
        );
        let hint = if !compact && matches!(self, Self::Members(_)) {
            Some(layout(
                i18n::t("watch.player.members_recheck_hint"),
                theme::regular(if large { 12.5 } else { 11.0 }),
                Color32::from_rgb(154, 160, 174),
            ))
        } else {
            None
        };
        let hint_h = hint.as_ref().map_or(0.0, |g| 5.0 + g.size().y);
        let gap = if large { 18.0 } else { 9.0 };
        let button_h = if large { 40.0 } else { 32.0 };
        let h = 2.0 * r
            + gap
            + heading.size().y
            + if compact {
                0.0
            } else {
                8.0 + sub.size().y + hint_h + gap + button_h
            };
        let x = rect.center().x;
        let mut y = rect.center().y - h * 0.5;
        let center = pos2(x, y + r);
        // Subtle halo confined to the player. No image download or GPU readback.
        let reach = (rect.width() * 0.46).min(rect.height() * 0.46).min(260.0);
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(
            pos2(x, rect.center().y - reach * 0.12),
            tint.gamma_multiply(0.13),
        );
        for i in 0..=48 {
            let a = std::f32::consts::TAU * i as f32 / 48.0;
            mesh.colored_vertex(
                rect.center() + vec2(a.cos(), a.sin()) * reach,
                Color32::TRANSPARENT,
            );
            if i > 0 {
                mesh.add_triangle(0, i, i + 1);
            }
        }
        p.add(mesh);
        if h <= rect.height() {
            self.badge(&p, center, r, tint);
            y += r * 2.0 + gap;
        } else {
            y = rect.center().y - heading.size().y * 0.5;
        }
        let heading_h = heading.size().y;
        let text_y = y + heading_h + 8.0;
        p.galley(pos2(x, y), heading, Color32::WHITE);
        if compact || h > rect.height() {
            if checking {
                ui.ctx().request_repaint();
                let sp_pos = pos2(x, y + heading_h + 14.0);
                ui.place(
                    Rect::from_center_size(sp_pos, vec2(18.0, 18.0)),
                    egui::Spinner::new().size(15.0).color(tint),
                );
            }
            return false;
        }
        let sub_h = sub.size().y;
        let button_y = text_y + sub_h + hint_h + gap;
        p.galley(pos2(x, text_y), sub, Color32::WHITE);
        if let Some(hint_galley) = hint {
            p.galley(pos2(x, text_y + sub_h + 5.0), hint_galley, Color32::WHITE);
        }

        let open = i18n::t("watch.player.open_youtube");
        let retry = if checking {
            i18n::t("watch.player.checking_access")
        } else {
            i18n::t("watch.player.check_access")
        };
        let font = theme::semibold(if large { 14.0 } else { 12.0 });
        let measure = |label: &str| {
            p.layout_no_wrap(label.to_owned(), font.clone(), Color32::WHITE)
                .size()
                .x
                + 32.0
        };
        let retry_w = (measure(retry) + if checking { 20.0 } else { 0.0 }).min(width);
        let open_w = measure(open);
        let show_open = video_id.is_some() && open_w + retry_w + 10.0 <= width;
        let total = retry_w + if show_open { open_w + 10.0 } else { 0.0 };
        let mut left = x - total * 0.5;
        let mut button = |label: &str, w: f32, primary: bool, enabled: bool, show_spinner: bool| {
            let bounds = Rect::from_min_size(pos2(left, button_y), vec2(w, button_h));
            left += w + 10.0;
            let fg = if !enabled {
                Color32::from_gray(210)
            } else if primary {
                Color32::from_gray(20)
            } else {
                Color32::WHITE
            };
            let bg = if primary && enabled {
                Color32::from_gray(244)
            } else {
                Color32::from_white_alpha(22)
            };
            let resp = ui.add_enabled_ui(enabled, |ui| {
                if show_spinner {
                    let text_rect = Rect::from_min_max(
                        pos2(bounds.left() + 18.0, bounds.top()),
                        bounds.right_bottom(),
                    );
                    let r = ui.place(
                        bounds,
                        egui::Button::new("")
                            .fill(bg)
                            .corner_radius(button_h / 2.0)
                            .stroke(Stroke::NONE),
                    );
                    ui.place(
                        Rect::from_center_size(
                            pos2(bounds.left() + 18.0, bounds.center().y),
                            vec2(14.0, 14.0),
                        ),
                        egui::Spinner::new().size(13.0).color(tint),
                    );
                    let mut job = egui::text::LayoutJob::simple(
                        label.to_owned(),
                        font.clone(),
                        fg,
                        (text_rect.width() - 14.0).max(1.0),
                    );
                    job.halign = egui::Align::Center;
                    job.wrap.max_rows = 1;
                    let g = p.layout_job(job);
                    p.galley(
                        pos2(text_rect.center().x + 4.0, bounds.center().y - g.size().y * 0.5),
                        g,
                        fg,
                    );
                    r
                } else {
                    ui.place(
                        bounds,
                        egui::Button::new(RichText::new(label).font(font.clone()).color(fg))
                            .fill(bg)
                            .corner_radius(button_h / 2.0)
                            .stroke(Stroke::NONE)
                            .truncate(),
                    )
                }
            }).inner;
            if enabled {
                resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
            } else {
                false
            }
        };
        let open_clicked = show_open && button(open, open_w, true, true, false);
        let retry_clicked = button(retry, retry_w, !show_open, !checking, checking);
        if let Some(id) = video_id.filter(|_| open_clicked) {
            ui.ctx().open_url(egui::OpenUrl::new_tab(format!(
                "https://www.youtube.com/watch?v={id}"
            )));
        }
        retry_clicked
    }
}

use std::time::{Duration, Instant};

const TOAST_DURATION: Duration = Duration::from_secs(4);

#[derive(Debug, Clone)]
pub(super) struct Notice {
    video_id: String,
    message: String,
    started: Option<Instant>,
    dismissed: bool,
}

impl Notice {
    pub(super) fn new(video_id: &str, message: &str) -> Option<Self> {
        restriction(message)?;
        Some(Self {
            video_id: video_id.to_owned(),
            message: message.to_owned(),
            started: None,
            dismissed: false,
        })
    }

    pub(super) fn matches_video(&self, id: Option<&str>) -> bool {
        id == Some(self.video_id.as_str())
    }

    pub(super) fn access(&self) -> Option<Access<'_>> {
        restriction(&self.message)
    }

    pub(super) fn message(&self) -> &str {
        &self.message
    }

    pub(super) fn matches(&self, id: Option<&str>, error: Option<&str>) -> bool {
        id == Some(self.video_id.as_str()) && error == Some(self.message.as_str())
    }

    // The clock starts once the player is out of view, not at the initial error.
    pub(super) fn show_if_needed(
        &mut self,
        id: Option<&str>,
        error: Option<&str>,
        visible: bool,
        now: Instant,
    ) -> Option<&mut Self> {
        if !self.matches(id, error) || self.dismissed {
            return None;
        }
        if visible {
            self.dismissed = self.started.is_some();
            return None;
        }
        let started = *self.started.get_or_insert(now);
        (now.saturating_duration_since(started) < TOAST_DURATION).then_some(self)
    }

    pub(super) fn draw(&mut self, ctx: &egui::Context, mini_visible: bool, now: Instant) -> bool {
        let Some(access) = restriction(&self.message) else {
            return false;
        };
        let (title, _, tint) = access.copy();
        let detail = match access {
            Access::Private => i18n::t("watch.player.private_toast"),
            Access::Members(_) => i18n::t("watch.player.members_toast"),
        };
        let screen = ctx.content_rect().shrink(16.0);
        let size = vec2(screen.width().clamp(1.0, 304.0), 68.0);
        let mut bounds = Rect::from_min_size(screen.max - size, size);
        if mini_visible {
            if let Some(pip) = ctx.memory(|m| m.area_rect(egui::Id::unique("mini_player"))) {
                if pip.expand(10.0).intersects(bounds) {
                    if pip.top() - size.y - 10.0 >= screen.top() {
                        bounds = bounds.translate(vec2(0.0, pip.top() - 10.0 - bounds.bottom()));
                    } else if pip.left() - size.x - 10.0 >= screen.left() {
                        bounds = bounds.translate(vec2(pip.left() - 10.0 - bounds.right(), 0.0));
                    }
                }
            }
        }
        let elapsed = now.saturating_duration_since(self.started.unwrap_or(now));
        ctx.request_repaint_after(TOAST_DURATION.saturating_sub(elapsed));
        let response = egui::Area::new(egui::Id::unique("video_access_toast"))
            .order(egui::Order::Foreground)
            .movable(false)
            .fixed_pos(bounds.min)
            .show(ctx, |ui| {
                let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
                let p = ui.painter_at(rect);
                let fill = if response.hovered() {
                    Color32::from_rgb(39, 40, 46)
                } else {
                    Color32::from_rgb(25, 26, 31)
                };
                p.rect_filled(rect, 15.0, fill);
                p.rect_stroke(
                    rect,
                    15.0,
                    Stroke::new(1.0, tint.gamma_multiply(0.3)),
                    egui::StrokeKind::Inside,
                );
                access.badge(&p, pos2(rect.left() + 33.0, rect.center().y), 19.0, tint);
                let left = rect.left() + 65.0;
                let width = (rect.width() - 104.0).max(1.0);
                for (text, font, color, y) in [
                    (
                        title,
                        theme::semibold(14.0),
                        Color32::WHITE,
                        rect.top() + 15.0,
                    ),
                    (
                        detail,
                        theme::regular(12.0),
                        Color32::from_gray(195),
                        rect.top() + 36.0,
                    ),
                ] {
                    let mut job =
                        egui::text::LayoutJob::simple(text.to_owned(), font, color, width);
                    job.wrap.max_rows = 1;
                    p.galley(pos2(left, y), p.layout_job(job), color);
                }
                theme::draw_icon_centered(
                    &p,
                    pos2(rect.right() - 21.0, rect.center().y),
                    theme::icon::CHEVRON_RIGHT,
                    16.0,
                    tint,
                );
                response
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(i18n::t("watch.pip.back_to_player"))
            });
        self.dismissed = response.inner.clicked();
        self.dismissed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn toast_is_bound_to_one_failure_and_shown_once_for_four_seconds() {
        let now = Instant::now();
        let msg = Some("Private video");
        let id = Some("a");
        let mut toast = Notice::new("a", msg.unwrap()).unwrap();
        assert!(toast.show_if_needed(id, msg, true, now).is_none());
        assert!(toast.show_if_needed(Some("b"), msg, false, now).is_none());
        assert!(
            toast
                .show_if_needed(id, Some("Download failed"), false, now)
                .is_none()
        );
        let start = now + Duration::from_secs(8);
        assert!(toast.show_if_needed(id, msg, false, start).is_some());
        assert!(
            toast
                .show_if_needed(id, msg, false, start + Duration::from_millis(3999))
                .is_some()
        );
        assert!(
            toast
                .show_if_needed(id, msg, false, start + TOAST_DURATION)
                .is_none()
        );
        assert!(
            toast
                .show_if_needed(id, msg, true, start + TOAST_DURATION)
                .is_none()
        );
        assert!(
            toast
                .show_if_needed(id, msg, false, start + TOAST_DURATION)
                .is_none()
        );
    }

    #[test]
    fn tier_names_are_not_error_messages() {
        for tier in ["Private Video Club", "VIP/Gold", "Gold: VIP"] {
            let raw = format!("members-only on level: {tier} (or any higher level)");
            assert_eq!(restriction(&raw), Some(Access::Members(Some(tier))));
        }
    }

    #[test]
    fn access_notices_preserve_tier_without_leaking_backend_text() {
        let raw = "Stream recovery failed: UNPLAYABLE: This video is available to this channel's members on level: Singham Galileo (or any higher level). Join this channel to get access to members-only content.";
        assert_eq!(
            restriction(raw),
            Some(Access::Members(Some("Singham Galileo")))
        );
        assert_eq!(restriction("Khusus member"), Some(Access::Members(None)));
        assert_eq!(
            restriction("members-only on level: https://example.org (test)"),
            Some(Access::Members(None))
        );
        for msg in [
            "LOGIN_REQUIRED: Private video",
            "This video is private",
            "Video ini pribadi",
        ] {
            assert_eq!(restriction(msg), Some(Access::Private));
        }
        for msg in [
            "UNPLAYABLE",
            "HTTP 403",
            "private network",
            "connection timed out",
        ] {
            assert_eq!(restriction(msg), None);
        }
    }
}
