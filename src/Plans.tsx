import { Rules } from './Rules'
import { review, RecoveryList, CleanupTargets } from './Actions'
import { useEffect, useId, useRef, useState, type ReactNode } from 'react'
import {
  ArrowRight,
  ArrowUpRight,
  Check,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  CircleAlert,
  CopyCheck,
  File,
  FileArchive,
  FileAudio,
  FileCheck2,
  FileClock,
  FileImage,
  FileText,
  FileVideo,
  Folder,
  FolderInput,
  FolderOpen,
  FolderSearch,
  HardDrive,
  History,
  Info,
  LockKeyhole,
  RefreshCw,
  ScanLine,
  ShieldCheck,
  ShieldPlus,
  X,
} from 'lucide-react'
import {
  api,
  type Duplicate,
  type DuplicatePage,
  type Plan,
  type PlanItem,
  type PlanRequest,
  type UI,
} from './model'
import { color } from './format'
import './plans.css'

type Props = { ui: UI }
type T = UI['t']
const pageSize = 50
const nameOf = (path: string) => path.split(/[\\/]/).pop() || path
const parentOf = (path: string) => path.slice(0, path.length - nameOf(path).length)
const count = (n: number) => n.toLocaleString()

// Extension icons are visual hints. Only the Rust plan determines the destination or risk.
function FileMark({ path, kind }: { path: string; kind?: string }) {
  const suffix = path.split('.').pop()?.toLowerCase()
  const type =
    kind ||
    (suffix === 'tmp'
      ? 'temp'
      : /\.(mov|mp4|mkv|avi|webm)$/i.test(path)
        ? 'video'
        : /\.(jpe?g|png|gif|svg|webp|heic)$/i.test(path)
          ? 'image'
          : /\.(mp3|flac|wav|m4a|aac)$/i.test(path)
            ? 'audio'
            : /\.(7z|zip|tar|gz|rar)$/i.test(path)
              ? 'archive'
              : /\.(txt|md|docx?|pdf|rtf)$/i.test(path)
                ? 'document'
                : 'other')
  const Icon =
    type === 'image'
      ? FileImage
      : type === 'audio'
        ? FileAudio
        : type === 'video'
          ? FileVideo
          : type === 'archive'
            ? FileArchive
            : type === 'temp'
              ? FileClock
              : type === 'document'
                ? FileText
                : File
  return <Icon size={18} style={{ color: type === 'temp' ? 'var(--accent)' : color(type) }} />
}

function reasonText(reason: string, t: T) {
  const labels: Record<string, string> = {
    system_temp: t('System temporary file', '系统临时文件'),
    temp_expired: t('Expired temporary or cache file', '过期临时文件或缓存'),
    not_eligible: t('Outside the cleanup rule', '未满足清理规则'),
    protected: t('Protected location', '受保护的位置'),
    outside_scope: t('Outside the approved folder', '超出授权目录'),
    link: t('Link or reparse point', '链接或重解析点'),
    unavailable: t('File unavailable', '文件不可用'),
    conflict: t('Name conflict · skip', '同名冲突 · 跳过'),
    invalid_target: t('Invalid destination', '目标位置无效'),
    organize: t('Group into a subfolder', '归入分类子目录'),
    migrate: t('Move to the selected folder', '迁移至目标目录'),
  }
  return labels[reason] || t('Could not verify', '无法核实')
}

async function act(ui: UI, operation: () => Promise<void>) {
  try {
    await operation()
  } catch (error) {
    ui.notify(
      ui.settings.privacy
        ? ui.t('Request unsuccessful. Check access and try again.', '操作失败。请检查访问权限后重试。')
        : String(error),
    )
  }
}

function Header({ title, text, children }: { title: string; text: ReactNode; children?: ReactNode }) {
  return (
    <div className="page-head dp-head">
      <div>
        <h1>{title}</h1>
        <p>{text}</p>
      </div>
      {children}
    </div>
  )
}

function Notice({ children, icon }: { children: ReactNode; icon?: ReactNode }) {
  return (
    <div className="dp-notice" role="status">
      {icon || <Info size={21} />}
      <div>{children}</div>
    </div>
  )
}

function Pager({
  offset,
  limit,
  total,
  set,
  t,
}: {
  offset: number
  limit: number
  total: number
  set: (offset: number) => void
  t: T
}) {
  if (limit >= total && offset === 0) return null
  return (
    <div className="dp-pages">
      <span>
        {count(Math.min(offset + 1, total))}–{count(Math.min(offset + limit, total))} / {count(total)}
      </span>
      <button
        className="btn icon"
        disabled={offset === 0}
        onClick={() => set(Math.max(0, offset - limit))}
        aria-label={t('Previous page', '上一页')}
      >
        <ChevronLeft size={15} />
      </button>
      <button
        className="btn icon"
        disabled={offset + limit >= total}
        onClick={() => set(offset + limit)}
        aria-label={t('Next page', '下一页')}
      >
        <ChevronRight size={15} />
      </button>
    </div>
  )
}

