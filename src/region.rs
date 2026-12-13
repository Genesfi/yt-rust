//! YouTube content locations (`gl`) and locale-aware formatting for YouTube
//! compact numbers (`4K` -> `4 rb`, `1.2M` -> `1,2 jt`, `1.2万`, `4 mil`, etc.)
//! and relative time / metadata strings (`4 days ago` -> `4 hari yang lalu`).

use crate::i18n;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct YouTubeLocation {
    pub code: &'static str,
    pub name: &'static str,
    pub native_name: &'static str,
}

/// Official YouTube supported content locations (`gl` ISO 3166-1 alpha-2 codes),
/// sorted alphabetically by English country/region name.
pub const YOUTUBE_LOCATIONS: &[YouTubeLocation] = &[
    YouTubeLocation { code: "DZ", name: "Algeria", native_name: "الجزائر" },
    YouTubeLocation { code: "AR", name: "Argentina", native_name: "Argentina" },
    YouTubeLocation { code: "AU", name: "Australia", native_name: "Australia" },
    YouTubeLocation { code: "AT", name: "Austria", native_name: "Österreich" },
    YouTubeLocation { code: "AZ", name: "Azerbaijan", native_name: "Azərbaycan" },
    YouTubeLocation { code: "BH", name: "Bahrain", native_name: "البحرين" },
    YouTubeLocation { code: "BD", name: "Bangladesh", native_name: "বাংলাদেশ" },
    YouTubeLocation { code: "BY", name: "Belarus", native_name: "Беларусь" },
    YouTubeLocation { code: "BE", name: "Belgium", native_name: "België / Belgique" },
    YouTubeLocation { code: "BO", name: "Bolivia", native_name: "Bolivia" },
    YouTubeLocation { code: "BA", name: "Bosnia and Herzegovina", native_name: "Bosna i Hercegovina" },
    YouTubeLocation { code: "BR", name: "Brazil", native_name: "Brasil" },
    YouTubeLocation { code: "BG", name: "Bulgaria", native_name: "България" },
    YouTubeLocation { code: "KH", name: "Cambodia", native_name: "កម្ពុជា" },
    YouTubeLocation { code: "CA", name: "Canada", native_name: "Canada" },
    YouTubeLocation { code: "CL", name: "Chile", native_name: "Chile" },
    YouTubeLocation { code: "CO", name: "Colombia", native_name: "Colombia" },
    YouTubeLocation { code: "CR", name: "Costa Rica", native_name: "Costa Rica" },
    YouTubeLocation { code: "HR", name: "Croatia", native_name: "Hrvatska" },
    YouTubeLocation { code: "CY", name: "Cyprus", native_name: "Κύπρος" },
    YouTubeLocation { code: "CZ", name: "Czechia", native_name: "Česko" },
    YouTubeLocation { code: "DK", name: "Denmark", native_name: "Danmark" },
    YouTubeLocation { code: "DO", name: "Dominican Republic", native_name: "República Dominicana" },
    YouTubeLocation { code: "EC", name: "Ecuador", native_name: "Ecuador" },
    YouTubeLocation { code: "EG", name: "Egypt", native_name: "مصر" },
    YouTubeLocation { code: "SV", name: "El Salvador", native_name: "El Salvador" },
    YouTubeLocation { code: "EE", name: "Estonia", native_name: "Eesti" },
    YouTubeLocation { code: "FI", name: "Finland", native_name: "Suomi" },
    YouTubeLocation { code: "FR", name: "France", native_name: "France" },
    YouTubeLocation { code: "GE", name: "Georgia", native_name: "საქართველო" },
    YouTubeLocation { code: "DE", name: "Germany", native_name: "Deutschland" },
    YouTubeLocation { code: "GH", name: "Ghana", native_name: "Ghana" },
    YouTubeLocation { code: "GR", name: "Greece", native_name: "Ελλάδα" },
    YouTubeLocation { code: "GT", name: "Guatemala", native_name: "Guatemala" },
    YouTubeLocation { code: "HN", name: "Honduras", native_name: "Honduras" },
    YouTubeLocation { code: "HK", name: "Hong Kong", native_name: "香港" },
    YouTubeLocation { code: "HU", name: "Hungary", native_name: "Magyarország" },
    YouTubeLocation { code: "IS", name: "Iceland", native_name: "Ísland" },
    YouTubeLocation { code: "IN", name: "India", native_name: "भारत" },
    YouTubeLocation { code: "ID", name: "Indonesia", native_name: "Indonesia" },
    YouTubeLocation { code: "IQ", name: "Iraq", native_name: "العراق" },
    YouTubeLocation { code: "IE", name: "Ireland", native_name: "Ireland" },
    YouTubeLocation { code: "IL", name: "Israel", native_name: "ישראל" },
    YouTubeLocation { code: "IT", name: "Italy", native_name: "Italia" },
    YouTubeLocation { code: "JM", name: "Jamaica", native_name: "Jamaica" },
    YouTubeLocation { code: "JP", name: "Japan", native_name: "日本" },
    YouTubeLocation { code: "JO", name: "Jordan", native_name: "الأردن" },
    YouTubeLocation { code: "KZ", name: "Kazakhstan", native_name: "Қазақстан" },
    YouTubeLocation { code: "KE", name: "Kenya", native_name: "Kenya" },
    YouTubeLocation { code: "KW", name: "Kuwait", native_name: "الكويت" },
    YouTubeLocation { code: "LA", name: "Laos", native_name: "ລາວ" },
    YouTubeLocation { code: "LV", name: "Latvia", native_name: "Latvija" },
    YouTubeLocation { code: "LB", name: "Lebanon", native_name: "لبنان" },
    YouTubeLocation { code: "LY", name: "Libya", native_name: "ليبيا" },
    YouTubeLocation { code: "LI", name: "Liechtenstein", native_name: "Liechtenstein" },
    YouTubeLocation { code: "LT", name: "Lithuania", native_name: "Lietuva" },
    YouTubeLocation { code: "LU", name: "Luxembourg", native_name: "Luxembourg" },
    YouTubeLocation { code: "MY", name: "Malaysia", native_name: "Malaysia" },
    YouTubeLocation { code: "MT", name: "Malta", native_name: "Malta" },
    YouTubeLocation { code: "MX", name: "Mexico", native_name: "México" },
    YouTubeLocation { code: "ME", name: "Montenegro", native_name: "Crna Gora" },
    YouTubeLocation { code: "MA", name: "Morocco", native_name: "المغرب" },
    YouTubeLocation { code: "NP", name: "Nepal", native_name: "नेपाल" },
    YouTubeLocation { code: "NL", name: "Netherlands", native_name: "Nederland" },
    YouTubeLocation { code: "NZ", name: "New Zealand", native_name: "New Zealand" },
    YouTubeLocation { code: "NI", name: "Nicaragua", native_name: "Nicaragua" },
    YouTubeLocation { code: "NG", name: "Nigeria", native_name: "Nigeria" },
    YouTubeLocation { code: "MK", name: "North Macedonia", native_name: "Северна Македонија" },
    YouTubeLocation { code: "NO", name: "Norway", native_name: "Norge" },
    YouTubeLocation { code: "OM", name: "Oman", native_name: "عُمان" },
    YouTubeLocation { code: "PK", name: "Pakistan", native_name: "پاکستان" },
    YouTubeLocation { code: "PA", name: "Panama", native_name: "Panamá" },
    YouTubeLocation { code: "PG", name: "Papua New Guinea", native_name: "Papua New Guinea" },
    YouTubeLocation { code: "PY", name: "Paraguay", native_name: "Paraguay" },
    YouTubeLocation { code: "PE", name: "Peru", native_name: "Perú" },
    YouTubeLocation { code: "PH", name: "Philippines", native_name: "Philippines" },
    YouTubeLocation { code: "PL", name: "Poland", native_name: "Polska" },
    YouTubeLocation { code: "PT", name: "Portugal", native_name: "Portugal" },
    YouTubeLocation { code: "PR", name: "Puerto Rico", native_name: "Puerto Rico" },
    YouTubeLocation { code: "QA", name: "Qatar", native_name: "قطر" },
    YouTubeLocation { code: "RO", name: "Romania", native_name: "România" },
    YouTubeLocation { code: "RU", name: "Russia", native_name: "Россия" },
    YouTubeLocation { code: "SA", name: "Saudi Arabia", native_name: "السعودية" },
    YouTubeLocation { code: "SN", name: "Senegal", native_name: "Sénégal" },
    YouTubeLocation { code: "RS", name: "Serbia", native_name: "Србија" },
    YouTubeLocation { code: "SG", name: "Singapore", native_name: "Singapore" },
    YouTubeLocation { code: "SK", name: "Slovakia", native_name: "Slovensko" },
    YouTubeLocation { code: "SI", name: "Slovenia", native_name: "Slovenija" },
    YouTubeLocation { code: "ZA", name: "South Africa", native_name: "South Africa" },
    YouTubeLocation { code: "KR", name: "South Korea", native_name: "대한민국" },
    YouTubeLocation { code: "ES", name: "Spain", native_name: "España" },
    YouTubeLocation { code: "LK", name: "Sri Lanka", native_name: "ශ්‍රී ලංකාව" },
    YouTubeLocation { code: "SE", name: "Sweden", native_name: "Sverige" },
    YouTubeLocation { code: "CH", name: "Switzerland", native_name: "Schweiz / Suisse" },
    YouTubeLocation { code: "TW", name: "Taiwan", native_name: "台灣" },
    YouTubeLocation { code: "TZ", name: "Tanzania", native_name: "Tanzania" },
    YouTubeLocation { code: "TH", name: "Thailand", native_name: "ประเทศไทย" },
    YouTubeLocation { code: "TN", name: "Tunisia", native_name: "تونس" },
    YouTubeLocation { code: "TR", name: "Turkey", native_name: "Türkiye" },
    YouTubeLocation { code: "UG", name: "Uganda", native_name: "Uganda" },
    YouTubeLocation { code: "UA", name: "Ukraine", native_name: "Україна" },
    YouTubeLocation { code: "AE", name: "United Arab Emirates", native_name: "الإمارات العربية المتحدة" },
    YouTubeLocation { code: "GB", name: "United Kingdom", native_name: "United Kingdom" },
    YouTubeLocation { code: "US", name: "United States", native_name: "United States" },
    YouTubeLocation { code: "UY", name: "Uruguay", native_name: "Uruguay" },
    YouTubeLocation { code: "VE", name: "Venezuela", native_name: "Venezuela" },
    YouTubeLocation { code: "VN", name: "Vietnam", native_name: "Việt Nam" },
    YouTubeLocation { code: "YE", name: "Yemen", native_name: "اليمن" },
    YouTubeLocation { code: "ZW", name: "Zimbabwe", native_name: "Zimbabwe" },
];

