import assert from 'node:assert/strict';
if (process.argv[2] === 'no-finalizer') globalThis.FinalizationRegistry = undefined;
const core = await import('../../src/runtime/opaque-range.mjs');
async function tick() { await new Promise(resolve=>setImmediate(resolve));globalThis.gc(); }
async function waitGone(ref) {
 for (let i=0;i<200;i++) {await tick();if (ref.deref() === undefined) return;}
 throw new Error('object was not collected');
}
let control={},range={},controlRef=new WeakRef(control);
core.registerOpaqueValueRange(control,range,1,2);control=null;
for(let i=0;i<5;i++)await tick();assert.notEqual(controlRef.deref(),undefined);
core.disconnectOpaqueValueRange(range);await waitGone(controlRef);assert.equal(core.hasActiveOpaqueRanges(),false);
let owner={},deadRange={};const deadRef=new WeakRef(deadRange);core.registerOpaqueValueRange(owner,deadRange,1,2);deadRange=null;await waitGone(deadRef);
for(let i=0;i<200&&core.hasActiveOpaqueRanges();i++){await tick();core.forEachOpaqueControl(()=>{});}
assert.equal(core.hasActiveOpaqueRanges(),false);assert.equal(core.opaqueValueRangeStart(range),0);owner=null;range=null;
