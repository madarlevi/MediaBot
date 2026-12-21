# Testing

All tests use synthetic files and temporary folders. Never point them at a real collection.

| Suite | Command | Covers |
|---|---|---|
| Core (Rust) | `bash tools/test-core.sh` | parsing, templates, planning, journal, undo, encodings, hashes, API clients against mock servers, 10,000 real files |
| UI (Vitest) | `npm test` | selection, settings, translations, rename flow, conflicts, missing key |
| Types | `npm run typecheck` | |
| End to end | `npx tauri build --debug --no-bundle`, then `node tools/e2e/run.mjs target/debug/mediabot.exe` | the real program, driven through its window, with a mock TMDB/OpenSubtitles |
| Recycle Bin | `node tools/e2e/run.mjs <exe> trash` | undo of a copy; leaves one 4-byte file in the bin |
| Installed copy | `node tools/e2e/installed.mjs <exe>` | normal mode, native dialog, Credential Manager, live TMDB rejection; refuses to run if user data exists |

End-to-end scenarios (`rename`, `tools`, `scale`) run side by side and can be named individually. A failure saves `testdata/e2e/fail-<scenario>.png`. FFmpeg and Python must be on `PATH`. The network test uses `\\localhost\C$` and says SKIPPED when it is unavailable.

## Results, 2026-12-22, Windows 11 Pro 26200
- Core 46/46, UI 18/18, typecheck clean
- End to end 33/33 on the current build (30/30 on the installed copy, before three steps were added); Recycle Bin 1/1; the 11 `tools` steps also on the executable from the MSI
- Installed copy 8/8; install, reinstall over it (data kept) and uninstall (program removed, data kept) worked with the EXE installer
- 10,000 files: matched in about 1.2 s with a warm mock server and two distinct titles; longest UI pause 44–100 ms. The core test with many distinct titles took 9.6 s for 240 requests; renaming 10,000 files about 8 s
- Killed during a batch: 250 files moved on disk, 250 in the journal, all undone

## Not tested
- Successful matching against the live TMDB, and anything against live OpenSubtitles: no keys were available. Both were tested against mock servers written from the public API documentation.
- Installing the MSI (needs administrator rights). Its content was extracted and the program in it was run.
- A remote file server; only a local administrative share was used.
- Windows 10, high contrast and screen readers. The tests send the drop event directly rather than dragging from Explorer.