pub fn normalize_location_code(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("auto") {
        return "auto".to_owned();
    }
    let upper = trimmed.to_ascii_uppercase();
    if location_by_code(&upper).is_some() {
        upper
    } else {
        "auto".to_owned()
    }
}

pub fn location_by_code(code: &str) -> Option<&'static YouTubeLocation> {
    let trimmed = code.trim();
    YOUTUBE_LOCATIONS
        .iter()
        .find(|loc| loc.code.eq_ignore_ascii_case(trimmed))
}

pub fn location_display_label(loc: &YouTubeLocation) -> String {
    if loc.native_name.eq_ignore_ascii_case(loc.name) {
        format!("{} ({})", loc.name, loc.code)
    } else {
        format!("{} — {} ({})", loc.name, loc.native_name, loc.code)
    }
}

pub fn location_short_name(code: &str) -> String {
    if let Some(loc) = location_by_code(code) {
        loc.name.to_owned()
    } else if !code.trim().is_empty() {
        code.trim().to_ascii_uppercase()
    } else {
        "United States".to_owned()
    }
}

/// Compact number abbreviation rules used by official YouTube across languages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompactNumberStyle {
    /// English / international standard: `4K`, `1.2M`, `1.5B` (`.` decimal, `,` thousands)
    StandardDot,
    /// Indonesian / Malay: `4 rb`, `1,2 jt`, `1,5 M` (`,` decimal, `.` thousands)
    Indonesian,
    /// East Asian 10,000-grouped myriad system:
    /// - Japanese (`ja`): `4,500`, `1.2万`, `1.5億`
    /// - Korean (`ko`): `4.5천`, `1.2만`, `1.5억`
    /// - Simplified Chinese (`zh-CN`): `4,500`, `1.2万`, `1.5亿`
    /// - Traditional Chinese (`zh-TW`/`zh-HK`): `4,500`, `1.2萬`, `1.5億`
    EastAsianMyriad {
        thousand: Option<&'static str>,
        ten_k: &'static str,
        hundred_m: &'static str,
    },
    /// Regional 1,000-grouped system with custom suffixes and decimal/thousands separators:
    /// e.g. Portuguese (`mil`/`mi`/`bi`), German (`Tsd.`/`Mio.`/`Mrd.`), French (`k`/`M`/`Md`),
    /// Spanish (`k`/`M`/`B`), Russian (`тыс.`/`млн`/`млрд`), Vietnamese (`N`/`Tr`/`T`),
    /// Turkish (`B`/`Mn`/`Mr`), Polish (`tys.`/`mln`/`mld`), Italian (`mila`/`Mln`/`Mld`),
    /// Dutch (`K`/`mln.`/`mld.`), Arabic (`ألف`/`مليون`/`مليار`).
    CustomThousands {
        k: &'static str,
        m: &'static str,
        b: &'static str,
        space: bool,
        decimal: char,
        thousands_sep: &'static str,
    },
    /// Thai (`th`): `พัน` (10^3), `หมื่น` (10^4), `แสน` (10^5), `ล้าน` (10^6)
    Thai,
}

