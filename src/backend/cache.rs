use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crossbeam_channel::Sender;
use serde::{Deserialize, Serialize};

use crate::auth::Session;
use crate::innertube::{self, WebConfig};
use crate::model::SidebarChannel;

use super::types::Response;

#[derive(Clone, Default, Serialize, Deserialize)]
pub(super) struct ThumbDiskCache {
    pub(super) playlist_thumbs: HashMap<String, String>,
    pub(super) channel_avatars: HashMap<String, String>,
}

impl ThumbDiskCache {
    pub(super) fn load(dir: &Path) -> Self {
        let Ok(raw) = std::fs::read_to_string(dir.join("thumb_caches.json")) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub(super) fn save(&self, dir: &Path) {
        if self.playlist_thumbs.is_empty() && self.channel_avatars.is_empty() {
            return;
        }
        if let Ok(json) = serde_json::to_string(self) {
            let _ = std::fs::write(dir.join("thumb_caches.json"), json);
        }
    }
}

pub(super) async fn load_guide_and_backfill_thumbs(
    http: reqwest::Client,
    cfg: WebConfig,
    session: Session,
    thumb_cache: Arc<Mutex<ThumbDiskCache>>,
    latest_guide_channels: Arc<Mutex<Vec<SidebarChannel>>>,
    data_dir: PathBuf,
    resp_tx: Sender<Response>,
    wake: Arc<dyn Fn() + Send + Sync>,
) {
    let Ok((channels, mut playlists)) = innertube::fetch_guide_fast(&http, &cfg, &session).await
    else {
        return;
    };
    *latest_guide_channels.lock().unwrap() = channels.clone();

    let mut missing = Vec::new();
    {
        let mut tc = thumb_cache.lock().unwrap();
        let mut cache_dirty = false;
        for ch in &channels {
            if let Some(av) = &ch.avatar_url {
                if tc
                    .channel_avatars
                    .insert(ch.browse_id.clone(), av.clone())
                    .as_deref()
                    != Some(av.as_str())
                {
                    cache_dirty = true;
                }
            }
        }
        for pl in &mut playlists {
            let key = pl.browse_id.strip_prefix("VL").unwrap_or(&pl.browse_id);
            if let Some(thumb) = &pl.thumbnail_url {
                if tc
                    .playlist_thumbs
                    .insert(key.to_owned(), thumb.clone())
                    .as_deref()
                    != Some(thumb.as_str())
                {
                    cache_dirty = true;
                }
            } else if let Some(cached) = tc.playlist_thumbs.get(key) {
                pl.thumbnail_url = Some(cached.clone());
            } else if !pl.browse_id.is_empty() {
                missing.push(pl.browse_id.clone());
            }
        }
        if cache_dirty {
            tc.save(&data_dir);
        }
    }

    let _ = resp_tx.send(Response::GuideLoaded {
        channels,
        playlists,
    });
    wake();

    if !missing.is_empty() {
        let resolved =
            innertube::fetch_missing_playlist_thumbs(&http, missing, &cfg, &session).await;
        if !resolved.is_empty() {
            {
                let mut tc = thumb_cache.lock().unwrap();
                for (pid, url) in &resolved {
                    tc.playlist_thumbs.insert(pid.clone(), url.clone());
                }
                tc.save(&data_dir);
            }
            let _ = resp_tx.send(Response::PlaylistThumbsResolved(resolved));
            wake();
        }
    }
}
