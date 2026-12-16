import test from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment} from '../src/runtime/index.mjs';
import {EventTarget} from '../src/runtime/events.mjs';
for(const mode of ['chrome-158','spec'])test('non-callable operation follows private '+mode+' policy',()=>{
  const env=createEnvironment('<!doctype html><body>',{domConformance:mode}),w=env.window,errors=[];
  w.addEventListener('error',event=>{errors.push(event.error);event.preventDefault();});
  for(const [target,owned] of [[env.document.createElement('i'),true],[new w.EventTarget,mode==='spec'||typeof w.Observable==='function']])for(const value of [undefined,null,1,'not callable',{}]){
    let reads=0,after=0;const event=new w.Event('x'),listener={get handleEvent(){reads++;assert.equal(w.event,owned?event:undefined);return value;}};
    target.addEventListener('x',listener);target.addEventListener('x',()=>after++);
    const before=errors.length;target.dispatchEvent(event);target.removeEventListener('x',listener);
    assert.equal(reads,1);assert.equal(after,1);assert.equal(w.event,undefined);
    assert.equal(errors.length-before,mode==='spec'?1:0);if(mode==='spec')assert.equal(errors.at(-1) instanceof TypeError,true);
  }
  env.reset();
});
for(const mode of ['chrome-158','spec'])test('getter and callable failures still report and restore in '+mode,()=>{
  const env=createEnvironment('<!doctype html><body>',{domConformance:mode}),w=env.window,target=env.document.createElement('i'),errors=[],marker=new Error('getter marker');
  w.addEventListener('error',event=>{errors.push(event.error);event.preventDefault();});let reads=0,after=0;
  const listener={get handleEvent(){reads++;assert.equal(w.event.type,'x');throw marker;}};
  target.addEventListener('x',listener);target.addEventListener('x',()=>after++);target.dispatchEvent(new w.Event('x'));
  assert.deepEqual(errors,[marker]);assert.equal(reads,1);assert.equal(after,1);assert.equal(w.event,undefined);target.removeEventListener('x',listener);
  let receiver,callHooks=0;const operation=function(event){receiver=this;assert.equal(w.event,event);};operation.call=()=>{callHooks++;};
  const callable={handleEvent:operation};target.addEventListener('x',callable);target.dispatchEvent(new w.Event('x'));assert.equal(receiver,callable);assert.equal(callHooks,0);assert.equal(w.event,undefined);env.reset();
});
test('adoption keeps non-callable policy and error reporting at private creation Window',()=>{
  for(const mode of ['chrome-158','spec']){
    const a=createEnvironment('<!doctype html><body>',{domConformance:mode}),b=createEnvironment('<!doctype html><body>',{domConformance:mode==='spec'?'chrome-158':'spec'}),target=a.document.createElement('i'),aErrors=[],bErrors=[];
    a.window.addEventListener('error',event=>{aErrors.push(event.error);event.preventDefault();});b.window.addEventListener('error',event=>{bErrors.push(event.error);event.preventDefault();});
    b.document.adoptNode(target);let publicReads=0;Object.defineProperty(target,'ownerDocument',{get(){publicReads++;throw Error('guest owner');}});
    target.addEventListener('x',{handleEvent:1});target.dispatchEvent(new a.window.Event('x'));
    assert.equal(publicReads,0);assert.equal(aErrors.length,mode==='spec'?1:0);assert.equal(bErrors.length,0);assert.equal(a.window.event,undefined);assert.equal(b.window.event,undefined);a.reset();b.reset();
  }
});
test('raw standalone EventTarget retains default Chrome non-callable behavior',()=>{
  const target=new EventTarget;let after=0;target.addEventListener('x',{handleEvent:1});target.addEventListener('x',()=>after++);
  const env=createEnvironment();target.dispatchEvent(new env.window.Event('x'));assert.equal(after,1);env.reset();
});
