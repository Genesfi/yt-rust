//! In-app GitHub Releases update checker and asset downloader.

use std::path::{Path, PathBuf};

use serde::Deserialize;

pub const REPO_URL: &str = "https://github.com/Genesfi/yt-rust";
pub const RELEASES_URL: &str = "https://github.com/Genesfi/yt-rust/releases";
pub const ISSUES_URL: &str = "https://github.com/Genesfi/yt-rust/issues";
const RELEASES_API_URL: &str = "https://api.github.com/repos/Genesfi/yt-rust/releases?per_page=30";

#[derive(Clone, Debug)]
pub struct UpdateInfo {
    pub tag_name: String,
    pub is_newer: bool,
    pub html_url: String,
    pub published_at: String,
    pub body: String,
    pub asset_name: Option<String>,
    pub asset_url: Option<String>,
    pub asset_size: u64,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    published_at: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

/// Parses a semver-like string (`"v0.4.0"`, `"0.3.4-rc1"`) into `(major, minor, patch)`.
pub fn parse_semver(raw: &str) -> Option<(u32, u32, u32)> {
    let clean = raw.trim().trim_start_matches(['v', 'V']);
    let core = clean.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u32>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u32>().ok()?;
    Some((major, minor, patch))
}

/// Returns `true` if `latest` is strictly newer than `current`.
pub fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(c), Some(l)) => l > c,
        _ => false,
    }
}

fn is_android_only_tag(tag_name: &str) -> bool {
    tag_name.trim().to_ascii_lowercase().starts_with("android-")
}

fn pick_platform_asset(assets: &[GhAsset]) -> Option<&GhAsset> {
    let os = std::env::consts::OS;
    let arch = std::env::consts::ARCH;

    let preferred_substrs: &[&str] = match (os, arch) {
        ("windows", "x86_64") => &["windows-x86_64.zip", "windows"],
        ("windows", _) => &["windows"],
        ("linux", "x86_64") => &[".AppImage", "linux-x86_64.tar.gz", "linux"],
        ("linux", _) => &["linux"],
        ("macos", "aarch64") => &["macos-aarch64", "macos-arm64", "macos"],
        ("macos", _) => &["macos-x86_64", "macos"],
        _ => &[],
    };

    for pat in preferred_substrs {
        if let Some(a) = assets
            .iter()
            .find(|a| a.name.to_ascii_lowercase().contains(&pat.to_ascii_lowercase()))
        {
            return Some(a);
        }
    }
    None
}

fn pick_latest_desktop_release_with<'a>(
    releases: &'a [GhRelease],
    has_platform_asset: impl Fn(&[GhAsset]) -> bool,
) -> Option<&'a GhRelease> {
    let mut best: Option<(&'a GhRelease, Option<(u32, u32, u32)>)> = None;

    for rel in releases {
        if rel.draft
            || rel.prerelease
            || rel.tag_name.trim().eq_ignore_ascii_case("beta")
            || is_android_only_tag(&rel.tag_name)
            || !has_platform_asset(&rel.assets)
        {
            continue;
        }

        let ver = parse_semver(&rel.tag_name);
        let replace = match best {
            None => true,
            Some((_, best_ver)) => match (best_ver, ver) {
                (None, Some(_)) => true,
                (Some(bv), Some(v)) => v > bv,
                _ => false,
            },
        };

        if replace {
            best = Some((rel, ver));
        }
    }

    best.map(|(rel, _)| rel)
}

fn pick_latest_desktop_release(releases: &[GhRelease]) -> Option<&GhRelease> {
    pick_latest_desktop_release_with(releases, |assets| pick_platform_asset(assets).is_some())
}

pub async fn check_latest_release(http: &reqwest::Client) -> Result<UpdateInfo, String> {
    let resp = http
        .get(RELEASES_API_URL)
        .header(
            reqwest::header::USER_AGENT,
            format!("yt-rust/{}", env!("CARGO_PKG_VERSION")),
        )
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("Network error: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("GitHub API returned HTTP {}", resp.status()));
    }

    let releases: Vec<GhRelease> = resp
        .json()
        .await
        .map_err(|e| format!("Failed to parse GitHub releases JSON: {e}"))?;

    let rel = pick_latest_desktop_release(&releases)
        .ok_or_else(|| "No compatible desktop release found".to_owned())?;

    let current = env!("CARGO_PKG_VERSION");
    let is_newer = is_newer_version(current, &rel.tag_name);
    let asset = pick_platform_asset(&rel.assets);

    Ok(UpdateInfo {
        tag_name: rel.tag_name.clone(),
        is_newer,
        html_url: rel.html_url.clone(),
        published_at: rel
            .published_at
            .split('T')
            .next()
            .unwrap_or(&rel.published_at)
            .to_owned(),
        body: rel.body.clone(),
        asset_name: asset.map(|a| a.name.clone()),
        asset_url: asset.map(|a| a.browser_download_url.clone()),
        asset_size: asset.map_or(0, |a| a.size),
    })
}

