# DiskShelf v1.0.3 安装说明

适用 Windows 11 x64，兼容目标含 Windows 10 22H2 x64。Android 可下载或转发，安装需在 Windows 上进行。

1. 下载后解压，在 PowerShell 运行 `Get-FileHash .\DiskShelf-1.0.3-x64-Setup.exe -Algorithm SHA256`，与随包 SHA256SUMS.txt 比较。安装包没有数字签名。SmartScreen 可能提示未知发布者，来源或校验值不符请停止安装。
2. 首选 **DiskShelf-1.0.3-x64-Setup.exe**。默认按当前用户安装，如果缺少 Microsoft Edge WebView2，将调用微软引导程序联网安装。已有 WebView2 的设备也可选 **DiskShelf-1.0.3-x64.msi**。两种方式任选一种，不需要 Node.js、Rust、Git 或管理员权限来扫描。
3. 升级前请恢复需要保留的隔离文件并备份重要数据，完全退出旧版。切换安装格式、从 GitHub MSVC 版切换到本交叉构建或旧版安装目录不同，请先卸载旧程序。请保留本地数据和隔离目录。升级后，请重新选择旧版授权的目录并重扫，按需重新建立旧计划。
4. 从开始菜单打开 DiskShelf。建议首次扫描一个普通目录，查看空间树图和大文件，随后按需扫描整盘。天气预测需要积累观测时间。收至托盘后，点击托盘图标回到窗口。
5. 如无法启动，请先安装或修复 Microsoft Edge WebView2 Evergreen Runtime。卸载时使用“设置 → 应用 → 已安装的应用 → DiskShelf → 卸载”。请先在恢复中心检查未恢复的隔离项目。卸载程序不会删除用户文件、操作日志或应用数据库。

[测试记录](release-kit/TEST_REPORT.md) · [功能边界](release-kit/KNOWN_ISSUES.md)
