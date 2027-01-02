//! Per-user registration. Windows owns the defaults, including the user's choice to undo them.
use super::{Route, Target, route};
use std::{
    path::PathBuf,
    process::Command,
    ptr::{null, null_mut},
};
use windows_registry::{CURRENT_USER as USER, LOCAL_MACHINE as MACHINE};
use windows_sys::Win32::{
    System::DataExchange::COPYDATASTRUCT,
    UI::{Shell::*, WindowsAndMessaging::*},
};

pub const BOOKMARKLET: &str = "javascript:(()=>{if(['youtube.com','www.youtube.com','m.youtube.com','youtu.be'].includes(location.hostname))location.href='ytrust://open?url='+encodeURIComponent(location.href)})()";
pub const DEFAULT_APPS_URI: &str =
    "ms-settings:defaultapps?registeredAppUser=YT-Rust%20Links";

const APP: &str = "YT-Rust Links";
const CLIENT: &str = r"Software\Clients\StartMenuInternet\YTRustLinks";
const CAPABILITIES: &str = r"Software\Clients\StartMenuInternet\YTRustLinks\Capabilities";
const REGISTERED: &str = r"Software\RegisteredApplications";
const PROG_ID: &str = "YTRust.Link";
const KEYS: [&str; 3] = [
    r"Software\Classes\YTRust.Link",
    r"Software\Classes\ytrust",
    CLIENT,
];
const OWNER: &str = "YTRustLinkOwner";

fn check_ownership() -> anyhow::Result<()> {
    for path in KEYS {
        if let Ok(key) = USER.open(path) {
            anyhow::ensure!(
                key.get_string(OWNER)?.eq(APP),
                "Another app owns this registration"
            );
        }
    }
    if let Ok(value) = USER.open(REGISTERED).and_then(|k| k.get_string(APP)) {
        anyhow::ensure!(value == CAPABILITIES, "Another app owns this registration");
    }
    Ok(())
}
const BROWSERS: &[(&str, &str, &str)] = &[
    ("chrome.exe", "Google Chrome", r"Google\Chrome\Application"),
    (
        "msedge.exe",
        "Microsoft Edge",
        r"Microsoft\Edge\Application",
    ),
    ("firefox.exe", "Mozilla Firefox", "Mozilla Firefox"),
    (
        "brave.exe",
        "Brave",
        r"BraveSoftware\Brave-Browser\Application",
    ),
    ("vivaldi.exe", "Vivaldi", r"Vivaldi\Application"),
    ("opera.exe", "Opera", r"Programs\Opera"),
];

fn browser(exe: &str) -> Option<PathBuf> {
    let &(_, _, dir) = BROWSERS.iter().find(|(name, _, _)| *name == exe)?;
    let key = format!(r"Software\Microsoft\Windows\CurrentVersion\App Paths\{exe}");
    let app_paths = [USER, MACHINE].into_iter().filter_map(|root| {
        let value = root.open(&key).ok()?.get_string("").ok()?;
        Some(PathBuf::from(value.trim_matches('"')))
    });
    let common = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(|root| PathBuf::from(root).join(dir).join(exe));
    app_paths.chain(common).find(|p| {
        p.is_absolute() && p.file_name().is_some_and(|s| s.eq_ignore_ascii_case(exe)) && p.is_file()
    })
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn association(protocol: &str, field: ASSOCSTR) -> Option<String> {
    let mut buf = vec![0u16; 32768];
    let mut n = buf.len() as u32;
    // SAFETY: all pointers remain valid for the duration of this synchronous call.
    let hr = unsafe {
        AssocQueryStringW(
            ASSOCF_IS_PROTOCOL,
            field,
            wide(protocol).as_ptr(),
            null(),
            buf.as_mut_ptr(),
            &mut n,
        )
    };
    (hr == 0 && n > 0).then(|| String::from_utf16_lossy(&buf[..n as usize - 1]))
}

fn notify_shell() {
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, null(), null()) }
}

fn configured_browser() -> Option<String> {
    USER.open(CLIENT).ok()?.get_string("Browser").ok()
}

