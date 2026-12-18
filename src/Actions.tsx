import { useEffect, useRef, useState } from 'react'
import { create } from 'zustand'
import { invoke } from '@tauri-apps/api/core'
import {
  ShieldCheck,
  ArchiveRestore,
  ArrowRight,
  Archive,
  Clock3,
  RefreshCw,
  Trash2,
  FolderOpen,
  X,
} from 'lucide-react'
import { api, type UI } from './model'
import { leaf } from './format'
import './actions.css'
type Request = {
  mode: string
  paths?: string[]
  target?: string | null
  pattern?: string
  group?: string
  keep?: string
  id?: number
}
type Proposal = {
  token: number
  mode: string
  items: { source: string; target: string; bytes: number; digest: string }[]
  blocked: string[]
}
type Outcome = { done: number; delta: number | null; errors: string[] }
type Change = {
  id: number
  at: number
  mode: string
  source: string
  held: string
  copy?: string
  bytes: number
  status: string
  detail: string
  purge: boolean
  delta: number | null
}
type Schedule = { root: string; minutes: number; next: number; cleanup: boolean }
const useReview = create<{ req?: Request; revision: number }>(() => ({ revision: 0 }))
export const review = (req: Request) => useReview.setState({ req })
function label(ui: UI, key: string) {
  const { t } = ui
  const names: Record<string, string> = {
    quarantine: t('Quarantine', '文件隔离'),
    duplicate: t('Isolate extra copies', '隔离重复副本'),
    cleanup: t('Isolate temporary files', '隔离临时文件'),
    rename: t('Batch rename', '批量重命名'),
    move: t('Move files', '批量移动'),
    organize: t('Organize', '智能整理'),
    migrate: t('Verified migration', '校验迁移'),
    custom: t('Custom rule', '自定义规则'),
    empty: t('Isolate empty folders', '隔离空文件夹'),
    restore: t('Restore original', '恢复原位置'),
    purge: t('Permanently delete', '永久删除'),
    auto: t('Scheduled cleanup', '定时清理'),
    held: t('Undo available', '可撤销'),
    original: t('Original in place', '原文件在位'),
    restored: t('Restored', '已恢复'),
    purged: t('Deleted permanently', '已永久删除'),
    failed: t('Failed', '失败'),
    review: t('Check manually', '需人工核对'),
    pending: t('Check interrupted operation', '待检查中断操作'),
  }
  return names[key] || key
}
function delta(ui: UI, value: number | null) {
  return value === null ? '—' : (value > 0 ? '+' : value < 0 ? '−' : '') + ui.format(Math.abs(value))
}
export function ActionDialog({ ui }: { ui: UI }) {
  const req = useReview((s) => s.req)
  return req ? <Dialog ui={ui} request={req} /> : null
}
function Dialog({ ui, request }: { ui: UI; request: Request }) {
  const { t, mask, format } = ui
  const dialog = useRef<HTMLDialogElement>(null)
  const [plan, show] = useState<Proposal>()
  const [result, finish] = useState<Outcome>()
  const [error, setError] = useState('')
  const [running, setRunning] = useState(false)
  const [progress, setProgress] = useState([0, 0])
  const [phrase, write] = useState('')
  const [agreed, agree] = useState(false)
  const [config, set] = useState({
    ...request,
    pattern:
      request.pattern ?? (request.mode === 'rename' ? '{n}-{name}' : ui.settings.rule?.folder || ''),
    group: request.group ?? ui.settings.rule?.ext ?? '',
  })
  const editing = config.mode === 'rename' || config.mode === 'custom'
  const purge = config.mode === 'purge'
  const close = () => {
    if (running) return
    useReview.setState({ req: undefined })
    if (result?.done) {
      ui.select([])
      if (ui.root && !purge) void ui.start('scan', ui.root)
    }
  }
  const failure = (e: unknown) =>
    setError(
      ui.settings.privacy
        ? t(
            'Operation blocked. Check permissions and protection.',
            '操作被阻止，请检查访问权限和保护设置。',
          )
        : String(e),
    )
  const prepare = async () => {
    setRunning(true)
    setError('')
    agree(false)
    try {
      const data = await invoke<Proposal>('prepare_changes', { request: { ...config, root: ui.root } })
      show(data)
    } catch (e) {
      failure(e)
    } finally {
      setRunning(false)
    }
  }
  useEffect(() => {
    dialog.current?.showModal()
    if (!editing) void prepare()
  }, [])
  useEffect(() => {
    if (!running) return
    const timer = setInterval(
      () =>
        void invoke<number[]>('operation_progress')
          .then(setProgress)
          .catch(() => {}),
      350,
    )
    return () => clearInterval(timer)
  }, [running])
  const commit = async () => {
    if (ui.settings.privacy || !plan || !agreed) return
    setRunning(true)
    setError('')
    setProgress([0, 0])
    try {
      const outcome = await invoke<Outcome>('commit_changes', { token: plan.token, phrase })
      finish(outcome)
      void ui.remeasure()
      useReview.setState((s) => ({ revision: s.revision + 1 }))
    } catch (e) {
      failure(e)
      show(undefined)
    } finally {
      setRunning(false)
    }
  }
  return (
    <dialog
      ref={dialog}
      className="work-dialog"
      aria-label={label(ui, config.mode)}
      onCancel={(e) => {
        e.preventDefault()
        close()
      }}
    >
      <div className="work-heading">
        <span className={purge ? 'danger' : 'accent'}>
          <ShieldCheck size={23} />
        </span>
        <h2>{label(ui, config.mode)}</h2>
        <div className="spacer" />
        <button className="btn icon" disabled={running} aria-label={t('Close', '关闭')} onClick={close}>
          <X />
        </button>
      </div>
      {error && (
        <p className="warn" role="alert">
          {error}
        </p>
      )}
      {running ? (
        <div className="work-check">
          <RefreshCw className="spin" />
          <h2>
            {plan
              ? t('Applying changes…', '正在执行…')
              : t('Checking identity and SHA-256…', '正在核对文件身份和 SHA-256…')}
          </h2>
          {progress[1] > 0 && (
            <span>
              {progress[0]} / {progress[1]}
            </span>
          )}
          <button className="btn" onClick={() => void invoke('cancel_changes').catch(failure)}>
            {t('Stop after safe checkpoint', '在安全检查点停止')}
          </button>
        </div>
      ) : result ? (
        <>
          <div className="work-report">
            <strong>
              {result.done} {t('completed', '项已完成')}
            </strong>
            <span>
              {t('Observed free space change', '实测可用空间变化')} {delta(ui, result.delta)}
            </span>
          </div>
          <p>
            {t(
              'Concurrent disk activity can affect this value. Moving to quarantine on the same drive does not free the file’s storage.',
              '其他磁盘活动也会影响这个数值。同盘隔离会保留文件占用。',
            )}
          </p>
          {result.errors.length > 0 && (
            <div className="work-list">
              {result.errors.map((s, i) => (
                <p className="warn" key={i}>
                  {mask(s)}
                </p>
              ))}
            </div>
          )}
          <div className="work-buttons">
            <button
              className="btn"
              onClick={() => {
                close()
                ui.go('recovery')
              }}
            >
              {t('Open recovery center', '打开恢复中心')}
            </button>
            <button className="btn primary" onClick={close}>
              {t('Done', '完成')}
            </button>
          </div>
        </>
      ) : !plan ? (
        <>
          {editing && (
            <div className="work-fields">
              {config.mode === 'custom' ? (
                <>
                  <label>
                    {t('Match extension', '匹配扩展名')}
                    <input
                      value={config.group}
                      placeholder="pdf"
                      onChange={(e) => set({ ...config, group: e.target.value.replace(/^\./, '') })}
                    />
                  </label>
                  <label>
                    {t('Subfolder in scan root', '扫描根目录下的子文件夹')}
                    <input
                      value={config.pattern}
                      onChange={(e) => set({ ...config, pattern: e.target.value })}
                    />
                  </label>
                  <button
                    className="btn"
                    onClick={() => ui.save({ rule: { folder: config.pattern, ext: config.group } })}
                  >
                    {t('Save as default rule', '保存为默认规则')}
                  </button>
                </>
              ) : (
                <>
                  <label>
                    {t('Filename pattern', '文件名模板')}
                    <input
                      value={config.pattern}
                      onChange={(e) => set({ ...config, pattern: e.target.value })}
                    />
                  </label>
                  <p>
                    {t(
                      '{n} gives a sequence number and {name} retains the original stem. The extension is preserved.',
                      '{n} 代表序号，{name} 代表原文件名，扩展名保持不变。',
                    )}
                  </p>
                </>
              )}
            </div>
          )}
          <div className="work-buttons">
            <button className="btn primary" onClick={prepare}>
              {t('Review changes', '预览变更')}
            </button>
          </div>
        </>
      ) : (
        <>
          <div className="work-report">
            <strong>
              {plan.items.length} {t('ready', '项可执行')} ·{' '}
              {format(plan.items.reduce((n, x) => n + x.bytes, 0))}
            </strong>
            <span>
              {plan.blocked.length} {t('blocked', '项已阻止')}
            </span>
          </div>
          {ui.settings.privacy && (
            <p className="warn">
              {t(
                'Turn privacy mode off to check the paths before confirming.',
                '请先关闭隐私模式，核对完整路径后再确认。',
              )}
            </p>
          )}
          <p className={purge ? 'danger' : ''}>
            {purge
              ? t(
                  'Irreversible. Only the isolated file will be deleted. Type DELETE to continue.',
                  '不可撤销。仅永久删除已隔离的文件，输入 DELETE 继续。',
                )
              : config.mode === 'migrate'
                ? t(
                    'Review · Copy, verify SHA-256, then isolate the original. Undo keeps the destination copy.',
                    '需确认 · 复制并校验 SHA-256 后隔离源文件，撤销时保留目标副本。',
                  )
                : t(
                    'Review · No overwrites. Recovery requires unchanged files and a free original path.',
                    '需确认 · 不覆盖同名文件。撤销要求文件未变、原路径可用。',
                  )}
          </p>
          <div className="work-list">
            {plan.items.map((x) => (
              <div key={x.source}>
                <span>{mask(x.source)}</span>
                <small>
                  {format(x.bytes)} ·{' '}
                  {x.digest ? 'SHA-256 ' + x.digest.slice(0, 12) : t('Empty folder', '空目录')}
                </small>
                {!purge && (
                  <em>
                    <ArrowRight size={13} /> {mask(x.target)}
                  </em>
                )}
              </div>
            ))}
            {plan.blocked.map((x, i) => (
              <p key={i} className="warn">
                {mask(x)}
              </p>
            ))}
          </div>
          {purge && (
            <input
              aria-label="DELETE"
              placeholder="DELETE"
              value={phrase}
              onChange={(e) => write(e.target.value)}
            />
          )}
          {plan.items.length > 0 && (
            <label className="work-agree">
              <input type="checkbox" checked={agreed} onChange={(e) => agree(e.target.checked)} />
              {t('I reviewed the paths and approve the listed changes', '我已核对路径并同意以上变更')}
            </label>
          )}
          <div className="work-buttons">
            <button className="btn" onClick={close}>
              {t('Cancel', '取消')}
            </button>
            {editing && (
              <button className="btn" onClick={() => show(undefined)}>
                {t('Edit', '编辑')}
              </button>
            )}
            <button
              className={'btn ' + (purge ? 'danger' : 'primary')}
              disabled={
                ui.settings.privacy || !agreed || !plan.items.length || (purge && phrase !== 'DELETE')
              }
              onClick={commit}
            >
              {purge ? label(ui, 'purge') : t('Confirm changes', '确认执行')}
            </button>
          </div>
        </>
      )}
    </dialog>
  )
}
export function SelectionActions({ ui, empty }: { ui: UI; empty: boolean }) {
  const { selection: paths, t } = ui
  const modes = empty ? ['empty'] : ['quarantine', 'move', 'rename', 'custom']
  const run = async (mode: string) => {
    try {
      const target = mode === 'move' ? await api.choose_folder() : null
      if (mode === 'move' && !target) return
      review({ mode, paths, target })
    } catch {
      ui.notify(t('Folder unavailable', '目录不可用'))
    }
  }
  return (
    <select
      disabled={ui.busy}
      aria-label={t('Manage selection', '管理所选项目')}
      value=""
      onChange={(e) => void run(e.target.value)}
    >
      <option value="" disabled>
        {t('Manage selection', '管理所选项目')}
      </option>
      {modes.map((m) => (
        <option key={m} value={m}>
          {label(ui, m)}
        </option>
      ))}
    </select>
  )
}
export function CleanupTargets({ ui }: { ui: UI }) {
  const [dirs, list] = useState<string[]>([])
  useEffect(() => {
    invoke<string[]>('cleanup_locations')
      .then(list)
      .catch(() => ui.notify(ui.t('Locations unavailable', '无法获取清理位置')))
  }, [])
  return (
    <div className="work-buttons locations">
      {dirs.map((d) => (
        <button
          disabled={ui.busy}
          className="btn"
          key={d}
          title={ui.mask(d)}
          onClick={() => {
            ui.select([])
            void ui.start('scan', d)
          }}
        >
          <FolderOpen />
          {leaf(d) === 'D3DSCache'
            ? ui.t('DirectX cache', 'DirectX 缓存')
            : d.toLowerCase().includes('windows')
              ? ui.t('System Temp', '系统临时文件')
              : ui.t('User Temp', '用户临时文件')}
        </button>
      ))}
    </div>
  )
}
export function RecoveryList({ ui }: { ui: UI }) {
  const { t, mask, format } = ui
  const revision = useReview((s) => s.revision)
  const [rows, list] = useState<Change[]>([])
  const [offset, page] = useState(0)
  const [bin, stats] = useState<number[]>()
  const [problem, issue] = useState('')
  const reload = () =>
    invoke<Change[]>('changes', { offset })
      .then(list)
      .catch(() => issue(t('History unavailable', '无法读取操作记录')))
  useEffect(() => {
    void reload()
    invoke<number[]>('recycle_info')
      .then(stats)
      .catch(() => stats(undefined))
  }, [offset, revision])
  const check = async () => {
    try {
      issue('')
      const n = await invoke<number>('reconcile')
      await reload()
      ui.notify(n + t(' interrupted records checked', ' 条中断记录已核对'))
    } catch {
      issue(t('Could not check journal', '暂时无法核对日志'))
    }
  }
  return (
    <>
      <div className="panel work-bin">
        <Trash2 size={22} />
        <div>
          <h2>{t('Windows Recycle Bin', 'Windows 回收站')}</h2>
          <span>
            {bin
              ? bin[0] + t(' items · ', ' 项 · ') + format(bin[1])
              : t('Use Windows to review or restore items', '通过 Windows 检查或还原项目')}
          </span>
        </div>
        <div className="spacer" />
        <button
          className="btn"
          onClick={() =>
            invoke('open_recycle').catch(() =>
              ui.notify(t('Windows Shell unavailable', 'Windows 资源管理器不可用')),
            )
          }
        >
          {t('Manage in Windows', '在 Windows 中管理')}
        </button>
      </div>
      <div className="dp-section-head">
        <h2>{t('Operation history', '操作记录')}</h2>
        <button className="btn" disabled={ui.busy} onClick={check}>
          <RefreshCw />
          {t('Check interruptions', '检查中断记录')}
        </button>
      </div>
      {!ui.settings._reviewed && (
        <p className="muted">
          {t(
            'Permanent deletion is locked until Windows safety checks are complete. Quarantine keeps the file on disk.',
            '永久删除等待 Windows 安全验证，当前已锁定。隔离文件仍占用磁盘空间。',
          )}
        </p>
      )}
      {problem && <p className="warn">{problem}</p>}
      <div className="panel work-history">
        {rows.length === 0 && (
          <div className="work-check">
            <ArchiveRestore size={28} />
            <h2>{t('No operations on this page', '此页还没有操作记录')}</h2>
            <span>
              {t(
                'Recovery checks file identity, content and conflicts before restoring.',
                '恢复时会重新核对文件身份、内容和同名冲突。',
              )}
            </span>
          </div>
        )}
        {rows.map((r) => (
          <div className="work-change" key={r.id}>
            <Archive size={17} />
            <div>
              <strong>
                {label(ui, r.mode)} · {mask(leaf(r.source))}
              </strong>
              <span>{mask(r.source)}</span>
              <span>{mask(r.copy || r.held)}</span>
              <small>
                {ui.date(r.at)} · {format(r.bytes)} · {t('Free space Δ ', '可用空间变化 ')}
                {delta(ui, r.delta)}
              </small>
              {r.detail && <span className="warn">{mask(r.detail)}</span>}
            </div>
            <div className="work-status">
              <span>{label(ui, r.status)}</span>
              {r.status === 'held' && (
                <div className="work-buttons">
                  <button
                    className="btn"
                    disabled={ui.busy}
                    onClick={() => review({ mode: 'restore', id: r.id })}
                  >
                    <ArchiveRestore />
                    {t('Undo', '撤销')}
                  </button>
                  {r.purge && ui.settings._reviewed && (
                    <button
                      disabled={ui.busy}
                      className="btn danger"
                      onClick={() => review({ mode: 'purge', id: r.id })}
                    >
                      {label(ui, 'purge')}
                    </button>
                  )}
                </div>
              )}
            </div>
          </div>
        ))}
      </div>
      <div className="work-buttons">
        <button className="btn" disabled={!offset} onClick={() => page(offset - 50)}>
          {t('Previous', '上一页')}
        </button>
        <button className="btn" disabled={rows.length < 50} onClick={() => page(offset + 50)}>
          {t('Next', '下一页')}
        </button>
      </div>
    </>
  )
}
export function Timer({ ui }: { ui: UI }) {
  const { t } = ui
  const [schedule, update] = useState<Schedule>()
  const [minutes, set] = useState(1440)
  const [cleanup, enable] = useState(false)
  const fetchTask = () =>
    invoke<Schedule>('schedule')
      .then((s) => {
        update(s)
        set(s.minutes || 1440)
        enable(s.cleanup && !!ui.settings._reviewed)
      })
      .catch(() => ui.notify(t('Schedule unavailable', '无法读取计划')))
  useEffect(() => {
    void fetchTask()
  }, [ui.status.state, ui.settings._reviewed])
  const save = async (stop: boolean) => {
    try {
      const root = stop ? '' : cleanup ? await api.temp_folder() : ui.root
      await invoke('set_schedule', {
        schedule: { root, minutes: stop ? 0 : minutes, cleanup: !stop && cleanup },
      })
      await fetchTask()
      ui.notify(t('Schedule saved', '已保存计划'))
    } catch {
      ui.notify(t('Schedule not saved', '未保存计划'))
    }
  }
  return (
    <div className="panel work-timer">
      <h2>
        <Clock3 size={17} />
        {t('Scheduled scans', '定时扫描')}
      </h2>
      <p>
        {schedule?.minutes
          ? ui.mask(schedule.root) +
            ' · ' +
            (schedule.cleanup && ui.settings._reviewed
              ? t('Auto quarantine', '自动隔离')
              : t('Scan', '扫描')) +
            ' · ' +
            t('Next ', '下次 ') +
            ui.date(schedule.next)
          : t(
              'While DiskShelf is open, scan the selected location at a fixed interval.',
              '仅在 DiskShelf 运行期间，按固定间隔扫描所选位置。',
            )}
      </p>
      <div className="work-buttons">
        <select
          aria-label={t('Frequency', '频率')}
          value={minutes}
          onChange={(e) => set(+e.target.value)}
        >
          {[
            [60, t('Hourly', '每小时')],
            [360, t('Every 6 hours', '每 6 小时')],
            [1440, t('Daily', '每天')],
            [10080, t('Weekly', '每周')],
          ].map(([n, v]) => (
            <option key={n} value={n}>
              {v}
            </option>
          ))}
        </select>
        <label>
          <input
            type="checkbox"
            disabled={!ui.settings._reviewed}
            checked={cleanup}
            onChange={(e) => enable(e.target.checked)}
          />
          {ui.settings._reviewed
            ? t('Auto quarantine old user Temp files', '自动隔离用户临时文件')
            : t('Auto cleanup locked pending Windows checks', '自动清理等待 Windows 验证，已锁定')}
        </label>
        <div className="spacer" />
        {!!schedule?.minutes && (
          <button className="btn" onClick={() => save(true)}>
            {t('Disable', '停用')}
          </button>
        )}
        <button className="btn primary" disabled={!cleanup && !ui.root} onClick={() => save(false)}>
          {t('Save schedule', '保存计划')}
        </button>
      </div>
      <p>
        {cleanup
          ? t(
              'Only eligible .tmp files aged 30+ days directly in User Temp. Up to 50 files and 256 MiB per run. No permanent deletion.',
              '仅隔离用户 Temp 第一层至少 30 天的合规 .tmp 文件。每次最多 50 个、256 MiB，不永久删除。',
            )
          : ui.mask(ui.root)}
      </p>
    </div>
  )
}
