use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

use serde::Deserialize;
use serde_json::Value;

include!(concat!(env!("OUT_DIR"), "/locales_gen.rs"));

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocaleInfo {
    pub code: String,
    pub name: String,
    pub native_name: String,
    pub translators: Vec<String>,
    pub coverage_pct: u8,
    pub is_custom: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct RawMeta {
    #[serde(default)]
    code: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    native_name: String,
    #[serde(default)]
    translators: Vec<String>,
}

struct LoadedLocale {
    info: LocaleInfo,
    merged_entries: Arc<HashMap<String, &'static str>>,
}

struct I18nState {
    locales: Vec<LoadedLocale>,
    en_entries: Arc<HashMap<String, &'static str>>,
    active_idx: usize,
    requested_code: String,
    generation: u64,
    custom_dir: Option<PathBuf>,
}

static STATE: OnceLock<RwLock<I18nState>> = OnceLock::new();
static INTERNER: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();

thread_local! {
    static TL_CACHE: RefCell<(u64, Option<Arc<HashMap<String, &'static str>>>)> = const { RefCell::new((0, None)) };
}

fn intern(s: String) -> &'static str {
    let lock = INTERNER.get_or_init(|| Mutex::new(HashSet::new()));
    let mut set = lock.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(&existing) = set.get(s.as_str()) {
        return existing;
    }
    let leaked: &'static str = Box::leak(s.into_boxed_str());
    set.insert(leaked);
    leaked
}

fn flatten_json(prefix: &str, val: &Value, out: &mut HashMap<String, &'static str>) {
    let Some(obj) = val.as_object() else {
        return;
    };
    for (k, v) in obj {
        if prefix.is_empty() && k == "_meta" {
            continue;
        }
        let full = if prefix.is_empty() {
            k.clone()
        } else {
            format!("{prefix}.{k}")
        };
        match v {
            Value::String(s) => {
                if !s.is_empty() {
                    out.insert(full, intern(s.clone()));
                }
            }
            Value::Object(_) => flatten_json(&full, v, out),
            _ => {}
        }
    }
}

fn parse_locale_json(
    fallback_code: &str,
    json_str: &str,
    is_custom: bool,
) -> Option<(RawMeta, HashMap<String, &'static str>)> {
    let val: Value = serde_json::from_str(json_str).ok()?;
    let obj = val.as_object()?;
    let mut meta: RawMeta = obj
        .get("_meta")
        .and_then(|m| serde_json::from_value(m.clone()).ok())
        .unwrap_or_default();
    if meta.code.trim().is_empty() {
        meta.code = fallback_code.to_owned();
    } else {
        meta.code = meta.code.trim().to_owned();
    }
    if meta.name.trim().is_empty() {
        meta.name = meta.code.clone();
    }
    if meta.native_name.trim().is_empty() {
        meta.native_name = meta.name.clone();
    }
    let _ = is_custom;
    let mut entries = HashMap::new();
    flatten_json("", &val, &mut entries);
    Some((meta, entries))
}

fn build_state(requested_code: &str, custom_dir: Option<PathBuf>, generation: u64) -> I18nState {
    let mut raw_map: HashMap<String, (RawMeta, HashMap<String, &'static str>, bool)> =
        HashMap::new();

    for &(file_code, content) in EMBEDDED_LOCALES {
        if let Some((meta, entries)) = parse_locale_json(file_code, content, false) {
            raw_map.insert(meta.code.to_ascii_lowercase(), (meta, entries, false));
        } else {
            log::warn!("i18n: failed to parse embedded locale {file_code}.json");
        }
    }

    if let Some(dir) = custom_dir.as_deref() {
        if let Ok(rd) = std::fs::read_dir(dir) {
            for entry in rd.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("json") {
                    continue;
                }
                let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                match std::fs::read_to_string(&path) {
                    Ok(txt) => {
                        if let Some((meta, entries)) = parse_locale_json(stem, &txt, true) {
                            log::info!("i18n: loaded custom locale '{}' from {}", meta.code, path.display());
                            raw_map.insert(meta.code.to_ascii_lowercase(), (meta, entries, true));
                        } else {
                            log::warn!("i18n: invalid custom locale JSON at {}", path.display());
                        }
                    }
                    Err(err) => {
                        log::warn!("i18n: failed reading {}: {err}", path.display());
                    }
                }
            }
        }
    }

    let en_raw = raw_map
        .get("en")
        .map(|(_, e, _)| e.clone())
        .unwrap_or_default();
    let total_en = en_raw.len().max(1);
    let en_entries = Arc::new(en_raw.clone());

    let mut locales: Vec<LoadedLocale> = Vec::with_capacity(raw_map.len());
    for (_key, (meta, entries, is_custom)) in raw_map {
        let matched = if meta.code.eq_ignore_ascii_case("en") {
            entries.len()
        } else {
            en_raw.keys().filter(|k| entries.contains_key(*k)).count()
        };
        let coverage_pct = ((matched * 100) / total_en).min(100) as u8;
        let mut merged = en_raw.clone();
        for (k, v) in &entries {
            merged.insert(k.clone(), *v);
        }
        locales.push(LoadedLocale {
            info: LocaleInfo {
                code: meta.code,
                name: meta.name,
                native_name: meta.native_name,
                translators: meta.translators,
                coverage_pct,
                is_custom,
            },
            merged_entries: Arc::new(merged),
        });
    }

    locales.sort_by(|a, b| {
        let a_en = a.info.code.eq_ignore_ascii_case("en");
        let b_en = b.info.code.eq_ignore_ascii_case("en");
        match (a_en, b_en) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => a.info.code.to_ascii_lowercase().cmp(&b.info.code.to_ascii_lowercase()),
        }
    });

    let normalized_req = normalize_requested_code(requested_code);
    let active_idx = resolve_locale_index(&locales, &normalized_req);

    I18nState {
        locales,
        en_entries,
        active_idx,
        requested_code: normalized_req,
        generation,
        custom_dir,
    }
}

