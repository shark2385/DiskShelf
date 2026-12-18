# Dot 导入与 Windows 验收

基线为 shark2385/DiskShelf 的 main，提交 5afe2ff864a1f9ccf7c8fdcf58363495b2675a79。当前工作区没有推送凭据，未修改远端。请使用已有的仓库授权。

1. 用交付清单核对 DiskShelf-v0.1.0-preview-source.zip。解压后把 DiskShelf 目录**里面的内容**放到仓库根目录，保留隐藏文件 .github 与 .gitattributes。使用新分支，合并远端新增变更。完整替换时保留仓库自己的 .git。覆盖导入时移除已废弃的 src/demo.ts 与 scripts/showcase.mjs。不要提交安装包、构建目录或嵌套 ZIP。
2. 也可在相同基线上对随交付包提供的补丁执行 git apply --check，然后执行 git apply。源码覆盖和补丁二选一。提交应包含 .github/workflows、packaging 和三个锁文件。
3. 发起合并请求运行 CI。合并到默认分支后打开 [Windows Release Artifacts](https://github.com/shark2385/DiskShelf/actions/workflows/release.yml)，点 **Run workflow**，选择合并后的分支运行。也可推送与工程版本一致的 v0.1.0-preview 标签。不要给提交加跳过 CI 的标记。
4. Windows 任务会验证 Rust 三个 crate、创建未签名 MSVC 安装包，在临时 Runner 上依次安装、通过快捷方式定位程序、等待前端 IPC 回调并卸载。正常结束后，从 Artifacts 下载 DiskShelf-v0.1.0-preview-windows-x64 和 windows-logs。产物保留 14 天。工作流没有自动创建公开 Release。
5. 失败时先看失败步骤、checks-* 与 windows-logs。若构建尚未开始，可能只有作业日志。不要将失败或未运行的工作流标记通过。按 [验收清单](RELEASE_CHECKLIST.md) 完成实际 Windows 11 和 10 的验证，再决定是否发布预发布版。

变更说明见 [更新记录](../CHANGELOG.md)。本次交付的交叉构建适合独立试用，工作流会使用微软工具链重新编译。请保存对应的提交号、构建记录和同批次的校验值。
