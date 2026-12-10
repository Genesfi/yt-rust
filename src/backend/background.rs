use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crossbeam_channel::Sender;

use crate::auth::Session;
use crate::innertube::{self, WebConfig};

use super::types::{PlaybackCursor, Response};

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

pub(super) async fn report_history_loop(
    http: reqwest::Client,
    data_dir: PathBuf,
    video_id: String,
    cfg: WebConfig,
    session: Session,
    cursor: Arc<PlaybackCursor>,
    generation: u64,
) {
    let sts = innertube::fetch_signature_timestamp(&http, &data_dir).await;
    let Ok(w) = innertube::report_play(&http, &video_id, &cfg, &session, sts).await else {
        log::warn!("failed to report play for {video_id}");
        return;
    };

    let started = std::time::Instant::now();
    let mut flush = w.flush_at.iter().copied();
    let mut due = flush.next().unwrap_or(w.flush_every);
    let mut from = cursor.pos_secs();
    let mut at = from;

    loop {
        tokio::select! {
            _ = tokio::time::sleep(std::time::Duration::from_secs(1)) => {}
            _ = cursor.notify.notified() => {}
        }
        let completed_pos = cursor.completed_pos_for(generation);
        let gone = cursor.generation.load(Ordering::Acquire) != generation
            || completed_pos.is_some();
        if let Some(done_pos) = completed_pos {
            at = at.max(done_pos);
        } else if !gone && !cursor.paused.load(Ordering::Relaxed) {
            let now = cursor.pos_secs();
            if now < at || now > at + 5.0 {
                from = now;
            }
            at = now;
        }
        let elapsed = started.elapsed().as_secs();
        if !gone && elapsed < due {
            continue;
        }
        if at > from || gone {
            if let Err(e) = innertube::report_watchtime(
                &http,
                &w,
                &session,
                from,
                at,
                started.elapsed().as_secs_f64(),
                gone,
            )
            .await
            {
                log::warn!("watchtime report failed for {video_id}: {e:#}");
            }
            from = at;
        }
        if gone {
            return;
        }
        due = flush.next().unwrap_or(due + w.flush_every);
    }
}
