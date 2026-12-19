# Privacy and local data

DiskShelf performs disk analysis on your device. The application has no account, ad SDK, usage analytics or background upload service. It does not send your file contents, names, paths, hashes or device details to a developer server. Development, dependency downloads, operating-system services and any third-party services you choose to use have their own policies.

## What DiskShelf reads

A scan enumerates the selected location, reads metadata and samples file headers to identify common formats. Duplicate verification can read entire files in chunks. The app can also query Windows for drive capacity, filesystem information and installed application records. These are used locally. The app avoids following links and skips known offline placeholders. Restrict the selected scope and configure exclusions before scanning sensitive material.

## What remains on disk

The Windows application stores SQLite data in its per-user local application directory, normally `%LOCALAPPDATA%\io.github.shark2385.diskshelf\`.

| Data | Purpose and retention |
| --- | --- |
| `index.sqlite3` | Paths, names, type guesses, timestamps, sizes, file identities, available hashes and historical aggregates. A new completed scan replaces the latest file list for that exact root. Summary history persists. |
| `settings.sqlite3` | Preferences, chosen roots, exclusions, protected paths, volume measurements and task records. Task records include root paths, task types, times and outcomes. The journal retains up to 1,000 records. |
| weather.sqlite3 | Local volume keys, totals, free bytes, times and daily weather. About 366 days of daily envelopes and one hour of recent peaks. No weather API. |
| changes.sqlite3 and transactions.jsonl | Persistent operation names, paths, hashes, identities, timing, status and scheduling information. Required for recovery. |
| .DiskShelf-Vault | Ordinary isolated items stay beside the source. Known-folder maintenance uses %LOCALAPPDATA%/DiskShelf/.DiskShelf-Vault. They remain there until restored or otherwise removed. Other cleanup tools can affect them. |
| Weather PNG | A local user-selected image with weather and usage rounded to a 5% step. No label, file path, exact capacity or device identifier. |
| SQLite support files | Associated journals and shared-memory files can contain sensitive metadata. Never publish them. |
| CSV and JSON | Reports omit identifying paths by default. User-requested reports are saved at the location the user selects. These can persist after the app or its data is removed. |

The scan index is not a backup. It does not store copies of the files for recovery. DiskShelf does not apply its own encryption to SQLite. Access depends on your Windows account and device security. Removing an exclusion, changing a setting or cancelling a rescan does not erase older records.

## Your controls

- **Excluded folders** change the scope of the next scan. **Protected paths** prevent plan suggestions for those paths. A protected path can still appear in a scan.
- **Privacy mode** masks names and paths on screen. Check screenshots, native dialogs, copied text and exported reports yourself. Hashes and filenames can identify sensitive material.
- Restore all items you need before resetting local data. Deleting recovery tickets may strand quarantined files. Exit DiskShelf fully. Verify the application identifier and remove only the app's own local data directory if you intend to discard its index, preferences, grants and history. This cannot remove reports, clipboard history, backups or copies already shared. Do not delete a parent folder.
- For support, use synthetic examples. Never attach your database, raw scan reports or private files. Report an unexpected disclosure using [private reporting](SECURITY.md).
