import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { createEnvironment } from '../src/runtime/index.mjs';
const evidence = JSON.parse(readFileSync(new URL('./fixtures/detached-input-activation-chrome158.json', import.meta.url)));
const source = readFileSync(new URL('./fixtures/detached-input-activation-control.js', import.meta.url), 'utf8');
test('input activation uses connectedness after click listeners like Chrome 158', () => {
  assert.equal(createHash('sha256').update(source).digest('hex'), evidence.probeSha256);
  assert.deepEqual(new Function('return ' + source)()(createEnvironment().window), evidence.cases);
});
