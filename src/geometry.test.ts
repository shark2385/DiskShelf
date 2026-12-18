import { describe, it, expect } from 'vitest'
import { tileMap } from './geometry'
import { masked, size, kindName } from './format'
const entries = [4, 8, 0, 1, 7].map((bytes, i) => ({
  name: 'e' + i,
  path: 'C:\\e' + i,
  bytes,
  dir: false,
  kind: 'other',
  allocated: null,
  modified: 0,
  created: 0,
  files: 0,
  dirs: 0,
}))
describe('storage arithmetic', () => {
  it('retains relative area and omits zero-byte rectangles', () => {
    const tiles = tileMap(entries, 607, 333)
    expect(tiles).toHaveLength(4)
    for (const t of tiles) expect((t.w * t.h) / (607 * 333)).toBeCloseTo(t.bytes / 20, 9)
  })
  it('groups a long tail without attributing missing bytes to a named file', () => {
    const rem = tileMap(entries, 100, 100, 35).find((t) => !t.item)!
    expect(rem.bytes).toBe(15)
    expect(rem.w * rem.h).toBeCloseTo((10000 * 15) / 35)
  })
  it('respects resize and empty states', () => {
    expect(tileMap([], 300, 300)).toEqual([])
    expect(tileMap(entries, 0, 300)).toEqual([])
  })
  it('keeps decimal and binary units distinct', () => {
    expect(size(0)).toBe('0 B')
    expect(size(1024 ** 3)).toBe('1 GiB')
    expect(size(18.6e9, false)).toBe('18.6 GB')
  })
  it('never exposes the original in privacy labels', () => {
    expect(masked('Example.jpg')).not.toContain('Example')
    expect(masked('Example.jpg')).not.toBe(masked('Other.jpg'))
  })
  it('localizes unknown types safely', () => {
    expect(kindName('unrecognized', (_, zh) => zh)).toBe('其他')
  })
})
