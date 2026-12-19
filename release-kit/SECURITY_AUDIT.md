# Security review · v1.0.3

Manually traced the frontend commands, desktop allowlist, Rust service, indexed selections, protected-path policy, handle-based operations, copy checkpoints, SQLite recovery records and release workflow. A compiled feature list limits sensitive Windows operations. Automatic jobs only run in the application process. The desktop depends on managed operations, with experimental adapters excluded.

Safety tests use isolated directories. They include duplicate keepers, changed files, links, destination replacement, interrupted transactions, confirmation reuse and schedule changes. A verified copy retains the original. Failed stream inspection refuses the operation. See [test results](TEST_REPORT.md).

No claim of a third-party security audit. The local journal is sensitive. External tampering, storage loss, deleted quarantine files and missing runtime support can prevent recovery. Verify backups separately.
