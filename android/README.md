# yt-rust Android Edition

Native Android YouTube client built with **Kotlin + Jetpack Compose + AndroidX Media3 (ExoPlayer)** backed by the shared pure-Rust **`yt-core`** engine via **UniFFI** (`crates/yt-core-ffi`).

See [ROADMAP.md](ROADMAP.md) for the dedicated Android development roadmap and completed/upcoming milestones.

## Prerequisites

- **Rust toolchain** with Android targets:
  ```powershell
  rustup target add aarch64-linux-android x86_64-linux-android
  ```
- **Android Studio** (JDK 17+ / bundled JBR, Android SDK 35, Android NDK r26+)

## Build Native Rust Library & Kotlin Bindings

From the repository root:

```powershell
# Build both arm64-v8a (phones) and x86_64 (emulators) + generate UniFFI Kotlin bindings
powershell -ExecutionPolicy Bypass -File android\scripts\build-rust.ps1

# Or build release .so libraries for arm64-v8a only
powershell -ExecutionPolicy Bypass -File android\scripts\build-rust.ps1 -Profile release -Targets aarch64-linux-android
```

## Build & Run Android APK

Open the `android/` folder in **Android Studio**, or build from the command line:

```powershell
cd android
$env:JAVA_HOME = "C:\Program Files\Android\Android Studio2\jbr"
.\gradlew.bat :app:assembleDebug
```

The debug APK is generated at `android/app/build/outputs/apk/debug/app-debug.apk`.

## CI & Physical Device Validation

Pull requests touching `android/**`, `crates/yt-core/**`, or `crates/yt-core-ffi/**` run [`.github/workflows/android-pr.yml`](../.github/workflows/android-pr.yml) without any release credentials:

- Builds matching `arm64-v8a` and `x86_64` `libyt_core_ffi.so` libraries and generates fresh UniFFI Kotlin bindings.
- Runs `:app:testDebugUnitTest` (unit tests under `android/app/src/test/`).
- Builds an installable debug APK (`com.ytrust.android.debug`, `:app:assembleDebug`) and uploads it as the `yt-rust-android-debug-apk` workflow artifact (7-day retention).

### What Still Needs a Physical Device

CI builds and unit tests catch compilation, FFI, and pure-logic regressions, but the following still require manual verification on a real device (or future emulator smoke tests):

- Real YouTube stream extraction, adaptive switching, and live/premiere seekbar behavior.
- Google WebView sign-in, Android Keystore persistence, and on-demand BotGuard PO Token minting.
- Hardware `MediaCodec` video decoding, surface handoff smoothness (inline ↔ floating mini-player ↔ system PiP), and thermal/battery impact.
- System PiP gestures, aspect-ratio transitions, rotation, IME/keyboard resizing, and RTL layout checks.
- Background audio playback with screen off, Bluetooth/headset routing, and media notification controls.
- Extended live chat memory profiling on busy streams (tracked in #135).
