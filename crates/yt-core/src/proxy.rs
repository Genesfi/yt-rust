use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;

const FIRST_BLOCK: u64 = 64 * 1024;
const BLOCK_SIZE: u64 = 512 * 1024;
const WORKERS: usize = 4;
const PREFETCH_AHEAD: usize = 14;
const PREFETCH_AHEAD_SMALL: usize = 5;
const SMALL_STREAM_BYTES: u64 = 15 * 1024 * 1024;
const INITIAL_OPEN_HEAD_LIMIT: usize = 4;
const KEEP_BEHIND: usize = 6;
const MAX_ACTIVE_RETAIN_SPAN: usize = 24;
const MAX_SESSIONS: usize = 48;
const MAX_TOTAL_CACHE_BYTES: usize = 14 * 1024 * 1024;
const IDLE_CLEAR_SECS: u64 = 4;
const FRESH_URL_WAIT: Duration = Duration::from_secs(6);
const VISIONOS_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";
/// Browser transport for direct TV account media. The TV user agent is
/// reserved for the player API. Keep signed media URLs byte-for-byte intact.
pub const TV_MEDIA_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36";
const WEB_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/136.0.0.0 Safari/537.36";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IpFamily {
    V4,
    V6,
}

/// Extracts the IP address family a `googlevideo.com` URL is bound to (`?ip=...` or `/ip/<addr>/`).
/// Fetching a stream URL over a different IP family than the one it was signed for causes HTTP 403.
pub fn ip_family_of_url(url: &str) -> Option<IpFamily> {
    let ip = url
        .split(['?', '&'])
        .find_map(|p| p.strip_prefix("ip="))
        .or_else(|| url.split_once("/ip/").map(|(_, rest)| rest))?;
    let ip = ip.split(['/', '&', '?']).next()?;
    if ip.contains(':') || ip.to_ascii_lowercase().contains("%3a") {
        Some(IpFamily::V6)
    } else if !ip.is_empty() && ip.chars().all(|c| c.is_ascii_digit() || c == '.') {
        Some(IpFamily::V4)
    } else {
        None
    }
}

/// Extracts `clen=<bytes>` (content length) from a `googlevideo.com` URL query or path when JSON
/// `contentLength` is absent.
pub fn extract_clen_from_url(url: &str) -> u64 {
    url.split(['?', '&'])
        .find_map(|p| p.strip_prefix("clen="))
        .or_else(|| url.split_once("/clen/").map(|(_, rest)| rest))
        .and_then(|s| s.split(['/', '&', '?']).next())
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0)
}

fn build_v4_client() -> Option<reqwest::Client> {
    reqwest::Client::builder()
        .local_address(IpAddr::V4(Ipv4Addr::UNSPECIFIED))
        .connect_timeout(Duration::from_secs(8))
        .pool_idle_timeout(Duration::from_secs(30))
        .tcp_keepalive(Duration::from_secs(30))
        .build()
        .ok()
}

fn build_v6_client() -> Option<reqwest::Client> {
    reqwest::Client::builder()
        .local_address(IpAddr::V6(Ipv6Addr::UNSPECIFIED))
        .connect_timeout(Duration::from_secs(8))
        .pool_idle_timeout(Duration::from_secs(30))
        .tcp_keepalive(Duration::from_secs(30))
        .build()
        .ok()
}

fn build_yt_v4_client() -> Option<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
        .local_address(IpAddr::V4(Ipv4Addr::UNSPECIFIED))
        .connect_timeout(Duration::from_secs(6))
        .pool_idle_timeout(Duration::from_secs(12))
        .pool_max_idle_per_host(2)
        .tcp_keepalive(Duration::from_secs(20))
        .build()
        .ok()
}

fn build_any_client() -> Option<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
        .connect_timeout(Duration::from_secs(8))
        .pool_idle_timeout(Duration::from_secs(30))
        .tcp_keepalive(Duration::from_secs(30))
        .build()
        .ok()
}

fn v4_slot() -> &'static std::sync::RwLock<Option<reqwest::Client>> {
    static V4: std::sync::OnceLock<std::sync::RwLock<Option<reqwest::Client>>> =
        std::sync::OnceLock::new();
    V4.get_or_init(|| std::sync::RwLock::new(build_v4_client()))
}

fn v6_slot() -> &'static std::sync::RwLock<Option<reqwest::Client>> {
    static V6: std::sync::OnceLock<std::sync::RwLock<Option<reqwest::Client>>> =
        std::sync::OnceLock::new();
    V6.get_or_init(|| std::sync::RwLock::new(build_v6_client()))
}

fn yt_v4_slot() -> &'static std::sync::RwLock<Option<reqwest::Client>> {
    static YT_V4: std::sync::OnceLock<std::sync::RwLock<Option<reqwest::Client>>> =
        std::sync::OnceLock::new();
    YT_V4.get_or_init(|| std::sync::RwLock::new(build_yt_v4_client()))
}

fn shared_v4_client() -> Option<reqwest::Client> {
    v4_slot().read().ok().and_then(|g| g.clone())
}

fn shared_v6_client() -> Option<reqwest::Client> {
    v6_slot().read().ok().and_then(|g| g.clone())
}

/// Drops all pooled HTTP sockets from shared IPv4/IPv6/InnerTube clients and clears the IPv4
/// failure cooldown so subsequent requests open fresh connections on the active network interface.
pub fn reset_http_clients() {
    clear_ipv4_cooldown();
    if let Ok(mut g) = v4_slot().write() {
        *g = build_v4_client();
    }
    if let Ok(mut g) = v6_slot().write() {
        *g = build_v6_client();
    }
    if let Ok(mut g) = yt_v4_slot().write() {
        *g = build_yt_v4_client();
    }
}

struct HttpPoolInner {
    any: reqwest::Client,
    v4: reqwest::Client,
    v6: reqwest::Client,
}

#[derive(Clone)]
struct HttpPool {
    inner: Arc<std::sync::RwLock<HttpPoolInner>>,
}

impl HttpPool {
    fn new(base: reqwest::Client) -> Self {
        let v4 = shared_v4_client().unwrap_or_else(|| base.clone());
        let v6 = shared_v6_client().unwrap_or_else(|| base.clone());
        Self {
            inner: Arc::new(std::sync::RwLock::new(HttpPoolInner { any: base, v4, v6 })),
        }
    }

    fn client_for(&self, url: &str) -> reqwest::Client {
        let g = self.inner.read().expect("http pool lock poisoned");
        match ip_family_of_url(url) {
            Some(IpFamily::V4) => g.v4.clone(),
            Some(IpFamily::V6) => g.v6.clone(),
            None => g.any.clone(),
        }
    }

    fn reset(&self) {
        reset_http_clients();
        let fresh_any = build_any_client();
        if let Ok(mut g) = self.inner.write() {
            if let Some(any) = fresh_any {
                g.any = any;
            }
            g.v4 = shared_v4_client().unwrap_or_else(|| g.any.clone());
            g.v6 = shared_v6_client().unwrap_or_else(|| g.any.clone());
        }
    }
}

/// Returns a `reqwest::Client` bound to the same IP family (`IPv4` or `IPv6`) encoded in a
/// `googlevideo.com` URL (`?ip=...` or `/ip/.../`), avoiding HTTP 403 on dual-stack ISPs.
pub fn client_for_url(fallback: &reqwest::Client, url: &str) -> reqwest::Client {
    match ip_family_of_url(url) {
        Some(IpFamily::V4) => shared_v4_client().unwrap_or_else(|| fallback.clone()),
        Some(IpFamily::V6) => shared_v6_client().unwrap_or_else(|| fallback.clone()),
        None => fallback.clone(),
    }
}

static IPV4_COOLDOWN_UNTIL: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);
const IPV4_COOLDOWN: Duration = Duration::from_secs(60);

pub fn ipv4_disabled() -> bool {
    let Ok(mut g) = IPV4_COOLDOWN_UNTIL.lock() else {
        return false;
    };
    if let Some(until) = *g {
        if Instant::now() < until {
            return true;
        }
        *g = None;
    }
    false
}

pub fn mark_ipv4_connect_failed() {
    if let Ok(mut g) = IPV4_COOLDOWN_UNTIL.lock() {
        *g = Some(Instant::now() + IPV4_COOLDOWN);
    }
}

pub fn clear_ipv4_cooldown() {
    if let Ok(mut g) = IPV4_COOLDOWN_UNTIL.lock() {
        *g = None;
    }
}

/// Returns an IPv4-bound `reqwest::Client` for YouTube InnerTube player requests so dual-stack
/// ISPs whose IPv6 `/64` ranges are bot-flagged / 403-rejected by YouTube resolve cleanly over
/// IPv4 (automatically falling back to `fallback` on IPv6-only networks).
pub fn youtube_player_client(fallback: &reqwest::Client) -> reqwest::Client {
    if ipv4_disabled() {
        return fallback.clone();
    }
    yt_v4_slot()
        .read()
        .ok()
        .and_then(|g| g.clone())
        .unwrap_or_else(|| fallback.clone())
}

struct BandwidthMeter {
    origin: Instant,
    ewma_bps: AtomicU64,
    last_sample_ms: AtomicU64,
}

impl BandwidthMeter {
    fn new() -> Self {
        Self {
            origin: Instant::now(),
            ewma_bps: AtomicU64::new(0),
            last_sample_ms: AtomicU64::new(0),
        }
    }

    fn record(&self, bytes: usize, elapsed: Duration) {
        if bytes < 16 * 1024 {
            return;
        }
        let us = elapsed.as_micros().max(500) as u128;
        let sample_bps = ((bytes as u128) * 8 * 1_000_000 / us) as u64;
        let now_ms = self.origin.elapsed().as_millis().max(1) as u64;
        let prev_ms = self.last_sample_ms.swap(now_ms, Ordering::AcqRel);
        let prev = self.ewma_bps.load(Ordering::Acquire);
        let next = if prev == 0 || now_ms.saturating_sub(prev_ms) > 10_000 {
            sample_bps
        } else {
            ((prev as u128 * 7 + sample_bps as u128 * 3) / 10) as u64
        };
        self.ewma_bps.store(next, Ordering::Release);
    }

    fn estimate(&self) -> Option<(u64, Duration)> {
        let bps = self.ewma_bps.load(Ordering::Acquire);
        let last = self.last_sample_ms.load(Ordering::Acquire);
        if bps == 0 || last == 0 {
            return None;
        }
        let now_ms = self.origin.elapsed().as_millis() as u64;
        Some((bps, Duration::from_millis(now_ms.saturating_sub(last))))
    }
}

#[derive(Clone)]
pub struct StreamProxy {
    port: u16,
    http: HttpPool,
    state: Arc<Mutex<ProxyState>>,
    handle: tokio::runtime::Handle,
    bandwidth: Arc<BandwidthMeter>,
}

const MAX_HLS_MASTERS: usize = 16;
const MAX_HLS_PRELOAD_SHORTS: usize = 3;
const MAX_HLS_PRELOAD_BYTES: usize = 10 * 1024 * 1024;
const MAX_HLS_SEG_BYTES: usize = 3 * 1024 * 1024;

#[derive(Clone)]
struct HlsEntry {
    url: String,
    is_live: bool,
    max_height: u32,
}

#[derive(Clone)]
struct PreloadedVariant {
    rewritten_playlist: Arc<str>,
}

#[derive(Clone)]
struct PreloadedBlob {
    bytes: Arc<[u8]>,
    mime: String,
}

struct PreloadedShort {
    master_url: String,
    variant_ids: Vec<u64>,
    blob_ids: Vec<u64>,
    total_bytes: usize,
}

/// A finite, uniform sequence. Never advance a completed broadcast with wall time.
#[derive(Clone)]
pub struct ReplaySegments {
    pub prefix: String,
    pub suffix: String,
    pub count: u64,
    pub seconds: f64,
    pub ua: String,
    pub mp4_audio: Option<bool>,
}

impl ReplaySegments {
    pub fn url(&self, index: u64) -> String {
        format!("{}{index}{}", self.prefix, self.suffix)
    }

    fn manifest_name(&self) -> &'static str {
        if self.mp4_audio.is_some() { "index.mpd" } else { "index.m3u8" }
    }

    fn playlist(&self) -> String {
        // libavformat's HLS demuxer can retain stale fMP4 offsets across seeks.
        // DASH opens each independently decodable fragment at the requested time.
        if let Some(audio) = self.mp4_audio {
            let kind = if audio { "audio" } else { "video" };
            let last = self.count - 1;
            let duration = self.count as f64 * self.seconds;
            let millis = (self.seconds * 1000.0).round() as u64;
            return format!(r#"<?xml version="1.0" encoding="UTF-8"?>
<MPD xmlns="urn:mpeg:dash:schema:mpd:2011" profiles="urn:mpeg:dash:profile:isoff-live:2011" type="static" mediaPresentationDuration="PT{duration}S" minBufferTime="PT2S">
<Period id="0" start="PT0S"><AdaptationSet contentType="{kind}" mimeType="{kind}/mp4" segmentAlignment="true">
<Representation id="1" bandwidth="100000"><SegmentTemplate timescale="1000" startNumber="0" endNumber="{last}" media="$Number$.mp4">
<SegmentTimeline><S t="0" d="{millis}" r="{last}"/></SegmentTimeline></SegmentTemplate></Representation>
</AdaptationSet></Period></MPD>"#);
        }
        use std::fmt::Write;
        let mut out = format!(
            "#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-PLAYLIST-TYPE:VOD\n#EXT-X-TARGETDURATION:{}\n",
            self.seconds.ceil()
        );
        for i in 0..self.count {
            let _ = writeln!(out, "#EXTINF:{:.6},\n{i}.ts", self.seconds);
        }
        out.push_str("#EXT-X-ENDLIST\n");
        out
    }
}

impl StreamProxy {
    pub fn register_replay(&self, track: ReplaySegments) -> Option<String> {
        if !(1..=86400).contains(&track.count) || !(0.5..=30.0).contains(&track.seconds) {
            return None;
        }
        let mut st = self.state.lock().ok()?;
        let id = st.alloc_id();
        if st.replays.len() >= 32 {
            st.replays.pop_front();
        }
        let name = track.manifest_name();
        st.replays.push_back((id, Arc::new(track)));
        Some(format!(
            "http://127.0.0.1:{}/replay/{id}/{name}",
            self.port
        ))
    }
}

struct ProxyState {
    replays: VecDeque<(u64, Arc<ReplaySegments>)>,
    next_id: u64,
    sessions: HashMap<u64, Arc<StreamSession>>,
    hls_entries: HashMap<u64, HlsEntry>,
    hls_master_cache: VecDeque<(String, Arc<str>)>,
    /// Upstream variant playlist URL -> local variant ID (for preloaded Shorts)
    hls_variant_by_url: HashMap<String, u64>,
    hls_variants: HashMap<u64, PreloadedVariant>,
    hls_blobs: HashMap<u64, PreloadedBlob>,
    hls_preloaded_shorts: VecDeque<PreloadedShort>,
    live_dvr_sessions: HashMap<u64, Arc<crate::live_dvr::LiveDvrSession>>,
}

impl ProxyState {
    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn cache_master(&mut self, url: &str, text: Arc<str>) {
        if self.hls_master_cache.iter().any(|(u, _)| u == url) {
            return;
        }
        while self.hls_master_cache.len() >= MAX_HLS_MASTERS {
            self.hls_master_cache.pop_front();
        }
        self.hls_master_cache.push_back((url.to_owned(), text));
    }

    fn get_cached_master(&self, url: &str) -> Option<Arc<str>> {
        self.hls_master_cache
            .iter()
            .find(|(u, _)| u == url)
            .map(|(_, t)| t.clone())
    }

    fn evict_preloaded_shorts_to_budget(&mut self, incoming_bytes: usize) {
        let mut total: usize = self
            .hls_preloaded_shorts
            .iter()
            .map(|s| s.total_bytes)
            .sum();
        while self.hls_preloaded_shorts.len() >= MAX_HLS_PRELOAD_SHORTS
            || total + incoming_bytes > MAX_HLS_PRELOAD_BYTES
        {
            let Some(old) = self.hls_preloaded_shorts.pop_front() else {
                break;
            };
            total = total.saturating_sub(old.total_bytes);
            for vid in &old.variant_ids {
                self.hls_variants.remove(vid);
            }
            self.hls_variant_by_url
                .retain(|_, v| !old.variant_ids.contains(v));
            for bid in &old.blob_ids {
                self.hls_blobs.remove(bid);
            }
        }
    }
}