pub async fn download_release_asset<F>(
    http: &reqwest::Client,
    url: &str,
    dest_dir: &Path,
    file_name: &str,
    total_hint: u64,
    on_progress: F,
) -> Result<PathBuf, String>
where
    F: Fn(u64, u64),
{
    use std::io::Write;

    std::fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Failed to create download dir: {e}"))?;
    let dest = dest_dir.join(file_name);

    let mut resp = http
        .get(url)
        .header(
            reqwest::header::USER_AGENT,
            format!("yt-rust/{}", env!("CARGO_PKG_VERSION")),
        )
        .send()
        .await
        .map_err(|e| format!("Download failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Download returned HTTP {}", resp.status()));
    }

    let total = resp.content_length().unwrap_or(total_hint);
    let mut file = std::fs::File::create(&dest)
        .map_err(|e| format!("Failed to create {}: {e}", dest.display()))?;
    let mut downloaded = 0u64;
    let mut last_reported = 0u64;
    on_progress(0, total);

    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("Failed reading download stream: {e}"))?
    {
        file.write_all(&chunk)
            .map_err(|e| format!("Failed writing {}: {e}", dest.display()))?;
        downloaded += chunk.len() as u64;
        if downloaded.saturating_sub(last_reported) >= 64 * 1024 || downloaded == total {
            last_reported = downloaded;
            on_progress(downloaded, total);
        }
    }
    file.flush()
        .map_err(|e| format!("Failed flushing {}: {e}", dest.display()))?;
    on_progress(downloaded, total.max(downloaded));
    Ok(dest)
}

/// Extracts a downloaded portable release and stages an in-place swap (with optional relaunch)
/// after the current process exits.
#[cfg(windows)]
pub fn install_downloaded_update(downloaded_path: &Path) -> Result<(), String> {
    install_downloaded_update_inner(downloaded_path, true)
}

#[cfg(windows)]
pub fn install_downloaded_update_on_exit(downloaded_path: &Path) -> Result<(), String> {
    install_downloaded_update_inner(downloaded_path, false)
}

#[cfg(windows)]
fn install_downloaded_update_inner(downloaded_path: &Path, relaunch: bool) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let current_exe =
        std::env::current_exe().map_err(|e| format!("Cannot locate current exe: {e}"))?;
    let exe_dir = current_exe
        .parent()
        .ok_or_else(|| "Cannot determine executable directory".to_owned())?;

    // Quick writability check (e.g. if installed in Program Files without admin).
    let probe = exe_dir.join(".yt-rust-write-probe");
    std::fs::write(&probe, b"ok").map_err(|e| {
        format!(
            "Cannot write to {} ({e}). Use \"Open Downloaded Folder\" to update manually.",
            exe_dir.display()
        )
    })?;
    let _ = std::fs::remove_file(&probe);

    let ext = downloaded_path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    if !ext.eq_ignore_ascii_case("zip") {
        return Err("Auto-install currently supports .zip archives on Windows".to_owned());
    }

    let stage_dir = std::env::temp_dir().join("yt-rust-update-stage");
    let _ = std::fs::remove_dir_all(&stage_dir);
    std::fs::create_dir_all(&stage_dir)
        .map_err(|e| format!("Failed to create staging directory: {e}"))?;

    let zip_escaped = downloaded_path.display().to_string().replace('\'', "''");
    let stage_escaped = stage_dir.display().to_string().replace('\'', "''");
    let expand_cmd = format!(
        "Expand-Archive -LiteralPath '{zip_escaped}' -DestinationPath '{stage_escaped}' -Force"
    );
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &expand_cmd])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Failed to run PowerShell Expand-Archive: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("Failed to extract update archive: {}", stderr.trim()));
    }

    let new_exe = stage_dir.join("yt-rust.exe");
    if !new_exe.is_file() {
        return Err("Update archive does not contain yt-rust.exe".to_owned());
    }

    let cmd_path = stage_dir.join("apply_update.cmd");
    let relaunch_line = if relaunch {
        "start \"\" \"%DST%\"\r\n"
    } else {
        ""
    };
    let bat = format!(
        "@echo off\r\nsetlocal\r\nset \"SRC={}\"\r\nset \"DST={}\"\r\nset \"STAGE={}\"\r\nset /a tries=0\r\n:waitloop\r\nping -n 2 127.0.0.1 >nul\r\ncopy /y \"%SRC%\" \"%DST%\" >nul 2>&1\r\nif errorlevel 1 (\r\n  set /a tries+=1\r\n  if %tries% lss 25 goto waitloop\r\n  exit /b 1\r\n)\r\n{}rmdir /s /q \"%STAGE%\" >nul 2>&1\r\n",
        new_exe.display(),
        current_exe.display(),
        stage_dir.display(),
        relaunch_line,
    );
    std::fs::write(&cmd_path, bat)
        .map_err(|e| format!("Failed to write updater script: {e}"))?;

    std::process::Command::new("cmd")
        .args(["/C", &cmd_path.to_string_lossy()])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Failed to launch updater helper: {e}"))?;

    Ok(())
}

