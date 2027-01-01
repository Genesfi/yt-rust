//! Channel ordering is separate from YouTube's audience filter chips.
use crate::model::{FeedChip, VideoItem};
use crate::{i18n, theme, theme::icon};
use egui::{Color32, RichText};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Order {
    #[default]
    Latest,
    Oldest,
    Most,
    Least,
}

impl Order {
    fn from_chip(title: &str) -> Option<Self> {
        match title.trim().to_ascii_lowercase().as_str() {
            "latest" | "newest" | "most recent" | "terbaru" => Some(Self::Latest),
            "oldest" | "terlama" => Some(Self::Oldest),
            "popular" | "most popular" | "most viewed" | "populer" | "terpopuler" => {
                Some(Self::Most)
            }
            "least popular" | "least viewed" => Some(Self::Least),
            _ => None,
        }
    }

    fn label(self) -> &'static str {
        i18n::t(match self {
            Self::Latest => "pages.channel.newest",
            Self::Oldest => "pages.channel.oldest",
            Self::Most => "pages.channel.most_views",
            Self::Least => "pages.channel.least_views",
        })
    }

    fn sort(self, items: &mut [VideoItem]) {
        items.sort_by_cached_key(|item| {
            let value = match self {
                Self::Most | Self::Least => views(&item.views_text),
                Self::Latest | Self::Oldest => upload_age(&item.published_text),
            };
            // Stable ties preserve YouTube ordering. Missing counts are not zero views.
            let key = value.map(|n| match self {
                Self::Most | Self::Oldest => u64::MAX - n,
                _ => n,
            });
            (key.is_none(), key)
        });
    }
}

fn upload_age(raw: &str) -> Option<u64> {
    // Lockup cards sometimes use compact forms such as "2mo ago".
    for word in raw.split_whitespace() {
        let Some(i) = word.find(|c: char| !c.is_ascii_digit()) else {
            continue;
        };
        let Ok(n) = word[..i].parse::<u64>() else {
            continue;
        };
        let scale = match &word[i..] {
            "s" => 0,
            "m" | "min" => 1,
            "h" => 60,
            "d" => 1440,
            "w" => 7 * 1440,
            "mo" => 30 * 1440,
            "y" => 365 * 1440,
            _ => continue,
        };
        return n.checked_mul(scale);
    }
    crate::innertube::publish_age_minutes(raw)
}