pub fn number_style_for_locale(locale_code: &str) -> CompactNumberStyle {
    let norm = locale_code.trim().replace('_', "-").to_ascii_lowercase();
    if norm == "zh-tw" || norm == "zh-hk" || norm == "zh-hant" {
        return CompactNumberStyle::EastAsianMyriad {
            thousand: None,
            ten_k: "萬",
            hundred_m: "億",
        };
    }
    let base = norm.split('-').next().unwrap_or("en");
    match base {
        "id" | "ms" => CompactNumberStyle::Indonesian,
        "ja" => CompactNumberStyle::EastAsianMyriad {
            thousand: None,
            ten_k: "万",
            hundred_m: "億",
        },
        "ko" => CompactNumberStyle::EastAsianMyriad {
            thousand: Some("천"),
            ten_k: "만",
            hundred_m: "억",
        },
        "zh" => CompactNumberStyle::EastAsianMyriad {
            thousand: None,
            ten_k: "万",
            hundred_m: "亿",
        },
        "pt" => CompactNumberStyle::CustomThousands {
            k: "mil",
            m: "mi",
            b: "bi",
            space: true,
            decimal: ',',
            thousands_sep: ".",
        },
        "de" => CompactNumberStyle::CustomThousands {
            k: "Tsd.",
            m: "Mio.",
            b: "Mrd.",
            space: true,
            decimal: ',',
            thousands_sep: ".",
        },
        "fr" => CompactNumberStyle::CustomThousands {
            k: "k",
            m: "M",
            b: "Md",
            space: true,
            decimal: ',',
            thousands_sep: " ",
        },
        "es" => CompactNumberStyle::CustomThousands {
            k: "k",
            m: "M",
            b: "B",
            space: true,
            decimal: ',',
            thousands_sep: ".",
        },
        "it" => CompactNumberStyle::CustomThousands {
            k: "mila",
            m: "Mln",
            b: "Mld",
            space: true,
            decimal: ',',
            thousands_sep: ".",
        },
        "nl" => CompactNumberStyle::CustomThousands {
            k: "K",
            m: "mln.",
            b: "mld.",
            space: true,
            decimal: ',',
            thousands_sep: ".",
        },
        "ru" => CompactNumberStyle::CustomThousands {
            k: "тыс.",
            m: "млн",
            b: "млрд",
            space: true,
            decimal: ',',
            thousands_sep: " ",
        },
        "uk" => CompactNumberStyle::CustomThousands {
            k: "тис.",
            m: "млн",
            b: "млрд",
            space: true,
            decimal: ',',
            thousands_sep: " ",
        },
        "pl" => CompactNumberStyle::CustomThousands {
            k: "tys.",
            m: "mln",
            b: "mld",
            space: true,
            decimal: ',',
            thousands_sep: " ",
        },
        "vi" => CompactNumberStyle::CustomThousands {
            k: "N",
            m: "Tr",
            b: "T",
            space: true,
            decimal: ',',
            thousands_sep: ".",
        },
        "tr" => CompactNumberStyle::CustomThousands {
            k: "B",
            m: "Mn",
            b: "Mr",
            space: true,
            decimal: ',',
            thousands_sep: ".",
        },
        "ar" => CompactNumberStyle::CustomThousands {
            k: "ألف",
            m: "مليون",
            b: "مليار",
            space: true,
            decimal: '.',
            thousands_sep: ",",
        },
        "th" => CompactNumberStyle::Thai,
        _ => CompactNumberStyle::StandardDot,
    }
}

