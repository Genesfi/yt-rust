//! Native Windows desktop shell integration:
//! - System Tray icon (`Shell_NotifyIconW`) with dynamic playback context menu
//! - Windows Taskbar thumbnail preview toolbar (`ITaskbarList3`: Prev / Play-Pause / Next)
//! - Main window restore helper when waking from tray

#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShellEvent {
    #[cfg(windows)]
    OpenLink(crate::links::Target),
    ShowWindow,
    TogglePlayPause,
    Prev,
    Next,
    ToggleAlwaysOnTop,
    AudioOutputChanged,
    DisplayChanged,
    SystemResumed,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonitorWorkArea {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub is_primary: bool,
}

impl MonitorWorkArea {
    pub fn width(self) -> i32 {
        (self.right - self.left).max(0)
    }

    pub fn height(self) -> i32 {
        (self.bottom - self.top).max(0)
    }

    pub fn contains_point(self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }

    pub fn intersection_area(self, x: i32, y: i32, w: i32, h: i32) -> i64 {
        let rx0 = x.max(self.left);
        let ry0 = y.max(self.top);
        let rx1 = (x + w.max(0)).min(self.right);
        let ry1 = (y + h.max(0)).min(self.bottom);
        let iw = (rx1 - rx0).max(0) as i64;
        let ih = (ry1 - ry0).max(0) as i64;
        iw * ih
    }

    pub fn clamp_pos(self, x: i32, y: i32, w: i32, h: i32, margin: i32) -> (i32, i32) {
        let m_x = if self.width() >= w + margin * 2 {
            margin
        } else {
            0
        };
        let m_y = if self.height() >= h + margin * 2 {
            margin
        } else {
            0
        };
        let min_x = self.left + m_x;
        let max_x = (self.right - w - m_x).max(min_x);
        let min_y = self.top + m_y;
        let max_y = (self.bottom - h - m_y).max(min_y);
        (x.clamp(min_x, max_x), y.clamp(min_y, max_y))
    }
}

/// Resolves a safe `(x, y)` position for a floating PiP window of size `(w, h)` across active monitors.
/// - Preserves `saved_pos` on its monitor when that monitor is still active.
/// - Relocates smoothly onto the primary monitor when the previous monitor was disconnected.
/// - Defaults to bottom-right of the anchor window's monitor (or primary) on first use.
pub fn resolve_safe_window_pos(
    saved_pos: Option<(i32, i32)>,
    size: (i32, i32),
    anchor_rect: Option<(i32, i32, i32, i32)>,
    monitors: &[MonitorWorkArea],
) -> Option<(i32, i32)> {
    let w = size.0.max(1);
    let h = size.1.max(1);
    if monitors.is_empty() {
        return saved_pos;
    }
    let primary = monitors
        .iter()
        .copied()
        .find(|m| m.is_primary)
        .unwrap_or(monitors[0]);

    if let Some((sx, sy)) = saved_pos {
        let cx = sx + w / 2;
        let cy = sy + h / 2;
        let total_area = (w as i64) * (h as i64);
        let matched = monitors
            .iter()
            .copied()
            .find(|m| m.contains_point(cx, cy))
            .or_else(|| {
                monitors
                    .iter()
                    .copied()
                    .map(|m| (m, m.intersection_area(sx, sy, w, h)))
                    .filter(|(_, area)| *area * 100 >= total_area * 40)
                    .max_by_key(|(_, area)| *area)
                    .map(|(m, _)| m)
            });
        return if let Some(mon) = matched {
            Some(mon.clamp_pos(sx, sy, w, h, 0))
        } else {
            // Previous monitor is gone (e.g. secondary display unplugged): relocate onto primary safely.
            Some(primary.clamp_pos(sx, sy, w, h, 16))
        };
    }

    let target_mon = anchor_rect
        .and_then(|(l, t, r, b)| {
            let cx = l + (r - l) / 2;
            let cy = t + (b - t) / 2;
            monitors.iter().copied().find(|m| m.contains_point(cx, cy))
        })
        .unwrap_or(primary);

    let x = target_mon.right - w - 24;
    let y = target_mon.bottom - h - 24;
    Some(target_mon.clamp_pos(x, y, w, h, 12))
}

/// If a live window rect `(left, top, right, bottom)` is no longer sufficiently visible on any active
/// monitor work area (for example after unplugging monitor 2), returns a safe `(x, y)` on the primary monitor.
pub fn rescue_offscreen_window_pos(
    rect: (i32, i32, i32, i32),
    monitors: &[MonitorWorkArea],
) -> Option<(i32, i32)> {
    if monitors.is_empty() {
        return None;
    }
    let (l, t, r, b) = rect;
    let w = (r - l).max(1);
    let h = (b - t).max(1);
    let total_area = (w as i64) * (h as i64);
    let cx = l + w / 2;
    let cy = t + h / 2;

    let best_area = monitors
        .iter()
        .map(|m| m.intersection_area(l, t, w, h))
        .max()
        .unwrap_or(0);
    let center_on_any = monitors.iter().any(|m| m.contains_point(cx, cy));

    if best_area * 100 >= total_area * 50 || (center_on_any && best_area * 100 >= total_area * 35) {
        return None;
    }

    let primary = monitors
        .iter()
        .copied()
        .find(|m| m.is_primary)
        .unwrap_or(monitors[0]);
    Some(primary.clamp_pos(l, t, w, h, 16))
}

/// Clamps a video aspect ratio (`width / height`) to a safe floating-PiP range,
/// falling back to `16:9` when metadata is missing or invalid.
pub fn sanitize_pip_aspect(aspect: f64) -> f64 {
    if aspect.is_finite() && aspect > 0.0 {
        aspect.clamp(0.5, 2.5)
    } else {
        16.0 / 9.0
    }
}

/// Computes effective `(min_size, max_size)` that both preserve `aspect` and stay inside
/// `[min_box, max_box]`.
pub fn pip_size_bounds_for_aspect(
    aspect: f64,
    min_box: (f32, f32),
    max_box: (f32, f32),
) -> ((f32, f32), (f32, f32)) {
    let a = sanitize_pip_aspect(aspect) as f32;
    let max_w_box = max_box.0.max(1.0);
    let max_h_box = max_box.1.max(1.0);
    let min_w_box = min_box.0.clamp(1.0, max_w_box);
    let min_h_box = min_box.1.clamp(1.0, max_h_box);

    let max_w = max_w_box.min(max_h_box * a).max(1.0);
    let min_w = min_w_box.max(min_h_box * a).min(max_w).max(1.0);
    let max_h = (max_w / a).round().clamp(1.0, max_h_box);
    let min_h = (min_w / a).round().clamp(1.0, max_h);
    ((min_w.round(), min_h), (max_w.round(), max_h))
}

/// Fits a proposed `(w, h)` size to `aspect` while preserving perceived area and staying
/// within `pip_size_bounds_for_aspect`.
pub fn fit_pip_size_to_aspect(
    proposed: (f32, f32),
    aspect: f64,
    min_box: (f32, f32),
    max_box: (f32, f32),
) -> (f32, f32) {
    let a = sanitize_pip_aspect(aspect) as f32;
    let ((min_w, _), (max_w, _)) = pip_size_bounds_for_aspect(a as f64, min_box, max_box);
    let area = proposed.0.max(1.0) * proposed.1.max(1.0);
    let target_w = (area * a).sqrt().clamp(min_w, max_w);
    let target_h = (target_w / a).round().max(1.0);
    (target_w.round(), target_h)
}

