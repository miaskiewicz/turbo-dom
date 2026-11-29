#!/usr/bin/env node
// Fresh Stable capture of selected text-free inputs from the historical paint corpus.
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';
import { inflateSync } from 'node:zlib';

const root = fileURLToPath(new URL('../../../', import.meta.url));
const CORPUS = 'crates/turbo-dom-raster/tests/fixtures/paint_chrome156.json';
const FONT = 'crates/turbo-dom-layout/assets/fonts/liberation-serif/LiberationSerif-Regular.ttf';
const CORPUS_SHA = 'd48653f7e5d2e47b9bb71408c84c7c38da453fa16e5b8e03edc6c50593be14de';
const FONT_SHA = '9caef765d2e891c10dd73658894f01e660fe0c1c83e0bda7d6edf561d8f623d4';
const IDS = ['caption-top', 'clip-partial', 'clip-descendants', 'icb-fixed-bottom-right', 'paint-round-border'];
const sha = (bytes) => createHash('sha256').update(bytes).digest('hex');

// Based on scripts/paint-chrome-control.mjs; reject unsupported output rather than
// silently reading a mismatched colour model or filtered row.
export function decodePng(png) {
  if (!png.subarray(0, 8).equals(Buffer.from('89504e470d0a1a0a', 'hex'))) throw Error('bad PNG signature');
  let off = 8, idat = [], width, height, channels;
  while (off + 12 <= png.length) {
    const len = png.readUInt32BE(off), end = off + 12 + len;
    if (end > png.length) throw Error('truncated PNG chunk');
    const type = png.toString('latin1', off + 4, off + 8), data = png.subarray(off + 8, off + 8 + len);
    if (type === 'IHDR') {
      width = data.readUInt32BE(0); height = data.readUInt32BE(4);
      if (data[8] !== 8 || ![2, 6].includes(data[9]) || data[12] !== 0) throw Error('unsupported PNG format');
      channels = data[9] === 6 ? 4 : 3;
    }
    if (type === 'IDAT') idat.push(data);
    off = end;
  }
  if (width !== 1280 || height !== 800 || !channels || !idat.length) throw Error('unexpected PNG size');
  const raw = inflateSync(Buffer.concat(idat)), stride = width * channels;
  if (raw.length !== (stride + 1) * height) throw Error('bad PNG raw length');
  const pixels = Buffer.alloc(stride * height);
  for (let y = 0; y < height; y++) {
    const filter = raw[y * (stride + 1)]; if (filter > 4) throw Error('bad PNG filter');
    for (let i = 0; i < stride; i++) {
      const x = raw[y * (stride + 1) + 1 + i], a = i >= channels ? pixels[y * stride + i - channels] : 0;
      const b = y ? pixels[(y - 1) * stride + i] : 0, c = i >= channels && y ? pixels[(y - 1) * stride + i - channels] : 0;
      const p = a + b - c, pa = Math.abs(p - a), pb = Math.abs(p - b), pc = Math.abs(p - c);
      const v = filter === 0 ? x : filter === 1 ? x + a : filter === 2 ? x + b : filter === 3 ? x + ((a + b) >> 1) : x + (pa <= pb && pa <= pc ? a : pb <= pc ? b : c);
      pixels[y * stride + i] = v & 255;
    }
  }
  return (x, y) => { if (!Number.isInteger(x) || !Number.isInteger(y) || x < 0 || y < 0 || x >= width || y >= height) throw Error('pixel out of range'); return [...pixels.subarray(y * stride + x * channels, y * stride + x * channels + 3)]; };
}

export function inputs(corpus) {
  if (!Array.isArray(corpus.cases)) throw Error('missing corpus cases');
  return IDS.map(id => {
    const matches = corpus.cases.filter(row => row.id === id);
    if (matches.length !== 1 || matches[0].assets.length !== 0 || !matches[0].probes.length) throw Error(`invalid case ${id}`);
    return matches[0];
  });
}

