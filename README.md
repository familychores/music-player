<p align="center">
  <img src="packaging/music-player.png" width="128" alt="Music Player icon">
</p>

<h1 align="center">Super Femboy Music Player</h1>

<p align="center">
  A native music player for Linux and Windows written in Rust (eframe/egui + kira):<br>
  mp3, ogg, flac, wav, mp4 and m4a, downloads from YouTube / VK / SoundCloud and direct links,<br>
  audio effects rendered in background threads, cute bundled fonts with Cyrillic support,<br>
  a calm dark theme by default, space themes, PNG / JPEG / GIF backgrounds, embedded covers,<br>
  weather (rain / snow), a draggable compact overlay and settings stored in the user profile.
</p>

<p align="center">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-1.100.1-orange?logo=rust">
  <img alt="License" src="https://img.shields.io/badge/license-GPL--3.0--or--later-blue">
  <img alt="Platform" src="https://img.shields.io/badge/platform-Linux%20%7C%20Windows-lightgrey?logo=windows">
</p>

<p align="center">
  <b>English</b> · <a href="README.ru.md">Русская версия</a>
</p>

> **Note:** the application interface is currently in Russian. This README explains the player
> and every important action in English.

## Quick install (beginner friendly)

### Linux (x86_64)

Nothing to build or configure — paste one command into a terminal:

```bash
curl -fsSL https://raw.githubusercontent.com/familychores/music-player/master/install.sh | bash
```

The `install.sh` script:

- downloads the ready-made **AppImage** of the latest release (Linux x86_64);
- extracts it into `~/.local/share/music-player` (so **FUSE is not required**) and creates the
  `~/.local/bin/music-player` launcher;
- adds a **Music Player** entry to the application menu with its icon;
- installs `yt-dlp` into `~/.local/bin` (if missing) so YouTube / VK / SoundCloud links work
  immediately;
- starts the player when a graphical session is available.

No `sudo` is needed. To install a specific version or skip the automatic start:

```bash
MUSIC_PLAYER_VERSION=0.3.1 MUSIC_PLAYER_NO_LAUNCH=1 ./install.sh
```