function PreviewNote({ ui }: Props) {
  return (
    <div className="dp-note">
      <LockKeyhole size={13} />
      {ui.t(
        'Review before applying. DiskShelf skips conflicts and never overwrites files.',
        '执行前需核对并确认。有同名文件时跳过，绝不覆盖。',
      )}
    </div>
  )
}

function Reveal({ ui, path }: Props & { path: string }) {
  if (ui.settings.privacy) return null
  const text = ui.t('Show in File Explorer', '在资源管理器中显示')
  return (
    <button
      className="btn icon"
      aria-label={text}
      title={text}
      onClick={() => act(ui, () => api.reveal(ui.root, path))}
    >
      <FolderOpen size={15} />
    </button>
  )
}

function Preview({ ui, group, target, mode }: Props & Pick<PlanRequest, 'group' | 'target' | 'mode'>) {
  const { t, mask, format, root, selection, settings } = ui
  const [offset, setOffset] = useState(0)
  const [revision, refresh] = useState(0)
  const [choices, choose] = useState<Map<string, PlanItem>>()
  const [excluded, exclude] = useState(new Set<string>())
  const [expanded, expand] = useState<string>()
  const header = useRef<HTMLDivElement>(null)
  const [page, setPage] = useState<Plan>()
  const [error, setError] = useState(false)
  const cleanup = mode === 'cleanup'
  const protection = JSON.stringify([settings.protected, settings.excluded])
  useEffect(() => {
    let active = true
    setPage(undefined)
    setError(false)
    api
      .plan({ root, group, target, mode, paths: selection, offset, limit: pageSize })
      .then((result) => {
        if (active) setPage(result)
      })
      .catch(() => {
        if (active) setError(true)
      })
    return () => {
      active = false
    }
  }, [root, group, target, mode, selection, offset, revision, protection])

  const excludedByFolder = (path: string) => [...excluded].some((prefix) => path.startsWith(prefix))
  const [keepBoth, setBoth] = useState(false)
  const canCheck = (item: PlanItem) =>
    ((!item.conflict && item.risk !== 'blocked') || (item.conflict && keepBoth && !cleanup)) &&
    (!cleanup || item.risk === 'low' || item.risk === 'medium') &&
    (item.reason !== 'system_temp' || settings._caps?.system === true) &&
    !excludedByFolder(item.path)
  const rows = page?.items || []
  const available = rows.filter(canCheck)
  // Only the initial page has defaults. Paging cannot silently opt in more paths.
  const selected = choices
    ? [...choices.values()].filter(canCheck)
    : available.filter((row) => !cleanup || row.risk === 'low')
  const checkedPaths = new Set(selected.map((row) => row.path))
  const checkedHere = available.filter((row) => checkedPaths.has(row.path)).length
  const selectedBytes = selected.reduce((n, row) => n + row.bytes, 0)
  const destination =
    target && ui.volumes.find((v) => target.toLowerCase().startsWith(v.root.toLowerCase()))
  const toggle = (items: PlanItem[], include: boolean) => {
    const next = new Map(selected.map((row) => [row.path, row]))
    for (const item of items) {
      if (include) next.set(item.path, item)
      else next.delete(item.path)
    }
    if (next.size > 2000) {
      ui.notify(t('Review up to 2,000 files at a time.', '每批最多可核对 2,000 个文件。'))
      return
    }
    choose(next)
  }
  const protect = (path: string) =>
    act(ui, async () => {
      await ui.save({ protected: [...new Set([...settings.protected, path])] })
    })
  return (
    <section className="dp-preview">
      <div className="dp-section-head" ref={header}>
        <h2>
          {cleanup ? t('Cleanup preview', '清理预览') : t('Proposed changes', '变更预览')}
          {page && (
            <span>
              {count(page.total)}
              {cleanup && page.total > pageSize && 'bytes' in page && typeof page.bytes === 'number' && (
                <>
                  {' '}
                  · {format(page.bytes)} {t('total candidates', '全部候选项估算')}
                </>
              )}
            </span>
          )}
        </h2>
        <div className="dp-tools">
          {!cleanup && (
            <label className="dp-link">
              <input
                type="checkbox"
                checked={keepBoth}
                onChange={(e) => {
                  setBoth(e.target.checked)
                  choose(new Map())
                }}
              />
              {t('Keep both on conflict', '同名保留两份')}
            </label>
          )}
          {(selected.length > 0 || excluded.size > 0) && (
            <button
              className="dp-link"
              onClick={() => {
                choose(new Map())
                exclude(new Set())
              }}
            >
              {t('Clear checks', '清空勾选')}
            </button>
          )}
          <button
            className="btn icon"
            onClick={() => {
              choose(new Map())
              refresh(revision + 1)
            }}
            aria-label={t('Refresh preview', '刷新预览')}
            title={t('Refresh preview', '刷新预览')}
          >
            <RefreshCw size={14} />
          </button>
        </div>
      </div>
      {error ? (
        <Notice icon={<CircleAlert size={21} />}>
          {t(
            'Preview unavailable. Check folder access and refresh the preview.',
            '无法生成预览，请检查目录权限后刷新。',
          )}
        </Notice>
      ) : !page ? (
        <Notice>
          {t('Checking the latest scan against safety rules…', '正在对最近一次扫描应用安全规则…')}
        </Notice>
      ) : !rows.length ? (
        <Notice icon={<ShieldCheck size={23} />}>
          <b>
            {cleanup
              ? t('No eligible temporary files', '没有符合规则的临时文件')
              : t('No files to preview', '没有可预览的文件')}
          </b>
          <p>
            {cleanup
              ? t(
                  'Scan the temporary folder to check for eligible files. Other folders are protected from automatic cleanup.',
                  '可扫描临时目录以检查符合条件的文件。其他目录不参与自动清理。',
                )
              : t(
                  'Choose a folder with personal files and scan it again.',
                  '请选择包含个人文件的目录并重新扫描。',
                )}
          </p>
        </Notice>
      ) : (
        <>
          <div className="dp-summary" aria-live="polite">
            <span>
              {page.total > pageSize && t('All pages · ', '跨页合计 · ')}
              {count(selected.length)} {t('selected', '项已选')}
            </span>
            <strong>{format(selectedBytes)}</strong>
            <span>{cleanup ? t('estimated file size', '预计文件大小') : t('planned', '预计移动')}</span>
            <span className="dp-push">
              {!cleanup && (
                <>
                  {count(rows.filter((r) => r.conflict).length)} {t('conflicts', '项冲突')} ·{' '}
                </>
              )}
              {count(rows.length - available.length)} {t('skipped', '项跳过')}
            </span>
            {mode === 'migrate' && (
              <button
                className="btn primary"
                disabled={
                  !selected.length || ui.busy || !!(destination && selectedBytes > destination.free)
                }
                onClick={() =>
                  review({
                    mode: 'copy',
                    paths: selected.map((x) => x.path),
                    target,
                    group,
                    keep_both: keepBoth,
                  })
                }
              >
                {t('Review verified copy', '预览校验复制')}
              </button>
            )}
            {(mode !== 'migrate' || settings._caps?.migration) && (
              <button
                className="btn primary"
                disabled={
                  !selected.length ||
                  ui.busy ||
                  (mode === 'migrate' && !settings._caps?.migration) ||
                  (!!destination && selectedBytes > destination.free)
                }
                onClick={() =>
                  review({
                    mode,
                    paths: selected.map((x) => x.path),
                    target,
                    group,
                    keep_both: keepBoth,
                  })
                }
              >
                {mode === 'migrate'
                  ? t('Review migration', '预览迁移')
                  : t('Review changes', '预览变更')}
              </button>
            )}
          </div>
          {!cleanup && !selection.length && page.total > pageSize && (
            <p className="dp-caveat">
              {t(
                'Conflict checks cover this page and existing destination files only.',
                '仅检查本页内及目标位置已有文件的同名冲突。',
              )}
            </p>
          )}
          {destination && selectedBytes > destination.free && (
            <div className="dp-warning">
              <CircleAlert size={15} />
              {t(
                'The selected files exceed the available destination space.',
                '所选文件总大小超过目标磁盘可用空间。',
              )}
            </div>
          )}
          <div className="panel dp-panel">
            <div className="dp-grid dp-table-head">
              <input
                type="checkbox"
                aria-label={t('Select all eligible files on this page', '全选本页可选文件')}
                checked={!!available.length && available.length === checkedHere}
                disabled={!available.length}
                ref={(el) => {
                  if (el) el.indeterminate = checkedHere > 0 && checkedHere < available.length
                }}
                onChange={(e) => toggle(available, e.target.checked)}
              />
              <span>{t('Source file', '源文件')}</span>
              <span>{cleanup ? t('Rule', '清理依据') : t('Destination', '目标位置')}</span>
              <span>{t('Size', '大小')}</span>
              <span>{t('Risk', '风险')}</span>
            </div>
            {rows.map((item, i) => {
              const { path, risk, reason, conflict } = item
              const open = expanded === path
              const checked = canCheck(item) && checkedPaths.has(path)
              const locked = reason === 'system_temp' && !settings._caps?.system
              const why = locked
                ? t('System Temp locked', '系统临时目录已锁定')
                : conflict && keepBoth
                  ? t('Numbered copy', '按序号保留')
                  : reasonText(conflict ? 'conflict' : reason, t)
              const filename = settings.privacy
                ? t('File ', '文件 ') + count(offset + i + 1)
                : nameOf(path)
              const folder = parentOf(path)
              return (
                <div key={path} className="dp-row">
                  <div className={'dp-grid' + (open ? ' dp-active' : '')}>
                    <input
                      type="checkbox"
                      checked={checked}
                      disabled={!canCheck(item)}
                      aria-label={filename}
                      onChange={(e) => toggle([item], e.target.checked)}
                    />
                    <button
                      className="dp-detail-trigger"
                      aria-expanded={open}
                      onClick={() => expand(open ? undefined : path)}
                    >
                      <span className="dp-from">
                        <FileMark path={settings.privacy ? '' : path} />
                        <span className="dp-stack">
                          <strong>{filename}</strong>
                          <small title={mask(path)}>{mask(folder)}</small>
                        </span>
                      </span>
                      <span className="dp-dest" title={item.target ? mask(item.target) : why}>
                        {item.target && !conflict && risk !== 'blocked' ? (
                          <>
                            <ArrowRight size={13} />
                            <span>{mask(item.target)}</span>
                          </>
                        ) : (
                          why
                        )}
                      </span>
                      <span className="dp-size">{format(item.bytes)}</span>
                      <span
                        className={
                          'dp-risk dp-' + (locked ? 'blocked' : risk === 'medium' ? 'review' : risk)
                        }
                      >
                        {locked
                          ? t('Locked', '已锁定')
                          : risk === 'medium'
                            ? t('Medium', '中风险')
                            : risk === 'low'
                              ? t('Low', '低风险')
                              : risk === 'blocked'
                                ? t('Blocked', '禁止')
                                : t('Review', '需确认')}
                      </span>
                      <ChevronDown size={14} className="dp-chevron" />
                    </button>
                  </div>
                  {open && (
                    <div className="dp-detail">
                      <div>
                        <b>{t('Source', '原位置')}</b> <bdi>{mask(path)}</bdi>
                      </div>
                      {item.target && (
                        <div>
                          <b>{t('Destination', '目标位置')}</b> <bdi>{mask(item.target)}</bdi>
                        </div>
                      )}
                      <div>
                        <b>{t('Reason', '原因')}</b> {why}
                      </div>
                      <div>
                        <b>{t('Recovery', '恢复')}</b>{' '}
                        {item.recoverable
                          ? t(
                              'Requires an unchanged file and a free original path',
                              '文件未变且原路径空闲时可恢复',
                            )
                          : t('Not guaranteed', '无法保证恢复')}
                      </div>
                      <div className="dp-tools">
                        <Reveal ui={ui} path={path} />
                        {reason !== 'protected' && !settings.protected.includes(path) && (
                          <button className="btn" onClick={() => protect(path)}>
                            <ShieldPlus size={14} />
                            {t('Protect file', '保护此文件')}
                          </button>
                        )}
                        {folder && (
                          <button
                            className="btn"
                            onClick={() => {
                              const next = new Set(excluded)
                              if (excluded.has(folder)) next.delete(folder)
                              else next.add(folder)
                              exclude(next)
                            }}
                          >
                            {excluded.has(folder)
                              ? t('Include folder', '纳入目录')
                              : t('Exclude folder', '排除此目录')}
                          </button>
                        )}
                      </div>
                    </div>
                  )}
                </div>
              )
            })}
          </div>
        </>
      )}
      {page && (
        <Pager
          offset={offset}
          limit={pageSize}
          total={page.total}
          set={(n) => {
            choose(new Map(selected.map((row) => [row.path, row])))
            setOffset(n)
            expand(undefined)
            header.current?.scrollIntoView({ block: 'start' })
          }}
          t={t}
        />
      )}
    </section>
  )
}

