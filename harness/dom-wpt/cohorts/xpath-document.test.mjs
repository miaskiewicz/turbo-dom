import { test } from 'node:test';
import assert from 'node:assert/strict';
import { CASES, XPATH_DOCUMENT_CASES } from './xpath-document.mjs';

test('XPath document review stays scoped and unique', () => {
  assert.equal(new Set(XPATH_DOCUMENT_CASES).size, 19);
  assert.equal(CASES.length, XPATH_DOCUMENT_CASES.length);
  for (const row of CASES) {
    assert.ok(row.path.startsWith('domxpath/'));
    assert.equal(row.support.browserEnv, 'reviewed');
    assert.equal(row.support.npm, 'unreviewed');
    assert.equal(row.support.chrome, 'unreviewed');
  }
});
