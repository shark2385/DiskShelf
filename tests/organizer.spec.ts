import { test, expect } from '@playwright/test'
import { connect } from './bridge'

test.beforeEach(async ({ page }) => {
  await connect(page)
  await page.goto('/')
  await page.getByRole('button', { name: 'Choose folder' }).click()
  await expect(page.locator('.tile').first()).toBeVisible()
  await page.locator('[data-nav="organizer"]').click()
})

test('ordered rules persist, preview real matching files, and apply only after consent', async ({
  page,
}) => {
  const editor = page.locator('.sort-rules')
  await editor.locator('summary').click()
  for (const dest of ['First', 'Preferred']) {
    await editor.getByRole('button', { name: 'Add rule' }).click()
    await editor.getByLabel('Rule name').fill(dest)
    await editor.getByLabel('Source subfolder').fill('Documents')
    await editor.getByLabel('Destination subfolder').fill(dest)
    await editor.getByLabel('Extensions').fill('.TXT, pdf')
    await editor.getByLabel('Max MiB').fill('1')
    await editor.getByLabel('Exclude paths containing').fill('乙')
  }
  await editor.getByRole('button', { name: 'Higher priority' }).click()
  await editor.getByRole('button', { name: 'Save rules' }).click()
  const matches = editor.getByRole('button', { name: 'Review matches' })
  await expect(matches).toBeEnabled()
  await page.locator('[data-nav="tasks"]').click()
  await page.locator('[data-nav="organizer"]').click()
  await editor.locator('summary').click()
  await expect(editor.getByLabel('Rule name')).toHaveValue('Preferred')
  await matches.click()
  const dialog = page.getByRole('dialog')
  await expect(dialog).toContainText('1 ready')
  await expect(dialog).toContainText(/Preferred.甲\.txt/)
  await expect(dialog).not.toContainText('乙.txt')
  const commit = dialog.getByRole('button', { name: 'Confirm changes' })
  await expect(commit).toBeDisabled()
  await dialog.getByRole('checkbox', { name: /reviewed the paths/i }).check()
  await commit.click()
  await expect(dialog).toContainText('1 completed')
  await dialog.getByRole('button', { name: 'Open recovery center' }).click()
  await expect(page.locator('.work-history')).toContainText('Organizer rules')
})

test('cross-page preview retains explicit selections without opting in later pages', async ({
  page,
}) => {
  const preview = page.locator('.dp-preview')
  await preview.getByRole('button', { name: 'Clear checks' }).click()
  const item = preview.locator('.dp-row input:enabled').last()
  await item.check()
  await preview.getByRole('button', { name: 'Next page' }).click()
  await expect(preview.locator('.dp-pages')).toContainText('51')
  await expect(preview.locator('.dp-summary')).toContainText('1 selected')
  await item.check()
  await preview.getByRole('button', { name: 'Previous page' }).click()
  await expect(preview.locator('.dp-pages')).toContainText('1–50')
  await expect(item).toBeChecked()
  await expect(preview.locator('.dp-summary')).toContainText('2 selected')
  await preview.getByRole('button', { name: 'Review changes' }).click()
  await expect(page.getByRole('dialog')).toContainText('2 ready')
})
