# Android Testing Guide

## Automated Checks in CI

1. **PR Check (`.github/workflows/android-pr.yml`)**
   - Builds `arm64-v8a` and `x86_64` `libyt_core_ffi.so` libraries and regenerates Kotlin UniFFI bindings from the current commit.
   - Runs `./gradlew :app:testDebugUnitTest :app:assembleDebug --no-daemon`.
   - Uploads `yt-rust-android-debug-apk` for manual testing.

2. **Emulator Smoke Test (`.github/workflows/android-smoke-test.yml`)**
   - Triggered manually via **Actions → Android Emulator Smoke Test → Run workflow** so routine PR checks stay fast.
   - Runs `android/scripts/smoke-test.sh` against an `x86_64` emulator (default API 34) to verify:
     - Clean APK install and initial launch (`com.ytrust.android.debug`).
     - Process survival across background (`KEYCODE_HOME`) and foreground restore.
     - Deep-link intent launch (`https://youtu.be/...`).
     - Zero `FATAL EXCEPTION` or `ANR` entries in sanitized `logcat.txt`.
   - Uploads screenshots (`01-launch.png` through `04-deeplink.png`) and redacted `logcat.txt`.

## Running the Smoke Test Locally

```bash
chmod +x android/scripts/smoke-test.sh
./android/scripts/smoke-test.sh android/app/build/outputs/apk/debug/app-debug.apk android/smoke-artifacts
```

## What Still Requires a Physical Device

Emulator smoke tests cannot reliably verify:
- **Live playback continuity & buffering under real network jitter** (tracked in #109).
- **Extended Live Chat memory behavior (≥1 hour busy live stream)** (tracked in #135).
- **OS Picture-in-Picture (PiP) gestures, launcher transitions, and scroll responsiveness** (tracked in #176).
- **Hardware video decoding, thermal behavior, and audio focus / OEM battery-saver rules** for background audio.
- **Signed-in Google / Brand Account flows** (never embed real account credentials in CI).