function Planner({ ui }: Props) {
  const { t, mask, format, root, snapshot, selection, busy } = ui
  const cleanup = ui.view === 'cleanup'
  const migration = ui.view === 'migration'
  const mode = cleanup ? 'cleanup' : migration ? 'migrate' : 'organize'
  const [group, setGroup] = useState<PlanRequest['group']>('type')
  const [target, setTarget] = useState<string | null>(null)
  const volume = target && ui.volumes.find((v) => target.toLowerCase().startsWith(v.root.toLowerCase()))
  const scanning = busy && ui.status.task === 'scan'
  const scan = () =>
    act(ui, async () => {
      const folder = cleanup ? await api.temp_folder() : await api.choose_folder()
      if (!folder) return
      ui.select([])
      await ui.start('scan', folder)
    })
  const chooseTarget = () =>
    act(ui, async () => {
      const folder = await api.choose_folder()
      if (folder) setTarget(folder)
    })
  return (
    <>
      <Header
        title={
          cleanup
            ? t('Safe cleanup', '安全清理')
            : migration
              ? t('File migration', '文件迁移')
              : t('Smart organizer', '智能整理')
        }
        text={
          cleanup
            ? t('Check which temporary files meet the cleanup rule.', '检查哪些临时文件符合清理规则。')
            : migration
              ? t(
                  'Check names and available space before moving personal files.',
                  '迁移个人文件前，检查同名冲突和目标空间。',
                )
              : t('Preview a new folder structure for your files.', '按规则分类，预览整理后的目录结构。')
        }
      >
        <button
          className="btn primary"
          disabled={busy}
          onClick={migration && snapshot ? chooseTarget : scan}
        >
          {migration && snapshot ? <FolderInput size={16} /> : <ScanLine size={16} />}
          {cleanup
            ? t('Scan temporary files', '扫描临时目录')
            : migration && snapshot
              ? t('Choose destination', '选择目标目录')
              : t('Scan a folder', '扫描文件夹')}
        </button>
      </Header>
      <div className="panel dp-panel">
        <div className="dp-config">
          <div className="dp-from">
            <Folder size={20} />
            <span className="dp-stack">
              <small>
                {t('Source', '来源')}
                {selection.length > 0 && ' · ' + count(selection.length) + t(' files', ' 个文件')}
              </small>
              <strong title={mask(root)}>
                {root ? mask(root) : t('No folder selected', '未选择目录')}
              </strong>
            </span>
            {selection.length > 0 && (
              <button
                className="btn icon"
                title={t('Clear file selection', '清除文件选择')}
                aria-label={t('Clear file selection', '清除文件选择')}
                onClick={() => ui.select([])}
              >
                <X size={13} />
              </button>
            )}
          </div>
          {cleanup ? (
            <div className="dp-rule">
              <ShieldCheck size={19} />
              <span>
                {t('Temp and app caches', '临时文件与应用缓存')}
                <small>{t('7 / 30 days', '7 / 30 天')}</small>
              </span>
            </div>
          ) : migration ? (
            <>
              <ArrowRight size={16} />
              <button className="dp-from dp-target" onClick={chooseTarget} disabled={busy}>
                <HardDrive size={19} />
                <span className="dp-stack">
                  <small>
                    {volume
                      ? format(volume.free) + t(' available', ' 可用')
                      : t('Destination', '目标位置')}
                  </small>
                  <strong title={target ? mask(target) : undefined}>
                    {target ? mask(target) : t('Select a folder', '选择目录')}
                  </strong>
                </span>
              </button>
            </>
          ) : (
            <label className="dp-group">
              {t('Group by', '分类方式')}
              <select value={group} onChange={(e) => setGroup(e.target.value as PlanRequest['group'])}>
                <option value="type">{t('File type', '文件类型')}</option>
                <option value="year">{t('Year', '年份')}</option>
                <option value="month">{t('Year and month', '年份和月份')}</option>
                <option value="extension">{t('Extension', '扩展名')}</option>
                <option value="size">{t('Size range', '大小区间')}</option>
              </select>
            </label>
          )}
        </div>
        {cleanup ? (
          <details className="dp-policy">
            <summary>{t('How the rule works', '查看规则详情')}</summary>
            <p>
              <code>temp_expired</code> ·{' '}
              {t(
                'Temp files need to be at least 7 days old. DirectX, AMD, NVIDIA, Chrome and Edge cache entries require 30 days. Medium-risk items require manual selection. Links and protected files are skipped.',
                '临时文件至少保留 7 天。DirectX、AMD、NVIDIA、Chrome 和 Edge 指定缓存至少保留 30 天。中风险项需手动勾选，跳过链接与受保护文件。',
              )}
            </p>
          </details>
        ) : (
          <div className="dp-route">
            {migration ? (
              <button className="dp-link" disabled={busy} onClick={scan}>
                {t('Change source', '更改来源')}
              </button>
            ) : (
              <button className="dp-link" disabled={busy} onClick={chooseTarget}>
                <FolderInput size={14} />
                {t('Destination', '目标目录')} ·{' '}
                <span title={mask(target || root)}>
                  {target ? mask(target) : t('Source folder', '源目录')}
                </span>
              </button>
            )}
            {target && !migration && (
              <button className="dp-link" onClick={() => setTarget(null)}>
                {t('Reset', '重置')}
              </button>
            )}
            <span>
              {migration
                ? t('Write access is not tested in preview.', '预览不会验证写入权限。')
                : t('Files with name conflicts are skipped.', '同名冲突的文件将跳过。')}
            </span>
          </div>
        )}
      </div>
      {cleanup && <CleanupTargets ui={ui} />}
      {mode === 'organize' && <Rules ui={ui} />}
      <PreviewNote ui={ui} />
      {((migration && !ui.settings._caps?.migration) || (cleanup && !ui.settings._caps?.system)) && (
        <p className="muted">
          {migration
            ? t(
                'Verified copy keeps the original and checks SHA-256. Removing the source after migration is locked pending Windows checks.',
                '可跨盘复制并校验 SHA-256。当前保留原文件，迁移后移除源文件仍待 Windows 安全验证。',
              )
            : t(
                'System Temp changes are locked pending Windows verification. User Temp and app caches can be reviewed independently. Same-drive quarantine does not release space.',
                '系统 Temp 变更等待 Windows 验证，已锁定。可单独核对用户临时目录及应用缓存。同盘隔离不释放空间。',
              )}
        </p>
      )}
      {scanning ? (
        <Notice icon={<ScanLine size={22} />}>
          {t('Scanning files…', '正在扫描文件…')} {count(ui.status.progress.files)}
        </Notice>
      ) : !snapshot ? (
        <Notice icon={<FolderSearch size={24} />}>
          {t('Scan a folder to create a preview.', '扫描目录后可生成预览。')}
        </Notice>
      ) : migration && !target ? (
        <Notice icon={<FolderInput size={24} />}>
          {t(
            'Choose a destination to check individual file paths and conflicts.',
            '选择目标目录后，可逐项检查路径与冲突。',
          )}
        </Notice>
      ) : selection.length > 2000 ? (
        <Notice>
          {t(
            'Choose up to 2,000 files or clear your selection to preview the full scan.',
            '最多可选择 2,000 个文件，或清除选择后预览整个扫描结果。',
          )}
        </Notice>
      ) : (
        <Preview
          key={JSON.stringify([
            root,
            mode,
            target,
            group,
            selection,
            snapshot.at,
            ui.settings.protected,
            ui.settings.excluded,
          ])}
          ui={ui}
          group={group}
          target={target}
          mode={mode}
        />
      )}
    </>
  )
}