fn views(raw: &str) -> Option<u64> {
    let text = raw
        .trim()
        .trim_matches(['\u{200e}', '\u{200f}'])
        .to_ascii_lowercase();
    if text.starts_with("no views") || text.starts_with("belum ditonton") {
        return Some(0);
    }
    let end = text
        .find(|c: char| !c.is_ascii_digit() && c != ',' && c != '.')
        .unwrap_or(text.len());
    let (number, tail) = text.split_at(end);
    let unit = tail.split_whitespace().next().unwrap_or("");
    let multiplier = match unit {
        "k" | "rb" | "ribu" => 1_000,
        "m" if tail.contains("ditonton") => 1_000_000_000,
        "m" | "jt" | "juta" => 1_000_000,
        "b" | "miliar" => 1_000_000_000,
        _ => 1,
    };
    if multiplier == 1 {
        number.replace([',', '.'], "").parse().ok()
    } else {
        let n = number.replace(',', ".").parse::<f64>().ok()?;
        Some((n * multiplier as f64).round() as u64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ChannelAction {
    Chip(usize),
    ResetAudience,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Audience {
    Members,
    Public,
}

fn audience(title: &str) -> Option<Audience> {
    match title.trim().to_ascii_lowercase().as_str() {
        "members" | "member" | "members only" | "members-only" | "khusus pelanggan"
        | "khusus anggota" | "khusus member" => Some(Audience::Members),
        "public" | "publik" => Some(Audience::Public),
        _ => None,
    }
}

fn all(title: &str) -> bool {
    title.trim().eq_ignore_ascii_case("all") || title.trim().eq_ignore_ascii_case("semua")
}

// Shared by tab, search and pagination requests. Keep the counter across
// navigations, including when the same channel is opened again.
#[derive(Default)]
pub(super) struct ChannelRequests {
    sequence: u64,
    pending: Option<u64>,
    pub(super) retry: bool,
}

impl ChannelRequests {
    pub(super) fn begin(&mut self) -> u64 {
        self.sequence = self.sequence.wrapping_add(1);
        self.pending = Some(self.sequence);
        self.retry = false;
        self.sequence
    }

    pub(super) fn loading(&self) -> bool {
        self.pending.is_some()
    }

    pub(super) fn cancel(&mut self) {
        self.pending = None;
        self.retry = false;
    }

    pub(super) fn finish(&mut self, id: u64) -> bool {
        if self.pending != Some(id) {
            return false;
        }
        self.pending = None;
        true
    }

    pub(super) fn fail(&mut self, id: u64, append: bool) -> bool {
        if !self.finish(id) {
            return false;
        }
        self.retry = append;
        true
    }
}

#[derive(Default)]
pub(super) struct ChannelSort {
    restoring: bool,
    choice: Option<Order>,
    audience: Option<Audience>,
    local: bool,
    pub load_all: bool,
}

impl ChannelSort {
    pub(super) fn apply(&self, items: &mut [VideoItem]) {
        if self.local {
            if let Some(order) = self.choice {
                order.sort(items);
            }
        }
    }

    fn current(&self, chips: &[FeedChip]) -> Order {
        self.choice
            .or_else(|| {
                chips
                    .iter()
                    .filter(|c| c.selected)
                    .find_map(|c| Order::from_chip(&c.title))
            })
            .unwrap_or_default()
    }

    fn selected_audience(&self, chips: &[FeedChip]) -> Option<Audience> {
        self.audience.or_else(|| {
            chips
                .iter()
                .filter(|c| c.selected)
                .find_map(|c| audience(&c.title))
        })
    }

    fn filter(&mut self, chips: &[FeedChip], idx: Option<usize>) -> ChannelAction {
        self.choice = Some(self.current(chips));
        self.local = true;
        self.load_all = false;
        self.restoring = idx.is_none();
        self.audience = idx.and_then(|i| audience(&chips[i].title));
        idx.map_or(ChannelAction::ResetAudience, ChannelAction::Chip)
    }

    // The unfiltered tab supplies fresh sort tokens. Consume this flag once
    // so the native response cannot trigger another request.
    pub(super) fn restore_native(&mut self, chips: &[FeedChip]) -> Option<usize> {
        if !std::mem::take(&mut self.restoring) {
            return None;
        }
        let order = self.choice?;
        let idx = self.choose(order, chips)?;
        (!chips[idx].selected).then_some(idx)
    }

    // Prefer exact server order when possible. A sort endpoint may reset
    // Members only / Public, so retain filtered results and sort them locally.
    fn choose(&mut self, order: Order, chips: &[FeedChip]) -> Option<usize> {
        let filtered = self.audience.is_some()
            || chips
                .iter()
                .any(|c| c.selected && !all(&c.title) && Order::from_chip(&c.title).is_none());
        let remote = chips.iter().position(|c| {
            !filtered
                && Order::from_chip(&c.title) == Some(order)
                && (c.params.is_some() || c.continuation.is_some())
        });
        self.choice = Some(order);
        self.local = remote.is_none();
        self.load_all = false;
        remote
    }

    pub(super) fn controls(
        &mut self,
        ui: &mut egui::Ui,
        chips: &[FeedChip],
        items: &mut [VideoItem],
        loading: bool,
        more: bool,
    ) -> Option<ChannelAction> {
        let active = self.selected_audience(chips);
        let mut clicked = None;
        let current = self.current(chips);
        let filters: Vec<_> = chips
            .iter()
            .enumerate()
            .filter(|(_, c)| !all(&c.title) && Order::from_chip(&c.title).is_none())
            .collect();
        ui.add_enabled_ui(!loading, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
                let sort_btn = ui
                    .add(
                        egui::Button::new(
                            RichText::new(format!("{}  {}", current.label(), icon::CHEVRON_DOWN))
                                .font(theme::semibold(12.5))
                                .color(theme::text()),
                        )
                        .min_size(egui::vec2(0.0, 32.0))
                        .fill(theme::chip())
                        .corner_radius(9),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                egui::Popup::menu(&sort_btn).show(|ui| {
                    ui.set_width(188.0);
                    ui.set_max_width(188.0);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for order in [Order::Latest, Order::Most, Order::Oldest, Order::Least] {
                        if crate::ui::cards::draw_menu_option_row(
                            ui,
                            order.label(),
                            current == order,
                            true,
                        ) {
                            if current != order && !loading {
                                clicked = self.choose(order, chips).map(ChannelAction::Chip);
                                self.apply(items);
                            }
                            ui.close();
                        }
                    }
                });

                let mut rendered_active = false;
                for (idx, chip) in filters {
                    let kind = audience(&chip.title);
                    let label = match kind {
                        Some(Audience::Members) => i18n::t("pages.channel.members"),
                        Some(Audience::Public) => i18n::t("pages.channel.public"),
                        None => &chip.title,
                    };
                    let selected = if kind.is_some() {
                        active == kind
                    } else {
                        chip.selected
                    };
                    if selected && kind == active && active.is_some() {
                        rendered_active = true;
                    }
                    if pill(ui, label, selected) {
                        clicked = Some(if selected {
                            self.filter(chips, None)
                        } else {
                            self.filter(chips, Some(idx))
                        });
                    }
                }
                if let Some(kind) = active.filter(|_| !rendered_active) {
                    let label = match kind {
                        Audience::Members => i18n::t("pages.channel.members"),
                        Audience::Public => i18n::t("pages.channel.public"),
                    };
                    if pill(ui, label, true) {
                        clicked = Some(self.filter(chips, None));
                    }
                }
            });
        });
        if self.local && more {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                let count = items.len().to_string();
                ui.label(
                    RichText::new(i18n::tf("pages.channel.loaded_sort", &[("count", &count)]))
                        .font(theme::regular(12.0))
                        .color(theme::text_dim()),
                );
                let action = if self.load_all {
                    i18n::t("pages.channel.stop_loading")
                } else {
                    i18n::t("pages.channel.load_all")
                };
                if ui
                    .link(
                        RichText::new(action)
                            .font(theme::semibold(12.0))
                            .color(theme::yt_blue()),
                    )
                    .clicked()
                {
                    self.load_all = !self.load_all;
                }
            });
        }
        ui.add_space(12.0);
        clicked
    }
}

