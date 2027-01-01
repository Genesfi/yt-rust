#[allow(unused_imports)]
use std::collections::{HashMap, HashSet};

#[allow(unused_imports)]
use crate::model::*;

#[allow(unused_imports)]
use super::channel::*;
#[allow(unused_imports)]
use super::comments::*;
#[allow(unused_imports)]
use super::feeds::*;
#[allow(unused_imports)]
use super::live_chat::*;
#[allow(unused_imports)]
use super::notifications::*;
#[allow(unused_imports)]
use super::parsers::*;
#[allow(unused_imports)]
use super::playlists::*;
#[allow(unused_imports)]
use super::search::*;
#[allow(unused_imports)]
use super::shorts::*;
#[allow(unused_imports)]
use super::transcript::*;
#[allow(unused_imports)]
use super::watch::*;
    use super::*;

    #[test]
    fn completed_live_replay_retains_segment_tracks_separately_from_live() {
        let mut player = json!({
            "videoDetails": {"isLiveContent": true, "isLive": false, "lengthSeconds": "8738"},
            "streamingData": {"adaptiveFormats": [
                {"itag": 299, "mimeType": "video/mp4", "height": 1080, "url": "https://example.test/v", "targetDurationSec": 2},
                {"itag": 140, "mimeType": "audio/mp4", "url": "https://example.test/a", "targetDurationSec": 2}
            ]}
        });
        let data = build_watch_data("test", player.clone(), None);
        assert!(data.live_dvr.is_none());
        assert!(data.replay_archive.unwrap().segments.is_some());
        player["videoDetails"]["isLiveDvrEnabled"] = json!(false);
        assert!(build_watch_data("test", player, None).replay_archive.is_none());
    }

    #[test]
    fn completed_live_replay_keeps_full_direct_tracks_alongside_hls() {
        let player = json!({
            "videoDetails": {"isLiveContent": true, "isLive": false, "lengthSeconds": "8738"},
            "streamingData": {
                "hlsManifestUrl": "https://example.test/partial.m3u8",
                "adaptiveFormats": [
                    {"itag": 137, "mimeType": "video/mp4", "height": 1080, "url": "https://example.test/short",
                     "contentLength": "10000", "approxDurationMs": "7200000", "bitrate": 8000},
                    {"itag": 299, "mimeType": "video/mp4", "height": 1080, "url": "https://example.test/full",
                     "contentLength": "10000", "approxDurationMs": "8738000", "bitrate": 4000},
                    {"itag": 140, "mimeType": "audio/mp4", "url": "https://example.test/audio",
                     "contentLength": "5000", "approxDurationMs": "8738000"}
                ]
            }
        });
        let data = build_watch_data("test", player.clone(), None);
        let archive = data.replay_archive.unwrap();
        assert_eq!(archive.video_formats.len(), 1);
        assert_eq!(archive.video_formats[0].itag, 299);
        assert_eq!(archive.audio_tracks.len(), 1);
        assert!(data.hls_url.is_some());

        let mut live = player;
        live["videoDetails"]["isLive"] = json!(true);
        assert!(build_watch_data("test", live, None).replay_archive.is_none());
    }

    #[test]
    fn extracts_video_ids_from_various_youtube_links() {
        assert_eq!(extract_video_id("dQw4w9WgXcQ").as_deref(), Some("dQw4w9WgXcQ"));
        assert_eq!(
            extract_video_id("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=42s").as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            extract_video_id("https://youtu.be/dQw4w9WgXcQ?si=abc").as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            extract_video_id("https://www.youtube.com/shorts/dQw4w9WgXcQ").as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(extract_video_id("rust egui tutorial"), None);
    }

    #[test]
    fn parses_chapters_from_description() {
        let desc = "Check this out:\n0:00 Intro\n01:30 - Main Topic\n1:02:10 Outro";
        let ch = parse_chapters(desc, 4000.0);
        assert_eq!(ch.len(), 3);
        assert_eq!((ch[0].start_secs, ch[0].title.as_str()), (0.0, "Intro"));
        assert_eq!((ch[1].start_secs, ch[1].title.as_str()), (90.0, "Main Topic"));
        assert_eq!((ch[2].start_secs, ch[2].title.as_str()), (3730.0, "Outro"));
    }

    #[test]
    fn parses_storyboard_spec_and_computes_frame_uv() {
        let spec = "https://i.ytimg.com/sb/abc/storyboard3_L$L/$N.jpg?sqp=1|48#27#10#10#10#1000#default#s0|160#90#12#5#2#5000#M$M#s2";
        let sb = parse_storyboard(spec).unwrap();
        assert_eq!((sb.level, sb.width, sb.cols, sb.rows), (1, 160, 5, 2));
        // 0s -> frame 0 -> sheet 0, col 0, row 0 (10 frames on sheet 0 -> 2 rows)
        let (u0, uv0) = sb.frame_at(0.0, 60.0).unwrap();
        assert_eq!(u0, "https://i.ytimg.com/sb/abc/storyboard3_L1/M0.jpg?sqp=1&sigh=s2");
        assert!((uv0[0] - 0.0).abs() < 1e-4 && (uv0[2] - 0.2).abs() < 1e-4);
        assert!((uv0[1] - 0.0).abs() < 1e-4 && (uv0[3] - 0.5).abs() < 1e-4);
        // 50s -> frame 10 -> sheet 1 (only 2 frames -> 1 row), col 0, row 0
        let (u1, uv1) = sb.frame_at(50.0, 60.0).unwrap();
        assert_eq!(u1, "https://i.ytimg.com/sb/abc/storyboard3_L1/M1.jpg?sqp=1&sigh=s2");
        assert!((uv1[1] - 0.0).abs() < 1e-4 && (uv1[3] - 1.0).abs() < 1e-4);
    }

    #[test]
    fn parses_resume_bar_and_multi_audio_tracks() {
        let vr = json!({
            "videoId": "abcdefghijk",
            "title": { "simpleText": "Test" },
            "thumbnailOverlays": [{
                "thumbnailOverlayResumePlaybackRenderer": { "percentDurationWatched": 45 }
            }],
            "navigationEndpoint": { "watchEndpoint": { "startTimeSeconds": 128 } }
        });
        let item = parse_video_renderer(&vr).unwrap();
        assert_eq!(item.watched_percent, Some(0.45));
        assert_eq!(item.resume_secs, Some(128.0));

        let adaptive = vec![
            json!({
                "itag": 140,
                "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"",
                "bitrate": 128000,
                "url": "https://example.com/id",
                "audioTrack": { "id": "id.3", "displayName": "Indonesian", "audioIsDefault": false }
            }),
            json!({
                "itag": 251,
                "mimeType": "audio/webm; codecs=\"opus\"",
                "bitrate": 160000,
                "url": "https://example.com/en",
                "audioTrack": { "id": "en.4", "displayName": "English original", "audioIsDefault": true }
            }),
        ];
        let tracks = parse_audio_tracks(&adaptive);
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].label, "English original");

        // Original Indonesian track must beat an English AI-dubbed track even when YouTube
        // flags the English dub with `audioIsDefault: true` due to `hl=en`.
        let dubbed_adaptive = vec![
            json!({
                "itag": 251,
                "mimeType": "audio/webm",
                "bitrate": 135000,
                "url": "https://example.com/en_dub",
                "audioTrack": { "id": "en.3", "displayName": "English (US)", "audioIsDefault": true }
            }),
            json!({
                "itag": 251,
                "mimeType": "audio/webm",
                "bitrate": 128000,
                "url": "https://example.com/id_orig",
                "audioTrack": { "id": "id.4", "displayName": "Indonesian original", "audioIsDefault": false }
            }),
        ];
        let dubbed_tracks = parse_audio_tracks(&dubbed_adaptive);
        assert_eq!(dubbed_tracks.len(), 2);
        assert_eq!(dubbed_tracks[0].label, "Indonesian original");
        assert_eq!(dubbed_tracks[1].label, "English (US)");
        assert!(tracks[0].is_default);
        assert_eq!(tracks[1].label, "Indonesian");

        let add_to = json!({
            "contents": [{
                "addToPlaylistRenderer": {
                    "playlists": [
                        { "playlistAddToOptionRenderer": { "playlistId": "WL", "title": { "simpleText": "Watch Later" }, "containsSelectedVideos": "NONE" } },
                        { "playlistAddToOptionRenderer": { "playlistId": "PL123", "title": { "simpleText": "Favorites" }, "containsSelectedVideos": "ALL" } }
                    ]
                }
            }]
        });
        let opts = parse_add_to_playlist(&add_to);
        assert_eq!(opts.len(), 2);
        assert_eq!((opts[0].id.as_str(), opts[0].is_added), ("WL", false));
        assert_eq!((opts[1].id.as_str(), opts[1].is_added), ("PL123", true));

        let lockup = json!({
            "contentType": "LOCKUP_CONTENT_TYPE_VIDEO",
            "contentId": "dQw4w9WgXcQ",
            "contentImage": {
                "thumbnailViewModel": {
                    "overlays": [{
                        "thumbnailBottomOverlayViewModel": {
                            "badges": [{
                                "thumbnailBadgeViewModel": { "text": "3:32" }
                            }],
                            "progressBar": {
                                "thumbnailOverlayProgressBarViewModel": { "startPercent": 52 }
                            }
                        }
                    }]
                }
            },
            "metadata": {
                "lockupMetadataViewModel": {
                    "title": { "content": "Song" }
                }
            }
        });
        let lm_item = parse_lockup_view_model(&lockup).unwrap();
        assert_eq!(lm_item.duration_text, "3:32");
        assert_eq!(lm_item.watched_percent, Some(0.52));
        assert!(lm_item.resume_secs.is_some());
    }

    #[test]
    fn parses_like_status_from_framework_updates() {
        let next = json!({
            "contents": {
                "twoColumnWatchNextResults": {
                    "results": {
                        "results": {
                            "contents": [{
                                "videoPrimaryInfoRenderer": {
                                    "videoActions": {
                                        "menuRenderer": {
                                            "topLevelButtons": [{
                                                "segmentedLikeDislikeButtonViewModel": {
                                                    "likeButtonViewModel": {
                                                        "likeButtonViewModel": {
                                                            "likeStatusEntityKey": "LIKE_KEY_1",
                                                            "toggleButtonViewModel": {
                                                                "toggleButtonViewModel": {
                                                                    "isToggled": false,
                                                                    "defaultButtonViewModel": {
                                                                        "buttonViewModel": { "title": "313" }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    },
                                                    "dislikeButtonViewModel": {
                                                        "dislikeButtonViewModel": {
                                                            "toggleButtonViewModel": {
                                                                "toggleButtonViewModel": { "isToggled": false }
                                                            }
                                                        }
                                                    }
                                                }
                                            }]
                                        }
                                    }
                                }
                            }]
                        }
                    }
                }
            },
            "frameworkUpdates": {
                "entityBatchUpdate": {
                    "mutations": [{
                        "entityKey": "LIKE_KEY_1",
                        "payload": {
                            "likeStatusEntity": {
                                "likeStatus": "LIKE"
                            }
                        }
                    }]
                }
            }
        });
        let (_, _, likes, liked, disliked, _, _, _, _, _, _, _, _, _, _) =
            parse_next_metadata(&next, "abc12345678");
        assert_eq!(likes, "313");
        assert!(liked);
        assert!(!disliked);

        // A refresh can include status entities for other videos. Keep the
        // watch button's own toggle state when its entity is missing.
        let mut next = next;
        next["contents"]["twoColumnWatchNextResults"]["results"]["results"]["contents"][0]
            ["videoPrimaryInfoRenderer"]["videoActions"]["menuRenderer"]["topLevelButtons"][0]
            ["segmentedLikeDislikeButtonViewModel"]["likeButtonViewModel"]["likeButtonViewModel"]
            ["toggleButtonViewModel"]["toggleButtonViewModel"]["isToggled"] = json!(true);
        next["frameworkUpdates"]["entityBatchUpdate"]["mutations"][0]["entityKey"] = json!("OTHER_VIDEO");
        next["frameworkUpdates"]["entityBatchUpdate"]["mutations"][0]["payload"]
            ["likeStatusEntity"]["likeStatus"] = json!("INDIFFERENT");

        let (_, _, _, liked, disliked, _, _, _, _, _, _, _, _, _, _) =
            parse_next_metadata(&next, "abc12345678");
        assert!(liked);
        assert!(!disliked);
    }

    #[test]
    fn find_continuation_item_token_ignores_chip_continuations() {
        let sec = json!({
            "secondaryResults": {
                "results": [
                    {
                        "relatedChipCloudRenderer": {
                            "content": {
                                "chipCloudRenderer": {
                                    "chips": [{
                                        "chipCloudChipRenderer": {
                                            "navigationEndpoint": {
                                                "continuationCommand": { "token": "CHIP_TOKEN" }
                                            }
                                        }
                                    }]
                                }
                            }
                        }
                    },
                    {
                        "continuationItemRenderer": {
                            "continuationEndpoint": {
                                "continuationCommand": { "token": "PAGE_TOKEN_2" }
                            }
                        }
                    }
                ]
            }
        });
        assert_eq!(
            find_continuation_item_token(&sec).as_deref(),
            Some("PAGE_TOKEN_2")
        );
    }

    #[test]
    fn archived_vod_with_live_chat_token_is_not_marked_live() {
        let archived = json!({
            "contents": {
                "twoColumnWatchNextResults": {
                    "results": {
                        "results": {
                            "contents": [{
                                "videoPrimaryInfoRenderer": {
                                    "viewCount": {
                                        "videoViewCountRenderer": { "isLive": false }
                                    }
                                }
                            }]
                        }
                    },
                    "conversationBar": {
                        "liveChatRenderer": {
                            "continuations": [{
                                "reloadContinuationData": { "continuation": "REPLAY_TOKEN" }
                            }]
                        }
                    }
                }
            }
        });
        assert!(!is_next_live(&archived));

        let active = json!({
            "contents": {
                "twoColumnWatchNextResults": {
                    "results": {
                        "results": {
                            "contents": [{
                                "videoPrimaryInfoRenderer": {
                                    "viewCount": {
                                        "videoViewCountRenderer": { "isLive": true }
                                    }
                                }
                            }]
                        }
                    }
                }
            }
        });
        assert!(is_next_live(&active));
    }

    #[test]
    fn parses_hls_master_playlist_variants_and_audio() {
        let m3u8 = "\
#EXTM3U
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"234\",NAME=\"English\",DEFAULT=YES,URI=\"audio/234.m3u8\"
#EXT-X-STREAM-INF:BANDWIDTH=1200000,RESOLUTION=854x480,FRAME-RATE=30.000,CODECS=\"avc1.4d401f\",AUDIO=\"234\"
480p.m3u8
#EXT-X-STREAM-INF:BANDWIDTH=4500000,RESOLUTION=1920x1080,FRAME-RATE=60.000,CODECS=\"avc1.64002a\",AUDIO=\"234\"
1080p60.m3u8
#EXT-X-STREAM-INF:BANDWIDTH=2500000,RESOLUTION=1280x720,FRAME-RATE=30.000,CODECS=\"avc1.4d401f\",AUDIO=\"234\"
720p.m3u8
";
        let (fmts, audio) = parse_hls_master_variants(
            m3u8,
            "https://manifest.googlevideo.com/api/manifest/hls_variant/master.m3u8",
        );
        assert_eq!(audio.len(), 1);
        assert_eq!(
            audio[0].url,
            "https://manifest.googlevideo.com/api/manifest/hls_variant/audio/234.m3u8"
        );
        assert_eq!(fmts.len(), 3);
        assert_eq!((fmts[0].height, fmts[0].fps, fmts[0].has_audio), (1080, 60, false));
        assert_eq!(
            fmts[0].url,
            "https://manifest.googlevideo.com/api/manifest/hls_variant/1080p60.m3u8"
        );
        assert_eq!((fmts[1].height, fmts[2].height), (720, 480));
    }

    #[test]
    fn classifies_login_required_and_playable_urls() {
        assert!(is_login_or_age_error(&anyhow::anyhow!(
            "LOGIN_REQUIRED: Sign in to confirm your age"
        )));
        assert!(!is_login_or_age_error(&anyhow::anyhow!(
            "VIDEO_NOT_FOUND: Video unavailable"
        )));
        let no_url = json!({
            "streamingData": {
                "adaptiveFormats": [{ "itag": 137, "signatureCipher": "s=abc" }]
            }
        });
        assert!(!has_playable_url(&no_url));
        let with_url = json!({
            "streamingData": {
                "hlsManifestUrl": "https://manifest.googlevideo.com/live.m3u8"
            }
        });
        assert!(has_playable_url(&with_url));
        assert!(!is_preferred_player_response(&with_url));
        let live_hls = json!({
            "videoDetails": { "isLive": true },
            "streamingData": {
                "hlsManifestUrl": "https://manifest.googlevideo.com/live.m3u8"
            }
        });
        assert!(is_preferred_player_response(&live_hls));

        let post_live_noclen = json!({
            "videoDetails": { "isLive": false, "lengthSeconds": "11456" },
            "streamingData": {
                "adaptiveFormats": [{
                    "itag": 299,
                    "mimeType": "video/mp4; codecs=\"avc1.64002a\"",
                    "url": "https://rr4.googlevideo.com/videoplayback?source=yt_live_broadcast&live=1&noclen=1"
                }],
                "hlsManifestUrl": "https://manifest.googlevideo.com/vod.m3u8"
            }
        });
        assert!(!has_adaptive_video_url(&post_live_noclen));
        assert!(has_playable_url(&post_live_noclen));
        assert!(!is_preferred_player_response(&post_live_noclen));
    }

    #[test]
    fn selects_hd_or_hls_player_over_360p_only_response() {
        let vis_360_only = json!({
            "streamingData": {
                "formats": [{
                    "itag": 18,
                    "height": 360,
                    "mimeType": "video/mp4; codecs=\"avc1.42001E, mp4a.40.2\"",
                    "url": "https://example.com/360.mp4"
                }]
            }
        });
        let avr_1080 = json!({
            "streamingData": {
                "adaptiveFormats": [{
                    "itag": 137,
                    "height": 1080,
                    "mimeType": "video/mp4; codecs=\"avc1.640028\"",
                    "url": "https://example.com/1080.mp4"
                }]
            }
        });
        let (_, client) = select_best_player_response([
            (PlayerClient::VisionOs, Ok(vis_360_only.clone())),
            (PlayerClient::AndroidVr, Ok(avr_1080.clone())),
        ])
        .unwrap();
        assert_eq!(client, PlayerClient::AndroidVr);

        let vis_hls_with_360 = json!({
            "streamingData": {
                "formats": [{
                    "itag": 18,
                    "height": 360,
                    "mimeType": "video/mp4; codecs=\"avc1.42001E, mp4a.40.2\"",
                    "url": "https://example.com/360.mp4"
                }],
                "hlsManifestUrl": "https://manifest.googlevideo.com/master.m3u8"
            }
        });
        let (_, client_hls) = select_best_player_response([
            (PlayerClient::VisionOs, Ok(vis_hls_with_360.clone())),
            (PlayerClient::AndroidVr, Ok(vis_360_only)),
        ])
        .unwrap();
        assert_eq!(client_hls, PlayerClient::VisionOs);

        let (_, client_hls_over_avr) = select_best_player_response([
            (PlayerClient::VisionOs, Ok(vis_hls_with_360)),
            (PlayerClient::AndroidVr, Ok(avr_1080)),
        ])
        .unwrap();
        assert_eq!(client_hls_over_avr, PlayerClient::VisionOs);

        let vis_hls_1080 = json!({
            "streamingData": {
                "adaptiveFormats": [{
                    "itag": 137,
                    "height": 1080,
                    "mimeType": "video/mp4; codecs=\"avc1.640028\"",
                    "url": "https://example.com/1080.mp4"
                }],
                "hlsManifestUrl": "https://manifest.googlevideo.com/master.m3u8"
            }
        });
        let avr_2160 = json!({
            "streamingData": {
                "adaptiveFormats": [{
                    "itag": 313,
                    "height": 2160,
                    "mimeType": "video/webm; codecs=\"vp9\"",
                    "url": "https://example.com/2160.webm"
                }]
            }
        });
        let (_, client_hls_1080_over_avr_2160) = select_best_player_response([
            (PlayerClient::VisionOs, Ok(vis_hls_1080)),
            (PlayerClient::AndroidVr, Ok(avr_2160)),
        ])
        .unwrap();
        assert_eq!(client_hls_1080_over_avr_2160, PlayerClient::VisionOs);
    }

    #[test]
    fn parses_playlist_video_set_video_id() {
        let pvr = json!({
            "videoId": "dQw4w9WgXcQ",
            "title": { "simpleText": "Track 1" },
            "setVideoId": "SET_VID_ABC",
            "lengthText": { "simpleText": "3:32" }
        });
        let item = parse_playlist_video_renderer(&pvr).unwrap();
        assert_eq!(item.playlist_set_video_id.as_deref(), Some("SET_VID_ABC"));
    }

    #[test]
    fn parses_live_chat_replay_superchat_membership_and_emotes() {
        let resp = json!({
            "continuationContents": {
                "liveChatContinuation": {
                    "continuations": [{
                        "liveChatReplayContinuationData": { "continuation": "NEXT_REPLAY_TOK" }
                    }],
                    "actions": [
                        {
                            "replayChatItemAction": {
                                "videoOffsetTimeMsec": "42500",
                                "actions": [{
                                    "addChatItemAction": {
                                        "item": {
                                            "liveChatPaidMessageRenderer": {
                                                "id": "sc1",
                                                "authorName": { "simpleText": "Supporter" },
                                                "purchaseAmountText": { "simpleText": "$5.00" },
                                                "bodyBackgroundColor": 4280191205u64,
                                                "message": {
                                                    "runs": [
                                                        { "text": "Great stream " },
                                                        {
                                                            "emoji": {
                                                                "emojiId": "UC/EM1",
                                                                "isCustomEmoji": true,
                                                                "shortcuts": [":hype:"],
                                                                "image": { "thumbnails": [{ "url": "https://yt.gg/em1.png" }] }
                                                            }
                                                        }
                                                    ]
                                                }
                                            }
                                        }
                                    }
                                }]
                            }
                        },
                        {
                            "addChatItemAction": {
                                "item": {
                                    "liveChatMembershipItemRenderer": {
                                        "id": "mem1",
                                        "authorName": { "simpleText": "NewMem" },
                                        "headerSubtext": { "simpleText": "Member for 2 months" }
                                    }
                                }
                            }
                        }
                    ]
                }
            }
        });
        let page = parse_live_chat_response(&resp);
        assert!(page.is_replay);
        assert_eq!(page.next_token.as_deref(), Some("NEXT_REPLAY_TOK"));
        assert_eq!(page.messages.len(), 2);
        assert_eq!(page.messages[0].offset_ms, Some(42500));
        assert!(matches!(
            page.messages[0].kind,
            LiveChatKind::SuperChat { ref amount, .. } if amount == "$5.00"
        ));
        assert!(matches!(
            page.messages[1].kind,
            LiveChatKind::Membership { ref header } if header == "Member for 2 months"
        ));
        assert_eq!(page.emotes.len(), 1);
        let segs = build_live_chat_segments("hi :hype: bye", &page.emotes);
        assert_eq!(segs.len(), 3);
        assert_eq!(segs[1]["emojiId"], "UC/EM1");
    }

    #[test]
    fn parses_comment_pinned_heart_and_like_params() {
        let mut entity_map = std::collections::HashMap::new();
        entity_map.insert(
            "K1".to_owned(),
            json!({
                "properties": { "commentId": "C1", "publishedTime": "1d ago", "content": { "content": "Hello!" } },
                "author": { "displayName": "Alice" },
                "toolbar": {
                    "likeCountNotliked": "42",
                    "likeState": "TOOLBAR_LIKE_STATE_INDIFFERENT",
                    "heartState": "TOOLBAR_HEART_STATE_HEARTED"
                }
            }),
        );
        let mut surface_map = std::collections::HashMap::new();
        surface_map.insert(
            "S1".to_owned(),
            json!({
                "likeCommand": { "innertubeCommand": { "performCommentActionEndpoint": { "action": "ACT_LIKE" } } },
                "unlikeCommand": { "innertubeCommand": { "performCommentActionEndpoint": { "action": "ACT_UNLIKE" } } }
            }),
        );
        let entry = json!({
            "commentThreadRenderer": {
                "commentViewModel": {
                    "commentViewModel": {
                        "commentKey": "K1",
                        "commentSurfaceKey": "S1",
                        "pinnedText": "Pinned by Creator"
                    }
                }
            }
        });
        let item = parse_comment_entry(&entry, &entity_map, &surface_map).unwrap();
        assert!(item.is_pinned);
        assert!(item.has_creator_heart);
        assert!(!item.is_liked);
        assert_eq!(item.like_action_params.as_deref(), Some("ACT_LIKE"));
        assert_eq!(item.unlike_action_params.as_deref(), Some("ACT_UNLIKE"));
    }

    #[test]
    fn notification_actions_ignore_quoted_titles_and_preserve_membership() {
        use NotificationKind::*;
        let menu = json!([
            {"notificationRenderer":{"shortMessage":{"simpleText":"🌟 @iyanwo7579 replied: \"@migi.gustian 🔴 live now\""},"navigationEndpoint":{"watchEndpoint":{"videoId":"abcdefghijk"}}}},
            {"notificationViewModel":{"title":{"content":"@a mentioned you in a comment: hello"}}},
            {"notificationRenderer":{"shortMessage":{"simpleText":"A membalas komentar Anda: halo"}}},
            {"notificationRenderer":{"shortMessage":{"simpleText":"B menyebut Anda dalam komentar"}}},
            {"notificationRenderer":{"shortMessage":{"simpleText":"C uploaded: @a replied: members only"},"navigationEndpoint":{"watchEndpoint":{"videoId":"abcdefghijk"}}}},
            {"notificationRenderer":{"shortMessage":{"simpleText":"New members-only video: A: Demo"}}},
            {"notificationViewModel":{"title":{"content":"D is live: demo"},"badges":[{"style":"BADGE_STYLE_MEMBERS_ONLY"}]}},
            {"notificationRenderer":{"shortMessage":{"simpleText":"Video khusus pelanggan baru: Demo"}}}
        ]);
        let (items, _, _) = parse_notifications_menu(&menu);
        assert_eq!(items.iter().map(|n| n.kind).collect::<Vec<_>>(),
            [Reply, Mention, Reply, Mention, Regular, Members, Members, Members]);
        assert!(!items[0].is_live);
        assert!(items[6].is_live);
        let sub = NotificationMenuItem {
            kind: Members, video_id: Some("abcdefghijk".into()), ..Default::default()
        };
        let merged = merge_and_sort_notifications(items, vec![sub]);
        assert_eq!(merged.len(), 8);
        assert!(merged.iter().any(|n| n.message.starts_with("C uploaded") && n.kind == Members));
        assert!(merged.iter().any(|n| n.kind == Reply && n.video_id.is_some()));
    }

    #[test]
    fn parses_notifications_menu_and_channel_bell_levels() {
        let menu = json!({
            "actions": [
                { "updateNotificationsUnseenCountAction": { "unseenCount": 3 } },
                {
                    "openPopupAction": {
                        "popup": {
                            "multiPageMenuRenderer": {
                                "sections": [{
                                    "multiPageMenuNotificationSectionRenderer": {
                                        "notificationSectionHeaderRenderer": {
                                            "title": { "simpleText": "Important" }
                                        },
                                        "items": [{
                                            "notificationRenderer": {
                                                "notificationId": "N1",
                                                "shortMessage": { "simpleText": "Rust Channel uploaded: Async Deep Dive" },
                                                "sentTimeText": { "simpleText": "1 hour ago" },
                                                "read": false,
                                                "thumbnail": { "thumbnails": [{ "url": "//yt3.ggpht.com/av.jpg" }] },
                                                "videoThumbnail": { "thumbnails": [{ "url": "https://i.ytimg.com/vi/abc/hqdefault.jpg" }] },
                                                "navigationEndpoint": { "watchEndpoint": { "videoId": "abc123" } },
                                                "recordNotificationInteractionsEndpoint": {
                                                    "serializedInteractionsRequest": "SEEN_TOK"
                                                }
                                            }
                                        },
                                        {
                                            "notificationRenderer": {
                                                "notificationId": "N2",
                                                "shortMessage": { "simpleText": "Creator uploaded Short: Quick Tip" },
                                                "sentTimeText": { "simpleText": "10 minutes ago" },
                                                "read": false,
                                                "navigationEndpoint": { "reelWatchEndpoint": { "videoId": "shrt999" } }
                                            }
                                        }]
                                    }
                                }]
                            }
                        }
                    }
                }
            ]
        });
        let (items, unseen, seen_tok) = parse_notifications_menu(&menu);
        assert_eq!(unseen, 3);
        assert_eq!(seen_tok.as_deref(), Some("SEEN_TOK"));
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].video_id.as_deref(), Some("abc123"));
        assert_eq!(items[0].section.as_deref(), Some("Important"));
        assert!(!items[0].read);
        assert_eq!(items[1].video_id.as_deref(), Some("shrt999"));
        assert_eq!(
            items[0].channel_avatar_url.as_deref(),
            Some("https://yt3.ggpht.com/av.jpg")
        );

        let sub_btn = json!({
            "subscribeButtonRenderer": {
                "subscribed": true,
                "notificationPreferenceButton": {
                    "subscriptionNotificationToggleButtonRenderer": {
                        "currentStateId": 2,
                        "states": [
                            { "stateId": 2, "state": { "buttonRenderer": { "icon": { "iconType": "NOTIFICATIONS_ACTIVE" } } } },
                            { "stateId": 3, "state": { "buttonRenderer": { "icon": { "iconType": "NOTIFICATIONS" } } } }
                        ],
                        "command": {
                            "openPopupAction": {
                                "popup": {
                                    "menuPopupRenderer": {
                                        "items": [
                                            { "menuServiceItemRenderer": { "text": { "simpleText": "All" }, "serviceEndpoint": { "modifyChannelNotificationPreferenceEndpoint": { "params": "P_ALL" } } } },
                                            { "menuServiceItemRenderer": { "text": { "simpleText": "Personalized" }, "serviceEndpoint": { "modifyChannelNotificationPreferenceEndpoint": { "params": "P_PERS" } } } },
                                            { "menuServiceItemRenderer": { "text": { "simpleText": "None" }, "serviceEndpoint": { "modifyChannelNotificationPreferenceEndpoint": { "params": "P_NONE" } } } }
                                        ]
                                    }
                                }
                            }
                        }
                    }
                }
            }
        });
        let prefs = parse_channel_notification_params(&sub_btn);
        assert_eq!(prefs.level, NotificationLevel::All);
        assert_eq!(prefs.params_for(NotificationLevel::All), Some("P_ALL"));
        assert_eq!(
            prefs.params_for(NotificationLevel::Personalized),
            Some("P_PERS")
        );
        assert_eq!(prefs.params_for(NotificationLevel::None), Some("P_NONE"));
    }

    #[test]
    fn parses_home_filter_chip_continuation_tokens() {
        let home = json!({
            "header": {
                "feedFilterChipBarRenderer": {
                    "contents": [
                        {
                            "chipCloudChipRenderer": {
                                "text": { "simpleText": "All" },
                                "isSelected": true,
                                "navigationEndpoint": {
                                    "continuationCommand": { "token": "CONT_ALL" }
                                }
                            }
                        },
                        {
                            "chipCloudChipRenderer": {
                                "text": { "simpleText": "Gaming" },
                                "isSelected": false,
                                "navigationEndpoint": {
                                    "continuationCommand": { "token": "CONT_GAMING" }
                                }
                            }
                        },
                        {
                            "chipCloudChipRenderer": {
                                "text": { "simpleText": "Podcasts" },
                                "isSelected": false,
                                "navigationEndpoint": {
                                    "browseEndpoint": { "params": "PAR_POD" }
                                }
                            }
                        }
                    ]
                }
            }
        });
        let chips = collect_home_chips(&home);
        assert_eq!(chips.len(), 3);
        assert!(chips[0].selected);
        assert_eq!(chips[0].continuation.as_deref(), Some("CONT_ALL"));
        assert_eq!(chips[1].title, "Gaming");
        assert_eq!(chips[1].continuation.as_deref(), Some("CONT_GAMING"));
        assert_eq!(chips[2].params.as_deref(), Some("PAR_POD"));
    }

    #[test]
    fn parses_channel_chip_bar_view_model_sort_chips() {
        let ch = json!({
            "header": {
                "chipBarViewModel": {
                    "chips": [
                        {
                            "chipViewModel": {
                                "text": "Latest",
                                "selected": true,
                                "tapCommand": {
                                    "innertubeCommand": {
                                        "continuationCommand": { "token": "TOK_LATEST" }
                                    }
                                }
                            }
                        },
                        {
                            "chipViewModel": {
                                "text": "Popular",
                                "selected": false,
                                "tapCommand": {
                                    "innertubeCommand": {
                                        "continuationCommand": { "token": "TOK_POPULAR" }
                                    }
                                }
                            }
                        },
                        {
                            "chipViewModel": {
                                "text": "Oldest",
                                "selected": false,
                                "tapCommand": {
                                    "innertubeCommand": {
                                        "continuationCommand": { "token": "TOK_OLDEST" }
                                    }
                                }
                            }
                        }
                    ]
                }
            }
        });
        let (_, page) = parse_channel_response(&ch, "UCtest");
        assert!(page.continuation.is_none());
        let mut paged = ch.clone();
        paged["contents"] = json!({"continuationItemRenderer":{
            "continuationEndpoint":{"continuationCommand":{"token":"PAGE_TWO"}}
        }});
        let (_, page) = parse_channel_response(&paged, "UCtest");
        assert_eq!(page.continuation.as_deref(), Some("PAGE_TWO"));
        let search_resp = json!({
            "contents": {
                "twoColumnSearchResultsRenderer": {
                    "primaryContents": {
                        "sectionListRenderer": {
                            "subMenu": {
                                "searchSubMenuRenderer": {
                                    "groups": [{
                                        "chipCloudChipRenderer": {
                                            "navigationEndpoint": {
                                                "continuationCommand": { "token": "WRONG_CHIP_TOK" }
                                            }
                                        }
                                    }]
                                }
                            },
                            "contents": [{
                                "continuationItemRenderer": {
                                    "continuationEndpoint": {
                                        "continuationCommand": { "token": "REAL_SEARCH_PAGE_2" }
                                    }
                                }
                            }]
                        }
                    }
                }
            }
        });
        assert_eq!(
            parse_search_results(&search_resp).continuation.as_deref(),
            Some("REAL_SEARCH_PAGE_2")
        );
        let chips = collect_chips(&ch);
        assert_eq!(chips.len(), 3);
        assert_eq!(chips[0].title, "Latest");
        assert!(chips[0].selected);
        assert_eq!(chips[1].title, "Popular");
        assert!(!chips[1].selected);
        assert_eq!(chips[1].continuation.as_deref(), Some("TOK_POPULAR"));
        assert_eq!(chips[2].title, "Oldest");
        assert_eq!(chips[2].continuation.as_deref(), Some("TOK_OLDEST"));
    }

    #[test]
    fn channel_popular_continuation_preserves_localized_meta_without_placeholder_channel() {
        let make_lockup = |id: &str, title: &str, row0: Vec<Value>| {
            json!({
                "richItemRenderer": {
                    "content": {
                        "lockupViewModel": {
                            "contentId": id,
                            "contentType": "LOCKUP_CONTENT_TYPE_VIDEO",
                            "metadata": {
                                "lockupMetadataViewModel": {
                                    "title": { "content": title },
                                    "metadata": {
                                        "contentMetadataViewModel": {
                                            "metadataRows": [{
                                                "metadataParts": row0
                                            }]
                                        }
                                    }
                                }
                            },
                            "contentImage": {
                                "thumbnailViewModel": {
                                    "image": { "sources": [{ "url": "https://i.ytimg.com/vi/R2Zq6HuKP1k/hqdefault.jpg", "width": 480 }] }
                                }
                            }
                        }
                    }
                }
            })
        };
        // Continuation/sort responses omit `metadata` and `header`.
        let resp = json!({
            "onResponseReceivedActions": [{
                "reloadContinuationItemsCommand": {
                    "continuationItems": [
                        make_lockup("R2Zq6HuKP1k", "ID Popular", vec![
                            json!({"text": {"content": "138\u{00a0}rb x ditonton"}}),
                            json!({"text": {"content": "1 tahun yang lalu"}}),
                        ]),
                        make_lockup("jiPy3wfycxk", "EN Popular", vec![
                            json!({"text": {"content": "15K views"}}),
                            json!({"text": {"content": "1 year ago"}}),
                        ]),
                        make_lockup("Gjz2hFBc5VU", "Compact Popular", vec![
                            json!({"text": {"content": "5,1\u{00a0}rb"}}),
                            json!({"text": {"content": "3 bln lalu"}}),
                        ]),
                        make_lockup("AbCdEfGhIjK", "Single Row With Owner", vec![
                            json!({"text": {"content": "Creator Name"}}),
                            json!({"text": {"content": "12K views"}}),
                            json!({"text": {"content": "2 months ago"}}),
                        ]),
                        make_lockup("ZyXwVuTsRqP", "Missing Meta", vec![
                            json!({"text": {"content": "Creator Only"}}),
                        ]),
                        make_lockup("NoViewsId01", "Zero Views ID", vec![
                            json!({"text": {"content": "Belum ditonton"}}),
                            json!({"text": {"content": "2 menit yang lalu"}}),
                        ]),
                        make_lockup("NumericOwn1", "Numeric Owner", vec![
                            json!({"text": {"content": "123"}}),
                            json!({"text": {"content": "12K views"}}),
                            json!({"text": {"content": "2 months ago"}}),
                        ]),
                        json!({
                            "richItemRenderer": {
                                "content": {
                                    "lockupViewModel": {
                                        "contentId": "ChicagoTrb1",
                                        "contentType": "LOCKUP_CONTENT_TYPE_VIDEO",
                                        "metadata": {
                                            "lockupMetadataViewModel": {
                                                "title": { "content": "Owner Contains Ago" },
                                                "metadata": {
                                                    "contentMetadataViewModel": {
                                                        "metadataRows": [
                                                            { "metadataParts": [{ "text": { "content": "Chicago Tribune" } }] },
                                                            { "metadataParts": [
                                                                { "text": { "content": "12K views" } },
                                                                { "text": { "content": "2 months ago" } },
                                                            ] },
                                                        ]
                                                    }
                                                }
                                            }
                                        },
                                        "contentImage": {
                                            "thumbnailViewModel": {
                                                "image": { "sources": [{ "url": "https://i.ytimg.com/vi/ChicagoTrb1/hqdefault.jpg", "width": 480 }] }
                                            }
                                        }
                                    }
                                }
                            }
                        }),
                    ]
                }
            }]
        });
        let (info, page) = parse_channel_response(&resp, "UCn6SR7ydN0VY4fpStlt-VjQ");
        assert_eq!(info.name, "Channel");
        assert_eq!(page.items.len(), 8);

        let id_item = &page.items[0];
        assert_eq!(id_item.channel, "");
        assert_eq!(id_item.views_text, "138\u{00a0}rb x ditonton");
        assert_eq!(id_item.published_text, "1 tahun yang lalu");

        let en_item = &page.items[1];
        assert_eq!(en_item.channel, "");
        assert_eq!(en_item.views_text, "15K views");
        assert_eq!(en_item.published_text, "1 year ago");

        let compact = &page.items[2];
        assert_eq!(compact.channel, "");
        assert_eq!(compact.views_text, "5,1\u{00a0}rb");
        assert_eq!(compact.published_text, "3 bln lalu");

        let single_row = &page.items[3];
        assert_eq!(single_row.channel, "Creator Name");
        assert_eq!(single_row.views_text, "12K views");
        assert_eq!(single_row.published_text, "2 months ago");

        let missing = &page.items[4];
        assert_eq!(missing.channel, "Creator Only");
        assert_eq!(missing.views_text, "");
        assert_eq!(missing.published_text, "");

        let zero = &page.items[5];
        assert_eq!(zero.channel, "");
        assert_eq!(zero.views_text, "Belum ditonton");
        assert_eq!(zero.published_text, "2 menit yang lalu");

        let numeric_owner = &page.items[6];
        assert_eq!(numeric_owner.channel, "123");
        assert_eq!(numeric_owner.views_text, "12K views");
        assert_eq!(numeric_owner.published_text, "2 months ago");

        let chicago = &page.items[7];
        assert_eq!(chicago.channel, "Chicago Tribune");
        assert_eq!(chicago.views_text, "12K views");
        assert_eq!(chicago.published_text, "2 months ago");
    }

    #[test]
    fn parses_channel_search_selected_expandable_tab_only() {
        let resp = json!({
            "metadata": {
                "channelMetadataRenderer": { "title": "Ray Restu Fauzi" }
            },
            "contents": {
                "twoColumnBrowseResultsRenderer": {
                    "tabs": [
                        {
                            "tabRenderer": {
                                "title": "Home",
                                "selected": false,
                                "content": {
                                    "sectionListRenderer": {
                                        "contents": [
                                            { "videoRenderer": { "videoId": "STRAY_HOME_1", "title": { "simpleText": "Unrelated Home Trailer" } } }
                                        ]
                                    }
                                }
                            }
                        },
                        {
                            "expandableTabRenderer": {
                                "selected": true,
                                "content": {
                                    "sectionListRenderer": {
                                        "contents": [
                                            {
                                                "itemSectionRenderer": {
                                                    "contents": [
                                                        {
                                                            "videoRenderer": {
                                                                "videoId": "MATCH_VID_1",
                                                                "title": { "runs": [{ "text": "Ada indonesia LAGI" }] },
                                                                "lengthText": { "simpleText": "12:26" }
                                                            }
                                                        },
                                                        {
                                                            "continuationItemRenderer": {
                                                                "continuationEndpoint": {
                                                                    "continuationCommand": { "token": "SEARCH_CONT_1" }
                                                                }
                                                            }
                                                        }
                                                    ]
                                                }
                                            }
                                        ]
                                    }
                                }
                            }
                        }
                    ]
                }
            }
        });
        let page = parse_channel_search_response(&resp, "UC_TEST");
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.items[0].id, "MATCH_VID_1");
        assert_eq!(page.items[0].channel, "Ray Restu Fauzi");
        assert_eq!(page.continuation.as_deref(), Some("SEARCH_CONT_1"));
    }

    #[test]
    fn encodes_search_filter_params_and_parses_channels_and_playlists() {
        assert_eq!(encode_search_params(SearchFilter::default()), None);
        assert_eq!(
            encode_search_params(SearchFilter {
                kind: SearchTypeFilter::Videos,
                ..Default::default()
            })
            .as_deref(),
            Some("EgIQAQ%3D%3D")
        );
        assert_eq!(
            encode_search_params(SearchFilter {
                kind: SearchTypeFilter::Channels,
                ..Default::default()
            })
            .as_deref(),
            Some("EgIQAg%3D%3D")
        );
        assert_eq!(
            encode_search_params(SearchFilter {
                kind: SearchTypeFilter::Playlists,
                ..Default::default()
            })
            .as_deref(),
            Some("EgIQAw%3D%3D")
        );
        assert_eq!(
            encode_search_params(SearchFilter {
                kind: SearchTypeFilter::Live,
                ..Default::default()
            })
            .as_deref(),
            Some("EgJAAQ%3D%3D")
        );
        assert_eq!(
            encode_search_params(SearchFilter {
                sort: SearchSortBy::UploadDate,
                ..Default::default()
            })
            .as_deref(),
            Some("CAI%3D")
        );

        let resp = json!({
            "contents": {
                "twoColumnSearchResultsRenderer": {
                    "primaryContents": {
                        "sectionListRenderer": {
                            "contents": [
                                {
                                    "itemSectionRenderer": {
                                        "contents": [
                                            {
                                                "channelRenderer": {
                                                    "channelId": "UC_YG_1",
                                                    "title": { "simpleText": "Yan Gustian" },
                                                    "subscriberCountText": { "simpleText": "@yangustian3656" },
                                                    "videoCountText": { "simpleText": "11 subscribers" },
                                                    "descriptionSnippet": { "runs": [{ "text": "Gaming & Arknights" }] },
                                                    "thumbnail": { "thumbnails": [{ "url": "//yt3.googleusercontent.com/avatar.jpg" }] }
                                                }
                                            },
                                            {
                                                "playlistRenderer": {
                                                    "playlistId": "PL_TEST_1",
                                                    "title": { "simpleText": "Arknights Playlist" },
                                                    "videoCount": "6",
                                                    "shortBylineText": { "runs": [{ "text": "Yan Gustian", "navigationEndpoint": { "browseEndpoint": { "browseId": "UC_YG_1" } } }] },
                                                    "thumbnails": [{ "thumbnails": [{ "url": "https://i.ytimg.com/vi/abc/mqdefault.jpg" }] }]
                                                }
                                            },
                                            {
                                                "videoRenderer": {
                                                    "videoId": "VID_1",
                                                    "title": { "runs": [{ "text": "Sample Video" }] },
                                                    "lengthText": { "simpleText": "5:21" }
                                                }
                                            }
                                        ]
                                    }
                                }
                            ]
                        }
                    }
                }
            }
        });
        let page = parse_search_results(&resp);
        assert_eq!(page.channels.len(), 1);
        assert_eq!(page.channels[0].id, "UC_YG_1");
        assert_eq!(page.channels[0].title, "Yan Gustian");
        assert_eq!(page.channels[0].handle, "@yangustian3656");
        assert_eq!(page.channels[0].subscribers_text, "11 subscribers");
        assert_eq!(
            page.channels[0].avatar_url.as_deref(),
            Some("https://yt3.googleusercontent.com/avatar.jpg")
        );
        assert_eq!(page.items.len(), 2);
        assert_eq!(page.items[0].playlist_browse_id.as_deref(), Some("VLPL_TEST_1"));
        assert_eq!(page.items[1].id, "VID_1");
    }

    #[test]
    fn parses_engagement_toolbar_reply_params_and_shorts_items() {
        let mut entity_map = std::collections::HashMap::new();
        entity_map.insert(
            "K2".to_owned(),
            json!({
                "properties": { "commentId": "C2", "publishedTime": "2h ago", "content": { "content": "Nice vid!" } },
                "author": { "displayName": "Bob" },
                "toolbar": { "likeCountNotliked": "5", "likeState": "TOOLBAR_LIKE_STATE_INDIFFERENT" }
            }),
        );
        let mut surface_map = std::collections::HashMap::new();
        surface_map.insert(
            "TB2".to_owned(),
            json!({
                "replyCommand": {
                    "innertubeCommand": {
                        "createCommentReplyDialogEndpoint": {
                            "dialog": {
                                "commentReplyDialogRenderer": {
                                    "replyButton": {
                                        "buttonRenderer": {
                                            "serviceEndpoint": {
                                                "createCommentReplyEndpoint": {
                                                    "createReplyParams": "REP_TOK_2"
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }),
        );
        let entry = json!({
            "commentThreadRenderer": {
                "commentViewModel": {
                    "commentViewModel": {
                        "commentKey": "K2",
                        "toolbarSurfaceKey": "TB2"
                    }
                }
            }
        });
        let item = parse_comment_entry(&entry, &entity_map, &surface_map).unwrap();
        assert_eq!(item.reply_params.as_deref(), Some("REP_TOK_2"));

        let shelf = json!({
            "items": [
                {
                    "shortsLockupViewModel": {
                        "entityId": "shorts-shelf-item-abc12345678",
                        "overlayMetadata": {
                            "primaryText": { "content": "Quick Tip" },
                            "secondaryText": { "content": "12K views" }
                        }
                    }
                },
                {
                    "reelItemRenderer": {
                        "videoId": "def12345678",
                        "headline": { "simpleText": "Funny Clip" },
                        "viewCountText": { "simpleText": "9K views" }
                    }
                }
            ]
        });
        let mut videos = Vec::new();
        let mut seen = HashSet::new();
        collect_videos(&shelf, &mut videos, &mut seen);
        assert_eq!(videos.len(), 2);
        assert_eq!((videos[0].id.as_str(), videos[0].duration_text.as_str()), ("abc12345678", "Short"));
        assert_eq!((videos[1].id.as_str(), videos[1].duration_text.as_str()), ("def12345678", "Short"));
    }

    #[test]
    fn parses_badges_new_shorts_ads_and_notification_sections() {
        let root = json!({
            "items": [
                {
                    "adSlotRenderer": {
                        "videoRenderer": {
                            "videoId": "ad000000001",
                            "title": { "simpleText": "Sponsored Ad" }
                        }
                    }
                },
                {
                    "videoRenderer": {
                        "videoId": "mem12345678",
                        "title": { "simpleText": "Members Special Stream" },
                        "badges": [
                            { "metadataBadgeRenderer": { "style": "BADGE_STYLE_TYPE_MEMBERS_ONLY", "label": "Members only" } }
                        ]
                    }
                },
                {
                    "shortsLockupViewModel": {
                        "entityId": "shorts-shelf-item-new12345678",
                        "thumbnailViewModel": {
                            "thumbnailViewModel": {
                                "image": {
                                    "sources": [
                                        { "url": "https://i.ytimg.com/vi/new12345678/small.jpg", "width": 120, "height": 213 },
                                        { "url": "https://i.ytimg.com/vi/new12345678/oar2.jpg", "width": 720, "height": 1280 }
                                    ]
                                }
                            }
                        },
                        "overlayMetadata": {
                            "primaryText": { "content": "Fresh Short" },
                            "secondaryText": { "content": "3 hours ago · 4K views" }
                        }
                    }
                },
                {
                    "lockupViewModel": {
                        "contentId": "shl12345678",
                        "rendererContext": {
                            "commandContext": {
                                "onTap": {
                                    "innertubeCommand": {
                                        "commandMetadata": {
                                            "webCommandMetadata": { "url": "/shorts/shl12345678" }
                                        }
                                    }
                                }
                            }
                        },
                        "metadata": {
                            "lockupMetadataViewModel": {
                                "title": { "content": "Lockup Short" },
                                "metadata": {
                                    "contentMetadataViewModel": {
                                        "metadataRows": [
                                            { "metadataParts": [{ "text": { "content": "My Channel" } }] },
                                            { "metadataParts": [{ "text": { "content": "Khusus anggota" } }, { "text": { "content": "2 jam yang lalu" } }] }
                                        ]
                                    }
                                }
                            }
                        }
                    }
                }
            ]
        });
        let mut items = Vec::new();
        let mut seen = HashSet::new();
        collect_videos(&root, &mut items, &mut seen);
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].id, "mem12345678");
        assert!(items[0].is_members_only);
        assert_eq!(items[1].id, "new12345678");
        assert_eq!(items[1].thumbnail_url, "https://i.ytimg.com/vi/new12345678/oar2.jpg");
        assert!(items[1].is_new);
        assert!(items[1].is_short());
        assert_eq!(items[2].id, "shl12345678");
        assert!(items[2].is_short());
        assert!(items[2].is_members_only);
        assert!(items[2].is_new);

        let notif_payload = json!({
            "actions": [{
                "openPopupAction": {
                    "popup": {
                        "multiPageMenuRenderer": {
                            "sections": [
                                {
                                    "multiPageMenuNotificationSectionRenderer": {
                                        "header": {
                                            "notificationSectionHeaderRenderer": {
                                                "headerText": { "runs": [{ "text": "Penting" }] }
                                            }
                                        },
                                        "items": [{
                                            "notificationRenderer": {
                                                "notificationId": "N1",
                                                "shortMessage": { "simpleText": "RiverV mengupload: Stars" },
                                                "sentTimeText": { "simpleText": "3 jam yang lalu" },
                                                "read": false,
                                                "contextualMenu": {
                                                    "menuRenderer": {
                                                        "items": [{
                                                            "menuServiceItemRenderer": {
                                                                "serviceEndpoint": {
                                                                    "recordNotificationInteractionsEndpoint": {
                                                                        "serializedInteractionsRequest": "HIDE_NOTIF_TOKEN"
                                                                    }
                                                                }
                                                            }
                                                        }]
                                                    }
                                                },
                                                "navigationEndpoint": {
                                                    "commandMetadata": {
                                                        "webCommandMetadata": { "url": "/watch?v=vid12345678" }
                                                    }
                                                }
                                            }
                                        }]
                                    }
                                },
                                {
                                    "multiPageMenuNotificationSectionRenderer": {
                                        "notificationSectionHeaderRenderer": {
                                            "title": { "runs": [{ "text": "Notifikasi lainnya" }] }
                                        },
                                        "items": [{
                                            "notificationViewModel": {
                                                "notificationId": "N2",
                                                "metadata": {
                                                    "contentViewModel": {
                                                        "text": { "runs": [{ "text": "Channel B live sekarang" }] }
                                                    }
                                                },
                                                "sentTime": { "content": "12 menit yang lalu" },
                                                "readState": "NOTIFICATION_READ_STATE_UNREAD",
                                                "onTap": {
                                                    "innertubeCommand": {
                                                        "commandMetadata": {
                                                            "webCommandMetadata": { "url": "/shorts/sht12345678" }
                                                        }
                                                    }
                                                }
                                            }
                                        }]
                                    }
                                }
                            ]
                        }
                    }
                }
            }]
        });
        let (notifs, unseen, seen_params) = parse_notifications_menu(&notif_payload);
        assert_eq!(seen_params, None);
        assert_eq!(unseen, 2);
        assert_eq!(notifs.len(), 2);
        assert_eq!(notifs[0].section.as_deref(), Some("Penting"));
        assert_eq!(notifs[0].video_id.as_deref(), Some("vid12345678"));
        assert!(!notifs[0].read);
        assert_eq!(notifs[1].section.as_deref(), Some("Notifikasi lainnya"));
        assert_eq!(notifs[1].message, "Channel B live sekarang");
        assert_eq!(notifs[1].video_id.as_deref(), Some("sht12345678"));
        assert!(!notifs[1].read);

        let cont_payload = json!({
            "actions": [{
                "openPopupAction": {
                    "popup": {
                        "multiPageMenuRenderer": {
                            "header": {
                                "reloadContinuationData": { "continuation": "RELOAD_PAGE_1_ONLY" }
                            },
                            "sections": [{
                                "multiPageMenuNotificationSectionRenderer": {
                                    "items": [
                                        {
                                            "continuationItemRenderer": {
                                                "continuationEndpoint": {
                                                    "continuationCommand": { "token": "MORE_NOTIFS_PAGE_2" }
                                                }
                                            }
                                        }
                                    ]
                                }
                            }]
                        }
                    }
                }
            }]
        });
        assert_eq!(
            find_notification_continuations(&cont_payload),
            vec!["MORE_NOTIFS_PAGE_2".to_owned()]
        );

        let endpoint_cont = json!({
            "actions": [{
                "openPopupAction": {
                    "popup": {
                        "multiPageMenuRenderer": {
                            "sections": [{
                                "multiPageMenuNotificationSectionRenderer": {
                                    "items": [
                                        {
                                            "notificationRenderer": {
                                                "contextualMenu": {
                                                    "menuRenderer": {
                                                        "items": [{
                                                            "menuServiceItemRenderer": {
                                                                "serviceEndpoint": {
                                                                    "continuationCommand": { "token": "IGNORE_MENU_TOK" }
                                                                }
                                                            }
                                                        }]
                                                    }
                                                }
                                            }
                                        },
                                        {
                                            "continuationItemRenderer": {
                                                "continuationEndpoint": {
                                                    "getNotificationMenuEndpoint": {
                                                        "ctoken": "NEXT_NOTIF_CTOKEN"
                                                    }
                                                }
                                            }
                                        }
                                    ]
                                }
                            }]
                        }
                    }
                }
            }]
        });
        assert_eq!(
            find_notification_continuations(&endpoint_cont),
            vec!["NEXT_NOTIF_CTOKEN".to_owned()]
        );

        assert_eq!(publish_age_minutes("44 menit yang lalu"), Some(44));
        assert_eq!(publish_age_minutes("3 hours ago"), Some(180));
        assert_eq!(publish_age_minutes("Streamed 2 hours ago"), Some(120));
        assert_eq!(publish_age_minutes("2 hari yang lalu"), Some(2880));

        let guide = vec![SidebarChannel {
            name: "Lein Xceed".into(),
            browse_id: "UC_LEIN".into(),
            avatar_url: Some("https://yt3.ggpht.com/lein.jpg".into()),
            is_live: true,
        }];
        let sub_items = vec![
            VideoItem {
                id: "sub_new_001".into(),
                title: "Silver Palace Lore".into(),
                channel: "Lein Xceed".into(),
                channel_id: Some("UC_LEIN".into()),
                channel_avatar_url: None,
                views_text: "818 views".into(),
                published_text: "3 hours ago".into(),
                duration_text: "10:02".into(),
                thumbnail_url: "https://i.ytimg.com/vi/sub_new_001/hqdefault.jpg".into(),
                is_live: false,
                watched_percent: None,
                resume_secs: None,
                playlist_browse_id: None,
                mix_playlist_id: None,
                playlist_set_video_id: None,
                is_new: true,
                is_members_only: false,
                ..Default::default()
            },
            VideoItem {
                id: "sub_old_002".into(),
                title: "Weekly Podcast".into(),
                channel: "Tirta PengPengPeng".into(),
                channel_id: Some("UC_TIRTA".into()),
                channel_avatar_url: None,
                views_text: "12K views".into(),
                published_text: "5 days ago".into(),
                duration_text: "20:00".into(),
                thumbnail_url: "https://i.ytimg.com/vi/sub_old_002/hqdefault.jpg".into(),
                is_live: false,
                watched_percent: None,
                resume_secs: None,
                playlist_browse_id: None,
                mix_playlist_id: None,
                playlist_set_video_id: None,
                is_new: false,
                is_members_only: false,
                ..Default::default()
            },
        ];
        let home_items = vec![
            VideoItem {
                id: "home_live01".into(),
                title: "Live Gacha Stream".into(),
                channel: "Lein Xceed".into(),
                channel_id: Some("UC_LEIN".into()),
                channel_avatar_url: None,
                views_text: "1.2K watching".into(),
                published_text: "".into(),
                duration_text: "LIVE".into(),
                thumbnail_url: "https://i.ytimg.com/vi/home_live01/hqdefault.jpg".into(),
                is_live: true,
                watched_percent: None,
                resume_secs: None,
                playlist_browse_id: None,
                mix_playlist_id: None,
                playlist_set_video_id: None,
                is_new: false,
                is_members_only: false,
                ..Default::default()
            },
            VideoItem {
                id: "home_unsub1".into(),
                title: "Random Viral Video".into(),
                channel: "Not Subscribed".into(),
                channel_id: Some("UC_RANDOM".into()),
                channel_avatar_url: None,
                views_text: "500K views".into(),
                published_text: "1 hour ago".into(),
                duration_text: "5:00".into(),
                thumbnail_url: "https://i.ytimg.com/vi/home_unsub1/hqdefault.jpg".into(),
                is_live: false,
                watched_percent: None,
                resume_secs: None,
                playlist_browse_id: None,
                mix_playlist_id: None,
                playlist_set_video_id: None,
                is_new: true,
                is_members_only: false,
                ..Default::default()
            },
        ];
        let mut av_map = HashMap::new();
        av_map.insert("UC_TIRTA".to_owned(), "https://yt3.ggpht.com/tirta.jpg".to_owned());
        let (fb, fb_unseen) =
            build_subscription_notifications(&sub_items, &guide, &home_items, &av_map, 42);
        assert_eq!(fb_unseen, 2);
        assert_eq!(fb.len(), 3);
        assert_eq!(fb[0].video_id.as_deref(), Some("home_live01"));
        assert!(fb[0].message.contains("is live"));
        assert_eq!(fb[0].channel_avatar_url.as_deref(), Some("https://yt3.ggpht.com/lein.jpg"));
        assert_eq!(fb[1].video_id.as_deref(), Some("sub_new_001"));
        assert_eq!(fb[1].section.as_deref(), Some("Important"));
        assert_eq!(fb[2].video_id.as_deref(), Some("sub_old_002"));
        assert_eq!(fb[2].section.as_deref(), Some("Other notifications"));
        assert!(fb[2].read);
        assert_eq!(fb[2].channel_avatar_url.as_deref(), Some("https://yt3.ggpht.com/tirta.jpg"));

        // Verify live-now timestamps parse as 0 minutes and merged feeds sort
        // active live streams + fresh uploads ahead of older membership bursts.
        assert_eq!(publish_age_minutes("Live now · 1.2K watching"), Some(0));
        assert_eq!(publish_age_minutes("Live now"), Some(0));

        let native_membership_burst: Vec<NotificationMenuItem> = (1..=8)
            .map(|day| NotificationMenuItem {
                kind: NotificationKind::Members,
                message: format!("New members-only video: TnM: Episode {day}"),
                sent_time_text: format!("{day} days ago"),
                section: Some("Important".to_owned()),
                channel_avatar_url: None,
                video_thumbnail_url: None,
                video_id: Some(format!("tnm_vid_{day}")),
                channel_id: Some("UC_TNM".to_owned()),
                read: true,
                is_live: day == 4,
            })
            .collect();
        let merged = merge_and_sort_notifications(native_membership_burst, fb);
        assert_eq!(merged.len(), 11);
        assert!(merged.iter().all(|n| n.section.is_none()));
        assert_eq!(merged[0].video_id.as_deref(), Some("home_live01"));
        assert_eq!(merged[1].video_id.as_deref(), Some("sub_new_001"));
        assert_eq!(merged[2].video_id.as_deref(), Some("tnm_vid_1"));
    }

    #[test]
    fn continuation_finder_ignores_overflow_menus_and_parses_menu_endpoint() {
        let payload = json!({
            "actions": [{
                "openPopupAction": {
                    "popup": {
                        "multiPageMenuRenderer": {
                            "sections": [{
                                "multiPageMenuNotificationSectionRenderer": {
                                    "items": [
                                        {
                                            "notificationRenderer": {
                                                "contextualMenu": {
                                                    "menuRenderer": {
                                                        "items": [{
                                                            "menuServiceItemRenderer": {
                                                                "serviceEndpoint": {
                                                                    "continuationCommand": { "token": "IGNORE_MENU_TOK" }
                                                                }
                                                            }
                                                        }]
                                                    }
                                                }
                                            }
                                        },
                                        {
                                            "continuationItemRenderer": {
                                                "continuationEndpoint": {
                                                    "getNotificationMenuEndpoint": {
                                                        "ctoken": "NEXT_NOTIF_CTOKEN"
                                                    }
                                                }
                                            }
                                        }
                                    ]
                                }
                            }]
                        }
                    }
                }
            }]
        });
        assert_eq!(
            find_notification_continuations(&payload),
            vec!["NEXT_NOTIF_CTOKEN".to_owned()]
        );
    }

    #[test]
    fn parses_history_feed_meta_and_playlist_header_meta() {
        let hist = json!({
            "contents": {
                "twoColumnBrowseResultsRenderer": {
                    "secondaryContents": {
                        "browseFeedActionsRenderer": {
                            "contents": [
                                {
                                    "buttonRenderer": {
                                        "text": { "simpleText": "Clear all watch history" },
                                        "navigationEndpoint": {
                                            "confirmDialogEndpoint": {
                                                "content": {
                                                    "confirmDialogRenderer": {
                                                        "confirmButton": {
                                                            "buttonRenderer": {
                                                                "serviceEndpoint": {
                                                                    "feedbackEndpoint": { "feedbackToken": "TOK_CLEAR_ALL" }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                },
                                {
                                    "toggleButtonRenderer": {
                                        "defaultText": { "simpleText": "Pause watch history" },
                                        "toggledText": { "simpleText": "Turn on watch history" },
                                        "isToggled": true,
                                        "toggledServiceEndpoint": {
                                            "feedbackEndpoint": { "feedbackToken": "TOK_RESUME" }
                                        }
                                    }
                                }
                            ]
                        }
                    }
                }
            }
        });
        let hmeta = parse_history_feed_meta(&hist);
        assert_eq!(hmeta.clear_token.as_deref(), Some("TOK_CLEAR_ALL"));
        assert_eq!(hmeta.pause_token.as_deref(), Some("TOK_RESUME"));
        assert!(hmeta.is_paused);

        let pl = json!({
            "header": {
                "playlistHeaderRenderer": {
                    "title": { "simpleText": "Anime OST" },
                    "descriptionText": { "simpleText": "Favorites" },
                    "privacy": "UNLISTED",
                    "isEditable": true
                }
            }
        });
        let pmeta = parse_playlist_page_meta(&pl, "VLPL_TEST", true);
        assert_eq!(pmeta.title, "Anime OST");
        assert_eq!(pmeta.description, "Favorites");
        assert_eq!(pmeta.privacy, PlaylistPrivacy::Unlisted);
        assert!(pmeta.is_editable);
    }

    #[test]
    fn fallback_videos_tab_params_detects_home_fallback() {
        let tabs = vec![
            ChannelTab {
                title: "Home".into(),
                params: Some("HOME_P".into()),
                selected: true,
            },
            ChannelTab {
                title: "Videos".into(),
                params: Some("ACTUAL_VIDEOS_P".into()),
                selected: false,
            },
        ];
        assert_eq!(
            fallback_videos_tab_params(&tabs, DEFAULT_CHANNEL_VIDEOS_PARAMS).as_deref(),
            Some("ACTUAL_VIDEOS_P")
        );
        let already_videos = vec![
            ChannelTab {
                title: "Home".into(),
                params: Some("HOME_P".into()),
                selected: false,
            },
            ChannelTab {
                title: "Videos".into(),
                params: Some("ACTUAL_VIDEOS_P".into()),
                selected: true,
            },
        ];
        assert_eq!(
            fallback_videos_tab_params(&already_videos, DEFAULT_CHANNEL_VIDEOS_PARAMS),
            None
        );
    }

    #[test]
    fn parses_mix_cards_mix_queue_and_community_posts() {
        let mix_feed = json!({
            "items": [
                {
                    "compactRadioRenderer": {
                        "playlistId": "RDdQw4w9WgXcQ",
                        "title": { "simpleText": "Mix - City Pop" },
                        "longBylineText": { "simpleText": "Tatsuro Yamashita and more" },
                        "navigationEndpoint": {
                            "watchEndpoint": { "videoId": "dQw4w9WgXcQ", "playlistId": "RDdQw4w9WgXcQ" }
                        }
                    }
                },
                {
                    "lockupViewModel": {
                        "contentId": "RDMM_LOCKUP1",
                        "contentType": "LOCKUP_CONTENT_TYPE_PLAYLIST",
                        "rendererContext": {
                            "commandContext": {
                                "onTap": {
                                    "innertubeCommand": {
                                        "watchEndpoint": {
                                            "videoId": "abc12345678",
                                            "playlistId": "RDMM_LOCKUP1"
                                        }
                                    }
                                }
                            }
                        },
                        "metadata": {
                            "lockupMetadataViewModel": {
                                "title": { "content": "My Supermix" },
                                "metadata": {
                                    "contentMetadataViewModel": {
                                        "metadataRows": [
                                            { "metadataParts": [ { "text": { "content": "YouTube" } } ] }
                                        ]
                                    }
                                }
                            }
                        }
                    }
                }
            ]
        });
        let mut parsed = Vec::new();
        let mut seen = HashSet::new();
        collect_videos(&mix_feed, &mut parsed, &mut seen);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].mix_playlist_id.as_deref(), Some("RDdQw4w9WgXcQ"));
        assert_eq!(parsed[0].id, "dQw4w9WgXcQ");
        assert_eq!(parsed[0].duration_text, "Mix");
        assert_eq!(parsed[1].mix_playlist_id.as_deref(), Some("RDMM_LOCKUP1"));
        assert_eq!(parsed[1].id, "abc12345678");

        let next_mix = json!({
            "contents": {
                "twoColumnWatchNextResults": {
                    "playlist": {
                        "playlist": {
                            "title": "Mix - City Pop",
                            "contents": [
                                {
                                    "playlistPanelVideoRenderer": {
                                        "videoId": "dQw4w9WgXcQ",
                                        "title": { "simpleText": "Current Track" }
                                    }
                                },
                                {
                                    "playlistPanelVideoRenderer": {
                                        "videoId": "track2_0001",
                                        "title": { "simpleText": "Next Track" },
                                        "shortBylineText": { "simpleText": "Artist B" },
                                        "lengthText": { "simpleText": "4:12" }
                                    }
                                }
                            ],
                            "continuations": [
                                { "nextContinuationData": { "continuation": "MIX_CONT_2" } }
                            ]
                        }
                    }
                }
            }
        });
        let (mtitle, mtracks, mcont) = parse_mix_queue_response(&next_mix, Some("dQw4w9WgXcQ"));
        assert_eq!(mtitle, "Mix - City Pop");
        assert_eq!(mtracks.len(), 1);
        assert_eq!(mtracks[0].id, "track2_0001");
        assert_eq!(mtracks[0].duration_text, "4:12");
        assert_eq!(mcont.as_deref(), Some("MIX_CONT_2"));

        assert_eq!(
            extract_mix_list_id("https://www.youtube.com/watch?v=abc12345678&list=RDabc12345678"),
            Some(("RDabc12345678".to_owned(), Some("abc12345678".to_owned())))
        );

        let comm = json!({
            "contents": {
                "twoColumnBrowseResultsRenderer": {
                    "tabs": [
                        {
                            "tabRenderer": {
                                "title": "Posts",
                                "selected": true,
                                "content": {
                                    "backstagePostThreadRenderer": {
                                        "post": {
                                            "backstagePostRenderer": {
                                                "postId": "UgxPost1",
                                                "publishedTimeText": { "runs": [{ "text": "2 hours ago" }] },
                                                "contentText": { "runs": [{ "text": "Which topic next?" }] },
                                                "voteCount": { "simpleText": "1.2K" },
                                                "backstageAttachment": {
                                                    "pollRenderer": {
                                                        "totalVotes": { "simpleText": "500 votes" },
                                                        "choices": [
                                                            {
                                                                "text": { "runs": [{ "text": "Rust Async" }] },
                                                                "selected": true,
                                                                "voteRatioIfSelected": 0.72,
                                                                "votePercentageIfSelected": { "simpleText": "72%" }
                                                            },
                                                            {
                                                                "text": { "runs": [{ "text": "OpenGL Shaders" }] },
                                                                "selected": false,
                                                                "voteRatioIfNotSelected": 0.28,
                                                                "votePercentageIfNotSelected": { "simpleText": "28%" }
                                                            }
                                                        ]
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    ]
                }
            }
        });
        let ctabs = parse_channel_tabs(&comm);
        assert_eq!(ctabs.len(), 1);
        assert_eq!(ctabs[0].title, "Posts");
        let posts = collect_community_posts(&comm, "Channel X", None);
        assert_eq!(posts.len(), 1);
        assert_eq!(posts[0].id, "UgxPost1");
        assert_eq!(posts[0].poll_choices.len(), 2);
        assert_eq!(posts[0].poll_choices[0].vote_ratio, Some(0.72));
        assert_eq!(posts[0].poll_total_votes, "500 votes");

        let bare_post_browse = json!({
            "contents": {
                "twoColumnBrowseResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "selected": true,
                            "content": {
                                "sectionListRenderer": {
                                    "contents": [
                                        {
                                            "itemSectionRenderer": {
                                                "contents": [{ "backstagePostThreadRenderer": {} }]
                                            }
                                        },
                                        {
                                            "itemSectionRenderer": {
                                                "contents": [{
                                                    "continuationItemRenderer": {
                                                        "continuationEndpoint": {
                                                            "continuationCommand": {
                                                                "token": "POST_COMMENT_CONT_1"
                                                            }
                                                        }
                                                    }
                                                }]
                                            }
                                        }
                                    ]
                                }
                            }
                        }
                    }]
                }
            }
        });
        assert_eq!(
            find_comment_continuation_in_browse(&bare_post_browse).as_deref(),
            Some("POST_COMMENT_CONT_1")
        );

        let reply_post = json!({
            "backstagePostRenderer": {
                "postId": "UgxPost2",
                "publishedTimeText": {
                    "runs": [{
                        "text": "1 day ago",
                        "navigationEndpoint": {
                            "browseEndpoint": {
                                "browseId": "FEpost_detail",
                                "params": "EggPost2Param"
                            }
                        }
                    }]
                },
                "actionButtons": {
                    "commentActionButtonsRenderer": {
                        "replyButton": {
                            "buttonRenderer": {
                                "text": { "simpleText": "3" },
                                "navigationEndpoint": {
                                    "continuationCommand": { "token": "DIRECT_POST_TOK" }
                                }
                            }
                        }
                    }
                }
            }
        });
        let parsed_posts = collect_community_posts(&reply_post, "Channel Y", None);
        assert_eq!(parsed_posts.len(), 1);
        assert_eq!(parsed_posts[0].comments_token.as_deref(), Some("DIRECT_POST_TOK"));
        assert_eq!(parsed_posts[0].comments_browse_id.as_deref(), Some("FEpost_detail"));
        assert_eq!(parsed_posts[0].comments_browse_params.as_deref(), Some("EggPost2Param"));
    }

    #[test]
    fn parses_community_post_comments_from_actions_and_inline_contents() {
        // Variant 1: browse continuation response uses `onResponseReceivedActions`
        // with `commentViewModel` + `commentEntityPayload`
        let browse_actions = json!({
            "onResponseReceivedActions": [{
                "reloadContinuationItemsCommand": {
                    "continuationItems": [
                        {
                            "commentsHeaderRenderer": {
                                "createRenderer": {
                                    "commentSimpleboxRenderer": {
                                        "submitButton": {
                                            "buttonRenderer": {
                                                "serviceEndpoint": {
                                                    "createCommentEndpoint": {
                                                        "createCommentParams": "POST_CREATE_PARAMS"
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        },
                        {
                            "commentThreadRenderer": {
                                "commentViewModel": {
                                    "commentViewModel": {
                                        "commentKey": "ck_post_1"
                                    }
                                }
                            }
                        },
                        {
                            "continuationItemRenderer": {
                                "continuationEndpoint": {
                                    "continuationCommand": { "token": "NEXT_POST_PAGE_TOK" }
                                }
                            }
                        }
                    ]
                }
            }],
            "frameworkUpdates": {
                "entityBatchUpdate": {
                    "mutations": [{
                        "entityKey": "ck_post_1",
                        "payload": {
                            "commentEntityPayload": {
                                "key": "ck_post_1",
                                "author": {
                                    "displayName": "@Budi",
                                    "avatarThumbnailUrl": "https://yt3.ggpht.com/a/budi=s48"
                                },
                                "properties": {
                                    "commentId": "UgwPostComment1",
                                    "publishedTime": "2 hours ago",
                                    "content": { "content": "Keren banget infonya!" }
                                },
                                "toolbar": {
                                    "likeCountNotliked": "4",
                                    "likeState": "TOOLBAR_LIKE_STATE_INDIFFERENT"
                                }
                            }
                        }
                    }]
                }
            }
        });
        let page1 = parse_comments_page(&browse_actions);
        assert_eq!(page1.comments.len(), 1);
        assert_eq!(page1.comments[0].id, "UgwPostComment1");
        assert_eq!(page1.comments[0].author, "@Budi");
        assert_eq!(page1.comments[0].text, "Keren banget infonya!");
        assert_eq!(page1.create_params.as_deref(), Some("POST_CREATE_PARAMS"));
        assert_eq!(page1.next_token.as_deref(), Some("NEXT_POST_PAGE_TOK"));

        // Variant 2: inline `contents` with post body section (skipped) + comments section
        let inline_browse = json!({
            "contents": {
                "twoColumnBrowseResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "content": {
                                "sectionListRenderer": {
                                    "contents": [
                                        {
                                            "itemSectionRenderer": {
                                                "contents": [{
                                                    "backstagePostThreadRenderer": {
                                                        "post": {
                                                            "backstagePostRenderer": {
                                                                "postId": "UgkxPostBody",
                                                                "contentText": { "runs": [{ "text": "Post body" }] }
                                                            }
                                                        }
                                                    }
                                                }]
                                            }
                                        },
                                        {
                                            "itemSectionRenderer": {
                                                "contents": [{
                                                    "commentThreadRenderer": {
                                                        "comment": {
                                                            "commentRenderer": {
                                                                "commentId": "UgwInline1",
                                                                "authorText": { "simpleText": "Siti" },
                                                                "publishedTimeText": { "runs": [{ "text": "1 day ago" }] },
                                                                "contentText": { "runs": [{ "text": "Ikutan daftar!" }] }
                                                            }
                                                        }
                                                    }
                                                }]
                                            }
                                        }
                                    ]
                                }
                            }
                        }
                    }]
                }
            }
        });
        let page2 = parse_comments_page(&inline_browse);
        assert_eq!(page2.comments.len(), 1);
        assert_eq!(page2.comments[0].id, "UgwInline1");
        assert_eq!(page2.comments[0].author, "Siti");
        assert_eq!(page2.comments[0].text, "Ikutan daftar!");
    }

    #[test]
    fn parses_channel_home_shelves_featured_videos_shorts_channels_and_posts() {
        let home_resp = json!({
            "header": {
                "c4TabbedHeaderRenderer": {
                    "title": "Kok Bisa?"
                }
            },
            "contents": {
                "twoColumnBrowseResultsRenderer": {
                    "tabs": [
                        {
                            "tabRenderer": {
                                "title": "Home",
                                "selected": true,
                                "content": {
                                    "sectionListRenderer": {
                                        "contents": [
                                            {
                                                "itemSectionRenderer": {
                                                    "contents": [{
                                                        "channelVideoPlayerRenderer": {
                                                            "videoId": "FeatVid0001",
                                                            "title": { "runs": [{ "text": "Featured Video" }] },
                                                            "viewCountText": { "simpleText": "2,642 views" },
                                                            "publishedTimeText": { "simpleText": "5 months ago" },
                                                            "description": { "runs": [{ "text": "Intro description" }] }
                                                        }
                                                    }]
                                                }
                                            },
                                            {
                                                "itemSectionRenderer": {
                                                    "contents": [{
                                                        "shelfRenderer": {
                                                            "title": { "runs": [{ "text": "Popular videos" }] },
                                                            "endpoint": { "browseEndpoint": { "browseId": "PLPopular123" } },
                                                            "content": {
                                                                "horizontalListRenderer": {
                                                                    "items": [{
                                                                        "gridVideoRenderer": {
                                                                            "videoId": "PopVid00001",
                                                                            "title": { "simpleText": "Video Populer 1" },
                                                                            "shortViewCountText": { "simpleText": "1M views" },
                                                                            "publishedTimeText": { "simpleText": "1 year ago" },
                                                                            "lengthText": { "simpleText": "10:04" }
                                                                        }
                                                                    }]
                                                                }
                                                            }
                                                        }
                                                    }]
                                                }
                                            },
                                            {
                                                "itemSectionRenderer": {
                                                    "contents": [{
                                                        "reelShelfRenderer": {
                                                            "title": { "runs": [{ "text": "Shorts" }] },
                                                            "items": [{
                                                                "shortsLockupViewModel": {
                                                                    "onTap": {
                                                                        "innertubeCommand": {
                                                                            "reelWatchEndpoint": { "videoId": "Short000001" }
                                                                        }
                                                                    },
                                                                    "overlayMetadata": {
                                                                        "primaryText": { "content": "Short 1" },
                                                                        "secondaryText": { "content": "50K views" }
                                                                    }
                                                                }
                                                            }]
                                                        }
                                                    }]
                                                }
                                            },
                                            {
                                                "itemSectionRenderer": {
                                                    "contents": [{
                                                        "shelfRenderer": {
                                                            "title": { "runs": [{ "text": "Featured Channels" }] },
                                                            "content": {
                                                                "horizontalListRenderer": {
                                                                    "items": [{
                                                                        "gridChannelRenderer": {
                                                                            "channelId": "UCSubCh0001",
                                                                            "title": { "simpleText": "Berani Bertanya" },
                                                                            "subscriberCountText": { "simpleText": "6.8K subscribers" }
                                                                        }
                                                                    }]
                                                                }
                                                            }
                                                        }
                                                    }]
                                                }
                                            },
                                            {
                                                "itemSectionRenderer": {
                                                    "contents": [{
                                                        "shelfRenderer": {
                                                            "title": { "runs": [{ "text": "Posts" }] },
                                                            "content": {
                                                                "horizontalListRenderer": {
                                                                    "items": [{
                                                                        "backstagePostRenderer": {
                                                                            "postId": "UgkxShelfPost1",
                                                                            "contentText": { "runs": [{ "text": "Webinar gratis!" }] },
                                                                            "voteCount": { "simpleText": "166" }
                                                                        }
                                                                    }]
                                                                }
                                                            }
                                                        }
                                                    }]
                                                }
                                            }
                                        ]
                                    }
                                }
                            }
                        }
                    ]
                }
            }
        });
        let (_info, page) = parse_channel_response(&home_resp, "UCMainCh");
        assert_eq!(page.home_sections.len(), 5);
        assert!(matches!(page.home_sections[0].kind, ChannelHomeSectionKind::Featured(_)));
        assert!(matches!(
            page.home_sections[1].kind,
            ChannelHomeSectionKind::Videos { ref play_all_playlist_id, .. }
            if play_all_playlist_id.as_deref() == Some("VLPLPopular123")
        ));
        assert!(matches!(page.home_sections[2].kind, ChannelHomeSectionKind::Shorts { .. }));
        assert!(matches!(
            page.home_sections[3].kind,
            ChannelHomeSectionKind::Channels { ref channels }
            if channels.len() == 1 && channels[0].title == "Berani Bertanya"
        ));
        assert!(matches!(
            page.home_sections[4].kind,
            ChannelHomeSectionKind::Posts { ref posts }
            if posts.len() == 1 && posts[0].id == "UgkxShelfPost1"
        ));
    }

    #[test]
    fn parses_transcript_vtt_and_exports_srt_txt() {
        let vtt = "WEBVTT\nKind: captions\n\n00:00:01.200 --> 00:00:03.500\n<c>Hello</c> world\n\n00:01:05.000 --> 00:01:08.250\nSecond line &amp; more\n";
        let cues = parse_vtt_cues(vtt);
        assert_eq!(cues.len(), 2);
        assert!((cues[0].start_secs - 1.2).abs() < 0.01);
        assert_eq!(cues[0].text, "Hello world");
        assert_eq!(cues[1].text, "Second line & more");

        let txt = format_transcript_txt(&cues);
        assert!(txt.contains("[00:01] Hello world"));
        assert!(txt.contains("[01:05] Second line & more"));

        let srt = format_transcript_srt(&cues);
        assert!(srt.contains("1\n00:00:01,200 --> 00:00:03,500\nHello world\n"));
        assert!(srt.contains("2\n00:01:05,000 --> 00:01:08,250\nSecond line & more\n"));

        let json_resp = json!({
            "actions": [{
                "updateEngagementPanelAction": {
                    "content": {
                        "transcriptRenderer": {
                            "content": {
                                "transcriptSearchPanelRenderer": {
                                    "body": {
                                        "transcriptSegmentListRenderer": {
                                            "initialSegments": [{
                                                "transcriptSegmentRenderer": {
                                                    "startMs": "4500",
                                                    "endMs": "7200",
                                                    "snippet": { "runs": [{ "text": "Transcript cue" }] }
                                                }
                                            }]
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }]
        });
        let jcues = parse_get_transcript_json(&json_resp);
        assert_eq!(jcues.len(), 1);
        assert!((jcues[0].start_secs - 4.5).abs() < 0.01);
        assert_eq!(jcues[0].text, "Transcript cue");

        let turl = translated_vtt_url("https://www.youtube.com/api/timedtext?v=abc&lang=en&fmt=vtt", "id");
        assert!(turl.contains("tlang=id"));
        let turl2 = translated_vtt_url(&turl, "ja");
        assert!(turl2.contains("tlang=ja"));
        assert!(!turl2.contains("tlang=id"));
    }

    #[test]
    fn parses_most_replayed_heatmap_variants() {
        let modern = json!({
            "frameworkUpdates": {
                "entityBatchUpdate": {
                    "mutations": [{
                        "payload": {
                            "macroMarkersListEntity": {
                                "markersList": {
                                    "markerType": "MARKER_TYPE_HEATMAP",
                                    "markers": [
                                        { "startMillis": "0", "durationMillis": "5000", "intensityScoreNormalized": 0.15 },
                                        { "startMillis": "5000", "durationMillis": "5000", "intensityScoreNormalized": 0.92 },
                                        { "startMillis": "10000", "durationMillis": "5000", "intensityScoreNormalized": 0.40 }
                                    ]
                                }
                            }
                        }
                    }]
                }
            }
        });
        let hm = parse_heatmap(&modern);
        assert_eq!(hm.len(), 3);
        assert!((hm[1].0 - 5.0).abs() < 0.01);
        assert!((hm[1].2 - 0.92).abs() < 0.01);

        let classic = json!({
            "playerOverlays": {
                "playerOverlayRenderer": {
                    "decoratedPlayerBarRenderer": {
                        "decoratedPlayerBarRenderer": {
                            "playerBar": {
                                "multiMarkersPlayerBarRenderer": {
                                    "markersMap": [{
                                        "key": "HEATSEEKER",
                                        "value": {
                                            "heatmap": {
                                                "heatmapRenderer": {
                                                    "heatMarkers": [
                                                        { "heatMarkerRenderer": { "timeRangeStartMillis": 0, "markerDurationMillis": 4000, "heatMarkerIntensityScoreNormalized": 0.2 } },
                                                        { "heatMarkerRenderer": { "timeRangeStartMillis": 4000, "markerDurationMillis": 4000, "heatMarkerIntensityScoreNormalized": 1.0 } }
                                                    ]
                                                }
                                            }
                                        }
                                    }]
                                }
                            }
                        }
                    }
                }
            }
        });
        let hm2 = parse_heatmap(&classic);
        assert_eq!(hm2.len(), 2);
        assert!((hm2[1].0 - 4.0).abs() < 0.01);
        assert!((hm2[1].2 - 1.0).abs() < 0.01);
    }

    #[test]
    fn live_chat_viewer_requires_own_membership_badge() {
        let parse = |input: Value| parse_live_chat_response(&json!({
            "continuationContents": {"liveChatContinuation": {
                "actionPanel": {"liveChatMessageInputRenderer": input}
            }}
        }));
        for ids in [json!([]), json!(["UC123/free"])] {
            let page = parse(json!({"pickers": [{"emojiPickerCategoryRenderer": {
                "categoryId": "UC123", "emojiIds": ids, "isLocked": false
            }}]}));
            assert_eq!(page.viewer_is_member, Some(false));
            assert!(page.viewer_badge_url.is_none());
        }
        for tip in ["Moderator", "Not a member", "Members only chat"] {
            let page = parse(json!({"authorBadges": [{"liveChatAuthorBadgeRenderer": {
                "tooltip": tip, "customThumbnail": {"thumbnails": [{"url": "https://example.com/other"}]}
            }}]}));
            assert_eq!(page.viewer_is_member, Some(false));
            assert!(page.viewer_badge_url.is_none());
        }
        for badge in [
            json!({"icon": {"iconType": "MEMBER"}}),
            json!({"tooltip": "Anggota (2 bulan)"}),
            json!({"accessibility": {"accessibilityData": {"label": "Pelanggan (1 tahun)"}}}),
        ] {
            let page = parse(json!({"authorBadges": [{"liveChatAuthorBadgeRenderer": badge}]}));
            assert_eq!(page.viewer_is_member, Some(true));
        }
    }

    #[test]
    fn live_chat_other_author_does_not_set_viewer_membership_on_sparse_poll() {
        let page = parse_live_chat_response(&json!({
            "continuationContents": {"liveChatContinuation": {
                "actions": [{"addChatItemAction": {"item": {"liveChatTextMessageRenderer": {
                    "id": "other", "authorName": {"simpleText": "Other"},
                    "message": {"runs": [{"text": "Hi"}]},
                    "authorBadges": [{"liveChatAuthorBadgeRenderer": {"icon": {"iconType": "MEMBER"}}}]
                }}}}]
            }}
        }));
        assert_eq!(page.viewer_is_member, None);
        assert!(page.viewer_badge_url.is_none());
        assert!(page.messages[0].is_member);
    }

    #[test]
    fn parses_live_chat_catalog_emojis_member_badges_and_view_selector() {
        let v = json!({
            "continuationContents": {
                "liveChatContinuation": {
                    "continuations": [{
                        "invalidationContinuationData": {
                            "continuation": "next_tok_1",
                            "timeoutMs": 1200
                        }
                    }],
                    "header": {
                        "liveChatHeaderRenderer": {
                            "viewSelector": {
                                "sortFilterSubMenuRenderer": {
                                    "subMenuItems": [
                                        {
                                            "title": "Top chat",
                                            "subtitle": "Some messages may not be visible",
                                            "selected": true,
                                            "continuation": { "reloadContinuationData": { "continuation": "top_cont" } }
                                        },
                                        {
                                            "title": "Live chat",
                                            "subtitle": "All messages are visible",
                                            "selected": false,
                                            "continuation": { "reloadContinuationData": { "continuation": "live_cont" } }
                                        }
                                    ]
                                }
                            }
                        }
                    },
                    "actionPanel": {
                        "liveChatMessageInputRenderer": {
                            "authorBadges": [{
                                "liveChatAuthorBadgeRenderer": {
                                    "customThumbnail": { "thumbnails": [{ "url": "https://yt3.ggpht.com/member-badge.png" }] },
                                    "tooltip": "Member (6 months)"
                                }
                            }],
                            "pickers": [{
                                "emojiPickerRenderer": {
                                    "categories": [{
                                        "emojiPickerCategoryRenderer": {
                                            "categoryId": "UC123456",
                                            "title": { "simpleText": "Channel emojis" },
                                            "emojiIds": ["UC123456/emote1"],
                                            "isLocked": false
                                        }
                                    }]
                                }
                            }]
                        }
                    },
                    "emojis": [
                        {
                            "emojiId": "UC123456/emote1",
                            "shortcuts": [":purinWave:"],
                            "isCustomEmoji": true,
                            "image": { "thumbnails": [{ "url": "https://yt3.ggpht.com/e1.png" }] }
                        },
                        {
                            "emojiId": "yt-global-smile",
                            "shortcuts": [":face-blue-smiling:"],
                            "isCustomEmoji": true,
                            "image": { "thumbnails": [{ "url": "https://yt3.ggpht.com/yt1.png" }] }
                        },
                        {
                            "emojiId": "😂",
                            "shortcuts": [":joy:"],
                            "isCustomEmoji": false,
                            "image": { "thumbnails": [{ "url": "https://yt3.ggpht.com/joy.png" }] }
                        }
                    ],
                    "actions": [
                        {
                            "addChatItemAction": {
                                "item": {
                                    "liveChatTextMessageRenderer": {
                                        "id": "m1",
                                        "authorName": { "simpleText": "@PakDadang12" },
                                        "message": { "runs": [{ "text": "halo!" }] },
                                        "authorBadges": [{
                                            "liveChatAuthorBadgeRenderer": {
                                                "customThumbnail": { "thumbnails": [{ "url": "https://yt3.ggpht.com/badge6m.png" }] },
                                                "tooltip": "Member (6 months)"
                                            }
                                        }]
                                    }
                                }
                            }
                        },
                        {
                            "addChatItemAction": {
                                "item": {
                                    "liveChatSponsorshipsGiftPurchaseAnnouncementRenderer": {
                                        "id": "g1",
                                        "header": {
                                            "liveChatSponsorshipsHeaderRenderer": {
                                                "authorName": { "simpleText": "@Gifter" },
                                                "primaryText": { "runs": [{ "text": "Sent 5 Purin Kokoa gift memberships" }] }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    ]
                }
            }
        });

        let page = parse_live_chat_response(&v);
        assert_eq!(page.poll_interval_ms, 1200);
        assert_eq!(page.view_options.len(), 2);
        assert_eq!(page.view_options[0].title, "Top chat");
        assert_eq!(page.view_options[1].continuation, "live_cont");
        assert_eq!(page.viewer_is_member, Some(true));
        assert_eq!(
            page.viewer_badge_url.as_deref(),
            Some("https://yt3.ggpht.com/member-badge.png")
        );
        assert_eq!(page.emotes.len(), 3);
        assert_eq!(page.emotes[0].category, LiveChatEmoteCategory::Channel);
        assert_eq!(page.emotes[1].category, LiveChatEmoteCategory::YouTube);
        assert_eq!(page.emotes[2].category, LiveChatEmoteCategory::Standard);

        assert_eq!(page.messages.len(), 2);
        assert!(page.messages[0].is_member);
        assert_eq!(
            page.messages[0].badge_url.as_deref(),
            Some("https://yt3.ggpht.com/badge6m.png")
        );
        assert_eq!(
            page.messages[0].badge_tooltip.as_deref(),
            Some("Member (6 months)")
        );
        assert!(matches!(
            page.messages[1].kind,
            LiveChatKind::Membership { .. }
        ));

        let segs = build_live_chat_segments("hi :purinWave: :joy:", &page.emotes);
        assert_eq!(segs.len(), 4);
        assert_eq!(segs[1]["emojiId"], "UC123456/emote1");
        assert_eq!(segs[3]["text"], "😂");
    }

    #[test]
    fn separates_yt_global_pack_from_channel_emotes_and_parses_comment_emojis() {
        let v = json!({
            "continuationContents": {
                "liveChatContinuation": {
                    "actionPanel": {
                        "liveChatMessageInputRenderer": {
                            "pickers": [{
                                "emojiPickerRenderer": {
                                    "categories": [
                                        {
                                            "emojiPickerCategoryRenderer": {
                                                "categoryId": "UC999888",
                                                "categoryType": "CATEGORY_TYPE_CUSTOM",
                                                "title": { "simpleText": "Channel Members" },
                                                "emojiIds": ["UC999888/ch1"],
                                                "isLocked": false
                                            }
                                        },
                                        {
                                            "emojiPickerCategoryRenderer": {
                                                "categoryId": "UCkszU2WH9gy1mb0dV-11UJg",
                                                "categoryType": "CATEGORY_TYPE_GLOBAL",
                                                "title": { "simpleText": "YouTube" },
                                                "emojiIds": ["UCkszU2WH9gy1mb0dV-11UJg/YtGlobal1"]
                                            }
                                        }
                                    ]
                                }
                            }]
                        }
                    },
                    "emojis": [
                        {
                            "emojiId": "UC999888/ch1",
                            "shortcuts": [":chWave:"],
                            "searchTerms": ["wave", "hello"],
                            "isCustomEmoji": true,
                            "image": { "thumbnails": [{ "url": "https://yt3.ggpht.com/ch1.png" }] }
                        },
                        {
                            "emojiId": "UCkszU2WH9gy1mb0dV-11UJg/YtGlobal1",
                            "shortcuts": [":face-blue-smiling:"],
                            "searchTerms": ["face-blue-smiling", "happy"],
                            "isCustomEmoji": true,
                            "image": { "thumbnails": [{ "url": "https://yt3.ggpht.com/ytg1.png" }] }
                        }
                    ],
                    "actions": []
                }
            }
        });
        let page = parse_live_chat_response(&v);
        assert_eq!(page.emotes.len(), 2);
        assert_eq!(page.emotes[0].category, LiveChatEmoteCategory::Channel);
        assert_eq!(page.emotes[1].category, LiveChatEmoteCategory::YouTube);
        assert!(page.emotes[1].search_terms.iter().any(|t| t == "happy"));

        let comments_v = json!({
            "onResponseReceivedEndpoints": [{
                "reloadContinuationItemsCommand": {
                    "continuationItems": [{
                        "commentsHeaderRenderer": {
                            "customEmojis": [
                                {
                                    "emojiId": "UCkszU2WH9gy1mb0dV-11UJg/YtComment1",
                                    "shortcuts": [":hand-pink-waving:"],
                                    "isCustomEmoji": true,
                                    "image": { "thumbnails": [{ "url": "https://yt3.ggpht.com/c1.png" }] }
                                },
                                {
                                    "emojiId": "UC999888/ch1",
                                    "shortcuts": [":chWave:"],
                                    "isCustomEmoji": true,
                                    "image": { "thumbnails": [{ "url": "https://yt3.ggpht.com/ch1.png" }] }
                                }
                            ]
                        }
                    }]
                }
            }]
        });
        let cpage = parse_comments_page(&comments_v);
        assert_eq!(cpage.custom_emojis.len(), 2);
        assert_eq!(cpage.custom_emojis[0].category, LiveChatEmoteCategory::YouTube);
        assert_eq!(cpage.custom_emojis[1].category, LiveChatEmoteCategory::Channel);
    }

    #[test]
    fn parses_live_chat_poll_show_update_and_close_actions() {
        let show_v = json!({
            "continuationContents": {
                "liveChatContinuation": {
                    "actions": [{
                        "showLiveChatActionPanelAction": {
                            "panelToShow": {
                                "liveChatActionPanelRenderer": {
                                    "id": "poll_panel_1",
                                    "contents": {
                                        "pollRenderer": {
                                            "liveChatPollId": "POLL_42",
                                            "header": {
                                                "pollHeaderRenderer": {
                                                    "pollQuestion": { "runs": [{ "text": "udah level berapa pohon kalian?" }] },
                                                    "metadataText": { "runs": [{ "text": "@pokopow · 5 jam lalu · 462 suara" }] },
                                                    "thumbnail": { "thumbnails": [{ "url": "https://yt3.ggpht.com/av.png" }] }
                                                }
                                            },
                                            "choices": [
                                                {
                                                    "text": { "runs": [{ "text": "baru mulai" }] },
                                                    "selected": false,
                                                    "voteEndpoint": {
                                                        "commandMetadata": { "webCommandMetadata": { "apiUrl": "/youtubei/v1/live_chat/live_chat_action" } },
                                                        "liveChatActionEndpoint": { "params": "VOTE_P0" }
                                                    }
                                                },
                                                {
                                                    "text": { "runs": [{ "text": "5-12" }] },
                                                    "selected": false,
                                                    "voteEndpoint": {
                                                        "sendLiveChatVoteEndpoint": { "params": "VOTE_P1" }
                                                    }
                                                }
                                            ]
                                        }
                                    }
                                }
                            }
                        }
                    }]
                }
            }
        });
        let page = parse_live_chat_response(&show_v);
        match page.poll_action {
            Some(LiveChatPollAction::Show(p)) => {
                assert_eq!(p.poll_id, "POLL_42");
                assert_eq!(p.panel_id.as_deref(), Some("poll_panel_1"));
                assert_eq!(p.question, "udah level berapa pohon kalian?");
                assert_eq!(p.metadata_text, "@pokopow · 5 jam lalu · 462 suara");
                assert_eq!(p.choices.len(), 2);
                assert_eq!(p.choices[0].vote_endpoint.as_deref(), Some("live_chat/live_chat_action"));
                assert_eq!(
                    p.choices[0]
                        .vote_payload
                        .as_ref()
                        .and_then(|v| v["params"].as_str()),
                    Some("VOTE_P0")
                );
                assert_eq!(p.choices[1].vote_endpoint.as_deref(), Some("live_chat/live_chat_vote"));
                assert_eq!(
                    p.choices[1]
                        .vote_payload
                        .as_ref()
                        .and_then(|v| v["params"].as_str()),
                    Some("VOTE_P1")
                );
            }
            other => panic!("expected Show poll action, got {other:?}"),
        }

        let upd_v = json!({
            "continuationContents": {
                "liveChatContinuation": {
                    "actions": [{
                        "updateLiveChatPollAction": {
                            "pollToUpdate": {
                                "pollRenderer": {
                                    "liveChatPollId": "POLL_42",
                                    "header": {
                                        "pollHeaderRenderer": {
                                            "metadataText": { "simpleText": "@pokopow · 463 suara" }
                                        }
                                    },
                                    "choices": [
                                        {
                                            "text": { "simpleText": "baru mulai" },
                                            "selected": true,
                                            "voteRatio": 0.65,
                                            "votePercentage": { "simpleText": "65%" }
                                        },
                                        {
                                            "text": { "simpleText": "5-12" },
                                            "selected": false,
                                            "voteRatio": 0.35,
                                            "votePercentage": { "simpleText": "35%" }
                                        }
                                    ]
                                }
                            }
                        }
                    }]
                }
            }
        });
        let upd_page = parse_live_chat_response(&upd_v);
        match upd_page.poll_action {
            Some(LiveChatPollAction::Update(p)) => {
                assert!(p.choices[0].selected);
                assert_eq!(p.choices[0].vote_ratio, Some(0.65));
                assert_eq!(p.choices[0].vote_percentage, "65%");
            }
            other => panic!("expected Update poll action, got {other:?}"),
        }

        let close_v = json!({
            "continuationContents": {
                "liveChatContinuation": {
                    "actions": [{
                        "closeLiveChatActionPanelAction": {
                            "targetPanelId": "poll_panel_1"
                        }
                    }]
                }
            }
        });
        let close_page = parse_live_chat_response(&close_v);
        assert!(matches!(
            close_page.poll_action,
            Some(LiveChatPollAction::Close { panel_id: Some(ref id) }) if id == "poll_panel_1"
        ));
    }

    #[test]
    fn parses_upcoming_livestream_and_reminder_params() {
        let vr = json!({
            "videoId": "dQw4w9WgXcQ",
            "title": { "runs": [{ "text": "Upcoming Premiere Stream" }] },
            "ownerText": { "runs": [{ "text": "Creator", "navigationEndpoint": { "browseEndpoint": { "browseId": "UC1234567890" } } }] },
            "shortViewCountText": { "simpleText": "10 waiting" },
            "upcomingEventData": {
                "startTime": "1800000000",
                "upcomingEventText": { "simpleText": "Premieres 9/12/26, 20:00" }
            },
            "thumbnailOverlays": [
                {
                    "thumbnailOverlayTimeStatusRenderer": {
                        "style": "UPCOMING",
                        "text": { "simpleText": "UPCOMING" }
                    }
                },
                {
                    "thumbnailOverlayToggleButtonRenderer": {
                        "isToggled": false,
                        "untoggledServiceEndpoint": {
                            "addUpcomingEventReminderEndpoint": { "params": "ADD_REM_PARAM" }
                        },
                        "toggledServiceEndpoint": {
                            "removeUpcomingEventReminderEndpoint": { "params": "REM_REM_PARAM" }
                        }
                    }
                }
            ]
        });
        let item = parse_video_renderer(&vr).expect("parse upcoming videoRenderer");
        assert!(item.is_upcoming);
        assert!(!item.is_live);
        assert_eq!(item.duration_text, "Upcoming");
        assert_eq!(item.upcoming_text, "Premieres 9/12/26, 20:00");
        assert!(!item.reminder_set);
        assert_eq!(item.reminder_add_params.as_deref(), Some("ADD_REM_PARAM"));
        assert_eq!(item.reminder_remove_params.as_deref(), Some("REM_REM_PARAM"));
    }

    #[test]
    fn replaces_date_placeholder_in_upcoming_video_and_lockup() {
        let vr = json!({
            "videoId": "abc12345678",
            "title": { "runs": [{ "text": "Anime Episode 10" }] },
            "ownerText": { "runs": [{ "text": "Muse Indonesia" }] },
            "upcomingEventData": {
                "startTime": "1800000000",
                "isReminderSet": true,
                "upcomingEventText": {
                    "runs": [
                        { "text": "Premieres " },
                        { "text": "DATE_PLACEHOLDER" }
                    ]
                }
            }
        });
        let item = parse_video_renderer(&vr).expect("parse placeholder videoRenderer");
        let expected_dt = format_upcoming_start_time(1_800_000_000).expect("formatted startTime");
        assert!(item.is_upcoming);
        assert!(item.reminder_set);
        assert!(!item.upcoming_text.contains("DATE_PLACEHOLDER"));
        assert_eq!(item.upcoming_text, format!("Premieres {expected_dt}"));
        assert_eq!(item.published_text, format!("Premieres {expected_dt}"));

        let lm = json!({
            "contentId": "xyz98765432",
            "contentType": "LOCKUP_CONTENT_TYPE_VIDEO",
            "metadata": {
                "lockupMetadataViewModel": {
                    "title": { "content": "Premiere Lockup" },
                    "metadata": {
                        "contentMetadataViewModel": {
                            "metadataRows": [
                                { "metadataParts": [{ "text": { "content": "Muse Indonesia" } }] },
                                { "metadataParts": [{ "text": { "content": "Premieres DATE_PLACEHOLDER" } }] }
                            ]
                        }
                    }
                }
            },
            "contentImage": {
                "thumbnailViewModel": {
                    "overlays": [{
                        "thumbnailOverlayTimeStatusViewModel": {
                            "text": "UPCOMING"
                        }
                    }]
                }
            },
            "rendererContext": {
                "upcomingEventData": {
                    "startTime": 1800000000
                }
            }
        });
        let lockup = parse_lockup_view_model(&lm).expect("parse placeholder lockup");
        assert!(lockup.is_upcoming);
        assert_eq!(lockup.published_text, format!("Premieres {expected_dt}"));

        assert_eq!(resolve_date_placeholder("Premieres DATE_PLACEHOLDER", None), "Premieres");
        let off = local_utc_offset_minutes();
        assert!((-720..=840).contains(&off));
    }

    #[test]
    fn normalizes_datasync_id_and_picks_auth_po_binding_id() {
        assert_eq!(
            normalize_datasync_id("1048392019||").as_deref(),
            Some("1048392019")
        );
        assert_eq!(normalize_datasync_id("||"), None);
        let cfg = WebConfig {
            visitor_data: Some("VD_FALLBACK".into()),
            datasync_id: Some("1048392019".into()),
            delegated_session_id: None,
            ..Default::default()
        };
        assert_eq!(cfg.auth_po_binding_id(), Some("1048392019"));
        let brand = WebConfig {
            delegated_session_id: Some("BRAND_PAGE_ID".into()),
            ..cfg
        };
        assert_eq!(brand.auth_po_binding_id(), Some("BRAND_PAGE_ID"));
    }

    #[test]
    fn parses_subscribed_channels_fechannels_and_sort_menu() {
        let sort_menu = json!({
            "sortFilterSubMenuRenderer": {
                "subMenuItems": [
                    {
                        "title": "Most relevant",
                        "selected": true,
                        "continuation": { "reloadContinuationData": { "continuation": "SORT_REL" } }
                    },
                    {
                        "title": "New activity",
                        "selected": false,
                        "continuation": { "reloadContinuationData": { "continuation": "SORT_NEW" } }
                    },
                    {
                        "title": "A-Z",
                        "selected": false,
                        "continuation": { "reloadContinuationData": { "continuation": "SORT_AZ" } }
                    }
                ]
            }
        });
        let notif_btn = json!({
            "subscriptionNotificationToggleButtonRenderer": {
                "currentStateId": 2,
                "states": [{
                    "stateId": 2,
                    "state": { "buttonRenderer": { "icon": { "iconType": "NOTIFICATIONS_ACTIVE" } } }
                }],
                "command": {
                    "menuPopupRenderer": {
                        "items": [
                            { "menuServiceItemRenderer": { "text": { "runs": [{ "text": "All" }] }, "serviceEndpoint": { "modifyChannelNotificationPreferenceEndpoint": { "params": "P_ALL" } } } },
                            { "menuServiceItemRenderer": { "text": { "runs": [{ "text": "Personalized" }] }, "serviceEndpoint": { "modifyChannelNotificationPreferenceEndpoint": { "params": "P_PERS" } } } },
                            { "menuServiceItemRenderer": { "text": { "runs": [{ "text": "None" }] }, "serviceEndpoint": { "modifyChannelNotificationPreferenceEndpoint": { "params": "P_NONE" } } } }
                        ]
                    }
                }
            }
        });
        let channel_item = json!({
            "channelRenderer": {
                "channelId": "UC1234567890123456789012",
                "title": { "simpleText": "Rustacean TV" },
                "subscriberCountText": { "simpleText": "@rustaceantv" },
                "videoCountText": { "simpleText": "120K subscribers" },
                "descriptionSnippet": { "runs": [{ "text": "Systems programming in Rust" }] },
                "thumbnail": { "thumbnails": [{ "url": "//yt3.ggpht.com/av.jpg" }] },
                "subscribeButton": {
                    "subscribeButtonRenderer": {
                        "subscribed": true,
                        "notificationPreferenceButton": notif_btn
                    }
                }
            }
        });
        let payload = json!({
            "contents": {
                "sectionListRenderer": {
                    "subMenu": { "channelListSubMenuRenderer": { "sortFilter": sort_menu } },
                    "contents": [{ "itemSectionRenderer": { "contents": [channel_item] } }]
                }
            }
        });

        let page = parse_subscribed_channels_page(&payload);
        assert_eq!(page.sort_options.len(), 3);
        assert_eq!(page.sort_options[0].sort, crate::model::SubscriptionsSort::MostRelevant);
        assert_eq!(page.sort_options[2].sort, crate::model::SubscriptionsSort::AZ);
        assert_eq!(page.sort_options[2].continuation.as_deref(), Some("SORT_AZ"));
        assert_eq!(page.channels.len(), 1);
        let ch = &page.channels[0];
        assert_eq!(ch.title, "Rustacean TV");
        assert_eq!(ch.handle, "@rustaceantv");
        assert_eq!(ch.subscribers_text, "120K subscribers");
        assert_eq!(ch.description_snippet, "Systems programming in Rust");
        assert!(ch.is_subscribed);
        assert_eq!(ch.notifications.level, NotificationLevel::All);
        assert_eq!(ch.notifications.all_params.as_deref(), Some("P_ALL"));
        assert_eq!(ch.notifications.none_params.as_deref(), Some("P_NONE"));
    }

    #[test]
    fn parses_rich_playlists_library_and_playlist_hero_meta() {
        let lib = json!({
            "contents": [
                {
                    "lockupViewModel": {
                        "contentType": "LOCKUP_CONTENT_TYPE_PLAYLIST",
                        "contentId": "PL_OWNED_1",
                        "contentImage": {
                            "collectionThumbnailViewModel": {
                                "primaryThumbnail": {
                                    "thumbnailViewModel": {
                                        "image": { "sources": [{ "url": "https://i.ytimg.com/vi/abc/hqdefault.jpg" }] },
                                        "overlays": [{
                                            "thumbnailOverlayBadgeViewModel": {
                                                "thumbnailBadges": [{
                                                    "thumbnailBadgeViewModel": { "text": "18 videos" }
                                                }]
                                            }
                                        }]
                                    }
                                }
                            }
                        },
                        "metadata": {
                            "lockupMetadataViewModel": {
                                "title": { "content": "Rust Talks" },
                                "metadata": {
                                    "contentMetadataViewModel": {
                                        "metadataRows": [
                                            { "metadataParts": [{ "text": { "content": "Unlisted" } }, { "text": { "content": "Playlist" } }] },
                                            { "metadataParts": [{ "text": { "content": "Updated today" } }] }
                                        ]
                                    }
                                }
                            }
                        }
                    }
                },
                {
                    "gridPlaylistRenderer": {
                        "playlistId": "PL_SAVED_2",
                        "title": { "simpleText": "Ambient Mixes" },
                        "videoCountText": { "runs": [{ "text": "42 videos" }] },
                        "publishedTimeText": { "simpleText": "Updated 3 days ago" },
                        "shortBylineText": { "runs": [{ "text": "Other Creator" }] },
                        "privacyBadge": { "simpleText": "Public" }
                    }
                }
            ]
        });
        let mut playlists = Vec::new();
        merge_playlists_from_browse(&lib, &mut playlists);
        assert_eq!(playlists.len(), 2);
        assert_eq!(playlists[0].title, "Rust Talks");
        assert_eq!(playlists[0].video_count_text, "18 videos");
        assert_eq!(playlists[0].privacy, Some(PlaylistPrivacy::Unlisted));
        assert_eq!(playlists[0].updated_text, "Updated today");
        assert!(playlists[0].is_owned);

        assert_eq!(playlists[1].title, "Ambient Mixes");
        assert_eq!(playlists[1].video_count_text, "42 videos");
        assert_eq!(playlists[1].owner_name, "Other Creator");
        assert_eq!(playlists[1].privacy, Some(PlaylistPrivacy::Public));
        assert!(!playlists[1].is_owned);

        let detail = json!({
            "header": {
                "playlistHeaderRenderer": {
                    "title": { "simpleText": "Rust Talks" },
                    "descriptionText": { "simpleText": "Conference talks" },
                    "privacy": "PUBLIC",
                    "isEditable": true,
                    "ownerText": { "runs": [{ "text": "Genesfi", "navigationEndpoint": { "browseEndpoint": { "browseId": "UC9999999999999999999999" } } }] },
                    "stats": [
                        { "runs": [{ "text": "18" }, { "text": " videos" }] },
                        { "simpleText": "1,234 views" },
                        { "simpleText": "Updated today" }
                    ]
                }
            }
        });
        let meta = parse_playlist_page_meta(&detail, "VLPL_OWNED_1", true);
        assert_eq!(meta.owner_name, "Genesfi");
        assert_eq!(
            meta.owner_channel_id.as_deref(),
            Some("UC9999999999999999999999")
        );
        assert_eq!(meta.view_count_text, "1,234 views");
        assert_eq!(meta.updated_text, "Updated today");

        let pvr = json!({
            "videoId": "abcdefghijk",
            "setVideoId": "SET123",
            "title": { "runs": [{ "text": "Async Rust" }] },
            "shortBylineText": { "runs": [{ "text": "Jon" }] },
            "lengthText": { "simpleText": "45:10" },
            "videoInfo": { "runs": [{ "text": "250K views" }, { "text": " • " }, { "text": "1 year ago" }] }
        });
        let item = parse_playlist_video_renderer(&pvr).expect("parse playlist video");
        assert_eq!(item.views_text, "250K views");
        assert_eq!(item.published_text, "1 year ago");
    }

    #[test]
    fn extracts_not_interested_and_dont_recommend_feedback_tokens() {
        let vr = json!({
            "videoId": "dQw4w9WgXcQ",
            "title": { "runs": [{ "text": "Sample Video" }] },
            "ownerText": { "runs": [{ "text": "Sample Channel", "navigationEndpoint": { "browseEndpoint": { "browseId": "UC1234567890" } } }] },
            "menu": {
                "menuRenderer": {
                    "items": [
                        {
                            "menuServiceItemRenderer": {
                                "text": { "runs": [{ "text": "Not interested" }] },
                                "icon": { "iconType": "NOT_INTERESTED" },
                                "serviceEndpoint": { "feedbackEndpoint": { "feedbackToken": "TOK_NOT_INT" } }
                            }
                        },
                        {
                            "menuServiceItemRenderer": {
                                "text": { "runs": [{ "text": "Don't recommend channel" }] },
                                "icon": { "iconType": "REMOVE" },
                                "serviceEndpoint": { "feedbackEndpoint": { "feedbackToken": "TOK_NO_CHAN" } }
                            }
                        }
                    ]
                }
            }
        });
        let parsed = parse_video_renderer(&vr).expect("parse videoRenderer");
        assert_eq!(parsed.not_interested_token.as_deref(), Some("TOK_NOT_INT"));
        assert_eq!(
            parsed.dont_recommend_channel_token.as_deref(),
            Some("TOK_NO_CHAN")
        );

        let lockup = json!({
            "metadata": {
                "lockupMetadataViewModel": {
                    "menuButton": {
                        "items": [
                            {
                                "listItemViewModel": {
                                    "title": { "content": "Not interested" },
                                    "rendererContext": { "commandContext": { "onTap": { "innertubeCommand": { "feedbackEndpoint": { "feedbackToken": "LM_NI" } } } } }
                                }
                            },
                            {
                                "listItemViewModel": {
                                    "title": { "content": "Don't recommend channel" },
                                    "rendererContext": { "commandContext": { "onTap": { "innertubeCommand": { "feedbackEndpoint": { "feedbackToken": "LM_DRC" } } } } }
                                }
                            }
                        ]
                    }
                }
            }
        });
        let (ni, drc) = extract_video_feedback_tokens(&lockup);
        assert_eq!(ni.as_deref(), Some("LM_NI"));
        assert_eq!(drc.as_deref(), Some("LM_DRC"));
    }

    #[test]
    fn parses_shorts_sequence_prefetch_metadata_and_continuation() {
        let v = json!({
            "entries": [{
                "command": {
                    "reelWatchEndpoint": {
                        "videoId": "mfWhJHwTVwk",
                        "thumbnail": { "thumbnails": [{ "url": "https://i.ytimg.com/vi/mfWhJHwTVwk/frame0.jpg" }] },
                        "overlay": { "reelPlayerOverlayRenderer": { "style": "REEL_PLAYER_OVERLAY_STYLE_SHORTS" } },
                        "unserializedPrefetchData": {
                            "playerResponse": {
                                "videoDetails": {
                                    "title": "Sample Prefetched Short",
                                    "author": "KoToons",
                                    "channelId": "UC4jU_Qtxlu3A0CCdJKwu7kg"
                                }
                            }
                        }
                    }
                }
            }],
            "continuationEndpoint": {
                "continuationCommand": { "token": "NEXT_REEL_TOKEN" }
            }
        });
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        let next = parse_shorts_sequence_response(&v, &mut seen, &mut out);
        assert_eq!(next.as_deref(), Some("NEXT_REEL_TOKEN"));
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].id, "mfWhJHwTVwk");
        assert_eq!(out[0].title, "Sample Prefetched Short");
        assert_eq!(out[0].channel, "KoToons");
        assert_eq!(
            out[0].channel_id.as_deref(),
            Some("UC4jU_Qtxlu3A0CCdJKwu7kg")
        );
        assert_eq!(
            tag_search_continuation(Some("ABC123".to_owned())).as_deref(),
            Some("__search__:ABC123")
        );
    }

    #[test]
    fn prefers_original_over_url_dubbed_audio_and_picks_higher_hls_audio_group() {
        let adaptive = vec![
            json!({
                "itag": 140,
                "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"",
                "bitrate": 128000,
                "url": "https://rr1.googlevideo.com/videoplayback?itag=140&xtags=acont%3Ddubbed-auto%3Alang%3Den-US",
                "audioTrack": {
                    "id": "en-US.10",
                    "displayName": "English (US)",
                    "audioIsDefault": true
                }
            }),
            json!({
                "itag": 140,
                "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"",
                "bitrate": 128000,
                "url": "https://rr1.googlevideo.com/videoplayback?itag=140&drc=1&xtags=acont%3Doriginal%3Alang%3Did",
                "audioTrack": {
                    "id": "id.4",
                    "displayName": "Indonesian",
                    "audioIsDefault": false
                }
            }),
            json!({
                "itag": 140,
                "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"",
                "bitrate": 128000,
                "url": "https://rr1.googlevideo.com/videoplayback?itag=140&xtags=acont%3Doriginal%3Alang%3Did",
                "audioTrack": {
                    "id": "id.4",
                    "displayName": "Indonesian",
                    "audioIsDefault": false
                }
            }),
        ];
        let tracks = parse_audio_tracks(&adaptive);
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].id, "id.4");
        assert!(!tracks[0].url.contains("drc=1"), "should prefer non-DRC track");
        assert_eq!(tracks[1].id, "en-US.10");

        let manifest = "\
#EXTM3U
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"233\",NAME=\"English (US)\",DEFAULT=YES,YT-EXT-AUDIO-CONTENT-ID=\"en-US.10\",URI=\"https://cdn.example/a233_en.m3u8?xtags=acont=dubbed-auto:lang=en-US\"
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"233\",NAME=\"Indonesian\",DEFAULT=NO,YT-EXT-AUDIO-CONTENT-ID=\"id.4\",URI=\"https://cdn.example/a233_id.m3u8?xtags=acont=original:lang=id\"
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"234\",NAME=\"Indonesian\",DEFAULT=NO,YT-EXT-AUDIO-CONTENT-ID=\"id.4\",URI=\"https://cdn.example/a234_id.m3u8?xtags=acont=original:lang=id\"
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"234\",NAME=\"English (US)\",DEFAULT=YES,YT-EXT-AUDIO-CONTENT-ID=\"en-US.10\",URI=\"https://cdn.example/a234_en.m3u8?xtags=acont=dubbed-auto:lang=en-US\"
#EXT-X-STREAM-INF:BANDWIDTH=2400000,RESOLUTION=720x1280,FRAME-RATE=30.000,CODECS=\"avc1.4d401f\",AUDIO=\"234\"
https://cdn.example/v720.m3u8
";
        let (_fmts, hls_audio) = parse_hls_master_variants(manifest, "https://cdn.example/master.m3u8");
        assert_eq!(hls_audio.len(), 2);
        assert_eq!(hls_audio[0].label, "Indonesian");
        assert_eq!(hls_audio[0].id, "234", "should keep 128k group 234 over 48k group 233");
        assert_eq!(hls_audio[1].label, "English (US)");
        assert_eq!(hls_audio[1].id, "234");
    }

    #[test]
    fn parses_channel_podcasts_lockup_items() {
        let v = serde_json::json!({
            "contents": [
                {
                    "lockupViewModel": {
                        "contentType": "LOCKUP_CONTENT_TYPE_PODCAST",
                        "contentId": "PL_PODCAST_1",
                        "contentImage": {
                            "collectionThumbnailViewModel": {
                                "primaryThumbnail": {
                                    "thumbnailViewModel": {
                                        "image": { "sources": [{ "url": "https://i.ytimg.com/vi/pod1/hqdefault.jpg" }] }
                                    }
                                }
                            }
                        },
                        "metadata": {
                            "lockupMetadataViewModel": {
                                "title": { "content": "TnM Weekly Podcast" },
                                "metadata": {
                                    "contentMetadataViewModel": {
                                        "metadataRows": [
                                            { "metadataParts": [{ "text": { "content": "24 episodes" } }] }
                                        ]
                                    }
                                }
                            }
                        }
                    }
                }
            ]
        });
        let mut items = Vec::new();
        let mut seen = HashSet::new();
        super::channel::collect_videos_with_channel_items(&v, &mut items, &mut seen, "TnM", "UCtest");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "TnM Weekly Podcast");
        assert_eq!(items[0].duration_text, "Podcast");
        assert_eq!(items[0].views_text, "24 episodes");
        assert_eq!(items[0].playlist_browse_id.as_deref(), Some("VLPL_PODCAST_1"));
    }

    #[test]
    fn parses_lockup_playlist_and_grid_playlist_via_shared_parsers() {
        let v = serde_json::json!({
            "contents": [
                {
                    "lockupViewModel": {
                        "contentType": "LOCKUP_CONTENT_TYPE_PLAYLIST",
                        "contentId": "PL_LOCKUP_2",
                        "contentImage": {
                            "collectionThumbnailViewModel": {
                                "primaryThumbnail": {
                                    "thumbnailViewModel": {
                                        "image": { "sources": [{ "url": "https://i.ytimg.com/vi/pl2/hqdefault.jpg" }] }
                                    }
                                }
                            }
                        },
                        "metadata": {
                            "lockupMetadataViewModel": {
                                "title": { "content": "Sleep Jazz Mix" },
                                "metadata": {
                                    "contentMetadataViewModel": {
                                        "metadataRows": [
                                            { "metadataParts": [{ "text": { "content": "35 videos" } }] }
                                        ]
                                    }
                                }
                            }
                        }
                    }
                },
                {
                    "gridPlaylistRenderer": {
                        "playlistId": "PL_GRID_99",
                        "title": { "simpleText": "Coding Study Playlist" },
                        "videoCountShortText": { "simpleText": "18" },
                        "thumbnail": { "thumbnails": [{ "url": "https://i.ytimg.com/vi/g99/hqdefault.jpg" }] }
                    }
                }
            ]
        });
        let mut items = Vec::new();
        let mut seen = HashSet::new();
        collect_videos(&v, &mut items, &mut seen);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "Sleep Jazz Mix");
        assert_eq!(items[0].playlist_browse_id.as_deref(), Some("VLPL_LOCKUP_2"));
        assert_eq!(items[0].duration_text, "Playlist");
        assert_eq!(items[1].title, "Coding Study Playlist");
        assert_eq!(items[1].playlist_browse_id.as_deref(), Some("VLPL_GRID_99"));
        assert_eq!(items[1].views_text, "18");
    }

    #[test]
    fn filters_sponsored_and_ad_entries_from_shorts_sequence_and_feeds() {
        let seq = json!({
            "entries": [
                {
                    "command": {
                        "reelWatchEndpoint": {
                            "videoId": "adShort0001",
                            "adClientParams": { "isAd": true },
                            "overlay": {
                                "reelPlayerOverlayRenderer": {
                                    "style": "REEL_PLAYER_OVERLAY_STYLE_SHORTS",
                                    "reelPlayerHeaderSupportedRenderers": {
                                        "reelPlayerHeaderRenderer": {
                                            "reelTitleText": { "simpleText": "20260522_JokerMario.mp4" },
                                            "channelTitleText": { "simpleText": "MeshyAI" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                },
                {
                    "adSlotRenderer": {
                        "command": {
                            "reelWatchEndpoint": {
                                "videoId": "adShort0002"
                            }
                        }
                    }
                },
                {
                    "command": {
                        "reelWatchEndpoint": {
                            "videoId": "adShort0003",
                            "overlay": {
                                "reelPlayerOverlayRenderer": {
                                    "style": "REEL_PLAYER_OVERLAY_STYLE_SHORTS_AD"
                                }
                            }
                        }
                    }
                },
                {
                    "command": {
                        "reelWatchEndpoint": {
                            "videoId": "adShort0004",
                            "overlay": {
                                "reelPlayerOverlayRenderer": {
                                    "style": "REEL_PLAYER_OVERLAY_STYLE_SHORTS"
                                }
                            },
                            "unserializedPrefetchData": {
                                "reelItemWatchResponse": {
                                    "overlay": {
                                        "reelPlayerOverlayRenderer": {
                                            "adBadgeRenderer": { "label": "Sponsored" },
                                            "adInfoRenderer": {}
                                        }
                                    }
                                }
                            }
                        }
                    }
                },
                {
                    "command": {
                        "reelWatchEndpoint": {
                            "videoId": "organic0001",
                            "overlay": {
                                "reelPlayerOverlayRenderer": {
                                    "style": "REEL_PLAYER_OVERLAY_STYLE_SHORTS"
                                }
                            },
                            "unserializedPrefetchData": {
                                "playerResponse": {
                                    "videoDetails": {
                                        "title": "Real Organic Short",
                                        "author": "Organic Creator",
                                        "channelId": "UC1234567890123456789012"
                                    },
                                    "adSlots": [{ "adSlotRenderer": {} }],
                                    "adBreakHeartbeatParams": "Q0FBJTNE"
                                },
                                "reelItemWatchResponse": {
                                    "overlay": {
                                        "reelPlayerOverlayRenderer": {
                                            "playerOverlay": {
                                                "reelPlayerOverlayViewModel": {
                                                    "metapanel": {
                                                        "reelMetapanelViewModel": {
                                                            "metadataItems": [{
                                                                "reelChannelBarViewModel": {
                                                                    "sponsorStateEntityStoreKey": "EhhVQ123"
                                                                }
                                                            }]
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            ],
            "continuationEndpoint": {
                "continuationCommand": { "token": "NEXT_TOKEN_AFTER_ADS" }
            }
        });
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        let cont = parse_shorts_sequence_response(&seq, &mut seen, &mut out);
        assert_eq!(cont.as_deref(), Some("NEXT_TOKEN_AFTER_ADS"));
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].id, "organic0001");
        assert_eq!(out[0].title, "Real Organic Short");

        let feed = json!({
            "items": [
                {
                    "inFeedAdLayoutRenderer": {
                        "shortsLockupViewModel": {
                            "entityId": "shorts-shelf-item-adFeed00001",
                            "overlayMetadata": {
                                "primaryText": { "content": "Wrapped Ad Short" }
                            }
                        }
                    }
                },
                {
                    "shortsLockupViewModel": {
                        "entityId": "shorts-shelf-item-adFeed00002",
                        "overlayMetadata": {
                            "primaryText": { "content": "Endpoint Ad Short" }
                        },
                        "onTap": {
                            "innertubeCommand": {
                                "reelWatchEndpoint": {
                                    "videoId": "adFeed00002",
                                    "adClientParams": { "isAd": true }
                                }
                            }
                        }
                    }
                },
                {
                    "reelItemRenderer": {
                        "videoId": "adFeed00003",
                        "headline": { "simpleText": "Badged Ad Short" },
                        "adBadgeRenderer": { "label": "Sponsored" }
                    }
                },
                {
                    "shortsLockupViewModel": {
                        "entityId": "shorts-shelf-item-realFeed001",
                        "overlayMetadata": {
                            "primaryText": { "content": "Genuine Short" },
                            "secondaryText": { "content": "12K views" }
                        }
                    }
                }
            ]
        });
        let mut feed_items = Vec::new();
        let mut feed_seen = HashSet::new();
        collect_videos(&feed, &mut feed_items, &mut feed_seen);
        assert_eq!(feed_items.len(), 1);
        assert_eq!(feed_items[0].id, "realFeed001");
        assert_eq!(feed_items[0].title, "Genuine Short");
    }

    #[test]
    fn channel_releases_keep_playlist_targets_and_skip_duplicates() {
        let data = json!([
            {"playlistRenderer": {
                "playlistId": "OLAK1", "title": {"simpleText": "Album"},
                "thumbnails": [{"thumbnails": [{"url": "https://example.org/track.jpg"}]}],
                "thumbnailRenderer": {"playlistCustomThumbnailRenderer": {
                    "thumbnail": {"thumbnails": [{"url": "https://example.org/album.jpg"}]}
                }},
                "videos": [{"videoRenderer": {"videoId": "preview1234", "title": {"simpleText": "Preview"}}}]
            }},
            {"musicTwoRowItemRenderer": {
                "title": {"runs": [{"text": "Album"}]},
                "navigationEndpoint": {"browseEndpoint": {"browseId": "VLOLAK1"}}
            }},
            {"musicTwoRowItemRenderer": {
                "title": {"runs": [{"text": "Single"}]},
                "subtitle": {"simpleText": "Single • 2026"},
                "thumbnailRenderer": {"musicThumbnailRenderer": {"thumbnail": {
                    "thumbnails": [{"url": "https://example.org/cover.jpg"}]
                }}},
                "navigationEndpoint": {"browseEndpoint": {"browseId": "MPREabc"}},
                "thumbnailOverlay": {"musicItemThumbnailOverlayRenderer": {"content": {
                    "musicPlayButtonRenderer": {"playNavigationEndpoint": {
                        "watchPlaylistEndpoint": {"playlistId": "OLAK2"}
                    }}
                }}}
            }},
            {"musicTwoRowItemRenderer": {
                "title": {"simpleText": "Artist"},
                "navigationEndpoint": {"browseEndpoint": {"browseId": "UCartist"}}
            }}
        ]);
        let mut items = Vec::new();
        collect_videos_with_channel_items(&data, &mut items, &mut HashSet::new(), "Artist", "UCartist");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].playlist_browse_id.as_deref(), Some("VLOLAK1"));
        assert_eq!(items[0].thumbnail_url, "https://example.org/album.jpg");
        assert_eq!(items[0].channel, "Artist");
        assert_eq!(items[1].playlist_browse_id.as_deref(), Some("VLOLAK2"));
        assert_eq!(items[1].channel_id.as_deref(), Some("UCartist"));
        assert_eq!(items[1].title, "Single");
        assert_eq!(items[1].thumbnail_url, "https://example.org/cover.jpg");
    }

    #[test]
    fn comment_paging_keeps_button_token_separate_from_thread_replies() {
        let mut items: Vec<_> = (0..20).map(|index| json!({
            "commentThreadRenderer": {
                "comment": {"commentRenderer": {
                    "commentId": format!("comment-{index}"),
                    "contentText": {"simpleText": "Hello"}
                }},
                "replies": {"commentRepliesRenderer": {"contents": [
                    {"continuationItemRenderer": {"continuationEndpoint": {
                        "continuationCommand": {"token": "REPLIES"}
                    }}}
                ]}}
            }
        })).collect();
        items.push(json!({"continuationItemRenderer": {
            "button": {"buttonRenderer": {"command": {
                "continuationCommand": {"token": "PAGE_TWO"}
            }}}
        }}));
        let page = parse_comments_page(&json!({"onResponseReceivedEndpoints": [{
            "reloadContinuationItemsCommand": {"continuationItems": items}
        }]}));
        assert_eq!(page.comments.len(), 20);
        assert_eq!(page.comments[0].replies_token.as_deref(), Some("REPLIES"));
        assert_eq!(page.next_token.as_deref(), Some("PAGE_TWO"));

        items.pop();
        let end = parse_comments_page(&json!({"onResponseReceivedActions": [{
            "appendContinuationItemsAction": {"continuationItems": items}
        }]}));
        assert_eq!(end.next_token, None);
    }

    #[test]
    fn comment_paging_reads_section_continuations_and_ignores_empty_tokens() {
        let page = parse_comments_page(&json!({"continuationContents": {
            "itemSectionContinuation": {
                "contents": [{"commentRenderer": {
                    "commentId": "comment-21", "contentText": {"simpleText": "Next"}
                }}],
                "continuations": [{"nextContinuationData": {"continuation": "PAGE_THREE"}}]
            }
        }}));
        assert_eq!(page.comments.len(), 1);
        assert_eq!(page.next_token.as_deref(), Some("PAGE_THREE"));

        let end = parse_comments_page(&json!({"onResponseReceivedCommands": [{
            "appendContinuationItemsAction": {"continuationItems": [
                {"commentRenderer": {"commentId": "last", "contentText": {"simpleText": "End"}}},
                {"continuationItemRenderer": {"continuationEndpoint": {
                    "continuationCommand": {"token": ""}
                }}}
            ]}
        }]}));
        assert_eq!(end.comments.len(), 1);
        assert_eq!(end.next_token, None);
    }

#[test]
fn home_filters_follow_actions_and_keep_pagination_separate() {
    let response = json!({"feedFilterChipBarRenderer": {"contents": [
        {"chipCloudChipRenderer": {"text":{"simpleText":"Dialog"},
            "navigationEndpoint":{"openPopupAction":{"popup":{"continuationCommand":{"token":"dialog"}}}}}},
        {"chipCloudChipRenderer":{"text":{"simpleText":"Semua"},"isSelected":true}},
        {"chipCloudChipRenderer":{"text":{"simpleText":"Music"},
            "navigationEndpoint":{"browseEndpoint":{"browseId":"FEwhat_to_watch","params":"music"}}}},
        {"chipCloudChipRenderer":{"text":{"simpleText":"Other"},
            "navigationEndpoint":{"browseEndpoint":{"browseId":"FEother","params":"other"}}}}
    ]}});
    let chips = collect_home_chips(&response);
    assert_eq!(chips.len(), 2);
    assert!(chips[0].selected);
    assert_eq!(chips[0].title, "Semua");
    assert_eq!(chips[1].params.as_deref(), Some("music"));
    assert_eq!(find_continuation_item_token(&response), None);
}

#[test]
fn home_accepts_first_chip_continuation_and_nonfirst_default() {
    let response = json!({"chipBarViewModel":{"chips":[
        {"chipViewModel":{"text":"Gaming","tapCommand":{"innertubeCommand":{
            "commandExecutorCommand":{"commands":[{"continuationCommand":{"token":"filter"}}]}}}}},
        {"chipViewModel":{"text":"All","selected":true,"tapCommand":{"innertubeCommand":{
            "browseEndpoint":{"browseId":"FEwhat_to_watch"}}}}}
    ]}, "items":[{"continuationItemRenderer":{"continuationEndpoint":{"continuationCommand":{"token":"next"}}}}]});
    let chips = collect_home_chips(&response);
    assert_eq!(chips.len(), 2);
    assert_eq!(chips[0].continuation.as_deref(), Some("filter"));
    assert!(chips[1].selected);
    assert_eq!(find_continuation_item_token(&response).as_deref(), Some("next"));
}

#[test]
fn home_omits_custom_feed_even_with_a_token_but_other_chip_bars_are_unchanged() {
    let response = json!({"chipBarViewModel":{"chips":[
        {"chipViewModel":{"text":"Custom feed","tapCommand":{"innertubeCommand":{
            "continuationCommand":{"token":"custom"}}}}},
        {"chipViewModel":{"text":"Semua","selected":true}},
        {"chipViewModel":{"text":"Hidden","isHidden":true,"tapCommand":{"innertubeCommand":{
            "continuationCommand":{"token":"hidden"}}}}},
        {"chipViewModel":{"text":"Game","tapCommand":{"innertubeCommand":{
            "continuationCommand":{"token":"game"}}}}}
    ]}});
    let chips = collect_home_chips(&response);
    assert_eq!(chips.len(), 2);
    assert_eq!(chips[0].title, "Semua");
    assert!(chips[0].selected);
    assert_eq!(chips[1].continuation.as_deref(), Some("game"));
    assert_eq!(collect_chips(&response)[0].title, "Custom feed");
}

#[test]
fn collaborative_byline_preserves_ids_without_splitting_names() {
    let row = json!({"content": "🍜 A and B",
        "commandRuns": [
            {"startIndex": 0, "length": 4, "onTap":{"innertubeCommand":{"browseEndpoint":{"browseId":"UCfirst"}}}},
            {"startIndex": 9, "length": 1, "onTap":{"innertubeCommand":{"browseEndpoint":{"browseId":"UCsecond"}}}}
        ]});
    let card = parse_lockup_view_model(&json!({
        "contentId":"abcdefghijk","contentType":"LOCKUP_CONTENT_TYPE_VIDEO",
        "metadata":{"lockupMetadataViewModel":{"title":{"content":"Video"},
            "metadata":{"contentMetadataViewModel":{"metadataRows":[{"metadataParts":[{"text":row}]}]}}}}
    })).unwrap();
    assert_eq!(card.id, "abcdefghijk");
    assert_eq!(card.creators.len(), 2);
    assert_eq!(card.creators[0].name, "🍜 A");
    assert_eq!(card.creators[1].name, "B");
    assert_eq!(card.creators[1].id, "UCsecond");
    assert!(video_creators(&json!({"content":"A and B"})).is_empty());
    let owner = json!({"text":"A and B","navigationEndpoint":{"browseEndpoint":{"browseId":"UCfirst"}}});
    assert!(video_creators(&json!({"runs":[owner,owner]})).is_empty());
}

#[test]
fn collaborative_watch_keeps_the_uploader_and_ignores_other_panels() {
    let row = |name: &str, id: &str| json!({"listItemViewModel": {
        "title":{"content":name}, "rendererContext":{"commandContext":{"onTap":{
            "innertubeCommand":{"browseEndpoint":{"browseId":id}}
        }}}
    }});
    let panel = |tag: &str, rows: Value| json!({"engagementPanelSectionListRenderer":{
        "identifier":{"tag":tag}, "content":{"listViewModel":{"listItems":rows}}
    }});
    let next = json!({"engagementPanels":[
        panel("comments",json!([row("C","UCother"),row("D","UCfour")])),
        panel("channel-actions-panel-test",json!([row("A","UCowner"),row("B","UCsecond")]))
    ]});
    let data = build_watch_data("abcdefghijk",json!({"videoDetails":{
        "author":"A","channelId":"UCowner"
    }}),Some(next));
    assert_eq!(data.channel_id.as_deref(), Some("UCowner"));
    assert_eq!(data.creators.len(),2);
    assert_eq!(data.creators[1].id,"UCsecond");
}

#[test]
fn inline_collaborator_dialog_uses_title_links_and_stack_avatars() {
    let row = |name: &str, id: &str| json!({"listItemViewModel":{
        "title":{"content":name,"commandRuns":[{"onTap":{"innertubeCommand":{
            "browseEndpoint":{"browseId":id}
        }}}]},
        "rendererContext":{"browseEndpoint":{"browseId":"UCunrelated"}}
    }});
    let mut first = row("Owner","UCfirst");
    first["listItemViewModel"]["leadingAccessory"] = json!({"avatarViewModel":{
        "image":{"sources":[{"url":"https://example.org/owner"}]}
    }});
    let dialog = json!({"showDialogCommand":{"panelLoadingStrategy":{"inlineContent":{
        "dialogViewModel":{"customContent":{"listViewModel":{
            "listItems":[first,row("Guest","UCsecond")]
        }}}
    }}}});
    let stack = json!({"avatarStackViewModel":{
        "avatars":[{},{"avatarViewModel":{"image":{"sources":[{"url":"https://example.org/guest"}]}}}],
        "rendererContext":{"commandContext":{"onTap":{"innertubeCommand":dialog}}}
    }});
    let creators = video_creators(&stack);
    assert_eq!(creators.len(), 2);
    assert_eq!(creators[0].id, "UCfirst");
    assert_eq!(creators[0].avatar.as_deref(), Some("https://example.org/owner"));
    assert_eq!(creators[1].avatar.as_deref(), Some("https://example.org/guest"));
    let owner = json!({"videoOwnerRenderer":{
        "attributedTitle":{"commandRuns":[{"onTap":{"innertubeCommand":dialog}}]},
        "avatarStack":stack
    }});
    assert_eq!(video_creators(&owner)[1].id, "UCsecond");
}

#[test]
fn collaborative_lockup_keeps_decorated_avatar_uploader_when_not_first() {
    let row = json!({
        "content": "Guest and Owner",
        "commandRuns": [
            {"startIndex": 0, "length": 5, "onTap": {"innertubeCommand": {"browseEndpoint": {"browseId": "UCguest"}}}},
            {"startIndex": 10, "length": 5, "onTap": {"innertubeCommand": {"browseEndpoint": {"browseId": "UCowner"}}}}
        ]
    });
    let card = parse_lockup_view_model(&json!({
        "contentId": "abcdefghijk",
        "contentType": "LOCKUP_CONTENT_TYPE_VIDEO",
        "metadata": {
            "lockupMetadataViewModel": {
                "title": {"content": "Collab"},
                "image": {
                    "decoratedAvatarViewModel": {
                        "avatar": {
                            "avatarViewModel": {
                                "image": {"sources": [{"url": "https://example.org/owner.png"}]}
                            }
                        },
                        "rendererContext": {
                            "commandContext": {
                                "onTap": {"innertubeCommand": {"browseEndpoint": {"browseId": "UCowner"}}}
                            }
                        }
                    }
                },
                "metadata": {
                    "contentMetadataViewModel": {
                        "metadataRows": [{"metadataParts": [{"text": row}]}]
                    }
                }
            }
        }
    }))
    .unwrap();
    assert_eq!(card.channel_id.as_deref(), Some("UCowner"));
    assert_eq!(card.channel, "Owner");
    assert_eq!(
        card.channel_avatar_url.as_deref(),
        Some("https://example.org/owner.png")
    );
    assert_eq!(card.creators.len(), 2);
}

#[test]
fn collaborative_watch_keeps_owner_block_id_when_owner_run_missing() {
    let row = |name: &str, id: &str| {
        json!({"listItemViewModel": {
            "title": {"content": name},
            "rendererContext": {"commandContext": {"onTap": {
                "innertubeCommand": {"browseEndpoint": {"browseId": id}}
            }}}
        }})
    };
    let next = json!({
        "contents": {
            "twoColumnWatchNextResults": {
                "results": {
                    "results": {
                        "contents": [
                            {"videoPrimaryInfoRenderer": {"title": {"simpleText": "Collab"}}},
                            {"videoSecondaryInfoRenderer": {
                                "owner": {
                                    "videoOwnerRenderer": {
                                        "navigationEndpoint": {"browseEndpoint": {"browseId": "UCowner"}}
                                    }
                                }
                            }}
                        ]
                    }
                }
            }
        },
        "engagementPanels": [{
            "engagementPanelSectionListRenderer": {
                "identifier": {"tag": "channel-actions-panel-test"},
                "content": {"listViewModel": {"listItems": [
                    row("Guest", "UCguest"),
                    row("Owner", "UCowner")
                ]}}
            }
        }]
    });
    let data = super::watch::watch_data_from_next("abcdefghijk", &next).unwrap();
    assert_eq!(data.channel_id.as_deref(), Some("UCowner"));
    assert_eq!(data.channel, "Owner");
    assert_eq!(data.creators.len(), 2);
}

#[test]
fn parses_accounts_list_with_brand_accounts() {
    let response = json!({
        "actions": [{
            "getMultiPageMenuAction": {
                "menu": {
                    "multiPageMenuRenderer": {
                        "sections": [{
                            "accountSectionListRenderer": {
                                "contents": [{
                                    "accountItemSectionRenderer": {
                                        "contents": [
                                            {
                                                "accountItem": {
                                                    "accountName": { "simpleText": "Primary Channel" },
                                                    "accountPhoto": { "thumbnails": [{ "url": "//yt3.ggpht.com/primary.jpg" }] },
                                                    "isSelected": true,
                                                    "externalChannelId": "UC_PRIMARY_001",
                                                    "serviceEndpoint": {
                                                        "selectActiveIdentityEndpoint": {
                                                            "supportedTokens": [
                                                                { "accountSigninToken": { "signinUrl": "/signin?action_handle_signin=true&authuser=0" } },
                                                                { "offlineCacheKeyToken": { "clientCacheKey": "UC_PRIMARY_001" } }
                                                            ]
                                                        }
                                                    }
                                                }
                                            },
                                            {
                                                "accountItem": {
                                                    "accountName": { "simpleText": "Second Brand" },
                                                    "accountPhoto": { "thumbnails": [{ "url": "https://yt3.ggpht.com/brand.jpg" }] },
                                                    "isSelected": false,
                                                    "serviceEndpoint": {
                                                        "selectActiveIdentityEndpoint": {
                                                            "supportedTokens": [
                                                                { "pageIdToken": { "pageId": "112233445566" } },
                                                                { "accountSigninToken": { "signinUrl": "/signin?action_handle_signin=true&authuser=0&pageid=112233445566" } },
                                                                { "offlineCacheKeyToken": { "clientCacheKey": "UC_BRAND_002" } }
                                                            ]
                                                        }
                                                    }
                                                }
                                            },
                                            {
                                                "accountItem": {
                                                    "accountName": { "simpleText": "Third Fallback" },
                                                    "isSelected": false,
                                                    "serviceEndpoint": {
                                                        "selectActiveIdentityEndpoint": {
                                                            "supportedTokens": [
                                                                { "accountSigninToken": { "signinUrl": "/signin?action_handle_signin=true&authuser=1&pageid=99887766" } },
                                                                { "offlineCacheKeyToken": { "clientCacheKey": "123456" } }
                                                            ]
                                                        }
                                                    }
                                                }
                                            },
                                            {
                                                "accountItem": {
                                                    "accountName": { "simpleText": "Duplicate Brand" },
                                                    "isSelected": false,
                                                    "serviceEndpoint": {
                                                        "selectActiveIdentityEndpoint": {
                                                            "supportedTokens": [
                                                                { "pageIdToken": { "pageId": "112233445566" } }
                                                            ]
                                                        }
                                                    }
                                                }
                                            }
                                        ]
                                    }
                                }]
                            }
                        }]
                    }
                }
            }
        }]
    });

    let accounts = parse_accounts_list(&response, 0);
    assert_eq!(accounts.len(), 3);

    assert_eq!(accounts[0].name, "Primary Channel");
    assert_eq!(accounts[0].avatar.as_deref(), Some("https://yt3.ggpht.com/primary.jpg"));
    assert_eq!(accounts[0].channel_id.as_deref(), Some("UC_PRIMARY_001"));
    assert_eq!(accounts[0].session_index, 0);
    assert_eq!(accounts[0].delegated_session_id, None);
    assert!(accounts[0].is_selected);

    assert_eq!(accounts[1].name, "Second Brand");
    assert_eq!(accounts[1].channel_id.as_deref(), Some("UC_BRAND_002"));
    assert_eq!(accounts[1].session_index, 0);
    assert_eq!(accounts[1].delegated_session_id.as_deref(), Some("112233445566"));
    assert!(!accounts[1].is_selected);

    assert_eq!(accounts[2].name, "Third Fallback");
    assert_eq!(accounts[2].channel_id, None); // non-UC cache key ignored
    assert_eq!(accounts[2].session_index, 1);
    assert_eq!(accounts[2].delegated_session_id.as_deref(), Some("99887766"));
}
