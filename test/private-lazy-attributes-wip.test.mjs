import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment} from '../src/runtime/index.mjs';

test('lazy attribute reads ignore public owner, buffer, index and reader overrides', () => {
  const {document} = createEnvironment('<body><div id="safe" data-x="old"></div></body>');
  const element = document.body.firstElementChild, buffer = document.__buf;
  let calls = 0;
  const bad = () => { calls++; throw Error('guest'); };
  for (const key of ['ownerDocument', '__attrIdx']) Object.defineProperty(element, key, {configurable:true, get:bad});
  Object.defineProperty(document, '__buf', {configurable:true, get:bad});
  for (const key of ['attrGet', 'attrHas', 'attrGetPlain', 'attrs']) Object.defineProperty(buffer, key, {configurable:true, get:bad});
  assert.equal(element.getAttribute('data-x'), 'old');
  assert.equal(element.getAttribute('missing'), null);
  assert.equal(element.hasAttribute('data-x'), true);
  assert.equal(element.hasAttribute('missing'), false);
  assert.equal(element.getAttributeNS(null, 'id'), 'safe');
  assert.deepEqual(element.__buildAttrs().map(row => [row.name, row.value]), [['id','safe'], ['data-x','old']]);
  assert.equal(calls, 0);
});

test('attribute materialization and adoption skip replaced build hooks and index setters', () => {
  const first = createEnvironment('<body><div data-x="old"></div></body>').document;
  const second = createEnvironment('<body></body>').document;
  const element = first.body.firstElementChild;
  let calls = 0;
  Object.defineProperty(element, '__buildAttrs', {get() { calls++; throw Error('build'); }});
  Object.defineProperty(element, '__attrIdx', {configurable:true, get() { calls++; throw Error('index'); }, set() { calls++; throw Error('index'); }});
  second.adoptNode(element);
  assert.equal(element.getAttribute('data-x'), 'old');
  assert.equal(element.ownerDocument, second);
  assert.equal(calls, 0);
});

test('owning a new attribute does not call an author build hook', () => {
  const {document} = createEnvironment('<body><div data-x="old"></div></body>');
  const element = document.body.firstElementChild;
  let calls = 0;
  Object.defineProperty(element, '__buildAttrs', {get() { calls++; throw Error('build'); }});
  element.setAttribute('data-y', 'new');
  assert.equal(element.getAttribute('data-x'), 'old');
  assert.equal(element.getAttribute('data-y'), 'new');
  assert.equal(calls, 0);
});
