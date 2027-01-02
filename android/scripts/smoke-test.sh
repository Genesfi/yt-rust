#!/usr/bin/env bash
set -euo pipefail

APK_PATH="${1:-android/app/build/outputs/apk/debug/app-debug.apk}"
OUT_DIR="${2:-android/smoke-artifacts}"
PKG="${APP_PACKAGE:-com.ytrust.android.debug}"
ACTIVITY="${APP_ACTIVITY:-com.ytrust.android.MainActivity}"
COMPONENT="${PKG}/${ACTIVITY}"

if [ ! -f "$APK_PATH" ]; then
  echo "APK not found: $APK_PATH" >&2
  exit 1
fi

mkdir -p "$OUT_DIR"

sanitize_logcat() {
  sed -E \
    -e 's/((Cookie|Authorization|X-Goog-[A-Za-z-]+)[=:][[:space:]]*).*/\1<redacted>/gi' \
    -e 's/((SAPISID|__Secure-[0-9A-Za-z-]+|SID|HSID|SSID|APISID|pageid|access_token|refresh_token|po_token)[=:])[^&[:space:];,]+/\1<redacted>/gi'
}

capture_screen() {
  local name="$1"
  adb exec-out screencap -p > "${OUT_DIR}/${name}.png" || true
}

wait_for_app_pid() {
  local pid=""
  for _ in $(seq 1 15); do
    pid="$(adb shell pidof "$PKG" 2>/dev/null | tr -d '\r' || true)"
    if [ -n "$pid" ]; then
      echo "$pid"
      return 0
    fi
    sleep 1
  done
  return 1
}

echo "==> Installing $APK_PATH"
adb logcat -c || true
adb install -r -g "$APK_PATH"

echo "==> Launching $COMPONENT"
adb shell am start -W -n "$COMPONENT"
sleep 4
INITIAL_PID="$(wait_for_app_pid)" || {
  echo "App failed to start or crashed immediately" >&2
  adb logcat -d | sanitize_logcat > "${OUT_DIR}/logcat.txt" || true
  exit 1
}
echo "    App running (pid=$INITIAL_PID)"
capture_screen "01-launch"

echo "==> Moving app to background (KEYCODE_HOME)"
adb shell input keyevent KEYCODE_HOME
sleep 2
capture_screen "02-background"

echo "==> Restoring app to foreground"
adb shell am start -W -n "$COMPONENT"
sleep 3
RESTORED_PID="$(wait_for_app_pid)" || {
  echo "App died while backgrounded/restored" >&2
  adb logcat -d | sanitize_logcat > "${OUT_DIR}/logcat.txt" || true
  exit 1
}
echo "    App restored (pid=$RESTORED_PID)"
capture_screen "03-restored"

if [ "$INITIAL_PID" != "$RESTORED_PID" ]; then
  echo "Warning: process PID changed across background/restore ($INITIAL_PID -> $RESTORED_PID)" >&2
fi

echo "==> Checking deep-link routing"
adb shell am start -W -a android.intent.action.VIEW -d "https://youtu.be/dQw4w9WgXcQ" "$PKG"
sleep 4
DEEPLINK_PID="$(wait_for_app_pid)" || {
  echo "App crashed after opening deep link" >&2
  adb logcat -d | sanitize_logcat > "${OUT_DIR}/logcat.txt" || true
  exit 1
}
echo "    App alive after deep link (pid=$DEEPLINK_PID)"
capture_screen "04-deeplink"

echo "==> Collecting sanitized logcat and checking for crashes/ANRs"
adb logcat -d | sanitize_logcat > "${OUT_DIR}/logcat.txt"

if grep -E "FATAL EXCEPTION|ANR in ${PKG}|Process: ${PKG}, PID:" "${OUT_DIR}/logcat.txt" >/dev/null 2>&1; then
  echo "Crash or ANR detected for ${PKG}!" >&2
  grep -n -C 5 -E "FATAL EXCEPTION|ANR in ${PKG}|Process: ${PKG}, PID:" "${OUT_DIR}/logcat.txt" || true
  exit 1
fi

echo "==> Smoke test passed. Artifacts written to ${OUT_DIR}"
