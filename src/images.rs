//! Custom egui `BytesLoader` and `TextureLoader` modeled after `ytm-rs`:
//! reuses the backend's pooled `reqwest::Client`, bounds concurrent image
//! fetches, persists a trimmed disk cache (`thumbs/`), retries transient errors,
//! and evicts offscreen GPU textures beyond a memory budget.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui::load::{
    Bytes, BytesLoadResult, BytesLoader, BytesPoll, ImagePoll, LoadError, SizeHint, SizedTexture,
    TextureLoadResult, TextureLoader, TexturePoll,
};
use egui::{TextureHandle, TextureOptions, Vec2};

use crate::backend::Backend;

const RETRY_AFTER: Duration = Duration::from_secs(30);
const DISK_MAX_FILE: usize = 256 * 1024;
const DISK_BUDGET: u64 = 48 * 1024 * 1024;
const MAX_DOWNLOADS: usize = 8;
const BYTES_BUDGET: usize = 4 * 1024 * 1024;
const TEXTURE_BUDGET: usize = 48 * 1024 * 1024;
const NAV_TRIM_BUDGET: usize = 24 * 1024 * 1024;
const BIG: usize = 2 * 1024 * 1024;
const BIG_UNUSED: Duration = Duration::from_secs(12);
const MAX_THUMB_PIXELS: usize = 640 * 360;

static NAV_GEN: AtomicU64 = AtomicU64::new(0);

/// Called on page navigation so off-page GPU/RAM textures are aggressively trimmed once the new page draws.
pub fn notify_page_navigated() {
    NAV_GEN.fetch_add(1, Ordering::AcqRel);
}

enum Entry {
    Pending,
    Ready(Arc<[u8]>, Option<String>),
    Failed(String, Instant, bool),
}

fn is_http(uri: &str) -> bool {
    uri.starts_with("https://") || uri.starts_with("http://")
}

pub struct HttpImages {
    backend: Backend,
    cache: Arc<Mutex<HashMap<String, Entry>>>,
    dir: std::path::PathBuf,
    turns: Arc<tokio::sync::Semaphore>,
}

impl HttpImages {
    pub fn new(backend: Backend) -> Self {
        let dir = backend.data_dir().join("thumbs");
        let _ = std::fs::create_dir_all(&dir);
        trim(&dir);
        Self {
            backend,
            cache: Default::default(),
            dir,
            turns: Arc::new(tokio::sync::Semaphore::new(MAX_DOWNLOADS)),
        }
    }
}

fn store(cache: &Mutex<HashMap<String, Entry>>, uri: &str, entry: Entry) {
    let mut cache = cache.lock().unwrap();
    let Some(slot) = cache.get_mut(uri) else {
        return;
    };
    *slot = entry;
    if cache.len() > 512 {
        cache.retain(|k, e| match e {
            Entry::Failed(_, at, false) if k != uri && at.elapsed() >= RETRY_AFTER => false,
            _ => true,
        });
    }
    let mut total: usize = cache
        .values()
        .map(|e| if let Entry::Ready(b, _) = e { b.len() } else { 0 })
        .sum();
    if total <= BYTES_BUDGET {
        return;
    }
    cache.retain(|k, e| {
        let Entry::Ready(b, _) = e else {
            return true;
        };
        if total <= BYTES_BUDGET || k == uri {
            return true;
        }
        total -= b.len();
        false
    });
}

fn disk_path(dir: &std::path::Path, uri: &str) -> std::path::PathBuf {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    uri.hash(&mut h);
    dir.join(format!("{:016x}", h.finish()))
}

fn trim(dir: &std::path::Path) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<_> = rd
        .flatten()
        .filter_map(|f| {
            let m = f.metadata().ok()?;
            Some((m.modified().ok()?, m.len(), f.path()))
        })
        .collect();
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    files.sort();
    for (_, len, path) in files {
        if total <= DISK_BUDGET {
            break;
        }
        if std::fs::remove_file(path).is_ok() {
            total -= len;
        }
    }
}

impl BytesLoader for HttpImages {
    fn id(&self) -> &str {
        egui::generate_loader_id!(HttpImages)
    }

