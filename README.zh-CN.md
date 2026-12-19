<p align="center"><img alt="" width="58" src="assets/branding/logo.svg"></p>
<h1 align="center">DiskShelf · v1.0.3</h1>
<p align="center">Windows x64 本地磁盘天气、空间分析和文件管理</p>
<p align="center"><a href="README.md">English</a> · <a href="INSTALL.zh-CN.md">安装指南</a> · <a href="release-kit/TEST_REPORT.md">测试结果</a> · <a href="release-kit/KNOWN_ISSUES.md">功能边界</a></p>

![磁盘天气与空间分布](assets/screenshots/scan-preview-zh.png)

## 开始使用

1. 打开交付包中的 **DiskShelf-1.0.3-x64-Setup.exe**。已装 WebView2 也可选 MSI。请选择一种安装方式，软件无需开发工具。安装器未签名，请核对 SHA-256。[GitHub 发布记录](https://github.com/shark2385/DiskShelf/releases) 中的旧版本单独保留。
2. 选择磁盘或按 Ctrl+O 选目录。扫描只读，暂停或取消后保留上次完整结果。点击矩形进入子目录，按类型、大小、名称、日期和路径检索。历史页可比较类型和主要一级目录。
3. 默认显示 C 盘天气，可切换其他磁盘。每日简报提供用量、小时增长和预计耗尽预警。按卷记录真实容量，最近至少 5 个观测日且跨度达到 84 小时才估算未来五天。连续断档超过七天会重新积累。[计算方法](docs/disk-weather.md)
4. 在任务中心设置多个计划。收至托盘后可继续扫描，单击托盘图标返回。完全退出后计划暂停。导出扫描、重复、历史、操作、清理、迁移、恢复或天气报告时默认隐藏路径。

| 每日简报 | 本地分享卡片 |
| --- | --- |
| ![简报](assets/screenshots/weather-brief.png) | ![分享](assets/screenshots/weather-share.png) |

## 管理文件

- **安全清理**支持用户临时文件、DirectX、AMD、NVIDIA、Chrome 和 Edge 默认配置的部分过期缓存。仅处理[明确规则](docs/cleanup-rule.md)内的文件。隔离不直接释放同盘空间。
- **智能整理**可按类型、日期、扩展名、大小或优先规则分类。支持指定来源、排除项、大小和文件年龄。跨页保留明确选择，预览真实目标后再次确认。遇到同名可跳过或保留两份。
- **重复文件**按大小、SHA-256 和内容比对，执行前复查保留项。**恢复中心**支持批量恢复、中断检查、逐条失败原因和 Windows 回收站浏览。
- **文件迁移**允许跨盘校验复制，保留原件。移除源文件、永久删除、系统 Temp 变更、自动整理与清理、回收站写操作在此构建中锁定。覆盖始终拒绝。请在更改前备份重要资料。

![文件预览与确认](assets/screenshots/operation-review.png)

[开发](CONTRIBUTING.md) · [架构](ARCHITECTURE.md) · [隐私](PRIVACY.md) · [更新日志](CHANGELOG.md) · [MIT](LICENSE)