fn format_grouped_u64(n: u64, sep: &str) -> String {
    let s = n.to_string();
    if s.len() <= 3 || sep.is_empty() {
        return s;
    }
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    let rem = s.len() % 3;
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (i == rem || (i > rem && (i - rem) % 3 == 0)) {
            out.push_str(sep);
        }
        out.push(ch);
    }
    out
}

fn format_scaled(val: f64, decimal: char, suffix: &str, space: bool) -> String {
    let num = if val >= 10.0 {
        format!("{:.0}", val)
    } else {
        let s = format!("{:.1}", val);
        let trimmed = s.strip_suffix(".0").unwrap_or(&s);
        if decimal == '.' {
            trimmed.to_owned()
        } else {
            trimmed.replace('.', &decimal.to_string())
        }
    };
    if space && !suffix.is_empty() {
        format!("{num} {suffix}")
    } else {
        format!("{num}{suffix}")
    }
}

/// Formats an integer count using the given `CompactNumberStyle`.
pub fn format_compact_count_with_style(n: u64, style: CompactNumberStyle) -> String {
    match style {
        CompactNumberStyle::StandardDot => {
            if n >= 1_000_000_000 {
                format_scaled(n as f64 / 1_000_000_000.0, '.', "B", false)
            } else if n >= 1_000_000 {
                format_scaled(n as f64 / 1_000_000.0, '.', "M", false)
            } else if n >= 1_000 {
                format_scaled(n as f64 / 1_000.0, '.', "K", false)
            } else {
                n.to_string()
            }
        }
        CompactNumberStyle::Indonesian => {
            if n >= 1_000_000_000 {
                format_scaled(n as f64 / 1_000_000_000.0, ',', "M", true)
            } else if n >= 1_000_000 {
                format_scaled(n as f64 / 1_000_000.0, ',', "jt", true)
            } else if n >= 1_000 {
                format_scaled(n as f64 / 1_000.0, ',', "rb", true)
            } else {
                n.to_string()
            }
        }
        CompactNumberStyle::EastAsianMyriad {
            thousand,
            ten_k,
            hundred_m,
        } => {
            if n >= 100_000_000 {
                format_scaled(n as f64 / 100_000_000.0, '.', hundred_m, false)
            } else if n >= 10_000 {
                format_scaled(n as f64 / 10_000.0, '.', ten_k, false)
            } else if n >= 1_000 {
                if let Some(k) = thousand {
                    format_scaled(n as f64 / 1_000.0, '.', k, false)
                } else {
                    format_grouped_u64(n, ",")
                }
            } else {
                n.to_string()
            }
        }
        CompactNumberStyle::CustomThousands {
            k,
            m,
            b,
            space,
            decimal,
            ..
        } => {
            if n >= 1_000_000_000 {
                format_scaled(n as f64 / 1_000_000_000.0, decimal, b, space)
            } else if n >= 1_000_000 {
                format_scaled(n as f64 / 1_000_000.0, decimal, m, space)
            } else if n >= 1_000 {
                format_scaled(n as f64 / 1_000.0, decimal, k, space)
            } else {
                n.to_string()
            }
        }
        CompactNumberStyle::Thai => {
            if n >= 1_000_000 {
                format_scaled(n as f64 / 1_000_000.0, '.', "ล้าน", true)
            } else if n >= 100_000 {
                format_scaled(n as f64 / 100_000.0, '.', "แสน", true)
            } else if n >= 10_000 {
                format_scaled(n as f64 / 10_000.0, '.', "หมื่น", true)
            } else if n >= 1_000 {
                format_scaled(n as f64 / 1_000.0, '.', "พัน", true)
            } else {
                n.to_string()
            }
        }
    }
}

