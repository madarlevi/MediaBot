# MediaBot design specification

MediaBot follows the working pattern described in [FILEBOT_UI_ANALYSIS.md](FILEBOT_UI_ANALYSIS.md): sidebar, two mirrored lists, centre buttons, bottom toolbars. All icons (`desktop/ui/icons.slint`) and the application icon (`tools/make-icon.py`) were drawn for this project; no FileBot artwork is included.

The screenshots in `docs/screenshots/mediabot/` are taken from the running application by `desktop/e2e/run.mjs`, with synthetic files and a mock metadata server. Poster areas are empty because the mock has no images.

## Tokens (`desktop/ui/widgets.slint`)
| Token | Value | Use |
|---|---|---|
| base / deep / head | `#383b3e` / `#2d2f31` / `#2b2c2e` | window, dark lists, header and status bar |
| ink / dim | `#d3d6d8` / `#9aa0a4` | text, secondary text |
| sel / link / badge | `#37709a` / `#6cb2e4` / `#f3ae1b` | selection, links, extension badge |
| ok / warn / bad | `#5cc33c` / `#f0b429` / `#e25241` | status |

Font: Segoe UI (the system font on Linux) 13 px, title 22 px light, formats in Cascadia Mono.

## Layout
- Window 1280×800, minimum 960×600. Header 48 px, sidebar 94 px, status bar 28 px (progress and Cancel).
- Rows 27 px; two-line rows 40–42 px; candidates with poster 72 px. Lists only render visible rows.

## Components
| Component | Behaviour | Screenshot |
|---|---|---|
| Rename | mirrored lists, checkbox, confidence, status icon, reason text | `rename-empty.png`, `rename-matched.png`, `rename-hungarian.png`, `small-window.png` |
| Popup menu | headings and links, arrow keys, Esc | `load-menu.png`, `presets-menu.png` |
| Match dialog | service, movie or series, own title, ID or link; candidates with year, original title, country | `disambiguation.png`, `match-tvdb.png`, `not-found-id.png` |
| Preset editor | list, name, format, mode, action, language, destination | `preset-editor.png` |
| Format editor | live preview, saved formats, examples, variables; invalid formats cannot be saved | `format-editor.png`, `format-saved.png` |
| Confirmation | full list of changes before anything happens | `confirm.png` |
| Conflicts | reason for each file; skip or cancel, never overwrite | `conflicts.png` |
| Result | per-file outcome after partial failure or cancel | `partial-result.png` |
| History | operations, files, undo with confirmation | `history.png`, `undo-confirm.png` |
| Inspector | Match, Metadata, Media tabs | `inspector-metadata.png`, `inspector-media.png` |
| Folder organization | full relative path in New Names | `organize-copy.png` |
| Episodes, Subtitles | search row above results | `episodes.png`, `subtitles.png` |
| Checksums, Filter, List | one tool per panel | `checksums.png`, `filter-types.png`, `duplicates.png`, `media-info.png`, `list.png` |
| Settings | tabs; secrets are shown only as set or not set | `settings-general.png`, `settings-providers.png` |
| Message | top centre, click-through; a new info message replaces the old one | `scale-10000.png` |

## Keyboard
Ctrl+A select all, Delete remove, Space include/exclude, F2 edit name, Enter edit match, arrows move, Esc close, Tab stays inside dialogs.
