<p align="center">
  <img src="assets/branding/logo.svg" alt="" width="58">
</p>

<h1 align="center">DiskShelf</h1>

<p align="center">Find out what fills your drive, identify large files, and check for duplicates. Offline and read-only.</p>

<p align="center">
  <a href="https://github.com/shark2385/DiskShelf/releases/download/v0.1.0-preview/DiskShelf-0.1.0-preview-x64-Setup.exe"><strong>Download for Windows (Setup.exe)</strong></a><br>
  Windows x64 · v0.1.0
</p>

<p align="center">
  <a href="https://github.com/shark2385/DiskShelf/releases/tag/v0.1.0-preview">All downloads &amp; checksums</a> · <a href="#installation-and-compatibility">Installation</a><br>
  <strong>English</strong> · <a href="README.zh-CN.md">简体中文</a>
</p>

[Features](#features) · [Screenshots](#screenshots) · [Quick start](#quick-start) · [Installation](#installation-and-compatibility)

## Screenshots

**Disk overview**

![Disk overview](assets/screenshots/scan-preview.png)

| Large files | Duplicate files |
| :---: | :---: |
| [![Large files](assets/screenshots/large-files.png)](assets/screenshots/large-files.png) | [![Duplicate files](assets/screenshots/duplicate-files.png)](assets/screenshots/duplicate-files.png) |

*DiskShelf scanning sample files.*

> Download and run Setup.exe, then open DiskShelf from the Start menu. See [known limitations](release-kit/KNOWN_ISSUES.md) for compatibility and feature details.

[Build status report](release-kit/BUILD_REPORT.md) · [Test coverage](release-kit/TEST_REPORT.md) · [Safety audit](release-kit/SECURITY_AUDIT.md) · [Roadmap](ROADMAP.md)

## Features

| Map disk usage | Find large files | Verify duplicates |
| :--- | :--- | :--- |
| Click through the space map to see which folders take up the most space. | Filter by size, type, or extension to find large videos, archives, and old projects. | Compare contents, not names, so renamed copies can still appear in the same group. |

- **Track changes over time.** Rescan the same location and compare results in Disk history.
- **Export scan results.** Save a CSV or JSON for later review. Check for original paths before sharing an export.

## Quick start

1. Open DiskShelf, press <kbd>Ctrl</kbd> + <kbd>O</kbd>, and pick a familiar folder such as Downloads.
2. After the scan, click the largest tile on the space map or open **Large files** and sort by size.
3. To check for copies, open **Duplicates**, select **Find duplicates**, and review the paths in each match group.

## When to use it

- **Your system drive is nearly full.** Find the largest files, then use the space map to see which folders hold them.
- **You have several copies of a photo archive or project.** Check if they really match rather than relying on names and dates.
- **Free space keeps shrinking.** Scan the same folder again in a few days and compare in Disk history.

> **Privacy tip:** Press <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>P</kbd> to mask names and paths before sharing a screenshot.

## Reading the space map

Each tile represents indexed logical bytes. Select a folder to drill down or choose a file type to see its entries. Items beyond the display limit are grouped together. Older demo captures are documented in [visual assets](docs/visual-assets.md).

## Your first scan

1. In **Overview**, choose a local drive, or press <kbd>Ctrl</kbd> + <kbd>O</kbd> and select a small folder. The volume gauge comes from Windows. File totals appear after a scan completes.
2. Use **Task center** to pause, resume or cancel. A cancelled scan leaves the previous completed index available. Review skipped entries before interpreting the totals.
3. Explore **Disk analyzer**, then use <kbd>Ctrl</kbd> + <kbd>F</kbd> to search the index. A large file could be a backup, project or virtual disk. Check its location and purpose.
4. Run **Duplicates** when you need an exact comparison. Equal-size candidates go through sampled reads, full streaming SHA-256 and byte comparison. Hard links and zero-byte files are excluded from duplicate groups.
5. Open **Smart organizer** to group by type, year, month, extension or size. Review destinations and name conflicts. **File migration** shows prospective paths and available space. The proposed plan does not check write access or reserve space.
6. Use **Disk history** after a second scan to compare measurements. Press <kbd>Ctrl</kbd> + <kbd>K</kbd> to jump to a tool. In **Settings**, adjust language, appearance, file-size units, worker count and excluded or protected paths.

## What qualifies for cleanup?

Choose **Safe cleanup → Scan temporary files**. The `temp_expired` rule considers only regular `.tmp` files directly inside the current user's local Temp folder, last modified at least seven days ago. It excludes subfolders, protected files and links. Expand a row to inspect why it qualifies. Deselect an item, exclude its folder or protect a path for future plans.

The selected size is an estimate. Reviewing the cleanup list does not free disk space. Recycling or quarantining on the same drive can also leave space occupied. The recovery view explains these limits. Keep an independent backup.

## Installation and compatibility

- **Primary target** · Windows 11 x64. Windows 10 22H2 x64 is a compatibility target awaiting separate verification. ARM64 is planned.
- **Install**　Use one package. The cross-built per-user Setup includes the Microsoft WebView2 bootstrapper. If WebView2 is missing, connect to the internet during installation. The cross-built MSI requires an existing runtime. No developer tools are required. Verify SHA-256 before installing. If Windows blocks installation, keep its protections enabled.
- **Artifacts**　Get the installers and checksums on the [release page](https://github.com/shark2385/DiskShelf/releases/tag/v0.1.0-preview), or build them with a successful [Windows workflow](https://github.com/shark2385/DiskShelf/actions/workflows/release.yml). The source ZIP does not include binaries.

## Build from source

Developers need Node.js 24, npm, stable Rust for `x86_64-pc-windows-msvc`, Visual Studio C++ Build Tools with a Windows SDK and WebView2. Windows MSI packaging also needs the Windows **VBSCRIPT** optional feature. Initial dependency and packaging tool downloads require a connection.

```powershell
npm ci
npm run tauri -- dev
```

Stop the development process before packaging. From the same project root run

```powershell
npm run tauri -- build --target x86_64-pc-windows-msvc --bundles nsis,msi -- --locked
```

Look in `src-tauri/target/x86_64-pc-windows-msvc/release/bundle/` for the two installer formats. Chromium tests exercise the Rust service on real temporary files. See [contributing](CONTRIBUTING.md) for tests and [build notes](release-kit/BUILD_REPORT.md) for observed results.

## Privacy and common questions

**Where does my data go?** Local SQLite databases hold paths, scan metadata, selected folders, settings and history. Privacy mode (<kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>P</kbd>) masks on-screen names. CSV and JSON reports still contain real paths. Inspect them before sharing. [Read the privacy policy](PRIVACY.md).

**Why does the scan differ from the volume gauge?** The gauge measures the volume. A scan counts readable files in the selected scope. Exclusions, inaccessible folders, filesystem metadata, links, offline placeholders and compression can all affect the comparison. A hard-linked file contributes once per scan root.

**What if nothing qualifies?** An empty cleanup list is valid. DiskShelf does not label personal data, browser profiles or operating-system components as temporary files. An empty folder typically saves negligible space.

**How does it work?** Tauri 2 connects React, TypeScript and Vite to Rust for filesystem access, SQLite indexing and plan checks. The [architecture guide](ARCHITECTURE.md) describes the process boundary, storage and cancellation model.

## Project

[Contribute](CONTRIBUTING.md) · [Community guidelines](CODE_OF_CONDUCT.md) · [Report a vulnerability](SECURITY.md) · [Changelog](CHANGELOG.md) · [Roadmap](ROADMAP.md)

DiskShelf's original code and artwork use the [MIT license](LICENSE). Dependencies and bundled third-party assets retain [their own terms](THIRD_PARTY_NOTICES.md).
