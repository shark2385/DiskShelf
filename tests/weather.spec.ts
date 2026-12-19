import { test, expect } from '@playwright/test'
import { DatabaseSync } from 'node:sqlite'
import { join } from 'node:path'
import { existsSync, mkdirSync, readdirSync } from 'node:fs'
import { connect } from './bridge'

test('five independent volume reads produce a forecast only after enough observed time', async ({
  page,
}, testInfo) => {
  // The bridge creates a fresh TempDir. Isolate it below this test's output
  // directory so this test can shift *only* its observation clock. The app
  // still reads each capacity from the OS and computes all forecasts in Rust.
  const sandbox = testInfo.outputPath('bridge')
  mkdirSync(sandbox, { recursive: true })
  const keys = ['TMPDIR', 'TMP', 'TEMP']
  const saved = keys.map((key) => process.env[key])
  try {
    for (const key of keys) process.env[key] = sandbox
    await connect(page)
  } finally {
    keys.forEach((key, i) => {
      if (saved[i] === undefined) delete process.env[key]
      else process.env[key] = saved[i]
    })
  }
  await page.goto('/')
  const card = page.locator('.weather')
  await expect(card.locator('.wx-steps .filled')).toHaveCount(1)
  const files = readdirSync(sandbox, { withFileTypes: true })
    .filter((d) => d.isDirectory() && !d.isSymbolicLink())
    .map((d) => join(sandbox, d.name, 'app', 'weather.sqlite3'))
    .filter((p) => existsSync(p))
  expect(files).toHaveLength(1)
  const db = new DatabaseSync(files[0])
  try {
    const advance = db.prepare(`UPDATE daily
      SET day=date(day,?), at=at-?, first_at=first_at-?
      WHERE day=(SELECT MAX(day) FROM daily)`)
    const refresh = page.getByRole('button', { name: 'Refresh drives' })
    for (let n = 4; n >= 1; n--) {
      expect(advance.run('-' + n + ' days', n * 86400, n * 86400).changes).toBeGreaterThan(0)
      await refresh.click()
      if (n > 1) {
        await expect(card.locator('.wx-steps .filled')).toHaveCount(6 - n)
        await expect(card.locator('.wx-days')).toHaveCount(0)
      }
    }
    await expect(card.locator('.wx-days > div')).toHaveCount(5)
    await expect(card.locator('.wx-days small').first()).toContainText(/[0-9]/)
    await card.getByRole('button', { name: 'Daily briefing', exact: true }).click()
    const dialog = page.getByRole('dialog')
    await dialog.getByLabel('Warn if projected to fill within').selectOption('14')
    await expect(dialog.getByLabel('Warn if projected to fill within')).toHaveValue('14')
    await dialog.getByRole('button', { name: 'Weather history' }).click()
    await expect(dialog.locator('.wx-trend circle')).toHaveCount(5)
    await page.keyboard.press('Escape')
    await page.reload()
    await card.getByRole('button', { name: 'Daily briefing', exact: true }).click()
    await expect(dialog.getByLabel('Warn if projected to fill within')).toHaveValue('14')
    await page.keyboard.press('Escape')
    // Keep the older readings in history. The progress indicator must start
    // over after inactivity instead of counting all historical rows.
    db.exec("UPDATE daily SET day=date(day,'-10 days'),at=at-864000,first_at=first_at-864000")
    await refresh.click()
    await expect(card.locator('.wx-steps .filled')).toHaveCount(1)
    await expect(card.locator('.wx-days')).toHaveCount(0)
    await card.getByRole('button', { name: 'Weather history' }).click()
    await expect(dialog.locator('.wx-trend circle')).toHaveCount(6)
  } finally {
    db.close()
  }
})