fn is_invisible_format_char(c: char) -> bool {
    matches!(
        c,
        '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'
            | '\u{2066}'..='\u{2069}'
            | '\u{FEFF}'
    )
}

/// Strips invisible Unicode bidi/zero-width marks and normalizes non-breaking spaces
/// that YouTube's `lockupMetadataViewModel` frequently embeds around counts and dates.
fn clean_yt_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for c in raw.chars() {
        if is_invisible_format_char(c) {
            continue;
        }
        if matches!(c, '\u{00A0}' | '\u{202F}' | '\u{2007}') {
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    out.trim().to_owned()
}

/// Parses an English YouTube compact or comma-grouped number token such as
/// `"4K"`, `"12.5K"`, `"1.2M"`, `"1.5B"`, `"34,048"`, `"560"`.
fn parse_en_yt_number(tok: &str) -> Option<(f64, Option<char>, bool)> {
    let cleaned = clean_yt_text(tok);
    let s = cleaned.as_str();
    if s.is_empty() {
        return None;
    }
    let last = s.chars().last()?;
    let (num_part, suffix) = match last {
        'K' | 'k' => (&s[..s.len() - 1], Some('K')),
        'M' | 'm' => (&s[..s.len() - 1], Some('M')),
        'B' | 'b' => (&s[..s.len() - 1], Some('B')),
        _ => (s, None),
    };
    if num_part.is_empty() {
        return None;
    }
    if !num_part
        .chars()
        .all(|c| c.is_ascii_digit() || c == '.' || c == ',')
    {
        return None;
    }
    let has_grouping = num_part.contains(',');
    let clean = num_part.replace(',', "");
    let val: f64 = clean.parse().ok()?;
    if !val.is_finite() || val < 0.0 {
        return None;
    }
    Some((val, suffix, has_grouping))
}

/// Localizes an English YouTube number token (`"4K"`, `"12.5K"`, `"1.2M"`, `"34,048"`)
/// into the given locale's native compact number style.
pub fn localize_yt_number_for_locale(tok: &str, locale_code: &str) -> Option<String> {
    let style = number_style_for_locale(locale_code);
    let (val, suffix, has_grouping) = parse_en_yt_number(tok)?;

    if style == CompactNumberStyle::StandardDot {
        return Some(tok.trim().to_owned());
    }

    match suffix {
        Some(suf) => {
            let mult = match suf {
                'K' => 1_000.0,
                'M' => 1_000_000.0,
                'B' => 1_000_000_000.0,
                _ => 1.0,
            };
            let approx = (val * mult).round() as u64;
            match style {
                CompactNumberStyle::Indonesian => {
                    let (unit, space) = match suf {
                        'K' => ("rb", true),
                        'M' => ("jt", true),
                        'B' => ("M", true),
                        _ => ("", false),
                    };
                    Some(preserve_precision_suffix(tok, suf, ',', unit, space))
                }
                CompactNumberStyle::CustomThousands {
                    k,
                    m,
                    b,
                    space,
                    decimal,
                    ..
                } => {
                    let unit = match suf {
                        'K' => k,
                        'M' => m,
                        'B' => b,
                        _ => "",
                    };
                    Some(preserve_precision_suffix(tok, suf, decimal, unit, space))
                }
                CompactNumberStyle::EastAsianMyriad { .. } | CompactNumberStyle::Thai => {
                    Some(format_compact_count_with_style(approx, style))
                }
                CompactNumberStyle::StandardDot => Some(tok.trim().to_owned()),
            }
        }
        None => {
            if has_grouping {
                let sep = match style {
                    CompactNumberStyle::Indonesian => ".",
                    CompactNumberStyle::CustomThousands { thousands_sep, .. } => thousands_sep,
                    CompactNumberStyle::StandardDot
                    | CompactNumberStyle::EastAsianMyriad { .. }
                    | CompactNumberStyle::Thai => ",",
                };
                Some(format_grouped_u64(val.round() as u64, sep))
            } else {
                Some(tok.trim().to_owned())
            }
        }
    }
}

/// Keeps the exact significant digits YouTube already chose (`12.5K` -> `12,5 rb`, `182K` -> `182 rb`).
fn preserve_precision_suffix(
    raw: &str,
    _suf: char,
    decimal: char,
    unit: &str,
    space: bool,
) -> String {
    let trimmed = clean_yt_text(raw);
    let num_str = &trimmed[..trimmed.len().saturating_sub(1)];
    let localized_num = if decimal == '.' {
        num_str.to_owned()
    } else {
        num_str.replace('.', &decimal.to_string())
    };
    if space && !unit.is_empty() {
        format!("{localized_num} {unit}")
    } else {
        format!("{localized_num}{unit}")
    }
}

/// Localizes a bare count string (`"4K"`, `"1.2M"`, `"560"`, `"12,345"`) using the active UI locale.
pub fn localize_yt_count(raw: &str) -> String {
    let code = i18n::active_code();
    if code.eq_ignore_ascii_case("en") {
        return raw.to_owned();
    }
    let cleaned = clean_yt_text(raw);
    localize_yt_number_for_locale(&cleaned, &code).unwrap_or_else(|| raw.to_owned())
}

fn localize_month_short(mon: &str) -> Option<&'static str> {
    let key = match mon.to_ascii_lowercase().as_str() {
        "jan" | "january" => "yt_meta.month_jan",
        "feb" | "february" => "yt_meta.month_feb",
        "mar" | "march" => "yt_meta.month_mar",
        "apr" | "april" => "yt_meta.month_apr",
        "may" => "yt_meta.month_may",
        "jun" | "june" => "yt_meta.month_jun",
        "jul" | "july" => "yt_meta.month_jul",
        "aug" | "august" => "yt_meta.month_aug",
        "sep" | "sept" | "september" => "yt_meta.month_sep",
        "oct" | "october" => "yt_meta.month_oct",
        "nov" | "november" => "yt_meta.month_nov",
        "dec" | "december" => "yt_meta.month_dec",
        _ => return None,
    };
    Some(i18n::t(key))
}

