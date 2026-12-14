import test from 'node:test';
import assert from 'node:assert/strict';
import { CREATE_DOCUMENT, validCreateDocument, CREATE_HTML_DOCUMENT, validCreateHtmlDocument } from './create-document.mjs';
import { expectsClassicHost } from './range-classic.mjs';

test('document host evidence is required for both engines', () => {
  assert.equal(expectsClassicHost('npm', CREATE_DOCUMENT), true);
  assert.equal(expectsClassicHost('browserEnv', CREATE_DOCUMENT), true);
  assert.equal(expectsClassicHost('chrome', CREATE_DOCUMENT), false);
  assert.equal(validCreateDocument(CREATE_DOCUMENT, {}), false);
});


test('HTML document fixture pins both inputs and needs provisional evidence', () => {
  const file = CREATE_HTML_DOCUMENT, helper = 'dom/nodes/DOMImplementation-createHTMLDocument.js';
  const resources = {[file]:'4494f6f78f81e836eae1b8d7f7fee4fd77845a9d958a293aa33f5cb04ea7c16f', [helper]:'380b8d707db8e3722374c1c5ae9094027c5df9cc60dcfc9d51a757ae9bf70f88'};
  assert.equal(validCreateHtmlDocument(file, resources), true);
  assert.equal(validCreateHtmlDocument(file, {...resources, [file]:'wrong'}), false);
  assert.equal(validCreateHtmlDocument(file, {...resources, [helper]:'wrong'}), false);
  for (const engine of ['npm','browserEnv']) assert.equal(expectsClassicHost(engine, file), true);
});
