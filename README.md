<p align="center">
  <img src="assets/branding/logo.svg" alt="DiskShelf" width="56">
</p>

<h1 align="center">DiskShelf</h1>

<p align="center"><strong>English</strong> · <a href="README.zh-CN.md">简体中文</a></p>

<p align="center">
  <kbd>v0.1.0 · Source preview</kbd> &nbsp; <kbd>Windows x64</kbd> &nbsp; <kbd>Offline</kbd> &nbsp; <kbd>MIT</kbd>
</p>

![DiskShelf — Make Space. Stay Organized. Web UI Preview · Demo Data](assets/showcase/hero.png)

**A Smarter Way to Manage Your Disk.** DiskShelf helps you trace a full drive back to individual files, verify identical copies, and see where a folder of mixed downloads could go. It runs locally without an account, ads or telemetry.

> **Source preview.** This package contains the Windows application source. Native Windows verification and installer sign-off are pending. Organizing, migration and cleanup stop at a preview. DiskShelf leaves your scanned files in place.

[Build status report](release-kit/BUILD_REPORT.md) · [Test coverage](release-kit/TEST_REPORT.md) · [Safety audit](release-kit/SECURITY_AUDIT.md) · [Roadmap](ROADMAP.md)

## From a full drive to a specific file

| Start with the volume | Follow the space |
| :--- | :--- |
| [![Overview, Web UI Preview · Demo Data](assets/screenshots/overview.png)](assets/screenshots/overview.png) | [![Disk analyzer, Web UI Preview · Demo Data](assets/screenshots/analyzer.png)](assets/screenshots/analyzer.png) |
| Inspect capacity and check when the selected location was last scanned. | Open a rectangle to explore a folder. Switch views to compare file types. |
| [![Large files, Web UI Preview · Demo Data](assets/screenshots/large.png)](assets/screenshots/large.png) | [![Duplicates, Web UI Preview · Demo Data](assets/screenshots/duplicates.png)](assets/screenshots/duplicates.png) |
| Narrow the list by size and inspect a file in Explorer. | Compare paths and hashes for byte-verified copies before choosing what to keep. |

All product images and the [recorded tour](assets/demo/tour.gif) show the running React interface in **Web UI Preview · Demo Data** mode. They use fictional files. For a full-size screenshot, select its thumbnail.

<details>
<summary>Watch the tour</summary>

![DiskShelf interface tour · Web UI Preview · Demo Data](assets/demo/tour.gif)

</details>

## Your first scan

1. In **Overview**, choose a local drive, or press <kbd>Ctrl</kbd> + <kbd>O</kbd> and select a small folder. The volume gauge comes from Windows. File totals appear after a scan completes.
2. Use **Task center** to pause, resume or cancel. A cancelled scan leaves the previous completed index available. Review skipped entries before interpreting the totals.
3. Explore **Disk analyzer**, then use <kbd>Ctrl</kbd> + <kbd>F</kbd> to search the index. A large file could be a backup, project or virtual disk. Check its location and purpose.
4. Run **Duplicates** when you need an exact comparison. Equal-size candidates go through sampled reads, full streaming SHA-256 and byte comparison. Hard links and zero-byte files are excluded from duplicate groups.
5. Open **Smart organizer** to group by type, year, month, extension or size. Review destinations and name conflicts. **File migration** shows prospective paths and available space. A preview cannot guarantee write access or reserve space.
6. Use **Disk history** after a second scan to compare measurements. Press <kbd>Ctrl</kbd> + <kbd>K</kbd> to jump to a tool. In **Settings**, adjust language, appearance, file-size units, worker count and excluded or protected paths.

[Organization plan](assets/screenshots/organizer.png) · [Migration preview](assets/screenshots/migration.png) · [History](assets/screenshots/history.png) · [Settings](assets/screenshots/settings.png)

## What qualifies for cleanup?

[![Safe cleanup preview with rule, reason and risk · Web UI Preview · Demo Data](assets/screenshots/cleanup.png)](assets/screenshots/cleanup.png)

Choose **Safe cleanup → Scan temporary files**. The `temp_expired` rule considers only regular `.tmp` files directly inside the current user's local Temp folder, last modified at least seven days ago. It excludes subfolders, protected files and links. Expand a row to inspect why it qualifies. Deselect an item, exclude its folder or protect a path for future plans.

The selected size is an estimate. No bytes are released by a preview. Recycling or quarantining on the same drive can also leave space occupied. This desktop build cannot delete, move, quarantine, overwrite or restore scanned files. The recovery view explains these limits. Keep an independent backup.

## Installation and compatibility

- **Primary target** · Windows 11 x64. Windows 10 22H2 x64 is a compatibility target awaiting separate verification. ARM64 is planned.
- **Runtime** · Install Microsoft's x64 Edge WebView2 Runtime before launch if missing. The installers skip downloading it. Once the runtime is present, analysis works offline.
- **Installers** · This source archive has no installer. When an approved release is available, select either its per-user NSIS EXE or its MSI, verify the SHA-256 against the release manifest and run one installer. Unsigned builds can trigger SmartScreen. Verify the publisher's source and checksum, and leave Windows protection enabled. If uncertain, stop.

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

Look in `src-tauri/target/x86_64-pc-windows-msvc/release/bundle/` for the two installer formats. For interface work on other platforms use `npm run dev:demo` after `npm ci`. This explicitly selects fixtures and cannot scan a computer. See [contributing](CONTRIBUTING.md) for tests and [build notes](release-kit/BUILD_REPORT.md) for observed results.

## Privacy and common questions

**Where does my data go?** Local SQLite databases hold paths, scan metadata, selected folders, settings and history. Privacy mode (<kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>P</kbd>) masks on-screen names. CSV and JSON reports still contain real paths. Inspect them before sharing. [Read the privacy policy](PRIVACY.md).

**Why does the scan differ from the volume gauge?** The gauge measures the volume. A scan counts readable files in the selected scope. Exclusions, inaccessible folders, filesystem metadata, links, offline placeholders and compression can all affect the comparison. A hard-linked file contributes once per scan root.

**What if nothing qualifies?** An empty cleanup list is valid. DiskShelf does not label personal data, browser profiles or operating-system components as temporary files. An empty folder typically saves negligible space.

**How does it work?** Tauri 2 connects React, TypeScript and Vite to Rust for filesystem access, SQLite indexing and plan checks. The [architecture guide](ARCHITECTURE.md) describes the process boundary, storage and cancellation model.

## Project

[Contribute](CONTRIBUTING.md) · [Community guidelines](CODE_OF_CONDUCT.md) · [Report a vulnerability](SECURITY.md) · [Changelog](CHANGELOG.md) · [Roadmap](ROADMAP.md)

DiskShelf's original code and artwork use the [MIT license](LICENSE). Dependencies and bundled third-party assets retain [their own terms](THIRD_PARTY_NOTICES.md).
