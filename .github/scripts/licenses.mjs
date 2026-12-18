// Fail closed on missing metadata and unfamiliar licensing terms.
// This is a change detector. Review the corresponding distribution notices separately.
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'

const reviewed = new Set([
  'MIT', 'MIT-0', '0BSD', 'Apache-2.0', 'Apache-2.0 WITH LLVM-exception',
  'BSD-2-Clause', 'BSD-3-Clause', 'ISC', 'BlueOak-1.0.0', 'Unicode-3.0',
  'Zlib', 'Unlicense', 'CC0-1.0', 'Python-2.0', 'CC-BY-4.0', 'MPL-2.0', 'OFL-1.1',
  'MIT OR Apache-2.0 OR LGPL-2.1-or-later', // r-efi offers the MIT option
  '(MIT OR Apache-2.0) AND Unicode-3.0', 'Apache-2.0 AND MIT', 'BSD-3-Clause AND MIT',
])

const checked = new Set()
function check(id, license) {
  if (checked.has(id)) return
  checked.add(id)
  const normalized = (license || '').replace(/\s*\/\s*/g, ' OR ')
  if (reviewed.has(normalized) || normalized.split(' OR ').every(term => reviewed.has(term))) return
  console.error('Review required:', id, license ?? 'no license declared')
  process.exitCode = 1
}

const { packages } = JSON.parse(readFileSync('package-lock.json', 'utf8'))
for (const [path, pkg] of Object.entries(packages)) {
  if (path) check(path + '@' + pkg.version, pkg.license)
}

for (const crate of ['engine', 'safety', 'src-tauri']) {
  const args = ['metadata', '--format-version=1', '--locked', '--manifest-path', crate + '/Cargo.toml',
    '--filter-platform', 'x86_64-pc-windows-msvc']
  if (crate === 'safety') args.push('--all-features')
  const metadata = JSON.parse(execFileSync('cargo', args, { maxBuffer: 32 * 1024 * 1024 }))
  if (crate === 'src-tauri') {
    const safety = metadata.packages.find(pkg => pkg.name === 'ds_safety')
    const node = metadata.resolve.nodes.find(node => node.id === safety?.id)
    if (!node || !node.features.includes('managed-operations') || node.features.includes('experimental-operations')) {
      throw new Error('The desktop build must use the managed safety module without experimental adapters')
    }
  }
  for (const pkg of metadata.packages) check(pkg.id, pkg.license)
}
console.log('Checked npm lock entries and Windows crates:', checked.size)