    fn load(&self, _ctx: &egui::Context, uri: &str) -> BytesLoadResult {
        if !is_http(uri) {
            return Err(LoadError::NotSupported);
        }
        let mut cache = self.cache.lock().unwrap();
        match cache.get(uri) {
            Some(Entry::Ready(bytes, mime)) => {
                return Ok(BytesPoll::Ready {
                    size: None,
                    bytes: Bytes::Shared(bytes.clone()),
                    mime: mime.clone(),
                });
            }
            Some(Entry::Pending) => return Ok(BytesPoll::Pending { size: None }),
            Some(Entry::Failed(e, _, true)) => {
                return Err(LoadError::Loading(e.clone()));
            }
            Some(Entry::Failed(e, at, false)) if at.elapsed() < RETRY_AFTER => {
                return Err(LoadError::Loading(e.clone()));
            }
            Some(Entry::Failed(..)) | None => {}
        }
        cache.insert(uri.to_owned(), Entry::Pending);
        drop(cache);

        let (http, cache, uri, backend) = (
            self.backend.http(),
            self.cache.clone(),
            uri.to_owned(),
            self.backend.clone(),
        );
        let turns = self.turns.clone();
        let file = disk_path(&self.dir, &uri);
        self.backend.spawn_task(async move {
            if let Ok(bytes) = std::fs::read(&file) {
                let _ = std::fs::File::options()
                    .write(true)
                    .open(&file)
                    .and_then(|f| f.set_modified(std::time::SystemTime::now()));
                store(&cache, &uri, Entry::Ready(Arc::from(bytes), None));
                backend.wake();
                return;
            }
            let res = async {
                let _turn = turns.acquire().await;
                let resp = http.get(&uri).send().await?.error_for_status()?;
                let mime = resp
                    .headers()
                    .get(reqwest::header::CONTENT_TYPE)
                    .and_then(|v| v.to_str().ok())
                    .map(str::to_owned);
                Ok::<_, reqwest::Error>((resp.bytes().await?, mime))
            }
            .await;
            let entry = match res {
                Ok((bytes, mime)) => {
                    if bytes.len() <= DISK_MAX_FILE {
                        let _ = std::fs::write(&file, &bytes);
                    }
                    Entry::Ready(Arc::from(&bytes[..]), mime)
                }
                Err(e) => {
                    let permanent = e
                        .status()
                        .is_some_and(|s| s.as_u16() == 404 || s.as_u16() == 410);
                    Entry::Failed(e.to_string(), Instant::now(), permanent)
                }
            };
            store(&cache, &uri, entry);
            backend.wake();
        });
        Ok(BytesPoll::Pending { size: None })
    }

    fn forget(&self, uri: &str) {
        let mut cache = self.cache.lock().unwrap();
        if matches!(cache.get(uri), Some(Entry::Ready(..))) {
            cache.remove(uri);
        }
    }

    fn forget_all(&self) {
        self.cache.lock().unwrap().clear();
    }

    fn byte_size(&self) -> usize {
        self.cache
            .lock()
            .unwrap()
            .values()
            .map(|e| match e {
                Entry::Ready(b, _) => b.len(),
                _ => 0,
            })
            .sum()
    }

    fn has_pending(&self) -> bool {
        self.cache
            .lock()
            .unwrap()
            .values()
            .any(|e| matches!(e, Entry::Pending))
    }
}

struct Texture {
    handle: TextureHandle,
    options: TextureOptions,
    size: Vec2,
    last_used: u64,
    nav_gen: u64,
    drawn: Instant,
}

#[derive(Default)]
struct TextureState {
    pass: u64,
    seen_nav_gen: u64,
    nav_changed_at: Option<Instant>,
    cache: HashMap<String, Texture>,
}

/// Bounded GPU texture cache that releases CPU decoded copies immediately after upload.
#[derive(Default)]
pub struct Textures {
    state: Mutex<TextureState>,
}

impl TextureLoader for Textures {
    fn id(&self) -> &str {
        egui::generate_loader_id!(Textures)
    }

