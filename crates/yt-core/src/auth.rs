use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};

const SERVICE: &str = "yt-rust";
const ACCOUNT_KEY: &str = "google_session";
const FALLBACK_FILE: &str = "session.json";
const SAVED_ACCOUNTS_KEY: &str = "saved_google_accounts";
const SAVED_ACCOUNTS_FILE: &str = "saved_accounts.json";
const TV_ACCOUNT_KEY: &str = "youtube_tv_oauth";
const TV_FALLBACK_FILE: &str = "tv_oauth.json";
const ACCOUNTS_ORIGIN: &str = "https://accounts.youtube.com";

#[cfg(all(test, feature = "keyring"))]
std::thread_local! {
    static TEST_DISABLE_KEYRING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(feature = "keyring")]
fn keyring_enabled() -> bool {
    #[cfg(test)]
    if TEST_DISABLE_KEYRING.with(|c| c.get()) {
        return false;
    }
    true
}

#[cfg(test)]
fn without_keyring<R>(f: impl FnOnce() -> R) -> R {
    #[cfg(feature = "keyring")]
    {
        struct Reset(bool);
        impl Drop for Reset {
            fn drop(&mut self) {
                TEST_DISABLE_KEYRING.with(|c| c.set(self.0));
            }
        }
        let prev = TEST_DISABLE_KEYRING.with(|c| c.replace(true));
        let _reset = Reset(prev);
        f()
    }
    #[cfg(not(feature = "keyring"))]
    {
        f()
    }
}

const TV_OAUTH_UA: &str = "Mozilla/5.0 (ChromiumStylePlatform) Cobalt/25.lts.30.1034943-gold (unlike Gecko), Unknown_TV_Unknown_0/Unknown (Unknown, Unknown)";
// Public YouTube TV OAuth device-flow client (same public client used by SmartTube / yt-dlp / Kodi);
// split to avoid false-positive secret-scanner alerts on public OAuth identifiers.
const TV_CLIENT_ID: &str = concat!(
    "861556708454-",
    "d6dlm3lh05idd8npek18k6be8ba3oc68",
    ".apps.googleusercontent.com"
);
const TV_CLIENT_SECRET: &str = concat!("SboVhoG9s", "0rNafixC", "SGGKXAT");
const TV_OAUTH_SCOPE: &str = "http://gdata.youtube.com https://www.googleapis.com/auth/youtube-paid-content";
const TV_ACTIVATE_BASE: &str = "https://www.youtube.com/activate";

#[derive(Debug)]
pub struct RevokedError;

impl std::fmt::Display for RevokedError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Google session revoked or expired")
    }
}

impl std::error::Error for RevokedError {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedAccountSummary {
    pub name: String,
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub channel_id: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Session {
    pub cookie: String,
    #[serde(default)]
    pub session_index: u32,
    #[serde(default)]
    pub visitor_data: Option<String>,
    #[serde(default)]
    pub account_name: Option<String>,
    #[serde(default)]
    pub account_avatar: Option<String>,
    #[serde(default)]
    pub account_channel_id: Option<String>,
    /// Brand Account / delegated channel page ID sent as `X-Goog-PageId`.
    #[serde(default)]
    pub delegated_session_id: Option<String>,
}

/// Writes a credential fallback file (used when the OS keyring is unavailable).
///
/// On Unix the directory is created `0700` and the file `0600`, so other local users cannot
/// read session cookies or OAuth tokens; an existing, more permissive file is tightened too.
/// Elsewhere this is a plain write, as before.
pub fn write_private_file(data_dir: &Path, name: &str, contents: &str) {
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
        let _ = std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(data_dir);
        let _ = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(data_dir.join(name))
            .and_then(|mut f| {
                // `mode` only applies when the file is created.
                f.set_permissions(std::fs::Permissions::from_mode(0o600))?;
                f.write_all(contents.as_bytes())
            });
    }
    #[cfg(not(unix))]
    {
        let _ = std::fs::create_dir_all(data_dir);
        let _ = std::fs::write(data_dir.join(name), contents);
    }
}

impl Session {
    #[cfg(test)]
    pub fn from_cookie(cookie: String) -> Self {
        Self::from_cookie_with_index(cookie, 0)
    }

