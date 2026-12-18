import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {Document, Node} from '../src/runtime/dom.mjs';

test('detached text, comment and PI adoption ignores public tree getters', () => {
  const expected = JSON.parse(readFileSync(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-private-adoption-wip/adopt-private-chrome.json', import.meta.url))).result;
  const a = new Document(), b = new Document(), owner = Object.getOwnPropertyDescriptor(Node.prototype, 'ownerDocument').get, events = [];
  let calls = 0;
  for (const node of [a.createTextNode('x'), a.createComment('y'), a.createProcessingInstruction('x', 'z')]) {
    for (const key of ['nodeType', 'ownerDocument', 'parentNode']) Object.defineProperty(node, key, {get() { calls++; throw Error(key); }});
    let error = null, same = false;
    try { same = b.adoptNode(node) === node; } catch (e) { error = e.name; }
    events.push({same, error, owner:owner.call(node) === b});
  }
  assert.deepEqual({calls, events}, expected);
});
