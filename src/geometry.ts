import { hierarchy, treemap, treemapSquarify } from 'd3-hierarchy'
import type { Entry } from './model'

interface Item {
  bytes: number
  children?: Item[]
  entry?: Entry
}
export function tileMap(entries: Entry[], w: number, h: number, total: number | null = null) {
  const children: Item[] = entries
    .filter((e) => e.bytes > 0)
    .map((entry) => ({ bytes: entry.bytes, entry }))
  const remaining = (total ?? 0) - children.reduce((n, c) => n + c.bytes, 0)
  if (remaining > 0) children.push({ bytes: remaining })
  if (!children.length || w <= 0 || h <= 0) return []
  const root = hierarchy<Item>({ bytes: 0, children })
    .sum((d) => d.bytes)
    .sort((a, b) => (b.value || 0) - (a.value || 0))
  return treemap<Item>()
    .size([w, h])
    .tile(treemapSquarify.ratio(1.3))(root)
    .leaves()
    .map(({ x0, y0, x1, y1, data }) => ({
      x: x0,
      y: y0,
      w: x1 - x0,
      h: y1 - y0,
      item: data.entry,
      bytes: data.bytes,
    }))
}
