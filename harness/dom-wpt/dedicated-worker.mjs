// A narrowly reviewed, actual dedicated-worker WPT host. No emulated realms.
import { createHash } from 'node:crypto';
import { createServer } from 'node:http';
import { readFileSync, realpathSync } from 'node:fs';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
import { resolve, sep } from 'node:path';
import { generatedWindow, gitBlobHash, UnsupportedGeneratedTest, REVIEWED_ASYNC_BLOBS } from './generated-window.mjs';
import { SOURCE as ABORT_SOURCE, HELPER as ABORT_HELPER, BLOBS as ABORT_BLOBS } from './abort-any-window.mjs';
import { validChromeAsyncHelper } from './chrome-async-nodes.mjs';

// These async sources were reviewed for a real Chrome dedicated worker only.
export const WORKER_EXTRA_ASYNC_BLOBS = Object.freeze({
  'dom/observable/tentative/observable-toArray.any.js': '582bc67453ecbe03d39759f17d661485f5b688d3',
  'dom/observable/tentative/observable-takeUntil.any.js': 'c71f92e276a0f0bb6fbc1753eaad2a1bc21f92d3',
  'dom/observable/tentative/observable-some.any.js': 'b692610df329c601d38b3407eac1b242b62f9b05',
  'dom/observable/tentative/observable-forEach.any.js': 'd0948b295e8d11018b0a83a2148e7e182c891606',
});

// Exact upstream blobs only: each source and its worker global usage is reviewed.
export const REVIEWED_WORKERS = Object.freeze({
  'dom/observable/tentative/observable-finally.any.js': '298907b1b4ca8c39f1403fc31fe55e75b3f8d6fc',
  'dom/observable/tentative/observable-inspect.any.js': '24a7a5c8d4841d370bf9915a04a01ac8d4041709',
  'dom/observable/tentative/observable-constructor.any.js': 'a080e0201c4f1d31b0cdbd62f7d3e220ed5308ca',
  [ABORT_SOURCE]: ABORT_BLOBS[ABORT_SOURCE],
  'dom/abort/event.any.js': '00ff74af05b9eb4e2c342637c5ada6bdedadf58a',
  'dom/abort/AbortSignal.any.js': 'ab238ebc0cd581f090906c66b1464374f3c4d8bc',
  'dom/abort/timeout.any.js': '61b595e717c844259b6f75d9bd8b1cbd9b66d8d2',
  'dom/events/AddEventListenerOptions-passive.any.js': '8e59cf5b379f2e806fa52b82d87dd09f90c212d7',
  ...WORKER_EXTRA_ASYNC_BLOBS,
  'dom/observable/tentative/observable-catch.any.js': 'a1555225b46a57e3f84f8a4a5b3c8fa134576fd3',
  'dom/observable/tentative/observable-every.any.js': '74a344b8f78559ad9d23247a4d2dc87cf095320d',
  'dom/observable/tentative/observable-find.any.js': '0e09060fc5ac199f976f952b50e048546627b850',
  'dom/observable/tentative/observable-first.any.js': 'e6551ed3783b5cb003e768f98f8a025e17d22a92',
  'dom/observable/tentative/observable-last.any.js': '0acdafed92ec6a949c7ef6ff212a93820e368674',
  'dom/observable/tentative/observable-reduce.any.js': '18f91e34fca244505cff8f1d858192eb57ddcbe9',
  'dom/observable/tentative/observable-take.any.js': '736a08abe31ae6eaf0780e745d1dbedeb5e4d834',
  'dom/observable/tentative/observable-filter.any.js': '0a2aa36658499f30ee35d03f28536f122387d93c',
  'dom/observable/tentative/observable-map.any.js': 'a61c818bc16539f57e246126daaed64e0537638b',
  'dom/observable/tentative/observable-flatMap.any.js': '7cbfa6cb604393f5e716cb75fcab5a581983a11e',
  'dom/observable/tentative/observable-switchMap.any.js': '577ce2b748cd0c668a1d305d92462f47c8a894e7',
  'dom/observable/tentative/observable-drop.any.js': '4b15fedfd33b36090929dd6704285fc3fc6d90ed',
  'dom/observable/tentative/observable-event-target.any.js': '9f5d5541a039c4dce5ebdebc8b9b17c3a130c61f',
  'dom/events/Event-constructors.any.js': 'faa623ea92991b72742477a18471449f5382f1a8',
  'dom/events/AddEventListenerOptions-once.any.js': 'b4edd4345c5e3431d77a6ed56dc573d4000f4c43',
  'dom/events/AddEventListenerOptions-signal.any.js': 'e6a34261594bcaf43057fc46ed734bcf105d68ee',
  'dom/events/Event-isTrusted.any.js': '00bcecd0ed67a07128a2555820d6e12f72aee990',
  'dom/events/EventTarget-add-remove-listener.any.js': 'b1d7ffb3e07fbe2038f0e33a8e63173edf12234c',
  'dom/events/EventTarget-addEventListener.any.js': 'e22da4aff850a2f0042c5ecda4c844cc1852f2ec',
  'dom/events/EventTarget-constructible.any.js': '4125d23f0c965066c91d95c9ba83ac711fdabbc3',
  'dom/events/EventTarget-removeEventListener.any.js': '289dfcfbabde0f68d739a093985f4f2601665126',
});

