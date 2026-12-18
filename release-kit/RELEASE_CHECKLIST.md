# v0.1.0 release approval

Complete this checklist against one immutable commit. Preserve evidence in the release record. An unchecked item is pending. This template does not certify a build.

## Source and authority

- [ ] Record the owner’s authorization, repository, commit SHA, reviewer and UTC date. Confirm access and budget for Windows Actions without extra charges.
- [ ] Verify the source ZIP against the SHA-256 delivered separately. Expand it into an empty directory. Confirm hidden configuration and one project root.
- [ ] Inspect staged and ignored files for credentials, private paths, databases, test fixtures with personal information and unwanted binaries.
- [ ] Verify all four dependency locks, versions in package and native manifests, MIT coverage, third-party notices and corresponding redistribution terms.
- [ ] Check both READMEs, issue forms, security contact, links, original icons, cover, screenshots and demo labels. Compare every advertised feature with the actual default build.
- [ ] Review [test](TEST_REPORT.md), [build](BUILD_REPORT.md) and [security](SECURITY_AUDIT.md) reports. Resolve findings, record limitations and remove unsupported release claims.

## CI and Windows acceptance

- [ ] Run CI on the intended commit, including web checks, Playwright, formatting, Clippy, Rust tests, dependency audit and license review. Investigate missing, skipped and failed tests.
- [ ] Inspect the native dependency graph and registered commands. The release must have no experimental operations, arbitrary shell access, destructive IPC or production demo fallback.
- [ ] Verify scope, protected directories, links, junctions, denied access, hard links, changed files, conflicts, disk-full handling, copy interruption and recovery in an isolated Windows environment. Feature-specific failures block enabling the feature. Stop distribution if a shipping path may cause data loss.
- [ ] Exercise first run, no scan, real volume and folder scan, pause, resume, cancel, type statistics, treemap navigation, large files, exact duplicates, history persistence, privacy and report export. Check both languages, keyboard focus, scaling, window controls, drag and resize.
- [ ] Use a clean Windows 11 x64 machine with WebView2. Test the NSIS and MSI installers separately, including launch without a network, standard-user operation and uninstall. Test Windows 10 22H2 x64 separately before claiming compatibility. Record OS builds and any deviations.
- [ ] Confirm the installed app reports the expected version, uses the correct icon and presents file changes as previews. Never disable operating-system protection during tests.

## Publishing

- [ ] Match tag, source revision, release title, both language sections and the workflow run. Download the tagged artifacts and independently recompute SHA-256 for each listed file.
- [ ] Attach only the tested installers, checksum manifest, provenance and required licensing material. Confirm WebView2 and unsigned SmartScreen guidance. Omit portable packages unless separately built and verified.
- [ ] Obtain sign-off for publication and repository visibility. Preview the release, verify links and downloads, then publish. Recheck the files from the published release against the recorded SHA-256 values.
- [ ] If published assets are wrong, withdraw the affected release, notify users of any safety risk, preserve evidence, fix and test a new version. Never silently move a public tag or replace files under the same checksum.
