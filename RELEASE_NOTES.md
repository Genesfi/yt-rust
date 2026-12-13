# Release Notes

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
