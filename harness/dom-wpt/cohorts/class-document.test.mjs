import { test } from 'node:test';
import assert from 'node:assert/strict';
import { CASES, CLASS_DOCUMENT_CASES } from './class-document.mjs';
import { NODE_DOCUMENT_CASES } from '../nodes-document-worker.mjs';

test('reviewed class fixtures have authored-document routes', () => {
  assert.equal(new Set(CLASS_DOCUMENT_CASES).size, 27);
  for (const row of CASES) {
    assert.ok(NODE_DOCUMENT_CASES.includes(row.path), row.path);
    assert.equal(row.support.browserEnv, 'reviewed');
    assert.equal(row.support.chrome, 'reviewed');
  }
});
