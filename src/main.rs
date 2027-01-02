#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio_viz;
mod backend;
mod backup;
mod decoder;
mod diag;
mod images;
#[cfg(any(windows, test))]
mod links;
mod login;
mod mpv;
mod os_media;
mod potoken;
mod stt;
mod theme;
mod ui;
mod updater;
mod win_shell;
mod ytdlp;

pub use yt_core::{
    ai_cut, auth, autocut, i18n, innertube, jsc, model, proxy, region, sponsorblock, video_ai,
};

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

/// `data` folder next to the executable, if the user created one (portable mode).
fn portable_data_dir(exe: &std::path::Path) -> Option<PathBuf> {
    exe.parent().map(|d| d.join("data")).filter(|d| d.is_dir())
}

fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|exe| portable_data_dir(&exe))
    {
        return dir;
    }
    if let Some(proj) = directories::ProjectDirs::from("com", "yt-rust", "yt-rust") {
        let dir = proj.data_local_dir().to_path_buf();
        let _ = std::fs::create_dir_all(&dir);
        return dir;
    }
    PathBuf::from(".")
}

fn install_crash_diagnostics(data_dir: &std::path::Path) {
    let crash_path = data_dir.join("crash.log");
    let panic_path = crash_path.clone();
    std::panic::set_hook(Box::new(move |info| {
        let msg = format!("PANIC: {info}\n");
        let _ = std::fs::write(&panic_path, &msg);
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                let _ = std::fs::write(dir.join("yt-rust-crash.log"), &msg);
            }
        }
    }));

    #[cfg(windows)]
    windows_seh::install(crash_path);
}

#[cfg(windows)]
mod windows_seh {
    use std::ffi::c_void;
    use std::path::PathBuf;
    use std::sync::OnceLock;

    static CRASH_PATHS: OnceLock<Vec<PathBuf>> = OnceLock::new();

    #[repr(C)]
    struct ExceptionRecord {
        exception_code: u32,
        exception_flags: u32,
        exception_record: *mut ExceptionRecord,
        exception_address: *mut c_void,
        number_parameters: u32,
        exception_information: [usize; 15],
    }

    #[repr(C)]
    struct ExceptionPointers {
        exception_record: *mut ExceptionRecord,
        context_record: *mut c_void,
    }

    unsafe extern "system" {
        fn SetUnhandledExceptionFilter(
            filter: Option<unsafe extern "system" fn(*mut ExceptionPointers) -> i32>,
        ) -> *mut c_void;
        fn GetModuleHandleExA(flags: u32, name: *const c_void, module: *mut *mut c_void) -> i32;
        fn GetModuleFileNameA(module: *mut c_void, filename: *mut u8, size: u32) -> u32;
    }

    unsafe extern "system" fn handler(info: *mut ExceptionPointers) -> i32 {
        unsafe {
            if !info.is_null() && !(*info).exception_record.is_null() {
                let rec = &*(*info).exception_record;
                let addr = rec.exception_address;
                let mut hmod: *mut c_void = std::ptr::null_mut();
                let mut mod_name = String::from("<unknown>");
                if GetModuleHandleExA(0x06, addr, &mut hmod) != 0 && !hmod.is_null() {
                    let mut buf = [0u8; 512];
                    let n = GetModuleFileNameA(hmod, buf.as_mut_ptr(), buf.len() as u32) as usize;
                    if n > 0 {
                        mod_name = String::from_utf8_lossy(&buf[..n]).into_owned();
                    }
                }
                let offset = (addr as usize).saturating_sub(hmod as usize);
                let report = format!(
                    "SEH_EXCEPTION code=0x{:08X} addr={:?} module={} offset=0x{:X}\n",
                    rec.exception_code, addr, mod_name, offset
                );
                if let Some(paths) = CRASH_PATHS.get() {
                    for p in paths {
                        let _ = std::fs::write(p, &report);
                    }
                }
            }
        }
        0
    }

    pub fn install(data_crash: PathBuf) {
        let mut paths = vec![data_crash];
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                paths.push(dir.join("yt-rust-crash.log"));
            }
        }
        let _ = CRASH_PATHS.set(paths);
        unsafe {
            SetUnhandledExceptionFilter(Some(handler));
        }
    }
}

#[cfg(windows)]
static RESTART_REQUESTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(any(windows, test))]
fn restart_if_requested(
    requested: &std::sync::atomic::AtomicBool,
    launch: impl FnOnce(PathBuf) -> std::io::Result<()>,
) -> std::io::Result<()> {
    if requested.swap(false, std::sync::atomic::Ordering::AcqRel) {
        launch(std::env::current_exe()?)?;
    }
    Ok(())
}

