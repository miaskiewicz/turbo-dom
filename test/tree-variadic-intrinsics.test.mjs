import test from 'node:test';
import assert from 'node:assert/strict';
import {Document} from '../src/runtime/dom.mjs';

test('parent methods skip patched Array map and document text factory', () => {
  const doc=new Document(),parent=doc.createElement('p'),a=doc.createElement('a'),b=doc.createElement('b'),c=doc.createElement('i');
  const oldMap=Array.prototype.map;let calls=0;
  Object.defineProperty(doc,'createTextNode',{configurable:true,get(){calls++;throw Error('guest');}});
  try {
    Array.prototype.map=()=>{calls++;throw Error('guest');};
    parent.append(a,'tail');parent.prepend(b,'head');parent.replaceChildren(c,'end');
  } finally {Array.prototype.map=oldMap;}
  assert.equal(parent.firstChild,c);assert.equal(parent.lastChild.data,'end');assert.equal(calls,0);
});
test('single-node replacement skips patched Array map', () => {
  const doc=new Document(),parent=doc.createElement('p'),node=doc.createElement('i'),oldMap=Array.prototype.map;let calls=0;
  try {Array.prototype.map=()=>{calls++;throw Error('guest');};parent.replaceChildren(node);}
  finally {Array.prototype.map=oldMap;}
  assert.equal(parent.firstChild,node);assert.equal(calls,0);
});

test('ChildNode methods skip patched Array map and document text factory', () => {
  const doc=new Document(),oldMap=Array.prototype.map;let calls=0;const parents=[];
  Object.defineProperty(doc,'createTextNode',{configurable:true,get(){calls++;throw Error('guest');}});
  for(const name of ['before','after','replaceWith']) {
    const parent=doc.createElement('p'),node=doc.createElement('i');parent.append(node);parents.push(parent);
    try {Array.prototype.map=()=>{calls++;throw Error('guest');};node[name]('x');}
    finally {Array.prototype.map=oldMap;}
  }
  assert.deepEqual(parents.map(parent=>parent.textContent),['x','x','x']);assert.equal(calls,0);
});

test('empty ChildNode calls do not add an ownerDocument read', () => {
  const doc=new Document();
  for(const name of ['before','after']) {
    const parent=doc.createElement('p'),node=doc.createElement('i');parent.append(node);let calls=0;
    Object.defineProperty(node,'ownerDocument',{configurable:true,get(){calls++;return doc;}});
    node[name]();assert.equal(calls,1,name);
  }
});

test('empty replaceWith does not add an ownerDocument read', () => {
  const doc=new Document(),parent=doc.createElement('p'),node=doc.createElement('i');let calls=0;
  parent.append(node);
  Object.defineProperty(node,'ownerDocument',{configurable:true,get(){calls++;return doc;}});
  node.replaceWith();
  assert.equal(parent.firstChild,null);assert.equal(calls,1);
});
test('in-place conversion keeps node identity in variadic replacement', () => {
  const doc=new Document(),parent=doc.createElement('p'),a=doc.createElement('a'),b=doc.createElement('b');
  parent.append(a,b);a.replaceWith(a,'x',b,a);
  assert.equal(parent.firstChild.data,'x');assert.equal(parent.childNodes[1],b);assert.equal(parent.lastChild,a);
});
