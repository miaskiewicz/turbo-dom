import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { tmpdir } from 'node:os';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const worker = fileURLToPath(new URL('./worker.mjs', import.meta.url));
const digest = value => createHash('sha256').update(value).digest('hex');

test('npm worker rejects changed fixture, helper, harness and reporter before execution', () => {
  const root = mkdtempSync(join(tmpdir(), 'wpt-npm-input-'));
  try {
    mkdirSync(join(root, 'dom/nodes'), {recursive:true});
    mkdirSync(join(root, 'resources'), {recursive:true});
    const inputs = {
      'dom/nodes/example.html':'<script src="/resources/testharness.js"></script><script src="/resources/testharnessreport.js"></script><script src="helper.js"></script><script>while(true){}</script>',
      'dom/nodes/helper.js':'',
      'resources/testharness.js':'',
      'resources/testharnessreport.js':'',
    };
    for (const [file, value] of Object.entries(inputs)) writeFileSync(join(root, file), value);
    const expected = Object.fromEntries(Object.entries(inputs).map(([file, value]) => [file, digest(value)]));
    for (const file of Object.keys(inputs)) {
      writeFileSync(join(root, file), inputs[file] + ' ');
      const run = spawnSync(process.execPath, [worker, root, 'dom/nodes/example.html', JSON.stringify(expected)], {encoding:'utf8',timeout:3000});
      assert.equal(run.status, 0, run.stderr);
      const result = JSON.parse(run.stdout);
      assert.equal(result.outcome, 'harness-error');
      assert.equal(result.resourceMismatch, true);
      assert.notEqual(result.observedResources[file], expected[file]);
      assert.deepEqual(result.results, []);
      writeFileSync(join(root, file), inputs[file]);
    }
    rmSync(join(root, 'dom/nodes/helper.js'));
    const missing = spawnSync(process.execPath, [worker, root, 'dom/nodes/example.html', JSON.stringify(expected)], {encoding:'utf8',timeout:3000});
    const missingResult = JSON.parse(missing.stdout);
    assert.equal(missingResult.resourceMismatch, true);
    assert.equal(missingResult.readErrors[0].file, 'dom/nodes/helper.js');
    writeFileSync(join(root, 'dom/nodes/helper.js'), inputs['dom/nodes/helper.js']);
    const altered = {...expected, 'dom/nodes/extra.js':digest('')};
    const run = spawnSync(process.execPath, [worker, root, 'dom/nodes/example.html', JSON.stringify(altered)], {encoding:'utf8',timeout:3000});
    assert.equal(JSON.parse(run.stdout).resourceMismatch, true);
  } finally { rmSync(root, {recursive:true,force:true}); }
});
