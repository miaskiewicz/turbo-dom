import test from 'node:test';
import assert from 'node:assert/strict';
import { NPM_TREEWALKER, NPM_TREEWALKER_SHA256, validNpmTreeWalker } from './npm-treewalker.mjs';
import { expectsClassicHost } from './range-classic.mjs';
test('npm TreeWalker fixture requires exact bytes and remains provisional', () => {
  assert.equal(validNpmTreeWalker(NPM_TREEWALKER, {[NPM_TREEWALKER]:NPM_TREEWALKER_SHA256}), true);
  assert.equal(validNpmTreeWalker(NPM_TREEWALKER, {[NPM_TREEWALKER]:'wrong'}), false);
  assert.equal(expectsClassicHost('npm', NPM_TREEWALKER), true);
  assert.equal(expectsClassicHost('browserEnv', NPM_TREEWALKER), false);
});