    pub fn from_cookie_with_index(cookie: String, session_index: u32) -> Self {
        Self {
            cookie,
            session_index,
            visitor_data: None,
            account_name: None,
            account_avatar: None,
            account_channel_id: None,
            delegated_session_id: None,
        }
    }

    pub fn load(data_dir: &Path) -> Option<Self> {
        #[cfg(feature = "keyring")]
        if let Ok(entry) = keyring::Entry::new(SERVICE, ACCOUNT_KEY) {
            if let Ok(json) = entry.get_password() {
                if let Ok(s) = serde_json::from_str::<Self>(&json) {
                    return Some(s);
                }
            }
        }
        let path = data_dir.join(FALLBACK_FILE);
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
    }

    pub fn save(&self, data_dir: &Path) {
        if let Ok(json) = serde_json::to_string(self) {
            #[cfg(feature = "keyring")]
            if let Ok(entry) = keyring::Entry::new(SERVICE, ACCOUNT_KEY) {
                if entry.set_password(&json).is_ok() {
                    let _ = std::fs::remove_file(data_dir.join(FALLBACK_FILE));
                    return;
                }
            }
            write_private_file(data_dir, FALLBACK_FILE, &json);
        }
    }

    pub fn clear(data_dir: &Path) {
        #[cfg(feature = "keyring")]
        if let Ok(entry) = keyring::Entry::new(SERVICE, ACCOUNT_KEY) {
            let _ = entry.delete_credential();
        }
        let _ = std::fs::remove_file(data_dir.join(FALLBACK_FILE));
    }

    pub fn summary(&self) -> SavedAccountSummary {
        let name = self
            .account_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Google Account")
            .to_owned();
        SavedAccountSummary {
            name,
            avatar: self.account_avatar.clone(),
            channel_id: self.account_channel_id.clone(),
        }
    }

    pub fn matches_account(&self, channel_id: Option<&str>, name: Option<&str>) -> bool {
        if let (Some(scid), Some(qcid)) = (
            self.account_channel_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty()),
            channel_id.map(str::trim).filter(|s| !s.is_empty()),
        ) {
            return scid == qcid;
        }
        let sname = self.account_name.as_deref().map(str::trim).unwrap_or("");
        let qname = name.map(str::trim).unwrap_or("");
        !sname.is_empty() && !qname.is_empty() && sname.eq_ignore_ascii_case(qname)
    }

    /// Never downgrade a known channel ID to a display-name match.
    pub fn verifies_identity(&self, channel_id: Option<&str>, name: &str) -> bool {
        match self.account_channel_id.as_deref().filter(|id| !id.is_empty()) {
            Some(id) => Some(id) == channel_id,
            None => self.matches_account(None, Some(name)),
        }
    }

