# Release Notes

## v0.3.5

### New Features & Improvements
- **Multi-Language UI (`i18n`), YouTube Content Location & Explore Hubs**: Added runtime UI localization (**English** & **Bahasa Indonesia**, plus live `<data_dir>/locales/` contributor preview), a searchable **YouTube Location (`gl`)** picker in **Settings › General** covering 109 countries/regions, locale-aware YouTube metadata & compact number formatting (e.g., `4K` → `4 rb`, `1.2M` → `1,2 jt`, `2mo ago` → `2 bulan yang lalu`), and replaced the retired Trending feed with regional **Explore** hubs (*All*, *Music*, *Gaming*, *Live*, *News*, *Sports*).
- **Theme Modes & Visual Polish**: Added **Follow System**, **Dark**, and **Light** themes with Windows 11 DWM sync, selectable gear app logos + brand text toggle, smooth translucent tab-bar overflow fade, draggable browser-style tab reordering with persistent tab order, theater-like side-by-side panels on narrow/1:1 watch windows, and compact icon-only queue header buttons when narrow.
- **Built-in Updater & Backup/Data**: Added **Settings › About & Updates** with GitHub release checking, update/restart modals, download progress, and Windows install-on-exit, plus **Backup & Import/Export Data** support.
- **Queue, Playlists & Live Chat**: Isolated per-tab queues with continuous numbering, preserved queue history, hover add-to-queue buttons, persistent per-tab volume & mute on session resume, Playlist Name sort & ascending/descending toggle, Channel Podcasts & Albums lockup parsing, and a floating **"Jump to latest"** pill in Live Chat.

### Bug Fixes & Memory
- **Memory & Leak Fixes**: Fixed mpv/OpenGL/PiP and stream-proxy leaks, added viewport culling for grid images, purged closed-tab data & idle HLS proxy buffers, and bounded/trimmed QuickJS working set RAM.
- **Playback & Network Stability**: Fixed long-VOD seek stalls (prefer VP9 + seeking spinner), increased mpv audio buffer to prevent seek dropouts, fixed live-stream seekbar jumping back to live edge, fixed hover video preview failing on re-hover after proxy cancellation, and added native transient DNS retries.

### Linux & Cross-Platform
- **First Official Linux AppImage Release**: Added automated `x86_64` `.AppImage` packaging (`yt-rust-v0.3.5-linux-x86_64.AppImage`) built on Ubuntu 22.04 alongside the `.tar.gz` archive, plus `rustls` TLS support.
- **Linux Runtime Note**: The AppImage uses host `libmpv` (`libmpv.so.2`), GTK 3, and WebKitGTK 4.1 (same as the tarball). Stock Ubuntu 22.04 only ships `libmpv1` (`libmpv.so.1`), so Ubuntu 22.04 users will need a newer `libmpv2` package for video playback.

### Thanks to Contributors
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
