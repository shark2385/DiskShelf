# DiskShelf v0.1.0-preview 安装说明

优先面向 Windows 11 x64。Windows 10 22H2 x64 仍待兼容性测试。随交付包提供的是 Linux 交叉构建的 Windows 程序，已做解包、兼容层离线安装和卸载检查。Windows 实机启动尚未验收。建议先在测试机上试用。

## 选一个安装包

| 文件 | 用途 |
| --- | --- |
| DiskShelf-0.1.0-preview-x64-Setup.exe | 推荐。按当前用户安装，内置微软 WebView2 引导程序。若缺少运行时，首次安装需要联网。 |
| DiskShelf-0.1.0-preview-x64.msi | 适合已装 WebView2 的电脑。此交叉构建的 MSI 会检查运行时，缺少时请用 Setup 或先安装微软运行时。 |

两种格式任选一个。切换格式或换用后续 Windows Runner 生成的包前，请先退出应用并卸载旧版。无需安装 Node.js、Rust、Git 或开发工具。WebView2 与 Edge 浏览器是两个组件。

## 校验和安装

1. 把 ZIP 完整解压到本地目录。单独下载时，把安装包和同一批次的 SHA256SUMS.txt 放到一起。请从可信的项目来源获取文件。
2. 在这个目录打开 PowerShell，执行下面的命令核对散列值。使用 MSI 时把文件名换成上表中的 MSI 文件名。大小写无影响。若值不一致，请停止安装。

   ~~~powershell
   Get-FileHash .\DiskShelf-0.1.0-preview-x64-Setup.exe -Algorithm SHA256
   Get-Content .\SHA256SUMS.txt
   ~~~

3. 双击所选安装包，按向导操作。从开始菜单搜索 **DiskShelf**。本批交叉构建的安装目录是 %LOCALAPPDATA%\Programs\DiskShelf。MSI 可能只显示进度窗口。程序按当前用户权限运行。
4. 两个安装包和应用本体均未签名。SmartScreen 可能提示“Windows 已保护你的电脑”或“未知发布者”。SHA-256 可以校验文件是否一致，无法证明发布者身份。请保留安全防护，来源不明、组织策略阻止或不能确认安全时停止安装。

## 第一次使用

- 在“总览”选择磁盘，或按 Ctrl+O 先扫描一个熟悉的小目录。底栏显示进度，可以暂停、继续、取消。取消后保留上一次完整结果。
- 点击左侧矩形进入目录，右侧文件类型可以筛选文件。“大文件”默认显示至少 100 MB 的文件。“重复文件”需要单独启动内容校验。
- 容量条来自系统。树图显示已索引的逻辑字节。权限不足、重解析点、联机占位符、硬链接、文件系统元数据和压缩会造成差异。会跳过无法安全读取的项目。无需为扫描授予管理员权限。
- 清理、整理、迁移和恢复均未启用文件操作。独立导出报告会新建用户选择的 CSV 或 JSON 文件。报告包含真实路径，即使开启了隐私显示模式也应谨慎分享。

## 排障和卸载

- 缺少运行时时，安装 [微软 WebView2 Evergreen Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) 或联网重跑 Setup。离线设备可提前准备微软提供的 x64 Evergreen Standalone Installer。
- 空白界面或无法启动时，请检查运行时、当前账户的本地应用数据目录访问权限，以及安全软件是否隔离了应用或 WebView2Loader.dll。请勿从不明网站单独下载 DLL。
- 关闭 DiskShelf，在“设置 → 应用 → 已安装的应用”中搜索 DiskShelf 并卸载。系统共享的 WebView2 保留。交叉构建的卸载程序保留 %LOCALAPPDATA%\io.github.shark2385.diskshelf 下的本地索引、偏好和历史。该目录可能包含敏感路径。卸载不会删除已导出的报告或被扫描文件。
- Windows Runner 使用 Tauri 官方模板，路径、界面和 MSI 权限提示可能不同。请以对应构建的校验清单为准。
