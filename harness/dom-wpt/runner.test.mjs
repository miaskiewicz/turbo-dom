import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { resultOutcome } from './result-status.mjs';

const worker = fileURLToPath(new URL('./worker.mjs', import.meta.url));
const runner = fileURLToPath(new URL('./run.mjs', import.meta.url));

test('worker reports individual results and completion', () => {
  const root = mkdtempSync(join(tmpdir(), 'dom-wpt-test-'));
  try {
    mkdirSync(join(root, 'resources'));
    mkdirSync(join(root, 'dom'));
    writeFileSync(join(root, 'resources', 'testharness.js'), `
      let onResult, onComplete;
      function add_result_callback(fn) { onResult = fn; }
      function add_completion_callback(fn) { onComplete = fn; }
      function test(fn, name) { try { fn(); onResult({name, status: 0}); }
        catch (e) { onResult({name, status: 1, message: e.message}); } }
      function done() { onComplete([], {status: 0}); }
    `);
    writeFileSync(join(root, 'dom', 'fixture.html'), `<!doctype html><body>
      <script src="/resources/testharness.js"></script>
      <script>test(() => {}, 'pass'); test(() => { throw Error('bad'); }, 'fail'); done();</script>
    </body>`);
    const hashes = Object.fromEntries(['dom/fixture.html','resources/testharness.js'].map(file => [file,createHash('sha256').update(readFileSync(join(root,file))).digest('hex')]));
    const run = spawnSync(process.execPath, [worker, root, 'dom/fixture.html', JSON.stringify(hashes)], { encoding: 'utf8' });
    assert.equal(run.status, 0, run.stderr);
    const report = JSON.parse(run.stdout);
    assert.deepEqual(report.results.map(({name, status}) => [name, status]), [['pass', 0], ['fail', 1]]);
    assert.equal(report.complete.status, 0);
  } finally { rmSync(root, { recursive: true, force: true }); }
});

test('runner rejects the wrong WPT revision', () => {
  const root = mkdtempSync(join(tmpdir(), 'dom-wpt-revision-'));
  try {
    spawnSync('git', ['init', '-q', root]);
    const run = spawnSync(process.execPath, [runner, '--wpt', root], { encoding: 'utf8' });
    assert.notEqual(run.status, 0);
  } finally { rmSync(root, { recursive: true, force: true }); }
});

test('runner rejects timed-out and unrun WPT subtests even when harness completes', () => {
  for (const status of [2, 3]) {
    assert.equal(resultOutcome({ complete: { status: 0 }, results: [{ status: 0 }, { status }] }), 'harness-error');
  }
  assert.equal(resultOutcome({ complete: { status: 0 }, results: [{ status: 0 }, { status: 1 }] }), 'complete');
  assert.equal(resultOutcome({ complete: { status: 1 }, results: [{ status: 0 }] }), 'harness-error');
  assert.equal(resultOutcome({ complete: { status: 0 }, results: [] }), 'harness-error');
});
