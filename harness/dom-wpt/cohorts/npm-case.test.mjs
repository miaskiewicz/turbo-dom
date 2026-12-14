import test from 'node:test';
import assert from 'node:assert/strict';
import { NPM_CASE, NPM_CASE_SHA256, NPM_CASE_HELPER, NPM_CASE_HELPER_SHA256, validNpmCase } from './npm-case.mjs';
import { expectsClassicHost } from './range-classic.mjs';
test('case fixture pins both inputs and needs provisional host evidence', () => {
  const resources = {[NPM_CASE]:NPM_CASE_SHA256, [NPM_CASE_HELPER]:NPM_CASE_HELPER_SHA256};
  assert.equal(validNpmCase(NPM_CASE, resources), true);
  assert.equal(validNpmCase(NPM_CASE, {...resources, [NPM_CASE_HELPER]:'wrong'}), false);
  assert.equal(validNpmCase(NPM_CASE, {...resources, [NPM_CASE]:'wrong'}), false);
  assert.equal(expectsClassicHost('npm', NPM_CASE), true);
});
