# 清理范围与恢复 · Cleanup policy

| Windows 位置 | 直接子文件 | 最短时间 | 交付版 |
| --- | --- | --- | --- |
| LocalAppData / Temp | .tmp | 7 天 | 手动隔离 |
| LocalAppData / D3DSCache | .cache, .bin, .idx | 30 天 | 手动隔离 |
| AMD / DxCache、DxcCache | .bin | 30 天 | 单独勾选 |
| NVIDIA / DXCache | .nvph | 30 天 | 单独勾选 |
| Chrome、Edge 默认配置的 Cache / Cache_Data | 特定名称和文件头的缓存条目 | 30 天 | 单独勾选 |
| Windows / Temp | .tmp | 7 天 | 禁用写入 |
| 定时清理用户 Temp | .tmp | 30 天 | 禁用自动变更 |

仅使用系统已知目录，检查父目录、文件身份、所有权、权限、内容类型和链接状态。跳过浏览器凭据、历史、书签、配置和其他目录。请先关闭占用缓存的程序。自动操作每次最多 50 项、256 MiB，绝不自动永久删除。

Maintenance quarantine uses LocalAppData/DiskShelf/.DiskShelf-Vault outside the cache. Manual quarantine of ordinary files uses a reserved .DiskShelf-Vault in the original parent. Keep these folders and the application's local database for recovery. A same-volume move does not reclaim file contents. Reported free-space changes come from OS readings and may include other processes.
