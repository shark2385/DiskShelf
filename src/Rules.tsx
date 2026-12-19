import { useState, type FormEvent } from 'react'
import { ArrowDown, ArrowUp, ChevronDown, ListFilter, Plus, Trash2 } from 'lucide-react'
import { review } from './Actions'
import type { OrganizerRule, UI } from './model'
import './rules.css'

function emptyRule(ui: UI, index: number): OrganizerRule {
  const legacy = index === 0 && ui.settings.rule
  return {
    name: ui.t('Rule ', '规则 ') + (index + 1),
    enabled: true,
    source: '',
    extensions: legacy ? legacy.ext : '',
    destination: legacy ? legacy.folder : '',
    min: 0,
    max: 0,
    days: 0,
    exclude: '',
  }
}

export function Rules({ ui }: { ui: UI }) {
  const { t, settings, root, selection, busy, snapshot } = ui
  const saved = settings.rules || []
  const [draft, edit] = useState<OrganizerRule[]>(saved)
  const [focus, select] = useState(0)
  const [saving, lock] = useState(false)
  const active = draft[focus]
  const enabled = saved.filter((r) => r.enabled).length
  const dirty = JSON.stringify(saved) !== JSON.stringify(draft)
  const change = (patch: Partial<OrganizerRule>) =>
    edit(draft.map((row, i) => (i === focus ? { ...row, ...patch } : row)))
  const swap = (i: number) => {
    const next = [...draft]
    ;[next[i], next[focus]] = [next[focus], next[i]]
    edit(next)
    select(i)
  }
  const save = async (event: FormEvent) => {
    event.preventDefault()
    for (const [i, row] of draft.entries()) {
      if (
        !row.name.trim() ||
        !row.extensions.trim() ||
        !row.destination.trim() ||
        (row.max > 0 && row.max < row.min)
      ) {
        select(i)
        ui.notify(
          t(
            'Check the rule name, extensions, destination and size range.',
            '请检查名称、扩展名、目标目录及大小区间。',
          ),
        )
        return
      }
    }
    lock(true)
    try {
      await ui.save({ rules: draft })
    } finally {
      lock(false)
    }
  }
  return (
    <details className="panel sort-rules">
      <summary>
        <ListFilter size={17} />
        <strong>{t('Organizer rules', '整理规则')}</strong>
        <span>
          {enabled} {t('enabled', '条已启用')}
        </span>
        <ChevronDown size={16} />
      </summary>
      {settings.privacy ? (
        <p>{t('Turn privacy mode off to view rule details.', '关闭隐私模式后可查看规则详情。')}</p>
      ) : (
        <form onSubmit={save}>
          <p>
            {t(
              'Rules run from top to bottom. The first match wins. Folders are relative to the scan root. Output folders are skipped on later scans.',
              '按列表顺序依次匹配，命中第一条后停止。目录相对扫描根目录填写，已归入启用规则目标目录的文件不会重复整理。',
            )}
          </p>
          <div className="sort-workspace">
            <div className="sort-list">
              {draft.map((row, i) => (
                <button type="button" aria-pressed={i === focus} key={i} onClick={() => select(i)}>
                  <small>{String(i + 1).padStart(2, '0')}</small>
                  <bdi>{row.name || t('Untitled', '未命名')}</bdi>
                  <i
                    data-on={row.enabled}
                    title={row.enabled ? t('Enabled', '已启用') : t('Disabled', '停用')}
                  />
                </button>
              ))}
              <button
                className="dp-link"
                type="button"
                disabled={draft.length >= 32}
                onClick={() => {
                  select(draft.length)
                  edit([...draft, emptyRule(ui, draft.length)])
                }}
              >
                <Plus size={14} />
                {t('Add rule', '添加规则')}
              </button>
            </div>
            {active ? (
              <div className="sort-edit">
                <div className="sort-actions">
                  <input
                    aria-label={t('Rule name', '规则名称')}
                    required
                    maxLength={64}
                    value={active.name}
                    onChange={(e) => change({ name: e.target.value })}
                  />
                  <label>
                    <input
                      type="checkbox"
                      checked={active.enabled}
                      onChange={(e) => change({ enabled: e.target.checked })}
                    />
                    {t('Enabled', '启用')}
                  </label>
                  <button
                    className="btn icon"
                    type="button"
                    aria-label={t('Higher priority', '提高优先级')}
                    title={t('Higher priority', '提高优先级')}
                    disabled={focus === 0}
                    onClick={() => swap(focus - 1)}
                  >
                    <ArrowUp size={14} />
                  </button>
                  <button
                    className="btn icon"
                    type="button"
                    aria-label={t('Lower priority', '降低优先级')}
                    title={t('Lower priority', '降低优先级')}
                    disabled={focus === draft.length - 1}
                    onClick={() => swap(focus + 1)}
                  >
                    <ArrowDown size={14} />
                  </button>
                  <button
                    className="btn icon"
                    type="button"
                    aria-label={t('Remove rule', '移除规则')}
                    title={t('Remove rule', '移除规则')}
                    onClick={() => {
                      edit(draft.filter((_, i) => i !== focus))
                      select(Math.max(focus - 1, 0))
                    }}
                  >
                    <Trash2 size={14} />
                  </button>
                </div>
                <div className="sort-fields">
                  <label>
                    {t('Source subfolder', '来源子目录')}
                    <input
                      maxLength={240}
                      placeholder={t('Whole scan', '整个扫描目录')}
                      value={active.source}
                      onChange={(e) => change({ source: e.target.value })}
                    />
                  </label>
                  <label>
                    {t('Destination subfolder', '目标子目录')}
                    <input
                      required
                      maxLength={240}
                      placeholder={t('Sorted/Reports', '归档/报告')}
                      value={active.destination}
                      onChange={(e) => change({ destination: e.target.value })}
                    />
                  </label>
                  <label>
                    {t('Extensions', '文件扩展名')}
                    <input
                      required
                      maxLength={128}
                      placeholder="pdf, docx"
                      value={active.extensions}
                      onChange={(e) => change({ extensions: e.target.value })}
                    />
                  </label>
                  <label>
                    {t('Exclude paths containing', '排除路径关键词')}
                    <input
                      maxLength={128}
                      placeholder={t('Draft, private', '草稿, 私人')}
                      value={active.exclude}
                      onChange={(e) => change({ exclude: e.target.value })}
                    />
                  </label>
                </div>
                <div className="sort-fields">
                  {(['min', 'max', 'days'] as const).map((key, i) => (
                    <label key={key}>
                      {
                        [
                          t('Min MiB', '最小 MiB'),
                          t('Max MiB', '最大 MiB'),
                          t('Age in days', '修改满天数'),
                        ][i]
                      }
                      <input
                        type="number"
                        min={0}
                        max={key === 'days' ? 36500 : 1000000000}
                        value={active[key] || ''}
                        placeholder={t('Any', '不限')}
                        onChange={(e) => change({ [key]: Number(e.target.value) })}
                      />
                    </label>
                  ))}
                </div>
              </div>
            ) : (
              <p>
                {t(
                  'Add a rule to sort matching files by extension, size and age.',
                  '添加规则，按扩展名、大小及修改时间组合匹配。',
                )}
              </p>
            )}
          </div>
          <footer>
            <span>
              {dirty
                ? t('Unsaved changes', '有未保存的更改')
                : selection.length
                  ? selection.length + t(' selected files', ' 个已选文件')
                  : t('First 2,000 matches per batch', '每批最多核对前 2,000 个匹配项')}
            </span>
            {dirty && (
              <button
                className="btn"
                type="button"
                disabled={saving}
                onClick={() => {
                  edit(saved)
                  select(0)
                }}
              >
                {t('Revert', '放弃更改')}
              </button>
            )}
            <button className="btn" type="submit" disabled={!dirty || saving || busy}>
              {t('Save rules', '保存规则')}
            </button>
            <button
              className="btn primary"
              type="button"
              disabled={
                dirty || saving || busy || !snapshot || !root || !enabled || selection.length > 2000
              }
              onClick={() => review({ mode: 'rules', paths: selection, pattern: JSON.stringify(saved) })}
            >
              {t('Review matches', '预览匹配结果')}
            </button>
          </footer>
        </form>
      )}
    </details>
  )
}
