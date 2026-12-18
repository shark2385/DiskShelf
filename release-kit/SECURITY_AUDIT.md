# Security review · DiskShelf v0.1.0

**Decision:** distribute source for review. Keep file-changing operations disabled. Windows runtime, installer and recovery checks remain open. This is a project self-review, not independent certification.

## Controls checked

- The application manifest requests ordinary user privileges. Only the local main webview has title-bar capabilities. The production CSP limits scripts to bundled code. No generic command shell, process launcher, arbitrary write command or remote service is registered.
- Rust grants roots after local drive enumeration or native selection. Detail and selection operations are checked against the current index. The app opens the fixed Windows Apps settings URI and selects indexed locations with Explorer. It never executes uninstall strings.
- The scan defaults to no link traversal. Physical identity is deduplicated, and multiple-link files are excluded from duplicate savings. Equal-size candidates are sampled, hashed and byte-compared with identity checks. An interrupted scan preserves the previous committed index.
- The [cleanup register](../docs/cleanup-rule.md) has one narrowly scoped rule. Preview checks remain in Rust. File changes, replacement and irreversible deletion are absent from the application command surface. The desktop dependency graph does not include the experimental safety feature.
- Saving a scan report requires the system save dialog. The backend uses a temporary file, no-overwrite publication, extension checks and CSV formula guards. Local settings and index databases are separate. Back up any important data independently.
- Isolated tests covered links, path traversal, changed identities, protected paths, name collisions, interruption, insufficient-space simulation and restore conflicts. See [tests](TEST_REPORT.md).

## Dependency review

On 2026-12-17 the initial npm audit identified GHSA-6jcc-5g8w-32mx. Updating i18next to 26.7.2 resolved it. The final npm audit reported zero vulnerabilities. A local comparison of the three Cargo locks against the public OSV crates.io export found RUSTSEC-2026-0459 in libsqlite3-sys 0.35.0. The locks now resolve rusqlite 0.41.1 and libsqlite3-sys 0.39.1. The revised build enables checked integer conversions and propagates errors registering SQLite cancellation handlers. The repeated comparison found no matches among 411 unique package/version pairs against 3,324 snapshot records, using listed versions and semantic version ranges.

The dependency license script accepted 573 distinct npm and Windows Rust entries and checked that experimental file operations are excluded. Review [notices](../THIRD_PARTY_NOTICES.md) and the accompanying THIRD_PARTY_LICENSES.txt during release assembly. OSV snapshot matching cannot replace an up-to-date RustSec review. The CI cargo-audit step has not run here.

## Unresolved risk and release conditions

1. Windows NTFS link substitution, user ownership, volume removal and power-loss recovery still require dedicated testing. The experimental Recycle Bin adapter uses a Shell pathname after releasing a handle, leaving a race. Do not enable that adapter. The Linux lab is not evidence of native recovery.
2. A scan is a live observation. Files can change during enumeration. Permission failures and exclusions can make totals partial. A preview is neither a durable authorization nor a reservation of destination space. Automatic previews cannot detect conflicts between separate pages.
3. The index, task log and exported reports contain sensitive metadata. Privacy mode masks UI fields only. Local database encryption, retention controls and dedicated report redaction are future work. Do not attach user data to public issues.
4. WebView2 and the Windows installer toolchain must be tested separately. Unsigned installers may trigger SmartScreen. Keep safeguards on. Re-run audits, license checks and the full Windows safety suite on the exact release commit before distribution.
