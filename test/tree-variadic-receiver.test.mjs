import test from 'node:test';
import assert from 'node:assert/strict';
import {Document,Node} from '../src/runtime/dom.mjs';

test('variadic tree methods reject forged receivers before conversion',()=>{
  const doc=new Document(),node=doc.createElement('x');let calls=0;
  for(const name of ['append','prepend','before','after','replaceWith','replaceChildren']) {
    const value={toString(){calls++;return 'x';}};
    assert.throws(()=>node[name].call({},value),TypeError,name);
  }
  assert.throws(()=>Node.prototype.replaceChildren.call(null,{toString(){calls++;return 'x';}}),TypeError);
  assert.equal(calls,0);
});
