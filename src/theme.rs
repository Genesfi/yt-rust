use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock};

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke};

pub const YT_RED: Color32 = Color32::from_rgb(255, 0, 51);
pub use crate::model::{DEFAULT_ACCENT_DARK, DEFAULT_ACCENT_LIGHT};
use crate::model::{hsl_to_rgb, rgb_to_hsl};

static DARK_MODE: AtomicBool = AtomicBool::new(true);
static OLED_MODE: AtomicBool = AtomicBool::new(false);
static BACKDROP_ACRYLIC: AtomicBool = AtomicBool::new(false);
static BACKDROP_AMBIENT: AtomicBool = AtomicBool::new(false);
static ACCENT_DARK_RGB: AtomicU32 = AtomicU32::new(pack_rgb(DEFAULT_ACCENT_DARK));
static ACCENT_LIGHT_RGB: AtomicU32 = AtomicU32::new(pack_rgb(DEFAULT_ACCENT_LIGHT));
static SEEKBAR_DEFAULT_RED: AtomicBool = AtomicBool::new(true);
static APPLIED_STYLE_SIG: AtomicU64 = AtomicU64::new(0);

const fn pack_rgb(rgb: [u8; 3]) -> u32 {
    ((rgb[0] as u32) << 16) | ((rgb[1] as u32) << 8) | (rgb[2] as u32)
}

const fn unpack_rgb(packed: u32) -> [u8; 3] {
    [
        ((packed >> 16) & 0xFF) as u8,
        ((packed >> 8) & 0xFF) as u8,
        (packed & 0xFF) as u8,
    ]
}

pub fn is_dark() -> bool {
    DARK_MODE.load(Ordering::Relaxed)
}

pub fn is_oled() -> bool {
    OLED_MODE.load(Ordering::Relaxed) && is_dark()
}

pub fn set_dark_mode(dark: bool) {
    DARK_MODE.store(dark, Ordering::Relaxed);
}

pub fn set_accent_pair(dark_rgb: [u8; 3], light_rgb: [u8; 3]) {
    ACCENT_DARK_RGB.store(pack_rgb(dark_rgb), Ordering::Relaxed);
    ACCENT_LIGHT_RGB.store(pack_rgb(light_rgb), Ordering::Relaxed);
}

pub fn set_seekbar_default_red(use_red: bool) {
    SEEKBAR_DEFAULT_RED.store(use_red, Ordering::Relaxed);
}

#[inline]
pub fn yt_red_or_accent() -> Color32 {
    if SEEKBAR_DEFAULT_RED.load(Ordering::Relaxed) {
        YT_RED
    } else {
        yt_blue()
    }
}

#[inline]
pub fn on_yt_red_or_accent() -> Color32 {
    if SEEKBAR_DEFAULT_RED.load(Ordering::Relaxed) {
        Color32::WHITE
    } else {
        on_accent()
    }
}

pub fn active_accent_rgb() -> [u8; 3] {
    let packed = if is_dark() {
        ACCENT_DARK_RGB.load(Ordering::Relaxed)
    } else {
        ACCENT_LIGHT_RGB.load(Ordering::Relaxed)
    };
    unpack_rgb(packed)
}

#[inline]
pub fn bg() -> Color32 {
    if is_oled() {
        Color32::BLACK
    } else if is_dark() {
        Color32::from_rgb(15, 15, 15)
    } else {
        Color32::from_rgb(255, 255, 255)
    }
}

#[inline]
pub fn surface() -> Color32 {
    if is_oled() {
        Color32::from_rgb(10, 10, 10)
    } else if is_dark() {
        Color32::from_rgb(24, 24, 24)
    } else {
        Color32::from_rgb(248, 248, 248)
    }
}

#[inline]
pub fn chip() -> Color32 {
    if is_oled() {
        Color32::from_rgb(22, 22, 22)
    } else if is_dark() {
        Color32::from_rgb(39, 39, 39)
    } else {
        Color32::from_rgb(242, 242, 242)
    }
}

#[inline]
pub fn chip_hover() -> Color32 {
    if is_oled() {
        Color32::from_rgb(36, 36, 36)
    } else if is_dark() {
        Color32::from_rgb(56, 56, 56)
    } else {
        Color32::from_rgb(229, 229, 229)
    }
}

#[inline]
pub fn border() -> Color32 {
    if is_oled() {
        Color32::from_rgb(36, 36, 36)
    } else if is_dark() {
        Color32::from_rgb(48, 48, 48)
    } else {
        Color32::from_rgb(224, 224, 224)
    }
}

#[inline]
pub fn text() -> Color32 {
    if is_oled() {
        Color32::from_rgb(245, 245, 245)
    } else if is_dark() {
        Color32::from_rgb(241, 241, 241)
    } else {
        Color32::from_rgb(15, 15, 15)
    }
}

#[inline]
pub fn text_dim() -> Color32 {
    if is_oled() {
        Color32::from_rgb(165, 165, 165)
    } else if is_dark() {
        Color32::from_rgb(170, 170, 170)
    } else {
        Color32::from_rgb(96, 96, 96)
    }
}

#[inline]
pub fn text_faint() -> Color32 {
    if is_oled() {
        Color32::from_rgb(108, 108, 108)
    } else if is_dark() {
        Color32::from_rgb(113, 113, 113)
    } else {
        Color32::from_rgb(144, 144, 144)
    }
}

#[inline]
pub fn yt_blue() -> Color32 {
    let [r, g, b] = active_accent_rgb();
    Color32::from_rgb(r, g, b)
}

#[inline]
pub fn on_accent() -> Color32 {
    let c = yt_blue();
    let luma = (0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32) / 255.0;
    if luma > 0.55 {
        Color32::from_rgb(15, 15, 15)
    } else {
        Color32::WHITE
    }
}

#[inline]
pub fn hover_overlay(alpha: u8) -> Color32 {
    if is_dark() {
        Color32::from_white_alpha(alpha)
    } else {
        Color32::from_black_alpha(alpha)
    }
}

pub fn set_backdrop_flags(acrylic: bool, ambient: bool) {
    BACKDROP_ACRYLIC.store(acrylic, Ordering::Relaxed);
    BACKDROP_AMBIENT.store(ambient, Ordering::Relaxed);
}

pub fn is_translucent() -> bool {
    BACKDROP_ACRYLIC.load(Ordering::Relaxed) || BACKDROP_AMBIENT.load(Ordering::Relaxed)
}

pub fn panel_bg() -> Color32 {
    if is_translucent() {
        Color32::TRANSPARENT
    } else {
        bg()
    }
}

pub fn joined_tab_bg() -> Color32 {
    if is_translucent() {
        chrome_bg()
    } else if is_oled() {
        surface()
    } else if is_dark() {
        Color32::from_rgb(33, 33, 36)
    } else {
        Color32::from_rgb(235, 236, 239)
    }
}

#[inline]
pub fn chrome_bg() -> Color32 {
    if BACKDROP_ACRYLIC.load(Ordering::Relaxed) {
        if is_oled() {
            Color32::from_rgba_unmultiplied(0, 0, 0, 145)
        } else if is_dark() {
            Color32::from_rgba_unmultiplied(16, 16, 20, 115)
        } else {
            Color32::from_rgba_unmultiplied(250, 251, 253, 95)
        }
    } else if BACKDROP_AMBIENT.load(Ordering::Relaxed) {
        if is_oled() {
            Color32::from_rgba_unmultiplied(0, 0, 0, 155)
        } else if is_dark() {
            Color32::from_rgba_unmultiplied(15, 15, 19, 130)
        } else {
            Color32::from_rgba_unmultiplied(248, 249, 251, 115)
        }
    } else {
        bg()
    }
}

pub fn card_fill() -> Color32 {
    if is_translucent() {
        if is_dark() {
            Color32::from_rgba_unmultiplied(255, 255, 255, 14)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 120)
        }
    } else {
        surface()
    }
}

pub fn card_stroke() -> Color32 {
    if is_translucent() {
        if is_dark() {
            Color32::from_rgba_unmultiplied(255, 255, 255, 26)
        } else {
            Color32::from_rgba_unmultiplied(0, 0, 0, 24)
        }
    } else {
        border()
    }
}

static MEDIUM: LazyLock<FontFamily> = LazyLock::new(|| FontFamily::Name("medium".into()));
static SEMIBOLD: LazyLock<FontFamily> = LazyLock::new(|| FontFamily::Name("semibold".into()));
static BOLD: LazyLock<FontFamily> = LazyLock::new(|| FontFamily::Name("bold".into()));
static ICONS: LazyLock<FontFamily> = LazyLock::new(|| FontFamily::Name("icons".into()));

