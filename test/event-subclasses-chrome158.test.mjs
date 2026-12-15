import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createEnvironment} from '../src/runtime/index.mjs';

test('event subclass inheritance and dictionary reads match Chrome 158',()=>{
  const env=createEnvironment('<!doctype html><body></body>');
  try {
    const w=env.window;
    const source=readFileSync(new URL('./fixtures/event-subclass-control.js',import.meta.url),'utf8');
    const control=JSON.parse(readFileSync(new URL('./fixtures/event-subclass-chrome158.json',import.meta.url),'utf8'));
    assert.equal(control.version,'158.0.8127.88');
    assert.equal(createHash('sha256').update(source).digest('hex'),control.probeSha256);
    assert.deepEqual(new Function(`return (${source})`)()(w),control.result);
    assert.equal(new w.Event('x',null).bubbles,false);
    assert.equal(new w.CustomEvent('x',null).detail,null);
    assert.equal(new w.PopStateEvent('x',null).state,null);
  } finally {env.reset()}
});

test('UIEvent view admits real windows without probing impostors',()=>{
  const first=createEnvironment('<!doctype html><body></body>');
  const second=createEnvironment('<!doctype html><body></body>');
  let hits=0;
  try {
    assert.equal(new first.window.UIEvent('x',{view:first.window}).view,first.window);
    assert.equal(new first.window.UIEvent('x',{view:second.window}).view,second.window);
    assert.equal(new first.window.UIEvent('x',{view:null}).view,null);
    for (const view of [7,{},new Proxy({},{get(){hits++;throw Error('guest')}})]) {
      assert.throws(()=>new first.window.UIEvent('x',{view}),TypeError);
    }
    assert.equal(hits,0);
  } finally {first.reset();second.reset()}
});


test('PointerEvent reads inherited mouse dictionary fields once',()=>{
  const env=createEnvironment('<!doctype html><body></body>');
  let hits=0;
  try {
    const event=new env.window.PointerEvent('x',{get clientX(){hits++;return 5}});
    assert.deepEqual([hits,event.clientX,event instanceof env.window.MouseEvent],[1,5,true]);
  } finally {env.reset()}
});

test('event dictionary getter order and required type match Chrome 158',()=>{
  const env=createEnvironment('<!doctype html><body></body>');
  try {
    const w=env.window, keys=[];
    new w.MouseEvent('x',new Proxy({},{get(_target,key){if(typeof key==='string')keys.push(key);return undefined}}));
    assert.deepEqual(keys,['bubbles','cancelable','composed','detail','sourceCapabilities','view','altKey','ctrlKey','metaKey','modifierAltGraph','modifierCapsLock','modifierFn','modifierNumLock','modifierScrollLock','modifierSymbol','shiftKey','button','buttons','clientX','clientY','movementX','movementY','region','relatedTarget','screenX','screenY']);
    assert.throws(()=>new w.MouseEvent('x',{get ctrlKey(){throw Error('ctrl')},get button(){throw Error('button')}}),/ctrl/);
    for (const EventClass of [w.Event,w.CustomEvent,w.PopStateEvent,w.UIEvent,w.MouseEvent]) assert.throws(()=>new EventClass(),TypeError);
  } finally {env.reset()}
});
