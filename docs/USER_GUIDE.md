# User guide

The interface is Hungarian by default; change it under Settings → General.

## Rename
1. **Load** files or a folder, or drop them on the window.
2. Press **Match**. If several titles fit, choose one; the choice is remembered if ticked.
3. Check the right-hand list. Percent = confidence, ✓ = confirmed, green = already correct, red = conflict (reason beside it).
4. To fix a row, double-click it: other match, own name, format, exclude. In the search box `tmdb:603` finds an exact entry.
5. Press **Rename**, read the list of changes, then **Start**.

Existing files are never overwritten. **History** (clock button) can undo any operation.

## Move or copy into folders
Choose the action with the crossed-tools button, and the destination under Settings → Naming. A `/` in the format makes a folder. With *Rename*, files stay where they are and only the last part of the format is used.

## Formats
| Write | Result |
|---|---|
| `{n} ({y})` | Mátrix (1999) |
| `{n} - {s00e00}< - {t}>` | Firefly - S01E01 - Serenity |
| `{n.ascii().space('.')}.{y}` | Matrix.1999 |
| `<[{vf}]>` | the part disappears if the value is unknown |
| `{{tmdb-{tmdbid}}}` | {tmdb-603}: doubled braces are literal |

All variables are in the format editor.

## Subtitles
Load videos and double-click one. *Exact file match* means the subtitle was made for this very file. **Download best for all missing** uses your first subtitle language and skips videos that already have one. Files are saved as `Video.hu.srt`.

## Other panels
**Episodes** lists a series. **Checksums** creates and verifies SFV/MD5/SHA files. **Filter** groups files, finds identical files (it never deletes them) and shows media data. **List** makes numbered lists.

## After a crash
MediaBot compares its journal with the disk at start-up and tells you. Open History to see what was done and undo it.
