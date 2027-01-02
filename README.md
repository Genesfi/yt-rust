<div align="center">

<img src="assets/logo.png" alt="yt-rust logo" width="84" />

# yt-rust

**A fast, lightweight native desktop & mobile YouTube client powered by Rust**  
Desktop powered by [`eframe`](https://crates.io/crates/eframe) / [`egui`](https://crates.io/crates/egui) OpenGL and [`libmpv`](https://mpv.io/) (Windows, macOS, Linux); Android powered by Kotlin + Jetpack Compose + Media3 ExoPlayer sharing the same pure-Rust `yt-core` engine.

[![Rust 2024](https://img.shields.io/badge/Rust-2024%20Edition-orange.svg?logo=rust)](https://www.rust-lang.org/)
[![Platform Desktop](https://img.shields.io/badge/Desktop-Windows%20%7C%20macOS%20%7C%20Linux-0078D4.svg?logo=windows)](https://github.com)
[![Platform Android](https://img.shields.io/badge/Android-0.1.1-3DDC84.svg?logo=android)](android/README.md)
[![GUI egui](https://img.shields.io/badge/GUI-eframe%20%2F%20egui-3EA6FF.svg)](https://crates.io/crates/egui)
[![Media libmpv](https://img.shields.io/badge/Player-libmpv%20OpenGL-FF0033.svg)](https://mpv.io/)
[![RAM Footprint](https://img.shields.io/badge/RAM-~200--300%20MB%20(1--2%20tabs)-2EA043.svg)](#key-features)
[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg)](LICENSE)

</div>

<p align="center">
  <img src="assets/screenshots/watch-ambilight.jpg" alt="yt-rust Watch Player with Live Video Ambilight" width="94%" />
</p>

---

[Privacy Policy](docs/privacy.md)

## Screenshots

### Highlights

| Transcript, Auto-Cut & AI Cut | Audio-Only Mode & Spectrum Visualizer |
| :---: | :---: |
| ![Transcript, Auto-Cut and AI Cut](assets/screenshots/transcript-ai-cut.jpg) | ![Audio-Only Mode and Radial Ring Visualizer](assets/screenshots/audio-visualizer.jpg) |

| Playlist Detail 2-Column Hero | Vertical YouTube Shorts Reel & Comments |
| :---: | :---: |
| ![Playlist Detail 2-Column Hero Layout](assets/screenshots/playlists-hero.jpg) | ![Vertical YouTube Shorts Reel and Comments](assets/screenshots/shorts-reel.jpg) |

### Player Settings & Live Chat

<p align="center">
  <img src="assets/screenshots/player-settings.jpg" alt="Player Settings Popover" height="360" />
  &nbsp;&nbsp;
  <img src="assets/screenshots/live-chat.jpg" alt="Interactive Live Chat and Custom Emoji Picker" height="360" />
</p>

<details>
<summary><strong>More screenshots</strong> (Home &amp; Mini-Player, Settings Appearance, Health &amp; Diagnostics &amp; Floating PiP)</summary>
<br />

| Home Feed, Multi-Tab & In-App Mini-Player | Borderless Windows Floating PiP |
| :---: | :---: |
| ![Home Feed, Multi-Tab and Mini-Player](assets/screenshots/home-mini-player.jpg) | ![Borderless Windows Floating PiP](assets/screenshots/windows-floating-pip.jpg) |

| Appearance & Ambilight Settings | Health & Diagnostics Panel |
| :---: | :---: |
| ![Appearance Settings](assets/screenshots/settings-appearance.jpg) | ![Health and Diagnostics Panel](assets/screenshots/settings-diagnostics.jpg) |

</details>

---

## Key Features

### Lightweight Performance & Memory Footprint
- **~200–300 MB Typical Working Set (1–2 Tabs)**: Native Rust/`egui` + event-driven async `libmpv` architecture without an embedded Chromium/Electron browser — keeping normal 1–2 tab playback and Shorts around ~200–300 MB Working Set (and ~235 MB avg / ~530 MB peak Working Set even under heavier 5-tab multi-tabbing, trimming back down to ~100–170 MB when idle or switching tabs) via lazy `libmpv` initialization, automatic `vid=no` decoder suspension when minimized/hidden in tray, in background tabs, or while watching Shorts (audio continues cleanly), bounded decoder/demuxer/proxy/texture budgets (`4 MiB` Shorts demuxer + `demuxer-cache-dir` disk spill, `10 MiB` proxy cache, `14 MiB` / `6 MiB` nav-trimmed texture cache), oversized thumbnail downscaling, and automatic OS working-set trimming.

#### Real-World Resource Benchmark (Windows, `v0.3.9`)
- **Date:** 2027-01-01 01:14 (elapsed: **7291.7s**, **2149** samples; target interval **2s**, effective avg **~3.4s** including WMI/PDH query overhead)
- **Binary:** `yt-rust-v0.3.9-windows-x86_64` (`0.3.9`)
- **System:** 12th Gen Intel(R) Core(TM) i5-12500H (16 logical cores) · 39.7 GB RAM · Microsoft Windows 11 Home Single Language

| Metric | Min | Avg | P95 | Peak |
| :--- | ---: | ---: | ---: | ---: |
| **Main Private Working Set** *(Task Manager)* | 35.1 MB | 231 MB | 288 MB | 411 MB |
| **Main Working Set** *(incl. shared DLLs)* | 48 MB | 280.7 MB | 337.6 MB | 545.8 MB |
| **Main Private Bytes** *(Commit)* | 614.1 MB | 788 MB | 1036.1 MB | 1383.5 MB |
| **Process Tree Private Working Set** *(incl. helpers/WebView2)* | 35.1 MB | 231 MB | 288 MB | 411 MB |
| **Process Tree Working Set** *(incl. helpers/WebView2)* | 44.3 MB | 280.4 MB | 337.7 MB | 504.2 MB |
| **Process Tree Private Bytes** *(Commit)* | 615.6 MB | 787.8 MB | 1036.1 MB | 1304.8 MB |
| **Main / Process Tree CPU** *(normalized to all cores)* | 0% | 1.2% | 3.5% | 8.6% |
| **GPU 3D Engine** *(best-effort)* | 0% | —* | 9.1% | —* |
| **Threads (main)** | 82 | 89.5 | 130 | 190 |
| **Handles (main)** | 1125 | 1198.1 | 1516 | 2002 |

- **Video Playback Breakdown:** `1280x720@24.00` (**83.3%**, 1791 samples) · `1920x1080@60.00` (**16.7%**, 358 samples)
- **Hardware Decoder (`hwdec`):** `d3d11va`
- **Render Frame Time (CPU wait+work):** avg **1.2 ms** · peak **2.4 ms**
- **Demuxer Buffer:** avg **185.8 s** · peak **336.2 s**

<sub>* **Private Working Set (PWS)** matches Windows Task Manager *Processes → Memory*; **Working Set (WS)** adds shared DLL/mapped pages; **Private Bytes (Commit)** measures committed private memory (not directly comparable to PWS). `Main` and `Process Tree` WS/Private Bytes were read from two separate `Get-Process` snapshots inside each loop iteration, so transient spikes/trims can cause `Tree` WS/Commit peaks (504.2 / 1304.8 MB) to sit slightly below `Main` peaks (545.8 / 1383.5 MB); PWS came from a single PDH snapshot so both rows match identically. Raw Windows PDH GPU 3D avg/peak counters hit a counter-overflow spike during this run and are omitted above (P95 remained `9.1%`).</sub>

### Multi-Tab Player, Mini-Player & Smart Playback
- **Up to 8 Concurrent Player Tabs**: Open multiple videos across a scrollable tab strip (`+ New Tab` or middle-click any video card), control play/pause or mute on background tabs, middle-click or click `×` to close tabs, and switch tabs instantaneously while hidden tabs automatically release video decoder RAM (`vid=no`) and empty tabs consume 0 MB `libmpv` RAM.
- **Session Resume**: Crash-safe persistence (`last_watch.json`) restores watched tabs at their exact timestamps on startup or via clickable Home **Continue watching** cards.
- **YouTube-Style In-App Mini-Player & Queue**: Corner-snapping PiP with on-hover overlay controls (Expand, Close `X`, Play/Pause, Next, timestamp pill, active Tab badge), seekbar scrubbing, Windows PiP pop-out, and an expandable **Up next** Queue drawer that auto-lifts when opened and snaps back down when closed.
- **Hover Video Preview & Metadata Prefetch**: Muted auto-playing card previews on Home, Channel, Subscriptions, and Search grids (configurable quality or Off, with mute toggle, full-title hover tooltips, automatic idle GPU teardown, and background watch metadata prefetching into a 3.5-hour cache for near-instant opens).
- **Event-Driven 144p–4K OpenGL Playback (`libmpv`)**: Automatic first-run `libmpv-2.dll` downloader (`shinchiro/mpv-winbuild-cmake`), event-driven `mpv_observe_property` + async commands, automatic frozen-GPU decoder detection with software fallback, Windows keep-display-awake (`SetThreadExecutionState`), full `2160p 4K` down to `144p` quality ladder with clean `4K` / `HD` badges and YouTube-style **Settings gear submenus** (`Audio only`, `Equalizer`, `Aspect ratio`, `Ambient mode`, `Audio track`, `Subtitles/CC`, `Playback speed`, `Quality`, `A-B Loop & Frame`, `Stats for Nerds`), **Most Replayed heatmap** curve above the seekbar + **`Jump ahead`** pill (jumps to upcoming peaks or skips SponsorBlock segments), **Hold-to-2x speed** (hold `Space` or mouse button), GPU **Aspect Ratio** cycling (`Z`: `Original` / `Fill` / `Stretch` / `Zoom 115%`), **Chapter** (`Ctrl+←`/`Ctrl+→`) & **Speed step** (`<`/`>`/`-`/`+`) shortcuts, clean minimal YouTube white loading ring & icon-only Play/Pause HUD pulse, anti-infinite-buffering stall guard + one-click/`F5` stream reload, live stream auto-rejoin, YouTube static `loudnessDb` gain + `loudnorm` + Equalizer (`Flat`, `Voice Clarity`, `Bass Boost`, `Music`), dual `.vtt` subtitles + auto-translate, interactive transcript panel (`.txt`/`.srt` export), automatic Windows audio output device switching (`IMMNotificationClient` + `ao-reload`), and auto-sized **Stats for Nerds** (`Ctrl+I`).
- **Headless Audio-Only Mode & Live Spectrum Visualizer (`src/audio_viz.rs`)**: Switching to Audio-Only retires the OpenGL video pipeline and runs a lightweight headless `libmpv` (`vo=null`, `vid=no`, 4 MiB cache) over the deep-dimmed video thumbnail (including Mini-Player and Windows PiP cover art) with a non-blocking top pill bar and an optional real-time WASAPI loopback FFT spectrum/wave visualizer (**Wave Bars**, **Horizon Wave**, **Aurora Wave**, **Neon Bars**, **Radial Ring**, **Retro LED**).
- **Bounded Parallel HTTP Range & Single-Variant HLS Proxy (`src/proxy.rs`)**: Multi-worker byte-range prefetching (`10 MiB` global cap) with latest-seek cursor prioritization, single-variant HLS master filtering (`/h/{id}.m3u8`), Shorts opening-segment byte preloader, IPv4/IPv6 family pinning (`ip_family_of_url`), 6-second `HTTP 403` fresh-URL grace window, and live session validation.
- **DVR Live Streams**: Pinned live-edge scrubber with `-MM:SS` rewind hover timestamps, clickable `● Live` resync badge, and automatic live stream rejoin on interruption.

### Shorts, Search Filters, Smart Windows PiP & Sleep Timer
- **Smooth YouTube Shorts Reel & Shelves**: Horizontal 9:16 **Shorts** shelves on Home and Search results, switchable **For You** vs **Subscribed** feed mode, center-locked rounded vertical **Shorts Reel** viewer (stays centered when opening Sidebar or Comments) with overlaid channel/subscribe header, aligned action rail with integrated Up/Down navigation arrows, right-docked Comments drawer on wide screens and a draggable Bottom Sheet in portrait/narrow windows, zero-old-frame-flash OpenGL transition (`file_loaded` + `fresh_frame_ready`), 2-ahead Shorts preloading, strict filtering against non-Short / `> 180s` videos, **Grid View**, Like/Dislike, Share, and Save.
- **Full YouTube Search & Filters**: Filter tabs (`All`, `Videos`, `Channels`, `Playlists`, `Live`), multi-column Search **Filters** drawer (Upload date, Type, Duration, Sort by), channel & playlist cards, separated Search Shorts shelf, and left-aligned search history + live autocomplete suggestions.
- **Smart Borderless Windows Floating PiP**: Pop any playing video out into a borderless, always-on-top Windows overlay with multi-edge/corner resizing (`224×126`–`960×540`), inline hover volume slider + scroll wheel volume, persistent position & size across sessions, automatic multi-monitor recovery (`WM_DISPLAYCHANGE` + `EnumDisplayMonitors` relocates PiP if a secondary monitor is unplugged), and double-click / `Esc` to restore.
- **Sleep Timer with Audio Fade-Out**: Segmented `HH : MM : SS` picker (`^`/`v` arrows, mouse wheel, vertical hold-drag scrubbing, and per-segment typing) plus presets (**Off**, **10 min**–**60 min**, **End of video**) and optional smooth final-10s volume fade-out before pausing.
- **On-Demand BotGuard PO Token (`src/potoken.rs`) & Kids Fallback**: Hidden WebView2 (`tao` + `wry`) PO Token minter with **Auto (When blocked)** / **Always On** / **Off** modes (0 MB idle overhead) plus `PlayerClient::Ios` fallback for YouTube Kids videos.

### Native Desktop Polish & Themes
- **Windows 11 Window Materials (`DwmSetWindowAttribute`)**: Live-switchable **Solid Dark**, **Acrylic**, **Mica**, and **Mica Alt** translucent surfaces across the shell without restarting.
- **Live Video Ambilight & Ambient Backdrop**: Choose **Video Ambilight (Live)** (real-time GPU frame-sampled perimeter glow & backdrop synced to playing video frames), **Soft Blur**, **Tiled Repeat**, or **Off** with adjustable intensity (`5%–70%`) and optional smooth glow around the player.
- **Responsive Searchable Settings**: Elevated icon-badged category sidebar & group cards (`General`, `Account`, `Playback`, `AI & Auto-Cut`, `Appearance`, `Engine & Downloads`, `Connections`, `Privacy`, `Backup & Data`, `Shortcuts`, `Diagnostics`, `About`), multi-language UI (`i18n`: English, Bahasa Indonesia, plus contributor-friendly single-JSON locales & live `<data_dir>/locales/` preview), instant global **and per-group** search filtering, subtle auto-fading scrollbars, and fluid vertical row stacking on narrow windows (`< 500px`).
- **OS & Hardware Integration**: Windows SMTC media flyout & hardware media keys (`src/os_media.rs`), Windows System Tray (`Close`/`Minimize to tray`), Taskbar thumbnail transport controls (`ITaskbarList3`), customizable global/player shortcuts, and mouse `XButton1` / `XButton2` navigation.

### Google Account, Comments, Live Chat & Downloads
- **Embedded WebView2 Sign-In**: Secure Google authentication stored in Windows Credential Manager (`keyring`) with automatic cookie rotation.
- **Synced Library & Feeds**: Two-way Watch History (`FEhistory` + `videostats`), personalized Home topic chips & YouTube Mix radio cards, Subscriptions filters (`All` / `Unwatched` / `Live`), Trending, Playlists, **Save to Playlist** modal, Channel pages (`Home` / `Videos` / `Shorts` / `Live` / `Podcasts` / `Playlists`, `Latest` / `Popular` / `Oldest` sort chips, sticky full-width tab bar, `Play All` / `Shuffle`, and in-channel search), thumbnail `Members only` badges, drag-to-scroll pill bars, and bell notifications (`All` / `Live` / `Videos` filters + right-click video context menu).
- **Interactive Engagement & Queue**: Top/Newest comments with expandable replies, clickable `MM:SS` / `H:MM:SS` timestamps across descriptions/comments/replies, comment posting, polished live & replay **Live Chat** (resizable splitter, `Top chat` / `Live chat` view selector, green channel member names & custom member/mod/owner badges, full searchable categorized emoji picker, inline emoji icons inside the multiline 200-char composer, fast 1–1.8s polling & instant send echo), persistent drag-reorderable Play Queue, and **Save Queue as Playlist**.
- **Community Integrations & Offline Downloads**: Optional **SponsorBlock** auto-skip per category, **DeArrow** title/thumbnail replacement, **Return YouTube Dislike** counts, and a built-in `yt-dlp` multi-batch Downloads manager with size estimation, format/resolution picker, live progress, pause/resume/cancel, and offline playback.

---

## Android Edition (`v0.1.1` — Official Release)

> **Status:** Official `v0.1.1` release for `arm64-v8a` and `x86_64` (Android 8.0+). Core playback, feeds, Shorts, comments with custom emojis, auth, background audio, PiP, in-app updater, SponsorBlock/DeArrow, Live Chat, and AI / Auto-Cut are ready for daily use.

- **Shared Pure-Rust Core**: Uses the same `crates/yt-core` InnerTube, EJS solver, BotGuard/PO Token, SponsorBlock, DeArrow, proxy, and auth engine via [UniFFI](crates/yt-core-ffi/Cargo.toml).
- **Native Jetpack Compose & Media3 ExoPlayer**: Home, Search, Subscriptions, Channels, Library/History (with pull-to-refresh & resume position), Bell Notifications, swipe-to-miniplayer, adaptive tablet layout, and full-screen vertical Shorts reel.
- **Auth & Playback Security**: In-app Google WebView sign-in backed by Android Keystore, on-demand BotGuard PO Token minting, and TV OAuth linking.
- **Player & Extras**: Background `MediaSessionService` playback with gapless autoplay & audio-only hot-swap, Picture-in-Picture (PiP), Sleep Timer, deep links, CC & auto-translate, Most Replayed heatmap, chapters, transcripts, Live Chat & Replay, SponsorBlock/DeArrow, AI / Auto-Cut, and in-app GitHub Releases updater (Stable / Beta).

See [android/README.md](android/README.md) for setup details and [android/ROADMAP.md](android/ROADMAP.md) for completed milestones and upcoming enhancements (offline downloads, full i18n/theme parity).

---

## Project Architecture

| Module | Purpose |
| :--- | :--- |
| `crates/yt-core/` | Shared pure-Rust engine: `innertube/`, `jsc.rs` (EJS solver), `botguard.rs`, `tv_challenge.rs`, `proxy.rs`, `auth.rs`, `sponsorblock.rs`, `i18n.rs`, `region.rs`, `model.rs`, `autocut.rs`, and `ai_cut.rs` |
| `crates/yt-core-ffi/` | UniFFI Rust-to-Kotlin bridge (`libyt_core_ffi.so`) exposing `yt-core` to Android |
| `android/` | Native Android client (Kotlin, Jetpack Compose, Media3 ExoPlayer, background `MediaSessionService`, PiP, WebView sign-in & PO Token bridge) |
| `src/main.rs` | Desktop entry point, `--login` / `--potoken` subprocess dispatch, `eframe` OpenGL (`Glow`) & transparent backdrop setup, crash diagnostics |
| `src/diag.rs` | Rotating file + stderr logger (`app.log`) and background UI/GL hang watchdog (`hang.log`) |
| `src/ui/` | Modular desktop UI covering Home/Search/Subscriptions/Channel/Library/Queue/Downloads pages, multi-tab player (up to 8 tabs), Settings submenus, OLED/accent themes, heatmap, PiP, and Sleep Timer |
| `src/backend/` | Async Tokio worker managing API requests, watch/hover prefetch cache, Shorts prefetching, PO Token lifecycle, ambient art generation, disk cache, and watchtime reporting |
| `src/potoken.rs` & `src/login.rs` | Embedded WebView2 / WebKit Google sign-in & on-demand BotGuard PO Token minter in an isolated child process |
| `src/mpv.rs` | Event-driven async `libmpv` loader (`mpv_observe_property`), tabbed OpenGL FBO renderers, GPU Video Ambilight sampling, `loudnessDb`/EQ filters, `AspectMode`, and auto-downloader |
| `src/audio_viz.rs` | Windows WASAPI loopback audio capture and pure-Rust FFT spectrum/wave analyzer for Audio-Only mode |
| `src/ytdlp.rs` & `src/stt.rs` | `yt-dlp` fallback resolver, multi-batch offline media downloader, and audio-to-transcript STT integration (Gemini, Whisper API, Local Whisper) |
| `src/win_shell.rs` & `src/os_media.rs` | Windows Tray icon, Taskbar preview buttons, audio output watcher, multi-monitor PiP recovery, DWM Acrylic/Mica integration, and SMTC hardware media keys (`souvlaki`) |
| `src/images.rs` | Pooled HTTP image loader, bounded GPU texture cache with oversized thumbnail downscaling, and disk caching |
| `src/theme.rs`, `src/backup.rs`, `src/updater.rs` | Theme presets (OLED/custom accents/thumbnail-adaptive), settings/data backup import-export, and in-app updater |
| `build.rs` | Locale auto-discovery codegen (`assets/locales/*.json`) and Windows `.rc` icon resource & SegmentHeap manifest embedding (`winresource`) |

---

## Desktop playback controls

- Open **Equalizer** in the player gear or playback settings. Choose a preset and drag any of the five points up or down in 0.5 dB steps. The first edit switches to **Custom** and retains the preset’s frequencies. Double-click a point to return it to 0 dB. **Volume boost** applies across tabs from 100% to 200% with peak limiting. **Reset** restores the boost to 100%.
- For a recorded video, open **Bookmarks** in the player gear. Select **Add bookmark** to save the current second. Type a note beside the timestamp, select the time to jump back, or use × to delete it. Bookmarks stay on this device and are hidden in Incognito.

## Build & Run

Windows users can choose the per-user `*-windows-x86_64-setup.exe` installer or the portable executable or ZIP from [Releases](https://github.com/Genesfi/yt-rust/releases). The installer adds a Start menu shortcut.

### Desktop (Windows / macOS / Linux)
- [Rust toolchain](https://rustup.rs/) (**Edition 2024**)
- **Windows WebView2 Runtime** (pre-installed on Windows 10/11) or **WebKitGTK / GTK 3** on Linux — used for Google sign-in and optional on-demand BotGuard PO Token minting
- `libmpv` (`mpv` via Homebrew on macOS, `libmpv2` on Linux, or auto-downloaded inside **Settings › Downloads & Engine** on Windows)
- *Optional*: `ffmpeg` on `PATH` for muxing high-resolution video/audio downloads via `yt-dlp`

```bash
# Run workspace unit tests
cargo test --workspace --locked

# Build optimized desktop release binary
cargo build --release

# Launch release binary (Windows)
./target/release/yt-rust.exe
```

> **Tip:** On Windows, if `libmpv-2.dll` is not yet installed, open **Settings › Downloads & Engine** in the app and click **Download libmpv-2.dll** (or place `libmpv-2.dll` beside `yt-rust.exe`).

### Windows link handling (experimental)

1. Keep the EXE in a stable location. Under **Settings → General → Open YouTube links in YT-Rust**, choose the browser for other websites and click **Register and open Default apps**.
2. In Windows **Default apps**, choose **YT-Rust Links** for HTTP and HTTPS. This sends all external web links through this EXE. It forwards unsupported addresses directly to your selected browser. Video, Shorts, live, playlist and `/channel/UC…` links open in YT-Rust. Applications with their own browser may keep links inside the app.
3. For links already open in a browser, use **Copy bookmarklet** in the same settings section. Paste it into a new bookmark’s URL field and click the bookmark on a YouTube video. Approve the browser prompt if shown. You can use this after registration even if your browser remains the Windows default.
4. **Before moving or deleting this EXE**, switch both HTTP and HTTPS back to your browser in Windows, then click **Remove registration** in YT-Rust. Registration applies to the current Windows user.

### Portable Mode

Create a folder named `data` next to the executable and `yt-rust` keeps its settings, session files, caches, downloaded tools and WebView2 profiles there instead of the per-user application data folder. Without that folder nothing changes. Existing data is not moved automatically: copy the contents of the old data folder (on Windows `%LOCALAPPDATA%\yt-rust\yt-rust\data`) into the new one. Credentials held in the OS credential store stay on the machine.

### Android (`v0.1.1`)
Requires Android SDK 35, Android NDK, `cargo-ndk`, and Rust targets (`aarch64-linux-android`, `x86_64-linux-android`). See [android/README.md](android/README.md) for full details:

```powershell
# 1. Build Rust UniFFI shared libraries (.so) & Kotlin bindings
./android/scripts/build-rust.ps1

# 2. Build debug APK
cd android
./gradlew :app:assembleDebug
```

---

## Contributing

We welcome bug fixes, translations, UI improvements, and new features.

1. Read [CONTRIBUTING.md](CONTRIBUTING.md) for architecture notes, code style, commit format, and PR guidelines (**one PR = one focused change**).
2. Want to translate **yt-rust** into your language? Check [TRANSLATING.md](TRANSLATING.md) — you can test live without compiling and open a single-file PR adding `assets/locales/<code>.json`.
3. Create a topic branch named after the area you're working on (`playback/...`, `shorts/...`, `video/...`, `ui/...`, `docs/...`, `i18n/...`).
4. Use clear area-prefixed commit messages (e.g. `Playback: ...`, `Shorts: ...`, `Video: ...`, `Memory: ...`, `UI: ...`, `i18n: ...`) instead of generic `feat:`/`fix:` labels.
5. Make sure `cargo test --locked` and `cargo check --all-targets` pass cleanly before opening a Pull Request.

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

## Disclaimer & Legal Notice

> [!IMPORTANT]
> **`yt-rust` is an independent, unofficial open-source desktop client and is not affiliated with, endorsed by, or sponsored by YouTube or Google LLC.** All trademarks, service marks, and brand names (including "YouTube" and "Google") are the property of their respective owners.

- **No Hosted or Distributed Media:** `yt-rust` does not host, store, mirror, redistribute, or provide access to any copyrighted video, audio, or media files. It functions solely as a local desktop viewer and playback frontend that fetches publicly available streams directly from the user's own network connection.
- **No DRM or Paywall Bypass:** This project does not circumvent DRM (such as Widevine or PlayReady), paid subscriptions, or private access controls.
- **User Responsibility:** Users are solely responsible for ensuring their use of `yt-rust`—including optional local playback or personal offline archival features powered by external tools such as `yt-dlp`—complies with applicable local copyright laws and third-party Terms of Service.
- **Copyright & DMCA Inquiries:** As `yt-rust` contains no copyrighted media content and only provides open-source client software under `GPL-3.0-or-later`, any copyright or DMCA-related inquiries regarding this repository can be submitted via [GitHub Issues](https://github.com/Genesfi/yt-rust/issues) for prompt review.
- **Contributor & Maintainer Guidelines:** All contributions must be original work or permissively/GPL-compatible licensed code. Pull requests containing copyrighted media, proprietary keys/secrets, or DRM/paywall-bypass mechanisms are strictly prohibited and will be rejected. The software is provided `"AS IS"` without warranty of any kind under `GPL-3.0-or-later`, and maintainers/contributors are not liable for how third parties use or distribute the software.
