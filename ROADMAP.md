# yt-rust Roadmap

Repository: `https://github.com/Genesfi/yt-rust`  
Contribution guide: [CONTRIBUTING.md](CONTRIBUTING.md)

---

## Current Status (v0.3.x — Main Branch)

Phases 1–11 are complete (`96/96` unit tests passing via `cargo test --locked`, Windows + macOS release CI verified):

- **Playback Engine (`src/mpv.rs`, `src/proxy.rs`, `src/ytdlp.rs`, `src/potoken.rs`, `src/jsc.rs`, `src/audio_viz.rs`)**
  - Event-driven async `libmpv` loader (`libloading`, `mpv_observe_property`, `mpv_command_async`) with one-click in-app Windows `libmpv-2.dll` downloader (`shinchiro/mpv-winbuild-cmake`), macOS Homebrew `libmpv` lookup, OpenGL FBO rendering with stale-frame gating (`file_loaded` + `fresh_frame_ready`), frozen GPU decoder auto-fallback to software decode, Windows keep-display-awake (`SetThreadExecutionState`), `demuxer-cache-dir` disk spill, and automatic `vid=no` suspension for hidden/minimized/background/Shorts decoders.
  - **Multi-Tab Concurrent Playback (up to 8 Tabs)** with scrollable tab bar, lazy `libmpv` instantiation, middle-click close, background Play/Pause/Mute controls, crash-safe `last_watch.json` session resume, and Home **Continue watching** cards.
  - `hwdec=auto-copy` (or Software CPU toggle), pre-warmed in-process QuickJS cipher solver (`src/jsc.rs`) powering **`TVHTML5+jsc`**, **`WEB_SAFARI+jsc`**, and **`WEB+jsc`** fallbacks, on-demand hidden WebView2 BotGuard **PO Token** minter (`src/potoken.rs`), `PlayerClient::Ios` YouTube Kids fallback, HLS media-segment 403 preflight probing, anti-infinite-buffering stall recovery + manual reload (`F5`), live stream auto-rejoin, and `yt-dlp` last-resort fallback (`node` / QuickJS).
  - Localhost multi-worker `&range=` HTTP prefetch proxy (`StreamProxy`, `10 MiB` cap) with single-variant HLS master filtering (`/h/{id}.m3u8`), Shorts opening-segment preloader, IPv4/IPv6 family pinning, 6s `HTTP 403` grace wait, and watch metadata + hover prefetch cache.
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

