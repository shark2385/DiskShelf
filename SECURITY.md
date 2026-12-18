# Security policy

Report problems against the latest source revision or latest published stable release, and include the exact commit or version. Older revisions have no guaranteed backport schedule.

## Report privately

Open **Security → Report a vulnerability** in the official DiskShelf repository when private reporting is available. If it is unavailable, ask the maintainer to enable private vulnerability reporting using a short issue without technical details. Before a repository exists, contact the person who supplied the source privately. Never include a working exploit, sensitive paths, files, credentials or a scan database in a public issue.

Include the affected build, Windows version, filesystem, relevant access level, expected behavior, impact and a minimal reproduction using disposable data. If you suspect loss, stop using the affected feature. Avoid writing to the affected drive and preserve any recovery information securely.

Maintainers should acknowledge privately, reproduce on isolated fixtures, assess other affected paths and suspend unsafe packaging. Add a regression test, verify the fix on Windows and coordinate disclosure with the reporter. Release notes should describe the risk and remediation without publishing private data. No response deadline is guaranteed.

## Security boundaries

The release application runs as the current user. It reads selected volumes or folders, maintains a local index, and can write user-requested reports. File operations use single-use tickets, revalidation and native confirmation. Scheduling requires separate authorization. Weather alerts never authorize a filesystem change. See [managed operations](ARCHITECTURE.md). The safety crate's experimental operations are isolated from desktop IPC. File selection, frontend state and an old snapshot do not establish permission to modify a file.

Treat untrusted file names and metadata as data. Review new native commands, shell interactions, path normalization, reparse handling, cloud recalls, report injection, overwrite and undo behavior in every affected change. A passing browser test cannot establish safety on NTFS.

Read [the security audit](release-kit/SECURITY_AUDIT.md) and [the release checklist](release-kit/RELEASE_CHECKLIST.md) before distributing a build.
