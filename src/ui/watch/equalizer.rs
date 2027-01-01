use crate::{i18n, model::EqPreset, theme, ui::YtApp};
use egui::{Align2, Color32, CursorIcon, Key, Rect, Sense, Stroke, Ui, pos2, vec2};

impl YtApp {
    pub(in crate::ui) fn draw_audio_tuning(&mut self, ui: &mut Ui, popup: bool) {
        let before = (self.eq_preset, self.audio_tuning);
        let text = if popup { Color32::WHITE } else { theme::text() };
        let accent = theme::yt_blue();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(5., 5.);
            for preset in EqPreset::ALL {
                let active = preset == self.eq_preset;
                let label = egui::RichText::new(preset.label())
                    .font(theme::bold(12.))
                    .color(if active { theme::on_accent() } else { text });
                let button = egui::Button::new(label)
                    .fill(if active {
                        accent
                    } else {
                        text.gamma_multiply(0.07)
                    })
                    .stroke(Stroke::NONE)
                    .corner_radius(9.)
                    .min_size(vec2(0., 28.));
                if ui.add(button).clicked() {
                    self.eq_preset = preset;
                }
            }
        });
        ui.add_space(8.);
        let mut profile = self.audio_tuning.profile(self.eq_preset);
        let original = profile.db;
        draw_curve(ui, profile.hz, &mut profile.db, text, accent);
        if original != profile.db {
            if self.eq_preset != EqPreset::Custom {
                self.audio_tuning.base = self.eq_preset;
            }
            self.audio_tuning.bands = profile.db;
            self.eq_preset = EqPreset::Custom;
        }
        ui.add_space(6.);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(i18n::t("watch.popovers.boost"))
                    .color(text)
                    .font(theme::bold(13.)),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.link(i18n::t("common.reset")).clicked() {
                    self.audio_tuning.gain = 100;
                }
                ui.label(
                    egui::RichText::new(format!("{}%", self.audio_tuning.gain))
                        .color(accent)
                        .font(theme::bold(13.)),
                );
            });
        });
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), 26.), Sense::click_and_drag());
        let track = rect.shrink2(vec2(8., 0.));
        let response = response.on_hover_cursor(CursorIcon::PointingHand);
        let gain = &mut self.audio_tuning.gain;
        if response.double_clicked() {
            *gain = 100;
        } else if let Some(p) = response.interact_pointer_pos() {
            *gain =
                100 + (100. * ((p.x - track.left()) / track.width()).clamp(0., 1.)).round() as u8;
        }
        let knob = pos2(
            track.left() + track.width() * (*gain - 100) as f32 / 100.,
            track.center().y,
        );
        ui.painter().line_segment(
            [track.left_center(), track.right_center()],
            Stroke::new(5., text.gamma_multiply(0.15)),
        );
        ui.painter()
            .line_segment([track.left_center(), knob], Stroke::new(5., accent));
        ui.painter().circle_filled(knob, 7., accent);
        ui.painter().circle_filled(knob, 3.5, Color32::WHITE);
        if before != (self.eq_preset, self.audio_tuning) {
            self.apply_audio_filters_all();
        }
    }
}

