<div align="center">
<img src="src-tauri/icons/128x128.png" width="96" alt="">

# MediaBot

**Recognises your movies and TV series, renames and organizes them, and finds subtitles.**
Free and open source, for Windows.

[![CI](https://github.com/madarlevi/MediaBot/actions/workflows/ci.yml/badge.svg)](https://github.com/madarlevi/MediaBot/actions/workflows/ci.yml)
[![CodeQL](https://github.com/madarlevi/MediaBot/actions/workflows/codeql.yml/badge.svg)](https://github.com/madarlevi/MediaBot/actions/workflows/codeql.yml)
[![Release](https://img.shields.io/github/v/release/madarlevi/MediaBot)](https://github.com/madarlevi/MediaBot/releases/latest)
[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg)](LICENSE)

[Install](#install) · [Features](#features) · [User guide](docs/USER_GUIDE.md) · [Contributing](CONTRIBUTING.md) · [Magyarul](#magyarul)
</div>

![Files on the left, recognised names on the right](docs/screenshots/mediabot/rename-matched.png)

`Inception.2010.1080p.BluRay.x264-GRP.mkv` → `Eredet (2010).mkv`

## Features
- **Matching** through TMDB, with titles in Hungarian, English and other languages. It shows how sure it is and asks when several titles fit.
- **Rename, move, copy or hardlink** into movie, show and season folders, with your own [name formats](docs/USER_GUIDE.md#formats) and presets.
- **Careful with your files:** every change is previewed and confirmed, nothing is ever overwritten, and any operation can be undone, even after a crash.
- **Subtitles** in Hungarian and English from OpenSubtitles.com, matched to your exact file where possible.
- **Tools:** episode lists, SFV/MD5/SHA checksums, duplicate finder, media information, list generator.
- Handles 10,000 files at once. Interface in Hungarian and English.

| Unsure? It asks | Name formats with live preview |
|---|---|
| ![Choosing between two films with the same title](docs/screenshots/mediabot/disambiguation.png) | ![Format editor](docs/screenshots/mediabot/format-editor.png) |

## Install
1. Download from the [latest release](https://github.com/madarlevi/MediaBot/releases/latest):
   - **`MediaBot-Setup.exe`**: normal installation, no administrator rights needed
   - **`MediaBot-Portable.zip`**: no installation; unpack and start `mediabot.exe`
   - `MediaBot-Setup.msi`: for all users, needs administrator rights
2. The files are not code-signed, so Windows may warn about an unknown publisher. You can [verify the download](SECURITY.md#checking-a-download).
3. Start MediaBot and press **Set up keys**.

| Key | Needed for | Cost |
|---|---|---|
| [TMDB](https://www.themoviedb.org/settings/api) | recognising movies and series | free |
| [OpenSubtitles.com](https://www.opensubtitles.com/en/consumers) | subtitles | free, with a daily limit |

![Key settings](docs/screenshots/mediabot/settings-providers.png)

Keys are kept in Windows Credential Manager and sent only to their own service. Details: [API setup](docs/API_SETUP.md).

## Status
Version 1.0 is new. It is covered by automated tests, including the real program running against mock services, but it has had little use with the live services so far. Try it on a copy of a few files first, and please [report](https://github.com/madarlevi/MediaBot/issues/new/choose) wrong matches. [What is tested and what is missing](docs/DEVELOPMENT_PROGRESS.md)

## Development
Rust and Tauri 2 with a React and TypeScript interface.
```
npm install
npx tauri dev
```
[Contributing](CONTRIBUTING.md) · [Architecture](docs/ARCHITECTURE.md) · [Testing](docs/TESTING.md) · [Security](SECURITY.md) · [Changelog](CHANGELOG.md)

## Magyarul
A MediaBot felismeri a filmjeidet és sorozataidat, magyar címmel átnevezi és mappákba rendezi őket, és feliratot keres hozzájuk. Minden változtatást előre megmutat, soha nem ír felül fájlt, és minden művelet visszavonható. Telepítés után a **Kulcsok megadása** gombbal add meg az ingyenes TMDB-kulcsodat. Hibát magyarul is [bejelenthetsz](https://github.com/madarlevi/MediaBot/issues/new/choose).

## License and credits
[GPL-3.0-or-later](LICENSE) © 2026 Levente Madár

This product uses the TMDB API but is not endorsed or certified by TMDB. Subtitles come from OpenSubtitles.com. MediaBot was inspired by the workflow of FileBot but is an independent program with its own code and artwork, and is not affiliated with FileBot, TMDB or OpenSubtitles.
