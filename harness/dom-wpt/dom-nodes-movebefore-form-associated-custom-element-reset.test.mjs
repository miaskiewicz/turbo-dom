// Chrome 158 batch 3 WPT conformance: /dom/nodes/moveBefore/form-associated-custom-element-reset.html.
// Shared runner at harness/dom-wpt/batch-03-wpt-runner.mjs executes the four
// lanes (native|wasm x spec|chrome-158) and asserts every lane's subtests
// match the committed baseline here: any drift (PASS->FAIL, FAIL->PASS,
// subtest added, overall status changed) fails the gate. Improvements must
// refresh the baseline in the same commit.
//
// Also runs rust/browser-env/Chrome158 via parity_probe when the example
// binary is on disk; rtdom's ElementInternals + closest_form already handle
// cross-shadow-boundary form-owner retargeting.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { runBatch3Case } from './batch-03-wpt-runner.mjs';
import { runPerUrlSelection } from './per-url-runner.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const selection = JSON.parse(readFileSync(join(here, 'dom-nodes-movebefore-form-associated-custom-element-reset.selection.json'), 'utf8'));
const baseline = JSON.parse(readFileSync(join(here, 'dom-nodes-movebefore-form-associated-custom-element-reset.baseline.json'), 'utf8'));

test('/dom/nodes/moveBefore/form-associated-custom-element-reset.html', async (t) => {
  await runBatch3Case({ url: selection.url, baseline, t });
});

test('/dom/nodes/moveBefore/form-associated-custom-element-reset.html — rust/browser-env/Chrome158', async () => {
  const slug = 'dom-nodes-movebefore-form-associated-custom-element-reset';
  const scratch = join(tmpdir(), `turbo-dom-wpt-sel-${process.pid}-${slug}.json`);
  writeFileSync(scratch, JSON.stringify({ ...selection, slug }));
  const result = await runPerUrlSelection(scratch, { lane: 'rust/browser-env/Chrome158' });
  if (result.status === 'UNSUPPORTED') return;
  assert.equal(result.status, 'PASS', `rust lane reported ${result.status}: ${result.reason ?? ''}`);
  const expected = baseline.rustLanes['rust/browser-env/Chrome158'].subtests;
  assert.equal(result.subtests.length, expected.length);
  for (const name of expected) {
    const row = result.subtests.find((s) => s.name === name);
    assert.ok(row, `rust lane missing subtest: ${name}`);
    assert.equal(row.status, 0, `rust lane subtest FAIL: ${name}`);
  }
});
