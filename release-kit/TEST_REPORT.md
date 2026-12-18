# DiskShelf v0.1.0 verification record

Run date in the build environment: 2026-12-17 UTC. Debian 13 x86-64, Linux 6.18.64, 2 CPU quota, 8 GiB memory limit. Rust 1.100.1, Node 24.22.3, system Chromium 156.0.8078.79. No Windows desktop was available. Counts below are individual automated cases in the final successful suites.

| Suite | Status | Evidence |
| --- | --- | --- |
| Rust engine | Passed | 12 integration tests |
| Rust safety | Passed | 21 tests with the isolated experimental feature |
| Rust service | Passed | 1 report unit test and 7 integration tests |
| Vitest | Passed | 8 unit tests, including mock IPC |
| Playwright | Passed | 7 scenarios in Chromium, labeled demo adapter |
| Format, lint and type checks | Passed | rustfmt, Clippy with warnings denied for Linux and Windows GNU targets, TypeScript, ESLint |

## Acceptance matrix

| Capability | Status | Boundary of the evidence |
| --- | --- | --- |
| Volume enumeration | Passed | Linux volume test only |
| Recursive directory scan and totals | Passed | Nested trees, saturated bounded queue, separate roots, rescan and incremental row reuse |
| Logical and allocated sizes | Passed | Linux ordinary and sparse files |
| SQLite persistence and snapshots | Passed | Latest complete index, history, exclusions, settings, journal |
| File classification | Passed | Signatures, classification buckets, extension and date cases |
| Search, filters and large file discovery | Passed | Literal path search, exact case-insensitive extension, threshold, pagination and size ordering |
| Treemap, tree and details | Passed | Proportional area, zero bytes, remainder, navigation and inspector |
| Duplicate detection and SHA-256 | Passed | Equal content, sampling collisions, changed paths, group and keep-selection display |
| Hard links and symbolic links | Passed | Linux identity deduplication, redirection and cycle handling |
| Permission and path failures | Passed | Linux access denial, traversal, reserved names, changed paths and skipped entries |
| Empty directories | Passed | Rechecked before display, protected, hidden and newly populated folders omitted |
| Cleanup and organization previews | Passed | Old temporary files, signature exceptions, protected locations, collisions, pagination and selection |
| Migration preview | Passed | UI destination choice and rejection of unregistered paths by the service |
| Move, copy, quarantine and restore | Passed | Isolated Linux test adapter only. No production mutation command |
| Failure recovery | Passed | Simulated capacity failure, cancellation, identity mismatch, conflict-safe retry and verified copy failure |
| CSV / JSON | Passed | Export service tests, no overwrite, temporary file handling and spreadsheet formula escaping |
| Task management | Passed | Pause, resume, cancellation and preservation of committed data |
| Language, appearance, privacy and shortcuts | Passed | English and Chinese, persistent theme, masked paths, Ctrl+K, Ctrl+F, Ctrl+O, Ctrl+, and Ctrl+Shift+P |
| Window-size layout | Passed | Browser viewport test of 14 main views at 890 × 620 CSS pixels. Screenshots at 1500 × 980 |
| Frontend, Rust and Tauri builds | Passed | See [build details](BUILD_REPORT.md) for the exact cross target and profile |
| NTFS volumes, junctions, compression, Windows ACLs and cloud placeholders | Not verified | Target-specific sources and tests compiled. Run the Windows workflow and dedicated filesystem cases |
| Native window buttons, snapping, dragging, high DPI and transparency | Not verified | Requires an interactive Windows desktop |
| WebView2, native picker, registry, Explorer and Settings integration | Not verified | No end-to-end Windows session |
| Windows Recycle Bin, real cross-volume transfer, power interruption, removal and restore | Not verified | Experimental operations remain disabled. Only simulated and temporary-tree tests ran |
| EXE / MSI installation, Windows 11 and Windows 10 22H2 runtime | Not verified | Windows release workflow and manual acceptance required |
| Release signing and publication | Not verified | No certificate, no repository actions and no publication in this handoff |

## Synthetic scan measurements

The [measurement example](../engine/examples/measure.rs) creates a new temporary tree of 64-byte files, 100 per directory, outside the scan timer. Two scan threads, debug build with debug symbols disabled, local cloud overlay filesystem, single run per size. Peak RSS is process-wide and includes setup. CPU time covers the scan. Utilization uses 100% for one core and may briefly exceed the nominal quota over short intervals.

| Files | Folders | Logical bytes | Wall seconds | CPU seconds | CPU | Peak RSS KiB |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 | 10 | 64,000 | 0.0272 | 0.0288 | 106.0% | 27,188 |
| 10,000 | 100 | 640,000 | 0.1526 | 0.3124 | 204.7% | 27,296 |
| 100,000 | 1,000 | 6,400,000 | 2.2874 | 4.1833 | 182.9% | 27,304 |

These measurements do not predict Windows or million-file performance. There was no cleanup of user or system files. Reproduce using the commands in [CONTRIBUTING](../CONTRIBUTING.md) and `cargo run --locked --manifest-path engine/Cargo.toml --example measure -- 100000`. Record new measurements separately.
