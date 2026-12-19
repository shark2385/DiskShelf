import { ExportButton } from './ExportButton'
import { Timer } from './Actions'
import { useEffect, useId, useMemo, useState, type ReactNode } from 'react'
import {
  Activity,
  ArrowDown,
  ArrowUp,
  CalendarDays,
  Check,
  ChevronLeft,
  ChevronRight,
  CircleCheck,
  CircleX,
  ExternalLink,
  Folder,
  FolderPlus,
  HardDrive,
  History,
  Monitor,
  Moon,
  Pause,
  Play,
  RefreshCw,
  ScanLine,
  Search,
  ShieldCheck,
  Square,
  Sun,
  X,
} from 'lucide-react'
import { color, kindName } from './format'
import { api, type UI, type Snapshot, type AppInfo } from './model'
import './utilities.css'

type Translate = UI['t']
const dateFor = (at: number, t: Translate, short = false) =>
  new Date(at * 1000).toLocaleString(
    t('en-US', 'zh-CN'),
    short
      ? { month: 'short', day: 'numeric' }
      : { year: 'numeric', month: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit' },
  )
const dateInput = (date: Date) =>
  [
    String(date.getFullYear()),
    String(date.getMonth() + 1).padStart(2, '0'),
    String(date.getDate()).padStart(2, '0'),
  ].join('-')

function Heading({ title, sub, children }: { title: string; sub: string; children?: ReactNode }) {
  return (
    <div className="util-heading">
      <div>
        <h1>{title}</h1>
        <p>{sub}</p>
      </div>
      {children}
    </div>
  )
}

function OptionRow({ label, hint, children }: { label: string; hint?: string; children?: ReactNode }) {
  return (
    <div className="util-row">
      <div>
        <strong>{label}</strong>
        {hint && <p>{hint}</p>}
      </div>
      {children}
    </div>
  )
}

function Pages({
  page,
  onPage,
  total,
  size,
  t,
}: {
  page: number
  onPage: (page: number) => void
  total: number
  size: number
  t: Translate
}) {
  if (total <= size) return null
  return (
    <div className="util-pages">
      <span>
        {page * size + 1} – {Math.min(total, (page + 1) * size)} / {total}
      </span>
      <button
        aria-label={t('Previous page', '上一页')}
        disabled={page === 0}
        onClick={() => onPage(page - 1)}
      >
        <ChevronLeft size={15} />
      </button>
      <button
        aria-label={t('Next page', '下一页')}
        disabled={(page + 1) * size >= total}
        onClick={() => onPage(page + 1)}
      >
        <ChevronRight size={15} />
      </button>
    </div>
  )
}

type Point = { at: number; value: number }
function Trend({
  points,
  t,
  label,
  format,
}: {
  points: Point[]
  t: Translate
  label: string
  format: (n: number) => string
}) {
  const [cursor, setCursor] = useState<number | null>(null)
  const gradient = useId()
  if (points.length < 2)
    return (
      <div className="util-empty">
        <History size={24} />
        {t(
          'Two scans with this measurement are needed to draw a trend.',
          '此项指标至少需要两次扫描记录才能绘制趋势。',
        )}
      </div>
    )
  const first = points[0],
    last = points[points.length - 1]
  let lo = first.value,
    hi = first.value
  for (const p of points) {
    lo = Math.min(lo, p.value)
    hi = Math.max(hi, p.value)
  }
  // Avoid repeated tick labels after rounding a small or constant series.
  const margin = Math.max(4, (hi - lo) * 0.18, (hi + lo) * 0.0005)
  lo = Math.max(0, lo - margin)
  hi += margin
  const x = (i: number) =>
    (last.at === first.at ? i / (points.length - 1) : (points[i].at - first.at) / (last.at - first.at)) *
    100
  const y = (i: number) => (100 * (hi - points[i].value)) / (hi - lo)
  const tickValues = [0, 0.25, 0.5, 0.75, 1].map((f) => format(Math.round(hi - (hi - lo) * f)))
  const line = points.map((_, i) => [x(i) * 10, y(i) * 2].join(',')).join(' ')
  const focus = Math.min(cursor ?? points.length - 1, points.length - 1)
  const selectAt = (e: React.PointerEvent<HTMLDivElement>) => {
    const rect = e.currentTarget.getBoundingClientRect()
    const pos = (100 * (e.clientX - rect.left)) / rect.width
    let a = 0,
      b = points.length - 1
    while (a < b) {
      const m = (a + b) >> 1
      if (x(m) < pos) a = m + 1
      else b = m
    }
    setCursor(a && Math.abs(x(a - 1) - pos) < Math.abs(x(a) - pos) ? a - 1 : a)
  }
  const oneDay = dateInput(new Date(first.at * 1000)) === dateInput(new Date(last.at * 1000))
  return (
    <div
      className="util-chart"
      tabIndex={0}
      role="slider"
      aria-label={label}
      aria-valuemin={1}
      aria-valuemax={points.length}
      aria-valuenow={focus + 1}
      aria-valuetext={dateFor(points[focus].at, t) + ' ' + format(points[focus].value)}
      onPointerMove={selectAt}
      onPointerDown={selectAt}
      onPointerLeave={() => setCursor(null)}
      onBlur={() => setCursor(null)}
      onKeyDown={(e) => {
        if (e.key === 'Home') setCursor(0)
        else if (e.key === 'End') setCursor(points.length - 1)
        else if (e.key === 'ArrowLeft' || e.key === 'ArrowDown') setCursor(Math.max(0, focus - 1))
        else if (e.key === 'ArrowRight' || e.key === 'ArrowUp')
          setCursor(Math.min(points.length - 1, focus + 1))
        else return
        e.preventDefault()
      }}
    >
      {tickValues.map((v, i) => (
        <div className="util-gridline" key={i} style={{ top: i * 25 + '%' }}>
          {tickValues.indexOf(v) === i && <span>{v}</span>}
        </div>
      ))}
      <svg
        width="100%"
        height="100%"
        viewBox="0 0 1000 200"
        preserveAspectRatio="none"
        aria-hidden="true"
      >
        <defs>
          <linearGradient id={gradient} x1="0" y1="0" x2="0" y2="1">
            <stop stopColor="currentColor" stopOpacity=".22" />
            <stop offset="100%" stopColor="currentColor" stopOpacity="0" />
          </linearGradient>
        </defs>
        <polygon fill={'url(#' + gradient + ')'} points={'0,200 ' + line + ' 1000,200'} />
        <polyline
          points={line}
          vectorEffect="non-scaling-stroke"
          stroke="currentColor"
          strokeWidth="2"
          strokeLinejoin="round"
          fill="none"
        />
      </svg>
      {Array.from({ length: Math.min(points.length, 5) }, (_, i) => {
        const f = i / Math.min(points.length - 1, 4)
        const at = first.at + f * (last.at - first.at)
        return (
          <span key={i} style={{ left: f * 100 + '%' }} className="util-tick">
            {oneDay
              ? new Date(at * 1000).toLocaleTimeString(t('en-GB', 'zh-CN'), {
                  hour: '2-digit',
                  minute: '2-digit',
                })
              : dateFor(at, t, true)}
          </span>
        )
      })}
      <div
        className={'util-marker' + (cursor === null ? '' : ' inspecting')}
        style={{ left: x(focus) + '%' }}
      >
        <i style={{ top: y(focus) + '%' }} />
        {cursor !== null && (
          <div style={{ [x(focus) > 60 ? 'right' : 'left']: '10px' }}>
            {dateFor(points[focus].at, t)}
            <strong>{format(points[focus].value)}</strong>
          </div>
        )}
      </div>
    </div>
  )
}

function PathList({ ui, field }: { ui: UI; field: 'excluded' | 'protected' }) {
  const { t, settings, save, mask, notify } = ui
  const [picking, setPicking] = useState(false)
  const values = settings[field]
  const choose = async () => {
    setPicking(true)
    try {
      const path = await api.choose_folder()
      if (path) {
        if (values.some((p) => p.toLowerCase() === path.toLowerCase()))
          notify(t('Folder already listed', '该目录已在列表中'))
        else await save({ [field]: [...values, path] })
      }
    } catch {
      notify(t('Could not add this folder.', '无法添加该目录。'))
    } finally {
      setPicking(false)
    }
  }
  return (
    <div className="util-box">
      <OptionRow
        label={
          field === 'excluded' ? t('Excluded folders', '排除目录') : t('Protected paths', '受保护的路径')
        }
        hint={
          field === 'excluded'
            ? t(
                'Skip these folders on the next scan. Existing results are unchanged.',
                '下次扫描时跳过这些目录。已有扫描结果保持不变。',
              )
            : t(
                'Prevent changes to these files and folders in action plans.',
                '在操作方案中阻止修改这些文件和目录。',
              )
        }
      >
        <button className="btn" disabled={picking} onClick={choose}>
          <FolderPlus size={15} />
          {t('Add folder', '添加目录')}
        </button>
      </OptionRow>
      {values.map((value, i) => (
        <div className="util-path" key={value}>
          <Folder size={15} />
          <span>{mask(value)}</span>
          <button
            className="btn icon"
            disabled={picking}
            aria-label={t('Remove from list', '从列表移除') + ' ' + (i + 1)}
            onClick={() => {
              if (
                window.confirm(
                  t('Remove this path from the list?', '确定从列表中移除此路径？') + '\n' + mask(value),
                )
              )
                void save({ [field]: values.filter((p) => p !== value) })
            }}
          >
            <X size={15} />
          </button>
        </div>
      ))}
    </div>
  )
}

function SettingsPage({ ui }: { ui: UI }) {
  const { t, settings: s, save } = ui
  const [tab, setTab] = useState('general')
  const tabs = [
    ['general', t('General', '常规')],
    ['scan', t('Scanning & protection', '扫描与保护')],
    ['about', t('Privacy & about', '隐私与关于')],
  ]
  const themes = [
    ['dark', Moon, t('Dark', '深色')],
    ['light', Sun, t('Light', '浅色')],
    ['system', Monitor, t('System', '跟随系统')],
  ] as const
  const volumes = Array.from(
    new Set(
      ui.volumes
        .map((v) => v.root)
        .concat(s.defaultRoot)
        .filter(Boolean),
    ),
  )
  return (
    <div className="util-settings">
      <Heading
        title={t('Settings', '设置')}
        sub={t('Preferences are saved on this device.', '偏好设置自动保存在此设备上。')}
      />
      <div className="util-tabs">
        {tabs.map(([id, label]) => (
          <button key={id} aria-pressed={tab === id} onClick={() => setTab(id)}>
            {label}
          </button>
        ))}
      </div>
      {tab === 'general' && (
        <>
          <h2>{t('Appearance', '外观')}</h2>
          <div className="util-themes">
            {themes.map(([key, Icon, title]) => (
              <button key={key} aria-pressed={s.theme === key} onClick={() => save({ theme: key })}>
                <div aria-hidden="true" className={'util-thumb ' + key}>
                  <div className="util-mini">
                    <div />
                    <span />
                    <b />
                    <i />
                    <em />
                    <small />
                  </div>
                </div>
                <span>
                  <Icon size={15} />
                  {title}
                  {s.theme === key && <Check size={16} />}
                </span>
              </button>
            ))}
          </div>
          <h2>{t('Disk Weather', '磁盘天气')}</h2>
          <div className="util-box">
            <OptionRow
              label={t('Weather motion', '天气动画')}
              hint={t('Respects reduced motion in Windows.', '同时遵循 Windows 减少动画设置。')}
            >
              <button
                role="switch"
                aria-checked={s.weatherMotion !== false}
                aria-label={t('Weather motion', '天气动画')}
                className="util-switch"
                onClick={() => save({ weatherMotion: s.weatherMotion === false })}
              >
                <span />
              </button>
            </OptionRow>
            <OptionRow
              label={t('Usage warning', '使用率预警')}
              hint={t(
                'Applies to all local drives. Each is measured separately.',
                '对所有本地磁盘生效，各盘独立计算。',
              )}
            >
              <select
                aria-label={t('Usage warning', '使用率预警')}
                value={s.warnUsed ?? 90}
                onChange={(e) => save({ warnUsed: +e.target.value })}
              >
                {[60, 70, 75, 80, 85, 90, 95, 98].map((n) => (
                  <option value={n} key={n}>
                    {n}%
                  </option>
                ))}
              </select>
            </OptionRow>
            <OptionRow
              label={t('Rapid growth warning', '短时增长预警')}
              hint={t(
                'Warn on this much free space lost within one hour.',
                '一小时内可用空间减少达到此值时预警。',
              )}
            >
              <select
                aria-label={t('Rapid growth warning', '短时增长预警')}
                value={s.warnGiB ?? 2}
                onChange={(e) => save({ warnGiB: +e.target.value })}
              >
                {[1, 2, 5, 10, 20, 50, 100].map((n) => (
                  <option value={n} key={n}>
                    {n} GiB
                  </option>
                ))}
              </select>
            </OptionRow>
          </div>
          <h2>{t('Display', '显示')}</h2>
          <div className="util-box">
            <OptionRow label={t('Language', '语言')}>
              <select
                aria-label={t('Language', '语言')}
                value={s.lang}
                onChange={(e) => save({ lang: e.target.value === 'en' ? 'en' : 'zh-CN' })}
              >
                <option value="en">English</option>
                <option value="zh-CN">简体中文</option>
              </select>
            </OptionRow>
            <OptionRow
              label={t('File size units', '文件大小单位')}
              hint={s.unit === 'binary' ? '1 MiB = 1,048,576 B' : '1 MB = 1,000,000 B'}
            >
              <select
                aria-label={t('File size units', '文件大小单位')}
                value={s.unit}
                onChange={(e) => save({ unit: e.target.value === 'binary' ? 'binary' : 'decimal' })}
              >
                <option value="binary">{t('Binary', '二进制')} · MiB</option>
                <option value="decimal">{t('Decimal', '十进制')} · MB</option>
              </select>
            </OptionRow>
            <OptionRow
              label={t('Privacy mode', '隐私模式')}
              hint={t(
                'Hide names and paths on screen and require redacted reports.',
                '在屏幕上隐藏名称与路径，并强制导出脱敏报告。',
              )}
            >
              <button
                role="switch"
                aria-checked={s.privacy}
                aria-label={t('Privacy mode', '隐私模式')}
                className="util-switch"
                onClick={() => save({ privacy: !s.privacy })}
              >
                <i />
              </button>
            </OptionRow>
          </div>
          <h2>{t('Keyboard', '快捷键')}</h2>
          <div className="util-box">
            {[
              [t('Open command palette', '打开命令面板'), 'Ctrl + K'],
              [t('Find files', '查找文件'), 'Ctrl + F'],
              [t('Settings', '设置'), 'Ctrl + ,'],
              [t('Scan folder', '扫描文件夹'), 'Ctrl + O'],
              [t('Privacy mode', '隐私模式'), 'Ctrl + Shift + P'],
            ].map(([label, key]) => (
              <OptionRow label={label} key={key}>
                <kbd>{key}</kbd>
              </OptionRow>
            ))}
          </div>
        </>
      )}
      {tab === 'scan' && (
        <>
          <h2>{t('Scan defaults', '扫描偏好')}</h2>
          <div className="util-box">
            <OptionRow
              label={t('Startup drive', '启动时选择的磁盘')}
              hint={t(
                'Select a drive at startup. You can schedule scans in Tasks.',
                '启动时选中此磁盘，可在任务中心设置定时扫描。',
              )}
            >
              <select
                aria-label={t('Startup drive', '启动时选择的磁盘')}
                value={s.defaultRoot}
                onChange={(e) => save({ defaultRoot: e.target.value })}
              >
                <option value="">{t('Prefer C:', '优先 C 盘')}</option>
                {volumes.map((v) => (
                  <option key={v} value={v}>
                    {ui.mask(v)}
                  </option>
                ))}
              </select>
            </OptionRow>
            <OptionRow
              label={t('Scan threads', '扫描线程')}
              hint={t(
                'Use fewer workers to reduce disk and CPU activity. Applies to the next scan.',
                '减少线程可降低磁盘与 CPU 占用。下次扫描时生效。',
              )}
            >
              <select
                aria-label={t('Scan threads', '扫描线程')}
                value={s.threads}
                onChange={(e) => save({ threads: Number(e.target.value) })}
              >
                {[1, 2, 3, 4, 5, 6, 7, 8].map((i) => (
                  <option key={i}>{i}</option>
                ))}
              </select>
            </OptionRow>
          </div>
          <h2>{t('Folder rules', '目录规则')}</h2>
          <PathList ui={ui} field="excluded" />
          <PathList ui={ui} field="protected" />
          <div className="util-info">
            <ShieldCheck size={17} />
            {t(
              'System protection stays on. File changes require your approval.',
              '系统保护始终开启。更改文件需你授权。',
            )}
          </div>
        </>
      )}
      {tab === 'about' && (
        <>
          <h2>{t('Local data', '本地数据')}</h2>
          <div className="util-box">
            <OptionRow
              label={t('Offline by design', '离线运行')}
              hint={t(
                'Scans run on your computer without an account, analytics or cloud uploads.',
                '扫描在本机完成，无需账号，不收集使用统计，不上传到云端。',
              )}
            />
            <OptionRow
              label={t('Local reports', '本地报告')}
              hint={t(
                'Save CSV or JSON. Names, paths and file hashes are hidden by default.',
                '可保存 CSV 或 JSON。默认隐藏名称、路径与文件哈希值。',
              )}
            >
              <ExportButton ui={ui} />
            </OptionRow>
            <OptionRow
              label={t('Scan index and history', '扫描索引与历史')}
              hint={t(
                'The local database can contain sensitive paths. Check reports for personal details before sharing them.',
                '本地数据库可能包含敏感路径。分享报告前请检查个人信息。',
              )}
            >
              <button className="btn" onClick={() => ui.go('history')}>
                <History size={15} />
                {t('View history', '查看历史')}
              </button>
            </OptionRow>
          </div>
          <h2>{t('About DiskShelf', '关于 DiskShelf')}</h2>
          <div className="util-box">
            <OptionRow label={t('Version', '版本')}>
              <span>DiskShelf 1.0.3</span>
            </OptionRow>
            <OptionRow label={t('License', '许可证')}>
              <span>MIT</span>
            </OptionRow>
            <OptionRow label={t('Project address', '项目地址')} hint="github.com/shark2385/DiskShelf">
              <button
                className="btn"
                onClick={async () => {
                  try {
                    await navigator.clipboard.writeText('https://github.com/shark2385/DiskShelf')
                    ui.notify(t('Address copied', '已复制地址'))
                  } catch {
                    ui.notify(t('Clipboard unavailable', '无法访问剪贴板'))
                  }
                }}
              >
                {t('Copy link', '复制链接')}
              </button>
            </OptionRow>
          </div>
        </>
      )}
    </div>
  )
}

type Metric = 'bytes' | 'allocated' | 'files' | 'total' | 'used' | 'free'
const metricValue = (point: Snapshot, metric: Metric) =>
  metric === 'used'
    ? point.total != null && point.free != null
      ? point.total - point.free
      : null
    : point[metric]
const dateDaysAgo = (days: number) => {
  const d = new Date()
  d.setDate(d.getDate() - days)
  return dateInput(d)
}
const change = (n: number, fmt: (n: number) => string) =>
  (n > 0 ? '+' : n < 0 ? '−' : '') + fmt(Math.abs(n))

function DirectoryChanges({
  ui,
  latest,
  previous,
}: {
  ui: UI
  latest: Snapshot
  previous: Snapshot | null
}) {
  const { t, format } = ui
  const [page, setPage] = useState(0)
  const size = 8
  if (latest.directory_count == null) return null
  // Missing rows in a truncated snapshot are unknown, not zero bytes.
  const measure = (snapshot: Snapshot | null, name: string) => {
    if (snapshot?.directory_count == null) return undefined
    const rows = snapshot.directories ?? []
    return (
      rows.find((item) => item.kind === name)?.bytes ??
      (rows.length === snapshot.directory_count ? 0 : undefined)
    )
  }
  const names = new Set(
    [...(latest.directories ?? []), ...(previous?.directories ?? [])].map((d) => d.kind),
  )
  const rows = Array.from(names, (name) => {
    const current = measure(latest, name),
      before = measure(previous, name)
    return {
      name,
      current,
      before,
      delta: current != null && before != null ? current - before : undefined,
    }
  }).sort(
    (a, b) => Math.abs(b.delta ?? 0) - Math.abs(a.delta ?? 0) || (b.current ?? 0) - (a.current ?? 0),
  )
  if (!rows.length) return null
  const currentPage = Math.min(page, Math.ceil(rows.length / size) - 1)
  return (
    <section>
      <h2>{t('Top-level folders', '一级目录变化')}</h2>
      <div className="util-box util-table-wrap">
        <table>
          <thead>
            <tr>
              <th>{t('Folder', '目录')}</th>
              <th>{t('First', '期初')}</th>
              <th>{t('Latest', '最新')}</th>
              <th>{t('Change', '期间变化')}</th>
            </tr>
          </thead>
          <tbody>
            {rows.slice(currentPage * size, (currentPage + 1) * size).map((row) => (
              <tr key={row.name}>
                <td title={ui.mask(row.name)}>
                  <span
                    style={{
                      display: 'block',
                      maxWidth: '40vw',
                      textOverflow: 'ellipsis',
                      whiteSpace: 'nowrap',
                      overflow: 'hidden',
                    }}
                  >
                    {ui.mask(row.name)}
                  </span>
                </td>
                <td>{row.before == null ? '—' : format(row.before)}</td>
                <td>{row.current == null ? '—' : format(row.current)}</td>
                <td className="util-delta">{row.delta == null ? '—' : change(row.delta, format)}</td>
              </tr>
            ))}
          </tbody>
        </table>
        <Pages page={currentPage} onPage={setPage} total={rows.length} size={size} t={t} />
      </div>
      <div className="util-meta">
        {t(
          'Up to 32 largest folders per scan. A dash means a measurement is unavailable.',
          '每次扫描记录最大的 32 个一级目录。横线表示没有可比数据。',
        )}
      </div>
    </section>
  )
}

function HistoryPage({ ui }: { ui: UI }) {
  const { t, format, history } = ui
  const [duration, setDuration] = useState(30)
  const [start, setStart] = useState(() => dateDaysAgo(29))
  const [end, setEnd] = useState(() => dateDaysAgo(0))
  const [metric, setMetric] = useState<Metric>('bytes')
  const [page, setPage] = useState(0)
  const from = duration ? dateDaysAgo(duration - 1) : start,
    to = duration ? dateDaysAgo(0) : end
  const valid = Boolean(from && to && from <= to)
  const selected = useMemo(() => {
    if (!valid) return []
    const begin = new Date(from + 'T00:00:00.000').getTime() / 1000,
      stop = new Date(to + 'T23:59:59.999').getTime() / 1000
    return history
      .filter((entry) => entry.at >= begin && entry.at <= stop)
      .reverse()
      .sort((a, b) => a.at - b.at)
  }, [history, from, to, valid])
  const latest = selected.at(-1)
  const metrics: Record<Metric, string> = {
    bytes: t('Scanned size', '扫描大小'),
    allocated: t('Allocated size', '实际占用'),
    files: t('File count', '文件数'),
    total: t('Drive capacity', '磁盘总容量'),
    used: t('Drive used', '磁盘已使用'),
    free: t('Drive free', '磁盘可用'),
  }
  const visibleMetrics = (Object.keys(metrics) as Metric[]).filter(
    (key) => key === 'bytes' || selected.some((s) => metricValue(s, key) != null),
  )
  const active = visibleMetrics.includes(metric) ? metric : 'bytes'
  const points = selected.flatMap((s) => {
    const value = metricValue(s, active)
    return value == null ? [] : [{ at: s.at, value }]
  })
  const fmt = active === 'files' ? (n: number) => n.toLocaleString() : format
  const first = points[0],
    last = points.at(-1)
  const prev = selected.length > 1 ? selected[0] : null
  const kinds = Array.from(
    new Set([...(latest?.types ?? []), ...(prev?.types ?? [])].map((b) => b.kind)),
  )
    .map((kind) => ({
      kind,
      bytes: latest?.types.find((b) => b.kind === kind)?.bytes ?? 0,
      previous: prev?.types.find((b) => b.kind === kind)?.bytes ?? 0,
    }))
    .sort((a, b) => b.bytes - a.bytes)
  const pageSize = 7,
    actualPage = Math.min(page, Math.max(0, Math.ceil(selected.length / pageSize) - 1))
  return (
    <>
      <Heading
        title={t('Disk history', '磁盘历史')}
        sub={
          ui.root ? ui.mask(ui.root) : t('Select a drive to see past scans.', '选择磁盘查看扫描历史。')
        }
      >
        <div className="util-segments">
          {[7, 30, 90, 0].map((days) => (
            <button
              key={days}
              aria-pressed={duration === days}
              onClick={() => {
                setDuration(days)
                setPage(0)
              }}
            >
              {days ? days + t('D', ' 天') : t('Custom', '自定义')}
            </button>
          ))}
        </div>
      </Heading>
      {duration === 0 && (
        <div className="util-dates">
          <CalendarDays size={16} />
          <input
            type="date"
            max={end}
            value={start}
            aria-label={t('Start date', '开始日期')}
            onChange={(e) => {
              setStart(e.target.value)
              setPage(0)
            }}
          />{' '}
          –{' '}
          <input
            type="date"
            min={start}
            value={end}
            aria-label={t('End date', '结束日期')}
            onChange={(e) => {
              setEnd(e.target.value)
              setPage(0)
            }}
          />
        </div>
      )}
      {!valid ? (
        <div className="util-empty">{t('Select a valid date range.', '请选择有效的日期范围。')}</div>
      ) : !latest || !last ? (
        <div className="util-empty">
          <CalendarDays size={26} />
          {t(
            'No scans for this period. Change dates or run a scan to start a local history.',
            '此时间段没有扫描记录。调整日期或执行扫描以建立本地历史。',
          )}
          {ui.root && (
            <button className="btn" disabled={ui.busy} onClick={() => ui.start('scan', ui.root)}>
              <ScanLine size={15} />
              {t('Scan now', '开始扫描')}
            </button>
          )}
        </div>
      ) : (
        <>
          <div className="util-box util-trend">
            <div className="util-trend-title">
              <div>
                <span>{metrics[active]}</span>
                <div className="util-number">
                  {fmt(last.value)}
                  {points.length > 1 && (
                    <small>
                      {change(last.value - first.value, fmt)}{' '}
                      <span>
                        {t('since', '对比')} {dateFor(first.at, t, true)}
                      </span>
                    </small>
                  )}
                </div>
              </div>
              <select
                aria-label={t('Trend metric', '趋势指标')}
                value={active}
                onChange={(e) => setMetric(e.target.value as Metric)}
              >
                {visibleMetrics.map((k) => (
                  <option value={k} key={k}>
                    {metrics[k]}
                  </option>
                ))}
              </select>
            </div>
            <Trend key={active + from + to} points={points} label={metrics[active]} format={fmt} t={t} />
            <div className="util-meta">
              {points.length} {t('measurements', '次测量')} · {t('Last measured', '最近测量')}{' '}
              {dateFor(last.at, t)}
            </div>
          </div>
          <div className="util-history-details">
            <div>
              <h2>{t('Scan snapshots', '扫描快照')}</h2>
              <div className="util-box util-table-wrap">
                <table>
                  <thead>
                    <tr>
                      <th>{t('Date', '时间')}</th>
                      <th>{t('Files', '文件数')}</th>
                      <th>{t('Skipped', '已跳过')}</th>
                      <th>{t('Size', '大小')}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {[...selected]
                      .reverse()
                      .slice(actualPage * pageSize, (actualPage + 1) * pageSize)
                      .map((s, i) => (
                        <tr key={s.at + '-' + i}>
                          <td>{dateFor(s.at, t)}</td>
                          <td>{s.files.toLocaleString()}</td>
                          <td>{s.skipped.toLocaleString()}</td>
                          <td>{format(s.bytes)}</td>
                        </tr>
                      ))}
                  </tbody>
                </table>
                <Pages
                  page={actualPage}
                  onPage={setPage}
                  total={selected.length}
                  size={pageSize}
                  t={t}
                />
              </div>
            </div>
            <div>
              <h2>{t('By file type', '按文件类型')}</h2>
              <div className="util-box util-table-wrap">
                <table>
                  <thead>
                    <tr>
                      <th>{t('Category', '类型')}</th>
                      <th>{t('Latest', '最新')}</th>
                      <th>{t('Change', '期间变化')}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {kinds.map((b) => (
                      <tr key={b.kind}>
                        <td>
                          <i className="util-dot" style={{ backgroundColor: color(b.kind) }} />
                          {kindName(b.kind, t)}
                        </td>
                        <td>{format(b.bytes)}</td>
                        <td className="util-delta">
                          {prev ? change(b.bytes - b.previous, format) : '—'}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
                {!kinds.length && (
                  <div className="util-empty">{t('No categories recorded.', '暂无分类记录。')}</div>
                )}
              </div>
            </div>
          </div>
          <DirectoryChanges key={from + to} ui={ui} latest={latest} previous={prev} />
          <div className="util-info">
            <History size={15} />
            {t(
              'Compare the first and last scans in this period. Exclusions and skipped items can affect the difference.',
              '比较此期间的首次与末次扫描。排除目录与跳过的项目会影响差值。',
            )}
          </div>
        </>
      )}
    </>
  )
}

function AppDetails({ ui, item }: { ui: UI; item: AppInfo }) {
  const { t, root, snapshot } = ui
  const [size, setSize] = useState<number | null | undefined>()
  useEffect(() => {
    let cancelled = false
    const path = item.location.replace(/\//g, '\\').replace(/[\\/]+$/, '')
    const normalized = (s: string) => s.replace(/^\\\\\?\\/, '').toLowerCase()
    if (!snapshot || !path) {
      setSize(null)
      return
    }
    if (normalized(snapshot.root) === normalized(path)) {
      setSize(snapshot.bytes)
      return
    }
    const parent = path.slice(0, path.lastIndexOf('\\'))
    const scope = normalized(root).replace(/[\\/]+$/, '')
    const extended = root.startsWith('\\\\?\\') && !parent.startsWith('\\\\?\\')
    const folder = normalized(parent) === scope ? root : (extended ? '\\\\?\\' : '') + parent
    setSize(undefined)
    api
      .query({
        root,
        parent: folder,
        search: path,
        kind: 'folder',
        min: 0,
        max: null,
        sort: 'name',
        desc: false,
        offset: 0,
        limit: 100,
      })
      .then((page) => {
        if (!cancelled)
          setSize(
            page.items.find((entry) => entry.dir && normalized(entry.path) === normalized(path))
              ?.bytes ?? null,
          )
      })
      .catch(() => {
        if (!cancelled) setSize(null)
      })
    return () => {
      cancelled = true
    }
  }, [root, item, snapshot])
  const date = (item.installed ?? '').replace(/^(\d{4})(\d{2})(\d{2})$/, '$1-$2-$3')
  return (
    <div className="util-details">
      <div>
        <span>{t('Install location', '安装目录')}</span>
        <strong>{item.location ? ui.mask(item.location) : '—'}</strong>
      </div>
      <div>
        <span>{t('Install date', '安装日期')}</span>
        <strong>{date || '—'}</strong>
      </div>
      <div>
        <span>{t('Scanned folder size', '目录扫描大小')}</span>
        <strong>
          {size === undefined
            ? '…'
            : size === null
              ? t('Unavailable in this scan', '本次扫描无记录')
              : ui.format(size)}
        </strong>
      </div>
    </div>
  )
}

function AppsPage({ ui }: { ui: UI }) {
  const { t } = ui
  const [data, setData] = useState<AppInfo[] | null>(null)
  const [failure, setFailure] = useState(false)
  const [request, setRequest] = useState(0)
  const [selected, setSelected] = useState<AppInfo | null>(null)
  const [sort, setSort] = useState<'bytes' | 'name' | 'publisher'>('bytes')
  const [desc, setDesc] = useState(true)
  const [page, setPage] = useState(0)
  const [search, setSearch] = useState('')
  useEffect(() => {
    let cancelled = false
    setFailure(false)
    setData(null)
    setSelected(null)
    api
      .apps()
      .then((list) => {
        if (!cancelled) setData(list)
      })
      .catch(() => {
        if (!cancelled) setFailure(true)
      })
    return () => {
      cancelled = true
    }
  }, [request])
  const apps = useMemo(() => {
    const needle = search.trim().toLowerCase()
    const result = (data ?? []).filter((item) =>
      (item.name + ' ' + item.publisher).toLowerCase().includes(needle),
    )
    result.sort((a, b) => {
      if (sort === 'bytes' && (a.bytes == null || b.bytes == null))
        return Number(a.bytes == null) - Number(b.bytes == null)
      const delta = sort === 'bytes' ? (a.bytes ?? 0) - (b.bytes ?? 0) : a[sort].localeCompare(b[sort])
      return (desc ? -delta : delta) || a.name.localeCompare(b.name)
    })
    return result
  }, [data, search, sort, desc])
  const sortBy = (key: typeof sort, title: string) => (
    <button
      onClick={() => {
        setDesc(sort === key ? !desc : key === 'bytes')
        setSort(key)
        setPage(0)
      }}
    >
      {title}
      {key === sort && (desc ? <ArrowDown size={12} /> : <ArrowUp size={12} />)}
    </button>
  )
  const pageSize = 15
  return (
    <>
      <Heading
        title={t('App storage', '应用空间')}
        sub={t(
          'Install sizes are estimates reported to Windows. Select an app to check its folder against the latest scan.',
          '安装大小为 Windows 记录的估算值。选择应用，与最近一次目录扫描结果对比。',
        )}
      >
        <button
          className="btn"
          onClick={() =>
            api
              .open_apps()
              .catch(() => ui.notify(t('Could not open Windows Settings.', '无法打开 Windows 设置。')))
          }
        >
          <ExternalLink size={15} />
          {t('Windows app settings', 'Windows 应用设置')}
        </button>
      </Heading>
      <div className="util-tools">
        <label className="util-search">
          <Search size={15} />
          <input
            aria-label={t('Filter apps', '筛选应用')}
            type="search"
            placeholder={t('Search apps or publishers', '搜索应用或发布者')}
            value={search}
            onChange={(e) => {
              setSearch(e.target.value)
              setPage(0)
            }}
          />
        </label>
        {data && (
          <span>
            {apps.length.toLocaleString()} {t('apps', '个应用')}
          </span>
        )}
        <button
          className="btn icon"
          aria-label={t('Refresh apps', '刷新应用列表')}
          disabled={!data && !failure}
          onClick={() => {
            setRequest((x) => x + 1)
            setPage(0)
          }}
        >
          <RefreshCw size={15} />
        </button>
      </div>
      {failure ? (
        <div className="util-empty" role="alert">
          {t(
            'Could not read the list of installed apps. Try refreshing.',
            '无法读取已安装应用。请尝试刷新。',
          )}
        </div>
      ) : data === null ? (
        <div className="util-empty" role="status">
          {t('Reading installed apps…', '读取已安装的应用…')}
        </div>
      ) : !apps.length ? (
        <div className="util-empty">{t('No matching apps.', '没有匹配的应用。')}</div>
      ) : (
        <div className="util-box util-table-wrap">
          <table className="util-apps">
            <thead>
              <tr>
                <th>{sortBy('name', t('Application', '应用名称'))}</th>
                <th>{sortBy('publisher', t('Publisher', '发布者'))}</th>
                <th>{t('Version', '版本')}</th>
                <th>{sortBy('bytes', t('Estimated size', '估算大小'))}</th>
              </tr>
            </thead>
            {apps.slice(page * pageSize, (page + 1) * pageSize).map((item, i) => (
              <tbody key={i}>
                <tr
                  data-selected={item === selected}
                  onClick={() => setSelected(item === selected ? null : item)}
                >
                  <td>
                    <button aria-expanded={selected === item}>
                      <ChevronRight size={14} />
                      <span title={item.name}>{item.name}</span>
                    </button>
                  </td>
                  <td title={item.publisher}>{item.publisher || '—'}</td>
                  <td>{item.version || '—'}</td>
                  <td>{item.bytes == null ? t('Unknown', '未知') : ui.format(item.bytes)}</td>
                </tr>
                {item === selected && (
                  <tr>
                    <td colSpan={4}>
                      <AppDetails ui={ui} item={item} />
                    </td>
                  </tr>
                )}
              </tbody>
            ))}
          </table>
          <Pages page={page} onPage={setPage} total={apps.length} size={pageSize} t={t} />
        </div>
      )}
      <div className="util-info">
        <ShieldCheck size={16} />
        {t(
          'Shared installation folders can include files used by several apps. Manage or remove apps through Windows Settings.',
          '多个应用可能共用同一安装目录。请使用 Windows 设置管理或卸载应用。',
        )}
      </div>
    </>
  )
}

function TasksPage({ ui }: { ui: UI }) {
  const { t, status } = ui
  const [logs, setLogs] = useState(ui.logs)
  const [refresh, setRefresh] = useState(0)
  const [logError, setLogError] = useState(false)
  // Exports are separate from scans, so the journal can change even while the scan worker is idle.
  useEffect(() => {
    let stale = false
    setLogError(false)
    api
      .logs()
      .then((entries) => {
        if (!stale) setLogs(entries)
      })
      .catch(() => {
        if (!stale) setLogError(true)
      })
    return () => {
      stale = true
    }
  }, [ui.logs, refresh, status.state])
  const [filter, setFilter] = useState('')
  const [task, setTask] = useState('')
  const [page, setPage] = useState(0)
  const states: Record<string, string> = {
    done: t('Completed', '已完成'),
    failed: t('Failed', '失败'),
    cancelled: t('Cancelled', '已取消'),
    running: t('Running', '进行中'),
    unavailable: t('Drive unavailable', '磁盘不可用'),
    blocked: t('Authorization required', '需要重新授权'),
    paused: t('Paused', '已暂停'),
    idle: t('Idle', '空闲'),
  }
  const names: Record<string, string> = {
    scan: t('Disk scan', '磁盘扫描'),
    duplicates: t('Duplicate check', '重复检测'),
    export: t('Report export', '导出报告'),
    cleanup: t('Cleanup', '清理'),
    organize: t('Organize', '整理'),
    schedule: t('Schedule', '定时任务'),
    copy: t('Verified copy', '校验复制'),
    auto_organize: t('Scheduled organization', '定时整理'),
    migrate: t('Migration', '跨盘迁移'),
    duplicate: t('Isolate duplicates', '隔离重复文件'),
    rename: t('Rename', '重命名'),
    empty: t('Empty folders', '空文件夹'),
    move: t('Move', '移动'),
    restore: t('Restore', '恢复'),
    purge: t('Permanent removal', '永久删除'),
    quarantine: t('Quarantine', '隔离'),
    finalize: t('Finalize migration', '完成迁移'),
    auto: t('Scheduled cleanup', '定时清理'),
    rules: t('Organizer rules', '按规则整理'),
    custom: t('Custom rule', '自定义规则'),
  }
  const filtered = logs.filter(
    (entry) => (!filter || entry.state === filter) && (!task || entry.task === task),
  )
  const pageSize = 12
  const currentPage = Math.min(page, Math.max(0, Math.ceil(filtered.length / pageSize) - 1))
  const active = status.state === 'running' || status.state === 'paused'
  const progress = status.progress
  const stateLabel = (state: string) => (
    <span className={'util-state state-' + state}>
      {state === 'done' ? <CircleCheck size={14} /> : state === 'failed' ? <CircleX size={14} /> : <i />}
      {states[state] ?? state}
    </span>
  )
  const retry = (task: string, root: string) =>
    task === 'scan' || task === 'duplicates' ? (
      <button className="btn" disabled={ui.busy} onClick={() => ui.start(task, root)}>
        <RefreshCw size={13} />
        {t('Retry', '重试')}
      </button>
    ) : null
  return (
    <>
      <Heading
        title={t('Task center', '任务中心')}
        sub={t('Track background work and review local activity.', '查看后台任务与本地操作记录。')}
      >
        <ExportButton
          ui={ui}
          saved={() => {
            setPage(0)
            setRefresh((n) => n + 1)
          }}
        />
      </Heading>
      {status.state === 'idle' ? (
        <div className="util-box util-idle">
          <Activity size={18} />
          {t('No active tasks', '暂无进行中的任务')}
        </div>
      ) : (
        <div className="util-box">
          <div className="util-current">
            <div>
              <div>
                <HardDrive size={18} />
                <strong>{names[status.task] ?? status.task}</strong>
                {stateLabel(status.state)}
              </div>
              <p>{ui.mask(status.root)}</p>
            </div>
            <div>
              {active ? (
                <>
                  <button
                    className="btn"
                    onClick={() => ui.control(status.state === 'paused' ? 'resume' : 'pause')}
                  >
                    {status.state === 'paused' ? (
                      <>
                        <Play size={14} />
                        {t('Resume', '继续')}
                      </>
                    ) : (
                      <>
                        <Pause size={14} />
                        {t('Pause', '暂停')}
                      </>
                    )}
                  </button>
                  <button className="btn" onClick={() => ui.control('cancel')}>
                    <Square size={13} />
                    {t('Cancel', '取消')}
                  </button>
                </>
              ) : (
                (status.state === 'failed' || status.state === 'cancelled') &&
                retry(status.task, status.root)
              )}
            </div>
          </div>
          {status.error && (
            <p className="util-error" role="alert">
              {ui.settings.privacy
                ? t('Error details are hidden by privacy mode.', '隐私模式已隐藏错误详情。')
                : status.error}
            </p>
          )}
          <div className="util-metrics">
            {[
              [t('Files', '文件'), progress.files.toLocaleString()],
              [t('Folders', '目录'), progress.dirs.toLocaleString()],
              [t('Size', '大小'), ui.format(progress.bytes)],
              [t('Skipped', '跳过'), progress.skipped.toLocaleString()],
            ].map(([label, value]) => (
              <div key={label}>
                {label}
                <strong>{value}</strong>
              </div>
            ))}
          </div>
        </div>
      )}
      <Timer ui={ui} />
      <div className="util-log-head">
        <h2>{t('Activity log', '操作日志')}</h2>
        <button
          aria-label={t('Refresh activity', '更新日志')}
          className="btn icon"
          onClick={() => {
            setPage(0)
            setRefresh((x) => x + 1)
          }}
        >
          <RefreshCw size={14} />
        </button>
        <select
          aria-label={t('Filter by task', '按任务筛选')}
          value={task}
          onChange={(e) => {
            setTask(e.target.value)
            setPage(0)
          }}
        >
          <option value="">{t('All tasks', '全部任务')}</option>
          {Array.from(new Set([...logs.map((entry) => entry.task), task]))
            .filter(Boolean)
            .map((id) => (
              <option key={id} value={id}>
                {names[id] ?? id}
              </option>
            ))}
        </select>
        <select
          aria-label={t('Filter activity', '筛选操作记录')}
          value={filter}
          onChange={(e) => {
            setFilter(e.target.value)
            setPage(0)
          }}
        >
          <option value="">{t('All events', '全部事件')}</option>
          {['running', 'done', 'failed', 'cancelled'].map((state) => (
            <option key={state} value={state}>
              {state === 'running' ? t('Started', '已开始') : states[state]}
            </option>
          ))}
        </select>
      </div>
      {logError && (
        <p role="alert" className="util-error">
          {t(
            'Could not refresh activity. Showing the previous list.',
            '无法更新日志，正在显示先前记录。',
          )}
        </p>
      )}
      {!filtered.length ? (
        <div className="util-empty">
          <History size={22} />
          {t('No matching events.', '没有匹配的记录。')}
        </div>
      ) : (
        <div className="util-box util-table-wrap">
          <table className="util-log">
            <thead>
              <tr>
                <th>{t('Time', '时间')}</th>
                <th>{t('Task', '任务')}</th>
                <th>{t('Location', '位置')}</th>
                <th>{t('Status', '状态')}</th>
              </tr>
            </thead>
            <tbody>
              {filtered.slice(currentPage * pageSize, (currentPage + 1) * pageSize).map((entry, i) => (
                <tr key={entry.at + '-' + i}>
                  <td>{dateFor(entry.at, t)}</td>
                  <td>{names[entry.task] ?? entry.task}</td>
                  <td title={ui.mask(entry.root)}>{ui.mask(entry.root)}</td>
                  <td>
                    {entry.state === 'running' ? t('Started', '已开始') : stateLabel(entry.state)}
                    {(entry.state === 'failed' || entry.state === 'cancelled') &&
                      (entry.root !== status.root || entry.task !== status.task) &&
                      retry(entry.task, entry.root)}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          <Pages page={currentPage} onPage={setPage} total={filtered.length} size={pageSize} t={t} />
        </div>
      )}
    </>
  )
}

export function Utilities({ ui }: { ui: UI }) {
  return (
    <div className="ds-util">
      {ui.view === 'settings' ? (
        <SettingsPage ui={ui} />
      ) : ui.view === 'history' ? (
        <HistoryPage ui={ui} key={ui.root} />
      ) : ui.view === 'apps' ? (
        <AppsPage ui={ui} />
      ) : (
        <TasksPage ui={ui} />
      )}
    </div>
  )
}
