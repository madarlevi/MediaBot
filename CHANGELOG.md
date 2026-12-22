# Changelog

Format: [Keep a Changelog](https://keepachangelog.com). Versions follow [Semantic Versioning](https://semver.org).

## [2.1.0]
### Added
- The interface follows the language of the system. Settings → General offers System language, English and Hungarian.
### Changed
- A new installation starts with titles, subtitles and presets in the language of the system. Existing settings stay as they are, so anyone who already uses MediaBot keeps the current language until they choose another.
- "1 file" instead of "1 files" in English. A missing or locked file is explained in the language of the program when checking checksums.
- Linux: a newer library opens the file dialog of the desktop. The packages now also ask for libdbus.

## [2.0.0]
### Changed
- A new native window replaces the web view. MediaBot uses far less memory and no longer needs WebView2. Settings, history and keys of version 1 are kept.
### Added
- TheTVDB as a second source for movies and series.
- Shift + Match, or "Enter title or ID…": type the title yourself. A TMDB, TheTVDB or IMDb ID or link also works, and MediaBot asks when it finds nothing.
- Separate movie and series modes for each service, and a default service for each.
- Named file name formats, with new variables `{channels}`, `{audio}` and `{tvdbid}`.
- Linux: AppImage, tar.gz, deb, rpm and Arch packages.

## [1.1.0] (not published)
### Added
- Portable version: `MediaBot-Portable.zip` keeps settings and history beside the program.
- A message explains why MediaBot cannot start, for example when its folder is read-only.

## [1.0.0]
First version: movie and TV matching through TMDB, renaming and organizing with preview, history and undo, subtitles from OpenSubtitles.com, episode lists, checksums, duplicates, media information, Hungarian and English interface.
