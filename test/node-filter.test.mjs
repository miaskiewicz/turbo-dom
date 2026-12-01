import assert from 'node:assert/strict';
import test from 'node:test';
import { readFileSync } from 'node:fs';
import * as runtime from '../src/runtime/index.mjs';
import { installGlobals } from '../src/environment/install.mjs';

const chrome = JSON.parse(readFileSync(new URL('./node-filter-chrome158.json', import.meta.url), 'utf8'));

const constants = {
  FILTER_ACCEPT: 1, FILTER_REJECT: 2, FILTER_SKIP: 3,
  SHOW_ALL: 0xffffffff, SHOW_ELEMENT: 1, SHOW_ATTRIBUTE: 2, SHOW_TEXT: 4,
  SHOW_CDATA_SECTION: 8, SHOW_ENTITY_REFERENCE: 16, SHOW_ENTITY: 32,
  SHOW_PROCESSING_INSTRUCTION: 64, SHOW_COMMENT: 128, SHOW_DOCUMENT: 256,
  SHOW_DOCUMENT_TYPE: 512, SHOW_DOCUMENT_FRAGMENT: 1024, SHOW_NOTATION: 2048,
};

// Chrome for Testing Stable 158.0.8127.88: callback-interface constants live
// only on the nonconstructible interface object, which has no prototype.
test('NodeFilter exposes the complete Chrome callback interface', () => {
  const { window, globalKeys } = runtime.createEnvironment();
  const N = window.NodeFilter;
  assert.equal(typeof N, 'function');
  assert.equal(N, runtime.NodeFilter);
  assert.deepEqual(Object.getOwnPropertyDescriptor(window, 'NodeFilter'), {
    configurable: true, enumerable: false, writable: true, value: N,
  });
  assert.ok(globalKeys.includes('NodeFilter'));
  assert.equal(N.name, chrome.result.name);
  assert.equal(N.length, 0);
  assert.equal(Object.getPrototypeOf(N), Function.prototype);
  assert.equal(N.prototype, undefined);
  assert.deepEqual(Object.keys(N), Object.keys(constants));
  assert.deepEqual(Object.fromEntries(Object.keys(N).map(name => [name, Object.getOwnPropertyDescriptor(N, name)])), chrome.result.constants);
  for (const [name, value] of Object.entries(constants)) {
    assert.deepEqual(Object.getOwnPropertyDescriptor(N, name), {
      value, writable: false, enumerable: true, configurable: false,
    });
    assert.throws(() => { N[name] = 123; }, TypeError);
    assert.equal(Reflect.deleteProperty(N, name), false);
  }
  assert.throws(() => N(), { name: 'TypeError', message: 'Illegal constructor' });
  assert.throws(() => new N(), TypeError);
  assert.equal(Object.hasOwn(N, 'acceptNode'), false);
});

function collect(walk) {
  const out = [];
  let node;
  while ((node = walk.nextNode())) out.push(node.data);
  return out;
}

test('NodeFilter constants drive text TreeWalker and NodeIterator filters', () => {
  const { window, document } = runtime.createEnvironment('<body><p id=p>Hello <b>world</b><!--comment--><i>skip</i><em>reject</em></p>');
  const N = window.NodeFilter;
  const root = document.getElementById('p');
  for (const method of ['createTreeWalker', 'createNodeIterator']) {
    assert.deepEqual(collect(document[method](root, N.SHOW_TEXT)), ['Hello ', 'world', 'skip', 'reject']);
    const acceptNode = node => node.data === 'skip' ? N.FILTER_SKIP : node.data === 'reject' ? N.FILTER_REJECT : N.FILTER_ACCEPT;
    assert.deepEqual(collect(document[method](root, N.SHOW_TEXT, acceptNode)), ['Hello ', 'world']);
    assert.deepEqual(collect(document[method](root, N.SHOW_TEXT, { acceptNode })), ['Hello ', 'world']);
    assert.deepEqual(collect(document[method](root, 0)), []);
    assert.deepEqual(collect(document[method](root, N.SHOW_COMMENT)), ['comment']);
  }
});

test('installGlobals shares NodeFilter and restores prior globals on cleanup', () => {
  const original = { value: 'prior', enumerable: true, configurable: true, writable: false };
  const target = {};
  Object.defineProperty(target, 'NodeFilter', original);
  const installed = installGlobals(target);
  assert.equal(target.NodeFilter, installed.window.NodeFilter);
  assert.equal(target.NodeFilter.SHOW_TEXT, 4);
  installed.teardown();
  assert.deepEqual(Object.getOwnPropertyDescriptor(target, 'NodeFilter'), original);
  const empty = {};
  const fresh = installGlobals(empty);
  assert.equal(empty.NodeFilter.FILTER_ACCEPT, 1);
  fresh.teardown();
  assert.equal(Object.hasOwn(empty, 'NodeFilter'), false);
});
