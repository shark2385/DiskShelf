import { useId, useRef, useState } from 'react'
import { Download, ShieldCheck, X } from 'lucide-react'
import { api, type ReportKind, type UI } from './model'
import './utilities.css'

export function ExportButton({ ui, saved }: { ui: UI; saved?: () => void }) {
  const { t, root, settings, snapshot } = ui
  const title = useId()
  const ref = useRef<HTMLDialogElement>(null)
  const [kind, setKind] = useState<ReportKind>('scan')
  const [format, setFormat] = useState<'csv' | 'json'>('csv')
  const [redact, setRedact] = useState(true)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const hidden = redact || settings.privacy
  const types: Record<ReportKind, string> = {
    scan: t('Scanned files and folders', '文件和目录明细'),
    duplicates: t('Verified duplicates', '已验证的重复文件'),
    history: t('Scan history', '扫描历史'),
    operations: t('All file operations', '全部文件操作'),
    cleanup: t('Cleanup and quarantine', '清理与隔离'),
    migration: t('Cross-drive migrations', '跨盘迁移'),
    recovery: t('Recovery records', '恢复记录'),
    weather: t('Disk Weather', '磁盘天气'),
  }
  const needsScan = (value: ReportKind) => ['scan', 'duplicates', 'history'].includes(value)
  const submit = async () => {
    setBusy(true)
    setError('')
    try {
      if (await api.export_report(root, format, kind, hidden)) {
        ref.current?.close()
        ui.notify(t('Report saved', '报告已保存'))
        saved?.()
      }
    } catch (e) {
      const msg = String(e)
      if (msg.includes('No matching operations'))
        setError(t('No matching operations yet.', '尚无匹配的操作记录。'))
      else if (msg.includes('new, unprotected file'))
        setError(t('Choose a new name outside protected folders.', '请在受保护目录以外选择新文件名。'))
      else if (kind === 'duplicates' && /duplicate/i.test(msg))
        setError(t('Run a duplicate check for this folder first.', '请先对当前目录执行重复检测。'))
      else if (msg.includes('report extension'))
        setError(t('Use the selected file extension.', '请保留所选文件扩展名。'))
      else
        setError(
          settings.privacy || settings.lang === 'zh-CN'
            ? t(
                'Export failed. Check the destination and try again.',
                '导出失败，请检查保存位置、空间及权限后重试。',
              )
            : msg,
        )
    } finally {
      setBusy(false)
    }
  }
  return (
    <>
      <button
        className="btn"
        disabled={ui.busy || !root || busy}
        onClick={() => {
          setError('')
          setKind(snapshot ? 'scan' : 'weather')
          setRedact(true)
          ref.current?.showModal()
        }}
      >
        <Download size={15} />
        {t('Export report', '导出报告')}
      </button>
      <dialog
        className="work-dialog ds-export"
        ref={ref}
        aria-labelledby={title}
        onCancel={(e) => {
          if (busy) e.preventDefault()
        }}
      >
        <div className="work-heading">
          <Download className="accent" size={20} />
          <h2 id={title}>{t('Export report', '导出报告')}</h2>
          <button
            className="btn icon"
            aria-label={t('Close', '关闭')}
            disabled={busy}
            onClick={() => ref.current?.close()}
          >
            <X size={15} />
          </button>
        </div>
        <div className="ds-export-fields">
          <label>
            {t('Report type', '报告类型')}
            <select
              value={kind}
              disabled={busy}
              onChange={(event) => {
                setKind(event.target.value as ReportKind)
                setError('')
              }}
            >
              {(Object.keys(types) as ReportKind[]).map((key) => (
                <option key={key} value={key} disabled={!snapshot && needsScan(key)}>
                  {types[key]}
                </option>
              ))}
            </select>
          </label>
          <label>
            {t('Format', '格式')}
            <select
              value={format}
              disabled={busy}
              onChange={(event) => setFormat(event.target.value === 'json' ? 'json' : 'csv')}
            >
              <option value="csv">CSV</option>
              <option value="json">JSON</option>
            </select>
          </label>
        </div>
        <p>
          {needsScan(kind)
            ? ui.mask(root)
            : kind === 'weather'
              ? t(
                  'All connected drives, including local observations and any available five-day outlooks.',
                  '包含所有已连接磁盘的本地观测及已有的未来五天预测。',
                )
              : t(
                  'All drives. Each record shows the most recent state of the operation.',
                  '包含全部磁盘的操作记录，每条显示当前处理状态。',
                )}
        </p>
        {kind === 'duplicates' && (
          <p>
            {t(
              'Requires completed duplicate verification. The keeper is a suggestion.',
              '需先完成重复文件检测。标记为保留的文件仅供参考。',
            )}
          </p>
        )}
        <label className="ds-export-privacy">
          <input
            type="checkbox"
            disabled={busy || settings.privacy}
            checked={hidden}
            onChange={(e) => setRedact(e.target.checked)}
          />
          <ShieldCheck size={16} />
          {t('Hide names, paths and hashes', '隐藏名称、路径与哈希值')}
        </label>
        <p className={hidden ? '' : 'warn'}>
          {hidden
            ? t('Sizes and timestamps remain visible.', '报告将保留大小和时间信息。')
            : t('Personal file paths may appear in this report.', '该报告可能包含私人文件路径。')}
        </p>
        {error && (
          <p role="alert" className="warn">
            {error}
          </p>
        )}
        <div className="work-buttons">
          <button className="btn" disabled={busy} onClick={() => ref.current?.close()}>
            {t('Cancel', '取消')}
          </button>
          <button
            className="btn primary"
            disabled={busy || ui.busy || !root || (needsScan(kind) && !snapshot)}
            onClick={() => void submit()}
          >
            {busy ? t('Exporting…', '正在导出…') : t('Save as…', '另存为…')}
          </button>
        </div>
      </dialog>
    </>
  )
}
