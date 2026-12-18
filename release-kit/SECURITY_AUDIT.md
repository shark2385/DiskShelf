# DiskShelf v1.0.2 safety review

This document records a source review and specific regression tests. It is not an independent certification.

- Scanning and weather sampling read filesystem or volume metadata and update local application databases. The engine uses bounded queues and skips redirections. Duplicate candidates require independent content verification. Paths and hashes can be sensitive.
- The webview cannot pass executable code or a serialized operation ticket to commit. The backend grants roots, checks index membership, reopens objects, compares identities and hashes, and consults current exclusions. Windows uses current-owner checks and handles that deny competing writes. File movement does not request elevation.
- Each request requires a reviewed selection and a single-use backend token with a five-minute lifetime. Desktop confirmation is native. Conflicting files are never replaced. The transaction log and per-item tickets support interruption review. Persisted tickets are trusted local account data, not tamper-proof records.
- The cross-build locks system Temp mutations, unattended cleanup, migration execution and irreversible purge in Rust. Settings cannot enable these operations. Native builds require MSVC and explicit build-time acceptance. The experimental path-based recycle adapter is excluded. The Windows shell owns Recycle Bin actions.
- Isolation does not reclaim file storage. The source folder and its vault are on the same volume. External deletion, damaged local data, loss of a drive or missing parents can prevent undo. A crash can leave incomplete or duplicate files. Never discard an unidentified copy.
- Weather sharing renders only rounded usage and localized weather. CSV and JSON reports may include full paths. The share dialog and reports use new files without replacement.
- [Dependency checks](logs/dependencies.txt) and [Windows failures](logs/windows-tests-wine.txt) are retained. Native NTFS, desktop lifecycle, abrupt power loss and long-running schedules still require [release checks](RELEASE_CHECKLIST.md).
