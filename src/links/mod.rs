//! Strictly separate links the player understands from ordinary browser navigation.
use url::Url;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Target {
    Video(String, Option<u32>),
    Short(String),
    Playlist(String),
    Channel(String),
}

#[derive(Debug, PartialEq)]
enum Route {
    Player(Target),
    Browser(Url),
}

fn timestamp(raw: &str) -> Option<u32> {
    if let Ok(seconds) = raw.parse::<u32>() {
        return Some(seconds);
    }
    let mut total = 0u32;
    let mut rest = raw;
    for (unit, scale) in [('h', 3600), ('m', 60), ('s', 1)] {
        if let Some((digits, tail)) = rest.split_once(unit) {
            total = total.checked_add(digits.parse::<u32>().ok()?.checked_mul(scale)?)?;
            rest = tail;
        }
    }
    (!raw.is_empty() && rest.is_empty()).then_some(total)
}

fn identifier(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn youtube(url: &Url) -> Option<Target> {
    if url.port().is_some() || !url.username().is_empty() || url.password().is_some() {
        return None;
    }
    let param = |key| {
        url.query_pairs()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.into_owned())
    };
    let video = |id: &str| {
        let t = param("t")
            .or_else(|| param("start"))
            .and_then(|s| timestamp(&s));
        (id.len() == 11 && identifier(id)).then(|| Target::Video(id.into(), t))
    };
    let path = url.path().strip_prefix('/')?.trim_end_matches('/');
    match url.host_str()? {
        "youtu.be" => return video(path),
        "youtube.com" | "www.youtube.com" | "m.youtube.com" => {}
        _ => return None,
    }
    match path {
        "watch" if param("v").is_some() => video(&param("v")?),
        "playlist" | "watch" => param("list")
            .filter(|id| identifier(id))
            .map(Target::Playlist),
        _ => {
            let (kind, id) = path.split_once('/')?;
            match kind {
                "live" | "embed" => video(id),
                "shorts" if id.len() == 11 && identifier(id) => Some(Target::Short(id.into())),
                "channel" if id.len() == 24 && id.starts_with("UC") && identifier(id) => {
                    Some(Target::Channel(id.into()))
                }
                _ => None,
            }
        }
    }
}

fn route(raw: &str) -> Option<Route> {
    if raw.len() > 32768 || raw.chars().any(char::is_control) {
        return None;
    }
    let mut url = Url::parse(raw).ok()?;
    let custom = url.scheme() == "ytrust";
    if custom {
        if url.host_str() != Some("open") {
            return None;
        }
        let (_, inner) = url.query_pairs().find(|(k, _)| k == "url")?;
        url = Url::parse(&inner).ok()?;
    }
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    // Never allow the custom protocol to launch arbitrary websites or local programs.
    match youtube(&url) {
        Some(target) => Some(Route::Player(target)),
        None if !custom => Some(Route::Browser(url)),
        None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn routes_video_variants_and_timestamps() {
        for raw in [
            "https://www.youtube.com/watch?v=abcdefghijk&t=1m23s&si=unused",
            "https://youtu.be/abcdefghijk?t=83",
            "http://m.youtube.com/live/abcdefghijk?start=83",
            "https://youtube.com/embed/abcdefghijk?start=83",
            "ytrust://open?url=https%3A%2F%2Fyoutu.be%2Fabcdefghijk%3Ft%3D83",
        ] {
            assert_eq!(
                route(raw),
                Some(Route::Player(Target::Video("abcdefghijk".into(), Some(83))))
            );
        }
        assert_eq!(timestamp("2h3m4s"), Some(7384));
        assert_eq!(timestamp("999999999h"), None);
        assert_eq!(timestamp("1m2x"), None);
    }

    #[test]
    fn routes_short_playlist_and_channel() {
        for (path, expected) in [
            (
                "shorts/abc_DEF-123?si=a",
                Target::Short("abc_DEF-123".into()),
            ),
            ("playlist?list=PLabc", Target::Playlist("PLabc".into())),
            (
                "channel/UCabcdefghijklmnopqrstuv",
                Target::Channel("UCabcdefghijklmnopqrstuv".into()),
            ),
        ] {
            assert_eq!(
                route(&format!("https://youtube.com/{path}")),
                Some(Route::Player(expected))
            );
        }
    }

    #[test]
    fn leaves_unhandled_web_links_in_the_browser() {
        for raw in [
            "https://example.org/?next=youtube.com",
            "https://youtube.com.example.org/watch?v=abcdefghijk",
            "https://youtube.com@example.org/watch?v=abcdefghijk",
            "https://youtube.com/watch?v=bad%26other",
            "https://youtu.be/abcdefghijk/other",
            "https://accounts.google.com/",
            "https://youtube.com/feed/subscriptions",
        ] {
            assert_eq!(route(raw), Some(Route::Browser(Url::parse(raw).unwrap())));
        }
    }

    #[test]
    fn rejects_non_web_and_nested_protocols() {
        for raw in [
            "file:///C:/temp",
            "--help",
            "javascript:alert(1)",
            "ytrust://open?url=file:///a",
            "ytrust://open?url=https://example.org",
            "ytrust://open?url=ytrust://open",
            "https://youtu.be/abcdefghijk\n--arg",
        ] {
            assert_eq!(route(raw), None);
        }
    }
}
