import { test } from 'node:test';
import assert from 'node:assert/strict';
import { CASES, RANGE_SHADOW_TENTATIVE_CASES } from './range-shadow-tentative.mjs';
import { RANGE_LOAD_CASES } from '../ranges-load-worker.mjs';

test('tentative shadow Range fixtures use reviewed load worker', () => {
  assert.equal(RANGE_SHADOW_TENTATIVE_CASES.length, 3);
  assert.equal(new Set(RANGE_SHADOW_TENTATIVE_CASES).size, 3);
  for (const row of CASES) {
    assert.ok(RANGE_LOAD_CASES.includes(row.path));
    assert.deepEqual(row.support, { npm:'reviewed', browserEnv:'reviewed', chrome:'reviewed' });
  }
});
