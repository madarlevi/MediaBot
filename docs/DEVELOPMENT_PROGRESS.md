# Development progress

**Verified** = seen working in the running program (end-to-end test). **Tested** = automated tests against code or mock services only. **Implemented** = written, not specifically tested.

| Feature | Status | Note |
|---|---|---|
| Loading files, folders, native dialog, recursive scan | Verified | |
| Drag and drop | Tested | drop event simulated; not dragged from Explorer |
| Movie and TV recognition, Hungarian titles, multi-episode | Verified | mock TMDB; live service untested |
| Confidence, manual match, manual names | Verified | |
| Title or ID by hand: Shift + Match, question when nothing is found, IDs and links | Verified | mock services |
| TheTVDB: movies, series, episode lists, key test | Verified | mock service; live service untested |
| Movie and series mode per service | Verified | |
| Remembered matches | Tested | |
| Metadata cache, rate limiting, retry | Tested | |
| Posters | Implemented | mock has no images |
| Naming formats, live preview, presets | Verified | |
| Saved name formats: save, choose, delete | Verified | |
| Preset editor | Verified | |
| Preview, conflict detection, confirmation | Verified | |
| Rename, copy | Verified | |
| Move, hardlink | Tested | core tests |
| Movie/show/season folders, destinations | Verified | |
| Progress, cancel, exact partial report | Verified | |
| History, undo, crash recovery | Verified | |
| 10,000 files without freezing | Verified | |
| Network path | Verified | local admin share only |
| Subtitle search, hash match, download, encoding | Verified | mock OpenSubtitles; live service untested |
| Batch subtitle download | Verified | mock OpenSubtitles |
| Existing subtitle detection | Verified | never overwritten |
| Episode lists, list generator | Verified | |
| Checksums: create, verify | Verified | |
| Duplicates, media information | Verified | |
| First-run key prompt, key removal, About page | Verified | |
| Settings, connection tests, Credential Manager | Verified | live TMDB: rejection of an invalid key only |
| Linux keyring | Verified | GNOME Keyring; KWallet untested |
| English and Hungarian interface, following the system | Verified | the language of the system is set by the test; the real one is read by the installed-copy check |
| EXE installer: install, reinstall, start, uninstall | Verified | not code-signed |
| Portable version | Verified | |
| MSI installer | Implemented | content extracted and started; not installed |

## Not started
Music, AniDB/TVmaze/OMDb, alternative episode orders, archive extraction, split parts, symlink/keeplink, SHA3, artwork/NFO and other post-processing, scripting and command line, subtitle upload, code signing, MediaInfo (FFprobe is used).
