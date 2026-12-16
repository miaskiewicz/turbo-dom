import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment} from '../src/runtime/index.mjs';
for(const domConformance of ['spec','chrome-158'])test(`Web IDL state and constructors remain real in ${domConformance}`,()=>{
 const a=createEnvironment('',{domConformance,observable:false}),b=createEnvironment('',{domConformance,observable:false});
 const w=a.window,d=a.document;
 try {
  const event=new w.Event('x',{bubbles:true,cancelable:true});
  for(const name of ['type','currentTarget','eventPhase','bubbles','cancelable','defaultPrevented','composed']) {
   const field=Object.getOwnPropertyDescriptor(w.Event.prototype,name);
   assert.equal(Object.hasOwn(event,name),false);assert.equal(field.enumerable,true);assert.equal(field.set,undefined);
   assert.throws(()=>field.get.call({}),TypeError);
  }
  const target=new w.EventTarget();let seen;
  target.addEventListener('x',value=>{seen=value.currentTarget;value.preventDefault();});
  assert.equal(target.dispatchEvent(event),false);assert.equal(seen,target);assert.equal(event.currentTarget,null);
  assert.equal(event.defaultPrevented,true);
  for(const name of ['Node','Element','CharacterData','DocumentType','Attr','ShadowRoot'])assert.throws(()=>new w[name](),TypeError);
  const node=d.createElementNS(null,'x');assert.equal(Object.hasOwn(node,'localName'),false);assert.equal(node.localName,'x');
  assert.equal(Object.getPrototypeOf(node),w.Element.prototype);assert.notEqual(w.Element,b.window.Element);
  assert.equal(Object.getPrototypeOf(d.createComment('x')),w.Comment.prototype);
  assert.equal(Object.getPrototypeOf(d.createDocumentFragment()),w.DocumentFragment.prototype);
  assert.equal(d.createRange().constructor,w.Range);assert.equal(w.Range.START_TO_END,1);
  const hidden=Symbol.unscopables;assert.notEqual(w.Document.prototype[hidden],b.window.Document.prototype[hidden]);
  w.Document.prototype[hidden].append=false;assert.equal(b.window.Document.prototype[hidden].append,true);
  const current=Object.getOwnPropertyDescriptor(w,'event');
  assert.equal(current.get.call(undefined),undefined);assert.equal(current.get.call(null),undefined);
  assert.equal(current.get.name,'get event');assert.equal(current.set.name,'set event');
  for(const fake of [{},Object.create(w.Window.prototype),new Proxy(w,{})]) {
   assert.throws(()=>current.get.call(fake),TypeError);assert.throws(()=>current.set.call(fake,1),TypeError);
  }
  const record=Object.getOwnPropertyDescriptor(w,'MutationRecord');assert.equal(typeof record.value,'function');assert.equal(record.get,undefined);
  if(domConformance==='spec') {const pi=new w.ProcessingInstruction('x','a="b"');assert.equal(pi.target,'x');assert.equal(pi.getAttribute('a'),'b');assert.equal(pi.ownerDocument,d);}
  else assert.throws(()=>new w.ProcessingInstruction('x'),TypeError);
 } finally {a.reset();b.reset();}
});
