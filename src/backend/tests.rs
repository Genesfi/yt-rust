#[allow(unused_imports)]
use crate::model::VideoFormat;

#[allow(unused_imports)]
use super::background::*;
#[allow(unused_imports)]
use super::cache::*;
#[allow(unused_imports)]
use super::media::*;
#[allow(unused_imports)]
use super::types::*;
#[allow(unused_imports)]
use super::watch::*;

    use super::*;

    #[test]
    fn picks_highest_adaptive_within_max_height() {
        let fmt = |height: u32, has_audio: bool| VideoFormat {
            itag: 0,
            url: format!("u{height}"),
            mime: "video/mp4; codecs=\"avc1\"".into(),
            width: height * 16 / 9,
            height,
            fps: 30,
            bitrate: 1_000_000,
            content_length: 0,
            has_audio,
        };
        let formats = vec![fmt(2160, false), fmt(1080, false), fmt(720, true)];
        assert_eq!(pick_format_index(&formats, 1080), Some(1));
        assert_eq!(pick_format_index(&formats, 720), Some(2));
        assert_eq!(pick_format_index(&[], 1080), None);

        // Vertical Shorts (e.g. 1080x1920, 720x1280, 360x640) must match by quality_class(), not raw height.
        let vfmt = |width: u32, height: u32, has_audio: bool| VideoFormat {
            itag: 0,
            url: format!("u{width}x{height}"),
            mime: "video/mp4; codecs=\"avc1\"".into(),
            width,
            height,
            fps: 30,
            bitrate: 1_000_000,
            content_length: 0,
            has_audio,
        };
        let vertical = vec![
            vfmt(1080, 1920, false),
            vfmt(720, 1280, false),
            vfmt(480, 854, false),
            vfmt(360, 640, true),
        ];
        assert_eq!(pick_format_index(&vertical, 720), Some(1));
        assert_eq!(pick_format_index(&vertical, 1080), Some(0));
    }

    #[test]
    fn encodes_base64_and_extracts_topic_query() {
        assert_eq!(encode_base64(b"Man"), "TWFu");
        assert_eq!(encode_base64(b"Ma"), "TWE=");
        assert_eq!(encode_base64(b"M"), "TQ==");
        assert_eq!(
            extract_related_topic_query(
                "Tips Jaga Jantung & Tidur (Full Podcast) [4K] #kesehatan | Dr. Tirta",
                "Tirta PengPengPeng",
            ),
            "Tips Jaga Jantung Tidur Dr. Tirta"
        );
    }

    #[test]
    fn maps_stream_source_to_expected_user_agent() {
        assert_eq!(
            stream_ua_for_source("InnerTube (TVHTML5+jsc auth)", false),
            Some(innertube::TV_UA)
        );
        assert_eq!(
            stream_ua_for_source("InnerTube (WEB_SAFARI+jsc auth HLS)", false),
            Some(innertube::WEB_SAFARI_UA)
        );
        assert_eq!(
            stream_ua_for_source("InnerTube (WEB+jsc auth)", false),
            Some(innertube::WEB_UA)
        );
        assert_eq!(
            stream_ua_for_source("yt-dlp", true),
            Some(innertube::WEB_UA)
        );
        assert_eq!(
            stream_ua_for_source("InnerTube (VisionOS)", false),
            None
        );
    }

    #[test]
    fn parses_live_stream_offline_waiting_reason() {
        assert_eq!(
            parse_live_stream_offline_reason(
                "LIVE_STREAM_OFFLINE: This live event will begin in 10 minutes."
            )
            .as_deref(),
            Some("This live event will begin in 10 minutes.")
        );
        assert_eq!(
            parse_live_stream_offline_reason("LIVE_STREAM_OFFLINE").as_deref(),
            Some("This live event hasn't started yet.")
        );
        assert_eq!(
            parse_live_stream_offline_reason("UNPLAYABLE: Sign in to confirm you're not a bot"),
            None
        );
    }