struct StreamSession {
    url: String,
    user_agent: String,
    created_at: Instant,
    size: u64,
    num_blocks: usize,
    prefetch_ahead: usize,
    blocks: Mutex<HashMap<usize, Arc<[u8]>>>,
    in_flight: Mutex<HashMap<usize, bool>>,
    cursors: Mutex<HashMap<u64, usize>>,
    latest_conn: AtomicU64,
    next_conn_id: AtomicU64,
    last_cursor: AtomicUsize,
    head_limit: AtomicUsize,
    active_readers: AtomicUsize,
    ever_read: AtomicBool,
    cancelled: AtomicBool,
    failed: AtomicBool,
    forbidden: AtomicBool,
    prefer_range_header: AtomicBool,
    notify: Notify,
}

impl StreamSession {
    fn new(url: String, user_agent: String, size: u64, head_limit: usize) -> Self {
        let prefer_range_header = user_agent == TV_MEDIA_UA;
        let num_blocks = block_count(size);
        let prefetch_ahead = if size <= SMALL_STREAM_BYTES {
            PREFETCH_AHEAD_SMALL
        } else {
            PREFETCH_AHEAD
        };
        Self {
            url,
            user_agent,
            created_at: Instant::now(),
            size,
            num_blocks,
            prefetch_ahead,
            blocks: Mutex::new(HashMap::new()),
            in_flight: Mutex::new(HashMap::new()),
            cursors: Mutex::new(HashMap::new()),
            latest_conn: AtomicU64::new(0),
            next_conn_id: AtomicU64::new(0),
            last_cursor: AtomicUsize::new(0),
            head_limit: AtomicUsize::new(head_limit),
            active_readers: AtomicUsize::new(0),
            ever_read: AtomicBool::new(false),
            cancelled: AtomicBool::new(false),
            failed: AtomicBool::new(false),
            forbidden: AtomicBool::new(false),
            prefer_range_header: AtomicBool::new(prefer_range_header),
            notify: Notify::new(),
        }
    }

    fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
        self.blocks.lock().unwrap().clear();
        self.notify.notify_waiters();
    }

    fn cached_bytes(&self) -> usize {
        self.blocks
            .lock()
            .unwrap()
            .values()
            .map(|b| b.len())
            .sum()
    }

    fn clear_blocks(&self) {
        self.blocks.lock().unwrap().clear();
    }

    fn register_cursor(&self, idx: usize) -> u64 {
        let conn_id = self.next_conn_id.fetch_add(1, Ordering::Relaxed) + 1;
        let clamped = idx.min(self.num_blocks.saturating_sub(1));
        self.cursors.lock().unwrap().insert(conn_id, clamped);
        self.latest_conn.store(conn_id, Ordering::Release);
        self.last_cursor.store(clamped, Ordering::Release);
        conn_id
    }

    fn update_cursor(&self, conn_id: u64, idx: usize) {
        let clamped = idx.min(self.num_blocks.saturating_sub(1));
        self.cursors.lock().unwrap().insert(conn_id, clamped);
        if self.latest_conn.load(Ordering::Acquire) == conn_id {
            self.last_cursor.store(clamped, Ordering::Release);
        }
    }

    fn remove_cursor(&self, conn_id: u64) {
        let mut cursors = self.cursors.lock().unwrap();
        cursors.remove(&conn_id);
        if self.latest_conn.load(Ordering::Acquire) == conn_id {
            let next_latest = cursors.keys().copied().max().unwrap_or(0);
            self.latest_conn.store(next_latest, Ordering::Release);
            if let Some(&c) = cursors.get(&next_latest) {
                self.last_cursor.store(c, Ordering::Release);
            }
        }
    }

    fn primary_cursor_locked(&self, cursors: &HashMap<u64, usize>) -> usize {
        let latest = self.latest_conn.load(Ordering::Acquire);
        let raw = cursors
            .get(&latest)
            .copied()
            .or_else(|| cursors.iter().max_by_key(|&(&id, _)| id).map(|(_, &c)| c))
            .unwrap_or_else(|| self.last_cursor.load(Ordering::Acquire));
        raw.min(self.num_blocks.saturating_sub(1))
    }

    fn claim_next(&self) -> Option<(usize, u64, u64)> {
        if self.cancelled.load(Ordering::Acquire) || self.failed.load(Ordering::Acquire) {
            return None;
        }
        // Once a stream was actively read and all readers disconnected (e.g. player stopped or
        // switched away), stop prefetching new blocks until a reader reconnects.
        if self.ever_read.load(Ordering::Acquire)
            && self.active_readers.load(Ordering::Acquire) == 0
        {
            return None;
        }
        let cap = self.head_limit.load(Ordering::Acquire);
        let (primary, other_needs) = {
            let cursors = self.cursors.lock().unwrap();
            let primary = self.primary_cursor_locked(&cursors);
            let mut others: Vec<usize> = cursors.values().copied().collect();
            others.sort_unstable();
            others.dedup();
            (primary, others)
        };

        let blocks = self.blocks.lock().unwrap();
        let mut flight = self.in_flight.lock().unwrap();

        // First ensure the primary (newest) reader's immediate block is claimed, then any
        // concurrent reader's immediate block (so simultaneous reads never starve), then prefetch ahead.
        let primary_end = (primary + self.prefetch_ahead).min(cap).min(self.num_blocks);
        if primary < primary_end
            && !blocks.contains_key(&primary)
            && !flight.get(&primary).copied().unwrap_or(false)
        {
            flight.insert(primary, true);
            let (a, b) = block_range(primary, self.size);
            return Some((primary, a, b));
        }

        for base in other_needs {
            let end = (base + 2).min(cap).min(self.num_blocks);
            for idx in base..end {
                if !blocks.contains_key(&idx) && !flight.get(&idx).copied().unwrap_or(false) {
                    flight.insert(idx, true);
                    let (a, b) = block_range(idx, self.size);
                    return Some((idx, a, b));
                }
            }
        }

        for idx in primary..primary_end {
            if !blocks.contains_key(&idx) && !flight.get(&idx).copied().unwrap_or(false) {
                flight.insert(idx, true);
                let (a, b) = block_range(idx, self.size);
                return Some((idx, a, b));
            }
        }
        None
    }

    fn finish_block(&self, idx: usize, data: Arc<[u8]>) {
        {
            let min_keep = {
                let cursors = self.cursors.lock().unwrap();
                let primary = self.primary_cursor_locked(&cursors);
                let floor = primary.saturating_sub(MAX_ACTIVE_RETAIN_SPAN);
                let active_min = cursors
                    .values()
                    .copied()
                    .min()
                    .map(|m| m.saturating_sub(2).max(floor))
                    .unwrap_or_else(|| primary.saturating_sub(KEEP_BEHIND));
                primary.saturating_sub(KEEP_BEHIND).min(active_min)
            };
            let mut blocks = self.blocks.lock().unwrap();
            let mut flight = self.in_flight.lock().unwrap();
            flight.remove(&idx);
            blocks.insert(idx, data);
            // Evict old blocks far behind the active reader cursor(s) to bound RAM
            blocks.retain(|&k, _| k >= min_keep);
        }
        self.notify.notify_waiters();
    }

    fn release_flight(&self, idx: usize) {
        let mut flight = self.in_flight.lock().unwrap();
        flight.remove(&idx);
    }
}

pub fn block_range(idx: usize, total_size: u64) -> (u64, u64) {
    let start = if idx == 0 {
        0
    } else {
        FIRST_BLOCK + (idx as u64 - 1) * BLOCK_SIZE
    };
    let next_start = if idx == 0 {
        FIRST_BLOCK
    } else {
        FIRST_BLOCK + idx as u64 * BLOCK_SIZE
    };
    let end = next_start.min(total_size).saturating_sub(1);
    (start, end)
}

pub fn block_of(pos: u64) -> usize {
    if pos < FIRST_BLOCK {
        0
    } else {
        1 + ((pos - FIRST_BLOCK) / BLOCK_SIZE) as usize
    }
}

pub fn block_count(total_size: u64) -> usize {
    if total_size == 0 {
        0
    } else {
        block_of(total_size - 1) + 1
    }
}

impl StreamProxy {
    pub async fn start(http: reqwest::Client) -> anyhow::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let port = listener.local_addr()?.port();
        let state = Arc::new(Mutex::new(ProxyState {
            next_id: 1,
            sessions: HashMap::new(),
            hls_entries: HashMap::new(),
            hls_master_cache: VecDeque::new(),
            hls_variant_by_url: HashMap::new(),
            hls_variants: HashMap::new(),
            hls_blobs: HashMap::new(),
            hls_preloaded_shorts: VecDeque::new(),
            live_dvr_sessions: HashMap::new(),
            replays: VecDeque::new(),
        }));
        let http_pool = HttpPool::new(http);
        let proxy = Self {
            port,
            http: http_pool.clone(),
            state: state.clone(),
            handle: tokio::runtime::Handle::current(),
            bandwidth: Arc::new(BandwidthMeter::new()),
        };

        let http_for_conn = http_pool;
        tokio::spawn(async move {
            loop {
                let Ok((socket, _)) = listener.accept().await else {
                    continue;
                };
                let state = state.clone();
                let http = http_for_conn.clone();
                tokio::spawn(async move {
                    let _ = handle_conn(socket, state, http, port).await;
                });
            }
        });

