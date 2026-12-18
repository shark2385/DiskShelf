# v0.1.0-preview 测试报告

## 已执行

| 环境 | 检查 | 结果 |
| --- | --- | --- |
| Linux x64 | Rust fmt、Clippy，三个 crate，锁定依赖 | [43 项通过](logs/final-linux.txt)。引擎 14、隔离安全模块 21、桌面库及服务 8 |
| Linux x64 | TypeScript、ESLint、Vitest、生产构建 | [8 项单元测试通过](logs/final-web.txt)，[构建通过](logs/last-build.txt) |
| Chromium + Rust | Playwright，经进程管道调用真实 Service 及临时目录 | [8 项通过](logs/last-e2e.txt)。覆盖 14 个页面、890 × 620、两种语言、设置持久化、分页、树图、查重、暂停、继续、取消和历史更新 |
| Windows GNU x64 交叉目标 | release Clippy、测试程序编译、Tauri 程序编译 | [Clippy 通过](logs/final-lint.txt)，已生成 PE32+ 程序 |
| Wine 10 x64 | 执行 Windows 测试二进制 | [36 项通过，6 项失败](logs/final-wine.txt)。引擎 13/14、安全模块 16/21、服务及桌面库 7/7 |
| Wine 10 x64 | 交叉包安装、校验、卸载 | [两种格式的离线部署检查通过](logs/last-install.txt)。未装 WebView2，正常打开主窗口未验证 |
| 静态检查 | 两份工作流及脚本 | [actionlint 未报错](logs/check-workflows.txt)，PowerShell 7.4.19 解析了脚本和 Windows 步骤。未在 Windows 上执行 |

Chromium 使用 [测试桥](../src-tauri/examples/qa_bridge.rs) 在专用临时目录内创建真实的稀疏文件、中文路径、同内容文件、CSV 和空目录。选择目录由测试桥提供，界面直接使用 Rust 扫描结果。没有向应用注入容量、统计或查重结果。测试桥不随程序分发。此路径无法验证原生窗口、文件选择器、Windows 设置、资源管理器和系统 WebView2。

Linux 测试覆盖不可访问的目录、符号链接循环、硬链接、稀疏文件、长路径、重复样本碰撞、文件替换、空目录、取消回滚和报告禁止覆盖。新测试对比了中文文件的原始内容、修改时间、目录项数量以及 101 MB 文件长度。Windows 测试在 Wine 下还验证了隐藏属性、独占锁、混合分隔符查找和长路径。完整性测试只对测试数据负责。

## 大目录实测

在 Linux tmpfs 中创建文件，每个 64 字节。两线程、调试构建。计时不含造文件，峰值为测试进程 RSS。结果不代表 Windows 磁盘速度或整个图形程序的内存。

| 文件 | 目录 | 用时 | 峰值 KiB |
| ---: | ---: | ---: | ---: |
| 1,000 | 10 | 0.0379 s | 4,388 |
| 10,000 | 100 | 0.4659 s | 9,560 |
| 100,000 | 1,000 | 3.4935 s | 23,792 |

[原始记录](logs/measure-final.txt)中检查了文件数、字节数和零跳过。可用 cargo run --locked --manifest-path engine/Cargo.toml --example measure -- 100000 复测。

## 失败与未验证项

- Wine 的 cmd /C mklink /J 创建目录联接失败，未执行后续联接遍历断言。两个符号链接测试在准备阶段返回错误 50。三个只在实验特性中使用的恢复或移动测试返回错误 1。保留了全部失败日志和 Windows 测试断言。桌面依赖没有启用这些写操作。
- 在没有 WebView2 的 Wine 中，普通 MSI 被 LaunchConditions 拦截。为单独验证安装器，NSIS 使用 /S /STAGEOFFLINE，缺依赖时退出码为 2。MSI 使用 /qn STAGEOFFLINE=1。分别核对程序、DLL、快捷方式、卸载注册和卸载后状态。测试时启动程序走缺依赖分支，得到退出码 2。未伪造已安装运行时，未验证 WebView2 下载、正常桌面启动和联网安装。
- 需要实测 Windows 11 及 10 22H2、中文用户配置目录、多屏 DPI、NTFS 原生权限与联接、云占位符、可移动盘、磁盘满、SmartScreen、安装升级和完整卸载。详见 [验收清单](RELEASE_CHECKLIST.md)。
