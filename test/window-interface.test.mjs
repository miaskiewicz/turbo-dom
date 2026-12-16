import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment} from '../src/runtime/index.mjs';

for(const mode of ['chrome-158','spec'])test(`default Window has its own interface and genuine listener brand in ${mode}`,()=>{
  const env=createEnvironment('<!doctype html><div id=named></div>',{domConformance:mode});
  try{
    const w=env.window,Ctor=w.Window;
    assert.equal(w.constructor,Ctor);assert.equal(Ctor.name,'Window');
    assert.equal(Object.getPrototypeOf(w),Ctor.prototype);
    assert.equal(Object.getPrototypeOf(Ctor.prototype),w.EventTarget.prototype);
    assert.equal(w instanceof Ctor,true);assert.equal(w instanceof w.EventTarget,true);
    assert.equal(Object.prototype.toString.call(w),'[object Window]');
    assert.deepEqual(Object.getOwnPropertyDescriptor(w,'Window'),{value:Ctor,writable:true,enumerable:false,configurable:true});
    assert.throws(()=>new Ctor(),TypeError);
    assert.throws(()=>w.EventTarget.prototype.addEventListener.call(Object.create(Ctor.prototype),'x',()=>{}),TypeError);
    assert.equal(w.named,env.document.getElementById('named'));
    let current;w.addEventListener('x',event=>{current=w.event;assert.equal(event.currentTarget,w)});
    const event=new w.Event('x');w.dispatchEvent(event);assert.equal(current,event);assert.equal(w.event,undefined);
    assert.ok(env.globalKeys.includes('Window'));
    for(const target of [new w.FileReader(),new w.XMLHttpRequest(),w.performance]){
      assert.equal(target instanceof w.EventTarget,true);
      let seen;target.addEventListener('x',event=>{seen=w.event;assert.equal(event.currentTarget,target)});
      const event=new w.Event('x');target.dispatchEvent(event);assert.equal(seen,event);assert.equal(w.event,undefined);
    }
  }finally{env.reset();}
});
