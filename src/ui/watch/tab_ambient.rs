use crate::mpv::{AMB_GRID_W, LiveAmbientSnapshot, MpvPlayer};
use crate::theme;
use crate::ui::{TabColor, TabGlow, TabStyle};
use egui::{Color32, Context, Id, Mesh, Rect, Shape};

type Pair = [Color32; 2];

pub(super) fn enabled(mode: TabGlow, active: bool) -> bool {
    mode.enabled && (active || mode.all_playing)
}

pub(super) fn player_enabled(mode: TabGlow) -> bool {
    mode.enabled && mode.player_glow && mode.style != TabStyle::Classic
}

pub(super) fn needs_video(mode: TabGlow) -> bool {
    mode.enabled && mode.style != TabStyle::Classic && mode.source == TabColor::Video
}

fn sample(grid: &[[u8; 3]], width: usize) -> Pair {
    let mut sum = [[0f32; 3]; 2];
    for (i, pixel) in grid.iter().enumerate() {
        let side = usize::from(i % width >= width / 2);
        for (value, channel) in sum[side].iter_mut().zip(pixel) {
            *value += *channel as f32;
        }
    }
    sum.map(|rgb| {
        // Lift dark scenes gently and keep bright scenes below the text luminance.
        let peak = rgb
            .into_iter()
            .fold(0.0, f32::max)
            .max(grid.len() as f32 * 20.0);
        // Averaging a whole half-frame tends to wash out its color.
        // Expand chroma around the brightest channel, keeping neutral frames neutral.
        let brightest = rgb.into_iter().fold(0.0, f32::max);
        let [r, g, b] =
            rgb.map(|v| ((brightest - 1.75 * (brightest - v)) * 255.0 / peak).round() as u8);
        Color32::from_rgb(r, g, b)
    })
}

pub(in crate::ui) fn remember_art(ctx: &Context, video_id: &str, palette: &[[u8; 3]; 4]) {
    ctx.data_mut(|d| {
        let cache = d.get_temp_mut_or_default::<Vec<(Id, Pair)>>(Id::unique("tab_art"));
        let key = Id::unique(("video", video_id));
        cache.retain(|(id, _)| *id != key);
        if cache.len() >= 16 {
            cache.remove(0);
        }
        cache.push((key, sample(palette, 2)));
    });
}

fn colors(ctx: &Context, id: &str, player: Option<&MpvPlayer>) -> Pair {
    let key = Id::unique(("video", id));
    if let Some(LiveAmbientSnapshot { grid, .. }) =
        player.and_then(MpvPlayer::live_ambient_snapshot)
    {
        return sample(&grid, AMB_GRID_W);
    }
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Vec<(Id, Pair)>>(Id::unique("tab_art"))
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, p)| *p)
    })
    .unwrap_or_else(|| [theme::yt_red_or_accent(); 2])
}

fn resolve_colors(options: TabGlow, pair: Pair) -> Pair {
    match options.source {
        TabColor::Video => pair,
        TabColor::Accent => [theme::yt_blue(); 2],
        TabColor::Custom => {
            let [r, g, b] = options.custom;
            [Color32::from_rgb(r, g, b); 2]
        }
    }
}

pub(super) fn player_light(
    ctx: &Context,
    rect: Rect,
    index: usize,
    id: &str,
    player: Option<&MpvPlayer>,
    playing: bool,
    options: TabGlow,
) -> Shape {
    let opacity = ctx.animate_bool_with_time(Id::unique(("tab_light", index)), playing, 0.32);
    if opacity <= 0.0 {
        return Shape::Noop;
    }
    let pair = if needs_video(options) {
        colors(ctx, id, player)
    } else {
        [Color32::TRANSPARENT; 2]
    };
    let intensity = opacity * options.intensity as f32 * 0.0055;
    Shape::mesh(edge_glow(
        rect,
        resolve_colors(options, pair),
        intensity,
        true,
    ))
}

pub(super) fn paint(
    ctx: &Context,
    rect: Rect,
    index: usize,
    id: &str,
    player: Option<&MpvPlayer>,
    playing: bool,
    active: bool,
    options: TabGlow,
    joined: bool,
) -> Shape {
    if options.style == TabStyle::Classic {
        return surface(
            rect,
            active,
            0.0,
            [Color32::TRANSPARENT; 2],
            options,
            joined,
        );
    }
    let key = Id::unique(("tab_light", index));
    let opacity = ctx.animate_bool_with_time(key, playing, 0.32);
    let pair = if opacity > 0.0 && options.source == TabColor::Video {
        colors(ctx, id, player)
    } else {
        [Color32::TRANSPARENT; 2]
    };
    surface(rect, active, opacity, pair, options, joined)
}

