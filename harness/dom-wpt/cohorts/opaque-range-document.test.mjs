import { test } from 'node:test';
import assert from 'node:assert/strict';
import { CASES, OPAQUE_RANGE_CASES } from './opaque-range-document.mjs';
import { DOCUMENT_CASES } from '../browser-env-document.mjs';

test('OpaqueRange review remains narrowly scoped', () => {
  assert.deepEqual(OPAQUE_RANGE_CASES, ['dom/ranges/tentative/OpaqueRange-validation.html']);
  assert.equal(CASES.length, 1);
  assert.ok(DOCUMENT_CASES.includes(CASES[0].path));
  assert.deepEqual(CASES[0].support, {npm:'reviewed', browserEnv:'reviewed', chrome:'reviewed'});
});
