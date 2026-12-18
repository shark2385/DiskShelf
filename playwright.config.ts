import { defineConfig } from '@playwright/test'
export default defineConfig({
  testDir: 'tests',
  workers: 1,
  timeout: 30000,
  expect: { timeout: 6000 },
  reporter: 'list',
  use: {
    baseURL: 'http://localhost:1421',
    viewport: { width: 1360, height: 868 },
    locale: 'en-US',
    reducedMotion: 'reduce',
    launchOptions: { executablePath: process.env.CHROMIUM_PATH },
  },
  webServer: {
    command: 'npx --no-install vite --port 1421 --strictPort',
    url: 'http://localhost:1421',
    reuseExistingServer: !process.env.CI,
  },
})
