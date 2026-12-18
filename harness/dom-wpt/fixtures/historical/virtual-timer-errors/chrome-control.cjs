const { chromium } = require('/private/tmp/surf-parity-tools/node_modules/playwright-core');
const { readFileSync } = require('node:fs');
const { createHash } = require('node:crypto');
const binary = '/private/tmp/turbo-dom-chrome-158/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing';
const harness = '/private/tmp/turbo-dom-wpt-checkout/resources/testharness.js';
const sha = path => createHash('sha256').update(readFileSync(path)).digest('hex');
(async () => {
  const browser = await chromium.launch({ executablePath: binary, headless: true });
  try {
    const page = await browser.newPage();
    await page.addScriptTag({ path: harness });
    const result = await page.evaluate(() => new Promise(resolve => {
      setup({ explicit_done: true });
      const rows = [], events = [];
      add_result_callback(t => rows.push([t.name, t.status, t.message]));
      add_completion_callback((_, s) => resolve({ rows, complete: [s.status, s.message], events }));
      addEventListener('error', e => events.push(e.message));
      test(() => {}, 'before');
      const later = async_test('later');
      setTimeout(() => { throw Error('timer boom'); }, 0);
      setTimeout(() => { events.push('later timer'); later.done(); done(); }, 0);
    }));
    console.log(JSON.stringify({version: browser.version(), chromeSha256: sha(binary), harnessSha256: sha(harness), sourceSha256: sha(__filename), result}, null, 2));
  } finally { await browser.close(); }
})().catch(error => { console.error(error); process.exit(1); });