fn pill(ui: &mut egui::Ui, label: &str, selected: bool) -> bool {
    let (bg, fg) = if selected {
        (
            theme::text(),
            if theme::is_dark() {
                Color32::from_gray(17)
            } else {
                Color32::WHITE
            },
        )
    } else {
        (theme::chip(), theme::text())
    };
    let label = RichText::new(label).font(theme::semibold(12.5)).color(fg);
    ui.add(
        egui::Button::new(label)
            .min_size(egui::vec2(0.0, 32.0))
            .fill(bg)
            .stroke(egui::Stroke::NONE)
            .corner_radius(9),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
    .clicked()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn video(id: &str, count: &str, age: &str) -> VideoItem {
        VideoItem {
            id: id.into(),
            views_text: count.into(),
            published_text: age.into(),
            ..Default::default()
        }
    }
    fn ids(items: &[VideoItem]) -> Vec<&str> {
        items.iter().map(|v| v.id.as_str()).collect()
    }
    #[test]
    fn views_in_both_locales_and_missing_counts() {
        assert_eq!(views("1,2 jt x ditonton"), Some(1_200_000));
        assert_eq!(views("1.5M views"), Some(1_500_000));
        assert_eq!(views("1,5 M x ditonton"), Some(1_500_000_000));
        assert_eq!(views("1,234 views"), Some(1234));
        assert_eq!(views("1.234 x ditonton"), Some(1234));
        let mut items = [
            video("hidden", "", ""),
            video("a", "52 rb x ditonton", ""),
            video("b", "0 views", ""),
            video("c", "2.3K views", ""),
        ];
        Order::Most.sort(&mut items);
        assert_eq!(ids(&items), ["a", "c", "b", "hidden"]);
        Order::Least.sort(&mut items);
        assert_eq!(ids(&items), ["b", "c", "a", "hidden"]);
    }
    #[test]
    fn upload_time_is_stable_and_reapplied_to_new_pages() {
        let mut state = ChannelSort::default();
        assert_eq!(state.choose(Order::Oldest, &[]), None);
        let mut items = vec![
            video("a", "", "7 jam yang lalu"),
            video("b", "", "2 minggu lalu"),
            video("unknown", "", ""),
        ];
        state.apply(&mut items);
        assert_eq!(ids(&items), ["b", "a", "unknown"]);
        items.extend([video("c", "", "2mo ago"), video("d", "", "7 hours ago")]);
        state.apply(&mut items);
        assert_eq!(ids(&items), ["c", "b", "a", "d", "unknown"]);
        Order::Latest.sort(&mut items);
        assert_eq!(ids(&items), ["a", "d", "b", "c", "unknown"]);
    }
    #[test]
    fn all_resets_either_audience_even_if_response_drops_the_chips() {
        for title in [
            "Members only",
            "Public",
            "Khusus pelanggan",
            "Khusus anggota",
            "Member",
            "Publik",
        ] {
            assert!(audience(title).is_some());
            let chips = [FeedChip {
                title: title.into(),
                ..Default::default()
            }];
            let mut state = ChannelSort::default();
            state.choose(Order::Least, &chips);
            assert_eq!(state.filter(&chips, Some(0)), ChannelAction::Chip(0));
            assert_eq!(state.selected_audience(&[]), audience(title));
            state.load_all = true;
            assert_eq!(state.filter(&[], None), ChannelAction::ResetAudience);
            assert_eq!(state.selected_audience(&[]), None);
            assert_eq!(state.current(&[]), Order::Least);
            assert!(state.local && !state.load_all);
        }
    }

    #[test]
    fn stale_append_and_errors_cannot_finish_replacement() {
        let mut requests = ChannelRequests::default();
        let old = requests.begin();
        let new = requests.begin();
        assert!(!requests.finish(old));
        assert!(!requests.fail(old, true));
        assert!(requests.loading() && !requests.retry);
        assert!(requests.finish(new));
        assert!(!requests.finish(old));
        let cancelled = requests.begin();
        requests.cancel();
        assert!(!requests.finish(cancelled));
    }

    #[test]
    fn failed_append_waits_for_retry() {
        let mut requests = ChannelRequests::default();
        let page = requests.begin();
        assert!(requests.fail(page, true));
        assert!(requests.retry && !requests.loading());
        let retry = requests.begin();
        assert!(!requests.retry && !requests.fail(page, true));
        assert!(requests.finish(retry));
    }

    #[test]
    fn all_restores_native_oldest_once() {
        let mut state = ChannelSort::default();
        let mut chips = [
            FeedChip {
                title: "Oldest".into(),
                continuation: Some("old".into()),
                ..Default::default()
            },
            FeedChip {
                title: "Member".into(),
                ..Default::default()
            },
        ];
        assert_eq!(state.choose(Order::Oldest, &chips), Some(0));
        state.filter(&chips, Some(1));
        assert_eq!(state.restore_native(&chips), None);
        assert!(state.local);
        state.filter(&[], None);
        chips[0].continuation = Some("fresh".into());
        assert_eq!(state.restore_native(&chips), Some(0));
        assert!(!state.local);
        assert_eq!(state.restore_native(&chips), None);
        state.filter(&[], None);
        assert_eq!(state.restore_native(&[]), None);
        assert!(state.local);
    }

    #[test]
    fn prefer_native_sort_unless_it_would_replace_a_visibility_filter() {
        let mut chips = [
            FeedChip {
                title: "Popular".into(),
                continuation: Some("popular".into()),
                ..Default::default()
            },
            FeedChip {
                title: "Members only".into(),
                ..Default::default()
            },
        ];
        let mut state = ChannelSort::default();
        assert_eq!(state.choose(Order::Most, &chips), Some(0));
        assert!(!state.local);
        chips[1].selected = true;
        assert_eq!(state.choose(Order::Most, &chips), None);
        assert!(state.local);
    }
}
