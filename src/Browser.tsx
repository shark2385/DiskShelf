import { ExportButton } from './ExportButton'
import { SelectionActions } from './Actions'
import { useEffect, useRef, useState } from 'react'
import {
  ArrowDown,
  ArrowUp,
  ChartNoAxesColumn,
  ChevronLeft,
  ChevronRight,
  Copy,
  File,
  Folder,
  FolderOpen,
  FolderSearch,
  LayoutGrid,
  ListTree,
  Lock,
  Search,
  X,
} from 'lucide-react'
import { api, type UI, type Query, type Entry, type Page } from './model'
import { defaultQuery, kindName, types, color } from './format'
import { Breadcrumbs, TileMap, TypeList, glyph } from './Map'
import { FolderTree } from './FolderTree'
import { NoScan } from './Overview'
import { useNav } from './state'
import { links, scanFolder } from './Shell'

function localDate(seconds?: number | null) {
  if (!seconds) return ''
  const d = new Date(seconds * 1000)
  return new Date(d.getTime() - d.getTimezoneOffset() * 60000).toISOString().slice(0, 10)
}

function Inspector({ ui, e, close }: { ui: UI; e: Entry; close: () => void }) {
  const { mask, t, format, settings } = ui
  const Icon = glyph[e.kind] || File
  const protectedFile = settings.protected.includes(e.path)
  const actions: [string, () => Promise<unknown>, typeof Lock, boolean][] = [
    [t('Show in Explorer', '打开所在位置'), () => api.reveal(ui.root, e.path), FolderOpen, false],
    [
      t('Copy path', '复制路径'),
      () => navigator.clipboard.writeText(e.path).then(() => ui.notify(t('Copied', '已复制'))),
      Copy,
      settings.privacy,
    ],
    [
      protectedFile ? t('Protected', '已保护') : t('Protect item', '保护此项目'),
      () => ui.save({ protected: [...settings.protected, e.path] }),
      Lock,
      protectedFile,
    ],
  ]
  return (
    <div className="scrim file-detail" onClick={close}>
      <aside
        className="panel"
        onClick={(ev) => ev.stopPropagation()}
        role="dialog"
        aria-modal="true"
        aria-label={t('Details', '详情')}
      >
        <button className="btn icon" aria-label={t('Close', '关闭')} onClick={close} autoFocus>
          <X />
        </button>
        <Icon color={color(e.kind)} size={34} />
        <h2>{mask(e.name)}</h2>
        <p>{mask(e.path)}</p>
        <dl>
          {[
            [t('Type', '类型'), kindName(e.kind, t)],
            [t('Logical size', '逻辑大小'), format(e.bytes)],
            [
              t('Size on disk', '占用空间'),
              e.allocated === null ? t('Unknown', '未知') : format(e.allocated),
            ],
            [
              t('Share of scan', '索引占比'),
              ui.snapshot?.bytes ? ((100 * e.bytes) / ui.snapshot.bytes).toFixed(2) + '%' : '—',
            ],
            [t('Modified', '修改时间'), ui.date(e.modified)],
            [t('Created', '创建时间'), ui.date(e.created)],
            ...(e.dir
              ? [
                  [t('Files', '文件'), e.files.toLocaleString()],
                  [t('Subfolders', '子文件夹'), e.dirs.toLocaleString()],
                ]
              : []),
          ].map(([k, v]) => (
            <div key={k}>
              <dt>{k}</dt>
              <dd>{v}</dd>
            </div>
          ))}
        </dl>
        {actions.map(([name, fn, I, disabled]) => (
          <button
            className="btn"
            disabled={disabled}
            key={name}
            onClick={() =>
              fn().catch((err) =>
                ui.notify(settings.privacy ? t('Action unavailable', '操作不可用') : String(err)),
              )
            }
          >
            <I />
            {name}
          </button>
        ))}
      </aside>
    </div>
  )
}
export function Browser({ ui }: { ui: UI }) {
  const { view, t, root, snapshot: s, settings, format, selection } = ui
  const { kind, search, trail, recentAfter } = useNav()
  const analyzer = view === 'analyzer',
    large = view === 'large',
    empty = view === 'empty'
  const [tab, setTab] = useState(analyzer ? (kind === 'types' ? 'types' : 'map') : 'tree')
  const [text, write] = useState(search)
  const [filter, setFilter] = useState<Partial<Query>>({
    kind: kind === 'types' ? '' : kind,
    min: large ? 100000000 : 0,
    after: large ? recentAfter : null,
  })
  const [extension, ext] = useState('')
  const [offset, setOffset] = useState(0),
    [page, showPage] = useState<Page>()
  const [pending, loading] = useState(false),
    [error, fail] = useState('')
  const [detail, inspect] = useState<Entry>()
  const [scroll, setScroll] = useState(0)
  const scroller = useRef<HTMLDivElement>(null)
  const sep = root.startsWith('/') ? '/' : '\\'
  const parent = trail.at(-1) || root
  const recursive = large || empty || !!search || !!filter.kind || (tab === 'tree' && !!extension)
  const siblings = !recursive || (tab === 'map' && filter.kind === 'folder')
  const limit = tab === 'map' ? 500 : 200
  const edit = (p: Partial<Query>) => {
    setFilter({ ...filter, ...p })
    setOffset(0)
  }
  const mask = ui.mask
  useEffect(() => {
    const timer = setTimeout(() => {
      useNav.setState({ search: text.trim() })
    }, 220)
    return () => clearTimeout(timer)
  }, [text])
  useEffect(() => {
    write(search)
    setOffset(0)
  }, [search])
  useEffect(() => {
    setOffset(0)
    inspect(undefined)
  }, [tab, root, trail])
  useEffect(() => {
    function escape(e: KeyboardEvent) {
      if (e.key === 'Escape') inspect(undefined)
    }
    window.addEventListener('keydown', escape)
    return () => window.removeEventListener('keydown', escape)
  }, [])
  useEffect(() => {
    if (!s || tab === 'types') return
    let stale = false
    const q = {
      ...defaultQuery(root),
      ...filter,
      ...(tab === 'map' && { sort: 'bytes', desc: true }),
      parent: siblings ? parent : null,
      kind: empty ? 'empty' : filter.kind || (large || (tab === 'map' && recursive) ? 'file' : ''),
      prefix: (tab === 'tree' && filter.prefix) || (!siblings && parent !== root ? parent + sep : null),
      search,
      offset: tab === 'map' ? 0 : offset,
      limit,
      extension: tab === 'map' ? '' : extension.trim().replace(/^\./, ''),
    }
    loading(true)
    fail('')
    api
      .query(q)
      .then((p) => {
        if (stale) return
        showPage(p)
        setScroll(0)
        scroller.current?.scrollTo(0, 0)
      })
      .catch((e) => {
        if (!stale) {
          fail(settings.privacy ? t('Query failed', '查询失败') : String(e))
          showPage(undefined)
        }
      })
      .finally(() => {
        if (!stale) loading(false)
      })
    return () => {
      stale = true
    }
  }, [s, tab, search, offset, filter, parent, extension, root])
  const open = (e: Entry) => {
    if (e.dir && !empty) {
      const parts = e.path
        .slice(root.length)
        .split(/[\\/]+/)
        .filter(Boolean)
      const paths = parts.map(
        (_, i) => root + (root.endsWith(sep) ? '' : sep) + parts.slice(0, i + 1).join(sep),
      )
      write('')
      edit({ kind: '' })
      ext('')
      useNav.setState({ trail: paths, search: '' })
    } else inspect(e)
  }
  const title = links.find((l) => l[0] === view)!
  const all = page?.items || []
  const start = Math.max(0, Math.floor(scroll / 48) - 4)
  const columns = [
    ['name', t('Name', '名称')],
    ['kind', t('Type', '类型')],
    ['bytes', t('Size', '大小')],
    ['modified', t('Modified', '修改时间')],
  ]
  return (
    <section className="browser">
      <div className="page-head">
        <h1>{t(title[2], title[3])}</h1>
        <div className="actions">
          {s && <ExportButton ui={ui} />}
          <button className="btn" onClick={() => scanFolder(ui)} disabled={ui.busy}>
            <FolderSearch />
            {t('Scan folder', '扫描文件夹')}
          </button>
        </div>
      </div>
      {!s ? (
        <NoScan ui={ui} />
      ) : (
        <>
          {analyzer && (
            <div className="scope-row">
              <div className="switcher">
                {(
                  [
                    ['map', LayoutGrid, t('Treemap', '矩形树图')],
                    ['tree', ListTree, t('Folder tree', '目录树')],
                    ['types', ChartNoAxesColumn, t('File types', '文件类型')],
                  ] as const
                ).map(([id, I, title]) => (
                  <button key={id} aria-pressed={id === tab} onClick={() => setTab(id)}>
                    <I size={15} />
                    {title}
                  </button>
                ))}
              </div>
              <span>
                {s.files.toLocaleString()} {t('files', '个文件')} · {format(s.bytes)}{' '}
                {t('indexed', '已索引')}
              </span>
            </div>
          )}
          {empty && (
            <p className="muted">
              {t(
                'Empty directories save little space and may be needed by an app.',
                '空文件夹通常不占明显空间，应用可能仍需要它们。',
              )}
            </p>
          )}
          {tab === 'types' ? (
            <div className="panel alltypes">
              <h2>{t('File types across this scan', '本次扫描的文件类型')}</h2>
              <TypeList ui={ui} />
            </div>
          ) : (
            <>
              <div className="filter-row">
                {!large && !empty && <Breadcrumbs ui={ui} />}
                <label className="quick-search">
                  <Search size={15} />
                  <input
                    type={settings.privacy ? 'password' : 'search'}
                    id="file-search"
                    placeholder={t('Search path…', '搜索路径…')}
                    value={text}
                    onChange={(e) => write(e.target.value)}
                  />
                </label>
                {!empty && (
                  <select
                    aria-label={t('File type', '文件类型')}
                    value={filter.kind || ''}
                    onChange={(e) => edit({ kind: e.target.value })}
                  >
                    <option value="">{t('All types', '全部类型')}</option>
                    {types
                      .filter((x) => !large || x !== 'folder')
                      .map((x) => (
                        <option value={x} key={x}>
                          {kindName(x, t)}
                        </option>
                      ))}
                  </select>
                )}
                {!empty && tab === 'tree' && (
                  <input
                    className="short"
                    aria-label={t('Extension', '扩展名')}
                    placeholder={t('Extension', '扩展名')}
                    value={extension}
                    onChange={(e) => {
                      ext(e.target.value)
                      setOffset(0)
                    }}
                  />
                )}
                {large && (
                  <select
                    aria-label={t('Size range', '大小范围')}
                    value={filter.min}
                    onChange={(e) => edit({ min: +e.target.value, max: null })}
                  >
                    {[100, 500, 1000, 5000, 10000].map((n) => (
                      <option key={n} value={n * 1e6}>
                        ≥ {n >= 1000 ? n / 1000 + ' GB' : n + ' MB'}
                      </option>
                    ))}
                    <option value={0}>{t('All sizes', '全部大小')}</option>
                    {![0, 1e8, 5e8, 1e9, 5e9, 1e10].includes(filter.min || 0) && (
                      <option value={filter.min}>{t('Custom', '自定义')}</option>
                    )}
                  </select>
                )}
              </div>
              {large && (
                <div className="filter-row extra">
                  <span>{t('Size (MB)', '大小 (MB)')}</span>
                  <input
                    aria-label="Min MB"
                    type="number"
                    min={0}
                    value={(filter.min || 0) / 1e6}
                    onChange={(e) => edit({ min: Math.max(0, Math.round(+e.target.value * 1e6)) })}
                  />
                  –
                  <input
                    aria-label="Max MB"
                    type="number"
                    min={0}
                    placeholder="∞"
                    value={filter.max ? filter.max / 1e6 : ''}
                    onChange={(e) =>
                      edit({ max: Math.max(0, Math.round(+e.target.value * 1e6)) || null })
                    }
                  />
                  <span>{t('Modified since', '修改自')}</span>
                  <input
                    type="date"
                    min="1970-01-01"
                    aria-label={t('Modified since', '修改自')}
                    value={localDate(filter.after)}
                    onChange={(e) =>
                      edit({
                        after: e.target.value
                          ? Math.max(0, Date.parse(e.target.value + 'T00:00:00') / 1000)
                          : null,
                      })
                    }
                  />
                  {filter.after != null && (
                    <button
                      className="btn icon"
                      aria-label={t('Clear start date', '清除起始日期')}
                      onClick={() => edit({ after: null })}
                    >
                      <X size={13} />
                    </button>
                  )}
                  <span>{t('Through', '至')}</span>
                  <input
                    type="date"
                    aria-label={t('Modified through', '修改截至')}
                    min="1970-01-01"
                    value={localDate(filter.before)}
                    onChange={(e) =>
                      edit({
                        before: e.target.value
                          ? Math.max(0, Date.parse(e.target.value + 'T23:59:59') / 1000)
                          : null,
                      })
                    }
                  />
                  <input
                    aria-label={t('Folder prefix', '目录前缀')}
                    type={settings.privacy ? 'password' : 'text'}
                    placeholder={t('Directory prefix', '目录前缀')}
                    onChange={(e) => edit({ prefix: e.target.value || null })}
                  />
                </div>
              )}
              {selection.length > 0 && (
                <div className="selection-row">
                  {selection.length} {t('selected', '已选')}
                  <div className="spacer" />
                  <SelectionActions ui={ui} empty={empty} />
                  {!empty &&
                    (['organizer', 'migration', 'cleanup'] as const).map((v) => {
                      const l = links.find((l) => l[0] === v)!
                      return (
                        <button key={v} className="btn" onClick={() => ui.go(v)}>
                          {t(l[2], l[3])}
                        </button>
                      )
                    })}
                  <button
                    className="btn icon"
                    aria-label={t('Clear selection', '清空选择')}
                    onClick={() => ui.select([])}
                  >
                    <X />
                  </button>
                </div>
              )}
              {error && <div className="warn">{error}</div>}
              <div className="browser-columns">
                {tab === 'tree' && !empty && !large && (
                  <FolderTree
                    ui={ui}
                    open={(trail) => {
                      write('')
                      ext('')
                      edit({ kind: '' })
                      useNav.setState({ trail, search: '' })
                    }}
                  />
                )}
                <div className={'browser-data panel ' + (pending ? 'loading' : '')}>
                  {tab === 'map' ? (
                    <TileMap
                      ui={ui}
                      entries={all}
                      onPick={open}
                      total={page?.map_bytes}
                      onRemaining={() => setTab('tree')}
                    />
                  ) : (
                    <>
                      <div className="file-grid table-head">
                        <div />
                        {columns.map(([key, label]) => (
                          <button
                            key={key}
                            onClick={() =>
                              edit({
                                sort: key,
                                desc:
                                  (filter.sort || 'bytes') === key
                                    ? !(filter.desc ?? true)
                                    : key === 'bytes',
                              })
                            }
                          >
                            {label}
                            {(filter.sort || 'bytes') === key &&
                              ((filter.desc ?? true) ? <ArrowDown size={13} /> : <ArrowUp size={13} />)}
                          </button>
                        ))}
                        <div />
                      </div>
                      <div
                        ref={scroller}
                        className="file-scroll"
                        onScroll={(e) => setScroll(e.currentTarget.scrollTop)}
                      >
                        {!all.length && !pending && (
                          <div className="no-data">{t('No matching items', '没有匹配项目')}</div>
                        )}
                        <div style={{ height: all.length * 48, position: 'relative' }}>
                          {all.slice(start, start + 60).map((e, i) => {
                            const Icon = e.dir ? Folder : glyph[e.kind] || File
                            return (
                              <div
                                key={e.path}
                                className="file-grid file-row"
                                style={{ top: (i + start) * 48 }}
                              >
                                {e.dir && !empty ? (
                                  <div />
                                ) : (
                                  <input
                                    type="checkbox"
                                    aria-label={t('Select ', '选择 ') + mask(e.name)}
                                    checked={selection.includes(e.path)}
                                    onChange={(ev) =>
                                      ui.select(
                                        ev.target.checked
                                          ? [...selection, e.path]
                                          : selection.filter((x) => x !== e.path),
                                      )
                                    }
                                  />
                                )}
                                <button onClick={() => open(e)} title={mask(e.path)}>
                                  <Icon size={18} color={color(e.kind)} />
                                  <div>
                                    {mask(e.name)}
                                    {recursive && <small>{mask(e.path)}</small>}
                                  </div>
                                </button>
                                <span>{kindName(e.kind, t)}</span>
                                <b>{format(e.bytes)}</b>
                                <span>{ui.date(e.modified)}</span>
                                <button
                                  className="btn icon"
                                  title={t('Details', '详情')}
                                  aria-label={t('Details', '详情')}
                                  onClick={() => inspect(e)}
                                >
                                  <ChevronRight />
                                </button>
                              </div>
                            )
                          })}
                        </div>
                      </div>
                    </>
                  )}
                </div>
              </div>
              <div className="paginator">
                <span>
                  {(page?.total || 0).toLocaleString()} {t('items', '个项目')}
                  {s.skipped > 0 ? ' · ' + s.skipped + ' ' + t('skipped', '已跳过') : ''}
                </span>
                <div className="spacer" />
                {tab !== 'map' && (page?.total || 0) > limit && (
                  <>
                    <button
                      className="btn icon"
                      disabled={!offset}
                      aria-label="Previous"
                      onClick={() => setOffset(offset - limit)}
                    >
                      <ChevronLeft />
                    </button>
                    {offset + 1}–{offset + all.length}
                    <button
                      aria-label="Next"
                      className="btn icon"
                      disabled={offset + limit >= (page?.total || 0)}
                      onClick={() => setOffset(offset + limit)}
                    >
                      <ChevronRight />
                    </button>
                  </>
                )}
              </div>
            </>
          )}
        </>
      )}
      {detail && <Inspector ui={ui} e={detail} close={() => inspect(undefined)} />}
    </section>
  )
}