pub fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn medium(size: f32) -> FontId {
    FontId::new(size, MEDIUM.clone())
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, SEMIBOLD.clone())
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, BOLD.clone())
}

pub fn icon_font(size: f32) -> FontId {
    FontId::new(size, ICONS.clone())
}

/// Draws a single Lucide icon glyph centered by its actual inked bounding box (`mesh_bounds`)
/// rather than typographic advance metrics, keeping glyphs dead-center inside circular buttons.
pub fn draw_icon_centered(
    painter: &egui::Painter,
    center: egui::Pos2,
    ico: char,
    size: f32,
    color: Color32,
) {
    if ico == icon::PLAY {
        draw_play_icon(painter, center, size, color);
        return;
    }
    if ico == icon::PAUSE {
        draw_pause_icon(painter, center, size, color);
        return;
    }
    let galley = painter.layout_no_wrap(ico.to_string(), icon_font(size), color);
    let bounds = if galley.mesh_bounds.is_positive() {
        galley.mesh_bounds
    } else {
        galley.rect
    };
    let pos = center - bounds.center().to_vec2();
    painter.galley(pos, galley, color);
}

/// Paints a network image without egui's oversized default spinner, showing a subtle
/// YouTube-style skeleton shimmer while pending.
pub fn paint_image_rounded(ui: &egui::Ui, url: &str, rect: egui::Rect, radius: u8) {
    let _ = paint_image_with_fit(ui, url, rect, radius, false, true);
}

/// Center-crops (`cover` fit) and paints a rounded network image so portrait cards
/// fill cleanly even when YouTube supplies 4:3 or 16:9 side-barred thumbnails.
pub fn paint_image_cover_rounded(ui: &egui::Ui, url: &str, rect: egui::Rect, radius: u8) {
    let _ = paint_image_with_fit(ui, url, rect, radius, true, true);
}

/// Center-crops (`cover` fit) and paints `primary_url`, seamlessly falling back to
/// `fallback_url` if `primary_url` is missing or failed to load (e.g. expired signed
/// playlist/podcast `sqp=` thumbnail URLs). Returns `false` if neither URL could render.
pub fn paint_image_cover_rounded_fallback(
    ui: &egui::Ui,
    primary_url: Option<&str>,
    fallback_url: Option<&str>,
    rect: egui::Rect,
    radius: u8,
) -> bool {
    if let Some(u) = primary_url.map(str::trim).filter(|s| !s.is_empty()) {
        if paint_image_with_fit(ui, u, rect, radius, true, false) {
            return true;
        }
    }
    if let Some(u) = fallback_url.map(str::trim).filter(|s| !s.is_empty()) {
        if paint_image_with_fit(ui, u, rect, radius, true, false) {
            return true;
        }
    }
    false
}

fn paint_image_with_fit(
    ui: &egui::Ui,
    url: &str,
    rect: egui::Rect,
    radius: u8,
    cover: bool,
    paint_on_err: bool,
) -> bool {
    if !ui.is_rect_visible(rect) {
        return true;
    }
    let probe = egui::Image::new(url)
        .show_loading_spinner(false)
        .corner_radius(CornerRadius::same(radius))
        .fit_to_exact_size(rect.size());
    let poll = probe.load_for_size(ui.ctx(), rect.size());
    let (tex_size, is_pending) = match &poll {
        Ok(egui::load::TexturePoll::Ready { texture }) => (Some(texture.size), false),
        Ok(egui::load::TexturePoll::Pending { .. }) => (None, true),
        Err(_) => (None, false),
    };
    if tex_size.is_none() {
        if !is_pending && !paint_on_err {
            return false;
        }
        let shade_col = if is_pending {
            let t = ui.input(|i| i.time) as f32;
            let pulse = 0.5 + 0.5 * (t * 3.2).sin();
            if is_dark() {
                let shade = (32.0 + 11.0 * pulse).round() as u8;
                Color32::from_rgb(shade, shade, shade + 4)
            } else {
                let shade = (228.0 + 12.0 * pulse).round() as u8;
                Color32::from_rgb(shade, shade, (shade + 3).min(255))
            }
        } else if is_dark() {
            Color32::from_rgb(32, 32, 36)
        } else {
            Color32::from_rgb(228, 228, 231)
        };
        ui.painter().rect_filled(rect, radius as f32, shade_col);
        if is_pending {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(50));
        }
        return true;
    }
    let mut img = probe;
    if cover {
        if let Some(ts) = tex_size.filter(|s| s.x > 1.0 && s.y > 1.0) {
            let src_aspect = ts.x / ts.y;
            let dst_aspect = (rect.width() / rect.height().max(1.0)).max(0.05);
            if src_aspect > dst_aspect * 1.02 {
                let u_span = (dst_aspect / src_aspect).clamp(0.08, 1.0);
                let u0 = (1.0 - u_span) * 0.5;
                img = img.uv(egui::Rect::from_min_max(
                    egui::pos2(u0, 0.0),
                    egui::pos2(u0 + u_span, 1.0),
                ));
            } else if src_aspect < dst_aspect * 0.98 {
                let v_span = (src_aspect / dst_aspect).clamp(0.08, 1.0);
                let v0 = (1.0 - v_span) * 0.5;
                img = img.uv(egui::Rect::from_min_max(
                    egui::pos2(0.0, v0),
                    egui::pos2(1.0, v0 + v_span),
                ));
            }
        }
    }
    img.paint_at(ui, rect);
    true
}

/// Lucide vector icon codepoints (matching assets/fonts/lucide.ttf).
pub mod icon {
    pub const HOUSE: char = '\u{e0f5}';
    pub const COMPASS: char = '\u{e09b}';
    pub const LIBRARY: char = '\u{e100}';
    pub const SEARCH: char = '\u{e151}';
    pub const CHEVRON_LEFT: char = '\u{e06e}';
    pub const CHEVRON_RIGHT: char = '\u{e06f}';
    pub const CHEVRON_UP: char = '\u{e070}';
    pub const CHEVRON_DOWN: char = '\u{e06d}';
    pub const PLAY: char = '\u{e13c}';
    pub const PAUSE: char = '\u{e12e}';
    pub const VOLUME_2: char = '\u{e1ab}';
    pub const VOLUME_1: char = '\u{e1aa}';
    pub const VOLUME_X: char = '\u{e1ac}';
    pub const X: char = '\u{e1b2}';
    pub const HISTORY: char = '\u{e1f5}';
    pub const USER: char = '\u{e19f}';
    pub const CIRCLE_USER: char = '\u{e461}';
    pub const SETTINGS: char = '\u{e154}';
    pub const LOG_OUT: char = '\u{e10e}';
    pub const CHECK: char = '\u{e06c}';
    pub const COPY: char = '\u{e09e}';
    pub const LINK: char = '\u{e102}';
    pub const DOWNLOAD: char = '\u{e0b2}';
    pub const LIST_PLUS: char = '\u{e23f}';
    pub const LIST_MUSIC: char = '\u{e2e0}';
    pub const RADIO: char = '\u{e142}';
    pub const SPARKLES: char = '\u{e412}';
    pub const ELLIPSIS_VERTICAL: char = '\u{e0b7}';
    pub const HEART: char = '\u{e0f2}';
    pub const THUMBS_DOWN: char = '\u{e189}';
    pub const HEADPHONES: char = '\u{e0f1}';
    pub const TRASH_2: char = '\u{e18e}';
    pub const FOLDER_OPEN: char = '\u{e247}';
}

