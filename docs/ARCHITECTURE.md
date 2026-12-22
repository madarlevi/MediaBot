# Architecture

```
desktop/        the window (Slint, drawn by the CPU, no web view)
  ui/                      layout and look; no logic
  src/ui, rename, tools, settings   what the panels do
  src/logic                rules without a window, unit tested
  src/commands, state      calls into core, credentials, running jobs
  src/shell                what differs between Windows and Linux
packaging/      installers and Linux packages
core/           all logic, no user interface
  parse, text, matcher     file name -> title -> match
  provider, tmdb, tvdb     the metadata services behind one interface
  template                 naming language
  ops, db                  plan, execute, journal, undo
  opensubtitles, http      other API clients
  scan, media, subs, hash, dupes
```

## File safety (`core/src/ops.rs`)
1. **Plan:** each target is checked for duplicates, existing files, cycles, missing sources, bad or too long paths.
2. **Confirm:** the UI shows the plan; nothing runs without it.
3. **Execute:** the plan is checked again and the whole batch is written to SQLite before the first change. Moves use `MoveFileExW` without the replace flag, on Linux `renameat2` with `RENAME_NOREPLACE`. Copies go to a `.mediabot-*.part` file, are verified, then moved into place. There is no overwrite path in the code.
4. **Recover:** at start-up an unfinished batch is compared with the disk and marked interrupted. A single-instance guard stops a second window from doing this to a running batch.
5. **Undo:** in reverse order, only when the file is still the one we wrote and the original name is free. Undoing a copy sends the copy to the Recycle Bin.

## Matching
One search per distinct title, shared by all its files. The score combines title similarity, year and popularity; close candidates and titles without a result become a question. With Shift every title is a question. Confirmed choices are stored. Hungarian placeholder episode titles fall back to English.

## Network
One client per service with request spacing, retry and `Retry-After` support; TMDB and TheTVDB answers are cached in SQLite. Requests carry only the generic agent `MediaBot v1.0.0`. The subtitle file host never receives the API key or login token.

## Data
- Database: `%APPDATA%\app.mediabot.desktop\mediabot.db`, on Linux `~/.local/share/mediabot/mediabot.db`
- Portable mode: with `portable.txt` beside the program, the database goes to `data` in the same folder
- Secrets: Windows Credential Manager or the Secret Service (GNOME Keyring, KWallet); the UI only learns whether they exist.
- Test mode: `MEDIABOT_DATA` selects another data folder and keeps secrets in memory. Only then are `MEDIABOT_TMDB_URL`, `MEDIABOT_TVDB_URL` and `MEDIABOT_OS_URL` honoured.

## Long jobs
Commands take a job id, report progress at most every 60 ms and can be cancelled between files.
