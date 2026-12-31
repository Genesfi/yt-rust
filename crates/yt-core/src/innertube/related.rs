use crate::model::VideoItem;
use std::cmp::Reverse;
use std::collections::HashSet;
use unicode_general_category::{GeneralCategory, get_general_category};

const FORMAT_LABELS: &[&str] = &[
    "full",
    "podcast",
    "official",
    "video",
    "live",
    "stream",
    "streaming",
    "hd",
    "4k",
    "1080p",
    "episode",
    "ep",
    "part",
];
const FILLER: &[&str] = &[
    "a", "an", "the", "in", "with", "for", "to", "on", "and", "how", "this", "is", "di", "yang",
    "dan", "dari", "ini", "ke", "untuk", "dengan", "kita", "saya", "cara", "akhirnya", "setelah",
    "kembali", "bermain", "banget", "lagi", "baru", "new",
];

// Brackets often contain the game or series. Keep the contents, product
// names such as C++ and version numbers, but drop presentation labels.
fn words(title: &str) -> impl Iterator<Item = &str> {
    title
        .split(|c: char| {
            !c.is_alphanumeric()
                && !matches!(c, '#' | '+' | '.')
                && !matches!(
                    get_general_category(c),
                    GeneralCategory::NonspacingMark
                        | GeneralCategory::SpacingMark
                        | GeneralCategory::EnclosingMark
                )
        })
        .map(|w| w.trim_start_matches('.'))
        .filter(|w| !w.starts_with('#') && w.chars().any(char::is_alphanumeric))
        .filter(|w| !FORMAT_LABELS.contains(&w.to_ascii_lowercase().as_str()))
}

