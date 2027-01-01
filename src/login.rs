use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Arc;

use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::run_return::EventLoopExtRunReturn;
use tao::window::WindowBuilder;
use wry::{PageLoadEvent, WebContext, WebViewBuilder};

pub const FLAG: &str = "--login";
const CHOOSE_ARG: &str = "--choose-account";
const START_URL: &str = "https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fwww.youtube.com%2F";
const CHOOSE_URL: &str = "https://accounts.google.com/AccountChooser?service=youtube&continue=https%3A%2F%2Fwww.youtube.com%2F";
const HOME_URL: &str = "https://www.youtube.com/";

pub enum Outcome {
    Cookie {
        cookie: String,
        session_index: u32,
        delegated_session_id: Option<String>,
    },
    Cancelled,
    Failed(String),
}

enum LoginEvent {
    PageLoaded,
    SessionContext {
        session_index: u32,
        delegated_session_id: Option<String>,
    },
}

pub fn spawn(profile_dir: PathBuf, choose_account: bool, done: impl FnOnce(Outcome) + Send + 'static) {
    std::thread::Builder::new()
        .name("yt-rust-login".into())
        .spawn(move || {
            let res = std::env::current_exe().and_then(|exe| {
                let mut cmd = std::process::Command::new(exe);
                cmd.arg(FLAG).arg(&profile_dir);
                if choose_account {
                    cmd.arg(CHOOSE_ARG);
                }
                cmd.stdin(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .output()
            });
            done(match res {
                Err(e) => Outcome::Failed(format!("Could not start login window: {e}")),
                Ok(out) => {
                    let text = String::from_utf8_lossy(&out.stdout);
                    let line = text.lines().last().unwrap_or_default();
                    if let Some(rest) = line.strip_prefix("cookie_ctx ") {
                        let mut parts = rest.splitn(3, ' ');
                        match (parts.next(), parts.next(), parts.next()) {
                            (Some(idx_str), Some(page_str), Some(c)) => match idx_str.parse::<u32>() {
                                Ok(session_index) => Outcome::Cookie {
                                    cookie: c.to_owned(),
                                    session_index,
                                    delegated_session_id: (page_str != "-" && !page_str.is_empty())
                                        .then(|| page_str.to_owned()),
                                },
                                Err(_) => Outcome::Failed("Malformed cookie_ctx output".to_owned()),
                            },
                            _ => Outcome::Failed("Malformed cookie_ctx output".to_owned()),
                        }
                    } else if let Some(rest) = line.strip_prefix("cookie_idx ") {
                        match rest
                            .split_once(' ')
                            .and_then(|(idx_str, c)| Some((idx_str.parse::<u32>().ok()?, c)))
                        {
                            Some((session_index, c)) => Outcome::Cookie {
                                cookie: c.to_owned(),
                                session_index,
                                delegated_session_id: None,
                            },
                            None => Outcome::Failed("Malformed cookie_idx output".to_owned()),
                        }
                    } else if let Some(c) = line.strip_prefix("cookie ") {
                        Outcome::Cookie {
                            cookie: c.to_owned(),
                            session_index: 0,
                            delegated_session_id: None,
                        }
                    } else if let Some(e) = line.strip_prefix("failed ") {
                        Outcome::Failed(e.to_owned())
                    } else if line == "cancelled" {
                        Outcome::Cancelled
                    } else {
                        Outcome::Failed(format!("Sign-in window closed ({})", out.status))
                    }
                }
            });
        })
        .expect("spawn login thread");
}

pub fn child_main(profile_dir: PathBuf) {
    let choose_account = std::env::args().any(|a| a == CHOOSE_ARG);
    match run(profile_dir, choose_account) {
        Ok(Outcome::Cookie {
            cookie,
            session_index,
            delegated_session_id,
        }) => {
            let page_id = delegated_session_id
                .as_deref()
                .filter(|s| !s.is_empty() && !s.contains(' '))
                .unwrap_or("-");
            println!("cookie_ctx {session_index} {page_id} {cookie}");
        }
        Ok(Outcome::Cancelled) => println!("cancelled"),
        Ok(Outcome::Failed(e)) => println!("failed {e}"),
        Err(e) => println!("failed {e:#}"),
    }
}

pub fn forget(profile_dir: &Path) {
    for _ in 0..10 {
        match std::fs::remove_dir_all(profile_dir) {
            Ok(()) => return,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(400)),
        }
    }
}

fn parse_authuser(raw_url: &str) -> Option<u32> {
    url::Url::parse(raw_url).ok().and_then(|u| {
        u.query_pairs()
            .find(|(k, _)| k == "authuser")
            .and_then(|(_, v)| v.parse::<u32>().ok())
    })
}