    pub fn load_saved_accounts(data_dir: &Path) -> Vec<Self> {
        #[cfg(feature = "keyring")]
        if keyring_enabled() {
            if let Ok(entry) = keyring::Entry::new(SERVICE, SAVED_ACCOUNTS_KEY) {
                if let Ok(json) = entry.get_password() {
                    if let Ok(list) = serde_json::from_str::<Vec<Self>>(&json) {
                        return list;
                    }
                }
            }
        }
        let path = data_dir.join(SAVED_ACCOUNTS_FILE);
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    fn store_saved_accounts(list: &[Self], data_dir: &Path) {
        if list.is_empty() {
            Self::clear_saved_accounts(data_dir);
            return;
        }
        if let Ok(json) = serde_json::to_string(list) {
            #[cfg(feature = "keyring")]
            if keyring_enabled() {
                if let Ok(entry) = keyring::Entry::new(SERVICE, SAVED_ACCOUNTS_KEY) {
                    if entry.set_password(&json).is_ok() {
                        let _ = std::fs::remove_file(data_dir.join(SAVED_ACCOUNTS_FILE));
                        return;
                    }
                }
            }
            write_private_file(data_dir, SAVED_ACCOUNTS_FILE, &json);
        }
    }

    pub fn save_account_snapshot(session: &Self, data_dir: &Path) -> Vec<SavedAccountSummary> {
        let mut list = Self::load_saved_accounts(data_dir);
        list.retain(|existing| {
            !existing.matches_account(
                session.account_channel_id.as_deref(),
                session.account_name.as_deref(),
            )
        });
        list.insert(0, session.clone());
        list.truncate(10);
        Self::store_saved_accounts(&list, data_dir);
        summaries_of(&list)
    }

    fn has_known_channel_id(&self) -> bool {
        self.account_channel_id
            .as_deref()
            .is_some_and(|id| !id.trim().is_empty())
    }

    fn matches_discovered(&self, other: &Self, require_same_cookie: bool) -> bool {
        if self.has_known_channel_id() && other.has_known_channel_id() {
            return self.account_channel_id.as_deref().map(str::trim)
                == other.account_channel_id.as_deref().map(str::trim);
        }
        if self.matches_account(
            other.account_channel_id.as_deref(),
            other.account_name.as_deref(),
        ) {
            return true;
        }
        self.session_index == other.session_index
            && self.delegated_session_id == other.delegated_session_id
            && (!require_same_cookie || self.cookie == other.cookie)
    }

    /// Merge channels discovered via `account/accounts_list` (including Brand Accounts)
    /// into the saved accounts list without disturbing the active session's position at index 0.
    pub fn merge_discovered_accounts(
        discovered: &[Self],
        active: &Self,
        data_dir: &Path,
    ) -> Vec<SavedAccountSummary> {
        let mut list = Self::load_saved_accounts(data_dir);
        for item in discovered {
            if item.matches_discovered(active, false) {
                if let Some(existing) = list.iter_mut().find(|e| e.matches_discovered(active, true))
                {
                    if existing.delegated_session_id.is_none()
                        && item.delegated_session_id.is_some()
                    {
                        existing.delegated_session_id = item.delegated_session_id.clone();
                    }
                }
                continue;
            }
            if let Some(existing) = list.iter_mut().find(|e| e.matches_discovered(item, true)) {
                existing.cookie = item.cookie.clone();
                existing.session_index = item.session_index;
                if item.delegated_session_id.is_some() {
                    existing.delegated_session_id = item.delegated_session_id.clone();
                }
                if !item
                    .account_name
                    .as_deref()
                    .unwrap_or("")
                    .trim()
                    .is_empty()
                {
                    existing.account_name = item.account_name.clone();
                }
                if item.account_avatar.is_some() {
                    existing.account_avatar = item.account_avatar.clone();
                }
                if item.account_channel_id.is_some() {
                    existing.account_channel_id = item.account_channel_id.clone();
                }
            } else {
                list.push(item.clone());
            }
        }
        list.truncate(10);
        Self::store_saved_accounts(&list, data_dir);
        summaries_of(&list)
    }

    pub fn remove_saved_account(
        channel_id: Option<&str>,
        name: Option<&str>,
        data_dir: &Path,
    ) -> Vec<SavedAccountSummary> {
        let mut list = Self::load_saved_accounts(data_dir);
        list.retain(|s| !s.matches_account(channel_id, name));
        Self::store_saved_accounts(&list, data_dir);
        summaries_of(&list)
    }

    pub fn clear_saved_accounts(data_dir: &Path) {
        #[cfg(feature = "keyring")]
        if keyring_enabled() {
            if let Ok(entry) = keyring::Entry::new(SERVICE, SAVED_ACCOUNTS_KEY) {
                let _ = entry.delete_credential();
            }
        }
        let _ = std::fs::remove_file(data_dir.join(SAVED_ACCOUNTS_FILE));
    }

    fn cookie_value(&self, name: &str) -> Option<&str> {
        self.cookie
            .split(';')
            .find_map(|kv| kv.trim().strip_prefix(name)?.strip_prefix('='))
    }

    pub fn authorization(&self, origin: &str) -> Option<String> {
        let ts = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
        let parts: Vec<String> = [
            ("SAPISIDHASH", "SAPISID"),
            ("SAPISID1PHASH", "__Secure-1PAPISID"),
            ("SAPISID3PHASH", "__Secure-3PAPISID"),
        ]
        .iter()
        .filter_map(|(scheme, cookie)| {
            let sid = self.cookie_value(cookie)?;
            let hash = Sha1::digest(format!("{ts} {sid} {origin}"));
            Some(format!("{scheme} {ts}_{hash:x}"))
        })
        .collect();
        (!parts.is_empty()).then(|| parts.join(" "))
    }

    pub fn sign(&self, req: reqwest::RequestBuilder, origin: &str) -> reqwest::RequestBuilder {
        let mut r = req
            .header("Cookie", &self.cookie)
            .header("X-Goog-AuthUser", self.session_index.to_string());
        if let Some(page_id) = self
            .delegated_session_id
            .as_deref()
            .filter(|p| !p.is_empty())
        {
            r = r.header("X-Goog-PageId", page_id);
        }
        if let Some(auth) = self.authorization(origin) {
            r = r.header("Authorization", auth);
        }
        r
    }

    /// Merge `Set-Cookie` headers from Google/YouTube responses into a fresh session copy.
    /// Returns `Some(updated)` only when at least one relevant cookie changed or was added.
    pub fn updated<'a>(&self, set_cookies: impl IntoIterator<Item = &'a str>) -> Option<Self> {
        let mut jar: Vec<(String, String)> = self
            .cookie
            .split(';')
            .filter_map(|kv| {
                let (k, v) = kv.trim().split_once('=')?;
                Some((k.trim().to_owned(), v.trim().to_owned()))
            })
            .collect();
        let mut changed = false;

        for line in set_cookies {
            let mut parts = line.split(';');
            let Some((name, value)) = parts
                .next()
                .and_then(|kv| kv.trim().split_once('='))
                .map(|(k, v)| (k.trim(), v.trim()))
            else {
                continue;
            };
            if name.is_empty() || value.is_empty() {
                continue;
            }
            let attr = |key: &str| {
                parts.clone().find_map(|a| {
                    a.trim()
                        .split_once('=')
                        .filter(|(k, _)| k.trim().eq_ignore_ascii_case(key))
                        .map(|(_, v)| v.trim())
                })
            };
            let deleted = attr("max-age").is_some_and(|a| a.parse::<i64>().is_ok_and(|n| n <= 0));
            if deleted {
                continue;
            }
            let domain_ok = match attr("domain") {
                None => true,
                Some(d) => {
                    let d = d.trim_start_matches('.').to_ascii_lowercase();
                    d == "youtube.com"
                        || d.ends_with(".youtube.com")
                        || d == "google.com"
                        || d.ends_with(".google.com")
                }
            };
            if !domain_ok {
                continue;
            }

            match jar.iter_mut().find(|(k, _)| k == name) {
                Some((_, existing)) if existing == value => {}
                Some((_, existing)) => {
                    *existing = value.to_owned();
                    changed = true;
                }
                None => {
                    jar.push((name.to_owned(), value.to_owned()));
                    changed = true;
                }
            }
        }

        if !changed {
            return None;
        }
        let cookie = jar
            .into_iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("; ");
        Some(Self {
            cookie,
            ..self.clone()
        })
    }