/// Translates English absolute dates like `"Dec 13, 2026"` -> `"13 Des 2026"`.
fn try_localize_en_date(raw: &str) -> Option<String> {
    let parts: Vec<&str> = raw.split_whitespace().collect();
    if parts.len() != 3 {
        return None;
    }
    let mon = localize_month_short(parts[0])?;
    let day = parts[1].strip_suffix(',').unwrap_or(parts[1]);
    let year = parts[2];
    if !day.chars().all(|c| c.is_ascii_digit())
        || day.is_empty()
        || year.len() != 4
        || !year.chars().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    Some(i18n::tf(
        "yt_meta.date_dmy",
        &[("day", day), ("month", mon), ("year", year)],
    ))
}

/// Translates English relative time strings like `"4 days ago"`, `"1 hour ago"`,
/// as well as compact lockup forms like `"2mo ago"`, `"4d ago"`, `"18h ago"`, `"1y ago"`.
fn try_localize_relative_time(raw: &str) -> Option<String> {
    let s = raw.trim();
    let before_ago = s.strip_suffix(" ago")?.trim();
    let digit_end = before_ago
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(before_ago.len());
    if digit_end == 0 || digit_end >= before_ago.len() {
        return None;
    }
    let n_str = &before_ago[..digit_end];
    let unit = before_ago[digit_end..].trim();
    if unit.is_empty() || unit.contains(char::is_whitespace) {
        return None;
    }
    let is_one = n_str == "1";
    let key = match unit.to_ascii_lowercase().as_str() {
        "s" | "sec" | "secs" | "second" | "seconds" => {
            if is_one { "yt_meta.second_ago" } else { "yt_meta.seconds_ago" }
        }
        "m" | "min" | "mins" | "minute" | "minutes" => {
            if is_one { "yt_meta.minute_ago" } else { "yt_meta.minutes_ago" }
        }
        "h" | "hr" | "hrs" | "hour" | "hours" => {
            if is_one { "yt_meta.hour_ago" } else { "yt_meta.hours_ago" }
        }
        "d" | "day" | "days" => {
            if is_one { "yt_meta.day_ago" } else { "yt_meta.days_ago" }
        }
        "w" | "wk" | "wks" | "week" | "weeks" => {
            if is_one { "yt_meta.week_ago" } else { "yt_meta.weeks_ago" }
        }
        "mo" | "mos" | "month" | "months" => {
            if is_one { "yt_meta.month_ago" } else { "yt_meta.months_ago" }
        }
        "y" | "yr" | "yrs" | "year" | "years" => {
            if is_one { "yt_meta.year_ago" } else { "yt_meta.years_ago" }
        }
        _ => return None,
    };
    Some(i18n::tf(key, &[("n", n_str)]))
}

fn localize_yt_meta_segment(seg: &str, locale_code: &str) -> String {
    let mut s = seg.trim();
    if s.is_empty() {
        return String::new();
    }

    // Handle trailing " (edited)" on comments/posts
    let edited = if let Some(stripped) = s.strip_suffix(" (edited)") {
        s = stripped.trim();
        true
    } else {
        false
    };

    let translated = localize_yt_meta_core(s, locale_code);
    if edited {
        format!("{translated} {}", i18n::t("yt_meta.edited_suffix"))
    } else {
        translated
    }
}

