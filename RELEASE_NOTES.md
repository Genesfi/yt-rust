# Release Notes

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
