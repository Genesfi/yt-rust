# Contributing to yt-rust

Thank you for your interest in contributing to **yt-rust**! Contributions of all kinds — bug fixes, InnerTube parser improvements, UI polish, documentation, and roadmap features — are very welcome.

## Finding Something to Work On & When to Open an Issue

- Check [ROADMAP.md](ROADMAP.md) and [android/ROADMAP.md](android/ROADMAP.md) for the few remaining items (most of Phases 1–14 are complete; each open item is tagged by area and scoped for 1 PR = 1 change).
- Want to add a UI translation? See [TRANSLATING.md](TRANSLATING.md) — adding a language takes a single `assets/locales/<code>.json` file with zero Rust changes.
- **No Issue needed for direct fixes & small PRs**: If you are fixing a bug, adding/updating a translation, polishing UI, or making small improvements, **open a Pull Request directly** instead of opening an Issue first (just glance at open PRs so work isn't duplicated).
- **When to open an Issue**: Open an Issue when **reporting a bug you encountered as a user** (without a fix ready yet), or when **proposing a large feature / new architectural direction** that needs design discussion before implementation.

## Development Setup

### Prerequisites
- [Rust toolchain](https://rustup.rs/) (edition 2024, `stable`)
- **Windows**: WebView2 Runtime (pre-installed on Windows 10/11, used for Google sign-in)
- **Linux**: `pkg-config`, `libssl-dev`, `libdbus-1-dev`, `libgtk-3-dev`, `libwebkit2gtk-4.1-dev` to build (Debian/Ubuntu names; on Arch: `openssl dbus gtk3 webkit2gtk-4.1`), plus `mpv` / `libmpv2` and `yt-dlp` at runtime. A Secret Service provider (KWallet or gnome-keyring) is needed for stored credentials.
- **macOS**: Install `mpv` via Homebrew (`brew install mpv`). Prebuilt `.dmg` and `.tar.gz` artifacts are published in CI.
- **`libmpv-2.dll`**: Either let the app download it from **Settings -> Download libmpv-2.dll automatically**, or place `libmpv-2.dll` next to your built binary / in `%LOCALAPPDATA%\yt-rust\yt-rust\`.
- **Optional**: `ffmpeg` + `node` (or let the app auto-fetch `yt-dlp` / QuickJS `qjs`) for fallback streams and MP4/M4A merging.

### Building & Testing

```powershell
# Run all unit tests
cargo test --locked

# Build debug / release binary
cargo build
cargo build --release
```

If you are working in an offline environment once crates are cached:

```powershell
cargo test --offline
cargo build --release --offline
```

## Project Architecture & Conventions

- `crates/yt-core/` — Shared pure-Rust engine: `innertube/`, `jsc.rs` (EJS solver), `botguard.rs`, `tv_challenge.rs`, `proxy.rs` (`StreamProxy`), `auth.rs`, `sponsorblock.rs`, `region.rs`, `i18n.rs`, `model.rs`, `autocut.rs`, and `ai_cut.rs`.
- `crates/yt-core-ffi/` — UniFFI Rust-to-Kotlin bridge (`libyt_core_ffi.so`) exposing `yt-core` to Android.
- `android/` — Native Android client (Kotlin, Jetpack Compose, Media3 ExoPlayer, background `MediaSessionService`, PiP, WebView sign-in & PO Token bridge).
- `src/main.rs` — Desktop `eframe` OpenGL (`Glow`) bootstrap, `--login` / `--potoken` subprocess dispatch, crash/panic logging.
- `src/ui/` — Modular desktop UI built with `egui`:
  - `mod.rs` / `state.rs` / `tabs.rs` / `playback.rs` / `responses.rs` / `shortcuts.rs` — `YtApp` state, multi-tab player management (up to 8 tabs), shortcuts, stream health/recovery, backend event drain, OS media sync.
  - `topbar.rs` / `sidebar.rs` — Chrome navigation, region-aware autocomplete search bar, collapsible sidebar.
  - `pages/` — Home, Subscriptions & Channel Groups, Channel (Home shelves & Posts), Playlists, Search, Downloads, and responsive Settings (`settings.rs`, `settings_ai.rs`, `settings_backup.rs`, `settings_about.rs`).
  - `watch/` — OpenGL `libmpv` video surface, overlay controls & Settings submenus, heatmap + Jump ahead, Live DVR seekbar, Stats for Nerds, mini-player & drag-reorderable queue drawer, Windows PiP, Shorts reel, transcripts, comments/replies, and fullscreen toggleable Live Chat.
- `src/backend/` — Async Tokio runtime actor (`mod.rs`, `types.rs`, `cache.rs`, `background.rs`, `watch.rs`, `media.rs`), 3.5h watch/hover prefetch cache, Shorts preloading, download progress streaming, watchtime history reporting.
- `src/mpv.rs` — Event-driven async `libmpv` loader (`libloading`, `mpv_observe_property`), FBO render context with stale-frame gating, `loudnessDb`/EQ chains, `AspectMode`, and Windows keep-display-awake.
- `src/win_shell.rs` — System Tray, Taskbar `ITaskbarList3` buttons, `IMMNotificationClient` audio watcher, multi-monitor PiP geometry recovery (`WM_DISPLAYCHANGE`), and DWM Acrylic/Mica.
- `src/os_media.rs` — Windows SMTC & Linux MPRIS media key integration via `souvlaki`.

### Code & UI Guidelines
1. **Zero Unicode emojis in app UI** — Always use bundled `lucide.ttf` glyphs (`theme::icon::*`) or custom vector painters in `src/theme.rs`, centered via `theme::draw_icon_centered`.
2. **Keep UI non-blocking** — All HTTP calls, `yt-dlp` invocations, and disk I/O belong in `src/backend.rs` (or background Tokio tasks) sending `Response` variants back and calling `wake()`.
3. **Avoid duplicated logic** — Reuse helpers in `src/theme.rs`, `src/ui/cards.rs`, and `src/innertube.rs` rather than copy-pasting UI widgets or JSON walkers.
4. **Tests & warnings** — Keep `cargo test --locked` passing and avoid introducing new compiler warnings (`cargo check` / `cargo clippy`).

### Commit Message Convention

Use **descriptive area-prefixed commits** so git history immediately explains *which part of the app* changed, instead of generic `feat:` / `fix:` prefixes:

```text
<Area>: <concise summary of the change>
```

Common areas:
- `Playback:` — player controls, Audio-Only mode, subtitles, quality/ABR, PiP, audio devices
- `Video:` — `libmpv` rendering, hardware decoding, Ambilight, codec/stream handling
- `Shorts:` — Shorts shelves, vertical reel viewer, Shorts feed/recommendation algorithm
- `Memory:` — RAM/VRAM budgets, `StreamProxy` caching, image/texture eviction, cleanup fixes
- `UI:` — layout, themes, sidebar, topbar, modals, Settings, keyboard shortcuts
- `i18n:` — translations in `assets/locales/*.json` or localization engine improvements
- `Feed:` / `Search:` / `Channel:` / `Auth:` — InnerTube feeds, search filters, account/PO Token flows
- `Docs:` — README, roadmap, and contributor documentation

Examples:
- `Shorts: add For You algorithm vs Subscribed feed mode toggle`
- `Playback: switch Audio-Only mode to headless libmpv and trim idle RAM`
- `Video: cap software decoder threads and fix retired GL cleanup leak`
- `Docs: document Audio-Only headless mode and commit guidelines`

For larger commits touching two closely related areas, combine them cleanly (e.g. `Playback & Shorts: ...`) and group details under area headings in the commit body.

## Pull Request Checklist

1. **One PR = One Change** — Keep every Pull Request strictly scoped to a single bug fix, feature, or refactor. Do not bundle unrelated fixes, formatting sweeps, or multiple separate topics in one PR; split them into separate PRs so each change is easy to review, test, and revert independently.
2. Create a focused branch named after the area you're changing (`playback/...`, `shorts/...`, `video/...`, `ui/...`, `docs/...`) from `main`.
3. Follow the area-prefixed commit message convention above (`Shorts:`, `Video:`, `Playback:`, `Memory:`, `UI:`, etc.).
4. Add unit tests for new parsers, range logic, or pure state helpers.
5. Verify `cargo test --workspace --locked` and `cargo check --all-targets` pass cleanly.
6. For UI changes, attach a brief before/after screenshot in the PR description.

## License

By contributing to **yt-rust**, you agree that your contributions will be licensed under the project's **GNU General Public License v3.0 or later (`GPL-3.0-or-later`)** — see [LICENSE](LICENSE).
