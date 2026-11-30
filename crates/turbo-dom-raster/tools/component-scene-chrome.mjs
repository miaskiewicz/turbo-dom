#!/usr/bin/env node
// Offline page fixtures; only the official current Stable metadata check uses network.
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

const root = fileURLToPath(new URL('../../../', import.meta.url));
const { values } = parseArgs({ options: { chrome: { type: 'string' }, out: { type: 'string' } } });
const hash = (bytes) => createHash('sha256').update(bytes).digest('hex');
const metadataUrl = 'https://googlechromelabs.github.io/chrome-for-testing/last-known-good-versions.json';
const probePath = resolve(root, 'crates/turbo-dom-raster/tests/fixtures/component-scene-probe.js');
const pin = JSON.parse(readFileSync(resolve(root, 'scripts/agent/chrome-oracle-pin.json')));
const sourceHash = hash(readFileSync(new URL(import.meta.url)));
const probe = readFileSync(probePath);
if (!values.chrome || !values.out || !process.env.PLAYWRIGHT_CORE) throw Error('require --chrome --out and PLAYWRIGHT_CORE');
const binaryHash = hash(readFileSync(values.chrome));
const response = await fetch(metadataUrl);
if (!response.ok) throw Error('official Stable metadata unavailable');
const official = await response.json();
if (official.channels.Stable.version !== pin.version || pin.channel !== 'Stable' || binaryHash !== pin.executable_sha256) throw Error('current Stable or binary differs from reviewed pin');
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE);
mkdirSync(values.out);
const browser = await chromium.launch({ executablePath: values.chrome, headless: true, args: ['--use-mock-keychain', '--password-store=basic', '--disable-background-networking'] });
try {
  const runtime = await (await browser.newBrowserCDPSession()).send('Browser.getVersion');
  if (runtime.product !== `Chrome/${pin.version}` || runtime.jsVersion !== pin.v8_version) throw Error('runtime differs from reviewed pin');
  const page = await browser.newPage({ viewport: { width: 100, height: 100 }, deviceScaleFactor: 1 });
  await page.route('**/*', (route) => route.abort());
  const cases = [];
  for (const name of ['light', 'light-relative', 'light-transformed-item', 'light-static-block', 'open', 'closed']) {
    await page.setContent('<!doctype html><html><head></head><body></body></html>');
    await page.addScriptTag({ content: probe.toString() });
    const captured = await page.evaluate((name) => globalThis.__captureComponentScene(name), name);
    const full = await page.screenshot({ omitBackground: true });
    const isolatedRect = await page.evaluate(() => globalThis.__isolateComponentScene());
    if (JSON.stringify(isolatedRect) !== JSON.stringify(captured.selectedRect)) throw Error('isolation changed geometry');
    const isolated = await page.screenshot({ omitBackground: true });
    writeFileSync(resolve(values.out, `${name}-full.png`), full, { flag: 'wx' });
    writeFileSync(resolve(values.out, `${name}-isolated.png`), isolated, { flag: 'wx' });
    const probeCases = {
      light: [[5, 5], [15, 15], [45, 15], [65, 45], [95, 95]],
      'light-relative': [[5, 5], [15, 15], [45, 15], [65, 45], [95, 95]],
      'light-transformed-item': [[5, 5], [15, 15], [45, 15], [65, 45], [95, 95]],
      'light-static-block': [[5, 5], [15, 15], [45, 35], [65, 45], [95, 95]],
    };
    const probes = probeCases[name] ?? [[5, 5], [15, 15], [35, 15], [55, 35], [95, 95]];
    cases.push({ ...captured, probes, fullSha256: hash(full), isolatedSha256: hash(isolated) });
  }
  if (hash(readFileSync(values.chrome)) !== binaryHash || hash(readFileSync(probePath)) !== hash(probe) || hash(readFileSync(new URL(import.meta.url))) !== sourceHash) throw Error('input changed during capture');
  const report = { schema: 1, capturedAt: new Date().toISOString(), officialMetadataUrl: metadataUrl, official, chrome: pin.version, binaryHash, runtime, viewport: [100, 100], dpr: 1, sourceHash, probeHash: hash(probe), cases };
  writeFileSync(resolve(values.out, 'component-scene-chrome158.json'), `${JSON.stringify(report, null, 2)}\n`, { flag: 'wx' });
} finally { await browser.close(); }