fn normalize_requested_code(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("auto") {
        "auto".to_owned()
    } else {
        trimmed.replace('_', "-")
    }
}

fn find_locale_index(locales: &[LoadedLocale], tag: &str) -> Option<usize> {
    let norm = tag.trim().replace('_', "-").to_ascii_lowercase();
    if norm.is_empty() {
        return None;
    }
    if let Some(pos) = locales
        .iter()
        .position(|l| l.info.code.to_ascii_lowercase() == norm)
    {
        return Some(pos);
    }
    let base = norm.split('-').next().unwrap_or(&norm);
    locales
        .iter()
        .position(|l| l.info.code.to_ascii_lowercase() == base)
        .or_else(|| {
            locales.iter().position(|l| {
                l.info
                    .code
                    .split('-')
                    .next()
                    .unwrap_or("")
                    .eq_ignore_ascii_case(base)
            })
        })
}

fn resolve_locale_index(locales: &[LoadedLocale], requested_code: &str) -> usize {
    if requested_code.eq_ignore_ascii_case("auto") {
        if let Some(os_tag) = detect_os_locale() {
            if let Some(idx) = find_locale_index(locales, &os_tag) {
                return idx;
            }
        }
    } else if let Some(idx) = find_locale_index(locales, requested_code) {
        return idx;
    }
    find_locale_index(locales, "en").unwrap_or(0)
}

