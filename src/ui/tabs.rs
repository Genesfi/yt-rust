use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::backend::Request;
use crate::i18n;
use crate::model::{
    ChannelNotificationParams, PreferredQuality, ShortsFeedMode, UpNextFilterMode, VideoItem, WatchData,
};
use crate::mpv::{MpvPlayer, PlaybackState};
use crate::ui::state::{Page, PlayerMenu, PlayerSlot, RightTab, SharedWatch, ShortsOutgoing};
use crate::ui::{YtApp, format_duration};

impl YtApp {
    pub(super) fn swap_active_with(&mut self, slot: &mut PlayerSlot) {
        std::mem::swap(&mut self.mpv, &mut slot.mpv);
        std::mem::swap(&mut self.watch, &mut slot.watch);
        std::mem::swap(&mut self.active_watch_id, &mut slot.active_watch_id);
        std::mem::swap(&mut self.watch_loading, &mut slot.watch_loading);
        std::mem::swap(&mut self.watch_loading_since, &mut slot.watch_loading_since);
        std::mem::swap(&mut self.playback, &mut slot.playback);
        std::mem::swap(&mut self.watch_started_at, &mut slot.watch_started_at);
        std::mem::swap(&mut self.active_stream_urls, &mut slot.active_stream_urls);
        std::mem::swap(&mut self.active_live_dvr, &mut slot.active_live_dvr);
        std::mem::swap(&mut self.playing_hls_master, &mut slot.playing_hls_master);
        std::mem::swap(
            &mut self.pending_hls_target_height,
            &mut slot.pending_hls_target_height,
        );
        std::mem::swap(
            &mut self.stream_recovery_attempts,
            &mut slot.stream_recovery_attempts,
        );
        std::mem::swap(&mut self.live_rejoin_attempts, &mut slot.live_rejoin_attempts);
        std::mem::swap(&mut self.stream_recovering, &mut slot.stream_recovering);
        std::mem::swap(
            &mut self.stream_recovering_since,
            &mut slot.stream_recovering_since,
        );
        std::mem::swap(&mut self.access_notice, &mut slot.access_notice);
        std::mem::swap(&mut self.last_error, &mut slot.last_error);
        std::mem::swap(&mut self.net_auto_reloaded, &mut slot.net_auto_reloaded);
        std::mem::swap(&mut self.buffering_since, &mut slot.buffering_since);
        std::mem::swap(&mut self.stall_since, &mut slot.stall_since);
        std::mem::swap(&mut self.stall_last_pos, &mut slot.stall_last_pos);
        std::mem::swap(&mut self.frame_stall_count, &mut slot.frame_stall_count);
        std::mem::swap(&mut self.frame_stall_pos, &mut slot.frame_stall_pos);
        std::mem::swap(&mut self.frame_stall_since, &mut slot.frame_stall_since);
        std::mem::swap(&mut self.hwdec_fallback_tried, &mut slot.hwdec_fallback_tried);
        std::mem::swap(&mut self.last_abr_switch_at, &mut slot.last_abr_switch_at);
        std::mem::swap(&mut self.stable_playback_since, &mut slot.stable_playback_since);
        std::mem::swap(&mut self.last_abr_progress_pos, &mut slot.last_abr_progress_pos);
        std::mem::swap(
            &mut self.abr_initial_format_idx,
            &mut slot.abr_initial_format_idx,
        );
        std::mem::swap(&mut self.abr_target_height, &mut slot.abr_target_height);
        std::mem::swap(&mut self.abr_downgraded, &mut slot.abr_downgraded);
        std::mem::swap(&mut self.abr_upgrade_attempts, &mut slot.abr_upgrade_attempts);
        std::mem::swap(&mut self.abr_tried_formats, &mut slot.abr_tried_formats);
        std::mem::swap(&mut self.seeking_pos, &mut slot.seeking_pos);
        std::mem::swap(&mut self.volume, &mut slot.volume);
        std::mem::swap(&mut self.muted, &mut slot.muted);
        std::mem::swap(&mut self.speed, &mut slot.speed);
        std::mem::swap(&mut self.selected_format_idx, &mut slot.selected_format_idx);
        std::mem::swap(&mut self.selected_audio_idx, &mut slot.selected_audio_idx);
        std::mem::swap(
            &mut self.selected_caption_idx,
            &mut slot.selected_caption_idx,
        );
        std::mem::swap(
            &mut self.selected_caption_tlang,
            &mut slot.selected_caption_tlang,
        );
        std::mem::swap(
            &mut self.secondary_caption_idx,
            &mut slot.secondary_caption_idx,
        );
        std::mem::swap(
            &mut self.secondary_caption_tlang,
            &mut slot.secondary_caption_tlang,
        );
        std::mem::swap(&mut self.audio_only_mode, &mut slot.audio_only_mode);
        std::mem::swap(&mut self.ab_loop_a, &mut slot.ab_loop_a);
        std::mem::swap(&mut self.ab_loop_b, &mut slot.ab_loop_b);
        std::mem::swap(&mut self.transcript, &mut slot.transcript);
        std::mem::swap(&mut self.transcript_loading, &mut slot.transcript_loading);
        std::mem::swap(&mut self.transcript_error, &mut slot.transcript_error);
        std::mem::swap(&mut self.transcript_query, &mut slot.transcript_query);
        std::mem::swap(
            &mut self.transcript_auto_scroll,
            &mut slot.transcript_auto_scroll,
        );
        std::mem::swap(
            &mut self.transcript_last_active_idx,
            &mut slot.transcript_last_active_idx,
        );
        std::mem::swap(
            &mut self.transcript_caption_idx,
            &mut slot.transcript_caption_idx,
        );
        std::mem::swap(&mut self.autocut, &mut slot.autocut);
        std::mem::swap(&mut self.video_ai, &mut slot.video_ai);
        std::mem::swap(&mut self.stt, &mut slot.stt);
        std::mem::swap(&mut self.used_ytdlp, &mut slot.used_ytdlp);
        std::mem::swap(&mut self.stream_source, &mut slot.stream_source);
        std::mem::swap(&mut self.sponsor_segments, &mut slot.sponsor_segments);
        std::mem::swap(&mut self.last_skipped_end, &mut slot.last_skipped_end);
        std::mem::swap(&mut self.sponsor_unskipped, &mut slot.sponsor_unskipped);
        std::mem::swap(&mut self.last_sponsor_skip, &mut slot.last_sponsor_skip);
        std::mem::swap(&mut self.force_start_from_zero, &mut slot.force_start_from_zero);
        std::mem::swap(
            &mut self.active_playing_playlist_id,
            &mut slot.active_playing_playlist_id,
        );
        std::mem::swap(&mut self.pending_resume, &mut slot.pending_resume);
        std::mem::swap(&mut self.link_start, &mut slot.link_start);
        std::mem::swap(&mut self.comments, &mut slot.comments);
        std::mem::swap(&mut self.comments_next_token, &mut slot.comments_next_token);
        std::mem::swap(&mut self.comments_loading, &mut slot.comments_loading);
        std::mem::swap(&mut self.comment_sort_options, &mut slot.comment_sort_options);
        std::mem::swap(
            &mut self.selected_comment_sort,
            &mut slot.selected_comment_sort,
        );
        std::mem::swap(
            &mut self.comment_create_params,
            &mut slot.comment_create_params,
        );
        std::mem::swap(&mut self.comment_draft, &mut slot.comment_draft);
        std::mem::swap(
            &mut self.comment_reply_target_id,
            &mut slot.comment_reply_target_id,
        );
        std::mem::swap(
            &mut self.comment_reply_target_author,
            &mut slot.comment_reply_target_author,
        );
        std::mem::swap(&mut self.comment_reply_draft, &mut slot.comment_reply_draft);
        std::mem::swap(&mut self.comment_emotes, &mut slot.comment_emotes);
        std::mem::swap(&mut self.show_chapters, &mut slot.show_chapters);
        std::mem::swap(&mut self.show_description, &mut slot.show_description);
        std::mem::swap(
            &mut self.watch_scrolled_into_pip,
            &mut slot.watch_scrolled_into_pip,
        );
        std::mem::swap(&mut self.scroll_watch_to_top, &mut slot.scroll_watch_to_top);
        std::mem::swap(&mut self.player_menu, &mut slot.player_menu);
        std::mem::swap(&mut self.live_chat, &mut slot.live_chat);
        std::mem::swap(&mut self.live_chat_token, &mut slot.live_chat_token);
        std::mem::swap(&mut self.live_chat_next_poll, &mut slot.live_chat_next_poll);
        std::mem::swap(&mut self.live_chat_send_params, &mut slot.live_chat_send_params);
        std::mem::swap(&mut self.live_chat_draft, &mut slot.live_chat_draft);
        std::mem::swap(&mut self.live_chat_emotes, &mut slot.live_chat_emotes);
        std::mem::swap(&mut self.live_chat_is_replay, &mut slot.live_chat_is_replay);
        std::mem::swap(
            &mut self.live_chat_replay_initial_token,
            &mut slot.live_chat_replay_initial_token,
        );
        std::mem::swap(
            &mut self.live_chat_last_replay_pos,
            &mut slot.live_chat_last_replay_pos,
        );
        std::mem::swap(
            &mut self.live_chat_replay_pending,
            &mut slot.live_chat_replay_pending,
        );
        std::mem::swap(
            &mut self.live_chat_generation,
            &mut slot.live_chat_generation,
        );
        std::mem::swap(
            &mut self.live_chat_in_flight,
            &mut slot.live_chat_in_flight,
        );
        std::mem::swap(
            &mut self.live_chat_emote_picker_open,
            &mut slot.live_chat_emote_picker_open,
        );
        std::mem::swap(
            &mut self.live_chat_view_options,
            &mut slot.live_chat_view_options,
        );
        std::mem::swap(
            &mut self.live_chat_view_menu_open,
            &mut slot.live_chat_view_menu_open,
        );
        std::mem::swap(&mut self.live_chat_emote_tab, &mut slot.live_chat_emote_tab);
        std::mem::swap(
            &mut self.live_chat_emote_search,
            &mut slot.live_chat_emote_search,
        );
        std::mem::swap(
            &mut self.live_chat_viewer_is_member,
            &mut slot.live_chat_viewer_is_member,
        );
        std::mem::swap(
            &mut self.live_chat_viewer_badge_url,
            &mut slot.live_chat_viewer_badge_url,
        );
        std::mem::swap(
            &mut self.live_chat_restricted_msg,
            &mut slot.live_chat_restricted_msg,
        );
        std::mem::swap(&mut self.live_chat_poll, &mut slot.live_chat_poll);
        std::mem::swap(
            &mut self.live_chat_poll_collapsed,
            &mut slot.live_chat_poll_collapsed,
        );
        std::mem::swap(&mut self.right_tab, &mut slot.right_tab);
        std::mem::swap(&mut self.start_paused, &mut slot.start_paused);
        std::mem::swap(&mut self.live_needs_resync, &mut slot.live_needs_resync);
        std::mem::swap(
            &mut self.live_seek_edge_pending,
            &mut slot.live_seek_edge_pending,
        );
        std::mem::swap(&mut self.paused_since, &mut slot.paused_since);
        std::mem::swap(&mut self.hibernated_pos, &mut slot.hibernated_pos);
        std::mem::swap(&mut self.related_base, &mut slot.related_base);
        std::mem::swap(
            &mut self.related_base_continuation,
            &mut slot.related_base_continuation,
        );
        std::mem::swap(&mut self.up_next_active_chip, &mut slot.up_next_active_chip);
        std::mem::swap(&mut self.up_next_loading, &mut slot.up_next_loading);
        std::mem::swap(&mut self.queue, &mut slot.queue);
        std::mem::swap(&mut self.queue_history, &mut slot.queue_history);
        std::mem::swap(
            &mut self.queue_repeat_overflow,
            &mut slot.queue_repeat_overflow,
        );
        std::mem::swap(&mut self.repeat_mode, &mut slot.repeat_mode);
        std::mem::swap(&mut self.queue_shuffle, &mut slot.queue_shuffle);
        std::mem::swap(&mut self.active_mix_id, &mut slot.active_mix_id);
        std::mem::swap(&mut self.active_mix_title, &mut slot.active_mix_title);
        std::mem::swap(
            &mut self.active_mix_continuation,
            &mut slot.active_mix_continuation,
        );
        std::mem::swap(&mut self.active_mix_loading, &mut slot.active_mix_loading);
        std::mem::swap(&mut self.pip_queue_open, &mut slot.pip_queue_open);
    }

