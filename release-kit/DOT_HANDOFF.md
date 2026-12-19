# Dot 同步说明 · v1.0.3

基线为 [d487170](https://github.com/shark2385/DiskShelf/commit/d487170a70831fb18873a77294df2c3399434134)。保留原 v1.0.2 标签和发行资产。

1. 在这个基线新建分支，使用源码 ZIP 或补丁二选一。源码 ZIP 中包含 .github 和锁文件，解压后复制 DiskShelf 目录内的内容，包含隐藏文件。不要把安装器、完整交付 ZIP、临时数据库或 target 放入源码仓库。
2. 采用补丁时，在仓库根目录依次执行以下命令。

```sh
git switch -c release/1.0.3 d487170a70831fb18873a77294df2c3399434134
git apply --check ../DiskShelf-v1.0.3.patch
git apply --index ../DiskShelf-v1.0.3.patch
git diff --cached --check
```

3. 按 [CI](../.github/workflows/ci.yml) 运行回归，检查 [Windows 安全清单](RELEASE_CHECKLIST.md)，提交分支并通过 PR 同步。不要使用强制推送。
4. 在审核过的提交上运行 Windows Release Artifacts，默认保留全部高风险锁定。下载 windows-logs 与验证成功后的 release-files。检查两个安装器、各自安装日志及 SHA256SUMS.txt。
5. 只有实际原生验收后才发布对应稳定版本。发布时使用同一构建的 EXE、MSI 和校验值，附 [发布说明](RELEASE_NOTES.md)。本地交叉构建的哈希不适用于 MSVC 产物。