        Ok(proxy)
    }

    /// Registers a googlevideo progressive/adaptive URL for parallel `&range=` prefetching.
    /// Returns the original URL unchanged if `size == 0` or if it's an HLS playlist.
    pub fn register(&self, url: &str, size: u64) -> String {
        self.register_with_ua(url, size, VISIONOS_UA)
    }

    pub fn register_with_ua(&self, url: &str, size: u64, user_agent: &str) -> String {
        // Prefetch only the first few blocks (~1.5 MiB) until mpv actually opens the stream,
        // preventing wasted RAM when a registered URL is superseded or unused.
        self.register_inner(url, size, user_agent, INITIAL_OPEN_HEAD_LIMIT)
    }

    /// Registers a stream for background head-only prefetch (first 2 blocks = ~576 KB)
    /// until a player actually opens the local proxy URL.
    #[cfg(test)]
    pub fn register_prefetch_with_ua(&self, url: &str, size: u64, user_agent: &str) -> String {
        self.register_prefetch_blocks_with_ua(url, size, user_agent, 2)
    }

    /// Registers a stream for background prefetch of up to `blocks` blocks (~512 KB/block)
    /// until a player actually opens the local proxy URL.
    pub fn register_prefetch_blocks_with_ua(
        &self,
        url: &str,
        size: u64,
        user_agent: &str,
        blocks: usize,
    ) -> String {
        self.register_inner(url, size, user_agent, blocks.max(1))
    }

    fn register_inner(
        &self,
        url: &str,
        size: u64,
        user_agent: &str,
        head_limit: usize,
    ) -> String {
        if size == 0 || url.contains(".m3u8") || url.contains("/manifest/hls") || url.contains("range=") {
            return url.to_owned();
        }
        let ua = if user_agent.trim().is_empty() {
            WEB_UA.to_owned()
        } else {
            user_agent.to_owned()
        };
        let session = Arc::new(StreamSession::new(url.to_owned(), ua, size, head_limit));
        let id = {
            let mut st = self.state.lock().unwrap();
            let id = st.next_id;
            st.next_id += 1;
            // Retain active/paused watch tabs + active short + prefetched upcoming shorts.
            // Always evict unopened speculative prefetch sessions (`!ever_read`) first so
            // hover/Shorts prefetches never kill an open idle watch tab's audio/video session.
            while st.sessions.len() >= MAX_SESSIONS {
                let evict_id = st
                    .sessions
                    .iter()
                    .filter(|(_, s)| {
                        s.active_readers.load(Ordering::Acquire) == 0
                            && !s.ever_read.load(Ordering::Acquire)
                            && s.head_limit.load(Ordering::Acquire) < usize::MAX
                    })
                    .map(|(&k, _)| k)
                    .min()
                    .or_else(|| {
                        st.sessions
                            .iter()
                            .filter(|(_, s)| {
                                s.active_readers.load(Ordering::Acquire) == 0
                                    && !s.ever_read.load(Ordering::Acquire)
                            })
                            .map(|(&k, _)| k)
                            .min()
                    })
                    .or_else(|| {
                        st.sessions
                            .iter()
                            .filter(|(_, s)| {
                                s.active_readers.load(Ordering::Acquire) == 0
                                    && s.head_limit.load(Ordering::Acquire) < usize::MAX
                            })
                            .map(|(&k, _)| k)
                            .min()
                    })
                    .or_else(|| {
                        st.sessions
                            .iter()
                            .filter(|(_, s)| s.active_readers.load(Ordering::Acquire) == 0)
                            .map(|(&k, _)| k)
                            .min()
                    })
                    .or_else(|| st.sessions.keys().min().copied());
                if let Some(victim) = evict_id {
                    if let Some(old) = st.sessions.remove(&victim) {
                        old.cancel();
                    }
                } else {
                    break;
                }
            }
            // Also enforce a hard global RAM ceiling across all proxy sessions without killing
            // live/freshly-registered session IDs (which would cause instant 404s when mpv opens
            // a newly registered video+audio pair while another tab holds cached blocks).
            let mut total_bytes: usize = st
                .sessions
                .values()
                .map(|s| s.cached_bytes())
                .sum();
            if total_bytes > MAX_TOTAL_CACHE_BYTES {
                let mut idle_ids: Vec<(u64, bool)> = st
                    .sessions
                    .iter()
                    .filter(|(_, s)| {
                        s.active_readers.load(Ordering::Acquire) == 0 && s.cached_bytes() > 0
                    })
                    .map(|(&k, s)| (k, s.created_at.elapsed() >= Duration::from_secs(5)))
                    .collect();
                // Trim older idle sessions first, keeping freshly created sessions intact.
                idle_ids.sort_by_key(|&(k, old)| (!old, k));
                for (vid, is_old) in idle_ids {
                    if total_bytes <= MAX_TOTAL_CACHE_BYTES / 2 {
                        break;
                    }
                    if !is_old {
                        break;
                    }
                    if let Some(s) = st.sessions.get(&vid) {
                        let freed = s.cached_bytes();
                        // Pause further speculative prefetch until a reader actually opens this URL,
                        // while keeping the session alive so mpv never gets HTTP 404.
                        if !s.ever_read.load(Ordering::Acquire) {
                            s.head_limit.store(0, Ordering::Release);
                        }
                        s.clear_blocks();
                        total_bytes = total_bytes.saturating_sub(freed);
                    }
                }
            }
            st.sessions.insert(id, session.clone());
            id
        };

        let workers = if head_limit <= 2 {
            2
        } else if size <= SMALL_STREAM_BYTES {
            2
        } else {
            WORKERS
        };
        for _ in 0..workers {
            let http = self.http.clone();
            let sess = session.clone();
            let bw = self.bandwidth.clone();
            self.handle.spawn(async move {
                worker_loop(http, sess, bw).await;
            });
        }

        format!("http://127.0.0.1:{}/s/{id}", self.port)
    }

    pub fn estimated_bps(&self) -> Option<(u64, Duration)> {
        self.bandwidth.estimate()
    }

    /// Evicts idle TCP/TLS sockets across all proxy HTTP pools and shared IPv4/IPv6 clients so
    /// requests after a network switch connect immediately on the new interface.
    pub fn reset_connection_pools(&self) {
        self.http.reset();
    }

    fn session_id_from_url(&self, url: &str) -> Option<u64> {
        let rest = url.strip_prefix("http://127.0.0.1:")?;
        let (port_str, after_port) = rest.split_once("/s/")?;
        if port_str.parse::<u16>().ok()? != self.port {
            return None;
        }
        after_port.split('?').next()?.parse::<u64>().ok()
    }

    fn live_dvr_id_from_url(&self, url: &str) -> Option<u64> {
        let rest = url.strip_prefix("http://127.0.0.1:")?;
        let (port_str, after_port) = rest
            .split_once("/lcat/")
            .or_else(|| rest.split_once("/ls/"))
            .or_else(|| rest.split_once("/ld/"))?;
        if port_str.parse::<u16>().ok()? != self.port {
            return None;
        }
        let seg = after_port.split(&['/', '?', '.'][..]).next()?;
        seg.parse::<u64>().ok()
    }

    pub fn has_url(&self, url: &str) -> bool {
        if let Some(id) = self.session_id_from_url(url) {
            return self.state.lock().unwrap().sessions.contains_key(&id);
        }
        if let Some(id) = self.live_dvr_id_from_url(url) {
            return self.state.lock().unwrap().live_dvr_sessions.contains_key(&id);
        }
        true
    }

    pub fn cancel_url(&self, url: &str) {
        if let Some(id) = self.session_id_from_url(url) {
            if let Some(old) = self.state.lock().unwrap().sessions.remove(&id) {
                old.cancel();
            }
        }
    }

    /// Registers a live DVR session returning both the dynamic DASH MPD URL (for Android ExoPlayer)
    /// and continuous fragmented-MP4 `/lcat/` URLs (for Desktop libmpv).
    pub fn register_live_dvr(
        &self,
        info: crate::live_dvr::LiveDvrInfo,
        head: crate::live_dvr::LiveDvrHead,
        max_height: u32,
        preferred_audio_id: Option<&str>,
    ) -> Option<crate::live_dvr::LiveDvrUrls> {
        let window = crate::live_dvr::compute_dvr_window(
            &head,
            info.target_duration_sec,
            info.max_dvr_secs,
        )?;
        let selected_video_track_id = info.pick_video_track(max_height).map(|f| f.track_id.clone());
        let selected_audio_track_id = info
            .pick_audio_track(preferred_audio_id)
            .map(|f| f.track_id.clone());
        let id = {
            let mut st = self.state.lock().unwrap();
            if st.live_dvr_sessions.len() > 16 {
                let min_keep = st.next_id.saturating_sub(12);
                let stale: Vec<u64> = st
                    .live_dvr_sessions
                    .iter()
                    // The map owns one reference. Each open /lcat/ response keeps
                    // another for the whole stream, including paused readers.
                    .filter(|(id, session)| **id < min_keep && Arc::strong_count(session) == 1)
                    .map(|(&id, _)| id)
                    .collect();
                for k in stale {
                    if let Some(s) = st.live_dvr_sessions.remove(&k) {
                        s.cancel();
                    }
                }
            }
            let id = st.alloc_id();
            st.live_dvr_sessions.insert(
                id,
                Arc::new(crate::live_dvr::LiveDvrSession::new(id, info, head)),
            );
            id
        };
        let seg_secs = window.seg_dur_secs().round() as u64;
        let edge_margin = if seg_secs <= 1 { 4 } else { 2 };
        let initial_start_sq = window.head_sq.saturating_sub(edge_margin).max(window.start_sq);
        let mpd_url = format!("http://127.0.0.1:{}/ld/{id}.mpd", self.port);
        let selected_video_lcat_url = selected_video_track_id
            .as_deref()
            .map(|tid| self.live_dvr_lcat_url(id, tid, initial_start_sq));
        let selected_audio_lcat_url = selected_audio_track_id
            .as_deref()
            .map(|tid| self.live_dvr_lcat_url(id, tid, initial_start_sq));
        Some(crate::live_dvr::LiveDvrUrls {
            session_id: id,
            mpd_url,
            window,
            selected_video_track_id,
            selected_audio_track_id,
            selected_video_lcat_url,
            selected_audio_lcat_url,
            initial_start_sq,
        })
    }

    pub fn live_dvr_lcat_url(&self, session_id: u64, track_id: &str, start_sq: u64) -> String {
        format!(
            "http://127.0.0.1:{}/lcat/{session_id}/{track_id}?start_sq={start_sq}",
            self.port
        )
    }

    pub fn live_dvr_window(&self, session_id: u64) -> Option<crate::live_dvr::LiveDvrWindow> {
        let sess = self
            .state
            .lock()
            .ok()?
            .live_dvr_sessions
            .get(&session_id)
            .cloned()?;
        Some(sess.current_window())
    }

    pub fn is_live_dvr_forbidden(&self, session_id: u64) -> bool {
        let Ok(st) = self.state.try_lock() else {
            return false;
        };
        st.live_dvr_sessions
            .get(&session_id)
            .is_some_and(|s| s.forbidden.load(Ordering::Acquire))
    }

    pub fn cancel_live_dvr(&self, session_id: u64) {
        if let Some(old) = self.state.lock().unwrap().live_dvr_sessions.remove(&session_id) {
            old.cancel();
        }
    }

    pub fn update_live_dvr_info(&self, session_id: u64, info: crate::live_dvr::LiveDvrInfo) {
        if let Some(sess) = self
            .state
            .lock()
            .unwrap()
            .live_dvr_sessions
            .get(&session_id)
            .cloned()
        {
            sess.update_info(info);
        }
    }

    /// Cancels idle proxy sessions (`active_readers == 0`) that are NOT referenced by any URL in
    /// `keep_urls`, so closing a tab or leaving Shorts never kills buffered/paused streams belonging
    /// to other open tabs.
    pub fn cancel_idle_sessions_except(&self, keep_urls: &[&str]) {
        let keep_ids: std::collections::HashSet<u64> = keep_urls
            .iter()
            .filter_map(|u| self.session_id_from_url(u))
            .collect();
        let mut st = self.state.lock().unwrap();
        let idle_ids: Vec<u64> = st
            .sessions
            .iter()
            .filter(|(id, s)| {
                !keep_ids.contains(*id) && s.active_readers.load(Ordering::Acquire) == 0
            })
            .map(|(&k, _)| k)
            .collect();
        for id in idle_ids {
            if let Some(old) = st.sessions.remove(&id) {
                old.cancel();
            }
        }
    }

    /// Purges preloaded Shorts HLS segments/variants and cached master playlists
    /// without disrupting active live-stream `hls_entries`.
    pub fn clear_hls_preload(&self) {
        let mut st = self.state.lock().unwrap();
        st.hls_preloaded_shorts.clear();
        st.hls_variants.clear();
        st.hls_variant_by_url.clear();
        st.hls_blobs.clear();
        st.hls_master_cache.clear();
    }

    pub fn is_session_forbidden(&self, url: &str) -> bool {
        if let Some(id) = self.session_id_from_url(url) {
            let Ok(st) = self.state.try_lock() else {
                return false;
            };
            return st
                .sessions
                .get(&id)
                .is_some_and(|s| s.forbidden.load(Ordering::Acquire));
        }
        if let Some(id) = self.live_dvr_id_from_url(url) {
            return self.is_live_dvr_forbidden(id);
        }
        false
    }

    pub fn is_session_failed(&self, url: &str) -> bool {
        let Some(id) = self.session_id_from_url(url) else {
            return false;
        };
        let Ok(st) = self.state.try_lock() else {
            return false;
        };
        match st.sessions.get(&id) {
            Some(s) => s.failed.load(Ordering::Acquire) || s.cancelled.load(Ordering::Acquire),
            None => true,
        }
    }

    /// Returns `true` if `url` is either not managed by this proxy OR still points to a live,
    /// non-cancelled, non-failed proxy session/HLS entry.
    pub fn is_url_live(&self, url: &str) -> bool {
        let local_prefix = format!("http://127.0.0.1:{}/", self.port);
        if !url.starts_with(&local_prefix) {
            return true;
        }
        if let Some(id) = self.session_id_from_url(url) {
            let st = self.state.lock().unwrap();
            return st.sessions.get(&id).is_some_and(|s| {
                !s.cancelled.load(Ordering::Acquire)
                    && !s.failed.load(Ordering::Acquire)
                    && !s.forbidden.load(Ordering::Acquire)
            });
        }
        if let Some(rest) = url.strip_prefix(&format!("{local_prefix}h/")) {
            if let Some(id) = rest.strip_suffix(".m3u8").and_then(|s| s.parse::<u64>().ok()) {
                return self.state.lock().unwrap().hls_entries.contains_key(&id);
            }
        }
        true
    }

    pub fn session_user_agent(&self, url: &str) -> Option<String> {
        let id = self.session_id_from_url(url)?;
        self.state
            .lock()
            .unwrap()
            .sessions
            .get(&id)
            .map(|s| s.user_agent.clone())
    }

    /// Registers an HLS master playlist URL so mpv receives a trimmed single-variant manifest
    /// (1 video variant <= `max_height` + 1 matching audio rendition), avoiding FFmpeg opening
    /// 30+ unused playlists on startup.
    pub fn register_hls(&self, url: &str, max_height: u32, is_live: bool) -> String {
        if !url.starts_with("http://") && !url.starts_with("https://") {
            return url.to_owned();
        }
        if url.starts_with(&format!("http://127.0.0.1:{}/", self.port)) {
            return url.to_owned();
        }
        let id = {
            let mut st = self.state.lock().unwrap();
            if st.hls_entries.len() > 128 {
                let min_keep = st.next_id.saturating_sub(64);
                st.hls_entries.retain(|k, _| *k >= min_keep);
            }
            let id = st.alloc_id();
            st.hls_entries.insert(
                id,
                HlsEntry {
                    url: url.to_owned(),
                    is_live,
                    max_height,
                },
            );
            id
        };
        format!("http://127.0.0.1:{}/h/{id}.m3u8?max={max_height}", self.port)
    }

    /// Seeds the VOD HLS master playlist cache so an upcoming `/h/{id}.m3u8` request
    /// avoids re-fetching a manifest already parsed during watch enrichment.
    pub fn cache_hls_master(&self, url: &str, text: String) {
        if !url.starts_with("http://") && !url.starts_with("https://") {
            return;
        }
        if !text.trim_start().starts_with("#EXTM3U") {
            return;
        }
        self.state.lock().unwrap().cache_master(url, Arc::from(text));
    }

    /// Registers a live HLS media playlist URL (such as standalone audio-only live HLS)
    /// so each fetch returns only the trailing live segments right at the live edge.
    pub fn register_hls_live_tail(&self, url: &str) -> String {
        if !url.starts_with("http://") && !url.starts_with("https://") {
            return url.to_owned();
        }
        if url.starts_with(&format!("http://127.0.0.1:{}/", self.port)) {
            return url.to_owned();
        }
        let id = {
            let mut st = self.state.lock().unwrap();
            if st.hls_entries.len() > 128 {
                let min_keep = st.next_id.saturating_sub(64);
                st.hls_entries.retain(|k, _| *k >= min_keep);
            }
            let id = st.alloc_id();
            st.hls_entries.insert(
                id,
                HlsEntry {
                    url: url.to_owned(),
                    is_live: true,
                    max_height: 0,
                },
            );
            id
        };
        format!("http://127.0.0.1:{}/hlive/{id}.m3u8", self.port)
    }

    /// Preloads an upcoming VOD Short's HLS master playlist, selected video/audio variant playlists,
    /// init map (`#EXT-X-MAP`), and opening segment into a bounded RAM cache so switching Shorts starts
    /// with zero network wait.
    pub fn prefetch_hls_short(&self, master_url: &str, max_height: u32) {
        if !master_url.starts_with("https://") {
            return;
        }
        {
            let st = self.state.lock().unwrap();
            if st
                .hls_preloaded_shorts
                .iter()
                .any(|s| s.master_url == master_url)
            {
                return;
            }
        }
        let http = self.http.clone();
        let state = self.state.clone();
        let port = self.port;
        let master_url = master_url.to_owned();
        self.handle.spawn(async move {
            let _ = preload_hls_opening(&http, &state, port, &master_url, max_height).await;
        });
    }
}

async fn fetch_hls_text(http: &HttpPool, url: &str) -> Option<String> {
    for ua in [
        VISIONOS_UA,
        crate::innertube::WEB_SAFARI_UA,
        crate::innertube::TV_UA,
        crate::innertube::WEB_UA,
    ] {
        let Ok(resp) = http
            .client_for(url)
            .get(url)
            .header("User-Agent", ua)
            .timeout(Duration::from_secs(8))
            .send()
            .await
        else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        if let Ok(text) = resp.text().await {
            if text.trim_start().starts_with("#EXTM3U") {
                return Some(text);
            }
        }
    }
    None
}

async fn fetch_hls_blob(http: &HttpPool, url: &str) -> Option<PreloadedBlob> {
    let resp = http
        .client_for(url)
        .get(url)
        .header("User-Agent", VISIONOS_UA)
        .timeout(Duration::from_secs(8))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    if resp.content_length().is_some_and(|l| l > MAX_HLS_SEG_BYTES as u64) {
        return None;
    }
    let mime = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/octet-stream")
        .to_owned();
    let bytes = resp.bytes().await.ok()?;
    if bytes.is_empty() || bytes.len() > MAX_HLS_SEG_BYTES {
        return None;
    }
    Some(PreloadedBlob {
        bytes: Arc::from(&bytes[..]),
        mime,
    })
}

async fn preload_hls_opening(
    http: &HttpPool,
    state: &Arc<Mutex<ProxyState>>,
    port: u16,
    master_url: &str,
    max_height: u32,
) -> Option<()> {
    let master_text = {
        let cached = state.lock().unwrap().get_cached_master(master_url);
        match cached {
            Some(t) => t,
            None => {
                let raw = fetch_hls_text(http, master_url).await?;
                let arc: Arc<str> = Arc::from(raw);
                state.lock().unwrap().cache_master(master_url, arc.clone());
                arc
            }
        }
    };

    let selected = select_hls_master(&master_text, max_height)?;
    let variant_urls = extract_selected_rendition_urls(master_url, &selected);
    if variant_urls.is_empty() {
        return None;
    }

    let mut variant_entries: Vec<(String, String)> = Vec::new();
    let mut blobs_to_store: Vec<(u64, PreloadedBlob)> = Vec::new();
    let mut total_bytes = 0usize;

    for vurl in variant_urls {
        let vtext = fetch_hls_text(http, &vurl).await?;
        let mut rewritten = String::with_capacity(vtext.len() + 128);
        let mut cached_first_seg = false;
        let mut added_blob_for_variant = false;

        for line in vtext.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("#EXT-X-MAP:") {
                if let Some(uri) = hls_attr(trimmed, "URI") {
                    let abs = resolve_hls_url(&vurl, &uri);
                    if let Some(blob) = fetch_hls_blob(http, &abs).await {
                        let bid = state.lock().unwrap().alloc_id();
                        total_bytes += blob.bytes.len();
                        blobs_to_store.push((bid, blob));
                        let local = format!("http://127.0.0.1:{port}/hb/{bid}");
                        let replaced = trimmed.replacen(&uri, &local, 1);
                        rewritten.push_str(&replaced);
                        rewritten.push('\n');
                        added_blob_for_variant = true;
                        continue;
                    }
                }
            } else if !cached_first_seg && !trimmed.is_empty() && !trimmed.starts_with('#') {
                let abs = resolve_hls_url(&vurl, trimmed);
                if let Some(blob) = fetch_hls_blob(http, &abs).await {
                    let bid = state.lock().unwrap().alloc_id();
                    total_bytes += blob.bytes.len();
                    blobs_to_store.push((bid, blob));
                    rewritten.push_str(&format!("http://127.0.0.1:{port}/hb/{bid}\n"));
                    cached_first_seg = true;
                    added_blob_for_variant = true;
                    continue;
                }
                cached_first_seg = true;
            }
            if !trimmed.is_empty() && !trimmed.starts_with('#') {
                rewritten.push_str(&resolve_hls_url(&vurl, trimmed));
            } else {
                rewritten.push_str(trimmed);
            }
            rewritten.push('\n');
        }
        if added_blob_for_variant {
            variant_entries.push((vurl, rewritten));
        }
    }

    if variant_entries.is_empty() || total_bytes > MAX_HLS_PRELOAD_BYTES {
        return None;
    }

    let mut st = state.lock().unwrap();
    if st
        .hls_preloaded_shorts
        .iter()
        .any(|s| s.master_url == master_url)
    {
        return Some(());
    }
    st.evict_preloaded_shorts_to_budget(total_bytes);
    let mut variant_ids = Vec::new();
    for (vurl, rewritten) in variant_entries {
        let vid = st.alloc_id();
        st.hls_variants.insert(
            vid,
            PreloadedVariant {
                rewritten_playlist: Arc::from(rewritten),
            },
        );
        st.hls_variant_by_url.insert(vurl, vid);
        variant_ids.push(vid);
    }
    let mut blob_ids = Vec::new();
    for (bid, blob) in blobs_to_store {
        st.hls_blobs.insert(bid, blob);
        blob_ids.push(bid);
    }
    st.hls_preloaded_shorts.push_back(PreloadedShort {
        master_url: master_url.to_owned(),
        variant_ids,
        blob_ids,
        total_bytes,
    });
    Some(())
}

