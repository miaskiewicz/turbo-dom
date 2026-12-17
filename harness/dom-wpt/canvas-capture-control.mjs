// Reviewed classic documents. None observes the parser position. Use original WPT
// scripts and the bounded native timer adapter. Layout comes from the live tree.
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync, mkdtempSync } from 'node:fs';
import { execFileSync, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { documentScripts } from './browser-env-document.mjs';
import { makeAsyncProbe } from './browser-env-async.mjs';
const [root, host, chrome, playwright] = process.argv.slice(2);
const rev = 'e4262470e942d456c363f674c6b5eec749845aca';
const sha = (bytes) => createHash('sha256').update(bytes).digest('hex');
const cases = [
  'html/canvas/offscreen/manual/the-offscreen-canvas/offscreencanvas.transfercontrol.to.offscreen.html',
  'html/canvas/offscreen/manual/the-offscreen-canvas/offscreencanvas.placeholder.size.html',
  'mediacapture-fromelement/HTMLCanvasElement-captureStream-settings.tentative.html',
  'mediacapture-fromelement/HTMLCanvasElement-getImageData-noframe.html',
];
const bytes = (path) =>
  execFileSync('git', ['-C', root, 'show', rev + ':' + path], {
    maxBuffer: 2 ** 21,
  });
const dir = mkdtempSync(join(tmpdir(), 'canvas-capture-'));
const report = { rev, hostSha256: sha(readFileSync(host)), cases: [] };
let browser;
if (!chrome || !playwright)
  throw Error(
    'Provide WPT checkout, wpt_async_probe path, pinned Chrome executable and playwright-core module path',
  );
if (chrome) {
  const { chromium } = createRequire(import.meta.url)(playwright);
  browser = await chromium.launch({
    executablePath: chrome,
    headless: true,
    args: ['--use-mock-keychain', '--password-store=basic'],
  });
  report.chrome = {
    version: browser.version(),
    sha256: sha(readFileSync(chrome)),
  };
}
try {
  assert.deepEqual(report.chrome, {
    version: '158.0.8127.88',
    sha256: '61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97',
  });
  for (const path of cases) {
    const files = new Map([['/' + path, bytes(path)]]);
    const html = files.get('/' + path).toString();
    const scripts = [];
    for (const { source, inline } of documentScripts(html)) {
      if (source) files.set(source, bytes(source.slice(1)));
      if (source !== '/resources/testharnessreport.js')
        scripts.push(source ? files.get(source).toString() : inline);
    }
    const test = join(dir, 'test.html'),
      code = join(dir, 'probe.js');
    writeFileSync(test, html);
    writeFileSync(code, makeAsyncProbe(scripts, { output: false }));
    const row = {
      path,
      sha256: Object.fromEntries([...files].map(([key, b]) => [key, sha(b)])),
      native: {},
      npm: {},
    };
    const hashes = Object.fromEntries(
      Object.entries(row.sha256).map(([k, v]) => [k.substring(1), v]),
    );
    for (const mode of ['chrome-158', 'spec']) {
      const env = {
        ...process.env,
        TURBO_DOM_WPT_CONFORMANCE: mode,
        TURBO_DOM_WPT_CANVAS_HOST: '1',
      };
      const run = spawnSync(host, [code, test], {
        timeout: 15000,
        encoding: 'utf8',
        env,
      });
      if (
        run.status !== 0 ||
        !run.stderr.includes('turbo-dom-wpt-canvas-host-v1') ||
        !run.stderr.includes('"mode":"' + mode + '"')
      )
        throw Error(run.stderr);
      row.native[mode] = { ...JSON.parse(run.stdout), host: run.stderr.trim() };
      const npm = spawnSync(
        process.execPath,
        ['harness/dom-wpt/worker.mjs', root, path, JSON.stringify(hashes)],
        {
          encoding: 'utf8',
          timeout: 15000,
          env,
          stdio: ['ignore', 'pipe', 'pipe', 'pipe'],
        },
      );
      if (npm.status !== 0) throw Error(npm.stderr);
      const controls = npm.output[3]
        .trim()
        .split('\n')
        .map((s) => JSON.parse(s));
      assert.ok(
        controls.some((c) => c.stage === 'dom-conformance' && c.mode === mode),
      );
      row.npm[mode] = { ...JSON.parse(npm.stdout), controls };
      assert.deepEqual(row.npm[mode].resources, hashes);
    }
    report.cases.push(row);
    if (browser) {
      const page = await browser.newPage();
      await page.route('**/*', (r) => {
        const file = new URL(r.request().url()).pathname;
        if (!files.has(file)) return r.abort();
        const body =
          file === '/resources/testharnessreport.js'
            ? files.get(file).toString() +
              `
          add_completion_callback((tests,status)=>{window.__report={
            results:tests.map(({name,status,message})=>({name,status,message})),complete:{status:status.status,message:status.message}
          }});`
            : files.get(file);
        return r.fulfill({
          contentType: file.endsWith('html') ? 'text/html' : 'text/javascript',
          body,
        });
      });
      await page.goto('http://localhost/' + path);
      await page.waitForFunction(() => window.__report, undefined, {
        timeout: 10000,
      });
      row.chrome = await page.evaluate(() => window.__report);
      await page.close();
    }
  }
  console.log(JSON.stringify(report, null, 2));
  for (const [i, row] of report.cases.entries()) {
    assert.equal(row.chrome.complete.status, 0);
    assert.deepEqual(
      row.chrome.results.map((x) => x.status),
      [[0, 0, 0], [0, 1, 1, 1], [1], [0]][i],
    );
    for (const engine of [row.native, row.npm]) {
      for (const mode of ['chrome-158', 'spec']) {
        assert.equal(engine[mode].complete.status, 0);
        const expected =
          mode === 'spec'
            ? row.chrome.results.map(({ name }) => ({
                name,
                status: 0,
                message: null,
              }))
            : row.chrome.results;
        assert.deepEqual(engine[mode].results, expected);
      }
    }
  }
} finally {
  await browser?.close();
}
