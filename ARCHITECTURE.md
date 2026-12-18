# Architecture

DiskShelf is a Windows x64 desktop program with a local Tauri 2 process boundary. Rust owns the filesystem and persistent state. React renders query results and sends typed requests. There is no hosted service in the application.

```text
React / TypeScript / Zustand / i18next
       │ typed invoke calls                  Vite demo mode
       │                                     └── isolated fixture adapter
Tauri desktop adapter ── Windows picker / Explorer / app settings
       │
       ├── Service ─────────── settings.sqlite3
       ├── ds_engine ───────── index.sqlite3
       └── ds_safety ───────── policy checks and preview rows
```

## Process boundary

- [The frontend contract](src/model.ts) describes the snake_case requests, progress, results and errors. The production adapter calls registered Tauri commands. Explicit demo mode selects a separate fixture adapter. Losing IPC never authorizes a simulated scan.
- [The Windows adapter](src-tauri/src/desktop/mod.rs) owns native dialogs and registered commands. The local main window has a narrow set of window-control capabilities and a restrictive content security policy. There is no general-purpose process or file API exposed to the page.
- [The service](src-tauri/src/lib.rs) persists known volumes and picker-granted roots. Queries and plans must reference authorized roots. Explorer requests must also match the current index. Installed application metadata comes from Windows uninstall records. The fixed Windows Apps settings page is the uninstall entry point. Estimated installation sizes can be absent or inaccurate.
- The frontend uses Vite, Tailwind CSS, Lucide and a treemap layout from D3. The app requests bounded pages rather than transferring the full scan tree. Human-readable file sizes are presentation values. IPC sizes are bytes and times are Unix seconds.

## Scan and storage

1. The service starts one scan or duplicate job at a time on a worker thread. The interface reads progress and sends pause, resume or cancel requests. A cancel request waits for worker acknowledgement before the service accepts a replacement job.
2. [The scanner](engine/src/scan.rs) uses 1–8 workers and bounded channels. When the directory queue fills, a worker descends locally. Entries flow to a single transaction. A depth-first aggregate pass computes directory totals. Links, exclusions, inaccessible entries and offline placeholders can make the result partial.
3. [The platform layer](engine/src/platform.rs) inspects Windows handles for physical identity, link count, length and allocated size. Each physical file contributes once per root. Sparse and compressed files may occupy fewer bytes. Unknown allocation stays unknown. Folder, volume and file totals answer different questions.
4. [The schema](engine/src/schema.sql) separates the latest indexed paths from historical totals and type buckets. The scan transaction replaces a root only on commit. A rollback preserves the prior completed scan. A new scan traverses the tree again. Cached digests alone never establish equality.
5. [Duplicate verification](engine/src/duplicates.rs) groups equal nonzero lengths, samples the start and end, hashes complete candidates in 128 KiB chunks and checks matching bytes. Multiple hard links, changed files and unverifiable identities are excluded. Large candidate sets can require scanning a smaller folder. Only the latest completed duplicate result is held in memory.

SQLite migrations use `PRAGMA user_version`. New databases receive the initial schema in a transaction. Newer unsupported versions are rejected. When changing persistent state, add an explicit migration and tests covering upgrades, failure rollback and refusal to downgrade. [Settings, capacity and journal records](src-tauri/src/store.rs) use a separate database so a long scan transaction does not hold the settings writer.

## Plans and reports

[Plan requests](src-tauri/src/plans.rs) resolve selected paths against the index. Up to 2,000 explicitly selected files can be previewed as a batch. Full-scan previews are paged. Existing destinations and colliding destinations within the same batch are checked. A paged preview cannot certify uniqueness across every page or reserve free space.

[The policy layer](safety/src/policy.rs) checks path syntax, ancestors, protected paths, links and file identity. The cleanup rule `temp_expired` uses the Windows Local AppData known folder's direct Temp children. It considers regular unprotected `.tmp` files at least seven days old by modification time. There is no browser, operating-system or registry cleanup rule. Organization by year or month uses UTC modification time.

A plan row describes an option, risk and reason. It grants no authority to act. The desktop dependency disables experimental operations, and no destructive IPC command is registered. Experiments in the safety crate must be tested separately on disposable files. See [the release gate](release-kit/RELEASE_CHECKLIST.md).

[Report export](src-tauri/src/report.rs) streams the completed index into a temporary sibling of a user-selected filename. It escapes spreadsheet-sensitive text in CSV, flushes data and refuses to replace an existing file. The report can include private paths even with display masking enabled.

## Reproduction

The project has three standalone Rust crates with independent locks. The desktop crate depends on both local libraries by path. Test the safety crate with all features in isolation. Production packaging uses default features. [Development commands](CONTRIBUTING.md) and the [CI workflow](.github/workflows/ci.yml) describe the checks. [Build reporting](release-kit/BUILD_REPORT.md) distinguishes cross-target checking from a native Windows run.