fn draw_curve(ui: &mut Ui, hz: [u32; 5], db: &mut [f32; 5], text: Color32, accent: Color32) {
    let width = ui.available_width();
    let height = (width * 0.41).clamp(174., 246.);
    let (id, rect) = ui.allocate_space(vec2(width, height));
    let plot = Rect::from_min_max(rect.min + vec2(32., 34.), rect.max - vec2(6., 34.));
    let cell = plot.width() / 5.;
    let x = |i: usize| plot.left() + (i as f32 + 0.5) * cell;
    let y = |v: f32| plot.center().y - v * plot.height() / 24.;
    let muted = text.gamma_multiply(0.63);
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 12., text.gamma_multiply(0.045));
    for step in [-12, -6, 0, 6, 12] {
        let line = y(step as f32);
        let opacity = if step == 0 { 0.24 } else { 0.08 };
        painter.line_segment(
            [pos2(plot.left(), line), pos2(plot.right(), line)],
            Stroke::new(1., text.gamma_multiply(opacity)),
        );
        let label = if step == 0 {
            "0".into()
        } else {
            format!("{step:+}")
        };
        painter.text(
            pos2(plot.left() - 5., line),
            Align2::RIGHT_CENTER,
            label,
            theme::regular(10.),
            muted,
        );
    }
    painter.text(
        pos2(plot.left() - 5., rect.top() + 14.),
        Align2::RIGHT_CENTER,
        "dB",
        theme::bold(10.),
        muted,
    );
    let mut hot = [false; 5];
    for (i, value) in db.iter_mut().enumerate() {
        let hit =
            Rect::from_center_size(pos2(x(i), plot.center().y), vec2(cell, plot.height() + 22.));
        let response = ui
            .interact(hit, id.with(i), Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::ResizeVertical);
        hot[i] = response.hovered() || response.dragged() || response.has_focus();
        if response.double_clicked() {
            *value = 0.;
        } else if let Some(p) = response.interact_pointer_pos() {
            *value = ((plot.center().y - p.y) * 48. / plot.height())
                .round()
                .clamp(-24., 24.)
                / 2.;
        }
        if response.has_focus() {
            let delta = ui.input(|input| {
                input.key_pressed(Key::ArrowUp) as i8 - input.key_pressed(Key::ArrowDown) as i8
            });
            *value = (*value + delta as f32 * 0.5).clamp(-12., 12.);
        }
        let color = if hot[i] { accent } else { text };
        let label = if *value == 0. {
            "0".into()
        } else {
            format!("{value:+}")
        };
        painter.text(
            pos2(x(i), rect.top() + 14.),
            Align2::CENTER_CENTER,
            label,
            theme::bold(12.),
            color,
        );
        let freq = if hz[i] >= 1000 {
            format!("{}k", hz[i] as f32 / 1000.)
        } else {
            hz[i].to_string()
        };
        painter.text(
            pos2(x(i), rect.bottom() - 15.),
            Align2::CENTER_CENTER,
            freq,
            theme::bold(12.),
            color,
        );
        painter.line_segment(
            [pos2(x(i), plot.top()), pos2(x(i), plot.bottom())],
            Stroke::new(1., text.gamma_multiply(0.09)),
        );
    }
    painter.text(
        pos2(plot.left() - 5., rect.bottom() - 15.),
        Align2::RIGHT_CENTER,
        "Hz",
        theme::bold(10.),
        muted,
    );

    // Smooth interpolation keeps the display within the adjacent gain values.
    let mut curve = Vec::with_capacity(81);
    let mut fill = egui::Mesh::default();
    for n in 0..=80 {
        let i = (n / 20).min(3);
        let t = (n - i * 20) as f32 / 20.;
        let gain = db[i] + (db[i + 1] - db[i]) * t * t * (3. - 2. * t);
        let point = pos2(x(i) + cell * t, y(gain));
        curve.push(point);
        fill.colored_vertex(point, accent.gamma_multiply(0.28));
        fill.colored_vertex(pos2(point.x, plot.bottom()), Color32::TRANSPARENT);
        if n > 0 {
            let v = n as u32 * 2;
            fill.add_triangle(v - 2, v - 1, v);
            fill.add_triangle(v - 1, v + 1, v);
        }
    }
    painter.add(egui::Shape::mesh(fill));
    painter.add(egui::Shape::line(curve, Stroke::new(2.5, accent)));
    for i in 0..5 {
        let center = pos2(x(i), y(db[i]));
        painter.circle_filled(
            center,
            if hot[i] { 14. } else { 10. },
            accent.gamma_multiply(0.22),
        );
        painter.circle_filled(center, 7., accent);
        painter.circle_filled(center, 4., Color32::WHITE);
    }
}
