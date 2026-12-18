import test from 'node:test';
import assert from 'node:assert/strict';
import { NPM_REPLACECHILD as file, NPM_REPLACECHILD_RESOURCES as resources, validNpmReplaceChild } from './npm-replacechild.mjs';
import { expectsClassicHost } from './range-classic.mjs';
test('npm replaceChild pins both inputs and stays provisional', () => {
  assert.equal(validNpmReplaceChild(file, resources), true);
  for (const name of Object.keys(resources)) assert.equal(validNpmReplaceChild(file, {...resources, [name]:'wrong'}), false);
  assert.equal(expectsClassicHost('npm', file), true);
  assert.equal(expectsClassicHost('browserEnv', file), false);
});
