import { useState, useEffect } from 'react'
import { ChevronDown, ChevronRight, Folder, HardDrive } from 'lucide-react'
import { api, type Entry, type UI } from './model'
import { useNav } from './state'
import { defaultQuery, leaf } from './format'

export function FolderTree({ ui, open }: { ui: UI; open: (trail: string[]) => void }) {
  const trail = useNav((s) => s.trail)
  return (
    <div className="directory-tree" aria-label={ui.t('Folder navigation', '目录导航')}>
      <Node ui={ui} current={trail} trail={[]} open={open} />
    </div>
  )
}
interface Props {
  ui: UI
  current: string[]
  trail: string[]
  open: (path: string[]) => void
  item?: Entry
}
function Node({ ui, trail, current, open, item }: Props) {
  const root = ui.root,
    path = item?.path || root
  const active = current.length === trail.length && (current.at(-1) ?? root) === path
  const onRoute = trail.length === 0 || current[trail.length - 1] === path
  const [expanded, toggle] = useState(onRoute)
  const [children, setChildren] = useState<Entry[]>([])
  const [total, count] = useState(0),
    [offset, more] = useState(0)
  const [error, setError] = useState(false)
  const parent = !item || item.dirs > 0
  useEffect(() => {
    if (onRoute) toggle(true)
  }, [onRoute])
  useEffect(() => {
    if (!parent || !expanded) return
    let stale = false
    api
      .query({
        ...defaultQuery(root),
        kind: 'folder',
        sort: 'name',
        desc: false,
        parent: path,
        offset,
        limit: 100,
      })
      .then((page) => {
        if (stale) return
        setChildren((old) => (offset ? [...old.slice(0, offset), ...page.items] : page.items))
        count(page.total)
        setError(false)
      })
      .catch(() => {
        if (!stale) setError(true)
      })
    return () => {
      stale = true
    }
  }, [expanded, path, offset, ui.snapshot?.at])
  const Arrow = expanded ? ChevronDown : ChevronRight
  const Icon = item ? Folder : HardDrive
  return (
    <div className="node">
      <div className={active ? 'current' : ''}>
        {parent ? (
          <button
            aria-label={ui.t('Toggle folder', '展开或收起文件夹')}
            aria-expanded={expanded}
            onClick={() => toggle(!expanded)}
          >
            <Arrow size={13} />
          </button>
        ) : (
          <i />
        )}
        <button
          title={ui.mask(path)}
          onClick={() => {
            open(trail)
            toggle(true)
          }}
        >
          <Icon size={14} />
          <span>{ui.mask(item?.name || leaf(root))}</span>
        </button>
      </div>
      {expanded && parent && (
        <section>
          {error && <small>{ui.t('Unavailable', '无法读取')}</small>}
          {children.map((e) => (
            <Node
              key={e.path}
              item={e}
              ui={ui}
              trail={[...trail, e.path]}
              current={current}
              open={open}
            />
          ))}
          {children.length < total && (
            <button className="small-link" onClick={() => more(children.length)}>
              {ui.t('More folders', '更多目录')}…
            </button>
          )}
        </section>
      )}
    </div>
  )
}
