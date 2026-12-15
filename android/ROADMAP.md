# yt-rust Android Roadmap

Branch: `android` (isolated from `main` so desktop development & releases remain unaffected)  
Desktop Roadmap: [../ROADMAP.md](../ROADMAP.md)  
Build Guide: [README.md](README.md)

---

## Architecture Overview

`yt-rust` Android shares the exact same pure-Rust YouTube engine (`crates/yt-core`) as desktop `yt-rust`, bridged via **UniFFI** (`crates/yt-core-ffi`) to a **100% native Kotlin + Jetpack Compose + AndroidX Media3 (ExoPlayer)** client designed to match the official YouTube Android app's UI, motion, and ergonomics.

- **Core (`crates/yt-core`)**: InnerTube API client & parsers, data models, `SAPISIDHASH` auth signing, SponsorBlock/DeArrow/RYD, region & localization (`i18n`), localhost range/HLS proxy.
- **Bridge (`crates/yt-core-ffi`)**: UniFFI async (`suspend fun` + Tokio runtime) bindings compiled for Android `arm64-v8a` & `x86_64` via Android NDK (`android/scripts/build-rust.ps1`).
- **UI (`android/app/`)**: Jetpack Compose Material 3 with official YouTube Android design tokens (`#0F0F0F` dark / `#FFFFFF` light), edge-to-edge system bars, collapsing chrome, draggable swipe-to-miniplayer, and hardware-accelerated Media3 ExoPlayer.

---

## Completed Milestones (MVP — v0.1-alpha)

### Phase 1 — Shared Rust Core Extraction (`crates/yt-core`)
- [x] Refactor repository into a Cargo workspace (`.`, `crates/yt-core`, `crates/yt-core-ffi`).
- [x] Extract platform-agnostic modules (`innertube`, `model`, `auth`, `jsc`, `proxy`, `sponsorblock`, `region`, `i18n`) into `crates/yt-core`.
- [x] Decouple desktop-only features (`egui`, `keyring`, `jsc`, `native-tls` vs `rustls-tls`) behind Cargo feature flags with **zero regressions** (`131/131` desktop + core unit tests passing).

### Phase 2 — UniFFI Android Bridge (`crates/yt-core-ffi`)
- [x] Expose async `YtAndroidClient` (`fetch_home`, `fetch_trending`, `fetch_search_suggestions`, `search`, `fetch_subscriptions`, `fetch_subscribed_channels`, `fetch_channel`, `search_channel`, `fetch_watch`, `fetch_comments`).
- [x] Add automated NDK cross-compile & Kotlin binding generation script (`android/scripts/build-rust.ps1`).
- [x] Verify `aarch64-linux-android` (`arm64-v8a`) build with `rustls-tls` and Android logcat integration (`android_logger`).

### Phase 3 — YouTube Android Design System & App Branding
- [x] Authentic YouTube Android Dark (`#0F0F0F` / `#272727`) & Light (`#FFFFFF` / `#F2F2F2`) theme with Edge-to-Edge system bars.
- [x] Collapsing TopAppBar with official `yt-rust` brand logo (`assets/logo.png`) and compact 4-tab Bottom Navigation Bar (`Home`, `Shorts`, `Subscriptions`, `You`).
- [x] Adaptive launcher icon + full `mdpi`–`xxxhdpi` mipmap icons generated from `assets/logo.png`.
- [x] Reusable YouTube-accurate components: full-bleed 16:9 `FullBleedVideoCard`, `CompactVideoCard`, `ShortsShelfSection`, `YouTubeFilterChipRow`, animated `ShimmerLoading`, and `VideoOptionsBottomSheet`.

