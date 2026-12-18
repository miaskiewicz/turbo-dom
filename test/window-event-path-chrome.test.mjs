import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment} from '../src/runtime/index.mjs';

test('window and document event paths match Chrome 158', () => {
  const {window,document}=createEnvironment('');
  const div=document.createElement('div'); document.body.appendChild(div);
  const seen=[];
  for(const [name,node] of [['window',window],['document',document],['div',div]])
    for(const capture of [true,false]) node.addEventListener('x',e=>seen.push([name,capture,e.eventPhase,e.target===div,e.currentTarget===node]),capture);
  div.dispatchEvent(new window.Event('x',{bubbles:true}));
  assert.deepEqual(seen,[['window',true,1,true,true],['document',true,1,true,true],['div',true,2,true,true],['div',false,2,true,true],['document',false,3,true,true],['window',false,3,true,true]]);
  const load=[];window.addEventListener('load',()=>load.push('window'));document.addEventListener('load',()=>load.push('document'));
  document.dispatchEvent(new window.Event('load',{bubbles:true}));assert.deepEqual(load,['document']);
  let direct;window.addEventListener('q',e=>{direct=[e.target===window,e.composedPath().length,e.composedPath()[0]===window];});
  window.dispatchEvent(new window.Event('q'));assert.deepEqual(direct,[true,1,true]);
});


test('window path handles element load, once and untrusted properties', () => {
  const {window,document}=createEnvironment(''); const div=document.createElement('div');document.body.appendChild(div);
  let load=0,once=0, traps=0;
  window.addEventListener('load',()=>load++,true);
  div.dispatchEvent(new window.Event('load',{bubbles:true})); assert.equal(load,0);
  window.addEventListener('once-test',()=>once++,{once:true});
  div.dispatchEvent(new window.Event('once-test',{bubbles:true}));
  div.dispatchEvent(new window.Event('once-test',{bubbles:true})); assert.equal(once,1);
  Object.defineProperty(window,'__listeners',{get(){traps++;throw Error('window listener getter');}});
  Object.defineProperty(window,'namespaceURI',{get(){traps++;throw Error('window namespace getter');}});
  Object.defineProperty(document,'defaultView',{get(){traps++;throw Error('document view getter');}});
  window.addEventListener('safe',()=>once++);
  div.dispatchEvent(new window.Event('safe',{bubbles:true}));
  window.dispatchEvent(new window.MouseEvent('click',{bubbles:true}));
  assert.equal(once,2);assert.equal(traps,0);
});

test('composed shadow event reaches window with retargeted host', () => {
  const {window,document}=createEnvironment(''); const host=document.createElement('div');document.body.appendChild(host);
  const root=host.attachShadow({mode:'open'}), child=document.createElement('b');root.append(child);
  const seen=[];for(const [name,node] of [['window',window],['document',document]])
    node.addEventListener('x',e=>seen.push([name,e.target===host,e.eventPhase,e.composedPath().length]),true);
  child.dispatchEvent(new window.Event('x',{bubbles:true,composed:true}));
  assert.deepEqual(seen,[['window',true,1,7],['document',true,1,7]]);
});

test('reset retains listeners and isolates windows', () => {
  const first=createEnvironment(''), second=createEnvironment(''); const seen=[];
  first.window.addEventListener('x',()=>seen.push('window'));
  first.document.addEventListener('x',()=>seen.push('document'));
  first.window.onx=()=>seen.push('inline');
  second.window.addEventListener('x',()=>seen.push('other'));
  first.reset();
  first.document.dispatchEvent(new first.window.Event('x',{bubbles:true}));
  assert.deepEqual(seen,['document','window']);
  assert.equal(typeof first.window.onx,'function');
  second.window.dispatchEvent(new second.window.Event('x'));
  assert.deepEqual(seen,['document','window','other']);
});

test('window listener removal, duplicates and detached paths', () => {
  const {window,document}=createEnvironment('');const el=document.createElement('div');let calls=0;
  const listener=()=>calls++;window.addEventListener('x',listener);window.addEventListener('x',listener);
  el.dispatchEvent(new window.Event('x',{bubbles:true}));assert.equal(calls,0);
  document.body.append(el);el.dispatchEvent(new window.Event('x',{bubbles:true}));assert.equal(calls,1);
  window.removeEventListener('x',listener);el.dispatchEvent(new window.Event('x',{bubbles:true}));assert.equal(calls,1);
  let captured=0;window.addEventListener('y',()=>captured++,true);
  el.dispatchEvent(new window.Event('y'));assert.equal(captured,1);
});
