# FileBot feature analysis

Observed on the installed, licensed **FileBot 5.3.0 (r11096)** on Windows 11, using synthetic files only. Screenshots are in `docs/screenshots/filebot/`: 50 PNGs, of which `file-organization/action-copy-move-link-menu.png` is a copy of `settings/rename-options-menu.png`, so 49 distinct captures.

The screenshots and command logs named here show third-party software, so they are kept by the author and are **not part of this repository**.

**How to read this.** *Verified* = seen working on screen. *Seen, not run* = the control or option was visible but not executed. *CLI help* = only listed in `docs/research/filebot-cli-help.txt`. The "MediaBot" lines describe our design, not FileBot.

**Method.** The REA tool could only see FileBot's outer window (it is a Java Swing application whose content is hidden from UI Automation), so the interface was driven with normal mouse and keyboard input through `tools/inspect/jab.py` and recorded as screenshots. FileBot was not decompiled, patched or unpacked.

## 1. Loading files — verified
- **Does:** fills the *Original Files* list. **Access:** Rename → Load, or drag and drop.
- **Steps:** Load → *Select Folder* or *Select Files* → native Windows dialog → files appear with an extension badge.
- **Settings:** none in the dialog. **Input/output:** paths → list rows.
- **Screenshots:** `dialogs/load-files.png`, `movie-matching/files-loaded.png`, `main-interface/original-files-context-menu.png`
- **MediaBot:** same menu, drag and drop, recursive scan (can be switched off), video and subtitle files only, no duplicates.
- **Test:** 10,000 files, accented names, unreadable folder, same file twice.

## 2. Movie matching — verified
- **Does:** identifies movies and proposes names. **Access:** Match, *Fetch Data*, or right click on New Names.
- **Steps:** load → Match → choose when ambiguous → names appear beside the originals.
- **Settings:** provider (TheMovieDB, OMDb), language, Opportunistic/Strict mode.
- **Input/output:** file names → `Title (Year)`.
- **Screenshots:** `movie-matching/fetch-data-menu.png`, `manual-match-loading.png`, `manual-match-selection.png`, `movie-matching-search-many.png`, `movie-matching-results.png`
- **MediaBot:** TMDB, automatic with a visible confidence value; a question is asked only when candidates are close, and always shows the year and original title.
- **Test:** same title in two years, number titles (2001, Blade Runner 2049), Hungarian title, no result, no key.

## 3. TV matching — verified
- **Does:** identifies series and episodes. **Access:** Match or *Fetch Data → Episode Mode*.
- **Steps:** load → Match → select the series when asked → episode names appear.
- **Settings:** provider (TheMovieDB, AniDB, TheTVDB, TVmaze); order: Airdate, DVD, Absolute, Digital, Story Arc, Production, Official, Date and Title.
- **Input/output:** `S01E02`, `1x02`, `S01E01E02` → `Show - S01E01-E02 - Titles`.
- **Observed weaknesses:** same-named shows are listed without years (seven entries "The Office"); it asks even for an exact "Breaking Bad"; in one CLI dry run *Game of Thrones* was matched to "The Game" (`docs/research/cli-organize-tv.txt`); untranslated titles appear as "1. epizód".
- **Screenshots:** `tv-matching/series-selection.png`, `series-selection-2.png`, `series-selection-more-1.png`, `series-selection-wrong-guess.png`, `tv-matching-results.png`
- **MediaBot:** country and year shown, one question per series, English title used where the Hungarian one is only a placeholder.
- **Test:** The Office US/UK, multi-episode, season only in the folder name, date-based episodes.

## 4. Correcting a match or name — verified
- **Does:** changes one result. **Access:** double-click or right click on a new name.
- **Steps:** *Edit Format / Edit Match / Edit Name / Inspect*.
- **Settings:** none. **Input/output:** search text or typed name → changed row.
- **Screenshots:** `movie-matching/new-names-context-menu.png`, `edit-movie-menu.png`
- **MediaBot:** same menu, plus search by `tmdb:<id>`, season/episode entry, exclude, and remembered choices.
- **Test:** manual match survives re-matching; illegal characters in a typed name.

## 5. Inspect — verified
- **Does:** shows why a file got its name. **Access:** *Inspect*. **Steps:** pane opens at the top with tabs Match / Movie / Media.
- **Settings:** none. **Input/output:** selected row → paths, metadata with poster, media properties.
- **Screenshots:** `movie-matching/inspect-movie.png`, `inspect-movie-metadata.png`, `inspect-movie-mediainfo.png`
- **MediaBot:** same three tabs, readable tables instead of raw JSON; media data from FFprobe.
- **Test:** missing FFprobe, subtitle row, missing poster.

## 6. Batch rename — verified
- **Does:** renames all matched files. **Access:** Rename button.
- **Steps:** press Rename → it runs at once without a confirmation → "8 files renamed." → lists clear.
- **Settings:** action, extension Preserve/Override. **Input/output:** list pairs → renamed files.
- **Screenshots:** `batch-renaming/rename-progress.png`, `after-rename.png`
- **MediaBot:** every run is confirmed first, journalled, cancellable, and reports each file.
- **Test:** 10,000 files, cancel midway, process killed midway.

## 7. Conflicts — verified
- **Does:** stops clashing names. **Access:** automatic on Rename. **Steps:** conflict rows are red; a dialog offers *Cancel* / *Skip*.
- **Settings:** the CLI help also lists replace, auto, index, fail. **Input/output:** clashing rows → skipped or cancelled.
- **Screenshots:** `batch-renaming/conflict-preview.png`, `conflict-dialog.png`
- **MediaBot:** cancel or skip only; there is no overwrite option at all.
- **Test:** two files to one name, existing target, case-only change, swapped names.