const INTER_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
const INTER_MEDIUM: &[u8] = include_bytes!("../assets/fonts/Inter-Medium.ttf");
const INTER_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");
const INTER_EXTRABOLD: &[u8] = include_bytes!("../assets/fonts/Inter-ExtraBold.ttf");
const LUCIDE: &[u8] = include_bytes!("../assets/fonts/lucide.ttf");

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "inter_regular".into(),
        Arc::new(FontData::from_static(INTER_REGULAR)),
    );
    fonts.font_data.insert(
        "inter_medium".into(),
        Arc::new(FontData::from_static(INTER_MEDIUM)),
    );
    fonts.font_data.insert(
        "inter_semibold".into(),
        Arc::new(FontData::from_static(INTER_SEMIBOLD)),
    );
    fonts.font_data.insert(
        "inter_bold".into(),
        Arc::new(FontData::from_static(INTER_EXTRABOLD)),
    );
    fonts
        .font_data
        .insert("lucide".into(), Arc::new(FontData::from_static(LUCIDE)));

    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "inter_regular".into());
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .push("lucide".into());
    let prop_fallbacks: Vec<String> = fonts
        .families
        .get(&FontFamily::Proportional)
        .map(|list| {
            list.iter()
                .filter(|name| name.as_str() != "inter_regular" && name.as_str() != "lucide")
                .cloned()
                .collect()
        })
        .unwrap_or_default();

    let mut medium_list = vec!["inter_medium".into(), "inter_regular".into(), "lucide".into()];
    medium_list.extend(prop_fallbacks.iter().cloned());
    fonts.families.insert(MEDIUM.clone(), medium_list);

    let mut semibold_list = vec!["inter_semibold".into(), "inter_regular".into(), "lucide".into()];
    semibold_list.extend(prop_fallbacks.iter().cloned());
    fonts.families.insert(SEMIBOLD.clone(), semibold_list);

    let mut bold_list = vec!["inter_bold".into(), "inter_semibold".into(), "lucide".into()];
    bold_list.extend(prop_fallbacks);
    fonts.families.insert(BOLD.clone(), bold_list);
    fonts
        .families
        .insert(ICONS.clone(), vec!["lucide".into()]);

    ctx.set_fonts(fonts);

    sync_active_theme(ctx, crate::model::ThemeMode::System);
}

pub fn sync_active_theme(ctx: &egui::Context, mode: crate::model::ThemeMode) -> bool {
    let oled = mode == crate::model::ThemeMode::OledBlack;
    let pref = match mode {
        crate::model::ThemeMode::System => egui::ThemePreference::System,
        crate::model::ThemeMode::Dark | crate::model::ThemeMode::OledBlack => {
            egui::ThemePreference::Dark
        }
        crate::model::ThemeMode::Light => egui::ThemePreference::Light,
    };
    ctx.set_theme(pref);
    let dark = ctx.theme() == egui::Theme::Dark;
    set_dark_mode(dark);
    OLED_MODE.store(oled && dark, Ordering::Relaxed);

    let acc_dark = ACCENT_DARK_RGB.load(Ordering::Relaxed);
    let acc_light = ACCENT_LIGHT_RGB.load(Ordering::Relaxed);
    let sig = ((oled as u64) << 63)
        | ((dark as u64) << 62)
        | ((acc_dark as u64) << 24)
        | (acc_light as u64);
    if APPLIED_STYLE_SIG.swap(sig, Ordering::Relaxed) != sig {
        ctx.set_style_of(
            egui::Theme::Dark,
            build_style(true, oled, unpack_rgb(acc_dark)),
        );
        ctx.set_style_of(
            egui::Theme::Light,
            build_style(false, false, unpack_rgb(acc_light)),
        );
    }
    dark
}

fn build_style(dark: bool, oled: bool, accent_rgb: [u8; 3]) -> egui::Style {
    let mut style = egui::Style::default();
    style.interaction.selectable_labels = false;
    let accent_col = Color32::from_rgb(accent_rgb[0], accent_rgb[1], accent_rgb[2]);
    let (
        panel_bg,
        window_fill,
        window_stroke_col,
        shadow_col,
        extreme_bg,
        faint_bg,
        text_col,
        surface_col,
        border_col,
        chip_col,
        chip_hover_col,
        active_bg,
        active_fg,
        blue_col,
    ) = if dark && oled {
        (
            Color32::BLACK,
            Color32::from_rgb(14, 14, 16),
            Color32::from_rgba_unmultiplied(255, 255, 255, 22),
            Color32::from_black_alpha(200),
            Color32::from_rgb(6, 6, 6),
            Color32::from_rgb(14, 14, 14),
            Color32::from_rgb(245, 245, 245),
            Color32::from_rgb(10, 10, 10),
            Color32::from_rgb(36, 36, 36),
            Color32::from_rgb(22, 22, 22),
            Color32::from_rgb(36, 36, 36),
            Color32::from_rgb(48, 48, 48),
            Color32::WHITE,
            accent_col,
        )
    } else if dark {
        (
            Color32::from_rgb(15, 15, 15),
            Color32::from_rgb(28, 28, 30),
            Color32::from_rgba_unmultiplied(255, 255, 255, 22),
            Color32::from_black_alpha(180),
            Color32::from_rgb(18, 18, 18),
            Color32::from_rgb(28, 28, 28),
            Color32::from_rgb(241, 241, 241),
            Color32::from_rgb(24, 24, 24),
            Color32::from_rgb(48, 48, 48),
            Color32::from_rgb(39, 39, 39),
            Color32::from_rgb(56, 56, 56),
            Color32::from_rgb(72, 72, 72),
            Color32::WHITE,
            accent_col,
        )
    } else {
        (
            Color32::from_rgb(255, 255, 255),
            Color32::from_rgb(255, 255, 255),
            Color32::from_rgba_unmultiplied(0, 0, 0, 26),
            Color32::from_black_alpha(48),
            Color32::from_rgb(242, 242, 242),
            Color32::from_rgb(245, 245, 245),
            Color32::from_rgb(15, 15, 15),
            Color32::from_rgb(248, 248, 248),
            Color32::from_rgb(224, 224, 224),
            Color32::from_rgb(242, 242, 242),
            Color32::from_rgb(229, 229, 229),
            Color32::from_rgb(212, 212, 212),
            Color32::from_rgb(15, 15, 15),
            accent_col,
        )
    };

    style.visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    style.visuals.panel_fill = panel_bg;
    style.visuals.window_fill = window_fill;
    style.visuals.window_corner_radius = CornerRadius::same(12);
    style.visuals.menu_corner_radius = CornerRadius::same(12);
    style.visuals.window_stroke = Stroke::new(1.0, window_stroke_col);
    style.visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 2,
        color: shadow_col,
    };
    style.visuals.extreme_bg_color = extreme_bg;
    style.visuals.faint_bg_color = faint_bg;
    style.visuals.override_text_color = Some(text_col);
    style.visuals.selection.bg_fill = blue_col.gamma_multiply(if dark { 0.3 } else { 0.18 });
    style.visuals.selection.stroke = Stroke::new(1.0, blue_col);

    style.visuals.widgets.noninteractive.bg_fill = surface_col;
    style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, text_col);
    style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, border_col);
    style.visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    style.visuals.widgets.inactive.bg_fill = chip_col;
    style.visuals.widgets.inactive.weak_bg_fill = chip_col;
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, text_col);
    style.visuals.widgets.inactive.bg_stroke = Stroke::NONE;
    style.visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    style.visuals.widgets.hovered.bg_fill = chip_hover_col;
    style.visuals.widgets.hovered.weak_bg_fill = chip_hover_col;
    style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, active_fg);
    style.visuals.widgets.hovered.bg_stroke = Stroke::NONE;
    style.visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

    style.visuals.widgets.active.bg_fill = active_bg;
    style.visuals.widgets.active.weak_bg_fill = active_bg;
    style.visuals.widgets.active.fg_stroke = Stroke::new(1.0, active_fg);
    style.visuals.widgets.active.corner_radius = CornerRadius::same(8);

    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.menu_margin = egui::Margin::same(6);
    style.spacing.scroll = egui::style::ScrollStyle::floating();
    style.spacing.scroll.bar_width = 7.0;
    style.spacing.scroll.floating_width = 7.0;
    style.spacing.scroll.floating_allocated_width = 0.0;
    style.spacing.scroll.bar_outer_margin = 2.0;
    style.spacing.scroll.bar_inner_margin = 4.0;
    style.spacing.scroll.foreground_color = true;
    style.spacing.scroll.dormant_handle_opacity = 0.0;
    style.spacing.scroll.active_handle_opacity = 0.52;
    style.spacing.scroll.interact_handle_opacity = 0.85;
    style.spacing.scroll.dormant_background_opacity = 0.0;
    style.spacing.scroll.active_background_opacity = 0.06;
    style.spacing.scroll.interact_background_opacity = 0.14;

    style
}