### Phase 4 — Core Discovery & Channel Screens
- [x] **Home Feed**: Topic filter chips, inline 9:16 Shorts shelf, pull-to-refresh, and infinite scroll continuation.
- [x] **Search & Filters**: Rounded YouTube search pill, debounced live autocomplete suggestions, local search history, quick type filter chips (`All`, `Videos`, `Channels`, `Playlists`, `Live`), dedicated Channel cards, and **Search Filters** bottom sheet (Sort by, Upload date, Duration).
- [x] **Subscriptions**: Horizontal subscribed channel avatar strip (with live ring indicators) + `All` subscriptions bottom sheet, feed filter chips (`All`, `Videos`, `Shorts`, `Live`, `Unwatched`), and signed-out prompt.
- [x] **Channel Page**: Rounded 16:4 channel banner, avatar/handle/subscriber header, full-width Subscribe pill, sticky scrollable tab bar (`Home`, `Videos`, `Shorts`, `Live`, `Playlists`, `Posts`), sort chips (`Latest`, `Popular`, `Oldest`), and in-channel search.

### Phase 5 — Watch Player & Draggable Swipe-to-MiniPlayer
- [x] **Media3 / ExoPlayer Engine**: Hardware-accelerated HLS & adaptive separated video+audio (`MergingMediaSource`) playback with proper `User-Agent` headers and automatic stream fallback.
- [x] **Swipe-to-MiniPlayer**: Swipe down on video player to dock smoothly into a YouTube-style Mini-Player bar above the Bottom Navigation Bar (swipe up or tap to expand back).
- [x] **YouTube Controls & Sheets**: Custom overlay with auto-hide, double-tap left/right (`-10s` / `+10s`), red seekbar, landscape fullscreen toggle, Play Next queue, Return YouTube Dislike count, and ModalBottomSheets for **Quality** (`144p`–`4K` + `HD`/`4K` badges), **Playback Speed**, **Description**, and **Comments**.

---

## Upcoming Roadmap

### Phase 6 — Native Google Sign-In, Library & PO Token `[Auth]` `[Account]`
- [x] **Embedded Android `WebView` Google Sign-In**: Capture YouTube session cookies securely and persist via Android Keystore AES-256-GCM (`SecureSessionStore`) with account avatar/name sync (`fetch_account_info`).
- [x] **On-Demand Android `WebView` BotGuard PO Token Minter**: Mint GVS/player PO tokens natively using an on-demand off-screen Android `WebView` (`AndroidPoTokenMinter` sharing `yt-core::botguard`) with 90s idle teardown.
- [x] **Interactive Account Actions**: Wire signed-in Like/Dislike (`set_like`, `set_dislike`), Subscribe/Bell notification levels (`set_subscribe`, `modify_channel_notification_preference`), Comment sorting/likes/replies/posting (`create_comment`, `create_comment_reply`, `perform_comment_action`), `Save to Watch Later` / `Save to playlist`, and `Not interested` / `Don't recommend channel` feed feedback.
- [x] **You Tab Library Parity & Notifications Inbox**: Watch History (`FEhistory` + `report_play`/`report_watchtime` sync + search/remove/clear/pause), Watch Later (`VLWL`), Liked Videos (`VLLL`), Playlists library + Playlist Detail (`Play all`, `Shuffle`, `Create`, `Delete`), and TopBar Notifications inbox (`fetch_notifications_menu` + unseen badge + `mark_notifications_seen`).

### Phase 7 — Vertical Shorts Reel & Advanced Player UX `[Shorts]` `[Playback]`
- [x] **Vertical Swipeable Shorts Reel**: Full-screen `VerticalPager` 9:16 Shorts player backed by `innertube::shorts_feed` / `fetch_shorts_sequence` (`For You` / `Subscriptions` switcher, seeded Short entry from feeds) with 2-ahead `fetchWatch` preloading, overlaid channel/subscribe/action rail, and Comments bottom sheet.
- [x] **Subtitles/CC & Auto-Translate**: Load `.vtt` caption tracks from `WatchData.captions` via Media3 `SingleSampleMediaSource` with top-right quick CC toggle, Captions picker, and `tlang` auto-translate support.
- [x] **YouTube Gestures, Chapters & Heatmap Scrubber**: Hold-to-2x speed gesture, pinch-to-zoom fill (`RESIZE_MODE_ZOOM`), vertical swipe brightness/volume HUD in fullscreen, chapter divider ticks + `ChaptersBottomSheet`, and **Most Replayed heatmap** curve on seekbar.
- [x] **Interactive Video Transcript, Audio Tracks & Audio-Only Mode**: Searchable tap-to-seek transcript sheet (`fetch_transcript`) with Copy/Share `.txt`, Audio Track switcher, and low-bandwidth Audio-Only mode toggle.