#[cfg(not(windows))]
pub fn install_downloaded_update(_downloaded_path: &Path) -> Result<(), String> {
    Err("Auto-install is currently supported on Windows portable builds; please extract the downloaded archive manually.".to_owned())
}

#[cfg(not(windows))]
pub fn install_downloaded_update_on_exit(_downloaded_path: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, draft: bool, prerelease: bool, assets: &[&str]) -> GhRelease {
        GhRelease {
            tag_name: tag.to_owned(),
            html_url: format!("https://github.com/Genesfi/yt-rust/releases/tag/{tag}"),
            draft,
            prerelease,
            published_at: "2027-01-02T00:00:00Z".to_owned(),
            body: String::new(),
            assets: assets
                .iter()
                .map(|name| GhAsset {
                    name: (*name).to_owned(),
                    browser_download_url: format!("https://example.com/{name}"),
                    size: 1024,
                })
                .collect(),
        }
    }

    #[test]
    fn compares_semver_versions_correctly() {
        assert_eq!(parse_semver("v0.3.4"), Some((0, 3, 4)));
        assert_eq!(parse_semver("0.4.0-rc1"), Some((0, 4, 0)));
        assert!(is_newer_version("0.3.4", "v0.3.5"));
        assert!(is_newer_version("0.3.4", "v0.4.0"));
        assert!(is_newer_version("0.3.4", "1.0.0"));
        assert!(!is_newer_version("0.3.4", "v0.3.4"));
        assert!(!is_newer_version("0.3.4", "v0.3.3"));
    }

    #[test]
    fn desktop_selector_skips_android_only_draft_prerelease_and_beta() {
        let releases = vec![
            release("android-v0.1.3", false, false, &["yt-rust-android-0.1.3.apk"]),
            release("v0.5.0-draft", true, false, &["yt-rust-windows-x86_64.zip"]),
            release("v0.5.0-rc1", false, true, &["yt-rust-windows-x86_64.zip"]),
            release("beta", false, false, &["yt-rust-windows-x86_64.zip"]),
            release("v0.4.2", false, false, &["yt-rust-android-0.1.4.apk"]),
            release("v0.4.1", false, false, &["yt-rust-windows-x86_64.zip"]),
            release("v0.4.0", false, false, &["yt-rust-windows-x86_64.zip"]),
        ];

        let picked = pick_latest_desktop_release_with(&releases, |assets| {
            assets.iter().any(|a| a.name.contains("windows-x86_64.zip"))
        })
        .expect("should pick desktop release");

        assert_eq!(picked.tag_name, "v0.4.1");
    }

    #[test]
    fn desktop_selector_prefers_highest_semver_even_if_out_of_order() {
        let releases = vec![
            release("v0.4.0", false, false, &["yt-rust-linux-x86_64.tar.gz"]),
            release("v0.4.2", false, false, &["yt-rust-linux-x86_64.tar.gz"]),
            release("v0.4.1", false, false, &["yt-rust-linux-x86_64.tar.gz"]),
        ];

        let picked = pick_latest_desktop_release_with(&releases, |assets| {
            assets.iter().any(|a| a.name.contains("linux"))
        })
        .expect("should pick highest desktop release");

        assert_eq!(picked.tag_name, "v0.4.2");
    }

    #[test]
    fn desktop_selector_skips_android_prefix_even_with_desktop_asset() {
        let releases = vec![
            release("android-v0.1.5", false, false, &["yt-rust-windows-x86_64.zip"]),
            release("v0.4.0", false, false, &["yt-rust-windows-x86_64.zip"]),
        ];

        let picked = pick_latest_desktop_release_with(&releases, |assets| {
            assets.iter().any(|a| a.name.contains("windows-x86_64.zip"))
        })
        .expect("should skip android-* tag");

        assert_eq!(picked.tag_name, "v0.4.0");
    }
}