async function main() {
  const { values } = parseArgs({ options: { chrome: { type: 'string' }, out: { type: 'string' } } });
  if (!values.chrome || !values.out || !process.env.PLAYWRIGHT_CORE) throw Error('require --chrome, new --out directory and PLAYWRIGHT_CORE');
  const pin = JSON.parse(readFileSync(resolve(root, 'scripts/agent/chrome-oracle-pin.json')));
  const binary = readFileSync(values.chrome), corpusBytes = readFileSync(resolve(root, CORPUS)), font = readFileSync(resolve(root, FONT));
  if (pin.channel !== 'Stable' || pin.platform !== 'mac-arm64' || sha(binary) !== pin.executable_sha256 || sha(corpusBytes) !== CORPUS_SHA || sha(font) !== FONT_SHA) throw Error('binary, input or font pin mismatch');
  const rows = inputs(JSON.parse(corpusBytes)), scriptSha = sha(readFileSync(new URL(import.meta.url)));
  const require = createRequire(import.meta.url), { chromium } = require(process.env.PLAYWRIGHT_CORE);
  const playwrightVersion = require(resolve(process.env.PLAYWRIGHT_CORE, 'package.json')).version;
  mkdirSync(values.out); // exclusive: preserve old recordings, including symlinks
  const browser = await chromium.launch({ executablePath: values.chrome, headless: true, args: ['--use-mock-keychain', '--password-store=basic', '--disable-background-networking'] });
  try {
    const runtime = await (await browser.newBrowserCDPSession()).send('Browser.getVersion');
    if (browser.version() !== pin.version || runtime.product !== `Chrome/${pin.version}` || runtime.jsVersion !== pin.v8_version) throw Error('runtime differs from pin');
    const page = await browser.newPage({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
    await page.route('**/*', route => route.abort());
    const cases = [];
    for (const row of rows) {
      await page.setContent(row.html, { waitUntil: 'load' });
      await page.addStyleTag({ content: `@font-face{font-family:"Liberation Serif";src:url(data:font/ttf;base64,${font.toString('base64')})}` });
      const environment = await page.evaluate(async () => { const faces = await document.fonts.load('16px "Liberation Serif"'); if (!faces.length) throw Error('fixture font did not load'); await document.fonts.ready; return { viewport: [innerWidth, innerHeight], dpr: devicePixelRatio }; });
      if (String(environment.viewport) !== '1280,800' || environment.dpr !== 1) throw Error('unexpected viewport');
      const boxes = await page.evaluate(() => [...document.querySelectorAll('[data-cid]')].map(el => { const b = el.getBoundingClientRect(), r = n => Math.round(n * 1000) / 1000; return { cid: el.dataset.cid, x: r(b.x), y: r(b.y), width: r(b.width), height: r(b.height) }; }));
      const png = await page.screenshot(), pixel = decodePng(png), probes = row.probes.map(({x,y}) => ({ x, y, rgb: pixel(x, y) }));
      writeFileSync(resolve(values.out, `${row.id}.png`), png, { flag: 'wx' });
      cases.push({ id: row.id, html: row.html, boxes, probes, screenshotSha256: sha(png) });
    }
    if (sha(readFileSync(new URL(import.meta.url))) !== scriptSha || sha(readFileSync(resolve(root, CORPUS))) !== CORPUS_SHA || sha(readFileSync(resolve(root, FONT))) !== FONT_SHA || sha(readFileSync(values.chrome)) !== pin.executable_sha256) throw Error('source or binary changed');
    const report = { schema: 1, chrome: pin.version, channel: pin.channel, platform: pin.platform, binarySha256: sha(binary), runtime, playwrightVersion, viewport: [1280, 800], deviceScaleFactor: 1, collectorSha256: scriptSha, sourceCorpusSha256: CORPUS_SHA, fontSha256: FONT_SHA, capturedAt: new Date().toISOString(), cases };
    writeFileSync(resolve(values.out, 'control.json'), `${JSON.stringify(report, null, 2)}\n`, { flag: 'wx' });
  } finally { await browser.close(); }
}
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main().catch(error => { console.error(String(error)); process.exitCode = 1; });
