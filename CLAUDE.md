# MediaBot

Native desktop app for Windows and Linux: `core/` (Rust logic), `desktop/` (Slint window). See docs/ARCHITECTURE.md.

## Commands
- `bash tools/test-core.sh` core tests in parallel; `cargo test -p mediabot-desktop`
- `cargo build -p mediabot-desktop && node desktop/e2e/run.mjs target/debug/mediabot.exe [rename|tools|english|scale]`
- `cargo build --release -p mediabot-desktop`, then `bash packaging/windows/build.sh release` or `bash packaging/linux/build.sh release`

## Rules
- File changes only through `core/src/ops.rs`: plan, confirm, journal, execute. Never add an overwrite or delete path; `std::fs::rename` replaces files, so do not use it for media.
- Never test on real media. Fixtures go under `testdata/` (ignored).
- Secrets stay in Credential Manager or the Linux keyring and never reach the UI, logs or database.
- Logic goes in `core` or `desktop/src/logic.rs`, not in the window code.
- No web view: low memory use is the point of the native window.
- Every UI text needs both languages in `desktop/i18n.json`.
- FileBot is reference only: no code or artwork from it.
- In docs/DEVELOPMENT_PROGRESS.md, "Verified" means seen working in the running program.