fn run(profile_dir: PathBuf, choose_account: bool) -> anyhow::Result<Outcome> {
    let mut event_loop = EventLoopBuilder::<LoginEvent>::with_user_event().build();
    let window = WindowBuilder::new()
        .with_title("Sign in to YouTube — yt-rust")
        .with_inner_size(tao::dpi::LogicalSize::new(480.0, 720.0))
        .build(&event_loop)?;

    let proxy = event_loop.create_proxy();
    let cb_proxy = proxy.clone();
    let last_authuser = Arc::new(AtomicI32::new(-1));
    let handler_authuser = Arc::clone(&last_authuser);
    let mut context = WebContext::new(Some(profile_dir));
    let start_url = if choose_account { CHOOSE_URL } else { START_URL };
    let builder = WebViewBuilder::new_with_web_context(&mut context)
        .with_url(start_url)
        .with_on_page_load_handler(move |ev, url| {
            if url.starts_with(HOME_URL) {
                if let Some(idx) = parse_authuser(&url) {
                    handler_authuser.store(idx as i32, Ordering::Relaxed);
                }
                if matches!(ev, PageLoadEvent::Finished) {
                    let _ = proxy.send_event(LoginEvent::PageLoaded);
                }
            }
        });

    #[cfg(target_os = "linux")]
    let webview = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        builder.build_gtk(window.default_vbox().expect("tao vbox"))?
    };
    #[cfg(not(target_os = "linux"))]
    let webview = builder.build(&window)?;

    let mut outcome = Outcome::Cancelled;
    let mut pending_cookie: Option<String> = None;
    event_loop.run_return(|event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(LoginEvent::PageLoaded) if pending_cookie.is_none() => {
                match webview.cookies_for_url(HOME_URL) {
                    Ok(cookies) => {
                        if cookies.iter().any(|c| c.name() == "SAPISID") {
                            let joined = cookies
                                .iter()
                                .map(|c| format!("{}={}", c.name(), c.value()))
                                .collect::<Vec<_>>()
                                .join("; ");
                            let authuser = last_authuser.load(Ordering::Relaxed);
                            let fallback_idx = if authuser >= 0 { authuser as u32 } else { 0 };
                            pending_cookie = Some(joined);
                            let p = cb_proxy.clone();
                            if webview
                                .evaluate_script_with_callback(
                                    "(function(){try{var i=window.ytcfg&&ytcfg.get('SESSION_INDEX');var d=window.ytcfg&&ytcfg.get('DELEGATED_SESSION_ID');return (i!=null?String(i):'')+'|'+(d!=null?String(d):'');}catch(e){return '|';}})()",
                                    move |res| {
                                        let raw = res.trim().trim_matches('"');
                                        let (idx_s, page_s) = raw.split_once('|').unwrap_or((raw, ""));
                                        let session_index = idx_s
                                            .trim()
                                            .parse::<u32>()
                                            .unwrap_or(fallback_idx);
                                        let delegated_session_id = {
                                            let p = page_s.trim();
                                            (!p.is_empty() && p != "null" && p != "undefined" && !p.contains(' '))
                                                .then(|| p.to_owned())
                                        };
                                        let _ = p.send_event(LoginEvent::SessionContext {
                                            session_index,
                                            delegated_session_id,
                                        });
                                    },
                                )
                                .is_err()
                            {
                                if let Some(cookie) = pending_cookie.take() {
                                    outcome = Outcome::Cookie {
                                        cookie,
                                        session_index: fallback_idx,
                                        delegated_session_id: None,
                                    };
                                    *flow = ControlFlow::Exit;
                                }
                            }
                        }
                    }
                    Err(e) => {
                        outcome = Outcome::Failed(format!("Could not read cookies: {e}"));
                        *flow = ControlFlow::Exit;
                    }
                }
            }
            Event::UserEvent(LoginEvent::SessionContext {
                session_index,
                delegated_session_id,
            }) => {
                if let Some(cookie) = pending_cookie.take() {
                    outcome = Outcome::Cookie {
                        cookie,
                        session_index,
                        delegated_session_id,
                    };
                    *flow = ControlFlow::Exit;
                }
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *flow = ControlFlow::Exit,
            _ => {}
        }
    });
    drop(webview);
    std::thread::sleep(std::time::Duration::from_millis(250));
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::parse_authuser;

    #[test]
    fn parses_authuser_query_param() {
        assert_eq!(parse_authuser("https://www.youtube.com/"), None);
        assert_eq!(parse_authuser("https://www.youtube.com/?authuser=0"), Some(0));
        assert_eq!(parse_authuser("https://www.youtube.com/?pli=1&authuser=1"), Some(1));
        assert_eq!(parse_authuser("https://www.youtube.com/?authuser=2&feature=youtu.be"), Some(2));
        assert_eq!(parse_authuser("https://www.youtube.com/?authuser=abc"), None);
    }
}
