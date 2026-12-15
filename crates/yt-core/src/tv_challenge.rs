use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::Duration;

use serde_json::Value;
use url::Url;

pub const BUNDLED_EJS_LIB: &str = include_str!("../../../assets/ejs/yt.solver.lib.min.js");
pub const BUNDLED_EJS_CORE: &str = include_str!("../../../assets/ejs/yt.solver.core.min.js");

pub struct ParsedStreamEntry {
    pub bucket: &'static str,
    pub idx: usize,
    pub raw_url: String,
    pub n_val: Option<String>,
    pub sig_val: Option<String>,
    pub sp: String,
}

pub struct StreamingChallenges {
    pub entries: Vec<ParsedStreamEntry>,
    pub ns: Vec<String>,
    pub sigs: Vec<String>,
    pub hls_raw: Option<String>,
    pub hls_n: Option<String>,
}

pub fn player_id(iframe: &str) -> Option<String> {
    iframe.match_indices("player").find_map(|(i, _)| {
        let rest = iframe[i + 6..].trim_start_matches(['\\', '/']);
        let id = rest.get(..8)?;
        (id.bytes().all(|b| b.is_ascii_hexdigit()) && rest[8..].starts_with(['\\', '/']))
            .then(|| id.to_owned())
    })
}

pub fn signature_timestamp(base: &str) -> Option<u32> {
    ["signatureTimestamp", "sts"].iter().find_map(|key| {
        base.match_indices(key).find_map(|(i, _)| {
            let rest = base[i + key.len()..].trim_start().strip_prefix(':')?.trim_start();
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            (5..=9)
                .contains(&digits.len())
                .then(|| digits.parse().ok())
                .flatten()
        })
    })
}

pub fn extract_manifest_n(manifest_url: &str) -> Option<String> {
    let u = Url::parse(manifest_url).ok()?;
    let path = u.path();
    let idx = path.find("/n/")?;
    let rest = &path[idx + 3..];
    let end = rest.find('/')?;
    let val = &rest[..end];
    (!val.is_empty()).then(|| val.to_owned())
}

pub fn replace_manifest_n(manifest_url: &str, raw_n: &str, solved_n: &str) -> Option<String> {
    let mut u = Url::parse(manifest_url).ok()?;
    let needle = format!("/n/{raw_n}/");
    let repl = format!("/n/{solved_n}/");
    let path = u.path().to_owned();
    if !path.contains(&needle) {
        return None;
    }
    u.set_path(&path.replacen(&needle, &repl, 1));
    Some(u.into())
}

pub async fn fetch_tv_player_js(
    http: &reqwest::Client,
    data_dir: &Path,
) -> anyhow::Result<(String, u32, String)> {
    fetch_tv_player_js_with_cached(http, data_dir, None).await
}

