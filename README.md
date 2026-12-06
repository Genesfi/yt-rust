<div align="center">

# yt-rust

**A fast, lightweight native Windows desktop YouTube client built in Rust**  
Powered by [`eframe`](https://crates.io/crates/eframe) / [`egui`](https://crates.io/crates/egui) OpenGL, hardware-accelerated [`libmpv`](https://mpv.io/), and Windows-native shell & DWM integration.

[![Rust 2024](https://img.shields.io/badge/Rust-2024%20Edition-orange.svg?logo=rust)](https://www.rust-lang.org/)
[![Platform Windows](https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011-0078D4.svg?logo=windows)](https://github.com)
[![GUI egui](https://img.shields.io/badge/GUI-eframe%20%2F%20egui-3EA6FF.svg)](https://crates.io/crates/egui)
[![Media libmpv](https://img.shields.io/badge/Player-libmpv%20OpenGL-FF0033.svg)](https://mpv.io/)
[![RAM Footprint](https://img.shields.io/badge/RAM-200--300%20MB%20Video-2EA043.svg)](#key-features)
[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg)](LICENSE)

</div>

---

## Screenshots

| 2-Tab Watch Player & Controls | Vertical YouTube Shorts Reel | Home Feed, 2 Tabs & In-App PiP |
| :---: | :---: | :---: |
| ![2-Tab Watch Player](assets/screenshots/two-tab-watch.jpg) | ![Vertical YouTube Shorts Reel](assets/screenshots/shorts-reel.jpg) | ![Home Feed, Dual Tabs & Floating PiP](assets/screenshots/home-shorts-tabs.jpg) |

| Expanded Sidebar & Subscriptions | Livestream & Interactive Live Chat | Comments Sort, Post & Replies |
| :---: | :---: | :---: |
| ![Watch Page with Expanded Sidebar](assets/screenshots/watch-sidebar.jpg) | ![Livestream and Live Chat](assets/screenshots/live-chat.jpg) | ![Comments Sort and Replies](assets/screenshots/comments-replies.png) |

| Search Filters, Channels & Shorts Shelf | Sticky Channel Tabs & Video Grid | Mini-Player Hover Controls & Queue |
| :---: | :---: | :---: |
| ![Search Filters, Channels and Shorts Shelf](assets/screenshots/search-filters-shorts.jpg) | ![Sticky Channel Tabs and Grid](assets/screenshots/channel-sticky-pip.jpg) | ![Mini-Player Hover Controls and Queue](assets/screenshots/mini-player-queue.jpg) |

| Live Video Ambilight & Drag Pills | Appearance, Spectrum & Floating PiP | Player Settings Popover |
| :---: | :---: | :---: |
| ![Live Video Ambilight and Up Next Chips](assets/screenshots/watch-ambilight.jpg) | ![Appearance Settings and Live Video Ambilight](assets/screenshots/settings-appearance.jpg) | ![Player Settings Popover](assets/screenshots/player-settings.png) |

---

## Key Features

### Lightweight Performance & Memory Footprint
- **~200–300 MB RAM during Video Playback (~400–500 MB in Shorts)**: Native Rust/`egui` + `libmpv` architecture without an embedded Chromium/Electron browser — keeping regular video playback around **200–300 MB RAM** and vertical **Shorts Reel** playback around **400–500 MB RAM** (and even lighter while browsing or in headless **Audio-Only** mode) via lazy `libmpv` initialization, bounded decoder/demuxer/proxy/texture budgets, oversized thumbnail downscaling, and automatic OS working-set trimming on teardown.

### Dual-Tab Player, Mini-Player & Smart Playback
- **Two Concurrent Player Tabs**: Open a second video directly in **Tab 2**, control play/pause or mute from the tab strip while browsing, and swap instantly between tabs without losing state.
- **2-Tab Session Resume**: Crash-safe persistence (`last_watch.json`) restores both active and background tabs at their exact timestamps on startup or via clickable Home **Continue watching** cards.
- **YouTube-Style In-App Mini-Player & Queue**: Corner-snapping PiP with on-hover overlay controls (Expand, Close `X`, Play/Pause, Next, timestamp pill), seekbar scrubbing, Windows PiP pop-out, and an expandable **Up next** Queue drawer that auto-lifts when opened and snaps back down when closed.
- **Hover Video Preview**: Muted auto-playing card previews on Home, Channel, Subscriptions, and Search grids (configurable quality or Off, with mute toggle and automatic idle GPU teardown).
- **Native 1080p–4K OpenGL Playback (`libmpv`)**: Automatic first-run `libmpv-2.dll` downloader (`shinchiro/mpv-winbuild-cmake`), lazy player startup (0 MB `libmpv`/GL RAM while browsing), auto-retiring idle Shorts & hover-preview players, selectable hardware decoding (`auto-copy` GPU / software fallback with bounded decoder threads & demuxer cache), codec/resolution picker (`H.264`, `VP9`, `AV1`), multi-audio track selection, playback speed (`0.5x–2.0x`), closed captions (`.vtt`) + secondary subtitle lane, chapters, storyboard seekbar previews, A-B loop & frame stepping, loudnorm + Equalizer (`Flat`, `Voice Clarity`, `Bass Boost`, `Music`), automatic Windows audio output device switching (`IMMNotificationClient` + `ao-reload`), **Stats for Nerds** (`Ctrl+I`), and GL-thread FBO/texture cleanup with OS working-set trimming.
- **Headless Audio-Only Mode & Live Spectrum Visualizer (`src/audio_viz.rs`)**: Switching to Audio-Only retires the OpenGL video pipeline and runs a lightweight headless `libmpv` (`vo=null`, `vid=no`, 4 MiB cache) over the deep-dimmed video thumbnail (including Mini-Player and Windows PiP cover art) with a non-blocking top pill bar and an optional real-time WASAPI loopback FFT spectrum/wave visualizer (**Wave Bars**, **Horizon Wave**, **Aurora Wave**, **Neon Bars**, **Radial Ring**, **Retro LED**).
- **Bounded Parallel HTTP Range Proxy (`src/proxy.rs`)**: Prevents single-connection throttling during 1080p+ and 4K adaptive streaming with instant latest-seek cursor prioritization, automatic stream cancellation on switch/stop, idle block eviction, and a 20 MB global RAM cap.
- **DVR Live Streams**: Pinned live-edge scrubber with `-MM:SS` rewind hover timestamps and clickable `● Live` resync badge.

### Shorts, Search Filters, Windows PiP & Sleep Timer
- **Polished YouTube Shorts Reel & Shelves**: Horizontal 9:16 **Shorts** shelves on Home and Search results, switchable **For You** (YouTube's evolving recommendation algorithm with seedless continuation & dynamic re-seeding) vs **Subscribed** feed mode directly in Shorts Reel, Grid View, and Settings, plus a center-locked rounded vertical **Shorts Reel** viewer (stays centered when opening Sidebar or Comments) with overlaid channel/subscribe header, aligned action rail, right-edge hover navigation arrows, smooth slide transitions with portrait thumbnail buffering preview, wheel debounce, single-pass quality selection, **Grid View**, Like/Dislike, Comments drawer, Share, and Save.
- **Full YouTube Search & Filters**: Filter tabs (`All`, `Videos`, `Channels`, `Playlists`, `Live`), multi-column Search **Filters** drawer (Upload date, Type, Duration, Sort by), channel & playlist cards, separated Search Shorts shelf, and left-aligned search history + live autocomplete suggestions.
- **Borderless Windows Floating PiP**: Pop any playing video out into a borderless, always-on-top Windows overlay showing only edge-to-edge video playback with hover-only minimal controls (drag anywhere to move, bottom-right resize handle, scroll wheel volume, double-click / `Esc` to restore).
- **Sleep Timer with Audio Fade-Out**: Segmented `HH : MM : SS` picker (`^`/`v` arrows, mouse wheel, vertical hold-drag scrubbing, and per-segment typing) plus presets (**Off**, **10 min**–**60 min**, **End of video**) and optional smooth final-10s volume fade-out before pausing.
- **On-Demand BotGuard PO Token (`src/potoken.rs`)**: Hidden WebView2 (`tao` + `wry`) PO Token minter with **Auto (When blocked)** / **Always On** / **Off** modes — spawns on demand with 0 MB idle overhead when normal clients succeed, and automatically injects `--extractor-args` PO tokens when `yt-dlp` fallback encounters bot checks or `403`.

### Native Desktop Polish & Themes
- **Windows 11 Window Materials (`DwmSetWindowAttribute`)**: Live-switchable **Solid Dark**, **Acrylic**, **Mica**, and **Mica Alt** translucent surfaces across the shell without restarting.
- **Live Video Ambilight & Ambient Backdrop**: Choose **Video Ambilight (Live)** (real-time GPU frame-sampled perimeter glow & backdrop synced to playing video frames), **Soft Blur**, **Tiled Repeat**, or **Off** with adjustable intensity (`5%–70%`) and optional smooth glow around the player.
- **Redesigned Searchable Settings**: Categorized sidebar (`Account`, `Playback`, `Appearance`, `Downloads & Engine`, `Connections`, `Keyboard shortcuts`) with instant global **and per-group** search filtering.
- **OS & Hardware Integration**: Windows SMTC media flyout & hardware media keys (`src/os_media.rs`), Windows System Tray (`Close`/`Minimize to tray`), Taskbar thumbnail transport controls (`ITaskbarList3`), customizable global/player shortcuts, and mouse `XButton1` / `XButton2` navigation.

### Google Account, Comments, Live Chat & Downloads
- **Embedded WebView2 Sign-In**: Secure Google authentication stored in Windows Credential Manager (`keyring`) with automatic cookie rotation.
- **Synced Library & Feeds**: Two-way Watch History (`FEhistory` + `videostats`), personalized Home topic chips & YouTube Mix radio cards, Subscriptions filters (`All` / `Unwatched` / `Live`), Trending, Playlists, **Save to Playlist** modal, Channel pages (`Home` / `Videos` / `Shorts` / `Live` / `Podcasts` / `Playlists`, `Latest` / `Popular` / `Oldest` sort chips, sticky full-width tab bar, `Play All` / `Shuffle`, and in-channel search), thumbnail `Members only` badges, drag-to-scroll pill bars, and bell notifications (`All` / `Live` / `Videos` filters + right-click video context menu).
- **Interactive Engagement & Queue**: Top/Newest comments with expandable replies, clickable `MM:SS` / `H:MM:SS` timestamps across descriptions/comments/replies, comment posting, live & replay **Live Chat** polling/sending with emotes, persistent drag-reorderable Play Queue, and **Save Queue as Playlist**.
- **Community Integrations & Offline Downloads**: Optional **SponsorBlock** auto-skip per category, **DeArrow** title/thumbnail replacement, **Return YouTube Dislike** counts, and a built-in `yt-dlp` Downloads manager with live progress and offline playback.

---

## Project Architecture

| Module | Purpose |
| :--- | :--- |
| `src/main.rs` | Application entry point, `--login` / `--potoken` subprocess dispatch, `eframe` OpenGL (`Glow`) & transparent backdrop setup, crash diagnostics |
| `src/ui/` | Modular UI (`mod.rs`, `topbar.rs`, `sidebar.rs`, `cards.rs`, `pages.rs`, `watch.rs`) covering pages, dual tabs, Windows PiP, Sleep Timer, and Settings |
| `src/innertube.rs` | InnerTube API client and parsers for feeds, watch/HLS, Shorts, channels, playlists, comments, live chat, captions, and notifications |
| `src/backend.rs` | Async Tokio worker managing API requests, PO Token lifecycle, blurred ambient art generation, avatar/thumb disk cache, and watchtime reporting |
| `src/potoken.rs` | On-demand BotGuard PO Token minter in an isolated hidden WebView2 (`tao` + `wry`) child process |
| `src/mpv.rs` | Dynamic `libmpv-2.dll` loader, dual/tabbed OpenGL FBO renderers, GPU Video Ambilight sampling, and auto-downloader |
| `src/audio_viz.rs` | Windows WASAPI loopback audio capture and pure-Rust FFT spectrum/wave analyzer for Audio-Only mode |
| `src/proxy.rs` | Multi-worker localhost HTTP byte-range prefetch proxy for smooth 1080p–4K playback |
| `src/ytdlp.rs` | `yt-dlp` fallback resolver with PO Token extractor args and offline media downloader |
| `src/win_shell.rs` | Windows Tray icon, Taskbar `ITaskbarList3` preview buttons, `IMMNotificationClient` audio output watcher, and DWM Acrylic/Mica integration |
| `src/os_media.rs` | Windows SMTC media session & hardware media key handling (`souvlaki`) |
| `src/auth.rs` & `src/login.rs` | Embedded WebView2 Google OAuth cookie capture & `SAPISIDHASH` request signing |
| `src/sponsorblock.rs` | SponsorBlock segment skip, DeArrow branding, and Return YouTube Dislike lookups |
| `src/images.rs` | Pooled HTTP image loader, bounded GPU texture cache with oversized thumbnail downscaling, and disk caching |
| `src/model.rs` & `src/theme.rs` | Data models, theme palette, translucent/acrylic surface helpers, bundled fonts, and crisp procedural/supersampled icons |
| `build.rs` | Windows `.rc` icon resource & SegmentHeap manifest embedding (`winresource`) |

---

## Build & Run

### Requirements
- [Rust toolchain](https://rustup.rs/) (**Edition 2024**)
- **Windows WebView2 Runtime** (pre-installed on Windows 10/11 — used for Google sign-in and optional on-demand BotGuard PO Token minting)
- *Optional*: `ffmpeg` on `PATH` for muxing high-resolution video/audio downloads via `yt-dlp`

```bash
# Run all unit tests
cargo test --locked

# Build optimized release binary
cargo build --release

# Launch release binary
./target/release/yt-rust.exe
```

> **Tip:** If `libmpv-2.dll` is not yet installed, open **Settings › Downloads & Engine** in the app and click **Download libmpv-2.dll** (or place `libmpv-2.dll` beside `yt-rust.exe`).

---

## Contributing

Contributions are welcome! Whether improving InnerTube resilience, polishing UI/UX, or tackling items in [ROADMAP.md](ROADMAP.md):

1. Read [CONTRIBUTING.md](CONTRIBUTING.md) for architecture notes, code style, commit format, and PR guidelines (**one PR = one focused change**).
2. Create a topic branch named after the area you're working on (`playback/...`, `shorts/...`, `video/...`, `ui/...`, `docs/...`).
3. Use clear area-prefixed commit messages (e.g. `Playback: ...`, `Shorts: ...`, `Video: ...`, `Memory: ...`, `UI: ...`) instead of generic `feat:`/`fix:` labels.
4. Make sure `cargo test --locked` and `cargo check --all-targets` pass cleanly before opening a Pull Request.

## License

`yt-rust` is licensed under the **GNU General Public License v3.0 or later (`GPL-3.0-or-later`)** — see [LICENSE](LICENSE) for the full text. Bundled third-party assets retain their respective licenses listed below.

## Credits & Acknowledgments

`yt-rust` builds upon the work of several open-source projects and community services:

- **Media & Stream Resolution**
  - [**yt-dlp**](https://github.com/yt-dlp/yt-dlp) & [**yt-dlp/ejs**](https://github.com/yt-dlp/ejs) — Fallback stream extraction, offline media downloads, and the bundled JS challenge solver (`assets/ejs/yt.solver.{lib,core}.min.js`).
  - [**mpv / libmpv**](https://mpv.io/) & [**shinchiro/mpv-winbuild-cmake**](https://github.com/shinchiro/mpv-winbuild-cmake) — Video/audio playback engine and prebuilt Windows `libmpv-2.dll` releases.
  - [**QuickJS**](https://bellard.org/quickjs/) / [**rquickjs**](https://github.com/DelSkayn/rquickjs) — Embedded JavaScript runtime used for in-process stream challenge solving.
- **GUI & Windows Integration**
  - [**egui / eframe**](https://github.com/emilk/egui) — Immediate-mode Rust GUI and OpenGL (`glow`) renderer.
  - [**wry**](https://github.com/tauri-apps/wry) & [**tao**](https://github.com/tauri-apps/tao) — Embedded WebView2 windowing for Google Sign-In and on-demand BotGuard PO Token minting.
  - [**souvlaki**](https://github.com/Sinono3/souvlaki) — Windows SMTC media controls and hardware media key integration.
- **Community APIs**
  - [**SponsorBlock**](https://sponsor.ajay.app/) & [**DeArrow**](https://dearrow.ajay.app/) — Crowdsourced segment skipping and de-clickbaited titles/thumbnails.
  - [**Return YouTube Dislike**](https://returnyoutubedislike.com/) — Community dislike count estimates.
- **Bundled Assets & Licenses**
  - [**Inter**](https://rsms.me/inter/) (SIL Open Font License 1.1) — `assets/fonts/LICENSE-inter.txt`
  - [**Lucide**](https://lucide.dev/) (ISC License) — `assets/fonts/LICENSE-lucide.txt`

> **Disclaimer:** `yt-rust` is an independent, unofficial open-source client and is not affiliated with, endorsed by, or sponsored by YouTube or Google LLC.
