# yt-rust Roadmap

Project path: `F:\Native Win\yt-rust`  
Repository: `https://github.com/Genesfi/yt-rust`  
Reference sibling project (for Windows/mpv/UI patterns): `F:\Native Win\ytm-rs`

---

## Current Status (v0.3.x — Main Branch)

Phases 1–10 are complete (`70/70` unit tests passing via `cargo test --locked`, Windows release binary + CI verified):

- **Playback Engine (`src/mpv.rs`, `src/proxy.rs`, `src/ytdlp.rs`, `src/potoken.rs`, `src/jsc.rs`, `src/audio_viz.rs`)**
  - Event-driven async `libmpv-2.dll` loader (`libloading`, `mpv_observe_property`, `mpv_command_async`) with one-click in-app downloader (`shinchiro/mpv-winbuild-cmake`), OpenGL FBO rendering with stale-frame gating (`file_loaded` + `fresh_frame_ready`), frozen GPU decoder auto-fallback to software decode, Windows keep-display-awake (`SetThreadExecutionState`), `demuxer-cache-dir` disk spill, and automatic `vid=no` suspension for hidden/minimized/background/Shorts decoders.
  - **Multi-Tab Concurrent Playback (up to 8 Tabs)** with scrollable tab bar, lazy `libmpv` instantiation, middle-click close, background Play/Pause/Mute controls, crash-safe `last_watch.json` session resume, and Home **Continue watching** cards.
  - `hwdec=auto-copy` (or Software CPU toggle), native WEB `jsc` cipher solver (`src/jsc.rs`), on-demand hidden WebView2 BotGuard **PO Token** minter (`src/potoken.rs`), `PlayerClient::Ios` YouTube Kids fallback, anti-infinite-buffering stall recovery + manual reload (`F5`), live stream auto-rejoin, and `yt-dlp` fallback (`node` / QuickJS).
  - Localhost multi-worker `&range=` HTTP prefetch proxy (`StreamProxy`, `10 MiB` cap) with single-variant HLS master filtering (`/h/{id}.m3u8`), Shorts opening-segment preloader, IPv4/IPv6 family pinning, 6s `HTTP 403` grace wait, and 3.5-hour watch metadata + hover prefetch cache.
  - Full `2160p 4K`–`144p` quality ladder with YouTube-style **Settings gear submenus**, **Most Replayed heatmap** + **`Jump ahead`** pill, **Hold-to-2x speed**, GPU **Aspect Ratio** cycling (`Z`), Chapter (`Ctrl+←`/`Ctrl+→`) & Speed (`<`/`>`/`-`/`+`) shortcuts, dual `.vtt` subtitles + auto-translate, interactive Transcript panel (`.txt`/`.srt` export), headless **Audio-Only** mode with WASAPI FFT spectrum visualizer, YouTube static `loudnessDb` gain + `loudnorm` + Equalizer, clean white loading ring & icon-only Play/Pause HUD, auto-sized **Stats for Nerds** (`Ctrl+I`), DVR Live bar, **Sleep Timer** with 10s fade-out, and offline `yt-dlp` Downloader.

- **Shorts, Smart PiP & Desktop Integration (`src/ui/`, `src/win_shell.rs`, `src/os_media.rs`, `src/theme.rs`)**
  - **YouTube Shorts**: 9:16 horizontal shelves on Home & Search results, switchable **For You** vs **Subscribed** feed mode, and a center-locked vertical **Shorts Reel** with zero-old-frame-flash transitions, 2-ahead preloading, strict non-Short/`> 180s` filtering, Grid View, Like/Dislike, Comments, Share, and Save.
  - **In-App Mini-Player & Smart Borderless Windows PiP**: Corner-snapping PiP with on-hover overlay controls and expandable **Up next** Queue drawer, plus borderless always-on-top Windows PiP with multi-edge/corner resize (`224×126`–`960×540`), inline hover volume slider, persistent geometry, and smart multi-monitor recovery (`WM_DISPLAYCHANGE` + `EnumDisplayMonitors`).
  - **Windows 11 Shell & Appearance**: Live-switchable **Solid Dark**, **Acrylic**, **Mica**, and **Mica Alt** (`DwmSetWindowAttribute`), **Video Ambilight (Live)** / **Soft Blur** / **Tiled Repeat** backdrop, responsive icon-navigated searchable Settings (fluid vertical stacking `< 500px`), subtle floating scrollbars, Windows SMTC & hardware media keys, System Tray, Taskbar `ITaskbarList3` preview buttons, customizable keyboard shortcuts, and mouse `XButton1` / `XButton2` navigation.