    pub(super) const MAX_PLAYER_TABS: usize = 8;
    pub(super) const MAX_WARM_BG_VIDEO_TABS: usize = 1;
    /// Paused background tabs older than this retire their `libmpv` instance (0 MB decode RAM)
    /// and cleanly reload with fresh stream URLs + fresh WASAPI handle when resumed.
    pub(super) const BG_TAB_HIBERNATE_AFTER: Duration = Duration::from_secs(5 * 60);

    /// Retires `libmpv` on background tabs that have stayed paused long enough, freeing
    /// decoder/OpenGL RAM while keeping title, thumbnail, comments, queue, and exact timestamp.
    pub(super) fn hibernate_idle_bg_tabs(&mut self) {
        let active_empty = self.watch.is_none();
        let mut to_retire: Vec<MpvPlayer> = Vec::new();
        for (idx, bg) in self.bg_player_tabs.iter_mut().enumerate() {
            if active_empty && idx == 0 {
                // Keep the mini-PiP background tab live when Home is open without an active watch.
                continue;
            }
            if bg.mpv.is_none() || bg.watch_loading || bg.stream_recovering.is_some() {
                continue;
            }
            let Some(w) = &bg.watch else {
                continue;
            };
            if w.id.starts_with("local:") {
                continue;
            }
            if !bg.playback.paused {
                bg.paused_since = None;
                continue;
            }
            let since = *bg.paused_since.get_or_insert_with(Instant::now);
            if since.elapsed() < Self::BG_TAB_HIBERNATE_AFTER {
                continue;
            }
            let saved_pos = if w.is_live {
                0.0
            } else {
                bg.playback.time_pos.max(0.0)
            };
            let prev_urls =
                std::mem::replace(&mut bg.active_stream_urls, (String::new(), None));
            if !prev_urls.0.is_empty() {
                self.backend.cancel_proxy_url(&prev_urls.0);
            }
            if let Some(a) = prev_urls.1.as_deref().filter(|u| !u.is_empty()) {
                self.backend.cancel_proxy_url(a);
            }
            if let Some(old_mpv) = bg.mpv.take() {
                to_retire.push(old_mpv);
            }
            bg.hibernated_pos = Some(saved_pos);
            bg.playback.paused = true;
            bg.playback.buffering = false;
            bg.playback.idle = true;
            bg.playback.time_pos = saved_pos;
            bg.watch_started_at = None;
            bg.buffering_since = None;
            bg.stall_since = None;
            bg.stream_recovery_attempts = 0;
            bg.live_rejoin_attempts = 0;
            bg.last_error = None;
            bg.net_auto_reloaded = false;
            log::info!(
                "Hibernated idle paused background tab {} at {:.1}s to free libmpv RAM",
                w.id,
                saved_pos
            );
        }
        if !to_retire.is_empty() {
            for old_mpv in to_retire {
                self.retire_mpv(Some(old_mpv));
            }
            std::thread::spawn(crate::mpv::trim_process_memory);
        }
    }

    /// Wakes an active hibernated tab by requesting fresh stream URLs + recreating `libmpv`
    /// right at its saved timestamp (avoiding both stale WASAPI sessions and expired URLs).
    pub(super) fn wake_hibernated_active_tab(&mut self) -> bool {
        let Some(resume_secs) = self.hibernated_pos else {
            return false;
        };
        if self.watch.is_none() || self.stream_recovering.is_some() {
            return false;
        }
        self.hibernated_pos = None;
        self.paused_since = None;
        self.start_paused = false;
        self.stream_recovery_attempts = 0;
        self.playback.time_pos = resume_secs;
        self.trigger_stream_recovery(i18n::t("playback.stream_refreshing"), false)
    }

    /// Keeps video tracks attached on up to `MAX_WARM_BG_VIDEO_TABS` unpaused, unmuted
    /// background tabs so switching tabs never triggers `vid=no -> vid=auto` keyframe seeks
    /// (which briefly flush/mute audio), while disabling decoders on paused, muted,
    /// Audio-Only, or hidden-window tabs to save RAM and GPU.
    pub(super) fn sync_background_tab_video_decoders(&self) {
        let mut warm_remaining = if self.video_track_hidden {
            0
        } else {
            Self::MAX_WARM_BG_VIDEO_TABS
        };
        let selected_pip_bg = if !self.mini_player_dismissed
            && (self.page != Page::Watch || self.watch_scrolled_into_pip)
        {
            self.selected_mini_pip_tab()
                .and_then(|tab| self.bg_slot_index_for_tab(tab))
        } else {
            None
        };
        for (bg_idx, bg) in self.bg_player_tabs.iter().enumerate() {
            let Some(m) = &bg.mpv else {
                continue;
            };
            let is_mini_pip = selected_pip_bg == Some(bg_idx);
            m.set_render_wake_enabled(is_mini_pip && !self.video_track_hidden);
            if bg.audio_only_mode || bg.playback.native_window {
                continue;
            }
            if is_mini_pip && !self.video_track_hidden {
                m.set_video_enabled(true);
            }
            if should_keep_bg_video_warm(
                bg.audio_only_mode,
                bg.playback.paused,
                bg.muted,
                self.video_track_hidden,
                warm_remaining,
            ) {
                warm_remaining -= 1;
            } else if !is_mini_pip && !bg.playback.paused {
                // Keep paused tabs' last video frame attached (0% CPU/GPU while paused) so
                // switching back never shows a black screen before unpausing; 5-minute
                // hibernation still reclaims their full libmpv RAM automatically.
                m.set_video_enabled(false);
            }
        }
    }

    /// Returns `(visual_tab_idx, is_playing)` for every player tab holding a video, sorted by visual order.
    pub(super) fn mini_pip_media_tabs(&self) -> Vec<(usize, bool)> {
        let mut out = Vec::new();
        if self.watch.is_some() {
            out.push((self.active_player_tab, !self.playback.paused));
        }
        for (bg_idx, bg) in self.bg_player_tabs.iter().enumerate() {
            if bg.watch.is_some() {
                out.push((self.tab_index_for_bg_slot(bg_idx), !bg.playback.paused));
            }
        }
        out.sort_unstable_by_key(|&(idx, _)| idx);
        out
    }

    pub(super) fn selected_mini_pip_tab(&self) -> Option<usize> {
        let media = self.mini_pip_media_tabs();
        pick_mini_pip_tab(self.active_player_tab, self.mini_pip_tab, &media)
    }

    pub(super) fn total_player_tabs(&self) -> usize {
        1 + self.bg_player_tabs.len()
    }

    pub(super) fn bg_slot_index_for_tab(&self, tab_idx: usize) -> Option<usize> {
        bg_index_for_visual_tab(self.active_player_tab, tab_idx, self.bg_player_tabs.len())
    }

    pub(super) fn tab_index_for_bg_slot(&self, bg_idx: usize) -> usize {
        visual_tab_for_bg_index(self.active_player_tab, bg_idx)
    }

    pub(super) fn has_any_bg_watch(&self) -> bool {
        self.bg_player_tabs.iter().any(|b| b.watch.is_some())
    }

    pub(super) fn first_bg_watch_tab_idx(&self) -> Option<usize> {
        self.bg_player_tabs
            .iter()
            .position(|b| b.watch.is_some())
            .map(|bg_idx| self.tab_index_for_bg_slot(bg_idx))
    }

    pub(super) fn switch_player_tab_to(&mut self, target_tab: usize) {
        let Some((remove_idx, insert_idx)) =
            plan_tab_switch(self.active_player_tab, target_tab, self.bg_player_tabs.len())
        else {
            return;
        };
        if self.autocut.is_transitioning() {
            self.cancel_autocut_transition(true);
        }
        let mut slot = self.bg_player_tabs.remove(remove_idx);
        self.swap_active_with(&mut slot);
        // Re-enable video decode on the newly active tab (if it was disabled)
        let resync_live = self.live_needs_resync && self.watch.as_ref().is_some_and(|w| w.is_live);
        self.live_needs_resync = false;
        if let Some(m) = &self.mpv {
            m.set_render_wake_enabled(!self.video_track_hidden);
            if !self.audio_only_mode && !self.video_track_hidden {
                m.set_video_enabled(true);
            }
            if resync_live && !self.active_stream_urls.0.is_empty() {
                m.set_live_stream_tuning(true);
                m.load_stream(
                    &self.active_stream_urls.0,
                    self.active_stream_urls.1.as_deref(),
                    None,
                );
                m.set_paused(false);
            }
        }
        self.bg_player_tabs.insert(insert_idx, slot);
        self.active_player_tab = target_tab;
        self.sync_loop_file();
        self.sync_background_tab_video_decoders();
        self.watch_scrolled_into_pip = false;
        self.scroll_watch_to_top = true;
        self.mini_player_dismissed = false;
        self.mini_pip_tab = None;
        self.flush_last_watched_now();
    }

