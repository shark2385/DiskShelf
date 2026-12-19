# DiskShelf v1.0.3 · Windows x64

Base d487170a70831fb18873a77294df2c3399434134. Built on Linux with locked Rust dependencies. The desktop target was compiled using Tauri CLI for x86_64-pc-windows-gnu. The fallback NSIS and wixl packagers produced the two unsigned installers. GitHub Actions uses separate MSVC packaging and must generate its own checksums.

| Artifact | SHA-256 |
| --- | --- |
| DiskShelf-1.0.3-x64-Setup.exe | 95ff81da19d91cef7bf98256cade1995dbae13d497bbfaf1219684be1aa5c364 |
| DiskShelf-1.0.3-x64.msi | b4d1d497c2b2a796ff3919482239dd1a10b2e6d26ad055ea5c9945d35a9b09eb |

The NSIS bootstrapper is a separate Microsoft executable. Its primary Microsoft signature and timestamp verified offline with local roots. A secondary EdgeBuild self-signed chain was untrusted. Neither DiskShelf package is signed. The staged MSI requires an existing WebView2 Runtime during ordinary installation. See [validation](TEST_REPORT.md).

[Build](logs/finaltauri.txt) · [Installer creation](logs/bundle.txt) · [Workflow validation](logs/lint.txt) · [Bootstrapper verification](logs/webview.txt)
