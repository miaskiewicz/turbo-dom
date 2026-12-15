import test from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment} from '../src/runtime/index.mjs';
import {registerOpaqueValueRange,opaqueValueRangeStart,opaqueValueRangeEnd} from '../src/runtime/opaque-range.mjs';
function tracked(control) { const range={};registerOpaqueValueRange(control,range,1,4);return range; }
function offsets(range) { return [opaqueValueRangeStart(range),opaqueValueRangeEnd(range)]; }
test('connected removals disconnect opaque ranges, detached removals preserve them',()=>{
 const doc=createEnvironment('<body></body>').document, outer=doc.createElement('div'),input=doc.createElement('input');outer.append(input);doc.body.append(outer);
 const a=tracked(input),b=tracked(input);outer.remove();assert.deepEqual(offsets(a),[0,0]);assert.deepEqual(offsets(b),[0,0]);
 const c=tracked(input);outer.removeChild(input);assert.deepEqual(offsets(c),[1,4]);
});
test('closed shadow removal and replace-all disconnect only removed controls',()=>{
 const doc=createEnvironment('<body></body>').document, host=doc.createElement('div'),other=doc.createElement('input'),input=doc.createElement('input');
 const shadow=host.attachShadow({mode:'closed'});shadow.append(input);doc.body.append(host,other);
 const a=tracked(input),b=tracked(other);host.remove();assert.deepEqual(offsets(a),[0,0]);assert.deepEqual(offsets(b),[1,4]);
 const container=doc.createElement('div'),child=doc.createElement('input');container.append(child);doc.body.append(container);const c=tracked(child);container.textContent='x';assert.deepEqual(offsets(c),[0,0]);
});
test('connected moves and adoption disconnect; detached moves preserve ranges',()=>{
 const doc=createEnvironment('<body></body>').document,other=createEnvironment('<body></body>').document,a=doc.createElement('div'),b=doc.createElement('div'),input=doc.createElement('input');doc.body.append(a,b);a.append(input);
 let r=tracked(input);b.append(input);assert.deepEqual(offsets(r),[0,0]);r=tracked(input);other.adoptNode(input);assert.deepEqual(offsets(r),[0,0]);
 r=tracked(input);doc.adoptNode(input);assert.deepEqual(offsets(r),[1,4]);
});
test('removal ancestry ignores overridden parent and closed-shadow accessors',()=>{
 const doc=createEnvironment('<body></body>').document,host=doc.createElement('div'),input=doc.createElement('input');
 const shadow=host.attachShadow({mode:'closed'});shadow.append(input);doc.body.append(host);const r=tracked(input);let calls=0;
 Object.defineProperty(input,'parentNode',{configurable:true,get(){calls++;throw Error('parent getter');}});
 Object.defineProperty(host,'shadowRoot',{configurable:true,get(){calls++;throw Error('shadow getter');}});
 doc.body.removeChild(host);assert.equal(calls,0);assert.deepEqual(offsets(r),[0,0]);
});
test('removing parser-backed ancestors disconnects their materialized controls',()=>{
 const doc=createEnvironment('<body><div id="box"><span><input id="field"></span></div></body>').document;
 const input=doc.getElementById('field'),box=doc.getElementById('box'),r=tracked(input);
 box.remove();assert.deepEqual(offsets(r),[0,0]);
});
test('replacing a host light tree keeps its own shadow ranges connected',()=>{
 const doc=createEnvironment('<body></body>').document,host=doc.createElement('div'),light=doc.createElement('input'),shadowInput=doc.createElement('input');
 host.append(light);host.attachShadow({mode:'closed'}).append(shadowInput);doc.body.append(host);
 const a=tracked(light),b=tracked(shadowInput);host.textContent='x';assert.deepEqual(offsets(a),[0,0]);assert.deepEqual(offsets(b),[1,4]);
});
