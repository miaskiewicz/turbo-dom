import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
// Wrap native weak references to simulate a collected owner deterministically.
const NativeWeakRef = globalThis.WeakRef, NativeFinalizer = globalThis.FinalizationRegistry, simulatedDead = new WeakSet();
let finalCallback, lastToken;
class TestFinalizer {
  constructor(callback) { finalCallback = callback; this.real = new NativeFinalizer(callback); }
  register(target, held, token) { lastToken = held; this.real.register(target, held, token); }
  unregister(token) { return this.real.unregister(token); }
}
class TestWeakRef {
  constructor(value) { this.ref = new NativeWeakRef(value); }
  deref() { const value = this.ref.deref(); return value && simulatedDead.has(value) ? undefined : value; }
}
let core;
try { globalThis.WeakRef = TestWeakRef; globalThis.FinalizationRegistry = TestFinalizer; core = await import('../src/runtime/opaque-range.mjs'); }
finally { globalThis.WeakRef = NativeWeakRef; globalThis.FinalizationRegistry = NativeFinalizer; }
const {registerOpaqueValueRange,opaqueValueRangeStart,opaqueValueRangeEnd,opaqueValueRangeCollapsed,disconnectOpaqueValueRange,disconnectOpaqueValueRanges,hasActiveOpaqueRanges,forEachOpaqueControl,replaceOpaqueValueRanges} = core;
const bounds=r=>[opaqueValueRangeStart(r),opaqueValueRangeEnd(r)];
test('opaque value edits match pinned Chrome boundary matrix',()=>{
 const source=readFileSync(new URL('./fixtures/opaque-value-matrix-probe.js',import.meta.url),'utf8'),chrome=JSON.parse(readFileSync(new URL('./fixtures/opaque-value-matrix-chrome158.json',import.meta.url),'utf8'));
 assert.equal(chrome.chromeSha256,'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');assert.equal(createHash('sha256').update(source).digest('hex'),chrome.probeSha256);
 for(const [_tag,start,end,_text,next,expected] of chrome.result){const control={},ranges=[];for(let a=0;a<=6;a++)for(let b=a;b<=6;b++){const range={};registerOpaqueValueRange(control,range,a,b);ranges.push(range);}
  replaceOpaqueValueRanges(control,start,end,'012345',next);assert.deepEqual(ranges.map(bounds),expected);disconnectOpaqueValueRanges(control);
 }
 assert.equal(hasActiveOpaqueRanges(),false);
});
test('opaque registry disconnects once and visits live controls safely',()=>{
 const a={},b={},c={},ra={},rb={},rc={};registerOpaqueValueRange(a,ra,1,3);registerOpaqueValueRange(b,rb,1,3);registerOpaqueValueRange(c,rc,1,3);assert.equal(hasActiveOpaqueRanges(),true);
 const seen=[];forEachOpaqueControl(control=>{seen.push(control);if(control===c)disconnectOpaqueValueRanges(b);});assert.deepEqual(seen,[c,a]);assert.deepEqual(bounds(rb),[0,0]);assert.equal(opaqueValueRangeCollapsed(rb),true);
 disconnectOpaqueValueRange(rb);disconnectOpaqueValueRanges(a);disconnectOpaqueValueRanges(c);assert.equal(hasActiveOpaqueRanges(),false);
});
test('opaque core rejects invalid edits and ignores patched intrinsics',()=>{
 const control={},range={};registerOpaqueValueRange(control,range,1,3);assert.throws(()=>replaceOpaqueValueRanges(control,1,2,'abcd','WRONG'),TypeError);
 const originals=[WeakMap.prototype.get,WeakMap.prototype.set,WeakMap.prototype.delete,TestWeakRef.prototype.deref,String.prototype.slice,Reflect.apply];let calls=0,actual;
 try { const poison=()=>{calls++;throw Error('guest')};WeakMap.prototype.get=WeakMap.prototype.set=WeakMap.prototype.delete=TestWeakRef.prototype.deref=String.prototype.slice=Reflect.apply=poison;replaceOpaqueValueRanges(control,1,2,'abcd','aXYcd');actual=bounds(range);disconnectOpaqueValueRange(range); }
 finally { [WeakMap.prototype.get,WeakMap.prototype.set,WeakMap.prototype.delete,TestWeakRef.prototype.deref,String.prototype.slice,Reflect.apply]=originals; }
 assert.equal(calls,0);assert.deepEqual(actual,[1,4]);assert.equal(hasActiveOpaqueRanges(),false);
});
test('opaque weak registry releases dropped ranges and controls',async()=>{
 const {spawnSync}=await import('node:child_process'),path=new URL('./fixtures/opaque-gc-control.mjs',import.meta.url);
 for(const mode of ['normal','no-finalizer']){const child=spawnSync(process.execPath,['--expose-gc',path.pathname,mode],{encoding:'utf8',timeout:15000});assert.equal(child.status,0,child.stderr);}
});
test('opaque value edits match Chrome Unicode and sanitized values',()=>{
 const source=readFileSync(new URL('./fixtures/opaque-value-unicode-probe.js',import.meta.url),'utf8'),chrome=JSON.parse(readFileSync(new URL('./fixtures/opaque-value-unicode-chrome158.json',import.meta.url),'utf8'));
 assert.equal(chrome.chromeSha256,'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');assert.equal(createHash('sha256').update(source).digest('hex'),chrome.probeSha256);
 for(const [_tag,_type,old,start,end,next,expected] of chrome.result){const control={},ranges=[];for(let a=0;a<=old.length;a++)for(let b=a;b<=old.length;b++){const range={};registerOpaqueValueRange(control,range,a,b);ranges.push(range);}replaceOpaqueValueRanges(control,start,end,old,next);assert.deepEqual(ranges.map(bounds),expected);disconnectOpaqueValueRanges(control);}
 assert.equal(hasActiveOpaqueRanges(),false);
});
test('opaque range validation and linked records stay consistent', () => {
  const control = {}, first = {}, second = {};
  for (const [c, r, a, b] of [[null, {}, 0, 0], [{}, null, 0, 0], [{}, {}, -1, 0], [{}, {}, 2, 1], [{}, {}, 0, NaN]])
    assert.throws(() => registerOpaqueValueRange(c, r, a, b), TypeError);
  assert.throws(() => opaqueValueRangeStart({}), TypeError);
  registerOpaqueValueRange(control, first, 0, 1);
  assert.throws(() => registerOpaqueValueRange(control, first, 0, 1), TypeError);
  registerOpaqueValueRange(control, second, 1, 2);
  for (const args of [[-1, 1, 'ab', 'ab'], [0, 3, 'ab', ''], [0, 1, null, ''], [0, 1, 'ab', null], [1, 2, 'ab', 'xx']])
    assert.throws(() => replaceOpaqueValueRanges(control, ...args), TypeError);
  replaceOpaqueValueRanges(control, 0, 0, 'ab', 'ab');
  replaceOpaqueValueRanges({}, 0, 0, 'ab', 'Xab');
  disconnectOpaqueValueRange(first);
  assert.deepEqual(bounds(first), [0, 0]);
  assert.deepEqual(bounds(second), [1, 2]);
  disconnectOpaqueValueRanges(control);
  disconnectOpaqueValueRanges(control);
  assert.equal(hasActiveOpaqueRanges(), false);
});
test('orphaned range owners are removed during enumeration', () => {
  const owner = {}, range = {};
  registerOpaqueValueRange(owner, range, 0, 0);
  simulatedDead.add(owner);
  forEachOpaqueControl(() => { throw new Error('orphan visited'); });
  assert.equal(hasActiveOpaqueRanges(), false);
});
test('dead ranges and finalizer races do not retain registry entries', () => {
  const owner = () => {}, first = () => {}, second = {};
  registerOpaqueValueRange(owner, first, 0, 1);
  registerOpaqueValueRange(owner, second, 0, 1);
  simulatedDead.add(second);
  replaceOpaqueValueRanges(owner, 0, 1, 'a', 'b');
  disconnectOpaqueValueRange(first);
  finalCallback(lastToken);
  assert.equal(hasActiveOpaqueRanges(), false);
  const control = {}, range = {};
  registerOpaqueValueRange(control, range, 0, 1);
  simulatedDead.add(range);
  disconnectOpaqueValueRanges(control);
  assert.equal(hasActiveOpaqueRanges(), false);
});
