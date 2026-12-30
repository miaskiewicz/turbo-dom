// Chrome 158 control for `LayoutSnapshot::focus_ring_geometry` (miaskiewicz/turbo-dom#670).
// For each case, renders the markup in a 400x300 viewport and records the host
// element's border-box (getBoundingClientRect) plus its computed outline-offset,
// outline-width, outline-color and outline-style. Hex colours use `#rrggbbaa`
// (alpha last). `outline: auto` is admitted as a no-ring case (expected: null).
//
// Usage: node scripts/focus-ring-geometry-chrome-control.mjs --chrome PATH --out PATH
// Needs PLAYWRIGHT_CORE pointing at a playwright-core install.
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
const args = process.argv.slice(2);
const arg = (name) => args[args.indexOf(name) + 1];
if (!args.includes('--chrome') || !args.includes('--out') || !process.env.PLAYWRIGHT_CORE) {
  throw new Error('Pass --chrome, --out and PLAYWRIGHT_CORE');
}
const binarySha256 = createHash('sha256').update(readFileSync(arg('--chrome'))).digest('hex');
if (binarySha256 !== '61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97') {
  throw new Error('Unexpected Chrome binary');
}
const { chromium } = createRequire(import.meta.url)(process.env.PLAYWRIGHT_CORE);
const CASES = [
  { name: 'button-solid',            host: 'button',                           css: 'outline:2px solid red; outline-offset:4px' },
  { name: 'anchor-dashed',           host: 'a href="#"',                       css: 'display:inline-block; outline:3px dashed blue; outline-offset:0' },
  { name: 'input-dotted',            host: 'input type=text value=hi',         css: 'outline:1px dotted green; outline-offset:-1px' },
  { name: 'contenteditable-double',  host: 'div contenteditable=true',         css: 'outline:4px double orange; outline-offset:2px' },
  { name: 'button-groove',           host: 'button',                           css: 'outline:5px groove #336699; outline-offset:0' },
  { name: 'button-ridge',            host: 'button',                           css: 'outline:5px ridge #336699; outline-offset:0' },
  { name: 'button-inset',            host: 'button',                           css: 'outline:3px inset #abcdef; outline-offset:1px' },
  { name: 'button-outset',           host: 'button',                           css: 'outline:6px outset rgba(255,0,0,0.5); outline-offset:0' },
  { name: 'anchor-auto',             host: 'a href="#"',                       css: 'display:inline-block; outline:auto' },
  { name: 'input-currentcolor',      host: 'input type=text value=hi',         css: 'color:rebeccapurple; outline:2px solid currentColor; outline-offset:0' },
  { name: 'button-negative-offset',  host: 'button',                           css: 'outline:4px solid #000; outline-offset:-2px' },
  { name: 'contenteditable-wide',    host: 'div contenteditable=true',         css: 'outline:8px solid red; outline-offset:5px' },
];
const toHex = (color) => {
  const m = color.match(/^rgba?\((\d+)[,\s]+(\d+)[,\s]+(\d+)(?:[,\s]+([\d.]+))?\)$/);
  if (!m) return color;
  const h = (n) => n.toString(16).padStart(2, '0');
  const a = m[4] === undefined ? 255 : Math.round(parseFloat(m[4]) * 255);
  return `#${h(+m[1])}${h(+m[2])}${h(+m[3])}${h(a)}`;
};
const browser = await chromium.launch({
  executablePath: arg('--chrome'),
  headless: true,
  args: ['--use-mock-keychain', '--password-store=basic'],
});
try {
  if (browser.version() !== '158.0.8127.88') throw new Error('Unexpected Chrome version');
  const page = await browser.newPage({ viewport: { width: 400, height: 300 }, deviceScaleFactor: 1 });
  const cases = [];
  for (const c of CASES) {
    const bodyCss = 'body{margin:0;font:16px/1 sans-serif}';
    const markup = `<!doctype html><style>${bodyCss}</style><${c.host} data-cid="h" style="${c.css}">host</${c.host.split(' ')[0]}>`;
    await page.setContent(markup);
    const record = await page.evaluate(() => {
      const el = document.querySelector('[data-cid="h"]');
      const r = el.getBoundingClientRect();
      const cs = getComputedStyle(el);
      return {
        borderBox: [r.x, r.y, r.width, r.height],
        offset: cs.outlineOffset,
        width: cs.outlineWidth,
        color: cs.outlineColor,
        style: cs.outlineStyle,
      };
    });
    cases.push({ ...c, markup, ...record, colorHex: toHex(record.color) });
  }
  const probeSha256 = createHash('sha256').update(readFileSync(fileURLToPath(import.meta.url))).digest('hex');
  writeFileSync(
    arg('--out'),
    JSON.stringify({ browser: browser.version(), binarySha256, probeSha256, cases }, null, 2) + '\n',
  );
} finally {
  await browser.close();
}
