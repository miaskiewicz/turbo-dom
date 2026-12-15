import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
test('idle and detached composites collect; active abort work survives until delivery', () => {
  const control = fileURLToPath(new URL('./fixtures/abort-gc-control.mjs', import.meta.url));
  const run = spawnSync(process.execPath, ['--expose-gc', control], {encoding:'utf8', timeout:15000});
  assert.equal(run.status, 0, String(run.error || run.stderr));
  const {before, after, released, counts, requestReasons} = JSON.parse(run.stdout);
  for (const [name, alive] of Object.entries(before)) {
    const active = name.endsWith('-listener') || name.endsWith('-algorithm') || name.endsWith('-request');
    assert.equal(alive, active, name);
    assert.equal(counts[name] || 0, active ? 1 : 0, name);
    assert.equal(after[name], name.endsWith('-request'), name);
    assert.equal(released[name], false, name);
  }
  assert.ok(Object.values(requestReasons).every(Boolean));
});
