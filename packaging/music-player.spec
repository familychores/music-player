Name:           music-player
Version:        0.1.0
Release:        1%{?dist}
Summary:        Minimal local music player for Linux with themes, effects, cover art and GIF backgrounds

License:        MIT AND Apache-2.0
URL:            https://github.com/kizar4ik/music-player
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

%description
Music Player is a native Linux desktop music player written in Rust.
It plays local mp3, ogg, flac and wav files, renders effects such as
bass boost, reverb, echo and 8D audio in background threads, ships with
minimalist cosmic themes, supports PNG/JPEG/animated GIF window
backgrounds and manual cover art with a spinning vinyl animation, and
provides a separate always-on-top overlay viewport.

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
%license LICENSE LICENSE-APACHE

%changelog
* Thu Dec 17 2026 music-player contributors <music-player@example.invalid> - 0.1.0-1
- Initial release
