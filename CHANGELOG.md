# Changelog

## v0.1.0 · Unreleased source preview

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
