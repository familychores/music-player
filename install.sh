#!/usr/bin/env bash
# Music Player — простая установка для новичков (Linux x86_64).
#
# Скачивает готовый AppImage последнего релиза, распаковывает его в
# ~/.local/share/music-player (поэтому FUSE не нужен), создаёт ярлык в меню
# приложений, кладёт yt-dlp в ~/.local/bin (чтобы работали ссылки YouTube / VK)
# и запускает плеер. Системные пакеты и sudo не требуются.
#
# Использование:
#   curl -fsSL https://raw.githubusercontent.com/familychores/music-player/master/install.sh | bash
#   MUSIC_PLAYER_VERSION=0.3.0 ./install.sh
#   MUSIC_PLAYER_NO_LAUNCH=1 ./install.sh
set -euo pipefail

REPO="familychores/music-player"
DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
BIN_DIR="${XDG_BIN_HOME:-$HOME/.local/bin}"
APP_DIR="$DATA_HOME/music-player"
APPS_DIR="$DATA_HOME/applications"
ICON_DIR="$DATA_HOME/icons/hicolor/scalable/apps"
ICON_PATH="$ICON_DIR/music-player.svg"
LAUNCHER="$BIN_DIR/music-player"

say() { printf '\033[1;35m♡\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33m!\033[0m %s\n' "$*" >&2; }
fail() { printf '\033[1;31mОшибка:\033[0m %s\n' "$*" >&2; exit 1; }

[ "$(uname -s)" = "Linux" ] || fail "Этот установщик только для Linux."
arch="$(uname -m)"
case "$arch" in
  x86_64|amd64) ;;
  *) fail "Готовый AppImage собран для x86_64, а у вас $arch. Соберите из исходников: cargo build --release --locked -p music-player." ;;
esac

if command -v curl >/dev/null 2>&1; then
  fetch() { curl -fsSL --retry 3 --connect-timeout 20 "$1"; }
  fetch_to() { curl -fsSL --retry 3 --connect-timeout 20 -o "$2" "$1"; }
elif command -v wget >/dev/null 2>&1; then
  fetch() { wget -qO- --timeout=20 --tries=3 "$1"; }
  fetch_to() { wget -q --timeout=20 --tries=3 -O "$2" "$1"; }
else
  fail "Нужна утилита curl или wget (например: sudo apt install curl)."
fi

# Ищем ссылку на AppImage в последнем релизе GitHub.
ASSET_URL=""
if [ -n "${MUSIC_PLAYER_VERSION:-}" ]; then
  VERSION="${MUSIC_PLAYER_VERSION#v}"
  ASSET_URL="https://github.com/$REPO/releases/download/v$VERSION/music-player-$VERSION-x86_64.AppImage"
else
  release_json="$(fetch "https://api.github.com/repos/$REPO/releases/latest" || true)"
  ASSET_URL="$(printf '%s\n' "$release_json" \
    | grep -o '"browser_download_url"[[:space:]]*:[[:space:]]*"[^"]*x86_64\.AppImage"' \
    | head -n1 | sed -E 's/.*"([^"]*)"$/\1/' || true)"
  if [ -z "$ASSET_URL" ] && command -v curl >/dev/null 2>&1; then
    final_url="$(curl -fsSLI -o /dev/null -w '%{url_effective}' "https://github.com/$REPO/releases/latest" || true)"
    tag="${final_url##*/}"
    if [ -n "$tag" ] && [ "$tag" != "latest" ]; then
      version="${tag#v}"
      ASSET_URL="https://github.com/$REPO/releases/download/$tag/music-player-$version-x86_64.AppImage"
    fi
  fi
fi
[ -n "$ASSET_URL" ] || fail "Не удалось найти релиз. Проверьте интернет или повторите с MUSIC_PLAYER_VERSION=0.2.0."

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

say "Скачиваю Music Player: $ASSET_URL"
fetch_to "$ASSET_URL" "$TMP/music-player.AppImage" || fail "Не удалось скачать AppImage. Проверьте интернет."
chmod +x "$TMP/music-player.AppImage"

mkdir -p "$DATA_HOME" "$BIN_DIR" "$APP_DIR" "$APPS_DIR" "$ICON_DIR"

# Распаковываем AppImage (не требует FUSE и libfuse2). Если вдруг не вышло —
# запускаем сам AppImage напрямую.
TARGET=""
if (cd "$TMP" && ./music-player.AppImage --appimage-extract >/dev/null 2>&1) && [ -x "$TMP/squashfs-root/AppRun" ]; then
  rm -rf "$APP_DIR/app" "$APP_DIR/music-player.AppImage"
  mv "$TMP/squashfs-root" "$APP_DIR/app"
  TARGET="$APP_DIR/app/AppRun"
  say "Распаковала приложение в $APP_DIR/app"
else
  warn "Не получилось распаковать AppImage, ставлю его как есть (понадобится FUSE)."
  install -m755 "$TMP/music-player.AppImage" "$APP_DIR/music-player.AppImage"
  TARGET="$APP_DIR/music-player.AppImage"
fi

# Небольшой лаунчер: добавляет ~/.local/bin в PATH, чтобы плеер нашёл yt-dlp.
sh_quote() {
  printf "'%s'" "$(printf '%s' "$1" | sed "s/'/'\\\\''/g")"
}
{
  echo '#!/bin/sh'
  echo "export PATH=$(sh_quote "$BIN_DIR"):\"\$PATH\""
  echo "exec $(sh_quote "$TARGET") \"\$@\""
} > "$LAUNCHER"
chmod +x "$LAUNCHER"

# yt-dlp нужен для YouTube, VK, SoundCloud и других сайтов.
if command -v yt-dlp >/dev/null 2>&1; then
  say "yt-dlp уже установлен — ссылки на YouTube / VK заработают сразу."
