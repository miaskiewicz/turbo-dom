import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';
import { readFileSync } from 'node:fs';

// Expected compatibility result comes from the registered, pinned Chrome control.
const priority = JSON.parse(readFileSync(new URL('../harness/dom-wpt/oracles/htmlcollection-priority-chrome-158.json', import.meta.url)));

test('DOM policies coexist and survive reset and derived documents', () => {
  const chrome = createEnvironment('<body><i name=x></i><b id=x></b>');
  const spec = createEnvironment('<body><i name=x></i><b id=x></b>', {domConformance:'spec'});
  assert.equal(chrome.document.constructor, chrome.window.Document);
  assert.equal(priority.chromeVersion, '158.0.8127.88');
  for (const [env, expected] of [[chrome, priority.controls[0].chromeObserved.namedItem.toUpperCase()], [spec, priority.controls[0].standardExpected.namedItem.toUpperCase()], [chrome, 'B']]) {
    assert.equal(env.document.body.children.namedItem('x').tagName, expected);
    assert.equal(env.document.body.children.x.tagName, expected);
  }
  assert.equal(spec.document.body.children.namedItem('missing'), null);
  spec.document.body.children[1].id = 'idOnly';
  assert.equal(spec.document.body.children.namedItem('idOnly'), spec.document.body.children[1]);
  const valid = doc => assert.equal(doc.createProcessingInstruction('\ufffd', 'x').target, '\ufffd');
  const invalid = doc => assert.throws(() => doc.createProcessingInstruction('\ufffd', 'x'), {name:'InvalidCharacterError'});
  for (const env of [chrome, spec]) {
    const check = env === spec ? valid : invalid;
    check(env.document);
    check(env.document.cloneNode(false));
    check(env.document.implementation.createDocument(null, 'root'));
    check(env.document.implementation.createHTMLDocument());
    check(new env.window.Document());
    check(new env.window.HTMLDocument());
    check(new env.window.DOMParser().parseFromString('<root/>', 'application/xml'));
    env.reset();
    check(env.document);
  }
});

test('unknown DOM policy fails before parsing', () => {
  for (const mode of ['chrome', '', null, {}, 1]) assert.throws(() => createEnvironment('', {domConformance:mode}), /domConformance/);
});

test('adoption reads new owner policy without guest ownerDocument traps', () => {
  const chrome = createEnvironment('<body>');
  const spec = createEnvironment('<body>', {domConformance:'spec'});
  const parent = chrome.document.createElement('div');
  parent.innerHTML = '<i name=x></i><b id=x></b>';
  const collection = parent.children;
  assert.equal(collection.namedItem('x').tagName, 'B');
  spec.document.adoptNode(parent);
  const first = parent.children[0];
  for (const child of parent.children) Object.defineProperty(child, 'ownerDocument', {configurable:true,get(){throw new Error('guest trap');}});
  assert.equal(collection.namedItem('x'), first);
  for (const child of parent.children) Object.defineProperty(child, 'ownerDocument', {configurable:true,writable:true,value:spec.document});
  chrome.document.adoptNode(parent);
  assert.equal(collection.namedItem('x').tagName, 'B');
});

test('mode scope docs account for each registered deviation', () => {
  const registry = JSON.parse(readFileSync(new URL('../harness/dom-wpt/deviations.json', import.meta.url)));
  const docs = readFileSync(new URL('../docs/DOM-CONFORMANCE-MODES.md', import.meta.url), 'utf8');
  for (const {id} of registry.records) assert.ok(docs.includes('`'+id+'`'), id);
});
