import { useEffect, useMemo, useRef, useState } from 'react'
import {
  Archive,
  ArrowUpRight,
  Book,
  Box,
  Braces,
  ChevronRight,
  File,
  FileText,
  Film,
  Folder,
  Image,
  Music2,
  PenTool,
  Table2,
  type LucideIcon,
} from 'lucide-react'
import { type Entry, type UI } from './model'
import { color, kindName, leaf } from './format'
import { tileMap } from './geometry'
import { navigate, useNav } from './state'
export const glyph: Record<string, LucideIcon> = {
  video: Film,
  image: Image,
  archive: Archive,
  audio: Music2,
  document: FileText,
  code: Braces,
  installer: Box,
  design: PenTool,
  book: Book,
  pdf: FileText,
  sheet: Table2,
  folder: Folder,
}
const hues = [
  '#3479c6',
  '#268e86',
  '#7662b4',
  '#b57641',
  '#b3597b',
  '#407c9c',
  '#90548f',
  '#5363a7',
  '#778051',
  '#a25352',
  '#5d728b',
  '#8b6f58',
]
export function TileMap({
  ui,
  entries,
  onPick,
  onRemaining,
  total,
}: {
  ui: UI
  entries: Entry[]
  onPick: (item: Entry) => void
  onRemaining?: () => void
  total?: number
}) {
  const host = useRef<HTMLDivElement>(null)
  const [size, resize] = useState([0, 0]),
    [hover, setHover] = useState<{ x: number; y: number; text: string }>()
  useEffect(() => {
    const observer = new ResizeObserver(([e]) => resize([e.contentRect.width, e.contentRect.height]))
    if (host.current) observer.observe(host.current)
    return () => observer.disconnect()
  }, [])
  const [width, height] = size
  const sum = total || entries.reduce((a, e) => a + e.bytes, 0)
  const tiles = useMemo(() => tileMap(entries, width, height, total), [width, height, entries, total])
  return (
    <div
      className="tile-map"
      ref={host}
      onMouseLeave={() => setHover(undefined)}
      onBlur={() => setHover(undefined)}
    >
      {!tiles.length && <div className="no-data">{ui.t('No measurable items', '暂无可统计的项目')}</div>}
      {tiles.map(({ x, y, w, h, item, bytes }, i) => {
        if (w < 1 || h < 1) return null
        const title = item ? ui.mask(item.name) : ui.t('Remaining items', '其余项目')
        const label =
          title +
          ' · ' +
          ui.format(bytes) +
          (item?.dir
            ? ' · ' +
              item.files.toLocaleString() +
              ' ' +
              ui.t(item.files === 1 ? 'file' : 'files', '个文件')
            : '')
        const Icon = glyph[item?.kind || ''] || File
        const big = w >= 140 && h >= 118,
          medium = w >= 84 && h >= 64
        const pick = () => {
          if (item) onPick(item)
          else if (onRemaining) onRemaining()
          else ui.go('explorer')
          setHover(undefined)
        }
        return (
          <button
            key={item?.path || 'rest'}
            className={'tile ' + (big ? 'big' : medium ? 'medium' : 'small')}
            style={{
              left: x,
              top: y,
              width: w,
              height: h,
              backgroundColor: item
                ? item.dir
                  ? hues[i % hues.length]
                  : 'color-mix(in srgb,' + color(item.kind) + ' ' + (55 + (i % 4) * 4) + '%,#05152b)'
                : '#434e5e',
            }}
            aria-label={label}
            onClick={pick}
            onMouseMove={(e) => {
              const rect = host.current!.getBoundingClientRect()
              setHover({
                x: Math.min(Math.max(0, width - 235), e.clientX - rect.x + 10),
                y: Math.max(0, e.clientY - rect.y - 44),
                text: label,
              })
            }}
            onFocus={() =>
              setHover({
                x: Math.min(Math.max(0, width - 235), x + w * 0.4),
                y: Math.max(0, y - 34),
                text: label,
              })
            }
          >
            {big && (
              <div className="tile-icon">
                <Icon size={24} strokeWidth={1.65} />
                <ArrowUpRight size={17} />
              </div>
            )}
            {w >= 60 && h >= 26 && <strong>{title}</strong>}
            {medium && <span>{ui.format(bytes)}</span>}
            {big && h >= 155 && sum > 0 && (
              <div className="tile-share">
                {((100 * bytes) / sum).toFixed(1)}%
                {item?.dir && w > 182 && (
                  <span>
                    {item.files.toLocaleString()} {ui.t(item.files === 1 ? 'file' : 'files', '个文件')}
                  </span>
                )}
              </div>
            )}
          </button>
        )
      })}
      {hover && (
        <div className="map-tip" style={{ left: hover.x, top: hover.y }}>
          {hover.text}
        </div>
      )}
    </div>
  )
}
export function TypeList({ ui, compact = false }: { ui: UI; compact?: boolean }) {
  const { snapshot, t } = ui
  if (!snapshot) return null
  const entries = snapshot.types
  const visible = compact ? entries.slice(0, 6) : entries
  const rest = entries.slice(visible.length)
  const other = rest.reduce((s, b) => s + b.bytes, 0)
  return (
    <div className={'types ' + (compact ? 'compact' : '')}>
      {[
        ...visible,
        ...(rest.length
          ? [{ bytes: other, files: rest.reduce((s, b) => s + b.files, 0), kind: 'rest' }]
          : []),
      ].map((b) => {
        const Icon = glyph[b.kind] || File
        const percent = snapshot.bytes ? (100 * b.bytes) / snapshot.bytes : 0
        return (
          <button
            key={b.kind}
            className="type-item"
            onClick={() =>
              b.kind === 'rest'
                ? navigate('analyzer', { kind: 'types' })
                : navigate('explorer', { kind: b.kind })
            }
          >
            <i style={{ background: color(b.kind) }} />
            {!compact && <Icon size={17} />}
            <span>{b.kind === 'rest' ? t('More types', '其他类型') : kindName(b.kind, t)}</span>
            {!compact && (
              <>
                <div className="type-meter">
                  <div style={{ width: percent + '%', background: color(b.kind) }} />
                </div>
                <small>
                  {b.files.toLocaleString()} {t('files', '个文件')}
                </small>
              </>
            )}
            <strong>{ui.format(b.bytes)}</strong>
            <small>{percent > 0 && percent < 0.1 ? '<0.1' : percent.toFixed(1)}%</small>
          </button>
        )
      })}
    </div>
  )
}
export function Breadcrumbs({ ui }: { ui: UI }) {
  const { trail } = useNav()
  return (
    <div className="crumbs">
      {[ui.root, ...trail].map((p, i) => (
        <button
          key={p}
          title={ui.mask(p)}
          onClick={() => useNav.setState({ trail: trail.slice(0, i), search: '' })}
        >
          {i > 0 && <ChevronRight size={14} />}
          {ui.mask(leaf(p))}
        </button>
      ))}
    </div>
  )
}