elif ! command -v python3 >/dev/null 2>&1; then
  warn "python3 не найден, поэтому yt-dlp может не запуститься. Прямые ссылки на mp3/m4a/wav всё равно работают."
else
  say "Ставлю yt-dlp в $BIN_DIR (для YouTube / VK / SoundCloud)..."
  if fetch_to "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp" "$BIN_DIR/yt-dlp"; then
    chmod +x "$BIN_DIR/yt-dlp"
  else
    rm -f "$BIN_DIR/yt-dlp"
    warn "Не удалось скачать yt-dlp — прямые ссылки на аудио всё равно работают."
  fi
fi

cat > "$ICON_PATH" <<'SVG'
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" width="256" height="256" role="img" aria-label="Music Player">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#070510"/>
      <stop offset="1" stop-color="#1B0B3A"/>
    </linearGradient>
    <radialGradient id="glow" cx="0.5" cy="0.5" r="0.5">
      <stop offset="0" stop-color="#C084FC" stop-opacity="0.55"/>
      <stop offset="1" stop-color="#C084FC" stop-opacity="0"/>
    </radialGradient>
    <linearGradient id="label" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#F0ABFC"/>
      <stop offset="0.55" stop-color="#C084FC"/>
      <stop offset="1" stop-color="#7C3AED"/>
    </linearGradient>
    <linearGradient id="sheen" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#FFFFFF" stop-opacity="0.16"/>
      <stop offset="1" stop-color="#FFFFFF" stop-opacity="0"/>
    </linearGradient>
  </defs>
  <rect x="8" y="8" width="240" height="240" rx="56" fill="url(#bg)"/>
  <rect x="8" y="8" width="240" height="240" rx="56" fill="none" stroke="#3B2A6B" stroke-width="2"/>
  <circle cx="128" cy="128" r="108" fill="url(#glow)"/>
  <g fill="#F0EBFF">
    <circle cx="48" cy="60" r="2" opacity="0.8"/>
    <circle cx="208" cy="52" r="1.6" opacity="0.7"/>
    <circle cx="218" cy="190" r="2" opacity="0.6"/>
    <circle cx="42" cy="198" r="1.5" opacity="0.7"/>
    <circle cx="70" cy="34" r="1.2" opacity="0.5"/>
    <circle cx="190" cy="222" r="1.4" opacity="0.6"/>
  </g>
  <circle cx="128" cy="130" r="84" fill="#0A0912"/>
  <circle cx="128" cy="130" r="84" fill="none" stroke="#C084FC" stroke-opacity="0.55" stroke-width="3"/>
  <g fill="none" stroke="#FFFFFF" stroke-opacity="0.12" stroke-width="1.5">
    <circle cx="128" cy="130" r="73"/>
    <circle cx="128" cy="130" r="65"/>
    <circle cx="128" cy="130" r="57"/>
    <circle cx="128" cy="130" r="49"/>
  </g>
  <path d="M70 100 A84 84 0 0 1 160 55 L140 130 Z" fill="url(#sheen)" opacity="0.8"/>
  <circle cx="128" cy="130" r="32" fill="url(#label)"/>
  <circle cx="128" cy="130" r="32" fill="none" stroke="#0A0912" stroke-opacity="0.45" stroke-width="2"/>
  <g fill="#160826">
    <ellipse cx="119" cy="139" rx="8" ry="6" transform="rotate(-18 119 139)"/>
    <rect x="125" y="108" width="4" height="31" rx="1.5"/>
    <path d="M125 108 L143 102 L143 112 L129 116 Z"/>
  </g>
  <circle cx="128" cy="130" r="5" fill="#070510"/>
  <circle cx="128" cy="130" r="2" fill="#F0EBFF"/>
  <circle cx="184" cy="74" r="5" fill="#C084FC"/>
</svg>
SVG

# Экранируем путь для Exec= в .desktop (двойные кавычки по спецификации).
desktop_exec() {
  printf '"%s"' "$(printf '%s' "$1" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g' -e 's/\$/\\$/g' -e 's/`/\\`/g' -e 's/%/%%/g')"
}
cat > "$APPS_DIR/music-player.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Music Player
Name[ru]=Music Player
GenericName=Music Player
GenericName[ru]=Музыкальный проигрыватель
Comment=Music player with themes, effects, online link downloads and an overlay
Comment[ru]=Музыкальный проигрыватель с темами, эффектами, загрузкой по ссылкам и оверлеем
Exec=$(desktop_exec "$LAUNCHER")
TryExec=$LAUNCHER
Icon=$ICON_PATH
Terminal=false
Categories=AudioVideo;Audio;Player;
Keywords=music;audio;player;mp3;flac;ogg;wav;mp4;m4a;
StartupNotify=true
StartupWMClass=music-player
DESKTOP
chmod 644 "$APPS_DIR/music-player.desktop" "$ICON_PATH"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APPS_DIR" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t "$DATA_HOME/icons/hicolor" >/dev/null 2>&1 || true
fi

say "Music Player установлен! Ищите ярлык «Music Player» в меню приложений."
say "Из терминала: $LAUNCHER"

if [ "${MUSIC_PLAYER_NO_LAUNCH:-0}" != "1" ] && { [ -n "${DISPLAY:-}" ] || [ -n "${WAYLAND_DISPLAY:-}" ]; }; then
  if command -v nohup >/dev/null 2>&1; then
    nohup "$LAUNCHER" >/dev/null 2>&1 &
  else
    "$LAUNCHER" >/dev/null 2>&1 &
  fi
  say "Запускаю плеер — окошко уже скоро появится на экране :3"
fi
