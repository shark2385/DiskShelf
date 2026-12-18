// Imported only by Vite --mode demo. No Tauri calls, filesystem access or network.
import type { Api, Entry, Snapshot, Status, Log, PlanItem, Volume } from './model'
const G = 1e9,
  now = Math.floor(Date.now() / 1000)
const win = 'C:\\',
  data = 'D:\\',
  temp = win + 'Users\\Demo\\AppData\\Local\\Temp',
  folder = win + 'Studio'
const volumes: Volume[] = [
  { root: win, label: 'Windows', total: 512 * G, free: 153.6 * G, fs: 'NTFS' },
  { root: data, label: 'Workspace', total: 2000 * G, free: 1347 * G, fs: 'NTFS' },
]
const groups: [string, string, string, number, number, string[]][] = [
  [
    'Videos',
    'video',
    'mp4',
    112.8,
    34,
    ['Pacific Coast', 'Field recordings', 'Studio reels', 'Launch footage', 'Behind the scenes'],
  ],
  [
    'Pictures',
    'image',
    'jpg',
    68.4,
    330,
    ['Iceland', 'Field trip', 'Night sky', 'Camera roll', 'Tokyo'],
  ],
  [
    'Backups',
    'archive',
    'zip',
    49.2,
    18,
    ['Design review', 'Spring archive', 'Client files', 'Exports'],
  ],
  [
    'Documents',
    'document',
    'docx',
    34.6,
    122,
    ['Project notes', 'Research', 'Specifications', 'Reports'],
  ],
  ['Music', 'audio', 'flac', 27.8, 131, ['Daylight', 'Elements', 'Echo', 'Morning tide']],
  ['Projects', 'code', 'ts', 18.6, 142, ['Vector', 'Workbench', 'Sandbox', 'Atlas']],
  ['Design', 'design', 'psd', 13.8, 25, ['Identity', 'Poster', 'Illustrations', 'Layouts']],
  ['Downloads', 'installer', 'msi', 10.2, 10, ['Tools', 'Editor', 'Desktop']],
  ['Books', 'book', 'epub', 6.8, 20, ['Typography', 'Illustration', 'Library']],
  ['Reports', 'pdf', 'pdf', 5.2, 18, ['Q3', 'Quarterly', 'Drafts']],
  ['Local', 'other', 'tmp', 4.6, 12, ['cache', 'install']],
  ['Fonts', 'font', 'ttf', 2.2, 32, ['Studio', 'Mono']],
  ['Tables', 'sheet', 'xlsx', 1.9, 18, ['Accounts', 'Inventory']],
  ['Decks', 'slides', 'pptx', 1.3, 7, ['Presentations', 'Prototypes']],
  ['Resources', 'other', 'bin', 0.85, 23, ['bundle']],
  ['Tools', 'executable', 'exe', 0.15, 7, ['utilities']],
]
const datasets = new Map<string, Entry[]>()
const snapshots = new Map<string, Snapshot[]>()
const child = (p: string, f: string) => p + (p.endsWith('\\') ? '' : '\\') + f
function generate(root: string) {
  const entries: Entry[] = []
  const subset = root === temp ? [groups[10]] : groups
  const factor = root === data ? 653 / 358.4 : root === folder ? 0.22 : 1
  const tally: Record<string, { kind: string; files: number; bytes: number }> = {}
  for (const [index, [name, kind, ext, gb, count, names]] of subset.entries()) {
    const path = ext === 'tmp' && (root === win || root === temp) ? temp : child(root, name),
      modified = now - 86400 * (index + 9),
      created = modified - 604800
    const bytes = Math.round(gb * G * factor)
    const files: Entry[] = []
    let left = bytes
    for (let i = 0; i < count; i++) {
      const n =
        i === count - 1
          ? left
          : Math.floor((bytes / count) * (i < 2 ? 1 : 0.65 + (0.7 * ((i * 37) % 101)) / 101))
      left -= n
      const fname = names[i % names.length] + ' ' + String(i + 1).padStart(3, '0') + '.' + ext
      files.push({
        path: child(path, fname),
        name: fname,
        kind,
        bytes: n,
        allocated: n,
        modified: modified - i * 12000,
        created: created - i * 12000,
        files: 0,
        dirs: 0,
        dir: false,
      })
    }
    const b = (tally[kind] ??= { kind, bytes: 0, files: 0 })
    b.files += count
    b.bytes += bytes
    if (path !== root)
      entries.push({
        path,
        name: path === temp ? 'Temp' : name,
        kind: 'folder',
        dir: true,
        bytes,
        allocated: bytes,
        modified,
        created,
        files: count,
        dirs: 0,
      })
    entries.push(...files)
  }
  const types = Object.values(tally).sort((a, b) => b.bytes - a.bytes)
  entries.push({
    name: 'Old exports',
    path: child(root, 'Old exports'),
    bytes: 0,
    allocated: 0,
    dir: true,
    kind: 'folder',
    modified: now - 99444,
    created: now - 199444,
    files: 0,
    dirs: 0,
  })
  datasets.set(root, entries)
  const at = now - 120,
    bytes = types.reduce((acc, b) => acc + b.bytes, 0),
    v = volumes.find((v) => v.root === root)
  const current = {
    root,
    at,
    bytes,
    files: entries.filter((e) => !e.dir).length,
    dirs: entries.filter((e) => e.dir).length,
    skipped: 0,
    allocated: bytes,
    types,
    total: v?.total,
    free: v?.free,
  }
  snapshots.set(
    root,
    Array.from({ length: root === temp || root === folder ? 1 : 31 }, (_, i) => {
      const delta = i ? 0.996 - i * 0.005 + Math.sin(i) * 0.016 + Math.sin(i * 5) * 0.01 : 1
      const used = Math.round(bytes * delta)
      return {
        ...current,
        at: at - i * 86400,
        bytes: used,
        allocated: used,
        free: v ? v.total - used : undefined,
        types: types.map((b) => ({ ...b, bytes: Math.round(b.bytes * delta) })),
      }
    }),
  )
}
generate(win)
generate(data)
const logs: Log[] = [
  { at: now - 120, root: win, task: 'scan', state: 'done' },
  { at: now - 2700, root: data, task: 'duplicates', state: 'done' },
  { at: now - 7220, root: data, task: 'scan', state: 'done' },
]
let status: Status = {
  state: 'idle',
  task: '',
  root: '',
  error: '',
  progress: { bytes: 0, files: 0, dirs: 0, skipped: 0 },
}
let progress = 0
const clash = () => new Error('Web UI Preview · Demo Data')
function simulate() {
  if (status.state !== 'running') return
  progress++
  status.progress = { files: progress * 47, dirs: progress, bytes: progress * 11 * G, skipped: 0 }
  if (progress >= 14) {
    if (!datasets.has(status.root)) generate(status.root)
    status.state = 'done'
    logs.unshift({
      root: status.root,
      task: status.task,
      at: Math.floor(Date.now() / 1000),
      state: 'done',
    })
  } else setTimeout(simulate, 150)
}
export const fixture: Api = {
  async volumes() {
    return volumes
  },
  async history(root) {
    return snapshots.get(root) ?? []
  },
  async choose_folder() {
    return chooseSample()
  },
  async temp_folder() {
    return temp
  },
  async status() {
    return structuredClone(status)
  },
  async logs() {
    return [...logs]
  },
  async start(root, task) {
    progress = 0
    status = { ...status, task, root, state: 'running' }
    simulate()
  },
  async control(action) {
    status.state = action === 'pause' ? 'paused' : action === 'resume' ? 'running' : 'cancelled'
    if (action === 'resume') simulate()
  },
  async query(q) {
    const items = (datasets.get(q.root) ?? []).filter(
      (e) =>
        (!q.extension || (!e.dir && e.name.toLowerCase().endsWith('.' + q.extension.toLowerCase()))) &&
        (!q.parent || e.path === child(q.parent, e.name) || (q.parent === win && e.path === temp)) &&
        (!q.prefix || e.path.startsWith(q.prefix)) &&
        (!q.search || e.path.toLowerCase().includes(q.search.toLowerCase())) &&
        (!q.kind ||
          (q.kind === 'file'
            ? !e.dir
            : q.kind === 'empty'
              ? e.dir && e.files + e.dirs === 0
              : q.kind === e.kind)) &&
        e.bytes >= q.min &&
        (!q.max || e.bytes <= q.max) &&
        (!q.before || e.modified < q.before) &&
        (!q.after || e.modified > q.after),
    )
    const key = q.sort as keyof Entry
    items.sort((a, b) => (a[key] === b[key] ? 0 : a[key]! > b[key]! ? 1 : -1) * (q.desc ? -1 : 1))
    return {
      items: items.slice(q.offset, q.offset + q.limit),
      total: items.length,
      bytes: items.reduce((sum, e) => sum + (e.dir ? 0 : e.bytes), 0),
    }
  },
  async duplicates(root) {
    const files = (datasets.get(root) ?? []).filter((e) => !e.dir)
    return ['video', 'archive', 'image', 'audio']
      .map((kind, i) => {
        const items = files.filter((e) => e.kind === kind).slice(0, 2)
        return {
          hash: ['35bd8e73', '1f80a11b', '193cd7a4', '75c261be'][i].repeat(8),
          items,
          savings: items[0]?.bytes || 0,
        }
      })
      .filter((d) => d.items.length > 1)
  },
  async plan({ root, mode, target, group, offset, limit, paths }) {
    const p = JSON.parse(localStorage.getItem('settings') || '{}').protected || []
    const files = (datasets.get(root) ?? []).filter(
      (e) =>
        !e.dir &&
        (!paths.length || paths.includes(e.path)) &&
        (mode !== 'cleanup' || paths.length || e.path.startsWith(temp)),
    )
    files.sort((a, b) => b.bytes - a.bytes)
    const items: PlanItem[] = files.slice(offset, offset + limit).map((e) => {
      const outside = mode === 'cleanup' && !e.path.startsWith(temp),
        blocked = outside || p.some((s: string) => e.path === s || e.path.startsWith(s + '\\')),
        dt = new Date(e.modified * 1000).toISOString()
      const dir = {
        type: e.kind,
        year: dt.slice(0, 4),
        month: dt.slice(0, 7),
        size: e.bytes >= G ? '1 GB+' : '<1 GB',
        extension: e.name.split('.').pop()!,
      }[group]
      return {
        path: e.path,
        bytes: e.bytes,
        risk: blocked ? 'blocked' : mode === 'cleanup' ? 'low' : 'review',
        reason: outside
          ? 'not_eligible'
          : blocked
            ? 'protected'
            : mode === 'cleanup'
              ? 'temp_expired'
              : mode,
        target:
          mode === 'cleanup'
            ? null
            : child(
                target || root,
                mode === 'migrate' ? e.path.substring(root.length) : dir + '\\' + e.name,
              ),
        recoverable: !blocked && mode !== 'cleanup',
        conflict: false,
      }
    })
    return {
      items,
      total: files.length,
      bytes: files.reduce(
        (sum, e) =>
          sum + (mode === 'cleanup' && e.path.startsWith(temp) && !p.includes(e.path) ? e.bytes : 0),
        0,
      ),
    }
  },
  async get_settings() {
    return localStorage.getItem('settings') || '{}'
  },
  async save_settings(json) {
    localStorage.setItem('settings', json)
  },
  async reveal() {
    throw clash()
  },
  async open_apps() {
    throw clash()
  },
  async export_report() {
    throw clash()
  },
  async apps() {
    return ['Field Studio', 'Graphite', 'Sound Lab', 'Ink Editor'].map((name, i) => ({
      name,
      publisher: 'Demo Studio',
      version: '2.' + i,
      location: win + 'Program Files\\' + name,
      bytes: Math.round((G * 4.7) / (i + 1)),
    }))
  },
}

// The web preview never asks for local file-system access.
async function chooseSample(): Promise<string | null> {
  return new Promise((resolve) => {
    const dialog = document.createElement('dialog')
    const cn = document.documentElement.lang === 'zh-CN'
    dialog.className = 'panel sample-picker'
    const title = document.createElement('h2')
    title.textContent = cn ? '选择演示文件夹' : 'Choose a sample folder'
    dialog.append(title)
    const note = document.createElement('p')
    note.className = 'muted'
    note.textContent = 'Web UI Preview · Demo Data'
    dialog.append(note)
    for (const path of [folder, data + 'Media', temp]) {
      const button = document.createElement('button')
      button.className = 'btn'
      button.textContent = path
      button.onclick = () => dialog.close(path)
      dialog.append(button)
    }
    const cancel = document.createElement('button')
    cancel.className = 'small-link'
    cancel.textContent = cn ? '取消' : 'Cancel'
    cancel.onclick = () => dialog.close()
    dialog.append(cancel)
    dialog.onclose = () => {
      resolve(dialog.returnValue || null)
      dialog.remove()
    }
    document.body.append(dialog)
    dialog.showModal()
  })
}
