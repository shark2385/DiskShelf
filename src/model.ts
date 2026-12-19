import { invoke } from '@tauri-apps/api/core'
export type View =
  | 'overview'
  | 'analyzer'
  | 'explorer'
  | 'large'
  | 'empty'
  | 'duplicates'
  | 'organizer'
  | 'migration'
  | 'cleanup'
  | 'recovery'
  | 'history'
  | 'apps'
  | 'settings'
  | 'tasks'
export type Task = 'scan' | 'duplicates'
export type Sky = 'clear' | 'cloudy' | 'overcast' | 'rain' | 'downpour' | 'storm' | 'fog'
export interface Volume {
  at: number
  sky: Sky
  today: number | null
  since: number | null
  alert: boolean
  anomaly: boolean
  depletion_alert: boolean
  sample_days: number
  sample_hours: number
  growth: number | null
  days_left: number | null
  confidence: 'high' | 'medium' | 'low' | null
  forecast: { sky: Sky; free: number }[]
  history: { date: string; at: number; free: number; sky: Sky }[]
  recording: boolean
  root: string
  label: string
  total: number
  free: number
  fs: string
}
export interface Entry {
  path: string
  name: string
  kind: string
  dir: boolean
  bytes: number
  allocated: number | null
  modified: number
  created: number
  files: number
  dirs: number
}
export interface Bucket {
  kind: string
  bytes: number
  files: number
}
export interface Snapshot {
  total?: number | null
  free?: number | null
  root: string
  at: number
  bytes: number
  allocated: number | null
  files: number
  dirs: number
  skipped: number
  types: Bucket[]
  directories?: Bucket[]
  directory_count?: number | null
}
export interface Query {
  root: string
  parent: string | null
  search: string
  kind: string
  min: number
  max: number | null
  sort: string
  desc: boolean
  offset: number
  limit: number
  before?: number | null
  after?: number | null
  prefix?: string | null
  extension?: string
}
export interface Page {
  map_bytes: number
  bytes: number
  items: Entry[]
  total: number
}
export interface DuplicatePage {
  items: Duplicate[]
  total: number
  copies: number
  savings: number
}
export interface Duplicate {
  count: number
  hash: string
  items: Entry[]
  savings: number
}
export interface Progress {
  files: number
  dirs: number
  bytes: number
  skipped: number
}
export interface Status {
  task: string
  root: string
  state: 'idle' | 'running' | 'paused' | 'done' | 'failed' | 'cancelled'
  error: string
  progress: Progress
}
export interface Log {
  at: number
  task: string
  state: string
  root: string
}
export interface AppInfo {
  name: string
  publisher: string
  version: string
  location: string
  bytes: number | null
  installed?: string
}
export interface PlanItem {
  path: string
  target: string | null
  bytes: number
  risk: 'low' | 'medium' | 'review' | 'blocked'
  reason: string
  conflict: boolean
  recoverable: boolean
}
export interface PlanRequest {
  root: string
  mode: 'organize' | 'cleanup' | 'migrate'
  target: string | null
  group: 'type' | 'year' | 'month' | 'extension' | 'size'
  offset: number
  limit: number
  paths: string[]
}
export interface Plan {
  bytes: number
  items: PlanItem[]
  total: number
}
export interface OrganizerRule {
  name: string
  enabled: boolean
  source: string
  extensions: string
  min: number
  max: number
  days: number
  exclude: string
  destination: string
}
export interface Settings {
  rules?: OrganizerRule[]
  weatherMotion?: boolean
  warnUsed?: number
  warnGiB?: number
  warnDays?: number
  rule?: { folder: string; ext: string }
  lang: 'en' | 'zh-CN'
  theme: 'dark' | 'light' | 'system'
  privacy: boolean
  threads: number
  unit: 'binary' | 'decimal'
  protected: string[]
  excluded: string[]
  defaultRoot: string
  _mica?: boolean
  _caps?: Partial<
    Record<'migration' | 'purge' | 'system' | 'auto' | 'recycle' | 'finalize' | 'organize', boolean>
  >
}
export interface UI {
  view: View
  root: string
  volumes: Volume[]
  history: Snapshot[]
  snapshot?: Snapshot
  settings: Settings
  status: Status
  logs: Log[]
  selection: string[]
  busy: boolean
  refreshDrives: () => Promise<void>
  remeasure: () => Promise<void>
  t: (en: string, zh: string) => string
  format: (bytes: number) => string
  date: (unix: number) => string
  mask: (path: string) => string
  save: (patch: Partial<Settings>) => Promise<void>
  control: (action: 'pause' | 'resume' | 'cancel') => Promise<void>
  go: (page: View) => void
  start: (task?: Task, root?: string) => Promise<void>
  select: (paths: string[]) => void
  notify: (message: string) => void
}
export type ReportKind =
  'scan' | 'duplicates' | 'operations' | 'cleanup' | 'migration' | 'recovery' | 'weather' | 'history'
export interface Api {
  ui_ready: () => Promise<void>
  volumes: () => Promise<Volume[]>
  choose_folder: () => Promise<string | null>
  temp_folder: () => Promise<string>
  history: (root: string) => Promise<Snapshot[]>
  query: (q: Query) => Promise<Page>
  start: (root: string, task: Task) => Promise<void>
  control: (action: string) => Promise<void>
  status: () => Promise<Status>
  duplicates: (root: string, offset?: number, sort?: string, hash?: string) => Promise<DuplicatePage>
  plan: (req: PlanRequest) => Promise<Plan>
  reveal: (root: string, path: string) => Promise<void>
  get_settings: () => Promise<string>
  save_settings: (json: string) => Promise<void>
  export_report: (
    root: string,
    format: 'csv' | 'json',
    kind?: ReportKind,
    redact?: boolean,
  ) => Promise<boolean>
  logs: () => Promise<Log[]>
  apps: () => Promise<AppInfo[]>
  open_apps: () => Promise<void>
}
export const api: Api = {
  ui_ready: () => invoke('ui_ready'),
  volumes: () => invoke('disk_weather'),
  choose_folder: () => invoke('choose_folder'),
  temp_folder: () => invoke('temp_folder'),
  history: (root) => invoke('history', { root }),
  query: (q) => invoke('query', { q }),
  start: (root, task) => invoke('start', { root, task }),
  control: (action) => invoke('control', { action }),
  status: () => invoke('status'),
  duplicates: (root, offset = 0, sort = 'savings', hash) =>
    invoke('duplicates', { root, offset, sort, hash: hash ?? null }),
  plan: (req) => invoke('plan', { ...req }),
  reveal: (root, path) => invoke('reveal', { root, path }),
  get_settings: () => invoke('get_settings'),
  save_settings: (json) => invoke('save_settings', { json }),
  export_report: (root, format, kind, redact) => invoke('export_report', { root, format, kind, redact }),
  logs: () => invoke('logs'),
  apps: () => invoke('apps'),
  open_apps: () => invoke('open_apps'),
}