    fn load(
        &self,
        ctx: &egui::Context,
        uri: &str,
        options: TextureOptions,
        size_hint: SizeHint,
    ) -> TextureLoadResult {
        if !is_http(uri) {
            return Err(LoadError::NotSupported);
        }
        {
            let mut state = self.state.lock().unwrap();
            let pass = state.pass;
            let nav_gen = NAV_GEN.load(Ordering::Acquire);
            if let Some(t) = state.cache.get_mut(uri).filter(|t| t.options == options) {
                t.last_used = pass;
                t.nav_gen = nav_gen;
                t.drawn = Instant::now();
                return Ok(TexturePoll::Ready {
                    texture: SizedTexture::new(t.handle.id(), t.size),
                });
            }
        }
        match ctx.try_load_image(uri, size_hint) {
            Err(e) => {
                let loaders = ctx.loaders();
                for l in loaders.image.lock().iter() {
                    l.forget(uri);
                }
                Err(e)
            }
            Ok(ImagePoll::Pending { size }) => Ok(TexturePoll::Pending { size }),
            Ok(ImagePoll::Ready { image }) => {
                let image = downscale_if_oversized(image);
                // Inspect decoded pixels once, without reading the texture back from the GPU.
                if uri.contains("ytimg.com/vi") {
                    let key = egui::Id::new(("blank_thumbnail", uri));
                    if blank_thumbnail(&image) {
                        ctx.data_mut(|data| data.insert_temp(key, true));
                    } else {
                        ctx.data_mut(|data| data.remove::<bool>(key));
                    }
                }
                let size = image.source_size;
                let handle = ctx.load_texture(uri, image, options);
                let texture = SizedTexture::new(handle.id(), size);
                let loaders = ctx.loaders();
                for l in loaders.bytes.lock().iter() {
                    l.forget(uri);
                }
                for l in loaders.image.lock().iter() {
                    l.forget(uri);
                }
                let mut state = self.state.lock().unwrap();
                let last_used = state.pass;
                let nav_gen = NAV_GEN.load(Ordering::Acquire);
                state.cache.insert(
                    uri.to_owned(),
                    Texture {
                        handle,
                        options,
                        size,
                        last_used,
                        nav_gen,
                        drawn: Instant::now(),
                    },
                );
                Ok(TexturePoll::Ready { texture })
            }
        }
    }

    fn forget(&self, uri: &str) {
        self.state.lock().unwrap().cache.remove(uri);
    }

    fn forget_all(&self) {
        self.state.lock().unwrap().cache.clear();
    }

    fn end_pass(&self, pass_index: u64) {
        let mut state = self.state.lock().unwrap();
        state.pass = pass_index;
        let cur_nav = NAV_GEN.load(Ordering::Acquire);
        if cur_nav != state.seen_nav_gen {
            state.seen_nav_gen = cur_nav;
            state.nav_changed_at = Some(Instant::now());
        }
        state
            .cache
            .retain(|_, t| t.handle.byte_size() < BIG || t.drawn.elapsed() < BIG_UNUSED);
        let mut total = state
            .cache
            .values()
            .map(|t| t.handle.byte_size())
            .sum::<usize>();

        // After navigating to a new page, trim textures from earlier pages down to NAV_TRIM_BUDGET.
        if let Some(at) = state.nav_changed_at {
            if at.elapsed() >= Duration::from_millis(1200) {
                state.nav_changed_at = None;
                if total > NAV_TRIM_BUDGET {
                    let mut stale: Vec<(u64, u64, String)> = state
                        .cache
                        .iter()
                        .filter(|(_, t)| {
                            t.nav_gen < cur_nav
                                && t.last_used + 8 < pass_index
                                && t.drawn.elapsed() >= Duration::from_secs(2)
                        })
                        .map(|(k, t)| (t.nav_gen, t.last_used, k.clone()))
                        .collect();
                    stale.sort_unstable();
                    for (_, _, uri) in stale {
                        if total <= NAV_TRIM_BUDGET {
                            break;
                        }
                        if let Some(t) = state.cache.remove(&uri) {
                            total -= t.handle.byte_size();
                        }
                    }
                }
            }
        }

        if total <= TEXTURE_BUDGET {
            return;
        }
        let mut old: Vec<(u64, String)> = state
            .cache
            .iter()
            .filter(|(_, t)| {
                t.last_used + 8 < pass_index && t.drawn.elapsed() >= Duration::from_secs(2)
            })
            .map(|(k, t)| (t.last_used, k.clone()))
            .collect();
        old.sort_unstable();
        for (_, uri) in old {
            if total <= TEXTURE_BUDGET * 3 / 4 {
                break;
            }
            if let Some(t) = state.cache.remove(&uri) {
                total -= t.handle.byte_size();
            }
        }
    }

