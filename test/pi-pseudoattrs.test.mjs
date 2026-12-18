import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';

const env = () => createEnvironment('<html><body></body></html>');

test('processing instruction parses complete XML pseudo-attributes', () => {
  const { document } = env();
  for (const [data, names, values] of [
    ['', [], []], ['  a="x" b=\'y\'  ', ['a', 'b'], ['x', 'y']],
    ['a="&amp;&lt;&gt;&quot;&apos;&#65;&#x41;"', ['a'], ['&<>"\'AA']],
    ['a="x\ty\nz\r"', ['a'], ['x y z ']], ['a="🐱"', ['a'], ['🐱']],
  ]) {
    const pi = document.createProcessingInstruction('x', data);
    assert.deepEqual(pi.getAttributeNames(), names);
    assert.deepEqual(names.map(name => pi.getAttribute(name)), values);
    assert.equal(pi.hasAttributes(), names.length > 0);
  }
  for (const data of ['a=b', 'a="1"a="2"', 'a="1" a="2"', 'a="1" junk', 'a="<"', 'a="&bad;"', 'a="&#0;"', 'a="&#x110000;"', 'a="&#xzz;"', 'a="&amp"', 'a="\u0000"', 'a="\ud800"', 'a="1', 'a']) {
    const pi = document.createProcessingInstruction('x', data);
    assert.deepEqual(pi.getAttributeNames(), [], data);
  }
});

test('processing instruction attributes update data and notify characterData', () => {
  const { document, window } = env();
  const pi = document.createProcessingInstruction('x', 'a="b"');
  const observer = new window.MutationObserver(() => {});
  observer.observe(pi, { characterData: true, characterDataOldValue: true });
  pi.setAttribute('a', '<&>"');
  assert.equal(pi.data, 'a="&lt;&amp;&gt;&quot;"');
  assert.equal(pi.getAttribute('a'), '<&>"');
  assert.equal(observer.takeRecords()[0].oldValue, 'a="b"');
  pi.setAttribute('b', '\u00a0\t\n\r');
  assert.equal(pi.getAttribute('b'), '\u00a0\t\n\r');
  assert.ok(pi.data.includes('&nbsp;'));
  assert.equal(pi.hasAttribute('missing'), false);
  assert.equal(pi.getAttribute('missing'), null);
  pi.removeAttribute('missing');
  pi.removeAttribute('a');
  assert.deepEqual(pi.getAttributeNames(), ['b']);
  pi.toggleAttribute('c');
  assert.equal(pi.getAttribute('c'), '');
  pi.toggleAttribute('c', true);
  pi.toggleAttribute('c', false);
  pi.toggleAttribute('d', false);
  pi.toggleAttribute('d', true);
  assert.deepEqual(pi.getAttributeNames(), ['b', 'd']);
  pi.data = 'z="4"';
  assert.deepEqual(pi.getAttributeNames(), ['z']);
  pi.appendData(' x="5"');
  assert.equal(pi.getAttribute('x'), '5');
  assert.equal(pi.cloneNode().getAttribute('z'), '4');
});

test('processing instruction attributes validate names and required arguments', () => {
  const pi = env().document.createProcessingInstruction('x', '');
  for (const name of ['', 'a b', 'a/b', 'a=b', 'a>b', '\0', '\t', '\f']) {
    assert.throws(() => pi.setAttribute(name, 'v'), { name: 'InvalidCharacterError' });
    assert.throws(() => pi.toggleAttribute(name), { name: 'InvalidCharacterError' });
  }
  pi.setAttribute('$foo', 'v');
  assert.equal(pi.getAttribute('$foo'), 'v');
  for (const method of ['getAttribute', 'hasAttribute', 'setAttribute', 'removeAttribute', 'toggleAttribute']) {
    assert.throws(() => pi[method](), TypeError);
    assert.throws(() => pi[method](Symbol('x'), 'v'), TypeError);
    assert.throws(() => pi[method].call({}, 'x', 'v'), TypeError);
  }
});

test('XML processing instruction serializes XML whitespace', () => {
  const { document } = env();
  const xml = document.implementation.createDocument(null, 'root', null);
  const pi = xml.createProcessingInstruction('x', '');
  pi.setAttribute('a', '\t\n\r\u00a0');
  assert.equal(pi.data, 'a="&#9;&#10;&#13;\u00a0"');
});

