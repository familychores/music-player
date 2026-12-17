#!/usr/bin/env bash
# Builds an x86_64 AppImage using appimagetool 12.
#
# Usage: packaging/make-appimage.sh <version> <path-to-binary> <output.AppImage>
#
# The binary is expected to be a release build of `music-player`. System
# libraries (ALSA, PipeWire, Wayland/X11, OpenGL, fonts) are used from the
# host; any shared objects found in a `lib/` directory next to the binary are
# bundled into `usr/lib` and picked up through LD_LIBRARY_PATH by AppRun.
set -euo pipefail

VERSION="${1:?usage: make-appimage.sh <version> <binary> <output.AppImage>}"
BINARY="${2:?usage: make-appimage.sh <version> <binary> <output.AppImage>}"
OUTPUT="${3:?usage: make-appimage.sh <version> <binary> <output.AppImage>}"

APPIMAGETOOL_URL="https://github.com/AppImage/AppImageKit/releases/download/12/appimagetool-x86_64.AppImage"
APPIMAGETOOL_SHA256="d918b4df547b388ef253f3c9e7f6529ca81a885395c31f619d9aaf7030499a13"

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BINARY="$(cd "$(dirname "$BINARY")" && pwd)/$(basename "$BINARY")"
if [ ! -x "$BINARY" ]; then
  echo "error: binary not found or not executable: $BINARY" >&2
  exit 1
fi
case "$OUTPUT" in
  /*) ;;
  *) OUTPUT="$ROOT/$OUTPUT" ;;
esac
mkdir -p "$(dirname "$OUTPUT")"

# Fetch appimagetool once into a cache directory and verify its checksum.
CACHE="${APPIMAGETOOL_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/music-player}"
TOOL="$CACHE/appimagetool-x86_64.AppImage"
if [ ! -x "$TOOL" ] || ! printf '%s  %s\n' "$APPIMAGETOOL_SHA256" "$TOOL" | sha256sum -c --status; then
  mkdir -p "$CACHE"
  TMP_TOOL="$TOOL.tmp.$$"
  trap 'rm -f "$TMP_TOOL"' EXIT
  echo "Downloading appimagetool 12..."
  curl -fsSL --retry 3 -o "$TMP_TOOL" "$APPIMAGETOOL_URL"
  printf '%s  %s\n' "$APPIMAGETOOL_SHA256" "$TMP_TOOL" | sha256sum -c -
  mv "$TMP_TOOL" "$TOOL"
  chmod +x "$TOOL"
  trap - EXIT
fi

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
APPDIR="$WORK/MusicPlayer.AppDir"
mkdir -p \
  "$APPDIR/usr/bin" \
  "$APPDIR/usr/lib" \
  "$APPDIR/usr/share/applications" \
  "$APPDIR/usr/share/icons/hicolor/scalable/apps"

install -m755 "$BINARY" "$APPDIR/usr/bin/music-player"
if [ -d "$(dirname "$BINARY")/lib" ]; then
  cp -a "$(dirname "$BINARY")/lib/." "$APPDIR/usr/lib/"
fi
install -m644 "$ROOT/packaging/music-player.desktop" "$APPDIR/music-player.desktop"
install -m644 "$ROOT/packaging/music-player.desktop" "$APPDIR/usr/share/applications/music-player.desktop"
install -m644 "$ROOT/packaging/music-player.svg" "$APPDIR/music-player.svg"
install -m644 "$ROOT/packaging/music-player.svg" "$APPDIR/usr/share/icons/hicolor/scalable/apps/music-player.svg"

cat > "$APPDIR/AppRun" <<'APPRUN'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
export LD_LIBRARY_PATH="$HERE/usr/lib:${LD_LIBRARY_PATH:-}"
exec "$HERE/usr/bin/music-player" "$@"
APPRUN
chmod +x "$APPDIR/AppRun"

# --appimage-extract-and-run avoids FUSE requirements on CI runners.
ARCH=x86_64 "$TOOL" --appimage-extract-and-run "$APPDIR" "$OUTPUT"
echo "AppImage готов: $OUTPUT (версия $VERSION)"