    /// Reorders a player tab from visual index `from_tab` to `to_tab` without interrupting playback.
    pub(super) fn move_player_tab(&mut self, from_tab: usize, to_tab: usize) -> bool {
        let Some((bg_op, new_active)) =
            plan_tab_move(self.active_player_tab, from_tab, to_tab, self.bg_player_tabs.len())
        else {
            return false;
        };
        if let Some((rem_bg, ins_bg)) = bg_op {
            let slot = self.bg_player_tabs.remove(rem_bg);
            self.bg_player_tabs.insert(ins_bg, slot);
        }
        self.active_player_tab = new_active;
        self.mini_pip_tab = None;
        true
    }

    pub(super) fn add_new_player_tab(&mut self) -> bool {
        if self.total_player_tabs() >= Self::MAX_PLAYER_TABS {
            self.toast(i18n::tf(
                "playback.max_tabs_reached",
                &[("max", &Self::MAX_PLAYER_TABS.to_string())],
            ));
            return false;
        }
        if self.autocut.is_transitioning() {
            self.cancel_autocut_transition(true);
        }
        let mut slot = Box::new(PlayerSlot::new(1.0));
        slot.volume = self.volume;
        self.swap_active_with(&mut slot);
        let insert_idx = self.active_player_tab.min(self.bg_player_tabs.len());
        self.bg_player_tabs.insert(insert_idx, slot);
        self.active_player_tab = self.bg_player_tabs.len();
        self.watch = None;
        self.active_watch_id = None;
        self.watch_loading = false;
        self.watch_scrolled_into_pip = false;
        self.mini_player_dismissed = false;
        self.sync_background_tab_video_decoders();
        true
    }

    pub(super) fn open_video_in_second_tab(&mut self, _ctx: &egui::Context, item: VideoItem) {
        if self.watch.is_none() && !self.watch_loading && self.bg_player_tabs.is_empty() {
            self.open_video(item);
            return;
        }
        if self.watch.is_none() && !self.watch_loading {
            // Reuse empty active tab
        } else if let Some(empty_bg_idx) = self
            .bg_player_tabs
            .iter()
            .position(|b| b.watch.is_none() && !b.watch_loading)
        {
            let target_tab = self.tab_index_for_bg_slot(empty_bg_idx);
            self.switch_player_tab_to(target_tab);
        } else if self.total_player_tabs() < Self::MAX_PLAYER_TABS {
            self.add_new_player_tab();
        } else {
            // At max tabs: switch to last background tab if currently on tab 0, else reuse current
            let last_tab = self.bg_player_tabs.len();
            if self.active_player_tab != last_tab {
                self.switch_player_tab_to(last_tab);
            }
        }
        let tab_num = (self.active_player_tab + 1).to_string();
        let title = item.title.clone();
        self.open_video(item);
        self.toast(i18n::tf(
            "playback.opened_in_tab",
            &[("num", &tab_num), ("title", &title)],
        ));
    }

    pub(super) fn cancel_stream_pair(&self, urls: &(String, Option<String>)) {
        if !urls.0.is_empty() {
            self.backend.cancel_proxy_url(&urls.0);
        }
        if let Some(a) = &urls.1 {
            if !a.is_empty() {
                self.backend.cancel_proxy_url(a);
            }
        }
    }

    /// Cancels only unreferenced idle proxy sessions while preserving every proxy URL still held by
    /// the active tab, background player tabs, or the Shorts slot.
    pub(super) fn cancel_orphaned_proxy_sessions(&self) {
        fn push_slot_urls<'a>(
            out: &mut Vec<&'a str>,
            active: &'a (String, Option<String>),
            watch: Option<&'a WatchData>,
        ) {
            if !active.0.is_empty() {
                out.push(active.0.as_str());
            }
            if let Some(a) = active.1.as_deref().filter(|u| !u.is_empty()) {
                out.push(a);
            }
            if let Some(w) = watch {
                for f in &w.video_formats {
                    if !f.url.is_empty() {
                        out.push(f.url.as_str());
                    }
                }
                if let Some(a) = w.audio_url.as_deref().filter(|u| !u.is_empty()) {
                    out.push(a);
                }
                for t in &w.audio_tracks {
                    if !t.url.is_empty() {
                        out.push(t.url.as_str());
                    }
                }
                if let Some(h) = w.hls_url.as_deref().filter(|u| !u.is_empty()) {
                    out.push(h);
                }
            }
        }

