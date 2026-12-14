import { SOURCE as OPAQUE_HELPER_SOURCE, HELPER as OPAQUE_HELPER, isReviewedHelper } from './cohorts/opaque-unsupported-helper.mjs';
import { createServer } from 'node:http';
import { readFileSync, realpathSync } from 'node:fs';
import { extname, resolve, sep } from 'node:path';
import { createRequire } from 'node:module';

const [root, file, executable, playwrightPath] = process.argv.slice(2);
const frozen = new Map();
if (file === OPAQUE_HELPER_SOURCE) {
  const source = readFileSync(resolve(root, file)), helper = readFileSync(resolve(root, OPAQUE_HELPER));
  if (!isReviewedHelper(file, source.toString('utf8'), OPAQUE_HELPER, helper.toString('utf8'))) throw new Error('unreviewed fixture or helper bytes');
  frozen.set(realpathSync(resolve(root, file)), source);
  frozen.set(realpathSync(resolve(root, OPAQUE_HELPER)), helper);
}
const require = createRequire(resolve(playwrightPath, 'package.json'));
const { chromium } = require('playwright-core');
const server = createServer((request, response) => {
  try {
    const path = realpathSync(resolve(root, '.' + decodeURIComponent(new URL(request.url, 'http://localhost').pathname)));
    if (!path.startsWith(root + sep)) throw new Error('outside WPT root');
    let body = frozen.get(path) ?? readFileSync(path);
    if (path === resolve(root, 'resources/testharness.js')) {
      body = Buffer.concat([body, Buffer.from(`\nadd_result_callback(t => window.__wptResults.push({name:t.name,status:t.status,message:t.message}));\nadd_completion_callback((_,s) => window.__wptComplete={status:s.status,message:s.message});\n`)]);
    }
    response.setHeader('content-type', extname(path) === '.js' ? 'text/javascript' : 'text/html');
    response.end(body);
  } catch { response.statusCode = 404; response.end('missing WPT resource'); }
});
await new Promise(r => server.listen(0, '127.0.0.1', r));
const browser = await chromium.launch({ executablePath: executable, headless: true });
try {
  const page = await browser.newPage();
  await page.addInitScript(() => { window.__wptResults = []; window.__wptComplete = null; });
  await page.goto(`http://127.0.0.1:${server.address().port}/${file}`, { waitUntil: 'load' });
  await page.waitForFunction(() => window.__wptComplete !== null, null, { timeout: 10000 });
  const data = await page.evaluate(() => ({ results: window.__wptResults, complete: window.__wptComplete }));
  process.stdout.write(JSON.stringify({ file, browserVersion: browser.version(), ...data }));
} finally { await browser.close(); server.close(); }