/// Draw a YouTube-style rounded red play badge at `center`.
fn draw_gear_shape(
    painter: &egui::Painter,
    center: egui::Pos2,
    outer_r: f32,
    root_r: f32,
    teeth: usize,
    tooth_duty: f32,
    slope: f32,
    color: Color32,
) {
    painter.circle_filled(center, root_r, color);
    let step = std::f32::consts::TAU / teeth as f32;
    let base_r = root_r * 0.88;
    for i in 0..teeth {
        let a0 = i as f32 * step;
        let a1 = a0 + step * slope;
        let a2 = a0 + step * (slope + tooth_duty);
        let a3 = a0 + step * (2.0 * slope + tooth_duty);
        let pts = vec![
            egui::pos2(center.x + base_r * a0.cos(), center.y + base_r * a0.sin()),
            egui::pos2(center.x + outer_r * a1.cos(), center.y + outer_r * a1.sin()),
            egui::pos2(center.x + outer_r * a2.cos(), center.y + outer_r * a2.sin()),
            egui::pos2(center.x + base_r * a3.cos(), center.y + base_r * a3.sin()),
        ];
        painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
    }
}

fn draw_play_triangle(painter: &egui::Painter, center: egui::Pos2, s: f32, color: Color32) {
    let pts = vec![
        egui::pos2(center.x - s * 0.65, center.y - s),
        egui::pos2(center.x + s * 1.1, center.y),
        egui::pos2(center.x - s * 0.65, center.y + s),
    ];
    painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}

pub fn draw_app_logo(painter: &egui::Painter, rect: egui::Rect, logo: crate::model::AppLogo) {
    use crate::model::AppLogo;
    let radius = (rect.height() * 0.25).clamp(4.0, 14.0);
    painter.rect_filled(rect, radius, YT_RED);
    let c = rect.center();
    let h = rect.height();

    match logo {
        AppLogo::Classic => {
            draw_play_triangle(painter, c, h * 0.28, Color32::WHITE);
        }
        AppLogo::GearPlay8 => {
            draw_gear_shape(painter, c, h * 0.34, h * 0.245, 8, 0.40, 0.12, Color32::WHITE);
            draw_play_triangle(
                painter,
                egui::pos2(c.x + h * 0.015, c.y),
                h * 0.145,
                YT_RED,
            );
        }
        AppLogo::GearPure8 => {
            draw_gear_shape(painter, c, h * 0.34, h * 0.245, 8, 0.40, 0.12, Color32::WHITE);
            painter.circle_filled(c, h * 0.125, YT_RED);
        }
        AppLogo::GearFine14 => {
            draw_gear_shape(painter, c, h * 0.355, h * 0.27, 14, 0.34, 0.14, Color32::WHITE);
            painter.circle_filled(c, h * 0.17, YT_RED);
            draw_play_triangle(
                painter,
                egui::pos2(c.x + h * 0.015, c.y),
                h * 0.115,
                Color32::WHITE,
            );
        }
        AppLogo::GearHub10 => {
            draw_gear_shape(painter, c, h * 0.35, h * 0.265, 10, 0.38, 0.12, Color32::WHITE);
            painter.circle_filled(c, h * 0.175, YT_RED);
            draw_play_triangle(
                painter,
                egui::pos2(c.x + h * 0.015, c.y),
                h * 0.10,
                Color32::WHITE,
            );
        }
        AppLogo::GearChunky6 => {
            draw_gear_shape(painter, c, h * 0.345, h * 0.235, 6, 0.42, 0.12, Color32::WHITE);
            painter.circle_filled(c, h * 0.115, YT_RED);
        }
    }
}

pub fn draw_icon(ui: &mut egui::Ui, ch: char, size: f32, color: Color32) {
    if ch == icon::PLAY || ch == icon::PAUSE {
        let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(size), egui::Sense::hover());
        draw_icon_centered(ui.painter(), rect.center(), ch, size, color);
        return;
    }
    ui.label(
        egui::RichText::new(ch.to_string())
            .font(icon_font(size))
            .color(color),
    );
}

pub fn ease_out_cubic(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u * u
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    Color32::from_rgba_unmultiplied(
        (a.r() as f32 * inv + b.r() as f32 * t).round() as u8,
        (a.g() as f32 * inv + b.g() as f32 * t).round() as u8,
        (a.b() as f32 * inv + b.b() as f32 * t).round() as u8,
        (a.a() as f32 * inv + b.a() as f32 * t).round() as u8,
    )
}

/// Crisp YouTube-style thumbs-up vector icon centered at `c`.
pub fn draw_thumbs_up(
    painter: &egui::Painter,
    c: egui::Pos2,
    s: f32,
    color: Color32,
    filled: bool,
) {
    let stroke = Stroke::new((s * 0.12).max(1.3), color);
    // Wrist cuff on the left
    let cuff = egui::Rect::from_min_max(
        egui::pos2(c.x - s * 0.44, c.y - s * 0.08),
        egui::pos2(c.x - s * 0.24, c.y + s * 0.36),
    );
    // Thumb + fist body
    let body = vec![
        egui::pos2(c.x - s * 0.22, c.y - s * 0.06),
        egui::pos2(c.x - s * 0.04, c.y - s * 0.40),
        egui::pos2(c.x + s * 0.08, c.y - s * 0.40),
        egui::pos2(c.x + s * 0.06, c.y - s * 0.14),
        egui::pos2(c.x + s * 0.36, c.y - s * 0.14),
        egui::pos2(c.x + s * 0.42, c.y - s * 0.04),
        egui::pos2(c.x + s * 0.34, c.y + s * 0.34),
        egui::pos2(c.x - s * 0.22, c.y + s * 0.34),
    ];
    if filled {
        painter.rect_filled(cuff, 1.5, color);
        painter.add(egui::Shape::convex_polygon(body, color, Stroke::NONE));
    } else {
        painter.rect_stroke(cuff, 1.5, stroke, egui::StrokeKind::Middle);
        painter.add(egui::Shape::closed_line(body, stroke));
    }
}

/// Crisp YouTube-style notification bell vector icon centered at `c`.
pub fn draw_bell(painter: &egui::Painter, c: egui::Pos2, s: f32, color: Color32) {
    let stroke = Stroke::new((s * 0.11).max(1.3), color);
    let dome = vec![
        egui::pos2(c.x - s * 0.30, c.y + s * 0.16),
        egui::pos2(c.x - s * 0.24, c.y - s * 0.18),
        egui::pos2(c.x - s * 0.08, c.y - s * 0.34),
        egui::pos2(c.x + s * 0.08, c.y - s * 0.34),
        egui::pos2(c.x + s * 0.24, c.y - s * 0.18),
        egui::pos2(c.x + s * 0.30, c.y + s * 0.16),
        egui::pos2(c.x + s * 0.38, c.y + s * 0.24),
        egui::pos2(c.x - s * 0.38, c.y + s * 0.24),
    ];
    painter.add(egui::Shape::closed_line(dome, stroke));
    painter.circle_filled(egui::pos2(c.x, c.y + s * 0.34), (s * 0.09).max(1.3), color);
}

/// Crisp YouTube-style curved share arrow centered at `c`.
pub fn draw_share_icon(painter: &egui::Painter, c: egui::Pos2, s: f32, color: Color32) {
    let stroke = Stroke::new((s * 0.12).max(1.4), color);
    let pts = vec![
        egui::pos2(c.x - s * 0.36, c.y + s * 0.32),
        egui::pos2(c.x - s * 0.28, c.y + s * 0.02),
        egui::pos2(c.x - s * 0.04, c.y - s * 0.10),
        egui::pos2(c.x + s * 0.16, c.y - s * 0.10),
    ];
    painter.add(egui::Shape::line(pts, stroke));
    let head = vec![
        egui::pos2(c.x + s * 0.14, c.y - s * 0.30),
        egui::pos2(c.x + s * 0.40, c.y - s * 0.06),
        egui::pos2(c.x + s * 0.14, c.y + s * 0.18),
    ];
    painter.add(egui::Shape::convex_polygon(head, color, Stroke::NONE));
}

