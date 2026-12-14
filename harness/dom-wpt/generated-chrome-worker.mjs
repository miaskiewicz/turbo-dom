import { snapshotResources } from './resource-snapshot.mjs';
import { createServer } from 'node:http';
import { createHash } from 'node:crypto';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import { assertSynchronousSource, generatedWindow, UnsupportedGeneratedTest, REVIEWED_ASYNC_BLOBS } from './generated-window.mjs';
import { CHROME_ASYNC_NODES, chromeAsyncNode, validChromeAsyncHelper } from './chrome-async-nodes.mjs';

const [rootArg, file, variant, executable, playwrightPath, expectedArg] = process.argv.slice(2);
let snapshot;
try { snapshot = snapshotResources(rootArg, file, JSON.parse(expectedArg)); }
catch (error) {
  await new Promise(resolve => process.stdout.write(JSON.stringify({file,variant,outcome:'harness-error',reason:`resource snapshot: ${error.message}`,resourceMismatch:true,observedResources:error.observedResources ?? {},resources:error.observedResources ?? {},results:[],complete:null}),resolve));
  process.exit(0);
}
const frozenSources = snapshot.frozen;
function readResource(path) {
  const bytes = frozenSources.get(path);
  if (!bytes) throw new UnsupportedGeneratedTest('resource absent from preflight closure');
  return bytes;
}
let entry;
try {
  const source = readResource(`/${file}`).toString('utf8');
  const nodeAsync = chromeAsyncNode(file, variant, source);
  entry = generatedWindow(file, variant, source, {...REVIEWED_ASYNC_BLOBS, ...CHROME_ASYNC_NODES});
  if (nodeAsync && entry.resources.some(path => path !== `/${file}` && !validChromeAsyncHelper(path, readResource(path)))) throw new UnsupportedGeneratedTest('reviewed Chrome async helper changed');
  // Check helper sources too; the testharness itself implements async support.
  for (const path of entry.resources.slice(2, -1)) assertSynchronousSource(readResource(path).toString('utf8'));
  readResource('/resources/testharness.js');
  readResource('/resources/testharnessreport.js');
} catch (error) {
  if (!(error instanceof UnsupportedGeneratedTest)) throw error;
  process.stdout.write(JSON.stringify({ file, variant, outcome: 'unsupported', reason: error.message, results: [], complete: null }));
  process.exit(0);
}
if (JSON.stringify([...new Set(entry.resources)].sort()) !== JSON.stringify([...frozenSources.keys()].sort())) {
  await new Promise(resolve => process.stdout.write(JSON.stringify({file,variant,outcome:'harness-error',reason:'generated resource closure mismatch',resourceMismatch:true,observedResources:snapshot.observed,resources:snapshot.observed,results:[],complete:null}),resolve));
  process.exit(0);
}
const resources = new Map(entry.resources.map(path => [path, readResource(path)]));
const resourceHashes = Object.fromEntries([...resources].map(([path, body]) => [path.slice(1), createHash('sha256').update(body).digest('hex')]));
const require = createRequire(resolve(playwrightPath, 'package.json'));
const { chromium } = require('playwright-core');
const server = createServer((request, response) => {
  try {
    const url = new URL(request.url, 'http://wpt.invalid');
    if (url.search || url.hash) throw new Error('query resource unavailable');
    if (url.pathname === variant) {
      response.setHeader('content-type', 'text/html; charset=utf-8');
      response.end(entry.html);
      return;
    }
    let body = resources.get(decodeURIComponent(url.pathname));
    if (!body) throw new Error('resource was not declared');
    if (url.pathname === '/resources/testharness.js') {
      body = Buffer.concat([body, Buffer.from('\nadd_result_callback(t => window.__wptResults.push({name:t.name,status:t.status,message:t.message}));\nadd_completion_callback((_,s) => window.__wptComplete={status:s.status,message:s.message});\n')]);
    }
    response.setHeader('content-type', 'text/javascript; charset=utf-8');
    response.end(body);
  } catch { response.statusCode = 404; response.end('missing WPT resource'); }
});
await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
let browser;
try {
  browser = await chromium.launch({ executablePath: executable, headless: true });
  const page = await browser.newPage();
  await page.addInitScript(() => { window.__wptResults = []; window.__wptComplete = null; });
  await page.goto(`http://127.0.0.1:${server.address().port}${variant}`, { waitUntil: 'load' });
  await page.waitForFunction(() => window.__wptComplete !== null, null, { timeout: 10000 });
  const data = await page.evaluate(() => ({ results: window.__wptResults, complete: window.__wptComplete }));
  process.stdout.write(JSON.stringify({ file, variant, resources: resourceHashes, browserVersion: browser.version(), ...data }));
} catch (error) {
  if (error?.name !== 'TimeoutError') throw error;
  process.stdout.write(JSON.stringify({ file, variant, outcome:'timeout', reason:'Chrome fixture timed out', results:[], complete:null }));
} finally { if (browser) await browser.close(); server.close(); }