        let mut keep: Vec<&str> = Vec::new();
        push_slot_urls(&mut keep, &self.active_stream_urls, self.watch.as_deref());
        for bg in &self.bg_player_tabs {
            push_slot_urls(&mut keep, &bg.active_stream_urls, bg.watch.as_deref());
        }
        push_slot_urls(
            &mut keep,
            &self.shorts_slot.active_stream_urls,
            self.shorts_slot.watch.as_deref(),
        );
        self.backend.cancel_idle_proxy_sessions(&keep);
    }

    /// Ensures `self.mpv` exists in the requested mode (`audio_only = true` uses a tiny headless
    /// `vo=null` instance with zero OpenGL FBO/shader/video-decoder RAM; `false` uses `vo=libmpv`).
    pub(super) fn ensure_active_mpv(&mut self, audio_only: bool) -> bool {
        if let Some(mpv) = &self.mpv {
            if mpv.is_audio_only() == audio_only {
                return true;
            }
            let old = self.mpv.take();
            self.retire_mpv(old);
        }
        let created = if audio_only {
            MpvPlayer::new_audio_only(&self.backend.data_dir)
        } else {
            match self.get_proc_address.clone() {
                Some(gpa) => MpvPlayer::new(&self.backend.data_dir, gpa, self.egui_ctx.clone()),
                None => Err(anyhow::anyhow!("OpenGL get_proc_address unavailable")),
            }
        };
        match created {
            Ok(player) => {
                player.set_volume(self.volume);
                player.set_mute(self.muted);
                if !audio_only {
                    player.set_hwdec(self.hwdec_mode);
                }
                self.configure_mpv_player(&player);
                self.mpv = Some(player);
                self.mpv_error = None;
                self.playback = PlaybackState::default();
                self.watch_started_at = Some(Instant::now());
                self.buffering_since = None;
                self.stall_since = None;
                self.frame_stall_count = 0;
                self.frame_stall_since = None;
                true
            }
            Err(e) => {
                self.mpv_error = Some(format!("{e:#}"));
                false
            }
        }
    }

    /// Queue a dropped `MpvPlayer` so its OpenGL FBO/texture/render_context are freed
    /// with an active GL context during the next paint pass (or immediately off-thread for headless audio-only).
    pub(super) fn retire_mpv(&self, mpv: Option<MpvPlayer>) {
        if let Some(m) = mpv {
            m.stop();
            if m.is_audio_only() {
                std::thread::spawn(move || {
                    drop(m);
                    crate::mpv::trim_process_memory();
                });
                return;
            }
            if let Ok(mut q) = self.retired_mpv.lock() {
                q.push(m);
            }
            self.egui_ctx.request_repaint();
        }
    }

    pub(super) fn schedule_retired_mpv_gl_cleanup(&self, ctx: &egui::Context) {
        let has_retired = self
            .retired_mpv
            .lock()
            .is_ok_and(|q| !q.is_empty());
        if !has_retired {
            return;
        }
        let queue = self.retired_mpv.clone();
        // Must have a positive rect — egui_glow skips PaintCallbacks when `!callback.rect.is_positive()`.
        let cb = egui::PaintCallback {
            rect: egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(1.0)),
            callback: Arc::new(eframe::egui_glow::CallbackFn::new(move |_info, painter| {
                let gl = painter.gl();
                let drained: Vec<MpvPlayer> = queue
                    .lock()
                    .map(|mut q| q.drain(..).collect())
                    .unwrap_or_default();
                for mpv in &drained {
                    mpv.destroy_gl(Some(gl));
                }
                if !drained.is_empty() {
                    std::thread::spawn(move || {
                        drop(drained);
                        crate::mpv::trim_process_memory();
                    });
                }
            })),
        };
        ctx.layer_painter(egui::LayerId::background()).add(cb);
    }

    pub(super) fn stop_history_if_unreferenced(&mut self, video_id: Option<&str>) {
        let Some(vid) = video_id.filter(|v| !v.is_empty() && !v.starts_with("local:")) else {
            return;
        };
        let active_ref = self.active_watch_id.as_deref() == Some(vid)
            || (!self.watch_loading && self.watch.as_ref().is_some_and(|w| w.id == vid));
        let bg_ref = self.bg_player_tabs.iter().any(|b| {
            b.watch.as_ref().is_some_and(|w| w.id == vid)
                || b.active_watch_id.as_deref() == Some(vid)
        });
        let short_ref = self.shorts_slot.watch.as_ref().is_some_and(|w| w.id == vid)
            || self.shorts_slot.active_watch_id.as_deref() == Some(vid);
        if !active_ref && !bg_ref && !short_ref {
            self.backend.cursor.stop_video(vid);
            self.history_sync_requested.remove(vid);
        }
    }

    pub(super) fn close_player_tab_at(&mut self, tab_idx: usize) {
        let mut closed_id: Option<String> = None;
        if self.bg_player_tabs.is_empty() {
            closed_id = self
                .watch
                .as_ref()
                .map(|w| w.id.clone())
                .or_else(|| self.active_watch_id.clone());
            self.cancel_stream_pair(&self.active_stream_urls);
            self.active_stream_urls = (String::new(), None);
            let old_mpv = self.mpv.take();
            self.retire_mpv(old_mpv);
            self.watch = None;
            self.active_watch_id = None;
            self.watch_loading = false;
            self.watch_scrolled_into_pip = false;
            self.comments.clear();
            self.comments_next_token = None;
            self.comments_loading = false;
            self.comment_sort_options.clear();
            self.comment_create_params = None;
            self.comment_draft.clear();
            self.comment_reply_target_id = None;
            self.comment_reply_target_author.clear();
            self.comment_reply_draft.clear();
            self.comment_emotes.clear();
            self.live_chat.clear();
            self.live_chat_token = None;
            self.live_chat_next_poll = None;
            self.live_chat_send_params = None;
            self.live_chat_is_replay = false;
            self.live_chat_replay_initial_token = None;
            self.live_chat_last_replay_pos = 0.0;
            self.live_chat_replay_pending.clear();
            self.live_chat_generation = self.live_chat_generation.wrapping_add(1);
            self.live_chat_in_flight = false;
            self.live_chat_draft.clear();
            self.live_chat_emotes.clear();
            self.live_chat_viewer_is_member = None;
            self.live_chat_viewer_badge_url = None;
            self.live_chat_view_options.clear();
            self.live_chat_poll = None;
            self.transcript.clear();
            self.transcript_loading = false;
            self.transcript_error = None;
            self.transcript_query.clear();
            self.related_base.clear();
            self.related_base_continuation = None;
            self.sponsor_segments.clear();
            self.sponsor_unskipped.clear();
            self.last_sponsor_skip = None;
            self.autocut.reset_for_new_video();
            self.video_ai.reset_for_new_video();
            crate::ui::watch::clear_transcript_row_cache(&self.egui_ctx);
            if self.page == Page::Watch {
                self.page = self.prev_page;
            }
        } else if tab_idx == self.active_player_tab {
            closed_id = self
                .watch
                .as_ref()
                .map(|w| w.id.clone())
                .or_else(|| self.active_watch_id.clone());
            if self.autocut.is_transitioning() {
                self.cancel_autocut_transition(true);
            }
            let next_bg_idx = if self.active_player_tab > 0 {
                (self.active_player_tab - 1).min(self.bg_player_tabs.len() - 1)
            } else {
                0
            };
            let mut next = self.bg_player_tabs.remove(next_bg_idx);
            self.swap_active_with(&mut next);
            if let Some(m) = &self.mpv {
                m.set_render_wake_enabled(!self.video_track_hidden);
                if !self.audio_only_mode && !self.video_track_hidden {
                    m.set_video_enabled(true);
                }
            }
            self.cancel_stream_pair(&next.active_stream_urls);
            next.stt.cancel_and_reset();
            self.retire_mpv(next.mpv.take());
            drop(next);
            self.active_player_tab = next_bg_idx;
            self.sync_background_tab_video_decoders();
        } else if let Some(bg_idx) = self.bg_slot_index_for_tab(tab_idx) {
            let mut bg = self.bg_player_tabs.remove(bg_idx);
            closed_id = bg
                .watch
                .as_ref()
                .map(|w| w.id.clone())
                .or_else(|| bg.active_watch_id.clone());
            self.cancel_stream_pair(&bg.active_stream_urls);
            bg.stt.cancel_and_reset();
            self.retire_mpv(bg.mpv.take());
            drop(bg);
            if tab_idx < self.active_player_tab {
                self.active_player_tab -= 1;
            }
            self.sync_background_tab_video_decoders();
        }
        self.cancel_orphaned_proxy_sessions();
        self.stop_history_if_unreferenced(closed_id.as_deref());
        if let Some(pin) = self.mini_pip_tab {
            if pin == tab_idx {
                self.mini_pip_tab = None;
            } else if tab_idx < pin {
                self.mini_pip_tab = Some(pin - 1);
            }
        }
        if self.watch.is_some() || !self.bg_player_tabs.is_empty() {
            self.flush_last_watched_now();
        } else {
            self.clear_last_watched();
        }
    }

    pub(super) fn prioritized_home_shorts(&self) -> Vec<VideoItem> {
        let sub_ids: HashSet<&str> = self
            .guide_channels
            .iter()
            .map(|c| c.browse_id.as_str())
            .collect();
        let sub_names: HashSet<String> = self
            .guide_channels
            .iter()
            .map(|c| c.name.trim().to_ascii_lowercase())
            .filter(|n| !n.is_empty())
            .collect();
        let is_sub_item = |it: &VideoItem| -> bool {
            it.channel_id
                .as_deref()
                .is_some_and(|cid| sub_ids.contains(cid))
                || (!it.channel.is_empty()
                    && sub_names.contains(&it.channel.trim().to_ascii_lowercase()))
        };

        let mut out = Vec::new();
        let mut seen = HashSet::new();
        // 1. Shorts from Subscriptions feed first (fresh subscribed Shorts get "New" badge)
        for it in &self.subs_items {
            if it.is_short() && seen.insert(it.id.clone()) {
                out.push(it.clone());
            }
        }
        // 2. Home Shorts whose channel is in Subscriptions
        for it in &self.home_items {
            if it.is_short() && is_sub_item(it) && seen.insert(it.id.clone()) {
                out.push(it.clone());
            }
        }
        // 3. Remaining Home Shorts
        for it in &self.home_items {
            if it.is_short() && seen.insert(it.id.clone()) {
                out.push(it.clone());
            }
        }
        out
    }

    pub(super) fn reload_home_feed(&mut self) {
        let params = if !self.home_chips.is_empty() {
            self.home_chips
                .iter()
                .find(|c| c.selected)
                .and_then(|c| c.params.clone())
        } else {
            None
        };
        let continuation = if !self.home_chips.is_empty() {
            self.home_chips
                .iter()
                .find(|c| c.selected)
                .and_then(|c| c.continuation.clone())
        } else {
            None
        };
        if self.home_loading {
            return;
        }
        self.home_loading = true;
        let _ = self.backend.tx.send(Request::LoadHome {
            requested_chip: None,
            params,
            continuation,
            append: false,
            auth_epoch: self.backend.auth_epoch(),
        });
        if self.signed_in && !self.subs_loading {
            let _ = self
                .backend
                .tx
                .send(Request::LoadSubscriptions { continuation: None });
        }
    }

    pub(super) fn set_shorts_feed_mode(&mut self, mode: ShortsFeedMode) {
        if self.shorts_feed_mode == mode {
            return;
        }
        self.shorts_feed_mode = mode;
        self.shorts_items.clear();
        self.shorts_queue.clear();
        self.shorts_idx = 0;
        self.shorts_sequence_continuation = None;
        self.shorts_sequence_loading = false;
        self.shorts_slide_anim = None;
        self.shorts_outgoing = None;
        self.cancel_stream_pair(&self.shorts_slot.active_stream_urls);
        self.shorts_slot.active_stream_urls = (String::new(), None);
        if let Some(m) = &self.shorts_slot.mpv {
            m.stop();
        }
        self.shorts_slot.watch = None;
        self.shorts_slot.active_watch_id = None;
        self.shorts_slot.watch_loading = false;
        self.shorts_slot.playback = PlaybackState::default();
        self.shorts_loading = true;
        let _ = self.backend.tx.send(Request::LoadShorts {
            mode,
            auth_epoch: self.backend.auth_epoch(),
        });
        self.toast(i18n::tf(
            "playback.shorts_feed_toast",
            &[("mode", mode.label())],
        ));
    }

    pub(super) fn maybe_fetch_more_shorts(&mut self, seed_video_id: &str) {
        if self.shorts_sequence_loading || seed_video_id.is_empty() {
            return;
        }
        let remaining = self
            .shorts_queue
            .len()
            .saturating_sub(self.shorts_idx + 1);
        let threshold = if self.shorts_feed_mode == ShortsFeedMode::Recommended {
            5
        } else {
            2
        };
        if remaining <= threshold {
            self.shorts_sequence_loading = true;
            // In Recommended mode, use continuation when available; otherwise re-seed from the
            // current Short so YouTube's recommendation stream evolves dynamically as you scroll.
            let continuation = if self.shorts_feed_mode == ShortsFeedMode::Recommended {
                self.shorts_sequence_continuation.clone()
            } else {
                None
            };
            let _ = self.backend.tx.send(Request::LoadShortsQueue {
                seed_video_id: seed_video_id.to_owned(),
                continuation,
                mode: self.shorts_feed_mode,
                auth_epoch: self.backend.auth_epoch(),
            });
        }
    }

    pub(super) fn open_shorts_page(&mut self) {
        self.shorts_grid_view = false;
        self.shorts_left_at = None;
        if self.shorts_items.is_empty() && self.shorts_feed_mode == ShortsFeedMode::Subscriptions {
            let from_home = self.prioritized_home_shorts();
            if !from_home.is_empty() {
                self.shorts_items = from_home;
            }
        }
        if !self.shorts_loading && self.shorts_items.is_empty() {
            self.shorts_loading = true;
            let _ = self.backend.tx.send(Request::LoadShorts {
                mode: self.shorts_feed_mode,
                auth_epoch: self.backend.auth_epoch(),
            });
        }
        if self.shorts_slot.watch.is_some() || self.shorts_slot.active_watch_id.is_some() {
            if self.page != Page::Shorts {
                self.prev_page = self.page;
            }
            if self.watch.is_some() && !self.playback.paused {
                if let Some(m) = &self.mpv {
                    m.set_paused(true);
                }
                self.shorts_paused_video = true;
            }
            self.page = Page::Shorts;
            return;
        }
        if let Some(cur) = self
            .shorts_queue
            .get(self.shorts_idx)
            .cloned()
            .or_else(|| self.shorts_items.first().cloned())
        {
            let list = if !self.shorts_queue.is_empty() {
                self.shorts_queue.clone()
            } else {
                self.shorts_items.clone()
            };
            self.open_short(cur, list);
        } else {
            if self.page != Page::Shorts {
                self.prev_page = self.page;
            }
            self.page = Page::Shorts;
        }
    }

    pub(super) fn shorts_quality(&self) -> PreferredQuality {
        let cap = match self.preferred_quality {
            PreferredQuality::Best4K | PreferredQuality::P1440 | PreferredQuality::P1080 => {
                PreferredQuality::P1080
            }
            q => q,
        };
        let bw = self
            .backend
            .estimated_bandwidth_bps()
            .map(|(bps, _)| bps)
            .unwrap_or(0);
        let net_q = if bw >= 15_000_000 {
            PreferredQuality::P1080
        } else if bw == 0 || bw >= 4_000_000 {
            PreferredQuality::P720
        } else {
            PreferredQuality::P480
        };
        if net_q.max_height() < cap.max_height() {
            net_q
        } else {
            cap
        }
    }

    pub(super) fn trigger_shorts_prefetch(&self) {
        if self.page != Page::Shorts || self.shorts_grid_view || self.shorts_queue.is_empty() {
            return;
        }
        let quality = self.shorts_quality();
        // Prefetch the next 2 Shorts (2 blocks ≈ 1 MiB head each) so rapid consecutive swipes
        // start instantly without network stalls while keeping total prefetch RAM tiny.
        for offset in 1..=2 {
            if let Some(next_item) = self.shorts_queue.get(self.shorts_idx + offset) {
                let _ = self.backend.tx.send(Request::PrefetchShort {
                    video_id: next_item.id.clone(),
                    quality,
                    head_blocks: if offset == 1 { 3 } else { 2 },
                });
            }
        }
    }

    pub(super) fn open_short(&mut self, item: VideoItem, list: Vec<VideoItem>) {
        if self.page != Page::Shorts {
            self.prev_page = self.page;
        }
        if self.watch.is_some() && !self.playback.paused {
            if let Some(m) = &self.mpv {
                m.set_paused(true);
            }
            self.shorts_paused_video = true;
        }
        self.page = Page::Shorts;
        self.shorts_grid_view = false;
        self.shorts_left_at = None;

        let mut shorts_only: Vec<VideoItem> = list
            .into_iter()
            .filter(|x| x.is_short() || x.id == item.id)
            .collect();
        if shorts_only.is_empty() {
            shorts_only.push(item.clone());
        }
        self.shorts_idx = shorts_only
            .iter()
            .position(|x| x.id == item.id)
            .unwrap_or(0);
        // Keep history behind the current Short bounded during long doomscroll sessions.
        if self.shorts_idx > 24 {
            let drop_n = self.shorts_idx - 16;
            shorts_only.drain(..drop_n);
            self.shorts_idx -= drop_n;
        }
        self.shorts_queue = shorts_only;
        let seed = item.id.clone();

        if self.watch.is_none() && self.mpv.is_some() {
            let idle_main = self.mpv.take();
            self.retire_mpv(idle_main);
        }
        self.record_history(item.clone());
        self.cancel_stream_pair(&self.shorts_slot.active_stream_urls);
        self.shorts_slot.active_stream_urls = (String::new(), None);
        if let Some(m) = &self.shorts_slot.mpv {
            m.stop();
        }
        if self.shorts_idx > 0 && self.shorts_idx % 2 == 0 {
            std::thread::spawn(crate::mpv::trim_process_memory);
        }
        let prev_short_id = self
            .shorts_slot
            .watch
            .as_ref()
            .map(|w| w.id.clone())
            .or_else(|| self.shorts_slot.active_watch_id.clone());
        self.shorts_slot.playback = PlaybackState::default();
        self.shorts_slot.watch = None;
        self.shorts_opened_at = Some(Instant::now());
        self.shorts_slot.clear_for_new_video(&item.id);
        if prev_short_id.as_deref() != Some(item.id.as_str()) {
            self.stop_history_if_unreferenced(prev_short_id.as_deref());
        }
        self.shorts_slot.pending_resume = None;
        self.last_error = None;
        self.net_online = None;
        self.net_auto_reloaded = false;
        let _ = self.backend.tx.send(Request::Watch {
            video_id: item.id,
            quality: self.shorts_quality(),
            sync_history: self.sync_history && !self.history_paused && !self.incognito_mode,
        });
        self.trigger_shorts_prefetch();
        self.maybe_fetch_more_shorts(&seed);
    }

    fn capture_shorts_outgoing(&mut self) {
        let queue_item = self.shorts_queue.get(self.shorts_idx);
        let watch = self.shorts_slot.watch.as_ref();
        let id = watch
            .map(|w| w.id.as_str())
            .or_else(|| queue_item.map(|q| q.id.as_str()))
            .or(self.shorts_slot.active_watch_id.as_deref());
        let Some(id) = id else {
            return;
        };
        let thumb = queue_item
            .map(|q| q.thumbnail_url.clone())
            .filter(|u| !u.is_empty())
            .unwrap_or_else(|| format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"));
        let title = watch
            .map(|w| w.title.clone())
            .or_else(|| queue_item.map(|q| q.title.clone()))
            .unwrap_or_default();
        let channel = watch
            .map(|w| w.channel.clone())
            .or_else(|| queue_item.map(|q| q.channel.clone()))
            .unwrap_or_default();
        self.shorts_outgoing = Some(ShortsOutgoing {
            thumbnail_url: thumb,
            title,
            channel,
        });
    }

    pub(super) fn step_short(&mut self, delta: isize) {
        if delta < 0 && self.shorts_idx > 0 {
            let next_i = self.shorts_idx - 1;
            if let Some(item) = self.shorts_queue.get(next_i).cloned() {
                self.capture_shorts_outgoing();
                self.shorts_idx = next_i;
                self.shorts_slide_anim = Some((-1, Instant::now()));
                let list = self.shorts_queue.clone();
                self.open_short(item, list);
            }
        } else if delta > 0 {
            if !self.shorts_queue.is_empty() && self.shorts_idx + 1 < self.shorts_queue.len() {
                let next_i = self.shorts_idx + 1;
                if let Some(item) = self.shorts_queue.get(next_i).cloned() {
                    self.capture_shorts_outgoing();
                    self.shorts_idx = next_i;
                    self.shorts_slide_anim = Some((1, Instant::now()));
                    let list = self.shorts_queue.clone();
                    self.open_short(item, list);
                }
            } else if let Some(next) = self.shorts_slot.watch.as_ref().and_then(|w| {
                w.related
                    .iter()
                    .find(|r| r.is_short() && !self.shorts_queue.iter().any(|q| q.id == r.id))
                    .cloned()
            }) {
                self.capture_shorts_outgoing();
                self.shorts_queue.push(next.clone());
                self.shorts_idx = self.shorts_queue.len() - 1;
                self.shorts_slide_anim = Some((1, Instant::now()));
                let list = self.shorts_queue.clone();
                self.open_short(next, list);
            } else {
                let seed = self
                    .shorts_queue
                    .get(self.shorts_idx)
                    .map(|q| q.id.clone())
                    .or_else(|| self.shorts_slot.watch.as_ref().map(|w| w.id.clone()))
                    .unwrap_or_default();
                if !seed.is_empty() {
                    self.maybe_fetch_more_shorts(&seed);
                }
                self.toast(i18n::t("playback.loading_more_shorts"));
            }
        }
    }

    pub(super) fn return_from_shorts_to_video(&mut self) {
        if let Some(mpv) = &self.shorts_slot.mpv {
            mpv.set_paused(true);
        }
        self.page = Page::Watch;
        self.watch_scrolled_into_pip = false;
        self.scroll_watch_to_top = true;
        if self.shorts_paused_video {
            if let Some(mpv) = &self.mpv {
                mpv.set_paused(false);
            }
            self.shorts_paused_video = false;
        }
    }

    /// Run `f(app, is_shorts)` with the player slot matching `video_id` temporarily swapped into `self`.
    pub(super) fn with_background_slot<R>(
        &mut self,
        bg_idx: usize,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let mut bg = self.bg_player_tabs.remove(bg_idx);
        let was_video_enabled = bg.mpv.as_ref().is_some_and(|m| m.is_video_enabled());
        self.swap_active_with(&mut bg);
        let out = f(self);
        if let Some(m) = &self.mpv {
            if !self.audio_only_mode && !was_video_enabled {
                m.set_video_enabled(false);
            }
        }
        self.swap_active_with(&mut bg);
        self.bg_player_tabs.insert(bg_idx, bg);
        self.sync_background_tab_video_decoders();
        out
    }

    // A queued item can already be playing in front. Deliver its load result
    // to the waiting tab before considering an already-loaded copy.
    pub(super) fn with_watch_target(
        &mut self,
        video_id: &str,
        f: impl FnOnce(&mut Self, bool),
    ) {
        if !(self.watch_loading && self.active_watch_id.as_deref() == Some(video_id)) {
            if let Some(idx) = self.bg_player_tabs.iter().position(|slot| {
                slot.watch_loading && slot.active_watch_id.as_deref() == Some(video_id)
            }) {
                self.with_background_slot(idx, |app| f(app, false));
                return;
            }
        }
        self.with_matching_slot(video_id, f);
    }

    pub(super) fn with_matching_slot<R>(
        &mut self,
        video_id: &str,
        f: impl FnOnce(&mut Self, bool) -> R,
    ) -> Option<R> {
        if self.active_watch_id.as_deref() == Some(video_id)
            || self.watch.as_ref().is_some_and(|w| w.id == video_id)
        {
            return Some(f(self, false));
        }
        if let Some(bg_idx) = self
            .bg_player_tabs
            .iter()
            .position(|s| s.matches_video(video_id))
        {
            return Some(self.with_background_slot(bg_idx, |app| f(app, false)));
        }
        if self.shorts_slot.matches_video(video_id) {
            let mut slot = Box::new(PlayerSlot::new(1.0));
            std::mem::swap(&mut self.shorts_slot, &mut slot);
            self.swap_active_with(&mut slot);
            let out = f(self, true);
            self.swap_active_with(&mut slot);
            std::mem::swap(&mut self.shorts_slot, &mut slot);
            return Some(out);
        }
        None
    }

    /// Routes an in-flight Video AI response strictly to the slot whose pending
    /// request ID matches, avoiding cross-tab misdelivery and stale post-reset updates.
    pub(super) fn with_matching_video_ai_slot<R>(
        &mut self,
        predicate: impl Fn(&crate::ui::state::VideoAiRuntime) -> bool,
        f: impl FnOnce(&mut Self) -> R,
    ) -> Option<R> {
        if predicate(&self.video_ai) {
            return Some(f(self));
        }
        if let Some(bg_idx) = self
            .bg_player_tabs
            .iter()
            .position(|s| predicate(&s.video_ai))
        {
            return Some(self.with_background_slot(bg_idx, f));
        }
        if predicate(&self.shorts_slot.video_ai) {
            let mut slot = Box::new(PlayerSlot::new(1.0));
            std::mem::swap(&mut self.shorts_slot, &mut slot);
            self.swap_active_with(&mut slot);
            let out = f(self);
            self.swap_active_with(&mut slot);
            std::mem::swap(&mut self.shorts_slot, &mut slot);
            return Some(out);
        }
        None
    }

    pub(super) fn apply_watch_ready(
        &mut self,
        mut data: Box<WatchData>,
        selected_video_url: String,
        selected_audio_url: Option<String>,
        selected_format_idx: Option<usize>,
        used_ytdlp: bool,
        stream_source: String,
        is_shorts: bool,
    ) {
        if data.creators.is_empty()
            && let Some(item) = self
                .home_items
                .iter()
                .chain(&self.subs_items)
                .chain(&self.trending_items)
                .chain(&self.playlist_items)
                .chain(&self.channel_items)
                .chain(&self.search_items)
                .chain(&self.related_base)
                .chain(&self.saved)
                .chain(&self.queue)
                .chain(&self.queue_history)
                .chain(&self.remote_history)
                .chain(&self.history)
                .find(|item| item.id == data.id && item.creators.len() >= 2)
        {
            data.creators.clone_from(&item.creators);
        }
        if let (Some(cid), Some(av)) = (&data.channel_id, &data.channel_avatar_url) {
            self.channel_avatars.insert(cid.clone(), av.clone());
        } else if data.channel_avatar_url.is_none() {
            if let Some(cid) = data.channel_id.as_ref().filter(|c| c.starts_with("UC")) {
                if let Some(cached) = self.channel_avatars.get(cid) {
                    data.channel_avatar_url = Some(cached.clone());
                } else if self.avatar_requested.insert(cid.clone()) {
                    let _ = self.backend.tx.send(Request::ResolveChannelAvatars {
                        channel_ids: vec![cid.clone()],
                    });
                }
            } else {
                let ch_low = data.channel.trim().to_ascii_lowercase();
                if !ch_low.is_empty() {
                    let fallback = self
                        .home_items
                        .iter()
                        .chain(self.subs_items.iter())
                        .chain(self.history.iter())
                        .find(|it| {
                            it.channel_avatar_url.is_some()
                                && it.channel.trim().to_ascii_lowercase() == ch_low
                        })
                        .and_then(|it| it.channel_avatar_url.clone());
                    if fallback.is_some() {
                        data.channel_avatar_url = fallback;
                    }
                }
            }
        }
        self.ingest_and_request_avatars(&mut data.related);
        self.watch_loading = false;
        self.watch_loading_since = None;
        self.selected_audio_idx = 0;
        self.selected_caption_idx = None;
        self.selected_caption_tlang = None;
        self.secondary_caption_idx = None;
        self.secondary_caption_tlang = None;
        if is_shorts {
            self.audio_only_mode = false;
        } else {
            self.audio_only_mode |= self.default_audio_only;
        }
        self.ab_loop_a = None;
        self.ab_loop_b = None;
        self.transcript.clear();
        self.transcript_loading = false;
        self.transcript_error = None;
        self.transcript_query.clear();
        self.transcript_auto_scroll = true;
        self.transcript_last_active_idx = None;
        self.transcript_caption_idx = 0;
        self.cancel_autocut_transition(true);
        self.autocut.reset_for_new_video();
            self.video_ai.reset_for_new_video();
        self.used_ytdlp = used_ytdlp;
        self.stream_source = stream_source;

        // Play Shorts directly at the resolved quality (avoid jarring 2x-3x reload stutters).
        let keep_audio = !is_shorts && self.audio_only_mode;
        let is_hls_master = !keep_audio
            && (data.hls_url.as_deref() == Some(selected_video_url.as_str())
                || selected_video_url.contains("/h/")
                || selected_video_url.contains(".m3u8"));
        let (initial_video_url, initial_audio_url) = if keep_audio {
            let live_hls_fallback = data.is_live && data.hls_url.is_some();
            if let Some(aud) = self
                .selected_audio_stream(&data)
                .filter(|u| !live_hls_fallback || u.contains("/hlive/"))
            {
                if selected_video_url != aud {
                    self.backend.cancel_proxy_url(&selected_video_url);
                }
                if let Some(ref sa) = selected_audio_url {
                    if sa != &aud {
                        self.backend.cancel_proxy_url(sa);
                    }
                }
                (aud, None)
            } else if data.is_live {
                if let Some(hls) = data.hls_url.as_deref() {
                    self.backend.cancel_proxy_url(&selected_video_url);
                    if let Some(ref sa) = selected_audio_url {
                        self.backend.cancel_proxy_url(sa);
                    }
                    (self.backend.proxy_hls_url(hls, 144, true), None)
                } else {
                    (selected_video_url, selected_audio_url)
                }
            } else {
                (selected_video_url, selected_audio_url)
            }
        } else {
            (selected_video_url, selected_audio_url)
        };
        self.resolving_ytdlp = false;
        let initial_format_idx = selected_format_idx;
        self.selected_format_idx = initial_format_idx;
        self.abr_initial_format_idx = initial_format_idx;
        self.abr_target_height = initial_format_idx
            .and_then(|i| data.video_formats.get(i))
            .map(|f| f.height)
            .or_else(|| {
                (!is_shorts && !data.is_live).then_some(self.preferred_quality.max_height())
            });
        self.abr_downgraded = false;
        self.abr_upgrade_attempts = 0;
        self.abr_tried_formats.clear();
        self.buffering_since = None;
        self.stall_since = None;
        self.stall_last_pos = 0.0;
        self.frame_stall_count = 0;
        self.frame_stall_pos = 0.0;
        self.frame_stall_since = None;
        self.hwdec_fallback_tried = false;
        self.last_abr_switch_at = None;
        self.stable_playback_since = None;
        self.last_abr_progress_pos = 0.0;

        let force_zero = std::mem::take(&mut self.force_start_from_zero);
        // Explicit link timestamps can be at zero or near the end, where
        // ordinary history resume points would be discarded.
        let link_start = self.link_start.take().map(f64::from)
            .filter(|&t| data.duration_secs <= 0.0 || t < data.duration_secs);
        let start_at = if data.is_live || is_shorts || force_zero {
            if force_zero {
                self.pending_resume = None;
                self.resume_positions.remove(&data.id);
            }
            None
        } else if link_start.is_some() {
            self.pending_resume = None;
            link_start
        } else {
            let valid_resume = |s: f64| -> bool {
                s > 2.0 && (data.duration_secs <= 0.0 || s < data.duration_secs * 0.94)
            };
            let res = self
                .pending_resume
                .take()
                .filter(|(id, _, _)| id == &data.id)
                .and_then(|(_, secs, pct)| {
                    if valid_resume(secs) {
                        Some(secs)
                    } else if let Some(p) =
                        pct.filter(|&p| p > 0.02 && p < 0.94 && data.duration_secs > 10.0)
                    {
                        Some(f64::from(p) * data.duration_secs)
                    } else {
                        None
                    }
                })
                .or_else(|| data.resume_secs.filter(|&s| valid_resume(s)))
                .or_else(|| {
                    self.resume_positions
                        .get(&data.id)
                        .copied()
                        .filter(|&s| valid_resume(s))
                });
            if res.is_none() {
                if let Some(&saved) = self.resume_positions.get(&data.id) {
                    if data.duration_secs > 10.0 && saved >= data.duration_secs * 0.94 {
                        self.resume_positions.remove(&data.id);
                    }
                }
            }
            res
        };

        self.playing_hls_master = is_hls_master;
        let target_fmt = if is_hls_master {
            initial_format_idx.and_then(|i| data.video_formats.get(i))
        } else {
            None
        };
        self.pending_hls_target_height = target_fmt.map(|f| f.height);
        let suppress_resume_toast = self.start_paused;
        self.cancel_stream_pair(&self.active_stream_urls);
        if !is_shorts {
            self.ensure_active_mpv(keep_audio);
        }
        self.hold_boost_restore_speed = None;
        self.hold_boost_space_since = None;
        self.hold_boost_mouse_since = None;
        self.live_rejoin_attempts = 0;
        let is_waiting_room = data.upcoming_waiting_message.is_some() || initial_video_url.is_empty();
        let same_waiting_video = is_waiting_room
            && self
                .watch
                .as_ref()
                .is_some_and(|cur| cur.id == data.id && cur.upcoming_waiting_message.is_some());
        if same_waiting_video {
            if let Some(cur) = &mut self.watch {
                cur.upcoming_waiting_message = data.upcoming_waiting_message;
                if !data.title.is_empty() && !data.title.starts_with("Upcoming Live (") {
                    cur.title = data.title;
                }
                if !data.creators.is_empty() {
                    cur.creators = data.creators;
                }
            }
            self.last_error = None;
        self.net_online = None;
        self.net_auto_reloaded = false;
            self.watch_started_at = Some(Instant::now());
            return;
        }
        if let Some(old_dvr) = self.active_live_dvr.take() {
            self.backend.cancel_live_dvr(old_dvr.session_id);
        }
        let next_live_dvr = if !is_waiting_room {
            crate::ui::state::parse_lcat_url(&initial_video_url).map(|(sid, v_tid, start_sq)| {
                let seek_base_secs = self
                    .backend
                    .live_dvr_window(sid)
                    .map_or(0.0, |win| win.offset_secs_for_sq(start_sq));
                let audio_track_id = initial_audio_url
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
            })
        } else {
            None
        };
        let is_lcat_dvr = next_live_dvr.is_some();
        self.active_live_dvr = next_live_dvr;
        if let Some(mpv) = &self.mpv {
            if is_waiting_room {
                mpv.stop();
                self.playback = PlaybackState::default();
            } else {
                self.configure_mpv_player(mpv);
                mpv.set_audio_filters_with_loudness(
                    self.loudnorm_enabled,
                    self.eq_preset,
                    self.audio_tuning,
                    data.loudness_db,
                );
                // Continuous fMP4 (`/lcat/`) uses the `mov` demuxer rather than HLS, so clear
                // `live_start_index=-2` to avoid HLS-only lavf options.
                mpv.set_live_stream_tuning(data.is_live && !is_lcat_dvr);
                mpv.set_ab_loop(None, None);
                mpv.set_cache_pause_wait(if is_shorts {
                    0.3
                } else if data.is_live {
                    0.35
                } else if keep_audio {
                    0.6
                } else {
                    1.5
                });
                mpv.set_hls_bitrate(target_fmt.map(|f| f.bitrate));
                let mpv_start = if data.is_live {
                    None
                } else {
                    Some(start_at.unwrap_or(0.0))
                };
                mpv.load_stream(
                    &initial_video_url,
                    initial_audio_url.as_deref(),
                    mpv_start,
                );
                mpv.set_video_enabled(!keep_audio);
                mpv.set_speed(self.speed);
                mpv.set_loop_file(self.effective_loop_file_for_live(is_shorts, data.is_live));
                if self.start_paused || (is_shorts && (self.page != Page::Shorts || self.shorts_grid_view)) {
                    mpv.set_paused(true);
                    self.live_needs_resync = data.is_live;
                    self.live_seek_edge_pending = false;
                } else {
                    self.live_needs_resync = false;
                    self.live_seek_edge_pending = data.is_live && keep_audio && !is_lcat_dvr;
                }
            }
            self.start_paused = false;
        self.hibernated_pos = None;
        self.paused_since = None;
        }
        self.active_stream_urls = if is_waiting_room {
            (String::new(), None)
        } else {
            (initial_video_url, initial_audio_url)
        };
        if is_waiting_room {
            self.last_error = None;
        self.net_online = None;
        self.net_auto_reloaded = false;
        }
        self.watch_started_at = Some(Instant::now());
        if !suppress_resume_toast {
            if let Some(s) = start_at {
                self.toast(i18n::tf(
                    "playback.resumed_at",
                    &[("time", &format_duration(s))],
                ));
            }
        }
        let hist_item = VideoItem {
            creators: data.creators.clone(),
            id: data.id.clone(),
            title: data.title.clone(),
            channel: data.channel.clone(),
            channel_id: data.channel_id.clone(),
            channel_avatar_url: data.channel_avatar_url.clone(),
            views_text: data.views_text.clone(),
            published_text: data.published_text.clone(),
            duration_text: if is_shorts {
                i18n::t("playback.short_badge").to_owned()
            } else {
                format_duration(data.duration_secs)
            },
            thumbnail_url: format!("https://i.ytimg.com/vi/{}/mqdefault.jpg", data.id),
            is_live: data.is_live,
            is_new: false,
            is_members_only: data.is_members_only,
            watched_percent: start_at
                .and_then(|s| (data.duration_secs > 10.0).then_some((s / data.duration_secs) as f32)),
            resume_secs: start_at,
            playlist_browse_id: None,
            mix_playlist_id: None,
            playlist_set_video_id: None,
            ..Default::default()
        };
        self.record_history(hist_item);
        if let Some(tok) = data.comments_token.clone() {
            self.comments_loading = true;
            let _ = self.backend.tx.send(Request::LoadComments {
                video_id: data.id.clone(),
                continuation: tok,
                append: false,
            });
        }
        if !is_shorts {
            self.live_chat_viewer_is_member = None;
            self.live_chat_viewer_badge_url = None;
            if let Some(chat_tok) = data.live_chat_token.clone() {
                self.live_chat_token = Some(chat_tok.clone());
                self.live_chat_replay_initial_token = Some(chat_tok.clone());
                self.live_chat_is_replay = !data.is_live;
                self.live_chat_last_replay_pos = start_at.unwrap_or(0.0);
                self.live_chat_replay_pending.clear();
                self.live_chat_generation = self.live_chat_generation.wrapping_add(1);
                self.live_chat_in_flight = true;
                self.live_chat_next_poll = Some(Instant::now() + Duration::from_secs(10));
                if data.is_live {
                    self.right_tab = RightTab::LiveChat;
                }
                let replay_offset_ms = (!data.is_live)
                    .then(|| (start_at.unwrap_or(0.0).max(0.0) * 1000.0) as u64);
                let _ = self.backend.tx.send(Request::LoadLiveChat {
                    video_id: data.id.clone(),
                    continuation: chat_tok,
                    replay_offset_ms,
                    generation: self.live_chat_generation,
                });
            }
        }
        self.related_base = data.related.clone();
        self.related_base_continuation = data.related_continuation.clone();
        self.up_next_active_chip = 0;
        self.up_next_loading = false;
        let auto_chip_req = if !is_shorts
            && self.up_next_mode != UpNextFilterMode::All
            && (!data.is_live || self.up_next_mode == UpNextFilterMode::Related)
        {
            crate::model::build_up_next_chips(&data.channel, &data.related_chips)
                .into_iter()
                .enumerate()
                .find(|(_, chip)| chip.mode == self.up_next_mode)
                .map(|(chip_index, chip)| {
                    self.up_next_active_chip = chip_index;
                    Request::LoadRelatedChip {
                        chip_index,
                        video_id: data.id.clone(),
                        mode: chip.mode,
                        chip_title: chip.title,
                        continuation: chip.continuation,
                        channel_name: data.channel.clone(),
                        video_title: data.title.clone(),
                        base_related: self.related_base.clone(),
                        home_fallback: self.home_items.clone(),
                    }
                })
        } else {
            None
        };
        // Apply any cached RYD / SponsorBlock data before setting `self.watch`
        // so fast community API responses that arrived before WatchLoaded are never lost.
        // (DeArrow is applied non-destructively at render time so users can toggle Original.)
        if self.ryd_enabled {
            if let Some(d) = self.ryd_cache.get(&data.id) {
                data.dislikes_text = Some(d.clone());
            }
        }
        if self.sponsor_segments.is_empty() {
            if let Some(segs) = self.sponsorblock_cache.get(&data.id) {
                self.sponsor_segments = segs.clone();
            }
        }
        let vid_for_meta = data.id.clone();
        self.watch = Some((*data).into());
        self.request_community_meta(&vid_for_meta, false, false);
        if let Some(req) = auto_chip_req {
            self.up_next_loading = true;
            let _ = self.backend.tx.send(req);
        }
        if is_shorts {
            self.trigger_shorts_prefetch();
        }
        self.maybe_check_dropboard(true);
    }

    pub(super) fn open_local_file(&mut self, path: &std::path::Path) {
        if self.page != Page::Watch {
            self.prev_page = self.page;
        }
        let title = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_else(|| i18n::t("playback.local_media"))
            .to_owned();
        let path_str = path.to_string_lossy().into_owned();
        self.page = Page::Watch;
        self.active_watch_id = Some(format!("local:{}", title));
        self.watch_scrolled_into_pip = false;
        self.scroll_watch_to_top = true;
        self.watch_loading = false;
        self.watch_loading_since = None;
        self.watch_started_at = None;
        self.cancel_stream_pair(&self.active_stream_urls);
        self.active_stream_urls = (path_str.clone(), None);
        self.playing_hls_master = false;
        self.pending_hls_target_height = None;
        self.stream_recovery_attempts = 0;
        self.stream_recovering = None;
        self.stream_recovering_since = None;
        self.buffering_since = None;
        self.stall_since = None;
        self.stall_last_pos = 0.0;
        self.frame_stall_count = 0;
        self.frame_stall_pos = 0.0;
        self.frame_stall_since = None;
        self.hwdec_fallback_tried = false;
        self.last_abr_switch_at = None;
        self.stable_playback_since = None;
        self.last_abr_progress_pos = 0.0;
        self.abr_initial_format_idx = None;
        self.abr_target_height = None;
        self.abr_downgraded = false;
        self.abr_upgrade_attempts = 0;
        self.abr_tried_formats.clear();
        self.last_error = None;
        self.net_online = None;
        self.net_auto_reloaded = false;
        self.sponsor_segments.clear();
        self.last_skipped_end = -1.0;
        self.sponsor_unskipped.clear();
        self.last_sponsor_skip = None;
        self.seeking_pos = None;
        self.selected_format_idx = None;
        self.selected_audio_idx = 0;
        self.selected_caption_idx = None;
        self.selected_caption_tlang = None;
        self.secondary_caption_idx = None;
        self.secondary_caption_tlang = None;
        self.ab_loop_a = None;
        self.ab_loop_b = None;
        self.transcript.clear();
        self.transcript_loading = false;
        self.transcript_error = None;
        self.transcript_query.clear();
        self.transcript_auto_scroll = true;
        self.transcript_last_active_idx = None;
        self.transcript_caption_idx = 0;
        self.cancel_autocut_transition(true);
        self.autocut.reset_for_new_video();
            self.video_ai.reset_for_new_video();
        self.stt.cancel_and_reset();
        self.used_ytdlp = false;
        self.stream_source.clear();
        self.player_menu = PlayerMenu::None;
        self.last_pointer_move = Instant::now();
        self.comments.clear();
        self.comments_next_token = None;
        self.comments_loading = false;
        self.comment_sort_options.clear();
        self.selected_comment_sort = 0;
        self.comment_create_params = None;
        self.comment_draft.clear();
        self.comment_reply_target_id = None;
        self.comment_reply_target_author.clear();
        self.comment_reply_draft.clear();
        self.comment_emotes.clear();
        self.show_chapters = false;
        self.live_chat.clear();
        self.live_chat_token = None;
        self.live_chat_next_poll = None;
        self.live_chat_send_params = None;
        self.live_chat_draft.clear();
        self.live_chat_emotes.clear();
        self.live_chat_is_replay = false;
        self.live_chat_replay_initial_token = None;
        self.live_chat_last_replay_pos = 0.0;
        self.live_chat_replay_pending.clear();
        self.live_chat_generation = self.live_chat_generation.wrapping_add(1);
        self.live_chat_in_flight = false;
        self.live_chat_emote_picker_open = false;
        self.live_chat_view_options.clear();
        self.live_chat_view_menu_open = false;
        self.live_chat_emote_tab = 0;
        self.live_chat_emote_search.clear();
        self.live_chat_viewer_is_member = None;
        self.live_chat_viewer_badge_url = None;
        self.live_chat_restricted_msg = None;
        self.live_chat_poll = None;
        self.live_chat_poll_collapsed = false;
        self.related_base.clear();
        self.related_base_continuation = None;
        self.up_next_active_chip = usize::MAX;
        self.up_next_loading = false;
        if !(self.right_tab == RightTab::Queue
            && (!self.queue.is_empty() || !self.queue_history.is_empty()))
        {
            self.right_tab = RightTab::UpNext;
        }
        self.watch = Some(SharedWatch::from(WatchData {
            creators: Vec::new(),
            id: format!("local:{}", title),
            title,
            channel: i18n::t("playback.offline_download").to_owned(),
            channel_id: None,
            channel_avatar_url: None,
            subscribers_text: String::new(),
            views_text: i18n::t("playback.local_file").to_owned(),
            published_text: path_str.clone(),
            likes_text: String::new(),
            dislikes_text: None,
            is_liked: false,
            is_disliked: false,
            is_subscribed: false,
            notifications: ChannelNotificationParams::default(),
            description: path_str.clone(),
            duration_secs: 0.0,
            video_formats: Vec::new(),
            audio_url: None,
            audio_content_length: 0,
            audio_tracks: Vec::new(),
            replay_archive: None,
            hls_url: None,
            captions: Vec::new(),
            translation_languages: Vec::new(),
            transcript_params: None,
            chapters: Vec::new(),
            heatmap: Vec::new(),
            storyboard: None,
            comments_token: None,
            comments_count_text: String::new(),
            live_chat_token: None,
            related: Vec::new(),
            related_chips: Vec::new(),
            related_continuation: None,
            is_live: false,
            live_dvr: None,
            upcoming_waiting_message: None,
            is_members_only: false,
            resume_secs: None,
            loudness_db: None,
        }));
        self.ensure_active_mpv(self.audio_only_mode);
        if let Some(mpv) = &self.mpv {
            self.configure_mpv_player(mpv);
            mpv.set_ab_loop(None, None);
            mpv.load_stream(&path_str, None, None);
            mpv.set_speed(self.speed);
            mpv.set_loop_file(self.effective_loop_file_for_live(false, false));
        }
    }

    pub(super) fn open_video_id(&mut self, video_id: &str) {
        if self.page != Page::Watch {
            self.prev_page = self.page;
        }
        self.page = Page::Watch;
        self.watch_scrolled_into_pip = false;
        self.mini_player_dismissed = false;
        self.mini_pip_tab = None;
        self.scroll_watch_to_top = true;
        if self.autoplay_played_ids.len() >= 200 {
            self.autoplay_played_ids.clear();
        }
        self.autoplay_played_ids.insert(video_id.to_owned());
        self.load_watch_in_slot(video_id);
    }

    // Background queues use the same stream reset and request without navigating the UI.
    pub(super) fn load_watch_in_slot(&mut self, video_id: &str) {
        self.link_start = None;
        let prev_id = self
            .watch
            .as_ref()
            .map(|w| w.id.clone())
            .or_else(|| self.active_watch_id.clone());
        self.access_notice = None;
        self.active_watch_id = Some(video_id.to_owned());
        self.watch_loading = true;
        if prev_id.as_deref() != Some(video_id) {
            self.stop_history_if_unreferenced(prev_id.as_deref());
        }
        self.watch_loading_since = Some(Instant::now());
        self.used_ytdlp = false;
        self.resolving_ytdlp = false;
        self.start_paused = false;
        self.hibernated_pos = None;
        self.paused_since = None;
        self.watch_started_at = None;
        let prev_urls = std::mem::replace(&mut self.active_stream_urls, (String::new(), None));
        self.cancel_stream_pair(&prev_urls);
        if let Some(mpv) = &self.mpv {
            mpv.stop();
        }
        self.playback = PlaybackState::default();
        self.playing_hls_master = false;
        self.pending_hls_target_height = None;
        self.stream_recovery_attempts = 0;
        self.stream_recovering = None;
        self.stream_recovering_since = None;
        self.buffering_since = None;
        self.stall_since = None;
        self.stall_last_pos = 0.0;
        self.frame_stall_count = 0;
        self.frame_stall_pos = 0.0;
        self.frame_stall_since = None;
        self.hwdec_fallback_tried = false;
        self.last_abr_switch_at = None;
        self.stable_playback_since = None;
        self.last_abr_progress_pos = 0.0;
        self.abr_initial_format_idx = None;
        self.abr_target_height = None;
        self.abr_downgraded = false;
        self.abr_upgrade_attempts = 0;
        self.abr_tried_formats.clear();
        self.last_error = None;
        self.net_online = None;
        self.net_auto_reloaded = false;
        self.sponsor_segments.clear();
        self.last_skipped_end = -1.0;
        self.sponsor_unskipped.clear();
        self.last_sponsor_skip = None;
        self.seeking_pos = None;
        self.selected_audio_idx = 0;
        self.selected_caption_idx = None;
        self.selected_caption_tlang = None;
        self.secondary_caption_idx = None;
        self.secondary_caption_tlang = None;
        self.ab_loop_a = None;
        self.ab_loop_b = None;
        self.transcript.clear();
        self.transcript_loading = false;
        self.transcript_error = None;
        self.transcript_query.clear();
        self.transcript_auto_scroll = true;
        self.transcript_last_active_idx = None;
        self.transcript_caption_idx = 0;
        self.cancel_autocut_transition(true);
        self.autocut.reset_for_new_video();
            self.video_ai.reset_for_new_video();
        self.stt.cancel_and_reset();
        self.player_menu = PlayerMenu::None;
        self.last_pointer_move = Instant::now();
        self.comments.clear();
        self.comments_next_token = None;
        self.comments_loading = false;
        self.comment_sort_options.clear();
        self.selected_comment_sort = 0;
        self.comment_create_params = None;
        self.comment_draft.clear();
        self.comment_reply_target_id = None;
        self.comment_reply_target_author.clear();
        self.comment_reply_draft.clear();
        self.comment_emotes.clear();
        self.show_chapters = false;
        self.live_chat.clear();
        self.live_chat_token = None;
        self.live_chat_next_poll = None;
        self.live_chat_send_params = None;
        self.live_chat_draft.clear();
        self.live_chat_emotes.clear();
        self.live_chat_is_replay = false;
        self.live_chat_replay_initial_token = None;
        self.live_chat_last_replay_pos = 0.0;
        self.live_chat_replay_pending.clear();
        self.live_chat_generation = self.live_chat_generation.wrapping_add(1);
        self.live_chat_in_flight = false;
        self.live_chat_emote_picker_open = false;
        self.live_chat_view_options.clear();
        self.live_chat_view_menu_open = false;
        self.live_chat_emote_tab = 0;
        self.live_chat_emote_search.clear();
        self.live_chat_viewer_is_member = None;
        self.live_chat_viewer_badge_url = None;
        self.live_chat_restricted_msg = None;
        self.live_chat_poll = None;
        self.live_chat_poll_collapsed = false;
        self.related_base.clear();
        self.related_base_continuation = None;
        self.up_next_active_chip = usize::MAX;
        self.up_next_loading = false;
        if !(self.right_tab == RightTab::Queue
            && (!self.queue.is_empty() || !self.queue_history.is_empty()))
        {
            self.right_tab = RightTab::UpNext;
        }
        let _ = self.backend.tx.send(Request::Watch {
            video_id: video_id.to_owned(),
            quality: self.preferred_quality,
            sync_history: self.sync_history && !self.history_paused && !self.incognito_mode,
        });
        // Watch already fetches SponsorBlock in parallel; request DeArrow/RYD cleanly via cache-aware helper
        if self.dearrow_any_active() || self.ryd_enabled {
            let da_recently_failed = self
                .dearrow_failed_at
                .get(video_id)
                .is_some_and(|t| t.elapsed() < Duration::from_secs(60));
            let want_da = self.dearrow_any_active()
                && !self.dearrow_cache.contains_key(video_id)
                && !self.dearrow_inflight.contains(video_id)
                && !da_recently_failed;
            let want_ryd = self.ryd_enabled
                && !self.ryd_cache.contains_key(video_id)
                && !self.ryd_inflight.contains(video_id);
            if want_da {
                self.dearrow_inflight.insert(video_id.to_owned());
            }
            if want_ryd {
                self.ryd_inflight.insert(video_id.to_owned());
            }
            if want_da || want_ryd {
                let _ = self.backend.tx.send(Request::LoadCommunityMeta {
                    video_id: video_id.to_owned(),
                    sponsorblock: false,
                    dearrow: want_da,
                    ryd: want_ryd,
                });
            }
        }
    }
}

