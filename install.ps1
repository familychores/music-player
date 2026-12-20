# Super Femboy Music Player — простая установка для новичков (Windows 10/11 x64).
#
# Запуск в PowerShell:
#   irm https://raw.githubusercontent.com/familychores/music-player/master/install.ps1 | iex
#
# Переменные окружения (необязательно):
#   $env:MUSIC_PLAYER_VERSION = "0.3.1"   # конкретная версия
#   $env:MUSIC_PLAYER_NO_LAUNCH = "1"     # не запускать плеер после установки
#
# Скрипт скачивает готовый zip последнего релиза, распаковывает его в
# %LOCALAPPDATA%\Programs\music-player, создаёт ярлыки в меню «Пуск» и на
# рабочем столе, кладёт yt-dlp.exe в %LOCALAPPDATA%\music-player\bin и
# запускает плеер. Права администратора не нужны.

$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"
try {
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
} catch {
}

$Repo = "familychores/music-player"
$Headers = @{ "User-Agent" = "music-player-installer" }
$Version = $env:MUSIC_PLAYER_VERSION
if ($Version) {
    $Version = $Version.TrimStart([char[]]"vV")
}

function Write-Step([string]$Text) {
    Write-Host ""
    Write-Host "  <3 $Text" -ForegroundColor Magenta
}

if (-not $Version) {
    Write-Step "Узнаю последний релиз..."
    $release = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases/latest" -Headers $Headers
    $asset = $release.assets |
        Where-Object { $_.name -like "music-player-*-windows-x86_64.zip" } |
        Select-Object -First 1
    if (-not $asset) {
        throw "В последнем релизе нет сборки для Windows (x86_64)."
    }
    $Version = $release.tag_name.TrimStart([char[]]"vV")
    $assetUrl = $asset.browser_download_url
} else {
    $assetUrl = "https://github.com/$Repo/releases/download/v$Version/music-player-$Version-windows-x86_64.zip"
}

$InstallDir = Join-Path $env:LOCALAPPDATA "Programs\music-player"
$BinDir = Join-Path $env:LOCALAPPDATA "music-player\bin"
$ZipPath = Join-Path $env:TEMP "music-player-$Version-windows-x86_64.zip"
$ExtractDir = Join-Path $env:TEMP ("music-player-install-" + [guid]::NewGuid().ToString("N"))

Write-Step "Скачиваю Music Player $Version..."
Invoke-WebRequest -UseBasicParsing -Uri $assetUrl -OutFile $ZipPath -Headers $Headers

Write-Step "Распаковываю в $InstallDir ..."
if (Test-Path $ExtractDir) {
    Remove-Item -Recurse -Force $ExtractDir
}
Expand-Archive -Path $ZipPath -DestinationPath $ExtractDir -Force
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null

# Останавливаем только запущенную установленную копию, чтобы заменить exe.
Get-Process -Name "music-player" -ErrorAction SilentlyContinue |
    Where-Object {
        $_.Path -and $_.Path.StartsWith($InstallDir, [System.StringComparison]::OrdinalIgnoreCase)
    } |
    Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

Get-ChildItem -Path $ExtractDir | ForEach-Object {
    Copy-Item -Path $_.FullName -Destination $InstallDir -Recurse -Force
}
$ExePath = Join-Path $InstallDir "music-player.exe"
if (-not (Test-Path $ExePath)) {
    throw "В архиве не найден music-player.exe"
}
Unblock-File -Path $ExePath -ErrorAction SilentlyContinue

Write-Step "Создаю ярлыки..."
$IconPath = Join-Path $InstallDir "music-player.ico"
if (-not (Test-Path $IconPath)) {
    $IconPath = $ExePath
}
$shell = New-Object -ComObject WScript.Shell
function New-MusicPlayerShortcut([string]$LinkPath) {
    $parent = Split-Path -Parent $LinkPath
    if (-not (Test-Path $parent)) {
        New-Item -ItemType Directory -Force -Path $parent | Out-Null
    }
    $shortcut = $shell.CreateShortcut($LinkPath)
    $shortcut.TargetPath = $script:ExePath
    $shortcut.WorkingDirectory = $script:InstallDir
    $shortcut.IconLocation = "$script:IconPath,0"
    $shortcut.Description = "Super Femboy Music Player"
    $shortcut.Save()
}
$startMenu = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
New-MusicPlayerShortcut (Join-Path $startMenu "Music Player.lnk")
$desktop = [Environment]::GetFolderPath("Desktop")
if ($desktop) {
    New-MusicPlayerShortcut (Join-Path $desktop "Music Player.lnk")
}

Write-Step "Ставлю yt-dlp (для YouTube / VK / SoundCloud)..."
$YtDlpPath = Join-Path $BinDir "yt-dlp.exe"
$needYtDlp = $true
if (Test-Path $YtDlpPath) {
    try {
        & $YtDlpPath --version *> $null
        if ($LASTEXITCODE -eq 0) {
            $needYtDlp = $false
        }
    } catch {
    }
}
if ($needYtDlp) {
    $part = "$YtDlpPath.part"
    try {
        New-Item -ItemType Directory -Force -Path $BinDir | Out-Null
        Invoke-WebRequest -UseBasicParsing -Uri "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe" -OutFile $part -Headers $Headers
        if ((Get-Item $part).Length -lt 1024) {
            throw "файл слишком маленький"
        }
        Move-Item -Force -Path $part -Destination $YtDlpPath
        Unblock-File -Path $YtDlpPath -ErrorAction SilentlyContinue
    } catch {
        Write-Host "  Не получилось заранее скачать yt-dlp ($($_.Exception.Message)). Плеер сам попробует скачать его при первой загрузке по ссылке." -ForegroundColor Yellow
        Remove-Item -Force -ErrorAction SilentlyContinue $part
    }
}

Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $ExtractDir
Remove-Item -Force -ErrorAction SilentlyContinue $ZipPath

Write-Step "Music Player $Version установлен! Ищите ярлык «Music Player» в меню «Пуск» и на рабочем столе."
Write-Host "  Запустить вручную: `"$ExePath`"" -ForegroundColor DarkGray

if ($env:MUSIC_PLAYER_NO_LAUNCH -ne "1") {
    Start-Process -FilePath $ExePath -WorkingDirectory $InstallDir
}