// The shoulders and the body share one mesh. Overlapping shapes would leave
// dark seams when the top bar uses translucent acrylic or ambient colors.
fn joined_body(rect: Rect, fill: impl Fn(f32, f32) -> Color32) -> Mesh {
    let mut mesh = Mesh::default();
    let mut row = |y: f32, inset: f32, opacity: f32| {
        let n = mesh.vertices.len() as u32;
        let depth = ((y - rect.top()) / rect.height()).clamp(0.0, 1.0);
        for (x, alpha) in [
            (rect.left() + inset - 0.5, 0.0),
            (rect.left() + inset + 0.5, opacity),
            (rect.right() - inset - 0.5, opacity),
            (rect.right() - inset + 0.5, 0.0),
        ] {
            let color = fill(((x - rect.left()) / rect.width()).clamp(0.0, 1.0), depth);
            mesh.colored_vertex(egui::pos2(x, y), color.gamma_multiply(alpha));
        }
        if n > 0 {
            for i in n..n + 3 {
                mesh.add_triangle(i - 4, i - 3, i);
                mesh.add_triangle(i, i - 3, i + 1);
            }
        }
    };
    let shoulder = 12.0_f32.min(rect.height() * 0.4);
    let radius = 11.0_f32.min(rect.height() * 0.4);
    for step in 0..=12 {
        let a = step as f32 * std::f32::consts::FRAC_PI_2 / 12.0;
        row(
            rect.top() + shoulder * (1.0 - a.cos()),
            shoulder * (a.sin() - 1.0),
            1.0,
        );
    }
    for step in 0..=12 {
        let a = step as f32 * std::f32::consts::FRAC_PI_2 / 12.0;
        let t = a.sin();
        row(
            rect.bottom() - radius + (radius - 0.5) * t,
            radius * (1.0 - a.cos()),
            1.0,
        );
    }
    row(rect.bottom() + 0.5, radius, 0.0);
    mesh
}

fn underglow(rect: Rect, pair: Pair, intensity: f32) -> Mesh {
    edge_glow(rect, pair, intensity, false)
}

fn edge_glow(rect: Rect, pair: Pair, intensity: f32, top: bool) -> Mesh {
    // A sparse mesh interpolates color and opacity diagonally across wide
    // triangles. Sample the full falloff at short intervals so the highlight
    // stays continuous at fractional display scales and with two-tone video.
    const PROFILE: [(f32, f32); 11] = [
        (-5.0, 0.0),
        (-3.0, 0.06),
        (-1.8, 0.16),
        (-1.0, 0.40),
        (-0.4, 0.82),
        (0.4, 0.82),
        (1.0, 0.46),
        (2.0, 0.26),
        (3.5, 0.15),
        (6.0, 0.05),
        (9.0, 0.0),
    ];
    let segments = (rect.width() / 10.0).ceil().clamp(8.0, 32.0) as u32;
    let mut mesh = Mesh::default();
    mesh.vertices
        .reserve((segments as usize + 1) * PROFILE.len());
    mesh.indices
        .reserve(segments as usize * (PROFILE.len() - 1) * 6);
    for column in 0..=segments {
        let u = column as f32 / segments as f32;
        let x = rect.left() + (0.035 + 0.93 * u) * rect.width();
        let edge = (u.min(1.0 - u) * 3.6).min(1.0);
        let gain = edge * edge * (3.0 - 2.0 * edge) * intensity;
        let tint = theme::lerp_color(pair[0], pair[1], (u - 0.2) / 0.6);
        for (row, (dy, alpha)) in PROFILE.iter().enumerate() {
            let i = mesh.vertices.len() as u32;
            // Playing has a two-point gap above it. Keep the halo inside
            // that gap and feather inward below the highlight.
            let y = if top {
                rect.top() + if *dy < 0.0 { dy * 0.4 } else { *dy }
            } else {
                rect.bottom() + dy
            };
            mesh.colored_vertex(egui::pos2(x, y), tint.gamma_multiply(alpha * gain));
            if column > 0 && row > 0 {
                let prev = i - PROFILE.len() as u32;
                mesh.add_triangle(prev - 1, i - 1, prev);
                mesh.add_triangle(prev, i - 1, i);
            }
        }
    }
    mesh
}

