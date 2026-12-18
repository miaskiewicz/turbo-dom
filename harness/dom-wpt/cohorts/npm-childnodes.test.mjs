import test from 'node:test';
import assert from 'node:assert/strict';
import { NPM_CHILDNODES as file, NPM_CHILDNODES_SHA256 as hash, validNpmChildNodes } from './npm-childnodes.mjs';
import { expectsClassicHost } from './range-classic.mjs';
test('npm childNodes fixture pins source and requires provisional evidence', () => {
  assert.equal(validNpmChildNodes(file, {[file]:hash}), true);
  assert.equal(validNpmChildNodes(file, {[file]:'wrong'}), false);
  assert.equal(expectsClassicHost('npm', file), true);
  assert.equal(expectsClassicHost('browserEnv', file), false);
});
