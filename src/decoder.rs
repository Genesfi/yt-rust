//! Windows embedded playback preferences. The actual hwdec is reported by mpv.
use crate::model::HwdecMode::{self, *};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Renderer {
    #[default]
    Auto,
    D3D11,
    OpenGL,
}

impl Renderer {
    pub const ALL: [Self; 3] = [Self::Auto, Self::D3D11, Self::OpenGL];

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::D3D11 => "D3D11",
            Self::OpenGL => "OpenGL",
        }
    }

    pub fn load(value: Option<&str>, legacy_auto: bool) -> Self {
        Self::ALL
            .into_iter()
            .find(|r| Some(r.label()) == value)
            .unwrap_or(if legacy_auto {
                Self::Auto
            } else {
                Self::OpenGL
            })
    }

    pub fn shared(self, mode: HwdecMode) -> bool {
        match self {
            Self::Auto => mode != Nvdec,
            Self::D3D11 => true,
            Self::OpenGL => false,
        }
    }
}

pub const MODES: [HwdecMode; 7] = [
    AutoCopy,
    D3d11va,
    D3d11vaCopy,
    Nvdec,
    NvdecCopy,
    Dxva2Copy,
    Software,
];

pub fn load_mode(value: &str) -> HwdecMode {
    MODES
        .into_iter()
        .find(|m| m.mpv_value() == value)
        .unwrap_or(AutoCopy)
}

#[cfg(any(windows, test))]
pub fn incompatible(renderer: Renderer, mode: HwdecMode, nvidia: bool) -> Option<&'static str> {
    match mode {
        Nvdec | NvdecCopy if !nvidia => Some("settings.engine.need_nvidia"),
        Nvdec if renderer == Renderer::D3D11 => Some("settings.engine.need_gl"),
        D3d11va if renderer == Renderer::OpenGL => Some("settings.engine.need_d3d"),
        _ => None,
    }
}

#[cfg(windows)]
pub fn nvidia_available() -> bool {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
    static AVAILABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        // Probe DXGI once, independently of which GPU drives the monitor.
        // Avoid loading CUDA into the UI process just to populate Settings.
        let mut found = false;
        if let Ok(factory) = unsafe { CreateDXGIFactory1::<IDXGIFactory1>() } {
            for index in 0..32 {
                let Ok(adapter) = (unsafe { factory.EnumAdapters1(index) }) else {
                    break;
                };
                if unsafe { adapter.GetDesc1() }.is_ok_and(|d| d.VendorId == 0x10de) {
                    found = true;
                    break;
                }
            }
        } else {
            // Unknown adapter inventory. Allow the runtime probe if the driver exists.
            found = true;
        }
        let driver = std::env::var_os("SystemRoot").is_some_and(|root| {
            let dir = std::path::PathBuf::from(root).join("System32");
            dir.join("nvcuvid.dll").is_file() && dir.join("nvcuda.dll").is_file()
        });
        log::info!("NVDEC preflight: NVIDIA adapter candidate={found}, driver libraries={driver}");
        found && driver
    })
}

pub fn validated(renderer: Renderer, mode: HwdecMode) -> HwdecMode {
    #[cfg(windows)]
    {
        let available = !matches!(mode, Nvdec | NvdecCopy) || nvidia_available();
        if let Some(reason) = incompatible(renderer, mode, available) {
            log::warn!("Decoder {mode:?} unavailable ({reason}), restoring Auto");
            return AutoCopy;
        }
        mode
    }
    #[cfg(not(windows))]
    {
        let _ = renderer;
        if mode == Software { Software } else { AutoCopy }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migrates_legacy_preferences_and_selects_compatible_renderer() {
        assert_eq!(Renderer::load(None, false), Renderer::OpenGL);
        assert_eq!(Renderer::load(None, true), Renderer::Auto);
        assert_eq!(load_mode("no"), Software);
        assert_eq!(load_mode("auto-copy"), AutoCopy);
        for mode in MODES {
            assert_eq!(load_mode(mode.mpv_value()), mode);
        }
        assert!(!Renderer::Auto.shared(Nvdec));
        assert!(Renderer::Auto.shared(NvdecCopy));
        assert!(incompatible(Renderer::D3D11, Nvdec, true).is_some());
        assert!(incompatible(Renderer::OpenGL, D3d11va, true).is_some());
        assert!(incompatible(Renderer::Auto, NvdecCopy, false).is_some());
        assert!(incompatible(Renderer::D3D11, NvdecCopy, true).is_none());
    }
}