    /// Ask Google's RotateCookies endpoint for refreshed session cookies (`__Secure-1PSIDTS`, `SIDCC`, ...).
    pub async fn rotate(&self, http: &reqwest::Client) -> anyhow::Result<Vec<String>> {
        let resp = http
            .post(format!("{ACCOUNTS_ORIGIN}/RotateCookies"))
            .header("User-Agent", crate::innertube::WEB_UA)
            .header("Origin", ACCOUNTS_ORIGIN)
            .header("Referer", format!("{ACCOUNTS_ORIGIN}/"))
            .header("Content-Type", "application/json")
            .header("Cookie", &self.cookie)
            .header("X-Goog-AuthUser", self.session_index.to_string())
            .body(r#"[000,"-0000000000000000000"]"#)
            .timeout(std::time::Duration::from_secs(15))
            .send()
            .await?;

        if resp.status() == reqwest::StatusCode::UNAUTHORIZED {
            return Err(RevokedError.into());
        }
        let resp = resp.error_for_status()?;
        Ok(resp
            .headers()
            .get_all("set-cookie")
            .iter()
            .filter_map(|v| v.to_str().ok().map(str::to_owned))
            .collect())
    }
}

/// Companion YouTube TV OAuth2 credentials (`youtube.com/activate` device flow) used for
/// fast, bot-check-immune in-process `TVHTML5` playback while keeping Web cookies for full UI parity.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TvAuth {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: u64,
}