### Phase 11 — Core YouTube Library & Subscriptions Parity
- [x] **All Subscriptions / Manage Channels Page (`FEchannels`)** `[InnerTube]` `[UI]` — Added an **All subscriptions** button on the Subscriptions page, visible primary-nav Subscriptions entry, and clickable sidebar `Subscriptions >` header opening the full subscribed channels list (`FEchannels`) with sort (`Most relevant`, `New activity`, `A–Z`), search filter, channel avatar/live ring/handle/subscriber count/bio, and inline `Subscribed ▾` / Bell level (`All` / `Personalized` / `None` / `Unsubscribe`) controls (`src/innertube.rs`, `src/backend.rs`, `src/ui/pages.rs`, `src/ui/sidebar.rs`).
- [x] **Playlists Library Redesign & Full CRUD** `[InnerTube]` `[UI]` — Added filter/sort chips (`Recently added`, `Playlists`, `Owned`, `Saved`), a **`+ New playlist`** modal, inline playlist search, richer card metadata (privacy, video count badge, last updated, creator), and a per-card `⋮` menu supporting **`Add to queue`**, **`Edit`**, **`Copy link`**, and confirmed **`Delete playlist`** via InnerTube `playlist/delete` (`src/innertube.rs`, `src/backend.rs`, `src/ui/pages.rs`).
- [x] **Playlist Detail 2-Column Hero Layout** `[UI]` — Redesigned the playlist detail page to match YouTube's responsive 2-column layout: left cover card with ambient color gradient, owner/privacy/count/views/updated metadata, inline editor, and rounded action buttons (`Play all`, `Shuffle`, `Edit`, `Share`, `Download`, `⋮ Add all to queue / Delete`); right compact horizontal video rows with direct `=` drag-handle reordering, sort dropdown (`Manual`, `Date added`, `Popular`), search filter, and per-video `⋮` menu (`Move to top/bottom`, `Save to playlist`, `Remove`) (`src/ui/pages.rs`, `src/backend.rs`, `src/innertube.rs`).
- [x] **Consistent `⋮` Card Context Menu & Feed Feedback** `[UI]` `[InnerTube]` `[good first issue]` — Unified the `⋮` overflow menu across Home, Subscriptions, Channel, Search, Shorts, and Up Next cards (`Add to queue`, `Save to Watch Later`, `Save to playlist...`, `Download`, `Copy link`) and wired YouTube's `Not interested` / `Don't recommend channel` feedback actions (`src/ui/cards.rs`, `src/innertube.rs`, `src/backend.rs`, `src/ui/mod.rs`).

---

## Next Roadmap (v0.4.0+ — Planned & Contributor-Friendly Tasks)

Each checklist item below is scoped so **1 PR = 1 self-contained change** (see [CONTRIBUTING.md](CONTRIBUTING.md)). Tags indicate the primary area and starter files to help contributors jump right in.

### Cross-Platform Track — Linux & macOS *(Parallel — Contributor-Led)*
- [x] **Linux Compilation & `ubuntu-latest` CI** `[Linux]` — Gated Windows-only modules behind `#[cfg(windows)]` / `#[cfg(target_os = "linux")]` and added an `ubuntu-latest` build + test job in `.github/workflows/ci.yml` (PR #2).
- [x] **Linux System `libmpv` Discovery** `[Linux]` `[good first issue]` — Locate system `libmpv.so.2` / `libmpv.so` across `LD_LIBRARY_PATH` and standard Linux library paths in `src/mpv.rs`.
- [x] **Linux MPRIS & Secret Service Keyring** `[Linux]` — Enabled Linux MPRIS media controls (`mpris-server` / D-Bus) in `src/os_media.rs`, `keyring` (`sync-secret-service`) + owner-only Unix credential fallback (`0600`) in `src/auth.rs`, and `ubuntu-latest` release packaging in `.github/workflows/ci.yml` (PR #4, #5, #6).
- [x] **macOS Release Packaging (`.dmg` / `.tar.gz`)** `[macOS]` — Packages Apple Silicon and Intel `.dmg` and `.tar.gz` release artifacts in `.github/workflows/ci.yml` (PR #42). *(macOS Now Playing / media key polish remains open.)*

### Phase 12 — Core Stabilization, Modularization & Existing-Feature Polish *(Current Focus)*
- [x] **UI Codebase Modularization** `[Refactor]` `[UI]` — Split monolithic UI files (`src/ui/pages.rs`, `src/ui/watch.rs`, `src/ui/mod.rs`) into focused submodules (`src/ui/pages/{mod,settings,playlists,channel,search,downloads}.rs`, `src/ui/watch/{mod,player,popovers,shorts,pip,panels}.rs`, `src/ui/{state,tabs,responses,shortcuts,playback}.rs`) for maintainability and easier contributor onboarding.
- [x] **SponsorBlock v2 & RYD Reliability** `[Playback]` `[UI]` — Added API timeout retries & `log::warn` diagnostics, relaxed `SponsorSegment::fits()` duration tolerance, supported full categories (`sponsor`, `selfpromo`, `interaction`, `intro`, `outro`, `preview`, `filler`, `music_offtopic`, `poi_highlight`), background-tab auto-skip, floating **Undo / Manual Skip** pills on player, channel whitelist, redesigned Settings UI with seekbar-matched color badges & per-category modes (*Auto*, *Manual*, *Seekbar*, *Off*), and fixed Return YouTube Dislike early-response race conditions via `ryd_cache` across Watch, background tabs, and Shorts (`src/sponsorblock.rs`, `src/ui/playback.rs`, `src/ui/pages/settings.rs`, `src/ui/watch/player.rs`).
- [x] **DeArrow Refinement** `[UI]` `[Community]` — Separated DeArrow **Replace titles**, **Replace thumbnails**, and **Apply on feed cards** toggles in Settings, switched to non-destructive rendering across Watch, Player Tabs, Fullscreen/Shorts overlays, Mini-Player, Continue Watching, Playlist rows, Queue, Up Next, and visible feed cards (with viewport-batched concurrency-capped lookups + negative/backoff caching), respected `original: true` vote winners and `>` title-case markers, and added a one-click **`DeArrow · Show original`** toggle pill on Watch (`src/sponsorblock.rs`, `src/backend.rs`, `src/ui/mod.rs`, `src/ui/cards.rs`, `src/ui/pages/settings.rs`, `src/ui/watch/mod.rs`).
- [x] **Settings UI Consistency & Diagnostics Panel** `[UI]` — Replaced all remaining raw egui `ComboBox`, `Slider`, `TextEdit`, and button controls in Settings with custom rounded dropdowns, sliders, and status badges; unified context menus, overflow menus, and the topbar Account dropdown (`draw_menu_action_row` / `draw_menu_option_row` / `draw_menu_account_header`); added per-section **Reset defaults** actions; and added a **Health & Diagnostics** tab (`libmpv`, `yt-dlp`, `QuickJS / EJS`, `WebView2 / PO Token`, live `SponsorBlock API` ping, cache usage breakdown + one-click temp cache clear, recent log preview, and one-click diagnostics report & log copy) (`src/ui/pages/settings.rs`, `src/ui/cards.rs`, `src/ui/topbar.rs`, `src/ui/watch/mod.rs`, `src/ui/watch/panels.rs`, `src/diag.rs`, `src/backend.rs`).
- [x] **Backend & InnerTube Modularization** `[Refactor]` — Split monolithic `src/innertube.rs` (12.7k lines) and `src/backend.rs` (7.4k lines) into domain submodules (`src/innertube/{mod,feeds,playlists,search,channel,comments,notifications,live_chat,watch,transcript,shorts,parsers,tests}.rs` and `src/backend/{mod,types,cache,background,watch,media,tests}.rs`), plus extracted Transcript/Auto-Cut/AI Cut UI & playback controllers (`src/autocut.rs`, `src/ai_cut.rs`, `src/ui/autocut_ctrl.rs`, `src/ui/watch/transcript.rs`, `src/ui/pages/settings_ai.rs`) with owner-only `0600` Unix storage for AI API keys.

### Phase 13 — Playback Resilience, Privacy & Channel Organization
- [x] **Optional TV OAuth (Device-Code) Playback Link** `[Auth]` `[Playback]` — Added an optional companion "Link TV playback" device-code OAuth flow in Settings to attach a `Bearer` token to `TVHTML5` playback requests on strict bot-checked IPs while keeping Web cookies for Live Chat, Notifications, and Subscriptions (`src/auth.rs`, `src/innertube.rs`, `src/ui/pages/settings.rs`).
- [x] **Subscription Folders / Channel Groups** `[UI]` — Local custom folders (e.g. *Tech*, *Music*, *Gaming*, *Podcasts*) persisted in app storage (`channel_groups`): folder chips + `+ New folder` on the Subscriptions feed with right-click Rename / Move / Delete, per-folder filtered feed with sparse-feed auto-pagination, removable member avatar strip, sidebar folder entries with channel counts, and an **Add to folder** checklist button on All subscriptions rows and subscribed Channel pages (`src/model.rs`, `src/ui/pages/subs_groups.rs`, `src/ui/pages/mod.rs`, `src/ui/pages/channel.rs`, `src/ui/sidebar.rs`).
- [x] **Content Filters, Blocklist & Incognito Mode** `[UI]` `[Privacy]` — Global **Hide Shorts** toggle, title keyword spoiler filters, local channel blocklist across Home/Search/Up Next, and a one-click topbar **Incognito** toggle that disables local history and YouTube watchtime pings (`src/ui/topbar.rs`, `src/ui/pages/settings.rs`).
- [x] **Backup & Import/Export Data** `[Data]` `[good first issue]` — Export and import Subscriptions (OPML / YouTube Takeout / FreeTube / NewPipe), Watch Later, History, and Settings as portable JSON (`src/backup.rs`, `src/ui/pages/settings_backup.rs`, `src/model.rs`).

### Phase 14 — Power-User Tools, Localization & Distribution *(Long-Term)*
- [x] **Multi-Language UI (`i18n`)** `[UI]` `[i18n]` — Auto-discovered JSON localization (`assets/locales/*.json`, starting with English & Bahasa Indonesia), live `<data_dir>/locales/` preview/reload without recompiling, separated **Settings › General** tab (`Language`, `Always on Top`, tray behavior), CI key/placeholder parity checks, and contributor guide (`TRANSLATING.md`, `src/i18n.rs`, `build.rs`).
- [x] **Theme Presets** `[UI]` `[good first issue]` — OLED Pure Black, Light Mode, custom accent color presets (with hex/color picker), and dynamic accent extracted from the playing video thumbnail (`src/theme.rs`, `src/model.rs`, `src/backend/media.rs`, `src/ui/pages/settings.rs`).
- [x] **Download Queue & Batch Playlist Downloads** `[Downloads]` — Multi-item `yt-dlp` download queue with configurable parallelism (`1x`/`2x`/`3x`), pause/resume/cancel/retry controls, single & batch/playlist download modal with live size estimates, Video+Audio vs Audio-Only mode & resolution picker, multi-URL/playlist expansion, and `--embed-subs` / `--embed-thumbnail` toggles (`src/ytdlp.rs`, `src/backend/mod.rs`, `src/ui/pages/downloads.rs`).
- [ ] **Custom Multi-Band EQ Sliders, Volume Boost (200%) & Video Bookmarks** `[Playback]` `[UI]` — Interactive multi-band EQ sliders alongside presets, safe gain boost for quiet videos, and timestamped local video bookmarks/notes (`src/mpv.rs`, `src/ui/watch/popovers.rs`).
- [x] **In-App Update Checker & Self-Updater** `[Release]` — GitHub Releases update checker (startup & manual), release notes viewer, asset downloader with progress, Windows portable `.zip` in-place self-update/relaunch, and **Settings › About** tab (`src/updater.rs`, `src/ui/pages/settings_about.rs`).
- [x] **Native installers** — Per-user Inno Setup installer for Windows x64 and DMGs for Intel and Apple Silicon Macs. Portable builds remain available.

---

## Notes

- Run tests & release builds from the workspace root:
  ```powershell
  cargo test --locked
  cargo build --release
  ```
