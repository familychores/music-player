Name:           music-player
Version:        0.3.1
Release:        1%{?dist}
Summary:        Music player with themes, effects, online link downloads, cover art and GIF backgrounds

License:        GPL-3.0-or-later
URL:            https://github.com/familychores/music-player
Source0:        %{name}-%{version}.tar.gz

BuildRequires:  cargo
BuildRequires:  rust
BuildRequires:  gcc
BuildRequires:  pkgconfig(alsa)
BuildRequires:  pkgconfig(wayland-client)
BuildRequires:  pkgconfig(xkbcommon)
BuildRequires:  pkgconfig(x11)
BuildRequires:  pkgconfig(xcursor)
BuildRequires:  pkgconfig(xi)
BuildRequires:  pkgconfig(xrandr)
BuildRequires:  pkgconfig(gl)
BuildRequires:  pkgconfig(egl)
BuildRequires:  pkgconfig(fontconfig)
BuildRequires:  pkgconfig(freetype2)

Recommends:     yt-dlp
Recommends:     ffmpeg

%description
Music Player is a native Linux desktop music player written in Rust.
It plays local mp3, ogg, flac, wav and mp4/m4a files, downloads tracks
from YouTube, VK, SoundCloud and other sites via yt-dlp (or direct audio
URLs), renders effects such as bass boost, reverb, echo and 8D audio in
background threads, ships with bundled fonts and minimalist cosmic
themes, supports PNG/JPEG/animated GIF window backgrounds and manual
cover art with a spinning vinyl animation, and provides a separate
always-on-top overlay viewport.

%prep
%autosetup -n %{name}-%{version}

%build
cargo build --release --locked --package music-player

%install
install -Dm755 target/release/music-player %{buildroot}%{_bindir}/music-player
install -Dm644 packaging/music-player.desktop %{buildroot}%{_datadir}/applications/music-player.desktop
install -Dm644 packaging/music-player.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/music-player.svg

%files
%{_bindir}/music-player
%{_datadir}/applications/music-player.desktop
%{_datadir}/icons/hicolor/scalable/apps/music-player.svg
%license LICENSE
%license crates/app/assets/fonts/OFL-Nunito.txt crates/app/assets/fonts/OFL-Comfortaa.txt

%changelog
* Sun Dec 20 2026 music-player contributors <music-player@example.invalid> - 0.3.1-1
- English README and bilingual Windows archive docs
* Sat Dec 19 2026 music-player contributors <music-player@example.invalid> - 0.3.0-1
- Windows x86_64 build and portable zip, Windows installer, embedded exe icon
* Sat Dec 19 2026 music-player contributors <music-player@example.invalid> - 0.2.0-1
- MP4/M4A and WAV support, URL track downloads, bundled fonts, GPL-3.0-or-later
* Thu Dec 17 2026 music-player contributors <music-player@example.invalid> - 0.1.0-1
- Initial release