pub(super) fn should_keep_bg_video_warm(
    audio_only_mode: bool,
    paused: bool,
    muted: bool,
    video_track_hidden: bool,
    warm_remaining: usize,
) -> bool {
    !video_track_hidden && !audio_only_mode && !paused && !muted && warm_remaining > 0
}

pub(super) fn bg_index_for_visual_tab(
    active_tab: usize,
    tab_idx: usize,
    bg_len: usize,
) -> Option<usize> {
    if tab_idx == active_tab || tab_idx > bg_len {
        return None;
    }
    Some(if tab_idx < active_tab {
        tab_idx
    } else {
        tab_idx - 1
    })
}

pub(super) fn visual_tab_for_bg_index(active_tab: usize, bg_idx: usize) -> usize {
    if bg_idx < active_tab {
        bg_idx
    } else {
        bg_idx + 1
    }
}

pub(super) fn plan_tab_switch(
    active_tab: usize,
    target_tab: usize,
    bg_len: usize,
) -> Option<(usize, usize)> {
    if target_tab == active_tab || target_tab > bg_len {
        return None;
    }
    let remove_idx = if target_tab < active_tab {
        target_tab
    } else {
        target_tab - 1
    };
    let insert_idx = if active_tab < target_tab {
        active_tab
    } else {
        active_tab - 1
    };
    Some((remove_idx, insert_idx))
}