pub(in crate::ui) fn surface(
    rect: Rect,
    active: bool,
    opacity: f32,
    pair: Pair,
    options: TabGlow,
    joined: bool,
) -> Shape {
    let mut layers = Vec::with_capacity(2);
    let style = options.style;
    let strength = opacity * options.intensity as f32 / 100.0;
    let pair = resolve_colors(options, pair);
    if active && joined {
        let base = theme::joined_tab_bg();
        let dark = theme::is_dark();
        layers.push(Shape::mesh(joined_body(rect, |x, y| {
            if strength <= 0.0 || y == 0.0 {
                return base;
            }
            let (color, alpha) = match style {
                TabStyle::Classic | TabStyle::BottomGlow => return base,
                TabStyle::Ambient => (pair[0], 0.58 * y),
                TabStyle::Aurora => (theme::lerp_color(pair[0], pair[1], x), 0.60 * y),
                TabStyle::Glass => {
                    let frost = theme::lerp_color(pair[0], Color32::WHITE, 0.92);
                    let sheen = (y / 0.38).min(1.0) * (0.35 - 0.16 * y);
                    let rim = ((y - 0.92) / 0.08).max(0.0);
                    (frost, sheen + 0.52 * rim)
                }
            };
            // Composite over the original chrome, preserving its translucency.
            // Limit bright/dark tints behind the label, leaving the edge vivid.
            let limit = if dark { 0.28 } else { 0.30 };
            let gain = (alpha * strength).min(limit + (y - 0.70).max(0.0) * 1.6);
            color.gamma_multiply(gain) + base.gamma_multiply(1.0 - gain)
        })));
    } else if active {
        // A notice separates this row from the header.
        layers.push(Shape::rect_filled(rect, 8.0, theme::chip_hover()));
    }
    if strength > 0.0
        && style != TabStyle::Classic
        && (!active || !joined || matches!(style, TabStyle::BottomGlow | TabStyle::Aurora))
    {
        layers.push(Shape::mesh(underglow(
            rect,
            pair,
            if active { strength } else { strength * 0.58 },
        )));
    }
    Shape::Vec(layers)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::vec2;
    #[test]
    fn joined_tab_extends_outward_at_the_header_and_rounds_inward_at_the_bottom() {
        let rect = Rect::from_min_size(egui::pos2(20.0, 58.0), vec2(260.0, 37.0));
        let mesh = joined_body(rect, |_, _| Color32::from_gray(33));
        assert!(mesh.is_valid());
        let first = mesh.vertices.first().unwrap().pos;
        assert_eq!(first.y, rect.top());
        assert!(first.x < rect.left() - 11.0);
        let last = mesh.vertices.last().unwrap().pos;
        assert!(last.x < rect.right() - 9.0);
        assert!(last.y <= rect.bottom() + 0.5);
        let glow = underglow(rect, [Color32::RED, Color32::BLUE], 0.65);
        assert!(glow.is_valid());
        assert!(glow.vertices.iter().all(|v| v.pos.y >= rect.bottom() - 5.0
            && v.pos.x > rect.left()
            && v.pos.x < rect.right()));
    }

    #[test]
    fn player_glow_respects_the_header_gap_and_independent_switch() {
        let mut mode = TabGlow::default();
        let rect = Rect::from_min_size(egui::pos2(10.0, 2.0), vec2(260.0, 36.0));
        let mesh = edge_glow(rect, [Color32::WHITE; 2], 0.55, true);
        assert!(mesh.is_valid());
        assert!(
            mesh.vertices
                .iter()
                .all(|v| v.pos.y >= 0.0 && v.pos.y <= rect.top() + 9.0)
        );
        assert!(
            mesh.vertices
                .iter()
                .any(|v| v.pos.y < rect.top() && v.color.a() > 0)
        );
        assert!(player_enabled(mode));
        mode.player_glow = false;
        assert!(!player_enabled(mode) && enabled(mode, true));
        let json = serde_json::to_string(&mode).unwrap();
        assert_eq!(serde_json::from_str::<TabGlow>(&json).unwrap(), mode);
        mode.player_glow = true;
        mode.source = TabColor::Custom;
        assert!(player_enabled(mode) && !needs_video(mode));
        mode.style = TabStyle::Classic;
        assert!(!player_enabled(mode));
    }

    #[test]
    fn glow_is_symmetric_with_no_gaps_across_the_highlight() {
        for width in [52.0, 158.0, 257.0, 264.0] {
            let rect = Rect::from_min_size(egui::pos2(0.25, 2.5), vec2(width, 36.0));
            let mesh = underglow(rect, [Color32::RED, Color32::BLUE], 1.0);
            assert!(mesh.is_valid());
            let line: Vec<_> = mesh
                .vertices
                .iter()
                .filter(|v| (v.pos.y - rect.bottom() - 0.4).abs() < 0.01)
                .collect();
            assert!(line.len() >= 9);
            for (i, v) in line.iter().enumerate() {
                let opposite = line[line.len() - 1 - i];
                assert!(v.color.a().abs_diff(opposite.color.a()) <= 1);
                if i > 0 && i < line.len() - 1 {
                    assert!(v.color.a() > 0);
                }
            }
        }
    }

    #[test]
    fn joined_tab_keeps_its_shape_on_pause_and_only_lights_secondary_tabs() {
        let rect = Rect::from_min_size(egui::Pos2::ZERO, vec2(260.0, 37.0));
        let options = TabGlow::default();
        for (active, opacity, count) in [
            (true, 1.0, 2),
            (true, 0.0, 1),
            (false, 1.0, 1),
            (false, 0.0, 0),
        ] {
            let Shape::Vec(layers) =
                surface(rect, active, opacity, [Color32::WHITE; 2], options, true)
            else {
                panic!("expected joined tab")
            };
            assert_eq!(layers.len(), count);
        }
    }

    #[test]
    fn legacy_modes_restore_independent_scope_and_style() {
        let all = TabGlow::restore(None, Some("all"), false);
        assert!(enabled(all, false));
        assert_eq!(all.style, TabStyle::Aurora);
        assert!(!enabled(TabGlow::restore(None, Some("off"), true), true));
        assert!(!enabled(TabGlow::restore(None, None, false), true));
        assert_eq!(
            TabGlow::restore(None, Some("border"), true),
            TabGlow::default()
        );
    }
    #[test]
    fn tab_scope_is_independent_of_style_and_master_toggle() {
        assert!(enabled(TabGlow::default(), true));
        assert!(!enabled(TabGlow::default(), false));
        for style in [
            TabStyle::BottomGlow,
            TabStyle::Classic,
            TabStyle::Glass,
            TabStyle::Ambient,
            TabStyle::Aurora,
        ] {
            let mut prefs = TabGlow {
                style,
                all_playing: true,
                intensity: 38,
                ..TabGlow::default()
            };
            let json = serde_json::to_string(&prefs).unwrap();
            assert_eq!(serde_json::from_str::<TabGlow>(&json).unwrap(), prefs);
            assert!(enabled(prefs, false));
            prefs.enabled = false;
            assert!(!enabled(prefs, true));
            assert!(!enabled(prefs, false));
            prefs.enabled = true;
            assert!(enabled(prefs, false));
            assert_eq!(prefs.style, style);
        }
    }
    #[test]
    fn all_styles_join_flush_and_custom_color_ignores_video() {
        let rect = Rect::from_min_size(egui::Pos2::ZERO, vec2(200.0, 37.0));
        for style in [
            TabStyle::Classic,
            TabStyle::BottomGlow,
            TabStyle::Glass,
            TabStyle::Ambient,
            TabStyle::Aurora,
        ] {
            let prefs = TabGlow {
                style,
                source: TabColor::Custom,
                custom: [255; 3],
                ..TabGlow::default()
            };
            let shape = surface(rect, true, 1.0, [Color32::RED; 2], prefs, true);
            assert_eq!(
                shape,
                surface(rect, true, 1.0, [Color32::BLUE; 2], prefs, true)
            );
            let Shape::Vec(layers) = shape else { panic!() };
            let Shape::Mesh(mesh) = &layers[0] else {
                panic!()
            };
            assert!(mesh.is_valid());
            assert_eq!(mesh.vertices[1].color, theme::joined_tab_bg());
            assert!(mesh.vertices[1].pos.x < rect.left());
            assert_eq!(
                layers.len(),
                if matches!(style, TabStyle::BottomGlow | TabStyle::Aurora) {
                    2
                } else {
                    1
                }
            );
        }
    }

    #[test]
    fn old_styles_keep_scope_and_intensity() {
        for old in ["joined", "bottom_bloom", "drop_shadow"] {
            let json = format!(r#"{{"style":"{old}","all_playing":true,"intensity":39}}"#);
            let prefs: TabGlow = serde_json::from_str(&json).unwrap();
            assert_eq!(
                prefs,
                TabGlow {
                    all_playing: true,
                    intensity: 39,
                    ..TabGlow::default()
                }
            );
        }
    }

    #[test]
    fn neutral_frames_stay_neutral_and_muted_colors_gain_saturation() {
        let [white, blue] = sample(&[[255, 255, 255], [100, 120, 150]], 2);
        assert_eq!(white, Color32::WHITE);
        assert_eq!(blue.b(), 255);
        assert!(blue.r() < 170 && blue.g() > blue.r());
    }

    #[test]
    fn ambient_samples_the_two_sides_independently() {
        let pair = sample(&[[200, 0, 0], [0, 0, 200], [150, 0, 0], [0, 0, 150]], 2);
        assert_eq!(
            pair,
            [Color32::from_rgb(255, 0, 0), Color32::from_rgb(0, 0, 255)]
        );
    }
}