You can also install manually: download `music-player-0.3.1-x86_64.AppImage` from the
[Releases](https://github.com/familychores/music-player/releases) page, make it executable
(`chmod +x music-player-*.AppImage`) and double-click it. If your system lacks `libfuse2`,
run `./music-player-0.3.1-x86_64.AppImage --appimage-extract-and-run` or simply use
`install.sh` above. `.deb`, `.rpm` packages and a `PKGBUILD` for Arch are published with every
release as well.

### Windows 10/11 (x64)

Nothing to build. Open **PowerShell** and paste one command:

```powershell
irm https://raw.githubusercontent.com/familychores/music-player/master/install.ps1 | iex
```

The `install.ps1` script:

- downloads the ready-made **music-player-0.3.1-windows-x86_64.zip** from the latest release;
- extracts it into `%LOCALAPPDATA%\Programs\music-player`;
- creates a **Music Player** shortcut in the Start menu and on the desktop (with the same icon);
- installs `yt-dlp.exe` into `%LOCALAPPDATA%\music-player\bin` (if missing);
- starts the player.

`$env:MUSIC_PLAYER_VERSION = "0.3.1"` and `$env:MUSIC_PLAYER_NO_LAUNCH = "1"` work in
PowerShell the same way as the Linux installer environment variables. If you prefer a portable
copy, download `music-player-0.3.1-windows-x86_64.zip` from
[Releases](https://github.com/familychores/music-player/releases), extract it into any folder
and run `music-player.exe`. The build is not code-signed, so SmartScreen may ask for
confirmation: **More info** → **Run anyway**. `yt-dlp.exe` is downloaded automatically when
needed (Windows 10/11 already includes `curl.exe`), and `ffmpeg.exe` is only required for mp3
conversion — without it the player keeps the best compatible format (m4a, mp3, ogg, flac or
wav).

## Features

- **Formats.** Local **mp3, ogg, flac, wav, mp4 and m4a** files (AAC inside an MP4 container).
  WAV and MP4/M4A are decoded through kira/Symphonia; the ISO MP4 demuxer and the AAC codec
  are enabled for mp4/m4a. Format support is shared by normal playback, streaming start and
  effects.
- **Downloading from a link.** The **Download from link** button on the **Player** tab opens a
  window: paste a link and press **Download and play**. YouTube, VK, SoundCloud and thousands
  of other sites are handled by `yt-dlp` (with `ffmpeg` the audio is converted to mp3; without
  it the best compatible format is chosen — m4a, mp3, ogg, flac or wav). Direct `http(s)`
  links to a supported audio file are downloaded with `curl`/`wget` even without `yt-dlp`.
  If `yt-dlp` is not installed yet, the first YouTube/VK/SoundCloud download makes the player
  fetch the official build into `~/.local/share/music-player/bin/yt-dlp` (Linux; `curl` or
  `wget` and `python3` required) or into `%LOCALAPPDATA%\music-player\bin\yt-dlp.exe` (Windows;
  only the built-in `curl.exe` is required) — no manual setup. Downloads run on a background
  thread, the file is saved into `<Music>/Music Player` (`~/Music/Music Player` on Linux,
  `C:\Users\<you>\Music\Music Player` on Windows; unique names, never overwrites), appended to
  the playlist and started immediately. The window shows whether `yt-dlp` and `ffmpeg` were
  found and explains the problem when a link is not supported.
- **Fonts.** **Nunito** (body text) and **Comfortaa** (headings and track title) with full
  Cyrillic support are embedded into the binary — the cute rounded look does not depend on
  system fonts. Both fonts are distributed under the SIL OFL 1.1 license (texts are in
  `crates/app/assets/fonts/`).
- **Player.** Playlist on the left (covers, titles, durations, active-track highlight, a
  "Total tracks: N" counter), a large glassy **Now playing** card with a vinyl record and the
  cover in the middle, a bottom mini-panel with a seek bar, volume and an expand button, and a
  vertical tab strip on the right.
- **Fast start and a smooth interface.** Files without active effects are not decoded fully
  before playback: only the header is read and kira decodes audio as a stream while playing.
  With active effects the file is decoded once on a worker thread and processed in a single
  pass (a fast path for gain and 8D). Starting a track or changing effects never freezes the
  window; position and pause state survive the change, and stale results are discarded by a
  generation counter.
- **Effects (vf_audio-fx).** Gain, speed up/slow down, nightcore, bass boost, reverb, echo and
  an 8D panorama. The tab is built from cards with presets, a live equalizer bar and the
  processing chain; processing runs on a background thread.
- **Themes.** Nine built-in themes. The first launch uses the regular dark `dark` theme in the
  spirit of Discord / TikTok / Roblox — no blue glow, no stars, no transparency. The other
  themes are `cosmos`, `aurora`, `sakura`, `ocean`, `sunset`, `neon`, the light `pearl` theme
  and `vietnam-pig` with a real photo of an adult fat Vietnamese pig. Any theme can be used as
  a base and tweaked in a simple visual editor (name, 12 colors, corner radius, opacity,
  effects) or in TOML.
- **Window background.** Theme gradient, solid color, custom gradient, procedural glow or your
  own **PNG / JPEG / GIF** image (animated GIFs play). The image is decoded on a background
  thread and scaled cover-style; GIFs are limited to 96 frames and 1280 px width, static
  images to 1920 px.
- **Weather.** Procedural rain or snow over the window background, with adjustable intensity
  and a live preview; particles are time-deterministic and avoid extra allocations.
- **Track covers.** A manual cover (the **Cover…** button or dragging an image into the
  window) has priority and is stored in `config.toml`. Without a manual cover the player
  extracts embedded artwork from metadata: ID3v2 APIC/PIC (including WAV `id3 `), FLAC
  PICTURE, Ogg/Opus `METADATA_BLOCK_PICTURE` / `COVERART`, MP4 `covr`. PNG, JPEG and GIF are
  supported; extracted covers are cached in `$XDG_CACHE_HOME/music-player/covers/`. Next it
  looks for `cover`, `folder`, `front` or `album` next to the track. The cover spins in the
  middle of the record; the record smoothly spins up during playback and stops on pause.
- **Overlay.** A separate transparent frameless window on top of all other windows. It is a
  compact capsule that appears at the top center of the screen when enabled and can then be
  **dragged freely with the mouse** by its card (anywhere, even into a corner); there are no
  black edges around the rounded card. It shows the cover, title/artist, a thin progress bar
  with click/drag seeking, Previous, Play/Pause, Next and close buttons. Click-through and
  opacity are configurable; with click-through enabled the mouse passes through and dragging
  and buttons are disabled — turn it off to move the overlay. The overlay does not appear on
  startup; enable it from the player or settings.
- **Playlist.** Add files and folders, remove tracks, clear, shuffle, repeat the current track,
  seek, select the audio output, and auto-scale to the window size.
- **Settings.** Rich settings cards: the `config.toml` path, save/reset, audio output and
  volume, repeat, cover management, overlay and weather. Autosaves 1.2 s after the last change
  and on exit. On Linux settings live in `~/.config/music-player/config.toml` (XDG); on
  Windows in `%APPDATA%\MusicPlayer\music-player\config\config.toml`.

## Interface

| Tab | Purpose |
| --- | --- |
| **Player** | The **Now playing** card: cover on the record, title, artist, position bar, Shuffle, Previous, Play/Pause, Next and Repeat buttons, plus **Add files**, **Download from link**, **Cover…**, **Remove cover** and **Stop**. |
| **Effects** | Cards for speed/pitch, gain, bass boost, reverb, echo and 8D audio, presets, the processing chain and a live equalizer. |
| **Themes** | A gallery of all built-in themes with mini previews, the background editor (including PNG / JPEG / GIF and weather) and a **Custom theme** section with a simple visual editor and TOML. |
| **Settings** | Cards for the `config.toml` path, save/reset, audio output and volume, repeat, covers and the overlay. |

The playlist panel on the left and the bottom mini-panel are visible on every tab. The lower
left corner shows "Total tracks: N"; durations are shown in the playlist row once known.

## Keyboard shortcuts

| Keys | Action |
| --- | --- |
| `Space` | Play / pause |
| `Ctrl+O` | Open the audio file picker |
| `Ctrl+→` / `Ctrl+←` | Next / previous track |
| `→` / `←` | Seek forward / backward by 5 seconds |
| Mouse | Click a playlist row to play it; the cross button on hover removes it |

Drag and drop into the window:

- audio files or folders are added to the playlist (the first one starts if nothing was
  playing);
- a PNG / JPEG / GIF image becomes the window background on the **Themes** tab or when no
  track is active, otherwise it becomes the current track's cover.

## Effects

Processing chain: `SoundSource → stretch(tempo, pitch) → eq(bass_boost) → reverb(hall) →
echo(300 ms) → gain → 8D (map)`.

| Parameter | Range / values | Description |
| --- | --- | --- |
| Speed and pitch | `normal`, `slow`, `speedup`, `nightcore` | 1.0×; 0.8× without pitch change; 1.25× without pitch change; 1.25× + 1.25× pitch |
| Gain | 0.0…2.0 | 1.0 means no change |
| `bass_boost` | on/off | Low shelf +6 dB below 120 Hz |
| `reverb` | on/off | Concert hall, 40 % wet |
| `echo` | on/off | 300 ms delay, 35 % feedback |
| `eight_d` | on/off | Rotating stereo panorama, 8 seconds per revolution |

The draft effect state is applied after releasing a slider, so dragging does not trigger
recomputation on every frame.

## Themes and backgrounds

Built-in themes are drawn in code: a gradient, and for the "space" dark themes soft accent
glow spots and a deterministic star field. The `dark` theme (the default) has all effects
disabled: only a calm dark-gray gradient with no blue glow. The light `pearl` theme uses a
light palette. The `vietnam-pig` theme uses a black-gray palette and a pig photo as its
background.

In the **Custom theme** section of the **Themes** tab you can pick any built-in theme as a base
and change its name, colors, corner radius, opacity and effects — the window updates
immediately. The switches really change the interface, background and overlay:

- **Glow** (`glow`) — a soft accent halo around cards, buttons and active elements, glowing
  spots and stars in the background, and a halo around the cover in the overlay.
- **Frosted glass** (`blur`) — panels and cards become translucent with a top highlight and an
  inner rim, the background gains haze, diagonal streaks and "frost" grains, and the overlay
  becomes a translucent capsule with a highlight.
- **Neon** (`neon`) — a bright double accent outline for cards, buttons, sliders and the
  overlay, plus a neon perspective grid with a horizon line in the background.
- **Pixel frame** (`pixel_frame`) — square corners, stepped 8-bit corners on cards and
  buttons, a pixel mosaic and large brackets around the background edges, and square buttons
  and a square seek bar in the overlay.

The `dark` theme keeps all four effects off, so it stays flat and calm. For advanced editing
there is TOML below: colors `#RRGGBB` / `#RRGGBBAA`, `radius`, `opacity` and `[overlay]`
parameters are supported.

The background is selected on the **Themes** tab → **Window background**:

- "As in theme";
- "Solid color";
- "Gradient" (two colors and an angle);
- "Glow (procedural)";
- "Image or GIF" (a path or the **Choose file…** button);
- weather on top of the background: off, rain or snow with an intensity slider.

## Settings and configuration

Settings file: `$XDG_CONFIG_HOME/music-player/config.toml` (by default
`~/.config/music-player/config.toml` on Linux; on Windows
`%APPDATA%\MusicPlayer\music-player\config\config.toml`). Main fields:

- `theme_id`, `custom_theme`, `theme_toml` — the selected theme and its TOML;
- `background` — the background type and parameters (`[background]`), including `path` for an
  image/GIF;
- `volume`, `muted`, `device` — volume, mute and audio output name;
- `effects` — saved effects (`[effects]`);
- `repeat` — repeat the current track when it ends;
- `queue`, `last_track` — restoring the playlist and selected track on startup;
- `covers` — a `track_path = cover_path` table (`[covers]`);
- `overlay_click_through`, `overlay_opacity` — compact overlay behaviour;
- `weather`, `weather_intensity` — weather (`off`, `rain`, `snow`) and its density.

## Links and track downloads

The **Download from link** window understands:

- **YouTube**, **VK**, **SoundCloud** pages and other sites supported by `yt-dlp` (if `yt-dlp`
  is not found in `PATH`, `~/.local/bin` or system directories, the player downloads it into
  `~/.local/share/music-player/bin` and runs it right away);
- direct links to `mp3`, `ogg`, `flac`, `wav`, `mp4`, `m4a` (a fallback through `curl` or
  `wget` when `yt-dlp` is not installed).

Where the file is saved: `~/Music/Music Player` on Linux (if `XDG_MUSIC_DIR` exists, it is
used; otherwise `~/Downloads/Music Player` or `~/Music/Music Player`) or
`C:\Users\<you>\Music\Music Player` on Windows. The file name comes from the video title
returned by `yt-dlp` or from the last URL segment; on a collision ` (2)`, ` (3)` is appended.
The link is validated before use: only `http://` and `https://` without spaces or line breaks
are accepted, and external commands receive it after `--`, so it cannot become an extra flag.
Playlists are disabled for `yt-dlp` (`--no-playlist`) — a single track is downloaded.
`install.sh` installs `yt-dlp` into `~/.local/bin`; `install.ps1` installs `yt-dlp.exe` into
`%LOCALAPPDATA%\music-player\bin`; and if the player runs without an installer it downloads
`yt-dlp` itself on the first link download (Linux needs `curl` or `wget` and `python3`,
Windows only needs the built-in `curl.exe`).

## Building from source

Rust 1.100.1 (pinned in CI) and system libraries are required. For YouTube/VK links you need
`curl` or `wget` and `python3` (the player downloads `yt-dlp` itself on first use; a system
`yt-dlp` also works, and `ffmpeg` is needed for mp3 conversion). Direct audio links work with
`curl` or `wget`. To run the app without building, use `install.sh` above.

Arch Linux:

```bash
sudo pacman -S --needed base-devel alsa-lib pipewire libxkbcommon wayland \
  libx11 libxcursor libxi libxrandr libglvnd fontconfig freetype2
```

Ubuntu / Debian:

```bash
sudo apt-get install -y build-essential pkg-config \
  libasound2-dev libwayland-dev libxkbcommon-dev \
  libx11-dev libxcursor-dev libxi-dev libxrandr-dev \
  libgl1-mesa-dev libegl1-mesa-dev libfontconfig1-dev libfreetype6-dev
```

Build and checks:

```bash
cargo build --release --locked -p music-player
cargo test --locked --workspace
cargo clippy --locked --all-targets -- -D warnings
cargo fmt --all -- --check
```

The binary is `target/release/music-player`. `Cargo.lock` is committed and builds use
`--locked` strictly. The application icon (from `packaging/music-player.svg`) is embedded into
the binary for the taskbar and window.

### Building for Windows

You need Windows 10/11 x64, Rust `1.100.1` with the `x86_64-pc-windows-msvc` target and Visual
Studio Build Tools (the C++ linker and `rc.exe`). No extra system libraries are required:
audio goes through WASAPI (cpal), and fonts and the icon are embedded.

```powershell
cargo build --release --locked -p music-player
```

This produces `target\release\music-player.exe` with the icon and version metadata inside the
file; release builds have no console window (`windows_subsystem = "windows"`). Cross-building
from Linux is possible with
`cargo xwin build --locked --release --target x86_64-pc-windows-msvc -p music-player`
(requires `cargo-xwin`, `llvm-rc` and network access to download the MSVC CRT).

## Packaging

Packaging files live in `packaging/`, and the beginner-friendly installers are `install.sh`
(Linux) and `install.ps1` (Windows) in the repository root:

- `install.sh` — beginner install: the latest AppImage, FUSE-free extraction, launcher, menu
  entry, icon, `yt-dlp` and auto-start;
- `install.ps1` — Windows install: the latest zip, extraction into
  `%LOCALAPPDATA%\Programs\music-player`, Start menu and desktop shortcuts, `yt-dlp.exe` and
  auto-start;
- `packaging/windows/README.txt` — English guide placed inside the Windows archive;
- `packaging/windows/README.ru.txt` — Russian guide placed inside the Windows archive;
- `music-player.desktop` — desktop entry (`Exec=music-player`, `Icon=music-player`);
- `music-player.svg` — vector icon (hand-drawn, no raster resources);
- `music-player.png` — 512×512 raster version of the icon;
- `crates/app/assets/music-player.ico` — multi-size Windows icon (16–256 px), embedded into
  `music-player.exe` by the `crates/app/build.rs` build script;
- `make-appimage.sh` — x86_64 AppImage build via `appimagetool` 12 (downloaded from GitHub,
  SHA-256 verified, executed through `--appimage-extract-and-run`; `AppRun` points
  `LD_LIBRARY_PATH` at `usr/lib` inside the image);
- `PKGBUILD` — Arch Linux package from the source archive `music-player-$pkgver.tar.gz` (the
  repository has `sha256sums=('SKIP')`, CI substitutes the real checksum);
- `music-player.spec` — RPM spec for building from the source archive through `rpmbuild`.

Example commands:

```bash
# AppImage (requires curl, sha256sum, squashfs-tools)
VERSION=0.3.1
packaging/make-appimage.sh "$VERSION" target/release/music-player \
  "dist/music-player-$VERSION-x86_64.AppImage"

# DEB (cargo-deb 3.8.0)
cargo deb --locked --no-build --package music-player --output dist

# RPM (cargo-generate-rpm 0.21.1; use the crate path in a workspace)
cargo generate-rpm --package crates/app --output dist

# Source archive for PKGBUILD / the RPM spec
git archive --format=tar.gz --prefix=music-player-$VERSION/ \
  -o dist/music-player-$VERSION.tar.gz HEAD

# Windows archive (after a Windows build or a cargo xwin cross-build)
cargo build --release --locked -p music-player --target x86_64-pc-windows-msvc
mkdir -p dist/windows
cp target/x86_64-pc-windows-msvc/release/music-player.exe dist/windows/
cp crates/app/assets/music-player.ico packaging/windows/README.txt \
  packaging/windows/README.ru.txt packaging/music-player.png LICENSE dist/windows/
(cd dist/windows && zip -r ../music-player-$VERSION-windows-x86_64.zip .)
```

## CI and releases

`.github/workflows/release.yml` runs on `v*` tag pushes (for example `v0.3.1`) and manually
through `workflow_dispatch` (the version must match the version in `Cargo.toml`). Environments:
`ubuntu-22.04` (Rust `1.100.1`, `cargo-deb 3.8.0`, `cargo-generate-rpm 0.21.1`) and
`windows-latest` (Rust `1.100.1`, MSVC).

The workflow has three jobs:

1. **linux** — installs system dependencies and pinned tools, runs
   `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked --workspace`,
   builds the release binary, the `music-player-$VERSION.tar.gz` source archive, the AppImage,
   DEB and RPM, and prepares a `PKGBUILD` with the substituted `pkgver` and source SHA-256;
2. **windows** — runs clippy and tests, builds `music-player.exe`, and packages
   `music-player-$VERSION-windows-x86_64.zip` (exe, icon, English and Russian READMEs, PNG,
   LICENSE);
3. **publish** (tags only) — downloads both artifact sets, computes `SHA256SUMS` over every
   file and publishes the GitHub Release (AppImage, DEB, RPM, PKGBUILD, source archive,
   Windows zip and checksums). Manual runs do not publish; their artifacts stay in the
   workflow.

## Project layout

```text
README.ru.md — Russian documentation
crates/
  app/      — eframe/egui application: state, audio preparation workers, link downloads,
              bundled fonts, backgrounds, weather, covers (manual + embedded metadata),
              image picker, settings, themes and interface tabs
  audio/    — kira/cpal wrapper: decoding (mp3/ogg/flac/wav/mp4/m4a), preparing a track with
              effects, player, playback queue, BPM estimation
  theme/    — theme model, nine built-in themes, TOML serialization, overlay effects
  overlay/  — the separate transparent draggable overlay window (egui viewport)
packaging/  — desktop entry, SVG/PNG/ICO icons, PKGBUILD, RPM spec, AppImage script,
              English and Russian READMEs for the Windows archive
install.sh  — beginner install of a ready-made release (Linux)
install.ps1 — beginner install of a ready-made release (Windows)
.github/    — release build workflow (Linux + Windows + publishing)
```

## Asset credits

Photo for the "Vietnamese pig" theme: **"Lợn ỉ"** (an adult fat Vietnamese pig) by Hector
Garcia, licensed under
[CC BY-SA 2.0](https://creativecommons.org/licenses/by-sa/2.0/), source —
[Wikimedia Commons](https://commons.wikimedia.org/wiki/File:L%C6%A1n_%E1%BB%89.jpg).
The file `crates/app/assets/vietnam-pig.jpg` was scaled and recompressed without changing its
content; the file itself is distributed under CC BY-SA 2.0.

Fonts (embedded into the binary from `crates/app/assets/fonts/`):

- **Nunito** — Copyright 2014 The Nunito Project Authors
  (<https://github.com/googlefonts/nunito>), licensed under the
  [SIL Open Font License 1.1](crates/app/assets/fonts/OFL-Nunito.txt), file
  `Nunito-Regular.ttf`.
- **Comfortaa** — Copyright 2011 The Comfortaa Project Authors
  (<https://github.com/alexeiva/comfortaa>), licensed under the
  [SIL Open Font License 1.1](crates/app/assets/fonts/OFL-Comfortaa.txt), file
  `Comfortaa-Regular.ttf`.

The application icon (`packaging/music-player.svg`) is hand-drawn and distributed under the
project license.

## License

This project is distributed under the **GNU General Public License v3.0 or later**
(`GPL-3.0-or-later`). The full text is in [`LICENSE`](LICENSE).

The embedded Nunito and Comfortaa fonts are distributed separately under the SIL Open Font
License 1.1 (`OFL-Nunito.txt` and `OFL-Comfortaa.txt`); the "Vietnamese pig" theme photo is
under CC BY-SA 2.0 (see "Asset credits" above).
