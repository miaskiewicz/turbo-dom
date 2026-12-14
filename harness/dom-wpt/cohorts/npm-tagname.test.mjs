import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { NPM_TAGNAME, hasReviewedTagNameHost } from './npm-tagname.mjs';

test('tagName XML branch requires DOMParser in the VM global', () => {
  assert.equal(hasReviewedTagNameHost(NPM_TAGNAME, {window:{}, globalKeys:[]}), false);
  assert.equal(hasReviewedTagNameHost(NPM_TAGNAME, {window:{DOMParser() {}}, globalKeys:[]}), false);
  assert.equal(hasReviewedTagNameHost(NPM_TAGNAME, {window:{DOMParser() {}}, globalKeys:['DOMParser']}), true);
});
