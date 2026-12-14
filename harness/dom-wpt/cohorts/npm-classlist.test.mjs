import test from 'node:test';
import assert from 'node:assert/strict';
import { NPM_CLASSLIST as file, NPM_CLASSLIST_SHA256 as hash, validNpmClassList, hasMutationObserver } from './npm-classlist.mjs';
import { expectsClassicHost } from './range-classic.mjs';
test('npm classList fixture pins source, requires observer and stays provisional', () => {
  assert.equal(validNpmClassList(file, {[file]:hash}), true);
  assert.equal(validNpmClassList(file, {[file]:'wrong'}), false);
  assert.equal(hasMutationObserver(file, {window:{MutationObserver:class {}}, globalKeys:['MutationObserver']}), true);
  assert.equal(hasMutationObserver(file, {window:{}, globalKeys:['MutationObserver']}), false);
  assert.equal(hasMutationObserver(file, {window:{MutationObserver:class {}}, globalKeys:[]}), false);
  assert.equal(expectsClassicHost('npm', file), true);
  assert.equal(expectsClassicHost('browserEnv', file), false);
});
