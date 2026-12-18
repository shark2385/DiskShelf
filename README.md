<p align="center"><img alt="" width="58" src="assets/branding/logo.svg"></p>
<h1 align="center">DiskShelf</h1>
<p align="center">Disk Weather, local storage analysis and reversible file management for Windows · v1.0.2</p>
<p align="center"><strong><a href="https://github.com/shark2385/DiskShelf/releases/download/v1.0.2/DiskShelf-1.0.2-x64-Setup.exe">Download for Windows x64 (Setup.exe)</a></strong> · <a href="https://github.com/shark2385/DiskShelf/releases/tag/v1.0.2">Other downloads and checksums</a></p>
<p align="center"><a href="README.zh-CN.md">简体中文</a> · <a href="release-kit/RELEASE_NOTES.md">Release notes</a> · <a href="release-kit/TEST_REPORT.md">Test report</a> · <a href="release-kit/KNOWN_ISSUES.md">Limitations</a></p>

![Disk Weather and live scan results](assets/screenshots/scan-preview.png)

Disk Weather shows the selected drive’s space trend alongside live scan results.

## Read the forecast

DiskShelf prefers C at startup. Switch drives from the header, sidebar or **All drives**. A folder scan keeps the weather of its containing disk. Choose the daily briefing for a short recommendation, open the clock for daily observations, or save a local PNG containing the weather and usage rounded to five percentage points.

| Daily briefing | Private share card |
| --- | --- |
| ![Briefing](assets/screenshots/weather-brief.png) | ![Share card](assets/screenshots/weather-share.png) |

Each volume has a separate local history. Today's change starts at the first reading of the day. The five-day outlook needs five recent observed dates spanning at least 84 hours. A shrinking or flat usage trend has no projected exhaustion date. Confidence is qualitative. Configure motion, high usage and sudden growth warnings in Settings. [Forecast model and limits](docs/disk-weather.md)

## Inspect and organize

1. Press Ctrl+O or scan a drive. Drill into the treemap and filter by file type, size, name, time or path. Pause or cancel without replacing the last complete index. Export CSV or JSON to a new name.
2. Select files in Explorer or Large files. Review moves, batch renames or an extension rule. Smart organizer groups files by type, extension, size, year or month. Confirm only after inspecting both paths.
3. Choose a retained copy after duplicate verification. DiskShelf checks size, SHA-256 and contents, then rechecks the retained copy before isolation. Empty folders are rechecked at execution.
4. Review eligible user Temp and DirectX cache files in Safe cleanup. Use Tasks for interval scans while the app is running. Recovery center checks interrupted changes, restores eligible files, and opens the Windows Recycle Bin for system-managed operations.

![Review before moving a file](assets/screenshots/operation-review.png)

Quarantine retains the file on its original volume and does not reclaim its storage. Back up important files separately. The supplied build locks system Temp changes, migration execution, automatic cleanup and permanent deletion pending native Windows validation. Existing destinations are never replaced.

## Installation and compatibility

Check the actual version on [GitHub Releases](https://github.com/shark2385/DiskShelf/releases) or use the supplied archive. Verify the SHA-256 of the installer against the matching manifest. Choose one installer. Setup can download WebView2 when needed. The MSI requires WebView2 beforehand. Open DiskShelf from Start. Uninstall through Windows Settings → Apps. Restore quarantined files first and keep the local recovery data.

The target is Windows 11 x64, with Windows 10 22H2 x64 compatibility still to be confirmed. These unsigned builds may trigger SmartScreen. No developer tools are required to run an installed copy.

[Development](CONTRIBUTING.md) · [Architecture](ARCHITECTURE.md) · [Privacy](PRIVACY.md) · [Changes](CHANGELOG.md) · [License](LICENSE)
