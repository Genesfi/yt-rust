#!/usr/bin/env bash
# Package an already-built yt-rust binary as an AppImage.
# Usage: appimage/build.sh <binary> <output.AppImage>
# libmpv, GTK 3 and WebKitGTK come from the host system, as with the tarball.
set -euo pipefail

BIN=$(realpath "$1")
OUT=$(realpath -m "$2")
SRC=$(dirname "$(realpath "$0")")
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
APPDIR="$WORK/AppDir"

install -Dm755 "$BIN" "$APPDIR/usr/bin/yt-rust"
install -Dm755 "$SRC/AppRun" "$APPDIR/AppRun"
install -Dm644 "$SRC/desktop/yt-rust.desktop" "$APPDIR/yt-rust.desktop"
install -Dm644 "$SRC/desktop/yt-rust.desktop" "$APPDIR/usr/share/applications/yt-rust.desktop"
install -Dm644 "$SRC/icons/yt-rust.png" "$APPDIR/yt-rust.png"
install -Dm644 "$SRC/icons/yt-rust.png" "$APPDIR/usr/share/icons/hicolor/256x256/apps/yt-rust.png"
install -Dm644 "$SRC/metainfo/yt-rust.appdata.xml" "$APPDIR/usr/share/metainfo/yt-rust.appdata.xml"

# Ensure embedded AppStream metainfo always reflects the current Cargo.toml / tag version.
REPO_ROOT=$(dirname "$SRC")
APP_VER=""
if [ -n "${GITHUB_REF_NAME:-}" ] && [[ "${GITHUB_REF_NAME}" == v* ]]; then
    APP_VER="${GITHUB_REF_NAME#v}"
elif [ -f "$REPO_ROOT/Cargo.toml" ]; then
    APP_VER=$(awk '/^\[package\]/{p=1;next}/^\[/{p=0}p && /^version\s*=/{gsub(/.*=\s*"|".*/, ""); print; exit}' "$REPO_ROOT/Cargo.toml")
fi
if [ -n "$APP_VER" ] && ! grep -q "version=\"${APP_VER}\"" "$APPDIR/usr/share/metainfo/yt-rust.appdata.xml"; then
    TODAY=$(date -u +%Y-%m-%d)
    awk -v ver="$APP_VER" -v dt="$TODAY" '
        /<releases>/ && !done { print; printf "    <release version=\"%s\" date=\"%s\"/>\n", ver, dt; done=1; next }
        { print }
    ' "$APPDIR/usr/share/metainfo/yt-rust.appdata.xml" > "$WORK/yt-rust.appdata.xml.tmp"
    mv "$WORK/yt-rust.appdata.xml.tmp" "$APPDIR/usr/share/metainfo/yt-rust.appdata.xml"
fi

TOOL="${APPIMAGETOOL:-}"
if [ -z "$TOOL" ]; then
    TOOL="$WORK/appimagetool"
    curl -fsSL -o "$TOOL" https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
    chmod +x "$TOOL"
fi

# extract-and-run avoids needing FUSE on CI runners
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$TOOL" --no-appstream "$APPDIR" "$OUT"