fn main() -> eframe::Result {
    #[cfg(windows)]
    let mut incoming = None;
    let mut args = std::env::args_os().skip(1);
    if let (Some(flag), Some(dir)) = (args.next(), args.next()) {
        #[cfg(windows)]
        if flag == "--open-link" {
            if args.next().is_some() {
                return Ok(());
            }
            match links::dispatch(dir.to_str().unwrap_or_default()) {
                Ok(Some(target)) => incoming = Some(target),
                Ok(None) => return Ok(()),
                Err(err) => {
                    links::show_error(&err);
                    return Ok(());
                }
            }
        }
        if flag == login::FLAG {
            login::child_main(dir.into());
            return Ok(());
        }
        if flag == potoken::FLAG {
            potoken::child_main(dir.into());
            return Ok(());
        }
    }

    let dir = data_dir();
    yt_core::set_memory_trim_hook(mpv::trim_process_memory);
    let log_path = diag::init_logging(&dir);
    diag::start_ui_watchdog(dir.clone());
    log::info!(
        "yt-rust v{} starting (log={})",
        env!("CARGO_PKG_VERSION"),
        log_path.display()
    );
    install_crash_diagnostics(&dir);
    #[cfg(windows)]
    links::refresh_exe_if_moved();
    let saved = std::fs::read_to_string(dir.join("app.ron")).unwrap_or_default();
    let (saved_logo, material) = startup_appearance(&saved);
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1320.0, 840.0])
        .with_min_inner_size([840.0, 540.0])
        .with_title("YT-Rust")
        .with_icon(Arc::new(theme::generate_app_icon_for(saved_logo)));
    if cfg!(windows) {
        let transparent = material != model::WindowMaterial::None
            && win_shell::windows_backdrop_supported();
        viewport = viewport.with_transparent(transparent);
    }
    let mut glow_options = eframe::egui_glow::GlowConfiguration::default();
    if cfg!(windows) {
        // Opt-in A/B test only: disabling swap pacing can cause tearing.
        glow_options.vsync = std::env::var_os("YT_RUST_NO_VSYNC").as_deref()
            != Some(std::ffi::OsStr::new("1"));
        log::info!("Playback window material={material:?} vsync={}", glow_options.vsync);
    }
    let options = eframe::NativeOptions {
        glow_options,
        viewport,
        renderer: eframe::Renderer::Glow,
        persistence_path: Some(dir.join("app.ron")),
        multisampling: 0,
        depth_buffer: 0,
        stencil_buffer: 0,
        ..Default::default()
    };

    eframe::run_native(
        "yt-rust",
        options,
        Box::new(move |cc| {
            static CTX: OnceLock<egui::Context> = OnceLock::new();
            let _ = CTX.set(cc.egui_ctx.clone());
            let wake = Arc::new(|| {
                if let Some(c) = CTX.get() {
                    c.request_repaint();
                }
            });

            let backend = backend::Backend::spawn(dir, wake);
            egui_extras::install_image_loaders(&cc.egui_ctx);
            cc.egui_ctx
                .add_bytes_loader(Arc::new(images::HttpImages::new(backend.clone())));
            cc.egui_ctx
                .add_texture_loader(Arc::new(images::Textures::default()));

            Ok(Box::new(ui::YtApp::new(
                cc,
                backend,
                #[cfg(windows)]
                incoming,
            )))
        }),
    )?;

    // Returning from run_native drops eframe's FileStorage, joining the
    // app.ron writer. Only now can the replacement read the new settings.
    #[cfg(windows)]
    restart_if_requested(&RESTART_REQUESTED, |exe| {
        std::process::Command::new(exe).spawn().map(|_| ())
    }).map_err(|err| {
        log::error!("Failed to restart YT-Rust: {err}");
        eframe::Error::AppCreation(Box::new(err))
    })?;
    Ok(())
}

fn startup_appearance(text: &str) -> (model::AppLogo, model::WindowMaterial) {
    let Ok(settings) = ron::from_str::<std::collections::HashMap<String, String>>(text) else {
        return Default::default();
    };
    (
        settings.get("app_logo").map(|s| model::AppLogo::from_key(s)).unwrap_or_default(),
        settings.get("window_material").map(|s| model::WindowMaterial::from_key(s)).unwrap_or_default(),
    )
}

#[cfg(test)]
mod tests {
    use super::portable_data_dir;

    #[test]
    fn renderer_restart_only_relaunches_the_same_executable_once() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let requested = AtomicBool::new(false);
        let mut launches = Vec::new();
        for (restart, expected) in [(false, 0), (true, 1), (false, 1)] {
            if restart {
                requested.store(true, Ordering::Release);
            }
            super::restart_if_requested(&requested, |exe| {
                launches.push(exe);
                Ok(())
            }).unwrap();
            assert_eq!(launches.len(), expected);
        }
        assert_eq!(launches, vec![std::env::current_exe().unwrap()]);
    }

    #[test]
    fn startup_material_defaults_to_solid_and_reads_saved_effects() {
        use crate::model::WindowMaterial;
        for text in ["", "broken", "{}", r#"{"window_material":"none"}"#] {
            assert_eq!(super::startup_appearance(text).1, WindowMaterial::None);
        }
        for mode in WindowMaterial::ALL {
            let text = format!(r#"{{"window_material":"{}"}}"#, mode.key());
            assert_eq!(super::startup_appearance(&text).1, mode);
        }
    }

    #[test]
    fn portable_mode_needs_a_data_folder_next_to_the_exe() {
        let root = std::env::temp_dir().join(format!("yt-rust-portable-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let exe = root.join("yt-rust.exe");
        assert_eq!(portable_data_dir(&exe), None);

        // A plain file named `data` must not switch the mode on.
        std::fs::write(root.join("data"), b"").unwrap();
        assert_eq!(portable_data_dir(&exe), None);

        std::fs::remove_file(root.join("data")).unwrap();
        std::fs::create_dir(root.join("data")).unwrap();
        assert_eq!(portable_data_dir(&exe), Some(root.join("data")));

        std::fs::remove_dir_all(&root).unwrap();
    }
}
