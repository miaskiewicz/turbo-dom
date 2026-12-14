import { test } from 'node:test';
import assert from 'node:assert/strict';
import { CASES, NODE_CORE_DOCUMENT_CASES } from './nodes-core-document.mjs';
import { NODE_DOCUMENT_CASES } from '../nodes-document-worker.mjs';

test('node document review is unique and has routes', () => {
  assert.equal(new Set(NODE_CORE_DOCUMENT_CASES).size,NODE_CORE_DOCUMENT_CASES.length);
  for (const row of CASES) {
    assert.ok(NODE_DOCUMENT_CASES.includes(row.path),row.path);
    assert.equal(row.support.browserEnv,'reviewed');
    assert.equal(row.support.chrome,'reviewed');
    assert.equal(row.support.npm,'unreviewed');
  }
});