export function dedicatedWorker(file, variant, source) {
  if (!Object.hasOwn(REVIEWED_WORKERS, file) || gitBlobHash(source) !== REVIEWED_WORKERS[file]) throw new UnsupportedGeneratedTest('worker source not reviewed at pinned blob');
  if (variant !== `/${file.replace(/\.js$/, '.worker.html')}`) throw new UnsupportedGeneratedTest('variant does not name this dedicated worker');
  const parsed = generatedWindow(file, `/${file.replace(/\.js$/, '.html')}`, source, {...REVIEWED_ASYNC_BLOBS, ...WORKER_EXTRA_ASYNC_BLOBS}, {allowInterval: file === 'dom/observable/tentative/observable-takeUntil.any.js' && gitBlobHash(source) === WORKER_EXTRA_ASYNC_BLOBS[file]});
  if (!parsed.globals.includes('dedicatedworker') && !parsed.globals.includes('worker')) throw new UnsupportedGeneratedTest('dedicated worker is not a declared global');
  const workerPath = `/${file.replace(/\.js$/, '.worker.js')}`;
  const scripts = parsed.resources.slice(2, -1);
  const quote = value => JSON.stringify(value);
  const title = source.split(/\r?\n/).filter((line, index, lines) => lines.slice(0, index).every(previous => /^\s*(?:\/\/.*)?$/.test(previous))).map(line => /^\s*\/\/\s*META:\s*title\s*=\s*(.*?)\s*$/.exec(line)?.[1]).filter(value => value !== undefined).at(-1);
  const worker = `${title === undefined ? '' : `self.META_TITLE=${quote(title)};\n`}self.GLOBAL={isWindow:function(){return false},isWorker:function(){return true},isShadowRealm:function(){return false}};\nimportScripts('/resources/testharness.js');\n${scripts.map(path => `importScripts(${quote(path)});`).join('\n')}\nimportScripts(${quote('/' + file)});\ndone();\n`;
  const html = `<!doctype html><meta charset=utf-8><script src="/resources/testharness.js"></script><script src="/resources/testharnessreport.js"></script><div id=log></div><script>fetch_tests_from_worker(new Worker(${quote(workerPath)}));</script>`;
  return { workerPath, worker, html, resources: parsed.resources };
}

export function validAbortWorkerResources(file, resources) {
  if(file !== ABORT_SOURCE) return true;
  const expected=['/resources/testharness.js','/resources/testharnessreport.js','/'+ABORT_HELPER,'/'+ABORT_SOURCE];
  return JSON.stringify([...resources.keys()]) === JSON.stringify(expected) &&
    validChromeAsyncHelper('/resources/testharness.js',resources.get('/resources/testharness.js')) &&
    validChromeAsyncHelper('/resources/testharnessreport.js',resources.get('/resources/testharnessreport.js')) &&
    gitBlobHash(resources.get('/'+ABORT_SOURCE).toString('utf8')) === ABORT_BLOBS[ABORT_SOURCE] &&
    gitBlobHash(resources.get('/'+ABORT_HELPER).toString('utf8')) === ABORT_BLOBS[ABORT_HELPER];
}

