use std::time::{Duration, Instant};

use crate::backend::{Request, Response};
use crate::i18n;
use crate::innertube;
use crate::model::{
    CommentItem, HoverPreviewQuality, UpNextFilterMode, VideoItem,
};
use crate::mpv::{MpvPlayer, PlaybackState};
use crate::ui::state::{BatchDownloadEntry, DownloadModalTarget, DownloadState, Page, RightTab};
use crate::ui::{YtApp, shuffle_vec};

impl YtApp {
    pub(super) fn drain_backend(&mut self, ctx: &egui::Context) {
        while let Ok(resp) = self.backend.rx.try_recv() {
            match resp {
                Response::HomeLoaded {
                    requested_chip,
                    mut items,
                    chips,
                    continuation,
                    append,
                    is_fallback_trending,
                } => {
                    self.home_loading = false;
                    if !append {
                        if items.is_empty() && !self.home_items.is_empty() {
                            continue;
                        }
                        if !chips.is_empty() {
                            self.home_chips = chips;
                        } else if let Some(idx) = requested_chip {
                            for (i, chip) in self.home_chips.iter_mut().enumerate() {
                                chip.selected = i == idx;
                            }
                        }
                        self.home_is_fallback = is_fallback_trending;
                    }
                    if self
                        .last_error
                        .as_deref()
                        .is_some_and(|e| e.starts_with("Home feed failed:"))
                    {
                        self.last_error = None;
                    }
                    self.ingest_resume_metadata(&mut items);
                    self.ingest_and_request_avatars(&mut items);
                    if append {
                        for it in items {
                            if !self.home_items.iter().any(|x| x.id == it.id) {
                                self.home_items.push(it);
                            }
                        }
                    } else {
                        self.home_items = items;
                    }
                    self.home_continuation = continuation;
                }
                Response::SubscriptionsLoaded {
                    mut items,
                    continuation,
                    append,
                } => {
                    self.subs_loading = false;
                    self.ingest_resume_metadata(&mut items);
                    self.ingest_and_request_avatars(&mut items);
                    if append {
                        for it in items {
                            if !self.subs_items.iter().any(|x| x.id == it.id) {
                                self.subs_items.push(it);
                            }
                        }
                    } else {
                        self.subs_items = items;
                    }
                    self.subs_continuation = continuation;
                }
                Response::SubscribedChannelsLoaded {
                    channels,
                    sort_options,
                    continuation,
                    append,
                } => {
                    self.all_subs_loading = false;
                    for ch in &channels {
                        if let Some(av) = &ch.avatar_url {
                            self.channel_avatars.insert(ch.id.clone(), av.clone());
                        }
                    }
                    if !sort_options.is_empty() {
                        if let Some(sel) = sort_options.iter().find(|o| o.selected) {
                            self.all_subs_sort = sel.sort;
                        }
                        self.all_subs_sort_options = sort_options;
                    }
                    if append {
                        for ch in channels {
                            if !self.all_subs_channels.iter().any(|x| x.id == ch.id) {
                                self.all_subs_channels.push(ch);
                            }
                        }
                    } else {
                        self.all_subs_channels = channels;
                    }
                    self.all_subs_continuation = continuation;
                }
                Response::HistoryLoaded {
                    mut items,
                    continuation,
                    append,
                    feedback_tokens,
                    clear_token,
                    pause_token,
                    is_paused,
                } => {
                    self.remote_history_loading = false;
                    self.ingest_resume_metadata(&mut items);
                    self.ingest_and_request_avatars(&mut items);
                    if clear_token.is_some() {
                        self.history_clear_token = clear_token;
                    }
                    if pause_token.is_some() {
                        self.history_pause_token = pause_token;
                    }
                    if !append {
                        self.history_paused = is_paused;
                    }
                    if !append {
                        self.history_feedback_tokens = feedback_tokens;
                    } else {
                        self.history_feedback_tokens.extend(feedback_tokens);
                    }
                    if append {
                        for it in items {
                            if !self.remote_history.iter().any(|x| x.id == it.id) {
                                self.remote_history.push(it);
                            }
                        }
                    } else {
                        self.remote_history = items;
                    }
                    self.remote_history_continuation = continuation;
                }
                Response::HistoryCleared => {
                    self.history.clear();
                    self.remote_history.clear();
                    self.remote_history_continuation = None;
                    self.history_feedback_tokens.clear();
                    self.history_clear_confirm = false;
                    self.toast(i18n::t("playback.history_cleared"));
                    if self.signed_in && self.sync_history {
                        self.remote_history_loading = true;
                        let _ = self.backend.tx.send(Request::LoadHistory {
                            query: None,
                            continuation: None,
                        });
                    }
                }
                Response::HistoryPauseUpdated(paused) => {
                    self.history_paused = paused;
                    self.toast(if paused {
                        i18n::t("playback.history_paused")
                    } else {
                        i18n::t("playback.history_resumed")
                    });
                    if self.signed_in && self.sync_history {
                        let query = (!self.history_search_active.trim().is_empty())
                            .then(|| self.history_search_active.trim().to_owned());
                        let _ = self.backend.tx.send(Request::LoadHistory {
                            query,
                            continuation: None,
                        });
                    }
                }
                Response::GuideLoaded {
                    channels,
                    playlists,
                } => {
                    for ch in &channels {
                        if let Some(av) = &ch.avatar_url {
                            self.channel_avatars.insert(ch.browse_id.clone(), av.clone());
                        }
                    }
                    self.guide_channels = channels;
                    let mut merged_playlists = playlists;
                    let now = Instant::now();
                    self.pending_created_playlists.retain(|(pending, created_at)| {
                        if now.duration_since(*created_at) >= Duration::from_secs(30) {
                            return false;
                        }
                        let norm = pending
                            .browse_id
                            .strip_prefix("VL")
                            .unwrap_or(&pending.browse_id);
                        let present = merged_playlists.iter().any(|gp| {
                            gp.browse_id.strip_prefix("VL").unwrap_or(&gp.browse_id) == norm
                        });
                        if !present {
                            merged_playlists.insert(0, pending.clone());
                            true
                        } else {
                            false
                        }
                    });
                    self.guide_playlists = merged_playlists;
                    self.patch_all_channel_avatars();
                }
                Response::PlaylistLoaded {
                    browse_id,
                    title,
                    description,
                    privacy,
                    is_editable,
                    owner_name,
                    owner_channel_id,
                    updated_text,
                    view_count_text,
                    cover_thumbnail_url,
                    mut items,
                    continuation,
                    append,
                } => {
                    if let Some(first_thumb) = cover_thumbnail_url
                        .clone()
                        .or_else(|| items.first().map(|it| it.thumbnail_url.clone()))
                    {
                        if let Some(gp) = self
                            .guide_playlists
                            .iter_mut()
                            .find(|p| p.browse_id == browse_id)
                        {
                            if gp.thumbnail_url.is_none() {
                                gp.thumbnail_url = Some(first_thumb);
                            }
                        }
                    }
                    if !append {
                        let resolved_thumb = cover_thumbnail_url
                            .clone()
                            .or_else(|| items.first().map(|it| it.thumbnail_url.clone()));
                        self.enrich_playlist_history_meta(
                            &browse_id,
                            &title,
                            &owner_name,
                            owner_channel_id.as_deref(),
                            resolved_thumb.as_deref(),
                            &view_count_text,
                        );
                    }
                    if self.active_playlist_id.as_deref() == Some(browse_id.as_str()) {
                        self.playlist_loading = false;
                        self.playlist_is_editable = is_editable;
                        self.ingest_resume_metadata(&mut items);
                        self.ingest_and_request_avatars(&mut items);
                        if !title.is_empty() {
                            self.active_playlist_title = title;
                        }
                        if !append {
                            self.active_playlist_description = description;
                            self.active_playlist_privacy = Some(privacy);
                            if !owner_name.is_empty() {
                                self.active_playlist_owner = owner_name;
                            }
                            if owner_channel_id.is_some() {
                                self.active_playlist_owner_id = owner_channel_id;
                            }
                            if !updated_text.is_empty() {
                                self.active_playlist_updated = updated_text;
                            }
                            if !view_count_text.is_empty() {
                                self.active_playlist_views = view_count_text;
                            }
                            if cover_thumbnail_url.is_some() {
                                self.active_playlist_cover_url = cover_thumbnail_url;
                            }
                        }
                        if append {
                            for it in items {
                                if !self.playlist_items.iter().any(|x| x.id == it.id) {
                                    self.playlist_items.push(it);
                                }
                            }
                        } else {
                            self.playlist_items = items;
                        }
                        self.playlist_continuation = continuation;
                    }
                }
                Response::FullPlaylistQueueLoaded { mut items, shuffle } => {
                    self.ingest_resume_metadata(&mut items);
                    self.ingest_and_request_avatars(&mut items);
                    let cur_id = self.watch.as_ref().map(|w| w.id.as_str());
                    items.retain(|it| {
                        it.playlist_browse_id.is_none()
                            && cur_id != Some(it.id.as_str())
                            && !self.queue.iter().any(|q| q.id == it.id)
                    });
                    if shuffle {
                        let seed = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map_or(0x9e37_79b9_7f4a_7c15, |d| d.as_nanos() as u64);
                        shuffle_vec(&mut items, seed);
                    }
                    if !items.is_empty() {
                        self.queue.extend(items);
                        self.persist_queue();
                    }
                }
                Response::PlaylistPlayReady {
                    browse_id,
                    title,
                    owner_name,
                    owner_channel_id,
                    cover_thumbnail_url,
                    video_count_text,
                    mut items,
                    continuation,
                    resume_video_id,
                    shuffle,
                } => {
                    self.ingest_resume_metadata(&mut items);
                    self.ingest_and_request_avatars(&mut items);
                    let mut videos: Vec<VideoItem> = items
                        .into_iter()
                        .filter(|it| it.playlist_browse_id.is_none())
                        .collect();
                    if videos.is_empty() {
                        self.toast(i18n::t("pages.history.playlist_empty_toast"));
                        continue;
                    }
                    let (saved_sort, saved_desc) = self
                        .playlist_sort_prefs
                        .get(&browse_id)
                        .copied()
                        .unwrap_or((crate::model::PlaylistSortMode::Manual, false));
                    let is_custom_sort =
                        saved_sort != crate::model::PlaylistSortMode::Manual || saved_desc;
                    if is_custom_sort {
                        let order = crate::ui::pages::playlists::sort_playlist_indices(
                            &videos,
                            saved_sort,
                            saved_desc,
                        );
                        videos = order.into_iter().map(|i| videos[i].clone()).collect();
                    }
                    let effective_cont = if is_custom_sort { None } else { continuation };
                    let fallback_thumb = cover_thumbnail_url
                        .clone()
                        .or_else(|| videos.first().map(|v| v.thumbnail_url.clone()));
                    let started = if let Some(pos) = resume_video_id
                        .as_deref()
                        .filter(|_| !shuffle)
                        .and_then(|vid| videos.iter().position(|v| v.id == vid))
                    {
                        let first = videos[pos].clone();
                        let mut head = videos[..pos].to_vec();
                        if head.len() > 40 {
                            let drop_n = head.len() - 40;
                            head.drain(0..drop_n);
                        }
                        self.queue_history = head;
                        self.queue = videos[pos + 1..].to_vec();
                        self.persist_queue();
                        self.right_tab = RightTab::Queue;
                        self.opening_from_playlist = true;
                        self.open_video(first.clone());
                        if let Some(cont) = effective_cont {
                            let _ = self.backend.tx.send(Request::LoadFullPlaylistForQueue {
                                browse_id: browse_id.clone(),
                                continuation: cont,
                                shuffle: false,
                            });
                        }
                        self.toast(i18n::tf(
                            "pages.history.resuming_playlist_toast",
                            &[("title", &title)],
                        ));
                        Some(first)
                    } else {
                        let cont_pair = effective_cont.map(|c| (browse_id.clone(), c));
                        self.play_all(&videos, shuffle, cont_pair)
                    };
                    self.active_playing_playlist_id = Some(browse_id.clone());
                    self.record_playlist_history(crate::model::PlaylistHistoryEntry {
                        browse_id,
                        title,
                        owner_name,
                        owner_channel_id,
                        thumbnail_url: fallback_thumb,
                        video_count_text,
                        last_video_id: started.as_ref().map(|v| v.id.clone()),
                        last_video_title: started.as_ref().map(|v| v.title.clone()),
                        last_played_unix: crate::ui::unix_now_secs() as u64,
                        is_mix: false,
                    });
                }
                Response::PlaylistItemRemoved | Response::PlaylistReordered => {}
                Response::ExploreLoaded {
                    category,
                    mut items,
                } => {
                    if category != self.explore_category {
                        continue;
                    }
                    self.trending_loading = false;
                    self.ingest_resume_metadata(&mut items);
                    self.ingest_and_request_avatars(&mut items);
                    self.trending_items = items;
                }
                Response::ShortsLoaded {
                    mut items,
                    continuation,
                    mode,
                } => {
                    if mode != self.shorts_feed_mode {
                        continue;
                    }
                    self.shorts_loading = false;
                    self.shorts_sequence_loading = false;
                    if self
                        .last_error
                        .as_deref()
                        .is_some_and(|e| e.starts_with("Shorts load failed:"))
                    {
                        self.last_error = None;
                    }
                    self.shorts_sequence_continuation = continuation;
                    self.ingest_resume_metadata(&mut items);
                    self.ingest_and_request_avatars(&mut items);
                    self.shorts_items = items.clone();
                    if self.page == Page::Shorts && !self.shorts_grid_view {
                        if self.shorts_slot.watch.is_none()
                            && self.shorts_slot.active_watch_id.is_none()
                        {
                            if let Some(first) = items.first().cloned() {
                                self.open_short(first, items);
                            }
                        } else {
                            for it in items {
                                if !self.shorts_queue.iter().any(|q| q.id == it.id) {
                                    self.shorts_queue.push(it);
                                }
                            }
                            self.trigger_shorts_prefetch();
                        }
                    } else if self.shorts_grid_view
                        && self.shorts_items.len() < 8
                        && self.shorts_sequence_continuation.is_some()
                    {
                        if let Some(first) = self.shorts_items.first().map(|s| s.id.clone()) {
                            self.maybe_fetch_more_shorts(&first);
                        }
                    }
                }
                Response::ShortsQueueLoaded {
                    seed_video_id,
                    mut items,
                    continuation,
                    mode,
                } => {
                    self.shorts_sequence_loading = false;
                    if mode != self.shorts_feed_mode {
                        continue;
                    }
                    if continuation.is_some() {
                        self.shorts_sequence_continuation = continuation;
                    }
                    if self.shorts_slot.matches_video(&seed_video_id) || self.page == Page::Shorts {
                        self.ingest_and_request_avatars(&mut items);
                        for it in items {
                            if !self.shorts_queue.iter().any(|x| x.id == it.id) {
                                self.shorts_queue.push(it.clone());
                            }
                            if !self.shorts_items.iter().any(|x| x.id == it.id) {
                                self.shorts_items.push(it);
                            }
                        }
                        self.trigger_shorts_prefetch();
                    }
                }
                Response::ChannelFailed { request_id, message } => {
                    if self.channel_requests.fail(request_id, self.channel_continuation.is_some()) {
                        self.channel_sort.load_all = false;
                        if self.channel_requests.retry {
                            self.toast(crate::i18n::t("pages.channel.page_failed"));
                        } else {
                            self.last_error = Some(message);
                        }
                    }
                }
                Response::ChannelLoaded {
                    request_id,
                    channel_id,
                    info,
                    mut items,
                    mut posts,
                    mut home_sections,
                    chips,
                    continuation,
                    append,
                } => {
                    if self.channel_id.as_deref() == Some(channel_id.as_str())
                        && self.channel_requests.finish(request_id)
                    {
                        self.ingest_resume_metadata(&mut items);
                        for p in &mut posts {
                            if let Some(v) = p.attached_video.as_mut() {
                                let single = std::slice::from_mut(v);
                                self.ingest_resume_metadata(single);
                            }
                        }
                        for sec in &mut home_sections {
                            match &mut sec.kind {
                                crate::model::ChannelHomeSectionKind::Featured(feat) => {
                                    self.ingest_resume_metadata(std::slice::from_mut(&mut feat.video));
                                }
                                crate::model::ChannelHomeSectionKind::Videos { items, .. }
                                | crate::model::ChannelHomeSectionKind::Shorts { items } => {
                                    self.ingest_resume_metadata(items);
                                }
                                crate::model::ChannelHomeSectionKind::Posts { posts } => {
                                    for p in posts {
                                        if let Some(v) = p.attached_video.as_mut() {
                                            self.ingest_resume_metadata(std::slice::from_mut(v));
                                        }
                                    }
                                }
                                crate::model::ChannelHomeSectionKind::Channels { .. } => {}
                            }
                        }
                        if !info.name.is_empty() && info.name != "Channel" {
                            self.channel_name = info.name.clone();
                        }
                        if !info.tabs.is_empty()
                            || info.avatar_url.is_some()
                            || !info.subscribers_text.is_empty()
                            || self.channel_info.is_none()
                        {
                            self.channel_info = Some(info);
                        }
                        if !append && !chips.is_empty() {
                            self.channel_chips = chips;
                        }
                        if !append {
                            if let Some(idx) = self.channel_sort.restore_native(&self.channel_chips) {
                                for (i, chip) in self.channel_chips.iter_mut().enumerate() {
                                    chip.selected = i == idx;
                                }
                                let chip = &self.channel_chips[idx];
                                let _ = self.backend.tx.send(Request::LoadChannel {
                                    request_id: self.channel_requests.begin(),
                                    channel_id,
                                    params: chip.params.clone(),
                                    continuation: chip.continuation.clone(),
                                    append: false,
                                });
                                continue;
                            }
                        }
                        let ch_avatar = self
                            .channel_info
                            .as_ref()
                            .and_then(|i| i.avatar_url.clone());
                        for it in &mut items {
                            let owns_current = it.channel_id.is_none()
                                || it.channel_id.as_deref() == Some(channel_id.as_str());
                            let is_placeholder = it.channel.is_empty() || it.channel == "Channel";
                            if is_placeholder
                                && owns_current
                                && !self.channel_name.is_empty()
                                && self.channel_name != "Channel"
                            {
                                it.channel = self.channel_name.clone();
                            }
                            if it.channel_avatar_url.is_none() && owns_current {
                                it.channel_avatar_url = ch_avatar.clone();
                            }
                        }
                        let mut added_any = !append;
                        if append {
                            for it in items {
                                if !self.channel_items.iter().any(|x| x.id == it.id) {
                                    self.channel_items.push(it);
                                    added_any = true;
                                }
                            }
                            for p in posts {
                                if !self.channel_posts.iter().any(|x| x.id == p.id) {
                                    self.channel_posts.push(p);
                                    added_any = true;
                                }
                            }
                            if !home_sections.is_empty() {
                                self.channel_home_sections.extend(home_sections);
                                added_any = true;
                            }
                        } else {
                            self.channel_items = items;
                            self.channel_posts = posts;
                            self.channel_home_sections = home_sections;
                        }
                        let repeated = append && continuation == self.channel_continuation;
                        self.channel_continuation = if added_any && !repeated { continuation } else { None };
                        if self.channel_continuation.is_none() {
                            self.channel_sort.load_all = false;
                        }
                        self.channel_sort.apply(&mut self.channel_items);
                    }
                }
                Response::MixQueueLoaded {
                    playlist_id,
                    title,
                    mut items,
                    continuation,
                    append,
                } => {
                    if self.active_mix_id.as_deref() == Some(playlist_id.as_str()) {
                        self.active_mix_loading = false;
                        self.active_mix_continuation = continuation;
                        if !title.is_empty() {
                            self.active_mix_title = title;
                        }
                        self.ingest_resume_metadata(&mut items);
                        self.ingest_and_request_avatars(&mut items);
                        let cur_id = self.watch.as_ref().map(|w| w.id.clone());
                        items.retain(|it| {
                            cur_id.as_deref() != Some(it.id.as_str())
                                && !self.queue.iter().any(|q| q.id == it.id)
                        });
                        if !append && self.watch.is_none() && !items.is_empty() {
                            let first = items.remove(0);
                            self.opening_from_playlist = true;
                            self.update_active_playlist_last_video(&first);
                            self.open_video(first);
                        }
                        self.queue.extend(items);
                        self.persist_queue();
                        if !self.queue.is_empty() {
                            self.right_tab = RightTab::Queue;
                        }
                    }
                }
                Response::CommunityPollVoted {
                    post_id,
                    choice_idx,
                    synced,
                } => {
                    if let Some(post) = self.channel_posts.iter_mut().find(|p| p.id == post_id) {
                        for (i, ch) in post.poll_choices.iter_mut().enumerate() {
                            ch.selected = i == choice_idx;
                        }
                    }
                    if synced {
                        self.toast(i18n::t("playback.vote_submitted"));
                    } else if !self.signed_in {
                        self.toast(i18n::t("playback.vote_local_only"));
                    }
                }
                Response::CommunityPostLikeUpdated { post_id, liked } => {
                    if let Some(post) = self.channel_posts.iter_mut().find(|p| p.id == post_id) {
                        post.is_liked = liked;
                    }
                    self.toast(if liked {
                        i18n::t("playback.liked_post")
                    } else {
                        i18n::t("playback.removed_like")
                    });
                }
                Response::ChannelSearchLoaded {
                    request_id,
                    channel_id,
                    query,
                    mut items,
                    continuation,
                    append,
                } => {
                    if self.channel_id.as_deref() == Some(channel_id.as_str())
                        && self.channel_search_active == query
                        && self.channel_requests.finish(request_id)
                    {
                        self.ingest_resume_metadata(&mut items);
                        self.ingest_and_request_avatars(&mut items);
                        let mut added_any = !append;
                        if append {
                            for it in items {
                                if !self.channel_items.iter().any(|x| x.id == it.id) {
                                    self.channel_items.push(it);
                                    added_any = true;
                                }
                            }
                        } else {
                            self.channel_items = items;
                        }
                        self.channel_continuation = if added_any { continuation } else { None };
                    }
                }
                Response::SearchLoaded {
                    query,
                    params,
                    channels,
                    mut items,
                    continuation,
                    append,
                } => {
                    if query == self.active_query
                        && params == innertube::encode_search_params(self.search_filter)
                    {
                        self.search_loading = false;
                        self.ingest_resume_metadata(&mut items);
                        self.ingest_and_request_avatars(&mut items);
                        for ch in &channels {
                            if let Some(url) = &ch.avatar_url {
                                self.channel_avatars
                                    .entry(ch.id.clone())
                                    .or_insert_with(|| url.clone());
                            }
                        }
                        let mut added_any = !append;
                        if append {
                            for ch in channels {
                                if !self.search_channels.iter().any(|x| x.id == ch.id) {
                                    self.search_channels.push(ch);
                                    added_any = true;
                                }
                            }
                            for it in items {
                                if !self.search_items.iter().any(|x| x.id == it.id) {
                                    self.search_items.push(it);
                                    added_any = true;
                                }
                            }
                        } else {
                            self.search_channels = channels;
                            self.search_items = items;
                        }
                        self.search_continuation = if added_any { continuation } else { None };
                    }
                }
                Response::SearchSuggestions { query, suggestions } => {
                    for s in &suggestions {
                        if s.is_history {
                            let key = s.query.to_lowercase();
                            if !self.removed_search_history.contains(&key) {
                                if let Some(ref du) = s.delete_url {
                                    self.search_history_delete_urls.insert(key, du.clone());
                                }
                            }
                        }
                    }
                    if query.is_empty() {
                        let filtered: Vec<crate::model::SearchSuggestion> = suggestions
                            .into_iter()
                            .filter(|s| {
                                s.is_history
                                    && s.delete_url.is_some()
                                    && !self
                                        .removed_search_history
                                        .contains(&s.query.to_lowercase())
                            })
                            .collect();
                        self.remote_search_history = filtered;
                        self.search_history_synced_at = Some(Instant::now());
                    } else {
                        for s in &suggestions {
                            if s.is_history && s.delete_url.is_some() {
                                let key = s.query.to_lowercase();
                                if !self.removed_search_history.contains(&key)
                                    && !self
                                        .remote_search_history
                                        .iter()
                                        .any(|h| h.query.eq_ignore_ascii_case(&s.query))
                                {
                                    self.remote_search_history.push(s.clone());
                                }
                            }
                        }
                        if self.search_suggest_idx.is_none()
                            && query == self.search_input.trim()
                        {
                            self.search_suggestions = suggestions;
                        }
                    }
                }
                Response::HoverPreviewReady {
                    video_id,
                    video_url,
                    audio_url,
                    duration_secs,
                    is_live,
                } => {
                    if self.hover_preview_quality != HoverPreviewQuality::Off
                        && self.hover_preview_loading_id.as_deref() == Some(video_id.as_str())
                    {
                        if self.hover_preview_mpv.is_none() && self.mpv_error.is_none() {
                            if let Some(gpa) = self.get_proc_address.clone() {
                                match MpvPlayer::new_preview(
                                    &self.backend.data_dir,
                                    gpa,
                                    ctx.clone(),
                                ) {
                                    Ok(player) => {
                                        player.set_hwdec(self.hwdec_mode);
                                        player.set_volume(self.volume);
                                        player.set_mute(self.hover_preview_muted);
                                        self.hover_preview_mpv = Some(player);
                                    }
                                    Err(e) => {
                                        log::warn!("hover preview mpv init failed: {e:#}");
                                        self.hover_preview_loading_id = None;
                                    }
                                }
                            } else {
                                self.hover_preview_loading_id = None;
                            }
                        }
                        if let Some(mpv) = &self.hover_preview_mpv {
                            self.cancel_stream_pair(&self.hover_preview_urls);
                            mpv.set_hwdec(self.hwdec_mode);
                            mpv.set_volume(self.volume);
                            mpv.set_mute(self.hover_preview_muted);
                            let start_at = if is_live { None } else { Some(0.0) };
                            mpv.load_stream(&video_url, audio_url.as_deref(), start_at);
                            self.hover_preview_urls = (video_url, audio_url);
                            self.hover_preview_active_id = Some(video_id);
                            self.hover_preview_loading_id = None;
                            self.hover_preview_duration = duration_secs;
                            self.hover_preview_playback = PlaybackState::default();
                        }
                    }
                }
                Response::HoverPreviewFailed { video_id } => {
                    if self.hover_preview_loading_id.as_deref() == Some(video_id.as_str()) {
                        self.hover_preview_loading_id = None;
                    }
                }
                Response::WatchFailed { video_id, message } => {
                    self.with_watch_target(&video_id, |app, _| {
                        if app.watch_loading && app.active_watch_id.as_deref() == Some(&video_id) {
                            app.watch_loading = false;
                            app.watch_loading_since = None;
                            app.set_playback_error(&video_id, message);
                        }
                    });
                }
                Response::WatchRestricted { data, message } => {
                    let video_id = data.id.clone();
                    self.with_watch_target(&video_id, |app, is_shorts| {
                        app.apply_watch_ready(
                            data,
                            String::new(),
                            None,
                            None,
                            false,
                            "Restricted".to_owned(),
                            is_shorts,
                        );
                        if let Some(mpv) = &app.mpv {
                            mpv.stop();
                        }
                        app.playback.paused = true;
                        app.playback.buffering = false;
                        app.playback.idle = true;
                        app.set_playback_error(&video_id, message);
                    });
                }
                Response::WatchReady {
                    data,
                    selected_video_url,
                    selected_audio_url,
                    selected_format_idx,
                    used_ytdlp,
                    stream_source,
                } => {
                    if self.shorts_slot.matches_video(&data.id) {
                        self.shorts_slot.ensure_short_mpv(
                            &self.backend.data_dir,
                            &self.get_proc_address,
                            ctx,
                            self.volume,
                            self.hwdec_mode,
                            self.sub_font_size,
                            self.sub_bg_opacity,
                        );
                    }
                    let vid = data.id.clone();
                    let cfg = self.autocut_config;
                    let ai_cfg = self.ai_cut_config.clone();
                    self.with_watch_target(&vid, |app, is_shorts| {
                        let in_queue = !app.queue.is_empty() || !app.queue_history.is_empty();
                        app.apply_watch_ready(
                            data,
                            selected_video_url,
                            selected_audio_url,
                            selected_format_idx,
                            used_ytdlp,
                            stream_source,
                            is_shorts,
                        );
                        app.maybe_auto_run_autocut_with(cfg, &ai_cfg, is_shorts, in_queue);
                    });
                }
                Response::StreamRecovered {
                    video_id,
                    video_formats,
                    audio_url,
                    audio_content_length,
                    audio_tracks,
                    hls_url,
                    selected_video_url,
                    selected_audio_url,
                    selected_format_idx,
                    selected_audio_idx,
                    used_ytdlp,
                    stream_source,
                    resume_secs,
                } => {
                    if self.shorts_slot.matches_video(&video_id) {
                        self.shorts_slot.ensure_short_mpv(
                            &self.backend.data_dir,
                            &self.get_proc_address,
                            ctx,
                            self.volume,
                            self.hwdec_mode,
                            self.sub_font_size,
                            self.sub_bg_opacity,
                        );
                    }
                    self.with_matching_slot(&video_id, |app, is_shorts| {
                        if app.stream_recovering.as_deref() != Some(video_id.as_str())
                            && !app.is_stream_error_active()
                        {
                            log::info!(
                                "Ignoring stale StreamRecovered for {video_id} (used_ytdlp={used_ytdlp})"
                            );
                            return;
                        }
                        app.stream_recovering = None;
                        app.stream_recovering_since = None;
                        app.resolving_ytdlp = false;
                        app.access_notice = None;
                        let mut recovered_is_live = false;
                        if let Some(w) = app.watch.as_mut() {
                            w.video_formats = video_formats;
                            w.audio_url = audio_url;
                            w.audio_content_length = audio_content_length;
                            w.audio_tracks = audio_tracks;
                            w.hls_url = hls_url;
                            recovered_is_live = w.is_live;
                        }
                        if app.watch.is_some() {
                            app.selected_format_idx = selected_format_idx;
                            app.selected_audio_idx = selected_audio_idx;
                            app.used_ytdlp = used_ytdlp;
                            app.stream_source = stream_source;
                            app.last_error = None;
                            let start_at = (!recovered_is_live).then_some(resume_secs.max(0.0));
                            let (vid_url, aud_url) = if app.audio_only_mode {
                                if let Some(a) = app.watch.as_ref().and_then(|w| app.selected_audio_stream(w)) {
                                    (a, None)
                                } else {
                                    (selected_video_url.clone(), selected_audio_url.clone())
                                }
                            } else {
                                (selected_video_url.clone(), selected_audio_url.clone())
                            };
                            let is_hls_master = vid_url.contains(".m3u8")
                                || vid_url.contains("/manifest/hls")
                                || vid_url.contains("/h/");
                            app.playing_hls_master = is_hls_master;
                            let target_fmt_meta: Option<(u32, u64)> = if is_hls_master {
                                app.selected_format_idx.and_then(|i| {
                                    app.watch
                                        .as_ref()
                                        .and_then(|w| w.video_formats.get(i))
                                        .map(|f| (f.height, f.bitrate))
                                })
                            } else {
                                None
                            };
                            app.pending_hls_target_height = target_fmt_meta.map(|(h, _)| h);
                            if let Some(old_dvr) = app.active_live_dvr.take() {
                                app.backend.cancel_live_dvr(old_dvr.session_id);
                            }
                            let next_live_dvr = crate::ui::state::parse_lcat_url(&vid_url)
                                .map(|(sid, v_tid, start_sq)| {
                                    let seek_base_secs = app
                                        .backend
                                        .live_dvr_window(sid)
                                        .map_or(0.0, |win| win.offset_secs_for_sq(start_sq));
                                    let audio_track_id = aud_url
                                        .as_deref()
                                        .and_then(crate::ui::state::parse_lcat_url)
                                        .map(|(_, a_tid, _)| a_tid);
                                    crate::ui::state::ActiveLiveDvr {
                                        session_id: sid,
                                        video_track_id: v_tid,
                                        audio_track_id,
                                        start_sq,
                                        seek_base_secs,
                                        anchor_mpv_pos: None,
                                        seek_load_at: Instant::now(),
                                        cache_pause: None,
                                    }
                                });
                            let is_lcat_dvr = next_live_dvr.is_some();
                            app.active_live_dvr = next_live_dvr;
                            app.cancel_stream_pair(&app.active_stream_urls);
                            if !is_shorts {
                                app.ensure_active_mpv(app.audio_only_mode);
                            }
                            if let Some(mpv) = &app.mpv {
                                app.configure_mpv_player(mpv);
                                mpv.set_live_stream_tuning(recovered_is_live && !is_lcat_dvr);
                                mpv.set_hls_bitrate(target_fmt_meta.map(|(_, bps)| bps));
                                mpv.load_stream(&vid_url, aud_url.as_deref(), start_at);
                                if app.start_paused {
                                    mpv.set_paused(true);
                                }
                                app.start_paused = false;
                                mpv.set_video_enabled(!app.audio_only_mode);
                                mpv.set_speed(app.speed);
                                mpv.set_loop_file(is_shorts);
                                mpv.set_ab_loop(app.ab_loop_a, app.ab_loop_b);
                                app.apply_active_subtitles();
                            }
                            app.active_stream_urls = (vid_url, aud_url);
                            app.hibernated_pos = None;
                            app.paused_since = None;
                            app.watch_started_at = Some(Instant::now());
                            app.buffering_since = None;
                            app.stall_since = None;
                            app.stall_last_pos = resume_secs.max(0.0);
                            app.stable_playback_since = None;
                            app.toast(i18n::t("playback.stream_reloaded"));
                        }
                    });
                }
                Response::StreamRecoverFailed { video_id, message } => {
                    self.with_matching_slot(&video_id, |app, _is_shorts| {
                        if app.stream_recovering.as_deref() != Some(video_id.as_str()) {
                            log::info!(
                                "Ignoring stale StreamRecoverFailed for {video_id}: {message}"
                            );
                            return;
                        }
                        app.stream_recovering = None;
                        app.stream_recovering_since = None;
                        app.resolving_ytdlp = false;
                        app.access_notice = None;
                        app.watch_started_at = None;
                        app.buffering_since = None;
                        app.stall_since = None;
                        app.cancel_stream_pair(&app.active_stream_urls);
                        if let Some(mpv) = &app.mpv {
                            mpv.stop();
                        }
                        app.playback.paused = true;
                        app.playback.buffering = false;
                        app.playback.idle = true;
                        app.set_playback_error(&video_id, message);
                    });
                }
                Response::CommentsLoaded {
                    video_id,
                    comments,
                    next_token,
                    sort_options,
                    create_params,
                    custom_emojis,
                    append,
                } => {
                    for em in &custom_emojis {
                        if em.category == crate::model::LiveChatEmoteCategory::YouTube
                            && !self.yt_global_emotes.iter().any(|x| x.emoji_id == em.emoji_id)
                        {
                            self.yt_global_emotes.push(em.clone());
                        }
                    }
                    if self.expanded_post_id.as_deref() == Some(video_id.as_str()) {
                        self.post_comments_loading = false;
                        if create_params.is_some() {
                            self.post_comment_create_params = create_params;
                        }
                        if append {
                            self.post_comments.extend(comments);
                        } else {
                            self.post_comments = comments;
                        }
                        self.post_comments_next_token = next_token;
                    } else {
                        self.with_matching_slot(&video_id, |app, _is_shorts| {
                            app.comments_loading = false;
                            if !sort_options.is_empty() {
                                app.comment_sort_options = sort_options;
                            }
                            if create_params.is_some() {
                                app.comment_create_params = create_params;
                            }
                            for em in custom_emojis {
                                if let Some(existing) = app
                                    .comment_emotes
                                    .iter_mut()
                                    .find(|x| x.emoji_id == em.emoji_id)
                                {
                                    if existing.url.is_none() && em.url.is_some() {
                                        existing.url = em.url;
                                    }
                                    if existing.is_locked && !em.is_locked {
                                        existing.is_locked = false;
                                    }
                                } else {
                                    app.comment_emotes.push(em);
                                }
                            }
                            if append {
                                app.comments.extend(comments);
                            } else {
                                app.comments = comments;
                            }
                            app.comments_next_token = next_token;
                        });
                    }
                }
                Response::CommentRepliesLoaded {
                    video_id,
                    comment_id,
                    replies,
                    next_token,
                } => {
                    if self.expanded_post_id.as_deref() == Some(video_id.as_str()) {
                        if let Some(c) = self.post_comments.iter_mut().find(|c| c.id == comment_id) {
                            c.replies.extend(replies);
                            c.replies_token = next_token;
                            c.replies_loading = false;
                        }
                    } else {
                        self.with_matching_slot(&video_id, |app, _is_shorts| {
                            if let Some(c) = app.comments.iter_mut().find(|c| c.id == comment_id) {
                                c.replies.extend(replies);
                                c.replies_token = next_token;
                                c.replies_loading = false;
                            }
                        });
                    }
                }
                Response::CommentPosted { video_id } => {
                    if self.expanded_post_id.as_deref() == Some(video_id.as_str()) {
                        self.toast(i18n::t("playback.comment_posted"));
                    } else {
                        self.with_matching_slot(&video_id, |app, _is_shorts| {
                            app.toast(i18n::t("playback.comment_posted"));
                        });
                    }
                }
                Response::CommentReplyPosted {
                    has_reply_mention,
                    video_id,
                    comment_id,
                    text,
                } => {
                    if self.expanded_post_id.as_deref() == Some(video_id.as_str()) {
                        let author = self
                            .account_name
                            .clone()
                            .unwrap_or_else(|| i18n::t("watch.panels.you").to_owned());
                        let avatar = self.account_avatar.clone();
                        if let Some(c) = self.post_comments.iter_mut().find(|c| c.id == comment_id) {
                            c.replies.push(CommentItem {
                                id: format!("local-reply-{}", c.replies.len()),
                                has_reply_mention,
                                author_channel_id: None,
                                author_handle: None,
                                author,
                                avatar_url: avatar,
                                published: i18n::t("playback.just_now").to_owned(),
                                likes: String::new(),
                                text,
                                reply_count_text: String::new(),
                                replies_token: None,
                                reply_params: None,
                                replies: Vec::new(),
                                replies_loading: false,
                                is_liked: false,
                                like_action_params: None,
                                unlike_action_params: None,
                                is_pinned: false,
                                has_creator_heart: false,
                            });
                        }
                        self.toast(i18n::t("playback.reply_posted"));
                    } else {
                        self.with_matching_slot(&video_id, |app, _is_shorts| {
                            let author = app
                                .account_name
                                .clone()
                                .unwrap_or_else(|| i18n::t("watch.panels.you").to_owned());
                            let avatar = app.account_avatar.clone();
                            if let Some(c) = app.comments.iter_mut().find(|c| c.id == comment_id) {
                                c.replies.push(CommentItem {
                                    id: format!("local-reply-{}", c.replies.len()),
                                    has_reply_mention,
                                    author_channel_id: None,
                                    author_handle: None,
                                    author,
                                    avatar_url: avatar,
                                    published: i18n::t("playback.just_now").to_owned(),
                                    likes: String::new(),
                                    text,
                                    reply_count_text: String::new(),
                                    replies_token: None,
                                    reply_params: None,
                                    replies: Vec::new(),
                                    replies_loading: false,
                                    is_liked: false,
                                    like_action_params: None,
                                    unlike_action_params: None,
                                    is_pinned: false,
                                    has_creator_heart: false,
                                });
                            }
                            app.toast(i18n::t("playback.reply_posted"));
                        });
                    }
                }
                Response::CommentActionUpdated {
                    video_id,
                    comment_id,
                    liked,
                } => {
                    if self.expanded_post_id.as_deref() == Some(video_id.as_str()) {
                        for c in &mut self.post_comments {
                            if c.id == comment_id {
                                c.is_liked = liked;
                            }
                            for r in &mut c.replies {
                                if r.id == comment_id {
                                    r.is_liked = liked;
                                }
                            }
                        }
                    } else {
                        self.with_matching_slot(&video_id, |app, _is_shorts| {
                            for c in &mut app.comments {
                                if c.id == comment_id {
                                    c.is_liked = liked;
                                }
                                for r in &mut c.replies {
                                    if r.id == comment_id {
                                        r.is_liked = liked;
                                    }
                                }
                            }
                        });
                    }
                }
                Response::LiveChatLoaded {
                    video_id,
                    messages,
                    next_token,
                    send_params,
                    restricted_message,
                    emotes,
                    view_options,
                    viewer_is_member,
                    viewer_badge_url,
                    poll_interval_ms,
                    is_replay,
                    poll_action,
                    generation,
                } => {
                    for em in &emotes {
                        if em.category == crate::model::LiveChatEmoteCategory::YouTube
                            && !self.yt_global_emotes.iter().any(|x| x.emoji_id == em.emoji_id)
                        {
                            self.yt_global_emotes.push(em.clone());
                        }
                    }
                    self.with_matching_slot(&video_id, |app, _is_shorts| {
                        // Drop late responses from before a seek, tab reset, or view switch.
                        if generation != app.live_chat_generation {
                            return;
                        }
                        app.live_chat_in_flight = false;
                        if send_params.is_some() {
                            app.live_chat_send_params = send_params;
                            app.live_chat_restricted_msg = None;
                        } else if let Some(msg) = restricted_message {
                            app.live_chat_send_params = None;
                            let keep_existing = app
                                .live_chat_restricted_msg
                                .as_ref()
                                .is_some_and(|cur| cur.len() > msg.len() && cur.contains(&msg));
                            if !keep_existing {
                                app.live_chat_restricted_msg = Some(msg);
                            }
                        }
                        if !view_options.is_empty() {
                            app.live_chat_view_options = view_options;
                        }
                        // Polls without a composer carry no update. Replace both
                        // fields together so an old badge image cannot survive.
                        if let Some(member) = viewer_is_member {
                            let confirmed = member && app.signed_in;
                            app.live_chat_viewer_is_member = Some(confirmed);
                            app.live_chat_viewer_badge_url = if confirmed { viewer_badge_url } else { None };
                        }
                        app.live_chat_is_replay |= is_replay;
                        for em in emotes {
                            if let Some(existing) = app
                                .live_chat_emotes
                                .iter_mut()
                                .find(|x| x.emoji_id == em.emoji_id)
                            {
                                if existing.url.is_none() && em.url.is_some() {
                                    existing.url = em.url;
                                }
                                if existing.is_locked && !em.is_locked {
                                    existing.is_locked = false;
                                }
                                if existing.search_terms.is_empty() && !em.search_terms.is_empty() {
                                    existing.search_terms = em.search_terms;
                                }
                            } else {
                                app.live_chat_emotes.push(em);
                            }
                        }
                        let saved_votes = app.live_poll_votes.clone();
                        let mut poll_to_record: Option<crate::model::LiveChatPoll> = None;
                        if let Some(action) = poll_action {
                            apply_live_chat_poll_action(
                                &video_id,
                                &mut app.live_chat_poll,
                                &mut app.live_chat_poll_collapsed,
                                &saved_votes,
                                action,
                            );
                            if let Some(ref p) = app.live_chat_poll {
                                if p.choices.iter().any(|c| c.selected) {
                                    poll_to_record = Some(p.clone());
                                }
                            }
                        }
                        if let Some(p) = poll_to_record {
                            app.record_live_poll_vote(&video_id, &p);
                        }
                        if app.live_chat_is_replay {
                            let pos_ms = (app.playback.time_pos.max(0.0) * 1000.0) as u64;
                            crate::ui::playback::ingest_replay_messages(
                                &mut app.live_chat,
                                &mut app.live_chat_replay_pending,
                                messages,
                                pos_ms,
                                1500,
                            );
                        } else {
                            for m in messages {
                                if !app.live_chat.iter().any(|x| x.id == m.id) {
                                    app.live_chat.push(m);
                                }
                            }
                            if app.live_chat.len() > 250 {
                                let drop_n = app.live_chat.len() - 250;
                                app.live_chat.drain(..drop_n);
                            }
                        }
                        app.live_chat_token = next_token;
                        let wait_ms = if app.live_chat_is_replay {
                            poll_interval_ms.clamp(1500, 4000)
                        } else {
                            poll_interval_ms.clamp(1000, 1800)
                        };
                        app.live_chat_next_poll =
                            Some(Instant::now() + Duration::from_millis(wait_ms));
                    });
                }
                Response::LiveChatSent { video_id, messages } => {
                    self.with_matching_slot(&video_id, |app, _is_shorts| {
                        for m in messages {
                            if !app.live_chat.iter().any(|x| x.id == m.id) {
                                app.live_chat.push(m);
                            }
                        }
                        if app.live_chat.len() > 250 {
                            let drop_n = app.live_chat.len() - 250;
                            app.live_chat.drain(..drop_n);
                        }
                        app.live_chat_next_poll =
                            Some(Instant::now() + Duration::from_millis(900));
                    });
                }
                Response::LiveChatPollUpdated { video_id, action } => {
                    let saved_votes = self.live_poll_votes.clone();
                    let mut poll_to_record: Option<crate::model::LiveChatPoll> = None;
                    self.with_matching_slot(&video_id, |app, _is_shorts| {
                        apply_live_chat_poll_action(
                            &video_id,
                            &mut app.live_chat_poll,
                            &mut app.live_chat_poll_collapsed,
                            &saved_votes,
                            action,
                        );
                        if let Some(ref p) = app.live_chat_poll {
                            if p.choices.iter().any(|c| c.selected) {
                                poll_to_record = Some(p.clone());
                            }
                        }
                    });
                    if let Some(p) = poll_to_record {
                        self.record_live_poll_vote(&video_id, &p);
                    }
                }
                Response::HistoryRemoved => {
                    self.toast(i18n::t("playback.removed_history"));
                }
                Response::FeedFeedbackSent => {}
                Response::LikeUpdated { video_id, liked } => {
                    self.with_matching_slot(&video_id, |app, _is_shorts| {
                        if let Some(w) = &mut app.watch {
                            w.is_liked = liked;
                            if liked {
                                w.is_disliked = false;
                            }
                        }
                    });
                    self.toast(if liked {
                        i18n::t("playback.added_liked")
                    } else {
                        i18n::t("playback.removed_like")
                    });
                }
                Response::DislikeUpdated { video_id, disliked } => {
                    self.with_matching_slot(&video_id, |app, _is_shorts| {
                        if let Some(w) = &mut app.watch {
                            w.is_disliked = disliked;
                            if disliked {
                                w.is_liked = false;
                            }
                        }
                    });
                    self.toast(if disliked {
                        i18n::t("playback.disliked_video")
                    } else {
                        i18n::t("playback.removed_dislike")
                    });
                }
                Response::WatchLaterUpdated => {}
                Response::UpcomingReminderSet {
                    video_id,
                    reminder_set,
                    ok,
                    error,
                } => {
                    self.set_upcoming_reminder_flag(&video_id, reminder_set);
                    if !ok {
                        if let Some(err) = error {
                            self.toast(err);
                        }
                    }
                }
                Response::PlaylistEdited {
                    playlist_title,
                    added,
                } => {
                    self.toast(if added {
                        i18n::tf("playback.saved_to_playlist", &[("title", &playlist_title)])
                    } else {
                        i18n::tf("playback.removed_from_playlist", &[("title", &playlist_title)])
                    });
                }
                Response::PlaylistOptionsLoaded {
                    video_id,
                    mut options,
                } => {
                    if self
                        .playlist_modal_video
                        .as_ref()
                        .is_some_and(|v| v.id == video_id)
                    {
                        self.playlist_options_loading = false;
                        for opt in &mut options {
                            if opt.thumbnail_url.is_none() {
                                opt.thumbnail_url = self
                                    .guide_playlists
                                    .iter()
                                    .find(|g| {
                                        g.browse_id
                                            .strip_prefix("VL")
                                            .unwrap_or(&g.browse_id)
                                            == opt.id.as_str()
                                    })
                                    .and_then(|g| g.thumbnail_url.clone());
                            }
                        }
                        if !options.is_empty() {
                            self.playlist_options = options;
                        }
                    }
                }
                Response::PlaylistThumbsResolved(resolved) => {
                    for gp in &mut self.guide_playlists {
                        let key = gp.browse_id.strip_prefix("VL").unwrap_or(&gp.browse_id);
                        if gp.thumbnail_url.is_none() {
                            if let Some(url) = resolved.get(key) {
                                gp.thumbnail_url = Some(url.clone());
                            }
                        }
                    }
                    for opt in &mut self.playlist_options {
                        if opt.thumbnail_url.is_none() {
                            if let Some(url) = resolved.get(&opt.id) {
                                opt.thumbnail_url = Some(url.clone());
                            }
                        }
                    }
                }
                Response::ChannelAvatarsResolved(resolved) => {
                    for (cid, av) in resolved {
                        self.channel_avatars.insert(cid, av);
                    }
                    self.patch_all_channel_avatars();
                }
                Response::PlaylistCreated {
                    playlist_id,
                    title,
                    privacy,
                    video_count,
                } => {
                    if let Some(pid) = playlist_id.as_deref().filter(|s| !s.is_empty()) {
                        let norm = pid.strip_prefix("VL").unwrap_or(pid);
                        let browse_id = format!("VL{norm}");
                        let video_count_text = match video_count {
                            0 => String::new(),
                            1 => i18n::tf("pages.playlists.video_count_one", &[("count", "1")]),
                            n => {
                                let ns = n.to_string();
                                i18n::tf("pages.playlists.video_count_many", &[("count", &ns)])
                            }
                        };
                        let summary = crate::model::PlaylistSummary {
                            title: title.clone(),
                            browse_id: browse_id.clone(),
                            subtitle: video_count_text.clone(),
                            thumbnail_url: None,
                            video_count_text,
                            privacy: Some(privacy),
                            updated_text: String::new(),
                            owner_name: self.account_name.clone().unwrap_or_default(),
                            is_owned: true,
                        };
                        let already_listed = self.guide_playlists.iter().any(|gp| {
                            gp.browse_id.strip_prefix("VL").unwrap_or(&gp.browse_id) == norm
                        });
                        if !already_listed {
                            self.guide_playlists.insert(0, summary.clone());
                        }
                        self.pending_created_playlists.retain(|(p, _)| {
                            p.browse_id.strip_prefix("VL").unwrap_or(&p.browse_id) != norm
                        });
                        self.pending_created_playlists.push((summary, Instant::now()));
                    }
                    self.toast(i18n::tf("playback.created_playlist", &[("title", &title)]));
                }
                Response::PlaylistDeleted { playlist_id, title } => {
                    let norm_id = playlist_id.strip_prefix("VL").unwrap_or(&playlist_id);
                    self.pending_created_playlists.retain(|(p, _)| {
                        p.browse_id.strip_prefix("VL").unwrap_or(&p.browse_id) != norm_id
                    });
                    self.guide_playlists.retain(|gp| {
                        gp.browse_id.strip_prefix("VL").unwrap_or(&gp.browse_id) != norm_id
                    });
                    self.playlist_options.retain(|opt| opt.id != norm_id);
                    if self
                        .active_playlist_id
                        .as_deref()
                        .map(|id| id.strip_prefix("VL").unwrap_or(id))
                        == Some(norm_id)
                    {
                        self.active_playlist_id = None;
                        self.playlist_items.clear();
                        if self.page == Page::Playlist {
                            self.page = Page::Playlists;
                        }
                    }
                    self.toast(i18n::tf("playback.deleted_playlist", &[("title", &title)]));
                }
                Response::PlaylistQueued { title, mut items } => {
                    self.ingest_resume_metadata(&mut items);
                    self.ingest_and_request_avatars(&mut items);
                    let cur_id = self.watch.as_ref().map(|w| w.id.as_str());
                    let mut added = 0usize;
                    for it in items {
                        if it.playlist_browse_id.is_none()
                            && cur_id != Some(it.id.as_str())
                            && !self.queue.iter().any(|q| q.id == it.id)
                        {
                            self.queue.push(it);
                            added += 1;
                        }
                    }
                    if added > 0 {
                        self.persist_queue();
                        let key = if added == 1 {
                            "playback.added_pl_queue_one"
                        } else {
                            "playback.added_pl_queue_many"
                        };
                        self.toast(i18n::tf(
                            key,
                            &[("count", &added.to_string()), ("title", &title)],
                        ));
                    } else {
                        self.toast(i18n::tf("playback.all_pl_in_queue", &[("title", &title)]));
                    }
                }
                Response::PlaylistMetaUpdated {
                    playlist_id,
                    title,
                    description,
                    privacy,
                } => {
                    let norm_id = playlist_id.strip_prefix("VL").unwrap_or(&playlist_id);
                    if self
                        .active_playlist_id
                        .as_deref()
                        .map(|id| id.strip_prefix("VL").unwrap_or(id))
                        == Some(norm_id)
                    {
                        if let Some(t) = &title {
                            self.active_playlist_title = t.clone();
                        }
                        if let Some(d) = &description {
                            self.active_playlist_description = d.clone();
                        }
                        if let Some(p) = privacy {
                            self.active_playlist_privacy = Some(p);
                        }
                    }
                    for gp in &mut self.guide_playlists {
                        if gp.browse_id.strip_prefix("VL").unwrap_or(&gp.browse_id) == norm_id {
                            if let Some(t) = &title {
                                gp.title = t.clone();
                            }
                            if let Some(p) = privacy {
                                gp.privacy = Some(p);
                            }
                        }
                    }
                    if let Some(t) = title {
                        for opt in &mut self.playlist_options {
                            if opt.id == norm_id {
                                opt.title = t.clone();
                            }
                        }
                    }
                    self.toast(i18n::t("playback.updated_playlist"));
                }
                Response::BatchSubscribeProgress {
                    done,
                    total,
                    subscribed,
                    failed,
                    finished,
                } => {
                    if finished {
                        self.batch_subscribe_progress = None;
                        if failed > 0 {
                            self.toast(i18n::tf(
                                "playback.sub_batch_partial",
                                &[
                                    ("ok", &subscribed.to_string()),
                                    ("total", &total.to_string()),
                                    ("failed", &failed.to_string()),
                                ],
                            ));
                        } else {
                            self.toast(i18n::tf(
                                "playback.sub_batch_ok",
                                &[("ok", &subscribed.to_string())],
                            ));
                        }
                        if self.signed_in {
                            let _ = self.backend.tx.send(Request::LoadSubscribedChannels {
                                params: None,
                                continuation: None,
                                append: false,
                            });
                        }
                    } else {
                        self.batch_subscribe_progress = Some((done, total, subscribed, failed));
                    }
                }
                Response::SubscribeUpdated {
                    channel_id,
                    subscribed,
                } => {
                    for w in self
                        .watch
                        .as_mut()
                        .into_iter()
                        .chain(self.bg_player_tabs.iter_mut().filter_map(|b| b.watch.as_mut()))
                        .chain(self.shorts_slot.watch.as_mut())
                    {
                        if w.channel_id.as_deref() == Some(channel_id.as_str()) {
                            w.is_subscribed = subscribed;
                        }
                    }
                    if let Some(ci) = &mut self.channel_info {
                        if ci.id == channel_id {
                            ci.is_subscribed = subscribed;
                        }
                    }
                    for ch in &mut self.search_channels {
                        if ch.id == channel_id {
                            ch.is_subscribed = subscribed;
                        }
                    }
                    for ch in &mut self.all_subs_channels {
                        if ch.id == channel_id {
                            ch.is_subscribed = subscribed;
                        }
                    }
                    if !subscribed {
                        self.guide_channels.retain(|g| g.browse_id != channel_id);
                    }
                    if subscribed {
                        // If viewing a Subscribers-only livestream, fetch a fresh live chat token
                        // via `next` so YouTube re-evaluates eligibility & unlocks the composer.
                        if let Some(w) = &self.watch {
                            if w.channel_id.as_deref() == Some(channel_id.as_str())
                                && self.live_chat_send_params.is_none()
                                && !self.live_chat_is_replay
                            {
                                let _ = self.backend.tx.send(Request::RefreshLiveChat {
                                    generation: self.live_chat_generation,
                                    video_id: w.id.clone(),
                                });
                            }
                        }
                    }
                    self.toast(if subscribed {
                        i18n::t("common.subscribed")
                    } else {
                        i18n::t("playback.unsubscribed")
                    });
                }
                Response::NotificationsCountLoaded(count) => {
                    self.unread_notifications = count;
                }
                Response::NotificationsLoaded {
                    mut items,
                    unseen_count,
                    seen_params,
                } => {
                    self.notifications_loading = false;
                    self.notifications_seen_params = seen_params.clone();
                    self.notifications_loaded_at = Some(Instant::now());
                    for n in &mut items {
                        if let Some(vid) = &n.video_id {
                            if self.seen_fallback_notif_ids.contains(vid) {
                                n.read = true;
                            }
                        }
                    }
                    if seen_params.is_none() {
                        if self.notifications_open {
                            for n in &items {
                                if let Some(vid) = &n.video_id {
                                    self.seen_fallback_notif_ids.insert(vid.clone());
                                }
                            }
                            self.unread_notifications = 0;
                        } else {
                            self.unread_notifications =
                                items.iter().filter(|n| !n.read).count() as u32;
                        }
                    } else {
                        self.unread_notifications = unseen_count;
                        if self.notifications_open {
                            for n in &items {
                                if let Some(vid) = &n.video_id {
                                    self.seen_fallback_notif_ids.insert(vid.clone());
                                }
                            }
                            if unseen_count > 0 {
                                if let Some(p) = seen_params {
                                    let _ = self
                                        .backend
                                        .tx
                                        .send(Request::MarkNotificationsSeen { params: p });
                                }
                            }
                        }
                    }
                    self.notifications = items;
                }
                Response::ChannelNotificationLevelUpdated { channel_id, level } => {
                    for w in self
                        .watch
                        .as_mut()
                        .into_iter()
                        .chain(self.bg_player_tabs.iter_mut().filter_map(|b| b.watch.as_mut()))
                        .chain(self.shorts_slot.watch.as_mut())
                    {
                        if w.channel_id.as_deref() == Some(channel_id.as_str()) {
                            w.notifications.level = level;
                        }
                    }
                    if let Some(ci) = &mut self.channel_info {
                        if ci.id == channel_id {
                            ci.notifications.level = level;
                        }
                    }
                    for ch in &mut self.all_subs_channels {
                        if ch.id == channel_id {
                            ch.notifications.level = level;
                        }
                    }
                    self.toast(i18n::tf(
                        "playback.notifications_toast",
                        &[("level", level.label())],
                    ));
                }
                Response::DownloadProgress { job_id, progress } => {
                    if let Some(dl) = self
                        .active_downloads
                        .iter_mut()
                        .find(|d| d.id == job_id && d.state == DownloadState::Downloading)
                    {
                        dl.percent = progress.percent.max(dl.percent);
                        if !progress.speed.is_empty() {
                            dl.speed = progress.speed;
                        }
                        if !progress.total_size.is_empty() {
                            dl.total_size = progress.total_size;
                        }
                        if !progress.downloaded_size.is_empty() {
                            dl.downloaded_size = progress.downloaded_size;
                        }
                        if !progress.eta.is_empty() {
                            dl.eta = progress.eta;
                        }
                        if !progress.status.is_empty() {
                            dl.status = progress.status;
                        }
                    }
                }
                Response::VideoDownloaded {
                    job_id,
                    title,
                    outcome,
                } => {
                    match outcome {
                        crate::ytdlp::DownloadOutcome::Completed(path) => {
                            if let Some(dl) =
                                self.active_downloads.iter_mut().find(|d| d.id == job_id)
                            {
                                dl.state = DownloadState::Completed;
                                dl.percent = 1.0;
                                dl.speed.clear();
                                dl.eta.clear();
                                dl.error = None;
                                dl.status = i18n::t("pages.downloads.status_done").to_owned();
                                dl.output_path = Some(path.clone());
                            }
                            let fname = path
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("file");
                            self.toast(i18n::tf("playback.downloaded_file", &[("file", fname)]));
                        }
                        crate::ytdlp::DownloadOutcome::Paused => {
                            if let Some(dl) =
                                self.active_downloads.iter_mut().find(|d| d.id == job_id)
                            {
                                if dl.state != DownloadState::Queued {
                                    dl.state = DownloadState::Paused;
                                    dl.speed.clear();
                                    dl.eta.clear();
                                    dl.status =
                                        i18n::t("pages.downloads.status_paused").to_owned();
                                }
                            }
                        }
                        crate::ytdlp::DownloadOutcome::Cancelled => {
                            self.active_downloads.retain(|d| d.id != job_id);
                        }
                        crate::ytdlp::DownloadOutcome::Failed(err) => {
                            if let Some(dl) =
                                self.active_downloads.iter_mut().find(|d| d.id == job_id)
                            {
                                dl.state = DownloadState::Failed;
                                dl.speed.clear();
                                dl.eta.clear();
                                dl.status = i18n::t("pages.downloads.status_failed").to_owned();
                                dl.error = Some(err.clone());
                            }
                            self.toast(i18n::tf(
                                "playback.download_failed",
                                &[("title", &title), ("err", &err)],
                            ));
                        }
                    }
                    self.pump_download_queue();
                }
                Response::DownloadProbeReady { video_id, result } => {
                    if let Some(modal) = self.download_modal.as_mut() {
                        if let DownloadModalTarget::Single {
                            video_id: ref mvid,
                            ref mut title,
                            ref mut duration_secs,
                            ref mut probe,
                            ref mut probing,
                            ref mut probe_error,
                        } = modal.target
                        {
                            if *mvid == video_id {
                                *probing = false;
                                match result {
                                    Ok(info) => {
                                        if let Some(ref t) = info.title {
                                            if title.is_empty() || title.starts_with("Video ") {
                                                *title = t.clone();
                                            }
                                        }
                                        if info.duration_secs > 0.0 {
                                            *duration_secs = info.duration_secs;
                                        }
                                        if !info.video_options.is_empty() {
                                            let best_fit = info
                                                .video_options
                                                .iter()
                                                .find(|o| o.height <= modal.selected_height)
                                                .or_else(|| info.video_options.first())
                                                .map(|o| o.height);
                                            if let Some(h) = best_fit {
                                                modal.selected_height = h;
                                            }
                                        }
                                        *probe = Some(info);
                                        *probe_error = None;
                                    }
                                    Err(e) => {
                                        *probe_error = Some(e);
                                    }
                                }
                            }
                        }
                    }
                }
                Response::BatchDownloadResolved {
                    title,
                    items,
                    error,
                } => {
                    if let Some(modal) = self.download_modal.as_mut() {
                        if let DownloadModalTarget::Batch {
                            ref mut heading,
                            items: ref mut existing,
                            ref mut url_input,
                            ref mut resolving,
                            ref mut resolve_error,
                            ..
                        } = modal.target
                        {
                            *resolving = false;
                            if let Some(err) = error {
                                *resolve_error = Some(err);
                            } else {
                                *resolve_error = None;
                                if let Some(t) = title {
                                    if heading.is_empty() {
                                        *heading = t;
                                    }
                                }
                                let mut seen: std::collections::HashSet<String> =
                                    existing.iter().map(|e| e.video_id.clone()).collect();
                                for it in items {
                                    if seen.insert(it.id.clone()) {
                                        existing.push(BatchDownloadEntry {
                                            video_id: it.id,
                                            title: it.title,
                                            channel: it.channel,
                                            duration_secs: crate::ytdlp::parse_duration_text_secs(
                                                &it.duration_text,
                                            ),
                                            selected: true,
                                        });
                                    }
                                }
                                url_input.clear();
                            }
                        }
                    }
                }
                Response::SponsorSegments {
                    video_id,
                    segments,
                    ok,
                } => {
                    self.sponsorblock_last_ok = Some(ok);
                    if ok {
                        if self.sponsorblock_cache.len() >= 200 {
                            self.sponsorblock_cache.clear();
                        }
                        self.sponsorblock_cache
                            .insert(video_id.clone(), segments.clone());
                    }
                    if self.active_watch_id.as_deref() == Some(video_id.as_str())
                        || self.watch.as_ref().is_some_and(|w| w.id == video_id)
                    {
                        self.sponsor_segments = segments.clone();
                    }
                    for slot in &mut self.bg_player_tabs {
                        if slot.matches_video(&video_id) {
                            slot.sponsor_segments = segments.clone();
                        }
                    }
                    if self.shorts_slot.matches_video(&video_id) {
                        self.shorts_slot.sponsor_segments = segments;
                    }
                }
                Response::DeArrowLoaded {
                    video_id,
                    title,
                    thumbnail_url,
                    ok,
                } => {
                    self.dearrow_inflight.remove(&video_id);
                    if ok {
                        self.dearrow_failed_at.remove(&video_id);
                        let cache = std::sync::Arc::make_mut(&mut self.dearrow_cache);
                        if cache.len() >= 800 {
                            cache.clear();
                        }
                        cache.insert(video_id, (title, thumbnail_url));
                    } else {
                        if self.dearrow_failed_at.len() >= 200 {
                            self.dearrow_failed_at
                                .retain(|_, t| t.elapsed() < Duration::from_secs(60));
                        }
                        self.dearrow_failed_at.insert(video_id, Instant::now());
                    }
                }
                Response::DislikesLoaded {
                    video_id,
                    dislikes_text,
                } => {
                    self.ryd_inflight.remove(&video_id);
                    if let Some(text) = dislikes_text {
                        if self.ryd_cache.len() >= 300 {
                            self.ryd_cache.clear();
                        }
                        self.ryd_cache.insert(video_id.clone(), text.clone());
                        for w in self
                            .watch
                            .as_mut()
                            .into_iter()
                            .chain(self.bg_player_tabs.iter_mut().filter_map(|b| b.watch.as_mut()))
                            .chain(self.shorts_slot.watch.as_mut())
                        {
                            if w.id == video_id {
                                w.dislikes_text = Some(text.clone());
                            }
                        }
                    }
                }
                Response::SignedIn {
                    name,
                    avatar,
                    channel_id,
                    restored,
                } => {
                    let was_signed_in = self.signed_in;
                    if !restored || !was_signed_in
                        || (channel_id.is_some() && channel_id != self.account_channel_id)
                    {
                        self.reset_chat_viewer();
                    }
                    self.signed_in = true;
                    self.signing_in = false;
                    if !restored {
                        self.has_saved_browser_login = true;
                    }
                    if name.is_some() || !restored {
                        self.account_name = name;
                    }
                    if avatar.is_some() || !restored {
                        self.account_avatar = avatar;
                    }
                    if channel_id.is_some() || !restored {
                        self.account_channel_id = channel_id;
                    }
                    if was_signed_in && !restored {
                        self.guide_channels.clear();
                        self.guide_playlists.clear();
                        self.pending_created_playlists.clear();
                        self.subs_items.clear();
                        self.subs_continuation = None;
                        self.all_subs_channels.clear();
                        self.all_subs_sort_options.clear();
                        self.all_subs_continuation = None;
                        self.all_subs_loading = false;
                        self.playlist_items.clear();
                        self.active_playlist_id = None;
                        self.notifications.clear();
                        self.unread_notifications = 0;
                        self.notifications_seen_params = None;
                        self.notifications_loaded_at = None;
                        self.seen_fallback_notif_ids.clear();
                        self.remote_history.clear();
                        self.remote_history_continuation = None;
                        self.history_feedback_tokens.clear();
                    }
                    // A restored profile metadata update does not start a Home request.
                    if !restored {
                        self.home_is_fallback = false;
                        self.home_items.clear();
                        self.home_chips.clear();
                        self.home_continuation = None;
                        self.home_loading = true;
                    }
                    if self
                        .last_error
                        .as_deref()
                        .is_some_and(Self::is_feed_only_error)
                    {
                        self.last_error = None;
                    }
                    if !restored {
                        if self.page != Page::Shorts {
                            self.reset_shorts_feed_state(true);
                        } else {
                            self.shorts_sequence_continuation = None;
                            self.shorts_sequence_loading = false;
                        }
                    }
                    if !restored
                        || (!was_signed_in && self.notifications_loaded_at.is_none())
                        || (self.notifications_loaded_at.is_none() && !self.notifications_loading)
                    {
                        self.notifications_loading = true;
                        let _ = self.backend.tx.send(Request::LoadNotifications);
                    }
                    if !restored {
                        self.remote_search_history.clear();
                        self.search_history_delete_urls.clear();
                        self.removed_search_history.clear();
                        self.search_suggestions.clear();
                        self.last_suggest_query.clear();
                        self.search_suggest_idx = None;
                        self.search_history_synced_at = None;
                    }
                    if !self.incognito_mode
                        && (!restored || self.search_history_synced_at.is_none())
                    {
                        let _ = self.backend.tx.send(Request::SearchSuggest {
                            query: String::new(),
                            incognito: false,
                        });
                    }
                    if !restored {
                        self.toast(i18n::t("playback.signed_in_yt"));
                    }
                }
                Response::SignedOut { kept_browser_login } => {
                    self.reset_signed_out_state();
                    self.sign_out_modal_open = false;
                    self.has_saved_browser_login =
                        kept_browser_login && self.backend.data_dir.join("login-webview").exists();
                    self.toast(if kept_browser_login {
                        i18n::t("playback.signed_out_saved")
                    } else {
                        i18n::t("playback.signed_out_cleared")
                    });
                }
                Response::SavedAccountsUpdated(list) => {
                    self.saved_accounts = list;
                    self.signing_in = false;
                }
                Response::LoginBrowserCleared => {
                    self.has_saved_browser_login = false;
                    self.saved_accounts.clear();
                    self.clearing_browser_login = false;
                    self.toast(i18n::t("playback.cleared_saved_accts"));
                }
                Response::SessionRestoreSignedOut => {
                    if self.signed_in {
                        self.reset_signed_out_state();
                    }
                }
                Response::SessionRevoked => {
                    self.reset_signed_out_state();
                    self.toast(i18n::t("playback.session_expired"));
                }
                Response::TvAuthStatus { linked } => {
                    let was_pending = self.tv_link_pending;
                    let was_linked = self.tv_auth_linked;
                    self.tv_auth_linked = linked;
                    self.tv_link_pending = false;
                    self.tv_link_code = None;
                    self.tv_link_url = None;
                    self.tv_link_error = None;
                    if linked && was_pending {
                        let should_reload = (self.used_ytdlp || self.last_error.is_some())
                            && (self.watch.is_some() || self.active_watch_id.is_some());
                        if should_reload {
                            self.last_error = None;
                            self.reload_active_stream();
                            self.toast(i18n::t("playback.tv_linked_reload"));
                        } else {
                            self.toast(i18n::t("playback.tv_linked_ok"));
                        }
                    } else if !linked && was_linked {
                        self.toast(i18n::t("playback.tv_unlinked"));
                    }
                }
                Response::TvLinkCode {
                    user_code,
                    activate_url,
                } => {
                    self.tv_link_pending = true;
                    self.tv_link_code = Some(user_code);
                    self.tv_link_url = Some(activate_url.clone());
                    self.tv_link_error = None;
                    ctx.open_url(egui::OpenUrl::new_tab(activate_url));
                }
                Response::TvLinkFailed(msg) => {
                    self.tv_link_pending = false;
                    self.tv_link_code = None;
                    self.tv_link_url = None;
                    self.tv_link_error = Some(msg.clone());
                    self.toast(msg);
                }
                Response::FallbackToYtdlp { video_id } => {
                    if self.active_watch_id.as_deref() == Some(video_id.as_str())
                        && (self.watch_loading
                            || self.stream_recovering.as_deref() == Some(video_id.as_str()))
                    {
                        self.resolving_ytdlp = true;
                    }
                }
                Response::DetectedLocation(gl) => {
                    if !gl.trim().is_empty() {
                        self.detected_yt_location = gl.trim().to_ascii_uppercase();
                    }
                }
                Response::NetworkProbe { online } => {
                    self.net_probe_inflight = false;
                    let was_offline = self.net_online == Some(false);
                    self.net_online = Some(online);
                    if online {
                        if let Some(err) = self.last_error.as_deref() {
                            let info = crate::ui::classify_stream_notice(err, Some(true));
                            if info.kind == crate::ui::StreamNoticeKind::Network
                                && !self.net_auto_reloaded
                                && self.is_stream_error_active()
                                && !self.watch_loading
                                && self.stream_recovering.is_none()
                            {
                                self.net_auto_reloaded = true;
                                if was_offline {
                                    self.toast(i18n::t("playback.conn_restored"));
                                }
                                self.reload_active_stream();
                            }
                        }
                    }
                }
                Response::LibmpvDownloadProgress(progress) => {
                    self.mpv_download_progress = Some(progress);
                }
                Response::LibmpvDownloaded(res) => {
                    self.downloading_mpv = false;
                    self.mpv_download_progress = None;
                    match res {
                        Ok(path) => {
                            self.libmpv_installed = true;
                            self.mpv_error = None;
                            if let Some(gpa) = self.get_proc_address.clone() {
                                match MpvPlayer::new(&self.backend.data_dir, gpa, ctx.clone()) {
                                    Ok(player) => {
                                        player.set_volume(self.volume);
                                        player.set_hwdec(self.hwdec_mode);
                                        self.configure_mpv_player(&player);
                                        let old_mpv = self.mpv.take();
                                        self.retire_mpv(old_mpv);
                                        self.mpv = Some(player);
                                        self.toast(i18n::tf(
                                            "playback.libmpv_ready",
                                            &[("path", &path.display().to_string())],
                                        ));
                                    }
                                    Err(e) => self.mpv_error = Some(format!("{e:#}")),
                                }
                            }
                        }
                        Err(e) => {
                            self.mpv_error = Some(i18n::tf(
                                "playback.libmpv_dl_failed",
                                &[("err", &e.to_string())],
                            ))
                        }
                    }
                }
                Response::StreamToolsUpdated { status, ok } => {
                    self.updating_stream_tools = false;
                    self.stream_tools_status = Some(status.clone());
                    if ok {
                        self.toast(status);
                    } else {
                        self.toast(i18n::tf(
                            "playback.stream_tools_toast",
                            &[("status", &status)],
                        ));
                    }
                }
                Response::UpdateCheckResult(res) => {
                    self.update_checking = false;
                    match res {
                        Ok(info) => {
                            let newer = info.is_newer;
                            let tag = info.tag_name.clone();
                            self.update_error = None;
                            self.update_info = Some(info);
                            if newer {
                                if self.skipped_update_version != tag {
                                    self.update_prompt_open = true;
                                } else {
                                    self.toast(i18n::tf(
                                        "playback.update_avail_toast",
                                        &[("tag", &tag)],
                                    ));
                                }
                            }
                        }
                        Err(e) => {
                            self.update_error = Some(e);
                        }
                    }
                }
                Response::UpdateDownloadProgress { downloaded, total } => {
                    self.update_download_progress = Some((downloaded, total));
                }
                Response::UpdateDownloaded(res) => {
                    self.update_downloading = false;
                    self.update_download_progress = None;
                    match res {
                        Ok(path) => {
                            let fname = path
                                .file_name()
                                .and_then(|s| s.to_str())
                                .unwrap_or("update");
                            self.toast(i18n::tf("playback.downloaded_update", &[("file", fname)]));
                            self.update_downloaded_path = Some(path);
                            self.update_prompt_open = false;
                            #[cfg(windows)]
                            {
                                self.update_restart_prompt_open = true;
                            }
                        }
                        Err(e) => {
                            self.toast(i18n::tf(
                                "playback.update_dl_failed",
                                &[("err", &e.to_string())],
                            ));
                        }
                    }
                }
                Response::DiagnosticsReady(snapshot) => {
                    self.diagnostics_loading = false;
                    self.diagnostics_snapshot = Some(snapshot);
                }
                Response::TempCachesCleared { freed_bytes, usage } => {
                    self.diagnostics_clearing_cache = false;
                    if let Some(snap) = &mut self.diagnostics_snapshot {
                        snap.cache = usage;
                    }
                    ctx.forget_all_images();
                    self.dearrow_cache = std::sync::Arc::new(std::collections::HashMap::new());
                    self.dearrow_failed_at.clear();
                    self.ryd_cache.clear();
                    self.sponsorblock_cache.clear();
                    self.channel_avatars.clear();
                    self.avatar_requested.clear();
                    std::thread::spawn(crate::mpv::trim_process_memory);
                    self.toast(i18n::tf(
                        "playback.cleared_caches",
                        &[("size", &crate::diag::format_bytes(freed_bytes))],
                    ));
                }
                Response::AmbientArtReady {
                    key,
                    width,
                    height,
                    rgba,
                    tiled_width,
                    tiled_height,
                    tiled_rgba,
                    palette,
                    accent_pair,
                } => {
                    if width > 0 && height > 0 {
                        super::watch::tab_ambient::remember_art(ctx, &key, &palette);
                    }
                    if let Some((dark_rgb, light_rgb)) = accent_pair {
                        let is_playing = self.playing_video_id_for_accent() == Some(key.as_str());
                        if is_playing || self.ambient_requested_key.as_deref() == Some(key.as_str())
                        {
                            self.playing_accent = Some((key.clone(), dark_rgb, light_rgb));
                            self.sync_theme_and_accent(ctx);
                        }
                    }
                    if width > 0
                        && height > 0
                        && tiled_width > 0
                        && tiled_height > 0
                        && self.ambient_requested_key.as_deref() == Some(key.as_str())
                    {
                        let soft_img = egui::ColorImage::from_rgba_unmultiplied(
                            [width as usize, height as usize],
                            &rgba,
                        );
                        let soft = ctx.load_texture(
                            format!("ambient-soft-{key}"),
                            soft_img,
                            egui::TextureOptions::LINEAR,
                        );
                        let tiled_img = egui::ColorImage::from_rgba_unmultiplied(
                            [tiled_width as usize, tiled_height as usize],
                            &tiled_rgba,
                        );
                        let tiled_opts = egui::TextureOptions {
                            magnification: egui::TextureFilter::Linear,
                            minification: egui::TextureFilter::Linear,
                            mipmap_mode: None,
                            wrap_mode: egui::TextureWrapMode::Repeat,
                        };
                        let tiled = ctx.load_texture(
                            format!("ambient-tiled-{key}"),
                            tiled_img,
                            tiled_opts,
                        );
                        if let Some((_, old)) = self.ambient_tex_soft.take() {
                            self.ambient_prev_soft = Some(old);
                        }
                        self.ambient_prev_palette = self.ambient_palette;
                        self.ambient_palette = palette;
                        self.ambient_tex_soft = Some((key.clone(), soft));
                        self.ambient_tex_tiled = Some((key, tiled));
                        self.ambient_changed_at = Some(Instant::now());
                    }
                }
                Response::DropBoardStatus(online) => {
                    self.dropboard_online = online;
                }
                Response::ScreenshotDone {
                    sent_to_dropboard,
                    saved_name,
                    error,
                } => {
                    if let Some(name) = saved_name {
                        if let Some(err) = error {
                            self.toast(i18n::tf("playback.snapshot_failed", &[("err", &err)]));
                        } else {
                            self.toast(i18n::tf("playback.saved_snapshot", &[("file", &name)]));
                        }
                    } else if sent_to_dropboard {
                        self.dropboard_online = true;
                        self.toast(i18n::t("playback.screenshot_dropboard"));
                    } else if let Some(err) = error {
                        self.toast(i18n::tf("playback.screenshot_failed", &[("err", &err)]));
                    } else {
                        self.dropboard_online = false;
                        self.toast(i18n::t("playback.screenshot_clipboard"));
                    }
                }
                Response::TranscriptLoaded {
                    video_id,
                    cues,
                    error,
                } => {
                    let cfg = self.autocut_config;
                    let ai_cfg = self.ai_cut_config.clone();
                    let in_queue = !self.queue.is_empty() || !self.queue_history.is_empty();
                    self.with_matching_slot(&video_id, |app, is_shorts| {
                        app.transcript_loading = false;
                        app.transcript_error = error;
                        app.video_ai.replace_transcript(&mut app.transcript, cues);
                        app.transcript_last_active_idx = None;
                        let dur = app.playback.duration;
                        app.autocut.rebuild(&app.transcript, cfg, dur);
                        app.maybe_auto_run_autocut_with(cfg, &ai_cfg, is_shorts, in_queue);
                    });
                }
                Response::AiCutReady {
                    request_id,
                    video_id,
                    segments,
                    keep_spans,
                    model,
                    from_cache,
                    error,
                } => {
                    let cfg = self.autocut_config;
                    let mut toast_msg: Option<String> = None;
                    self.with_matching_slot(&video_id, |app, _is_shorts| {
                        if app.autocut.ai_req_id != Some(request_id) {
                            return;
                        }
                        app.autocut.ai_req_id = None;
                        let silent_auto =
                            app.autocut.auto_ran_for_video && !app.autocut.ai_panel_open;
                        app.autocut.ai_loading = false;
                        app.autocut.ai_error = error.clone();
                        if error.is_none() {
                            let count = segments.len();
                            app.autocut.ai_segments = segments;
                            app.autocut.ai_keep_spans = keep_spans;
                            app.autocut.ai_model_used = Some(model.clone());
                            app.autocut.ai_from_cache = from_cache;
                            app.autocut.ai_enabled = count > 0;
                            if !silent_auto {
                                app.autocut.ai_panel_open = true;
                            }
                            app.autocut.bypass_segment = None;
                            app.autocut.last_cut_target = -1.0;
                            app.autocut.recompute_effective(&app.transcript, cfg);
                            let saved = crate::ui::format_duration(app.autocut.ai_saved_secs);
                            let src = if from_cache {
                                i18n::t("playback.aicut_cached_word")
                            } else {
                                model.as_str()
                            };
                            toast_msg = Some(if count > 0 {
                                i18n::tf(
                                    "playback.aicut_ready",
                                    &[
                                        ("count", &count.to_string()),
                                        ("saved", &saved),
                                        ("src", src),
                                    ],
                                )
                            } else {
                                i18n::tf("playback.aicut_none", &[("src", src)])
                            });
                        } else if let Some(err) = &error {
                            toast_msg = if silent_auto {
                                Some(i18n::t("playback.aicut_unavail").to_owned())
                            } else {
                                Some(i18n::tf("playback.aicut_failed", &[("err", err)]))
                            };
                        }
                    });
                    if let Some(msg) = toast_msg {
                        self.toast(msg);
                    }
                }
                Response::VideoSummaryReady {
                    request_id,
                    summary,
                    error,
                } => {
                    self.with_matching_video_ai_slot(
                        |ai| ai.summary_req_id == Some(request_id),
                        |app| {
                            app.video_ai.summary_req_id = None;
                            let req_lang = app.video_ai.summary_req_lang.take();
                            app.video_ai.summary_loading = false;
                            app.video_ai.summary_error = error.clone();
                            if let Some(res) = summary {
                                app.video_ai.summary = Some(res);
                                app.video_ai.summary_lang = req_lang;
                            }
                        },
                    );
                }
                Response::VideoChaptersReady {
                    request_id,
                    chapters,
                    error,
                } => {
                    self.with_matching_video_ai_slot(
                        |ai| ai.chapters_req_id == Some(request_id),
                        |app| {
                            app.video_ai.chapters_req_id = None;
                            let req_lang = app.video_ai.chapters_req_lang.take();
                            app.video_ai.chapters_loading = false;
                            app.video_ai.chapters_error = error.clone();
                            if let Some(res) = chapters {
                                app.video_ai.chapters = Some(res);
                                app.video_ai.chapters_lang = req_lang;
                            }
                        },
                    );
                }
                Response::VideoAiAnswerReady {
                    request_id,
                    answer,
                    model,
                    error,
                } => {
                    self.with_matching_video_ai_slot(
                        |ai| ai.ask_req_id == Some(request_id),
                        |app| {
                            app.video_ai.ask_req_id = None;
                            app.video_ai.ask_loading = false;
                            app.video_ai.ask_error = error.clone();
                            if let Some(text) = answer {
                                app.video_ai
                                    .ask_messages
                                    .push(crate::video_ai::AiChatMessage::assistant(text));
                                app.video_ai.ask_model_used = Some(model);
                            }
                        },
                    );
                }
                Response::AiModelsLoaded {
                    provider,
                    models,
                    error,
                } => {
                    self.ai_models_loading = false;
                    self.ai_models_error = error.clone();
                    if error.is_none() && self.ai_cut_config.provider == provider {
                        let count = models.len();
                        self.ai_fetched_models = models;
                        self.toast(i18n::tf(
                            "playback.loaded_models",
                            &[("count", &count.to_string())],
                        ));
                    }
                }
                Response::TranscriptSttProgress {
                    job_id,
                    video_id,
                    progress,
                    status,
                    partial_cues,
                    detected_lang,
                } => {
                    let cfg = self.autocut_config;
                    self.with_matching_slot(&video_id, |app, _is_shorts| {
                        if !app.stt.running || app.stt.active_job_id != job_id {
                            return;
                        }
                        app.stt.progress = progress;
                        app.stt.status = status;
                        if detected_lang.is_some() {
                            app.stt.detected_lang = detected_lang;
                        }
                        if !partial_cues.is_empty() && partial_cues.len() > app.transcript.len() {
                            app.video_ai.replace_transcript(&mut app.transcript, partial_cues);
                            app.transcript_error = None;
                            app.transcript_last_active_idx = None;
                            let dur = app.playback.duration;
                            app.autocut.rebuild(&app.transcript, cfg, dur);
                        }
                    });
                }
                Response::TranscriptSttDone {
                    job_id,
                    video_id,
                    cues,
                    detected_lang,
                    engine,
                    from_cache,
                    srt_path,
                    error,
                } => {
                    let cfg = self.autocut_config;
                    let ai_cfg = self.ai_cut_config.clone();
                    let auto_inject = self.stt_config.auto_inject_cc;
                    let in_queue = !self.queue.is_empty() || !self.queue_history.is_empty();
                    let mut toast_msg: Option<String> = None;
                    self.with_matching_slot(&video_id, |app, is_shorts| {
                        if !app.stt.running || app.stt.active_job_id != job_id {
                            return;
                        }
                        app.stt.running = false;
                        app.stt.active_job_id = 0;
                        app.stt.cancel = None;
                        if let Some(err) = error {
                            if err != "Cancelled" {
                                app.stt.error = Some(err.clone());
                                app.stt.status.clear();
                                app.stt.is_partial = !app.transcript.is_empty();
                                toast_msg = Some(i18n::tf(
                                    "watch.transcript.stt_failed",
                                    &[("err", &err)],
                                ));
                            }
                            return;
                        }
                        app.stt.progress = 1.0;
                        app.stt.status.clear();
                        app.stt.error = None;
                        app.stt.is_partial = false;
                        app.stt.detected_lang = detected_lang.clone();
                        app.stt.engine_used = Some(engine);
                        app.stt.from_cache = from_cache;
                        app.video_ai.replace_transcript(&mut app.transcript, cues);
                        app.transcript_error = None;
                        app.transcript_last_active_idx = None;
                        let dur = app.playback.duration;
                        app.autocut.rebuild(&app.transcript, cfg, dur);
                        app.maybe_auto_run_autocut_with(cfg, &ai_cfg, is_shorts, in_queue);
                        if auto_inject {
                            if let Some(srt) = srt_path {
                                app.attach_stt_subtitle_track(&srt, detected_lang.as_deref());
                            }
                        }
                        toast_msg = Some(i18n::tf(
                            "watch.transcript.stt_done",
                            &[("count", &app.transcript.len().to_string())],
                        ));
                    });
                    if let Some(msg) = toast_msg {
                        self.toast(msg);
                    }
                }
                Response::SttToolsStatus {
                    status,
                    error,
                    done,
                } => {
                    if done {
                        self.stt_tools_downloading = false;
                    }
                    self.stt_tools_error = error;
                    self.stt_tools_status = (!status.is_empty()).then_some(status);
                }
                Response::RelatedChipLoaded {
                    chip_index,
                    video_id,
                    mode,
                    chip_title,
                    mut items,
                    next_continuation,
                } => {
                    self.with_matching_slot(&video_id, |app, _is_shorts| {
                        if app.up_next_active_chip != chip_index {
                            return;
                        }
                        app.up_next_loading = false;
                        app.ingest_and_request_avatars(&mut items);
                        if let Some(w) = &mut app.watch {
                            if !items.is_empty()
                                || matches!(mode, UpNextFilterMode::All | UpNextFilterMode::Related)
                            {
                                w.related = items;
                                w.related_continuation = next_continuation;
                            }
                            for c in &mut w.related_chips {
                                c.selected = c.title.eq_ignore_ascii_case(&chip_title);
                            }
                        }
                    });
                }
                Response::MoreRelatedLoaded {
                    chip_index,
                    video_id,
                    mut items,
                    next_continuation,
                } => {
                    self.with_matching_slot(&video_id, |app, _is_shorts| {
                        if app.up_next_active_chip != chip_index {
                            return;
                        }
                        app.up_next_loading = false;
                        app.ingest_and_request_avatars(&mut items);
                        if let Some(w) = &mut app.watch {
                            let mut seen: std::collections::HashSet<String> =
                                w.related.iter().map(|it| it.id.clone()).collect();
                            seen.insert(w.id.clone());
                            for it in items {
                                if seen.insert(it.id.clone()) {
                                    w.related.push(it);
                                }
                            }
                            w.related_continuation = next_continuation;
                            if chip_index == 0 {
                                app.related_base = w.related.clone();
                                app.related_base_continuation = w.related_continuation.clone();
                            }
                        }
                    });
                }
                Response::NetworkChanged => {
                    self.net_auto_reloaded = false;
                    self.stream_recovery_attempts = 0;
                    self.network_switched_at = Some(Instant::now());
                    // If playback is already paused on a stream error or buffering, recover
                    // quickly once the new route settles.
                    if !self.watch_loading
                        && self.watch.is_some()
                        && self.stream_recovering.is_none()
                        && self.is_stream_error_active()
                    {
                        self.trigger_stream_recovery(
                            i18n::t("playback.buffering_refresh"),
                            false,
                        );
                    }
                }
                Response::Error(msg) => {
                    if msg.starts_with("Home feed failed:") {
                        self.home_loading = false;
                        if msg.starts_with("Home feed failed: pagination:") {
                            self.home_continuation = None;
                        }
                    } else if msg.starts_with("Search failed:") {
                        self.search_loading = false;
                        if msg.starts_with("Search failed: pagination:") {
                            self.search_continuation = None;
                        }
                    } else if msg.starts_with("Shorts load failed:") {
                        self.shorts_loading = false;
                        self.shorts_sequence_loading = false;
                    } else {
                        self.subs_loading = false;
                        self.all_subs_loading = false;
                        self.playlist_loading = false;
                        self.remote_history_loading = false;
                        self.trending_loading = false;
                        self.shorts_loading = false;
                        self.search_loading = false;
                        self.watch_loading = false;
                        self.watch_loading_since = None;
                        for bg in &mut self.bg_player_tabs {
                            bg.watch_loading = false;
                            bg.watch_loading_since = None;
                        }
                        self.shorts_slot.watch_loading = false;
                        self.shorts_slot.watch_loading_since = None;
                        self.comments_loading = false;
                        self.post_comments_loading = false;
                        self.active_mix_loading = false;
                        self.notifications_loading = false;
                        self.signing_in = false;
                    }
                    self.last_error = Some(msg);
                }
            }
        }
    }
}