/// Crisp YouTube-style rounded comment / live chat speech bubble centered at `c`.
pub fn draw_comment_icon(painter: &egui::Painter, c: egui::Pos2, s: f32, color: Color32) {
    let w = (s * 0.09).max(1.5);
    let stroke = Stroke::new(w, color);
    let left = c.x - s * 0.41;
    let right = c.x + s * 0.41;
    let top = c.y - s * 0.36;
    let bottom = c.y + s * 0.20;
    let tail_y = c.y + s * 0.39;
    let r = (s * 0.14).min((bottom - top) * 0.45);
    let steps = 5;

    let push_arc = |pts: &mut Vec<egui::Pos2>, cx: f32, cy: f32, a0: f32, a1: f32| {
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let a = a0 + (a1 - a0) * t;
            pts.push(egui::pos2(cx + a.cos() * r, cy + a.sin() * r));
        }
    };

    let mut bubble = Vec::with_capacity((steps + 1) * 3 + 4);
    let pi = std::f32::consts::PI;
    push_arc(&mut bubble, left + r, top + r, pi, 1.5 * pi);
    push_arc(&mut bubble, right - r, top + r, 1.5 * pi, 2.0 * pi);
    push_arc(&mut bubble, right - r, bottom - r, 0.0, 0.5 * pi);
    bubble.push(egui::pos2(left + s * 0.26, bottom));
    // Softly rounded bottom-left tail tip
    bubble.push(egui::pos2(left + s * 0.05, tail_y - s * 0.02));
    bubble.push(egui::pos2(left + s * 0.015, tail_y - s * 0.01));
    bubble.push(egui::pos2(left, tail_y - s * 0.04));
    painter.add(egui::Shape::closed_line(bubble, stroke));

    let draw_round_line = |x0: f32, x1: f32, y: f32| {
        let p0 = egui::pos2(x0, y);
        let p1 = egui::pos2(x1, y);
        painter.line_segment([p0, p1], stroke);
        let cap_r = w * 0.5;
        painter.circle_filled(p0, cap_r, color);
        painter.circle_filled(p1, cap_r, color);
    };
    draw_round_line(c.x - s * 0.20, c.x + s * 0.20, c.y - s * 0.14);
    draw_round_line(c.x - s * 0.20, c.x + s * 0.08, c.y + s * 0.01);
}

/// Crisp Lucide-style dashed Select all (`text-select`) icon centered at `c`.
pub fn draw_select_all_icon(painter: &egui::Painter, c: egui::Pos2, s: f32, color: Color32) {
    let w = (s * 0.085).max(1.25);
    let cap_r = w * 0.5;
    let stroke = Stroke::new(w, color);
    let h = s * 0.37;
    let r = s * 0.10;
    let arm = s * 0.09;
    let pi = std::f32::consts::PI;

    let left = c.x - h;
    let right = c.x + h;
    let top = c.y - h;
    let bottom = c.y + h;

    let draw_corner = |cx: f32, cy: f32, a0: f32, a1: f32, p_start: egui::Pos2, p_end: egui::Pos2| {
        let mut pts = Vec::with_capacity(7);
        pts.push(p_start);
        for i in 0..=4 {
            let t = i as f32 / 4.0;
            let a = a0 + (a1 - a0) * t;
            pts.push(egui::pos2(cx + a.cos() * r, cy + a.sin() * r));
        }
        pts.push(p_end);
        painter.circle_filled(p_start, cap_r, color);
        painter.circle_filled(p_end, cap_r, color);
        painter.add(egui::Shape::line(pts, stroke));
    };

    // Four rounded dashed corners
    draw_corner(
        left + r,
        top + r,
        pi,
        1.5 * pi,
        egui::pos2(left, top + r + arm),
        egui::pos2(left + r + arm, top),
    );
    draw_corner(
        right - r,
        top + r,
        1.5 * pi,
        2.0 * pi,
        egui::pos2(right - r - arm, top),
        egui::pos2(right, top + r + arm),
    );
    draw_corner(
        right - r,
        bottom - r,
        0.0,
        0.5 * pi,
        egui::pos2(right, bottom - r - arm),
        egui::pos2(right - r - arm, bottom),
    );
    draw_corner(
        left + r,
        bottom - r,
        0.5 * pi,
        pi,
        egui::pos2(left + r + arm, bottom),
        egui::pos2(left, bottom - r - arm),
    );

    // Two centered text lines inside the selection frame
    let draw_round_line = |x0: f32, x1: f32, y: f32| {
        let p0 = egui::pos2(x0, y);
        let p1 = egui::pos2(x1, y);
        painter.line_segment([p0, p1], stroke);
        painter.circle_filled(p0, cap_r, color);
        painter.circle_filled(p1, cap_r, color);
    };
    draw_round_line(c.x - s * 0.17, c.x + s * 0.17, c.y - s * 0.10);
    draw_round_line(c.x - s * 0.17, c.x + s * 0.10, c.y + s * 0.10);
}

/// Crisp solid Play triangle centered at `c` (optically shifted slightly right).
pub fn draw_play_icon(painter: &egui::Painter, c: egui::Pos2, s: f32, color: Color32) {
    let tri = vec![
        egui::pos2(c.x - s * 0.28, c.y - s * 0.36),
        egui::pos2(c.x + s * 0.36, c.y),
        egui::pos2(c.x - s * 0.28, c.y + s * 0.36),
    ];
    painter.add(egui::Shape::convex_polygon(tri, color, Stroke::NONE));
}

/// Crisp solid Pause bars centered at `c`.
pub fn draw_pause_icon(painter: &egui::Painter, c: egui::Pos2, s: f32, color: Color32) {
    let bar_w = (s * 0.22).max(2.0);
    let bar_h = s * 0.70;
    let gap = (s * 0.18).max(1.8);
    let radius = (s * 0.07).max(0.8);
    for dx in [-(bar_w + gap * 0.5), gap * 0.5] {
        painter.rect_filled(
            egui::Rect::from_min_size(
                egui::pos2(c.x + dx, c.y - bar_h * 0.5),
                egui::vec2(bar_w, bar_h),
            ),
            radius,
            color,
        );
    }
}

/// YouTube-style Next track (`|>|`) icon centered at `c`.
pub fn draw_next_icon(painter: &egui::Painter, c: egui::Pos2, s: f32, color: Color32) {
    let tri = vec![
        egui::pos2(c.x - s * 0.34, c.y - s * 0.34),
        egui::pos2(c.x + s * 0.14, c.y),
        egui::pos2(c.x - s * 0.34, c.y + s * 0.34),
    ];
    painter.add(egui::Shape::convex_polygon(tri, color, Stroke::NONE));
    let bar = egui::Rect::from_min_max(
        egui::pos2(c.x + s * 0.20, c.y - s * 0.33),
        egui::pos2(c.x + s * 0.35, c.y + s * 0.33),
    );
    painter.rect_filled(bar, 1.0, color);
}

/// Crisp Shuffle icon centered at `c`.
pub fn draw_shuffle_icon(painter: &egui::Painter, c: egui::Pos2, s: f32, color: Color32) {
    let stroke = Stroke::new((s * 0.12).max(1.3), color);
    painter.add(egui::Shape::line(
        vec![
            egui::pos2(c.x - s * 0.38, c.y - s * 0.24),
            egui::pos2(c.x - s * 0.10, c.y - s * 0.24),
            egui::pos2(c.x + s * 0.14, c.y + s * 0.24),
            egui::pos2(c.x + s * 0.36, c.y + s * 0.24),
        ],
        stroke,
    ));
    painter.add(egui::Shape::line(
        vec![
            egui::pos2(c.x - s * 0.38, c.y + s * 0.24),
            egui::pos2(c.x - s * 0.10, c.y + s * 0.24),
            egui::pos2(c.x + s * 0.14, c.y - s * 0.24),
            egui::pos2(c.x + s * 0.36, c.y - s * 0.24),
        ],
        stroke,
    ));
    for dy in [-s * 0.24, s * 0.24] {
        let head = vec![
            egui::pos2(c.x + s * 0.26, c.y + dy - s * 0.14),
            egui::pos2(c.x + s * 0.44, c.y + dy),
            egui::pos2(c.x + s * 0.26, c.y + dy + s * 0.14),
        ];
        painter.add(egui::Shape::convex_polygon(head, color, Stroke::NONE));
    }
}

/// Crisp smiley face icon centered at `c` for the emote picker button.
pub fn draw_smile_icon(painter: &egui::Painter, c: egui::Pos2, s: f32, color: Color32) {
    let r = s * 0.42;
    let stroke = Stroke::new((s * 0.10).max(1.2), color);
    painter.circle_stroke(c, r, stroke);
    painter.circle_filled(
        egui::pos2(c.x - r * 0.34, c.y - r * 0.22),
        (s * 0.07).max(1.1),
        color,
    );
    painter.circle_filled(
        egui::pos2(c.x + r * 0.34, c.y - r * 0.22),
        (s * 0.07).max(1.1),
        color,
    );
    painter.add(egui::Shape::line(
        vec![
            egui::pos2(c.x - r * 0.42, c.y + r * 0.16),
            egui::pos2(c.x - r * 0.18, c.y + r * 0.38),
            egui::pos2(c.x + r * 0.18, c.y + r * 0.38),
            egui::pos2(c.x + r * 0.42, c.y + r * 0.16),
        ],
        stroke,
    ));
}

