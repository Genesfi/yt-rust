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
        let mut vp9 = fmt(1080, false);
        vp9.mime = "video/webm; codecs=vp9".into();
        let mut candidates = vec![fmt(1080, false), vp9];
        assert_eq!(tv_vp9_alternative(&candidates, 0), Some(1));
        candidates[1].fps = 60;
        assert_eq!(tv_vp9_alternative(&candidates, 0), None);
        candidates[1].fps = 30;
        candidates[1].height = 720;
        assert_eq!(tv_vp9_alternative(&candidates, 0), None);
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
        let samsung = crate::proxy::TV_MEDIA_UA;
        assert_ne!(samsung, innertube::TvProfile::SamsungTizen.user_agent());
        assert_eq!(
            stream_ua_for_source("InnerTube (TVHTML5 Samsung OAuth)", false),
            Some(samsung)
        );
        let legacy = innertube::TvProfile::Legacy.user_agent();
        assert_ne!(legacy, innertube::TV_UA);
        assert_eq!(
            stream_ua_for_source("InnerTube (TVHTML5 Legacy+jsc)", false),
            Some(legacy)
        );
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

    #[test]
    fn video_gen_invalidates_only_superseded_video() {
        let gens = std::sync::Mutex::new(std::collections::HashMap::new());
        let g1 = bump_video_gen(&gens, "vidA");
        let gb = bump_video_gen(&gens, "vidB");
        assert!(is_video_gen_current(&gens, "vidA", g1));
        assert!(is_video_gen_current(&gens, "vidB", gb));

        let g2 = bump_video_gen(&gens, "vidA");
        assert!(!is_video_gen_current(&gens, "vidA", g1));
        assert!(is_video_gen_current(&gens, "vidA", g2));
        assert!(is_video_gen_current(&gens, "vidB", gb));
    }

    #[test]
    fn classifies_transient_network_errors() {
        let non_transport = anyhow::anyhow!("UNPLAYABLE: Sign in to confirm you're not a bot");
        assert!(!is_transient_network_err(&non_transport));

        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let addr = listener.local_addr().expect("local addr");
        let _accept_guard = std::thread::spawn(move || {
            let _accepted = listener.accept();
            std::thread::sleep(std::time::Duration::from_millis(200));
        });

        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("tokio rt");
        let req_err = rt
            .block_on(async move {
                let client = reqwest::Client::builder()
                    .no_proxy()
                    .timeout(std::time::Duration::from_millis(20))
                    .build()
                    .expect("client");
                client.get(format!("http://{addr}/")).send().await
            })
            .expect_err("expected timeout");
        let wrapped = anyhow::Error::new(req_err).context("player call failed");
        assert!(is_transient_network_err(&wrapped));
    }

    #[test]
    fn sanitizes_watchtime_segments_across_jumps_speedups_and_eof() {
        // Normal periodic flush passes through unchanged
        assert_eq!(
            sanitize_watchtime_segment(100.0, 140.0, 40.0, false, false, 100.0),
            Some((100.0, 140.0))
        );

        // AI Cut outro skip directly to EOF must not claim 221s watched in 5s
        assert_eq!(
            sanitize_watchtime_segment(2860.0, 3081.0, 5.0, true, true, 2860.0),
            Some((3079.5, 3081.0))
        );

        // Zero-length or tiny tail at EOF expands slightly to avoid st == et rejection
        assert_eq!(
            sanitize_watchtime_segment(3080.85, 3081.0, 0.2, true, true, 3080.85),
            Some((3079.5, 3081.0))
        );

        // Auto-Cut 3x SpeedUp clamping keeps `et` accurate while capping span <= 80s
        let (st, et) =
            sanitize_watchtime_segment(100.0, 220.0, 40.0, false, false, 100.0).expect("span");
        assert!((et - 220.0).abs() < 1e-6);
        assert!((et - st) <= 80.0 + 1e-6);
        assert!((st - 140.0).abs() < 1e-6);

        // Final flush after seek/pause when `from == to` still reports new position
        assert_eq!(
            sanitize_watchtime_segment(500.0, 500.0, 0.0, false, true, 100.0),
            Some((499.5, 500.0))
        );
    }

    #[test]
    fn playback_cursor_isolates_per_video_tracks_and_preserves_completion() {
        let cursor = PlaybackCursor::new();
        let (track_a, gen_a) = cursor.start_track("vidA", true);
        assert!(cursor.is_tracking("vidA"));

        // Starting another video (2nd tab / Short) must not disturb vidA
        let (_track_b, _gen_b) = cursor.start_track("vidB", true);
        assert!(cursor.is_tracking("vidA"));
        assert!(cursor.is_tracking("vidB"));
        assert_eq!(track_a.generation.load(Ordering::Acquire), gen_a);

        // Updating and completing vidA followed immediately by stop_video (same-frame autoplay)
        cursor.update_video("vidA", 3075.0, false);
        cursor.mark_completed("vidA", 3081.0);
        cursor.stop_video("vidA");
        assert_eq!(track_a.completed_pos_for(gen_a), Some(3081.0));
        assert!(!cursor.is_tracking("vidA"));
        assert!(cursor.is_tracking("vidB"));
    }

    #[test]
    fn hard_unplayable_error_matches_indonesian_and_alternate_restrictions() {
        for msg in [
            "UNPLAYABLE: Members only",
            "Join this channel to get access to members-only content.",
            "This video is available to this channel's members on level: VIP (or any higher level).",
            "Video ini khusus member",
            "Hanya tersedia untuk member",
            "Video pribadi",
            "Private video",
        ] {
            assert!(is_hard_unplayable_error(msg), "expected hard error for: {msg}");
        }
        assert!(!is_hard_unplayable_error("HTTP 403"));
        assert!(!is_hard_unplayable_error("connection timed out"));
    }
