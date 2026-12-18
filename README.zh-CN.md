<p align="center"><img alt="" width="58" src="assets/branding/logo.svg"></p>
<h1 align="center">DiskShelf</h1>
<p align="center">Windows 本地磁盘天气、空间分析与可恢复的文件管理 · v1.0.2</p>
<p align="center"><strong><a href="https://github.com/shark2385/DiskShelf/releases/download/v1.0.2/DiskShelf-1.0.2-x64-Setup.exe">下载 Windows x64 安装包（Setup.exe）</a></strong> · <a href="https://github.com/shark2385/DiskShelf/releases/tag/v1.0.2">其他下载与校验值</a></p>
<p align="center"><a href="README.md">English</a> · <a href="INSTALL.zh-CN.md">安装指南</a> · <a href="release-kit/TEST_REPORT.md">测试报告</a> · <a href="release-kit/KNOWN_ISSUES.md">功能边界</a></p>

![磁盘天气与空间分布](assets/screenshots/scan-preview-zh.png)

在同一页查看磁盘空间趋势和扫描结果。

## 从天气开始

1. 启动后默认选择 C 盘。用顶部下拉框、左侧磁盘列表或“全部磁盘”切换到 D、E 盘或可读取的移动硬盘。找不到 C 盘时使用首个可用卷。可以在设置里另选启动盘。
2. 每个卷单独显示容量、天气和整理建议。今日变化以当天首次观测为基准。点击“每日简报”查看采样时间、增长趋势和建议，点击时钟回顾历史。
3. 有至少 5 个近期观测日且跨度达到 84 小时后，才会尝试估算未来五天和耗尽时间。大雾表示趋势不稳定。网络、外部天气服务和 AI 账户均不需要。[预测口径](docs/disk-weather.md)
4. 分享按钮生成 960 × 540 的 PNG。图片只含品牌、天气和取整到 5% 的使用率。不会上传文件。前往“设置 → 常规”调整动画、使用率和小时增长预警。

| 每日简报 | 隐私分享卡片 |
| --- | --- |
| ![简报](assets/screenshots/weather-brief.png) | ![分享](assets/screenshots/weather-share.png) |

## 管理文件

- 按 Ctrl+O 选择目录，或扫描整盘。按类型、大小、名称、时间和路径查找文件，查看矩形树图、实际分配大小和历史快照。支持暂停、取消、重新扫描和 CSV / JSON 导出。
- 在文件浏览或大文件列表中勾选文件，通过“管理所选项目”批量改名、同盘移动、隔离或按扩展名分配子目录。智能整理支持类型、年月、大小和扩展名。操作以预览页实际勾选项为准。
- 重复文件按大小、SHA-256 和内容核验。每组选定保留副本，执行前会再次校验。空文件夹只移动已复查为空的合规目录。
- 安全清理可手动隔离符合[规则](docs/cleanup-rule.md)的用户临时文件和 DirectX 缓存。任务中心可以在软件运行时定时扫描。恢复中心提供历史、撤销、中断检查和 Windows 回收站入口。
- 同盘隔离保留原文件，占用空间不会因此释放。请保留隔离目录和本地数据库。更改前请独立备份重要文件。

![真实文件预览与确认](assets/screenshots/operation-review.png)

## 获取和验证

[GitHub Releases](https://github.com/shark2385/DiskShelf/releases) 中请核对实际版本。交付包内优先选择 DiskShelf-1.0.2-x64-Setup.exe，已有 WebView2 的用户也可选 MSI。两者任选其一。目标为 Windows 11 x64，Windows 10 22H2 x64 的兼容性待确认。此交叉构建未签名，SmartScreen 可能提示未知发布者。

系统 Temp 写入、跨盘迁移执行、自动清理和永久删除在本交付版已锁定，等待 Windows 原生安全验收。同名覆盖始终拒绝。请先阅读[发布说明](release-kit/RELEASE_NOTES.md)和[安装说明](INSTALL.zh-CN.md)。

[构建与开发](CONTRIBUTING.md) · [技术架构](ARCHITECTURE.md) · [隐私](PRIVACY.md) · [更新日志](CHANGELOG.md) · [MIT](LICENSE)