#[cfg(windows)]
fn detect_os_locale() -> Option<String> {
    // Prefer Windows Display Language (UI culture), NOT GetUserDefaultLocaleName (which returns
    // regional formatting such as date/number locale and can differ from the OS UI language).
    const MUI_LANGUAGE_NAME: u32 = 0x8;
    unsafe extern "system" {
        fn GetUserPreferredUILanguages(
            dw_flags: u32,
            pul_num_languages: *mut u32,
            pwsz_languages_buffer: *mut u16,
            pcch_languages_buffer: *mut u32,
        ) -> i32;
        fn GetUserDefaultUILanguage() -> u16;
        fn LCIDToLocaleName(
            locale: u32,
            lp_name: *mut u16,
            cch_name: i32,
            dw_flags: u32,
        ) -> i32;
    }

    let mut num_langs: u32 = 0;
    let mut buf_len: u32 = 0;
    let ok = unsafe {
        GetUserPreferredUILanguages(
            MUI_LANGUAGE_NAME,
            &mut num_langs,
            std::ptr::null_mut(),
            &mut buf_len,
        )
    };
    if ok != 0 && buf_len > 1 {
        let mut buf = vec![0u16; buf_len as usize];
        let ok2 = unsafe {
            GetUserPreferredUILanguages(
                MUI_LANGUAGE_NAME,
                &mut num_langs,
                buf.as_mut_ptr(),
                &mut buf_len,
            )
        };
        if ok2 != 0 {
            if let Some(first) = buf.split(|&c| c == 0).next() {
                if !first.is_empty() {
                    let s = String::from_utf16_lossy(first);
                    let trimmed = s.trim();
                    if !trimmed.is_empty() {
                        return Some(trimmed.to_owned());
                    }
                }
            }
        }
    }

    let lang_id = unsafe { GetUserDefaultUILanguage() };
    if lang_id != 0 {
        let mut buf = [0u16; 85];
        let len = unsafe { LCIDToLocaleName(lang_id as u32, buf.as_mut_ptr(), buf.len() as i32, 0) };
        if len > 1 {
            let s = String::from_utf16_lossy(&buf[..(len as usize - 1)]);
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_owned());
            }
        }
    }

    detect_env_locale()
}

#[cfg(not(windows))]
fn detect_os_locale() -> Option<String> {
    detect_env_locale()
}

fn detect_env_locale() -> Option<String> {
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = std::env::var(var) {
            let clean = val
                .split('.')
                .next()
                .unwrap_or("")
                .split('@')
                .next()
                .unwrap_or("")
                .trim();
            if !clean.is_empty()
                && !clean.eq_ignore_ascii_case("C")
                && !clean.eq_ignore_ascii_case("POSIX")
            {
                return Some(clean.replace('_', "-"));
            }
        }
    }
    None
}

fn state_lock() -> &'static RwLock<I18nState> {
    STATE.get_or_init(|| RwLock::new(build_state("en", None, 1)))
}

/// Initializes the localization registry with the persisted language preference
/// (`"auto"` or a locale code such as `"en"` / `"id"`) and app `data_dir`.
pub fn init(saved_code: &str, data_dir: &Path) {
    let custom_dir = data_dir.join("locales");
    let lock = state_lock();
    let mut guard = lock.write().unwrap_or_else(|e| e.into_inner());
    let next_gen = guard.generation.saturating_add(1);
    *guard = build_state(saved_code, Some(custom_dir), next_gen);
}

/// Switches the active language live (`"auto"` or locale code).
pub fn set_locale(code: &str) {
    let lock = state_lock();
    let mut guard = lock.write().unwrap_or_else(|e| e.into_inner());
    let norm = normalize_requested_code(code);
    guard.requested_code = norm.clone();
    guard.active_idx = resolve_locale_index(&guard.locales, &norm);
    guard.generation = guard.generation.saturating_add(1);
}

/// Reloads embedded + custom `<data_dir>/locales/*.json` files live.
pub fn reload() -> usize {
    let lock = state_lock();
    let mut guard = lock.write().unwrap_or_else(|e| e.into_inner());
    let req = guard.requested_code.clone();
    let dir = guard.custom_dir.clone();
    let next_gen = guard.generation.saturating_add(1);
    *guard = build_state(&req, dir, next_gen);
    guard.locales.len()
}

pub fn custom_locales_dir() -> Option<PathBuf> {
    let guard = state_lock().read().unwrap_or_else(|e| e.into_inner());
    guard.custom_dir.clone()
}