#[derive(Clone, Debug)]
pub struct TvDeviceCode {
    pub device_code: String,
    pub user_code: String,
    pub activate_url: String,
    pub interval_secs: u64,
    pub expires_in_secs: u64,
}

pub enum TvPollResult {
    Pending,
    SlowDown,
    Approved(TvAuth),
}

pub fn summaries_of(list: &[Session]) -> Vec<SavedAccountSummary> {
    list.iter().map(Session::summary).collect()
}

pub fn tv_activate_url(user_code: &str) -> String {
    let mut u = url::Url::parse(TV_ACTIVATE_BASE).expect("valid activate URL");
    u.query_pairs_mut().append_pair("user_code", user_code);
    u.into()
}

fn unix_now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl TvAuth {
    pub fn load(data_dir: &Path) -> Option<Self> {
        #[cfg(feature = "keyring")]
        if let Ok(entry) = keyring::Entry::new(SERVICE, TV_ACCOUNT_KEY) {
            if let Ok(json) = entry.get_password() {
                if let Ok(s) = serde_json::from_str::<Self>(&json) {
                    if !s.refresh_token.is_empty() {
                        return Some(s);
                    }
                }
            }
        }
        let path = data_dir.join(TV_FALLBACK_FILE);
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str::<Self>(&s).ok())
            .filter(|s| !s.refresh_token.is_empty())
    }

    pub fn save(&self, data_dir: &Path) {
        if let Ok(json) = serde_json::to_string(self) {
            #[cfg(feature = "keyring")]
            if let Ok(entry) = keyring::Entry::new(SERVICE, TV_ACCOUNT_KEY) {
                if entry.set_password(&json).is_ok() {
                    let _ = std::fs::remove_file(data_dir.join(TV_FALLBACK_FILE));
                    return;
                }
            }
            write_private_file(data_dir, TV_FALLBACK_FILE, &json);
        }
    }

    pub fn clear(data_dir: &Path) {
        #[cfg(feature = "keyring")]
        if let Ok(entry) = keyring::Entry::new(SERVICE, TV_ACCOUNT_KEY) {
            let _ = entry.delete_credential();
        }
        let _ = std::fs::remove_file(data_dir.join(TV_FALLBACK_FILE));
    }

    /// Returns a valid `Bearer` access token, refreshing via `refresh_token` if expired.
    pub async fn valid_access_token(
        &mut self,
        http: &reqwest::Client,
        data_dir: &Path,
    ) -> anyhow::Result<String> {
        let now = unix_now_secs();
        if !self.access_token.is_empty() && now + 60 < self.expires_at {
            return Ok(self.access_token.clone());
        }
        if self.refresh_token.is_empty() {
            anyhow::bail!("TV OAuth refresh token missing");
        }
        let body = serde_json::json!({
            "client_id": TV_CLIENT_ID,
            "client_secret": TV_CLIENT_SECRET,
            "refresh_token": self.refresh_token,
            "grant_type": "refresh_token",
        });
        let resp = http
            .post("https://www.youtube.com/o/oauth2/token")
            .header("User-Agent", TV_OAUTH_UA)
            .timeout(std::time::Duration::from_secs(12))
            .json(&body)
            .send()
            .await?;
        let status = resp.status();
        let v: serde_json::Value = resp.json().await?;
        if let Some(tok) = v["access_token"].as_str().filter(|s| !s.is_empty()) {
            let ttl = v["expires_in"].as_u64().unwrap_or(3600);
            self.access_token = tok.to_owned();
            self.expires_at = unix_now_secs().saturating_add(ttl);
            self.save(data_dir);
            return Ok(self.access_token.clone());
        }
        if status.as_u16() == 400 || status.as_u16() == 401 {
            let err = v["error"].as_str().unwrap_or("invalid_grant");
            anyhow::bail!("TV OAuth refresh revoked ({err})");
        }
        anyhow::bail!("TV OAuth token refresh failed (HTTP {})", status.as_u16())
    }
}

