//! Same-device D3D11 rendering with WGL_NV_DX_interop2.
//! Only the UI thread with its GL context current may touch the registration.
//! The existing GL surface retains the last frame (tabs, pause, PiP and glow).
use super::*;
use anyhow::{Context, Result, ensure};
use windows::Win32::Graphics::{
    Direct3D::D3D_DRIVER_TYPE_HARDWARE,
    Direct3D11::*,
    Dxgi::{
        Common::{DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_SAMPLE_DESC},
        IDXGIAdapter,
    },
};
use windows::core::Interface;

type Handle = *mut c_void;
type Open = unsafe extern "system" fn(Handle) -> Handle;
type Close = unsafe extern "system" fn(Handle) -> i32;
type Register = unsafe extern "system" fn(Handle, Handle, u32, u32, u32) -> Handle;
type Unregister = unsafe extern "system" fn(Handle, Handle) -> i32;
type Access = unsafe extern "system" fn(Handle, i32, *mut Handle) -> i32;
type Extensions = unsafe extern "system" fn(Handle) -> *const c_char;
#[link(name = "opengl32")]
unsafe extern "system" {
    fn wglGetCurrentDC() -> Handle;
}

// Both mpv_d3d11_init_params and mpv_d3d11_fbo are single-pointer structs
// (include/mpv/render_d3d11.h). mpv takes its own device reference.
#[repr(C)]
struct Resource {
    ptr: Handle,
}
const INIT: c_int = 21;
const FBO: c_int = 22;
const WGL_ACCESS_READ_ONLY_NV: u32 = 0;

struct Target {
    texture: ID3D11Texture2D,
    rb: glow::Renderbuffer,
    fbo: glow::Framebuffer,
    registration: Handle,
    size: (i32, i32),
}

pub(super) struct Bridge {
    device: ID3D11Device,
    interop: Handle,
    close: Close,
    register: Register,
    unregister: Unregister,
    lock: Access,
    unlock: Access,
    target: Option<Target>,
    pub(super) failed: bool,
}

impl Bridge {
    pub(super) fn create(
        get: &GlProcAddrFn,
        vt: &MpvVtable,
        handle: *mut MpvHandle,
    ) -> Result<(Self, *mut MpvRenderContext)> {
        // SAFETY: WGL exports use the Windows calling convention. Reject
        // sentinel values returned by wglGetProcAddress for missing functions.
        macro_rules! proc_addr {
            ($name:expr, $ty:ty) => {{
                let ptr = get($name);
                ensure!(
                    (ptr as usize) > 3 && ptr as isize != -1,
                    "missing {:?}",
                    $name
                );
                std::mem::transmute::<*const c_void, $ty>(ptr)
            }};
        }
        unsafe {
            let dc = wglGetCurrentDC();
            ensure!(!dc.is_null(), "no current WGL device context");
            let extensions = proc_addr!(c"wglGetExtensionsStringARB", Extensions)(dc);
            ensure!(
                !extensions.is_null()
                    && CStr::from_ptr(extensions)
                        .to_bytes()
                        .split(|&b| b == b' ')
                        .any(|ext| ext == b"WGL_NV_DX_interop2"),
                "driver lacks WGL_NV_DX_interop2"
            );
            let open = proc_addr!(c"wglDXOpenDeviceNV", Open);
            let close = proc_addr!(c"wglDXCloseDeviceNV", Close);
            let register = proc_addr!(c"wglDXRegisterObjectNV", Register);
            let unregister = proc_addr!(c"wglDXUnregisterObjectNV", Unregister);
            let lock = proc_addr!(c"wglDXLockObjectsNV", Access);
            let unlock = proc_addr!(c"wglDXUnlockObjectsNV", Access);
            let mut device = None;
            D3D11CreateDevice(
                None::<&IDXGIAdapter>,
                D3D_DRIVER_TYPE_HARDWARE,
                Default::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            )?;
            let device = device.context("missing D3D11 device")?;
            let interop = open(device.as_raw());
            ensure!(!interop.is_null(), "GL driver rejected the D3D11 device");
            let bridge = Self {
                device,
                interop,
                close,
                register,
                unregister,
                lock,
                unlock,
                target: None,
                failed: false,
            };
            let mut init = Resource {
                ptr: bridge.device.as_raw(),
            };
            let mut args = [
                MpvRenderParam {
                    type_: MPV_RENDER_PARAM_API_TYPE,
                    data: c"d3d11".as_ptr().cast_mut().cast(),
                },
                MpvRenderParam {
                    type_: INIT,
                    data: std::ptr::addr_of_mut!(init).cast(),
                },
                MpvRenderParam {
                    type_: MPV_RENDER_PARAM_INVALID,
                    data: std::ptr::null_mut(),
                },
            ];
            let mut ctx = std::ptr::null_mut();
            let rc = (vt.mpv_render_context_create)(&mut ctx, handle, args.as_mut_ptr());
            ensure!(rc >= 0 && !ctx.is_null(), "libmpv D3D11 init returned {rc}");
            Ok((bridge, ctx))
        }
    }

