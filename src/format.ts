import type { UI } from './model'
const kinds: Record<string, [string, string, string]> = {
  video: ['Videos', '视频', '#78b6ff'],
  image: ['Images', '图片', '#62d5c2'],
  archive: ['Archives', '压缩包', '#b6a2fc'],
  document: ['Documents', '文档', '#ffbc76'],
  audio: ['Audio', '音频', '#f191ad'],
  code: ['Source code', '源代码', '#84cfed'],
  design: ['Design', '设计素材', '#cb9bd3'],
  pdf: ['PDF', 'PDF', '#ff967c'],
  sheet: ['Spreadsheets', '表格', '#99d58c'],
  slides: ['Slides', '演示文稿', '#f0d67d'],
  installer: ['Installers', '安装包', '#8797ea'],
  executable: ['Executables', '可执行文件', '#90abce'],
  book: ['E-books', '电子书', '#c2ca95'],
  font: ['Fonts', '字体', '#c6af8b'],
  other: ['Other', '其他', '#97a4b9'],
  folder: ['Folders', '文件夹', '#89b9fa'],
}
export const types = Object.keys(kinds)
export const color = (kind: string) => (kinds[kind] || kinds.other)[2]
export function kindName(kind: string, t: UI['t']) {
  const [en, cn] = kinds[kind] || kinds.other
  return t(en, cn)
}
export function size(bytes: number, binary = true) {
  const base = binary ? 1024 : 1000
  const i = Math.max(0, Math.min(6, Math.floor(Math.log(Math.max(1, bytes)) / Math.log(base) + 1e-10)))
  return (
    +(bytes / base ** i).toFixed(i ? 1 : 0) +
    ' ' +
    (binary
      ? ['B', 'KiB', 'MiB', 'GiB', 'TiB', 'PiB', 'EiB']
      : ['B', 'KB', 'MB', 'GB', 'TB', 'PB', 'EB'])[i]
  )
}
export const defaultQuery = (root: string) => ({
  root,
  parent: null,
  search: '',
  kind: '',
  sort: 'bytes',
  desc: true,
  min: 0,
  max: null,
  offset: 0,
  limit: 100,
})
export function leaf(path: string) {
  return path.split(/[\\/]/).filter(Boolean).pop() || path
}
export function masked(path: string) {
  let h = 2166136261
  for (const c of path) h = Math.imul(h ^ c.charCodeAt(0), 16777619)
  return '•••• ' + (h >>> 0).toString(16).padStart(8, '0').slice(0, 5)
}
