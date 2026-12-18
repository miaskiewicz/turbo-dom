import {test} from 'node:test';
import assert from 'node:assert/strict';
import {matchingIntrinsicsIntact} from '../src/runtime/css-matching-integrity.mjs';

function changed(object, key, replacement) {
  const original=Object.getOwnPropertyDescriptor(object,key);
  try { Object.defineProperty(object,key,replacement); assert.equal(matchingIntrinsicsIntact(),false); }
  finally { if(original) Object.defineProperty(object,key,original); else delete object[key]; }
  assert.equal(matchingIntrinsicsIntact(),true);
}

test('selector replay rejects changed global bindings and descriptors',()=>{
  assert.equal(matchingIntrinsicsIntact(),true);
  changed(globalThis,'Map',{configurable:true,writable:true,value:null});
  const original=Object.getOwnPropertyDescriptor(globalThis,'Set');
  changed(globalThis,'Set',{...original,enumerable:!original.enumerable});
  changed(Array.prototype,'push',{...Object.getOwnPropertyDescriptor(Array.prototype,'push'),value:function() {}});
  changed(Array.prototype,'__selectorTestProbe',{configurable:true,value:1});
});

test('selector replay rejects changed intrinsic ancestry',()=>{
  const parent=Object.getPrototypeOf(Array.prototype);
  try { Object.setPrototypeOf(Array.prototype,null); assert.equal(matchingIntrinsicsIntact(),false); }
  finally { Object.setPrototypeOf(Array.prototype,parent); }
  assert.equal(matchingIntrinsicsIntact(),true);
});

test('selector replay detects accessor and missing-property changes',()=>{
  const original=Object.getOwnPropertyDescriptor(RegExp.prototype,'global');
  changed(RegExp.prototype,'global',{...original,get(){return false;}});
  changed(Array.prototype,'push',{configurable:true,get(){return undefined;}});
  const map=Object.getOwnPropertyDescriptor(globalThis,'Map');
  try { delete globalThis.Map; assert.equal(matchingIntrinsicsIntact(),false); }
  finally { Object.defineProperty(globalThis,'Map',map); }
  assert.equal(matchingIntrinsicsIntact(),true);
});