test('processing instruction coercion reentry, adoption, ranges and same-data reset match Chrome', () => {
  const { document } = env();
  const xml = document.implementation.createDocument(null, 'root', null);
  const pi = document.createProcessingInstruction('x', 'a="1" b="2"');
  const order = [];
  pi.setAttribute({ toString() { order.push('name'); pi.data = 'c="3"'; xml.adoptNode(pi); return 'x'; } },
    { toString() { order.push('value'); pi.data = 'd="4"'; return 'y'; } });
  assert.deepEqual(order, ['name', 'value']);
  assert.equal(pi.ownerDocument, xml);
  assert.equal(pi.data, 'd="4" x="y"');
  assert.deepEqual(pi.getAttributeNames(), ['d', 'x']);
  const range = document.createRange();
  range.setStart(pi, 1);
  range.collapse(true);
  pi.setAttribute('x', 'yy');
  assert.equal(range.startContainer, pi);
  assert.equal(range.startOffset, 1);
  pi.setAttribute('$foo', 'v');
  assert.equal(pi.getAttribute('$foo'), 'v');
  pi.data = pi.data;
  assert.equal(pi.getAttribute('$foo'), null);
  assert.deepEqual(pi.cloneNode().getAttributeNames(), []);
  for (const method of ['hasAttributes', 'getAttributeNames']) {
    assert.throws(() => pi[method].call({}), TypeError);
  }
});

test('processing instruction ignores poisoned owner and parser methods', () => {
  const { document } = env();
  const pi = document.createProcessingInstruction('x', 'a="1"');
  const originals = [RegExp.prototype.exec, Array.prototype.find, Array.prototype.findIndex, Array.prototype.some, String.prototype.replace];
  const fail = () => { throw new Error('poisoned'); };
  try {
    Object.defineProperty(pi, 'ownerDocument', { get: fail, configurable: true });
    RegExp.prototype.exec = Array.prototype.find = Array.prototype.findIndex = Array.prototype.some = String.prototype.replace = fail;
    assert.equal(pi.getAttribute('a'), '1');
    pi.setAttribute('b', '\u00a0');
    assert.equal(pi.getAttribute('b'), '\u00a0');
    assert.equal(pi.data, 'a="1" b="&nbsp;"');
  } finally {
    [RegExp.prototype.exec, Array.prototype.find, Array.prototype.findIndex, Array.prototype.some, String.prototype.replace] = originals;
  }
});


test('PI tolerates inherited index and array species poison', () => {
  const { document } = env();
  const pi = document.createProcessingInstruction('x', 'a="1"');
  const oldIndex = Object.getOwnPropertyDescriptor(Array.prototype, '0');
  const oldSpecies = Object.getOwnPropertyDescriptor(Array, Symbol.species);
  let names, value;
  try {
    Object.defineProperty(Array.prototype, '0', { configurable: true, set() { throw new Error('inherited index'); } });
    Object.defineProperty(Array, Symbol.species, { configurable: true, get() { throw new Error('species'); } });
    names = pi.getAttributeNames();
    pi.setAttribute('b', '2');
    value = pi.getAttribute('b');
  } finally {
    if (oldIndex) Object.defineProperty(Array.prototype, '0', oldIndex); else delete Array.prototype[0];
    Object.defineProperty(Array, Symbol.species, oldSpecies);
  }
  assert.deepEqual(names, ['a']);
  assert.equal(value, '2');
});

test('PI methods have Chrome Web IDL descriptors', () => {
  const pi = env().document.createProcessingInstruction('x', '');
  for (const [name, length] of Object.entries({hasAttributes: 0, getAttributeNames: 0, getAttribute: 1, hasAttribute: 1, setAttribute: 2, removeAttribute: 1, toggleAttribute: 1})) {
    const descriptor = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(pi), name);
    assert.equal(descriptor.enumerable, true);
    assert.equal(descriptor.configurable, true);
    assert.equal(descriptor.writable, true);
    assert.equal(descriptor.value.length, length);
  }
});

test('PI trailing markup follows Chrome parser behavior', () => {
  const { document } = env();
  for (const data of ['a="1">', 'a="1" >\0ignored', 'a="1"/>ignored']) {
    assert.equal(document.createProcessingInstruction('x', data).getAttribute('a'), '1');
  }
  for (const data of ['a="1"/ >', 'a="1"//>', 'a="1"/x>', 'a="1"/', 'a="1">\ud800']) {
    assert.deepEqual(document.createProcessingInstruction('x', data).getAttributeNames(), []);
  }
});

test('PI tracks its template document owner when adopted', () => {
  const { document } = env();
  const template = document.createElement('template');
  const pi = document.createProcessingInstruction('x', '');
  template.content.appendChild(pi);
  assert.equal(pi.ownerDocument, template.content.ownerDocument);
  pi.setAttribute('a', '\u00a0');
  assert.equal(pi.data, 'a="&nbsp;"');
});
