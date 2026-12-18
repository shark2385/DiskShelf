# Roadmap

Priorities express intent. They carry no release date or performance promise.

## v0.1.0-preview · Verify Windows packages

The source includes manual drive and folder scans, treemap and file-type analysis, search, large and duplicate file discovery, organization and cleanup previews, protected paths, task history, persisted preferences and two interface languages. It also includes file migration previews, empty-folder search, history, installed-app estimates, scan report export and a command palette.

- Resolve the six Wine test failures on native systems, evaluate code signing and complete Windows 11 x64 runtime and installer validation. Verify Windows 10 22H2 x64 separately. Check NTFS allocation, links, junctions, cloud placeholders, permissions, cancellation and desktop window behavior on the real platform.
- Measure large directories under realistic conditions and record file counts, elapsed time, CPU and memory with the test environment. Review slow searches and memory limits.
- Review [actual tests](release-kit/TEST_REPORT.md), [builds](release-kit/BUILD_REPORT.md) and [security findings](release-kit/SECURITY_AUDIT.md) before making any support claims.

## Next · File operations behind safety checks

The released application must keep writes to scanned files disabled until the entire operation is verified. Isolated experiments in the safety crate do not establish desktop readiness.

- Add explicit per-operation confirmation and revalidation of identity, ownership, permissions, protected ancestors, file state, destination space and conflicts immediately before each change.
- Verify reversible organization, low-risk temporary-file handling, Windows Recycle Bin integration, optional quarantine, capacity limits, per-item journals, conflict-safe undo and interrupted-operation recovery.
- Verify cross-volume copying to temporary destinations, full integrity checks and durable publication before touching sources. Test cancellation, media removal, disk-full conditions, power interruption and failure during recovery.
- Add history management and dedicated duplicate, cleanup and migration reports as the corresponding workflows mature. Distinguish candidate, recycled, quarantined and measured free-space changes.

## Later · Scale and coverage

Evaluate incremental scans, NTFS change-journal acceleration, advanced custom organization rules, additional auditable cleanup rules, richer metadata and file previews, visual similarity search and Windows ARM64. Similarity must remain distinct from verified equality. Avoid unattended permanent deletion. Operating-system component cleanup requires a supported Windows mechanism and a separate risk review.
