<p align="center"><img alt="" width="58" src="assets/branding/logo.svg"></p>
<h1 align="center">DiskShelf · v1.0.3</h1>
<p align="center">Local disk weather, storage analysis and file management for Windows x64</p>
<p align="center"><a href="README.zh-CN.md">简体中文</a> · <a href="release-kit/RELEASE_NOTES.md">Release notes</a> · <a href="release-kit/TEST_REPORT.md">Tests</a> · <a href="release-kit/KNOWN_ISSUES.md">Limitations</a></p>

![Disk Weather and live scan results](assets/screenshots/scan-preview.png)

## Install

Verify the SHA-256 manifest, then run **DiskShelf-1.0.3-x64-Setup.exe**. Setup can download WebView2 if needed. Use the MSI instead if WebView2 is already present. Install one format only. Uninstall from Windows Settings → Apps. These unsigned packages can trigger SmartScreen. No developer tools are required. Check the version before using [GitHub Releases](https://github.com/shark2385/DiskShelf/releases).

## Explore

- Start with C or choose a different local volume. Press Ctrl+O for a folder. Drill into the treemap, filter search results, inspect large files and compare directory and category changes. A cancelled refresh preserves the previous committed index.
- View a daily briefing, usage warnings and a [five-day outlook](docs/disk-weather.md) after at least five observed dates spanning 84 hours. Observations are local. The PNG share card omits disk identifiers and rounds usage to five percentage points.
- Review duplicate groups verified by size, SHA-256 and byte comparisons. Keep a verified copy. Apply ordered filing rules, rename in batches, or isolate eligible files for recovery. Confirm every manual batch. Name conflicts can be skipped or numbered.
- The migration view can copy across drives with SHA-256 verification and the source intact. Quarantine retains data on disk. Review the [cleanup allowlist](docs/cleanup-rule.md) and [safety limits](release-kit/KNOWN_ISSUES.md) before changing files.
- Schedule multiple scans, send DiskShelf to the system tray, review task logs and export eight CSV or JSON report types with redaction enabled by default. Full exit suspends schedules.

| Daily briefing | Private share card |
| --- | --- |
| ![Briefing](assets/screenshots/weather-brief.png) | ![Card](assets/screenshots/weather-share.png) |

## Build and test

Use Node 24, stable Rust and Windows x64 MSVC with C++ Build Tools for native packaging. Run `npm ci`, `npm run typecheck`, `npm run lint`, `npm test` and `npm run build`. Install Chromium via `npx playwright install chromium` for `npm run test:e2e`. See [CI](.github/workflows/ci.yml) for Rust tests and [release automation](.github/workflows/release.yml) for NSIS and MSI.

[Architecture](ARCHITECTURE.md) · [Contributing](CONTRIBUTING.md) · [Privacy](PRIVACY.md) · [Changelog](CHANGELOG.md) · [MIT](LICENSE)
