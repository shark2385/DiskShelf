# DiskShelf v1.0.2 architecture

The React and TypeScript UI uses Zustand navigation and i18next. The main window has a narrow Tauri command allowlist and local CSP. The desktop adapter runs blocking work outside the WebView thread. It obtains grants from native pickers, the drive enumerator or known folders. The QA bridge is a separate example executable restricted to its own disposable input tree for mutation.

## Data paths

- The engine enumerates local drives, walks folders with bounded worker queues and commits SQLite snapshots transactionally. A cancelled scan keeps the prior index. File identity, link counts, handle paths and modified times protect duplicate verification. Directory queries page through indexed results. The scanner excludes its own database directory and .DiskShelf-Vault.
- The service separates scan data, settings and grants, change tickets, and [disk weather](docs/disk-weather.md). Weather is independent of index size. The UI refreshes after native operations, on visibility changes and while the app is running. Serial preference writes avoid overwriting an earlier change with stale state.
- The daily forecast uses only observed free space, elapsed time and local thresholds. The share canvas receives a weather descriptor and rounded percentage for its text. The native save command validates the PNG header, size, dimensions, suffix and destination and publishes a sibling temporary file without replacement.

## File operation lifecycle

1. A client selects indexed paths. The service verifies scope and resolves the most recent index. The managed safety module checks policy, identity, owner and attributes, probes exclusive access and computes SHA-256 for files. Duplicate operations retain a separate verified copy.
2. One pending proposal lives in the service. A token expires after five minutes and is consumed on use. The UI requires explicit review and the Windows adapter requires native confirmation. Privacy mode must be left before final UI approval.
3. The service serializes changes against scans and exports. It locks the journal and commits a pending SQLite ticket before each mutation. The safety library checks protected roots again, pins ancestors on Windows, reopens the source and compares its fingerprint. Destination replacement is forbidden. A batch is interruptible between files and during streaming. Completed items remain separate transactions.
4. Same-volume changes use a handle rename on Windows. Migration in a reviewed build checks streams and space, creates a new sibling .part file, syncs it, verifies SHA-256, publishes it without replacing a destination and rechecks the source before moving it to quarantine. Restore preserves the destination copy. Interruption can leave a partial file or a second verified copy for manual review.
5. The recovery database holds the original and held names, copy path, fingerprint, status, error and observed change in free space. The JSONL journal records checkpoints. Recovery center can recheck pending records on demand. Ambiguity requires manual inspection. A missing file is never inferred to have been successfully deleted.
6. Recovery uses the saved ticket and a fresh fingerprint. An independent permanent-delete branch requires an isolated regular file, a typed DELETE and a separate native warning. It rejects migration backups. The shipped cross-build disables this branch, system Temp mutations, unattended cleanup and migration. Shell recycling by path stays experimental. Recycle Bin management is delegated to Windows.

## Trust and limits

The database belongs to the current Windows account and is neither encrypted nor authenticated against a hostile local process acting as the same user. Keep backups separate. No claim of atomicity across volumes, guaranteed rollback after power failure, preservation of all Windows metadata on copied files, or support for changing protected system files. See the [safety review](release-kit/SECURITY_AUDIT.md).
