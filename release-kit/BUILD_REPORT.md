# DiskShelf v0.1.0-preview 构建记录

基于 [main 的 5afe2ff](https://github.com/shark2385/DiskShelf/commit/5afe2ff864a1f9ccf7c8fdcf58363495b2675a79)。本次使用 Debian Linux x64、Rust 1.100.1、Node 24.22.3、Tauri CLI 2.13.1、MinGW-w64、NSIS 3.11 与 wixl 0.106 交叉构建。包未签名，没有发布到 GitHub。

| 交付文件 | 字节 | SHA-256 |
| --- | ---: | --- |
| DiskShelf-0.1.0-preview-x64-Setup.exe | 5,590,836 | 5b886110b60f05c4ef575f5874c12b14bf35a32ea7a8515506416ce1fe6511c3 |
| DiskShelf-0.1.0-preview-x64.msi | 5,243,392 | d0bdbdbe1de796da1a0ea4556dcf4d3c852fff651f3409cdc82c86996dc98f0d |

## 本批产物

先构建生产版 Vite 资源和 Tauri 2 x64 GUI，再用 [交叉打包脚本](../packaging/cross-package.sh) 生成 [NSIS](../packaging/setup.nsi) 和 [MSI](../packaging/preview.wxs)。以下命令需配置 Windows GNU 目标、交叉 C 编译器、链接器、NSIS 和 wixl。构建机使用 Zig cc 编译内置 SQLite。应从[微软官方入口](https://go.microsoft.com/fwlink/?linkid=2124703)取得并验证引导程序，实际版本可随时间变化。

~~~bash
npm ci
rustup target add x86_64-pc-windows-gnu
npm run tauri -- build --no-bundle --target x86_64-pc-windows-gnu -- --locked
bash packaging/cross-package.sh /path/to/MicrosoftEdgeWebview2Setup.exe release-files
~~~

两个包均含同一份 DiskShelf.exe、WebView2Loader.dll 和许可文件。通过 7-Zip 与 msiextract 解包，逐字节比较两个二进制与编译原件。NSIS 中的引导程序与下载原件相同。检查 MSI 的 x64 标志、快捷方式、启动条件和安装顺序。交叉包在当前用户目录注册卸载项。MSI 在缺少 WebView2 时提示安装依赖，NSIS 正常路径可调用微软引导程序。

[生产编译日志](logs/last-build.txt) · [打包日志](logs/last-bundle.txt) · [导入表与散列](logs/inputs.txt) · [安装与卸载记录](logs/last-install.txt) · [微软引导程序校验](logs/final-webview2.txt)

## GitHub Windows 构建

远端 [上次 CI](https://github.com/shark2385/DiskShelf/actions/runs/50200463749) 的 Windows 步骤失败。当前凭据无法读取其详细作业日志或向仓库推送，不能断定该次失败的唯一原因。本次没有云端 Windows 构建成功记录。

[工作流](../.github/workflows/release.yml) 先调用 CI，随后在 windows-2022 上使用 Tauri 官方模板和 x86_64-pc-windows-msvc 构建两种格式。已设 embedBootstrapper，WiX 采用数字版本，应用保留预发布后缀。Windows 上分别静默安装，定位开始菜单目标，等待加载界面、访问设置、枚举卷及取回任务状态后的 ui_ready 回调，再卸载。仅显式 --smoke-test 参数会在回调时返回测试专用退出码 17。缺少运行时返回 2。工作流验证通过才上传安装包和 SHA-256。诊断文件独立上传。Runner 重新编译的哈希会变化。

[工作流静态检查](logs/check-workflows.txt) · [Dot 导入方法](DOT_HANDOFF.md) · [测试记录](TEST_REPORT.md)
