<p align="center"><img alt="DiskShelf logo" width="64" src="assets/branding/logo.svg"></p>
<h1 align="center">DiskShelf</h1>
<p align="center">See what fills your drives, spot changes early, and organize files with a preview before anything moves.</p>
<p align="center"><strong>Windows x64</strong> · <strong>Local-first</strong> · <strong>MIT licensed</strong></p>
<p align="center"><strong><a href="https://github.com/shark2385/DiskShelf/releases/download/v1.0.3/DiskShelf-1.0.3-x64-Setup.exe">Download Setup.exe for Windows x64</a></strong> · <a href="https://github.com/shark2385/DiskShelf/releases/tag/v1.0.3">MSI and checksums</a> · <a href="#quick-start">Quick start</a> · <a href="CHANGELOG.md">Changelog</a></p>

![DiskShelf home with Disk Weather and the storage treemap](assets/screenshots/scan-preview.png)

## What you can do

| Tool | What it helps you do |
| --- | --- |
| **Disk Analyzer** | Scan a drive or folder, explore its treemap, and narrow results by file type, size, date, name, or path. Compare scans to see what grew. |
| **Large Files and Duplicates** | Find space-heavy items and review verified duplicate groups before choosing which copy to keep. Large groups are paginated. |
| **Disk Weather** | See local usage changes, low-space warnings, a daily briefing, and a five-day trend once the app has enough observations. |
| **File Organizer** | Preview rule-based moves and batch renames. Review destinations before confirming. Name conflicts can be skipped or numbered rather than overwritten. |
| **Verified Copy** | Copy files to another volume, verify the destination, and keep the source intact. |
| **Recovery Center** | Review quarantined items and restore eligible files individually or in batches. |
| **Reports and Scheduled Scans** | Export CSV or JSON reports with redaction on by default and schedule scans while the app is running. |

## Install on Windows

1. Open the [v1.0.3 release](https://github.com/shark2385/DiskShelf/releases/tag/v1.0.3) and download **Setup.exe** for Windows x64. Choose MSI instead only if you already have Microsoft Edge WebView2 Runtime. Install one format, not both.
2. Optionally verify the installer against the `SHA256SUMS.txt` file from the same release. In PowerShell, run `Get-FileHash .\DiskShelf-*-x64-Setup.exe -Algorithm SHA256` from your download folder and compare the hash for the exact file.
3. Run the installer, then open **DiskShelf** from the Start menu. Setup can fetch WebView2 if it is missing. If Windows flags the unsigned installer, keep system protections enabled.
4. To uninstall, open **Settings → Apps → Installed apps**. Restore anything you need from quarantine beforehand, and keep a separate backup of important files.

## Quick start

- **Explore a folder first.** Press **Ctrl+O** and choose Downloads or another small folder. Use the treemap and **Large Files** to see what consumes the most space. A cancelled refresh keeps the last completed index.
- **Compare before moving anything.** Review duplicate groups, keep a copy you recognize, and inspect each destination in a batch. If you only want information, scan and export without confirming a file operation.
- **Watch for changes.** Open **Disk Weather** after the app has gathered readings. The five-day outlook requires at least five observed dates spanning 84 hours. It estimates storage trends, not drive health.
- **Share carefully.** The weather share card omits drive identifiers. Reports are redacted by default, but can contain paths if redaction is disabled.

| Daily briefing | Share card |
| --- | --- |
| ![Disk Weather daily briefing](assets/screenshots/weather-brief.png) | ![Disk Weather share card](assets/screenshots/weather-share.png) |

## File safety and limits

Scanning does not move or delete files. Manual changes require review and confirmation. Same-drive quarantine **does not free disk space**. Cross-volume copy leaves the originals in place. Permanent deletion, automatic file changes, and system-wide temporary-file modifications are not enabled in the public build. Schedules stop after a full exit. See [known limitations](release-kit/KNOWN_ISSUES.md) and the [cleanup allowlist](docs/cleanup-rule.md).

## Build and contribute

DiskShelf uses React and TypeScript for the interface, Rust for scanning and file operations, and Tauri for the desktop shell. Use **Node.js 24** and **stable Rust**. Native Windows packaging also requires the MSVC toolchain, Windows SDK, and WebView2.

~~~sh
npm ci
npm run typecheck
npm run lint
npm test
npm run build
npx playwright install chromium
npm run test:e2e
~~~

See the [CI workflow](.github/workflows/ci.yml) for Rust test commands and the [packaging workflow](.github/workflows/release.yml) for Windows installer builds. Reporting a bug? Include your DiskShelf version, Windows build, and steps to reproduce; remove personal file paths from any logs.

[Report an issue](https://github.com/shark2385/DiskShelf/issues) · [Architecture](ARCHITECTURE.md) · [Contributing](CONTRIBUTING.md) · [Privacy](PRIVACY.md) · [MIT License](LICENSE)