/// Plans reordering a visual tab from `from_tab` to `to_tab` across `(active_tab, bg_player_tabs)`.
/// Returns `(Option<(remove_bg_idx, insert_bg_idx)>, new_active_tab)`.
pub(super) fn plan_tab_move(
    active_tab: usize,
    from_tab: usize,
    to_tab: usize,
    bg_len: usize,
) -> Option<(Option<(usize, usize)>, usize)> {
    let total = bg_len + 1;
    if from_tab == to_tab || from_tab >= total || to_tab >= total {
        return None;
    }
    if from_tab == active_tab {
        // Moving the active tab only changes its visual slot; background slots keep their order.
        return Some((None, to_tab));
    }
    let rem_bg = bg_index_for_visual_tab(active_tab, from_tab, bg_len)?;
    let active_after_remove = if from_tab < active_tab {
        active_tab - 1
    } else {
        active_tab
    };
    let (ins_bg, new_active) = if to_tab <= active_after_remove {
        (to_tab, active_after_remove + 1)
    } else {
        (to_tab - 1, active_after_remove)
    };
    Some((Some((rem_bg, ins_bg)), new_active))
}

/// Chooses which visual player tab the in-app mini-PiP should display.
/// - Respects `pinned_tab` if it still holds a video.
/// - Otherwise prefers `active_tab` if it is playing, then the first playing
///   tab, then `active_tab` if it holds a video, then the first media tab.
pub(super) fn pick_mini_pip_tab(
    active_tab: usize,
    pinned_tab: Option<usize>,
    media_tabs: &[(usize, bool)],
) -> Option<usize> {
    if let Some(pin) = pinned_tab {
        if media_tabs.iter().any(|&(idx, _)| idx == pin) {
            return Some(pin);
        }
    }
    if media_tabs
        .iter()
        .any(|&(idx, playing)| idx == active_tab && playing)
    {
        return Some(active_tab);
    }
    if let Some(&(idx, _)) = media_tabs.iter().find(|&&(_, playing)| playing) {
        return Some(idx);
    }
    if media_tabs.iter().any(|&(idx, _)| idx == active_tab) {
        return Some(active_tab);
    }
    media_tabs.first().map(|&(idx, _)| idx)
}