- **YouTube Account, Discovery & Community (`src/innertube.rs`, `src/auth.rs`, `src/login.rs`, `src/sponsorblock.rs`)**
  - Google WebView2 sign-in with Windows Credential Manager (`keyring`), cookie rotation, and `SAPISIDHASH` request signing.
  - Personalized Home + topic chips, Subscriptions (`All` / `Unwatched` / `Live`), Trending, Two-way Watch History (`FEhistory` + `videostats` + Remove from History), Liked Videos (`VLLL`), Watch Later (`VLWL`), Playlists (`FEplaylist_aggregations`, `Play All` / `Shuffle`, Save to Playlist, Save Queue as Playlist, track remove/reorder).
  - **Channel Pages**: Banner, avatar, handle, Subscribe/Bell level menu (`All` / `Personalized` / `None`), sticky tab bar (`Home` / `Videos` / `Shorts` / `Live` / `Podcasts` / `Playlists`), `Latest` / `Popular` / `Oldest` sort chips, in-channel search, and `Members only` badges.
  - **Search & Autocomplete**: Filter chips (`All`, `Videos`, `Channels`, `Playlists`, `Live`), 4-column **Filters** drawer (Upload date, Type, Duration, Sort by), dedicated Channel & Playlist cards, separated Search **Shorts** 9:16 shelf, and left-aligned search history + live autocomplete suggestions.
  - **Community & Integrations**: Top/Newest comments (like, post, reply, expand replies, pinned & creator heart badges, clickable `MM:SS` timestamps), Live Chat & archived VOD Live Chat Replay (Super Chats, membership banners, inline custom emote picker, send message), Topbar Notifications popover, **SponsorBlock** auto-skip, **DeArrow**, and **Return YouTube Dislike**.

---

## Completed Roadmap (v0.1.0 – v0.3.x)

### Phase 1 — Code Cleanup & Windows Polish
- [x] Clean up initial `dead_code` warnings & modularize `src/ui/` (`mod.rs`, `topbar.rs`, `sidebar.rs`, `cards.rs`, `pages.rs`, `watch.rs`).
- [x] Application window/taskbar `.ico` resource, custom download folder picker, and `hwdec` toggle (`Auto-copy` vs `Software CPU`).

### Phase 2 — OS Media Integration & Player UX
- [x] Windows SMTC & hardware media keys, hover/fullscreen auto-hide overlay, **Stats for Nerds** (`Ctrl+I`), and rounded corner-snapping mini-player.

### Phase 3 — Community & Discovery Parity
- [x] Interactive comments & replies, Live Chat compose/emotes, Channel Home & Search Within Channel, vertical Shorts Reel, Remove from Watch History, Save Queue as Playlist, Queue drag-reorder, and Subscriptions filtering.

### Phase 4 — Offline Downloads Manager & CI/Release
- [x] Offline **Downloads Page** (`yt-dlp` progress tracking & local playback) and GitHub Actions CI + Windows Release workflow.

### Phase 5 — Playback Resilience & Deeper Community Features
- [x] Fixed archived VOD `is_live` detection, HLS/livestream quality switching, authenticated player fallback & `HTTP 403` refresh, Playlist `Play All` / `Shuffle` & track editing, Live Chat Replay + Super Chats + Emote picker, and Comment likes/pinned/heart badges.

### Phase 6 — Desktop Experience, Notifications & Settings
- [x] Topbar Notifications menu + bell levels, System Tray + Taskbar `ITaskbarList3` buttons, Borderless Windows Floating PiP, Sleep Timer, DWM Acrylic/Mica + Ambient Background Mode, Searchable Settings, SponsorBlock, DeArrow, and Return YouTube Dislike.

