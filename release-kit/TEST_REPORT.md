# DiskShelf v1.0.2 测试报告

基线为 shark2385/DiskShelf 的 6a77008330e465d944ca1039b3edbe6035790994。实测平台为 Linux x86-64、Chromium 及 Wine 10。未运行 GitHub Windows Runner，未在 Windows 11 或 Windows 10 实机验收。以下计数按各套件最终一次完整运行统计，复测不重复计入。

## 已执行的检查

| 检查 | 结果 | 证据 |
| --- | --- | --- |
| TypeScript、ESLint、Vitest、Vite | 类型与静态检查通过，8 项单元测试通过，生产前端构建完成 | [前端日志](logs/web.txt) |
| Rust Linux | 引擎 14、安全层 22、服务单元 4、服务集成 15，共 55 项通过。三个 crate 的 fmt 与 Clippy 通过 | [Rust 日志](logs/linux.txt) |
| Chromium 连接 Rust QA 进程 | 11 项通过。14 个页面最小窗口检查，中英文、搜索、树图、暂停取消、隔离恢复、重复副本、天气和 PNG 保存 | [端到端日志](logs/e2e.txt) · [中文截图复测](logs/zh-screenshot.txt) |
| 跨文件系统 | 独立源目录到 /dev/shm，迁移 2 MiB 文件，撤销后逐字节比对源与保留副本 | [迁移日志](logs/migration.txt) |
| 规模检查 | 100,000 文件，1,000 目录，6,400,000 逻辑字节，双线程，3.1939 秒，进程峰值 RSS 23,796 KiB。Linux tmpfs 调试构建，不代表 Windows 磁盘速度 | [测量](logs/stress.txt) |
| Windows GNU x64 | 发布构建和 Clippy 通过，Tauri 内嵌生产前端 | [编译](logs/tauri.txt) · [Clippy](logs/windows-clippy.txt) |
| Windows 测试程序在 Wine 执行 | **48 通过，6 失败**。详见下表 | [完整输出](logs/windows-tests-wine.txt) |
| 安装器 | 解包与应用文件、WebView2Loader.dll 比对，Wine 受控安装、快捷方式、版本、卸载、缺 WebView2 负向启动检查 | [生命周期](logs/wine-install.txt) |
| 依赖与工作流 | npm audit 报告 0 漏洞。573 条 npm 与 Windows Rust 依赖许可元数据检查通过。对 3,324 条本地 OSV 记录和 411 组依赖版本进行辅助匹配，未报告命中。actionlint 与 PowerShell 语法解析通过 | [依赖检查](logs/dependencies.txt) · [工作流](logs/workflows.txt) |

OSV 离线匹配不是实时 RustSec 审计。三个 Cargo.lock 的 cargo audit 仍需在 CI 运行。安装器没有 DiskShelf 数字签名。

## 文件操作与异常恢复

使用独立临时目录。覆盖同名文件保留、预览后替换源文件、新硬链接、权限不足、取消后原件完整、目标冲突、用户保护路径、保留副本变化、空目录重新检查、中文文件名、批量重命名、自定义规则、真实跨设备校验和用户拒绝确认。隔离测试将已完成的记录置回 pending 后重新打开 SQLite 并核对位置，模拟日志提交中断。未模拟物理断电。隔离文件永久删除分支只在测试环境验证显式口令和确认。生产交付版锁定该入口。始终拒绝同名覆盖，没有执行破坏性覆盖测试。

## 磁盘天气

- 真实系统卷读数和独立目录扫描同时显示。页面验证历史不足、简报、全部磁盘、每日回顾、动画开关和阈值持久化。测试发现快速变更设置会覆盖前次写入，已改为串行保存，重新加载验证通过。
- 960 × 540 PNG 经过实际保存、读回比对和同名拒绝测试。产品使用系统另存为对话框，测试桥限制写入临时目录。
- 算法测试使用确定性输入覆盖 7 种天气、五日前无预测、同盘符不同卷、模型断档、数据库重开、短时下降预警、恢复解除及非耗尽趋势。未在真实硬盘上积累五天数据，未验证长期预测误差。

## Wine 未通过的 6 项

| 用例 | 实际问题 |
| --- | --- |
| windows_junction_cannot_escape_or_loop | Wine 创建目录联接失败，未验证真实 NTFS 联接 |
| destination_link_substituted_after_approval_is_rejected、directory_link_in_source_or_destination_is_rejected | 测试创建目录链接返回错误 50 |
| changed_recovery_object_is_never_restored、verified_copy_quarantine_and_restore_leave_destination_intact、migration_verifies_bytes_and_undo_keeps_copy | 文件流检查返回错误 1，迁移被拒绝，未通过这些正向复制路径 |

没有删除失败用例或跳过安全检查。Windows 实机待办包括完整 WebView2 启动、交互式安装、升级和卸载、普通用户与 UAC、中文用户名、不同 DPI、真机跨卷和拔盘、NTFS 数据流与重解析点、定时清理、原生确认、回收站、进程崩溃恢复以及长期天气对照。见[验收清单](RELEASE_CHECKLIST.md)。
