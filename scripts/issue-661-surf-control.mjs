// Run against a locally built Surf addon. See docs/evidence/issue-661-surf.md.
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
import assert from 'node:assert/strict';

const mode = process.argv[2] || 'controls';
if (!process.env.SURF_SHIM) throw new Error('Set SURF_SHIM to the absolute path of Surf index.mjs');
const { chromium: surf } = await import(pathToFileURL(process.env.SURF_SHIM));
const viewport = { width: 400, height: 220 };
const nested = `<style>body{margin:0;height:1000px}#outer{position:absolute;left:40px;top:100px;width:100px;height:80px;overflow:hidden;transform:translate(10px,20px)}#inner{width:80px;height:60px;transform:scale(1.5);transform-origin:0 0}#child{position:fixed;left:5px;top:7px;width:20px;height:10px;background:red}#unrelated{height:20px}</style><div id="outer"><div id="inner"><div id="child"></div></div></div><div id="unrelated"></div>`;
const reduction = `<style>body{margin:0}#parent{position:absolute;left:40px;top:30px;width:100px;height:80px;transform:translate(10px,20px)}#child{position:fixed;left:5px;top:7px;width:20px;height:10px}</style><div id="parent"><div id="child"></div></div><div id="unrelated">text</div>`;
const unsupported = {
  depth: '<div style="width:100px;height:80px;transform:rotateX(30deg)"><div style="position:fixed;width:20px;height:10px"></div></div>',
  grid: '<div style="display:grid"><div style="width:100px;height:80px;transform:translateX(1px)"><div style="position:fixed;width:20px;height:10px"></div></div></div>',
  planarLarge: '<div style="width:100px;height:80px;transform:rotateZ(0deg)"><div style="position:fixed;width:20px;height:10px"></div></div>' + '<div></div>'.repeat(256),
};
async function runNested(engine, options = {}) {
  const browser = await engine.launch(options);
  try {
    if (options.executablePath) assert.equal(browser.version(), '158.0.8127.88');
    const page = await browser.newPage({ viewport });
    await page.setContent(nested);
    const result = [];
    for (const scroll of [0, 40]) result.push(await page.evaluate((offset) => {
      window.scrollTo(0, offset);
      const rect = (id) => { const r = document.getElementById(id).getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; };
      const child = rect('child');
      return { scrollY: window.scrollY, outer: rect('outer'), inner: rect('inner'), child, unrelated: rect('unrelated'), insideHit: document.elementFromPoint(child[0]+1, child[1]+1)?.id || null, outsideHit: document.elementFromPoint(child[0]+95, child[1]+1)?.id || null };
    }, scroll));
    return result;
  } finally { await browser.close(); }
}
if (mode === 'google' || mode === 'chrome-google') {
  let engine = surf;
  let options = {};
  if (mode === 'chrome-google') {
    if (!process.env.PLAYWRIGHT_CORE || !process.env.CHROME_PATH) throw new Error('Set PLAYWRIGHT_CORE and CHROME_PATH');
    engine = createRequire(import.meta.url)(process.env.PLAYWRIGHT_CORE).chromium;
    options = { executablePath: process.env.CHROME_PATH };
  }
  const browser = await engine.launch(options);
  try {
    if (mode === 'chrome-google') assert.equal(browser.version(), '158.0.8127.88');
    const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
    if (process.env.GOOGLE_CONSENT === '1') {
      await page.context().addCookies([{ name: 'SOCS', value: 'CAI', domain: '.google.com', path: '/' }]);
    }
    const response = await page.goto('https://www.google.com/', { waitUntil: 'domcontentloaded', timeout: 30000 });
    const result = await page.evaluate(() => {
      const all = [...document.querySelectorAll('*')];
      const fixed = all.filter((node) => getComputedStyle(node).position === 'fixed');
      const transformed = fixed.filter((node) => { for (let p = node.parentElement; p; p = p.parentElement) if (getComputedStyle(p).transform !== 'none') return true; return false; });
      return { title: document.title, elementCount: all.length, fixedCount: fixed.length, transformedFixedCount: transformed.length, geometry: [document.documentElement, document.body, ...transformed.slice(0, 3)].filter(Boolean).map((node) => { try { const r = node.getBoundingClientRect(); return { tag: node.tagName, rect: [r.x, r.y, r.width, r.height] }; } catch (e) { return { tag: node.tagName, error: String(e) }; } }) };
    });
    console.log(JSON.stringify({ status: response?.status(), url: page.url(), ...result }));
  } finally { await browser.close(); }
} else if (mode === 'column') {
  if (!process.env.PLAYWRIGHT_CORE || !process.env.CHROME_PATH) throw new Error('Set PLAYWRIGHT_CORE and CHROME_PATH');
  const { chromium: chrome } = createRequire(import.meta.url)(process.env.PLAYWRIGHT_CORE);
  const html = (pseudo) => `${pseudo ? '<style>#i::after{content:"";display:block;height:100px}</style>' : ''}<body style="margin:0"><div style="display:flex;flex-direction:column;width:150px;height:50px"><div id="i" style="width:100px;height:80px;transform:translate(1px,0px)"><div id="c" style="position:fixed;left:50%;top:50%;width:20%;height:50%"></div></div></div></body>`;
  async function probe(engine, options, pseudo) {
    const browser = await engine.launch(options);
    try {
      if (options.executablePath) assert.equal(browser.version(), '158.0.8127.88');
      const page = await browser.newPage({ viewport: { width: 200, height: 200 } });
      await page.setContent(html(pseudo));
      return await page.evaluate(() => ['i','c'].map((id) => { const r = document.getElementById(id).getBoundingClientRect(); return [r.x,r.y,r.width,r.height]; }));
    } finally { await browser.close(); }
  }
  const options = { executablePath: process.env.CHROME_PATH };
  const chromeResult = await probe(chrome, options, false);
  const surfResult = await probe(surf, {}, false);
  assert.deepEqual(chromeResult, [[1,0,100,50],[51,25,20,25]]);
  assert.deepEqual(surfResult, chromeResult);
  const pseudoChrome = await probe(chrome, options, true);
  assert.deepEqual(pseudoChrome, [[1,0,100,80],[51,40,20,40]]);
  let pseudoError = '';
  try { await probe(surf, {}, true); } catch (e) { pseudoError = String(e); }
  assert.match(pseudoError, /unsupported containing block/);
  console.log(JSON.stringify({ chrome: chromeResult, surf: surfResult, pseudoChrome, pseudoError: pseudoError.split('\n')[0] }));
} else if (mode === 'controls') {
  if (!process.env.PLAYWRIGHT_CORE || !process.env.CHROME_PATH) throw new Error('Set PLAYWRIGHT_CORE and CHROME_PATH');
  const { chromium: chrome } = createRequire(import.meta.url)(process.env.PLAYWRIGHT_CORE);
  const chromeResult = await runNested(chrome, { executablePath: process.env.CHROME_PATH });
  const surfResult = await runNested(surf);
  assert.deepEqual(surfResult, chromeResult);
  const browser = await surf.launch();
  try {
    const page = await browser.newPage({ viewport });
    await page.setContent(reduction);
    const rects = await page.evaluate(() => ['parent','child','unrelated'].map((id) => { const r = document.getElementById(id).getBoundingClientRect(); return [r.x,r.y,r.width,r.height]; }));
    assert.deepEqual(rects[0], [50,50,100,80]);
    assert.deepEqual(rects[1], [55,57,20,10]);
    for (const [name, html] of Object.entries(unsupported)) {
      await page.setContent(html);
      let error = '';
      try { await page.evaluate(() => document.body.getBoundingClientRect().width); } catch (e) { error = String(e); }
      assert.match(error, /unsupported containing block/, name);
    }
    console.log(JSON.stringify({ chrome: chromeResult, surf: surfResult, reduction: rects, unsupported: Object.keys(unsupported) }));
  } finally { await browser.close(); }
} else throw new Error(`Unknown mode: ${mode}`);