/// Crisp pin icon centered at `c` for pinned comments.
pub fn draw_pin_icon(painter: &egui::Painter, c: egui::Pos2, s: f32, color: Color32) {
    let stroke = Stroke::new((s * 0.11).max(1.2), color);
    let head = vec![
        egui::pos2(c.x - s * 0.22, c.y - s * 0.36),
        egui::pos2(c.x + s * 0.22, c.y - s * 0.36),
        egui::pos2(c.x + s * 0.16, c.y - s * 0.04),
        egui::pos2(c.x + s * 0.32, c.y + s * 0.08),
        egui::pos2(c.x - s * 0.32, c.y + s * 0.08),
        egui::pos2(c.x - s * 0.16, c.y - s * 0.04),
    ];
    painter.add(egui::Shape::closed_line(head, stroke));
    painter.line_segment(
        [
            egui::pos2(c.x, c.y + s * 0.08),
            egui::pos2(c.x, c.y + s * 0.42),
        ],
        stroke,
    );
}

/// YouTube-style Theater Mode wide rectangle icon.
pub fn draw_theater_icon(
    painter: &egui::Painter,
    c: egui::Pos2,
    s: f32,
    color: Color32,
    active: bool,
) {
    let w = if active { s * 0.80 } else { s * 0.96 };
    let h = if active { s * 0.62 } else { s * 0.56 };
    let r = egui::Rect::from_center_size(c, egui::vec2(w, h));
    painter.rect_stroke(r, 2.0, Stroke::new(1.7, color), egui::StrokeKind::Middle);
}

/// YouTube-style Miniplayer (PiP) icon.
pub fn draw_miniplayer_icon(painter: &egui::Painter, c: egui::Pos2, s: f32, color: Color32) {
    let outer = egui::Rect::from_center_size(c, egui::vec2(s * 0.94, s * 0.68));
    painter.rect_stroke(outer, 2.0, Stroke::new(1.5, color), egui::StrokeKind::Middle);
    let inner = egui::Rect::from_min_max(
        egui::pos2(outer.right() - s * 0.42, outer.bottom() - s * 0.32),
        egui::pos2(outer.right() - s * 0.10, outer.bottom() - s * 0.10),
    );
    painter.rect_filled(inner, 1.0, color);
}

/// Compact seekbar part-label icon (outlined tooltip pill with text line over a seekbar track).
pub fn draw_seekbar_tag_icon(
    painter: &egui::Painter,
    c: egui::Pos2,
    s: f32,
    color: Color32,
    active: bool,
) {
    let pill = egui::Rect::from_center_size(
        egui::pos2(c.x, c.y - s * 0.16),
        egui::vec2(s * 0.86, s * 0.48),
    );
    if active {
        painter.rect_filled(pill, 2.0, color.gamma_multiply(0.22));
    }
    painter.rect_stroke(pill, 2.0, Stroke::new(1.35, color), egui::StrokeKind::Middle);
    painter.line_segment(
        [
            egui::pos2(pill.left() + s * 0.20, pill.center().y),
            egui::pos2(pill.right() - s * 0.20, pill.center().y),
        ],
        Stroke::new(1.25, color),
    );
    let bar_y = c.y + s * 0.30;
    painter.line_segment(
        [
            egui::pos2(c.x - s * 0.44, bar_y),
            egui::pos2(c.x + s * 0.44, bar_y),
        ],
        Stroke::new(1.4, color),
    );
    painter.circle_filled(egui::pos2(c.x - s * 0.06, bar_y), (s * 0.12).max(1.7), color);
}

/// Crisp vector scissors icon (not present in the subsetted lucide.ttf font).
pub fn draw_scissors_icon(painter: &egui::Painter, c: egui::Pos2, s: f32, color: Color32) {
    let stroke = Stroke::new((s * 0.115).max(1.2), color);
    let r = (s * 0.15).max(1.7);
    let top_ring = egui::pos2(c.x - s * 0.25, c.y - s * 0.23);
    let bot_ring = egui::pos2(c.x - s * 0.25, c.y + s * 0.23);
    painter.circle_stroke(top_ring, r, stroke);
    painter.circle_stroke(bot_ring, r, stroke);
    // Crossed blades
    painter.line_segment(
        [
            egui::pos2(top_ring.x + r * 0.72, top_ring.y + r * 0.62),
            egui::pos2(c.x + s * 0.36, c.y + s * 0.29),
        ],
        stroke,
    );
    painter.line_segment(
        [
            egui::pos2(bot_ring.x + r * 0.72, bot_ring.y - r * 0.62),
            egui::pos2(c.x + s * 0.36, c.y - s * 0.29),
        ],
        stroke,
    );
}

/// Camera screenshot icon with optional DropBoard live cyan/blue status dot.
pub fn draw_camera_icon(
    painter: &egui::Painter,
    c: egui::Pos2,
    s: f32,
    color: Color32,
    dropboard_online: bool,
) {
    let stroke = Stroke::new(1.5, color);
    let body = egui::Rect::from_center_size(
        egui::pos2(c.x, c.y + s * 0.06),
        egui::vec2(s * 0.94, s * 0.66),
    );
    painter.rect_stroke(body, 2.4, stroke, egui::StrokeKind::Middle);

    // Top camera hump
    let bump = [
        egui::pos2(c.x - s * 0.22, body.top()),
        egui::pos2(c.x - s * 0.14, body.top() - s * 0.14),
        egui::pos2(c.x + s * 0.14, body.top() - s * 0.14),
        egui::pos2(c.x + s * 0.22, body.top()),
    ];
    painter.add(egui::Shape::line(bump.to_vec(), stroke));

    // Lens circle
    painter.circle_stroke(body.center(), s * 0.18, stroke);

    // DropBoard connected indicator dot (top-right inside camera body)
    if dropboard_online {
        let dot_pos = egui::pos2(body.right() - s * 0.18, body.top() + s * 0.16);
        painter.circle_filled(dot_pos, s * 0.085, Color32::from_rgb(56, 189, 248));
    }
}

/// YouTube-style Fullscreen corner brackets icon.
pub fn draw_fullscreen_icon(
    painter: &egui::Painter,
    c: egui::Pos2,
    s: f32,
    color: Color32,
    is_fullscreen: bool,
) {
    let stroke = Stroke::new(1.8, color);
    let outer = s * 0.39;
    if is_fullscreen {
        let inner = s * 0.14;
        let arm = outer - inner;
        for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let vertex = egui::pos2(c.x + sx * inner, c.y + sy * inner);
            let h_end = egui::pos2(vertex.x + sx * arm, vertex.y);
            let v_end = egui::pos2(vertex.x, vertex.y + sy * arm);
            painter.add(egui::Shape::line(vec![h_end, vertex, v_end], stroke));
        }
    } else {
        let arm = s * 0.22;
        for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let corner = egui::pos2(c.x + sx * outer, c.y + sy * outer);
            let h_end = egui::pos2(corner.x - sx * arm, corner.y);
            let v_end = egui::pos2(corner.x, corner.y - sy * arm);
            painter.add(egui::Shape::line(vec![h_end, corner, v_end], stroke));
        }
    }
}

/// Crisp refresh / reload circular arrow icon centered at `c`.
pub fn draw_refresh_icon(painter: &egui::Painter, c: egui::Pos2, s: f32, color: Color32) {
    let r = s * 0.36;
    let stroke = Stroke::new((s * 0.12).max(1.4), color);
    let steps = 16;
    let start = -0.35_f32;
    let sweep = std::f32::consts::TAU * 0.76;
    let pts: Vec<egui::Pos2> = (0..=steps)
        .map(|k| {
            let a = start + sweep * (k as f32 / steps as f32);
            egui::pos2(c.x + r * a.cos(), c.y + r * a.sin())
        })
        .collect();
    painter.add(egui::Shape::line(pts, stroke));
    let tip = egui::pos2(c.x + r * start.cos(), c.y + r * start.sin());
    let head = vec![
        egui::pos2(tip.x + s * 0.10, tip.y - s * 0.22),
        egui::pos2(tip.x + s * 0.16, tip.y + s * 0.08),
        egui::pos2(tip.x - s * 0.16, tip.y + s * 0.04),
    ];
    painter.add(egui::Shape::convex_polygon(head, color, Stroke::NONE));
}

