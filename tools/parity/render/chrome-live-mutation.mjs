#!/usr/bin/env node
// Fresh Stable live-DOM mutation geometry control; no historical file is modified.
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';

const root = fileURLToPath(new URL('../../../', import.meta.url));
const inputPath = resolve(root, 'tools/parity/render/live-mutation-input.json');
const probePath = resolve(root, 'tools/parity/render/live-mutation-probe.js');
const hash = data => createHash('sha256').update(data).digest('hex');
const phases = ['baseline', 'cssom-width', 'attribute-move', 'unrelated-sibling', 'remove-reinsert', 'cssom-shrink'];

async function main() {
  const { values } = parseArgs({ options: { chrome: { type: 'string' }, out: { type: 'string' } } });
  if (!values.chrome || !values.out || !process.env.PLAYWRIGHT_CORE) throw Error('require --chrome, new --out and PLAYWRIGHT_CORE');
  const pin = JSON.parse(readFileSync(resolve(root, 'scripts/agent/chrome-oracle-pin.json')));
  const inputBytes = readFileSync(inputPath), probe = readFileSync(probePath), binary = readFileSync(values.chrome);
  const input = JSON.parse(inputBytes), sourceHash = hash(readFileSync(new URL(import.meta.url)));
  if (pin.channel !== 'Stable' || pin.platform !== 'mac-arm64' || hash(binary) !== pin.executable_sha256) throw Error('Chrome Stable binary differs from pin');
  if (input.schema !== 1 || String(input.viewport) !== '320,240' || JSON.stringify(input.phases) !== JSON.stringify(phases) || typeof input.html !== 'string') throw Error('invalid mutation fixture');
  const require = createRequire(import.meta.url), { chromium } = require(process.env.PLAYWRIGHT_CORE);
  const playwright = require(resolve(process.env.PLAYWRIGHT_CORE, 'package.json')).version;
  mkdirSync(values.out);
  const browser = await chromium.launch({ executablePath: values.chrome, headless: true, args: ['--use-mock-keychain', '--password-store=basic', '--disable-background-networking'] });
  try {
    const runtime = await (await browser.newBrowserCDPSession()).send('Browser.getVersion');
    if (browser.version() !== pin.version || runtime.product !== `Chrome/${pin.version}` || runtime.jsVersion !== pin.v8_version) throw Error('runtime differs from pin');
    const page = await browser.newPage({ viewport: { width: 320, height: 240 }, deviceScaleFactor: 1 });
    await page.route('**/*', route => route.abort());
    await page.setContent(input.html, { waitUntil: 'load' });
    await page.addScriptTag({ content: probe.toString() });
    const environment = await page.evaluate(() => ({ viewport: [innerWidth, innerHeight], dpr: devicePixelRatio }));
    if (String(environment.viewport) !== '320,240' || environment.dpr !== 1) throw Error('wrong viewport');
    const phases = [];
    for (const phase of input.phases) {
      const rect = await page.evaluate(name => { globalThis.__parityMutate(name); const r = document.getElementById('target').getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; }, phase);
      const png = await page.screenshot();
      writeFileSync(resolve(values.out, `${phase}.png`), png, { flag: 'wx' });
      phases.push({ phase, rect, screenshotSha256: hash(png) });
    }
    if (hash(readFileSync(new URL(import.meta.url))) !== sourceHash || hash(readFileSync(inputPath)) !== hash(inputBytes) || hash(readFileSync(probePath)) !== hash(probe) || hash(readFileSync(values.chrome)) !== pin.executable_sha256) throw Error('source changed during capture');
    const report = { schema: 1, chrome: pin.version, channel: pin.channel, platform: pin.platform, binarySha256: hash(binary), runtime, playwright, viewport: input.viewport, deviceScaleFactor: 1, collectorSha256: sourceHash, probeSha256: hash(probe), inputSha256: hash(inputBytes), capturedAt: new Date().toISOString(), phases };
    writeFileSync(resolve(values.out, 'control.json'), JSON.stringify(report, null, 2) + '\n', { flag: 'wx' });
  } finally { await browser.close(); }
}
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main().catch(error => { console.error(String(error)); process.exitCode = 1; });
