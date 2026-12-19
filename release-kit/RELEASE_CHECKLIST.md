# Native release checklist · v1.0.3

Run in a disposable standard-user profile on Windows 11 x64 and Windows 10 22H2 x64. Record commit, filesystem, OS build, outcome and hashes. No sensitive data on test volumes.

- [ ] Validate both native installers, clean install, upgrade, WebView2 launch, real smoke scan, shortcuts and removal. Verify unsigned metadata and SHA-256.
- [ ] Test Chinese names, Unicode paths over 260 characters, sparse files, ACL denied folders, locked handles, hidden items, junctions and hard links. Verify 125%, 150% and 200% DPI and tray restoration.
- [ ] Test removable-drive letter reuse and duplicate volume identities. Verify no previous selections become active.
- [ ] Check cross-volume SHA-256, alternate streams, same-name races, full target, source modification, unplug and interruption at each transaction checkpoint. Restore a source whose target changed.
- [ ] Test opt-in automatic jobs, exclusions, rule edits, cancellation, quotas, disabled schedules and sleep. No automatic permanent changes.
- [ ] Exercise quarantine and restore, protected paths, changed copy, native Recycle Bin listing, individual restore conflict, stale selections, empty confirmation and cancellation.
- [ ] Verify multipage reports and redaction. Repeat multi-day forecasts after unusual growth, gaps and recovery.

The tag workflow grants no sensitive capabilities. For an independently reviewed native build, record the tested features and exact commit before using workflow_dispatch. Do not infer review from compilation. Do not enable an operation that fails any relevant check.
