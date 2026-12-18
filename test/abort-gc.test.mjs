import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
test('idle and detached composites collect; active abort work survives until delivery', () => {
  const control = fileURLToPath(new URL('./fixtures/abort-gc-control.mjs', import.meta.url));
  const run = spawnSync(process.execPath, ['--expose-gc', control], {encoding:'utf8', timeout:15000});
  assert.equal(run.status, 0, String(run.error || run.stderr));
  const {before, after, released, counts, requestReasons} = JSON.parse(run.stdout);
  // Native Request owns source retention. Measure that host without runtime imports.
  const hostControl = fileURLToPath(new URL('../harness/dom-wpt/native-abort-gc-proof.mjs', import.meta.url));
  const hostRun = spawnSync(process.execPath, ['--expose-gc', hostControl, '--family=native'], {encoding:'utf8', timeout:15000});
  assert.equal(hostRun.status, 0, String(hostRun.error || hostRun.stderr));
  const host = JSON.parse(hostRun.stdout);
  assert.equal(host.runtimeImported, false);
  assert.deepEqual(host.result.before, {idle:false, listener:true, request:true});
  assert.deepEqual(host.result.counts, {listener:1, request:1});
  assert.deepEqual(host.result.requestReasons, [true]);
  for (const phase of ['before', 'after', 'released']) {
    const actual = {before, after, released}[phase];
    for (const mode of ['idle', 'listener', 'request']) {
      assert.equal(actual['native-' + mode], host.result[phase][mode], phase + ': native-' + mode);
    }
  }
  for (const [name, alive] of Object.entries(before)) {
    const active = name.endsWith('-listener') || name.endsWith('-algorithm') || name.endsWith('-request');
    assert.equal(alive, active, name);
    assert.equal(counts[name] || 0, active ? 1 : 0, name);
    const hostListener = name === 'native-listener';
    const request = name.endsWith('-request');
    assert.equal(after[name], request ? host.result.after.request : hostListener && host.result.after.listener, name);
    assert.equal(released[name], hostListener && host.result.released.listener, name);
  }
  assert.ok(Object.values(requestReasons).every(Boolean));
});
