// Chrome 158 batch 3 WPT conformance: /dom/nodes/moveBefore/moveBefore-custom-element-registry.html.
// Shared runner at harness/dom-wpt/batch-03-wpt-runner.mjs executes the four
// lanes (native|wasm x spec|chrome-158) and asserts every lane's subtests
// match the committed baseline here: any drift (PASS->FAIL, FAIL->PASS,
// subtest added, overall status changed) fails the gate. Improvements must
// refresh the baseline in the same commit.
//
// Additionally runs the rust/browser-env lane via parity_probe when the
// example binary is on disk; turbo-dom-browser-env already supports scoped
// CustomElementRegistry per shadow root, so the rust lane passes every
// subtest. The rustLanes baseline section locks that result.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { runBatch3Case } from './batch-03-wpt-runner.mjs';
import { runPerUrlSelection } from './per-url-runner.mjs';

import { writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';

const here = dirname(fileURLToPath(import.meta.url));
const selection = JSON.parse(readFileSync(join(here, 'dom-nodes-movebefore-movebefore-custom-element-registry.selection.json'), 'utf8'));
const baseline = JSON.parse(readFileSync(join(here, 'dom-nodes-movebefore-movebefore-custom-element-registry.baseline.json'), 'utf8'));

test('/dom/nodes/moveBefore/moveBefore-custom-element-registry.html', async (t) => {
  await runBatch3Case({ url: selection.url, baseline, t });
});

test('/dom/nodes/moveBefore/moveBefore-custom-element-registry.html — rust/browser-env/Chrome158', async () => {
  // per-url-runner.mjs refuses selections with no slug, so stage a slug-carrying copy.
  const slug = 'dom-nodes-movebefore-movebefore-custom-element-registry';
  const scratch = join(tmpdir(), `turbo-dom-wpt-sel-${process.pid}-${slug}.json`);
  writeFileSync(scratch, JSON.stringify({ ...selection, slug }));
  const result = await runPerUrlSelection(scratch, { lane: 'rust/browser-env/Chrome158' });
  if (result.status === 'UNSUPPORTED') {
    // parity_probe not built in this environment — don't regress CI that lacks the 158 SDK.
    return;
  }
  assert.equal(result.status, 'PASS', `rust lane reported ${result.status}: ${result.reason ?? ''}`);
  const expected = baseline.rustLanes['rust/browser-env/Chrome158'].subtests;
  assert.equal(result.subtests.length, expected.length, 'rust lane subtest count matches baseline');
  for (const name of expected) {
    const row = result.subtests.find((s) => s.name === name);
    assert.ok(row, `rust lane missing subtest: ${name}`);
    assert.equal(row.status, 0, `rust lane subtest FAIL: ${name}`);
  }
});
