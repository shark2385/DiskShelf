# DiskShelf v0.1.0 · dot 交接手册

本包是源码交接件。仓库上传、运行 Windows 构建、公开仓库和正式发布均由 dot 在获得相应授权后处理。本文中的仓库地址和构建产物位置是目标值。不要把路径当成产物已经存在的证据。

## 一、核对交接清单

以下相对路径以解压后的项目根目录为准。

| 项目 | 位置或验收条件 |
| --- | --- |
| 01 仓库 | `https://github.com/shark2385/DiskShelf`，默认分支 `main` |
| 02 根目录 | `DiskShelf/`，该目录同时含有 `package.json` 与 `.github/` |
| 03 上传内容 | 根目录中的源码、配置、脚本、测试、素材、文档、许可证、锁文件、发布资料和隐藏配置。上传目录内的内容，避免仓库再嵌套一层 DiskShelf |
| 04 排除项 | `.git/`、`node_modules/`、所有 `target/`、`dist/`、测试缓存、私人路径记录、本地数据库及边车文件、凭据、私密配置、构建产物与外层 ZIP |
| 05 主页 | [README.md](../README.md) 默认英文，[README.zh-CN.md](../README.zh-CN.md) 简体中文 |
| 06 品牌 | [原始 SVG](../assets/branding/logo.svg)、[多尺寸 ICO](../assets/branding/icon.ico)，应用内资源位于 `src-tauri/icons/` |
| 07 展示图 | [Social Preview](../assets/showcase/social.png) 1280 × 640，[README 主视觉](../assets/showcase/hero.png) |
| 08 截图 | `assets/screenshots/`，保留 Web UI Preview · Demo Data 标注 |
| 09 演示 | [操作 GIF](../assets/demo/tour.gif)，仅表示真实前端在演示环境中的操作 |
| 10 工作流 | [CI](../.github/workflows/ci.yml)、[Windows 构建](../.github/workflows/release.yml)、`.github/scripts/` |
| 11 版本说明 | [RELEASE_NOTES.md](RELEASE_NOTES.md)，含完整英文与简体中文 |
| 12 安装包 | Windows 作业内 `src-tauri/target/x86_64-pc-windows-msvc/release/bundle/{nsis,msi}/`，从对应运行的 `DiskShelf-v0.1.0-windows-x64` artifact 下载 |
| 13 校验文件 | 同一 artifact 的 `SHA256SUMS.txt` 校验安装包等文件。外层源码 ZIP 另用交付消息中的 SHA-256 校验 |
| 14 简介 | A modern, open-source disk analyzer, smart file organizer, and safe disk cleanup tool for Windows. |
| 15 Topics | 从 [GITHUB_PUBLISH_INFO.md](GITHUB_PUBLISH_INFO.md) 逐项录入全部 16 个 Topics |
| 16 标签 | `v0.1.0` |
| 17 标题 | DiskShelf v0.1.0 — Make Space. Stay Organized. |
| 18 安全审计 | 以 [SECURITY_AUDIT.md](SECURITY_AUDIT.md) 的实测结果、未决风险和限制为准。桌面端只预览文件更改 |
| 19 当前构建 | 见 [BUILD_REPORT.md](BUILD_REPORT.md)。源码包没有可直接发布的 Windows EXE 或 MSI |
| 20 Windows 验证 | 见 [TEST_REPORT.md](TEST_REPORT.md)。Linux 上的检查和界面录屏不能证明 Windows 本机行为通过 |
| 21 待办 | 完成本机测试、安装验收与签发流程。预览以外的文件操作等后续功能见 [路线图](../ROADMAP.md) |
| 22 发布门槛 | 在 [RELEASE_CHECKLIST.md](RELEASE_CHECKLIST.md) 逐项登记提交、运行记录、测试结果和审核结论 |

## 二、解压与上传

1. 先核对 ZIP 大小和 SHA-256。检查归档条目，拒绝绝对路径、上级目录跳转和意外链接。解压到空目录，显示隐藏文件，确认 `.github/`、`.gitignore`、`package-lock.json` 和三个 Rust 子目录各自的 `Cargo.lock` 完整。用 Node.js 24 执行 `node .github/scripts/check-docs.mjs`。
2. 检查源文件、测试数据、报告、截图和 Git 待提交列表。移除敏感文件，若凭据已经泄露则立即撤销。禁止把凭据、验证码或私有日志写入交接文件、提交或 Actions 输出。
3. 确认操作身份、仓库所有者和授权范围。若目标已存在，先读取默认分支并核对历史，使用独立分支和合并请求，禁止覆盖已有工作。若不存在，仅在授权范围内按指定名称建立私有空仓库，不预置其他 README 或许可证。核对 Actions 用量和免费额度，避免上传触发额外费用。费用条件不明时先暂停自动运行。
4. 通过受信任的 Git 客户端上传项目根目录内的全部审核文件。逐项核对隐藏目录，确认仓库首页直接展示英文 README，中文切换和图片均可打开。按发布信息设置简介、Topics、默认分支，在仓库设置中上传 Social Preview。启用可用的私密安全报告入口。

## 三、构建、验收与发布

1. 在 Actions 中为候选提交运行 **CI**，核对 Windows 文件系统安全测试日志。再手动运行 **Windows release artifacts**，该流程重新检查源码，只上传构建产物，不自动创建公开 Release。若工作流未显示，先确认默认分支存在工作流且具备运行权限。
2. 匹配 artifact 中 `BUILD.txt` 的提交号，下载两种安装包并核验每个文件的 SHA-256。构建产物保留 14 天，及时归档。分别在干净的 Windows 环境验证安装、离线运行、卸载和核心流程。特别检查回收站、隔离、恢复、迁移等实验代码没有进入生产命令。测试只使用可丢弃的数据。
3. 若安全测试失败、关键测试缺失、校验不一致或存在数据丢失风险，停止发布并保留日志。修复后重新测试。禁止跳过安全断言、启用未验证的写操作或把预览写成已执行。
4. 完成发布清单并取得授权后，在已批准的同一提交创建 `v0.1.0` 标签并推送。核对标签触发的工作流和实际安装包，重新执行校验与安装验收。不要混用不同运行的校验文件与安装包。
5. 从该标签创建 Release 草稿，填入指定标题及中英文说明。附上已核验的 EXE、MSI、`SHA256SUMS.txt`、`BUILD.txt`、`LICENSE`、`THIRD_PARTY_NOTICES.md` 和 `THIRD_PARTY_LICENSES.txt`。不得把源码 ZIP 改名为便携版。确认没有虚构的签名、下载地址或状态徽章。
6. 仅在获得公开授权且所有适用检查通过后才调整仓库可见性并发布正式版本。发布后从公开页面复核下载、校验值、截图和 README 链接。若发布后发现严重安全问题，立即撤下受影响版本，保留证据并通知维护者。
