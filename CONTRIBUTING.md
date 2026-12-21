# Contributing

Thank you for helping. Issues and pull requests are welcome in English or Hungarian. Everyone follows the [Code of Conduct](CODE_OF_CONDUCT.md).

## Before you start
- **Bug:** search the [issues](https://github.com/madarlevi/MediaBot/issues), then open one with the exact file name that fails.
- **Larger change:** open an issue first, so we agree on the direction before you spend time on it.
- **Security problem:** follow [SECURITY.md](SECURITY.md), never a public issue.

## Setup
Windows 10/11 with Node 24, stable Rust (MSVC) and the Visual Studio C++ build tools. The tests also need Python 3, FFmpeg and Git Bash.
```
git clone https://github.com/madarlevi/MediaBot.git
cd MediaBot
npm install
npx tauri dev
```
The code layout is explained in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Checks
| Command | What |
|---|---|
| `npm run format` | formats everything |
| `npm run typecheck`, `npm test` | interface |
| `npm run test:core` | core logic (from Git Bash) |
| `cargo clippy --workspace --all-targets -- -D warnings` | Rust lint |
| `npx tauri build --debug --no-bundle`, then `npm run test:e2e` | the real app, against mock services; no API key needed |

## Rules that protect users' files
1. Media files are changed only through `core/src/ops.rs`: plan, confirm, journal, execute.
2. Nothing may overwrite or automatically delete a file.
3. Test only with generated files under `testdata/`, never with a real collection.
4. API keys never reach the interface, logs, database or tests.

## Pull requests
1. Branch from `main` (or your fork) and keep one topic per pull request.
2. Add a test for new behaviour, and both languages for new text (`src/i18n.ts`).
3. Fill in the template. All CI checks must pass; a maintainer reviews and squash-merges.

Do not copy code, artwork or text from FileBot or other software unless its licence is compatible with the GPL.

## Licence
By contributing you agree that your work is published under [GPL-3.0-or-later](LICENSE).

## Releasing (maintainers)
1. In a pull request, set the new version in `package.json`, `src-tauri/tauri.conf.json`, `core/Cargo.toml` and `src-tauri/Cargo.toml`, and update `CHANGELOG.md`.
2. After the merge: `git tag v1.2.0 && git push origin v1.2.0`.
3. The workflow builds a **draft** release. Install and try it, then publish.
