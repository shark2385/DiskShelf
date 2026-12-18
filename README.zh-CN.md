<p align="center">
  <img src="assets/branding/logo.svg" alt="" width="58">
</p>

<h1 align="center">DiskShelf</h1>

<p align="center">看看磁盘空间都用在哪，找出大文件和重复文件。无需联网，扫描只读。</p>

<p align="center">
  <a href="https://github.com/shark2385/DiskShelf/releases/download/v0.1.0-preview/DiskShelf-0.1.0-preview-x64-Setup.exe"><strong>下载 Windows 安装包（Setup.exe）</strong></a><br>
  Windows x64 · v0.1.0
</p>

<p align="center">
  <a href="https://github.com/shark2385/DiskShelf/releases/tag/v0.1.0-preview">其他下载与校验</a> · <a href="INSTALL.zh-CN.md">安装说明</a><br>
  <strong>简体中文</strong> · <a href="README.md">English</a>
</p>

## 界面截图

**磁盘概览**

![磁盘概览](assets/screenshots/scan-preview-zh.png)

| 大文件列表 | 重复文件结果 |
| :---: | :---: |
| [![大文件列表](assets/screenshots/large-files-zh.png)](assets/screenshots/large-files-zh.png) | [![重复文件结果](assets/screenshots/duplicate-files-zh.png)](assets/screenshots/duplicate-files-zh.png) |

*截图来自 DiskShelf 在 Linux 测试环境中对样例文件的实际扫描，Windows 实机验证尚未完成。*

> **Windows x64**　扫描只读，当前版本不会整理、清理、迁移或恢复文件。Windows 实机验证尚未完成。详见[安装说明](INSTALL.zh-CN.md)和[已知问题](release-kit/KNOWN_ISSUES.md)。

[构建报告](release-kit/BUILD_REPORT.md) · [测试记录](release-kit/TEST_REPORT.md) · [安全审计](release-kit/SECURITY_AUDIT.md) · [路线图](ROADMAP.md)

## 阅读空间分布

矩形面积对应索引中的逻辑大小。点击文件夹可下钻，右侧分类可直接进入文件明细。树图将超出当前显示上限的项目合并显示。历史演示素材保存在 [视觉资源说明](docs/visual-assets.md) 中。

## 第一次扫描

1. 在**总览**选择本地磁盘，或按 <kbd>Ctrl</kbd> + <kbd>O</kbd> 选一个小目录。容量来自 Windows，扫描完成后才显示文件统计。
2. 通过**任务中心**暂停、继续或取消。取消扫描会保留上一次完整索引。解读结果前请留意跳过的项目数。
3. 在**磁盘分析**逐层查看目录，按 <kbd>Ctrl</kbd> + <kbd>F</kbd> 搜索索引。大文件可能是重要备份、工程或虚拟磁盘，先确认用途。
4. 打开**重复文件**发起检测。程序先按大小分组，再抽样筛选、流式计算完整 SHA-256，最后逐字节比较。硬链接和空文件不进入重复分组。
5. 在**智能整理**按类型、年份、年月、扩展名或大小区间查看建议去向，检查同名冲突。**文件迁移**可查看拟定目标和可用空间。方案不检查写入权限，也不会预留磁盘空间。
6. 同一位置至少扫描两次后可在**磁盘历史**查看变化。按 <kbd>Ctrl</kbd> + <kbd>K</kbd> 搜索工具。在**设置**调整语言、主题、容量单位、扫描线程、排除目录和保护路径。

## 哪些文件会列为清理候选？

打开**安全清理 → 扫描临时目录**。`temp_expired` 仅考虑当前用户本地 Temp 目录第一层、至少 7 天未修改的普通 `.tmp` 文件。子目录、受保护文件和链接均排除。展开一行可检查入选原因，也能取消勾选、排除所在目录或将路径加入保护列表。

勾选大小是候选文件的估算值。查看候选列表不会释放空间，移入同盘隔离区或回收站也可能继续占用空间。当前桌面版不执行删除、移动、隔离、覆盖或还原扫描文件的操作。恢复中心说明了这些限制。重要文件请保留独立备份。

## 安装与兼容性

- **首要目标**为 Windows 11 x64。Windows 10 22H2 x64 兼容性待单独验证，ARM64 列入后续计划。
- **安装**　普通用户优先选择 Setup。缺少 WebView2 时，微软引导程序需要联网。交叉构建的 MSI 需要预装运行时。任选一种即可，无需开发工具。请先核对同批次的 SHA-256，保留系统防护。
- **构建产物**　请从对应交付包或成功的 [Windows 工作流](https://github.com/shark2385/DiskShelf/actions/workflows/release.yml) 获取。源码 ZIP 不含二进制。

## 从源码构建

开发者需准备 Node.js 24、npm、稳定版 Rust 的 `x86_64-pc-windows-msvc` 工具链、Visual Studio C++ 构建工具、Windows SDK 和 WebView2。构建 MSI 还需要 Windows 的 **VBSCRIPT** 可选功能。首次下载依赖和打包工具需要联网。

```powershell
npm ci
npm run tauri -- dev
```

停止开发进程后，在项目根目录打包。

```powershell
npm run tauri -- build --target x86_64-pc-windows-msvc --bundles nsis,msi -- --locked
```

安装包输出至 `src-tauri/target/x86_64-pc-windows-msvc/release/bundle/`。跨平台界面测试使用真实的 Rust 服务和临时文件。测试方法见[贡献指南](CONTRIBUTING.md)，已验证的构建结果见[构建报告](release-kit/BUILD_REPORT.md)。

## 隐私与常见问题

**扫描数据保存在哪里？** 路径、文件元数据、选过的目录、设置和历史保存在本机 SQLite 中。按 <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>P</kbd> 可隐藏界面上的文件名和路径。CSV 和 JSON 导出仍含真实路径，分享前请检查。[隐私说明](PRIVACY.md)

**为什么扫描结果与系统容量不同？** 系统容量反映整个卷的使用情况。扫描统计所选范围内可读取的文件。排除项、权限、文件系统元数据、链接、云占位文件和压缩均可能造成差异。同一硬链接文件在一次扫描范围内只计一次。

**清理列表是空的，正常吗？** 正常。个人资料、浏览器配置和系统组件均不属于这条临时文件规则。空文件夹一般也不会占用明显空间。

**软件如何工作？** Tauri 2 连接 React、TypeScript 和 Vite 界面与 Rust 后端。文件系统访问、SQLite 索引与安全检查都由后端负责。[架构说明](ARCHITECTURE.md)介绍了进程边界、持久化与任务取消机制。

## 参与项目

[贡献指南](CONTRIBUTING.md) · [社区规范](CODE_OF_CONDUCT.md) · [私下报告安全问题](SECURITY.md) · [更新记录](CHANGELOG.md) · [路线图](ROADMAP.md)

DiskShelf 原创代码和美术资源使用 [MIT 许可证](LICENSE)。依赖和随附的第三方资产保留[各自的许可条款](THIRD_PARTY_NOTICES.md)。