fn localize_yt_meta_core(s: &str, locale_code: &str) -> String {
    let lower = s.to_ascii_lowercase();

    // Fixed short phrases
    if lower == "no views" {
        return i18n::t("yt_meta.no_views").to_owned();
    }
    if lower == "live now" {
        return i18n::t("yt_meta.live_now").to_owned();
    }
    if lower == "upcoming" {
        return i18n::t("yt_meta.upcoming").to_owned();
    }
    if lower == "updated today" {
        return i18n::t("yt_meta.updated_today").to_owned();
    }
    if lower == "updated yesterday" {
        return i18n::t("yt_meta.updated_yesterday").to_owned();
    }

    // "Updated 3 days ago"
    if let Some(rest) = s
        .strip_prefix("Updated ")
        .or_else(|| s.strip_prefix("updated "))
    {
        if let Some(rel) = try_localize_relative_time(rest) {
            return i18n::tf("yt_meta.updated_time", &[("time", &rel)]);
        }
    }

    // "Streamed live on Dec 13, 2026"
    if let Some(rest) = s
        .strip_prefix("Streamed live on ")
        .or_else(|| s.strip_prefix("streamed live on "))
    {
        let date = try_localize_en_date(rest).unwrap_or_else(|| rest.to_owned());
        return i18n::tf("yt_meta.streamed_live_on", &[("date", &date)]);
    }

    // "Streamed 2 hours ago" / "Streamed live 2 hours ago"
    if let Some(rest) = s
        .strip_prefix("Streamed live ")
        .or_else(|| s.strip_prefix("Streamed "))
        .or_else(|| s.strip_prefix("streamed "))
    {
        if let Some(rel) = try_localize_relative_time(rest) {
            return i18n::tf("yt_meta.streamed_time", &[("time", &rel)]);
        }
        if let Some(date) = try_localize_en_date(rest) {
            return i18n::tf("yt_meta.streamed_live_on", &[("date", &date)]);
        }
    }

    // "Premiered 5 hours ago" / "Premiered Dec 13, 2026"
    if let Some(rest) = s
        .strip_prefix("Premiered ")
        .or_else(|| s.strip_prefix("premiered "))
    {
        if let Some(rel) = try_localize_relative_time(rest) {
            return i18n::tf("yt_meta.premiered_time", &[("time", &rel)]);
        }
        if let Some(date) = try_localize_en_date(rest) {
            return i18n::tf("yt_meta.premiered_date", &[("date", &date)]);
        }
    }

    // Direct relative time: "4 days ago", "18 hours ago"
    if let Some(rel) = try_localize_relative_time(s) {
        return rel;
    }

    // Direct absolute date: "Dec 13, 2026"
    if let Some(date) = try_localize_en_date(s) {
        return date;
    }

    // "<count> views" / "<count> view"
    if let Some(num_raw) = s
        .strip_suffix(" views")
        .or_else(|| s.strip_suffix(" view"))
        .or_else(|| s.strip_suffix(" Views"))
    {
        if let Some(count) = localize_yt_number_for_locale(num_raw, locale_code) {
            let key = if num_raw.trim() == "1" {
                "yt_meta.view_one"
            } else {
                "yt_meta.views_count"
            };
            return i18n::tf(key, &[("count", &count)]);
        }
    }

    // "<count> watching" / "<count> watching now"
    if let Some(num_raw) = s
        .strip_suffix(" watching now")
        .or_else(|| s.strip_suffix(" watching"))
    {
        if let Some(count) = localize_yt_number_for_locale(num_raw, locale_code) {
            return i18n::tf("yt_meta.watching_count", &[("count", &count)]);
        }
    }

    // "<count> waiting"
    if let Some(num_raw) = s.strip_suffix(" waiting") {
        if let Some(count) = localize_yt_number_for_locale(num_raw, locale_code) {
            return i18n::tf("yt_meta.waiting_count", &[("count", &count)]);
        }
    }

    // "<count> subscribers" / "<count> subscriber"
    if let Some(num_raw) = s
        .strip_suffix(" subscribers")
        .or_else(|| s.strip_suffix(" subscriber"))
    {
        if let Some(count) = localize_yt_number_for_locale(num_raw, locale_code) {
            let key = if num_raw.trim() == "1" {
                "yt_meta.subscriber_one"
            } else {
                "yt_meta.subscribers_count"
            };
            return i18n::tf(key, &[("count", &count)]);
        }
    }

    // "<count> videos" / "<count> video"
    if let Some(num_raw) = s
        .strip_suffix(" videos")
        .or_else(|| s.strip_suffix(" video"))
    {
        if let Some(count) = localize_yt_number_for_locale(num_raw, locale_code) {
            let key = if num_raw.trim() == "1" {
                "yt_meta.video_one"
            } else {
                "yt_meta.videos_count"
            };
            return i18n::tf(key, &[("count", &count)]);
        }
    }

    // Bare number / compact number ("4K", "12.5K", "1.2M", "34,048")
    if let Some(count) = localize_yt_number_for_locale(s, locale_code) {
        return count;
    }

    s.to_owned()
}