/// Cycles `current_tab` forward (`step > 0`) or backward (`step < 0`) across `media_tabs`.
pub(super) fn cycle_mini_pip_tab(
    current_tab: usize,
    media_tabs: &[(usize, bool)],
    step: isize,
) -> Option<usize> {
    let len = media_tabs.len();
    if len <= 1 {
        return None;
    }
    let pos = media_tabs
        .iter()
        .position(|&(idx, _)| idx == current_tab)
        .unwrap_or(0) as isize;
    let next = (pos + step).rem_euclid(len as isize) as usize;
    Some(media_tabs[next].0)
}

#[cfg(test)]
mod mini_pip_tab_tests {
    use super::{cycle_mini_pip_tab, pick_mini_pip_tab};

    #[test]
    fn picks_playing_background_tab_when_active_is_empty_or_paused() {
        let media = [(0, false), (2, true), (3, false)];
        assert_eq!(pick_mini_pip_tab(1, None, &media), Some(2));
        assert_eq!(pick_mini_pip_tab(0, None, &media), Some(2));
    }

    #[test]
    fn honors_valid_pinned_tab_and_falls_back_when_removed() {
        let media = [(0, true), (2, false)];
        assert_eq!(pick_mini_pip_tab(0, Some(2), &media), Some(2));
        assert_eq!(pick_mini_pip_tab(0, Some(1), &media), Some(0));
    }

    #[test]
    fn cycles_forward_and_backward_with_wraparound() {
        let media = [(0, false), (2, true), (4, false)];
        assert_eq!(cycle_mini_pip_tab(0, &media, 1), Some(2));
        assert_eq!(cycle_mini_pip_tab(4, &media, 1), Some(0));
        assert_eq!(cycle_mini_pip_tab(0, &media, -1), Some(4));
        assert_eq!(cycle_mini_pip_tab(0, &[(0, true)], 1), None);
    }
}
