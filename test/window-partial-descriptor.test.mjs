import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { createEnvironment } from '../src/runtime/index.mjs';

test('partial Window interface descriptors match Chrome', () => {
  const source = readFileSync(new URL('./fixtures/window-partial-descriptor-probe.js', import.meta.url), 'utf8');
  const oracle = JSON.parse(readFileSync(new URL('./fixtures/window-partial-descriptor-chrome158.json', import.meta.url), 'utf8'));
  assert.equal(oracle.chromeSha256, '61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');
  assert.equal(oracle.probeSha256, '483c8fa756a08e584ef69d8a7b48f093b60266da6a737fb4534a1aa2df7ec0fd');
  assert.equal(createHash('sha256').update(source).digest('hex'), oracle.probeSha256);
  const probe = new Function(`return (${source})`)();
  const actual = probe(() => { const env = createEnvironment('<!doctype html><body></body>'); return {window: env.window, dispose: () => env.reset()}; });
  assert.deepEqual(actual, oracle.result);
});
