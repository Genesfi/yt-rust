pub mod ai_cut;
pub mod auth;
pub mod autocut;
pub mod botguard;
pub mod codec;
pub mod i18n;
pub mod innertube;
#[cfg(feature = "jsc")]
pub mod jsc;
pub mod live_dvr;
pub mod model;
pub mod proxy;
pub mod region;
pub mod sponsorblock;
pub mod tv_challenge;
pub mod video_ai;

use std::sync::OnceLock;

static MEMORY_TRIM_HOOK: OnceLock<fn()> = OnceLock::new();

/// Registers an optional platform-specific process memory trim hook (e.g. Windows working-set trim).
pub fn set_memory_trim_hook(hook: fn()) {
    let _ = MEMORY_TRIM_HOOK.set(hook);
}

pub(crate) fn trim_process_memory() {
    if let Some(hook) = MEMORY_TRIM_HOOK.get() {
        hook();
    }
}
