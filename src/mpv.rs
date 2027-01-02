use std::ffi::{CStr, CString, c_char, c_double, c_int, c_void};
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
#[cfg(windows)]
use std::sync::{OnceLock, Weak};
use std::time::{Duration, Instant};

use eframe::glow::{self, HasContext};
use libloading::{Library, Symbol};

#[cfg(windows)]
mod d3d11;
#[cfg(windows)]
static DISABLE_SHARED: AtomicBool = AtomicBool::new(false);

#[cfg(windows)]
pub fn init_shared_renderer(auto: bool) {
    DISABLE_SHARED.store(!auto, Ordering::Release);
    log::info!("D3D11 shared automatic selection enabled={auto}");
}

pub const AMB_GRID_W: usize = 16;
pub const AMB_GRID_H: usize = 10;

#[derive(Clone, Debug)]
pub struct LiveAmbientSnapshot {
    pub grid: [[u8; 3]; AMB_GRID_W * AMB_GRID_H],
    pub generation: u64,
}

pub type GlProcAddrFn = Arc<dyn Fn(&CStr) -> *const c_void + Send + Sync>;

const MPV_FORMAT_STRING: c_int = 1;
const MPV_FORMAT_FLAG: c_int = 3;
const MPV_FORMAT_DOUBLE: c_int = 5;

const MPV_EVENT_SHUTDOWN: c_int = 1;
const MPV_EVENT_START_FILE: c_int = 6;
const MPV_EVENT_END_FILE: c_int = 7;
const MPV_EVENT_FILE_LOADED: c_int = 8;
const MPV_EVENT_PLAYBACK_RESTART: c_int = 21;
const MPV_EVENT_PROPERTY_CHANGE: c_int = 22;

const MPV_RENDER_PARAM_INVALID: c_int = 0;
const MPV_RENDER_PARAM_API_TYPE: c_int = 1;
const MPV_RENDER_PARAM_OPENGL_INIT_PARAMS: c_int = 2;
const MPV_RENDER_PARAM_OPENGL_FBO: c_int = 3;
const MPV_RENDER_PARAM_FLIP_Y: c_int = 4;
// mpv/render.h: 8 is X11_DISPLAY, not a frame timing parameter.
const MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME: c_int = 12;

const MPV_RENDER_UPDATE_FRAME: u64 = 1;

const OBSERVED_PROPS: &[(&str, c_int)] = &[
    ("time-pos", MPV_FORMAT_DOUBLE),
    ("duration", MPV_FORMAT_DOUBLE),
    ("pause", MPV_FORMAT_FLAG),
    ("paused-for-cache", MPV_FORMAT_FLAG),
    ("seeking", MPV_FORMAT_FLAG),
    ("eof-reached", MPV_FORMAT_FLAG),
    ("idle-active", MPV_FORMAT_FLAG),
    ("core-idle", MPV_FORMAT_FLAG),
    ("video-params/w", MPV_FORMAT_DOUBLE),
    ("video-params/h", MPV_FORMAT_DOUBLE),
    ("video-params/aspect", MPV_FORMAT_DOUBLE),
    ("estimated-vf-fps", MPV_FORMAT_DOUBLE),
    ("container-fps", MPV_FORMAT_DOUBLE),
    ("frame-drop-count", MPV_FORMAT_DOUBLE),
    ("hwdec-current", MPV_FORMAT_STRING),
    ("current-vo", MPV_FORMAT_STRING),
    ("current-gpu-context", MPV_FORMAT_STRING),
    ("video-codec", MPV_FORMAT_STRING),
    ("audio-codec-name", MPV_FORMAT_STRING),
    ("current-ao", MPV_FORMAT_STRING),
    ("demuxer-cache-duration", MPV_FORMAT_DOUBLE),
    ("demuxer-cache-time", MPV_FORMAT_DOUBLE),
    ("cache-speed", MPV_FORMAT_DOUBLE),
];

#[cfg(windows)]
static ACTIVE_PLAYING_PLAYERS: AtomicUsize = AtomicUsize::new(0);
#[cfg(windows)]
static ACTIVE_VIDEO_PLAYERS: AtomicUsize = AtomicUsize::new(0);

#[cfg(windows)]
fn sync_windows_execution_state() {
    const ES_CONTINUOUS: u32 = 0x8000_0000;
    const ES_SYSTEM_REQUIRED: u32 = 0x0000_0001;
    const ES_DISPLAY_REQUIRED: u32 = 0x0000_0002;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetThreadExecutionState(flags: u32) -> u32;
    }
    let playing = ACTIVE_PLAYING_PLAYERS.load(Ordering::Acquire) > 0;
    let video = ACTIVE_VIDEO_PLAYERS.load(Ordering::Acquire) > 0;
    let mut flags = ES_CONTINUOUS;
    if playing {
        flags |= ES_SYSTEM_REQUIRED;
        if video {
            flags |= ES_DISPLAY_REQUIRED;
        }
    }
    unsafe {
        let _ = SetThreadExecutionState(flags);
    }
}

#[repr(C)]
pub struct MpvHandle {
    _private: [u8; 0],
}

#[repr(C)]
pub struct MpvRenderContext {
    _private: [u8; 0],
}

#[repr(C)]
struct MpvRenderParam {
    type_: c_int,
    data: *mut c_void,
}

#[repr(C)]
struct MpvOpenglInitParams {
    get_proc_address:
        unsafe extern "C" fn(ctx: *mut c_void, name: *const c_char) -> *mut c_void,
    get_proc_address_ctx: *mut c_void,
}

#[repr(C)]
struct MpvOpenglFbo {
    fbo: c_int,
    w: c_int,
    h: c_int,
    internal_format: c_int,
}

#[repr(C)]
struct MpvEvent {
    event_id: c_int,
    error: c_int,
    reply_userdata: u64,
    data: *mut c_void,
}

#[repr(C)]
struct MpvEventProperty {
    name: *const c_char,
    format: c_int,
    data: *mut c_void,
}

struct MpvVtable {
    _lib: Library,
    mpv_create: unsafe extern "C" fn() -> *mut MpvHandle,
    mpv_initialize: unsafe extern "C" fn(*mut MpvHandle) -> c_int,
    mpv_terminate_destroy: unsafe extern "C" fn(*mut MpvHandle),
    mpv_wait_event: unsafe extern "C" fn(*mut MpvHandle, c_double) -> *mut MpvEvent,
    mpv_wakeup: unsafe extern "C" fn(*mut MpvHandle),
    mpv_observe_property:
        unsafe extern "C" fn(*mut MpvHandle, u64, *const c_char, c_int) -> c_int,
    mpv_set_option_string:
        unsafe extern "C" fn(*mut MpvHandle, *const c_char, *const c_char) -> c_int,
    mpv_command: unsafe extern "C" fn(*mut MpvHandle, *const *const c_char) -> c_int,
    mpv_command_async: unsafe extern "C" fn(*mut MpvHandle, u64, *const *const c_char) -> c_int,
    mpv_set_property_async:
        unsafe extern "C" fn(*mut MpvHandle, u64, *const c_char, c_int, *mut c_void) -> c_int,
    mpv_get_property:
        unsafe extern "C" fn(*mut MpvHandle, *const c_char, c_int, *mut c_void) -> c_int,
    mpv_get_property_string: unsafe extern "C" fn(*mut MpvHandle, *const c_char) -> *mut c_char,
    mpv_free: unsafe extern "C" fn(*mut c_void),
    mpv_render_context_create: unsafe extern "C" fn(
        *mut *mut MpvRenderContext,
        *mut MpvHandle,
        *mut MpvRenderParam,
    ) -> c_int,
    mpv_render_context_set_update_callback: unsafe extern "C" fn(
        *mut MpvRenderContext,
        Option<unsafe extern "C" fn(*mut c_void)>,
        *mut c_void,
    ),
    mpv_render_context_update: unsafe extern "C" fn(*mut MpvRenderContext) -> u64,
    mpv_render_context_render:
        unsafe extern "C" fn(*mut MpvRenderContext, *mut MpvRenderParam) -> c_int,
    mpv_render_context_free: unsafe extern "C" fn(*mut MpvRenderContext),
}

// SAFETY: libmpv API is thread-safe for handle commands/properties; render_context is used only on the GL thread.
unsafe impl Send for MpvVtable {}
unsafe impl Sync for MpvVtable {}

