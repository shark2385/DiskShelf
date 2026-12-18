# Roadmap

## Windows validation

- Run the native [release checklist](release-kit/RELEASE_CHECKLIST.md) on Windows 11 x64 and Windows 10 22H2 x64. Keep system Temp changes, permanent deletion, automatic quarantine and migration gated until documented acceptance.
- Validate NTFS alternate streams, removable volume replacement, crash recovery, sharing violations and ACLs. Evaluate Authenticode release signing.

## Further work

- Evaluate forecasts against longitudinal, consented local traces. Measure forecast errors separately after large cleanups. Add optional weather history deletion and a longer-range chart.
- Improve recovery for interrupted copy files and offer multiple saved rule profiles. Review the safety of moving quarantine away from directories affected by system cleanup tools.
- Evaluate native recycle-item management only with an identity-preserving design. Keep overwrite prohibited.
