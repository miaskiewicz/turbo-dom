import { test } from 'node:test';
import assert from 'node:assert/strict';
import { CASES, RANGE_LOAD_NPM_CASES } from './range-load-npm.mjs';

test('range load npm review is scoped and unique', () => {
  assert.equal(RANGE_LOAD_NPM_CASES.length, 6);
  assert.equal(new Set(RANGE_LOAD_NPM_CASES).size, RANGE_LOAD_NPM_CASES.length);
  for (const row of CASES) {
    assert.equal(row.support.npm, 'reviewed');
    assert.equal(row.support.browserEnv, 'unreviewed');
    assert.equal(row.support.chrome, 'unreviewed');
  }
});
