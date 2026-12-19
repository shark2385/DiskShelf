# DiskShelf v1.0.3 architecture

React and TypeScript use Tauri 2 commands with an explicit capability allowlist. Folder pickers, local-volume discovery, system dialogs and Windows Shell operations stay native. The production package excludes the Playwright adapter. The test adapter owns a temporary tree and uses the actual Rust service and SQLite databases.

## Scan and compare

The engine uses bounded work queues, iterative traversal and an atomic SQLite refresh. A refresh visits the filesystem and reuses unchanged indexed rows and hash hints. Cancellation rolls back the refresh. NTFS identities, volume serials and volume GUIDs separate physical data from display paths. Previous path-only grants cannot authorize a new disk. The entry index, snapshot aggregates and largest top-level directories serve history. The latter are bounded summaries, so a missing directory may fall outside the recorded set.

Duplicate verification filters by file size, samples data, hashes and compares complete file contents. The last successful result uses temporary SQLite tables with stable group/member ordering. Paging and the streaming report visitor share the same snapshot guard. The duplicate action validates group membership and the retained file again.

## Changes

The service verifies indexed paths and issues a single-use proposal that expires after five minutes. A native dialog gates the commit. Changes serialize under an exclusive journal lock across processes. Every item has a SQLite pending record, append-only checkpoints and a resulting state. Partial success is possible. The UI distinguishes OS free-space deltas from logical sizes.

Verified copy publishes a new destination only after checking the temporary output, with no replacement. Source and target identities are separate. Reviewed migration additionally isolates the source. Finalization requires an explicit RELEASE, native approval and a new check of the pinned destination and backup. On startup the service reconciles incomplete records. A recoverable original can be restored even if its destination has changed. Ambiguous copies require review. Copy-only records cannot be finalized or automatically undone.

## Schedules and permissions

Local timers bind a volume and a snapshot of the user's approved rules. The serial scheduler checks the job sequence, exact persisted grant, current rules and per-run limits. Edits or a disabled task invalidate automatic work. Tray mode is opt-in and does not register a login service. Cleanup uses known-folder allowlists. Windows Shell recycle tickets are opaque, short lived and expire when the page changes.

The production Windows bridge uses a compile-time capability list, ignored outside MSVC. Storage settings cannot grant permissions. Release checks cover each capability separately. See [release checks](release-kit/RELEASE_CHECKLIST.md), [privacy](PRIVACY.md), [weather](docs/disk-weather.md) and [cleanup](docs/cleanup-rule.md).
