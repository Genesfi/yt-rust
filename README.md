<div align="center">

<img src="assets/logo.png" alt="yt-rust logo" width="84" />

# yt-rust

**A fast, lightweight native desktop YouTube client built in Rust**  
Powered by [`eframe`](https://crates.io/crates/eframe) / [`egui`](https://crates.io/crates/egui) OpenGL, hardware-accelerated [`libmpv`](https://mpv.io/), and Windows-native shell & DWM integration.

[![Rust 2024](https://img.shields.io/badge/Rust-2024%20Edition-orange.svg?logo=rust)](https://www.rust-lang.org/)
[![Platform Windows](https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011-0078D4.svg?logo=windows)](https://github.com)
[![GUI egui](https://img.shields.io/badge/GUI-eframe%20%2F%20egui-3EA6FF.svg)](https://crates.io/crates/egui)
[![Media libmpv](https://img.shields.io/badge/Player-libmpv%20OpenGL-FF0033.svg)](https://mpv.io/)
[![RAM Footprint](https://img.shields.io/badge/RAM-~200--300%20MB%20(1--2%20tabs)-2EA043.svg)](#key-features)
[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg)](LICENSE)

</div>

<p align="center">
  <img src="assets/screenshots/watch-ambilight.jpg" alt="yt-rust Watch Player with Live Video Ambilight" width="94%" />
</p>

---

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
- **Community Integrations & Offline Downloads**: Optional **SponsorBlock** auto-skip per category, **DeArrow** title/thumbnail replacement, **Return YouTube Dislike** counts, and a built-in `yt-dlp` Downloads manager with live progress and offline playback.

---

## Project Architecture

| Module | Purpose |
| :--- | :--- |
| `src/main.rs` | Application entry point, `--login` / `--potoken` subprocess dispatch, `eframe` OpenGL (`Glow`) & transparent backdrop setup, crash diagnostics |
| `src/diag.rs` | Rotating file + stderr logger (`app.log`) and background UI/GL hang watchdog (`hang.log`) |
| `src/ui/` | Modular UI (`mod.rs`, `topbar.rs`, `sidebar.rs`, `cards.rs`, `pages.rs`, `watch.rs`) covering pages, multi-tab player (up to 8 tabs), YouTube-style Settings submenus, heatmap/Jump ahead, smart Windows PiP, Sleep Timer, and responsive Settings |
| `src/innertube.rs` | InnerTube API client and parsers for feeds, watch/HLS (`144p–4K` + iOS Kids fallback), Most Replayed heatmaps, Shorts, channels, community posts, playlists, comments, transcripts, live chat, captions, and notifications |
| `src/backend.rs` | Async Tokio worker managing API requests, 3.5h watch/hover prefetch cache, Shorts 2-ahead prefetching, PO Token lifecycle, blurred ambient art generation, avatar/thumb disk cache, and watchtime reporting |
| `src/potoken.rs` | On-demand BotGuard PO Token minter in an isolated hidden WebView2 (`tao` + `wry`) child process |
| `src/mpv.rs` | Event-driven async `libmpv-2.dll` loader (`mpv_observe_property`), tabbed OpenGL FBO renderers with stale-frame suppression, GPU Video Ambilight sampling, `loudnessDb`/EQ filters, `AspectMode`, keep-display-awake, and auto-downloader |
| `src/audio_viz.rs` | Windows WASAPI loopback audio capture and pure-Rust FFT spectrum/wave analyzer for Audio-Only mode |
| `src/proxy.rs` | Multi-worker localhost HTTP byte-range prefetch proxy, single-variant HLS filter, Shorts opening-segment preloader, and IPv4/IPv6 family pinning |
| `src/ytdlp.rs` | `yt-dlp` fallback resolver with PO Token extractor args and offline media downloader |
| `src/win_shell.rs` | Windows Tray icon, Taskbar `ITaskbarList3` preview buttons, `IMMNotificationClient` audio output watcher, multi-monitor PiP display recovery (`WM_DISPLAYCHANGE` + `EnumDisplayMonitors`), and DWM Acrylic/Mica integration |
| `src/os_media.rs` | Windows SMTC media session & hardware media key handling (`souvlaki`) |
| `src/auth.rs` & `src/login.rs` | Embedded WebView2 Google OAuth cookie capture & `SAPISIDHASH` request signing |
| `src/sponsorblock.rs` | SponsorBlock segment skip, DeArrow branding, and Return YouTube Dislike lookups |
| `src/images.rs` | Pooled HTTP image loader, bounded GPU texture cache with oversized thumbnail downscaling, and disk caching |
| `src/i18n.rs` | Runtime multi-language localization (`en` / `id` + contributor `assets/locales/*.json` auto-discovery and `<data_dir>/locales/` live reload) |
| `src/model.rs` & `src/theme.rs` | Data models, theme palette, translucent/acrylic surface helpers, bundled fonts, and crisp procedural/supersampled icons |
| `build.rs` | Locale auto-discovery codegen (`assets/locales/*.json`) and Windows `.rc` icon resource & SegmentHeap manifest embedding (`winresource`) |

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
