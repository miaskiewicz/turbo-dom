// Correctness oracle for supported, device-grid-aligned fixed-page raster crops.
// Fractional outward rounding is our explicit API policy, tested independently.
import { readFileSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { createRequire } from 'node:module';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
const require = createRequire(import.meta.url);
const repo = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const { chromium } = require(process.env.PLAYWRIGHT_CORE || resolve(repo, '../turbo-surf/node_modules/playwright-core'));
const [chrome, output] = process.argv.slice(2);
if (!chrome || !output) throw new Error('usage: region-chrome-control.mjs CHROME OUTPUT.json');
const sha = bytes => createHash('sha256').update(bytes).digest('hex');
const officialUrl = 'https://googlechromelabs.github.io/chrome-for-testing/last-known-good-versions-with-downloads.json';
const official = await (await fetch(officialUrl)).json();
const stable = official.channels.Stable;
const browser = await chromium.launch({ executablePath: chrome, headless: true, args: ['--use-mock-keychain', '--password-store=basic'] });
try {
  if (browser.version() !== stable.version) throw new Error('selected Chrome is not current official Stable');
  const html = '<!doctype html><style>body{margin:0;background:transparent}.back{position:absolute;left:0;top:0;width:12px;height:12px;background:red}.front{position:absolute;left:4px;top:4px;width:4px;height:4px;background:blue}</style><div class=back></div><div class=front></div>';
  const cases = [];
  for (const scale of [1, 1.25, 2]) {
    const context = await browser.newContext({ viewport:{width:16,height:16},deviceScaleFactor:scale });
    const page = await context.newPage();
    await page.route('**/*', route => route.abort());
    await page.setContent(html);
    const full = await page.screenshot({ omitBackground:true });
    const clipped = await page.screenshot({ omitBackground:true,clip:{x:4,y:4,width:8,height:8} });
    cases.push({ scale, html, css_rect:{x:4,y:4,width:8,height:8},full_png:[...full],region_png:[...clipped] });
    await context.close();
  }
  writeFileSync(output, JSON.stringify({ generator:'scripts/region-chrome-control.mjs',generator_sha256:sha(readFileSync(fileURLToPath(import.meta.url))),official_url:officialUrl,official_timestamp:official.timestamp,chrome:browser.version(),executable_sha256:sha(readFileSync(chrome)),scope:'static text-free solid overlapping content; device-grid-aligned crop; no general rendering parity',cases },null,2)+'\n');
} finally { await browser.close(); }
