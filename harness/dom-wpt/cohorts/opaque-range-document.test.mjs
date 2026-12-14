import { test } from 'node:test';
import assert from 'node:assert/strict';
import { CASES, OPAQUE_RANGE_CASES } from './opaque-range-document.mjs';
import { DOCUMENT_CASES } from '../browser-env-document.mjs';

test('OpaqueRange review remains narrowly scoped', () => {
  assert.equal(OPAQUE_RANGE_CASES.length, 7);
  assert.equal(CASES.length, 7);
  for (const row of CASES) {
    const pending = row.path.endsWith('OpaqueRange-disconnect.html') || row.path.endsWith('OpaqueRange-programmatic-updates.html');
    assert.equal(DOCUMENT_CASES.includes(row.path), !pending);
    assert.deepEqual(row.support, {npm:'reviewed', browserEnv:pending ? 'unreviewed' : 'reviewed', chrome:'reviewed'});
  }
});

test('headless output leaves result status and names intact', async (t) => {
  const { mkdtempSync, mkdirSync, writeFileSync, readFileSync, rmSync } = await import('node:fs');
  const { tmpdir } = await import('node:os');
  const { join } = await import('node:path');
  const { spawnSync } = await import('node:child_process');
  const { fileURLToPath } = await import('node:url');
  const { createHash } = await import('node:crypto');
  const root = mkdtempSync(join(tmpdir(), 'wpt-opaque-output-'));
  try {
    mkdirSync(join(root, 'resources'), {recursive:true});
    mkdirSync(join(root, 'dom/ranges/tentative'), {recursive:true});
    const wpt = process.env.WPT_TEST_ROOT;
    if (!wpt) { t.skip('set WPT_TEST_ROOT to the pinned checkout'); return; }
    writeFileSync(join(root, 'resources/testharness.js'), readFileSync(join(wpt, 'resources/testharness.js')));
    const html = `<script src="/resources/testharness.js"></script><body></body><script>document.body.innerHTML='<p>reset</p>';test(()=>assert_true(true),'pass');test(()=>assert_true(false),'fail');</script>`;
    writeFileSync(join(root, 'dom/ranges/tentative/OpaqueRange-basic.html'), html);
    const worker = fileURLToPath(new URL('../worker.mjs', import.meta.url));
    const fixture = 'dom/ranges/tentative/OpaqueRange-basic.html';
    const hash = data => createHash('sha256').update(data).digest('hex');
    const resources = {[fixture]:hash(html),'resources/testharness.js':hash(readFileSync(join(root,'resources/testharness.js')))};
    const run = spawnSync(process.execPath, [worker, root, fixture, JSON.stringify(resources)], {encoding:'utf8'});
    assert.equal(run.status, 0, run.stderr);
    const result = JSON.parse(run.stdout);
    assert.equal(result.complete.status, 0);
    assert.deepEqual(result.results.map(({name,status})=>[name,status]), [['pass',0],['fail',1]]);
    if (process.env.WPT_DOCUMENT_PROBE) {
      const documentWorker = fileURLToPath(new URL('../browser-env-document.mjs', import.meta.url));
      const native = spawnSync(process.execPath, [documentWorker, root, 'dom/ranges/tentative/OpaqueRange-basic.html', process.env.WPT_DOCUMENT_PROBE], {encoding:'utf8'});
      assert.equal(native.status, 0, native.stderr);
      const nativeResult = JSON.parse(native.stdout);
      assert.equal(nativeResult.complete.status, 0);
      assert.deepEqual(nativeResult.results.map(({name,status})=>[name,status]), [['pass',0],['fail',1]]);
    }
  } finally { rmSync(root, {recursive:true,force:true}); }
});

test('combined plan keeps pending native routes unsupported', async () => {
  const { plan, readCohorts } = await import('../battery-plan.mjs');
  const { fileURLToPath } = await import('node:url');
  const paths = ['dom/ranges/tentative/OpaqueRange-disconnect.html','dom/ranges/tentative/OpaqueRange-programmatic-updates.html'];
  const files = paths.map(path => ({path,type:'testharness',variants:[{url:`/${path}`,metadata:[]}]}));
  const rows = plan(files, await readCohorts(fileURLToPath(new URL('.', import.meta.url))));
  for (const row of rows) assert.deepEqual(row.support, {npm:'reviewed',browserEnv:'unsupported',chrome:'reviewed'});
});
