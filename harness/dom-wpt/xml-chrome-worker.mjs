import { snapshotResources } from './resource-snapshot.mjs';
// Pinned WPT XML/XHTML document worker. Runs original files in Chrome; it does
// not translate XML into HTML or provide an emulated namespace/parser model.
import { createServer } from 'node:http';
import { realpathSync } from 'node:fs';
import { extname, resolve } from 'node:path';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';

export function xmlMime(path) {
  const ext = extname(path).toLowerCase();
  if (ext === '.js') return 'text/javascript; charset=utf-8';
  if (ext === '.xhtml' || ext === '.xht') return 'application/xhtml+xml';
  if (ext === '.xml') return 'application/xml';
  if (ext === '.html' || ext === '.htm') return 'text/html; charset=utf-8';
  return 'application/octet-stream';
}

export function validateXmlPath(source, variant) {
  if (!/^(?:dom|domxpath)\/[A-Za-z0-9_./-]+\.(?:xml|xhtml|xht)$/.test(source) ||
      source.split('/').includes('..') || variant !== `/${source}`) {
    throw new Error('unsupported XML source or variant');
  }
}

async function run([rootArg, source, variant, executable, playwrightPath, expectedArg]) {
  validateXmlPath(source, variant);
  let snapshot;
  try { snapshot = snapshotResources(rootArg, source, JSON.parse(expectedArg)); }
  catch (error) {
    await new Promise(resolve => process.stdout.write(JSON.stringify({file:source,variant,outcome:'harness-error',reason:`resource snapshot: ${error.message}`,resourceMismatch:true,observedResources:error.observedResources ?? {},resources:error.observedResources ?? {},results:[],complete:null}),resolve));
    return;
  }
  const {frozen,observed} = snapshot;
  const require = createRequire(resolve(playwrightPath, 'package.json'));
  const { chromium } = require('playwright-core');
  const server = createServer((request, response) => {
    try {
      const url = new URL(request.url, 'http://localhost');
      if (url.search) throw new Error('unsupported resource variant');
      const path = decodeURIComponent(url.pathname);
      let body = frozen.get(path);
      if (!body) throw new Error('resource was not declared');
      if (path === '/resources/testharness.js') {
        body = Buffer.concat([body, Buffer.from(`\nadd_result_callback(t => window.__wptResults.push({name:t.name,status:t.status,message:t.message}));\nadd_completion_callback((_,s) => window.__wptComplete={status:s.status,message:s.message});\n`)]);
      }
      response.setHeader('content-type', xmlMime(path));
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
    process.stdout.write(JSON.stringify({ file: source, variant, browserVersion: browser.version(), resources:observed, ...data }));
  } finally { if (browser) await browser.close(); server.close(); }
}

if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) await run(process.argv.slice(2));
