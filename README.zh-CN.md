<p align="center">
  <img src="assets/branding/logo.svg" alt="DiskShelf" width="56">
</p>

<h1 align="center">DiskShelf</h1>

<p align="center"><a href="README.md">English</a> · <strong>简体中文</strong></p>

<p align="center">
  <kbd>v0.1.0 · 源码预览版</kbd> &nbsp; <kbd>Windows x64</kbd> &nbsp; <kbd>离线使用</kbd> &nbsp; <kbd>MIT</kbd>
</p>

![DiskShelf — Make Space. Stay Organized. Web UI Preview · Demo Data](assets/showcase/hero.png)

**哪些文件占满了磁盘？** DiskShelf 让你从一块磁盘逐层找到具体文件，确认哪些副本内容完全相同，还能预览杂乱的下载目录整理后会是什么样。分析在本机完成，无需注册，无广告、无遥测。

> **源码预览版。** 当前交付的是 Windows 应用源码，Windows 本机验证和安装包验收仍待完成。整理、迁移和清理功能仅生成预览，扫描到的文件会留在原处。

[构建报告](release-kit/BUILD_REPORT.md) · [测试记录](release-kit/TEST_REPORT.md) · [安全审计](release-kit/SECURITY_AUDIT.md) · [路线图](ROADMAP.md)

## 从磁盘总览找到具体文件

| 先看整体占用 | 再看空间去向 |
| :--- | :--- |
| [![磁盘总览 · Web UI Preview · Demo Data](assets/screenshots/overview.png)](assets/screenshots/overview.png) | [![空间分析 · Web UI Preview · Demo Data](assets/screenshots/analyzer.png)](assets/screenshots/analyzer.png) |
| 查看各盘容量和上次扫描时间。 | 单击矩形进入子目录，切换视图比较各类文件占用。 |
| [![大文件 · Web UI Preview · Demo Data](assets/screenshots/large.png)](assets/screenshots/large.png) | [![重复文件 · Web UI Preview · Demo Data](assets/screenshots/duplicates.png)](assets/screenshots/duplicates.png) |
| 按大小缩小范围，在资源管理器中定位文件。 | 对照经过逐字节校验的副本路径和哈希，再决定保留哪份。 |

页面图片和[操作演示](assets/demo/tour.gif)取自实际运行的 React 前端，均为 **Web UI Preview · Demo Data**，使用虚构文件。点击缩略图可查看原图。

<details>
<summary>展开观看操作演示</summary>

![DiskShelf 操作演示 · Web UI Preview · Demo Data](assets/demo/tour.gif)

</details>

## 第一次扫描

1. 在**总览**选择本地磁盘，或按 <kbd>Ctrl</kbd> + <kbd>O</kbd> 选一个小目录。容量来自 Windows，扫描完成后才显示文件统计。
2. 通过**任务中心**暂停、继续或取消。取消扫描会保留上一次完整索引。解读结果前请留意跳过的项目数。
3. 在**磁盘分析**逐层查看目录，按 <kbd>Ctrl</kbd> + <kbd>F</kbd> 搜索索引。大文件可能是重要备份、工程或虚拟磁盘，先确认用途。
4. 打开**重复文件**发起检测。程序先按大小分组，再抽样筛选、流式计算完整 SHA-256，最后逐字节比较。硬链接和空文件不进入重复分组。
5. 在**智能整理**按类型、年份、年月、扩展名或大小区间预览去向，检查同名冲突。**文件迁移**可查看拟定目标和可用空间。预览不测试写入权限，也不会预留磁盘空间。
6. 同一位置至少扫描两次后可在**磁盘历史**查看变化。按 <kbd>Ctrl</kbd> + <kbd>K</kbd> 搜索工具。在**设置**调整语言、主题、容量单位、扫描线程、排除目录和保护路径。

[整理方案](assets/screenshots/organizer.png) · [迁移预览](assets/screenshots/migration.png) · [磁盘历史](assets/screenshots/history.png) · [设置](assets/screenshots/settings.png)

## 什么文件会进入清理预览？

[![安全清理预览，规则、原因和风险 · Web UI Preview · Demo Data](assets/screenshots/cleanup.png)](assets/screenshots/cleanup.png)

打开**安全清理 → 扫描临时目录**。`temp_expired` 仅考虑当前用户本地 Temp 目录第一层、至少 7 天未修改的普通 `.tmp` 文件。子目录、受保护文件和链接均排除。展开一行可检查入选原因，也能取消勾选、排除所在目录或将路径加入保护列表。

勾选大小是候选文件的估算值。预览不会释放空间，移入同盘隔离区或回收站也可能继续占用空间。当前桌面版不执行删除、移动、隔离、覆盖或还原扫描文件的操作。恢复中心说明了这些限制。重要文件请保留独立备份。

## 安装与兼容性

- **首要目标**为 Windows 11 x64。Windows 10 22H2 x64 兼容性待单独验证，ARM64 列入后续计划。
- **运行环境**需要微软 Edge WebView2 Runtime。若系统缺少此组件，请先通过微软官方渠道安装 x64 运行时。安装包不会自动下载。准备完成后可离线分析。
- **安装包**不包含在当前源码包中。待正式版本发布后，从同一版本选择当前用户安装的 NSIS EXE 或 MSI，核对 SHA-256 后安装其中一种。未签名程序可能触发 SmartScreen。请核对来源和校验值，保留 Windows 安全防护，无法确认来源时停止安装。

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

安装包输出至 `src-tauri/target/x86_64-pc-windows-msvc/release/bundle/`。在其他平台开发界面时，可在 `npm ci` 后执行 `npm run dev:demo`，该模式仅加载演示数据，不能扫描设备。测试方法见[贡献指南](CONTRIBUTING.md)，已验证的构建结果见[构建报告](release-kit/BUILD_REPORT.md)。

## 隐私与常见问题

**扫描数据保存在哪里？** 路径、文件元数据、选过的目录、设置和历史保存在本机 SQLite 中。按 <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>P</kbd> 可隐藏界面上的文件名和路径。CSV 和 JSON 导出仍含真实路径，分享前请检查。[隐私说明](PRIVACY.md)

**为什么扫描结果与系统容量不同？** 系统容量反映整个卷的使用情况。扫描统计所选范围内可读取的文件。排除项、权限、文件系统元数据、链接、云占位文件和压缩均可能造成差异。同一硬链接文件在一次扫描范围内只计一次。

**清理列表是空的，正常吗？** 正常。个人资料、浏览器配置和系统组件均不属于这条临时文件规则。空文件夹一般也不会占用明显空间。

**软件如何工作？** Tauri 2 连接 React、TypeScript 和 Vite 界面与 Rust 后端。文件系统访问、SQLite 索引与安全检查都由后端负责。[架构说明](ARCHITECTURE.md)介绍了进程边界、持久化与任务取消机制。

## 参与项目

[贡献指南](CONTRIBUTING.md) · [社区规范](CODE_OF_CONDUCT.md) · [私下报告安全问题](SECURITY.md) · [更新记录](CHANGELOG.md) · [路线图](ROADMAP.md)

DiskShelf 原创代码和美术资源使用 [MIT 许可证](LICENSE)。依赖和随附的第三方资产保留[各自的许可条款](THIRD_PARTY_NOTICES.md)。
