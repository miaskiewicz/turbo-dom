import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createEnvironment} from '../src/runtime/index.mjs';

test('CustomEvent initialization matches Chrome across dispatch and guest overrides',()=>{
 const expected=JSON.parse(readFileSync(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-initcustomevent/initcustomevent-chrome.json',import.meta.url),'utf8')).result;
 const {document,window}=createEnvironment(),e=new window.CustomEvent('x',{detail:1}),method=window.CustomEvent.prototype.initCustomEvent,desc=Object.getOwnPropertyDescriptor(window.CustomEvent.prototype,'detail'),errors=[];
 for(const f of [()=>e.initCustomEvent(),()=>method.call(new window.Event('x'),'y'),()=>method.call({},'y'),()=>e.initCustomEvent(Symbol())])try{f();errors.push(null)}catch(x){errors.push(x.name)}
 const target=document.createElement('i');let calls=0,inDispatch;target.addEventListener('x',()=>{e.initCustomEvent({toString(){calls++;return'y'}},true,true,2);let missing;try{e.initCustomEvent()}catch(x){missing=x.name}inDispatch=[e.type,desc.get.call(e),calls,missing]});target.dispatchEvent(e);
 let overwritten=0;Object.defineProperty(e,'initEvent',{value(){overwritten++}});Object.defineProperty(e,'detail',{configurable:true,set(){overwritten++}});e.initCustomEvent('after',true,true,7);
 const r=new window.CustomEvent('start',{detail:1}),target2=document.createElement('i'),seen=[];target2.addEventListener('inner',()=>seen.push([r.type,desc.get.call(r)]));r.initCustomEvent({toString(){r.initCustomEvent('inner',false,false,5);target2.dispatchEvent(r);return 'outer'}},false,false,9);const reentry=[r.type,desc.get.call(r),seen];
 assert.deepEqual({errors,inDispatch,after:[e.type,e.bubbles,e.cancelable,desc.get.call(e)],overwritten,reentry,descriptor:[typeof desc.get,desc.set===undefined,desc.enumerable,desc.configurable]},expected);
});
