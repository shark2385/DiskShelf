# DiskShelf v1.0.2 安装与使用

## 选择安装包

优先面向 Windows 11 x64。Windows 10 22H2 x64 待验证。此包是由 Linux 交叉编译的 Windows 安装包，尚未完成真实 Windows 桌面验收。请优先在测试机使用。

- **DiskShelf-1.0.2-x64-Setup.exe** 适合一般用户。当前用户安装，包含微软 WebView2 引导程序。若电脑没有运行时，需要联网安装。
- **DiskShelf-1.0.2-x64.msi** 供已有 Microsoft Edge WebView2 Evergreen Runtime 的机器使用。缺少运行时时请先从[微软下载](https://developer.microsoft.com/microsoft-edge/webview2/)或选择 Setup。
- 两种安装方式只选一个。旧版或另一安装格式请先卸载。运行软件无需 Node.js、Rust、Git 或开发工具。

## 安装

1. 解压完整交付 ZIP。打开 PowerShell，在解压目录运行下面的命令，将结果与同批 SHA256SUMS.txt 逐字核对。文件来源不可信或校验不符时停止。
2. 双击一个安装包。两个 DiskShelf 安装包均未签名。SmartScreen 可能显示未知发布者。请遵循设备安全策略，不要关闭安全软件。
3. 从开始菜单打开 DiskShelf。若无法启动，检查 WebView2 和系统架构。交叉构建默认安装到 %LOCALAPPDATA%\Programs\DiskShelf。

```powershell
Get-FileHash .\DiskShelf-1.0.2-x64-Setup.exe -Algorithm SHA256
Get-FileHash .\DiskShelf-1.0.2-x64.msi -Algorithm SHA256
```

## 首次使用

应用默认显示 C 盘天气。天气只查询容量，扫描由手动启动或已保存的定时任务触发。选择一个可丢弃的目录练习，检查矩形图、搜索、暂停和恢复。建议先配置排除和保护目录。首次观测缺少变化值，预测至少需要 5 个近期观测日。

选择文件后核对完整路径和目标，勾选确认，再通过原生对话框。每项结果单独记录。隔离文件位于原父目录下的 .DiskShelf-Vault，仍占用空间。遇到同名冲突请更换目标或先自行备份。恢复中心的“检查中断记录”只核对状态，不会自动删除遗留副本。

本包锁定系统临时目录变更、迁移执行、自动清理及永久删除。文件覆盖始终禁止。Windows 回收站由系统界面管理。实际可用空间可能受其他程序影响。

## 卸载与保留数据

先停用计划，核对恢复中心并恢复需要的项目。退出程序，进入 Windows 设置 → 应用 → 已安装的应用 → DiskShelf → 卸载。请保留 %LOCALAPPDATA%\io.github.shark2385.diskshelf 内的恢复记录和各处 .DiskShelf-Vault，直至完成核对。卸载不会自动还原文件，系统临时目录也可能被其他软件清空。请勿把隔离用作备份。