pub fn hls_attr(line: &str, key: &str) -> Option<String> {
    let mut search = line;
    loop {
        let i = search.find(&format!("{key}="))?;
        let before = search[..i].chars().last();
        let rest = &search[i + key.len() + 1..];
        if matches!(before, Some(':') | Some(',')) {
            return Some(match rest.strip_prefix('"') {
                Some(q) => q.split('"').next()?.to_owned(),
                None => rest.split(',').next()?.to_owned(),
            });
        }
        search = rest;
    }
}

pub fn resolve_hls_url(base: &str, uri: &str) -> String {
    if uri.starts_with("http://") || uri.starts_with("https://") {
        return uri.to_owned();
    }
    url::Url::parse(base)
        .and_then(|b| b.join(uri))
        .map(|u| u.to_string())
        .unwrap_or_else(|_| uri.to_owned())
}

fn extract_selected_rendition_urls(master_url: &str, selected_master: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in selected_master.lines().map(str::trim) {
        if line.starts_with("#EXT-X-MEDIA:") {
            if let Some(uri) = hls_attr(line, "URI") {
                out.push(resolve_hls_url(master_url, &uri));
            }
        } else if !line.is_empty() && !line.starts_with('#') {
            out.push(resolve_hls_url(master_url, line));
        }
    }
    out
}

/// Trims a sliding-window live HLS media playlist down to its trailing `keep_segments`
/// segments so audio-only live playback opens directly at the live edge rather than
/// starting 60-120s behind.
pub fn trim_live_hls_playlist(text: &str, base_url: &str, keep_segments: usize) -> Option<String> {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if !lines.first().is_some_and(|l| l.starts_with("#EXTM3U")) {
        return None;
    }
    if lines
        .iter()
        .any(|l| l.starts_with("#EXT-X-ENDLIST") || l.starts_with("#EXT-X-STREAM-INF"))
    {
        return None;
    }

    struct Seg<'a> {
        discontinuity: bool,
        map: Option<&'a str>,
        key: Option<&'a str>,
        tags: Vec<&'a str>,
        uri: &'a str,
    }

    let mut headers: Vec<&str> = Vec::new();
    let mut media_seq: u64 = 0;
    let mut disc_seq: u64 = 0;
    let mut segments: Vec<Seg<'_>> = Vec::new();
    let mut cur_tags: Vec<&str> = Vec::new();
    let mut cur_disc = false;
    let mut active_map: Option<&str> = None;
    let mut active_key: Option<&str> = None;
    let mut seg_map: Option<&str> = None;
    let mut seg_key: Option<&str> = None;
    let mut seen_first_seg = false;

    for &l in &lines {
        if let Some(rest) = l.strip_prefix("#EXT-X-MEDIA-SEQUENCE:") {
            if let Ok(n) = rest.trim().parse::<u64>() {
                media_seq = n;
            }
            continue;
        }
        if let Some(rest) = l.strip_prefix("#EXT-X-DISCONTINUITY-SEQUENCE:") {
            if let Ok(n) = rest.trim().parse::<u64>() {
                disc_seq = n;
            }
            continue;
        }
        if l.starts_with("#EXT-X-MAP:") {
            active_map = Some(l);
            seg_map = Some(l);
            continue;
        }
        if l.starts_with("#EXT-X-KEY:") {
            active_key = Some(l);
            seg_key = Some(l);
            continue;
        }
        if l == "#EXT-X-DISCONTINUITY" {
            seen_first_seg = true;
            cur_disc = true;
            continue;
        }
        if l.starts_with("#EXTINF:")
            || l.starts_with("#EXT-X-PROGRAM-DATE-TIME:")
            || l.starts_with("#EXT-X-BYTERANGE:")
        {
            seen_first_seg = true;
            cur_tags.push(l);
            continue;
        }
        if !l.starts_with('#') {
            seen_first_seg = true;
            segments.push(Seg {
                discontinuity: cur_disc,
                map: seg_map.take(),
                key: seg_key.take(),
                tags: std::mem::take(&mut cur_tags),
                uri: l,
            });
            cur_disc = false;
            continue;
        }
        if !seen_first_seg {
            headers.push(l);
        }
    }

    if segments.is_empty() {
        return None;
    }

    let keep = keep_segments.max(1);
    let start_idx = segments.len().saturating_sub(keep);
    let dropped_discs = segments[..start_idx]
        .iter()
        .filter(|s| s.discontinuity)
        .count() as u64;
    let new_media_seq = media_seq + start_idx as u64;
    let new_disc_seq = disc_seq + dropped_discs;

    let rewrite_attr_uri = |tag: &str| -> String {
        if let Some(uri) = hls_attr(tag, "URI") {
            let abs = resolve_hls_url(base_url, &uri);
            tag.replacen(&uri, &abs, 1)
        } else {
            tag.to_owned()
        }
    };

    let mut out = String::with_capacity(text.len() + 128);
    for h in headers {
        out.push_str(h);
        out.push('\n');
    }
    out.push_str(&format!("#EXT-X-MEDIA-SEQUENCE:{new_media_seq}\n"));
    if new_disc_seq > 0 {
        out.push_str(&format!("#EXT-X-DISCONTINUITY-SEQUENCE:{new_disc_seq}\n"));
    }

    if start_idx > 0 && segments[start_idx].map.is_none() {
        if let Some(m) = segments[..start_idx]
            .iter()
            .rev()
            .find_map(|s| s.map)
            .or(active_map)
        {
            out.push_str(&rewrite_attr_uri(m));
            out.push('\n');
        }
    }
    if start_idx > 0 && segments[start_idx].key.is_none() {
        if let Some(k) = segments[..start_idx]
            .iter()
            .rev()
            .find_map(|s| s.key)
            .or(active_key)
        {
            out.push_str(&rewrite_attr_uri(k));
            out.push('\n');
        }
    }

    for seg in &segments[start_idx..] {
        if seg.discontinuity {
            out.push_str("#EXT-X-DISCONTINUITY\n");
        }
        if let Some(m) = seg.map {
            out.push_str(&rewrite_attr_uri(m));
            out.push('\n');
        }
        if let Some(k) = seg.key {
            out.push_str(&rewrite_attr_uri(k));
            out.push('\n');
        }
        for t in &seg.tags {
            out.push_str(t);
            out.push('\n');
        }
        out.push_str(&resolve_hls_url(base_url, seg.uri));
        out.push('\n');
    }
    Some(out)
}

/// Filters a YouTube HLS master playlist down to the single best video variant (`<= max_height`)
/// plus its single default audio rendition, stripping 25+ unused variants and I-frame playlists
/// so `libmpv`/FFmpeg starts immediately instead of probing every rendition.
pub fn select_hls_master(text: &str, max_height: u32) -> Option<String> {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if !lines.first().is_some_and(|l| l.starts_with("#EXTM3U")) {
        return None;
    }

    let mut header = Vec::new();
    let mut medias = Vec::new();
    let mut variants: Vec<(&str, &str)> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let l = lines[i];
        if l.starts_with("#EXT-X-STREAM-INF") {
            if let Some(u) = lines.get(i + 1).filter(|u| !u.starts_with('#')) {
                variants.push((l, u));
                i += 2;
                continue;
            }
        } else if l.starts_with("#EXT-X-MEDIA") {
            medias.push(l);
        } else if l.starts_with("#EXT-X-I-FRAME-STREAM-INF") || !l.starts_with('#') {
            // Skip I-frame trickplay playlists and stray URIs.
        } else {
            header.push(l);
        }
        i += 1;
    }

    if variants.is_empty() {
        return None;
    }

    let parse_dims = |inf: &str| -> (u32, u32) {
        hls_attr(inf, "RESOLUTION")
            .and_then(|r| {
                let (ws, hs) = r.split_once('x')?;
                Some((ws.parse::<u32>().ok()?, hs.parse::<u32>().ok()?))
            })
            .unwrap_or((0, 0))
    };
    let quality_h = |inf: &str| -> u32 {
        let (w, h) = parse_dims(inf);
        if w == 0 || h == 0 {
            return 0;
        }
        // For vertical Shorts (e.g. 1080x1920), the quality class is the shorter edge (1080p).
        w.min(h)
    };
    let parse_bw = |inf: &str| -> u64 {
        hls_attr(inf, "BANDWIDTH")
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0)
    };
    let parse_fps = |inf: &str| -> u32 {
        hls_attr(inf, "FRAME-RATE")
            .and_then(|s| s.parse::<f32>().ok())
            .map(|f| f.round() as u32)
            .unwrap_or(30)
    };
    let preference = crate::codec::PreferredCodec::current();
    let codec_rank = |inf: &str| -> u8 {
        let c = hls_attr(inf, "CODECS").unwrap_or_default().to_ascii_lowercase();
        if preference.matches(&c) {
            4
        } else if c.contains("avc1") {
            3 // Hardware-decoded everywhere on Windows with minimal RAM
        } else if c.contains("vp9") || c.contains("vp09") {
            2
        } else if c.contains("av01") {
            1
        } else {
            0
        }
    };

    let is_dubbed_uri = |uri: &str| -> bool {
        let lc = uri.to_ascii_lowercase();
        lc.contains("acont=dubbed")
            || lc.contains("acont%3ddubbed")
            || lc.contains("dubbed-auto")
    };
    let is_original_uri = |uri: &str| -> bool {
        let lc = uri.to_ascii_lowercase();
        lc.contains("acont=original") || lc.contains("acont%3doriginal")
    };
    let not_muxed_dubbed = |inf: &str, uri: &str| -> u8 {
        if hls_attr(inf, "AUDIO").is_none_or(|a| a.is_empty()) && is_dubbed_uri(uri) {
            0
        } else {
            1
        }
    };

    let cap = if max_height == 0 { u32::MAX } else { max_height };
    let chosen = variants
        .iter()
        .copied()
        .filter(|(inf, _)| {
            let h = quality_h(inf);
            h > 0 && h <= cap
        })
        .max_by_key(|(inf, uri)| {
            (
                not_muxed_dubbed(inf, uri),
                quality_h(inf),
                parse_fps(inf),
                codec_rank(inf),
                parse_bw(inf),
            )
        })
        .or_else(|| {
            variants
                .iter()
                .copied()
                .filter(|(inf, _)| quality_h(inf) > 0)
                .min_by_key(|(inf, uri)| (1 - not_muxed_dubbed(inf, uri), quality_h(inf)))
        })
        .unwrap_or(variants[0]);

    let chosen_audio_group = hls_attr(chosen.0, "AUDIO");
    let chosen_media = chosen_audio_group.as_deref().and_then(|grp| {
        let group_medias: Vec<&str> = medias
            .iter()
            .copied()
            .filter(|m| {
                hls_attr(m, "TYPE").as_deref() == Some("AUDIO")
                    && hls_attr(m, "GROUP-ID").as_deref() == Some(grp)
            })
            .collect();
        let media_tier = |m: &str| -> u8 {
            let name_lc = hls_attr(m, "NAME").unwrap_or_default().to_ascii_lowercase();
            let uri = hls_attr(m, "URI").unwrap_or_default();
            let content_id = hls_attr(m, "YT-EXT-AUDIO-CONTENT-ID").unwrap_or_default();
            let is_dubbed = name_lc.contains("dubbed") || is_dubbed_uri(&uri);
            let is_orig = !is_dubbed
                && (content_id.ends_with(".4")
                    || name_lc.contains("original")
                    || name_lc.contains("asli")
                    || is_original_uri(&uri));
            let is_def = hls_attr(m, "DEFAULT").is_some_and(|v| v.eq_ignore_ascii_case("YES"));
            if is_orig {
                3
            } else if is_def && !is_dubbed {
                2
            } else if !is_dubbed {
                1
            } else {
                0
            }
        };
        [3u8, 2, 1, 0]
            .into_iter()
            .find_map(|tier| group_medias.iter().copied().find(|m| media_tier(m) == tier))
            .or_else(|| group_medias.first().copied())
    });

    let mut out = String::with_capacity(512);
    for h in header {
        out.push_str(h);
        out.push('\n');
    }
    if let Some(m) = chosen_media {
        out.push_str(m);
        out.push('\n');
    }
    out.push_str(chosen.0);
    out.push('\n');
    out.push_str(chosen.1);
    out.push('\n');
    Some(out)
}

