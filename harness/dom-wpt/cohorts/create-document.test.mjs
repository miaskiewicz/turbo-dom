import test from 'node:test';
import assert from 'node:assert/strict';
import { CREATE_DOCUMENT, validCreateDocument } from './create-document.mjs';
import { expectsClassicHost } from './range-classic.mjs';

test('document host evidence is required for both engines', () => {
  assert.equal(expectsClassicHost('npm', CREATE_DOCUMENT), true);
  assert.equal(expectsClassicHost('browserEnv', CREATE_DOCUMENT), true);
  assert.equal(expectsClassicHost('chrome', CREATE_DOCUMENT), false);
  assert.equal(validCreateDocument(CREATE_DOCUMENT, {}), false);
});
