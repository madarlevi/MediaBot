# MediaBot

Tauri 2 desktop app: `core/` (Rust logic), `src-tauri/` (thin commands), `src/` (React UI). See docs/ARCHITECTURE.md.

## Commands
- `bash tools/test-core.sh` core tests in parallel; `npm test`; `npm run typecheck`
- `npx tauri build --debug --no-bundle && node tools/e2e/run.mjs target/debug/mediabot.exe [rename|tools|scale]`
- `npx tauri build`, then copy the bundles to `release/`

## Rules
- File changes only through `core/src/ops.rs`: plan, confirm, journal, execute. Never add an overwrite or delete path; `std::fs::rename` replaces files on Windows, so do not use it for media.
- Never test on real media. Fixtures go under `testdata/` (ignored).
- Secrets stay in Credential Manager and never reach the UI, logs or database.
- Logic goes in `core`, not in commands or components. Command types are mirrored by hand in `src/types.ts`.
- Every UI text needs both languages in `src/i18n.ts`.
- FileBot is reference only: no code or artwork from it.
- In docs/DEVELOPMENT_PROGRESS.md, "Verified" means seen working in the running program.