function MatchGroup({
  ui,
  data: initial,
  index,
  keep,
  onKeep,
}: Props & {
  data: Duplicate
  index: number
  keep: string
  onKeep: (path: string) => void
}) {
  const { t, settings, format, date, mask } = ui
  const [offset, setOffset] = useState(0)
  const [data, setData] = useState(initial)
  const [pending, setPending] = useState(false)
  const paged = initial.count > 11
  const fetchPage = async (next: number) => {
    if (pending) return
    setPending(true)
    try {
      const page = await api.duplicates(ui.root, next, 'savings', initial.hash)
      const group = page.items[0]
      if (!group || group.hash !== initial.hash) throw Error()
      setData(group)
      setOffset(next)
    } catch {
      ui.notify(
        t('Cannot read this page. Check duplicates again.', '无法读取该页，请重新检测重复文件。'),
      )
    } finally {
      setPending(false)
    }
  }
  const id = useId()
  const limit = 10
  const hidden = settings.privacy
  return (
    <section className="panel dp-panel dp-match">
      <div className="dp-match-head">
        <FileCheck2 size={17} />
        <h3>
          {t('Group ', '重复组 ')}
          {count(index)}
        </h3>
        <span>
          {count(data.count)} {t('files', '个文件')} · {format(data.items[0].bytes)} {t('each', '/ 个')}
        </span>
        <strong className="dp-push">
          {format(initial.savings)} {t('potential', '预计可节省')}
        </strong>
        <button
          className="btn"
          disabled={ui.busy || pending || !keep}
          onClick={() =>
            review({
              mode: 'duplicate',
              paths: data.items
                .filter((x) => x.path !== keep)
                .map((x) => x.path)
                .slice(0, 2000),
              keep,
            })
          }
        >
          {paged
            ? t('Isolate shown extras', '隔离本页多余副本')
            : t('Isolate extra copies', '隔离重复副本')}
        </button>
      </div>
      {paged && (
        <p className="dp-note">
          {t(
            'This group spans several pages. The first copy stays pinned and protected. Actions only affect the displayed extras.',
            '此组分多页显示。首份文件始终置顶保留，仅隔离当前页的其他副本。',
          )}
        </p>
      )}
      <div role="radiogroup" aria-label={t('Choose a copy to keep', '选择要保留的副本')}>
        {data.items.map((entry, i) => {
          const retained = keep === entry.path
          return (
            <div className="dp-copy-row" key={entry.path}>
              <label>
                <input
                  type="radio"
                  name={id}
                  disabled={paged}
                  checked={retained}
                  onChange={() => onKeep(entry.path)}
                />
                <FileMark path="" kind={hidden ? 'other' : entry.kind} />
                <span className="dp-stack">
                  <strong>
                    {hidden ? t('Copy ', '副本 ') + count(i === 0 ? 1 : offset + i + 1) : entry.name}
                  </strong>
                  <small title={mask(entry.path)}>{mask(entry.path)}</small>
                </span>
                {retained && (
                  <span className="dp-kept">
                    <Check size={13} />
                    {t('Keep', '保留')}
                  </span>
                )}
                <span className="dp-date">{entry.modified ? date(entry.modified) : '—'}</span>
              </label>
              <Reveal ui={ui} path={entry.path} />
            </div>
          )
        })}
      </div>
      <Pager offset={offset} total={data.count - 1} limit={limit} set={(n) => void fetchPage(n)} t={t} />
      {!hidden && (
        <details className="dp-policy">
          <summary>SHA-256 · {data.hash.slice(0, 12)}…</summary>
          <p>
            <code>{data.hash}</code>
          </p>
        </details>
      )}
    </section>
  )
}

