import assert from 'node:assert/strict';
import test from 'node:test';
import { Text, Comment, Element, HTMLElement, Document, Node, CharacterData } from '../src/runtime/dom.mjs';
import * as runtime from '../src/runtime/index.mjs';
import { cssConstructionFieldCollision as check } from '../src/runtime/css-construction-fields.mjs';

test('shared prototypes are rechecked, preserving first collision order and restoration', () => {
  assert.equal(Object.hasOwn(runtime, 'CharacterData'), false);
  assert.equal(check(), undefined);
  let reads = 0;
  const localName = Object.getOwnPropertyDescriptor(Element.prototype,'localName');
  const accessor = {configurable:true, get(){reads++;}};
  try {
    Object.defineProperty(Node.prototype, '__version', accessor);
    Object.defineProperty(CharacterData.prototype, '_data', accessor);
    assert.equal(check(), '_data');
    delete CharacterData.prototype._data;
    assert.equal(check(), '__version');
    Object.defineProperty(Element.prototype, 'localName', accessor);
    assert.equal(check(), 'localName');
  } finally {
    Object.defineProperty(Element.prototype,'localName',localName);
    delete Node.prototype.__version;
    delete CharacterData.prototype._data;
  }
  assert.equal(reads, 0);
  assert.equal(check(), undefined);
});

test('HTML superclass collisions stay ordered without reading accessors', () => {
  let reads = 0;
  const field = {configurable:true, get(){reads++;}};
  assert.equal(check(), undefined);
  try {
    Object.defineProperty(HTMLElement.prototype, '__sheet', field);
    assert.equal(check(), '__sheet');
    Object.defineProperty(Element.prototype, '__shadow', field);
    assert.equal(check(), '__shadow');
    delete Element.prototype.__shadow;
    assert.equal(check(), '__sheet');
  } finally {
    delete Element.prototype.__shadow;
    delete HTMLElement.prototype.__sheet;
  }
  assert.equal(reads, 0);
  assert.equal(check(), undefined);
});

test('listener and document-view prototype pollution refuses construction without reads', () => {
  let reads = 0;
  for (const [owner, field] of [[Node.prototype, '__listeners'], [Document.prototype, 'defaultView']]) {
    const previous = Object.getOwnPropertyDescriptor(owner, field);
    try {
      Object.defineProperty(owner, field, {configurable:true, get(){reads++;}});
      assert.equal(check(), field);
    } finally {
      if (previous) Object.defineProperty(owner, field, previous);
      else delete owner[field];
    }
    assert.equal(check(), undefined);
  }
  assert.equal(reads, 0);
});

test('new ancestry is walked on every read, including before guard initialization', async () => {
  const before = Object.getPrototypeOf(Text.prototype);
  const inserted = Object.create(before);
  const parent = Object.getPrototypeOf(Document.prototype);
  let cold;
  let reads = 0;
  try {
    Object.setPrototypeOf(Text.prototype, inserted);
    Object.defineProperty(inserted, '_data', {configurable:true, get(){reads++;}});
    cold = (await import('../src/runtime/css-construction-fields.mjs?changed-chain')).cssConstructionFieldCollision;
    assert.equal(cold(), '_data');
    assert.equal(check(), '_data');
    delete inserted._data;
    assert.equal(cold(), undefined);
    assert.equal(check(), undefined);
    Object.setPrototypeOf(Document.prototype, Comment.prototype);
    Object.defineProperty(Comment.prototype, 'defaultView', {configurable:true,value:undefined});
    assert.equal(check(), 'defaultView');
  } finally {
    delete Comment.prototype.defaultView;
    Object.setPrototypeOf(Document.prototype, parent);
    Object.setPrototypeOf(Text.prototype, before);
  }
  assert.equal(reads, 0);
  assert.equal(cold(), undefined);
  Object.defineProperty(Element.prototype, '__sheet', {configurable:true, value:undefined});
  try { assert.equal(cold(), '__sheet'); }
  finally { delete Element.prototype.__sheet; }
  for (const [owner, field] of [[Node.prototype, '__listeners'], [Document.prototype, 'defaultView']]) {
    const previous = Object.getOwnPropertyDescriptor(owner, field);
    try {
      Object.defineProperty(owner, field, {configurable:true,get(){reads++;}});
      assert.equal(cold(), field);
    } finally {
      if (previous) Object.defineProperty(owner, field, previous);
      else delete owner[field];
    }
    assert.equal(cold(), undefined);
  }
  assert.equal(reads, 0);
  assert.equal(check(), undefined);
});

test('parent snapshot rejects hostile prototypes without invoking traps', async () => {
  const {readNativeCssParent} = await import('../src/runtime/dom.mjs');
  const doc = new Document(), element = doc.createElement('x');
  let calls = 0;
  const proxy = new Proxy(Element.prototype, {
    getOwnPropertyDescriptor() { calls++; throw Error('descriptor'); },
    getPrototypeOf() { calls++; throw Error('prototype'); },
  });
  Object.setPrototypeOf(element, proxy);
  assert.throws(() => readNativeCssParent(element), /Unknown node prototype/);
  assert.equal(calls, 0);
});