### Phase 7 — Dual Tabs, Solver, Search Filters & Shorts UX
- [x] **Dual-Tab Player & Session Resume**: Concurrent `Tab 1` / `Tab 2` playback, `last_watch.json` persistence, and Home **Continue watching** cards.
- [x] **Native Stream Resilience**: Native WEB `jsc` solver (`src/jsc.rs`) and on-demand hidden WebView2 BotGuard **PO Token** minter (`src/potoken.rs`).
- [x] **Hover Video Preview & Timestamps**: Muted on-hover grid card previews and clickable `MM:SS` / `H:MM:SS` timestamps across descriptions, comments, and replies.
- [x] **Redesigned Queue & Mini-Player**: Auto-lifting PiP Queue drawer with snap-back on close and hover transport overlay.
- [x] **Search Filters, Channels & Shorts Shelf**: `All` / `Videos` / `Channels` / `Playlists` / `Live` tabs, 4-column **Filters** drawer, Channel/Playlist cards, separated Search Shorts 9:16 shelf, and left-aligned search history/suggestions.
- [x] **Polished Vertical Shorts Reel**: Center-locked rounded 9:16 viewport, right-edge hover arrows, overlaid channel/subscribe/title header, single-pass quality selection, smooth slide transition animation, and thumbnail buffering preview.

### Phase 8 — History Controls, Playlist Tools & Radio/Mixes
- [x] **Watch History Search, Clear & Pause Controls**: In-page Watch History search filter (`FEhistory`), "Clear Watch History" confirmation action, and "Pause Watch History" toggle synced with Google account preferences.
- [x] **Playlist Privacy & Metadata Editing**: Visibility selector (`Private` / `Unlisted` / `Public`) when creating or editing playlists, inline title/description editing, and search/filter inside large playlists.
- [x] **YouTube Mixes / Radio (`RD...`) Queues**: Detect and render YouTube Mix cards (`compactRadioRenderer` / `lockupViewModel`) with auto-refilling endless Up Next mixes.
- [x] **Channel Community Posts**: Parse and render Channel **Posts** (`Community` tab — text posts, polls with vote results, and attached images/video previews).

### Phase 9 — Advanced Player, Transcript & Audio/Visual Tools
- [x] **Interactive Video Transcript Panel**: Fetch YouTube timed transcript (`get_transcript`), provide a searchable auto-scrolling drawer synced with current playback time, click-to-seek lines, and one-click `.txt` / `.srt` export.
- [x] **Dual Subtitles & Auto-Translate**: Display simultaneous primary + secondary subtitles (including YouTube `tlang=` auto-translated `.vtt` tracks) with independent font scale and color contrast options.
- [x] **Audio-Only Mode, Volume Normalization & Equalizer**: Toggle active tab into low-bandwidth audio-only stream (`vid=no`), enable `libmpv` `loudnorm` loudness equalization, and add multi-band EQ presets (`Flat`, `Voice Clarity`, `Bass Boost`, `Music`).
- [x] **Theater Mode, Frame Step, A-B Loop & Frame Snapshot**: Full-width Theater watch toggle (`T`), frame-by-frame stepping (`,` / `.` while paused), seekbar **A-B loop** markers for replaying sections, and lossless frame screenshot capture.

