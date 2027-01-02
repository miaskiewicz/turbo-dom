// Runner bridge gate: `window.event` inside a vm-run WPT script must track
// env.window's current event during dispatch. Before this bridge, buildContext
// copied env.window.event by value at setup time (always undefined) and the
// sandbox's `event` stayed frozen while dispatch was live, so
// dom/events/window-event-restored-after-throwing-onerror.html failed at the
// "window.event is the outer event before the nested dispatch" assertion.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, writeFileSync, rmSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { runPerUrlSelection } from './per-url-runner.mjs';

const HERE = dirname(fileURLToPath(import.meta.url));
const WPT_ROOT = join(HERE, 'wpt-resources');
const sha256Hex = (bytes) => createHash('sha256').update(bytes).digest('hex');

test('window-event-restored-after-throwing-onerror flips FAIL->PASS (getter branch)', async () => {
  const selectionPath = join(HERE, 'dom-events-window-event-restored-after-throwing-onerror.selection.json');
  const out = await runPerUrlSelection(selectionPath, { lane: 'npm/native/chrome-158' });
  assert.equal(out.status, 'PASS', `status: ${out.status}, reason: ${out.reason}, subtests: ${JSON.stringify(out.subtests)}`);
  assert.equal(out.subtests.length, 1);
  assert.equal(out.subtests[0].status, 0, out.subtests[0].message);
});

test('bridge setter path: writing window.event from inside the vm reaches env.window', async () => {
  // Use a minimal HTML fixture: run one test that writes to window.event and
  // reads it back through env.window via a postMessage-like smuggle. The
  // simplest is to call assert through testharness, since the real harness is
  // already loaded by the runner.
  //
  // We write the fixture under wpt-resources so the runner's sha-verified
  // fixture loader accepts it; the file is scoped to this test's PID to keep
  // parallel test runs isolated.
  const slug = `probe-setter-${process.pid}`;
  const sourceFile = `dom/runner-setter-${process.pid}.html`;
  const html = `<!doctype html>
<meta charset=utf-8>
<script src=/resources/testharness.js></script>
<script src=/resources/testharnessreport.js></script>
<script>
test(() => {
  window.event = 'sentinel';
  // The bridged setter forwards to env.window.event, whose setter redefines
  // 'event' as a plain data property (see window.mjs's currentEventAccessors).
  // Reading back through the same bridged getter returns the string sentinel.
  assert_equals(window.event, 'sentinel');
}, 'window.event setter reaches env.window through the bridge');
</script>`;
  const fixturePath = join(WPT_ROOT, sourceFile);
  writeFileSync(fixturePath, html);
  const dir = mkdtempSync(join(tmpdir(), 'per-url-setter-'));
  try {
    const selectionPath = join(dir, `${slug}.selection.json`);
    writeFileSync(selectionPath, JSON.stringify({
      wptRevision: 'e4262470e942d456c363f674c6b5eec749845aca',
      slug,
      url: `/${sourceFile}`,
      source: sourceFile,
      sourceSha256: sha256Hex(Buffer.from(html)),
    }));
    const out = await runPerUrlSelection(selectionPath, { lane: 'npm/native/chrome-158' });
    assert.equal(out.status, 'PASS', `status: ${out.status}, reason: ${out.reason}, subtests: ${JSON.stringify(out.subtests)}`);
    assert.equal(out.subtests[0].status, 0, out.subtests[0].message);
  } finally {
    rmSync(fixturePath, { force: true });
    rmSync(dir, { recursive: true, force: true });
  }
});
