# Testing

All tests use synthetic files and temporary folders. Never point them at a real collection.

| Suite | Command | Covers |
|---|---|---|
| Core | `bash tools/test-core.sh` | parsing, formats, planning, journal, undo, encodings, hashes, API clients against mock servers, 10,000 real files |
| Window logic | `cargo test -p mediabot-desktop` | selection, settings, saved formats, translations, questions |
| End to end (Windows) | `cargo build -p mediabot-desktop`, then `node desktop/e2e/run.mjs target/debug/mediabot.exe` | the real program, driven through its window, with mock TMDB, TheTVDB and OpenSubtitles |
| Linux window | `node desktop/e2e/linux.mjs <program> <folder for pictures>` | Shift + Match, choosing and renaming with mouse and keyboard, a folder from the desktop portal (`portal.py` stands in for it); needs Xvfb, xdotool, ImageMagick, dbus, python3-dbus, python3-gi |
| Linux packages | `bash packaging/linux/test.sh <packages> <folder for pictures>` as root in a throw-away container | install, start, remove |
| Recycle Bin | `node desktop/e2e/run.mjs <exe> trash` | undo of a copy; leaves one 4-byte file in the bin |
| Installed copy | `node desktop/e2e/installed.mjs <exe>` | normal mode, native dialog, Credential Manager, live TMDB rejection; refuses to run if user data or a stored key exists |

End-to-end scenarios (`rename` and `tools` in Hungarian, `english` and `scale` in English) run side by side and can be named individually. A failure saves `testdata/e2e/fail-<scenario>.png`. Test windows give the keyboard back to the program you are working in. FFmpeg and Python must be on `PATH`. The network test uses `\\localhost\C$` and says SKIPPED when it is unavailable.

The `Packages` workflow builds every download, installs it on its own system and starts it.

## Results for 2.1.0, 2026-12-22, Windows 11 Pro 26200
- End to end 53/53; window logic 13/13; core tests pass on Windows and Linux
- EXE installer: installed over 1.0.0, then uninstalled; settings are kept
- deb, rpm, Arch package, AppImage and tar.gz: started in containers with Ubuntu 22.04, Debian 13, Fedora 45, openSUSE Tumbleweed and Arch
- Linux keyring: a key was stored in GNOME Keyring and not in the database
- 10,000 files: matched in about 0.7 s with a warm mock server and two distinct titles; longest UI pause about 10 ms

## Not tested
- Successful matching against the live TMDB, and anything against the live TheTVDB and OpenSubtitles. They were tested against mock servers written from the public API documentation.
- Linux on a real desktop: Wayland, the real file dialog, dragging files, KWallet. The tests use a virtual X11 screen.
- Windows 10, display scaling above 125 %, high contrast and screen readers. The tests send the drop event directly rather than dragging from Explorer.
- A remote file server; only a local administrative share was used.
