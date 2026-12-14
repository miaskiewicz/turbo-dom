import test from 'node:test';
import assert from 'node:assert/strict';
import { NPM_DOCUMENT_CONSTRUCTOR as file, NPM_DOCUMENT_CONSTRUCTOR_SHA256 as hash, validNpmDocumentConstructor } from './npm-document-constructor.mjs';
import { expectsClassicHost } from './range-classic.mjs';
test('npm Document constructor fixture pins source and requires provisional evidence', () => {
  assert.equal(validNpmDocumentConstructor(file, {[file]:hash}), true);
  assert.equal(validNpmDocumentConstructor(file, {[file]:'wrong'}), false);
  assert.equal(expectsClassicHost('npm', file), true);
  assert.equal(expectsClassicHost('browserEnv', file), false);
});
