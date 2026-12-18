// Run after starting npm run dev:demo. Requires Playwright Chromium and ffmpeg.
import { chromium } from '@playwright/test'
import { execFileSync } from 'node:child_process'
import { readFileSync, mkdirSync, mkdtempSync, rmSync } from 'node:fs'
import { resolve } from 'node:path'
const path = 'assets/screenshots/'
for (const dir of [path, 'assets/showcase', 'assets/demo']) mkdirSync(dir, { recursive: true })
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH })
const page = await browser.newPage({
  viewport: { width: 1500, height: 980 },
  locale: 'en-US',
  reducedMotion: 'reduce',
})
page.setDefaultTimeout(6500)
const nav = (name) => page.locator('[data-nav="' + name + '"]').click()
const still = async (name) => {
  await page.mouse.move(650, 15)
  await page.waitForTimeout(450)
  await page.screenshot({ path: path + name + '.png' })
}
const home = async () => {
  await page.goto('http://localhost:1421/', { waitUntil: 'networkidle' })
  await page.waitForSelector('footer strong')
  await page.waitForSelector('.tile')
  if (!(await page.locator('footer').innerText()).includes('Demo Data'))
    throw Error('Capture only the synthetic dataset')
}
const image = (p, type = 'png') => 'data:image/' + type + ';base64,' + readFileSync(p).toString('base64')
async function poster(social) {
  const viewport = social ? { width: 1280, height: 640 } : { width: 1800, height: 1280 }
  const poster = await browser.newPage({ viewport })
  const inter = image(
    'node_modules/@fontsource-variable/inter/files/inter-latin-wght-normal.woff2',
    'woff2',
  )
  const img = image(path + 'overview.png')
  await poster.setContent(
    '<!doctype html><html><head><style>' +
      '@font-face{font-family:Inter;src:url("' +
      inter +
      '") format("woff2");font-weight:100 900}' +
      '*{box-sizing:border-box}body{height:100vh;margin:0;background:radial-gradient(ellipse at 80% 22%,#213653 0%,#121a27 45%,#0b0f17 85%);font-family:Inter;color:#f6f9ff}' +
      'body:before{content:"";position:absolute;inset:0;background-image:linear-gradient(90deg,#9bbcff09 1px,transparent 1px),linear-gradient(#9bbcff09 1px,transparent 1px);background-size:56px 56px;mask-image:linear-gradient(90deg,transparent,#000)}' +
      'section{position:absolute;left:64px;top:135px}header{display:flex;align-items:center;gap:14px;font-size:36px;font-weight:620;letter-spacing:-1.9px}header img{width:52px;margin-left:-8px}h1{font-size:48px;letter-spacing:-2.9px;font-weight:595;line-height:1.13;margin:42px 0 54px}b{color:#97caff;font-weight:inherit}p{font-size:16px;color:#acbdd5;font-weight:480;letter-spacing:0}main{position:absolute;width:794px;top:61px;left:448px}main img{width:100%;border-radius:15px;box-shadow:0 26px 70px #0008;outline:1px solid #b6d6ff42}small{display:block;text-align:center;font-size:13px;color:#9dadc5;margin-top:12px}' +
      (social
        ? ''
        : 'section{top:55px;left:0;width:100%;text-align:center}header{justify-content:center;font-size:45px}header img{width:63px}h1{margin:10px auto;font-size:66px;font-weight:570;letter-spacing:-3.4px}br{display:none}p{display:none}main{top:244px;left:156px;width:1488px}main img{border-radius:20px}small{font-size:16px}') +
      '</style></head><body><section><header><img src="' +
      image('public/brand.svg', 'svg+xml') +
      '">DiskShelf</header><h1>Make Space. <br><b>Stay Organized.</b></h1><p>Windows &nbsp; / &nbsp; Open source &nbsp; / &nbsp; v0.1.0</p></section><main><img src="' +
      img +
      '"><small>Web UI Preview · Demo Data</small></main></body></html>',
  )
  await poster.evaluate(() => document.fonts.ready)
  await poster.screenshot({ path: 'assets/showcase/' + (social ? 'social' : 'hero') + '.png' })
  await poster.close()
}
async function capture() {
  await home()
  await still('overview')
  for (const name of [
    'analyzer',
    'explorer',
    'large',
    'duplicates',
    'organizer',
    'cleanup',
    'recovery',
    'history',
    'settings',
    'migration',
  ]) {
    await nav(name)
    if (name === 'migration') {
      await page.getByRole('button', { name: 'Choose destination' }).click()
      await page.getByText('D:\\Media', { exact: true }).click()
    }
    await still(name)
  }
  await nav('settings')
  await page.getByLabel('Language').selectOption('zh-CN')
  await nav('overview')
  await still('overview-zh')
  await nav('settings')
  await page.getByLabel('语言', { exact: true }).selectOption('en')
  await poster(true)
  await poster(false)
}
async function record() {
  const temp = mkdtempSync(resolve('test-results', 'rec-'))
  try {
    await page.setViewportSize({ width: 1360, height: 840 })
    await home()
    let i = 0
    const hold = async (seconds) => {
      const start = Date.now()
      for (let j = 0; j < Math.floor(seconds * 5); j++) {
        await page.screenshot({ path: temp + '/' + String(i++).padStart(4, '0') + '.png' })
        await page.waitForTimeout(Math.max(0, start + 200 * (j + 1) - Date.now()))
      }
    }
    const click = async (locator) => {
      await locator.hover()
      await hold(0.6)
      await locator.click()
    }
    const jump = async (name) => click(page.locator('[data-nav="' + name + '"]'))
    await hold(2)
    await click(page.getByRole('button', { name: 'Scan folder' }))
    await hold(1.2)
    await click(page.getByText('C:\\Studio', { exact: true }))
    await hold(4)
    await click(page.locator('.tile').first())
    await hold(2)
    await click(page.getByRole('button', { name: 'File types', exact: true }))
    await hold(1.8)
    await jump('large')
    await hold(2.2)
    await jump('organizer')
    await hold(1.8)
    await page.locator('.dp-group select').selectOption('month')
    await hold(2)
    await jump('cleanup')
    await click(page.getByRole('button', { name: 'Scan temporary files' }))
    await hold(3.8)
    await page.locator('summary').first().click()
    await hold(2)
    await jump('recovery')
    await hold(2)
    await jump('overview')
    await hold(1)
    const filter =
      'scale=1000:-2:flags=lanczos,split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle'
    execFileSync(
      'ffmpeg',
      [
        '-hide_banner',
        '-loglevel',
        'error',
        '-y',
        '-framerate',
        '5',
        '-i',
        temp + '/%04d.png',
        '-filter_complex',
        filter,
        '-loop',
        '0',
        'assets/demo/tour.gif',
      ],
      { stdio: 'inherit' },
    )
    console.log(i / 5 + ' seconds recorded')
  } finally {
    rmSync(temp, { recursive: true, force: true })
  }
}
try {
  if (!process.argv.includes('--gif-only')) await capture()
  if (!process.argv.includes('--stills-only')) {
    mkdirSync('test-results', { recursive: true })
    await record()
  }
} finally {
  await browser.close()
}
