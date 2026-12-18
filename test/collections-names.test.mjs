import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';

test('HTMLCollection names and own descriptors follow Chrome 158', () => {
  const { document, window } = createEnvironment('<html><body></body></html>');
  const root = document.createElement('div');
  root.innerHTML = '<i name="bar" id="foo"></i><b id="bar"></b><i id="00"></i>';
  const foreign = document.createElementNS(null, 'x');
  foreign.setAttribute('id', 'foreign'); foreign.setAttribute('name', 'alien'); root.appendChild(foreign);
  const list = root.children;
  assert.deepEqual(Object.getOwnPropertyNames(list), ['0','1','2','3','foo','bar','00','foreign']);
  assert.deepEqual(Object.keys(list), ['0','1','2','3']);
  const original = list[0];
  original.getAttribute = () => { throw new Error('guest override'); };
  Object.defineProperty(original, 'namespaceURI', { get() { throw new Error('guest namespace'); } });
  assert.equal(list.foo, original);
  assert.equal(list.bar, list[1]);
  assert.equal(list.namedItem('bar'), list[1]);
  assert.equal(list['00'], list[2]);
  foreign.setAttribute('id', '2147483645');
  assert.equal(list['2147483645'], undefined);
  assert.equal(list.namedItem('2147483645'), foreign);
  const oldGetAttribute = window.Element.prototype.getAttribute;
  try {
    window.Element.prototype.getAttribute = () => { throw new Error('guest prototype'); };
    assert.equal(list['2147483645'], undefined);
    assert.equal(list.namedItem('2147483645'), foreign);
    assert.equal(list.foo, original);
  } finally { window.Element.prototype.getAttribute = oldGetAttribute; }
  foreign.setAttribute('id', 'foreign');
  Object.defineProperty(foreign, '__ns', { configurable:true, get() { throw new Error('guest namespace'); } });
  assert.equal(list.foreign, foreign);
  assert.equal(list.alien, undefined);
  assert.equal(list.namedItem('alien'), null);
  assert.equal(list.namedItem(''), null);
  assert.equal('foo' in list, true);
  assert.equal(list.hasOwnProperty('foo'), true);
  assert.equal(list.hasOwnProperty('length'), false);
  assert.deepEqual(Object.getOwnPropertyDescriptor(list, 'foo'), { value:list[0], writable:false, enumerable:false, configurable:true });
  root.firstChild.removeAttribute('id');
  assert.equal(list.foo, undefined);
  assert.equal('foo' in list, false);
  let calls = 0;
  assert.equal(list.namedItem({ toString() { calls++; list[1].setAttribute('id', 'new'); return 'new'; } }), list[1]);
  assert.equal(calls, 1);
  assert.throws(() => list.namedItem(), TypeError);
  assert.throws(() => list.namedItem(Symbol()), TypeError);
});

test('named lookup ignores an overridden ownerDocument and tracks adoption', () => {
  const a = createEnvironment('<html><body><main><i id="foo" name="bar"></i></main></body></html>');
  const b = createEnvironment('<html><body></body></html>');
  const root = a.document.querySelector('main');
  const list = root.children, child = list[0];
  Object.defineProperty(child, 'ownerDocument', { configurable:true, get() { throw new Error('guest owner'); } });
  assert.equal(list.foo, child);
  assert.equal(list.namedItem('bar'), child);
  delete child.ownerDocument;
  Object.defineProperty(child, 'ownerDocument', { value:a.document, writable:true, configurable:true });
  b.document.adoptNode(root);
  assert.equal(list.foo, child);
  assert.equal(list.namedItem('bar'), child);
});

test('foreign Element keeps its namespace certificate after adoption', () => {
  const a = createEnvironment('<html><body></body></html>');
  const b = createEnvironment('<html><body></body></html>');
  const root = a.document.createElement('div');
  const foreign = a.document.createElementNS('urn:foreign', 'foreign');
  foreign.setAttribute('id', 'id'); foreign.setAttribute('name', 'not-html'); root.appendChild(foreign);
  b.document.adoptNode(root);
  Object.defineProperty(foreign, '__ns', { configurable:true, get() { throw new Error('guest namespace'); } });
  Object.defineProperty(foreign, 'ownerDocument', { configurable:true, get() { throw new Error('guest owner'); } });
  assert.equal(root.children.id, foreign);
  assert.equal(root.children.namedItem('not-html'), null);
});
