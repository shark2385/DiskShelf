# Changelog

## v1.0.3

- Paginated duplicate groups, volume-aware grants and top-level directory history.
- Ordered organization rules, conflict numbering, cross-page selection and batch recovery.
- Verified copy with the original intact. Added durable migration destination binding and source-backup recovery.
- Additional cache allowlists, per-capability Windows gates, multiple schedules and optional tray mode.
- Five-day readiness and gap handling, depletion warnings, recent large-file filtering and eight redacted report types.
- 修复重复项过多导致检测中断、换盘沿用旧索引、混合清理项阻塞、预测样本进度不准确等问题。新增安装后隔离目录扫描检查。


## v1.0.2 · Windows x64

- Added Disk Weather for local and removable volumes, trend estimates, usage and growth alerts, motion controls, daily briefings, weather history and anonymized PNG export.
- Added reviewed same-volume changes, batch naming, an extension rule, duplicate and empty-folder quarantine, user Temp and DirectX rules, restore, interruption checks, and in-app scheduled scans.
- Added real filesystem service tests and a Windows safety gate. Migration, system Temp writes, permanent deletion and unattended quarantine remain locked in the cross-build. Overwrites are prohibited.
- Updated the Rust crates, Tauri and both installer versions, CI coverage, runner provenance and bilingual documentation.

新增磁盘天气与本地预测、批量整理及可恢复隔离。详见[版本说明](release-kit/RELEASE_NOTES.md)和[验证记录](release-kit/TEST_REPORT.md)。

## v0.1.0-preview · Windows x64

- Built unsigned per-user NSIS Setup and MSI packages with an icon, Start menu shortcut, WebView2 dependency handling and uninstall entries. Added release logs, installation instructions and separate Windows validation steps.
- Fixed mixed Windows path separators, long handle names, oversized initial windows, stale progress updates, filtered map totals and large-folder pagination. Added drive refresh, visible preview labels and recalculation when changing the retained duplicate.
- Removed the simulated filesystem adapter and its capture command. Browser tests now scan actual temporary files with Rust. Added coverage for hidden, exclusively locked, long Unicode and large files, scan integrity and cancellation.
- Added independent Windows jobs, prerelease version checks and installed WebView startup checks. See [test results](release-kit/TEST_REPORT.md) for compatibility limits.

## Earlier source snapshot

### Analysis

- Added a local Rust scan index, volume information, file and allocation totals, file classification, search, treemap navigation, large file filters and empty-folder discovery.
- Added duplicate detection with sampled reads, streaming SHA-256 and byte verification. A hard link contributes once to a scan.
- Added scan history, Windows installed-app estimates, task progress and local CSV/JSON scan export.

### Planning and interface

- Added organization and migration previews with destination checks, and a narrowly scoped temporary-file preview with visible rule reasons.
- Added English and Simplified Chinese, theme choices, a keyboard command palette, privacy masking and local preferences.
- Added an original icon family, labeled browser captures, documentation, tests and Windows packaging workflows.

### Release boundaries

Windows runtime and installer approval are pending. Organizing, migrating and cleaning user files are preview-only. Recovery and quarantine actions are unavailable in the desktop build. See [the roadmap](ROADMAP.md) and [test report](release-kit/TEST_REPORT.md).
