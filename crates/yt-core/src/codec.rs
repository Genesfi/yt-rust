//! A soft preference for new stream selections. Never override the quality cap.
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum PreferredCodec {
    #[default]
    Auto,
    H264,
    Vp9,
    Av1,
}

// The desktop resolver and local HLS proxy run on separate workers.
static PREFERENCE: AtomicU8 = AtomicU8::new(0);

impl PreferredCodec {
    pub const ALL: [Self; 4] = [Self::Auto, Self::H264, Self::Vp9, Self::Av1];

    pub fn current() -> Self {
        Self::ALL[PREFERENCE.load(Ordering::Relaxed) as usize]
    }

    pub fn apply(self) {
        PREFERENCE.store(self as u8, Ordering::Relaxed);
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::H264 => "H.264",
            Self::Vp9 => "VP9",
            Self::Av1 => "AV1",
        }
    }

    pub fn matches(self, codecs: &str) -> bool {
        match self {
            Self::Auto => false,
            Self::H264 => {
                codecs.contains("avc1") || codecs.contains("avc3") || codecs.contains("h264")
            }
            Self::Vp9 => codecs.contains("vp9") || codecs.contains("vp09"),
            Self::Av1 => codecs.contains("av01") || codecs.contains("av1"),
        }
    }
}

#[test]
fn recognizes_manifest_codecs_and_preserves_auto() {
    assert!(PreferredCodec::Vp9.matches("vp09.00.51.08,opus"));
    assert!(PreferredCodec::Av1.matches("av01.0.08M.08"));
    assert!(PreferredCodec::H264.matches("video/mp4; codecs=\"avc1.640028\""));
    assert!(!PreferredCodec::Auto.matches("avc1"));
    assert!(!PreferredCodec::Av1.matches("avc1"));
}
