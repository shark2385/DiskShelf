# Contributing to DiskShelf

Start with [the feature boundaries](ROADMAP.md), [architecture](ARCHITECTURE.md) and [community guidelines](CODE_OF_CONDUCT.md). Use an issue template for bugs or suggestions. For data-loss risks or vulnerabilities use [private reporting](SECURITY.md). Discuss new permissions and dependencies before implementing them.

## Development

Use Node.js 24 with npm, stable Rust with rustfmt and Clippy, and the checked-in locks. Windows desktop work requires the x64 MSVC toolchain, Windows SDK, C++ build tools and WebView2. Build the web assets before testing the native crate. The commands below run from the repository root.

```sh
npm ci
npm run typecheck
npm run lint
npm test
npm run build
npx --no-install playwright install chromium
npm run test:e2e
cargo test --locked --manifest-path engine/Cargo.toml
cargo test --locked --manifest-path safety/Cargo.toml --all-features
cargo test --locked --manifest-path src-tauri/Cargo.toml
```

Run the safety tests only on an isolated development machine with a disposable temp directory. Keep experimental features out of the desktop dependency graph. Each Rust crate owns a lockfile. Check each with `cargo fmt --manifest-path <crate>/Cargo.toml --all -- --check` and `cargo clippy --locked --manifest-path <crate>/Cargo.toml --all-targets -- -D warnings`. Also check safety with `--all-features` before the final `--`.

Playwright uses a test-only Rust process connected over standard input and output. Its isolated temporary directory is the only allowed scan root. Use `npm run tauri -- dev` on Windows to exercise real IPC. Do not test on someone else's documents or clean a machine's real temporary files.

## Pull requests

1. Branch from `main`. Make one coherent change, explain the user-visible effect and keep generated build output out of Git.
2. Preserve typed IPC and structured error handling. Use localizable strings, keyboard-accessible controls and readable light and dark colors. Format Rust with rustfmt and keep TypeScript lint-clean.
3. Add tests for success, cancellation and relevant failure modes. For filesystem work, cover links, permissions, replacement, destination conflicts, interrupted operations and recovery. Windows-specific assertions must run on Windows. Do not weaken assertions to pass CI.
4. Update both READMEs and release documentation when behavior changes. Review new licenses, regenerate the relevant locks, run `node .github/scripts/licenses.mjs` and update [third-party notices](THIRD_PARTY_NOTICES.md).
5. Fill in the pull request template with actual test results. Redact all private data. Maintainers check safety, accessibility, offline operation and evidence for release claims before merging.

Contribute only material you have permission to distribute. Original contributions are under the [MIT license](LICENSE). Third-party files retain their own terms.
