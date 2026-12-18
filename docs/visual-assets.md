# Visual assets and reproducible capture

The DiskShelf mark is a three-part D with a vertical divider and an open shelf. Small icons use the same silhouette so the gaps remain legible. The source geometry is in `scripts/icons.mjs`. Running `node scripts/icons.mjs` after `npm ci` generates all SVG, PNG and multi-resolution ICO assets for the application and repository.

To reproduce the product shots, install Playwright Chromium, make ffmpeg available, start `npm run dev:demo`, and run `node scripts/showcase.mjs` in another terminal. A compatible system Chromium can be selected through CHROMIUM_PATH. The optional arguments `--stills-only` and `--gif-only` limit the capture. Keep the local demo on port 1421. The capture checks the demo label before recording. It uses generated sample entries, a simulated folder picker, and real React screens. No user files are read or uploaded.

- [Chinese overview](../assets/screenshots/overview-zh.png) and [English overview](../assets/screenshots/overview.png)
- [Folder tree](../assets/screenshots/explorer.png), [treemap](../assets/screenshots/analyzer.png) and [recovery limitations](../assets/screenshots/recovery.png)
- [README visual](../assets/showcase/hero.png) and [1280 × 640 repository cover](../assets/showcase/social.png)
- [Recorded interaction](../assets/demo/tour.gif)

The desktop build excludes the fixture adapter. Never substitute simulated screenshots for Windows runtime or data-integrity evidence.
