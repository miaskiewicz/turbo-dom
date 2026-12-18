import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { AbortSignal } from '../src/runtime/abort.mjs';
const source = readFileSync(new URL('./fixtures/abort-timeout-conversion-control.js', import.meta.url), 'utf8');
const evidence = JSON.parse(readFileSync(new URL('./fixtures/abort-timeout-conversion-chrome158.json', import.meta.url)));
test('timeout Web IDL coercion and range match Chrome 158', () => {
  assert.equal(createHash('sha256').update(source).digest('hex'), evidence.probeSha256);
  assert.deepEqual(new Function('return ' + source)()(AbortSignal), evidence.result);
});