## 8. Naming formats — verified
- **Does:** defines names with expressions. **Access:** *Edit Format*.
- **Steps:** type → live preview → *Use Format*. **Settings:** separate format per mode.
- **Input/output:** expression + metadata → name.
- **Screenshots:** `naming-formats/format-editor.png`, `format-editor-movie.png`
- **MediaBot:** own small template language (no scripting), live preview, clickable examples and variables.
- **Test:** syntax errors, empty values, very long results, reserved Windows names.

## 9. Presets — verified (editor opened, nothing saved)
- **Does:** stores format, options and action together. **Access:** preset button; 16 built-ins were listed.
- **Steps:** choose to run, or edit. **Settings:** files, format, datasource, language, action, order, match mode, shortcut.
- **Input/output:** preset → configured match. **Screenshots:** `naming-formats/presets-menu.png`, `preset-edit-menu.png`, `preset-editor.png`
- **MediaBot:** three starting presets, editable; mode, format, action, language, destination.
- **Test:** saved across restart; preset applied to loaded files.

## 10. Organizing into folders — preview verified, CLI dry run only
- **Does:** a format containing `/` creates folders. **Access:** Edit Format and the settings menu.
- **Settings:** Rename, Copy, Keeplink, Symlink, Hardlink. **Steps:** choose action → format with folders → Rename.
- **Input/output:** files → movie/show/season folders. The CLI was run only with `--action test`; no file was moved by it.
- **Screenshots:** `file-organization/folder-format-preview.png`, `file-organization/action-copy-move-link-menu.png`
- **MediaBot:** Rename, Move, Copy (verified after writing), Hardlink; separate movie and TV destinations.
- **Test:** cross-drive move, interrupted copy, undo.

## 11. History and revert — verified (dialog), revert not run
- **Does:** lists past renames. **Access:** clock button. **Steps:** pick a sequence → *Revert Selection*.
- **Settings:** filter, import, export. **Input/output:** history → original names.
- **Screenshots:** `additional-features/history-dialog.png` (personal file names blurred)
- **MediaBot:** history with per-file status and undo of a whole operation.
- **Test:** undo after files changed or original name taken again.

## 12. Preferences and post-processing — seen, not run
- **Does:** match preferences, and 12 optional follow-up steps (artwork, cover, NFO, link files, companion files, subtitles, dates, thumbnails, …).
- **Access:** settings menu → *Preferences* / *Post Process*. **Steps:** tick and confirm. **Input/output:** options → later runs.
- **Screenshots:** `settings/match-preferences.png`, `settings/post-process.png`, `settings/rename-options-menu.png`
- **MediaBot:** preferences yes; post-processing not implemented.
- **Test:** settings survive restart and damaged settings data.

## 13. Episode lists — verified
- **Does:** lists all episodes of a series. **Access:** Episodes. **Steps:** search → select → list in a tab.
- **Settings:** provider, season, order, language. **Input/output:** name → list; Copy, Group, Save as.
- **Screenshots:** `main-interface/panel-episodes.png`, `tv-matching/episodes-select-series.png`, `episodes-list.png`
- **MediaBot:** same with TMDB; copy and save, no grouping. **Test:** specials, placeholder titles.

## 14. Subtitles — interface verified, search and download not inspectable
- **Does:** finds, downloads and uploads subtitles. **Access:** Subtitles.
- **Limitation:** search demands an OpenSubtitles login; none was stored and none was created, so results, download and upload **were not observed**.
- **Steps seen:** language list (Hungarian and English on top), login dialog, drop targets for download and upload.
- **Settings:** language, login. **Input/output:** title or video → subtitle file (not observed).
- **Screenshots:** `subtitles/panel-subtitles.png`, `language-selection.png`, `opensubtitles-login.png`, `subtitle-search.png`
- **MediaBot:** search by file hash and name, Hungarian/English, encoding detection, saved next to the video, never overwriting; no upload.
- **Test:** hash match first, Windows-1250 text, existing subtitle, wrong login, daily limit.

## 15. Checksums — verified (creation)
- **Does:** creates SFV, MD5, SHA1, SHA2, SHA3. **Access:** SFV. **Steps:** drop files → choose type.
- **Settings:** hash type. **Input/output:** files → hash table.
- **Screenshots:** `additional-features/panel-sfv.png`, `sfv-checksums.png`
- **MediaBot:** SFV, MD5, SHA1, SHA256; create, save and verify. **Test:** changed file, missing file.

## 16. Filter tools — verified
- **Does:** Archives, Types, Parts, Attributes, MediaInfo tabs over a file tree. **Access:** Filter.
- **Steps:** drop files → open a tab. **Settings:** none seen. **Input/output:** files → groups and tables.
- **Screenshots:** `additional-features/panel-filter.png`, `filter-archives.png`, `filter-types.png`, `filter-parts.png`, `filter-attributes.png`, `filter-mediainfo.png`
- **MediaBot:** Types, Media info, and Duplicates (our addition, not seen in FileBot). **Test:** identical content under different names.

## 17. List generator — verified
- **Does:** numbered text lines from a pattern. **Access:** List. **Steps:** pattern, From, To.
- **Settings:** pattern, range. **Input/output:** `{i.pad(2)}` → lines. **Screenshot:** `additional-features/panel-list.png`
- **MediaBot:** same. **Test:** invalid range and pattern.

## Not inspected
Music mode, AniDB/TheTVDB/TVmaze/OMDb results, subtitle results and upload, archive extraction, Keeplink/Symlink/Hardlink execution, post-processing results, Groovy scripting and the Revert action. They are known only from menus or the CLI help.
