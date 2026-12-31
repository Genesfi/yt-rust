//! Access restrictions belong to the video, not to the app-wide error banner.
use crate::{i18n, theme};
use egui::{Color32, Rect, RichText, Stroke, pos2, vec2};

#[derive(Debug, PartialEq)]
pub(super) enum Access<'a> {
    Private,
    Members(Option<&'a str>),
}

pub(super) fn restriction(message: &str) -> Option<Access<'_>> {
    let lower = message.to_ascii_lowercase();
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
                && !name.contains(['\n', '\r', ':', '/']))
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
    ) -> bool {
        let (title, detail, tint) = self.copy();
        let p = ui.painter_at(rect);
        p.rect_filled(rect, radius, Color32::from_rgb(14, 15, 19));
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
        let gap = if large { 18.0 } else { 9.0 };
        let button_h = if large { 40.0 } else { 32.0 };
        let h = 2.0 * r
            + gap
            + heading.size().y
            + if compact {
                0.0
            } else {
                8.0 + sub.size().y + gap + button_h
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
        let text_y = y + heading.size().y + 8.0;
        p.galley(pos2(x, y), heading, Color32::WHITE);
        if compact || h > rect.height() {
            return false;
        }
        let button_y = text_y + sub.size().y + gap;
        p.galley(pos2(x, text_y), sub, Color32::WHITE);

        let open = i18n::t("watch.player.open_youtube");
        let retry = i18n::t("watch.player.check_access");
        let font = theme::semibold(if large { 14.0 } else { 12.0 });
        let measure = |label: &str| {
            p.layout_no_wrap(label.to_owned(), font.clone(), Color32::WHITE)
                .size()
                .x
                + 32.0
        };
        let retry_w = measure(retry).min(width);
        let open_w = measure(open);
        let video_id = video_id.filter(|id| {
            !id.is_empty()
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        });
        let show_open = video_id.is_some() && open_w + retry_w + 10.0 <= width;
        let total = retry_w + if show_open { open_w + 10.0 } else { 0.0 };
        let mut left = x - total * 0.5;
        let mut button = |label: &str, w, primary| {
            let bounds = Rect::from_min_size(pos2(left, button_y), vec2(w, button_h));
            left += w + 10.0;
            let fg = if primary {
                Color32::from_gray(20)
            } else {
                Color32::WHITE
            };
            let bg = if primary {
                Color32::from_gray(244)
            } else {
                Color32::from_white_alpha(22)
            };
            ui.place(
                bounds,
                egui::Button::new(RichText::new(label).font(font.clone()).color(fg))
                    .fill(bg)
                    .corner_radius(button_h / 2.0)
                    .stroke(Stroke::NONE)
                    .truncate(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        };
        let open_clicked = show_open && button(open, open_w, true);
        let retry_clicked = button(retry, retry_w, !show_open);
        if let Some(id) = video_id.filter(|_| open_clicked) {
            ui.ctx().open_url(egui::OpenUrl::new_tab(format!(
                "https://www.youtube.com/watch?v={id}"
            )));
        }
        retry_clicked
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
