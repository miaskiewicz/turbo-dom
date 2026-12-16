import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { readFileSync } from 'node:fs';
import { createEnvironment, Document } from '../src/runtime/index.mjs';

const fields = ['xmlEncoding', 'xmlStandalone', 'xmlVersion'];
test('legacy XML document properties follow the owning profile', () => {
  const chrome = createEnvironment('<body>', { domConformance: 'chrome-158' });
  const spec = createEnvironment('<body>', { domConformance: 'spec' });
  try {
    const xml = chrome.document.implementation.createDocument(null, 'root');
    const specXml = spec.document.implementation.createDocument(null, 'root');
    for (const name of fields) {
      assert.equal(Object.hasOwn(chrome.window.Document.prototype, name), true);
      assert.equal(name in chrome.document, true);
      assert.equal(name in spec.document, false);
      assert.equal(name in specXml, false);
      const descriptor = Object.getOwnPropertyDescriptor(chrome.window.Document.prototype, name);
      assert.throws(() => descriptor.get.call({}), TypeError);
    }
    assert.equal(chrome.document.xmlEncoding, null);
    assert.equal(chrome.document.xmlStandalone, false);
    assert.equal(chrome.document.xmlVersion, null);
    chrome.document.xmlStandalone = true;
    assert.equal(chrome.document.contentType, 'text/xml');
    assert.equal(chrome.document.cloneNode(false).contentType, 'text/xml');
    chrome.document.xmlStandalone = false;
    assert.equal(chrome.document.contentType, 'text/html');
    assert.equal(xml.xmlVersion, '1.0');
    const parsed = new chrome.window.DOMParser().parseFromString('<?xml version="1.0" encoding="ISO-8859-1" standalone="yes"?><root/>', 'application/xml');
    assert.equal(parsed.xmlEncoding, 'ISO-8859-1');
    assert.equal(parsed.xmlStandalone, true);
    assert.equal(parsed.xmlVersion, '1.0');
    for (const copy of [parsed.cloneNode(false), parsed.cloneNode(true)]) {
      assert.equal(copy.xmlEncoding, null);
      assert.equal(copy.xmlStandalone, false);
      assert.equal(copy.xmlVersion, '1.0');
    }
    xml.xmlStandalone = true;
    assert.equal(xml.xmlStandalone, true);
    assert.equal(chrome.document.xmlStandalone, false);
    assert.equal(xml.contentType, 'application/xml');
    xml.xmlVersion = '1.0';
    assert.equal(xml.xmlVersion, '1.0');
    assert.throws(() => { xml.xmlVersion = '1.1'; }, { name: 'NotSupportedError' });
    assert.equal(new Document().xmlVersion, null);
  } finally { chrome.reset(); spec.reset(); }
});
test('legacy XML accessor brands ignore a replaced TypeError', () => {
  const env = createEnvironment('<body>', { domConformance: 'chrome-158' });
  const NativeTypeError = globalThis.TypeError;
  let calls = 0;
  try {
    const getter = Object.getOwnPropertyDescriptor(env.window.Document.prototype, 'xmlVersion').get;
    globalThis.TypeError = function () { calls++; throw Error('guest'); };
    assert.throws(() => getter.call({}), NativeTypeError);
    assert.equal(calls, 0);
  } finally { globalThis.TypeError = NativeTypeError; env.reset(); }
});
test('spec Document filtering adds no inherited array setter calls', () => {
  for (const mode of ['chrome-158', 'spec']) createEnvironment('<body>', { domConformance: mode }).reset();
  function count(mode) {
    let calls = 0, env;
    try {
      Object.defineProperty(Array.prototype, '0', { configurable: true, set(value) {
        calls++; Object.defineProperty(this, '0', { value, writable: true, enumerable: true, configurable: true });
      } });
      env = createEnvironment('<body>', { domConformance: mode });
    } finally { delete Array.prototype[0]; }
    env.reset();
    return calls;
  }
  assert.equal(count('spec'), count('chrome-158'));
});
test('legacy XML accessors match the pinned Chrome control', () => {
  const source = readFileSync(new URL('../scripts/document-xml-properties-probe.js', import.meta.url), 'utf8');
  const control = JSON.parse(readFileSync(new URL('../docs/evidence/dom-conformance-v0.8.11/document-xml-properties-control/chrome158-v1.json', import.meta.url), 'utf8'));
  const env = createEnvironment('<body>', { domConformance: 'chrome-158' });
  try {
    const actual = Function('document', 'Document', 'DOMParser', `return ${source}`)(env.document, env.window.Document, env.window.DOMParser);
    assert.deepEqual(actual, control.result);
  } finally { env.reset(); }
});
test('legacy XML clone and setter metadata match pinned Chrome', () => {
  const env = createEnvironment('<body>', { domConformance: 'chrome-158' });
  try {
    for (const kind of ['clone', 'setter-kind', 'setter-sequence']) {
      const source = readFileSync(new URL(`../scripts/document-xml-${kind}-probe.js`, import.meta.url), 'utf8');
      const control = JSON.parse(readFileSync(new URL(`../docs/evidence/dom-conformance-v0.8.11/document-xml-${kind}-control/chrome158-v1.json`, import.meta.url), 'utf8'));
      const actual = Function('document', 'Document', 'HTMLDocument', 'XMLDocument', 'DOMParser', `return ${source}`)(env.document, env.window.Document, env.window.HTMLDocument, env.window.XMLDocument, env.window.DOMParser);
      assert.equal(actual.length, control.result.length);
      for (let i = 0; i < actual.length; i++) {
        assert.deepEqual(actual[i].outcome, control.result[i].outcome);
        assert.deepEqual(actual[i].mutation, control.result[i].mutation);
        for (const key of ['source', 'shallow', 'deep', 'derived', 'before', 'after']) {
          if (!control.result[i][key]) continue;
          for (const field of ['contentType', 'xmlEncoding', 'xmlStandalone', 'xmlVersion']) {
            assert.equal(actual[i][key][field], control.result[i][key][field], `${kind} row ${i}: ${key}.${field}`);
          }
        }
      }
    }
  } finally { env.reset(); }
});