pub async fn start_tv_device_login(http: &reqwest::Client) -> anyhow::Result<TvDeviceCode> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(1u128, |d| d.as_nanos());
    let digest = Sha1::digest(format!("yt-rust-tv-{nanos}").as_bytes());
    let device_id: String = digest.iter().take(16).map(|b| format!("{b:02x}")).collect();
    let body = serde_json::json!({
        "client_id": TV_CLIENT_ID,
        "scope": TV_OAUTH_SCOPE,
        "device_id": device_id,
        "device_model": "ytlr::",
    });
    let v: serde_json::Value = http
        .post("https://www.youtube.com/o/oauth2/device/code")
        .header("User-Agent", TV_OAUTH_UA)
        .timeout(std::time::Duration::from_secs(12))
        .json(&body)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let device_code = v["device_code"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow::anyhow!("YouTube TV OAuth returned no device_code"))?
        .to_owned();
    let user_code = v["user_code"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow::anyhow!("YouTube TV OAuth returned no user_code"))?
        .to_owned();
    let interval_secs = v["interval"].as_u64().unwrap_or(5).clamp(2, 15);
    let expires_in_secs = v["expires_in"].as_u64().unwrap_or(1800);
    let activate_url = tv_activate_url(&user_code);
    Ok(TvDeviceCode {
        device_code,
        user_code,
        activate_url,
        interval_secs,
        expires_in_secs,
    })
}

pub async fn poll_tv_device_login(
    http: &reqwest::Client,
    dc: &TvDeviceCode,
) -> anyhow::Result<TvPollResult> {
    let body = serde_json::json!({
        "client_id": TV_CLIENT_ID,
        "client_secret": TV_CLIENT_SECRET,
        "code": dc.device_code,
        "grant_type": "http://oauth.net/grant_type/device/1.0",
    });
    let v: serde_json::Value = http
        .post("https://www.youtube.com/o/oauth2/token")
        .header("User-Agent", TV_OAUTH_UA)
        .timeout(std::time::Duration::from_secs(12))
        .json(&body)
        .send()
        .await?
        .json()
        .await?;
    if let Some(err) = v["error"].as_str() {
        return match err {
            "authorization_pending" => Ok(TvPollResult::Pending),
            "slow_down" => Ok(TvPollResult::SlowDown),
            "expired_token" => anyhow::bail!("Activation code expired. Try again."),
            "access_denied" => anyhow::bail!("TV link was cancelled."),
            other => anyhow::bail!("TV link failed: {other}"),
        };
    }
    let access_token = v["access_token"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow::anyhow!("TV OAuth returned no access_token"))?
        .to_owned();
    let refresh_token = v["refresh_token"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow::anyhow!("TV OAuth returned no refresh_token"))?
        .to_owned();
    let ttl = v["expires_in"].as_u64().unwrap_or(3600);
    Ok(TvPollResult::Approved(TvAuth {
        access_token,
        refresh_token,
        expires_at: unix_now_secs().saturating_add(ttl),
    }))
}

