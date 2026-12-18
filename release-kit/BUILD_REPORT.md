# DiskShelf v0.1.0 build record

Source handoff, 2026-12-17 UTC. The cloud host ran Debian 13 x86-64. No GitHub workflow ran on this host.

| Stage | Result | Evidence |
| --- | --- | --- |
| Frontend | Passed | TypeScript and Vite 7.3.8 produced HTML, local Inter font, JS and CSS. The release bundle did not contain the sample dataset |
| Rust | Passed | Locked Linux tests, format and Clippy checks on engine, safety and desktop service. Windows GNU cross-target Clippy included all targets |
| Tauri Windows x64 | Passed | Cross-linked a debug PE32+ x86-64 application with local web assets using Tauri CLI. Verified file type and adjacent WebView2Loader.dll. Executable excluded from the source archive |
| Windows MSVC release | Not verified | No Windows runner used |
| Native runtime and installer packages | Not verified | No installation, NSIS, WiX, portable ZIP, signing or SmartScreen acceptance run |
| GitHub Actions | Not verified | Static actionlint checks of both workflow files passed. Workflow execution is delegated to dot |
| Product images | Passed | Real React demo capture, 12 PNG screenshots, two cover assets, 159-frame GIF at 5 fps, 31.8 seconds. See [capture instructions](../docs/visual-assets.md) |

## Commands and build constraints

Node 24.22.3, npm 11.19.1, Rust 1.100.1, Tauri 2, Windows GNU Rust standard library, MinGW-w64 binutils and GCC 14 POSIX linker. The bundled SQLite C source was compiled for Windows with Zig CC. The initial linker lacked Windows import libraries. Supplying the MinGW-w64 x64 sysroot and linker resolved the failure.

```sh
npm ci
npm run typecheck
npm run lint
npm test
npm run build
npm run test:e2e
npm run tauri -- build --debug --no-bundle --target x86_64-pc-windows-gnu -- --locked
```

The cloud build used CARGO_PROFILE_DEV_DEBUG=0, CARGO_BUILD_JOBS=2 and CARGO_INCREMENTAL=0. The cross build is compile and link evidence only. End users should wait for validated Windows installation packages. Do not redistribute a local debug binary. The official build uses x86_64-pc-windows-msvc and the [Windows workflow](../.github/workflows/release.yml). WebView2 must be available before launch. The installers are configured to skip runtime downloads. No paid signing service is used.

The [release checklist](RELEASE_CHECKLIST.md) and [handoff](DOT_HANDOFF.md) distinguish the source ZIP checksum from future installer checksums. The ZIP is created and read back with `python scripts/source_zip.py`, using a source allowlist, fresh extraction, byte comparison, CRC, required-file checks and relative-link validation.
