use crate::auth::Session;
use crate::innertube::{self, WebConfig};
use crate::model::{SearchFilter, UpNextFilterMode, VideoItem};

pub(super) struct AmbientArtResult {
    pub soft: Option<(u32, u32, Vec<u8>)>,
    pub tiled: Option<(u32, u32, Vec<u8>)>,
    pub palette: [[u8; 3]; 4],
    pub accent_pair: Option<([u8; 3], [u8; 3])>,
}

pub(super) fn blur_ambient_art(bytes: &[u8], include_textures: bool) -> Option<AmbientArtResult> {
    const N: u32 = 64;
    let img = image::load_from_memory(bytes).ok()?.to_rgb8();
    let accent_pair = crate::theme::extract_thumbnail_accent_pair(&img);
    if !include_textures {
        return Some(AmbientArtResult {
            soft: None,
            tiled: None,
            palette: [[96, 128, 210], [180, 92, 130], [72, 160, 175], [140, 100, 195]],
            accent_pair,
        });
    }
    let small = image::imageops::resize(&img, N, N, image::imageops::FilterType::Triangle);

    let mut sum = [0.0f32; 3];
    let mut best = (0.0f32, [120.0f32, 90.0, 210.0]);
    for p in small.pixels() {
        let rgb = [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0];
        sum[0] += rgb[0];
        sum[1] += rgb[1];
        sum[2] += rgb[2];
        let max_c = rgb[0].max(rgb[1]).max(rgb[2]);
        let min_c = rgb[0].min(rgb[1]).min(rgb[2]);
        let sat = if max_c > 0.001 {
            (max_c - min_c) / max_c
        } else {
            0.0
        };
        let score = sat * max_c * (1.0 - (max_c - 0.65).abs() * 0.4);
        if score > best.0 {
            best = (score, [p[0] as f32, p[1] as f32, p[2] as f32]);
        }
    }
    let count = (N * N) as f32;
    let tint = if best.0 > 0.08 {
        best.1
    } else {
        [
            (sum[0] / count * 255.0).max(56.0),
            (sum[1] / count * 255.0).max(56.0),
            (sum[2] / count * 255.0).max(72.0),
        ]
    };

    let mut px: Vec<[f32; 3]> = small
        .pixels()
        .map(|p| {
            let r = p[0] as f32;
            let g = p[1] as f32;
            let b = p[2] as f32;
            let luma = (0.299 * r + 0.587 * g + 0.114 * b) / 255.0;
            let dark = (1.0 - (luma / 0.45).clamp(0.0, 1.0)).powi(2);
            [
                r + (tint[0] - r) * dark * 0.42,
                g + (tint[1] - g) * dark * 0.42,
                b + (tint[2] - b) * dark * 0.42,
            ]
        })
        .collect();

    let box_pass = |src: &[[f32; 3]], side: usize, r: isize, wrap: bool, horizontal: bool| -> Vec<[f32; 3]> {
        let d = (2 * r + 1) as f32;
        let mut out = vec![[0.0f32; 3]; src.len()];
        for y in 0..side {
            for x in 0..side {
                let mut acc = [0.0f32; 3];
                for o in -r..=r {
                    let (sx, sy) = if horizontal {
                        let nx = if wrap {
                            (x as isize + o).rem_euclid(side as isize) as usize
                        } else {
                            (x as isize + o).clamp(0, side as isize - 1) as usize
                        };
                        (nx, y)
                    } else {
                        let ny = if wrap {
                            (y as isize + o).rem_euclid(side as isize) as usize
                        } else {
                            (y as isize + o).clamp(0, side as isize - 1) as usize
                        };
                        (x, ny)
                    };
                    let p = src[sy * side + sx];
                    acc[0] += p[0];
                    acc[1] += p[1];
                    acc[2] += p[2];
                }
                out[y * side + x] = [acc[0] / d, acc[1] / d, acc[2] / d];
            }
        }
        out
    };

    let n = N as usize;
    for _ in 0..3 {
        let h = box_pass(&px, n, 5, false, true);
        px = box_pass(&h, n, 5, false, false);
    }

    let to_rgba = |buf: &[[f32; 3]]| -> Vec<u8> {
        buf.iter()
            .flat_map(|p| {
                [
                    p[0].clamp(0.0, 255.0) as u8,
                    p[1].clamp(0.0, 255.0) as u8,
                    p[2].clamp(0.0, 255.0) as u8,
                    255,
                ]
            })
            .collect()
    };

    let soft_rgba = to_rgba(&px);

    // Build a 128x128 seamless 2x2 mirrored tile + periodic wrap-around heavy blur
    // so repeating across any viewport produces organic blended glow with zero visible seams/squares.
    let tw = n * 2;
    let mut tiled = vec![[0.0f32; 3]; tw * tw];
    for y in 0..tw {
        let sy = if y < n { y } else { tw - 1 - y };
        for x in 0..tw {
            let sx = if x < n { x } else { tw - 1 - x };
            tiled[y * tw + x] = px[sy * n + sx];
        }
    }
    for _ in 0..3 {
        let h = box_pass(&tiled, tw, 9, true, true);
        tiled = box_pass(&h, tw, 9, true, false);
    }
    let tiled_rgba = to_rgba(&tiled);

    let sample_quad = |x: usize, y: usize| -> [u8; 3] {
        let p = px[y * n + x];
        let mx = p[0].max(p[1]).max(p[2]).max(1.0);
        let boost = if mx < 85.0 { 85.0 / mx } else { 1.0 };
        [
            (p[0] * boost).clamp(24.0, 245.0) as u8,
            (p[1] * boost).clamp(24.0, 245.0) as u8,
            (p[2] * boost).clamp(28.0, 245.0) as u8,
        ]
    };
    let palette = [
        sample_quad(n / 4, n / 4),
        sample_quad(n * 3 / 4, n / 4),
        sample_quad(n / 4, n * 3 / 4),
        sample_quad(n * 3 / 4, n * 3 / 4),
    ];

    Some(AmbientArtResult {
        soft: Some((N, N, soft_rgba)),
        tiled: Some((tw as u32, tw as u32, tiled_rgba)),
        palette,
        accent_pair,
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn resolve_related_chip_fallback(
    http: &reqwest::Client,
    cfg: &WebConfig,
    session: Option<&Session>,
    video_id: &str,
    mode: UpNextFilterMode,
    channel_name: &str,
    video_title: &str,
    base_related: &[VideoItem],
    home_fallback: &[VideoItem],
) -> Vec<VideoItem> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    seen.insert(video_id.to_owned());

    fn push_unique(
        out: &mut Vec<VideoItem>,
        seen: &mut std::collections::HashSet<String>,
        list: &[VideoItem],
    ) {
        for it in list {
            if !it.id.is_empty() && it.playlist_browse_id.is_none() && seen.insert(it.id.clone()) {
                out.push(it.clone());
            }
        }
    }

    match mode {
        UpNextFilterMode::All => {
            push_unique(&mut out, &mut seen, base_related);
        }
        UpNextFilterMode::FromChannel => {
            let ch_low = channel_name.trim().to_ascii_lowercase();
            let matching: Vec<VideoItem> = base_related
                .iter()
                .filter(|it| {
                    !ch_low.is_empty() && it.channel.trim().to_ascii_lowercase() == ch_low
                })
                .cloned()
                .collect();
            push_unique(&mut out, &mut seen, &matching);
            if out.len() < 8 && !channel_name.trim().is_empty() {
                if let Ok(page) = innertube::search(
                    http,
                    channel_name,
                    innertube::encode_search_params(SearchFilter::default()).as_deref(),
                    None,
                    cfg,
                    session,
                )
                .await
                {
                    let exact: Vec<VideoItem> = page
                        .items
                        .iter()
                        .filter(|it| it.channel.trim().to_ascii_lowercase() == ch_low)
                        .cloned()
                        .collect();
                    push_unique(&mut out, &mut seen, &exact);
                    if out.len() < 5 {
                        push_unique(&mut out, &mut seen, &page.items);
                    }
                }
            }
            if out.is_empty() {
                push_unique(&mut out, &mut seen, base_related);
            }
        }
        UpNextFilterMode::Related => {
            let query = extract_related_topic_query(video_title, channel_name);
            if !query.is_empty() {
                if let Ok(page) = innertube::search(
                    http,
                    &query,
                    innertube::encode_search_params(SearchFilter::default()).as_deref(),
                    None,
                    cfg,
                    session,
                )
                .await
                {
                    push_unique(&mut out, &mut seen, &page.items);
                }
            }
            push_unique(&mut out, &mut seen, base_related);
        }
        UpNextFilterMode::ForYou => {
            push_unique(&mut out, &mut seen, home_fallback);
            push_unique(&mut out, &mut seen, base_related);
        }
    }
    out
}

pub fn extract_related_topic_query(title: &str, channel: &str) -> String {
    let mut cleaned = String::with_capacity(title.len());
    let mut paren_depth = 0usize;
    let mut bracket_depth = 0usize;
    for ch in title.chars() {
        match ch {
            '(' => paren_depth += 1,
            ')' => paren_depth = paren_depth.saturating_sub(1),
            '[' => bracket_depth += 1,
            ']' => bracket_depth = bracket_depth.saturating_sub(1),
            '|' | '｜' | '•' | '/' if paren_depth == 0 && bracket_depth == 0 => {
                cleaned.push(' ');
            }
            _ if paren_depth == 0 && bracket_depth == 0 => cleaned.push(ch),
            _ => {}
        }
    }
    let words: Vec<&str> = cleaned
        .split_whitespace()
        .filter(|w| !w.starts_with('#') && w.chars().any(|c| c.is_alphanumeric()))
        .take(7)
        .collect();
    let base = words.join(" ");
    if base.is_empty() {
        channel.trim().to_owned()
    } else {
        base
    }
}

pub fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as usize;
        let b1 = chunk.get(1).copied().unwrap_or(0) as usize;
        let b2 = chunk.get(2).copied().unwrap_or(0) as usize;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[(n >> 18) & 0x3F] as char);
        out.push(TABLE[(n >> 12) & 0x3F] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(n >> 6) & 0x3F] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[n & 0x3F] as char
        } else {
            '='
        });
    }
    out
}