pub struct Integration {
    pub choices: Vec<(String, String)>,
    pub selected: String,
    pub new_tab: bool,
    pub registered: bool,
    pub http_active: bool,
    pub https_active: bool,
    pub last_checked_at: Option<std::time::Instant>,
}

fn write_exe_paths(exe: &str) -> anyhow::Result<()> {
    let icon = format!(r#""{exe}",0"#);
    let cmd = format!(r#""{exe}" --open-link "%1""#);
    let client = USER.create(CLIENT)?;
    client.set_string(OWNER, APP)?;
    client.set_string("", APP)?;
    client.create("DefaultIcon")?.set_string("", &icon)?;
    client
        .create(r"shell\open\command")?
        .set_string("", format!(r#""{exe}""#))?;
    for path in &KEYS[..2] {
        let key = USER.create(*path)?;
        key.set_string(OWNER, APP)?;
        key.set_string("", "URL:YT-Rust Links")?;
        key.set_string("URL Protocol", "")?;
        key.create("DefaultIcon")?.set_string("", &icon)?;
        key.create(r"shell\open\command")?.set_string("", &cmd)?;
    }
    USER.create(CAPABILITIES)?
        .set_string("ApplicationIcon", &icon)?;
    Ok(())
}

/// When the user moves or upgrades the portable EXE, refresh the registered
/// command and icon paths automatically while preserving browser preferences.
pub fn refresh_exe_if_moved() {
    let registered = USER
        .open(REGISTERED)
        .and_then(|k| k.get_string(APP))
        .ok()
        .as_deref()
        == Some(CAPABILITIES);
    if !registered {
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(exe) = exe.to_str() else {
        return;
    };
    let expected_client = format!(r#""{exe}""#);
    let expected_cmd = format!(r#""{exe}" --open-link "%1""#);
    let read_cmd = |path: &str| {
        USER.open(format!(r"{path}\shell\open\command"))
            .and_then(|k| k.get_string(""))
            .ok()
    };
    if read_cmd(CLIENT).as_deref() == Some(expected_client.as_str())
        && read_cmd(KEYS[0]).as_deref() == Some(expected_cmd.as_str())
        && read_cmd(KEYS[1]).as_deref() == Some(expected_cmd.as_str())
    {
        return;
    }
    if let Err(err) = check_ownership().and_then(|()| write_exe_paths(exe)) {
        log::warn!("Failed to refresh Windows link handler path: {err}");
        return;
    }
    notify_shell();
    log::info!("Refreshed Windows link handler path to {exe}");
}

/// Open Windows Settings → Default apps via ShellExecuteW so query-parameterized
/// `ms-settings:` URIs are not rejected by `explorer.exe` (which falls back to Documents).
pub fn open_default_apps() -> bool {
    let verb = wide("open");
    let uri = wide(DEFAULT_APPS_URI);
    // SAFETY: all pointers remain valid for the duration of this synchronous call.
    let res = unsafe {
        ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            uri.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    let ok = (res as isize) > 32;
    if !ok {
        log::warn!(
            "ShellExecuteW failed for {DEFAULT_APPS_URI} (code={})",
            res as isize
        );
    }
    ok
}

impl Integration {
    pub fn load() -> Self {
        let choices: Vec<_> = BROWSERS
            .iter()
            .filter(|(name, _, _)| browser(name).is_some())
            .map(|(name, label, _)| (name.to_string(), label.to_string()))
            .collect();
        let saved_browser = configured_browser();
        let preferred = saved_browser.clone().or_else(|| {
            let path = PathBuf::from(association("https", ASSOCSTR_EXECUTABLE)?);
            Some(path.file_name()?.to_str()?.to_ascii_lowercase())
        });
        let selected = preferred
            .filter(|s| choices.iter().any(|(key, _)| key == s))
            .or_else(|| choices.first().map(|(key, _)| key.clone()))
            .unwrap_or_default();
        let mut this = Self {
            choices,
            selected,
            new_tab: new_tab(),
            registered: false,
            http_active: false,
            https_active: false,
            last_checked_at: None,
        };
        this.refresh_status();
        if this.registered
            && !this.selected.is_empty()
            && saved_browser.as_deref() != Some(this.selected.as_str())
        {
            // Keep open_browser() aligned with the validated fallback displayed in Settings.
            if let Err(err) = this.save_prefs() {
                log::warn!("Failed to persist fallback forwarding browser: {err}");
            }
        }
        this
    }

    pub fn refresh_status(&mut self) {
        self.registered = USER
            .open(REGISTERED)
            .and_then(|k| k.get_string(APP))
            .ok()
            .as_deref()
            == Some(CAPABILITIES);
        self.http_active = handles_http();
        self.https_active = handles_https();
        self.last_checked_at = Some(std::time::Instant::now());
    }

    pub fn save_prefs(&self) -> anyhow::Result<()> {
        if !self.registered {
            return Ok(());
        }
        anyhow::ensure!(browser(&self.selected).is_some(), "Browser unavailable");
        check_ownership()?;
        let client = USER.create(CLIENT)?;
        client.set_string(OWNER, APP)?;
        client.set_string("Browser", &self.selected)?;
        client.set_u32("NewTab", self.new_tab.into())?;
        Ok(())
    }

    pub fn register(&mut self) -> anyhow::Result<()> {
        anyhow::ensure!(browser(&self.selected).is_some(), "Browser unavailable");
        let exe = std::env::current_exe()?;
        let exe = exe
            .to_str()
            .ok_or_else(|| anyhow::anyhow!("Invalid executable path"))?;
        check_ownership()?;
        write_exe_paths(exe)?;
        let client = USER.create(CLIENT)?;
        client.set_string("Browser", &self.selected)?;
        client.set_u32("NewTab", self.new_tab.into())?;
        let caps = USER.create(CAPABILITIES)?;
        caps.set_string("ApplicationName", APP)?;
        caps.set_string(
            "ApplicationDescription",
            "Open YouTube links in YT-Rust and other websites in your chosen browser.",
        )?;
        let urls = caps.create("URLAssociations")?;
        for scheme in ["http", "https"] {
            urls.set_string(scheme, PROG_ID)?;
        }
        USER.create(REGISTERED)?.set_string(APP, CAPABILITIES)?;
        notify_shell();
        self.refresh_status();
        Ok(())
    }

    pub fn unregister(&mut self) -> anyhow::Result<bool> {
        // Keep a working browser handler until the user changes both protocols back.
        for scheme in ["https", "http"] {
            if association(scheme, ASSOCSTR_PROGID).is_none_or(|s| s.eq_ignore_ascii_case(PROG_ID))
            {
                self.refresh_status();
                return Ok(false);
            }
        }
        check_ownership()?;
        for path in KEYS {
            if USER.open(path).is_ok() {
                USER.remove_tree(path)?;
            }
        }
        USER.create(REGISTERED)?.remove_value(APP)?;
        notify_shell();
        self.refresh_status();
        Ok(true)
    }
}

pub fn new_tab() -> bool {
    USER.open(CLIENT)
        .and_then(|k| k.get_u32("NewTab"))
        .unwrap_or(1)
        != 0
}

const TAG: usize = 0x59544c31;
pub fn window_title() -> Vec<u16> {
    // Separate portable copies, including test builds, should not receive one another's links.
    wide(&format!(
        "YT-Rust Links {}",
        std::env::current_exe().unwrap_or_default().display()
    ))
}

fn forward(raw: &str) -> anyhow::Result<bool> {
    // SAFETY: Windows copies the packet during SendMessageTimeoutW. Both buffers live
    // until it returns. Look up only our message-only tray window in this desktop.
    unsafe {
        let hwnd = FindWindowExW(
            HWND_MESSAGE,
            null_mut(),
            wide("yt_rust_tray_wnd").as_ptr(),
            window_title().as_ptr(),
        );
        if hwnd.is_null() {
            return Ok(false);
        }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid != 0 {
            AllowSetForegroundWindow(pid);
        }
        let data = COPYDATASTRUCT {
            dwData: TAG,
            cbData: raw.len() as u32,
            lpData: raw.as_ptr().cast_mut().cast(),
        };
        let mut accepted = 0;
        let sent = SendMessageTimeoutW(
            hwnd,
            WM_COPYDATA,
            0,
            (&data as *const COPYDATASTRUCT) as isize,
            SMTO_ABORTIFHUNG,
            3000,
            &mut accepted,
        );
        anyhow::ensure!(
            sent != 0 && accepted == 1,
            "YT-Rust did not accept the link"
        );
        Ok(true)
    }
}

/// # Safety
/// Only call from the receiving window procedure while processing WM_COPYDATA.
pub unsafe fn receive(lp: isize) -> Option<Target> {
    let data = unsafe { (lp as *const COPYDATASTRUCT).as_ref()? };
    if data.dwData != TAG || data.lpData.is_null() || !(1..=32768).contains(&data.cbData) {
        return None;
    }
    let bytes =
        unsafe { std::slice::from_raw_parts(data.lpData.cast::<u8>(), data.cbData as usize) };
    match route(std::str::from_utf8(bytes).ok()?)? {
        Route::Player(target) => Some(target),
        Route::Browser(_) => None,
    }
}

// Explicit "Open in browser" actions must not go through the HTTP handler again.
pub fn handles_http() -> bool {
    association("http", ASSOCSTR_PROGID).is_some_and(|s| s.eq_ignore_ascii_case(PROG_ID))
}

pub fn handles_https() -> bool {
    association("https", ASSOCSTR_PROGID).is_some_and(|s| s.eq_ignore_ascii_case(PROG_ID))
}

pub fn open_browser(raw: &str) -> anyhow::Result<()> {
    let url = url::Url::parse(raw)?;
    anyhow::ensure!(matches!(url.scheme(), "https" | "http"), "Unsupported link");
    let name = configured_browser()
        .ok_or_else(|| anyhow::anyhow!("Choose a browser in YT-Rust settings"))?;
    let path = browser(&name).ok_or_else(|| anyhow::anyhow!("Selected browser is unavailable"))?;
    Command::new(path).arg(url.as_str()).spawn()?;
    Ok(())
}

pub fn dispatch(raw: &str) -> anyhow::Result<Option<Target>> {
    match route(raw) {
        Some(Route::Player(target)) => {
            // Only pass the typed destination, never share tokens or referral parameters.
            let link = match &target {
                Target::Video(id, Some(t)) => format!("https://youtu.be/{id}?t={t}"),
                Target::Video(id, None) => format!("https://youtu.be/{id}"),
                Target::Short(id) => format!("https://youtube.com/shorts/{id}"),
                Target::Playlist(id) => format!("https://youtube.com/playlist?list={id}"),
                Target::Channel(id) => format!("https://youtube.com/channel/{id}"),
            };
            Ok((!forward(&link)?).then_some(target))
        }
        Some(Route::Browser(url)) => {
            open_browser(url.as_str())?;
            Ok(None)
        }
        None => anyhow::bail!("Unsupported link"),
    }
}

pub fn show_error(err: &anyhow::Error) {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(&err.to_string()).as_ptr(),
            wide(APP).as_ptr(),
            MB_ICONERROR,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incoming_packets_cannot_launch_other_apps() {
        let mut packet = COPYDATASTRUCT {
            dwData: TAG,
            ..Default::default()
        };
        for (url, accept) in [
            ("https://youtu.be/abcdef12345", true),
            ("https://example.com/", false),
            ("file:///C:/test", false),
        ] {
            packet.cbData = url.len() as u32;
            packet.lpData = url.as_ptr().cast_mut().cast();
            let ptr = (&packet as *const COPYDATASTRUCT) as isize;
            assert_eq!(unsafe { receive(ptr) }.is_some(), accept);
        }
        packet.cbData = u32::MAX;
        assert!(unsafe { receive((&packet as *const COPYDATASTRUCT) as isize) }.is_none());
        assert!(browser("cmd.exe").is_none());
    }
}
