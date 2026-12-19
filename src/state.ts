import { create } from 'zustand'
import { useEffect, useRef, useState } from 'react'
import i18next from 'i18next'
import {
  api,
  type Settings,
  type Snapshot,
  type Status,
  type UI,
  type View,
  type Volume,
  type Log,
} from './model'
import { masked, size } from './format'

const defaults: Settings = {
  lang: navigator.language.startsWith('zh') ? 'zh-CN' : 'en',
  theme: 'dark',
  privacy: false,
  threads: 4,
  unit: 'decimal',
  protected: [],
  excluded: [],
  defaultRoot: '',
}
const idle: Status = {
  task: '',
  root: '',
  state: 'idle',
  error: '',
  progress: { files: 0, dirs: 0, bytes: 0, skipped: 0 },
}
interface Navigation {
  view: View
  trail: string[]
  search: string
  kind: string
  recentAfter: number | null
  selection: string[]
  root: string
  message: string
  until: number
}
export const useNav = create<Navigation>(() => ({
  view: 'overview',
  trail: [],
  search: '',
  kind: '',
  recentAfter: null,
  selection: [],
  root: '',
  message: '',
  until: 0,
}))
export const navigate = (view: View, patch: Partial<Navigation> = {}) =>
  useNav.setState({ view, search: '', kind: '', trail: [], recentAfter: null, ...patch })
export const notify = (message: string) => useNav.setState({ message, until: Date.now() + 4100 })
const select = (selection: string[]) =>
  useNav.setState({ selection: [...new Set(selection)].slice(0, 2000) })
