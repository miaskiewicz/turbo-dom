// Chrome 158 batch 3 WPT conformance: /dom/nodes/moveBefore/form-associated-custom-element-reset.html.
// Shared runner at harness/dom-wpt/batch-03-wpt-runner.mjs executes the four
// lanes (native|wasm x spec|chrome-158) and asserts every lane's subtests
// match the committed baseline here: any drift (PASS->FAIL, FAIL->PASS,
// subtest added, overall status changed) fails the gate. Improvements must
// refresh the baseline in the same commit.
import { test } from 'node:test';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { runBatch3Case } from './batch-03-wpt-runner.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const selection = JSON.parse(readFileSync(join(here, 'dom-nodes-movebefore-form-associated-custom-element-reset.selection.json'), 'utf8'));
const baseline = JSON.parse(readFileSync(join(here, 'dom-nodes-movebefore-form-associated-custom-element-reset.baseline.json'), 'utf8'));

test('/dom/nodes/moveBefore/form-associated-custom-element-reset.html', async (t) => {
  await runBatch3Case({ url: selection.url, baseline, t });
});
