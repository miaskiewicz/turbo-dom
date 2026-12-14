import test from 'node:test';
import assert from 'node:assert/strict';
import { NPM_INSERTBEFORE as file, NPM_INSERTBEFORE_RESOURCES as resources, validNpmInsertBefore } from './npm-insertbefore.mjs';
import { expectsClassicHost } from './range-classic.mjs';
test('npm insertBefore pins every input and stays provisional', () => {
  assert.equal(validNpmInsertBefore(file, resources), true);
  for (const name of Object.keys(resources)) assert.equal(validNpmInsertBefore(file, {...resources, [name]:'wrong'}), false);
  assert.equal(expectsClassicHost('npm', file), true);
  assert.equal(expectsClassicHost('browserEnv', file), false);
});