impl MpvVtable {
    fn load(path: &Path) -> anyhow::Result<Self> {
        unsafe {
            let lib = Library::new(path)?;
            macro_rules! sym {
                ($name:ident, $ty:ty) => {{
                    let s: Symbol<$ty> = lib.get(concat!(stringify!($name), "\0").as_bytes())?;
                    *s
                }};
            }
            Ok(Self {
                mpv_create: sym!(mpv_create, unsafe extern "C" fn() -> *mut MpvHandle),
                mpv_initialize: sym!(mpv_initialize, unsafe extern "C" fn(*mut MpvHandle) -> c_int),
                mpv_terminate_destroy: sym!(
                    mpv_terminate_destroy,
                    unsafe extern "C" fn(*mut MpvHandle)
                ),
                mpv_wait_event: sym!(
                    mpv_wait_event,
                    unsafe extern "C" fn(*mut MpvHandle, c_double) -> *mut MpvEvent
                ),
                mpv_wakeup: sym!(mpv_wakeup, unsafe extern "C" fn(*mut MpvHandle)),
                mpv_observe_property: sym!(
                    mpv_observe_property,
                    unsafe extern "C" fn(*mut MpvHandle, u64, *const c_char, c_int) -> c_int
                ),
                mpv_set_option_string: sym!(
                    mpv_set_option_string,
                    unsafe extern "C" fn(*mut MpvHandle, *const c_char, *const c_char) -> c_int
                ),
                mpv_command: sym!(
                    mpv_command,
                    unsafe extern "C" fn(*mut MpvHandle, *const *const c_char) -> c_int
                ),
                mpv_command_async: sym!(
                    mpv_command_async,
                    unsafe extern "C" fn(*mut MpvHandle, u64, *const *const c_char) -> c_int
                ),
                mpv_set_property_async: sym!(
                    mpv_set_property_async,
                    unsafe extern "C" fn(*mut MpvHandle, u64, *const c_char, c_int, *mut c_void) -> c_int
                ),
                mpv_get_property: sym!(
                    mpv_get_property,
                    unsafe extern "C" fn(*mut MpvHandle, *const c_char, c_int, *mut c_void) -> c_int
                ),
                mpv_get_property_string: sym!(
                    mpv_get_property_string,
                    unsafe extern "C" fn(*mut MpvHandle, *const c_char) -> *mut c_char
                ),
                mpv_free: sym!(mpv_free, unsafe extern "C" fn(*mut c_void)),
                mpv_render_context_create: sym!(
                    mpv_render_context_create,
                    unsafe extern "C" fn(
                        *mut *mut MpvRenderContext,
                        *mut MpvHandle,
                        *mut MpvRenderParam,
                    ) -> c_int
                ),
                mpv_render_context_set_update_callback: sym!(
                    mpv_render_context_set_update_callback,
                    unsafe extern "C" fn(
                        *mut MpvRenderContext,
                        Option<unsafe extern "C" fn(*mut c_void)>,
                        *mut c_void,
                    )
                ),
                mpv_render_context_update: sym!(
                    mpv_render_context_update,
                    unsafe extern "C" fn(*mut MpvRenderContext) -> u64
                ),
                mpv_render_context_render: sym!(
                    mpv_render_context_render,
                    unsafe extern "C" fn(*mut MpvRenderContext, *mut MpvRenderParam) -> c_int
                ),
                mpv_render_context_free: sym!(
                    mpv_render_context_free,
                    unsafe extern "C" fn(*mut MpvRenderContext)
                ),
                _lib: lib,
            })
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct MpvVideoTrack {
    pub id: i64,
    pub height: u32,
    pub fps: f64,
}

#[derive(Clone, Debug, Default)]
pub struct PlaybackState {
    pub time_pos: f64,
    pub duration: f64,
    pub paused: bool,
    pub buffering: bool,
    pub seeking: bool,
    pub eof: bool,
    pub idle: bool,
    pub video_w: i64,
    pub video_h: i64,
    pub video_aspect: f64,
    pub fps: f64,
    pub dropped_frames: i64,
    pub hwdec: String,
    pub native_window: bool,
    pub video_codec: String,
    pub audio_codec: String,
    pub current_ao: String,
    pub cache_duration: f64,
    pub cache_speed_bps: u64,
}

struct GlSurface {
    fbo: glow::Framebuffer,
    tex: glow::Texture,
    w: i32,
    h: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TabEffect {
    Off,
    #[default]
    Mirror,
    MirrorBlur,
    SoftBlur,
}

impl TabEffect {
    // Before tab styling was configurable, the player glow toggle also controlled it.
    pub fn from_legacy_glow(enabled: bool) -> Self {
        if enabled { Self::Mirror } else { Self::Off }
    }
}

struct RoundedBlitShader {
    program: glow::Program,
    vao: glow::VertexArray,
    u_tex: Option<glow::UniformLocation>,
    u_size: Option<glow::UniformLocation>,
    u_top_r: Option<glow::UniformLocation>,
    u_bot_r: Option<glow::UniformLocation>,
    u_mirror: Option<glow::UniformLocation>,
    u_tab_blur: Option<glow::UniformLocation>,
    u_joined: Option<glow::UniformLocation>,
}

enum RoundedShaderState {
    Uninitialized,
    Ready(RoundedBlitShader),
    Failed,
}

struct RenderWakeSignal {
    dirty: Arc<AtomicBool>,
    enabled: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    thread: std::thread::Thread,
    join_handle: Option<std::thread::JoinHandle<()>>,
}

struct RenderContextHolder {
    #[cfg(windows)]
    bridge: Option<d3d11::Bridge>,
    vt: Arc<MpvVtable>,
    render_ctx: *mut MpvRenderContext,
    surface: Option<GlSurface>,
    rounded_shader: RoundedShaderState,
    amb_surface: Option<GlSurface>,
    amb_interval_ms: Arc<AtomicU64>,
    render_stats: RenderStats,
    decoder_epoch: Arc<AtomicU64>,
    observed: Arc<Mutex<ObservedState>>,
    amb_last_sample: Option<Instant>,
    amb_generation: u64,
    amb_smooth: Box<[[f32; 3]; AMB_GRID_W * AMB_GRID_H]>,
    amb_snap: Arc<Mutex<Option<LiveAmbientSnapshot>>>,
    presented_frames: Arc<AtomicU64>,
    file_loaded: Arc<AtomicBool>,
    video_dims_ready: Arc<AtomicBool>,
    fresh_frame_ready: Arc<AtomicBool>,
    load_generation: Arc<AtomicU64>,
    cleared_generation: u64,
    _proc_box: *mut GlProcAddrFn,
    _wake_box: *mut RenderWakeSignal,
}

// SAFETY: RenderContextHolder is only touched from the UI/GL thread via PaintCallback & on_exit.
unsafe impl Send for RenderContextHolder {}
unsafe impl Sync for RenderContextHolder {}

#[derive(Clone)]
pub struct MpvRenderHandle(Arc<Mutex<Option<RenderContextHolder>>>);

impl MpvRenderHandle {
    pub fn paint_callback(&self, rect: egui::Rect) -> egui::PaintCallback {
        self.paint_callback_rounded(rect, 0.0, 0.0)
    }

    /// The tab is painted before the player. Sample the most recently presented
    /// full-resolution FBO without asking mpv to render twice or reading pixels back.
    pub fn tab_background(
        &self,
        tab: egui::Rect,
        player_left: f32,
        dark: bool,
        effect: TabEffect,
    ) -> egui::PaintCallback {
        let holder = self.0.clone();
        egui::PaintCallback {
            rect: tab.expand2(egui::vec2(6.0, 0.0)),
            callback: Arc::new(eframe::egui_glow::CallbackFn::new(move |info, painter| {
                let blur = match effect {
                    TabEffect::Mirror => 0,
                    TabEffect::MirrorBlur => 1,
                    TabEffect::SoftBlur => 2,
                    TabEffect::Off => return,
                };
                let Ok(mut guard) = holder.try_lock() else { return };
                let Some(ctx) = guard.as_mut() else { return };
                if !ctx.fresh_frame_ready.load(Ordering::Acquire)
                    || ctx.cleared_generation != ctx.load_generation.load(Ordering::Acquire)
                {
                    return;
                }
                let Some(surf) = ctx.surface.as_ref() else { return };
                let gl = painter.gl();
                let vp = info.viewport_in_pixels();
                let scale = info.pixels_per_point;
                let offset = vp.left_px as f32 - (player_left * scale).round();
                // egui_glow sets the clipped viewport and restores its own pipeline
                // after the callback. Restore shared shader uniforms before returning.
                unsafe {
                    if matches!(ctx.rounded_shader, RoundedShaderState::Uninitialized) {
                        ctx.rounded_shader = match compile_rounded_blit_shader(gl) {
                            Some(sh) => RoundedShaderState::Ready(sh),
                            None => RoundedShaderState::Failed,
                        };
                    }
                    let RoundedShaderState::Ready(sh) = &ctx.rounded_shader else { return };
                    gl.use_program(Some(sh.program));
                    gl.active_texture(glow::TEXTURE0);
                    gl.bind_texture(glow::TEXTURE_2D, Some(surf.tex));
                    gl.uniform_1_i32(sh.u_tex.as_ref(), 0);
                    gl.uniform_2_f32(sh.u_size.as_ref(), vp.width_px as f32, vp.height_px as f32);
                    gl.uniform_1_i32(sh.u_tab_blur.as_ref(), blur);
                    gl.uniform_4_f32(sh.u_mirror.as_ref(), offset, scale,
                        if dark { 0.0 } else { 1.0 }, if (tab.left()-player_left).abs() < 1.0 { 1.0 } else { 0.0 });
                    gl.bind_vertex_array(Some(sh.vao));
                    gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
                    gl.uniform_4_f32(sh.u_mirror.as_ref(), 0.0, 0.0, 0.0, 0.0);
                    gl.bind_vertex_array(None);
                    gl.bind_texture(glow::TEXTURE_2D, None);
                    gl.use_program(None);
                }
            })),
        }
    }

    pub fn paint_callback_rounded(
        &self,
        rect: egui::Rect,
        top_radius: f32,
        bottom_radius: f32,
    ) -> egui::PaintCallback {
        self.paint_video(rect, top_radius, bottom_radius, false)
    }

    pub fn paint_video(
        &self,
        rect: egui::Rect,
        top_radius: f32,
        bottom_radius: f32,
        joined: bool,
    ) -> egui::PaintCallback {
        let holder = self.0.clone();
        egui::PaintCallback {
            rect,
            callback: Arc::new(eframe::egui_glow::CallbackFn::new(move |info, painter| {
                // Never block the GL/UI thread if destroy_gl is tearing down concurrently.
                let Ok(mut guard) = holder.try_lock() else { return };
                let Some(ctx) = guard.as_mut() else { return };
                render_into_egui(ctx, info, painter, top_radius, bottom_radius, joined);
            })),
        }
    }
}

#[derive(Default)]
struct ObservedState {
    // Only the mpv event thread changes this. The render thread samples it
    // without locking or cloning decoder names on every frame.
    decoder_epoch: Arc<AtomicU64>,
    requested_decoder: Option<crate::model::HwdecMode>,
    pub state: PlaybackState,
    pub core_idle: bool,
    pub est_fps: f64,
    pub container_fps: f64,
    pub raw_cache_duration: f64,
    pub raw_cache_time: f64,
    pub video_tracks: Vec<MpvVideoTrack>,
    pub audio_devices: Vec<(String, String)>,
}

enum MpvBgOp {
    NativeWindow(bool, &'static str),
    SetDualSubtitles {
        primary: Option<String>,
        secondary: Option<String>,
    },
    RefreshAudioDevices,
}

impl ObservedState {
    fn observe_decoder(&mut self, decoder: String) {
        if self.state.hwdec != decoder {
            self.state.hwdec = decoder;
            self.decoder_epoch.fetch_add(1, Ordering::Release);
        }
    }

    fn refresh_derived(&mut self) {
        self.state.fps = if self.est_fps > 0.0 {
            self.est_fps
        } else {
            self.container_fps
        };
        self.state.cache_duration = if self.raw_cache_duration.is_finite() && self.raw_cache_duration > 0.0 {
            self.raw_cache_duration
        } else if self.raw_cache_time.is_finite() && self.raw_cache_time > 0.0 {
            (self.raw_cache_time - self.state.time_pos).max(0.0)
        } else {
            0.0
        };
    }

    fn reset_for_load(&mut self, start_at: Option<f64>) {
        self.state.time_pos = start_at.unwrap_or(0.0).max(0.0);
        self.state.duration = 0.0;
        self.state.eof = false;
        self.state.idle = false;
        self.state.buffering = false;
        self.state.seeking = false;
        self.state.video_w = 0;
        self.state.video_h = 0;
        self.state.video_aspect = 0.0;
        self.state.fps = 0.0;
        self.state.dropped_frames = 0;
        self.state.cache_duration = 0.0;
        self.state.cache_speed_bps = 0;
        self.est_fps = 0.0;
        self.container_fps = 0.0;
        self.raw_cache_duration = 0.0;
        self.raw_cache_time = 0.0;
        self.video_tracks.clear();
    }
}

struct AudioReloadHook {
    #[cfg(windows)]
    vt: Arc<MpvVtable>,
    live_handle: Mutex<Option<usize>>,
    auto_follow: AtomicBool,
    #[cfg(windows)]
    observed: Arc<Mutex<ObservedState>>,
    #[cfg(windows)]
    bg_ops: Arc<Mutex<std::collections::VecDeque<MpvBgOp>>>,
}

#[cfg(windows)]
static AUDIO_RELOAD_HOOKS: OnceLock<Mutex<Vec<Weak<AudioReloadHook>>>> = OnceLock::new();

#[cfg(windows)]
fn audio_reload_hooks() -> &'static Mutex<Vec<Weak<AudioReloadHook>>> {
    AUDIO_RELOAD_HOOKS.get_or_init(|| Mutex::new(Vec::new()))
}

#[cfg(windows)]
fn register_audio_reload_hook(hook: &Arc<AudioReloadHook>) {
    if let Ok(mut list) = audio_reload_hooks().lock() {
        list.retain(|w| w.strong_count() > 0);
        list.push(Arc::downgrade(hook));
    }
}

#[cfg(windows)]
fn live_audio_reload_hooks() -> Vec<Arc<AudioReloadHook>> {
    let Ok(mut list) = audio_reload_hooks().lock() else {
        return Vec::new();
    };
    list.retain(|w| w.strong_count() > 0);
    list.iter().filter_map(Weak::upgrade).collect()
}

/// Reloads audio output ONLY on `libmpv` instances that have actually fallen back to
/// `"null"` AO, so healthy WASAPI/Bluetooth streams are never interrupted by a spurious
/// `ao-reload` (which adds 1–5s of reconnect + `delaying audio start` silence).
#[cfg(windows)]
pub fn reload_null_audio_outputs_now(reason: &str) {
    reload_audio_outputs_inner(reason, false, true);
}

/// Immediately reloads WASAPI/audio output on active `libmpv` instances, bypassing the egui
/// UI frame loop so switching Windows output or waking from sleep recovers in <50ms even when
/// the window is unfocused, minimized, or hidden in the system tray.
#[cfg(windows)]
pub fn reload_auto_audio_outputs_now(reason: &str) {
    reload_audio_outputs_inner(reason, true, false);
}

/// Reloads audio output on ALL active `libmpv` instances (both `"auto"` and user-pinned
/// output devices) without overwriting pinned device selection. Used on system resume
/// and explicit `ao=null` recovery.
#[cfg(windows)]
pub fn reload_all_audio_outputs_now(reason: &str) {
    reload_audio_outputs_inner(reason, false, false);
}

#[cfg(windows)]
fn reload_audio_outputs_inner(reason: &str, auto_only: bool, only_if_null_ao: bool) {
    let hooks = live_audio_reload_hooks();
    let mut reloaded = 0usize;
    let Ok(ao_reload) = CString::new("ao-reload") else {
        return;
    };
    let Ok(prop_audio_dev) = CString::new("audio-device") else {
        return;
    };
    let Ok(val_auto) = CString::new("auto") else {
        return;
    };
    let cmd_ptrs: [*const c_char; 2] = [ao_reload.as_ptr(), std::ptr::null()];

    for hook in hooks {
        let is_auto = hook.auto_follow.load(Ordering::Acquire);
        if auto_only && !is_auto {
            continue;
        }
        if only_if_null_ao
            && !hook
                .observed
                .lock()
                .is_ok_and(|g| g.state.current_ao == "null")
        {
            continue;
        }
        if let Ok(guard) = hook.live_handle.lock() {
            if let Some(addr) = *guard {
                let handle = addr as *mut MpvHandle;
                unsafe {
                    if is_auto {
                        let mut val_ptr: *const c_char = val_auto.as_ptr();
                        (hook.vt.mpv_set_property_async)(
                            handle,
                            0,
                            prop_audio_dev.as_ptr(),
                            MPV_FORMAT_STRING,
                            (&mut val_ptr as *mut *const c_char) as *mut c_void,
                        );
                    }
                    (hook.vt.mpv_command_async)(handle, 0, cmd_ptrs.as_ptr());
                }
                if let Ok(mut q) = hook.bg_ops.lock() {
                    q.retain(|op| !matches!(op, MpvBgOp::RefreshAudioDevices));
                    q.push_back(MpvBgOp::RefreshAudioDevices);
                }
                unsafe {
                    (hook.vt.mpv_wakeup)(handle);
                }
                reloaded += 1;
            }
        }
    }
    if reloaded > 0 {
        log::info!("Audio output reload ({reason}) dispatched immediately to {reloaded} player(s)");
    }
}

/// Refreshes the cached `audio-device-list` on active players when devices are plugged/unplugged
/// without interrupting playback if the default output didn't change.
#[cfg(windows)]
pub fn refresh_all_audio_device_lists() {
    for hook in live_audio_reload_hooks() {
        if let Ok(guard) = hook.live_handle.lock() {
            if let Some(addr) = *guard {
                let handle = addr as *mut MpvHandle;
                if let Ok(mut q) = hook.bg_ops.lock() {
                    q.retain(|op| !matches!(op, MpvBgOp::RefreshAudioDevices));
                    q.push_back(MpvBgOp::RefreshAudioDevices);
                }
                unsafe {
                    (hook.vt.mpv_wakeup)(handle);
                }
            }
        }
    }
}

pub struct MpvPlayer {
    shared_d3d: bool,
    vt: Arc<MpvVtable>,
    handle: *mut MpvHandle,
    audio_hook: Arc<AudioReloadHook>,
    render: Arc<Mutex<Option<RenderContextHolder>>>,
    observed: Arc<Mutex<ObservedState>>,
    bg_ops: Arc<Mutex<std::collections::VecDeque<MpvBgOp>>>,
    last_seek_at: Mutex<Option<Instant>>,
    presented_frames: Arc<AtomicU64>,
    awaiting_start_file: Arc<AtomicBool>,
    file_loaded: Arc<AtomicBool>,
    video_dims_ready: Arc<AtomicBool>,
    fresh_frame_ready: Arc<AtomicBool>,
    load_generation: Arc<AtomicU64>,
    event_stop: Arc<AtomicBool>,
    event_thread: Option<std::thread::JoinHandle<()>>,
    amb_interval_ms: Arc<AtomicU64>,
    amb_snap: Arc<Mutex<Option<LiveAmbientSnapshot>>>,
    audio_only: bool,
    is_short: bool,
    video_enabled: AtomicBool,
    render_wake_enabled: Arc<AtomicBool>,
    selected_vid: AtomicI64,
    pub dll_path: PathBuf,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MpvMode {
    Video,
    Short,
    Preview,
    AudioOnly,
}

// SAFETY: handle calls are thread-safe in libmpv; render is behind a Mutex and used on the GL thread.
unsafe impl Send for MpvPlayer {}
unsafe impl Sync for MpvPlayer {}

unsafe extern "C" fn gl_get_proc_address(
    ctx: *mut c_void,
    name: *const c_char,
) -> *mut c_void {
    if ctx.is_null() || name.is_null() {
        return std::ptr::null_mut();
    }
    let fun = unsafe { &*(ctx as *const GlProcAddrFn) };
    let cname = unsafe { CStr::from_ptr(name) };
    fun(cname) as *mut c_void
}

// egui 0.37 schedules an extra settling pass for zero-delay requests.
// mpv already notifies us for each frame. A tiny positive delay wakes the
// window once without limiting video FPS or changing input/event repaints.
fn request_video_repaint(ctx: &egui::Context) {
    ctx.request_repaint_after(Duration::from_micros(1));
}

unsafe extern "C" fn on_mpv_render_update(ctx: *mut c_void) {
    // CRITICAL: libmpv invokes this callback while holding its internal vo_libmpv lock.
    // Never call egui_ctx.request_repaint() (which acquires epaint's RwLock / winit wake
    // callback) directly here — that causes an AB-BA deadlock / Windows "Not Responding"
    // freeze when the UI thread simultaneously calls mpv_render_context_render or resizes.
    // Only do a lock-free atomic store + Thread::unpark() to wake our coalescer thread.
    if ctx.is_null() {
        return;
    }
    let sig = unsafe { &*(ctx as *const RenderWakeSignal) };
    if sig.enabled.load(Ordering::Acquire) && !sig.dirty.swap(true, Ordering::AcqRel) {
        sig.thread.unpark();
    }
}

/// Whether yt-rust can fetch libmpv by itself (Windows x86_64 only). Elsewhere
/// libmpv comes from the system package manager.
pub const LIBMPV_AUTO_DOWNLOAD: bool = cfg!(all(windows, target_arch = "x86_64"));

/// Short, user-facing instructions for installing libmpv on platforms where
/// yt-rust cannot download it itself.
pub fn libmpv_install_hint() -> &'static str {
    if cfg!(windows) {
        "libmpv-2.dll not found. Place it beside yt-rust.exe, then restart yt-rust."
    } else if cfg!(target_os = "macos") {
        "libmpv not found. Install it with Homebrew (brew install mpv), then restart yt-rust."
    } else {
        "libmpv not found. Install it with your package manager (Arch: sudo pacman -S mpv, \
         Debian/Ubuntu: sudo apt install libmpv2, Fedora: sudo dnf install mpv-libs), then restart yt-rust."
    }
}

/// Directories searched for a system-installed libmpv on Linux/BSD, in order:
/// `LD_LIBRARY_PATH`, then the usual distro locations (including Debian multiarch).
#[cfg(all(unix, not(target_os = "macos")))]
fn linux_libmpv_dirs(ld_library_path: Option<&std::ffi::OsStr>) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = ld_library_path
        .map(|p| {
            std::env::split_paths(p)
                .filter(|d| !d.as_os_str().is_empty())
                .collect()
        })
        .unwrap_or_default();
    let arch = std::env::consts::ARCH;
    for d in [
        "/usr/lib".to_owned(),
        "/usr/lib64".to_owned(),
        "/usr/local/lib".to_owned(),
        "/usr/local/lib64".to_owned(),
        format!("/usr/lib/{arch}-linux-gnu"),
        "/lib".to_owned(),
        "/lib64".to_owned(),
        format!("/lib/{arch}-linux-gnu"),
    ] {
        dirs.push(PathBuf::from(d));
    }
    dirs
}

/// First `dir/name` that is a file (symlinks followed), trying names in order per directory.
#[cfg(all(unix, not(target_os = "macos")))]
fn find_in_dirs(names: &[&str], dirs: &[PathBuf]) -> Option<PathBuf> {
    for dir in dirs {
        for n in names {
            let p = dir.join(n);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

/// Last resort: let the dynamic linker resolve the bare soname (ld.so.cache,
/// RPATH, Nix/Flatpak runtimes, ...). Returns the soname if it loads.
#[cfg(all(unix, not(target_os = "macos")))]
fn dlopen_probe(names: &[&str]) -> Option<PathBuf> {
    for n in names {
        // SAFETY: only probes whether the library can be opened; it is dropped immediately.
        if unsafe { Library::new(n) }.is_ok() {
            return Some(PathBuf::from(n));
        }
    }
    None
}

/// System libmpv lookup for Linux/BSD. `find_libmpv` runs every UI frame in
/// some places, so a hit is cached for the process and a miss for 5 seconds.
#[cfg(all(unix, not(target_os = "macos")))]
fn system_libmpv(names: &[&str]) -> Option<PathBuf> {
    static CACHE: Mutex<Option<(Instant, Option<PathBuf>)>> = Mutex::new(None);
    let mut guard = CACHE.lock().ok()?;
    if let Some((at, found)) = guard.as_ref() {
        if found.is_some() || at.elapsed() < Duration::from_secs(5) {
            return found.clone();
        }
    }
    let dirs = linux_libmpv_dirs(std::env::var_os("LD_LIBRARY_PATH").as_deref());
    let found = find_in_dirs(names, &dirs).or_else(|| dlopen_probe(names));
    *guard = Some((Instant::now(), found.clone()));
    found
}

pub fn find_libmpv(data_dir: &Path) -> Option<PathBuf> {
    #[cfg(windows)]
    let names = ["libmpv-2.dll", "mpv-2.dll", "mpv-1.dll"];
    #[cfg(target_os = "macos")]
    let names = ["libmpv.2.dylib", "libmpv.dylib"];
    #[cfg(all(unix, not(target_os = "macos")))]
    let names = ["libmpv.so.2", "libmpv.so"];

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for n in names {
                let p = dir.join(n);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    for n in names {
        let p = data_dir.join(n);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            for n in names {
                let p = dir.join(n);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        for dir in ["/opt/homebrew/lib", "/usr/local/lib", "/opt/local/lib"] {
            let base = Path::new(dir);
            for n in names {
                let p = base.join(n);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(p) = system_libmpv(&names) {
            return Some(p);
        }
    }
    None
}

impl MpvPlayer {
    pub fn new(
        data_dir: &Path,
        get_proc_address: GlProcAddrFn,
        egui_ctx: egui::Context,
    ) -> anyhow::Result<Self> {
        Self::new_inner(data_dir, Some((get_proc_address, egui_ctx)), MpvMode::Video)
    }

    /// Creates a compact OpenGL `libmpv` instance tuned for vertical Shorts (15–60s clips):
    /// smaller demuxer buffer (`10MiB`/`2MiB`), `20s` readahead, and `2` software decode threads.
    pub fn new_short(
        data_dir: &Path,
        get_proc_address: GlProcAddrFn,
        egui_ctx: egui::Context,
    ) -> anyhow::Result<Self> {
        Self::new_inner(data_dir, Some((get_proc_address, egui_ctx)), MpvMode::Short)
    }

    pub fn new_preview(
        data_dir: &Path,
        get_proc_address: GlProcAddrFn,
        egui_ctx: egui::Context,
    ) -> anyhow::Result<Self> {
        Self::new_inner(data_dir, Some((get_proc_address, egui_ctx)), MpvMode::Preview)
    }

    /// Creates a lightweight headless `libmpv` instance (`vo=null`, `vid=no`, tiny demuxer cache,
    /// zero OpenGL render context/FBO allocations) for Audio-Only playback.
    pub fn new_audio_only(data_dir: &Path) -> anyhow::Result<Self> {
        Self::new_inner(data_dir, None, MpvMode::AudioOnly)
    }

    #[cfg(windows)]
    pub fn renderer_label(&self, native_window: bool) -> &'static str {
        if self.audio_only {
            "—"
        } else if native_window {
            "D3D11 (gpu-next)"
        } else if self.shared_d3d {
            "D3D11 shared"
        } else {
            "OpenGL"
        }
    }

    #[cfg(windows)]
    pub fn shared_failed(&self) -> bool {
        self.shared_d3d && DISABLE_SHARED.load(Ordering::Acquire)
            && self.render.try_lock().is_ok_and(|r| {
                r.as_ref().and_then(|ctx| ctx.bridge.as_ref()).is_some_and(|b| b.failed)
            })
    }

    pub fn is_audio_only(&self) -> bool {
        self.audio_only
    }

    fn new_inner(
        data_dir: &Path,
        gl_init: Option<(GlProcAddrFn, egui::Context)>,
        mode: MpvMode,
    ) -> anyhow::Result<Self> {
        let _phase = crate::diag::UiPhaseGuard::enter(crate::diag::UiPhase::MpvCreate, 600);
        let mode_name = match mode {
            MpvMode::Video => "video",
            MpvMode::Short => "short",
            MpvMode::Preview => "preview",
            MpvMode::AudioOnly => "audio_only",
        };
        log::info!("Initializing libmpv instance (mode={mode_name})");
        let dll_path = find_libmpv(data_dir)
            .ok_or_else(|| anyhow::anyhow!(if LIBMPV_AUTO_DOWNLOAD {
                "libmpv-2.dll not found".to_owned()
            } else {
                libmpv_install_hint().to_owned()
            }))?;
        let vt = Arc::new(MpvVtable::load(&dll_path)?);
        let is_preview = mode == MpvMode::Preview;
        let is_audio_only = mode == MpvMode::AudioOnly;

        unsafe {
            let handle = (vt.mpv_create)();
            anyhow::ensure!(!handle.is_null(), "mpv_create returned null");

            let set_opt = |k: &str, v: &str| {
                if let (Ok(ck), Ok(cv)) = (CString::new(k), CString::new(v)) {
                    (vt.mpv_set_option_string)(handle, ck.as_ptr(), cv.as_ptr());
                }
            };
            #[cfg(windows)]
            {
                set_opt("ao", "wasapi,null");
                // Use mpv's 200ms WASAPI buffer so backward seeks and A-V resyncs don't underrun audio.
                set_opt("audio-buffer", "0.2");
            }
            set_opt("audio-fallback-to-null", "yes");
            set_opt("ytdl", "no");
            set_opt("keep-open", "yes");
            set_opt("idle", "yes");
            set_opt("osc", "no");
            set_opt("input-default-bindings", "no");
            set_opt("input-vo-keyboard", "no");
            set_opt("osd-level", "0");
            set_opt("sub-auto", "no");
            set_opt("hr-seek", "yes");
            set_opt("force-seekable", "yes");
            set_opt("video-sync", "audio");
            set_opt("framedrop", "vo");
            set_opt("cache", "yes");
            if is_audio_only {
                set_opt("vo", "null");
                set_opt("vid", "no");
                set_opt("video", "no");
                set_opt("demuxer-max-bytes", "4MiB");
                set_opt("demuxer-max-back-bytes", "1MiB");
                set_opt("demuxer-readahead-secs", "30");
                set_opt("cache-pause-wait", "0.6");
            } else {
                set_opt("vo", "libmpv");
                // Pair nonblocking render with audio-clock scheduling at presentation time.
                set_opt("video-timing-offset", "0");
                set_opt("secondary-sub-pos", "10");
                // Use auto-copy hardware decode for H.264/HEVC/VP9/AV1 (GPU stall watchdog automatically falls back to SW if a driver wedges).
                set_opt("hwdec", "auto-copy");
                set_opt("hwdec-codecs", "h264,hevc,vp9,av1");
                // Disable FFmpeg direct-rendering and OpenGL PBO upload which can crash libmpv/drivers on codec or format changes.
                set_opt("vd-lavc-dr", "no");
                set_opt("opengl-pbo", "no");
                // Lightweight GPU scaling & 8-bit intermediate FBOs cut GPU shader load and VRAM substantially.
                // Linear-light downscaling into an 8-bit FBO quantizes dark tones to a coarse linear grid,
                // causing visible color banding/posterization when tiled; scale in gamma space instead.
                set_opt("scale", "bilinear");
                set_opt("cscale", "bilinear");
                set_opt("dscale", "bilinear");
                set_opt("dither-depth", "no");
                set_opt("linear-downscaling", "no");
                set_opt("fbo-format", "rgba8");
                set_opt("screenshot-format", "png");
                if is_preview {
                    set_opt("vd-lavc-threads", "2");
                    set_opt("demuxer-max-bytes", "4MiB");
                    set_opt("demuxer-max-back-bytes", "512KiB");
                    set_opt("demuxer-readahead-secs", "6");
                    set_opt("demuxer-donate-buffer", "no");
                    set_opt("cache-pause-wait", "0.5");
                    set_opt("loop-file", "inf");
                    set_opt("mute", "yes");
                } else if mode == MpvMode::Short {
                    set_opt("vd-lavc-threads", "2");
                    set_opt("demuxer-max-bytes", "4MiB");
                    set_opt("demuxer-max-back-bytes", "512KiB");
                    set_opt("demuxer-readahead-secs", "10");
                    set_opt("demuxer-donate-buffer", "no");
                    set_opt("cache-pause-wait", "0.25");
                } else {
                    // Cap software decoder threads so VP9/AV1 frame queues don't allocate 12-16+ full YUV frames in RAM,
                    // while keeping enough threads to decode long GOPs quickly on seeks.
                    set_opt("vd-lavc-threads", "6");
                    set_opt("demuxer-max-bytes", "24MiB");
                    set_opt("demuxer-max-back-bytes", "16MiB");
                    set_opt("demuxer-readahead-secs", "30");
                    set_opt("demuxer-donate-buffer", "yes");
                    set_opt("cache-pause-wait", "1.0");
                }
            }
            set_opt("network-timeout", "15");
            set_opt(
                "stream-lavf-o",
                "reconnect=1,reconnect_streamed=1,reconnect_delay_max=5",
            );
            set_opt("user-agent", crate::innertube::WEB_UA);
            set_opt("referrer", "https://www.youtube.com/");
            set_opt("terminal", "no");
            if !is_preview {
                let log_name = if mode == MpvMode::Short {
                    "mpv-shorts.log"
                } else {
                    "mpv.log"
                };
                if let Some(log_str) = data_dir.join(log_name).to_str() {
                    set_opt("log-file", log_str);
                }
                set_opt("msg-level", "all=warn,cplayer=info,vo=info,vd=info,ao=info");
            } else {
                set_opt("msg-level", "all=warn");
            }

            let rc = (vt.mpv_initialize)(handle);
            if rc < 0 {
                (vt.mpv_terminate_destroy)(handle);
                anyhow::bail!("mpv_initialize failed with code {rc}");
            }

            for (idx, (prop, fmt)) in OBSERVED_PROPS.iter().enumerate() {
                if let Ok(cname) = CString::new(*prop) {
                    (vt.mpv_observe_property)(handle, idx as u64, cname.as_ptr(), *fmt);
                }
            }

            let initial = ObservedState::default();
            let decoder_epoch = initial.decoder_epoch.clone();
            let observed = Arc::new(Mutex::new(initial));
            let bg_ops = Arc::new(Mutex::new(std::collections::VecDeque::new()));
            let presented_frames = Arc::new(AtomicU64::new(0));
            let awaiting_start_file = Arc::new(AtomicBool::new(false));
            let file_loaded = Arc::new(AtomicBool::new(false));
            let video_dims_ready = Arc::new(AtomicBool::new(false));
            let fresh_frame_ready = Arc::new(AtomicBool::new(false));
            let load_generation = Arc::new(AtomicU64::new(0));
            let event_stop = Arc::new(AtomicBool::new(false));
            let amb_interval_ms = Arc::new(AtomicU64::new(0));
            let amb_snap = Arc::new(Mutex::new(None));

            let wake_for_events = gl_init.as_ref().map(|(_, ctx)| ctx.clone());
            let event_thread = spawn_mpv_event_thread(
                vt.clone(),
                handle as usize,
                observed.clone(),
                bg_ops.clone(),
                awaiting_start_file.clone(),
                file_loaded.clone(),
                video_dims_ready.clone(),
                fresh_frame_ready.clone(),
                event_stop.clone(),
                wake_for_events,
                !is_preview,
                !is_audio_only,
            );

            let audio_hook = Arc::new(AudioReloadHook {
                #[cfg(windows)]
                vt: vt.clone(),
                live_handle: Mutex::new(Some(handle as usize)),
                auto_follow: AtomicBool::new(true),
                #[cfg(windows)]
                observed: observed.clone(),
                #[cfg(windows)]
                bg_ops: bg_ops.clone(),
            });
            #[cfg(windows)]
            if !is_preview {
                register_audio_reload_hook(&audio_hook);
            }

            if is_audio_only {
                return Ok(Self {
                    shared_d3d: false,
                    vt,
                    handle,
                    audio_hook,
                    render: Arc::new(Mutex::new(None)),
                    observed,
                    bg_ops,
                    last_seek_at: Mutex::new(None),
                    presented_frames,
                    awaiting_start_file,
                    file_loaded,
                    video_dims_ready,
                    fresh_frame_ready,
                    load_generation,
                    event_stop,
                    event_thread,
                    amb_interval_ms,
                    amb_snap,
                    audio_only: true,
                    is_short: false,
                    video_enabled: AtomicBool::new(false),
                    render_wake_enabled: Arc::new(AtomicBool::new(false)),
                    selected_vid: AtomicI64::new(0),
                    dll_path,
                });
            }

            let (get_proc_address, egui_ctx) =
                gl_init.ok_or_else(|| anyhow::anyhow!("OpenGL init params missing"))?;
            let proc_box = Box::into_raw(Box::new(get_proc_address));
            let wake_dirty = Arc::new(AtomicBool::new(false));
            let wake_enabled = Arc::new(AtomicBool::new(true));
            let wake_stop = Arc::new(AtomicBool::new(false));
            let wd = wake_dirty.clone();
            let ws = wake_stop.clone();
            let wake_egui = egui_ctx.clone();
            let wake_jh = match std::thread::Builder::new()
                .name("yt-rust-mpv-wake".into())
                .spawn(move || {
                    while !ws.load(Ordering::Acquire) {
                        if wd.swap(false, Ordering::AcqRel) {
                            request_video_repaint(&wake_egui);
                        }
                        if !wd.load(Ordering::Acquire) && !ws.load(Ordering::Acquire) {
                            std::thread::park();
                        }
                    }
                }) {
                Ok(jh) => jh,
                Err(e) => {
                    if let Ok(mut lh) = audio_hook.live_handle.lock() {
                        *lh = None;
                    }
                    drop(Box::from_raw(proc_box));
                    event_stop.store(true, Ordering::Release);
                    (vt.mpv_wakeup)(handle);
                    if let Some(th) = event_thread {
                        let _ = th.join();
                    }
                    (vt.mpv_terminate_destroy)(handle);
                    anyhow::bail!("spawn mpv wake thread: {e}");
                }
            };
            let wake_sig = RenderWakeSignal {
                dirty: wake_dirty,
                enabled: wake_enabled.clone(),
                stop: wake_stop,
                thread: wake_jh.thread().clone(),
                join_handle: Some(wake_jh),
            };
            let wake_box = Box::into_raw(Box::new(wake_sig));

            let api_type = CString::new("opengl").unwrap();
            let mut init_params = MpvOpenglInitParams {
                get_proc_address: gl_get_proc_address,
                get_proc_address_ctx: proc_box as *mut c_void,
            };
            let mut params = [
                MpvRenderParam {
                    type_: MPV_RENDER_PARAM_API_TYPE,
                    data: api_type.as_ptr() as *mut c_void,
                },
                MpvRenderParam {
                    type_: MPV_RENDER_PARAM_OPENGL_INIT_PARAMS,
                    data: (&mut init_params as *mut MpvOpenglInitParams) as *mut c_void,
                },
                MpvRenderParam {
                    type_: MPV_RENDER_PARAM_INVALID,
                    data: std::ptr::null_mut(),
                },
            ];

            let mut render_ctx: *mut MpvRenderContext = std::ptr::null_mut();
            #[cfg(windows)]
            let bridge = if mode == MpvMode::Video
                && !DISABLE_SHARED.load(Ordering::Acquire)
            {
                match d3d11::Bridge::create(&*proc_box, &vt, handle) {
                    Ok((bridge, raw)) => {
                        render_ctx = raw;
                        log::info!("D3D11 shared renderer initialized");
                        Some(bridge)
                    }
                    Err(err) => {
                        log::warn!("D3D11 shared unavailable, using OpenGL: {err}");
                        DISABLE_SHARED.store(true, Ordering::Release);
                        None
                    }
                }
            } else {
                None
            };
            #[cfg(windows)]
            let shared_d3d = bridge.is_some();
            #[cfg(not(windows))]
            let shared_d3d = false;
            let rrc = if shared_d3d {
                0
            } else {
                (vt.mpv_render_context_create)(&mut render_ctx, handle, params.as_mut_ptr())
            };
            if rrc < 0 || render_ctx.is_null() {
                if let Ok(mut lh) = audio_hook.live_handle.lock() {
                    *lh = None;
                }
                drop(Box::from_raw(proc_box));
                let mut sig = Box::from_raw(wake_box);
                sig.stop.store(true, Ordering::Release);
                sig.thread.unpark();
                if let Some(jh) = sig.join_handle.take() {
                    let _ = jh.join();
                }
                event_stop.store(true, Ordering::Release);
                (vt.mpv_wakeup)(handle);
                if let Some(th) = event_thread {
                    let _ = th.join();
                }
                (vt.mpv_terminate_destroy)(handle);
                anyhow::bail!("mpv_render_context_create failed with code {rrc}");
            }

            (vt.mpv_render_context_set_update_callback)(
                render_ctx,
                Some(on_mpv_render_update),
                wake_box as *mut c_void,
            );

            Ok(Self {
                shared_d3d,
                vt: vt.clone(),
                handle,
                audio_hook,
                render: Arc::new(Mutex::new(Some(RenderContextHolder {
                    #[cfg(windows)]
                    bridge,
                    vt,
                    render_ctx,
                    surface: None,
                    rounded_shader: RoundedShaderState::Uninitialized,
                    amb_surface: None,
                    amb_interval_ms: amb_interval_ms.clone(),
                    render_stats: RenderStats::default(),
                    decoder_epoch,
                    observed: observed.clone(),
                    amb_last_sample: None,
                    amb_generation: 0,
                    amb_smooth: Box::new([[0.0; 3]; AMB_GRID_W * AMB_GRID_H]),
                    amb_snap: amb_snap.clone(),
                    presented_frames: presented_frames.clone(),
                    file_loaded: file_loaded.clone(),
                    video_dims_ready: video_dims_ready.clone(),
                    fresh_frame_ready: fresh_frame_ready.clone(),
                    load_generation: load_generation.clone(),
                    cleared_generation: 0,
                    _proc_box: proc_box,
                    _wake_box: wake_box,
                }))),
                observed,
                bg_ops,
                last_seek_at: Mutex::new(None),
                presented_frames,
                awaiting_start_file,
                file_loaded,
                video_dims_ready,
                fresh_frame_ready,
                load_generation,
                event_stop,
                event_thread,
                amb_interval_ms,
                amb_snap,
                audio_only: false,
                is_short: mode == MpvMode::Short,
                video_enabled: AtomicBool::new(true),
                render_wake_enabled: wake_enabled,
                selected_vid: AtomicI64::new(0),
                dll_path,
            })
        }
    }

    pub fn load_stream(&self, video_url: &str, audio_url: Option<&str>, start_at: Option<f64>) {
        self.awaiting_start_file.store(true, Ordering::Release);
        self.file_loaded.store(false, Ordering::Release);
        self.video_dims_ready.store(false, Ordering::Release);
        self.fresh_frame_ready.store(false, Ordering::Release);
        self.load_generation.fetch_add(1, Ordering::AcqRel);
        if let Ok(mut obs) = self.observed.lock() {
            obs.reset_for_load(start_at);
        }
        // Clear previous external audio and subtitles before atomically replacing playback.
        // Do NOT queue an async `stop` before `loadfile ... replace`: `stop` emits an
        // async `idle-active=1` event after `reset_for_load()`, racing the new load and
        // triggering false start-stall/403 recoveries when switching videos or streams.
        self.set_property_str("audio-files", "");
        self.set_property_str("sub-files", "");
        self.set_property_str("sub-visibility", "no");
        let want_vid = !self.audio_only;
        self.video_enabled.store(want_vid, Ordering::Release);
        self.selected_vid.store(0, Ordering::Release);
        self.set_property_str("vid", if want_vid { "auto" } else { "no" });
        if let Some(start) = start_at {
            self.set_property_str("start", &format!("{:.2}", start.max(0.0)));
        } else {
            self.set_property_str("start", "none");
        }
        if let Some(audio) = audio_url {
            // `audio-files` is a path list: libmpv splits a plain string on ':' on Unix
            // (';' on Windows), which tears `http://127.0.0.1:PORT/...` into pieces and
            // leaves the video silent. `change-list ... append` adds one item unsplit.
            #[cfg(windows)]
            self.set_property_str("audio-files", audio);
            #[cfg(not(windows))]
            self.command(&["change-list", "audio-files", "append", audio]);
        }
        self.command(&["loadfile", video_url, "replace"]);
        self.set_paused(false);
    }

    pub fn has_fresh_frame(&self) -> bool {
        self.fresh_frame_ready.load(Ordering::Acquire)
            || self.observed.try_lock().is_ok_and(|g| g.state.native_window && g.state.video_h > 0)
    }

    pub fn presented_frames(&self) -> u64 {
        self.presented_frames.load(Ordering::Relaxed)
    }

    pub fn set_hls_bitrate(&self, max_bps: Option<u64>) {
        match max_bps {
            Some(bps) if bps > 0 => self.set_property_str("hls-bitrate", &bps.to_string()),
            _ => self.set_property_str("hls-bitrate", "max"),
        }
    }

    pub fn set_live_stream_tuning(&self, is_live: bool) {
        if is_live {
            self.set_property_str("demuxer-readahead-secs", "15");
            self.set_property_str("cache-pause-wait", "0.5");
            self.set_property_str("demuxer-lavf-o", "live_start_index=-2");
        } else if self.is_short {
            self.set_property_str("demuxer-readahead-secs", "10");
            self.set_property_str("cache-pause-wait", "0.25");
            self.set_property_str("demuxer-lavf-o", "");
        } else {
            self.set_property_str(
                "demuxer-readahead-secs",
                if self.audio_only { "25" } else { "30" },
            );
            self.set_property_str(
                "cache-pause-wait",
                if self.audio_only { "0.45" } else { "1.0" },
            );
            self.set_property_str("demuxer-lavf-o", "");
        }
    }

    pub fn set_vid(&self, id: Option<i64>) {
        self.selected_vid.store(id.unwrap_or(0), Ordering::Release);
        if self.audio_only || !self.video_enabled.load(Ordering::Acquire) {
            self.set_property_str("vid", "no");
            return;
        }
        match id {
            Some(vid) => self.set_property_str("vid", &vid.to_string()),
            None => self.set_property_str("vid", "auto"),
        }
    }

    pub fn is_video_enabled(&self) -> bool {
        self.video_enabled.load(Ordering::Acquire)
    }

    /// Gates UI frame repaint notifications when this player is hidden in a background tab.
    pub fn set_render_wake_enabled(&self, enabled: bool) {
        self.render_wake_enabled.store(enabled, Ordering::Release);
    }

    pub fn set_video_enabled(&self, enabled: bool) {
        let on = enabled && !self.audio_only;
        if self.video_enabled.swap(on, Ordering::AcqRel) == on {
            return;
        }
        if on {
            let vid_id = self.selected_vid.load(Ordering::Acquire);
            let vid_val = if vid_id > 0 {
                vid_id.to_string()
            } else {
                "auto".to_owned()
            };
            // Setting `vid` triggers mpv's internal exact `refresh seek` (`hr-seek=yes`) without
            // jumping video backwards to a previous keyframe. Never follow with
            // `seek 0 relative+keyframes`: keyframe seeks place video 2–10s behind external
            // `audio-files`, causing mpv's `delaying audio start` to mute audio for seconds!
            self.set_property_str("vid", &vid_val);
        } else {
            self.set_property_str("vid", "no");
        }
    }

    pub fn reload_audio_device(&self, device: &str) {
        let dev = if device.trim().is_empty() {
            "auto"
        } else {
            device.trim()
        };
        self.audio_hook
            .auto_follow
            .store(dev == "auto", Ordering::Release);
        self.set_property_str("audio-device", dev);
        self.command(&["ao-reload"]);
        self.push_bg_op(MpvBgOp::RefreshAudioDevices);
    }

    pub fn audio_devices(&self) -> Vec<(String, String)> {
        self.observed
            .lock()
            .map(|g| g.audio_devices.clone())
            .unwrap_or_default()
    }

    pub fn set_audio_filters_with_loudness(
        &self,
        loudnorm: bool,
        eq: crate::model::EqPreset,
        tuning: AudioTuning,
        loudness_db: Option<f64>,
    ) {
        self.set_property_str("af", &tuned_filters(loudnorm, eq, loudness_db, tuning));
    }

    pub fn set_aspect_mode(&self, mode: crate::model::AspectMode) {
        use crate::model::AspectMode;
        let (keepaspect, panscan, zoom) = match mode {
            AspectMode::Original => ("yes", "0.0", "0.0"),
            AspectMode::ZoomFill => ("yes", "1.0", "0.0"),
            AspectMode::Stretch => ("no", "0.0", "0.0"),
            AspectMode::Wide18x9 => ("yes", "0.0", "0.17"),
            AspectMode::Wide21x9 => ("yes", "0.0", "0.427"),
            AspectMode::SuperWide32x9 => ("yes", "0.0", "1.0"),
        };
        self.set_property_str("keepaspect", keepaspect);
        self.set_property_str("panscan", panscan);
        self.set_property_str("video-zoom", zoom);
    }

    pub fn video_tracks(&self) -> Vec<MpvVideoTrack> {
        self.observed
            .lock()
            .map(|g| g.video_tracks.clone())
            .unwrap_or_default()
    }

    pub fn set_dual_subtitles(&self, primary_url: Option<&str>, secondary_url: Option<&str>) {
        // Dispatch to the background mpv event thread so synchronous `sub-add` / `track-list`
        // queries never block or deadlock the UI / OpenGL render thread during stream loads.
        self.push_bg_op(MpvBgOp::SetDualSubtitles {
            primary: primary_url.map(str::to_owned),
            secondary: secondary_url.map(str::to_owned),
        });
    }

    pub fn set_subtitle_style(&self, font_size: u32, bg_opacity: f32) {
        self.set_dual_subtitle_style(
            font_size,
            bg_opacity,
            crate::model::SubtitleColorPreset::White,
            font_size.saturating_sub(6).max(20),
            bg_opacity,
            crate::model::SubtitleColorPreset::Yellow,
        );
    }

    pub fn set_dual_subtitle_style(
        &self,
        font_size: u32,
        bg_opacity: f32,
        color: crate::model::SubtitleColorPreset,
        sec_font_size: u32,
        sec_bg_opacity: f32,
        sec_color: crate::model::SubtitleColorPreset,
    ) {
        let size = font_size.clamp(18, 96);
        self.set_property_str("sub-font-size", &size.to_string());
        self.set_property_str("sub-color", color.mpv_hex());
        self.set_property_str("sub-back-color", &format_mpv_sub_back_color(bg_opacity));
        self.set_property_str(
            "sub-border-size",
            if bg_opacity > 0.05 { "1.5" } else { "2.8" },
        );

        let sec_size = sec_font_size.clamp(18, 96);
        self.set_property_str("secondary-sub-pos", "10");
        self.set_property_str("secondary-sub-font-size", &sec_size.to_string());
        self.set_property_str("secondary-sub-color", sec_color.mpv_hex());
        self.set_property_str(
            "secondary-sub-back-color",
            &format_mpv_sub_back_color(sec_bg_opacity),
        );
        self.set_property_str(
            "secondary-sub-border-size",
            if sec_bg_opacity > 0.05 { "1.5" } else { "2.8" },
        );
    }

    pub fn frame_step(&self) {
        self.command(&["frame-step"]);
    }

    pub fn frame_back_step(&self) {
        self.command(&["frame-back-step"]);
    }

    pub fn set_ab_loop(&self, a: Option<f64>, b: Option<f64>) {
        let a_str = a.map_or_else(|| "no".to_owned(), |v| format!("{:.3}", v.max(0.0)));
        let b_str = b.map_or_else(|| "no".to_owned(), |v| format!("{:.3}", v.max(0.0)));
        self.set_property_str("ab-loop-a", &a_str);
        self.set_property_str("ab-loop-b", &b_str);
    }

    pub fn stop(&self) {
        self.awaiting_start_file.store(false, Ordering::Release);
        self.file_loaded.store(false, Ordering::Release);
        self.video_dims_ready.store(false, Ordering::Release);
        self.fresh_frame_ready.store(false, Ordering::Release);
        self.load_generation.fetch_add(1, Ordering::AcqRel);
        if let Ok(mut obs) = self.observed.lock() {
            obs.reset_for_load(None);
            obs.state.idle = true;
            obs.state.paused = true;
        }
        self.set_paused(true);
        self.command(&["stop"]);
    }

    pub fn set_paused(&self, paused: bool) {
        let mut flag: c_int = if paused { 1 } else { 0 };
        self.set_property("pause", MPV_FORMAT_FLAG, (&mut flag as *mut c_int) as *mut c_void);
    }

    pub fn toggle_pause(&self) {
        self.command(&["cycle", "pause"]);
    }

    pub fn seek_abs(&self, secs: f64) {
        if let Ok(mut g) = self.last_seek_at.lock() {
            *g = Some(Instant::now());
        }
        let s = format!("{:.3}", secs.max(0.0));
        self.command(&["seek", &s, "absolute"]);
    }

    /// Keyframe-aligned absolute seek for Auto-Cut / AI Cut jumps so `hr-seek=yes`
    /// never stalls video decoding across a long GOP while audio already plays ahead.
    pub fn seek_abs_keyframe(&self, secs: f64) {
        if let Ok(mut g) = self.last_seek_at.lock() {
            *g = Some(Instant::now());
        }
        let s = format!("{:.3}", secs.max(0.0));
        self.command(&["seek", &s, "absolute+keyframes"]);
    }

    /// Keyframe-aligned seek used when jumping to the live edge so `hr-seek=yes`
    /// never stalls decoding at the unbuffered tip of a live HLS playlist.
    pub fn seek_live_edge(&self, secs: f64) {
        if let Ok(mut g) = self.last_seek_at.lock() {
            *g = Some(Instant::now());
        }
        let s = format!("{:.3}", secs.max(0.0));
        self.command(&["seek", &s, "absolute+keyframes"]);
    }

    pub fn seek_rel(&self, delta: f64) {
        if let Ok(mut g) = self.last_seek_at.lock() {
            *g = Some(Instant::now());
        }
        let s = format!("{delta:+.3}");
        // Always use exact (`hr-seek=yes`) relative seeks instead of `relative+keyframes`:
        // keyframe seeks snap video 2–10s behind external DASH `audio-files`, triggering
        // mpv's `delaying audio start` and muting audio for seconds on rapid arrow-key rewinds.
        // Rapid arrow-key repeats are coalesced in `handle_shortcuts` so we avoid hr-seek pileups.
        self.command(&["seek", &s, "relative"]);
    }

    pub fn recently_seeked(&self, window: Duration) -> bool {
        self.last_seek_at
            .lock()
            .ok()
            .and_then(|g| *g)
            .is_some_and(|t| t.elapsed() < window)
    }

    pub fn set_volume(&self, volume_0_100: f64) {
        let mut val: c_double = volume_0_100.clamp(0.0, 150.0);
        self.set_property(
            "volume",
            MPV_FORMAT_DOUBLE,
            (&mut val as *mut c_double) as *mut c_void,
        );
    }

    pub fn set_mute(&self, muted: bool) {
        let mut flag: c_int = if muted { 1 } else { 0 };
        self.set_property("mute", MPV_FORMAT_FLAG, (&mut flag as *mut c_int) as *mut c_void);
    }

    pub fn set_speed(&self, speed: f64) {
        let mut val: c_double = speed.clamp(0.25, 4.0);
        self.set_property(
            "speed",
            MPV_FORMAT_DOUBLE,
            (&mut val as *mut c_double) as *mut c_void,
        );
    }

    pub fn is_short(&self) -> bool {
        self.is_short
    }

    pub fn set_loop_file(&self, looped: bool) {
        self.set_property_str("loop-file", if looped { "inf" } else { "no" });
    }

    pub fn set_native_window(&self, enable: bool) {
        if cfg!(windows) && !self.is_short && !self.audio_only {
            let decoder = embedded_decoder(self.shared_d3d, crate::model::HwdecMode::AutoCopy);
            self.push_bg_op(MpvBgOp::NativeWindow(enable, decoder));
        }
    }

    pub fn set_hwdec(&self, mode: crate::model::HwdecMode) {
        let decoder = embedded_decoder(self.shared_d3d, mode);
        if let Ok(mut state) = self.observed.lock() {
            state.requested_decoder = Some(mode);
        }
        log::info!("Decoder request {mode:?} with shared_d3d={} candidates={decoder}", self.shared_d3d);
        if self.poll_state().native_window {
            if mode == crate::model::HwdecMode::AutoCopy {
                return;
            }
            self.push_bg_op(MpvBgOp::NativeWindow(false, decoder));
            return;
        }
        self.set_property_str("hwdec", decoder);
    }

    pub fn set_cache_pause_wait(&self, secs: f64) {
        self.set_property_str("cache-pause-wait", &format!("{secs:.2}"));
    }

    /// Trigger libmpv `screenshot-to-file` asynchronously and return the temp file path immediately
    /// without blocking the UI thread.
    pub fn start_screenshot_to_file(&self, temp_dir: &Path) -> anyhow::Result<std::path::PathBuf> {
        std::fs::create_dir_all(temp_dir)?;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let tmp_path = temp_dir.join(format!("yt_rust_shot_{stamp}.png"));
        let path_str = tmp_path
            .to_str()
            .ok_or_else(|| anyhow::anyhow!("Invalid screenshot temp path"))?;
        self.set_property_str("screenshot-format", "png");
        self.command(&["screenshot-to-file", path_str, "video"]);
        Ok(tmp_path)
    }

    /// Returns the latest playback state pushed by the background `mpv-events` thread.
    /// Zero FFI calls or libmpv lock waits on the UI thread.
    pub fn poll_state(&self) -> PlaybackState {
        self.observed
            .lock()
            .map(|g| g.state.clone())
            .unwrap_or_default()
    }

    pub fn render_handle(&self) -> MpvRenderHandle {
        MpvRenderHandle(self.render.clone())
    }

    pub fn paint_callback(&self, rect: egui::Rect) -> egui::PaintCallback {
        self.render_handle().paint_callback(rect)
    }

    pub fn paint_callback_rounded(
        &self,
        rect: egui::Rect,
        top_radius: f32,
        bottom_radius: f32,
    ) -> egui::PaintCallback {
        self.render_handle()
            .paint_callback_rounded(rect, top_radius, bottom_radius)
    }

    pub fn set_ambient_capture(&self, enabled: bool) {
        self.set_ambient_interval(if enabled { 66 } else { 0 });
    }

    pub fn set_tab_ambient_capture(&self, enabled: bool) {
        self.set_ambient_interval(if enabled { 250 } else { 0 });
    }

    fn set_ambient_interval(&self, millis: u64) {
        let prev = self.amb_interval_ms.swap(millis, Ordering::Relaxed);
        if millis == 0 && prev != 0 {
            if let Ok(mut g) = self.amb_snap.lock() {
                *g = None;
            }
        }
    }

    pub fn live_ambient_snapshot(&self) -> Option<LiveAmbientSnapshot> {
        self.amb_snap.lock().ok().and_then(|g| g.clone())
    }

    pub fn destroy_gl(&self, gl: Option<&glow::Context>) {
        let _phase = crate::diag::UiPhaseGuard::enter(crate::diag::UiPhase::MpvGlDestroy, 150);
        if let Ok(mut guard) = self.render.lock() {
            if let Some(mut ctx) = guard.take() {
                unsafe {
                    if let (Some(gl), Some(surf)) = (gl, ctx.surface.take()) {
                        gl.delete_framebuffer(surf.fbo);
                        gl.delete_texture(surf.tex);
                    }
                    if let (Some(gl), RoundedShaderState::Ready(sh)) = (
                        gl,
                        std::mem::replace(&mut ctx.rounded_shader, RoundedShaderState::Failed),
                    ) {
                        gl.delete_program(sh.program);
                        gl.delete_vertex_array(sh.vao);
                    }
                    if let (Some(gl), Some(amb)) = (gl, ctx.amb_surface.take()) {
                        gl.delete_framebuffer(amb.fbo);
                        gl.delete_texture(amb.tex);
                    }
                    (ctx.vt.mpv_render_context_set_update_callback)(
                        ctx.render_ctx,
                        None,
                        std::ptr::null_mut(),
                    );
                    #[cfg(windows)]
                    if let Some(bridge) = ctx.bridge.as_mut() {
                        bridge.release_target(gl);
                    }
                    (ctx.vt.mpv_render_context_free)(ctx.render_ctx);
                    drop(Box::from_raw(ctx._proc_box));
                    let mut sig = Box::from_raw(ctx._wake_box);
                    sig.stop.store(true, Ordering::Release);
                    sig.thread.unpark();
                    if let Some(jh) = sig.join_handle.take() {
                        let _ = jh.join();
                    }
                }
            }
        }
    }

    fn push_bg_op(&self, op: MpvBgOp) {
        if let Ok(mut q) = self.bg_ops.lock() {
            match &op {
                MpvBgOp::NativeWindow(..) => {
                    q.retain(|existing| !matches!(existing, MpvBgOp::NativeWindow(..)));
                }
                MpvBgOp::SetDualSubtitles { .. } => {
                    q.retain(|existing| !matches!(existing, MpvBgOp::SetDualSubtitles { .. }));
                }
                MpvBgOp::RefreshAudioDevices => {
                    q.retain(|existing| !matches!(existing, MpvBgOp::RefreshAudioDevices));
                }
            }
            q.push_back(op);
        }
        unsafe {
            (self.vt.mpv_wakeup)(self.handle);
        }
    }

    fn command(&self, args: &[&str]) {
        let cstrings: Vec<CString> = args
            .iter()
            .filter_map(|s| CString::new(*s).ok())
            .collect();
        if cstrings.len() != args.len() {
            return;
        }
        let mut ptrs: Vec<*const c_char> = cstrings.iter().map(|s| s.as_ptr()).collect();
        ptrs.push(std::ptr::null());
        unsafe {
            (self.vt.mpv_command_async)(self.handle, 0, ptrs.as_ptr());
        }
    }

    fn set_property_str(&self, name: &str, value: &str) {
        if let (Ok(cn), Ok(cv)) = (CString::new(name), CString::new(value)) {
            let mut val_ptr: *const c_char = cv.as_ptr();
            unsafe {
                (self.vt.mpv_set_property_async)(
                    self.handle,
                    0,
                    cn.as_ptr(),
                    MPV_FORMAT_STRING,
                    (&mut val_ptr as *mut *const c_char) as *mut c_void,
                );
            }
        }
    }

    fn set_property(&self, name: &str, format: c_int, data: *mut c_void) {
        if let Ok(cn) = CString::new(name) {
            unsafe {
                (self.vt.mpv_set_property_async)(self.handle, 0, cn.as_ptr(), format, data);
            }
        }
    }
}

impl Drop for MpvPlayer {
    fn drop(&mut self) {
        if let Ok(mut lh) = self.audio_hook.live_handle.lock() {
            *lh = None;
        }
        self.event_stop.store(true, Ordering::Release);
        self.destroy_gl(None);
        self.command(&["quit"]);
        unsafe {
            (self.vt.mpv_wakeup)(self.handle);
        }
        if let Some(th) = self.event_thread.take() {
            let _ = th.join();
        }
        unsafe {
            (self.vt.mpv_terminate_destroy)(self.handle);
        }
    }
}

fn embedded_decoder(shared: bool, mode: crate::model::HwdecMode) -> &'static str {
    use crate::model::HwdecMode::*;
    match mode {
        AutoCopy if shared => "d3d11va,d3d11va-copy",
        D3d11va if shared => "d3d11va,d3d11va-copy,auto-copy",
        D3d11va | D3d11vaCopy => "d3d11va-copy,auto-copy",
        Nvdec if !shared => "nvdec,nvdec-copy,auto-copy",
        Nvdec | NvdecCopy => "nvdec-copy,auto-copy",
        Dxva2Copy => "dxva2-copy,auto-copy",
        _ => mode.mpv_value(),
    }
}

// Use the same mpv instance, stream and audio clock. Changing vo reconfigures
// the video chain, so issue ordered commands on the existing mpv worker.
fn switch_video_output(vt: &MpvVtable, handle: *mut MpvHandle, enable: bool, mode: &str) {
    configure_output(enable, mode, |args| {
        if !mpv_raw_command_sync(vt, handle, args) {
            log::warn!("Video output command failed: {} {}", args[0], args[1]);
            return false;
        }
        // A successful vo command can still fall back to the embedded renderer.
        args != ["set", "vo", "gpu-next,libmpv"]
            || mpv_raw_get_string(vt, handle, "current-vo").as_deref() == Some("gpu-next")
    });
}

fn configure_output(enable: bool, embedded_hwdec: &str, mut cmd: impl FnMut(&[&str]) -> bool) {
    if enable {
        let bindings = format!("CLOSE_WIN set fullscreen no; set vo libmpv; set hwdec {embedded_hwdec}; disable-section yt-d3d\nSPACE cycle pause\nMBTN_LEFT_DBL cycle fullscreen\nf cycle fullscreen\nESC set fullscreen no");
        let ok = cmd(&["define-section", "yt-d3d", &bindings, "force"])
            && cmd(&["enable-section", "yt-d3d"])
            && cmd(&["set", "input-vo-keyboard", "yes"])
            && cmd(&["set", "gpu-api", "d3d11"])
            && cmd(&["set", "gpu-context", "d3d11"])
            && cmd(&["set", "d3d11va-zero-copy", "yes"])
            && cmd(&["set", "hwdec", "d3d11va,d3d11va-copy"])
            && cmd(&["set", "vo", "gpu-next,libmpv"]);
        if ok {
            log::info!("Requested native D3D11 window with zero-copy");
            return;
        }
        log::warn!("Native D3D11 setup rejected, restoring embedded playback");
    }
    cmd(&["set", "fullscreen", "no"]);
    cmd(&["set", "vo", "libmpv"]);
    cmd(&["set", "hwdec", embedded_hwdec]);
    cmd(&["disable-section", "yt-d3d"]);
}

fn mpv_raw_command_sync(vt: &MpvVtable, handle: *mut MpvHandle, args: &[&str]) -> bool {
    let cstrings: Vec<CString> = args.iter().filter_map(|s| CString::new(*s).ok()).collect();
    if cstrings.len() != args.len() {
        return false;
    }
    let mut ptrs: Vec<*const c_char> = cstrings.iter().map(|s| s.as_ptr()).collect();
    ptrs.push(std::ptr::null());
    unsafe {
        (vt.mpv_command)(handle, ptrs.as_ptr()) >= 0
    }
}

fn mpv_raw_set_property_str(vt: &MpvVtable, handle: *mut MpvHandle, name: &str, value: &str) {
    if let (Ok(cn), Ok(cv)) = (CString::new(name), CString::new(value)) {
        let mut val_ptr: *const c_char = cv.as_ptr();
        unsafe {
            (vt.mpv_set_property_async)(
                handle,
                0,
                cn.as_ptr(),
                MPV_FORMAT_STRING,
                (&mut val_ptr as *mut *const c_char) as *mut c_void,
            );
        }
    }
}

fn mpv_raw_get_double(vt: &MpvVtable, handle: *mut MpvHandle, name: &str) -> Option<f64> {
    let cn = CString::new(name).ok()?;
    let mut out: c_double = 0.0;
    let rc = unsafe {
        (vt.mpv_get_property)(
            handle,
            cn.as_ptr(),
            MPV_FORMAT_DOUBLE,
            (&mut out as *mut c_double) as *mut c_void,
        )
    };
    (rc >= 0).then_some(out)
}

fn mpv_raw_get_string(vt: &MpvVtable, handle: *mut MpvHandle, name: &str) -> Option<String> {
    let cn = CString::new(name).ok()?;
    let ptr = unsafe { (vt.mpv_get_property_string)(handle, cn.as_ptr()) };
    if ptr.is_null() {
        return None;
    }
    let s = unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into_owned();
    unsafe { (vt.mpv_free)(ptr as *mut c_void) };
    Some(s)
}

fn query_audio_devices(vt: &MpvVtable, handle: *mut MpvHandle) -> Vec<(String, String)> {
    let Some(raw) = mpv_raw_get_string(vt, handle, "audio-device-list") else {
        return Vec::new();
    };
    let Ok(arr) = serde_json::from_str::<Vec<serde_json::Value>>(&raw) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in arr {
        let Some(name) = item["name"].as_str() else {
            continue;
        };
        let desc = item["description"].as_str().unwrap_or(name).to_owned();
        if !name.is_empty() {
            out.push((name.to_owned(), desc));
        }
    }
    out
}

fn query_video_tracks(vt: &MpvVtable, handle: *mut MpvHandle) -> Vec<MpvVideoTrack> {
    let count = mpv_raw_get_double(vt, handle, "track-list/count").unwrap_or(0.0) as usize;
    let mut out = Vec::new();
    for i in 0..count.min(64) {
        let Some(ty) = mpv_raw_get_string(vt, handle, &format!("track-list/{i}/type")) else {
            continue;
        };
        if ty != "video" {
            continue;
        }
        let Some(id) = mpv_raw_get_double(vt, handle, &format!("track-list/{i}/id")) else {
            continue;
        };
        let height = mpv_raw_get_double(vt, handle, &format!("track-list/{i}/demux-h"))
            .unwrap_or(0.0) as u32;
        let fps = mpv_raw_get_double(vt, handle, &format!("track-list/{i}/demux-fps"))
            .unwrap_or(0.0);
        out.push(MpvVideoTrack {
            id: id as i64,
            height,
            fps,
        });
    }
    out
}

fn query_sub_track_ids(vt: &MpvVtable, handle: *mut MpvHandle) -> Vec<i64> {
    let count = mpv_raw_get_double(vt, handle, "track-list/count").unwrap_or(0.0) as usize;
    let mut ids = Vec::new();
    for i in 0..count.min(64) {
        if mpv_raw_get_string(vt, handle, &format!("track-list/{i}/type")).as_deref()
            == Some("sub")
        {
            if let Some(id) = mpv_raw_get_double(vt, handle, &format!("track-list/{i}/id")) {
                ids.push(id as i64);
            }
        }
    }
    ids
}

fn apply_dual_subtitles_bg(
    vt: &MpvVtable,
    handle: *mut MpvHandle,
    primary_url: Option<&str>,
    secondary_url: Option<&str>,
) {
    let sub_ids = query_sub_track_ids(vt, handle);
    for id in sub_ids.into_iter().rev() {
        mpv_raw_command_sync(vt, handle, &["sub-remove", &id.to_string()]);
    }
    mpv_raw_set_property_str(vt, handle, "sub-files", "");
    match primary_url {
        Some(url) => {
            mpv_raw_set_property_str(vt, handle, "sub-visibility", "yes");
            mpv_raw_command_sync(vt, handle, &["sub-add", url, "select"]);
        }
        None => {
            mpv_raw_set_property_str(vt, handle, "sub-visibility", "no");
            mpv_raw_set_property_str(vt, handle, "sid", "no");
        }
    }
    match secondary_url {
        Some(url) => {
            let primary_id = mpv_raw_get_double(vt, handle, "sid").map(|v| v as i64);
            mpv_raw_command_sync(vt, handle, &["sub-add", url, "auto"]);
            let sec_id = query_sub_track_ids(vt, handle)
                .into_iter()
                .rev()
                .find(|id| Some(*id) != primary_id);
            if let Some(id) = sec_id {
                mpv_raw_set_property_str(vt, handle, "secondary-sid", &id.to_string());
                mpv_raw_set_property_str(vt, handle, "secondary-sub-visibility", "yes");
            }
        }
        None => {
            mpv_raw_set_property_str(vt, handle, "secondary-sid", "no");
            mpv_raw_set_property_str(vt, handle, "secondary-sub-visibility", "no");
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_mpv_event_thread(
    vt: Arc<MpvVtable>,
    handle_addr: usize,
    observed: Arc<Mutex<ObservedState>>,
    bg_ops: Arc<Mutex<std::collections::VecDeque<MpvBgOp>>>,
    awaiting_start_file: Arc<AtomicBool>,
    file_loaded: Arc<AtomicBool>,
    video_dims_ready: Arc<AtomicBool>,
    fresh_frame_ready: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    wake_ctx: Option<egui::Context>,
    track_awake: bool,
    has_video_output: bool,
) -> Option<std::thread::JoinHandle<()>> {
    std::thread::Builder::new()
        .name("yt-rust-mpv-events".into())
        .spawn(move || {
            let handle = handle_addr as *mut MpvHandle;
            let mut native_report = Instant::now();
            let initial_devices = query_audio_devices(&vt, handle);
            if let Ok(mut g) = observed.lock() {
                g.audio_devices = initial_devices;
            }
            let drain_bg_ops = |vt: &MpvVtable,
                                handle: *mut MpvHandle,
                                bg_ops: &Mutex<std::collections::VecDeque<MpvBgOp>>,
                                observed: &Mutex<ObservedState>,
                                stop: &AtomicBool| {
                loop {
                    if stop.load(Ordering::Acquire) {
                        break;
                    }
                    let next_op = bg_ops.lock().ok().and_then(|mut q| q.pop_front());
                    let Some(op) = next_op else { break };
                    match op {
                        MpvBgOp::NativeWindow(enable, mode) => {
                            switch_video_output(vt, handle, enable, mode);
                        }
                        MpvBgOp::SetDualSubtitles { primary, secondary } => {
                            apply_dual_subtitles_bg(
                                vt,
                                handle,
                                primary.as_deref(),
                                secondary.as_deref(),
                            );
                        }
                        MpvBgOp::RefreshAudioDevices => {
                            let devs = query_audio_devices(vt, handle);
                            if let Ok(mut g) = observed.lock() {
                                g.audio_devices = devs;
                            }
                        }
                    }
                }
            };
            #[cfg(windows)]
            let mut counted_playing = false;
            #[cfg(windows)]
            let mut counted_video = false;

            #[cfg(windows)]
            let update_awake = |want_playing: bool,
                                want_video: bool,
                                counted_playing: &mut bool,
                                counted_video: &mut bool| {
                if !track_awake {
                    return;
                }
                let mut changed = false;
                if want_playing != *counted_playing {
                    if want_playing {
                        ACTIVE_PLAYING_PLAYERS.fetch_add(1, Ordering::AcqRel);
                    } else {
                        ACTIVE_PLAYING_PLAYERS.fetch_sub(1, Ordering::AcqRel);
                    }
                    *counted_playing = want_playing;
                    changed = true;
                }
                if want_video != *counted_video {
                    if want_video {
                        ACTIVE_VIDEO_PLAYERS.fetch_add(1, Ordering::AcqRel);
                    } else {
                        ACTIVE_VIDEO_PLAYERS.fetch_sub(1, Ordering::AcqRel);
                    }
                    *counted_video = want_video;
                    changed = true;
                }
                if changed {
                    sync_windows_execution_state();
                }
            };

            loop {
                if stop.load(Ordering::Acquire) {
                    break;
                }
                drain_bg_ops(&vt, handle, &bg_ops, &observed, &stop);
                if stop.load(Ordering::Acquire) {
                    break;
                }
                let ev_ptr = unsafe { (vt.mpv_wait_event)(handle, 0.5) };
                if ev_ptr.is_null() {
                    continue;
                }
                let ev = unsafe { &*ev_ptr };
                if ev.event_id == MPV_EVENT_SHUTDOWN {
                    break;
                }
                if ev.event_id == MPV_EVENT_START_FILE {
                    if track_awake {
                        log::info!("mpv event: START_FILE (video={has_video_output})");
                    }
                    awaiting_start_file.store(false, Ordering::Release);
                    file_loaded.store(false, Ordering::Release);
                    video_dims_ready.store(false, Ordering::Release);
                    fresh_frame_ready.store(false, Ordering::Release);
                    if let Ok(mut g) = observed.lock() {
                        g.state.idle = false;
                        g.state.eof = false;
                        g.video_tracks.clear();
                    }
                    continue;
                }
                if ev.event_id == MPV_EVENT_END_FILE {
                    if track_awake {
                        log::info!("mpv event: END_FILE (video={has_video_output})");
                    }
                    file_loaded.store(false, Ordering::Release);
                    video_dims_ready.store(false, Ordering::Release);
                    fresh_frame_ready.store(false, Ordering::Release);
                    if let Ok(mut g) = observed.lock() {
                        g.video_tracks.clear();
                    }
                    continue;
                }
                if ev.event_id == MPV_EVENT_FILE_LOADED || ev.event_id == MPV_EVENT_PLAYBACK_RESTART
                {
                    if !awaiting_start_file.load(Ordering::Acquire) {
                        if track_awake && ev.event_id == MPV_EVENT_FILE_LOADED {
                            log::info!("mpv event: FILE_LOADED (video={has_video_output})");
                        }
                        file_loaded.store(true, Ordering::Release);
                        if track_awake && has_video_output && ev.event_id == MPV_EVENT_PLAYBACK_RESTART {
                            let requested = observed.lock().ok().and_then(|g| g.requested_decoder);
                            if let Some(mode) = requested.filter(|m| *m != crate::model::HwdecMode::AutoCopy) {
                                let active = mpv_raw_get_string(&vt, handle, "hwdec-current").unwrap_or_default();
                                if !active.is_empty() && active != mode.mpv_value() {
                                    log::warn!("Decoder fallback: requested {mode:?} unavailable for current output or track, libmpv selected {active}");
                                }
                            }
                        }
                        let tracks = query_video_tracks(&vt, handle);
                        if let Ok(mut g) = observed.lock() {
                            g.video_tracks = tracks;
                        }
                        if let Some(ctx) = &wake_ctx {
                            ctx.request_repaint();
                        }
                    }
                    continue;
                }
                if ev.event_id != MPV_EVENT_PROPERTY_CHANGE || ev.data.is_null() {
                    continue;
                }
                let prop = unsafe { &*(ev.data as *const MpvEventProperty) };
                let idx = ev.reply_userdata as usize;
                let Some((name, _)) = OBSERVED_PROPS.get(idx) else {
                    continue;
                };
                let mut should_wake = false;
                let mut want_playing = false;
                let mut want_video = false;
                #[cfg(windows)]
                let mut null_ao_recover = false;

                if let Ok(mut g) = observed.lock() {
                    if !prop.data.is_null() {
                        match (*name, prop.format) {
                            ("time-pos", MPV_FORMAT_DOUBLE) => {
                                let v = unsafe { *(prop.data as *const c_double) };
                                if v.is_finite() && !g.state.buffering {
                                    g.state.time_pos = v;
                                }
                            }
                            ("duration", MPV_FORMAT_DOUBLE) => {
                                let v = unsafe { *(prop.data as *const c_double) };
                                if v.is_finite() {
                                    g.state.duration = v;
                                }
                            }
                            ("pause", MPV_FORMAT_FLAG) => {
                                g.state.paused = unsafe { *(prop.data as *const c_int) } != 0;
                                should_wake = true;
                            }
                            ("paused-for-cache", MPV_FORMAT_FLAG) => {
                                g.state.buffering = unsafe { *(prop.data as *const c_int) } != 0;
                                should_wake = true;
                            }
                            ("seeking", MPV_FORMAT_FLAG) => {
                                g.state.seeking = unsafe { *(prop.data as *const c_int) } != 0;
                                should_wake = true;
                            }
                            ("eof-reached", MPV_FORMAT_FLAG) => {
                                g.state.eof = unsafe { *(prop.data as *const c_int) } != 0;
                                should_wake = true;
                            }
                            ("idle-active", MPV_FORMAT_FLAG) => {
                                let idle = unsafe { *(prop.data as *const c_int) } != 0;
                                if !idle || !awaiting_start_file.load(Ordering::Acquire) {
                                    g.state.idle = idle;
                                }
                                should_wake = true;
                            }
                            ("core-idle", MPV_FORMAT_FLAG) => {
                                g.core_idle = unsafe { *(prop.data as *const c_int) } != 0;
                            }
                            ("video-params/w", MPV_FORMAT_DOUBLE) => {
                                let w = unsafe { *(prop.data as *const c_double) } as i64;
                                g.state.video_w = w;
                                if w > 0 && !awaiting_start_file.load(Ordering::Acquire) {
                                    video_dims_ready.store(true, Ordering::Release);
                                }
                                should_wake = true;
                            }
                            ("video-params/h", MPV_FORMAT_DOUBLE) => {
                                g.state.video_h = unsafe { *(prop.data as *const c_double) } as i64;
                                should_wake = true;
                            }
                            ("video-params/aspect", MPV_FORMAT_DOUBLE) => {
                                let aspect = unsafe { *(prop.data as *const c_double) };
                                g.state.video_aspect = if aspect.is_finite() && aspect > 0.0 {
                                    aspect
                                } else {
                                    0.0
                                };
                                should_wake = true;
                            }
                            ("estimated-vf-fps", MPV_FORMAT_DOUBLE) => {
                                g.est_fps = unsafe { *(prop.data as *const c_double) };
                            }
                            ("container-fps", MPV_FORMAT_DOUBLE) => {
                                g.container_fps = unsafe { *(prop.data as *const c_double) };
                            }
                            ("frame-drop-count", MPV_FORMAT_DOUBLE) => {
                                g.state.dropped_frames =
                                    unsafe { *(prop.data as *const c_double) } as i64;
                            }
                            ("demuxer-cache-duration", MPV_FORMAT_DOUBLE) => {
                                g.raw_cache_duration = unsafe { *(prop.data as *const c_double) };
                            }
                            ("demuxer-cache-time", MPV_FORMAT_DOUBLE) => {
                                g.raw_cache_time = unsafe { *(prop.data as *const c_double) };
                            }
                            ("cache-speed", MPV_FORMAT_DOUBLE) => {
                                let bps = unsafe { *(prop.data as *const c_double) };
                                g.state.cache_speed_bps = if bps.is_finite() && bps > 0.0 {
                                    (bps * 8.0) as u64
                                } else {
                                    0
                                };
                            }
                            (
                                key @ ("hwdec-current" | "current-vo" | "current-gpu-context" | "video-codec" | "audio-codec-name"
                                | "current-ao"),
                                MPV_FORMAT_STRING,
                            ) => {
                                let sptr = unsafe { *(prop.data as *const *const c_char) };
                                let s = if sptr.is_null() {
                                    String::new()
                                } else {
                                    unsafe { CStr::from_ptr(sptr) }
                                        .to_string_lossy()
                                        .into_owned()
                                };
                                match key {
                                    "current-vo" => {
                                        let native = s == "gpu-next";
                                        if native != g.state.native_window {
                                            fresh_frame_ready.store(false, Ordering::Release);
                                        }
                                        g.state.native_window = native;
                                        log::info!("Video output vo={s}");
                                        should_wake = true;
                                    }
                                    "current-gpu-context" => log::info!("Video GPU context={s}"),
                                    "hwdec-current" => {
                                        log::info!("Video decoder hwdec={s}");
                                        g.observe_decoder(s);
                                    }
                                    "video-codec" => g.state.video_codec = s,
                                    "audio-codec-name" => g.state.audio_codec = s,
                                    "current-ao" => {
                                        #[cfg(windows)]
                                        if track_awake
                                            && s == "null"
                                            && g.state.current_ao != "null"
                                            && !g.state.paused
                                            && !g.state.idle
                                        {
                                            null_ao_recover = true;
                                        }
                                        g.state.current_ao = s;
                                    }
                                    _ => {}
                                }
                            }
                            _ => {}
                        }
                    } else {
                        match *name {
                            "video-params/w" => g.state.video_w = 0,
                            "video-params/h" => g.state.video_h = 0,
                            "video-params/aspect" => g.state.video_aspect = 0.0,
                            "current-vo" => g.state.native_window = false,
                            "hwdec-current" => g.observe_decoder(String::new()),
                            "video-codec" => g.state.video_codec.clear(),
                            "audio-codec-name" => g.state.audio_codec.clear(),
                            "current-ao" => g.state.current_ao.clear(),
                            "demuxer-cache-duration" => g.raw_cache_duration = 0.0,
                            "demuxer-cache-time" => g.raw_cache_time = 0.0,
                            _ => {}
                        }
                    }
                    g.refresh_derived();
                    if g.state.native_window && !g.state.paused && native_report.elapsed() >= Duration::from_secs(30) {
                        let s = &g.state;
                        log::info!("Native window source={}x{}@{:.2} hwdec={} drops_total={} buffer_s={:.1} buffering={}",
                            s.video_w, s.video_h, s.fps, s.hwdec, s.dropped_frames, s.cache_duration, s.buffering);
                        native_report = Instant::now();
                    }
                    want_playing = !g.core_idle && !g.state.paused && !g.state.idle;
                    want_video = want_playing && has_video_output && g.state.video_w > 0;
                }

                #[cfg(windows)]
                {
                    if null_ao_recover {
                        static LAST_NULL_RETRY: OnceLock<Mutex<Instant>> = OnceLock::new();
                        let allow = LAST_NULL_RETRY
                            .get_or_init(|| Mutex::new(Instant::now() - Duration::from_secs(10)))
                            .lock()
                            .is_ok_and(|mut last| {
                                if last.elapsed() >= Duration::from_secs(2) {
                                    *last = Instant::now();
                                    true
                                } else {
                                    false
                                }
                            });
                        if allow {
                            let _ = std::thread::Builder::new()
                                .name("yt-rust-ao-recover".into())
                                .spawn(|| {
                                    std::thread::sleep(Duration::from_millis(300));
                                    reload_null_audio_outputs_now("null_ao_recovery");
                                });
                        }
                    }
                    update_awake(
                        want_playing,
                        want_video,
                        &mut counted_playing,
                        &mut counted_video,
                    );
                }
                #[cfg(not(windows))]
                let _ = (track_awake, has_video_output, want_playing, want_video);

                if should_wake {
                    if let Some(ctx) = &wake_ctx {
                        ctx.request_repaint();
                    }
                }
            }

            #[cfg(windows)]
            update_awake(false, false, &mut counted_playing, &mut counted_video);
        })
        .ok()
}

/// Advises the OS to reclaim freed working-set pages after tearing down a `libmpv` instance
/// or switching to headless Audio-Only mode.
pub fn trim_process_memory() {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetCurrentProcess() -> *mut c_void;
            fn SetProcessWorkingSetSize(
                h_process: *mut c_void,
                min_size: usize,
                max_size: usize,
            ) -> i32;
        }
        unsafe {
            let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
    }
}

#[cfg(windows)]
fn playback_memory_sample() -> String {
    // PROCESS_MEMORY_COUNTERS_EX from psapi.h, sizes in bytes.
    #[repr(C)]
    #[derive(Default)]
    struct Counters {
        size: u32,
        faults: u32,
        peak_ws: usize,
        ws: usize,
        quotas: [usize; 4],
        pagefile: usize,
        peak_pagefile: usize,
        private: usize,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn K32GetProcessMemoryInfo(process: *mut c_void, data: *mut Counters, size: u32) -> i32;
    }
    let size = std::mem::size_of::<Counters>() as u32;
    let mut data = Counters { size, ..Default::default() };
    // The pseudo-handle belongs to this process and needs no CloseHandle.
    if unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut data, size) } == 0 {
        return String::new();
    }
    format!(" ws_mib={} private_mib={}", data.ws >> 20, data.private >> 20)
}

// Measure CPU time inside libmpv, excluding swap, GPU completion and UI layout.
#[derive(Default)]
struct RenderStats {
    decoder_epoch: u64,
    output_size: (i32, i32),
    start: Option<Instant>,
    previous: Option<Instant>,
    frames: u32,
    total: Duration,
    peak: Duration,
    over_16ms: u32,
}

impl RenderStats {
    fn record(
        &mut self,
        start: Instant,
        width: i32,
        height: i32,
        decoder_epoch: u64,
        observed: &Mutex<ObservedState>,
    ) {
        let cost = start.elapsed();
        // Keep each reporting window homogeneous, even across A -> B -> A.
        if self.decoder_epoch != decoder_epoch
            || self.output_size != (width, height)
            || self.previous.is_some_and(|t| start.duration_since(t) > Duration::from_secs(2))
        {
            *self = Self { decoder_epoch, output_size: (width, height), ..Self::default() };
        }
        self.previous = Some(start);
        let elapsed = start.duration_since(*self.start.get_or_insert(start));
        self.frames += 1;
        self.total += cost;
        self.peak = self.peak.max(cost);
        self.over_16ms += u32::from(cost >= Duration::from_millis(16));
        if elapsed >= Duration::from_secs(30) {
            #[cfg(windows)]
            let memory = playback_memory_sample();
            #[cfg(not(windows))]
            let memory = "";
            let Ok(guard) = observed.try_lock() else { return };
            // A property update can race the last frame of the interval.
            if guard.decoder_epoch.load(Ordering::Acquire) != decoder_epoch {
                *self = Self::default();
                return;
            }
            let state = guard.state.clone();
            drop(guard);
            let detail = format!(
                "source={}x{}@{:.2} hwdec={} drops_total={} buffer_s={:.1} buffering={}",
                state.video_w, state.video_h, state.fps, state.hwdec,
                state.dropped_frames, state.cache_duration, state.buffering
            );
            log::info!(
                "mpv render CPU wait+work {width}x{height} frames={} avg_ms={:.2} max_ms={:.2} at_least_16ms={} calls_s={:.1} {detail}{memory}",
                self.frames, self.total.as_secs_f64() * 1000.0 / self.frames as f64,
                self.peak.as_secs_f64() * 1000.0, self.over_16ms,
                self.frames.saturating_sub(1) as f64 / elapsed.as_secs_f64()
            );
            *self = Self::default();
        }
    }
}

fn render_into_egui(
    ctx: &mut RenderContextHolder,
    info: egui::PaintCallbackInfo,
    painter: &eframe::egui_glow::Painter,
    top_radius: f32,
    bottom_radius: f32,
    joined: bool,
) {
    let _phase = crate::diag::UiPhaseGuard::enter(crate::diag::UiPhase::MpvGlRender, 120);
    let gl = painter.gl();
    let vp = info.viewport_in_pixels();
    let w = vp.width_px.max(1);
    let h = vp.height_px.max(1);

    unsafe {
        // Save currently bound draw/read FBOs (egui may draw to default 0 or an offscreen FBO)
        let prev_draw_fbo = gl.get_parameter_i32(glow::DRAW_FRAMEBUFFER_BINDING) as u32;
        let prev_read_fbo = gl.get_parameter_i32(glow::READ_FRAMEBUFFER_BINDING) as u32;

        // Ensure offscreen FBO + texture match viewport pixel size
        let needs_alloc = match &ctx.surface {
            Some(s) => s.w != w || s.h != h,
            None => true,
        };
        if needs_alloc {
            if let Some(old) = ctx.surface.take() {
                gl.delete_framebuffer(old.fbo);
                gl.delete_texture(old.tex);
            }
            if let (Ok(fbo), Ok(tex)) = (gl.create_framebuffer(), gl.create_texture()) {
                gl.bind_texture(glow::TEXTURE_2D, Some(tex));
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGBA8 as i32,
                    w,
                    h,
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(None),
                );
                gl.tex_parameter_i32(
                    glow::TEXTURE_2D,
                    glow::TEXTURE_MIN_FILTER,
                    glow::LINEAR as i32,
                );
                gl.tex_parameter_i32(
                    glow::TEXTURE_2D,
                    glow::TEXTURE_MAG_FILTER,
                    glow::LINEAR as i32,
                );
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
                gl.framebuffer_texture_2d(
                    glow::FRAMEBUFFER,
                    glow::COLOR_ATTACHMENT0,
                    glow::TEXTURE_2D,
                    Some(tex),
                    0,
                );
                gl.bind_texture(glow::TEXTURE_2D, None);
                ctx.surface = Some(GlSurface { fbo, tex, w, h });
            }
        }

        let Some(surf) = &ctx.surface else {
            let draw_target = std::num::NonZeroU32::new(prev_draw_fbo).map(glow::NativeFramebuffer);
            let read_target = std::num::NonZeroU32::new(prev_read_fbo).map(glow::NativeFramebuffer);
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, draw_target);
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, read_target);
            gl.enable(glow::SCISSOR_TEST);
            return;
        };

        let cur_gen = ctx.load_generation.load(Ordering::Acquire);
        if ctx.cleared_generation != cur_gen {
            ctx.render_stats = RenderStats::default();
            gl.disable(glow::SCISSOR_TEST);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(surf.fbo));
            gl.viewport(0, 0, surf.w, surf.h);
            gl.clear_color(0.0, 0.0, 0.0, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            ctx.cleared_generation = cur_gen;
        }

        let flags = (ctx.vt.mpv_render_context_update)(ctx.render_ctx);
        let has_new_frame = (flags & MPV_RENDER_UPDATE_FRAME) != 0;
        if has_new_frame {
            ctx.presented_frames.fetch_add(1, Ordering::Relaxed);
        }

        if has_new_frame || needs_alloc {
            // Disable egui's scissor test while mpv renders into the offscreen FBO
            gl.disable(glow::SCISSOR_TEST);

            let raw_fbo: u32 = surf.fbo.0.into();
            let mut fbo_param = MpvOpenglFbo {
                fbo: raw_fbo as c_int,
                w,
                h,
                internal_format: glow::RGBA8 as c_int,
            };
            let mut flip_y: c_int = 1;
            // CRITICAL: Never allow mpv_render_context_render to sleep/block the UI thread
            // waiting for frame presentation target time (especially during resize/buffering).
            let mut block_for_target_time: c_int = 0;
            let mut params = [
                MpvRenderParam {
                    type_: MPV_RENDER_PARAM_OPENGL_FBO,
                    data: (&mut fbo_param as *mut MpvOpenglFbo) as *mut c_void,
                },
                MpvRenderParam {
                    type_: MPV_RENDER_PARAM_FLIP_Y,
                    data: (&mut flip_y as *mut c_int) as *mut c_void,
                },
                MpvRenderParam {
                    type_: MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME,
                    data: (&mut block_for_target_time as *mut c_int) as *mut c_void,
                },
                MpvRenderParam {
                    type_: MPV_RENDER_PARAM_INVALID,
                    data: std::ptr::null_mut(),
                },
            ];
            let epoch = ctx.decoder_epoch.load(Ordering::Acquire);
            let started = Instant::now();
            #[cfg(windows)]
            let shared = ctx.bridge.as_mut().map(|bridge| {
                if bridge.failed {
                    return -1;
                }
                if let Err(err) = bridge.draw(gl, &ctx.vt, ctx.render_ctx, surf) {
                    log::warn!("D3D11 shared failed, switching to OpenGL: {err}");
                    bridge.failed = true;
                    DISABLE_SHARED.store(true, Ordering::Release);
                    ctx.fresh_frame_ready.store(false, Ordering::Release);
                    return -1;
                }
                0
            });
            #[cfg(not(windows))]
            let shared: Option<c_int> = None;
            let result = shared.unwrap_or_else(|| {
                (ctx.vt.mpv_render_context_render)(ctx.render_ctx, params.as_mut_ptr())
            });
            if epoch == ctx.decoder_epoch.load(Ordering::Acquire) {
                ctx.render_stats.record(started, w, h, epoch, &ctx.observed);
            }
            if result < 0 {
                log::debug!("mpv render failed: {result}");
            }
            if result >= 0 && has_new_frame
                && ctx.file_loaded.load(Ordering::Acquire)
                && ctx.video_dims_ready.load(Ordering::Acquire)
            {
                ctx.fresh_frame_ready.store(true, Ordering::Release);
            }
        }

        // Never blit a stale FBO texture from the previous video/Short before the new stream
        // has rendered its first decoded frame (prevents old-frame snap-back after scrolling).
        if !ctx.fresh_frame_ready.load(Ordering::Acquire) {
            let draw_target = std::num::NonZeroU32::new(prev_draw_fbo).map(glow::NativeFramebuffer);
            let read_target = std::num::NonZeroU32::new(prev_read_fbo).map(glow::NativeFramebuffer);
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, draw_target);
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, read_target);
            gl.enable(glow::SCISSOR_TEST);
            return;
        }

        // Hardware-downsample the rendered video frame into a tiny 16x10 FBO for Video Ambilight.
        let interval = ctx.amb_interval_ms.load(Ordering::Relaxed);
        // Only sample new video frames, at 15 Hz for Ambilight or 4 Hz for the mini player,
        // so paused/static frames never trigger synchronous gl.read_pixels GPU pipeline stalls.
        let amb_due = ctx.amb_last_sample.is_none()
            || (has_new_frame
                && ctx
                    .amb_last_sample
                    .is_some_and(|t| t.elapsed() >= Duration::from_millis(interval)));
        if !needs_alloc && interval != 0 && amb_due {
            if ctx.amb_surface.is_none() {
                if let (Ok(fbo), Ok(tex)) = (gl.create_framebuffer(), gl.create_texture()) {
                    gl.bind_texture(glow::TEXTURE_2D, Some(tex));
                    gl.tex_image_2d(
                        glow::TEXTURE_2D,
                        0,
                        glow::RGBA8 as i32,
                        AMB_GRID_W as i32,
                        AMB_GRID_H as i32,
                        0,
                        glow::RGBA,
                        glow::UNSIGNED_BYTE,
                        glow::PixelUnpackData::Slice(None),
                    );
                    gl.tex_parameter_i32(
                        glow::TEXTURE_2D,
                        glow::TEXTURE_MIN_FILTER,
                        glow::LINEAR as i32,
                    );
                    gl.tex_parameter_i32(
                        glow::TEXTURE_2D,
                        glow::TEXTURE_MAG_FILTER,
                        glow::LINEAR as i32,
                    );
                    gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
                    gl.framebuffer_texture_2d(
                        glow::FRAMEBUFFER,
                        glow::COLOR_ATTACHMENT0,
                        glow::TEXTURE_2D,
                        Some(tex),
                        0,
                    );
                    gl.bind_texture(glow::TEXTURE_2D, None);
                    ctx.amb_surface = Some(GlSurface {
                        fbo,
                        tex,
                        w: AMB_GRID_W as i32,
                        h: AMB_GRID_H as i32,
                    });
                }
            }
            if let Some(amb) = &ctx.amb_surface {
                gl.disable(glow::SCISSOR_TEST);
                gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(surf.fbo));
                gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(amb.fbo));
                gl.blit_framebuffer(
                    0,
                    0,
                    w,
                    h,
                    0,
                    0,
                    AMB_GRID_W as i32,
                    AMB_GRID_H as i32,
                    glow::COLOR_BUFFER_BIT,
                    glow::LINEAR,
                );
                gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(amb.fbo));
                let mut raw = [0u8; AMB_GRID_W * AMB_GRID_H * 4];
                gl.read_pixels(
                    0,
                    0,
                    AMB_GRID_W as i32,
                    AMB_GRID_H as i32,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelPackData::Slice(Some(&mut raw)),
                );
                let first = ctx.amb_last_sample.is_none();
                let mix = if first { 1.0 } else { 0.34 };
                ctx.amb_generation = ctx.amb_generation.wrapping_add(1).max(1);
                let mut snap = update_smooth_amb_grid(&mut ctx.amb_smooth, &raw, mix);
                snap.generation = ctx.amb_generation;
                if let Ok(mut g) = ctx.amb_snap.lock() {
                    *g = Some(snap);
                }
                ctx.amb_last_sample = Some(Instant::now());
            }
        }

        // Restore egui's exact clip scissor (mpv_render_context_render alters glScissor!)
        // and present the rendered offscreen texture into the widget's viewport rect.
        let clip_min_x = (info.pixels_per_point * info.clip_rect.min.x).round() as i32;
        let clip_min_y = (info.pixels_per_point * info.clip_rect.min.y).round() as i32;
        let clip_max_x = (info.pixels_per_point * info.clip_rect.max.x).round() as i32;
        let clip_max_y = (info.pixels_per_point * info.clip_rect.max.y).round() as i32;
        let scr_w = info.screen_size_px[0] as i32;
        let scr_h = info.screen_size_px[1] as i32;
        let clip_x = clip_min_x.clamp(0, scr_w);
        let clip_y = (scr_h - clip_max_y).clamp(0, scr_h);
        let clip_w = (clip_max_x.clamp(0, scr_w) - clip_x).max(0);
        let clip_h = ((scr_h - clip_min_y).clamp(0, scr_h) - clip_y).max(0);

        gl.enable(glow::SCISSOR_TEST);
        let draw_target = std::num::NonZeroU32::new(prev_draw_fbo).map(glow::NativeFramebuffer);
        gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, draw_target);

