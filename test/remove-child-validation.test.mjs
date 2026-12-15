import test from 'node:test';
import assert from 'node:assert/strict';
import {Document, Node} from '../src/runtime/dom.mjs';

test('removeChild validates node arguments and non-child errors', () => {
  const doc=new Document(),parent=doc.createElement('p'),child=doc.createElement('i'),foreign=doc.createElement('b');
  parent.append(child);let calls=0;
  const proxy=new Proxy(child,{get(){calls++;throw Error('guest');}});
  for(const arg of [null,undefined,{},proxy]) assert.throws(()=>parent.removeChild(arg),TypeError);
  assert.throws(()=>parent.removeChild(),TypeError);
  assert.throws(()=>parent.removeChild(foreign),error=>error.name==='NotFoundError');
  assert.throws(()=>Node.prototype.removeChild.call({},child),TypeError);
  assert.equal(parent.firstChild,child);assert.equal(calls,0);
});
test('invalid removeChild arguments do not read guest owner getters', () => {
  const doc=new Document(),parent=doc.createElement('p');let calls=0;
  Object.defineProperty(parent,'ownerDocument',{get(){calls++;throw Error('guest');}});
  assert.throws(()=>parent.removeChild({}),TypeError);
  assert.equal(calls,0);
});