/// Localizes any YouTube metadata string (views, published time, subscribers, dates,
/// compound ` · ` / ` • `-separated metadata, or compact counts) according to the active UI locale.
pub fn localize_yt_meta(raw: &str) -> String {
    let cleaned = clean_yt_text(raw);
    if cleaned.is_empty() {
        return String::new();
    }
    let code = i18n::active_code();
    if code.eq_ignore_ascii_case("en") {
        return cleaned;
    }
    if cleaned.contains(" · ") || cleaned.contains(" • ") {
        cleaned
            .split(['·', '•'])
            .map(|seg| localize_yt_meta_segment(seg, &code))
            .filter(|seg| !seg.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    } else {
        localize_yt_meta_segment(&cleaned, &code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locations_list_contains_major_regions_and_unique_codes() {
        assert!(YOUTUBE_LOCATIONS.len() >= 100);
        assert_eq!(location_by_code("id").unwrap().name, "Indonesia");
        assert_eq!(location_by_code("US").unwrap().name, "United States");
        assert_eq!(location_by_code("JP").unwrap().native_name, "日本");
        assert_eq!(normalize_location_code("id"), "ID");
        assert_eq!(normalize_location_code("auto"), "auto");
        assert_eq!(normalize_location_code("XX_INVALID"), "auto");

        let mut seen = std::collections::HashSet::new();
        for loc in YOUTUBE_LOCATIONS {
            assert!(seen.insert(loc.code), "duplicate GL code {}", loc.code);
        }
    }

    #[test]
    fn formats_compact_numbers_across_international_locales() {
        assert_eq!(localize_yt_number_for_locale("4K", "en").as_deref(), Some("4K"));
        assert_eq!(localize_yt_number_for_locale("4K", "id").as_deref(), Some("4 rb"));
        assert_eq!(localize_yt_number_for_locale("12.5K", "id").as_deref(), Some("12,5 rb"));
        assert_eq!(localize_yt_number_for_locale("1.2M", "id").as_deref(), Some("1,2 jt"));
        assert_eq!(localize_yt_number_for_locale("1.5B", "id").as_deref(), Some("1,5 M"));
        assert_eq!(localize_yt_number_for_locale("34,048", "id").as_deref(), Some("34.048"));

        // Japanese & Korean myriad (10,000) grouping
        assert_eq!(localize_yt_number_for_locale("4K", "ja").as_deref(), Some("4,000"));
        assert_eq!(localize_yt_number_for_locale("12K", "ja").as_deref(), Some("1.2万"));
        assert_eq!(localize_yt_number_for_locale("1.5B", "ja").as_deref(), Some("15億"));
        assert_eq!(localize_yt_number_for_locale("4K", "ko").as_deref(), Some("4천"));
        assert_eq!(localize_yt_number_for_locale("12K", "ko").as_deref(), Some("1.2만"));

        // Portuguese, German, French, Russian, Vietnamese, Turkish
        assert_eq!(localize_yt_number_for_locale("4K", "pt").as_deref(), Some("4 mil"));
        assert_eq!(localize_yt_number_for_locale("1.2M", "pt").as_deref(), Some("1,2 mi"));
        assert_eq!(localize_yt_number_for_locale("4K", "de").as_deref(), Some("4 Tsd."));
        assert_eq!(localize_yt_number_for_locale("1.2M", "fr").as_deref(), Some("1,2 M"));
        assert_eq!(localize_yt_number_for_locale("4K", "ru").as_deref(), Some("4 тыс."));
        assert_eq!(localize_yt_number_for_locale("4K", "vi").as_deref(), Some("4 N"));
        assert_eq!(localize_yt_number_for_locale("1.2M", "vi").as_deref(), Some("1,2 Tr"));
        assert_eq!(localize_yt_number_for_locale("4K", "tr").as_deref(), Some("4 B"));
    }

    #[test]
    fn localizes_indonesian_youtube_metadata_strings() {
        let _guard = crate::i18n::TEST_LOCALE_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        i18n::set_locale("id");
        assert_eq!(localize_yt_meta("4 days ago"), "4 hari yang lalu");
        assert_eq!(localize_yt_meta("2mo ago"), "2 bulan yang lalu");
        assert_eq!(localize_yt_meta("4d ago"), "4 hari yang lalu");
        assert_eq!(localize_yt_meta("18h ago"), "18 jam yang lalu");
        assert_eq!(localize_yt_meta("1y ago"), "1 tahun yang lalu");
        assert_eq!(localize_yt_meta("\u{200E}1.3M\u{200E}"), "1,3 jt");
        assert_eq!(localize_yt_meta("1.3M\u{00A0}views"), "1,3 jt x ditonton");
        assert_eq!(localize_yt_meta("1.3M • 2mo ago"), "1,3 jt · 2 bulan yang lalu");
        assert_eq!(localize_yt_meta("634K"), "634 rb");
        assert_eq!(localize_yt_meta("18 hours ago (edited)"), "18 jam yang lalu (diedit)");
        assert_eq!(localize_yt_meta("Streamed 2 hours ago"), "Distreaming 2 jam yang lalu");
        assert_eq!(localize_yt_meta("4K views"), "4 rb x ditonton");
        assert_eq!(localize_yt_meta("34,048 views"), "34.048 x ditonton");
        assert_eq!(localize_yt_meta("182K subscribers"), "182 rb subscriber");
        assert_eq!(localize_yt_meta("Dec 13, 2026"), "13 Des 2026");
        assert_eq!(
            localize_yt_meta("Live now · 1.5K watching"),
            "Live sekarang · 1,5 rb menonton"
        );
        assert_eq!(localize_yt_count("4K"), "4 rb");
        i18n::set_locale("en");
        assert_eq!(localize_yt_meta("4 days ago"), "4 days ago");
        assert_eq!(localize_yt_count("4K"), "4K");
    }
}
