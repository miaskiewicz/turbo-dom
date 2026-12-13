import { test } from 'node:test';
import assert from 'node:assert/strict';
import { CASES, NODE_MOVE_BEFORE_CASES } from './nodes-move-before.mjs';
import { NODE_DOCUMENT_CASES } from '../nodes-document-worker.mjs';

test('reviewed moveBefore fixtures route to the document worker', () => {
  assert.equal(new Set(NODE_MOVE_BEFORE_CASES).size, 3);
  for (const row of CASES) {
    assert.ok(NODE_DOCUMENT_CASES.includes(row.path));
    assert.equal(row.support.browserEnv, 'reviewed');
    assert.equal(row.support.chrome, 'reviewed');
    assert.equal(row.support.npm, 'unreviewed');
  }
});