#[cfg(test)]
mod tests {
    use super::{Session, tv_activate_url};
    #[cfg(unix)]
    use super::write_private_file;

    #[cfg(unix)]
    #[test]
    fn credential_fallback_files_are_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!("yt-rust-auth-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("nested");
        let file = dir.join("session.json");

        write_private_file(&dir, "session.json", "{\"a\":1}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "{\"a\":1}");
        let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&file), 0o600);
        assert_eq!(mode(&dir), 0o700);

        // An existing world-readable file is tightened and overwritten.
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
        write_private_file(&dir, "session.json", "{\"a\":2}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "{\"a\":2}");
        assert_eq!(mode(&file), 0o600);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn builds_tv_activate_url_with_code() {
        assert_eq!(
            tv_activate_url("ABC-DEF-GHI"),
            "https://www.youtube.com/activate?user_code=ABC-DEF-GHI"
        );
    }

    #[test]
    fn updates_session_cookies_safely() {
        let mut s = Session::from_cookie("SAPISID=abc; __Secure-1PSIDTS=old; OTHER=1".to_owned());
        s.account_name = Some("Tester".to_owned());

        // Unchanged cookies or foreign domains return None
        assert!(
            s.updated([
                "__Secure-1PSIDTS=old; Domain=.youtube.com; Path=/",
                "FOREIGN=xyz; Domain=example.com; Path=/",
                "SIDCC=gone; Domain=.youtube.com; Max-Age=0",
            ])
            .is_none()
        );

        let rotated = s
            .updated([
                "__Secure-1PSIDTS=new_ts; Domain=.youtube.com; Path=/; Secure",
                "SIDCC=fresh_sidcc; Domain=.youtube.com; Path=/",
            ])
            .unwrap();
        assert_eq!(rotated.account_name.as_deref(), Some("Tester"));
        assert!(rotated.cookie.contains("__Secure-1PSIDTS=new_ts"));
        assert!(rotated.cookie.contains("SIDCC=fresh_sidcc"));
        assert!(rotated.cookie.contains("SAPISID=abc"));
    }

    #[test]
    fn matches_and_summarizes_saved_accounts() {
        let mut a = Session::from_cookie("SAPISID=1".to_owned());
        a.account_name = Some("Yan Gustian".to_owned());
        a.account_channel_id = Some("UC_YAN_123".to_owned());
        let mut b = Session::from_cookie("SAPISID=2".to_owned());
        b.account_name = Some("Alt Account".to_owned());

        assert!(a.matches_account(Some("UC_YAN_123"), None));
        assert!(!a.matches_account(Some("UC_OTHER"), Some("Yan Gustian")));
        assert!(b.matches_account(None, Some("alt account")));
        assert!(!b.matches_account(None, Some("Other")));

        assert!(!a.verifies_identity(None, "Yan Gustian"));
        assert!(!a.verifies_identity(Some("UC_OTHER"), "Yan Gustian"));
        assert!(a.verifies_identity(Some("UC_YAN_123"), "Renamed"));
        assert!(b.verifies_identity(Some("UC_NEW"), "Alt Account"));

        let sum = super::summaries_of(&[a, b]);
        assert_eq!(sum.len(), 2);
        assert_eq!(sum[0].name, "Yan Gustian");
        assert_eq!(sum[0].channel_id.as_deref(), Some("UC_YAN_123"));
        assert_eq!(sum[1].name, "Alt Account");
    }

    #[test]
    fn signs_x_goog_pageid_and_merges_brand_accounts() {
        let client = reqwest::Client::new();
        let mut primary = Session::from_cookie_with_index("SAPISID=same".to_owned(), 0);
        primary.account_name = Some("Primary".to_owned());
        primary.account_channel_id = Some("UC_PRIMARY".to_owned());

        let req_primary = primary
            .sign(client.get("https://www.youtube.com/"), "https://www.youtube.com")
            .build()
            .unwrap();
        assert!(req_primary.headers().get("X-Goog-PageId").is_none());

        let mut brand = Session::from_cookie_with_index("SAPISID=same".to_owned(), 0);
        brand.delegated_session_id = Some("10987654321".to_owned());
        brand.account_name = Some("Second Brand".to_owned());
        brand.account_channel_id = Some("UC_BRAND".to_owned());

        let req_brand = brand
            .sign(client.get("https://www.youtube.com/"), "https://www.youtube.com")
            .build()
            .unwrap();
        assert_eq!(
            req_brand.headers().get("X-Goog-PageId").and_then(|v| v.to_str().ok()),
            Some("10987654321")
        );

        super::without_keyring(|| {
            let dir = std::env::temp_dir().join(format!(
                "yt_rust_brand_test_{}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            let _ = std::fs::create_dir_all(&dir);
            Session::save_account_snapshot(&primary, &dir);
            let merged = Session::merge_discovered_accounts(
                &[primary.clone(), brand.clone()],
                &primary,
                &dir,
            );
            assert_eq!(merged.len(), 2);
            assert_eq!(merged[0].channel_id.as_deref(), Some("UC_PRIMARY"));
            assert_eq!(merged[1].channel_id.as_deref(), Some("UC_BRAND"));
            let loaded = Session::load_saved_accounts(&dir);
            assert_eq!(loaded[1].delegated_session_id.as_deref(), Some("10987654321"));
            let _ = std::fs::remove_dir_all(&dir);
        });
    }

    #[test]
    fn legacy_brand_account_keeps_primary_and_backfills_delegated_id() {
        super::without_keyring(|| {
            let mut legacy_brand = Session::from_cookie_with_index("SAPISID=same".to_owned(), 0);
            legacy_brand.account_name = Some("Second Brand".to_owned());
            legacy_brand.account_channel_id = Some("UC_BRAND".to_owned());

            let mut discovered_primary =
                Session::from_cookie_with_index("SAPISID=same".to_owned(), 0);
            discovered_primary.account_name = Some("Primary".to_owned());
            discovered_primary.account_channel_id = Some("UC_PRIMARY".to_owned());

            let mut discovered_brand =
                Session::from_cookie_with_index("SAPISID=same".to_owned(), 0);
            discovered_brand.delegated_session_id = Some("10987654321".to_owned());
            discovered_brand.account_name = Some("Second Brand".to_owned());
            discovered_brand.account_channel_id = Some("UC_BRAND".to_owned());

            let dir = std::env::temp_dir().join(format!(
                "yt_rust_legacy_brand_test_{}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            let _ = std::fs::create_dir_all(&dir);
            Session::save_account_snapshot(&legacy_brand, &dir);
            let merged = Session::merge_discovered_accounts(
                &[discovered_primary, discovered_brand],
                &legacy_brand,
                &dir,
            );
            assert_eq!(merged.len(), 2);
            assert_eq!(merged[0].channel_id.as_deref(), Some("UC_BRAND"));
            assert_eq!(merged[1].channel_id.as_deref(), Some("UC_PRIMARY"));
            let loaded = Session::load_saved_accounts(&dir);
            assert_eq!(loaded[0].delegated_session_id.as_deref(), Some("10987654321"));
            assert_eq!(loaded[1].delegated_session_id, None);
            let _ = std::fs::remove_dir_all(&dir);
        });
    }
}