function Duplicates({ ui }: Props) {
  const { root, snapshot, status, busy, t, format, mask } = ui
  const [page, setPage] = useState<DuplicatePage>()
  const [error, setError] = useState(false)
  const [retained, setRetained] = useState<Record<string, { path: string; delta: number }>>({})
  const [offset, setOffset] = useState(0)
  const [sort, setSort] = useState('savings')
  const header = useRef<HTMLDivElement>(null)
  const here = status.root === root && status.task === 'duplicates'
  const running = here && busy
  const revision = here ? status.state : 'idle'
  const limit = 6
  useEffect(() => {
    setOffset(0)
    setRetained({})
  }, [root, snapshot?.at, running])
  useEffect(() => {
    let active = true
    setPage(undefined)
    setError(false)
    if (snapshot && !running) {
      api
        .duplicates(root, offset, sort)
        .then((result) => {
          if (!active) return
          if (offset > 0 && result.items.length === 0) setOffset(0)
          else setPage(result)
        })
        .catch(() => {
          if (active) setError(true)
        })
    }
    return () => {
      active = false
    }
  }, [root, snapshot?.at, running, revision, offset, sort])
  const groups = page?.items
  const copies = page?.copies ?? 0
  const savings = (page?.savings ?? 0) + Object.values(retained).reduce((n, v) => n + v.delta, 0)
  const start = async () => {
    if (snapshot) await ui.start('duplicates')
    else {
      const dir = await api.choose_folder()
      if (dir) await ui.start('scan', dir)
    }
  }
  return (
    <>
      <Header
        title={t('Duplicate finder', '重复文件检测')}
        text={t(
          'Exact matches only, checked by SHA-256 and file content.',
          '通过 SHA-256 和文件内容比对，仅显示完全相同的文件。',
        )}
      >
        <button className="btn primary" disabled={busy} onClick={() => act(ui, start)}>
          <ScanLine size={16} />
          {!snapshot
            ? t('Scan a folder', '扫描文件夹')
            : running
              ? t('Checking…', '检测中…')
              : t('Find duplicates', '查找重复文件')}
        </button>
      </Header>
      {root && (
        <div className="dp-root">
          <Folder size={15} />
          <span title={mask(root)}>{mask(root)}</span>
        </div>
      )}
      {running ? (
        <Notice icon={<CopyCheck size={23} />}>
          <b>
            {status.state === 'paused'
              ? t('Comparison paused', '比对已暂停')
              : t('Checking file contents…', '正在比对文件内容…')}
          </b>
          <p>
            {count(status.progress.files)} {t('files processed', '个文件已处理')}
          </p>
          <button className="dp-link" onClick={() => ui.go('tasks')}>
            {t('View task', '查看任务')}
            <ArrowUpRight size={13} />
          </button>
        </Notice>
      ) : !snapshot ? (
        <Notice icon={<FolderSearch size={24} />}>
          {t('Scan a folder first, then run the content comparison.', '请先扫描目录，再进行内容比对。')}
        </Notice>
      ) : error ? (
        <Notice>
          {t('Could not load matches. Run the comparison again.', '无法载入结果，请重新执行比对。')}
        </Notice>
      ) : !groups ? (
        <Notice>{t('Loading matches…', '正在载入结果…')}</Notice>
      ) : (
        <>
          {(revision === 'failed' || revision === 'cancelled') && (
            <div className="dp-warning">
              <CircleAlert size={15} />
              {t(
                'Comparison interrupted. Any results below are from an earlier run.',
                '检测中断。下方若有结果，则来自此前已完成的检测。',
              )}
            </div>
          )}
          {revision === 'done' && status.progress.skipped > 0 && (
            <div className="dp-warning">
              <Info size={15} />
              {count(status.progress.skipped)}{' '}
              {t('items skipped during comparison', '项在比对期间被跳过')}
            </div>
          )}
          {!groups.length ? (
            <Notice icon={<CopyCheck size={24} />}>
              <b>
                {revision === 'done'
                  ? t('No exact matches found', '未发现完全相同的文件')
                  : t('Ready to compare', '可以开始比对')}
              </b>
              <p>
                {revision === 'done'
                  ? t('Checked files have no verified duplicates.', '已比对的文件中没有确认重复的内容。')
                  : t(
                      'Matching names and sizes alone do not count as duplicates. Hard links are excluded.',
                      '仅同名或大小相同不会判定为重复。硬链接不计入。',
                    )}
              </p>
            </Notice>
          ) : (
            <>
              <div className="panel dp-stats">
                <div>
                  <span>{t('Potential savings', '预计可节省')}</span>
                  <strong>{format(savings)}</strong>
                </div>
                <div>
                  <span>{t('Extra copies', '多余副本')}</span>
                  <strong>{count(copies)}</strong>
                </div>
                <div>
                  <span>{t('Exact groups', '完全重复组')}</span>
                  <strong>{count(page?.total ?? 0)}</strong>
                </div>
              </div>
              <div className="dp-section-head" ref={header}>
                <p>
                  {t(
                    'Mark one copy to keep per group. Verify copies before quarantine.',
                    '每组选定一个保留副本。隔离其他副本前会再次校验。',
                  )}
                </p>
                <select
                  aria-label={t('Sort groups', '组排序')}
                  value={sort}
                  onChange={(e) => {
                    setSort(e.target.value)
                    setOffset(0)
                  }}
                >
                  <option value="savings">{t('Largest savings', '预计节省最多')}</option>
                  <option value="copies">{t('Most copies', '副本最多')}</option>
                </select>
              </div>
              {groups.map((group, i) => (
                <MatchGroup
                  key={group.hash}
                  ui={ui}
                  index={offset + i + 1}
                  data={{ ...group, savings: group.savings + (retained[group.hash]?.delta ?? 0) }}
                  keep={
                    group.items.find((item) => item.path === retained[group.hash]?.path)?.path ||
                    group.items[0].path
                  }
                  onKeep={(path) => {
                    const chosen = group.items.find((e) => e.path === path)
                    const delta = (group.items[0].allocated ?? 0) - (chosen?.allocated ?? 0)
                    setRetained({ ...retained, [group.hash]: { path, delta } })
                  }}
                />
              ))}
              <Pager
                offset={offset}
                limit={limit}
                total={page?.total ?? 0}
                set={(n) => {
                  setOffset(n)
                  header.current?.scrollIntoView({ block: 'start' })
                }}
                t={t}
              />
            </>
          )}
        </>
      )}
    </>
  )
}

