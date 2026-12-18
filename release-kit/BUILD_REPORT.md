# DiskShelf v1.0.2 build report

Base commit 6a77008330e465d944ca1039b3edbe6035790994. Built on Linux for x86_64-pc-windows-gnu. These are unsigned cross-built installers. There is no Windows MSVC or GitHub Actions success claim.

| Artifact | Bytes | SHA-256 |
| --- | ---: | --- |
| DiskShelf-1.0.2-x64-Setup.exe | 5703736 | 7f036bb94d82314cdb2a49b5775f72da1673dc8a43392016cd8b1d127bea2dab |
| DiskShelf-1.0.2-x64.msi | 5421568 | 2f8073e2188e238b01656c647f4afdfa3c4b7f4c62b986062934f88ba43fed30 |
| Installed DiskShelf.exe |  | eee508377c95375cc56dbde948a68a2b7f2be57fb6c0b022eba65e9defd71051 |
| Installed WebView2Loader.dll |  | 86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5 |

## Build sequence

The existing Tauri 2 desktop was built with npm run tauri -- build --no-bundle --target x86_64-pc-windows-gnu -- --locked. The embedded assets are index-DMLO5GP9.js and index-C3iEE5Z8.css. The cross-packaging script uses makensis, Python 3 and wixl. It packages the release binary and x64 WebView2 loader, assigns the application icon and creates a current-user shortcut and uninstall entry. The unsigned NSIS stub has its PE checksum populated before distribution. A checksum is independent of a digital signature.

The Setup includes the Microsoft Evergreen bootstrapper, which may require internet access. Its primary Microsoft signature verified with supplied Microsoft roots and revocation checks disabled. The secondary EdgeBuild chain did not verify. This result applies only to the bootstrapper. The MSI requires the runtime to be present.

The Windows release workflow instead builds the native Tauri MSVC installers, tests installation, launch through ui_ready and removal, then uploads outputs and fresh checksums. Those future packages will have different hashes. Use matching SHA256SUMS.txt files only.

[Build environment](logs/toolchain.txt) · [Tauri](logs/tauri.txt) · [Bundle](logs/bundle.txt) · [PE and MSI checks](logs/artifacts.txt) · [Bootstrapper](logs/webview2.txt) · [Wine](logs/wine-install.txt) · [Test results](TEST_REPORT.md)