/// Filters a YouTube HLS master playlist down to one best video variant per resolution tier
/// (`<= max_height`) sharing the single best original audio rendition, so ExoPlayer can adapt
/// bitrate smoothly without probing 25+ unused variants or selecting AI-dubbed tracks.
pub fn select_hls_master_abr(text: &str, max_height: u32) -> Option<String> {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if !lines.first().is_some_and(|l| l.starts_with("#EXTM3U")) {
        return None;
    }

    let mut header = Vec::new();
    let mut medias = Vec::new();
    let mut variants: Vec<(&str, &str)> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let l = lines[i];
        if l.starts_with("#EXT-X-STREAM-INF") {
            if let Some(u) = lines.get(i + 1).filter(|u| !u.starts_with('#')) {
                variants.push((l, u));
                i += 2;
                continue;
            }
        } else if l.starts_with("#EXT-X-MEDIA") {
            medias.push(l);
        } else if l.starts_with("#EXT-X-I-FRAME-STREAM-INF") || !l.starts_with('#') {
            // Skip I-frame trickplay playlists and stray URIs.
        } else {
            header.push(l);
        }
        i += 1;
    }
    if variants.is_empty() {
        return None;
    }

    let parse_dims = |inf: &str| -> (u32, u32) {
        hls_attr(inf, "RESOLUTION")
            .and_then(|r| {
                let (ws, hs) = r.split_once('x')?;
                Some((ws.parse::<u32>().ok()?, hs.parse::<u32>().ok()?))
            })
            .unwrap_or((0, 0))
    };
    let quality_h = |inf: &str| -> u32 {
        let (w, h) = parse_dims(inf);
        if w == 0 || h == 0 {
            return 0;
        }
        w.min(h)
    };
    let parse_bw = |inf: &str| -> u64 {
        hls_attr(inf, "BANDWIDTH")
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0)
    };
    let parse_fps = |inf: &str| -> u32 {
        hls_attr(inf, "FRAME-RATE")
            .and_then(|s| s.parse::<f32>().ok())
            .map(|f| f.round() as u32)
            .unwrap_or(30)
    };
    let preference = crate::codec::PreferredCodec::current();
    let codec_rank = |inf: &str| -> u8 {
        let c = hls_attr(inf, "CODECS").unwrap_or_default().to_ascii_lowercase();
        if preference.matches(&c) {
            4
        } else if c.contains("avc1") {
            3
        } else if c.contains("vp9") || c.contains("vp09") {
            2
        } else if c.contains("av01") {
            1
        } else {
            0
        }
    };
    let is_dubbed_uri = |uri: &str| -> bool {
        let lc = uri.to_ascii_lowercase();
        lc.contains("acont=dubbed")
            || lc.contains("acont%3ddubbed")
            || lc.contains("dubbed-auto")
    };
    let is_original_uri = |uri: &str| -> bool {
        let lc = uri.to_ascii_lowercase();
        lc.contains("acont=original") || lc.contains("acont%3doriginal")
    };
    let not_muxed_dubbed = |inf: &str, uri: &str| -> u8 {
        if hls_attr(inf, "AUDIO").is_none_or(|a| a.is_empty()) && is_dubbed_uri(uri) {
            0
        } else {
            1
        }
    };

    let cap = if max_height == 0 { u32::MAX } else { max_height };
    let primary = variants
        .iter()
        .copied()
        .filter(|(inf, _)| {
            let h = quality_h(inf);
            h > 0 && h <= cap
        })
        .max_by_key(|(inf, uri)| {
            (
                not_muxed_dubbed(inf, uri),
                quality_h(inf),
                parse_fps(inf),
                codec_rank(inf),
                parse_bw(inf),
            )
        })
        .or_else(|| {
            variants
                .iter()
                .copied()
                .filter(|(inf, _)| quality_h(inf) > 0)
                .min_by_key(|(inf, uri)| (1 - not_muxed_dubbed(inf, uri), quality_h(inf)))
        })
        .unwrap_or(variants[0]);

    let chosen_audio_group = hls_attr(primary.0, "AUDIO");
    let chosen_media = chosen_audio_group.as_deref().and_then(|grp| {
        let group_medias: Vec<&str> = medias
            .iter()
            .copied()
            .filter(|m| {
                hls_attr(m, "TYPE").as_deref() == Some("AUDIO")
                    && hls_attr(m, "GROUP-ID").as_deref() == Some(grp)
            })
            .collect();
        let media_tier = |m: &str| -> u8 {
            let name_lc = hls_attr(m, "NAME").unwrap_or_default().to_ascii_lowercase();
            let uri = hls_attr(m, "URI").unwrap_or_default();
            let content_id = hls_attr(m, "YT-EXT-AUDIO-CONTENT-ID").unwrap_or_default();
            let is_dubbed = name_lc.contains("dubbed") || is_dubbed_uri(&uri);
            let is_orig = !is_dubbed
                && (content_id.ends_with(".4")
                    || name_lc.contains("original")
                    || name_lc.contains("asli")
                    || is_original_uri(&uri));
            let is_def = hls_attr(m, "DEFAULT").is_some_and(|v| v.eq_ignore_ascii_case("YES"));
            if is_orig {
                3
            } else if is_def && !is_dubbed {
                2
            } else if !is_dubbed {
                1
            } else {
                0
            }
        };
        [3u8, 2, 1, 0]
            .into_iter()
            .find_map(|tier| group_medias.iter().copied().find(|m| media_tier(m) == tier))
            .or_else(|| group_medias.first().copied())
    });

    // Collect one best variant per resolution tier sharing the selected audio group.
    let mut by_tier: HashMap<u32, (&str, &str)> = HashMap::new();
    for &(inf, uri) in &variants {
        let h = quality_h(inf);
        if h == 0 || h > cap {
            continue;
        }
        if let Some(ref grp) = chosen_audio_group {
            if hls_attr(inf, "AUDIO").as_deref() != Some(grp.as_str()) {
                continue;
            }
        }
        // Preserve the original Auto ordering. An explicit codec must not
        // promote a lower-FPS track just because it matches the preference.
        let key = |inf: &str, uri: &str| {
            let fps = parse_fps(inf);
            let fps_priority = if preference == crate::codec::PreferredCodec::Auto { 0 } else { fps };
            (not_muxed_dubbed(inf, uri), fps_priority, codec_rank(inf), fps, parse_bw(inf))
        };
        let replace = by_tier.get(&h).is_none_or(|&(einf, euri)| {
            key(inf, uri) > key(einf, euri)
        });
        if replace {
            by_tier.insert(h, (inf, uri));
        }
    }
    if by_tier.is_empty() {
        by_tier.insert(quality_h(primary.0), primary);
    }

    let mut chosen_list: Vec<(u32, (&str, &str))> = by_tier.into_iter().collect();
    chosen_list.sort_by(|a, b| b.0.cmp(&a.0));

    let mut out = String::with_capacity(1024);
    for h in header {
        out.push_str(h);
        out.push('\n');
    }
    if let Some(m) = chosen_media {
        out.push_str(m);
        out.push('\n');
    }
    for (_, (inf, uri)) in chosen_list {
        out.push_str(inf);
        out.push('\n');
        out.push_str(uri);
        out.push('\n');
    }
    Some(out)
}

/// Check that the edge actually returns bytes before handing a track to mpv.
/// The request uses the same transport as the first proxy block.
async fn probe_tv_media_once(http: &reqwest::Client, url: &str) -> reqwest::Result<(u16, bool)> {
    let mut response = client_for_url(http, url)
        .get(url)
        .header("User-Agent", TV_MEDIA_UA)
        .header("Range", "bytes=0-1023")
        .timeout(Duration::from_secs(4))
        .send()
        .await?;
    let status = response.status();
    let ok = status == reqwest::StatusCode::PARTIAL_CONTENT
        && response.chunk().await?.is_some_and(|chunk| !chunk.is_empty());
    Ok((status.as_u16(), ok))
}

/// Fresh TV account URLs can return 403 briefly. Retry the same bounded
/// Range request only, sharing one startup deadline across all selected tracks.
pub async fn probe_tv_media(
    http: &reqwest::Client,
    url: &str,
    deadline: tokio::time::Instant,
) -> (u16, bool, usize) {
    let mut status = 0;
    let mut attempts = 0;
    for delay_ms in [0, 200, 400, 600, 800, 1000, 1000, 1000] {
        if delay_ms > 0 {
            let next = tokio::time::Instant::now() + Duration::from_millis(delay_ms);
            if next >= deadline {
                break;
            }
            tokio::time::sleep_until(next).await;
        }
        if tokio::time::Instant::now() >= deadline {
            break;
        }
        attempts += 1;
        match tokio::time::timeout_at(deadline, probe_tv_media_once(http, url)).await {
            Ok(Ok((403, _))) => status = 403,
            Ok(Ok((code, ok))) => return (code, ok, attempts),
            _ => return (0, false, attempts),
        }
    }
    (status, false, attempts)
}

fn build_chunk_request_url_and_range(
    base_url: &str,
    a: u64,
    b: u64,
    use_range_header: bool,
) -> (String, Option<String>) {
    if use_range_header {
        (base_url.to_owned(), Some(format!("bytes={a}-{b}")))
    } else {
        let sep = if base_url.contains('?') { '&' } else { '?' };
        (format!("{base_url}{sep}range={a}-{b}"), None)
    }
}

async fn worker_loop(
    http: HttpPool,
    sess: Arc<StreamSession>,
    bandwidth: Arc<BandwidthMeter>,
) {
    let mut idle_since: Option<Instant> = None;
    loop {
        if sess.cancelled.load(Ordering::Acquire) || sess.failed.load(Ordering::Acquire) {
            return;
        }
        let notified = sess.notify.notified();
        tokio::pin!(notified);
        notified.as_mut().enable();

        let Some((idx, a, b)) = sess.claim_next() else {
            let no_readers = sess.active_readers.load(Ordering::Acquire) == 0;
            let mut has_blocks = sess.cached_bytes() > 0;
            if no_readers && has_blocks {
                if sess.ever_read.load(Ordering::Acquire) {
                    let since = *idle_since.get_or_insert_with(Instant::now);
                    if since.elapsed() >= Duration::from_secs(IDLE_CLEAR_SECS) {
                        sess.clear_blocks();
                        has_blocks = false;
                        idle_since = None;
                    }
                } else if sess.created_at.elapsed() >= Duration::from_secs(20) {
                    // Never-read speculative prefetch session sat idle: drop cached blocks
                    // and stop further prefetching until a reader actually opens the stream.
                    sess.head_limit.store(0, Ordering::Release);
                    sess.clear_blocks();
                    has_blocks = false;
                    idle_since = None;
                }
            } else {
                idle_since = None;
            }
            if no_readers && has_blocks {
                tokio::select! {
                    () = notified => continue,
                    () = tokio::time::sleep(Duration::from_millis(500)) => continue,
                }
            } else {
                notified.await;
                continue;
            }
        };
        idle_since = None;

        let expected_len = (b - a + 1) as usize;
        let is_last_block = idx + 1 >= sess.num_blocks;
        let mut ok_data = None;
        let mut use_range_header = sess.prefer_range_header.load(Ordering::Acquire);
        let mut try_alt_ua = false;
        let mut saw_403 = false;
        for attempt in 0..4 {
            if sess.cancelled.load(Ordering::Acquire) || sess.failed.load(Ordering::Acquire) {
                sess.release_flight(idx);
                return;
            }
            let (req_url, range_hdr) = build_chunk_request_url_and_range(&sess.url, a, b, use_range_header);
            let ua = if try_alt_ua {
                if sess.user_agent == VISIONOS_UA {
                    WEB_UA
                } else {
                    VISIONOS_UA
                }
            } else {
                sess.user_agent.as_str()
            };
            let chunk_start = Instant::now();
            let mut req = http
                .client_for(&req_url)
                .get(&req_url)
                .header("User-Agent", ua)
                .timeout(Duration::from_secs(9));
            if let Some(ref rv) = range_hdr {
                req = req.header("Range", rv);
            }
            let res = req.send().await;

            match res {
                Ok(resp) if resp.status().is_success() => {
                    if let Ok(bytes) = resp.bytes().await {
                        let complete = if is_last_block {
                            !bytes.is_empty()
                        } else {
                            bytes.len() == expected_len
                        };
                        if complete {
                            if use_range_header {
                                sess.prefer_range_header.store(true, Ordering::Release);
                            }
                            bandwidth.record(bytes.len(), chunk_start.elapsed());
                            saw_403 = false;
                            ok_data = Some(Arc::<[u8]>::from(bytes.as_ref()));
                            break;
                        }
                    }
                }
                Ok(resp) if resp.status().as_u16() == 403 => {
                    log::warn!("proxy chunk {idx} HTTP 403");
                    saw_403 = true;
                    // Some googlevideo edges reject `&range=` query params with HTTP 403 while
                    // accepting standard HTTP `Range: bytes=` headers; try header mode first.
                    if !use_range_header {
                        use_range_header = true;
                        continue;
                    }
                    if !try_alt_ua {
                        try_alt_ua = true;
                        continue;
                    }
                    // Fresh URLs from some YouTube clients briefly return 403 while propagating;
                    // retry within FRESH_URL_WAIT before marking the session permanently forbidden.
                    if sess.created_at.elapsed() < FRESH_URL_WAIT && attempt + 1 < 4 {
                        tokio::time::sleep(Duration::from_millis(700)).await;
                        continue;
                    }
                    break;
                }
                _ => {}
            }
            let backoff_ms = (150 * (attempt + 1)).min(1200);
            tokio::time::sleep(Duration::from_millis(backoff_ms)).await;
        }

        if let Some(data) = ok_data {
            sess.finish_block(idx, data);
        } else {
            if saw_403 {
                sess.forbidden.store(true, Ordering::Release);
            }
            sess.release_flight(idx);
            sess.failed.store(true, Ordering::Release);
            sess.notify.notify_waiters();
            return;
        }
    }
}