    fn byte_size(&self) -> usize {
        self.state
            .lock()
            .unwrap()
            .cache
            .values()
            .map(|t| t.handle.byte_size())
            .sum()
    }
}

/// Downscales oversized decoded thumbnails (e.g. 1280x720 -> 640x360) before GPU upload,
/// cutting RGBA texture RAM and OpenGL driver shadow copies by ~4x while keeping cards crisp.
fn downscale_if_oversized(image: Arc<egui::ColorImage>) -> Arc<egui::ColorImage> {
    let [w, h] = image.size;
    if w == 0 || h == 0 || w * h <= MAX_THUMB_PIXELS {
        return image;
    }
    // Preserve aspect ratio while capping total pixel area near MAX_THUMB_PIXELS.
    let scale = (MAX_THUMB_PIXELS as f32 / (w * h) as f32).sqrt();
    let nw = ((w as f32 * scale).round() as usize).clamp(1, w);
    let nh = ((h as f32 * scale).round() as usize).clamp(1, h);
    if nw >= w && nh >= h {
        return image;
    }
    let src = &image.pixels;
    let mut dst = Vec::with_capacity(nw * nh);
    for y in 0..nh {
        let y0 = y * h / nh;
        let y1 = (((y + 1) * h).div_ceil(nh)).min(h).max(y0 + 1);
        for x in 0..nw {
            let x0 = x * w / nw;
            let x1 = (((x + 1) * w).div_ceil(nw)).min(w).max(x0 + 1);
            let mut r = 0u32;
            let mut g = 0u32;
            let mut b = 0u32;
            let mut a = 0u32;
            let mut count = 0u32;
            for sy in y0..y1 {
                let row = sy * w;
                for sx in x0..x1 {
                    let p = src[row + sx];
                    r += u32::from(p.r());
                    g += u32::from(p.g());
                    b += u32::from(p.b());
                    a += u32::from(p.a());
                    count += 1;
                }
            }
            let c = count.max(1);
            dst.push(egui::Color32::from_rgba_premultiplied(
                (r / c) as u8,
                (g / c) as u8,
                (b / c) as u8,
                (a / c) as u8,
            ));
        }
    }
    Arc::new(egui::ColorImage {
        size: [nw, nh],
        source_size: image.source_size,
        pixels: dst,
    })
}

fn blank_thumbnail(image: &egui::ColorImage) -> bool {
    let Some(first) = image.pixels.first() else { return false };
    // Flat grey placeholders and black frames, allowing a little JPEG noise.
    // Stop on the first contrasting pixel so detailed dark shots survive.
    let level = first.g();
    level <= 220 && image.pixels.iter().all(|p| {
        [p.r(), p.g(), p.b()].iter().all(|v| v.abs_diff(level) <= 4)
    })
}

pub fn thumbnail_is_blank(ctx: &egui::Context, uri: &str) -> bool {
    let key = egui::Id::new(("blank_thumbnail", uri));
    ctx.data(|data| data.get_temp::<bool>(key).unwrap_or(false))
}

#[test]
fn black_thumbnail_detection_preserves_dark_images_with_detail() {
    let mut image = egui::ColorImage::filled([64, 64], egui::Color32::BLACK);
    assert!(blank_thumbnail(&image));
    let grey = egui::ColorImage::filled([64, 64], egui::Color32::from_gray(120));
    assert!(blank_thumbnail(&grey));
    let color = egui::ColorImage::filled([64, 64], egui::Color32::RED);
    assert!(!blank_thumbnail(&color));
    image.pixels[1024] = egui::Color32::from_gray(15);
    assert!(!blank_thumbnail(&image));
}
