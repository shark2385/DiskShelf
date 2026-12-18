# Native release checklist · v1.0.2

These checks require disposable Windows profiles and test disks. No native box has been checked in this handoff.

- [ ] Verify CI on the exact commit, all three Rust lockfiles, NTFS tests and application build. Run both installers on clean Windows 11 x64 and Windows 10 22H2 x64 with WebView2, and test the missing-runtime path separately.
- [ ] Verify current-user installation, uninstall, shortcut, upgrade, UI-ready IPC, Chinese account and paths, 100–200% DPI, small displays and multiple monitors.
- [ ] Record hashes and identities of fixtures. Exercise hidden, protected, busy, sparse, encrypted and hard-linked files, junctions, reparse points, alternate streams and paths longer than 260 characters. Check that blocked items stay unchanged.
- [ ] Test cancellation, opt-out, reauthorization, very large directories, conflicts, copy on full media, unplugging, shutdown and process termination at journal checkpoints. Verify both volumes after recovery.
- [ ] Exercise a controlled MSVC validation build on disposable media. Check the typed irreversible confirmation, authorized cleanup limits, system Temp ownership and no unrelated modifications. Retain migration backups and prove SHA-256 equivalence.
- [ ] Check real C, D and removable media. Swap devices under a reused drive letter. Accumulate real readings over five or more days. Compare reported usage, forecasts and alerts to system measurements. Check that shared cards omit identifiers.
- [ ] Review signatures and notices, recompute checksums after any signing, archive logs, document defects. Only attest to completed Windows checks. Keep the native review input off while evidence is incomplete.
