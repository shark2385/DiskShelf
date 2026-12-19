import { useEffect, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { ArchiveRestore, ChevronDown, ChevronUp, ExternalLink, RefreshCw, Trash2 } from 'lucide-react'
import type { UI } from './model'

type Entry = {
  name: string
  from: string | null
  bytes: number | null
  deleted: number | null
  token: number | null
}
type Page = { items: Entry[]; more: boolean; enabled: boolean }
type Stats = [number, number]

export function Recycle({ ui }: { ui: UI }) {
  const { t, format, mask, settings } = ui
  const [stats, setStats] = useState<Stats>()
  const [page, setPage] = useState<Page>()
  const [offset, setOffset] = useState(0)
  const [pending, setPending] = useState(false)
  const [error, setError] = useState('')
  const [phrase, setPhrase] = useState<string>()
  const locked = pending || ui.busy
  const canWrite = !!settings._caps?.recycle && page?.enabled && !settings.privacy
  const messages: Record<string, string> = {
    stale: t(
      'The contents changed or your selection expired. Refresh and try again.',
      '内容已变更或选择已过期，请刷新重试。',
    ),
    locked: t('This operation is not enabled in this build.', '当前版本尚未启用此操作。'),
    cancel: t('Cancelled.', '已取消。'),
    conflict: t(
      'Destination unavailable, protected or occupied. No overwrite was requested.',
      '原位置不可用、受保护或存在冲突，未请求覆盖。',
    ),
    unconfirmed: t(
      'The result could not be verified. Review the updated list in Windows.',
      '未能确认操作结果，请在 Windows 中核对更新后的列表。',
    ),
    shell: t(
      'Windows could not read this view. Open the Recycle Bin in Explorer.',
      '无法读取此视图，请在资源管理器中打开回收站。',
    ),
  }
  useEffect(() => {
    let mounted = true
    invoke<Stats>('recycle_info')
      .then((value) => {
        if (mounted) setStats(value)
      })
      .catch(() => {
        if (mounted) setStats(undefined)
      })
    return () => {
      mounted = false
    }
  }, [])
  useEffect(() => {
    if (settings.privacy) {
      setPage(undefined)
      setPhrase(undefined)
    }
  }, [settings.privacy])
  const load = async (start: number) => {
    setPhrase(undefined)
    setPending(true)
    setError('')
    try {
      const [value, items] = await Promise.all([
        invoke<Stats>('recycle_info').catch(() => undefined),
        invoke<Page>('recycle_page', { offset: start }),
      ])
      setStats(value)
      setPage(items)
      setOffset(start)
    } catch {
      setPage(undefined)
      setError(messages.shell)
    } finally {
      setPending(false)
    }
  }
  const run = async (token: number | null) => {
    if (!canWrite || locked || (token === null && (!stats || phrase !== 'EMPTY'))) return
    setPending(true)
    let failure = ''
    try {
      if (token !== null) {
        await invoke('restore_recycled', { token })
        ui.notify(t('Restored to the original location.', '已还原至原位置。'))
      } else {
        await invoke('empty_recycle', { phrase, count: stats?.[0], bytes: stats?.[1] })
        ui.notify(t('The Recycle Bin is empty.', '回收站已清空。'))
      }
    } catch (cause) {
      failure = messages[String(cause)] ?? messages.unconfirmed
    } finally {
      await load(0)
      if (failure) setError(failure)
      void ui.remeasure()
    }
  }
  return (
    <>
      <section className="panel work-bin" aria-busy={pending}>
        <Trash2 size={22} />
        <div>
          <h2>{t('Windows Recycle Bin', 'Windows 回收站')}</h2>
          <span>
            {stats
              ? stats[0] + t(' items · ', ' 项 · ') + format(stats[1])
              : t('Manage items in Windows', '通过 Windows 管理项目')}
          </span>
        </div>
        <div className="spacer" />
        {!settings.privacy && (
          <button
            className="btn"
            disabled={pending}
            aria-expanded={!!page}
            onClick={() => {
              if (page) {
                setPage(undefined)
                setPhrase(undefined)
                setError('')
              } else void load(0)
            }}
          >
            {page ? <ChevronUp /> : <ChevronDown />}
            {pending
              ? t('Working…', '正在处理…')
              : page
                ? t('Hide items', '收起项目')
                : t('View items', '查看项目')}
          </button>
        )}
        <button
          className="btn"
          disabled={pending}
          onClick={() => void invoke('open_recycle').catch(() => ui.notify(messages.shell))}
        >
          <ExternalLink />
          {t('Manage in Windows', '在 Windows 中管理')}
        </button>
      </section>
      {error && (
        <p className="warn" role="alert">
          {error}
        </p>
      )}
      {page && !settings.privacy && (
        <section className="panel work-history" aria-busy={pending}>
          <div className="work-change">
            <div>
              <strong>{t('All drives', '所有磁盘')}</strong>
              <span>
                {canWrite
                  ? t(
                      'Restores to the original location only. Conflicts are blocked.',
                      '仅还原到原位置，遇到同名冲突时停止。',
                    )
                  : t(
                      'Read-only here pending Windows safety checks. Use Explorer to restore or empty.',
                      '此处暂为只读，等待 Windows 安全验证。可在资源管理器中还原或清空。',
                    )}
              </span>
            </div>
            <div className="spacer" />
            <button className="btn" disabled={pending} onClick={() => void load(0)}>
              <RefreshCw />
              {t('Refresh', '刷新')}
            </button>
            {canWrite && !!stats?.[0] && phrase === undefined && (
              <button className="btn danger" disabled={locked} onClick={() => setPhrase('')}>
                <Trash2 />
                {t('Empty…', '清空…')}
              </button>
            )}
          </div>
          {canWrite && phrase !== undefined && stats && (
            <div className="work-change">
              <div className="work-fields">
                <label>
                  <span className="warn">
                    {t('Permanently delete all ', '永久删除所有磁盘回收站中的 ')}
                    {stats[0]}
                    {t(
                      ' items across all drives, including other pages? This cannot be undone. Type EMPTY to continue.',
                      ' 项，包括其他页面的项目。此操作无法撤销。输入 EMPTY 继续。',
                    )}
                  </span>
                  <input
                    value={phrase}
                    disabled={locked}
                    autoComplete="off"
                    onChange={(e) => setPhrase(e.target.value)}
                  />
                </label>
                <div className="work-buttons">
                  <button className="btn" disabled={pending} onClick={() => setPhrase(undefined)}>
                    {t('Cancel', '取消')}
                  </button>
                  <button
                    className="btn danger"
                    disabled={locked || phrase !== 'EMPTY'}
                    onClick={() => void run(null)}
                  >
                    {t('Confirm in Windows…', '在 Windows 中确认…')}
                  </button>
                </div>
              </div>
            </div>
          )}
          {!page.items.length && (
            <div className="work-check">{t('No items on this page', '此页没有项目')}</div>
          )}
          {page.items.map((row, i) => (
            <div className="work-change" key={row.token ?? offset + i}>
              <div>
                <strong>
                  <bdi>{mask(row.name)}</bdi>
                </strong>
                {row.from && (
                  <span>
                    <bdi>{mask(row.from)}</bdi>
                  </span>
                )}
                <small>
                  {[
                    row.deleted !== null ? t('Deleted ', '删除于 ') + ui.date(row.deleted) : '',
                    row.bytes === null ? '' : format(row.bytes),
                  ]
                    .filter(Boolean)
                    .join(' · ')}
                </small>
              </div>
              {canWrite && (
                <div className="work-status">
                  {row.token !== null ? (
                    <button
                      className="btn"
                      disabled={locked || phrase !== undefined}
                      onClick={() => void run(row.token)}
                    >
                      <ArchiveRestore />
                      {t('Restore…', '还原…')}
                    </button>
                  ) : (
                    <span>{t('Verify in Windows', '请在 Windows 中核对')}</span>
                  )}
                </div>
              )}
            </div>
          ))}
          {(offset > 0 || page.more) && (
            <div className="work-change">
              <button
                className="btn"
                disabled={pending || !offset}
                onClick={() => void load(Math.max(0, offset - 25))}
              >
                {t('Previous', '上一页')}
              </button>
              <span>
                {offset + 1}–{offset + page.items.length}
              </span>
              <button
                className="btn"
                disabled={pending || !page.more}
                onClick={() => void load(offset + page.items.length)}
              >
                {t('Next', '下一页')}
              </button>
            </div>
          )}
        </section>
      )}
    </>
  )
}
