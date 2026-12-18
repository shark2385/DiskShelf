// Resolve repository links relative to each Markdown file on a case-sensitive runner.
import { statSync, readFileSync } from 'node:fs'
import { dirname, resolve, sep } from 'node:path'

const root = process.cwd()
const documents = [
  'README.md', 'README.zh-CN.md', 'INSTALL.zh-CN.md', 'release-kit/KNOWN_ISSUES.md', 'CODE_OF_CONDUCT.md', 'CONTRIBUTING.md', 'SECURITY.md',
  'PRIVACY.md', 'ROADMAP.md', 'CHANGELOG.md', 'ARCHITECTURE.md', 'THIRD_PARTY_NOTICES.md', 'docs/cleanup-rule.md', 'docs/disk-weather.md', 'docs/visual-assets.md',
  ...['BUILD_REPORT', 'TEST_REPORT', 'SECURITY_AUDIT', 'GITHUB_PUBLISH_INFO', 'RELEASE_NOTES',
    'DOT_HANDOFF', 'RELEASE_CHECKLIST'].map(name => 'release-kit/' + name + '.md'),
]

function verify(path, origin) {
  if (!path.startsWith(root + sep)) throw new Error('Path outside repository: ' + path)
  const found = statSync(path, { throwIfNoEntry: false })
  if (!found || (found.isFile() && !found.size)) {
    console.error('Missing or empty:', path, 'in', origin)
    process.exitCode = 1
  }
}
for (const file of documents) {
  const path = resolve(file)
  verify(path, 'documentation manifest')
  const markdown = readFileSync(path, 'utf8')
  for (const match of markdown.matchAll(/(?:\]\(|(?:src|href)=["'])([^"')\s]+)/g)) {
    const ref = match[1].split(/[?#]/)[0]
    if (!ref || /^(https?:|mailto:)/.test(ref)) continue
    verify(resolve(dirname(path), decodeURIComponent(ref)), file)
  }
}
for (const file of ['LICENSE', 'THIRD_PARTY_LICENSES.txt', 'package-lock.json', 'engine/Cargo.lock', 'safety/Cargo.lock', 'src-tauri/Cargo.lock',
  '.github/workflows/ci.yml', '.github/workflows/release.yml', '.github/ISSUE_TEMPLATE/bug_report.yml',
  '.github/ISSUE_TEMPLATE/feature_request.yml', '.github/PULL_REQUEST_TEMPLATE.md',
  'assets/screenshots/weather-brief.png','assets/screenshots/weather-share.png','assets/screenshots/operation-review.png', 'assets/branding/icon.ico', 'assets/branding/logo.svg', 'assets/showcase/hero.png', 'assets/showcase/social.png']) {
  verify(resolve(file), 'distribution manifest')
}
const social = readFileSync('assets/showcase/social.png')
if (social.readUInt32BE(16) !== 1280 || social.readUInt32BE(20) !== 640) {
  throw new Error('Social preview must measure 1280 × 640')
}
if (!process.exitCode) console.log('Checked relative links, required distribution files and social image size.')
