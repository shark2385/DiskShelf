// Original mark. The upper and lower shelves trace the curve of a D.
import { Resvg } from '@resvg/resvg-js'
import { mkdirSync, writeFileSync } from 'node:fs'
const a = 'assets/branding/',
  i = 'src-tauri/icons/'
for (const path of [a, i, 'public']) mkdirSync(path, { recursive: true })
const logo = (
  background,
  colors,
) => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 96 96" width="1024" height="1024">
<title>DiskShelf</title>
${background ? `<rect width="96" height="96" rx="22" fill="${background}"/>` : ''}
<path fill="${colors[0]}" d="M17 21q0-4 4-4h26v62H21q-4 0-4-4z"/>
<path fill="${colors[1]}" d="M53 17c16 1 27 12 28 28H53z"/>
<path fill="${colors[2]}" d="M53 51h28c-1 16-12 27-28 28z"/>
</svg>\n`
const colors = ['#a2d3ff', '#71b4fa', '#448ae0']
const dark = logo('#131a25', colors),
  transparent = logo(null, colors)
for (const p of [a + 'logo.svg', a + 'logo-dark.svg']) writeFileSync(p, dark)
writeFileSync(a + 'logo-light.svg', logo('#edf5ff', ['#1c548f', '#3276c4', '#579fe9']))
writeFileSync('public/brand.svg', transparent)
const png = (source, width) =>
  new Resvg(source, { fitTo: { mode: 'width', value: width } }).render().asPng()
writeFileSync(a + 'logo-transparent.png', png(transparent, 1024))
writeFileSync(a + 'logo.png', png(dark, 1024))
const sizes = [16, 24, 32, 48, 64, 128, 256]
const dir = Buffer.alloc(6 + sizes.length * 16)
dir.writeUInt16LE(1, 2)
dir.writeUInt16LE(sizes.length, 4)
const parts = [dir]
let offset = dir.length
for (const [k, n] of sizes.entries()) {
  const data = png(dark, n),
    pos = 6 + 16 * k
  dir[pos] = dir[pos + 1] = n % 256
  dir.writeUInt16LE(1, pos + 4)
  dir.writeUInt16LE(32, pos + 6)
  dir.writeUInt32LE(data.length, pos + 8)
  dir.writeUInt32LE(offset, pos + 12)
  parts.push(data)
  offset += data.length
}
for (const path of [a, i]) writeFileSync(path + 'icon.ico', Buffer.concat(parts))
for (const n of [...sizes, 512, 1024]) writeFileSync(a + n + 'x' + n + '.png', png(dark, n))
for (const [name, n] of [
  ['icon', 512],
  ['32x32', 32],
  ['128x128', 128],
  ['128x128@2x', 256],
])
  writeFileSync(i + name + '.png', png(dark, n))