/// Adjusts a proposed Windows `WM_SIZING` window rectangle so its client area preserves `aspect`
/// and stays inside `[min_client_box, max_client_box]`, anchoring the dragged edge's opposite side.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn lock_aspect_resize_rect(
    edge: usize,
    proposed: (i32, i32, i32, i32),
    current: (i32, i32, i32, i32),
    nc_overhead: (i32, i32),
    aspect: f64,
    min_client_box: (i32, i32),
    max_client_box: (i32, i32),
) -> (i32, i32, i32, i32) {
    let a = sanitize_pip_aspect(aspect);
    let (nc_w, nc_h) = (nc_overhead.0.max(0), nc_overhead.1.max(0));
    let (l, t, r, b) = proposed;
    let (old_l, old_t, old_r, old_b) = current;

    let prop_w = (r - l - nc_w).max(1) as f64;
    let prop_h = (b - t - nc_h).max(1) as f64;
    let old_w = (old_r - old_l - nc_w).max(1) as f64;
    let old_h = (old_b - old_t - nc_h).max(1) as f64;

    let drive_by_width = match edge {
        1 | 2 => true,  // WMSZ_LEFT | WMSZ_RIGHT
        3 | 6 => false, // WMSZ_TOP | WMSZ_BOTTOM
        _ => {
            let dw = (prop_w - old_w).abs() / old_w;
            let dh = (prop_h - old_h).abs() / old_h;
            dw >= dh
        }
    };

    let raw_w = if drive_by_width { prop_w } else { prop_h * a };
    let ((min_w, _), (max_w, _)) = pip_size_bounds_for_aspect(
        a,
        (min_client_box.0 as f32, min_client_box.1 as f32),
        (max_client_box.0 as f32, max_client_box.1 as f32),
    );
    let cw = raw_w.clamp(min_w as f64, max_w as f64).round() as i32;
    let ch = ((cw as f64) / a).round().max(1.0) as i32;
    let win_w = cw + nc_w;
    let win_h = ch + nc_h;

    let (out_l, out_r) = match edge {
        1 | 4 | 7 => (r - win_w, r),
        2 | 5 | 8 => (l, l + win_w),
        _ => {
            let cx = (old_l + old_r) / 2;
            let nl = cx - win_w / 2;
            (nl, nl + win_w)
        }
    };
    let (out_t, out_b) = match edge {
        3 | 4 | 5 => (b - win_h, b),
        6 | 7 | 8 => (t, t + win_h),
        _ => {
            let cy = (old_t + old_b) / 2;
            let nt = cy - win_h / 2;
            (nt, nt + win_h)
        }
    };
    (out_l, out_t, out_r, out_b)
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
    use std::sync::{Arc, OnceLock};

    use crossbeam_channel::{Receiver, Sender, unbounded};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    use super::ShellEvent;

    type Hwnd = *mut c_void;
    type Hicon = *mut c_void;
    type Hmenu = *mut c_void;
    type Hbitmap = *mut c_void;
    type Hmodule = *mut c_void;
    type Hresult = i32;

    const WM_NULL: u32 = 0x0000;
    const WM_DESTROY: u32 = 0x0002;
    const WM_CLOSE: u32 = 0x0010;
    const WM_GETICON: u32 = 0x007F;
    const WM_DISPLAYCHANGE: u32 = 0x007E;
    const WM_SIZING: u32 = 0x0214;
    const WM_POWERBROADCAST: u32 = 0x0218;
    const PBT_APMRESUMESUSPEND: usize = 0x0007;
    const PBT_APMRESUMEAUTOMATIC: usize = 0x0012;
    const DEVICE_STATE_ACTIVE: u32 = 0x0000_0001;
    const WM_COMMAND: u32 = 0x0111;
    const MONITORINFOF_PRIMARY: u32 = 0x0000_0001;
    const WM_LBUTTONUP: u32 = 0x0202;
    const WM_LBUTTONDBLCLK: u32 = 0x0203;
    const WM_RBUTTONUP: u32 = 0x0205;
    const WM_CONTEXTMENU: u32 = 0x007B;
    const WM_APP_TRAY: u32 = 0x8000 + 42;
    const WM_APP_UPDATE_TIP: u32 = 0x8000 + 43;

    const GWLP_WNDPROC: i32 = -4;
    const HWND_MESSAGE: Hwnd = -3isize as Hwnd;
    const ICON_SMALL: usize = 0;
    const ICON_BIG: usize = 1;
    const IDI_APPLICATION: *const u16 = 32512 as *const u16;
    const SW_SHOW: i32 = 5;
    const SW_RESTORE: i32 = 9;

    const NIM_ADD: u32 = 0x0000_0000;
    const NIM_MODIFY: u32 = 0x0000_0001;
    const NIM_DELETE: u32 = 0x0000_0002;
    const NIF_MESSAGE: u32 = 0x0000_0001;
    const NIF_ICON: u32 = 0x0000_0002;
    const NIF_TIP: u32 = 0x0000_0004;

    const MF_STRING: u32 = 0x0000_0000;
    const MF_CHECKED: u32 = 0x0000_0008;
    const MF_SEPARATOR: u32 = 0x0000_0800;
    const TPM_RIGHTALIGN: u32 = 0x0008;
    const TPM_BOTTOMALIGN: u32 = 0x0020;
    const TPM_RETURNCMD: u32 = 0x0100;
    const TPM_NONOTIFY: u32 = 0x0080;

    const MENU_ID_SHOW: usize = 1001;
    const MENU_ID_PLAY: usize = 1002;
    const MENU_ID_PREV: usize = 1003;
    const MENU_ID_NEXT: usize = 1004;
    const MENU_ID_TOP: usize = 1005;
    const MENU_ID_QUIT: usize = 1006;

    const THB_ID_PREV: u32 = 201;
    const THB_ID_PLAY: u32 = 202;
    const THB_ID_NEXT: u32 = 203;
    const THBN_CLICKED: u16 = 0x1800;
    const THB_ICON: i32 = 0x0000_0002;
    const THB_TOOLTIP: i32 = 0x0000_0004;
    const THB_FLAGS: i32 = 0x0000_0008;
    const THBF_ENABLED: i32 = 0x0000_0000;

    const COINIT_APARTMENTTHREADED: u32 = 0x2;
    const COINIT_MULTITHREADED: u32 = 0x0;
    const CLSCTX_INPROC_SERVER: u32 = 0x1;
    const CLSCTX_ALL: u32 = 0x17;
    const S_OK: Hresult = 0;
    const E_NOINTERFACE: Hresult = 0x8000_4002_u32 as i32;
    const E_POINTER: Hresult = 0x8000_4003_u32 as i32;
    const E_RENDER: u32 = 0;
    const E_CONSOLE: u32 = 0;
    const E_MULTIMEDIA: u32 = 1;
    const INFINITE: u32 = 0xFFFF_FFFF;

    #[repr(C)]
    #[derive(Clone, Copy, PartialEq, Eq)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    const IID_IUNKNOWN: Guid = Guid {
        data1: 0x0000_0000,
        data2: 0x0000,
        data3: 0x0000,
        data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
    };
    const CLSID_MMDEVICE_ENUMERATOR: Guid = Guid {
        data1: 0xBCDE_0395,
        data2: 0xE52F,
        data3: 0x467C,
        data4: [0x8E, 0x3D, 0xC4, 0x57, 0x92, 0x91, 0x69, 0x2E],
    };
    const IID_IMMDEVICE_ENUMERATOR: Guid = Guid {
        data1: 0xA956_64D2,
        data2: 0x9614,
        data3: 0x4F35,
        data4: [0xA7, 0x46, 0xDE, 0x8D, 0xB6, 0x36, 0x17, 0xE6],
    };
    const IID_IMMNOTIFICATION_CLIENT: Guid = Guid {
        data1: 0x7991_EEC9,
        data2: 0x7E89,
        data3: 0x4D85,
        data4: [0x83, 0x90, 0x6C, 0x70, 0x3C, 0xEC, 0x60, 0xC0],
    };

    const CLSID_TASKBAR_LIST: Guid = Guid {
        data1: 0x56FD_F344,
        data2: 0xFD6D,
        data3: 0x11D0,
        data4: [0x95, 0x8A, 0x00, 0x60, 0x97, 0xC9, 0xA0, 0x90],
    };
    const IID_ITASKBAR_LIST3: Guid = Guid {
        data1: 0xEA1A_FB91,
        data2: 0x9E28,
        data3: 0x4B86,
        data4: [0x90, 0xE9, 0x9E, 0x9F, 0x8A, 0x5E, 0xEF, 0xAF],
    };

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct WinRect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    struct MonitorInfo {
        cb_size: u32,
        rc_monitor: WinRect,
        rc_work: WinRect,
        dw_flags: u32,
    }

    #[repr(C)]
    struct Msg {
        hwnd: Hwnd,
        message: u32,
        w_param: usize,
        l_param: isize,
        time: u32,
        pt: Point,
        l_private: u32,
    }

    #[repr(C)]
    struct WndClassW {
        style: u32,
        lpfn_wnd_proc: unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize,
        cb_cls_extra: i32,
        cb_wnd_extra: i32,
        h_instance: Hmodule,
        h_icon: Hicon,
        h_cursor: *mut c_void,
        hbr_background: *mut c_void,
        lpsz_menu_name: *const u16,
        lpsz_class_name: *const u16,
    }

    #[repr(C)]
    union NotifyIconTimeout {
        timeout: u32,
        version: u32,
    }

    #[repr(C)]
    struct NotifyIconDataW {
        cb_size: u32,
        hwnd: Hwnd,
        id: u32,
        flags: u32,
        callback_message: u32,
        icon: Hicon,
        tip: [u16; 128],
        state: u32,
        state_mask: u32,
        info: [u16; 256],
        u: NotifyIconTimeout,
        info_title: [u16; 64],
        info_flags: u32,
        guid_item: Guid,
        balloon_icon: Hicon,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct ThumbButton {
        mask: i32,
        id: u32,
        bitmap: u32,
        icon: Hicon,
        tip: [u16; 260],
        flags: i32,
    }

    #[repr(C)]
    struct IconInfo {
        f_icon: i32,
        x_hotspot: u32,
        y_hotspot: u32,
        hbm_mask: Hbitmap,
        hbm_color: Hbitmap,
    }

    #[repr(C)]
    struct ITaskbarList3Vtbl {
        // IUnknown (0..2)
        query_interface: usize,
        add_ref: usize,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        // ITaskbarList (3..7)
        hr_init: unsafe extern "system" fn(*mut c_void) -> Hresult,
        add_tab: usize,
        delete_tab: usize,
        activate_tab: usize,
        set_active_alt: usize,
        // ITaskbarList2 (8)
        mark_fullscreen_window: usize,
        // ITaskbarList3 (9..20)
        set_progress_value: usize,
        set_progress_state: usize,
        register_tab: usize,
        unregister_tab: usize,
        set_tab_order: usize,
        set_tab_active: usize,
        thumb_bar_add_buttons:
            unsafe extern "system" fn(*mut c_void, Hwnd, u32, *const ThumbButton) -> Hresult,
        thumb_bar_update_buttons:
            unsafe extern "system" fn(*mut c_void, Hwnd, u32, *const ThumbButton) -> Hresult,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn RegisterClassW(wc: *const WndClassW) -> u16;
        fn CreateWindowExW(
            ex_style: u32,
            class_name: *const u16,
            window_name: *const u16,
            style: u32,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            parent: Hwnd,
            menu: Hmenu,
            instance: Hmodule,
            param: *mut c_void,
        ) -> Hwnd;
        fn DefWindowProcW(hwnd: Hwnd, msg: u32, wp: usize, lp: isize) -> isize;
        fn PostMessageW(hwnd: Hwnd, msg: u32, wp: usize, lp: isize) -> i32;
        fn SendMessageW(hwnd: Hwnd, msg: u32, wp: usize, lp: isize) -> isize;
        fn GetMessageW(msg: *mut Msg, hwnd: Hwnd, min: u32, max: u32) -> i32;
        fn TranslateMessage(msg: *const Msg) -> i32;
        fn DispatchMessageW(msg: *const Msg) -> isize;
        fn PostQuitMessage(exit_code: i32);
        fn DestroyWindow(hwnd: Hwnd) -> i32;
        fn LoadIconW(instance: Hmodule, name: *const u16) -> Hicon;
        fn CreatePopupMenu() -> Hmenu;
        fn AppendMenuW(menu: Hmenu, flags: u32, id: usize, text: *const u16) -> i32;
        fn TrackPopupMenu(
            menu: Hmenu,
            flags: u32,
            x: i32,
            y: i32,
            reserved: i32,
            hwnd: Hwnd,
            rect: *const c_void,
        ) -> i32;
        fn DestroyMenu(menu: Hmenu) -> i32;
        fn GetCursorPos(pt: *mut Point) -> i32;
        fn SetForegroundWindow(hwnd: Hwnd) -> i32;
        fn ShowWindow(hwnd: Hwnd, cmd: i32) -> i32;
        fn IsIconic(hwnd: Hwnd) -> i32;
        fn IsWindowVisible(hwnd: Hwnd) -> i32;
        fn CreateIconIndirect(info: *const IconInfo) -> Hicon;
        fn DestroyIcon(icon: Hicon) -> i32;
        fn RegisterWindowMessageW(name: *const u16) -> u32;
        fn SetWindowLongPtrW(hwnd: Hwnd, index: i32, new_long: isize) -> isize;
        fn CallWindowProcW(
            prev: isize,
            hwnd: Hwnd,
            msg: u32,
            wp: usize,
            lp: isize,
        ) -> isize;
        fn EnumDisplayMonitors(
            hdc: *mut c_void,
            lprc_clip: *const WinRect,
            lpfn_enum: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut WinRect, isize) -> i32,
            dw_data: isize,
        ) -> i32;
        fn GetMonitorInfoW(hmonitor: *mut c_void, lpmi: *mut MonitorInfo) -> i32;
        fn GetWindowRect(hwnd: Hwnd, lp_rect: *mut WinRect) -> i32;
        fn GetClientRect(hwnd: Hwnd, lp_rect: *mut WinRect) -> i32;
    }

    unsafe extern "system" fn enum_monitors_proc(
        hmonitor: *mut c_void,
        _hdc: *mut c_void,
        _lprc: *mut WinRect,
        dw_data: isize,
    ) -> i32 {
        if dw_data == 0 {
            return 0;
        }
        let mut mi = MonitorInfo {
            cb_size: std::mem::size_of::<MonitorInfo>() as u32,
            rc_monitor: WinRect::default(),
            rc_work: WinRect::default(),
            dw_flags: 0,
        };
        if unsafe { GetMonitorInfoW(hmonitor, &mut mi) } != 0 {
            let out = unsafe { &mut *(dw_data as *mut Vec<super::MonitorWorkArea>) };
            out.push(super::MonitorWorkArea {
                left: mi.rc_work.left,
                top: mi.rc_work.top,
                right: mi.rc_work.right,
                bottom: mi.rc_work.bottom,
                is_primary: (mi.dw_flags & MONITORINFOF_PRIMARY) != 0,
            });
        }
        1
    }

    pub fn enumerate_monitor_work_areas() -> Vec<super::MonitorWorkArea> {
        let mut out: Vec<super::MonitorWorkArea> = Vec::new();
        unsafe {
            EnumDisplayMonitors(
                std::ptr::null_mut(),
                std::ptr::null(),
                enum_monitors_proc,
                (&mut out as *mut Vec<super::MonitorWorkArea>) as isize,
            );
        }
        out
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(name: *const u16) -> Hmodule;
        fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
        fn GlobalLock(hmem: *mut c_void) -> *mut u8;
        fn GlobalUnlock(hmem: *mut c_void) -> i32;
        fn GlobalFree(hmem: *mut c_void) -> *mut c_void;
        fn CreateEventW(
            attrs: *mut c_void,
            manual_reset: i32,
            initial_state: i32,
            name: *const u16,
        ) -> *mut c_void;
        fn SetEvent(handle: *mut c_void) -> i32;
        fn WaitForSingleObject(handle: *mut c_void, millis: u32) -> u32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenClipboard(hwnd_new_owner: Hwnd) -> i32;
        fn EmptyClipboard() -> i32;
        fn SetClipboardData(format: u32, mem: *mut c_void) -> *mut c_void;
        fn CloseClipboard() -> i32;
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn Shell_NotifyIconW(message: u32, data: *const NotifyIconDataW) -> i32;
    }

    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn CreateBitmap(
            w: i32,
            h: i32,
            planes: u32,
            bpp: u32,
            bits: *const c_void,
        ) -> Hbitmap;
        fn CreateRectRgn(left: i32, top: i32, right: i32, bottom: i32) -> *mut c_void;
        fn DeleteObject(obj: *mut c_void) -> i32;
    }

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(reserved: *mut c_void, coinit: u32) -> Hresult;
        fn CoUninitialize();
        fn CoCreateInstance(
            rclsid: *const Guid,
            outer: *mut c_void,
            clsctx: u32,
            riid: *const Guid,
            ppv: *mut *mut c_void,
        ) -> Hresult;
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct PropertyKey {
        fmtid: Guid,
        pid: u32,
    }

    #[repr(C)]
    struct IMMDeviceEnumeratorVtbl {
        query_interface: usize,
        add_ref: usize,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        enum_audio_endpoints: usize,
        get_default_audio_endpoint: usize,
        get_device: usize,
        register_endpoint_notification_callback:
            unsafe extern "system" fn(*mut c_void, *mut c_void) -> Hresult,
        unregister_endpoint_notification_callback:
            unsafe extern "system" fn(*mut c_void, *mut c_void) -> Hresult,
    }

    #[repr(C)]
    struct IMMNotificationClientVtbl {
        query_interface:
            unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult,
        add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        on_device_state_changed:
            unsafe extern "system" fn(*mut c_void, *const u16, u32) -> Hresult,
        on_device_added: unsafe extern "system" fn(*mut c_void, *const u16) -> Hresult,
        on_device_removed: unsafe extern "system" fn(*mut c_void, *const u16) -> Hresult,
        on_default_device_changed:
            unsafe extern "system" fn(*mut c_void, u32, u32, *const u16) -> Hresult,
        on_property_value_changed:
            unsafe extern "system" fn(*mut c_void, *const u16, PropertyKey) -> Hresult,
    }

    #[repr(C)]
    struct AudioNotifyClient {
        vtbl: *const IMMNotificationClientVtbl,
        ref_count: std::sync::atomic::AtomicU32,
        tx: Sender<ShellEvent>,
        wake: Arc<dyn Fn() + Send + Sync>,
    }

    static AUDIO_NOTIFY_VTBL: IMMNotificationClientVtbl = IMMNotificationClientVtbl {
        query_interface: audio_qi,
        add_ref: audio_add_ref,
        release: audio_release,
        on_device_state_changed: audio_on_state_changed,
        on_device_added: audio_on_added,
        on_device_removed: audio_on_removed,
        on_default_device_changed: audio_on_default_changed,
        on_property_value_changed: audio_on_prop_changed,
    };

    unsafe extern "system" fn audio_qi(
        this: *mut c_void,
        riid: *const Guid,
        ppv: *mut *mut c_void,
    ) -> Hresult {
        if ppv.is_null() {
            return E_POINTER;
        }
        unsafe {
            *ppv = std::ptr::null_mut();
            if riid.is_null() {
                return E_NOINTERFACE;
            }
            let id = *riid;
            if id == IID_IUNKNOWN || id == IID_IMMNOTIFICATION_CLIENT {
                *ppv = this;
                audio_add_ref(this);
                return S_OK;
            }
        }
        E_NOINTERFACE
    }

    unsafe extern "system" fn audio_add_ref(this: *mut c_void) -> u32 {
        let obj = unsafe { &*(this as *const AudioNotifyClient) };
        obj.ref_count.fetch_add(1, Ordering::Relaxed) + 1
    }

    unsafe extern "system" fn audio_release(this: *mut c_void) -> u32 {
        let obj = unsafe { &*(this as *const AudioNotifyClient) };
        let prev = obj.ref_count.fetch_sub(1, Ordering::Release);
        if prev == 1 {
            std::sync::atomic::fence(Ordering::Acquire);
            unsafe {
                drop(Box::from_raw(this as *mut AudioNotifyClient));
            }
        }
        prev.saturating_sub(1)
    }

    static LAST_DEFAULT_AUDIO: std::sync::OnceLock<
        std::sync::Mutex<(String, std::time::Instant)>,
    > = std::sync::OnceLock::new();

    unsafe fn utf16_ptr_to_string(ptr: *const u16) -> String {
        if ptr.is_null() {
            return String::new();
        }
        let mut len = 0usize;
        while len < 512 && unsafe { *ptr.add(len) } != 0 {
            len += 1;
        }
        let slice = unsafe { std::slice::from_raw_parts(ptr, len) };
        String::from_utf16_lossy(slice)
    }

    fn emit_audio_output_changed(this: *mut c_void) {
        if this.is_null() {
            return;
        }
        let obj = unsafe { &*(this as *const AudioNotifyClient) };
        let _ = obj.tx.send(ShellEvent::AudioOutputChanged);
        (obj.wake)();
    }

    fn trigger_instant_audio_reload(device_id: String, reason: &'static str, only_if_null: bool) {
        // Deduplicate paired eConsole + eMultimedia callbacks for the exact same device_id
        // fired milliseconds apart, while letting a switch to a DIFFERENT device fire immediately.
        let slot = LAST_DEFAULT_AUDIO.get_or_init(|| {
            std::sync::Mutex::new((
                String::new(),
                std::time::Instant::now() - std::time::Duration::from_secs(10),
            ))
        });
        if let Ok(mut guard) = slot.lock() {
            if !device_id.is_empty()
                && guard.0 == device_id
                && guard.1.elapsed() < std::time::Duration::from_millis(250)
            {
                return;
            }
            *guard = (device_id, std::time::Instant::now());
        }
        // Dispatch off the COM notification thread so IMMNotificationClient returns S_OK in <10us.
        let _ = std::thread::Builder::new()
            .name("yt-rust-ao-switch".into())
            .spawn(move || {
                if only_if_null {
                    crate::mpv::reload_null_audio_outputs_now(reason);
                } else {
                    crate::mpv::reload_auto_audio_outputs_now(reason);
                }
            });
    }

    unsafe extern "system" fn audio_on_state_changed(
        this: *mut c_void,
        pwstr_device_id: *const u16,
        dw_new_state: u32,
    ) -> Hresult {
        if dw_new_state == DEVICE_STATE_ACTIVE {
            let dev_id = unsafe { utf16_ptr_to_string(pwstr_device_id) };
            // Only reload players that fell back to `null` AO so healthy Bluetooth/WASAPI
            // sessions aren't hit with an unnecessary 1–5s reconnect + audio sync delay.
            trigger_instant_audio_reload(dev_id, "device_state_active", true);
        } else {
            let _ = std::thread::spawn(crate::mpv::refresh_all_audio_device_lists);
        }
        emit_audio_output_changed(this);
        S_OK
    }

    unsafe extern "system" fn audio_on_added(
        this: *mut c_void,
        _pwstr_device_id: *const u16,
    ) -> Hresult {
        let _ = std::thread::spawn(crate::mpv::refresh_all_audio_device_lists);
        emit_audio_output_changed(this);
        S_OK
    }

    unsafe extern "system" fn audio_on_removed(
        this: *mut c_void,
        _pwstr_device_id: *const u16,
    ) -> Hresult {
        let _ = std::thread::spawn(crate::mpv::refresh_all_audio_device_lists);
        emit_audio_output_changed(this);
        S_OK
    }

    unsafe extern "system" fn audio_on_default_changed(
        this: *mut c_void,
        flow: u32,
        role: u32,
        pwstr_default_device_id: *const u16,
    ) -> Hresult {
        if flow == E_RENDER && (role == E_CONSOLE || role == E_MULTIMEDIA) {
            let dev_id = unsafe { utf16_ptr_to_string(pwstr_default_device_id) };
            trigger_instant_audio_reload(dev_id, "default_device_changed", false);
            emit_audio_output_changed(this);
        }
        S_OK
    }

    unsafe extern "system" fn audio_on_prop_changed(
        _this: *mut c_void,
        _pwstr_device_id: *const u16,
        _key: PropertyKey,
    ) -> Hresult {
        S_OK
    }

    fn spawn_audio_device_watcher(
        tx: Sender<ShellEvent>,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> usize {
        let stop_ev = unsafe { CreateEventW(std::ptr::null_mut(), 1, 0, std::ptr::null()) };
        if stop_ev.is_null() {
            return 0;
        }
        let ev_addr = stop_ev as usize;
        let _ = std::thread::Builder::new()
            .name("yt-rust-audio-watch".into())
            .spawn(move || unsafe {
                let hr_init = CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED);
                let mut enumerator: *mut c_void = std::ptr::null_mut();
                let hr = CoCreateInstance(
                    &CLSID_MMDEVICE_ENUMERATOR,
                    std::ptr::null_mut(),
                    CLSCTX_ALL,
                    &IID_IMMDEVICE_ENUMERATOR,
                    &mut enumerator,
                );
                if hr >= 0 && !enumerator.is_null() {
                    let client_ptr = Box::into_raw(Box::new(AudioNotifyClient {
                        vtbl: &AUDIO_NOTIFY_VTBL,
                        ref_count: std::sync::atomic::AtomicU32::new(1),
                        tx,
                        wake,
                    })) as *mut c_void;
                    let vtbl = &*(*(enumerator as *const *const IMMDeviceEnumeratorVtbl));
                    let reg_hr = (vtbl.register_endpoint_notification_callback)(
                        enumerator,
                        client_ptr,
                    );
                    if reg_hr >= 0 {
                        WaitForSingleObject(ev_addr as *mut c_void, INFINITE);
                        let _ = (vtbl.unregister_endpoint_notification_callback)(
                            enumerator,
                            client_ptr,
                        );
                    }
                    audio_release(client_ptr);
                    (vtbl.release)(enumerator);
                } else {
                    WaitForSingleObject(ev_addr as *mut c_void, INFINITE);
                }
                CloseHandle(ev_addr as *mut c_void);
                if hr_init >= 0 {
                    CoUninitialize();
                }
            });
        ev_addr
    }

    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: Hwnd,
            attr: u32,
            val: *const c_void,
            size: u32,
        ) -> Hresult;
        fn DwmEnableBlurBehindWindow(hwnd: Hwnd, config: *const BlurBehind) -> Hresult;
        fn DwmExtendFrameIntoClientArea(hwnd: Hwnd, margins: *const Margins) -> Hresult;
    }

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegGetValueW(
            hkey: isize,
            sub_key: *const u16,
            value: *const u16,
            flags: u32,
            pdw_type: *mut u32,
            pv_data: *mut c_void,
            pcb_data: *mut u32,
        ) -> i32;
    }

    #[repr(C)]
    struct BlurBehind {
        flags: u32,
        enabled: i32,
        region: *mut c_void,
        transition_on_maximized: i32,
    }

    // Match winit's empty blur region when restoring a translucent window.
    // DWM copies the region, so ownership stays with this caller.
    fn set_backdrop_transparency(hwnd: Hwnd, enabled: bool) {
        const ENABLE: u32 = 1;
        const BLUR_REGION: u32 = 2;
        unsafe {
            let region = if enabled {
                CreateRectRgn(0, 0, -1, -1)
            } else {
                std::ptr::null_mut()
            };
            if enabled && region.is_null() {
                return;
            }
            let config = BlurBehind {
                flags: if enabled { ENABLE | BLUR_REGION } else { ENABLE },
                enabled: i32::from(enabled),
                region,
                transition_on_maximized: 0,
            };
            let hr = DwmEnableBlurBehindWindow(hwnd, &config);
            if !region.is_null() {
                DeleteObject(region);
            }
            if hr < 0 {
                log::warn!("DWM transparency change failed: {hr:#x}");
            }
        }
    }

    #[repr(C)]
    struct Margins {
        left: i32,
        right: i32,
        top: i32,
        bottom: i32,
    }

    #[repr(C)]
    struct BitmapInfoHeader {
        bi_size: u32,
        bi_width: i32,
        bi_height: i32,
        bi_planes: u16,
        bi_bit_count: u16,
        bi_compression: u32,
        bi_size_image: u32,
        bi_x_pels_per_meter: i32,
        bi_y_pels_per_meter: i32,
        bi_clr_used: u32,
        bi_clr_important: u32,
    }

    pub fn copy_png_to_clipboard(png_bytes: &[u8]) -> anyhow::Result<()> {
        const CF_DIB: u32 = 8;
        const GMEM_MOVEABLE: u32 = 0x0002;
        const BI_RGB: u32 = 0;

        let rgba = image::load_from_memory(png_bytes)?.to_rgba8();
        let w = rgba.width() as usize;
        let h = rgba.height() as usize;
        anyhow::ensure!(w > 0 && h > 0, "Empty image");

        let hdr_size = std::mem::size_of::<BitmapInfoHeader>();
        let pixel_bytes = w.saturating_mul(h).saturating_mul(4);
        let total_bytes = hdr_size.saturating_add(pixel_bytes);

        let hdr = BitmapInfoHeader {
            bi_size: hdr_size as u32,
            bi_width: w as i32,
            bi_height: h as i32,
            bi_planes: 1,
            bi_bit_count: 32,
            bi_compression: BI_RGB,
            bi_size_image: pixel_bytes as u32,
            bi_x_pels_per_meter: 0,
            bi_y_pels_per_meter: 0,
            bi_clr_used: 0,
            bi_clr_important: 0,
        };

        unsafe {
            let hmem = GlobalAlloc(GMEM_MOVEABLE, total_bytes);
            anyhow::ensure!(!hmem.is_null(), "GlobalAlloc failed");
            let dst = GlobalLock(hmem);
            if dst.is_null() {
                GlobalFree(hmem);
                anyhow::bail!("GlobalLock failed");
            }
            std::ptr::copy_nonoverlapping(
                (&hdr as *const BitmapInfoHeader) as *const u8,
                dst,
                hdr_size,
            );
            let px_dst = std::slice::from_raw_parts_mut(dst.add(hdr_size), pixel_bytes);
            let src = rgba.as_raw();
            for y in 0..h {
                // Bottom-up DIB row order
                let src_row = (h - 1 - y) * w * 4;
                let dst_row = y * w * 4;
                for x in 0..w {
                    let s = src_row + x * 4;
                    let d = dst_row + x * 4;
                    px_dst[d] = src[s + 2];
                    px_dst[d + 1] = src[s + 1];
                    px_dst[d + 2] = src[s];
                    px_dst[d + 3] = src[s + 3];
                }
            }
            GlobalUnlock(hmem);

            if OpenClipboard(std::ptr::null_mut()) == 0 {
                GlobalFree(hmem);
                anyhow::bail!("OpenClipboard failed");
            }
            EmptyClipboard();
            let res = SetClipboardData(CF_DIB, hmem);
            CloseClipboard();
            if res.is_null() {
                GlobalFree(hmem);
                anyhow::bail!("SetClipboardData failed");
            }
        }
        Ok(())
    }

    pub fn windows_backdrop_supported() -> bool {
        static CACHED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *CACHED.get_or_init(|| {
            const HKEY_LOCAL_MACHINE: isize = -2147483646; // 0x80000002
            const RRF_RT_REG_SZ: u32 = 0x0000_0002;
            let sub = wide_z(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
            let val = wide_z("CurrentBuildNumber");
            let mut buf = [0u16; 16];
            let mut size = std::mem::size_of_val(&buf) as u32;
            let rc = unsafe {
                RegGetValueW(
                    HKEY_LOCAL_MACHINE,
                    sub.as_ptr(),
                    val.as_ptr(),
                    RRF_RT_REG_SZ,
                    std::ptr::null_mut(),
                    buf.as_mut_ptr() as *mut c_void,
                    &mut size,
                )
            };
            if rc != 0 {
                return false;
            }
            let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            String::from_utf16_lossy(&buf[..len])
                .parse::<u32>()
                .is_ok_and(|b| b >= 22621)
        })
    }

    fn wide_z(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn copy_wide_fixed<const N: usize>(s: &str, dst: &mut [u16; N]) {
        dst.fill(0);
        for (slot, ch) in dst.iter_mut().take(N.saturating_sub(1)).zip(s.encode_utf16()) {
            *slot = ch;
        }
    }

    #[derive(Clone, Copy)]
    enum GlyphKind {
        Prev,
        Play,
        Pause,
        Next,
    }

    fn create_glyph_icon(kind: GlyphKind) -> Hicon {
        let mut pixels = [0u32; 16 * 16];
        let white = 0xFFFF_FFFFu32;
        let mut plot = |x: i32, y: i32| {
            if (0..16).contains(&x) && (0..16).contains(&y) {
                pixels[(y as usize) * 16 + (x as usize)] = white;
            }
        };
        match kind {
            GlyphKind::Play => {
                for y in 2i32..=13 {
                    let dist = (y - 7).abs().min((y - 8).abs());
                    let max_x = 12 - dist;
                    for x in 4..=max_x {
                        plot(x, y);
                    }
                }
            }
            GlyphKind::Pause => {
                for y in 2i32..=13 {
                    for x in 3..=5 {
                        plot(x, y);
                    }
                    for x in 10..=12 {
                        plot(x, y);
                    }
                }
            }
            GlyphKind::Next => {
                for y in 3i32..=12 {
                    let dist = (y - 7).abs().min((y - 8).abs());
                    let max_x = 9 - dist;
                    for x in 2..=max_x {
                        plot(x, y);
                    }
                    for x in 11..=13 {
                        plot(x, y);
                    }
                }
            }
            GlyphKind::Prev => {
                for y in 3i32..=12 {
                    let dist = (y - 7).abs().min((y - 8).abs());
                    let min_x = 6 + dist;
                    for x in 2..=4 {
                        plot(x, y);
                    }
                    for x in min_x..=13 {
                        plot(x, y);
                    }
                }
            }
        }
        let mask = [0u8; 32];
        unsafe {
            let hbm_color = CreateBitmap(16, 16, 1, 32, pixels.as_ptr() as *const c_void);
            let hbm_mask = CreateBitmap(16, 16, 1, 1, mask.as_ptr() as *const c_void);
            let info = IconInfo {
                f_icon: 1,
                x_hotspot: 0,
                y_hotspot: 0,
                hbm_mask,
                hbm_color,
            };
            let hicon = CreateIconIndirect(&info);
            if !hbm_color.is_null() {
                DeleteObject(hbm_color);
            }
            if !hbm_mask.is_null() {
                DeleteObject(hbm_mask);
            }
            hicon
        }
    }

    struct SharedTrayState {
        tx: Sender<ShellEvent>,
        wake: Arc<dyn Fn() + Send + Sync>,
        is_paused: AtomicBool,
        is_visible: AtomicBool,
        always_on_top: AtomicBool,
        tip: std::sync::Mutex<String>,
        icon: usize,
    }

    static TRAY_STATE: OnceLock<Arc<SharedTrayState>> = OnceLock::new();
    static HOOK_STATE: OnceLock<HookState> = OnceLock::new();

    struct HookAspectState {
        enabled: AtomicBool,
        aspect_x10000: AtomicU32,
        min_w_px: AtomicI32,
        min_h_px: AtomicI32,
        max_w_px: AtomicI32,
        max_h_px: AtomicI32,
    }

    impl HookAspectState {
        fn new() -> Self {
            Self {
                enabled: AtomicBool::new(false),
                aspect_x10000: AtomicU32::new(17_778),
                min_w_px: AtomicI32::new(224),
                min_h_px: AtomicI32::new(126),
                max_w_px: AtomicI32::new(960),
                max_h_px: AtomicI32::new(540),
            }
        }
    }

    struct HookState {
        old_proc: isize,
        taskbar_created_msg: u32,
        buttons_need_init: AtomicBool,
        pip_aspect: HookAspectState,
        tx: Sender<ShellEvent>,
        wake: Arc<dyn Fn() + Send + Sync>,
    }

    unsafe extern "system" fn main_wnd_hook(
        hwnd: Hwnd,
        msg: u32,
        wp: usize,
        lp: isize,
    ) -> isize {
        if let Some(st) = HOOK_STATE.get() {
            if msg == WM_SIZING && lp != 0 && st.pip_aspect.enabled.load(Ordering::Acquire) {
                let mut old_rect = WinRect::default();
                let mut client_rect = WinRect::default();
                if unsafe { GetWindowRect(hwnd, &mut old_rect) } != 0
                    && unsafe { GetClientRect(hwnd, &mut client_rect) } != 0
                {
                    let nc_w = ((old_rect.right - old_rect.left)
                        - (client_rect.right - client_rect.left))
                        .max(0);
                    let nc_h = ((old_rect.bottom - old_rect.top)
                        - (client_rect.bottom - client_rect.top))
                        .max(0);
                    let rect = unsafe { &mut *(lp as *mut WinRect) };
                    let aspect =
                        (st.pip_aspect.aspect_x10000.load(Ordering::Relaxed) as f64) / 10_000.0;
                    let min_w = st.pip_aspect.min_w_px.load(Ordering::Relaxed);
                    let min_h = st.pip_aspect.min_h_px.load(Ordering::Relaxed);
                    let max_w = st.pip_aspect.max_w_px.load(Ordering::Relaxed);
                    let max_h = st.pip_aspect.max_h_px.load(Ordering::Relaxed);
                    let (l, t, r, b) = super::lock_aspect_resize_rect(
                        wp,
                        (rect.left, rect.top, rect.right, rect.bottom),
                        (old_rect.left, old_rect.top, old_rect.right, old_rect.bottom),
                        (nc_w, nc_h),
                        aspect,
                        (min_w, min_h),
                        (max_w, max_h),
                    );
                    rect.left = l;
                    rect.top = t;
                    rect.right = r;
                    rect.bottom = b;
                    return 1;
                }
            } else if msg == st.taskbar_created_msg && st.taskbar_created_msg != 0 {
                st.buttons_need_init.store(true, Ordering::Relaxed);
                (st.wake)();
            } else if msg == WM_DISPLAYCHANGE {
                let _ = st.tx.send(ShellEvent::DisplayChanged);
                (st.wake)();
            } else if msg == WM_POWERBROADCAST
                && (wp == PBT_APMRESUMESUSPEND || wp == PBT_APMRESUMEAUTOMATIC)
            {
                let _ = std::thread::Builder::new()
                    .name("yt-rust-resume-ao".into())
                    .spawn(|| {
                        std::thread::sleep(std::time::Duration::from_millis(650));
                        crate::mpv::reload_all_audio_outputs_now("system_resume");
                    });
                let _ = st.tx.send(ShellEvent::SystemResumed);
                (st.wake)();
            } else if msg == WM_COMMAND {
                let code = ((wp >> 16) & 0xFFFF) as u16;
                let id = (wp & 0xFFFF) as u32;
                if code == THBN_CLICKED {
                    let ev = match id {
                        THB_ID_PREV => Some(ShellEvent::Prev),
                        THB_ID_PLAY => Some(ShellEvent::TogglePlayPause),
                        THB_ID_NEXT => Some(ShellEvent::Next),
                        _ => None,
                    };
                    if let Some(e) = ev {
                        let _ = st.tx.send(e);
                        (st.wake)();
                        return 0;
                    }
                }
            }
            return unsafe { CallWindowProcW(st.old_proc, hwnd, msg, wp, lp) };
        }
        unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
    }

    unsafe extern "system" fn tray_wnd_proc(
        hwnd: Hwnd,
        msg: u32,
        wp: usize,
        lp: isize,
    ) -> isize {
        match msg {
            windows_sys::Win32::UI::WindowsAndMessaging::WM_COPYDATA => {
                // SAFETY: the sender's buffer is valid only within this message.
                if let Some(st) = TRAY_STATE.get()
                    && let Some(target) = unsafe { crate::links::receive(lp) }
                    && st.tx.send(ShellEvent::OpenLink(target)).is_ok()
                {
                    (st.wake)();
                    return 1;
                }
                0
            }
            WM_APP_TRAY => {
                let event = (lp & 0xFFFF) as u32;
                match event {
                    WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                        if let Some(st) = TRAY_STATE.get() {
                            let _ = st.tx.send(ShellEvent::ShowWindow);
                            (st.wake)();
                        }
                    }
                    WM_RBUTTONUP | WM_CONTEXTMENU => unsafe {
                        if let Some(st) = TRAY_STATE.get() {
                            show_tray_context_menu(hwnd, st);
                        }
                    },
                    _ => {}
                }
                0
            }
            WM_APP_UPDATE_TIP => {
                if let Some(st) = TRAY_STATE.get() {
                    let tip_text = st.tip.lock().map(|g| g.clone()).unwrap_or_default();
                    let mut nid = make_nid(hwnd, st.icon as Hicon);
                    nid.flags = NIF_TIP;
                    copy_wide_fixed(&tip_text, &mut nid.tip);
                    unsafe {
                        Shell_NotifyIconW(NIM_MODIFY, &nid);
                    }
                }
                0
            }
            WM_CLOSE => unsafe {
                if let Some(st) = TRAY_STATE.get() {
                    let nid = make_nid(hwnd, st.icon as Hicon);
                    Shell_NotifyIconW(NIM_DELETE, &nid);
                }
                DestroyWindow(hwnd);
                0
            },
            WM_DESTROY => {
                unsafe { PostQuitMessage(0) };
                0
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
        }
    }

    fn make_nid(hwnd: Hwnd, icon: Hicon) -> NotifyIconDataW {
        NotifyIconDataW {
            cb_size: std::mem::size_of::<NotifyIconDataW>() as u32,
            hwnd,
            id: 1,
            flags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            callback_message: WM_APP_TRAY,
            icon,
            tip: [0; 128],
            state: 0,
            state_mask: 0,
            info: [0; 256],
            u: NotifyIconTimeout { version: 4 },
            info_title: [0; 64],
            info_flags: 0,
            guid_item: Guid {
                data1: 0,
                data2: 0,
                data3: 0,
                data4: [0; 8],
            },
            balloon_icon: std::ptr::null_mut(),
        }
    }

    unsafe fn show_tray_context_menu(hwnd: Hwnd, st: &SharedTrayState) {
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return;
            }
            let show_label = if st.is_visible.load(Ordering::Relaxed) {
                wide_z(crate::i18n::t("tray.hide_to_tray"))
            } else {
                wide_z(crate::i18n::t("tray.show_app"))
            };
            let play_label = if st.is_paused.load(Ordering::Relaxed) {
                wide_z(crate::i18n::t("tray.play"))
            } else {
                wide_z(crate::i18n::t("tray.pause"))
            };
            let prev_label = wide_z(crate::i18n::t("tray.previous"));
            let next_label = wide_z(crate::i18n::t("tray.next"));
            let top_label = wide_z(crate::i18n::t("tray.keep_on_top"));
            let quit_label = wide_z(crate::i18n::t("tray.quit"));

            AppendMenuW(menu, MF_STRING, MENU_ID_SHOW, show_label.as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            AppendMenuW(menu, MF_STRING, MENU_ID_PLAY, play_label.as_ptr());
            AppendMenuW(menu, MF_STRING, MENU_ID_PREV, prev_label.as_ptr());
            AppendMenuW(menu, MF_STRING, MENU_ID_NEXT, next_label.as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            let top_flags = if st.always_on_top.load(Ordering::Relaxed) {
                MF_STRING | MF_CHECKED
            } else {
                MF_STRING
            };
            AppendMenuW(menu, top_flags, MENU_ID_TOP, top_label.as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            AppendMenuW(menu, MF_STRING, MENU_ID_QUIT, quit_label.as_ptr());

            let mut pt = Point::default();
            GetCursorPos(&mut pt);
            SetForegroundWindow(hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_RIGHTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD | TPM_NONOTIFY,
                pt.x,
                pt.y,
                0,
                hwnd,
                std::ptr::null(),
            );
            PostMessageW(hwnd, WM_NULL, 0, 0);
            DestroyMenu(menu);

            let ev = match cmd as usize {
                MENU_ID_SHOW => Some(ShellEvent::ShowWindow),
                MENU_ID_PLAY => Some(ShellEvent::TogglePlayPause),
                MENU_ID_PREV => Some(ShellEvent::Prev),
                MENU_ID_NEXT => Some(ShellEvent::Next),
                MENU_ID_TOP => Some(ShellEvent::ToggleAlwaysOnTop),
                MENU_ID_QUIT => Some(ShellEvent::Quit),
                _ => None,
            };
            if let Some(e) = ev {
                let _ = st.tx.send(e);
                (st.wake)();
            }
        }
    }

    pub struct WinShell {
        app_hwnd: Hwnd,
        tray_hwnd: Arc<std::sync::atomic::AtomicUsize>,
        audio_watch_stop_ev: usize,
        shared: Arc<SharedTrayState>,
        rx: Receiver<ShellEvent>,
        taskbar: *mut c_void,
        buttons_added: bool,
        last_paused: Option<bool>,
        last_tip: String,
        icon_prev: Hicon,
        icon_play: Hicon,
        icon_pause: Hicon,
        icon_next: Hicon,
        last_material: Option<(crate::model::WindowMaterial, bool, bool)>,
    }

    impl WinShell {
        pub fn new(
            cc: &eframe::CreationContext<'_>,
            wake: Arc<dyn Fn() + Send + Sync>,
        ) -> Option<Self> {
            let app_hwnd = cc.window_handle().ok().and_then(|h| match h.as_raw() {
                RawWindowHandle::Win32(w) => Some(w.hwnd.get() as Hwnd),
                _ => None,
            })?;

            let mut hicon = unsafe { SendMessageW(app_hwnd, WM_GETICON, ICON_SMALL, 0) as Hicon };
            if hicon.is_null() {
                hicon = unsafe { SendMessageW(app_hwnd, WM_GETICON, ICON_BIG, 0) as Hicon };
            }
            if hicon.is_null() {
                hicon = unsafe { LoadIconW(std::ptr::null_mut(), IDI_APPLICATION) };
            }

            let (tx, rx) = unbounded();
            let shared = Arc::new(SharedTrayState {
                tx: tx.clone(),
                wake: wake.clone(),
                is_paused: AtomicBool::new(true),
                is_visible: AtomicBool::new(true),
                always_on_top: AtomicBool::new(false),
                tip: std::sync::Mutex::new("YouTube — yt-rust".to_owned()),
                icon: hicon as usize,
            });
            let _ = TRAY_STATE.set(shared.clone());

            let tray_hwnd = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let tray_hwnd_bg = tray_hwnd.clone();
            let icon_usize = hicon as usize;
            let _ = std::thread::Builder::new()
                .name("yt-rust-tray".into())
                .spawn(move || unsafe {
                    let hinst = GetModuleHandleW(std::ptr::null());
                    let cls = wide_z("yt_rust_tray_wnd");
                    let wc = WndClassW {
                        style: 0,
                        lpfn_wnd_proc: tray_wnd_proc,
                        cb_cls_extra: 0,
                        cb_wnd_extra: 0,
                        h_instance: hinst,
                        h_icon: std::ptr::null_mut(),
                        h_cursor: std::ptr::null_mut(),
                        hbr_background: std::ptr::null_mut(),
                        lpsz_menu_name: std::ptr::null(),
                        lpsz_class_name: cls.as_ptr(),
                    };
                    RegisterClassW(&wc);
                    let hwnd = CreateWindowExW(
                        0,
                        cls.as_ptr(),
                        crate::links::window_title().as_ptr(),
                        0,
                        0,
                        0,
                        0,
                        0,
                        HWND_MESSAGE,
                        std::ptr::null_mut(),
                        hinst,
                        std::ptr::null_mut(),
                    );
                    if hwnd.is_null() {
                        return;
                    }
                    tray_hwnd_bg.store(hwnd as usize, Ordering::Release);
                    let mut nid = make_nid(hwnd, icon_usize as Hicon);
                    copy_wide_fixed("YouTube — yt-rust", &mut nid.tip);
                    Shell_NotifyIconW(NIM_ADD, &nid);

                    let mut msg: Msg = std::mem::zeroed();
                    while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                });

            let audio_watch_stop_ev = spawn_audio_device_watcher(tx.clone(), wake.clone());

            // Taskbar button hook + COM ITaskbarList3 setup on UI thread
            let msg_name = wide_z("TaskbarButtonCreated");
            let tb_msg = unsafe { RegisterWindowMessageW(msg_name.as_ptr()) };
            if HOOK_STATE.get().is_none() {
                let old_proc = unsafe {
                    SetWindowLongPtrW(app_hwnd, GWLP_WNDPROC, main_wnd_hook as *const () as isize)
                };
                if old_proc != 0 {
                    let _ = HOOK_STATE.set(HookState {
                        old_proc,
                        taskbar_created_msg: tb_msg,
                        buttons_need_init: AtomicBool::new(true),
                        pip_aspect: HookAspectState::new(),
                        tx,
                        wake,
                    });
                }
            }

            let taskbar = unsafe {
                let _ = CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED);
                let mut ptr: *mut c_void = std::ptr::null_mut();
                let hr = CoCreateInstance(
                    &CLSID_TASKBAR_LIST,
                    std::ptr::null_mut(),
                    CLSCTX_INPROC_SERVER,
                    &IID_ITASKBAR_LIST3,
                    &mut ptr,
                );
                if hr >= 0 && !ptr.is_null() {
                    let vtbl = &*(*(ptr as *const *const ITaskbarList3Vtbl));
                    if (vtbl.hr_init)(ptr) >= 0 {
                        ptr
                    } else {
                        (vtbl.release)(ptr);
                        std::ptr::null_mut()
                    }
                } else {
                    std::ptr::null_mut()
                }
            };

            let mut shell = Self {
                app_hwnd,
                tray_hwnd,
                audio_watch_stop_ev,
                shared,
                rx,
                taskbar,
                buttons_added: false,
                last_paused: None,
                last_tip: "YouTube — yt-rust".to_owned(),
                icon_prev: create_glyph_icon(GlyphKind::Prev),
                icon_play: create_glyph_icon(GlyphKind::Play),
                icon_pause: create_glyph_icon(GlyphKind::Pause),
                icon_next: create_glyph_icon(GlyphKind::Next),
                last_material: None,
            };
            shell.ensure_taskbar_buttons(true);
            Some(shell)
        }

        fn build_buttons(&self, paused: bool) -> [ThumbButton; 3] {
            let mut b0 = ThumbButton {
                mask: THB_ICON | THB_TOOLTIP | THB_FLAGS,
                id: THB_ID_PREV,
                bitmap: 0,
                icon: self.icon_prev,
                tip: [0; 260],
                flags: THBF_ENABLED,
            };
            copy_wide_fixed("Previous", &mut b0.tip);

            let mut b1 = ThumbButton {
                mask: THB_ICON | THB_TOOLTIP | THB_FLAGS,
                id: THB_ID_PLAY,
                bitmap: 0,
                icon: if paused {
                    self.icon_play
                } else {
                    self.icon_pause
                },
                tip: [0; 260],
                flags: THBF_ENABLED,
            };
            copy_wide_fixed(if paused { "Play" } else { "Pause" }, &mut b1.tip);

            let mut b2 = ThumbButton {
                mask: THB_ICON | THB_TOOLTIP | THB_FLAGS,
                id: THB_ID_NEXT,
                bitmap: 0,
                icon: self.icon_next,
                tip: [0; 260],
                flags: THBF_ENABLED,
            };
            copy_wide_fixed("Next", &mut b2.tip);
            [b0, b1, b2]
        }

        fn ensure_taskbar_buttons(&mut self, paused: bool) {
            if self.taskbar.is_null() {
                return;
            }
            if let Some(st) = HOOK_STATE.get() {
                if st.buttons_need_init.swap(false, Ordering::Relaxed) {
                    let buttons = self.build_buttons(paused);
                    unsafe {
                        let vtbl = &*(*(self.taskbar as *const *const ITaskbarList3Vtbl));
                        if (vtbl.thumb_bar_add_buttons)(
                            self.taskbar,
                            self.app_hwnd,
                            3,
                            buttons.as_ptr(),
                        ) >= 0
                        {
                            self.buttons_added = true;
                            self.last_paused = Some(paused);
                        }
                    }
                }
            }
        }

        pub fn try_recv(&self) -> Option<ShellEvent> {
            self.rx.try_recv().ok()
        }

        pub fn sync_state(
            &mut self,
            paused: bool,
            visible: bool,
            always_on_top: bool,
            now_playing_title: Option<&str>,
        ) {
            self.shared.is_paused.store(paused, Ordering::Relaxed);
            self.shared.is_visible.store(visible, Ordering::Relaxed);
            self.shared
                .always_on_top
                .store(always_on_top, Ordering::Relaxed);

            self.ensure_taskbar_buttons(paused);
            if self.buttons_added && !self.taskbar.is_null() && self.last_paused != Some(paused) {
                let buttons = self.build_buttons(paused);
                unsafe {
                    let vtbl = &*(*(self.taskbar as *const *const ITaskbarList3Vtbl));
                    let _ = (vtbl.thumb_bar_update_buttons)(
                        self.taskbar,
                        self.app_hwnd,
                        1,
                        &buttons[1],
                    );
                }
                self.last_paused = Some(paused);
            }

            let tip_unchanged = match now_playing_title {
                Some(t) if !t.is_empty() => self.last_tip.strip_suffix(" — yt-rust") == Some(t),
                _ => self.last_tip == "YouTube — yt-rust",
            };
            if !tip_unchanged {
                let target_tip = match now_playing_title {
                    Some(t) if !t.is_empty() => format!("{t} — yt-rust"),
                    _ => "YouTube — yt-rust".to_owned(),
                };
                self.last_tip = target_tip.clone();
                if let Ok(mut g) = self.shared.tip.lock() {
                    *g = target_tip;
                }
                let hwnd_val = self.tray_hwnd.load(Ordering::Acquire);
                if hwnd_val != 0 {
                    unsafe {
                        PostMessageW(hwnd_val as Hwnd, WM_APP_UPDATE_TIP, 0, 0);
                    }
                }
            }
        }

        pub fn restore_main_window(&self) {
            unsafe {
                if IsIconic(self.app_hwnd) != 0 {
                    ShowWindow(self.app_hwnd, SW_RESTORE);
                } else if IsWindowVisible(self.app_hwnd) == 0 {
                    ShowWindow(self.app_hwnd, SW_SHOW);
                }
                SetForegroundWindow(self.app_hwnd);
            }
        }

        pub fn window_rect(&self) -> Option<(i32, i32, i32, i32)> {
            let mut r = WinRect::default();
            if unsafe { GetWindowRect(self.app_hwnd, &mut r) } != 0 {
                Some((r.left, r.top, r.right, r.bottom))
            } else {
                None
            }
        }

        pub fn monitor_work_areas(&self) -> Vec<super::MonitorWorkArea> {
            enumerate_monitor_work_areas()
        }

        pub fn set_pip_aspect_lock(&self, lock: Option<(f64, i32, i32, i32, i32)>) {
            let Some(st) = HOOK_STATE.get() else {
                return;
            };
            if let Some((aspect, min_w, min_h, max_w, max_h)) = lock {
                let scaled = (super::sanitize_pip_aspect(aspect) * 10_000.0).round() as u32;
                st.pip_aspect
                    .aspect_x10000
                    .store(scaled.max(1), Ordering::Relaxed);
                st.pip_aspect
                    .min_w_px
                    .store(min_w.max(1), Ordering::Relaxed);
                st.pip_aspect
                    .min_h_px
                    .store(min_h.max(1), Ordering::Relaxed);
                st.pip_aspect
                    .max_w_px
                    .store(max_w.max(min_w.max(1)), Ordering::Relaxed);
                st.pip_aspect
                    .max_h_px
                    .store(max_h.max(min_h.max(1)), Ordering::Relaxed);
                st.pip_aspect.enabled.store(true, Ordering::Release);
            } else {
                st.pip_aspect.enabled.store(false, Ordering::Release);
            }
        }

        pub fn sync_window_material(
            &mut self,
            material: crate::model::WindowMaterial,
            opaque_mode: bool,
            dark_mode: bool,
        ) {
            use crate::model::WindowMaterial;
            if self.last_material == Some((material, opaque_mode, dark_mode)) {
                return;
            }
            self.last_material = Some((material, opaque_mode, dark_mode));
            let supported = windows_backdrop_supported();
            let active = supported && material != WindowMaterial::None && !opaque_mode;
            set_backdrop_transparency(self.app_hwnd, active);
            if !supported {
                return;
            }
            const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
            const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;
            const DWMSBT_NONE: i32 = 1;
            const DWMSBT_MAINWINDOW: i32 = 2;
            const DWMSBT_TRANSIENTWINDOW: i32 = 3;
            const DWMSBT_TABBEDWINDOW: i32 = 4;

            let kind = if !active {
                DWMSBT_NONE
            } else {
                match material {
                    WindowMaterial::None => DWMSBT_NONE,
                    WindowMaterial::Mica => DWMSBT_MAINWINDOW,
                    WindowMaterial::Acrylic => DWMSBT_TRANSIENTWINDOW,
                    WindowMaterial::MicaAlt => DWMSBT_TABBEDWINDOW,
                }
            };
            let dark: i32 = if dark_mode { 1 } else { 0 };
            let margins = if active {
                Margins {
                    left: -1,
                    right: -1,
                    top: -1,
                    bottom: -1,
                }
            } else {
                Margins {
                    left: 0,
                    right: 0,
                    top: 0,
                    bottom: 0,
                }
            };
            unsafe {
                let _ = DwmSetWindowAttribute(
                    self.app_hwnd,
                    DWMWA_USE_IMMERSIVE_DARK_MODE,
                    &dark as *const i32 as *const c_void,
                    std::mem::size_of::<i32>() as u32,
                );
                let _ = DwmExtendFrameIntoClientArea(self.app_hwnd, &margins);
                let _ = DwmSetWindowAttribute(
                    self.app_hwnd,
                    DWMWA_SYSTEMBACKDROP_TYPE,
                    &kind as *const i32 as *const c_void,
                    std::mem::size_of::<i32>() as u32,
                );
            }
        }
    }

    impl Drop for WinShell {
        fn drop(&mut self) {
            if self.audio_watch_stop_ev != 0 {
                unsafe {
                    SetEvent(self.audio_watch_stop_ev as *mut c_void);
                }
            }
            let hwnd_val = self.tray_hwnd.load(Ordering::Acquire);
            if hwnd_val != 0 {
                unsafe {
                    PostMessageW(hwnd_val as Hwnd, WM_CLOSE, 0, 0);
                }
            }
            unsafe {
                if !self.taskbar.is_null() {
                    let vtbl = &*(*(self.taskbar as *const *const ITaskbarList3Vtbl));
                    (vtbl.release)(self.taskbar);
                }
                for ic in [self.icon_prev, self.icon_play, self.icon_pause, self.icon_next] {
                    if !ic.is_null() {
                        DestroyIcon(ic);
                    }
                }
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use std::sync::Arc;

    use super::ShellEvent;

    pub struct WinShell;

    impl WinShell {
        pub fn new(
            _cc: &eframe::CreationContext<'_>,
            _wake: Arc<dyn Fn() + Send + Sync>,
        ) -> Option<Self> {
            None
        }

        pub fn try_recv(&self) -> Option<ShellEvent> {
            None
        }

        pub fn sync_state(
            &mut self,
            _paused: bool,
            _visible: bool,
            _always_on_top: bool,
            _now_playing_title: Option<&str>,
        ) {
        }

        pub fn restore_main_window(&self) {}

        pub fn window_rect(&self) -> Option<(i32, i32, i32, i32)> {
            None
        }

        pub fn monitor_work_areas(&self) -> Vec<super::MonitorWorkArea> {
            Vec::new()
        }

        pub fn set_pip_aspect_lock(&self, _lock: Option<(f64, i32, i32, i32, i32)>) {}

        pub fn sync_window_material(
            &mut self,
            _material: crate::model::WindowMaterial,
            _pip_mode: bool,
            _dark_mode: bool,
        ) {
        }
    }

    #[allow(dead_code)]
    pub fn enumerate_monitor_work_areas() -> Vec<super::MonitorWorkArea> {
        Vec::new()
    }

    pub fn windows_backdrop_supported() -> bool {
        false
    }

    pub fn copy_png_to_clipboard(_png_bytes: &[u8]) -> anyhow::Result<()> {
        anyhow::bail!("Clipboard image copy is only implemented on Windows")
    }
}

pub use imp::WinShell;
pub use imp::copy_png_to_clipboard;
pub use imp::windows_backdrop_supported;

#[cfg(test)]
mod tests {
    use super::{
        MonitorWorkArea, fit_pip_size_to_aspect, lock_aspect_resize_rect,
        pip_size_bounds_for_aspect, rescue_offscreen_window_pos, resolve_safe_window_pos,
    };

    fn dual_monitors() -> Vec<MonitorWorkArea> {
        vec![
            MonitorWorkArea {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1040,
                is_primary: true,
            },
            MonitorWorkArea {
                left: 1920,
                top: 0,
                right: 3840,
                bottom: 1040,
                is_primary: false,
            },
        ]
    }

    fn single_monitor() -> Vec<MonitorWorkArea> {
        vec![MonitorWorkArea {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
            is_primary: true,
        }]
    }

    #[test]
    fn preserves_pip_position_on_secondary_monitor_when_connected() {
        let mons = dual_monitors();
        let pos = resolve_safe_window_pos(Some((3300, 720)), (448, 252), None, &mons);
        assert_eq!(pos, Some((3300, 720)));
    }

    #[test]
    fn relocates_pip_to_primary_when_secondary_monitor_unplugged() {
        let mons = single_monitor();
        // Previously on right-hand monitor 2
        let pos = resolve_safe_window_pos(Some((3300, 720)), (448, 252), None, &mons).unwrap();
        assert!(pos.0 >= 0 && pos.0 + 448 <= 1920);
        assert!(pos.1 >= 0 && pos.1 + 252 <= 1040);

        // Previously on left-hand monitor 2 (negative x)
        let pos_left =
            resolve_safe_window_pos(Some((-800, 120)), (448, 252), None, &mons).unwrap();
        assert!(pos_left.0 >= 0 && pos_left.0 + 448 <= 1920);
        assert_eq!(pos_left.1, 120);
    }

    #[test]
    fn rescues_live_pip_window_when_secondary_monitor_disappears() {
        let mons = single_monitor();
        // Live window still sitting on disconnected monitor 2
        let rescued = rescue_offscreen_window_pos((2400, 600, 2848, 852), &mons).unwrap();
        assert!(rescued.0 >= 0 && rescued.0 + 448 <= 1920);
        assert!(rescued.1 >= 0 && rescued.1 + 252 <= 1040);

        // Window already visible on primary monitor is left untouched
        assert_eq!(
            rescue_offscreen_window_pos((1400, 700, 1848, 952), &mons),
            None
        );
    }

    #[test]
    fn defaults_first_time_pip_to_bottom_right_of_anchor_monitor() {
        let mons = dual_monitors();
        // Anchor window on monitor 2
        let pos =
            resolve_safe_window_pos(None, (448, 252), Some((2000, 100, 3200, 900)), &mons).unwrap();
        assert_eq!(pos, (3840 - 448 - 24, 1040 - 252 - 24));
    }

    #[test]
    fn fits_distorted_pip_size_to_video_aspect() {
        let fitted = fit_pip_size_to_aspect((224.0, 540.0), 16.0 / 9.0, (224.0, 126.0), (960.0, 540.0));
        let ratio = fitted.0 / fitted.1;
        assert!((ratio - 16.0 / 9.0).abs() < 0.02, "got {fitted:?}");
        assert!(fitted.0 >= 224.0 && fitted.0 <= 960.0);
        assert!(fitted.1 >= 126.0 && fitted.1 <= 540.0);

        // Portrait Short (9:16) keeps readable min width and stays inside max height
        let (min_s, max_s) = pip_size_bounds_for_aspect(9.0 / 16.0, (224.0, 126.0), (960.0, 540.0));
        assert_eq!(min_s, (224.0, 398.0));
        assert_eq!(max_s, (304.0, 540.0));
    }

    #[test]
    fn locks_resize_rect_for_edges_and_corners_with_non_client_border() {
        let cur = (100, 100, 548, 352); // 448x252
        // User tries to stretch SouthEast into a tall narrow portrait (224x540)
        let se = lock_aspect_resize_rect(
            8,
            (100, 100, 324, 640),
            cur,
            (0, 0),
            16.0 / 9.0,
            (224, 126),
            (960, 540),
        );
        assert_eq!(se.0, 100);
        assert_eq!(se.1, 100);
        let se_w = (se.2 - se.0) as f64;
        let se_h = (se.3 - se.1) as f64;
        assert!((se_w / se_h - 16.0 / 9.0).abs() < 0.02, "got {se:?}");

        // Dragging Left edge keeps right edge fixed and centers vertically
        let left = lock_aspect_resize_rect(
            1,
            (0, 100, 548, 352),
            cur,
            (0, 0),
            16.0 / 9.0,
            (224, 126),
            (960, 540),
        );
        assert_eq!(left.2, 548);
        assert_eq!((left.1 + left.3) / 2, (cur.1 + cur.3) / 2);
        assert!(((left.2 - left.0) as f64 / (left.3 - left.1) as f64 - 16.0 / 9.0).abs() < 0.02);

        // Non-client overhead is preserved on top of exact aspect client area
        let nc = lock_aspect_resize_rect(
            2,
            (100, 100, 628, 352),
            (100, 100, 564, 368),
            (16, 16),
            16.0 / 9.0,
            (224, 126),
            (960, 540),
        );
        let cw = (nc.2 - nc.0 - 16) as f64;
        let ch = (nc.3 - nc.1 - 16) as f64;
        assert!((cw / ch - 16.0 / 9.0).abs() < 0.02, "got {nc:?}");
    }
}
