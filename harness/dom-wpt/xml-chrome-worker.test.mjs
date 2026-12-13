import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { xmlMime, validateXmlPath } from './xml-chrome-worker.mjs';

test('XML worker keeps XML and XHTML media types', () => {
  assert.match(xmlMime('case.xhtml'), /^application\/xhtml\+xml/);
  assert.match(xmlMime('case.xht'), /^application\/xhtml\+xml/);
  assert.match(xmlMime('case.xml'), /^application\/xml/);
  assert.match(xmlMime('resources/testharness.js'), /^text\/javascript/);
});

test('XML worker rejects foreign paths and variants', () => {
  assert.doesNotThrow(() => validateXmlPath('dom/nodes/example.xhtml', '/dom/nodes/example.xhtml'));
  assert.throws(() => validateXmlPath('dom/../secrets.xml', '/dom/../secrets.xml'));
  assert.throws(() => validateXmlPath('dom/case.xml', '/dom/case.xml?other'));
  assert.throws(() => validateXmlPath('css/test.xml', '/css/test.xml'));
  assert.throws(() => validateXmlPath('dom/case.html', '/dom/case.html'));
});
