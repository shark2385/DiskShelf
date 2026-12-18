import { useEffect, useRef, useState, type ReactNode } from 'react'
import { getCurrentWindow } from '@tauri-apps/api/window'
import {
  Activity,
  AppWindow,
  ArrowRight,
  ChevronRight,
  Clock3,
  Copy,
  Eye,
  EyeOff,
  FileStack,
  FolderInput,
  FolderOpen,
  FolderSearch,
  FolderTree,
  HardDrive,
  History,
  LayoutDashboard,
  LayoutGrid,
  ListChecks,
  Minus,
  PanelLeft,
  Pause,
  Play,
  RefreshCw,
  Scan,
  Search,
  Settings2,
  ShieldCheck,
  Square,
  Trash2,
  Undo2,
  X,
  type LucideIcon,
} from 'lucide-react'
import { api, type UI, type View } from './model'
import { changeRoot, navigate, useNav } from './state'
import { leaf } from './format'

export const links: [View, LucideIcon, string, string][] = [
  ['overview', LayoutDashboard, 'Overview', '总览'],
  ['analyzer', LayoutGrid, 'Disk analyzer', '磁盘分析'],
  ['explorer', FolderOpen, 'File explorer', '文件浏览'],
  ['large', FileStack, 'Large files', '大文件'],
  ['duplicates', Copy, 'Duplicates', '重复文件'],
  ['empty', FolderSearch, 'Empty folders', '空文件夹'],
  ['organizer', FolderTree, 'Smart organizer', '智能整理'],
  ['cleanup', Trash2, 'Safe cleanup', '安全清理'],
  ['migration', FolderInput, 'File migration', '文件迁移'],
  ['recovery', Undo2, 'Recovery center', '恢复中心'],
  ['apps', AppWindow, 'App storage', '应用空间'],
  ['history', History, 'Disk history', '磁盘历史'],
  ['tasks', ListChecks, 'Task center', '任务中心'],
  ['settings', Settings2, 'Settings', '设置'],
]
export async function scanFolder(ui: UI) {
  if (ui.busy) return
  try {
    const folder = await api.choose_folder()
    if (folder) {
      await ui.start('scan', folder)
      if (useNav.getState().root === folder) ui.go('overview')
    }
  } catch (e) {
    ui.notify(ui.settings.privacy ? ui.t('Folder unavailable', '目录不可用') : String(e))
  }
}
function Controls({ ui }: { ui: UI }) {
  const { t } = ui
  const actions: [LucideIcon, string, () => Promise<void>][] = [
    [X, t('Close', '关闭'), () => getCurrentWindow().close()],
    [Minus, t('Minimize', '最小化'), () => getCurrentWindow().minimize()],
    [Square, t('Maximize or restore', '最大化或还原'), () => getCurrentWindow().toggleMaximize()],
  ]
  return (
    <div className="lights" data-tauri-drag-region>
      {actions.map(([Icon, label, fn]) => (
        <button
          key={label}
          title={label}
          aria-label={label}
          onClick={() => fn().catch((e) => ui.notify(String(e)))}
        >
          <Icon size={9} />
        </button>
      ))}
    </div>
  )
}
function Palette({ ui, close }: { ui: UI; close: () => void }) {
  const [text, setText] = useState(''),
    [at, choose] = useState(0)
  const { t } = ui
  const list = links
    .filter(([, , a, b]) => (a + b).toLowerCase().includes(text.toLowerCase()))
    .map(([key, icon, en, zh]) => ({ icon, label: t(en, zh), action: () => ui.go(key) }))
  if (!text && !ui.busy)
    list.unshift({
      icon: Scan,
      label: t('Scan folder', '扫描文件夹'),
      action: () => void scanFolder(ui),
    })
  if (text && ui.snapshot)
    list.unshift({
      icon: FolderSearch,
      label: t('Search files', '搜索文件') + ' · ' + ui.mask(text),
      action: () => navigate('explorer', { search: text }),
    })
  const run = (i: number) => {
    if (list[i]) {
      close()
      list[i].action()
    }
  }
  return (
    <div className="scrim" onClick={close}>
      <div
        className="palette panel"
        role="dialog"
        aria-modal="true"
        aria-label={t('Command palette', '命令面板')}
        onClick={(e) => e.stopPropagation()}
      >
        <div>
          <Search />
          <input
            autoFocus
            type={ui.settings.privacy ? 'password' : 'search'}
            value={text}
            placeholder={t('Find files or jump to a tool…', '搜索文件或跳转至工具…')}
            onChange={(e) => {
              setText(e.target.value)
              choose(0)
            }}
            onKeyDown={(e) => {
              if (e.key === 'Enter') run(at)
              if (['ArrowDown', 'ArrowUp'].includes(e.key)) {
                e.preventDefault()
                const n = Math.min(list.length - 1, Math.max(0, at + (e.key === 'ArrowDown' ? 1 : -1)))
                choose(n)
                document.getElementById('cmd' + n)?.scrollIntoView({ block: 'nearest' })
              }
            }}
          />
          <button className="btn icon" onClick={close} aria-label={t('Close', '关闭')}>
            <X />
          </button>
        </div>
        <section>
          {list.map(({ icon: Icon, label }, i) => (
            <button
              id={'cmd' + i}
              key={label}
              className={at === i ? 'active' : ''}
              onClick={() => run(i)}
            >
              <Icon />
              {label}
              {at === i && <ArrowRight />}
            </button>
          ))}
        </section>
      </div>
    </div>
  )
}
export function Shell({ ui, children }: { ui: UI; children: ReactNode }) {
  const { t, view, root, volumes, settings, go, busy, status, save, format } = ui
  const [collapsed, collapse] = useState(false),
    [palette, show] = useState(false)
  const { message, until } = useNav()
  const content = useRef<HTMLElement>(null)
  const active = links.find(([key]) => key === view)!
  const currentVolume = volumes.find((d) => d.root === root)
  useEffect(() => {
    content.current?.scrollTo(0, 0)
  }, [view, root])
  useEffect(() => {
    if (!message) return
    const timer = setTimeout(() => useNav.setState({ message: '' }), Math.max(0, until - Date.now()))
    return () => clearTimeout(timer)
  }, [message, until])
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') show(false)
      if (!e.ctrlKey || e.altKey) return
      const k = e.key.toLowerCase()
      if (k === 'k') show((v) => !v)
      else if (k === ',') go('settings')
      else if (k === 'o') void scanFolder(ui)
      else if (k === 'p' && e.shiftKey) void save({ privacy: !settings.privacy })
      else if (k === 'f') {
        show(false)
        go('explorer')
        setTimeout(() => document.getElementById('file-search')?.focus(), 60)
      } else return
      e.preventDefault()
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [ui])
  const nav = (a: number, b: number) =>
    links.slice(a, b).map(([key, Icon, en, cn]) => (
      <button
        key={key}
        data-nav={key}
        className={view === key ? 'active' : ''}
        title={t(en, cn)}
        aria-label={t(en, cn)}
        aria-current={view === key ? 'page' : undefined}
        onClick={() => go(key)}
      >
        <Icon />
        <span>{t(en, cn)}</span>
        {['organizer', 'cleanup', 'migration', 'recovery'].includes(key) && (
          <small className="preview-tag">{t('Preview', '预览')}</small>
        )}
        {key === 'tasks' && busy && <span className="dot" />}
      </button>
    ))
  return (
    <div className={'desktop ' + (collapsed ? 'folded' : '')}>
      <aside className="rail">
        <Controls ui={ui} />
        <div className="wordmark" data-tauri-drag-region>
          <img src="/brand.svg" alt="" />
          <span>DiskShelf</span>
        </div>
        <nav>
          <div className="eyebrow">{t('Workspace', '工作区')}</div>
          {nav(0, 6)}
          <div className="eyebrow">{t('Manage', '管理')}</div>
          {nav(6, 12)}
          <div className="eyebrow">{t('Drives', '磁盘')}</div>
          {volumes.map((v) => (
            <button
              key={v.root}
              disabled={busy}
              className={'drive ' + (root === v.root ? 'current' : '')}
              title={ui.mask(v.label) + ' ' + v.root}
              onClick={() => {
                changeRoot(v.root)
                go('overview')
              }}
            >
              <HardDrive />
              <span>
                {ui.mask(v.label || t('Local disk', '本地磁盘'))} ({leaf(v.root)})
                <em>
                  <i style={{ width: (v.total ? 100 - (v.free * 100) / v.total : 0) + '%' }} />
                </em>
              </span>
            </button>
          ))}
        </nav>
        <div className="rail-foot">{nav(12, 14)}</div>
      </aside>
      <header data-tauri-drag-region>
        <button
          className="btn icon"
          onClick={() => collapse(!collapsed)}
          title={t('Toggle sidebar', '切换侧栏')}
          aria-label={t('Toggle sidebar', '切换侧栏')}
        >
          <PanelLeft />
        </button>
        <span className="divider" />
        <span className="top-crumb" data-tauri-drag-region>
          {t(active[2], active[3])}
        </span>
        {root && (
          <>
            <ChevronRight size={14} />
            <span className="location">
              {currentVolume
                ? ui.mask(currentVolume.label) + ' (' + leaf(root) + ')'
                : ui.mask(leaf(root))}
            </span>
          </>
        )}
        <div className="spacer" data-tauri-drag-region />
        <button className="top-search" onClick={() => show(true)}>
          <Search size={15} />
          <span>{t('Search files and tools', '搜索文件和工具')}</span>
          <kbd>Ctrl K</kbd>
        </button>
        <button
          aria-label={t('Privacy mode', '隐私模式')}
          className={'btn icon ' + (settings.privacy ? 'highlight' : '')}
          title={t('Privacy mode', '隐私模式')}
          onClick={() => save({ privacy: !settings.privacy })}
        >
          {settings.privacy ? <EyeOff /> : <Eye />}
        </button>
        <button
          className="btn icon"
          title={t('Task center', '任务中心')}
          aria-label={t('Task center', '任务中心')}
          onClick={() => go('tasks')}
        >
          <Activity />
        </button>
      </header>
      <main ref={content}>{children}</main>
      <footer>
        {busy ? (
          <>
            <RefreshCw className="spin" />
            <button onClick={() => go('tasks')}>
              {status.state === 'paused'
                ? t('Paused', '已暂停')
                : status.task === 'duplicates'
                  ? t('Verifying', '正在校验')
                  : t('Scanning', '正在扫描')}{' '}
              · {status.progress.files.toLocaleString()} {t('files', '个文件')} ·{' '}
              {format(status.progress.bytes)}
            </button>
            <button
              onClick={() => ui.control(status.state === 'paused' ? 'resume' : 'pause')}
              aria-label={t('Pause or resume', '暂停或继续')}
            >
              {status.state === 'paused' ? <Play /> : <Pause />}
            </button>
            <button onClick={() => ui.control('cancel')} aria-label={t('Cancel', '取消')}>
              <Square />
            </button>
          </>
        ) : (
          <>
            <i className="dot" />
            {t('Ready', '就绪')}
            <span className="divider" />
            <ShieldCheck />
            {t('Local only', '仅本地处理')}
          </>
        )}
        <div className="spacer" />
        {ui.snapshot && (
          <>
            <Clock3 />
            {t('Last scan', '最近扫描')} {ui.date(ui.snapshot.at)}
          </>
        )}
        <span className="divider" />
        v0.1.0-preview
      </footer>
      {message && (
        <button className="toast" role="status" onClick={() => useNav.setState({ message: '' })}>
          {message}
          <X size={14} />
        </button>
      )}
      {palette && <Palette ui={ui} close={() => show(false)} />}
    </div>
  )
}
