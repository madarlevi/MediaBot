## What and why

<!-- What changes for the user? Link the issue: Fixes #123 -->

## How it was tested

<!-- Commands you ran, and what you tried in the app. Add a screenshot for visible changes. -->

## Checklist

- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `bash tools/test-core.sh` and `cargo test -p mediabot-desktop` pass
- [ ] New behaviour has a test
- [ ] New interface text exists in Hungarian and English
- [ ] File changes still go through `core/src/ops.rs`, and nothing can overwrite a file
- [ ] No API keys, personal paths or real media in the change
