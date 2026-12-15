import test from 'node:test';
import assert from 'node:assert/strict';
import {Document,Node} from '../src/runtime/dom.mjs';

test('replaceChildren lives on ParentNode interfaces with matching brands', () => {
  const doc=new Document(),element=doc.createElement('p'),fragment=doc.createDocumentFragment(),text=doc.createTextNode('');let calls=0;
  assert.equal(Object.hasOwn(Node.prototype,'replaceChildren'),false);
  assert.equal(text.replaceChildren,undefined);
  for(const [object,receiver] of [[element,doc],[doc,fragment],[fragment,element]]) {
    const descriptor=Object.getOwnPropertyDescriptor(Object.getPrototypeOf(object),'replaceChildren');
    assert.ok(descriptor);assert.equal(descriptor.writable,true);assert.equal(descriptor.enumerable,true);assert.equal(descriptor.configurable,true);assert.equal(descriptor.value.length,0);assert.equal(descriptor.value.name,'replaceChildren');
    assert.throws(()=>descriptor.value.call(receiver,{toString(){calls++;return 'x';}}),TypeError);
  }
  const shadow=doc.createElement('div').attachShadow({mode:'closed'});
  assert.doesNotThrow(()=>fragment.replaceChildren.call(shadow));
  assert.equal(calls,0);
});
