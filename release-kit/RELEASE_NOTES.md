# DiskShelf v0.1.0 — Make Space. Stay Organized.

**Source preview · Windows x64 · MIT**

DiskShelf is a local disk analyzer for Windows. Open a drive or folder, explore what takes up space and inspect proposed changes before you reorganize anything. The application works offline with no registration, ads or telemetry.

## In this version

- Scan local drives and folders, pause or cancel a job, and reopen the last committed index. Inspect logical size, allocated space where available, and skipped-item counts.
- Explore the treemap, folder tree, file-type breakdown, filtered file lists, large files and empty directories.
- Compare same-size candidates using samples, full SHA-256 and a final byte comparison. Review exact groups and mark a copy to keep.
- Preview folder organization, personal file migration and a conservative rule for old user temporary files. Check destinations, conflicts, protection and exclusions before making any decision.
- Review local history, installed-app estimates and the activity journal. Export CSV or JSON scans. Switch between English and Simplified Chinese, use the command palette and hide paths for screenshots.

## Safety and limits

Changes to scanned files are disabled. No cleanup, quarantine, recycling, undo or migration is executed by this desktop build. The Recovery Center explains those limits. Estimates are not measured space freed. Reports can contain private names and paths. Store them carefully. Index data uses local SQLite and is not encrypted by DiskShelf.

Windows 11 x64 is the primary target. Windows 10 22H2 x64 compatibility requires a separate test. Native verification and installer acceptance are pending for this source delivery. No ARM64 or portable distribution is included. A protected or offline item may be skipped. One job runs at a time. Automatic previews check collisions within the current page and with existing targets. The duplicate result is limited to 20,000 verified items. Narrow the scope if the limit is reached.

## Installation and integrity

This archive contains source. The build instructions are in the English and Chinese READMEs. After installer validation and authorized publication, use a single x64 NSIS EXE or MSI from the same release as its SHA256SUMS.txt. Install the Microsoft Edge WebView2 Runtime from Microsoft first if missing. No code signing certificate is included. SmartScreen can display a warning. Keep security protections enabled and stop if authenticity is uncertain.

Compute SHA-256 using PowerShell, substituting the exact downloaded file name in the second command.

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath '.\DiskShelf-v0.1.0-source.zip'
Get-FileHash -Algorithm SHA256 -LiteralPath '.\installer-file-name.exe'
```

Check the source ZIP against the separate delivery message and the installer against its exact entry in the trusted release checksum list. A mismatch means the file should not be used.

---

## 简体中文

**源码预览版 · Windows x64 · MIT**

DiskShelf 帮助你找到磁盘空间的去向，比较完全相同的文件，预览文件整理和迁移方案。所有分析在本地进行，离线可用，无需注册，无广告和遥测。

### 本次功能

- 扫描本地磁盘或目录，支持暂停、取消和读取上次完整索引。区分逻辑大小、可获得的分配空间及跳过项。
- 通过矩形树图、目录树、类型分布、文件列表及筛选定位大文件与空目录。
- 根据文件大小分组，经抽样、完整 SHA-256 与逐字节复核后显示完全重复的文件，可标记保留副本。
- 预览分类整理、个人文件迁移和过期临时文件清理方案。检查目标路径、重名冲突和保护规则。
- 查看历史、应用安装大小估算和任务日志。可导出 CSV 或 JSON 扫描报告，支持中英文切换、命令面板和截图隐私模式。

### 安全与限制

桌面版不会删除、改写或移动扫描对象。清理、隔离、回收、恢复、实际迁移均未开放，恢复中心说明了这些限制。估算值不等于实际释放空间。报告含真实名称和路径，本地索引没有额外加密。

首要目标为 Windows 11 x64，Windows 10 22H2 x64 需单独兼容性验证。本次源码交付仍待 Windows 本机和安装包验收，不含 ARM64 或便携版。权限受限项和云占位文件可能被跳过。一次运行一个后台任务。自动预览检查当前页及已存在的目标冲突。完全重复项超过 20,000 个时需缩小扫描范围。

### 安装与校验

当前压缩包为源码，构建方法见中文 README。待安装包验收通过并获得发布授权后，从同一版本下载一种 x64 EXE 或 MSI 及 SHA256SUMS.txt。若缺少 WebView2 Runtime，先通过微软官方渠道安装。软件未签名，SmartScreen 可能提示风险。保留系统防护，来源不明时停止安装。

上方 PowerShell 示例分别计算源码包与安装包的 SHA-256。第二条命令需换成实际文件名。源码包对照交付消息，安装包对照可信发布页同名条目。校验不一致时不要使用该文件。