        let max_r = (vp.width_px.min(vp.height_px) / 2).max(0);
        let top_r = ((top_radius.max(0.0) * info.pixels_per_point).round() as i32).clamp(0, max_r);
        let bot_r =
            ((bottom_radius.max(0.0) * info.pixels_per_point).round() as i32).clamp(0, max_r);

        let mut drew_rounded_shader = false;
        if (top_r > 0 || bot_r > 0) && clip_w > 0 && clip_h > 0 {
            if matches!(ctx.rounded_shader, RoundedShaderState::Uninitialized) {
                ctx.rounded_shader = match compile_rounded_blit_shader(gl) {
                    Some(sh) => RoundedShaderState::Ready(sh),
                    None => RoundedShaderState::Failed,
                };
            }
            if let RoundedShaderState::Ready(sh) = &ctx.rounded_shader {
                // Single-pass SDF rounded-corner quad replaces 30-50+ scanline glBlitFramebuffer calls.
                let prev_prog = gl.get_parameter_i32(glow::CURRENT_PROGRAM) as u32;
                let prev_vao = gl.get_parameter_i32(glow::VERTEX_ARRAY_BINDING) as u32;
                let prev_active_tex = gl.get_parameter_i32(glow::ACTIVE_TEXTURE) as u32;
                let prev_blend = gl.is_enabled(glow::BLEND);
                let mut prev_vp = [0i32; 4];
                gl.get_parameter_i32_slice(glow::VIEWPORT, &mut prev_vp);

                gl.viewport(vp.left_px, vp.from_bottom_px, vp.width_px, vp.height_px);
                gl.scissor(clip_x, clip_y, clip_w, clip_h);
                gl.disable(glow::DEPTH_TEST);
                gl.disable(glow::CULL_FACE);
                gl.color_mask(true, true, true, true);
                gl.enable(glow::BLEND);
                gl.blend_func_separate(
                    glow::ONE,
                    glow::ONE_MINUS_SRC_ALPHA,
                    glow::ONE,
                    glow::ONE_MINUS_SRC_ALPHA,
                );
                gl.use_program(Some(sh.program));
                gl.active_texture(glow::TEXTURE0);
                gl.bind_texture(glow::TEXTURE_2D, Some(surf.tex));
                if let Some(loc) = &sh.u_tex {
                    gl.uniform_1_i32(Some(loc), 0);
                }
                if let Some(loc) = &sh.u_size {
                    gl.uniform_2_f32(Some(loc), vp.width_px as f32, vp.height_px as f32);
                }
                gl.uniform_1_i32(sh.u_joined.as_ref(), i32::from(joined));
                if let Some(loc) = &sh.u_top_r {
                    gl.uniform_1_f32(Some(loc), top_r as f32);
                }
                if let Some(loc) = &sh.u_bot_r {
                    gl.uniform_1_f32(Some(loc), bot_r as f32);
                }
                gl.bind_vertex_array(Some(sh.vao));
                gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);

                gl.bind_vertex_array(std::num::NonZeroU32::new(prev_vao).map(glow::NativeVertexArray));
                gl.bind_texture(glow::TEXTURE_2D, None);
                gl.active_texture(prev_active_tex);
                gl.use_program(std::num::NonZeroU32::new(prev_prog).map(glow::NativeProgram));
                if !prev_blend {
                    gl.disable(glow::BLEND);
                }
                gl.viewport(prev_vp[0], prev_vp[1], prev_vp[2], prev_vp[3]);
                drew_rounded_shader = true;
            }
        }

        if !drew_rounded_shader {
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(surf.fbo));
            let blit_with_scissor = |sx: i32, sy: i32, sw: i32, sh: i32| {
                let x0 = sx.max(clip_x);
                let y0 = sy.max(clip_y);
                let x1 = (sx + sw).min(clip_x + clip_w);
                let y1 = (sy + sh).min(clip_y + clip_h);
                if x1 > x0 && y1 > y0 {
                    gl.scissor(x0, y0, x1 - x0, y1 - y0);
                    gl.blit_framebuffer(
                        0,
                        0,
                        w,
                        h,
                        vp.left_px,
                        vp.from_bottom_px,
                        vp.left_px + vp.width_px,
                        vp.from_bottom_px + vp.height_px,
                        glow::COLOR_BUFFER_BIT,
                        glow::LINEAR,
                    );
                }
            };

            if top_r == 0 && bot_r == 0 {
                blit_with_scissor(clip_x, clip_y, clip_w, clip_h);
            } else {
                let mid_y = vp.from_bottom_px + bot_r;
                let mid_h = (vp.height_px - top_r - bot_r).max(0);
                if mid_h > 0 {
                    blit_with_scissor(vp.left_px, mid_y, vp.width_px, mid_h);
                }
                for dy in 0..bot_r {
                    let d = bot_r as f32 - (dy as f32 + 0.5);
                    let span = ((bot_r as f32).powi(2) - d * d).max(0.0).sqrt();
                    let inset = ((bot_r as f32) - span).ceil() as i32;
                    let row_w = (vp.width_px - inset * 2).max(0);
                    if row_w > 0 {
                        blit_with_scissor(vp.left_px + inset, vp.from_bottom_px + dy, row_w, 1);
                    }
                }
                for dy in 0..top_r {
                    let d = top_r as f32 - (dy as f32 + 0.5);
                    let span = ((top_r as f32).powi(2) - d * d).max(0.0).sqrt();
                    let inset = ((top_r as f32) - span).ceil() as i32;
                    let left = if joined { 0 } else { inset };
                    let row_w = (vp.width_px - left - inset).max(0);
                    if row_w > 0 {
                        let y = vp.from_bottom_px + vp.height_px - 1 - dy;
                        blit_with_scissor(vp.left_px + left, y, row_w, 1);
                    }
                }
                gl.scissor(clip_x, clip_y, clip_w, clip_h);
            }
        }
        let read_target = std::num::NonZeroU32::new(prev_read_fbo).map(glow::NativeFramebuffer);
        gl.bind_framebuffer(glow::READ_FRAMEBUFFER, read_target);
    }
}