function Recovery({ ui }: Props) {
  const { t } = ui
  return (
    <>
      <Header
        title={t('Recovery center', '恢复中心')}
        text={t('File changes recorded by DiskShelf.', '查看 DiskShelf 记录的文件变更。')}
      >
        <button className="btn" onClick={() => ui.go('tasks')}>
          <History size={15} />
          {t('Activity log', '操作日志')}
        </button>
      </Header>
      <RecoveryList ui={ui} />
      <div className="dp-section-head">
        <h2>{t('File protection', '文件保护')}</h2>
        <button className="dp-link" onClick={() => ui.go('settings')}>
          {t('Manage in settings', '前往设置管理')}
          <ArrowUpRight size={13} />
        </button>
      </div>
      <div className="panel dp-panel">
        <div className="dp-protected">
          <ShieldCheck size={17} />
          <strong>{t('Protected files and folders', '受保护的文件和目录')}</strong>
          <span className="dp-push">{count(ui.settings.protected.length)}</span>
        </div>
        {ui.settings.protected.slice(0, 5).map((path, index) => (
          <div className="dp-protected" key={index}>
            <LockKeyhole size={14} />
            <span title={ui.mask(path)}>{ui.mask(path)}</span>
          </div>
        ))}
        <div className="dp-protected">
          <Info size={15} />
          <p>
            {t(
              'Protected items are excluded from plans. To look for a file deleted outside DiskShelf, check the Windows Recycle Bin or your backups.',
              '受保护的项目会从方案中排除。在 DiskShelf 之外删除的文件，请查找 Windows 回收站或备份。',
            )}
          </p>
        </div>
      </div>
    </>
  )
}

export function Plans({ ui }: Props) {
  return (
    <div className="dp-plans">
      {ui.view === 'duplicates' ? (
        <Duplicates key={ui.root} ui={ui} />
      ) : ui.view === 'recovery' ? (
        <Recovery ui={ui} />
      ) : (
        <Planner key={ui.view + ui.root} ui={ui} />
      )}
    </div>
  )
}
