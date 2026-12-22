<div align="center">
<img src="assets/icon-128.png" width="96" alt="">

# MediaBot

**Recognises your movies and TV series, renames and organizes them, and finds subtitles.**
Free and open source, for Windows and Linux. A small native program, not a web page in a wrapper.

[![CI](https://github.com/madarlevi/MediaBot/actions/workflows/ci.yml/badge.svg)](https://github.com/madarlevi/MediaBot/actions/workflows/ci.yml)
[![CodeQL](https://github.com/madarlevi/MediaBot/actions/workflows/codeql.yml/badge.svg)](https://github.com/madarlevi/MediaBot/actions/workflows/codeql.yml)
[![Release](https://img.shields.io/github/v/release/madarlevi/MediaBot)](https://github.com/madarlevi/MediaBot/releases/latest)
[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg)](LICENSE)

[Install](#install) · [Features](#features) · [User guide](docs/USER_GUIDE.md) · [Contributing](CONTRIBUTING.md) · [Magyarul](#magyarul)
</div>

![Files on the left, recognised names on the right](docs/screenshots/mediabot/rename-matched.png)

`Inception.2010.1080p.BluRay.x264-GRP.mkv` → `Inception (2010).mkv`, or `Eredet (2010).mkv` with Hungarian titles

## Features
- **Matching** through TMDB or TheTVDB, with titles in English, Hungarian and other languages. It shows how sure it is and asks when several titles fit.
- **Nothing found?** Hold Shift while pressing Match to type the title yourself, or paste a TMDB, TheTVDB or IMDb ID or link. Films and series have separate modes.
- **Rename, move, copy or hardlink** into movie, show and season folders, with your own [name formats](docs/USER_GUIDE.md#formats). Save as many formats as you like, for example one for your own releases.
- **Careful with your files:** every change is previewed and confirmed, nothing is ever overwritten, and any operation can be undone, even after a crash.
- **Subtitles** in English and Hungarian from OpenSubtitles.com, matched to your exact file where possible.
- **Tools:** episode lists, SFV/MD5/SHA checksums, duplicate finder, media information, list generator.
- Handles 10,000 files at once. Interface in English and Hungarian; it follows the language of your system, and you can change it in the settings.

| Unsure? It asks | Name formats with live preview |
|---|---|
| ![Choosing between two films with the same title](docs/screenshots/mediabot/disambiguation.png) | ![Format editor](docs/screenshots/mediabot/format-saved.png) |

| Your own title, TheTVDB, or an ID | A mode for films and one for series |
|---|---|
| ![Searching TheTVDB with a typed title](docs/screenshots/mediabot/match-tvdb.png) | ![Menu with movie and series modes](docs/screenshots/mediabot/fetch-menu.png) |

## Install
1. Download from the [latest release](https://github.com/madarlevi/MediaBot/releases/latest):

   | System | File |
   |---|---|
   | Windows 10/11 | **`MediaBot-Setup.exe`** (no administrator rights needed), `MediaBot-Setup.msi` (all users), `MediaBot-Portable.zip` |
   | Any Linux | `.AppImage`, `.tar.gz` |
   | Debian, Ubuntu, Mint | `.deb`: `sudo apt install ./mediabot_*.deb` |
   | Fedora, openSUSE | `.rpm`: `sudo dnf install ./mediabot-*.rpm` |
   | Arch | `.pkg.tar.zst`: `sudo pacman -U mediabot-*.pkg.tar.zst` |
2. The files are not code-signed, so Windows may warn about an unknown publisher. You can [verify the download](SECURITY.md#checking-a-download).
3. Start MediaBot and press **Set up keys**.

| Key | Needed for | Cost |
|---|---|---|
| [TMDB](https://www.themoviedb.org/settings/api) | recognising movies and series | free |
| [TheTVDB](https://www.thetvdb.com/dashboard/account/apikey) | optional second source, or instead of TMDB | depends on the key type |
| [OpenSubtitles.com](https://www.opensubtitles.com/en/consumers) | subtitles | free, with a daily limit |

![Key settings](docs/screenshots/mediabot/settings-providers.png)

Keys are kept in Windows Credential Manager or the Linux keyring and sent only to their own service. Details: [API setup](docs/API_SETUP.md).

## Status
The files in the table belong to version 2.0, which brings the native window, TheTVDB, saved formats and the Linux packages. Version 1 has only the two Windows installers and needs WebView2; installing 2.0 over it keeps settings, history and keys.

MediaBot is covered by automated tests, including the real program running against mock services, but it has had little use with the live services so far. Try it on a copy of a few files first, and please [report](https://github.com/madarlevi/MediaBot/issues/new/choose) wrong matches. [What is tested and what is missing](docs/DEVELOPMENT_PROGRESS.md)

## Development
Rust with a [Slint](https://slint.dev) interface.
```
cargo run -p mediabot-desktop
```
[Contributing](CONTRIBUTING.md) · [Architecture](docs/ARCHITECTURE.md) · [Testing](docs/TESTING.md) · [Security](SECURITY.md) · [Changelog](CHANGELOG.md)

## Magyarul
A MediaBot felismeri a filmjeidet és sorozataidat, magyar címmel átnevezi és mappákba rendezi őket, és feliratot keres hozzájuk. Minden változtatást előre megmutat, soha nem ír felül fájlt, és minden művelet visszavonható. Telepítés után a **Kulcsok megadása** gombbal add meg az ingyenes TMDB-kulcsodat (vagy a TheTVDB-kulcsodat). Ha nem talál valamit, nyomd meg a Párosítást Shifttel, és írd be a címet vagy az azonosítót. A saját fájlnévformátumaidat névvel elmentheted. A felület magyar rendszeren magyarul indul, a nyelvet a Beállítások → Általános lapon válthatod. Windowson és Linuxon is fut. Hibát magyarul is [bejelenthetsz](https://github.com/madarlevi/MediaBot/issues/new/choose).

![A MediaBot magyarul](docs/screenshots/mediabot/rename-hungarian.png)

## License and credits
[GPL-3.0-or-later](LICENSE) © 2026 Levente Madár

This product uses the TMDB API but is not endorsed or certified by TMDB. Metadata provided by [TheTVDB](https://www.thetvdb.com); please consider adding missing information or subscribing. Subtitles come from OpenSubtitles.com. MediaBot was inspired by the workflow of FileBot but is an independent program with its own code and artwork, and is not affiliated with FileBot, TMDB, TheTVDB or OpenSubtitles.