unsafe fn compile_rounded_blit_shader(gl: &glow::Context) -> Option<RoundedBlitShader> {
    let ver = gl.version();
    let header = if ver.is_embedded {
        "#version 300 es\nprecision mediump float;\n"
    } else if ver.major > 3 || (ver.major == 3 && ver.minor >= 3) {
        "#version 330 core\n"
    } else {
        return None;
    };

    let vs_src = format!(
        "{header}\
         out vec2 v_uv;\n\
         void main() {{\n\
             vec2 pos = vec2(float((gl_VertexID & 1) * 2 - 1), float(((gl_VertexID >> 1) & 1) * 2 - 1));\n\
             v_uv = pos * 0.5 + 0.5;\n\
             gl_Position = vec4(pos, 0.0, 1.0);\n\
         }}\n"
    );
    let fs_src = format!("{header}{}", include_str!("player_blit.frag"));

    unsafe {
        let program = gl.create_program().ok()?;
        let vs = gl.create_shader(glow::VERTEX_SHADER).ok()?;
        let fs = gl.create_shader(glow::FRAGMENT_SHADER).ok()?;
        gl.shader_source(vs, &vs_src);
        gl.compile_shader(vs);
        if !gl.get_shader_compile_status(vs) {
            log::warn!("mpv rounded VS compile failed: {}", gl.get_shader_info_log(vs));
            gl.delete_shader(vs);
            gl.delete_shader(fs);
            gl.delete_program(program);
            return None;
        }
        gl.shader_source(fs, &fs_src);
        gl.compile_shader(fs);
        if !gl.get_shader_compile_status(fs) {
            log::warn!("mpv rounded FS compile failed: {}", gl.get_shader_info_log(fs));
            gl.delete_shader(vs);
            gl.delete_shader(fs);
            gl.delete_program(program);
            return None;
        }
        gl.attach_shader(program, vs);
        gl.attach_shader(program, fs);
        gl.link_program(program);
        gl.delete_shader(vs);
        gl.delete_shader(fs);
        if !gl.get_program_link_status(program) {
            log::warn!(
                "mpv rounded shader link failed: {}",
                gl.get_program_info_log(program)
            );
            gl.delete_program(program);
            return None;
        }
        let Ok(vao) = gl.create_vertex_array() else {
            gl.delete_program(program);
            return None;
        };
        let u_tex = gl.get_uniform_location(program, "u_tex");
        let u_size = gl.get_uniform_location(program, "u_size");
        let u_top_r = gl.get_uniform_location(program, "u_top_r");
        let u_bot_r = gl.get_uniform_location(program, "u_bot_r");
        Some(RoundedBlitShader {
            program,
            vao,
            u_tex,
            u_size,
            u_top_r,
            u_bot_r,
            u_mirror: gl.get_uniform_location(program, "u_mirror"),
            u_tab_blur: gl.get_uniform_location(program, "u_tab_blur"),
            u_joined: gl.get_uniform_location(program, "u_joined"),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibmpvDownloadStage {
    FetchingRelease,
    Downloading,
    Extracting,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LibmpvDownloadProgress {
    pub stage: LibmpvDownloadStage,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
}

/// Auto-downloads `libmpv-2.dll` (on Windows x64) from shinchiro/mpv-winbuild-cmake into `data_dir`
/// while streaming byte-level download and extraction progress to `on_progress`.
pub async fn download_libmpv_windows_with_progress(
    http: &reqwest::Client,
    data_dir: &Path,
    on_progress: impl Fn(LibmpvDownloadProgress) + Send + Sync,
) -> anyhow::Result<PathBuf> {
    #[cfg(not(all(windows, target_arch = "x86_64")))]
    {
        let _ = (http, data_dir, &on_progress);
        anyhow::bail!("Auto-download is only implemented for Windows x86_64");
    }
    #[cfg(all(windows, target_arch = "x86_64"))]
    {
        on_progress(LibmpvDownloadProgress {
            stage: LibmpvDownloadStage::FetchingRelease,
            downloaded_bytes: 0,
            total_bytes: None,
        });
        let release: serde_json::Value = http
            .get("https://api.github.com/repos/shinchiro/mpv-winbuild-cmake/releases/latest")
            .header("User-Agent", "yt-rust")
            .timeout(Duration::from_secs(20))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        let asset = release["assets"]
            .as_array()
            .and_then(|arr| {
                arr.iter().find(|a| {
                    a["name"].as_str().is_some_and(|n| {
                        n.starts_with("mpv-dev-x86_64-")
                            && !n.contains("v3")
                            && n.ends_with(".7z")
                    })
                })
            })
            .ok_or_else(|| anyhow::anyhow!("Could not find mpv-dev-x86_64 .7z asset in latest release"))?;

        let url = asset["browser_download_url"]
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("Missing download URL"))?
            .to_owned();
        let asset_size = asset["size"].as_u64().filter(|&s| s > 0);

        let mut resp = http
            .get(url)
            .timeout(Duration::from_secs(180))
            .send()
            .await?
            .error_for_status()?;

        let total_bytes = resp.content_length().filter(|&s| s > 0).or(asset_size);
        let mut bytes = Vec::with_capacity(
            total_bytes.unwrap_or(0).min(128 * 1024 * 1024) as usize,
        );
        let mut downloaded_bytes: u64 = 0;
        let mut last_emit = Instant::now() - Duration::from_secs(1);

        while let Some(chunk) = resp.chunk().await? {
            bytes.extend_from_slice(&chunk);
            downloaded_bytes = bytes.len() as u64;
            if last_emit.elapsed() >= Duration::from_millis(80) {
                last_emit = Instant::now();
                on_progress(LibmpvDownloadProgress {
                    stage: LibmpvDownloadStage::Downloading,
                    downloaded_bytes,
                    total_bytes,
                });
            }
        }

        on_progress(LibmpvDownloadProgress {
            stage: LibmpvDownloadStage::Extracting,
            downloaded_bytes,
            total_bytes: total_bytes.or(Some(downloaded_bytes)),
        });

        std::fs::create_dir_all(data_dir)?;
        let out_dll = data_dir.join("libmpv-2.dll");
        let tmp_dll = data_dir.join("libmpv-2.dll.part");

        let dest_clone = tmp_dll.clone();
        let found = tokio::task::spawn_blocking(move || -> anyhow::Result<bool> {
            let mut cursor = std::io::Cursor::new(&bytes[..]);
            let mut extracted = false;
            sevenz_rust::decompress_with_extract_fn(&mut cursor, ".", |entry, reader, _| {
                let name = entry.name().replace('\\', "/");
                if !entry.is_directory() && (name.ends_with("/libmpv-2.dll") || name == "libmpv-2.dll") {
                    let mut out = std::fs::File::create(&dest_clone)?;
                    std::io::copy(reader, &mut out)?;
                    extracted = true;
                    return Ok(false);
                }
                Ok(true)
            })?;
            Ok(extracted)
        })
        .await??;

        anyhow::ensure!(found, "libmpv-2.dll was not found inside the downloaded archive");
        std::fs::rename(&tmp_dll, &out_dll)?;
        Ok(out_dll)
    }
}

/// Auto-downloads `libmpv-2.dll` (on Windows x64) from shinchiro/mpv-winbuild-cmake into `data_dir`.
#[allow(dead_code)]
pub async fn download_libmpv_windows(
    http: &reqwest::Client,
    data_dir: &Path,
) -> anyhow::Result<PathBuf> {
    download_libmpv_windows_with_progress(http, data_dir, |_| {}).await
}

pub fn format_mpv_sub_back_color(opacity: f32) -> String {
    let alpha = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{alpha:02X}000000")
}

/// Flips bottom-up OpenGL RGBA pixels to top-down `AMB_GRID_W x AMB_GRID_H`, gently boosts
/// saturation, and temporally blends with `smooth`.
pub fn update_smooth_amb_grid(
    smooth: &mut [[f32; 3]; AMB_GRID_W * AMB_GRID_H],
    rgba_bottom_up: &[u8; AMB_GRID_W * AMB_GRID_H * 4],
    mix: f32,
) -> LiveAmbientSnapshot {
    let mix = mix.clamp(0.0, 1.0);
    let mut grid = [[0u8; 3]; AMB_GRID_W * AMB_GRID_H];

    for y in 0..AMB_GRID_H {
        let src_y = AMB_GRID_H - 1 - y;
        for x in 0..AMB_GRID_W {
            let src_i = (src_y * AMB_GRID_W + x) * 4;
            let dst_i = y * AMB_GRID_W + x;

            let r = rgba_bottom_up[src_i] as f32;
            let g = rgba_bottom_up[src_i + 1] as f32;
            let b = rgba_bottom_up[src_i + 2] as f32;
            let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            let sat = 1.24_f32;
            let br = (luma + (r - luma) * sat).clamp(8.0, 255.0);
            let bg = (luma + (g - luma) * sat).clamp(8.0, 255.0);
            let bb = (luma + (b - luma) * sat).clamp(8.0, 255.0);

            smooth[dst_i][0] += (br - smooth[dst_i][0]) * mix;
            smooth[dst_i][1] += (bg - smooth[dst_i][1]) * mix;
            smooth[dst_i][2] += (bb - smooth[dst_i][2]) * mix;

            grid[dst_i] = [
                smooth[dst_i][0].round().clamp(0.0, 255.0) as u8,
                smooth[dst_i][1].round().clamp(0.0, 255.0) as u8,
                smooth[dst_i][2].round().clamp(0.0, 255.0) as u8,
            ];
        }
    }

    LiveAmbientSnapshot {
        grid,
        generation: 0,
    }
}

#[cfg(test)]
pub fn build_mpv_af_chain(loudnorm: bool, eq: crate::model::EqPreset) -> String {
    build_mpv_af_chain_with_loudness(loudnorm, eq, None)
}

/// Builds the mpv `af` chain. When YouTube provides `loudnessDb`, uses a zero-CPU static
/// attenuation filter (`volume=-XdB`, matching youtube.com) instead of dynamic `loudnorm`.
#[cfg(test)]
pub fn build_mpv_af_chain_with_loudness(
    loudnorm: bool,
    eq: crate::model::EqPreset,
    loudness_db: Option<f64>,
) -> String {
    tuned_filters(loudnorm, eq, loudness_db, AudioTuning::default())
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AudioTuning {
    pub bands: [f32; 5],
    pub gain: u8,
    #[serde(default)]
    pub base: crate::model::EqPreset,
}

impl Default for AudioTuning {
    fn default() -> Self {
        Self { bands: [0.0; 5], gain: 100, base: Default::default() }
    }
}

/// The editor and libmpv share one profile, including the original Q values.
/// Presets with three filters have two extra neutral bands for editing.
pub struct EqProfile {
    pub hz: [u32; 5],
    pub db: [f32; 5],
    q: [f32; 5],
    highpass: bool,
}

impl AudioTuning {
    pub fn profile(self, preset: crate::model::EqPreset) -> EqProfile {
        use crate::model::EqPreset::*;
        let base = if preset == Custom { self.base } else { preset };
        let (hz, db, q) = match base {
            VoiceClarity => ([100, 250, 1000, 2200, 4500], [0., -2., 0., 4.5, 3.], [1., 1., 1., 1.1, 1.2]),
            BassBoost => ([60, 130, 250, 1000, 10000], [5.5, 4., 1.5, 0., 0.], [1., 1.1, 1.2, 1., 1.]),
            Music => ([65, 250, 1000, 4000, 10000], [3.5, 1., -1., 2.5, 3.5], [1.1, 1.1, 1., 1.2, 1.1]),
            Flat | Custom => ([60, 250, 1000, 4000, 10000], [0.; 5], [1.; 5]),
        };
        EqProfile {
            hz, q, highpass: base == VoiceClarity,
            db: if preset == Custom { self.bounded().bands } else { db },
        }
    }

    pub fn bounded(self) -> Self {
        Self {
            bands: self.bands.map(|g| g.clamp(-12., 12.)),
            gain: self.gain.clamp(100, 200),
            base: self.base,
        }
    }
}

fn tuned_filters(
    loudnorm: bool,
    eq: crate::model::EqPreset,
    loudness_db: Option<f64>,
    tuning: AudioTuning,
) -> String {
    use crate::model::EqPreset;
    let tuning = tuning.bounded();
    let mut parts: Vec<String> = Vec::new();
    let profile = tuning.profile(eq);
    if profile.highpass {
        parts.push("highpass=f=95".into());
    }
    for ((hz, gain), q) in profile.hz.into_iter().zip(profile.db).zip(profile.q) {
        if gain != 0.0 {
            parts.push(format!("equalizer=f={hz}:t=q:w={q}:g={gain}"));
        }
    }
    if loudnorm {
        if let Some(db) = loudness_db.filter(|d| d.is_finite()) {
            if db > 0.0 {
                parts.push(format!("volume=-{:.2}dB", db.min(24.0)));
            }
        } else {
            // Native 48 kHz fltp dynamic normalization (~10x lower CPU than 192 kHz dbl `loudnorm`
            // on live streams and videos without `loudnessDb`).
            parts.push("dynaudnorm=f=150:g=15:p=0.9:m=6".into());
        }
    }
    if tuning.gain > 100 {
        parts.push(format!("volume={:.2}", f64::from(tuning.gain) / 100.0));
    }
    if tuning.gain > 100 || (eq == EqPreset::Custom && tuning.bands.iter().any(|&g| g > 0.0)) {
        parts.push("alimiter=limit=0.97:level=false:latency=true".into());
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!("lavfi=[{}]", parts.join(","))
    }
}

#[cfg(all(test, unix, not(target_os = "macos")))]
mod linux_discovery_tests {
    use super::{find_in_dirs, linux_libmpv_dirs};
    use std::ffi::OsString;
    use std::path::PathBuf;

    fn scratch(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("yt-rust-libmpv-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn finds_library_in_later_directory_and_prefers_earlier() {
        let a = scratch("a");
        let b = scratch("b");
        std::fs::write(b.join("libmpv.so.2"), b"").unwrap();
        let names = ["libmpv.so.2", "libmpv.so"];
        assert_eq!(
            find_in_dirs(&names, &[a.clone(), b.clone()]),
            Some(b.join("libmpv.so.2"))
        );
        std::fs::write(a.join("libmpv.so"), b"").unwrap();
        // Both dirs match; the earlier directory wins.
        assert_eq!(
            find_in_dirs(&names, &[a.clone(), b.clone()]),
            Some(a.join("libmpv.so"))
        );
        let _ = std::fs::remove_dir_all(&a);
        let _ = std::fs::remove_dir_all(&b);
    }

    #[test]
    fn missing_library_returns_none() {
        let a = scratch("none");
        assert_eq!(find_in_dirs(&["libmpv.so.2"], &[a.clone()]), None);
        let _ = std::fs::remove_dir_all(&a);
    }

    #[test]
    fn ld_library_path_comes_first_and_empty_entries_are_skipped() {
        let ld = OsString::from("/opt/mpv/lib::/custom/lib");
        let dirs = linux_libmpv_dirs(Some(ld.as_os_str()));
        assert_eq!(dirs[0], PathBuf::from("/opt/mpv/lib"));
        assert_eq!(dirs[1], PathBuf::from("/custom/lib"));
        assert!(dirs.contains(&PathBuf::from("/usr/lib")));
        assert!(dirs.iter().all(|d| !d.as_os_str().is_empty()));
        let without = linux_libmpv_dirs(None);
        assert_eq!(without[0], PathBuf::from("/usr/lib"));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn shared_decoder_respects_software_and_gl() {
        use crate::model::HwdecMode::*;
        assert_eq!(super::embedded_decoder(true, AutoCopy), "d3d11va,d3d11va-copy");
        assert_eq!(super::embedded_decoder(false, AutoCopy), "auto-copy");
        assert_eq!(super::embedded_decoder(true, Software), "no");
        assert_eq!(super::embedded_decoder(false, Nvdec), "nvdec,nvdec-copy,auto-copy");
        assert_eq!(super::embedded_decoder(true, Nvdec), "nvdec-copy,auto-copy");
        assert_eq!(super::embedded_decoder(false, D3d11va), "d3d11va-copy,auto-copy");
        assert_eq!(super::embedded_decoder(true, Dxva2Copy), "dxva2-copy,auto-copy");
    }

    use crate::model::EqPreset;

    use super::{
        AMB_GRID_H, AMB_GRID_W, build_mpv_af_chain, format_mpv_sub_back_color,
        update_smooth_amb_grid,
    };

    #[test]
    fn native_window_failure_restores_embedded_playback() {
        for rejected in ["gpu-context", "vo", "none"] {
            let mut commands = Vec::new();
            super::configure_output(true, "auto-copy", |args| {
                commands.push(args.join(" "));
                args[1] != rejected
            });
            if rejected == "none" {
                assert!(commands.contains(&"set d3d11va-zero-copy yes".to_string()));
                assert_eq!(commands.last().unwrap(), "set vo gpu-next,libmpv");
            } else {
                assert!(commands.ends_with(&[
                    "set vo libmpv".to_string(),
                    "set hwdec auto-copy".to_string(),
                    "disable-section yt-d3d".to_string(),
                ]));
            }
        }
        let mut commands = Vec::new();
        super::configure_output(false, "no", |args| {
            commands.push(args.join(" "));
            true
        });
        assert!(commands.contains(&"set hwdec no".to_string()));
    }

    #[test]
    fn render_stats_split_on_actual_decoder_changes_and_resize() {
        let mut stats = super::RenderStats::default();
        let state = std::sync::Mutex::new(super::ObservedState::default());
        let epoch = state.lock().unwrap().decoder_epoch.clone();
        let mut sample = |name: &str, width| {
            state.lock().unwrap().observe_decoder(name.to_owned());
            let generation = epoch.load(std::sync::atomic::Ordering::Acquire);
            stats.record(std::time::Instant::now(), width, 360, generation, &state);
            stats.frames
        };
        assert_eq!(sample("no", 640), 1);
        assert_eq!(sample("no", 640), 2);
        assert_eq!(sample("nvdec-copy", 640), 1);
        assert_eq!(sample("nvdec-copy", 640), 2);
        state.lock().unwrap().observe_decoder(String::new());
        assert_eq!(sample("nvdec-copy", 640), 1);
        assert_eq!(sample("nvdec-copy", 640), 2);
        assert_eq!(sample("nvdec-copy", 800), 1);
    }

    #[test]
    fn render_stats_discard_samples_before_a_long_pause() {
        let mut stats = super::RenderStats::default();
        let state = std::sync::Mutex::new(super::ObservedState::default());
        let now = std::time::Instant::now();
        stats.record(now - std::time::Duration::from_secs(20), 640, 360, 0, &state);
        stats.record(now, 640, 360, 0, &state);
        assert_eq!(stats.frames, 1);
        assert_eq!(stats.start, Some(now));
    }

    #[test]
    fn video_wake_schedules_one_pass_without_a_settling_repaint() {
        let ctx = egui::Context::default();
        let pass = || {
            let mut output = ctx.run_ui(Default::default(), |_| {});
            output.textures_delta.clear();
            output.viewport_output[&egui::ViewportId::ROOT].repaint_delay
        };
        for _ in 0..5 {
            pass();
        }
        let wakes = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let count = wakes.clone();
        ctx.set_request_repaint_callback(move |_| {
            count.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        });
        for frame in 1..=3 {
            super::request_video_repaint(&ctx);
            assert_eq!(wakes.load(std::sync::atomic::Ordering::Relaxed), frame);
            assert!(!pass().is_zero());
        }
    }

    #[test]
    fn tab_effect_preferences_round_trip() {
        use super::TabEffect;
        for mode in [TabEffect::Off, TabEffect::Mirror, TabEffect::MirrorBlur, TabEffect::SoftBlur] {
            let json = serde_json::to_string(&mode).unwrap();
            assert_eq!(serde_json::from_str::<TabEffect>(&json).unwrap(), mode);
        }
        assert_eq!(TabEffect::from_legacy_glow(false), TabEffect::Off);
        assert_eq!(TabEffect::from_legacy_glow(true), TabEffect::Mirror);
    }

    #[test]
    fn formats_mpv_sub_back_color_hex() {
        assert_eq!(format_mpv_sub_back_color(0.0), "#00000000");
        assert_eq!(format_mpv_sub_back_color(1.0), "#FF000000");
        assert_eq!(format_mpv_sub_back_color(0.5), "#80000000");
        assert_eq!(format_mpv_sub_back_color(1.5), "#FF000000");
    }

    #[test]
    fn editing_a_preset_keeps_its_frequencies_and_other_filters() {
        for preset in EqPreset::ALL {
            let original = super::AudioTuning::default().profile(preset);
            let mut tuning = super::AudioTuning { base: preset, bands: original.db, gain: 100 };
            tuning.bands[2] = -7.5;
            let edited = tuning.profile(EqPreset::Custom);
            assert_eq!(original.hz, edited.hz);
            assert_eq!(original.q, edited.q);
            assert_eq!(edited.db[2], -7.5);
            assert_eq!(edited.db[3], original.db[3]);
            assert_eq!(original.highpass, edited.highpass);
        }
    }

    #[test]
    fn bounds_custom_gain_and_limits_peaks_after_boost() {
        let tuning = super::AudioTuning { bands: [-30., 0., 0., 0., 30.], gain: 255, ..Default::default() };
        let chain = super::tuned_filters(false, EqPreset::Custom, None, tuning);
        assert!(chain.contains("equalizer=f=60:t=q:w=1:g=-12"));
        assert!(chain.contains("equalizer=f=10000:t=q:w=1:g=12,volume=2.00,alimiter"));
        assert_eq!(build_mpv_af_chain(false, EqPreset::Custom), "");
    }

    #[test]
    fn builds_audio_filter_chains() {
        assert_eq!(build_mpv_af_chain(false, EqPreset::Flat), "");
        assert_eq!(
            build_mpv_af_chain(true, EqPreset::Flat),
            "lavfi=[dynaudnorm=f=150:g=15:p=0.9:m=6]"
        );
        let voice = build_mpv_af_chain(true, EqPreset::VoiceClarity);
        assert!(voice.starts_with("lavfi=[highpass=f=95,"));
        assert!(voice.ends_with(",dynaudnorm=f=150:g=15:p=0.9:m=6]"));
        assert!(build_mpv_af_chain(false, EqPreset::BassBoost).contains("equalizer=f=60"));
        assert!(build_mpv_af_chain(false, EqPreset::Music).contains("equalizer=f=10000"));
        assert_eq!(
            super::build_mpv_af_chain_with_loudness(true, EqPreset::Flat, Some(4.5)),
            "lavfi=[volume=-4.50dB]"
        );
        // Quiet tracks (negative loudnessDb) are left untouched like youtube.com.
        assert_eq!(
            super::build_mpv_af_chain_with_loudness(true, EqPreset::Flat, Some(-3.2)),
            ""
        );
    }

    #[test]
    fn flips_and_smooths_live_ambient_grid() {
        let mut raw = [0u8; AMB_GRID_W * AMB_GRID_H * 4];
        // Bottom GL row (y = 0 in GL -> last row after flip) painted red, top GL row painted blue
        for x in 0..AMB_GRID_W {
            let bot_idx = x * 4;
            raw[bot_idx] = 220;
            raw[bot_idx + 1] = 20;
            raw[bot_idx + 2] = 20;
            raw[bot_idx + 3] = 255;

            let top_idx = ((AMB_GRID_H - 1) * AMB_GRID_W + x) * 4;
            raw[top_idx] = 20;
            raw[top_idx + 1] = 40;
            raw[top_idx + 2] = 230;
            raw[top_idx + 3] = 255;
        }
        let mut smooth = [[0.0_f32; 3]; AMB_GRID_W * AMB_GRID_H];
        let snap = update_smooth_amb_grid(&mut smooth, &raw, 1.0);
        // After flip: row 0 is blue, last row is red
        assert!(snap.grid[0][2] > snap.grid[0][0]);
        let last_row_start = (AMB_GRID_H - 1) * AMB_GRID_W;
        assert!(snap.grid[last_row_start][0] > snap.grid[last_row_start][2]);
        assert!(snap.grid[0][2] > snap.grid[last_row_start][2]);
    }
}