pub fn active_code() -> String {
    let guard = state_lock().read().unwrap_or_else(|e| e.into_inner());
    guard
        .locales
        .get(guard.active_idx)
        .map(|l| l.info.code.clone())
        .unwrap_or_else(|| "en".to_owned())
}

pub fn active_locale_info() -> LocaleInfo {
    let guard = state_lock().read().unwrap_or_else(|e| e.into_inner());
    guard
        .locales
        .get(guard.active_idx)
        .map(|l| l.info.clone())
        .unwrap_or_else(|| LocaleInfo {
            code: "en".to_owned(),
            name: "English".to_owned(),
            native_name: "English".to_owned(),
            translators: vec!["yt-rust".to_owned()],
            coverage_pct: 100,
            is_custom: false,
        })
}

pub fn system_resolved_locale_name() -> String {
    let guard = state_lock().read().unwrap_or_else(|e| e.into_inner());
    let idx = resolve_locale_index(&guard.locales, "auto");
    guard
        .locales
        .get(idx)
        .map(|l| l.info.native_name.clone())
        .unwrap_or_else(|| "English".to_owned())
}

pub fn available_locales() -> Vec<LocaleInfo> {
    let guard = state_lock().read().unwrap_or_else(|e| e.into_inner());
    guard.locales.iter().map(|l| l.info.clone()).collect()
}

/// Looks up a localized string for `key` with zero per-frame allocations on cache hit.
/// Falls back to English, then to `key` itself if missing.
#[inline]
pub fn t(key: &'static str) -> &'static str {
    let lock = state_lock();
    TL_CACHE.with(|cell| {
        let mut cache = cell.borrow_mut();
        let guard = lock.read().unwrap_or_else(|e| e.into_inner());
        let gen_now = guard.generation;
        if cache.0 != gen_now || cache.1.is_none() {
            let map = guard
                .locales
                .get(guard.active_idx)
                .map(|l| Arc::clone(&l.merged_entries))
                .unwrap_or_else(|| Arc::clone(&guard.en_entries));
            cache.0 = gen_now;
            cache.1 = Some(map);
        }
        if let Some(map) = &cache.1 {
            if let Some(&val) = map.get(key) {
                return val;
            }
        }
        guard.en_entries.get(key).copied().unwrap_or(key)
    })
}

/// Looks up a localized string and substitutes `{name}` placeholders cleanly in a single pass.
pub fn tf(key: &'static str, args: &[(&str, &str)]) -> String {
    let template = t(key);
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let after_open = &rest[start + 1..];
        if let Some(end) = after_open.find('}') {
            let name = &after_open[..end];
            if let Some((_, val)) = args.iter().find(|(k, _)| *k == name) {
                out.push_str(val);
                rest = &after_open[end + 1..];
                continue;
            }
        }
        out.push('{');
        rest = after_open;
    }
    out.push_str(rest);
    out
}

/// Returns the canonical English text for `key` (used by Settings search so English
/// keywords remain searchable alongside the active UI language).
pub fn en_fallback(key: &'static str) -> &'static str {
    let guard = state_lock().read().unwrap_or_else(|e| e.into_inner());
    guard.en_entries.get(key).copied().unwrap_or(key)
}

pub fn locale_display_label(info: &LocaleInfo) -> String {
    let mut label = info.native_name.clone();
    if info.coverage_pct < 100 {
        label.push_str(&format!(" ({}%)", info.coverage_pct));
    }
    if info.is_custom {
        label.push_str(&format!(" [{}]", t("settings.general.language_custom_badge")));
    }
    label
}

/// Returns comma-separated community translator names, excluding the built-in `"yt-rust"` tag.
pub fn community_translators_label(info: &LocaleInfo) -> Option<String> {
    let names: Vec<&str> = info
        .translators
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("yt-rust"))
        .collect();
    if names.is_empty() {
        None
    } else {
        Some(names.join(", "))
    }
}