pub fn extract_related_topic_query(title: &str, channel: &str) -> String {
    const LIMIT: usize = 12;
    let mut terms = Vec::new();
    let mut depth = 0usize;
    // Each chunk ends with a delimiter, so its words use the preceding depth.
    for chunk in title.split_inclusive(['[', ']', '(', ')', '【', '】', '（', '）']) {
        terms.extend(words(chunk).map(|word| (word, depth > 0)));
        match chunk.chars().next_back() {
            Some('[' | '(' | '【' | '（') => depth += 1,
            Some(']' | ')' | '】' | '）') => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    if terms.len() > 7 {
        terms.retain(|(word, subject)| {
            *subject || !FILLER.contains(&word.to_ascii_lowercase().as_str())
        });
    }
    if terms.is_empty() {
        return channel.trim().to_owned();
    }
    let mut indices: Vec<_> = (0..terms.len()).collect();
    if terms.len() > LIMIT {
        // Reserve both ends, then bracketed subjects, then fill from both
        // edges. Restore title order before sending the query to search.
        indices.sort_by_key(|&i| {
            let edge = i.min(terms.len() - 1 - i);
            if edge == 0 {
                0
            } else if terms[i].1 {
                1
            } else {
                edge + 1
            }
        });
        indices.truncate(LIMIT);
        indices.sort_unstable();
    }
    indices
        .into_iter()
        .map(|i| terms[i].0)
        .collect::<Vec<_>>()
        .join(" ")
}

fn keywords(title: &str) -> Vec<String> {
    words(title)
        .map(|s| s.trim_end_matches('.').to_lowercase())
        .filter(|s| {
            !FILLER.contains(&s.as_str()) && !matches!(s.as_str(), "of" | "tutorial" | "tips")
        })
        .collect()
}

/// Stable ties retain YouTube's order. Match adjacent terms first, then
/// distinct terms. Channel and watch progress only break topical ties.
pub fn rank_related(items: &mut [VideoItem], title: &str, channel: &str) {
    let topic = keywords(title);
    let terms: HashSet<_> = topic
        .iter()
        .filter(|t| t.chars().any(char::is_alphabetic))
        .collect();
    if terms.is_empty() {
        return;
    }
    let channel = channel.trim();
    items.sort_by_cached_key(|item| {
        let candidate = keywords(&item.title);
        let shared: HashSet<_> = candidate.iter().filter(|t| terms.contains(*t)).collect();
        let strong = shared.len() >= 2
            || shared
                .iter()
                .any(|t| t.chars().count() >= 5 || !t.is_ascii());
        if !strong {
            return Reverse((0, 0, false, false));
        }
        let pairs = candidate
            .windows(2)
            .filter(|pair| {
                pair[0] != pair[1]
                    && pair.iter().any(|t| terms.contains(t))
                    && topic.windows(2).any(|p| p == *pair)
            })
            .collect::<HashSet<_>>();
        let same_channel = !channel.is_empty()
            && channel != "Unknown"
            && item.channel.trim().eq_ignore_ascii_case(channel);
        Reverse((
            pairs.len(),
            shared.len(),
            item.watched_percent.unwrap_or(0.0) < 0.85,
            same_channel,
        ))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(title: &str) -> VideoItem {
        VideoItem {
            title: title.into(),
            ..Default::default()
        }
    }

    #[test]
    fn search_keeps_the_subject_after_long_intros_and_inside_brackets() {
        let query = extract_related_topic_query(
            "Akhirnya setelah sekian lama kita kembali bermain [Path of Exile 2] (4K) #gaming",
            "",
        );
        assert!(query.ends_with("Path of Exile 2"));
        assert!(!query.contains("4K"));
        let query = extract_related_topic_query(
            "one two three four five six seven eight nine ten eleven twelve | After Effects",
            "",
        );
        assert_eq!(query.split_whitespace().count(), 12);
        assert!(query.ends_with("After Effects"));
        assert_eq!(extract_related_topic_query("#42 🎵", "Artist"), "Artist");
        assert_eq!(
            extract_related_topic_query("【原神】 C++ (日本語)", ""),
            "原神 C++ 日本語"
        );
    }

    #[test]
    fn long_search_keeps_middle_subject_and_both_ends() {
        let title = "Exploring secret mechanics during another weekend [Path of Exile 2] challenge highlights versus bosses using builds";
        let query = extract_related_topic_query(title, "");
        assert!(query.contains("Path of Exile 2"), "{query}");
        assert!(query.starts_with("Exploring secret"));
        assert!(query.ends_with("using builds"));
        let nested = title.replace("[Path of Exile 2]", "【(The Last of Us)】");
        assert!(extract_related_topic_query(&nested, "").contains("The Last of Us"));
        assert_eq!(query.split_whitespace().count(), 12);
    }

    #[test]
    fn marks_stay_with_their_words_in_queries_and_ranking() {
        for word in ["हिन्दी", "การเรียนรู้ภาษาไทย", "cafe\u{301}ine", "a\u{20dd}b"]
        {
            assert_eq!(extract_related_topic_query(word, ""), word);
            assert_eq!(keywords(word), [word]);
        }
    }

    #[test]
    fn watched_phrase_still_beats_an_unrelated_unwatched_video() {
        let mut items = [item("Morning news"), item("After Effects masks")];
        items[1].watched_percent = Some(0.95);
        rank_related(&mut items, "After Effects tutorial", "");
        assert_eq!(items[0].title, "After Effects masks");
    }

    #[test]
    fn phrases_beat_repetition_and_same_channel_off_topic_items() {
        let mut items = [
            item("Other game 2"),
            item("Exile exile exile"),
            item("Path of Exile 1"),
            item("Build PATH OF EXILE 2"),
        ];
        items[0].channel = "Streamer".into();
        rank_related(
            &mut items,
            "Balas dendam untuk BELAJAR | Path of Exile 2 #14",
            "Streamer",
        );
        assert_eq!(
            items.map(|v| v.title),
            [
                "Build PATH OF EXILE 2",
                "Path of Exile 1",
                "Exile exile exile",
                "Other game 2"
            ]
        );
    }

    #[test]
    fn progress_and_channel_only_break_topical_ties() {
        let mut items = [
            item("After Effects A"),
            item("After Effects B"),
            item("After Effects C"),
            item("After Effects D"),
        ];
        items[0].watched_percent = Some(0.95);
        items[2].channel = "Studio".into();
        rank_related(&mut items, "Tutorial After Effects", "studio");
        assert_eq!(
            items.map(|v| v.title),
            [
                "After Effects C",
                "After Effects B",
                "After Effects D",
                "After Effects A"
            ]
        );
    }

    #[test]
    fn weak_evidence_preserves_order() {
        for title in ["", "LIVE #123", "Tutorial 2026", "AI"] {
            let mut items = [item("Music"), item("AI tutorial 2026")];
            items[1].channel = "Studio".into();
            rank_related(&mut items, title, "Studio");
            assert_eq!(items[0].title, "Music");
        }
    }

    #[tokio::test]
    async fn empty_query_keeps_unique_base_videos_and_excludes_current_video() {
        let video = |id: &str| VideoItem {
            id: id.into(),
            ..Default::default()
        };
        let base = [
            video("current"),
            video("first"),
            video("first"),
            video("second"),
        ];
        let items = crate::innertube::resolve_related_chip_fallback(
            &reqwest::Client::new(),
            &crate::innertube::WebConfig::default(),
            None,
            "current",
            crate::model::UpNextFilterMode::Related,
            "",
            "",
            &base,
            &[],
        )
        .await;
        assert_eq!(
            items.iter().map(|v| v.id.as_str()).collect::<Vec<_>>(),
            ["first", "second"]
        );
    }
}