fn apply_live_chat_poll_action(
    video_id: &str,
    slot_poll: &mut Option<crate::model::LiveChatPoll>,
    collapsed: &mut bool,
    saved_votes: &[crate::model::SavedLivePollVote],
    action: crate::model::LiveChatPollAction,
) {
    use crate::model::LiveChatPollAction;
    let restore_saved_vote = |poll: &mut crate::model::LiveChatPoll| {
        let server_selected = poll.choices.iter().any(|c| c.selected);
        if server_selected {
            return;
        }
        let key = crate::model::live_poll_vote_key(video_id, poll);
        let alt_key = format!("{video_id}::{}", poll.question);
        if let Some(saved) = saved_votes
            .iter()
            .find(|v| v.key == key || (!poll.question.is_empty() && v.key == alt_key))
        {
            if let Some(ch) = poll.choices.get_mut(saved.choice_idx) {
                ch.selected = true;
            }
            for (i, c) in poll.choices.iter_mut().enumerate() {
                if c.vote_ratio.is_none() {
                    if let Some(&r) = saved.ratios.get(i) {
                        c.vote_ratio = r;
                    }
                }
                if c.vote_percentage.is_empty() {
                    if let Some(pct) = saved.percentages.get(i) {
                        c.vote_percentage = pct.clone();
                    }
                }
            }
        }
    };
    let merge_into_prev = |poll: &mut crate::model::LiveChatPoll, prev: &crate::model::LiveChatPoll| {
        if poll.panel_id.is_none() {
            poll.panel_id = prev.panel_id.clone();
        }
        if poll.poll_id.is_empty() {
            poll.poll_id = prev.poll_id.clone();
        }
        if poll.question.is_empty() {
            poll.question = prev.question.clone();
        }
        if poll.author_avatar_url.is_none() {
            poll.author_avatar_url = prev.author_avatar_url.clone();
        }
        let server_selected = poll.choices.iter().any(|c| c.selected);
        for (c, old) in poll.choices.iter_mut().zip(prev.choices.iter()) {
            if !server_selected && old.selected {
                c.selected = true;
            }
            if c.vote_ratio.is_none() && old.vote_ratio.is_some() {
                c.vote_ratio = old.vote_ratio;
            }
            if c.vote_percentage.is_empty() && !old.vote_percentage.is_empty() {
                c.vote_percentage = old.vote_percentage.clone();
            }
            if c.vote_payload.is_none() {
                c.vote_payload = old.vote_payload.clone();
                c.vote_endpoint = old.vote_endpoint.clone();
            }
        }
    };

    match action {
        LiveChatPollAction::Show(mut poll) => {
            if let Some(prev) = slot_poll.as_ref() {
                let same_poll = (!poll.poll_id.is_empty() && prev.poll_id == poll.poll_id)
                    || (poll.panel_id.is_some() && prev.panel_id == poll.panel_id)
                    || (!poll.question.is_empty() && prev.question == poll.question);
                if same_poll {
                    merge_into_prev(&mut poll, prev);
                } else {
                    *collapsed = false;
                }
            } else {
                *collapsed = false;
            }
            restore_saved_vote(&mut poll);
            *slot_poll = Some(poll);
        }
        LiveChatPollAction::Update(mut poll) => {
            if let Some(prev) = slot_poll.as_ref() {
                merge_into_prev(&mut poll, prev);
            }
            restore_saved_vote(&mut poll);
            *slot_poll = Some(poll);
        }
        LiveChatPollAction::Close { panel_id } => {
            let should_close = match (slot_poll.as_ref(), panel_id.as_deref()) {
                (Some(cur), Some(pid)) => cur.panel_id.as_deref().is_none_or(|p| p == pid),
                (Some(_), None) => true,
                (None, _) => false,
            };
            if should_close {
                *slot_poll = None;
                *collapsed = false;
            }
        }
    }
}
