import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment} from '../src/runtime/index.mjs';

test('Range intersectsNode checks private brands before reading arguments',()=>{
  const a=createEnvironment('<!doctype html><body></body>'), b=createEnvironment('<!doctype html><body></body>');
  try {
    const r=a.document.createRange(),fn=a.window.Range.prototype.intersectsNode;
    let traps=0;
    const proxy=new Proxy({}, {get(){traps++;throw Error('trap')},getPrototypeOf(){traps++;throw Error('trap')}});
    assert.throws(()=>fn.call(r),TypeError);
    for(const node of [undefined,null,42,'x',{},Object.create(a.window.Node.prototype),proxy]) assert.throws(()=>fn.call(r,node),TypeError);
    assert.throws(()=>fn.call({},proxy),TypeError);
    assert.equal(traps,0);
    assert.equal(fn.call(r,b.document.createElement('div')),false);
  } finally {a.reset();b.reset();}
});
