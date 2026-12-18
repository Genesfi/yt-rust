use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crossbeam_channel::Sender;

use crate::auth::Session;
use crate::innertube::{self, WatchtimeState, WebConfig};

use super::types::{PlaybackCursor, Response, VideoPlaybackTrack};

pub(super) async fn rotate_cookies_loop(
    http: reqwest::Client,
    shared_session: Arc<Mutex<Option<Session>>>,
    auth_epoch: Arc<AtomicU64>,
    data_dir: PathBuf,
    resp_tx: Sender<Response>,
    wake: Arc<dyn Fn() + Send + Sync>,
) {
    tokio::time::sleep(std::time::Duration::from_secs(15)).await;
    loop {
        let cur = shared_session.lock().unwrap().clone();
        if let Some(sess) = cur {
            match sess.rotate(&http).await {
                Ok(lines) => {
                    let updated = {
                        let mut guard = shared_session.lock().unwrap();
                        if let Some(ref active) = *guard {
                            if let Some(next) =
                                active.updated(lines.iter().map(String::as_str))
                            {
                                *guard = Some(next.clone());
                                Some(next)
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    };
                    if let Some(s) = updated {
                        s.save(&data_dir);
                    }
                }
                Err(e) if e.is::<crate::auth::RevokedError>() => {
                    *shared_session.lock().unwrap() = None;
                    auth_epoch.fetch_add(1, Ordering::SeqCst);
                    Session::clear(&data_dir);
                    let _ = resp_tx.send(Response::SessionRevoked);
                    wake();
                }
                Err(e) => {
                    log::warn!("cookie rotation skipped (transient): {e:#}");
                }
            }
        }
        tokio::time::sleep(std::time::Duration::from_secs(480)).await;
    }
}

/// Sanitizes `(st, et)` for YouTube `/api/stats/watchtime` so AI Cut / Auto-Cut jumps,
/// 3x speedups, and immediate outro-to-EOF skips never claim impossible watch spans or
/// zero-length `st == et` intervals that YouTube's server rejects.
pub(crate) fn sanitize_watchtime_segment(
    from: f64,
    to: f64,
    wall_dt: f64,
    completed: bool,
    is_final: bool,
    last_reported_at: f64,
) -> Option<(f64, f64)> {
    let to = to.max(0.0);
    let from = from.max(0.0);
    if completed {
        if to <= 0.1 {
            return None;
        }
        let max_span = (wall_dt.max(1.0) * 2.0 + 3.0).clamp(2.0, 45.0);
        let st = if to > from && (to - from) >= 0.5 && (to - from) <= max_span {
            from
        } else {
            (to - 1.5).max(0.0)
        };
        return Some((st, to));
    }
    if to > from + 0.05 {
        let max_span = (wall_dt.max(1.0) * 2.0 + 3.0).clamp(4.0, 80.0);
        let st = if to - from > max_span {
            (to - max_span).max(0.0)
        } else {
            from
        };
        return Some((st, to));
    }
    if is_final && to > 1.0 && (to - last_reported_at).abs() > 1.0 {
        return Some(((to - 0.5).max(0.0), to));
    }
    None
}

struct TrackFinishGuard {
    cursor: Arc<PlaybackCursor>,
    video_id: String,
    generation: u64,
}

impl Drop for TrackFinishGuard {
    fn drop(&mut self) {
        self.cursor.finish_track(&self.video_id, self.generation);
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn report_history_loop(
    http: reqwest::Client,
    data_dir: PathBuf,
    video_id: String,
    cfg: WebConfig,
    session: Session,
    cursor: Arc<PlaybackCursor>,
    track: Arc<VideoPlaybackTrack>,
    generation: u64,
) {
    let _finish_guard = TrackFinishGuard {
        cursor,
        video_id: video_id.clone(),
        generation,
    };
    let sts = innertube::fetch_signature_timestamp(&http, &data_dir).await;
    let mut w_opt = None;
    for attempt in 0..3 {
        if track.generation.load(Ordering::Acquire) != generation {
            return;
        }
        match innertube::report_play(&http, &video_id, &cfg, &session, sts).await {
            Ok(w) => {
                w_opt = Some(w);
                break;
            }
            Err(e) if attempt < 2 => {
                log::warn!("report_play attempt {} failed for {video_id}: {e:#}", attempt + 1);
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
            Err(e) => {
                log::warn!("failed to report play for {video_id}: {e:#}");
                return;
            }
        }
    }
    let Some(w) = w_opt else {
        return;
    };

    let started = Instant::now();
    let mut last_tick = started;
    let mut playing_wall_dt = 0.0_f64;
    let mut last_flush_at = started - Duration::from_secs(10);
    let mut flush = w.flush_at.iter().copied();
    let mut due = flush.next().unwrap_or(w.flush_every);
    let mut from = track.pos_secs();
    let mut at = from;
    let mut last_reported_at = -1.0_f64;

    loop {
        let sleep_dur = if track.paused.load(Ordering::Relaxed) {
            Duration::from_secs(5)
        } else {
            Duration::from_secs(1)
        };
        tokio::select! {
            _ = tokio::time::sleep(sleep_dur) => {}
            _ = track.notify.notified() => {}
        }
        let tick_dt = last_tick.elapsed().as_secs_f64().min(5.0);
        last_tick = Instant::now();

        let completed_pos = track.completed_pos_for(generation);
        let gone = track.generation.load(Ordering::Acquire) != generation
            || completed_pos.is_some();
        let is_paused = track.paused.load(Ordering::Relaxed);

        if let Some(done_pos) = completed_pos {
            at = at.max(done_pos);
        } else if !gone && !is_paused {
            let now = track.pos_secs();
            let jumped = now < at - 0.5 || now > at + 5.0;
            if jumped {
                if at > from + 0.5 && last_flush_at.elapsed() >= Duration::from_secs(3) {
                    if let Some((st, et)) = sanitize_watchtime_segment(
                        from,
                        at,
                        playing_wall_dt,
                        false,
                        false,
                        last_reported_at,
                    ) {
                        if let Err(e) = innertube::report_watchtime_with_state(
                            &http,
                            &w,
                            &session,
                            st,
                            et,
                            started.elapsed().as_secs_f64(),
                            WatchtimeState::Playing,
                            false,
                        )
                        .await
                        {
                            log::warn!("pre-jump watchtime report failed for {video_id}: {e:#}");
                        } else {
                            last_reported_at = et;
                            last_flush_at = Instant::now();
                        }
                    }
                }
                from = now;
                at = now;
                playing_wall_dt = 0.0;
                let soon = started.elapsed().as_secs() + 8;
                if due > soon {
                    due = soon;
                }
            } else {
                at = now;
                playing_wall_dt += tick_dt;
            }
        }

        let elapsed = started.elapsed().as_secs();
        let pause_flush =
            is_paused && at > from + 1.0 && last_flush_at.elapsed() >= Duration::from_secs(3);
        if !gone && !pause_flush && elapsed < due {
            continue;
        }

        let completed = completed_pos.is_some();
        if let Some((st, et)) = sanitize_watchtime_segment(
            from,
            at,
            playing_wall_dt,
            completed,
            gone,
            last_reported_at,
        ) {
            let state = if completed {
                WatchtimeState::Ended
            } else if gone || is_paused {
                WatchtimeState::Paused
            } else {
                WatchtimeState::Playing
            };
            let mut res = innertube::report_watchtime_with_state(
                &http,
                &w,
                &session,
                st,
                et,
                started.elapsed().as_secs_f64(),
                state,
                gone,
            )
            .await;
            if res.is_err() && gone {
                tokio::time::sleep(Duration::from_millis(1500)).await;
                res = innertube::report_watchtime_with_state(
                    &http,
                    &w,
                    &session,
                    st,
                    et,
                    started.elapsed().as_secs_f64(),
                    state,
                    gone,
                )
                .await;
            }
            match res {
                Ok(()) => {
                    from = et;
                    at = at.max(et);
                    last_reported_at = et;
                    playing_wall_dt = 0.0;
                    last_flush_at = Instant::now();
                }
                Err(e) => {
                    log::warn!("watchtime report failed for {video_id}: {e:#}");
                }
            }
        }
        if gone {
            return;
        }
        if elapsed >= due {
            due = flush.next().unwrap_or(due + w.flush_every);
        }
    }
}