pub async fn fetch_tv_player_js_with_cached(
    http: &reqwest::Client,
    data_dir: &Path,
    cached_player_id: Option<&str>,
) -> anyhow::Result<(String, u32, String)> {
    let iframe = http
        .get("https://www.youtube.com/iframe_api")
        .timeout(Duration::from_secs(8))
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    let id = player_id(&iframe).ok_or_else(|| anyhow::anyhow!("no player version in iframe_api"))?;

    let cache_dir = data_dir.join("ejs");
    let raw_cache = cache_dir.join(format!("raw_{id}_tcl.js"));
    let sts_cache = cache_dir.join(format!("raw_{id}_tcl.sts"));
    if let Some(sts) = std::fs::read_to_string(&sts_cache)
        .ok()
        .and_then(|s| s.trim().parse::<u32>().ok())
    {
        if cached_player_id == Some(id.as_str()) {
            return Ok((id, sts, String::new()));
        }
        if let Ok(base) = std::fs::read_to_string(&raw_cache) {
            if !base.is_empty() {
                return Ok((id, sts, base));
            }
        }
    }

    let tcl_url = format!(
        "https://www.youtube.com/s/player/{id}/player_es6_tcl.vflset/en_US/base.js"
    );
    let ias_url = format!(
        "https://www.youtube.com/s/player/{id}/player_ias.vflset/en_US/base.js"
    );
    let base = match http
        .get(&tcl_url)
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .and_then(|r| r.error_for_status())
    {
        Ok(resp) => resp.text().await?,
        Err(_) => http
            .get(&ias_url)
            .timeout(Duration::from_secs(15))
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?,
    };
    let sts = signature_timestamp(&base)
        .ok_or_else(|| anyhow::anyhow!("no signatureTimestamp in player {id}"))?;
    let _ = std::fs::create_dir_all(&cache_dir);
    if let Ok(entries) = std::fs::read_dir(&cache_dir) {
        let keep_js = format!("raw_{id}_tcl.js");
        let keep_sts = format!("raw_{id}_tcl.sts");
        for entry in entries.flatten() {
            if let Some(name) = entry.file_name().to_str() {
                if name.starts_with("raw_") && name != keep_js && name != keep_sts {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
        }
    }
    let _ = std::fs::write(&raw_cache, &base);
    let _ = std::fs::write(&sts_cache, sts.to_string());
    Ok((id, sts, base))
}

pub fn collect_streaming_challenges(streaming_data: &Value) -> StreamingChallenges {
    let mut entries = Vec::new();
    let mut uniq_n = Vec::new();
    let mut seen_n = HashSet::new();
    let mut uniq_sig = Vec::new();
    let mut seen_sig = HashSet::new();

    for bucket in ["adaptiveFormats", "formats"] {
        let Some(arr) = streaming_data[bucket].as_array() else {
            continue;
        };
        for (idx, f) in arr.iter().enumerate() {
            let (raw_url, s_val, sp) = if let Some(u) = f["url"].as_str() {
                (u.to_owned(), None, String::new())
            } else if let Some(c) = f["signatureCipher"]
                .as_str()
                .or_else(|| f["cipher"].as_str())
            {
                let Ok(parsed_c) = Url::parse(&format!("http://x/?{c}")) else {
                    continue;
                };
                let mut url_out = None;
                let mut sig_out = None;
                let mut sp_out = None;
                for (k, v) in parsed_c.query_pairs() {
                    match k.as_ref() {
                        "url" => url_out = Some(v.into_owned()),
                        "s" => sig_out = Some(v.into_owned()),
                        "sp" => sp_out = Some(v.into_owned()),
                        _ => {}
                    }
                }
                let Some(u) = url_out else {
                    continue;
                };
                (u, sig_out, sp_out.unwrap_or_else(|| "signature".to_owned()))
            } else {
                continue;
            };

            let Ok(parsed_u) = Url::parse(&raw_url) else {
                continue;
            };
            let n_val = parsed_u
                .query_pairs()
                .find(|(k, _)| k == "n")
                .map(|(_, v)| v.into_owned());

            if let Some(ref nv) = n_val {
                if seen_n.insert(nv.clone()) {
                    uniq_n.push(nv.clone());
                }
            }
            if let Some(ref sv) = s_val {
                if seen_sig.insert(sv.clone()) {
                    uniq_sig.push(sv.clone());
                }
            }

            entries.push(ParsedStreamEntry {
                bucket,
                idx,
                raw_url,
                n_val,
                sig_val: s_val,
                sp,
            });
        }
    }

    let hls_raw = streaming_data["hlsManifestUrl"].as_str().map(str::to_owned);
    let hls_n = hls_raw.as_deref().and_then(extract_manifest_n);
    if let Some(ref nv) = hls_n {
        if seen_n.insert(nv.clone()) {
            uniq_n.push(nv.clone());
        }
    }

    StreamingChallenges {
        entries,
        ns: uniq_n,
        sigs: uniq_sig,
        hls_raw,
        hls_n,
    }
}

pub fn apply_solved_streaming_challenges(
    streaming_data: &mut Value,
    challenges: StreamingChallenges,
    n_map: &HashMap<String, String>,
    sig_map: &HashMap<String, String>,
    pot_stream: Option<&str>,
) {
    if let Some(mut hls_url) = challenges.hls_raw {
        if let Some(ref nv) = challenges.hls_n {
            if let Some(solved_n) = n_map.get(nv) {
                if let Some(updated) = replace_manifest_n(&hls_url, nv, solved_n) {
                    hls_url = updated;
                }
            }
        }
        if let Some(pot) = pot_stream.filter(|p| !p.is_empty()) {
            if let Some(updated) = crate::botguard::apply_pot_to_hls_url(&hls_url, pot) {
                hls_url = updated;
            }
        }
        streaming_data["hlsManifestUrl"] = Value::String(hls_url);
    }

    for entry in challenges.entries {
        let Ok(mut u) = Url::parse(&entry.raw_url) else {
            continue;
        };
        let mut pairs: Vec<(String, String)> = u.query_pairs().into_owned().collect();
        if let Some(ref nv) = entry.n_val {
            if let Some(solved_n) = n_map.get(nv) {
                for (k, v) in &mut pairs {
                    if k == "n" {
                        *v = solved_n.clone();
                    }
                }
            }
        }
        if let Some(ref sv) = entry.sig_val {
            if let Some(solved_s) = sig_map.get(sv) {
                pairs.retain(|(k, _)| k != &entry.sp);
                pairs.push((entry.sp.clone(), solved_s.clone()));
            } else {
                continue;
            }
        }
        if let Some(pot) = pot_stream.filter(|p| !p.is_empty()) {
            pairs.retain(|(k, _)| k != "pot");
            pairs.push(("pot".to_owned(), pot.to_owned()));
        }
        u.query_pairs_mut().clear().extend_pairs(pairs);
        if let Some(obj) = streaming_data[entry.bucket]
            .as_array_mut()
            .and_then(|a| a.get_mut(entry.idx))
            .and_then(Value::as_object_mut)
        {
            obj.insert("url".to_owned(), Value::String(u.into()));
            obj.remove("signatureCipher");
            obj.remove("cipher");
        }
    }
}
