import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
const [chromePath, playwrightPath] = process.argv.slice(2);
if (!chromePath || !playwrightPath) throw new Error('Pass Chrome executable and playwright-core module path');
const sha = path => createHash('sha256').update(readFileSync(path)).digest('hex');
const chromeSha = sha(chromePath);
if (chromeSha !== '61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97') throw new Error('Chrome pin mismatch');
const { chromium } = await import(pathToFileURL(playwrightPath));
const browser = await chromium.launch({ executablePath: chromePath, headless: true });
try {
  const version = browser.version();
  if (version !== '158.0.8127.88') throw new Error('Chrome version mismatch');
  const page = await browser.newPage();
  const observed = await page.evaluate(() => {
    const root = document.createElement('div');
    root.innerHTML = '<i name="bar"></i><b id="bar"></b>';
    return { namedItem: root.children.namedItem('bar').localName, property: root.children.bar.localName };
  });
  const test = { kind:'direct', id:'htmlcollection-name-before-id' };
  console.log(JSON.stringify({ schema:1, chromeVersion:version, chromeExecutableSha256:chromeSha,
    collector:{ path:'scripts/htmlcollection-priority-chrome-control.mjs', sha256:sha(new URL(import.meta.url)) },
    controls:[{ id:'name-before-id', test, standardExpected:{ namedItem:'i', property:'i' }, chromeObserved:observed }],
  }, null, 2));
} finally { await browser.close(); }
