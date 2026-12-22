# Architecture

```
src/            React UI: panels, dialogs, i18n. Never touches files.
  api.ts        one typed function per backend command
src-tauri/      thin Tauri commands, credentials, job registry
core/           all logic, no Tauri dependency
  parse, text, matcher     file name -> title -> TMDB match
  template                 naming language
  ops, db                  plan, execute, journal, undo
  tmdb, opensubtitles, http  API clients
  scan, media, subs, hash, dupes
```

## File safety (`core/src/ops.rs`)
1. **Plan:** each target is checked for duplicates, existing files, cycles, missing sources, bad or too long paths.
2. **Confirm:** the UI shows the plan; nothing runs without it.
3. **Execute:** the plan is checked again and the whole batch is written to SQLite before the first change. Moves use `MoveFileExW` without the replace flag. Copies go to a `.mediabot-*.part` file, are verified, then moved into place. There is no overwrite path in the code.
4. **Recover:** at start-up an unfinished batch is compared with the disk and marked interrupted. A single-instance guard stops a second window from doing this to a running batch.
5. **Undo:** in reverse order, only when the file is still the one we wrote and the original name is free. Undoing a copy sends the copy to the Recycle Bin.

## Matching
One search per distinct title, shared by all its files. The score combines title similarity, year and popularity; close candidates become a question. Confirmed choices are stored. Hungarian placeholder episode titles fall back to English.

## Network
One client per service with request spacing, retry and `Retry-After` support; TMDB answers are cached in SQLite. Requests carry only the generic agent `MediaBot v1.0.0`. The subtitle file host never receives the API key or login token.

## Data
- Database: `%APPDATA%\app.mediabot.desktop\mediabot.db`
- Portable mode: with `portable.txt` beside the program, the database and web view data go to `data` in the same folder
- Secrets: Windows Credential Manager; the UI only learns whether they exist.
- Test mode: `MEDIABOT_DATA` selects another data folder and keeps secrets in memory. Only then are `MEDIABOT_TMDB_URL` and `MEDIABOT_OS_URL` honoured.

## Long jobs
Commands take a job id, report progress at most every 60 ms and can be cancelled between files.