/// Crisp YouTube Shorts badge outline + inner play glyph centered at `c`.
pub fn draw_shorts_icon(painter: &egui::Painter, c: egui::Pos2, s: f32, color: Color32) {
    let r = egui::Rect::from_center_size(c, egui::vec2(s * 0.66, s * 0.88));
    painter.rect_stroke(
        r,
        s * 0.16,
        Stroke::new((s * 0.10).max(1.4), color),
        egui::StrokeKind::Middle,
    );
    let tri = vec![
        egui::pos2(c.x - s * 0.10, c.y - s * 0.16),
        egui::pos2(c.x + s * 0.16, c.y),
        egui::pos2(c.x - s * 0.10, c.y + s * 0.16),
    ];
    painter.add(egui::Shape::convex_polygon(tri, color, Stroke::NONE));
}

/// Crisp anti-aliased crescent moon + sparkle star icon for Sleep Timer (Lucide MoonStar silhouette).
pub fn draw_sleep_timer_icon(
    ctx: &egui::Context,
    painter: &egui::Painter,
    center: egui::Pos2,
    size: f32,
    color: Color32,
) {
    let ppp = ctx.pixels_per_point();
    let px = (((size * ppp).round() as usize) + 1 & !1).clamp(16, 128);
    let key = egui::Id::unique(("sleep_moon_star_icon", px));
    let tex = ctx
        .data_mut(|d| d.get_temp::<egui::TextureHandle>(key))
        .unwrap_or_else(|| {
            let mut pixels = vec![Color32::TRANSPARENT; px * px];
            // Sample on a normalized 24x24 grid with 4x4 supersampling.
            let scale = 24.0 / px as f32;
            let in_shape = |u: f32, v: f32| -> bool {
                // Smooth solid crescent moon (outer disk minus offset upper-right cutout)
                let dx1 = u - 10.6;
                let dy1 = v - 13.0;
                let r1_sq = dx1 * dx1 + dy1 * dy1;
                let dx2 = u - 14.9;
                let dy2 = v - 9.0;
                let r2_sq = dx2 * dx2 + dy2 * dy2;
                let in_moon = r1_sq <= 7.8 * 7.8 && r2_sq >= 6.1 * 6.1;
                // Crisp 4-point concave sparkle star at upper-right (17.6, 6.2)
                let sx = (u - 17.6).abs();
                let sy = (v - 6.2).abs();
                let in_star = sx.sqrt() + sy.sqrt() <= 1.68;
                in_moon || in_star
            };
            for y in 0..px {
                for x in 0..px {
                    let mut hits = 0u32;
                    for sy in 0..4 {
                        for sx in 0..4 {
                            let u = (x as f32 + (sx as f32 + 0.5) * 0.25) * scale;
                            let v = (y as f32 + (sy as f32 + 0.5) * 0.25) * scale;
                            if in_shape(u, v) {
                                hits += 1;
                            }
                        }
                    }
                    if hits > 0 {
                        let a = ((hits as f32 / 16.0) * 255.0).round() as u8;
                        pixels[y * px + x] = Color32::from_white_alpha(a);
                    }
                }
            }
            let img = egui::ColorImage {
                size: [px, px],
                source_size: egui::Vec2::splat(px as f32),
                pixels,
            };
            let tex = ctx.load_texture(
                format!("sleep-moon-star-{px}"),
                img,
                egui::TextureOptions::LINEAR,
            );
            ctx.data_mut(|d| d.insert_temp(key, tex.clone()));
            tex
        });
    let rect = egui::Rect::from_center_size(center, egui::Vec2::splat(size));
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    painter.image(tex.id(), rect, uv, color);
}

/// Crisp vector incognito icon (detective hat + spectacles) scaled around `c`.
pub fn draw_incognito_icon(painter: &egui::Painter, c: egui::Pos2, s: f32, color: Color32) {
    let w = (s * 0.11).max(1.3);
    // Crown of hat
    let hat_crown = vec![
        egui::pos2(c.x - s * 0.28, c.y - s * 0.08),
        egui::pos2(c.x - s * 0.19, c.y - s * 0.42),
        egui::pos2(c.x + s * 0.19, c.y - s * 0.42),
        egui::pos2(c.x + s * 0.28, c.y - s * 0.08),
    ];
    painter.add(egui::Shape::convex_polygon(
        hat_crown,
        color,
        egui::Stroke::NONE,
    ));
    // Brim line
    painter.line_segment(
        [
            egui::pos2(c.x - s * 0.46, c.y - s * 0.06),
            egui::pos2(c.x + s * 0.46, c.y - s * 0.06),
        ],
        egui::Stroke::new((w * 1.15).max(1.5), color),
    );
    // Two round glasses lenses + bridge
    let eye_y = c.y + s * 0.22;
    let eye_dx = s * 0.21;
    let r = (s * 0.145).max(2.2);
    painter.circle_stroke(
        egui::pos2(c.x - eye_dx, eye_y),
        r,
        egui::Stroke::new(w, color),
    );
    painter.circle_stroke(
        egui::pos2(c.x + eye_dx, eye_y),
        r,
        egui::Stroke::new(w, color),
    );
    painter.line_segment(
        [
            egui::pos2(c.x - eye_dx + r, eye_y),
            egui::pos2(c.x + eye_dx - r, eye_y),
        ],
        egui::Stroke::new(w, color),
    );
}

