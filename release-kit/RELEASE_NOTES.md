# DiskShelf v0.1.0-preview

## 简体中文

本版提供 Windows x64 只读磁盘分析。扫描本地磁盘或文件夹，进入空间树图查看目录，按类型和大小筛选，按需运行 SHA-256 与逐字节重复校验。支持暂停、继续、取消、重新扫描、历史趋势和用户主动导出。整理、清理、迁移和恢复只展示分析或状态，无法执行文件操作。

本次交付含未签名的 Setup 和 MSI。Linux 交叉构建的安装包已完成解包和 Wine 离线安装、卸载检查。Windows 11、Windows 10 22H2、WebView2 正常联网安装与桌面启动待实测。SmartScreen 可能警告未知发布者。请先阅读 [安装说明](../INSTALL.zh-CN.md)、[已知问题](KNOWN_ISSUES.md) 和 [测试报告](TEST_REPORT.md)。

## English

Windows x64 preview for local disk and folder analysis. Inspect the space map, filter by type or size, pause or cancel scans, compare snapshots and verify duplicates with SHA-256 and byte comparison. File operations remain disabled. Report export requires an explicit destination.

Choose one unsigned installer and verify its SHA-256. The cross-built Setup can install WebView2 online when missing. Its companion MSI requires an installed runtime. SmartScreen may warn about the unknown publisher. Leave Windows protection enabled. Native Windows validation is pending. The Windows workflow produces separate MSVC artifacts with their own hashes.