#[cfg(test)]
pub static TEST_LOCALE_LOCK: Mutex<()> = Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn extract_placeholders(s: &str) -> BTreeSet<String> {
        let mut set = BTreeSet::new();
        let bytes = s.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'{' {
                if let Some(rel_end) = s[i + 1..].find('}') {
                    let inner = &s[i + 1..i + 1 + rel_end];
                    if !inner.is_empty()
                        && inner
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
                    {
                        set.insert(inner.to_owned());
                        i += 1 + rel_end + 1;
                        continue;
                    }
                }
            }
            i += 1;
        }
        set
    }

    fn collect_raw_strings(val: &Value, prefix: &str, out: &mut HashMap<String, String>) {
        let Some(obj) = val.as_object() else {
            return;
        };
        for (k, v) in obj {
            if prefix.is_empty() && k == "_meta" {
                continue;
            }
            let full = if prefix.is_empty() {
                k.clone()
            } else {
                format!("{prefix}.{k}")
            };
            match v {
                Value::String(s) => {
                    out.insert(full, s.clone());
                }
                Value::Object(_) => collect_raw_strings(v, &full, out),
                other => panic!("unexpected JSON type at key '{full}': {other}"),
            }
        }
    }

    #[test]
    fn embedded_locales_have_valid_meta_placeholders_and_no_orphans() {
        assert!(
            EMBEDDED_LOCALES.iter().any(|(c, _)| *c == "en"),
            "assets/locales/en.json must exist"
        );

        let en_raw = EMBEDDED_LOCALES
            .iter()
            .find(|(c, _)| *c == "en")
            .unwrap()
            .1;
        let en_val: Value = serde_json::from_str(en_raw).expect("en.json must parse");
        let mut en_strings = HashMap::new();
        collect_raw_strings(&en_val, "", &mut en_strings);
        assert!(!en_strings.is_empty());

        for &(file_code, content) in EMBEDDED_LOCALES {
            let val: Value = serde_json::from_str(content)
                .unwrap_or_else(|e| panic!("{file_code}.json failed to parse: {e}"));
            let meta_val = val
                .get("_meta")
                .unwrap_or_else(|| panic!("{file_code}.json missing _meta"));
            let meta: RawMeta = serde_json::from_value(meta_val.clone())
                .unwrap_or_else(|e| panic!("{file_code}.json invalid _meta: {e}"));
            assert_eq!(
                meta.code, file_code,
                "{file_code}.json _meta.code must match filename"
            );
            assert!(
                !meta.name.trim().is_empty() && !meta.native_name.trim().is_empty(),
                "{file_code}.json _meta.name and _meta.native_name must be non-empty"
            );

            let mut strings = HashMap::new();
            collect_raw_strings(&val, "", &mut strings);

            for (key, txt) in &strings {
                let en_txt = en_strings.get(key).unwrap_or_else(|| {
                    panic!("{file_code}.json has orphan key '{key}' not present in en.json")
                });
                assert!(
                    !txt.trim().is_empty(),
                    "{file_code}.json has empty value at '{key}'"
                );
                let en_ph = extract_placeholders(en_txt);
                let loc_ph = extract_placeholders(txt);
                assert_eq!(
                    en_ph, loc_ph,
                    "{file_code}.json placeholder mismatch at '{key}': expected {en_ph:?}, got {loc_ph:?}"
                );
            }

            // Core maintained locales (en & id) must stay at 100% parity.
            if file_code == "id" {
                let missing: Vec<&String> = en_strings
                    .keys()
                    .filter(|k| !strings.contains_key(*k))
                    .collect();
                assert!(
                    missing.is_empty(),
                    "id.json is missing keys from en.json: {missing:?}"
                );
            }
        }
    }

    #[test]
    fn source_i18n_keys_exist_in_en_json() {
        let en_raw = EMBEDDED_LOCALES
            .iter()
            .find(|(c, _)| *c == "en")
            .unwrap()
            .1;
        let (_, en_entries) = parse_locale_json("en", en_raw, false).unwrap();

        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let src_dir = manifest_dir.join("src");
        let desktop_src_dir = manifest_dir.join("../../src");
        let mut rs_files = Vec::new();
        fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
            if let Ok(rd) = std::fs::read_dir(dir) {
                for entry in rd.flatten() {
                    let p = entry.path();
                    if p.is_dir() {
                        walk(&p, out);
                    } else if p.extension().and_then(|e| e.to_str()) == Some("rs")
                        && !p.ends_with("i18n.rs")
                    {
                        out.push(p);
                    }
                }
            }
        }
        walk(&src_dir, &mut rs_files);
        if desktop_src_dir.is_dir() {
            walk(&desktop_src_dir, &mut rs_files);
        }

        for path in rs_files {
            let content = std::fs::read_to_string(&path).unwrap();
            for marker in ["i18n::t(\"", "i18n::tf(\"", "i18n::en_fallback(\""] {
                let mut search_from = 0;
                while let Some(pos) = content[search_from..].find(marker) {
                    let key_start = search_from + pos + marker.len();
                    if let Some(rel_end) = content[key_start..].find('"') {
                        let key = &content[key_start..key_start + rel_end];
                        assert!(
                            en_entries.contains_key(key),
                            "{} references missing i18n key '{key}'",
                            path.display()
                        );
                        search_from = key_start + rel_end + 1;
                    } else {
                        break;
                    }
                }
            }
        }
    }

    #[test]
    fn live_switch_and_partial_custom_locale_fallback() {
        let _guard = TEST_LOCALE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let tmp = std::env::temp_dir().join(format!("yt_rust_i18n_test_{}", std::process::id()));
        let locales_dir = tmp.join("locales");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&locales_dir).unwrap();

        std::fs::write(
            locales_dir.join("fr.json"),
            r#"{
  "_meta": { "code": "fr", "name": "French", "native_name": "Français", "translators": ["Tester"] },
  "common": { "save": "Enregistrer" }
}"#,
        )
        .unwrap();

        init("id", &tmp);
        assert_eq!(active_code(), "id");
        assert_eq!(t("common.save"), "Simpan");

        set_locale("fr");
        assert_eq!(active_code(), "fr");
        assert_eq!(t("common.save"), "Enregistrer");
        // Untranslated key falls back to English
        assert_eq!(t("common.cancel"), "Cancel");
        assert_eq!(
            tf("nav.now_playing_tabs", &[("count", "3")]),
            "Now Playing (3)"
        );

        let list = available_locales();
        let fr = list.iter().find(|l| l.code == "fr").unwrap();
        assert!(fr.is_custom);
        assert!(fr.coverage_pct < 100);

        set_locale("en");
        assert_eq!(t("common.save"), "Save");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn tf_does_not_reexpand_inserted_placeholders() {
        let _guard = TEST_LOCALE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let tmp = std::env::temp_dir().join(format!("yt_rust_i18n_tf_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        init("en", &tmp);
        assert_eq!(
            tf(
                "common.creator_pair",
                &[("first", "{second} Studio"), ("second", "Beta")],
            ),
            "{second} Studio and Beta"
        );
    }

    #[test]
    fn community_translators_label_filters_builtin_tag() {
        let mk = |translators: &[&str]| LocaleInfo {
            code: "ru".into(),
            name: "Russian".into(),
            native_name: "Русский".into(),
            translators: translators.iter().map(|s| (*s).to_owned()).collect(),
            coverage_pct: 98,
            is_custom: false,
        };
        assert_eq!(community_translators_label(&mk(&[])), None);
        assert_eq!(community_translators_label(&mk(&["yt-rust", "  "])), None);
        assert_eq!(
            community_translators_label(&mk(&["xThinkFreshx"])),
            Some("xThinkFreshx".into())
        );
        assert_eq!(
            community_translators_label(&mk(&["yt-rust", "Alice", "Bob"])),
            Some("Alice, Bob".into())
        );
    }
}
