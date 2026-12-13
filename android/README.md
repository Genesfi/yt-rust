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