async function main() {
  const [rootArg, file, variant, executable, playwrightPath] = process.argv.slice(2);
  if (!rootArg || !file || !variant || !executable || !playwrightPath) throw new Error('usage: dedicated-worker.mjs WPT_ROOT SOURCE VARIANT CHROME PLAYWRIGHT');
  const root = realpathSync(rootArg);
  const frozen = new Map();
  function readResource(path) {
    if (frozen.has(path)) return frozen.get(path);
    const target = realpathSync(resolve(root, `.${path}`));
    if (!target.startsWith(root + sep)) throw new Error('resource outside WPT root');
    const bytes = readFileSync(target);
    frozen.set(path, bytes);
    return bytes;
  }
  let entry;
  try { entry = dedicatedWorker(file, variant, readResource('/' + file).toString('utf8')); }
  catch (error) {
    if (!(error instanceof UnsupportedGeneratedTest)) throw error;
    process.stdout.write(JSON.stringify({ file, variant, outcome: 'unsupported', reason: error.message, results: [], complete: null }));
    return;
  }
  const resources = new Map(entry.resources.map(path => [path, readResource(path)]));
  if (!validChromeAsyncHelper('/resources/testharness.js',resources.get('/resources/testharness.js')) || !validChromeAsyncHelper('/resources/testharnessreport.js',resources.get('/resources/testharnessreport.js'))) { process.stdout.write(JSON.stringify({file,variant,outcome:'unsupported',reason:'unreviewed worker harness bytes',results:[],complete:null})); return; }
  if (!validAbortWorkerResources(file, resources)) { process.stdout.write(JSON.stringify({file,variant,outcome:'unsupported',reason:'unreviewed abort worker resource closure',results:[],complete:null})); return; }
  const hashes = Object.fromEntries([...resources].map(([path, body]) => [path.slice(1), createHash('sha256').update(body).digest('hex')]));
  const require = createRequire(resolve(playwrightPath, 'package.json'));
  const { chromium } = require('playwright-core');
  const server = createServer((request, response) => {
    try {
      const url = new URL(request.url, 'http://wpt.invalid');
      if (url.search || url.hash) throw new Error('query resource unavailable');
      if (url.pathname === variant) { response.setHeader('content-type', 'text/html; charset=utf-8'); response.end(entry.html); return; }
      if (url.pathname === entry.workerPath) { response.setHeader('content-type', 'text/javascript; charset=utf-8'); response.end(entry.worker); return; }
      let body = resources.get(decodeURIComponent(url.pathname));
      if (!body) throw new Error('resource was not declared');
      if (url.pathname === '/resources/testharness.js') body = Buffer.concat([body, Buffer.from('\nif(typeof window!=="undefined"){add_result_callback(t=>window.__wptResults.push({name:t.name,status:t.status,message:t.message}));add_completion_callback((_,s)=>window.__wptComplete={status:s.status,message:s.message});}\n')]);
      response.setHeader('content-type', 'text/javascript; charset=utf-8'); response.end(body);
    } catch { response.statusCode = 404; response.end('missing WPT resource'); }
  });
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  let browser;
  try {
    browser = await chromium.launch({ executablePath: executable, headless: true });
    const end = Date.now() + 10000;
    const remaining = () => {
      const left = end - Date.now();
      if (left <= 0) { const error = new Error('test deadline expired'); error.name = 'TimeoutError'; throw error; }
      return left;
    };
    const page = await browser.newPage();
    await page.addInitScript(() => { window.__wptResults = []; window.__wptComplete = null; });
    await page.goto(`http://127.0.0.1:${server.address().port}${variant}`, { waitUntil: 'load', timeout: remaining() });
    await page.waitForFunction(() => window.__wptComplete !== null, null, { timeout: remaining() });
    const data = await page.evaluate(() => ({ results: window.__wptResults, complete: window.__wptComplete }));
    process.stdout.write(JSON.stringify({ file, variant, resources: hashes, browserVersion: browser.version(), ...data }));
  } catch (error) {
    if (error.name !== 'TimeoutError') throw error;
    process.stdout.write(JSON.stringify({ file, variant, outcome: 'timeout', reason: 'Chrome timed out', results: [] }));
  } finally { if (browser) await browser.close(); server.close(); }
}
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main();
