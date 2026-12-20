Super Femboy Music Player for Windows 10/11 (x64)
==================================================

This is a portable build: extract the archive into any folder (for example,
C:\Users\YourName\Music Player) and run music-player.exe.

If SmartScreen shows the blue "Windows protected your PC" window, click
"More info" -> "Run anyway". The build is not signed with a certificate,
so Windows checks it this way.

Interface language
------------------
The application interface is currently in Russian. The main controls are:
- Play / pause: the large round button in the middle;
- Previous / next: the buttons beside it;
- Add files: the button with a plus on the Player tab;
- Download from link: the button with a link icon on the Player tab;
- Settings, Effects and Themes: the vertical tabs on the right.

What it can do
--------------
- mp3, ogg, flac, wav, mp4 and m4a (AAC);
- download tracks from links: YouTube, VK, SoundCloud and other sites via
  yt-dlp, plus direct links to mp3 / ogg / flac / wav / mp4 / m4a;
- effects (gain, speed, bass boost, reverb, echo, 8D audio);
- nine themes, PNG / JPEG / GIF backgrounds, covers and a spinning vinyl;
- weather (rain / snow) and a draggable always-on-top overlay.

Links and yt-dlp
----------------
On the first download from a YouTube / VK / SoundCloud link the player
downloads yt-dlp.exe into:
  %LOCALAPPDATA%\music-player\bin\yt-dlp.exe
Only curl.exe is required for that, and Windows 10/11 already includes it.
If ffmpeg.exe is available in PATH, downloaded audio is converted to mp3;
without ffmpeg the player keeps the best compatible format
(m4a, mp3, ogg, flac or wav).

Where tracks and settings are stored
------------------------------------
- Downloaded tracks: C:\Users\YourName\Music\Music Player
- Settings: %APPDATA%\MusicPlayer\music-player\config\config.toml

Installing shortcuts with one command
-------------------------------------
Open PowerShell and paste:

  irm https://raw.githubusercontent.com/familychores/music-player/master/install.ps1 | iex

The script installs the player into %LOCALAPPDATA%\Programs\music-player and
creates "Music Player" shortcuts in the Start menu and on the desktop.

Overlay
-------
Enable the overlay on the Player tab or in Settings. It appears at the top
center of the screen and can be dragged by its card. If "click-through" is
enabled, the mouse passes through and dragging is disabled; turn it off to
move the overlay.

License
-------
GPL-3.0-or-later (see LICENSE). The Nunito and Comfortaa fonts are under
SIL OFL 1.1; their texts are in the repository under
crates/app/assets/fonts/. Source code:
https://github.com/familychores/music-player
