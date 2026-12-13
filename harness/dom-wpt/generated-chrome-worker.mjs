import { createServer } from 'node:http';
import { createHash } from 'node:crypto';
import { readFileSync, realpathSync } from 'node:fs';
import { createRequire } from 'node:module';
import { resolve, sep } from 'node:path';
import { assertSynchronousSource, generatedWindow, UnsupportedGeneratedTest } from './generated-window.mjs';

const [rootArg, file, variant, executable, playwrightPath] = process.argv.slice(2);
const root = realpathSync(rootArg);
const frozenSources = new Map();
function readResource(path) {
  if (frozenSources.has(path)) return frozenSources.get(path);
  const target = realpathSync(resolve(root, `.${path}`));
  if (!target.startsWith(root + sep)) throw new Error('resource outside WPT root');
  const bytes = readFileSync(target);
  frozenSources.set(path, bytes);
  return bytes;
}
let entry;
try {
  entry = generatedWindow(file, variant, readResource(`/${file}`).toString('utf8'));
  // Check helper sources too; the testharness itself implements async support.
  for (const path of entry.resources.slice(2, -1)) assertSynchronousSource(readResource(path).toString('utf8'));
  readResource('/resources/testharness.js');
  readResource('/resources/testharnessreport.js');
} catch (error) {
  if (!(error instanceof UnsupportedGeneratedTest)) throw error;
  process.stdout.write(JSON.stringify({ file, variant, outcome: 'unsupported', reason: error.message, results: [], complete: null }));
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
} finally { if (browser) await browser.close(); server.close(); }