### Phase 10 — Engine Stability, Multi-Tab, Smart PiP & YouTube-Style UX
- [x] **Event-Driven Async `libmpv` & Stream Resilience**: Property observation (`mpv_observe_property`), async commands, frozen GPU decoder software fallback, live stream auto-rejoin, Windows keep-display-awake, anti-infinite-buffering guard + manual stream reload (`F5`), IPv4/IPv6 proxy pinning, single-variant HLS proxy, 3.5h watch/hover prefetch cache, and `PlayerClient::Ios` Kids fallback.
- [x] **Low RAM & Smooth Shorts Reel**: Automatic `vid=no` suspension on minimized windows, hidden background tabs, and while on Shorts; `demuxer-cache-dir` disk spill; tighter Shorts/proxy/texture budgets; OpenGL stale-frame suppression (`file_loaded` + `fresh_frame_ready`) for zero old-frame flashes; live prefetch validation + 2-ahead Shorts preloading; and strict filtering against non-Short / `> 180s` videos.
- [x] **Multi-Tab Player (up to 8 Tabs) & Smart Windows PiP**: Scrollable tab strip with middle-click close and lazy `libmpv` creation, plus Windows PiP multi-edge resizing (`224×126`–`960×540`), inline hover volume slider, persistent geometry, and multi-monitor disconnect recovery (`WM_DISPLAYCHANGE`).
- [x] **YouTube-Style Player & Responsive Settings Polish**: Full `2160p 4K`–`144p` quality ladder, compact Gear Settings submenus, **Most Replayed heatmap** + **`Jump ahead`** pill, Hold-to-2x speed, GPU `AspectMode` (`Z`), Chapter (`Ctrl+←`/`Ctrl+→`) & Speed (`<`/`>`) shortcuts, clean minimal white loading ring & icon-only Play/Pause HUD, hidden intrusive Watch scrollbar, auto-sized Stats for Nerds, and responsive icon-navigated Settings UI.

---

## Next Roadmap (v0.4.0+ — Planned Feature Ideas)

### Phase 11 — Privacy, Content Filtering & Channel Organization
- [ ] **Subscription Folders / Channel Groups**: Organize subscribed channels into custom folders (e.g. *Tech*, *Music*, *Gaming*, *Podcasts*) with dedicated filtered feeds.
- [ ] **Incognito Mode**: One-click topbar toggle to browse, search, and watch without recording local history, search history, or sending watchtime pings to YouTube.
- [ ] **Content Filters & Blocklist**: Global toggle to hide Shorts, filter videos by title keywords (spoiler filter), and block specific channels across Home, Search, and Up Next.
- [ ] **Backup & Import/Export Data**: Export and import Subscriptions (OPML / YouTube Takeout / FreeTube / NewPipe), Watch Later, History, and Settings as portable JSON.

### Phase 12 — Power-User Audio/Video Tools & Localization
- [ ] **Custom Multi-Band Equalizer & Volume Boost (up to 200%)**: Interactive multi-band EQ sliders alongside presets plus safe audio gain boost for quiet videos and podcasts.
- [ ] **A-B Loop Clip Exporter (`ffmpeg`) & Video Bookmarks**: Export marked A-B loop ranges directly to local `.mp4` / `.gif` clips via `ffmpeg`, plus timestamped video bookmarks/notes.
- [ ] **External Player Handoff & LAN Cast**: Launch the active stream in external `mpv` / `VLC` or cast to DLNA/smart TVs on the local network.
- [ ] **Multi-Language UI (`i18n`) & Theme Presets**: JSON-based UI localization (starting with English & Bahasa Indonesia) plus OLED Pure Black, Light Mode, and custom accent color presets.

### Phase 13 — Batch Downloads, Packaging & Cross-Platform
- [ ] **Download Queue & Batch Playlist Downloads**: Multi-item `yt-dlp` download queue with pause/cancel/retry controls, full-playlist batch downloads, and `--embed-subs` / `--embed-thumbnail` toggles.
- [ ] **Self-Updater & Windows Installer**: GitHub Releases version checker inside Settings with one-click portable update, plus optional Inno Setup / MSIX Windows installer generation in CI.
- [ ] **Zero-Copy 4K60 HDR Tuning & Cross-Platform CI (Linux / macOS)**: Explore `d3d11va` zero-copy/HDR tone-mapping improvements and expand `.github/workflows/ci.yml` to verify builds, `souvlaki` MPRIS / Now Playing, keyring backends, and `libmpv` discovery across `ubuntu-latest` and `macos-latest`.

---

## Notes for Starting a New Chat

- Run tests & release builds from the workspace root:
  ```powershell
  cargo test --locked
  cargo build --release
  ```
- First suggested prompt for a new chat:
  > *"Baca `ROADMAP.md` di repo `yt-rust`, lalu kita kerjakan Phase 11 (Subscription Folders, Incognito Mode, Content Filters & Blocklist, atau Import/Export Data)."*