async fn handle_conn(
    mut socket: TcpStream,
    state: Arc<Mutex<ProxyState>>,
    http: HttpPool,
    port: u16,
) -> anyhow::Result<()> {
    let _ = socket.set_nodelay(true);
    let (read_half, mut write_half) = socket.split();
    let mut reader = BufReader::new(read_half);

    let mut req_line = String::new();
    if reader.read_line(&mut req_line).await? == 0 {
        return Ok(());
    }
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("");

    let mut range_hdr: Option<String> = None;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).await? == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            if k.trim().eq_ignore_ascii_case("range") {
                range_hdr = Some(v.trim().to_owned());
            }
        }
    }

    if let Some(rest) = path.strip_prefix("/replay/") {
        let Some((id, name)) = rest.split_once('/') else {
            return Ok(());
        };
        let id = id.parse::<u64>().unwrap_or_default();
        let track = state
            .lock()
            .unwrap()
            .replays
            .iter()
            .find(|(key, _)| *key == id)
            .map(|(_, t)| t.clone());
        let Some(track) = track else {
            write_half
                .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n")
                .await?;
            return Ok(());
        };
        let head = method.eq_ignore_ascii_case("HEAD");
        if name == track.manifest_name() {
            let mime = if track.mp4_audio.is_some() { "application/dash+xml" } else { "application/vnd.apple.mpegurl" };
            let body = track.playlist();
            write_half.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes()).await?;
            if !head {
                write_half.write_all(body.as_bytes()).await?;
            }
            return Ok(());
        }
        let Some(index) = name
            .split('.')
            .next()
            .and_then(|v| v.parse::<u64>().ok())
            .filter(|&i| i < track.count)
        else {
            write_half
                .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n")
                .await?;
            return Ok(());
        };
        let url = track.url(index);
        let client = http.client_for(&url);
        let req = if head {
            client.head(&url)
        } else {
            client.get(&url)
        };
        let mut resp = req
            .header("User-Agent", &track.ua)
            .timeout(Duration::from_secs(15))
            .send()
            .await?;
        if !resp.status().is_success() {
            write_half
                .write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\n\r\n")
                .await?;
            return Ok(());
        }
        let mime = match track.mp4_audio {
            None => "video/mp2t",
            Some(true) => "audio/mp4",
            Some(false) => "video/mp4",
        };
        let length = resp
            .content_length()
            .map(|n| format!("Content-Length: {n}\r\n"))
            .unwrap_or_default();
        write_half
            .write_all(
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\n{length}Connection: close\r\n\r\n"
                )
                .as_bytes(),
            )
            .await?;
        if !head {
            while let Some(chunk) = resp.chunk().await? {
                write_half.write_all(&chunk).await?;
            }
        }
        return Ok(());
    }

    if let Some(rest) = path.strip_prefix("/ld/") {
        let id_part = rest.split('?').next().unwrap_or(rest);
        let sid: u64 = id_part
            .strip_suffix(".mpd")
            .unwrap_or(id_part)
            .parse()
            .unwrap_or(0);
        let sess = state.lock().unwrap().live_dvr_sessions.get(&sid).cloned();
        let Some(sess) = sess else {
            let _ = write_half
                .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .await;
            return Ok(());
        };
        if sess.cancelled.load(Ordering::Acquire) || sess.forbidden.load(Ordering::Acquire) {
            let _ = write_half
                .write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .await;
            return Ok(());
        }
        let window = sess.current_window();
        let videos = sess
            .video_formats
            .read()
            .map(|g| g.clone())
            .unwrap_or_default();
        let audios = sess
            .audio_formats
            .read()
            .map(|g| g.clone())
            .unwrap_or_default();
        let xml = crate::live_dvr::build_live_dash_mpd(port, sid, &window, &videos, &audios);
        let hdr = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/dash+xml\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            xml.len()
        );
        let _ = write_half.write_all(hdr.as_bytes()).await;
        if !method.eq_ignore_ascii_case("HEAD") {
            let _ = write_half.write_all(xml.as_bytes()).await;
        }
        return Ok(());
    }

    if let Some(rest) = path.strip_prefix("/ls/") {
        let clean = rest.split('?').next().unwrap_or(rest);
        let mut segs = clean.split('/');
        let sid: u64 = segs.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        let track_id = segs.next().unwrap_or("");
        let sq_opt = segs.next().and_then(|s| s.parse::<u64>().ok());
        let sess = state.lock().unwrap().live_dvr_sessions.get(&sid).cloned();
        let (Some(sess), Some(sq)) = (sess, sq_opt) else {
            let _ = write_half
                .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .await;
            return Ok(());
        };
        let Some((base_url, ua)) = sess.track_url_and_ua(track_id) else {
            let _ = write_half
                .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .await;
            return Ok(());
        };
        let seg_url = format!(
            "{base_url}{}sq={sq}",
            if base_url.contains('?') { '&' } else { '?' }
        );
        let client = http.client_for(&seg_url);
        let mut req = if method.eq_ignore_ascii_case("HEAD") {
            client.head(&seg_url)
        } else {
            client.get(&seg_url)
        }
        .timeout(Duration::from_secs(12));
        if !ua.is_empty() {
            req = req.header("User-Agent", &ua);
        }
        let Ok(resp) = req.send().await else {
            let _ = write_half
                .write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .await;
            return Ok(());
        };
        let status = resp.status();
        if let Some(head) = crate::live_dvr::parse_live_head_headers(resp.headers()) {
            sess.update_observed_head(Some(head.head_sq), Some(head.head_time_ms));
        }
        if status.is_success() {
            sess.consec_forbidden.store(0, Ordering::Release);
        } else {
            let code = status.as_u16();
            let obs_sq = sess.observed_head_sq.load(Ordering::Acquire);
            log::warn!(
                "Live DVR /ls/ sid={sid} track={track_id} sq={sq} -> HTTP {code} (obs_head={obs_sq})"
            );
            if code == 401 || code == 403 {
                let n = sess.consec_forbidden.fetch_add(1, Ordering::AcqRel) + 1;
                if n >= 3 {
                    sess.forbidden.store(true, Ordering::Release);
                }
            }
            let reason = status.canonical_reason().unwrap_or("Error");
            let hdr = format!(
                "HTTP/1.1 {code} {reason}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
            let _ = write_half.write_all(hdr.as_bytes()).await;
            return Ok(());
        }
        let content_type = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("video/mp4")
            .to_owned();
        if method.eq_ignore_ascii_case("HEAD") {
            let len = resp.content_length().unwrap_or(0);
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n"
            );
            let _ = write_half.write_all(hdr.as_bytes()).await;
            return Ok(());
        }
        let Ok(bytes) = resp.bytes().await else {
            let _ = write_half
                .write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .await;
            return Ok(());
        };
        let hdr = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
            bytes.len()
        );
        let _ = write_half.write_all(hdr.as_bytes()).await;
        let _ = write_half.write_all(&bytes).await;
        return Ok(());
    }

    if let Some(rest) = path.strip_prefix("/lcat/") {
        let (clean, query_part) = rest.split_once('?').unwrap_or((rest, ""));
        let mut segs = clean.split('/');
        let sid: u64 = segs.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        let track_id = segs.next().unwrap_or("");
        let sess = state.lock().unwrap().live_dvr_sessions.get(&sid).cloned();
        let Some(sess) = sess else {
            let _ = write_half
                .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .await;
            return Ok(());
        };
        let Some((base_url, ua)) = sess.track_url_and_ua(track_id) else {
            let _ = write_half
                .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .await;
            return Ok(());
        };
        let start_sq = query_part
            .split('&')
            .find_map(|kv| kv.strip_prefix("start_sq="))
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or_else(|| sess.current_window().head_sq.saturating_sub(2));
        if method.eq_ignore_ascii_case("HEAD") {
            let _ = write_half
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: video/mp4\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n")
                .await;
            return Ok(());
        }
        let mut sent_headers = false;
        let mut cur_sq = start_sq;
        let mut first_seg = true;
        let mut consec_404 = 0u32;
        let mut stepped_back = 0u32;
        let mut consec_err = 0u32;

        // A single lookahead per track hides request latency when the player
        // falls behind. Dropping the connection also aborts the pending task.
        let mut ahead = tokio::task::JoinSet::new();
        let mut ahead_key: Option<(u64, String, String)> = None;
        let mut last_slow_log = None::<Instant>;
        let fetch = |req: reqwest::RequestBuilder| async move {
            let response = req.send().await?;
            let status = response.status();
            let head = crate::live_dvr::parse_live_head_headers(response.headers());
            let body = if status.is_success() {
                Some(response.bytes().await?)
            } else {
                None
            };
            Ok::<_, reqwest::Error>((status, head, body))
        };

        loop {
            if sess.cancelled.load(Ordering::Acquire) {
                break;
            }
            let (cur_base, cur_ua) = sess
                .track_url_and_ua(track_id)
                .unwrap_or_else(|| (base_url.clone(), ua.clone()));
            let request = |sq| {
                let sep = if cur_base.contains('?') { '&' } else { '?' };
                let url = format!("{cur_base}{sep}sq={sq}");
                let req = http.client_for(&url).get(url).timeout(Duration::from_secs(12));
                if cur_ua.is_empty() { req } else { req.header("User-Agent", &cur_ua) }
            };
            let started = Instant::now();
            let mut current = tokio::task::JoinSet::new();
            if let Some((sq, base, agent)) = &ahead_key {
                if *sq == cur_sq && base == &cur_base && agent == &cur_ua {
                    current = std::mem::take(&mut ahead);
                } else {
                    // Retry, step back or URL refresh. Never deliver stale bytes.
                    ahead = tokio::task::JoinSet::new();
                }
                ahead_key = None;
            }
            let head_sq = sess.observed_head_sq.load(Ordering::Acquire);
            if !first_seg && consec_err == 0 && consec_404 == 0
                && sess.consec_forbidden.load(Ordering::Acquire) == 0
                && head_sq.saturating_sub(cur_sq) >= 3
            {
                let next = cur_sq + 1;
                ahead.spawn(fetch(request(next)));
                ahead_key = Some((next, cur_base.clone(), cur_ua.clone()));
            }
            let result = match current.join_next().await {
                Some(Ok(result)) => result,
                _ => fetch(request(cur_sq)).await,
            };
            if sess.cancelled.load(Ordering::Acquire) {
                break;
            }
            let (status, head, body) = match result {
                Ok(data) => data,
                Err(err) => {
                    log::warn!("Live DVR fetch failed sid={sid} track={track_id} sq={cur_sq} timeout={} wait_ms={}", err.is_timeout(), started.elapsed().as_millis());
                    consec_err += 1;
                    if consec_err >= 5 {
                        if !sent_headers {
                            let _ = write_half
                                .write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                                .await;
                        }
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(500)).await;
                    continue;
                }
            };
            if let Some(head) = head {
                sess.update_observed_head(Some(head.head_sq), Some(head.head_time_ms));
            }
            let code = status.as_u16();
            if code == 401 || code == 403 {
                let n = sess.consec_forbidden.fetch_add(1, Ordering::AcqRel) + 1;
                let obs_sq = sess.observed_head_sq.load(Ordering::Acquire);
                log::warn!(
                    "Live DVR /lcat/ sid={sid} track={track_id} sq={cur_sq} -> HTTP {code} (strike={n}/3 obs_head={obs_sq})"
                );
                if n >= 3 {
                    sess.forbidden.store(true, Ordering::Release);
                    if !sent_headers {
                        let _ = write_half
                            .write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                            .await;
                    }
                    break;
                }
                tokio::time::sleep(Duration::from_millis(350)).await;
                continue;
            }
            if code == 404 || code == 400 || code == 500 || code == 503 {
                let obs_sq = sess.observed_head_sq.load(Ordering::Acquire);
                log::warn!(
                    "Live DVR /lcat/ sid={sid} track={track_id} sq={cur_sq} -> HTTP {code} (obs_head={obs_sq} first={first_seg})"
                );
                if first_seg && stepped_back < 2 && cur_sq > 0 {
                    cur_sq -= 1;
                    stepped_back += 1;
                    continue;
                }
                consec_404 += 1;
                if consec_404 >= 20 {
                    if !sent_headers {
                        let _ = write_half
                            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                            .await;
                    }
                    break;
                }
                let wait_ms = (sess.target_duration_sec as u64 * 450).clamp(400, 1500);
                tokio::time::sleep(Duration::from_millis(wait_ms)).await;
                continue;
            }
            if !status.is_success() {
                consec_err += 1;
                if consec_err >= 4 {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(500)).await;
                continue;
            }
            let Some(bytes) = body else { break };
            let waited = started.elapsed();
            if waited > Duration::from_micros(sess.fixed_seg_dur_us)
                && last_slow_log.is_none_or(|at| at.elapsed() >= Duration::from_secs(10))
            {
                log::info!("Live DVR slow segment sid={sid} track={track_id} sq={cur_sq} head={head_sq} wait_ms={} bytes={}", waited.as_millis(), bytes.len());
                last_slow_log = Some(Instant::now());
            }
            consec_404 = 0;
            consec_err = 0;
            sess.consec_forbidden.store(0, Ordering::Release);

            let owned_stripped;
            let payload: &[u8] = if first_seg {
                bytes.as_ref()
            } else {
                owned_stripped = crate::live_dvr::strip_fmp4_init_boxes(bytes.as_ref());
                if owned_stripped.is_empty() {
                    cur_sq = cur_sq.saturating_add(1);
                    continue;
                }
                &owned_stripped
            };

            if !sent_headers {
                let hdr = "HTTP/1.1 200 OK\r\nContent-Type: video/mp4\r\nTransfer-Encoding: chunked\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n";
                if write_half.write_all(hdr.as_bytes()).await.is_err() {
                    break;
                }
                sent_headers = true;
            }
            let chunk_hdr = format!("{:x}\r\n", payload.len());
            if write_half.write_all(chunk_hdr.as_bytes()).await.is_err()
                || write_half.write_all(payload).await.is_err()
                || write_half.write_all(b"\r\n").await.is_err()
            {
                break;
            }
            first_seg = false;
            cur_sq = cur_sq.saturating_add(1);
        }
        if sent_headers {
            let _ = write_half.write_all(b"0\r\n\r\n").await;
        }
        return Ok(());
    }

    if let Some(rest) = path.strip_prefix("/hb/") {
        let bid: u64 = rest
            .split('?')
            .next()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let blob = state.lock().unwrap().hls_blobs.get(&bid).cloned();
        if let Some(blob) = blob {
            let len = blob.bytes.len();
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n",
                blob.mime
            );
            let _ = write_half.write_all(hdr.as_bytes()).await;
            if !method.eq_ignore_ascii_case("HEAD") {
                let _ = write_half.write_all(&blob.bytes).await;
            }
        } else {
            let _ = write_half
                .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .await;
        }
        return Ok(());
    }

    if let Some(rest) = path.strip_prefix("/hv/") {
        let vid: u64 = rest
            .split('?')
            .next()
            .and_then(|s| s.strip_suffix(".m3u8").or(Some(s)))
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let variant = state.lock().unwrap().hls_variants.get(&vid).cloned();
        if let Some(variant) = variant {
            let body = variant.rewritten_playlist.as_bytes();
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/vnd.apple.mpegurl\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = write_half.write_all(hdr.as_bytes()).await;
            if !method.eq_ignore_ascii_case("HEAD") {
                let _ = write_half.write_all(body).await;
            }
        } else {
            let _ = write_half
                .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .await;
        }
        return Ok(());
    }

    if let Some(rest) = path.strip_prefix("/hlive/") {
        let id_part = rest.split('?').next().unwrap_or(rest);
        let hid: u64 = id_part
            .strip_suffix(".m3u8")
            .unwrap_or(id_part)
            .parse()
            .unwrap_or(0);
        let entry = state.lock().unwrap().hls_entries.get(&hid).cloned();
        let Some(entry) = entry else {
            let _ = write_half
                .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .await;
            return Ok(());
        };
        let Some(raw) = fetch_hls_text(&http, &entry.url).await else {
            let _ = write_half
                .write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .await;
            return Ok(());
        };
        let final_body = trim_live_hls_playlist(&raw, &entry.url, 4)
            .or_else(|| select_hls_master(&raw, 144))
            .unwrap_or(raw);
        let hdr = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/vnd.apple.mpegurl\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            final_body.len()
        );
        let _ = write_half.write_all(hdr.as_bytes()).await;
        if !method.eq_ignore_ascii_case("HEAD") {
            let _ = write_half.write_all(final_body.as_bytes()).await;
        }
        return Ok(());
    }

    if let Some(rest) = path.strip_prefix("/h/") {
        let (id_part, query_part) = rest.split_once('?').unwrap_or((rest, ""));
        let hid: u64 = id_part
            .strip_suffix(".m3u8")
            .unwrap_or(id_part)
            .parse()
            .unwrap_or(0);
        let entry = state.lock().unwrap().hls_entries.get(&hid).cloned();
        let Some(entry) = entry else {
            let _ = write_half
                .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .await;
            return Ok(());
        };
        let query_max = query_part
            .split('&')
            .find_map(|kv| kv.strip_prefix("max="))
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(entry.max_height);
        let use_abr = query_part
            .split('&')
            .any(|kv| kv == "abr=1" || kv == "abr=true");

        let master_text = if !entry.is_live {
            let cached = state.lock().unwrap().get_cached_master(&entry.url);
            match cached {
                Some(t) => Some(t),
                None => fetch_hls_text(&http, &entry.url).await.map(|raw| {
                    let arc: Arc<str> = Arc::from(raw);
                    state.lock().unwrap().cache_master(&entry.url, arc.clone());
                    arc
                }),
            }
        } else {
            fetch_hls_text(&http, &entry.url).await.map(Arc::from)
        };

        let Some(master_text) = master_text else {
            let _ = write_half
                .write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .await;
            return Ok(());
        };

        let filtered = if use_abr {
            select_hls_master_abr(&master_text, query_max)
        } else {
            select_hls_master(&master_text, query_max)
        }
        .unwrap_or_else(|| master_text.to_string());
        // Rewrite any variant playlist URI that was preloaded into RAM so mpv gets instant 0ms start.
        let final_body = {
            let st = state.lock().unwrap();
            let mut out = String::with_capacity(filtered.len() + 64);
            for line in filtered.lines() {
                let trimmed = line.trim();
                if trimmed.starts_with("#EXT-X-MEDIA:") {
                    if let Some(uri) = hls_attr(trimmed, "URI") {
                        let abs = resolve_hls_url(&entry.url, &uri);
                        let target = st
                            .hls_variant_by_url
                            .get(&abs)
                            .map(|vid| format!("http://127.0.0.1:{port}/hv/{vid}.m3u8"))
                            .unwrap_or(abs);
                        out.push_str(&trimmed.replacen(&uri, &target, 1));
                        out.push('\n');
                        continue;
                    }
                } else if !trimmed.is_empty() && !trimmed.starts_with('#') {
                    let abs = resolve_hls_url(&entry.url, trimmed);
                    if let Some(vid) = st.hls_variant_by_url.get(&abs) {
                        out.push_str(&format!("http://127.0.0.1:{port}/hv/{vid}.m3u8\n"));
                    } else {
                        out.push_str(&abs);
                        out.push('\n');
                    }
                    continue;
                }
                out.push_str(trimmed);
                out.push('\n');
            }
            out
        };

        let hdr = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/vnd.apple.mpegurl\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            final_body.len()
        );
        let _ = write_half.write_all(hdr.as_bytes()).await;
        if !method.eq_ignore_ascii_case("HEAD") {
            let _ = write_half.write_all(final_body.as_bytes()).await;
        }
        return Ok(());
    }

    let id: u64 = path
        .strip_prefix("/s/")
        .and_then(|s| s.split('?').next())
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);

    let sess = { state.lock().unwrap().sessions.get(&id).cloned() };
    let Some(sess) = sess else {
        write_half
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .await?;
        return Ok(());
    };

    let total = sess.size;
    let (start, end, is_partial) = match range_hdr.as_deref().and_then(|h| parse_range(h, total)) {
        Some((s, e)) => (s, e, true),
        None => (0, total.saturating_sub(1), false),
    };

    if start >= total || end < start {
        let resp = format!(
            "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{total}\r\nConnection: close\r\n\r\n"
        );
        write_half.write_all(resp.as_bytes()).await?;
        return Ok(());
    }

    struct ReaderGuard(Arc<StreamSession>);
    impl Drop for ReaderGuard {
        fn drop(&mut self) {
            self.0.active_readers.fetch_sub(1, Ordering::Relaxed);
        }
    }
    sess.active_readers.fetch_add(1, Ordering::Relaxed);
    let _guard = ReaderGuard(sess.clone());

    if method.eq_ignore_ascii_case("HEAD") {
        let len = end - start + 1;
        let headers = if is_partial {
            format!(
                "HTTP/1.1 206 Partial Content\r\nContent-Type: application/octet-stream\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {start}-{end}/{total}\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n"
            )
        } else {
            format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nAccept-Ranges: bytes\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n"
            )
        };
        write_half.write_all(headers.as_bytes()).await?;
        return Ok(());
    }

    if sess.head_limit.swap(usize::MAX, Ordering::AcqRel) != usize::MAX {
        sess.notify.notify_waiters();
    }
    sess.ever_read.store(true, Ordering::Release);
    struct CursorGuard {
        sess: Arc<StreamSession>,
        conn_id: u64,
    }
    impl Drop for CursorGuard {
        fn drop(&mut self) {
            self.sess.remove_cursor(self.conn_id);
        }
    }
    let conn_id = sess.register_cursor(block_of(start));
    let _cursor_guard = CursorGuard {
        sess: sess.clone(),
        conn_id,
    };

    let mut headers_sent = false;
    let mut pos = start;
    let mut eof_buf = [0u8; 16];
    while pos <= end {
        if sess.cancelled.load(Ordering::Acquire) {
            break;
        }
        let idx = block_of(pos);
        sess.update_cursor(conn_id, idx);
        sess.notify.notify_waiters();

        let (b_start, _) = block_range(idx, total);
        let chunk = loop {
            if sess.cancelled.load(Ordering::Acquire) || sess.failed.load(Ordering::Acquire) {
                if !headers_sent {
                    let resp = if sess.forbidden.load(Ordering::Acquire) {
                        "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    } else {
                        "HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    };
                    let _ = write_half.write_all(resp.as_bytes()).await;
                }
                return Ok(());
            }
            let notified = sess.notify.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();

            if let Some(data) = sess.blocks.lock().unwrap().get(&idx).cloned() {
                break data;
            }
            // Wake immediately if the player closed the TCP socket (e.g. during a seek),
            // otherwise wait for the next fetched block notification.
            tokio::select! {
                () = notified => {}
                res = reader.read(&mut eof_buf) => {
                    match res {
                        Ok(0) | Err(_) => return Ok(()),
                        Ok(_) => {}
                    }
                }
            }
        };

        if !headers_sent {
            let len = end - start + 1;
            let headers = if is_partial {
                format!(
                    "HTTP/1.1 206 Partial Content\r\nContent-Type: application/octet-stream\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {start}-{end}/{total}\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n"
                )
            } else {
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nAccept-Ranges: bytes\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n"
                )
            };
            if write_half.write_all(headers.as_bytes()).await.is_err() {
                break;
            }
            headers_sent = true;
        }

        let offset = (pos - b_start) as usize;
        if offset >= chunk.len() {
            break;
        }
        let avail = chunk.len() - offset;
        let to_send = avail.min((end - pos + 1) as usize);
        if write_half.write_all(&chunk[offset..offset + to_send]).await.is_err() {
            break;
        }
        pos += to_send as u64;
    }

    Ok(())
}

