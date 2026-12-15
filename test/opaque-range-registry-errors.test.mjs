import {test} from 'node:test';
import assert from 'node:assert/strict';
import {registerOpaqueValueRange,disconnectOpaqueValueRange,disconnectOpaqueValueRanges,opaqueValueRangeStart,opaqueValueRangeEnd,replaceOpaqueValueRanges,forEachOpaqueControl,hasActiveOpaqueRanges} from '../src/runtime/opaque-range.mjs';

test('range registry rejects invalid owners, offsets and edits',()=>{
  const control={}, range={};
  for(const [owner,item] of [[null,{}],[1,{}],[{},null],[{},1]])
    assert.throws(()=>registerOpaqueValueRange(owner,item,0,0),/Invalid opaque range/);
  for(const [start,end] of [[-1,0],[1,0],[0,NaN],[0,Infinity],[0,0.5]])
    assert.throws(()=>registerOpaqueValueRange(control,{},start,end),/Invalid opaque offsets/);
  registerOpaqueValueRange(control,range,1,3);
  try {
    assert.throws(()=>registerOpaqueValueRange(control,range,1,3),/Invalid opaque range/);
    for(const args of [[-1,0,'abc','abc'],[0,4,'abc',''],[0,1,'abc','axc'],[1,2,'abc','azd'],[1,2,'abc','']])
      assert.throws(()=>replaceOpaqueValueRanges(control,...args),TypeError);
    replaceOpaqueValueRanges(control,1,2,'abc','aXYZc');
    assert.equal(opaqueValueRangeStart(range),1);assert.equal(opaqueValueRangeEnd(range),5);
  } finally {disconnectOpaqueValueRange(range);}
});

test('range registry remains linked when controls disconnect during iteration',()=>{
  const a={},b={},c={},x={},y={},z={};
  registerOpaqueValueRange(a,x,0,1);registerOpaqueValueRange(a,y,0,1);registerOpaqueValueRange(b,z,0,1);
  try {
    const seen=[];forEachOpaqueControl(control=>{seen.push(control);if(control===b)disconnectOpaqueValueRanges(a);});
    assert.deepEqual(seen,[b]);
    disconnectOpaqueValueRange(z);assert.equal(hasActiveOpaqueRanges(),false);
    disconnectOpaqueValueRanges(c);
  } finally {disconnectOpaqueValueRanges(a);disconnectOpaqueValueRanges(b);}
});

test('removing middle ranges and controls preserves neighbors',()=>{
  const a={},b={},c={},x={},y={},z={},u={},v={};
  registerOpaqueValueRange(a,x,0,1);registerOpaqueValueRange(b,y,0,1);registerOpaqueValueRange(c,z,0,1);
  registerOpaqueValueRange(c,u,0,1);registerOpaqueValueRange(c,v,0,1);
  try {
    disconnectOpaqueValueRange(u);disconnectOpaqueValueRanges(b);
    const seen=[];forEachOpaqueControl(control=>seen.push(control));assert.deepEqual(seen,[c,a]);
    replaceOpaqueValueRanges(c,0,1,'a','xy');
    assert.equal(opaqueValueRangeEnd(v),0);assert.equal(opaqueValueRangeEnd(z),0);
  } finally {disconnectOpaqueValueRanges(a);disconnectOpaqueValueRanges(b);disconnectOpaqueValueRanges(c);}
  assert.equal(hasActiveOpaqueRanges(),false);
});