export function changeRoot(root: string) {
  if (useNav.getState().root !== root)
    useNav.setState({ root, trail: [], selection: [], search: '', kind: '', recentAfter: null })
}
void i18next.init({
  lng: defaults.lang,
  fallbackLng: 'en',
  resources: { en: { translation: {} }, 'zh-CN': { translation: {} } },
  initAsync: false,
  keySeparator: false,
  nsSeparator: false,
  interpolation: { escapeValue: false },
})
function translate(lang: string, en: string, cn: string) {
  if (!i18next.exists(en, { lng: 'en' })) {
    i18next.addResource('en', 'translation', en, en)
    i18next.addResource('zh-CN', 'translation', en, cn)
  }
  return i18next.t(en, { lng: lang, defaultValue: lang === 'en' ? en : cn })
}
export function useDesktop(): UI {
  const { view, root, selection } = useNav()
  const [settings, setSettings] = useState(defaults),
    [volumes, setVolumes] = useState<Volume[]>([])
  const [history, setHistory] = useState<Snapshot[]>([]),
    [status, setStatus] = useState(idle),
    [logs, setLogs] = useState<Log[]>([])
  const [revision, refresh] = useState(0)
  const [pending, setPending] = useState(false)
  const persisted = useRef(defaults)
  const writes = useRef(Promise.resolve())
  const reading = useRef(0)
  const weatherRefresh = useRef<() => Promise<void>>(async () => {})
  const alerts = useRef(new Map<string, string>())
  const loading = useRef(false)
  const generation = useRef(0)
  const t = (en: string, zh: string) => translate(settings.lang, en, zh)
  const fail = (error: unknown) =>
    notify(
      settings.privacy ? t('Request failed. Check access.', '请求失败，请检查权限。') : String(error),
    )
  async function remeasure(manual = false) {
    const seq = ++reading.current
    try {
      const next = await api.volumes()
      if (seq !== reading.current) return
      setVolumes(next)
      const activeRoot = useNav.getState().root
      const contains = (d: Volume) => activeRoot.toLowerCase().startsWith(d.root.toLowerCase())
      if (!activeRoot || (volumes.some(contains) && !next.some(contains)))
        changeRoot(next.find((d) => d.root.toLowerCase().startsWith('c:'))?.root || next[0]?.root || '')
      if (manual) notify(t('Drive list updated', '磁盘列表已刷新'))
    } catch (e) {
      if (seq === reading.current) fail(e)
    }
  }
  // A fresh closure for each action, but one stable clock for the whole app.
  useEffect(() => {
    weatherRefresh.current = remeasure
  })
  useEffect(() => {
    const tick = () => void weatherRefresh.current()
    const timer = setInterval(tick, 60000)
    const active = () => {
      if (document.visibilityState === 'visible') tick()
    }
    document.addEventListener('visibilitychange', active)
    window.addEventListener('pageshow', active)
    return () => {
      clearInterval(timer)
      document.removeEventListener('visibilitychange', active)
      window.removeEventListener('pageshow', active)
    }
  }, [])
  useEffect(() => {
    const triggered = volumes.filter((d) => d.alert)
    const reason = (d: Volume) => (d.anomaly ? 'growth' : d.depletion_alert ? 'depletion' : 'usage')
    const fresh = triggered.filter((d) => alerts.current.get(d.root) !== reason(d))
    alerts.current = new Map(triggered.map((d) => [d.root, reason(d)]))
    if (!fresh.length) return
    const warnings = [
      ['growth', t('Unusual storage growth', '空间占用异常增长')],
      ['depletion', t('Projected to fill soon', '预计即将耗尽')],
      ['usage', t('Usage threshold reached', '使用率已达预警阈值')],
    ].flatMap(([type, label]) => {
      const roots = fresh.filter((d) => reason(d) === type).map((d) => d.root)
      return roots.length ? [label + '  ' + roots.join('  ')] : []
    })
    notify(t('Disk Weather · ', '磁盘天气 · ') + warnings.join(' · '))
  }, [volumes])
  async function save(patch: Partial<Settings>) {
    // Compose against the most recent successful IPC write, even when
    // two changes are made before React has rendered the first result.
    writes.current = writes.current
      .then(async () => {
        const next = { ...persisted.current, ...patch }
        await api.save_settings(JSON.stringify(next))
        persisted.current = next
        setSettings(next)
        if (patch.warnUsed || patch.warnGiB || patch.warnDays) void weatherRefresh.current()
        if (patch.privacy) notify('')
      })
      .catch(fail)
    return writes.current
  }
  useEffect(() => {
    let stale = false
    async function init() {
      const cfg = { ...defaults, ...JSON.parse(await api.get_settings()) } as Settings
      if (stale) return
      persisted.current = cfg
      setSettings(cfg)
      const v = await api.volumes()
      if (stale) return
      setVolumes(v)
      changeRoot(
        (
          v.find((d) => d.root === cfg.defaultRoot) ||
          v.find((d) => d.root.toLowerCase().startsWith('c:')) ||
          v[0]
        )?.root || '',
      )
      setStatus(await api.status())
      if (!stale) requestAnimationFrame(() => void api.ui_ready().catch(fail))
    }
    init().catch((e) => notify(String(e)))
    return () => {
      stale = true
    }
  }, [])
  useEffect(() => {
    let stale = false
    if (root)
      api
        .history(root)
        .then((h) => {
          if (!stale) setHistory(h)
        })
        .catch((e) => {
          if (!stale) fail(e)
        })
    api
      .logs()
      .then((list) => {
        if (!stale) setLogs(list)
      })
      .catch(fail)
    if (revision > 0) void remeasure()
    return () => {
      stale = true
    }
  }, [root, revision])
  useEffect(() => {
    const media = window.matchMedia('(prefers-color-scheme:light)')
    const apply = () => {
      const theme = settings.theme === 'system' ? (media.matches ? 'light' : 'dark') : settings.theme
      document.documentElement.dataset.theme = theme
      document.documentElement.dataset.mica = String(Boolean(settings._mica))
      document.documentElement.lang = settings.lang
      void i18next.changeLanguage(settings.lang)
    }
    apply()
    media.addEventListener('change', apply)
    return () => media.removeEventListener('change', apply)
  }, [settings])
  const active = status.state === 'running' || status.state === 'paused'
  function update(next: Status) {
    setStatus(next)
    if (next.state === 'failed') fail(next.error)
    if (next.state === 'cancelled')
      notify(t('Cancelled. The previous scan is unchanged.', '已取消，保留上次扫描结果。'))
    if (!['running', 'paused', 'idle'].includes(next.state)) refresh((x) => x + 1)
  }
  useEffect(() => {
    if (!active) {
      const ticket = generation.current
      let stale = false
      const timer = window.setInterval(
        () =>
          void api
            .status()
            .then((next) => {
              if (
                !stale &&
                ticket === generation.current &&
                !loading.current &&
                JSON.stringify(next) !== JSON.stringify(status)
              )
                update(next)
            })
            .catch(() => {}),
        4000,
      )
      return () => {
        stale = true
        window.clearInterval(timer)
      }
    }
    const ticket = generation.current
    let stale = false
    const timer = window.setTimeout(
      () =>
        api
          .status()
          .then((s) => {
            if (!stale && ticket === generation.current) update(s)
          })
          .catch((e) => {
            if (stale || ticket !== generation.current) return
            fail(e)
            setStatus({ ...idle, state: 'failed' })
          }),
      350,
    )
    return () => {
      stale = true
      clearTimeout(timer)
    }
  }, [status])
  const start: UI['start'] = async (task = 'scan', path = root) => {
    if (!path || active || loading.current) return
    loading.current = true
    setPending(true)
    try {
      await api.start(path, task)
      if (task === 'scan') {
        changeRoot(path)
        useNav.setState({ selection: [], trail: [] })
      }
      update(await api.status())
    } catch (e) {
      fail(e)
    } finally {
      loading.current = false
      setPending(false)
    }
  }
  const control: UI['control'] = async (action) => {
    try {
      await api.control(action)
      const ticket = ++generation.current
      const next = await api.status()
      if (ticket === generation.current) update(next)
    } catch (e) {
      fail(e)
      setStatus((old) => ({ ...old }))
    }
  }
  const current = history[0]?.root === root ? history : []
  return {
    view,
    root,
    settings,
    save,
    volumes,
    history: current,
    snapshot: current[0],
    logs,
    status,
    busy: active || pending,
    selection,
    select,
    t,
    go: navigate,
    notify,
    control,
    start,
    remeasure,
    refreshDrives: () => remeasure(true),
    format: (bytes) => size(bytes, settings.unit === 'binary'),
    mask: (s) => (settings.privacy ? masked(s) : s),
    date: (unix) =>
      unix
        ? new Date(unix * 1000).toLocaleString(settings.lang, {
            month: 'short',
            day: 'numeric',
            year: 'numeric',
            hour: '2-digit',
            minute: '2-digit',
          })
        : '—',
  }
}