fn parse_range(hdr: &str, total: u64) -> Option<(u64, u64)> {
    let spec = hdr.strip_prefix("bytes=")?;
    let (a, b) = spec.split_once('-')?;
    if a.is_empty() {
        let suffix: u64 = b.parse().ok()?;
        let start = total.saturating_sub(suffix);
        return Some((start, total.saturating_sub(1)));
    }
    let start: u64 = a.parse().ok()?;
    let end = if b.is_empty() {
        total.saturating_sub(1)
    } else {
        b.parse::<u64>().ok()?.min(total.saturating_sub(1))
    };
    Some((start, end))
}

static _UNUSED_KEEPALIVE: AtomicU64 = AtomicU64::new(0);

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn fixed_replay_serves_the_entire_sequence_without_sliding() {
        let http = reqwest::Client::new();
        let proxy = StreamProxy::start(http.clone()).await.unwrap();
        let track = ReplaySegments {
            prefix: "https://example.test/sq/".into(), suffix: "/seg.ts".into(),
            seconds: 2.0, count: 4369, ua: String::new(), mp4_audio: None,
        };
        let mut audio = track.clone();
        audio.mp4_audio = Some(true);
        let mpd = proxy.register_replay(audio).unwrap();
        assert!(mpd.ends_with(".mpd"));
        let xml = http.get(mpd).send().await.unwrap().text().await.unwrap();
        assert!(xml.contains("PT8738S"));
        assert!(xml.contains("audio/mp4"));
        assert!(xml.contains(r#"d="2000" r="4368""#));
        let url = proxy.register_replay(track).unwrap();
        let text = http.get(&url).send().await.unwrap().text().await.unwrap();
        assert_eq!(text.matches("#EXTINF:").count(), 4369);
        assert!(text.contains("\n0.ts\n"));
        assert!(text.contains("\n3750.ts\n"));
        assert!(text.ends_with("4368.ts\n#EXT-X-ENDLIST\n"));
        let outside = url.replace("index.m3u8", "4369.ts");
        assert_eq!(http.get(outside).send().await.unwrap().status(), 404);
    }

    #[test]
    fn computes_block_ranges_and_offsets() {
        assert_eq!(block_range(0, 2_000_000), (0, FIRST_BLOCK - 1));
        assert_eq!(
            block_range(1, 2_000_000),
            (FIRST_BLOCK, FIRST_BLOCK + BLOCK_SIZE - 1)
        );
        assert_eq!(block_of(0), 0);
        assert_eq!(block_of(FIRST_BLOCK - 1), 0);
        assert_eq!(block_of(FIRST_BLOCK), 1);
    }

    #[test]
    fn parses_http_byte_ranges() {
        assert_eq!(parse_range("bytes=0-", 1000), Some((0, 999)));
        assert_eq!(parse_range("bytes=100-199", 1000), Some((100, 199)));
        assert_eq!(parse_range("bytes=-200", 1000), Some((800, 999)));
    }

    #[tokio::test]
    async fn tv_media_probe_and_proxy_preserve_the_original_url() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/file?itag=251&key=a%2Fb", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            for (index, end) in [1023, 1023, 3].into_iter().enumerate() {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut reader = BufReader::new(&mut socket);
                let mut headers = String::new();
                while !headers.ends_with("\r\n\r\n") {
                    assert_ne!(reader.read_line(&mut headers).await.unwrap(), 0);
                }
                assert!(headers.starts_with("GET /file?itag=251&key=a%2Fb HTTP/1.1\r\n"));
                assert!(headers.contains(TV_MEDIA_UA));
                assert!(headers.to_ascii_lowercase().contains(&format!("range: bytes=0-{end}\r\n")));
                if index == 0 {
                    socket.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await.unwrap();
                    continue;
                }
                socket.write_all(b"HTTP/1.1 206 Partial Content\r\nContent-Length: 4\r\nContent-Range: bytes 0-3/4\r\nConnection: close\r\n\r\ndata").await.unwrap();
            }
        });
        let http = reqwest::Client::builder().no_proxy().build().unwrap();
        let deadline = tokio::time::Instant::now() + Duration::from_secs(6);
        assert_eq!(probe_tv_media(&http, &url, deadline).await, (206, true, 2));
        let proxy = StreamProxy::start(http.clone()).await.unwrap();
        let local = proxy.register_with_ua(&url, 4, TV_MEDIA_UA);
        let response = http.get(local).timeout(Duration::from_secs(5)).send().await.unwrap();
        assert_eq!(response.bytes().await.unwrap().as_ref(), b"data");
        server.await.unwrap();
    }

    #[tokio::test]
    async fn tv_probe_respects_budget_and_stops_on_other_errors() {
        for code in [403, 429, 206] {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let url = format!("http://{}/file", listener.local_addr().unwrap());
            let server = tokio::spawn(async move {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut reader = BufReader::new(&mut socket);
                let mut headers = String::new();
                while !headers.ends_with("\r\n\r\n") {
                    assert_ne!(reader.read_line(&mut headers).await.unwrap(), 0);
                }
                let response = format!("HTTP/1.1 {code} Test\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                socket.write_all(response.as_bytes()).await.unwrap();
            });
            let http = reqwest::Client::builder().no_proxy().build().unwrap();
            let budget = if code == 403 { 150 } else { 2000 };
            let deadline = tokio::time::Instant::now() + Duration::from_millis(budget);
            assert_eq!(probe_tv_media(&http, &url, deadline).await, (code, false, 1));
            server.await.unwrap();
        }
    }

    #[test]
    fn builds_chunk_request_url_and_range_header() {
        let base = "https://example.com/videoplayback?itag=22";
        assert_eq!(
            build_chunk_request_url_and_range(base, 0, 511, false),
            ("https://example.com/videoplayback?itag=22&range=0-511".to_owned(), None)
        );
        assert_eq!(
            build_chunk_request_url_and_range("https://example.com/v.mp4", 10, 20, false),
            ("https://example.com/v.mp4?range=10-20".to_owned(), None)
        );
        assert_eq!(
            build_chunk_request_url_and_range(base, 0, 511, true),
            (base.to_owned(), Some("bytes=0-511".to_owned()))
        );
    }

    #[test]
    fn register_works_outside_tokio_runtime_thread() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let proxy = rt.block_on(async {
            StreamProxy::start(reqwest::Client::new()).await.unwrap()
        });
        let p = proxy.clone();
        let url = std::thread::spawn(move || p.register("https://example.com/v.mp4", 1024))
            .join()
            .unwrap();
        assert!(url.starts_with("http://127.0.0.1:"));
        assert!(!proxy.is_session_forbidden(&url));
        assert!(!proxy.is_session_failed(&url));
        if let Some(id) = proxy.session_id_from_url(&url) {
            proxy
                .state
                .lock()
                .unwrap()
                .sessions
                .get(&id)
                .unwrap()
                .forbidden
                .store(true, Ordering::Release);
            assert!(proxy.is_session_forbidden(&url));
        }
    }

    #[test]
    fn latest_seek_cursor_takes_priority_over_old_reader() {
        let sess = StreamSession::new(
            "https://example.com/v.mp4".to_owned(),
            VISIONOS_UA.to_owned(),
            50 * 1024 * 1024,
            usize::MAX,
        );
        let old_conn = sess.register_cursor(1);
        let new_conn = sess.register_cursor(40);
        // Simulate old closing reader updating its cursor after new seek already registered.
        sess.update_cursor(old_conn, 2);
        let claimed = sess.claim_next().expect("primary cursor block should be claimed");
        assert_eq!(claimed.0, 40);
        // Secondary reader's immediate block can still be claimed while primary is in flight.
        let claimed_other = sess.claim_next().expect("other active cursor block should be claimed");
        assert_eq!(claimed_other.0, 2);
        sess.remove_cursor(old_conn);
        sess.remove_cursor(new_conn);
    }

    #[test]
    fn eviction_preserves_active_sessions_over_idle_prefetches() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let proxy = rt.block_on(async {
            StreamProxy::start(reqwest::Client::new()).await.unwrap()
        });
        let active_url = proxy.register("https://example.com/active.mp4", 1024 * 1024);
        let active_id = proxy.session_id_from_url(&active_url).unwrap();
        proxy
            .state
            .lock()
            .unwrap()
            .sessions
            .get(&active_id)
            .unwrap()
            .active_readers
            .store(1, Ordering::Release);

        for i in 0..(MAX_SESSIONS + 4) {
            let u = format!("https://example.com/short_{i}.mp4");
            let _ = proxy.register_prefetch_with_ua(&u, 1024 * 1024, VISIONOS_UA);
        }

        let st = proxy.state.lock().unwrap();
        assert!(st.sessions.contains_key(&active_id));
        assert!(st.sessions.len() <= MAX_SESSIONS);
    }

    #[test]
    fn ram_ceiling_never_evicts_fresh_paired_video_audio_sessions() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let proxy = rt.block_on(async {
            StreamProxy::start(reqwest::Client::new()).await.unwrap()
        });
        // Simulate a paused main Watch video whose active proxy session holds > MAX_TOTAL_CACHE_BYTES.
        let main_url = proxy.register("https://example.com/main_watch.mp4", 50 * 1024 * 1024);
        let main_id = proxy.session_id_from_url(&main_url).unwrap();
        {
            let st = proxy.state.lock().unwrap();
            let s = st.sessions.get(&main_id).unwrap();
            s.active_readers.store(1, Ordering::Release);
            let mut blocks = s.blocks.lock().unwrap();
            for idx in 0..24 {
                blocks.insert(idx, Arc::<[u8]>::from(vec![0u8; BLOCK_SIZE as usize]));
            }
        }
        // Now register a Short's video + audio pair back-to-back (exact select_and_wrap_watch pattern).
        let short_v = proxy.register("https://example.com/short_v.webm", 2 * 1024 * 1024);
        let short_a = proxy.register("https://example.com/short_a.webm", 512 * 1024);
        assert!(
            proxy.is_url_live(&short_v),
            "paired video session must not be evicted when audio session registers"
        );
        assert!(proxy.is_url_live(&short_a));
        assert!(!proxy.is_session_failed(&short_v));
        assert!(!proxy.is_session_failed(&short_a));
    }

    #[test]
    fn filters_hls_master_to_single_variant_and_original_audio() {
        let sample = "\
#EXTM3U
#EXT-X-INDEPENDENT-SEGMENTS
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"234\",NAME=\"Spanish\",DEFAULT=NO,URI=\"https://cdn.example/a_es.m3u8\"
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"234\",NAME=\"English original\",DEFAULT=YES,URI=\"https://cdn.example/a_en.m3u8\"
#EXT-X-I-FRAME-STREAM-INF:BANDWIDTH=120000,RESOLUTION=320x180,URI=\"https://cdn.example/iframe.m3u8\"
#EXT-X-STREAM-INF:BANDWIDTH=6500000,RESOLUTION=3840x2160,FRAME-RATE=60.000,CODECS=\"vp09.00.51.08\",AUDIO=\"234\"
https://cdn.example/v2160.m3u8
#EXT-X-STREAM-INF:BANDWIDTH=3200000,RESOLUTION=1920x1080,FRAME-RATE=60.000,CODECS=\"avc1.64002a\",AUDIO=\"234\"
https://cdn.example/v1080.m3u8
#EXT-X-STREAM-INF:BANDWIDTH=1500000,RESOLUTION=1280x720,FRAME-RATE=30.000,CODECS=\"avc1.4d401f\",AUDIO=\"234\"
https://cdn.example/v720.m3u8
";
        let out = select_hls_master(sample, 1080).expect("should select 1080p variant");
        assert!(out.contains("v1080.m3u8"), "{out}");
        assert!(!out.contains("v2160.m3u8"), "{out}");
        assert!(!out.contains("v720.m3u8"), "{out}");
        assert!(!out.contains("iframe.m3u8"), "{out}");
        assert!(out.contains("a_en.m3u8"), "{out}");
        assert!(!out.contains("a_es.m3u8"), "{out}");

        // Vertical Short (1080x1920) is classified as 1080p, not 1920p.
        let vertical = "\
#EXTM3U
#EXT-X-STREAM-INF:BANDWIDTH=2800000,RESOLUTION=1080x1920,FRAME-RATE=30.000,CODECS=\"avc1.64002a\"
https://cdn.example/short1080.m3u8
#EXT-X-STREAM-INF:BANDWIDTH=900000,RESOLUTION=480x854,FRAME-RATE=30.000,CODECS=\"avc1.4d401f\"
https://cdn.example/short480.m3u8
";
        let vout = select_hls_master(vertical, 1080).expect("should pick 1080p vertical Short");
        assert!(vout.contains("short1080.m3u8"), "{vout}");
        assert!(!vout.contains("short480.m3u8"), "{vout}");

        // Original audio detected via YT-EXT-AUDIO-CONTENT-ID (.4) / acont=original beats dubbed DEFAULT=YES.
        let dubbed_hls = "\
#EXTM3U
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"234\",NAME=\"English (US)\",DEFAULT=YES,YT-EXT-AUDIO-CONTENT-ID=\"en-US.10\",URI=\"https://cdn.example/a_en.m3u8?xtags=acont=dubbed-auto:lang=en-US\"
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"234\",NAME=\"Indonesian\",DEFAULT=NO,YT-EXT-AUDIO-CONTENT-ID=\"id.4\",URI=\"https://cdn.example/a_id.m3u8?xtags=acont=original:lang=id\"
#EXT-X-STREAM-INF:BANDWIDTH=2400000,RESOLUTION=720x1280,FRAME-RATE=30.000,CODECS=\"avc1.4d401f\",AUDIO=\"234\"
https://cdn.example/short720.m3u8
#EXT-X-STREAM-INF:BANDWIDTH=600000,RESOLUTION=360x640,FRAME-RATE=30.000,CODECS=\"avc1.4d401e\"
https://cdn.example/short360_dub.m3u8?xtags=acont=dubbed-auto:lang=en-US
";
        let dout = select_hls_master(dubbed_hls, 720).expect("should select 720p with original audio");
        assert!(dout.contains("short720.m3u8"), "{dout}");
        assert!(dout.contains("a_id.m3u8"), "{dout}");
        assert!(!dout.contains("a_en.m3u8"), "{dout}");
    }

    #[test]
    fn detects_googlevideo_ip_family_from_query_and_hls_path() {
        assert_eq!(
            ip_family_of_url("https://rr1.googlevideo.com/videoplayback?expire=1&ip=180.244.10.2&id=x"),
            Some(IpFamily::V4)
        );
        assert_eq!(
            ip_family_of_url("https://rr1.googlevideo.com/videoplayback?ip=2a02%3A1234%3A%3A1&id=x"),
            Some(IpFamily::V6)
        );
        assert_eq!(
            ip_family_of_url("https://manifest.googlevideo.com/api/manifest/hls_variant/ip/2a02:1234::1/id/x/index.m3u8"),
            Some(IpFamily::V6)
        );
        assert_eq!(
            ip_family_of_url("https://manifest.googlevideo.com/api/manifest/hls_playlist/ip/90.231.8.221/itag/96/index.m3u8"),
            Some(IpFamily::V4)
        );
        assert_eq!(ip_family_of_url("https://www.youtube.com/api/timedtext?v=x"), None);
    }

    #[test]
    fn trims_live_hls_playlist_to_trailing_segments() {
        let sample = "\
#EXTM3U
#EXT-X-VERSION:3
#EXT-X-TARGETDURATION:5
#EXT-X-MEDIA-SEQUENCE:100
#EXT-X-MAP:URI=\"init.mp4\"
#EXTINF:5.0,
seg100.m4s
#EXTINF:5.0,
seg101.m4s
#EXTINF:5.0,
seg102.m4s
#EXTINF:5.0,
seg103.m4s
#EXTINF:5.0,
seg104.m4s
#EXTINF:5.0,
seg105.m4s
";
        let trimmed = trim_live_hls_playlist(
            sample,
            "https://manifest.googlevideo.com/api/manifest/hls_playlist/id/x/index.m3u8",
            3,
        )
        .expect("should trim live playlist");
        assert!(trimmed.contains("#EXT-X-MEDIA-SEQUENCE:103"), "{trimmed}");
        assert!(
            trimmed.contains("URI=\"https://manifest.googlevideo.com/api/manifest/hls_playlist/id/x/init.mp4\""),
            "{trimmed}"
        );
        assert!(!trimmed.contains("seg102.m4s"), "{trimmed}");
        assert!(
            trimmed.contains("https://manifest.googlevideo.com/api/manifest/hls_playlist/id/x/seg103.m4s"),
            "{trimmed}"
        );
        assert!(
            trimmed.contains("https://manifest.googlevideo.com/api/manifest/hls_playlist/id/x/seg105.m4s"),
            "{trimmed}"
        );

        let vod = "#EXTM3U\n#EXT-X-TARGETDURATION:5\n#EXTINF:5.0,\nseg0.m4s\n#EXT-X-ENDLIST\n";
        assert!(trim_live_hls_playlist(vod, "https://cdn.example/a.m3u8", 3).is_none());
    }

    #[test]
    fn cancel_idle_sessions_except_preserves_open_tab_streams() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let proxy = rt.block_on(async {
            StreamProxy::start(reqwest::Client::new()).await.unwrap()
        });
        let tab1_url = proxy.register("https://example.com/tab1.mp4", 1024);
        let tab2_url = proxy.register("https://example.com/tab2.mp4", 1024);
        let orphan_url = proxy.register("https://example.com/orphan.mp4", 1024);

        // Even with 0 active readers (buffered/paused mpv), kept open-tab URLs must survive.
        proxy.cancel_idle_sessions_except(&[tab1_url.as_str(), tab2_url.as_str()]);

        assert!(!proxy.is_session_failed(&tab1_url));
        assert!(!proxy.is_session_failed(&tab2_url));
        assert!(proxy.is_session_failed(&orphan_url));
    }

    #[test]
    fn caches_valid_hls_master_text_and_ignores_invalid() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let proxy = rt.block_on(async {
            StreamProxy::start(reqwest::Client::new()).await.unwrap()
        });
        let valid_url = "https://manifest.googlevideo.com/api/manifest/hls_variant/master.m3u8";
        let valid_text = "#EXTM3U\n#EXT-X-VERSION:3\n".to_owned();
        proxy.cache_hls_master(valid_url, valid_text.clone());
        assert_eq!(
            proxy
                .state
                .lock()
                .unwrap()
                .get_cached_master(valid_url)
                .as_deref(),
            Some(valid_text.as_str())
        );

        let non_hls_url = "https://manifest.googlevideo.com/api/manifest/hls_variant/bad.m3u8";
        proxy.cache_hls_master(non_hls_url, "not a playlist".to_owned());
        assert!(proxy.state.lock().unwrap().get_cached_master(non_hls_url).is_none());

        let non_http_url = "file:///tmp/master.m3u8";
        proxy.cache_hls_master(non_http_url, valid_text);
        assert!(proxy.state.lock().unwrap().get_cached_master(non_http_url).is_none());
    }

    #[test]
    fn filters_hls_master_abr_keeps_ladder_and_original_audio() {
        let sample = "\
#EXTM3U
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"234\",NAME=\"English (US)\",DEFAULT=YES,YT-EXT-AUDIO-CONTENT-ID=\"en-US.10\",URI=\"https://cdn.example/a_en.m3u8?xtags=acont=dubbed-auto:lang=en-US\"
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"234\",NAME=\"Indonesian\",DEFAULT=NO,YT-EXT-AUDIO-CONTENT-ID=\"id.4\",URI=\"https://cdn.example/a_id.m3u8?xtags=acont=original:lang=id\"
#EXT-X-I-FRAME-STREAM-INF:BANDWIDTH=120000,RESOLUTION=180x320,URI=\"https://cdn.example/iframe.m3u8\"
#EXT-X-STREAM-INF:BANDWIDTH=4200000,RESOLUTION=1080x1920,FRAME-RATE=60.000,CODECS=\"avc1.64002a\",AUDIO=\"234\"
https://cdn.example/v1080_avc.m3u8
#EXT-X-STREAM-INF:BANDWIDTH=3800000,RESOLUTION=1080x1920,FRAME-RATE=60.000,CODECS=\"vp09.00.41.08\",AUDIO=\"234\"
https://cdn.example/v1080_vp9.m3u8
#EXT-X-STREAM-INF:BANDWIDTH=2000000,RESOLUTION=720x1280,FRAME-RATE=60.000,CODECS=\"avc1.4d4020\",AUDIO=\"234\"
https://cdn.example/v720_avc.m3u8
#EXT-X-STREAM-INF:BANDWIDTH=900000,RESOLUTION=480x854,FRAME-RATE=30.000,CODECS=\"avc1.4d401f\",AUDIO=\"234\"
https://cdn.example/v480_avc.m3u8
#EXT-X-STREAM-INF:BANDWIDTH=600000,RESOLUTION=360x640,FRAME-RATE=30.000,CODECS=\"avc1.4d401e\"
https://cdn.example/v360_dub.m3u8?xtags=acont=dubbed-auto:lang=en-US
";
        let out = select_hls_master_abr(sample, 1080).expect("should build ABR ladder");
        assert!(out.contains("a_id.m3u8"), "{out}");
        assert!(!out.contains("a_en.m3u8"), "{out}");
        assert!(!out.contains("iframe.m3u8"), "{out}");
        assert!(out.contains("v1080_avc.m3u8"), "{out}");
        assert!(!out.contains("v1080_vp9.m3u8"), "{out}");
        assert!(out.contains("v720_avc.m3u8"), "{out}");
        assert!(out.contains("v480_avc.m3u8"), "{out}");
        assert!(!out.contains("v360_dub.m3u8"), "{out}");
    }

    #[tokio::test]
    async fn dvr_cleanup_preserves_readers_and_reclaims_released_sessions() {
        let proxy = StreamProxy::start(reqwest::Client::new()).await.unwrap();
        let register = || {
            let info = crate::live_dvr::LiveDvrInfo {
                is_dvr_enabled: true,
                max_dvr_secs: 43_200,
                target_duration_sec: 2,
                video_formats: vec![],
                audio_formats: vec![],
                user_agent: String::new(),
            };
            let head = crate::live_dvr::LiveDvrHead {
                head_sq: 11,
                head_time_ms: 24_000,
                walltime_ms: 0,
            };
            proxy.register_live_dvr(info, head, 1080, None).unwrap().session_id
        };
        let active = register();
        // Mirror the session held by the continuous /lcat/ response.
        let reader = proxy.state.lock().unwrap().live_dvr_sessions[&active].clone();
        let idle = register();
        for _ in 0..48 {
            register();
        }
        assert!(proxy.live_dvr_window(active).is_some());
        assert!(!reader.cancelled.load(Ordering::Acquire));
        assert!(proxy.live_dvr_window(idle).is_none());
        drop(reader);
        for _ in 0..24 {
            register();
        }
        assert!(proxy.live_dvr_window(active).is_none());
    }

    #[test]
    fn live_dvr_proxy_serves_mpd_segments_and_lcat() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        fn box_bytes(fourcc: &[u8; 4], body: &[u8]) -> Vec<u8> {
            let len = (8 + body.len()) as u32;
            let mut out = Vec::with_capacity(len as usize);
            out.extend_from_slice(&len.to_be_bytes());
            out.extend_from_slice(fourcc);
            out.extend_from_slice(body);
            out
        }

        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let ftyp = box_bytes(b"ftyp", b"dash");
            let moov = box_bytes(b"moov", b"init");
            let moof1 = box_bytes(b"moof", b"s1");
            let mdat1 = box_bytes(b"mdat", b"v1");
            let moof2 = box_bytes(b"moof", b"s2");
            let mdat2 = box_bytes(b"mdat", b"v2");

            let mut seg1 = Vec::new();
            seg1.extend_from_slice(&ftyp);
            seg1.extend_from_slice(&moov);
            seg1.extend_from_slice(&moof1);
            seg1.extend_from_slice(&mdat1);

            let mut seg2 = Vec::new();
            seg2.extend_from_slice(&ftyp);
            seg2.extend_from_slice(&moov);
            seg2.extend_from_slice(&moof2);
            seg2.extend_from_slice(&mdat2);

            let mock = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let mock_port = mock.local_addr().unwrap().port();
            let next_requested = Arc::new(Notify::new());
            tokio::spawn(async move {
                loop {
                    let Ok((mut s, _)) = mock.accept().await else { break };
                    let next_requested = next_requested.clone();
                    let s1 = seg1.clone();
                    let s2 = seg2.clone();
                    tokio::spawn(async move {
                        let mut buf = vec![0u8; 2048];
                        let n = s.read(&mut buf).await.unwrap_or(0);
                        let req = String::from_utf8_lossy(&buf[..n]);
                        let first = req.lines().next().unwrap_or("");
                        if first.contains("sq=10") {
                            let hdr = format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: video/mp4\r\nX-Head-Seqnum: 11\r\nX-Head-Time-Millis: 24000\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                s1.len()
                            );
                            let _ = s.write_all(hdr.as_bytes()).await;
                            let _ = s.write_all(&s1).await;
                        } else if first.contains("sq=11") {
                            // Block 11 until 12 arrives. The later error must never
                            // prevent the complete segment 11 reaching the reader.
                            if tokio::time::timeout(Duration::from_secs(3), next_requested.notified()).await.is_err() {
                                return;
                            }
                            let hdr = format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: video/mp4\r\nX-Head-Seqnum: 11\r\nX-Head-Time-Millis: 24000\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                s2.len()
                            );
                            let _ = s.write_all(hdr.as_bytes()).await;
                            let _ = s.write_all(&s2).await;
                        } else if first.contains("sq=12") {
                            next_requested.notify_one();
                            let _ = s.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
                        } else if first.starts_with("HEAD ") {
                            let _ = s
                                .write_all(b"HTTP/1.1 200 OK\r\nX-Head-Seqnum: 11\r\nX-Head-Time-Millis: 24000\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                                .await;
                        } else {
                            let _ = s
                                .write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                                .await;
                        }
                    });
                }
            });

            let client = reqwest::Client::new();
            let base = format!("http://127.0.0.1:{mock_port}/v?live=1");
            let head = crate::live_dvr::probe_live_dvr_head(&client, &base, "TestUA")
                .await
                .expect("head probe should succeed");
            assert_eq!(head.head_sq, 11);
            assert_eq!(head.head_time_ms, 24_000);

            let info = crate::live_dvr::LiveDvrInfo {
                is_dvr_enabled: true,
                max_dvr_secs: 43_200,
                target_duration_sec: 2,
                video_formats: vec![crate::live_dvr::LiveDvrFormat {
                    itag: 137,
                    track_id: "v_137".to_owned(),
                    url: base.clone(),
                    mime: "video/mp4; codecs=\"avc1.640028\"".to_owned(),
                    base_mime: "video/mp4".to_owned(),
                    codecs: "avc1.640028".to_owned(),
                    width: 1920,
                    height: 1080,
                    fps: 30,
                    bitrate: 4_000_000,
                    target_duration_sec: 2,
                    max_dvr_duration_sec: 43_200,
                    audio_track_id: None,
                    audio_label: None,
                    is_default: false,
                    audio_sample_rate: 0,
                    is_drc: false,
                    is_vb: false,
                }],
                audio_formats: vec![crate::live_dvr::LiveDvrFormat {
                    itag: 140,
                    track_id: "a_140".to_owned(),
                    url: base,
                    mime: "audio/mp4; codecs=\"mp4a.40.2\"".to_owned(),
                    base_mime: "audio/mp4".to_owned(),
                    codecs: "mp4a.40.2".to_owned(),
                    width: 0,
                    height: 0,
                    fps: 0,
                    bitrate: 128_000,
                    target_duration_sec: 2,
                    max_dvr_duration_sec: 43_200,
                    audio_track_id: Some("en.4".to_owned()),
                    audio_label: Some("English".to_owned()),
                    is_default: true,
                    audio_sample_rate: 44_100,
                    is_drc: false,
                    is_vb: false,
                }],
                user_agent: "TestUA".to_owned(),
            };

            let proxy = StreamProxy::start(client.clone()).await.unwrap();
            let urls = proxy
                .register_live_dvr(info, head, 1080, None)
                .expect("register_live_dvr");

            // 1. MPD serves valid dynamic XML referencing /ls/{id}/{track}/$Number$
            let mpd = client.get(&urls.mpd_url).send().await.unwrap().text().await.unwrap();
            assert!(mpd.contains("type=\"dynamic\""));
            assert!(mpd.contains(&format!("/ls/{}/v_137/$Number$", urls.session_id)));
            assert!(mpd.contains(&format!("/ls/{}/a_140/$Number$", urls.session_id)));

            // 2. /ls/ serves full segment verbatim
            let ls_url = format!("http://127.0.0.1:{}/ls/{}/v_137/10", proxy.port, urls.session_id);
            let ls_bytes = client.get(&ls_url).send().await.unwrap().bytes().await.unwrap();
            assert!(ls_bytes.starts_with(&box_bytes(b"ftyp", b"dash")));

            proxy.state.lock().unwrap().live_dvr_sessions[&urls.session_id]
                .update_observed_head(Some(14), Some(30_000));
            // 3. /lcat/ sends seg 10 verbatim (with ftyp+moov) and seg 11 stripped (only moof+mdat),
            // then stops with 403 on seg 12!
            let lcat_url = proxy.live_dvr_lcat_url(urls.session_id, "v_137", 10);
            let lcat_bytes = client.get(&lcat_url).send().await.unwrap().bytes().await.unwrap();
            let mut expected = Vec::new();
            expected.extend_from_slice(&box_bytes(b"ftyp", b"dash"));
            expected.extend_from_slice(&box_bytes(b"moov", b"init"));
            expected.extend_from_slice(&box_bytes(b"moof", b"s1"));
            expected.extend_from_slice(&box_bytes(b"mdat", b"v1"));
            expected.extend_from_slice(&box_bytes(b"moof", b"s2"));
            expected.extend_from_slice(&box_bytes(b"mdat", b"v2"));
            assert_eq!(lcat_bytes.as_ref(), expected.as_slice());
            assert!(proxy.is_live_dvr_forbidden(urls.session_id));
        });
    }
}
