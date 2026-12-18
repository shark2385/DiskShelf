# Cleanup rules · 安全清理

| Scope | Direct child | Minimum age | Supplied package |
| --- | --- | --- | --- |
| Current user's LocalAppData / Temp | .tmp | 7 days | Manual quarantine |
| Current user's LocalAppData / D3DSCache | .cache, .bin, .idx | 30 days | Manual quarantine |
| Windows directory / Temp | .tmp | 7 days | Preview, execution locked |
| Scheduled user Temp | .tmp | 30 days | Locked pending native review |

The user Temp folder comes from the Windows Known Folder API. Arbitrary TEMP environment assignments cannot authorize cleanup. Only ordinary files whose inspected type remains Other are eligible. Recognized documents, protected or excluded paths, linked or redirected items, other owners and unavailable files are refused. Access checks run again before a change. No recursive cache purge, browser data removal, Windows Update cleanup, registry edits or elevation.

In a reviewed native build an authorized interval job can quarantine at most 50 files totaling at most 256 MiB per run. It considers at most 500 indexed candidates. The schedule runs while the app is open. Automatic permanent deletion is never allowed.

隔离在文件原父目录的 .DiskShelf-Vault 中保留实体，名称由卷和文件标识组成。目录属于普通文件夹，系统临时文件清理工具可能移除其中内容。请尽快确认或恢复。隔离不会释放文件占用。实际可用空间变化由系统前后读数得出，可能包含其他进程的活动。恢复要求原位置存在、无冲突，且身份和内容仍一致。
