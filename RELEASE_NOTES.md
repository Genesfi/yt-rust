# Release Notes

## v0.4.0

### Highlights
- **Windows Playback Performance & D3D11 Rendering** (#113, #116) — Reduced desktop rendering overhead, added native D3D11 / shared D3D11 rendering modes, and added configurable **Renderer**, **Hardware Decoder**, and **Preferred Codec** settings with playback diagnostics.
- **Video AI Assistant & Output Language** (#122, #142, #147) — Ask questions about videos, generate summaries and clickable timestamp chapters, choose an explicit output language with model-tied caching, and cancel in-flight AI Cut analysis.
- **Desktop Audio Equalizer & Timestamp Bookmarks** (#157) — Responsive 5-point editable EQ graph across presets, peak-limited volume boost, and local timestamped notes/bookmarks.
- **YouTube Brand Accounts** (#154, #160) — Discover and switch between YouTube Brand Accounts via `X-Goog-PageId` on both desktop and Android.
- **Windows YouTube Link Handler** (#170) — Open external YouTube links from Discord, Telegram, and other apps straight into YT-Rust with guided setup UI and browser forwarding for non-YouTube links.
- **Russian Localization** (#172) — Full Russian translation (`assets/locales/ru.json`).

### New Features

**Desktop UI, Tabs & Navigation**
- Show the **player tab bar on Shorts**; clicking a tab or `+` from Shorts pauses Shorts and routes to Watch or Home (#171)
- Route **empty/new tabs directly to Home** without the placeholder loading spinner, and unify empty tab labels (#171)
- **Universal mini-PiP**: follows the currently playing tab instead of locking to Tab 1, and lets you cycle video tabs by clicking the `Tab N` badge (#171)
- Show **co-creators / collaborators** on feeds and watch pages with a channel picker (#162)
- YouTube-style **sort dropdown and toggleable filter chips** on channel pages (#130, #150)
- **Volume mouse-scroll** control with an on-screen percentage popup (#123)
- Solid vector **Play / Pause** icons across the player and app (#151)
- Dedicated access-state screens and faster rechecks for members-only / restricted videos (#128, #141)
- **Up Next** related video feed refinements (#118)

**Playback, PiP & Windows**
- Lock **floating OS PiP aspect ratio** during resize (using display aspect ratio, deferred paused fit, and work-area clamping) (#166)
- Closing **floating PiP or mini-PiP** now pauses playback and keeps the tab open instead of closing the tab (#171)
- Per-user **Windows Inno Setup installer** (`*-setup.exe`) packaged alongside portable `.exe` and `.zip` builds (#158)

### Bug Fixes

**Playback, Live Streams & Queue**
- Stabilize live **premiere seek bar** position and duration on desktop and Android (#145)
- Keep standalone **autoplay** from creating an implicit queue (#163)
- Validate selected **VOD tracks & iOS HLS segments** with Android VR direct fallback and wider recovery (#91, #104, #161)
- Fix active **Live DVR** reader handling (#105)
- Fix **audio/video restore** timing and **queue Previous** navigation (#115, #126)
- Prevent pending loads from unpausing after PiP close, re-enable video track for selected mini-PiP tab, and defer queue/history/Next actions off background tab swaps (#171)
- Address Windows link handler fallback browser persistence, pending-load pause intent, forced-zero flag reset, and F5 retry timestamps (#170)

**Feeds, Chat & UI**
- Fix **search pagination**, **Home chip selection**, **Home card title clamping**, and **channel Popular metadata** (#124, #138, #139, #140)
- Fix **live chat viewer badge** rendering (#134)

### Android (`v0.1.2`)
- **Draggable floating video mini player** with bounds clamping, snap persistence, and RTL drag support (#146, #148)
- **PiP improvements**: single video surface, expanded-player auto-enter guard, `sourceRectHint`, and **background audio headphones** action (#143, #144)
- **Brand Accounts switcher** with avatars in You screen (#160)
- **Channel Shorts tab**: YouTube-style tight 3-column vertical grid (5 columns on tablets) (#169)
- **Search layout**: horizontal Shorts shelf so regular videos appear right below, plus bounded **Channels** section (#168)
- **Update dialog**: displays the Android APK version (`v0.1.2`) instead of the desktop release tag (#167)
- **Shorts & Live Chat stability**: Shorts feed fixes, bounded Live Chat seen IDs, comment composer touch leak fix, extracted `PlaybackRecoveryPolicy` and `LiveChatPoller` with cancellation fix (#120, #121, #131, #155, #156)

### CI & Packaging
- Added **`yt-core` test workflow**, **Android PR debug APK & unit test workflow**, **VirusTotal release scan**, and **build provenance attestation** (#119, #152, #164)
- Updated README benchmarks, Windows installer instructions, and archived completed desktop milestones (#149, #159)

### Thanks to Contributors
- @xThinkFreshx — Russian translation (#172)

## v0.3.9

### New Features

**Desktop UI, Tabs & Notifications**
- Browser-style connected **player tabs** with unified Home and Playing tab alignment, customizable **Joined** tab lighting/styles, and an optional animated edge for playing tabs (#71, #78, #93)
- Bell **notification filters** with counts and empty states for activity types (**Live**, **Videos**, **Members**, **Replies**, **Comments**, **Mentions**) (#94)
- Live chat **`@mention` autocomplete suggestions** and message highlighting (#80)
- **Album and single playlists** on channel **Releases** tabs (#77)
- Allow removing individual **history items** from the desktop queue (#63)

**Playback & Live Streams**
- Extended **Live Stream DVR** (12h–24h rewind) with HLS fallback (#66)

### Improvements

**Performance & Desktop UX**
- Reduced redundant work when rendering desktop player frames (#86)
- Preserve custom **playlist sort order** across queue playback and reopen (#64)
- Keep queue order intact when playing an item from the middle of the queue (#63)
- Scroll Home back to the top when reselecting **Home** or clicking the logo (#75)
- Center-crop desktop channel banners to preserve aspect ratio (#67)
- Use YouTube `@handles` for nested comment reply drafts (#76)
- Resolved compiler warnings for platform-specific helpers and queue state (#69)

### Bug Fixes

**Auth & Sessions**
- Verify the selected desktop account before switching sessions and recover changed Google account slots (#102)

**Playback & Live Chat**
- Fix selection of truncated long HLS replays and verify replay duration with a finite seekable timeline (#92)
- Fix missed **premiere waiting-room** retries (#90)
- Fix background queue advancement and **Play** at end of video (#87)
- Recover native iOS HLS after VisionOS VOD preflight fails (#84)
- Buffer **live chat replay** messages by offset to prevent out-of-sync jumps (#65)
- Hide the overlapping horizontal scrollbar on live chat `@mention` suggestions and support mouse-wheel scrolling

**Feeds & UI**
- Preserve watch **like state** when its entity is missing (#88)
- Fix **comment pagination** for button and section continuations (#82)
- Recover stalled and blank video and Shorts **thumbnails** (#79)
- Hide stale Shorts while Home reloads (#70)

### Android (`v0.1.1`)
- **Account Switching**: switch between up to five saved YouTube accounts using the Android Keystore-backed store and respect Google account selection (#103)
- **Notification Filters**: scrollable notification filter row with activity and members-only categories synced via UniFFI (#94)
- **Updater**: include the originating release URL when launching the APK installer

### CI & Docs
- Redesigned landing page (`docs/index.html`) with an interactive player and installation guide (#72)
- Updated GitHub Actions workflows to Node.js 24 (#68)
- Expanded and fixed automatic PR title labeling rules (#73, #74, #81, #89)

### Known Issues
- **Made for Kids playback (#62)**: Desktop (#91) and Android (#104) fixes are still being worked on and are intentionally excluded from this release.

## v0.3.8

### New

**Desktop UX & Queue**
- Opt-in **Portable Mode**: create a `data` folder next to the executable to keep settings, sessions, caches, tools, and WebView2 profiles self-contained
- Drag-and-drop reordering in the **mini-player (PiP) queue drawer**
- Queue now allows reordering **any item** and automatically scrolls to the currently playing video
- Toggleable **Live Chat side panel in fullscreen** watch mode (with rounded comment/live chat icon polish)
- Horizontal **drag-to-scroll** on Channel Home video and Shorts rows
- YouTube-style **Channel Home shelves** instead of Posts-only view
- Opt-in copyable rich text with accidental label selection disabled (plus an icon on the *Select all* context menu row)

**Search, Comments & Feeds**
- **Region-aware personalized search suggestions**, keyboard navigation, and Google account search history sync (empty query now keeps only genuine deletable history)
- **Inline YouTube custom emojis** rendered inside comments on both Desktop and Android
- Filter **sponsored and ad Shorts** out of feeds and reel sequences
- Limit **members-only** videos shown on the Desktop Home feed

**Android (`v0.1.0` — Official Release)**
- Promoted from Early Preview to official **`v0.1.0`** release (`arm64-v8a` / `x86_64`, Android 8.0+)
- **History**: pull-to-refresh and reload button
- **Comments**: inline YouTube custom emoji rendering
- **Playback**: resume partially watched videos from `watchedPercent`

**Packaging & CI**
- Added standalone **Windows `.exe`** and **macOS `.dmg`** release artifacts directly to GitHub Releases

### Fixed

**Playback & Network Recovery**
- Evict stale HTTP connection pools/sockets and auto-recover playback on **network switch** (Desktop & Android)
- Prefer HLS client over the 1 MiB-capped Android VR client and enable trimmed ABR HLS ladder for Shorts (with Shorts rebuffer logging and trimmed HLS proxy for VisionOS streams)
- Fallback to HTTP `Range` header on proxy chunk `HTTP 403` and fail fast across proxy workers
- Android: respect original/selected audio track on Auto HLS
- Android: recover `BEHIND_LIVE_WINDOW` errors and guard missing JS solver state

**Android UI & Shorts**
- Keep playing **channel Shorts in order** when opened from a channel page
- Pin live seekbar to the right edge when at the live edge
- Fix live chat auto-scroll to latest messages

### Thanks

- **@sergiokapone** — Opt-in portable mode via a `data` folder next to the executable (#52).

## v0.3.7

### Desktop Performance, Memory & Playback
- **Virtualization & Lower Memory**: Virtualized Queue, Up Next, Comments, and PiP lists; enabled VP9/AV1 hardware decoding (`hwdec`); cached Ambilight/Win11 checks; switched stream proxy blocks to zero-copy; and hibernated idle paused tabs
- **Playback & Audio Stability**: Removed keyframe-seek audio delay, guarded WASAPI recovery, isolated per-tab stream errors, fixed `mpv` stop idle state, ignored background stalls when `vid=no`, and fixed audio silence on long AI Cut spans and rapid arrow-key seeks
- **Video Quality**: Disabled linear downscaling into 8-bit FBO to fix tiled video banding (PR #11 by @mo7sen)
- **History & UI**: Isolated per-video watchtime sync, sanitized jump/EOF spans, and fixed playlist history thumbnail fallback and stack bar rendering

### Core & Community
- **Network Reliability**: Added IPv4 cooldown and fresh-socket retry to prevent YouTube player request timeouts
- **Community Post Comments**: Fixed empty comments on channel Community Posts by querying the `browse` continuation endpoint and parsing `onResponseReceivedActions` and inline comment sections (with `"next"` fallback and reply support)

### Android (`v0.1.0-alpha.2` — Early Preview)
- **In-App Updater**: Added GitHub Releases update checker, APK downloader with progress, and Package Installer launcher under **Settings › About** with **Stable** and **Beta (Rolling)** channels, plus a non-intrusive 12h startup check for newer stable APKs
- **Background Autoplay & Gapless Playback**: Added gapless pre-queueing via `exoPlayer.addMediaSource`, background audio-only hot-swap (auto-switching back to video on foreground), Wi-Fi + CPU WakeLocks, transient DNS/network retry backoff, and `ConnectivityManager.NetworkCallback` auto-recovery
- **SponsorBlock, Controls & Up Next**: Added per-category SponsorBlock settings (`auto` / `manual` / `seekbar` / `off`), compact *Skipped / Undo* pill, slim sky-blue POI highlight ticks, boxless double-tap/multi-tap seek, previous-video history navigation, members-only/unplayable auto-skip, and Up Next ranking
- **UI & Feed Improvements**: Aligned Watch portrait/fullscreen seekbars flush with the bottom video edge (with YouTube-style timer pill and drag-only heatmap), centered the Shorts scrubber thumb, rotated Home pull-to-refresh to surface unseen videos, added persistent watched-Shorts deduplication, enabled `keepScreenOn` while watching, and refreshed the adaptive launcher icon

### CI & Docs
- Added Android release APK building and publishing to the rolling beta GitHub Actions workflow
- Automated AppImage metainfo syncing and version bumping (`scripts/bump-version.ps1`)
- Redesigned landing page (`docs/index.html`) with Optical Acrylic UI, animations, and scroll ribbon

## v0.3.6

### New
- **Transcript & Speech-to-Text**
  - Audio-to-transcript generation powered by **Gemini**, **Whisper API**, or **Local Whisper** (`Base` default)
  - AI-generated transcript parts now appear directly on the watch seekbar with an icon toggle and locale-aware labels
- **Multi-batch Downloads & Queue**
  - Built-in `yt-dlp` download queue with batch enqueueing, format/size estimation, **Video + Audio (MP4)** or **Audio-Only (M4A)** selection, and resolution picker
  - Optional subtitle and thumbnail embedding, configurable parallel downloads (`1x` / `2x` / `3x`), and Pause / Resume / Cancel / Retry controls
- **Themes & Accents**
  - Added **OLED Pure Black** theme preset
  - Customizable accent swatches, centered custom hex input, thumbnail-adaptive accents, and a **Default** YouTube preset (YouTube Red seekbar/HD/CC markers paired with YouTube Blue UI accents)
- **Playlists, Accounts & Live Chat**
  - App-local playlist history with resume-from-last-track playback
  - Preserved `session_index` when adding or switching Google accounts
  - Chronological Subscriptions notification merging and bell pagination fixes
  - Dynamically sized Live Chat "Jump to latest" pill for localized labels

### Fixed
- **Playback & BotGuard fallback**
  - Per-video `UNPLAYABLE` errors (e.g. members-only videos) no longer trigger false bot-block cooldowns
  - Improved GVS PO Token recovery with video-ID binding and IPv4 BotGuard alignment, dedicated `tv-player-ias.js` solver handling for `TVHTML5`, and coalesced `Watch` requests
- **Auto-Cut**
  - Fixed outro seek loops and backwards keyframe jumps near the end of videos

### Android (`v0.1.0-alpha.1` — Early Preview)
- First public Android Early Preview build (`arm64-v8a` / `x86_64`, Android 8.0+), built with **Kotlin + Jetpack Compose + Media3 ExoPlayer** and sharing the Rust `yt-core` engine via **UniFFI** (`crates/yt-core-ffi`)
- **Browsing & Auth**: Home, Search, Subscriptions, Channels, Library/History, Bell Notifications, Google WebView Sign-In with Android Keystore, on-demand BotGuard PO Token minting, and TV OAuth linking
- **Player & Shorts**: Fullscreen vertical Shorts reel, swipe-to-miniplayer, CC & auto-translate, Most Replayed heatmap seekbar, chapters, transcripts, audio track selection & Audio-Only mode, and gesture controls
- **Background & Extras**: Background `MediaSessionService` playback, Picture-in-Picture (PiP), Sleep Timer, YouTube deep links, adaptive tablet layout, SponsorBlock & DeArrow, Live Chat & Replay, playlists/mix/queue parity, and AI / Auto-Cut
- *Note*: This is an early preview release — offline downloads and full desktop theme/i18n parity are planned in [android/ROADMAP.md](android/ROADMAP.md)

## v0.3.5

### New

**Multi-language UI**
- UI now in English and Bahasa Indonesia
- Live preview for community translations in `<data_dir>/locales/`
- YouTube Location picker in Settings › General (109 countries/regions)
- Numbers and dates follow your locale (4K → 4 rb, 1.2M → 1,2 jt, 2mo ago → 2 bulan yang lalu)
- Trending feed replaced with regional Explore hubs: All, Music, Gaming, Live, News, Sports

**Themes & appearance**
- Follow System, Dark, and Light themes with Windows 11 DWM sync
- Pick your app logo (gear styles) and toggle the brand text
- Draggable browser-style tabs, order is saved
- Smooth fade at the tab bar edges when tabs overflow
- Theater-style side-by-side panels on narrow watch windows
- Queue header collapses to icons when narrow
- Home login banner and Settings headers aligned, fade slider unified, no more clipped text on narrow windows

**Updater & data**
- New Settings › About & Updates: check for updates, download progress, install on exit (Windows)
- Backup & Import/Export: save and restore settings, subscriptions, history, and more

**Queue, playlists & live chat**
- Each tab now has its own queue
- Queue history is kept, numbering stays continuous
- Hover any video to add it to the queue
- Volume and mute are remembered per tab
- Sort playlists by name, ascending or descending
- Channel tabs now show Podcasts and Albums
- Floating "Jump to latest" button in live chat

### Fixed

**Memory**
- Fixed mpv, OpenGL, PiP, and stream-proxy leaks
- Grid images outside the viewport are no longer kept in memory
- Closed tabs and idle stream buffers are cleaned up
- QuickJS memory use is now bounded

**Playback**
- Long videos no longer stall when seeking (prefers VP9, shows a spinner while seeking)
- Bigger mpv audio buffer, no more audio dropouts when seeking
- Live seekbar no longer jumps back to the live edge
- Hover preview works again after re-hovering
- Transient DNS errors are retried automatically, stale yt-dlp recoveries dropped

### Linux

- First official AppImage release (x86_64, built on Ubuntu 22.04)
- TLS now via rustls
- Note: the AppImage needs host libmpv.so.2, GTK 3, and WebKitGTK 4.1. Stock Ubuntu 22.04 only has libmpv1, so install a newer libmpv2 for video playback.

### Docs & community

- TRANSLATING.md and contributor guide for translators
- README disclaimer and legal notice expanded (DMCA)
- GitHub Pages landing page (genesfi.github.io/yt-rust)

### Thanks

- **@ayyogz** — Linux AppImage packaging, `rustls` support, and Ubuntu 22.04 CI release workflow (#8).

## v0.3.4

### New Features & Improvements
- **Auto-Cut & AI Cut**: Automatically skip silences, filler words, or custom topics from video transcripts with smooth audio fade transitions, plus AI Cut (Gemini / OpenAI / OpenRouter), `Queue` / `Always` auto-run modes, and virtualized transcript scrolling.
- **Subscription Folders (Channel Groups)**: Organize subscribed channels into local folders (*Tech*, *Music*, *Gaming*, etc.) with a folder filter bar on Subscriptions, a searchable **Manage folder channels** picker, sidebar folder shortcuts, and immediate `channel_groups.json` persistence.
- **UI & Visual Polish**: YT-rs topbar branding, single-pass rounded video shader, ambient repaint gating, real-time `libmpv` download & extraction progress, upcoming premiere local time formatting, History **Reload** button, and calm network recovery notices.

### Bug Fixes
- **Logged-Out 403 Stream Fallback**: Automatically fall back from anonymous `VisionOS` streams to `TVHTML5+jsc` / `WEB+jsc` (+ PO Token) on `HTTP 403` and manual **Reload** even when signed out.
- **Channel Notifications**: Fixed the InnerTube endpoint (`notification/modify_channel_preference`) so switching bell levels (*All* / *Personalized* / *None*) works without 404 errors, and kept notification errors out of the playback banner.
- **Playback & Queue**: Fixed tab-switch audio mute, preserved timestamp and HLS routing when leaving Audio-Only mode, fixed multi-tab Auto-Cut background polling canceling fade-out transitions, kept queue list across **Next** with a **Now Playing** row, flushed watchtime at EOF, and prevented Autoplay repeats.
- **Memory**: Reduced baseline RAM footprint across video rendering and feed/player state.

### Linux & Cross-Platform
- **First Official Linux x64 Release**: Added `ubuntu-latest` (`linux-x86_64`) `.tar.gz` release builds to CI alongside Windows x64 and macOS (Apple Silicon / Intel).
- **Linux Runtime Support**: Added automatic system `libmpv` discovery (`LD_LIBRARY_PATH` & standard library paths), MPRIS media controls, owner-only `0600` credential/AI key file storage on Unix, and fixed silent video playback on Linux (`audio-files` path separator).

### Thanks to Contributors
- **@sudo-jay5** — Linux system `libmpv` discovery (#3), MPRIS media controls (#4), Unix credential file permissions (#5), and Linux silent video fix (#6).