/// Generate a crisp 64x64 YouTube-rs RGBA icon for the window titlebar & Windows taskbar.
pub fn generate_app_icon_for(logo: crate::model::AppLogo) -> egui::IconData {
    use crate::model::AppLogo;
    let size: u32 = 64;
    let mut rgba = vec![0u8; (size * size * 4) as usize];

    let inside_rounded_rect = |px: f32, py: f32, x0: f32, y0: f32, x1: f32, y1: f32, r: f32| -> bool {
        let cx = px.clamp(x0 + r, x1 - r);
        let cy = py.clamp(y0 + r, y1 - r);
        let dx = px - cx;
        let dy = py - cy;
        (dx * dx + dy * dy) <= r * r && px >= x0 && px <= x1 && py >= y0 && py <= y1
    };

    let inside_tri = |px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32, cx: f32, cy: f32| -> bool {
        let s1 = (px - bx) * (ay - by) - (ax - bx) * (py - by);
        let s2 = (px - cx) * (by - cy) - (bx - cx) * (py - cy);
        let s3 = (px - ax) * (cy - ay) - (cx - ax) * (py - ay);
        let has_neg = s1 < 0.0 || s2 < 0.0 || s3 < 0.0;
        let has_pos = s1 > 0.0 || s2 > 0.0 || s3 > 0.0;
        !(has_neg && has_pos)
    };

    let inside_play = |px: f32, py: f32, cx: f32, cy: f32, s: f32| -> bool {
        inside_tri(
            px,
            py,
            cx - s * 0.65,
            cy - s,
            cx + s * 1.1,
            cy,
            cx - s * 0.65,
            cy + s,
        )
    };

    let inside_gear = |px: f32, py: f32, cx: f32, cy: f32, outer_r: f32, root_r: f32, teeth: usize, tooth_duty: f32, slope: f32| -> bool {
        let dx = px - cx;
        let dy = py - cy;
        let r = (dx * dx + dy * dy).sqrt();
        if r <= root_r {
            return true;
        }
        if r > outer_r {
            return false;
        }
        let step = std::f32::consts::TAU / teeth as f32;
        let theta = dy.atan2(dx).rem_euclid(std::f32::consts::TAU);
        let u = (theta % step) / step;
        let t = ((r - root_r) / (outer_r - root_r)).clamp(0.0, 1.0);
        let half_w = 0.5 * tooth_duty + slope * (1.0 - t);
        (u - 0.5).abs() <= half_w
    };

    let badge_h = 44.0f32;
    let cx = 32.0f32;
    let cy = 32.0f32;

    // 4x4 supersampling for clean anti-aliased edges
    for y in 0..size {
        for x in 0..size {
            let mut r_acc = 0.0f32;
            let mut g_acc = 0.0f32;
            let mut b_acc = 0.0f32;
            let mut a_acc = 0.0f32;
            for sy in 0..4 {
                for sx in 0..4 {
                    let px = x as f32 + (sx as f32 + 0.5) * 0.25;
                    let py = y as f32 + (sy as f32 + 0.5) * 0.25;
                    if inside_rounded_rect(px, py, 3.0, 10.0, 61.0, 54.0, 13.0) {
                        a_acc += 1.0;
                        let is_white = match logo {
                            AppLogo::Classic => inside_play(px, py, cx, cy, badge_h * 0.28),
                            AppLogo::GearPlay8 => {
                                inside_gear(px, py, cx, cy, badge_h * 0.34, badge_h * 0.245, 8, 0.40, 0.12)
                                    && !inside_play(px, py, cx + badge_h * 0.015, cy, badge_h * 0.145)
                            }
                            AppLogo::GearPure8 => {
                                let d2 = (px - cx).powi(2) + (py - cy).powi(2);
                                inside_gear(px, py, cx, cy, badge_h * 0.34, badge_h * 0.245, 8, 0.40, 0.12)
                                    && d2 > (badge_h * 0.125).powi(2)
                            }
                            AppLogo::GearFine14 => {
                                let d2 = (px - cx).powi(2) + (py - cy).powi(2);
                                let in_gear = inside_gear(px, py, cx, cy, badge_h * 0.355, badge_h * 0.27, 14, 0.34, 0.14)
                                    && d2 > (badge_h * 0.17).powi(2);
                                in_gear || inside_play(px, py, cx + badge_h * 0.015, cy, badge_h * 0.115)
                            }
                            AppLogo::GearHub10 => {
                                let d2 = (px - cx).powi(2) + (py - cy).powi(2);
                                let in_gear = inside_gear(px, py, cx, cy, badge_h * 0.35, badge_h * 0.265, 10, 0.38, 0.12)
                                    && d2 > (badge_h * 0.175).powi(2);
                                in_gear || inside_play(px, py, cx + badge_h * 0.015, cy, badge_h * 0.10)
                            }
                            AppLogo::GearChunky6 => {
                                let d2 = (px - cx).powi(2) + (py - cy).powi(2);
                                inside_gear(px, py, cx, cy, badge_h * 0.345, badge_h * 0.235, 6, 0.42, 0.12)
                                    && d2 > (badge_h * 0.115).powi(2)
                            }
                        };
                        if is_white {
                            r_acc += 255.0;
                            g_acc += 255.0;
                            b_acc += 255.0;
                        } else {
                            r_acc += 255.0;
                            g_acc += 0.0;
                            b_acc += 51.0;
                        }
                    }
                }
            }
            let idx = ((y * size + x) * 4) as usize;
            if a_acc > 0.0 {
                rgba[idx] = (r_acc / a_acc).round() as u8;
                rgba[idx + 1] = (g_acc / a_acc).round() as u8;
                rgba[idx + 2] = (b_acc / a_acc).round() as u8;
                rgba[idx + 3] = ((a_acc / 16.0) * 255.0).round() as u8;
            }
        }
    }

    egui::IconData {
        rgba,
        width: size,
        height: size,
    }
}

/// Extracts a vivid `(dark_rgb, light_rgb)` accent pair from a decoded thumbnail image.
///
/// Follows the FocusGrow cover-art sampling algorithm:
/// - Samples up to a 32x32 grid, ignoring near-black (`<= 20`) and near-white (`>= 250`) pixels.
/// - Filters to saturated pixels (`sat > 0.22`) and requires a minimum colored-pixel ratio.
/// - Returns a crisp neutral slate pair for monochrome/desaturated thumbnails.
/// - Boosts saturation and clamps lightness independently for dark/OLED and light themes.
pub fn extract_thumbnail_accent_pair(img: &image::RgbImage) -> Option<([u8; 3], [u8; 3])> {
    let w = img.width();
    let h = img.height();
    if w == 0 || h == 0 {
        return None;
    }

    let step_x = (w / 32).max(1);
    let step_y = (h / 32).max(1);

    let mut total_sampled: usize = 0;
    let mut color_count: usize = 0;
    let mut sum_r: f64 = 0.0;
    let mut sum_g: f64 = 0.0;
    let mut sum_b: f64 = 0.0;

    let mut y = 0;
    while y < h {
        let mut x = 0;
        while x < w {
            let p = img.get_pixel(x, y);
            let (r, g, b) = (p[0], p[1], p[2]);
            total_sampled += 1;

            let max_c = r.max(g).max(b);
            let min_c = r.min(g).min(b);
            if max_c > 20 && max_c < 250 {
                let sat = (max_c - min_c) as f64 / max_c as f64;
                if sat > 0.22 {
                    sum_r += r as f64;
                    sum_g += g as f64;
                    sum_b += b as f64;
                    color_count += 1;
                }
            }
            x += step_x;
        }
        y += step_y;
    }

    let min_colored = (total_sampled / 10).max(12);
    if color_count < min_colored {
        return Some(([226, 232, 240], [71, 85, 105]));
    }

    let avg_r = (sum_r / color_count as f64) / 255.0;
    let avg_g = (sum_g / color_count as f64) / 255.0;
    let avg_b = (sum_b / color_count as f64) / 255.0;

    let (hue, sat, light) = rgb_to_hsl(avg_r, avg_g, avg_b);

    let (dr, dg, db) = hsl_to_rgb(hue, sat.max(0.65), light.clamp(0.55, 0.72));
    let dark_luma = 0.299 * dr + 0.587 * dg + 0.114 * db;
    let dark_rgb = if dark_luma < 0.12 {
        [128, 216, 255]
    } else {
        [
            (dr * 255.0).round().clamp(0.0, 255.0) as u8,
            (dg * 255.0).round().clamp(0.0, 255.0) as u8,
            (db * 255.0).round().clamp(0.0, 255.0) as u8,
        ]
    };

    let (lr, lg, lb) = hsl_to_rgb(hue, sat.max(0.65), light.clamp(0.32, 0.46));
    let light_luma = 0.299 * lr + 0.587 * lg + 0.114 * lb;
    let light_rgb = if light_luma > 0.60 {
        DEFAULT_ACCENT_LIGHT
    } else {
        [
            (lr * 255.0).round().clamp(0.0, 255.0) as u8,
            (lg * 255.0).round().clamp(0.0, 255.0) as u8,
            (lb * 255.0).round().clamp(0.0, 255.0) as u8,
        ]
    };

    Some((dark_rgb, light_rgb))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid_rgb(w: u32, h: u32, r: u8, g: u8, b: u8) -> image::RgbImage {
        image::RgbImage::from_pixel(w, h, image::Rgb([r, g, b]))
    }

    #[test]
    fn monochrome_thumbnail_falls_back_to_neutral_slate() {
        let (dark, light) = extract_thumbnail_accent_pair(&solid_rgb(16, 16, 140, 140, 140)).unwrap();
        assert_eq!(dark, [226, 232, 240]);
        assert_eq!(light, [71, 85, 105]);
    }

    #[test]
    fn near_black_thumbnail_falls_back_to_neutral_slate() {
        let (dark, _) = extract_thumbnail_accent_pair(&solid_rgb(16, 16, 12, 12, 12)).unwrap();
        assert_eq!(dark, [226, 232, 240]);
    }

    #[test]
    fn vivid_red_thumbnail_extracts_red_accent_pair() {
        let (dark, light) = extract_thumbnail_accent_pair(&solid_rgb(32, 32, 220, 30, 40)).unwrap();
        assert!(dark[0] > dark[2] && dark[0] > dark[1], "dark red: {dark:?}");
        assert!(light[0] > light[2] && light[0] > light[1], "light red: {light:?}");
        let dark_luma = 0.299 * dark[0] as f64 + 0.587 * dark[1] as f64 + 0.114 * dark[2] as f64;
        let light_luma = 0.299 * light[0] as f64 + 0.587 * light[1] as f64 + 0.114 * light[2] as f64;
        assert!(dark_luma > light_luma, "dark variant should be brighter than light variant");
    }

    #[test]
    fn oled_and_accent_hex_roundtrip() {
        assert_eq!(crate::model::ThemeMode::from_key("oled_black"), crate::model::ThemeMode::OledBlack);
        assert_eq!(crate::model::ThemeMode::from_key("oled"), crate::model::ThemeMode::OledBlack);
        assert_eq!(crate::model::parse_hex_rgb("#3EA6FF"), Some([62, 166, 255]));
        assert_eq!(crate::model::format_hex_rgb([62, 166, 255]), "#3EA6FF");
    }
}
