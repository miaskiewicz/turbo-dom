import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { CASES } from './css-selector-query.mjs';
import { DOCUMENT_CASES } from '../browser-env-document.mjs';

test('CSS selector API cohort stays separate and routes authored DOM', () => {
  assert.equal(new Set(CASES.map(row => row.path)).size, CASES.length);
  for (const row of CASES) {
    assert.ok(row.path.startsWith('css/selectors/'));
    assert.equal(row.support.chrome, 'reviewed');
    assert.equal(row.support.npm, 'reviewed');
    assert.equal(row.support.browserEnv, 'reviewed');
    if (!row.path.endsWith('has-matches-to-uninserted-elements.html')) assert.ok(DOCUMENT_CASES.includes(row.path), row.path);
  }
});
