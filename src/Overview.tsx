import { useEffect, useState } from 'react'
import {
  ArrowUpRight,
  ChevronRight,
  Copy,
  FileStack,
  FolderSearch,
  HardDrive,
  History,
  Maximize2,
  RefreshCw,
  ScanLine,
  ShieldCheck,
} from 'lucide-react'
import { api, type Entry, type UI, type View } from './model'
import { TileMap, TypeList } from './Map'
import { defaultQuery, color, leaf } from './format'
import { navigate, changeRoot } from './state'
import { scanFolder } from './Shell'
export function NoScan({ ui }: { ui: UI }) {
  const { t, root, busy } = ui
  return (
    <div className="panel empty-view">
      <div className="scan-art">
        <FolderSearch size={40} />
      </div>
      <h2>
        {busy
          ? t('Reading file metadata…', '正在读取文件信息…')
          : t('See what takes up space', '查看空间占用')}
      </h2>
      <p>
        {busy
          ? ui.status.progress.files.toLocaleString() + ' ' + t('files scanned', '个文件已扫描')
          : t(
              'Scan a drive or folder to see a local space map. Your files stay unchanged.',
              '选择磁盘或文件夹，在本地生成空间分布图。扫描仅读取文件。',
            )}
      </p>
      <div className="actions">
        <button className="btn" onClick={() => scanFolder(ui)} disabled={busy}>
          {t('Choose folder', '选择目录')}
        </button>
        {root && (
          <button className="btn primary" disabled={busy} onClick={() => ui.start()}>
            <ScanLine />
            {t('Scan', '扫描')} {ui.mask(leaf(root))}
          </button>
        )}
      </div>
    </div>
  )
}
function Trends({ ui }: { ui: UI }) {
  const series = ui.history
    .slice(0, 30)
    .reverse()
    .map((s) => s.bytes)
  if (series.length < 2) return <History />
  const lo = Math.min(...series),
    hi = Math.max(...series)
  const line = series
    .map((b, i) => [(i * 112) / (series.length - 1), 24 - 20 * ((b - lo) / (hi - lo || 1))].join(','))
    .join(' ')
  return (
    <svg width="112" height="30" viewBox="0 0 112 30" aria-hidden="true">
      <defs>
        <linearGradient id="spark" x1="0" y1="0" x2="0" y2="1">
          <stop stopColor="currentColor" stopOpacity=".24" />
          <stop offset="1" stopColor="currentColor" stopOpacity="0" />
        </linearGradient>
      </defs>
      <polygon points={'0,30 ' + line + ' 112,30'} fill="url(#spark)" />
      <polyline points={line} stroke="currentColor" fill="none" strokeWidth="1.7" />
    </svg>
  )
}
export function Overview({ ui }: { ui: UI }) {
  const { root, snapshot: s, t, format, volumes, go, busy } = ui
  const v = volumes.find((v) => v.root === root)
  const used = v ? v.total - v.free : s?.bytes || 0
  const rate = v?.total ? (100 * used) / v.total : 0
  const aligned = s && s.bytes > 0 && s.bytes === used
  const [items, setItems] = useState<Entry[]>([])
  const [stats, setStats] = useState(['—', '—', '—'])
  useEffect(() => {
    let stale = false
    setItems([])
    setStats(['—', '—', '—'])
    if (s) {
      const base = defaultQuery(root)
      const err = (e: unknown) => {
        if (!stale) ui.notify(ui.settings.privacy ? t('Unable to load', '未能载入') : String(e))
      }
      api
        .query({ ...base, parent: root, limit: 450 })
        .then((page) => {
          if (!stale) setItems(page.items)
        })
        .catch(err)
      const update = (i: number, value: string) => {
        if (!stale) setStats((old) => old.map((v, k) => (k === i ? value : v)))
      }
      api
        .query({ ...base, kind: 'file', min: 100000000, limit: 1 })
        .then((p) => update(0, format(p.bytes)))
        .catch(err)
      api
        .duplicates(root)
        .then((ds) =>
          update(
            1,
            ds.length ? format(ds.reduce((a, d) => a + d.savings, 0)) : t('Find copies', '查找副本'),
          ),
        )
        .catch(err)
      api
        .plan({ root, mode: 'cleanup', target: null, group: 'type', paths: [], offset: 0, limit: 1 })
        .then((p) => update(2, format(p.bytes)))
        .catch(err)
    }
    return () => {
      stale = true
    }
  }, [s, root, ui.settings, ui.status.state])
  const shortcuts: [View, typeof FileStack, string, string][] = [
    ['large', FileStack, t('Large files', '大文件'), stats[0]],
    ['duplicates', Copy, t('Duplicate savings', '重复文件估算'), stats[1]],
    ['cleanup', ShieldCheck, t('Cleanup estimate', '可清理估算'), stats[2]],
  ]
  return (
    <section className="overview">
      <div className="page-head">
        <h1>{t('Storage overview', '磁盘总览')}</h1>
        <div className="actions">
          <select
            aria-label={t('Select drive', '选择磁盘')}
            disabled={busy || !volumes.length}
            value={v?.root || ''}
            onChange={(e) => changeRoot(e.target.value)}
          >
            {!v && (
              <option disabled value="">
                {t('Select drive', '选择磁盘')}
              </option>
            )}
            {volumes.map((d) => (
              <option key={d.root} value={d.root}>
                {leaf(d.root)} · {ui.mask(d.label || t('Local disk', '本地磁盘'))}
              </option>
            ))}
          </select>
          <button
            className="btn icon"
            disabled={busy}
            title={t('Refresh drives', '刷新磁盘')}
            aria-label={t('Refresh drives', '刷新磁盘')}
            onClick={ui.refreshDrives}
          >
            <RefreshCw />
          </button>
          {s && (
            <>
              <button className="btn" onClick={() => scanFolder(ui)} disabled={busy}>
                <FolderSearch />
                {t('Scan folder', '扫描文件夹')}
              </button>
              <button className="btn primary" disabled={busy || !root} onClick={() => ui.start()}>
                <RefreshCw /> {t('Rescan', '重新扫描')}
              </button>
            </>
          )}
        </div>
      </div>
      {root && (
        <article className="capacity panel">
          <div className="capacity-top">
            <div className="drive-icon">
              <HardDrive />
            </div>
            <div>
              <h2>
                {v
                  ? ui.mask(v.label || t('Local disk', '本地磁盘')) + ' (' + leaf(root) + ')'
                  : ui.mask(leaf(root))}
              </h2>
              <span>
                {v?.fs || t('Folder scan', '文件夹扫描')}
                {!v && s && (
                  <>
                    {' '}
                    · {s.files.toLocaleString()} {t('files', '个文件')} · {s.dirs.toLocaleString()}{' '}
                    {t('folders', '个文件夹')}
                  </>
                )}
              </span>
            </div>
            <div className="spacer" />
            {v && (
              <div className="cap-amount">
                <b>{format(used)}</b>{' '}
                <span>
                  {t('of', '/')} {format(v.total)} {t('used', '已用')}
                </span>
              </div>
            )}
            {!v && s && (
              <div className="cap-amount">
                <b>{format(s.bytes)}</b> {t('indexed', '已索引')}
              </div>
            )}
          </div>
          {v && (
            <>
              <div
                className="capacity-bar"
                role="meter"
                aria-valuemin={0}
                aria-valuemax={100}
                aria-valuenow={Math.round(rate)}
                aria-label={t('Used space', '已用空间')}
              >
                <div style={{ width: Math.min(100, Math.max(0, rate)) + '%' }}>
                  {aligned
                    ? s.types
                        .slice(0, 6)
                        .map((b) => (
                          <i
                            key={b.kind}
                            style={{ width: (100 * b.bytes) / s.bytes + '%', background: color(b.kind) }}
                          />
                        ))
                    : null}
                  {aligned ? (
                    <i style={{ flex: 1, background: color('other') }} />
                  ) : (
                    <i style={{ flex: 1, background: 'var(--accent)' }} />
                  )}
                </div>
              </div>
              <div className="cap-meta">
                <span>
                  {rate.toFixed(1)}% {t('used', '已使用')}
                </span>
                {s && (
                  <span>
                    {s.files.toLocaleString()} {t('files', '个文件')} · {s.dirs.toLocaleString()}{' '}
                    {t('folders', '个文件夹')}
                  </span>
                )}
                <div className="spacer" />
                <span className={rate > 90 ? 'warn' : ''}>
                  {format(v.free)} {t('free', '可用')}
                </span>
              </div>
            </>
          )}
        </article>
      )}
      {!s ? (
        <NoScan ui={ui} />
      ) : (
        <>
          {s.skipped > 0 && (
            <p className="warn">
              {s.skipped.toLocaleString()}{' '}
              {t(
                'entries skipped. Indexed totals may differ from disk usage.',
                '个项目已跳过。索引统计可能与磁盘用量不同。',
              )}
            </p>
          )}
          <div className="map-row">
            <article className="panel home-map">
              <div className="subhead">
                <h2>{t('Space map', '空间分布')}</h2>
                <span className="subnote">
                  {format(s.bytes)} {t('indexed', '已索引')}
                </span>
                <div className="spacer" />
                <button className="small-link" onClick={() => go('analyzer')}>
                  {t('Explore', '详细分析')}
                  <Maximize2 size={14} />
                </button>
              </div>
              <TileMap
                ui={ui}
                entries={items}
                total={s.bytes}
                onPick={(item) =>
                  item.dir
                    ? navigate('analyzer', { trail: [item.path] })
                    : navigate('explorer', { search: item.path })
                }
              />
            </article>
            <article className="panel distribution">
              <div className="subhead">
                <h2>{t('File types', '文件类型')}</h2>
                <div className="spacer" />
                <button
                  className="btn icon"
                  aria-label={t('All file types', '所有文件类型')}
                  onClick={() => navigate('analyzer', { kind: 'types' })}
                >
                  <ArrowUpRight />
                </button>
              </div>
              <TypeList ui={ui} compact />
            </article>
          </div>
          <div className="insights panel">
            {shortcuts.map(([key, Icon, text, value]) => (
              <button key={key} onClick={() => go(key)}>
                <span className={'quick-icon ' + key}>
                  <Icon />
                </span>
                <div>
                  <span>{text}</span>
                  <strong>{value}</strong>
                </div>
                <ChevronRight />
              </button>
            ))}
            <button onClick={() => go('history')} className="spark">
              <div>
                <span>{t('Storage trend', '空间趋势')}</span>
                <Trends ui={ui} />
              </div>
              <ChevronRight />
            </button>
          </div>
          <div className="activity-list">
            <div className="subhead">
              <h2>{t('Recent activity', '最近操作')}</h2>
              <div className="spacer" />
              <button className="small-link" onClick={() => go('tasks')}>
                {t('View all', '查看全部')}
                <ChevronRight size={15} />
              </button>
            </div>
            {ui.logs.slice(0, 3).map((l, i) => (
              <div key={i}>
                <History size={15} />
                {l.task === 'scan'
                  ? t('Disk scan', '磁盘扫描')
                  : l.task === 'duplicates'
                    ? t('Duplicate search', '查找重复文件')
                    : l.task}{' '}
                · {ui.mask(l.root)}
                <span>
                  {l.state === 'done'
                    ? t('Completed', '已完成')
                    : l.state === 'running'
                      ? t('Started', '开始')
                      : l.state === 'cancelled'
                        ? t('Cancelled', '已取消')
                        : t('Failed', '失败')}
                </span>
                <div className="spacer" />
                {ui.date(l.at)}
              </div>
            ))}
          </div>
        </>
      )}
    </section>
  )
}
