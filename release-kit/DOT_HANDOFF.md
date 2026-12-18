# Dot 同步说明 · v1.0.2

仓库 https://github.com/shark2385/DiskShelf

补丁基线 6a77008330e465d944ca1039b3edbe6035790994。建议从该提交建立分支，在干净工作区应用交付包根目录的 DiskShelf-v1.0.2.patch。补丁含二进制截图及已撤下的旧版本报告文件变动。完整源码压缩包与补丁是两种等价的导入方式，只用一种。

```sh
git switch -c diskshelf-1.0.2 6a77008330e465d944ca1039b3edbe6035790994
git apply --check ../DiskShelf-v1.0.2.patch
git apply --index ../DiskShelf-v1.0.2.patch
git diff --cached --check
git diff --cached --stat
node .github/scripts/check-docs.mjs
```

1. 复核改动，提交到分支。如果 main 已前进，先合并最新更改并解决冲突。源码 ZIP 使用 DiskShelf/ 作为单层项目根，请保留 .github 及根目录隐藏文件。安装包、测试机数据库、临时目录、node_modules 和 target 不放进仓库。
2. 在 GitHub 上创建 PR 触发 CI，确认 Linux 与三个 Windows 任务和依赖检查。GitHub Actions → Windows Release Artifacts → Run workflow，选择对应分支。未完成原生验收时必须保持 windows_safety_reviewed 未选。该输入不是测试结果。
3. 下载 windows-logs 和构建产物，按[清单](RELEASE_CHECKLIST.md)在隔离的 Windows 测试机验收。Windows runner 构建失败时查看日志，不得将本地交叉包冒充通过 CI 的安装包。
4. 发布时使用同一次构建的 Setup.exe、MSI 和 SHA256SUMS.txt。同步[发布说明](RELEASE_NOTES.md)，保留未签名、功能锁定及尚待验证说明。当前工作区未向 GitHub 推送、打标签或发布。