### Phase 8 — Background Playback, PiP & Android OS Integration `[OS]` `[Media]`
- [x] **Background Audio & Media Controls (`MediaSessionService`)**: Keep playback running when screen is off or app is backgrounded (`PlaybackService` + app-scoped `YtPlayerController`), with lockscreen/notification transport controls, artwork (`MediaMetadata`), AudioFocus/headset handling, and toggle in player settings.
- [x] **Android Picture-in-Picture (PiP)**: Auto-enter system PiP on API 31+ / `onUserLeaveHint` fallback (`PictureInPictureParams` with Previous/Play-Pause/Next remote actions, matched video aspect ratio, clean video-only PiP surface, and manual PiP trigger button).
- [x] **Sleep Timer with Audio Fade-Out**: Presets (`10m`–`60m`, `End of video`) & custom minutes dialog with smooth 10-second volume fade-out.
- [x] **Deep Links & Responsive Layouts**: Handle `youtube.com`, `m.youtube.com`, and `youtu.be` intents (`watch`, `shorts`, `live`, `playlist`, `channel`, `@handle`, `?t=`), plus 2-column Tablet Watch view and adaptive 1/2/3-column Home & Subscriptions grids.

### Phase 9 — Community Integrations, Live Chat & Resilience `[Community]` `[Engine]`
- [x] **SponsorBlock & DeArrow**: Auto-skip / manual-skip SponsorBlock segments with colored seekbar markers, in-app toggles, and optional DeArrow clean title/thumbnail replacement (`yt-core::sponsorblock`).
- [x] **Live Chat & VOD Live Chat Replay**: Live Chat & Replay panel directly below the 16:9 player with `Top chat` / `Live chat` switcher, member/owner/mod badges, Super Chats, inline custom emotes, Poll voting, Pinned message bar, and chat composer + emote picker.
- [x] **YouTube TV OAuth Link & WebView EJS Challenge Fallback**: "Link with TV" activation code OAuth flow (`youtube.com/activate`) + headless WebView V8 EJS solver fallback (`yt.solver.{lib,core}`) for strict streams without `yt-dlp`, while reserving local `StreamProxy` range prefetching for a future update.
- [x] **AI Cut & Auto-Cut (Storytelling / Live VOD)**: Shared `yt-core::ai_cut` & `yt-core::autocut` silence dead-air removal (`Hybrid` / `Fade-Cut`) and Gemini / OpenAI-compatible AI storytelling/banter analysis with seekbar highlights, segment toggles, and Settings configuration.
- [ ] **Offline Downloads**: Native WorkManager / Media3 `DownloadManager` background downloads for offline video & audio playback.

### Phase 10 — Localization, Themes & CI Release Pipeline `[i18n]` `[Release]`
- [ ] **Multi-Language UI (`i18n`)**: Bind Android Compose strings to `yt-core::i18n` (`assets/locales/en.json`, `id.json`, and community locales) with live in-app language switching.
- [ ] **Theme Presets & Subscription Folders**: OLED Pure Black (`#000000`) theme preset, custom accent colors, local Channel Groups / Subscription Folders, Hide Shorts / Spoiler filters, and Backup/Import compatibility with desktop `yt-rust`.
- [ ] **Android CI & Release Builds**: GitHub Actions workflow compiling release `.so` binaries (`arm64-v8a`, `armeabi-v7a`, `x86_64`) and publishing signed release APKs & Play-ready `.aab` artifacts.

---

## Branch & Merge Strategy

- All Android work is developed on the **`android`** branch (and feature sub-branches like `android/shorts`, `android/auth`, `android/pip`).
- `main` remains strictly stable for desktop releases until `yt-core` workspace CI (Windows + Linux + macOS + Android) is verified end-to-end.
