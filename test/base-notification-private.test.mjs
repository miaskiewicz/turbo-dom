import { test } from 'node:test';
import assert from 'node:assert/strict';
import { installDocumentBaseIntrinsics, installDocumentBaseTreeIntrinsics, documentBaseTreeChanged, documentBaseURL } from '../src/runtime/url-reflection.mjs';

test('private tree base notification bypasses page intrinsics and properties', () => {
  const doc = {__proto__: null}, base = {__proto__: null}, leaf = {__proto__: null};
  const kids = new WeakMap([[doc, [base]], [base, [leaf]], [leaf, []]]);
  const get = WeakMap.prototype.get;
  installDocumentBaseIntrinsics(() => [], () => null, () => '/assets/', node => node === base, () => null, () => null, () => false);
  installDocumentBaseTreeIntrinsics({ owner: () => doc, root: () => doc, children: node => Reflect.apply(get, kids, [node]), documentURL: () => 'https://example.test/a' });
  let hits = 0, value;
  const mapGet = WeakMap.prototype.get, mapSet = WeakMap.prototype.set, iterator = Array.prototype[Symbol.iterator];
  const href = Object.getOwnPropertyDescriptor(URL.prototype, 'href'), protocol = Object.getOwnPropertyDescriptor(URL.prototype, 'protocol');
  const poison = () => { hits++; throw Error('guest intrinsic'); };
  try {
    WeakMap.prototype.get = WeakMap.prototype.set = poison;
    Array.prototype[Symbol.iterator] = poison;
    Object.defineProperty(URL.prototype, 'href', {configurable: true, get: poison});
    Object.defineProperty(URL.prototype, 'protocol', {configurable: true, get: poison});
    documentBaseTreeChanged(doc, base, null);
    value = documentBaseURL(doc);
  } finally {
    WeakMap.prototype.get = mapGet; WeakMap.prototype.set = mapSet;
    Array.prototype[Symbol.iterator] = iterator;
    Object.defineProperty(URL.prototype, 'href', href); Object.defineProperty(URL.prototype, 'protocol', protocol);
    installDocumentBaseTreeIntrinsics(null);
  }
  assert.equal(value, 'https://example.test/assets/');
  assert.equal(hits, 0);
});

test('private tree base notification refuses incomplete providers', () => {
  assert.throws(() => installDocumentBaseTreeIntrinsics({ owner() {}, children() {}, root() {} }), /Incomplete private document base provider/);
});

test('private provider finds a base nested under a non-base node', () => {
  const doc = {__proto__:null}, wrapper = {__proto__:null}, base = {__proto__:null};
  const kids = new WeakMap([[doc,[wrapper]],[wrapper,[base]],[base,[]]]), get = WeakMap.prototype.get;
  installDocumentBaseIntrinsics(() => [], () => null, () => '/assets/', node => node === base, () => null, () => null, () => false);
  installDocumentBaseTreeIntrinsics({owner:() => doc, root:() => doc, children:node => Reflect.apply(get,kids,[node]), documentURL:() => 'https://example.test/a'});
  try { documentBaseTreeChanged(doc,wrapper,null); assert.equal(documentBaseURL(doc),'https://example.test/assets/'); }
  finally { installDocumentBaseTreeIntrinsics(null); }
});