    pub(super) fn release_target(&mut self, gl: Option<&glow::Context>) {
        if let Some(target) = self.target.take() {
            unsafe {
                (self.unregister)(self.interop, target.registration);
                if let Some(gl) = gl {
                    gl.delete_framebuffer(target.fbo);
                    gl.delete_renderbuffer(target.rb);
                }
            }
        }
    }

    fn resize(&mut self, gl: &glow::Context, w: i32, h: i32) -> Result<()> {
        self.release_target(Some(gl));
        let desc = D3D11_TEXTURE2D_DESC {
            Width: w as u32,
            Height: h as u32,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
            ..Default::default()
        };
        unsafe {
            let mut texture = None;
            self.device
                .CreateTexture2D(&desc, None, Some(&mut texture))?;
            let texture = texture.context("missing D3D11 target")?;
            let rb = gl.create_renderbuffer().map_err(anyhow::Error::msg)?;
            let fbo = gl.create_framebuffer().map_err(|e| {
                gl.delete_renderbuffer(rb);
                anyhow::Error::msg(e)
            })?;
            let registration = (self.register)(
                self.interop,
                texture.as_raw(),
                rb.0.get(),
                glow::RENDERBUFFER,
                WGL_ACCESS_READ_ONLY_NV,
            );
            if registration.is_null() {
                gl.delete_renderbuffer(rb);
                gl.delete_framebuffer(fbo);
                anyhow::bail!("WGL registration failed");
            }
            self.target = Some(Target {
                texture,
                rb,
                fbo,
                registration,
                size: (w, h),
            });
        }
        Ok(())
    }

    pub(super) fn draw(
        &mut self,
        gl: &glow::Context,
        vt: &MpvVtable,
        ctx: *mut MpvRenderContext,
        surface: &GlSurface,
    ) -> Result<()> {
        let (w, h) = (surface.w, surface.h);
        let first = self.target.is_none();
        let resize = self.target.as_ref().is_none_or(|t| t.size != (w, h));
        if resize {
            // Discard unrelated GL errors before validating a new interop target.
            unsafe {
                let _ = gl.get_error();
            }
            self.resize(gl, w, h)?;
        }
        let t = self.target.as_mut().context("no shared target")?;
        let mut fbo = Resource {
            ptr: t.texture.as_raw(),
        };
        let mut block: c_int = 0;
        let mut args = [
            MpvRenderParam {
                type_: FBO,
                data: std::ptr::addr_of_mut!(fbo).cast(),
            },
            MpvRenderParam {
                type_: MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME,
                data: std::ptr::addr_of_mut!(block).cast(),
            },
            MpvRenderParam {
                type_: MPV_RENDER_PARAM_INVALID,
                data: std::ptr::null_mut(),
            },
        ];
        unsafe {
            // D3D writes while unlocked. WGL lock synchronizes before GL reads.
            let rc = (vt.mpv_render_context_render)(ctx, args.as_mut_ptr());
            ensure!(rc >= 0, "libmpv D3D11 render returned {rc}");
            ensure!(
                (self.lock)(self.interop, 1, &mut t.registration) != 0,
                "WGL lock failed"
            );
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(t.fbo));
            if resize {
                gl.framebuffer_renderbuffer(
                    glow::READ_FRAMEBUFFER,
                    glow::COLOR_ATTACHMENT0,
                    glow::RENDERBUFFER,
                    Some(t.rb),
                );
            }
            let complete = !resize
                || gl.check_framebuffer_status(glow::READ_FRAMEBUFFER)
                    == glow::FRAMEBUFFER_COMPLETE;
            if complete {
                gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(surface.fbo));
                // D3D row zero is the top. Flip during this GPU-only copy.
                gl.blit_framebuffer(
                    0,
                    0,
                    w,
                    h,
                    0,
                    h,
                    w,
                    0,
                    glow::COLOR_BUFFER_BIT,
                    glow::NEAREST,
                );
            }
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, None);
            ensure!(
                (self.unlock)(self.interop, 1, &mut t.registration) != 0,
                "WGL unlock failed"
            );
            ensure!(complete, "shared framebuffer incomplete");
            if resize {
                let error = gl.get_error();
                ensure!(error == glow::NO_ERROR, "shared blit GL error {error:#x}");
            }
            if first {
                log::info!("D3D11 shared first frame copied ({w}x{h})");
            }
        }
        Ok(())
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        self.release_target(None);
        unsafe {
            (self.close)(self.interop);
        }
    }
}
