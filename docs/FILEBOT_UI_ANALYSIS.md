# FileBot interface analysis

Values were read from screenshots (dark theme, 1920×1080), so colours and sizes are approximate.

The screenshots and command logs named here show third-party software, so they are kept by the author and are **not part of this repository**.

| Topic | Observation | Reference |
|---|---|---|
| Visual style | Dark Swing desktop theme; flat grey panes, thin etched borders, colourful icons | `main-interface/initial-window.png` |
| Proportions | About 105 px sidebar; the rest is two equal lists with a narrow button column between them | `movie-matching/files-loaded.png` |
| Layout | Dark header band with a large centred panel title, then titled group boxes, each with a centred toolbar beneath | `main-interface/initial-window.png` |
| Navigation | Vertical sidebar, icon over label: Rename, Episodes, Subtitles, SFV, Filter, List | all panels |
| Toolbars | Small bordered buttons; the primary ones have text (Load, Fetch Data), the others are icons | `movie-matching/movie-matching-results.png` |
| Typography | System UI font around 12–13 px, header around 22 px light, format field in monospace | `naming-formats/format-editor.png` |
| Colours | Base ≈ `#3c3f41`, header ≈ `#2f2f2f`, lists ≈ `#333`, selection blue gradient ≈ `#4f94c4`→`#3a6a8f`, extension badges orange-yellow, links light blue | all |
| Spacing | Compact list rows, roughly 8–16 px between panes | `movie-matching/files-loaded.png` |
| Buttons | Grey, 1 px border, small radius; Match (green arrows) and Rename (blue arrow) are large, icon over text | `movie-matching/files-loaded.png` |
| Dialogs | Small modal windows; preferences open as centred sheets above a blurred window | `settings/match-preferences.png` |
| Tables | Zebra rows, plain grey header | `additional-features/history-dialog.png` |
| Input fields | Dark grey, 1 px border, blue focus | `subtitles/subtitle-search.png` |
| Feedback | Message at top centre; green icon = already correct, red = conflict | `batch-renaming/after-rename.png`, `conflict-preview.png` |

## Interaction patterns
- Both lists scroll and select together; row *n* on the left belongs to row *n* on the right.
- Actions open popup menus made of small headings and underlined links.
- Right click on New Names shows the same menu as *Fetch Data*; double-click opens editing choices.
- Remove does nothing without a selection and says "No match selected".
- Rename has no confirmation step. MediaBot intentionally differs here.
