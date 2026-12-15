import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createNativeAssemblyRequests} from '../src/runtime/css-native-assembly.mjs';

test('native assembly uses fallback and clears stale slot when native methods are absent',()=>{
  const writes=[], old={assembly:true};
  const requests=createNativeAssemblyRequests(()=>({scope:1}),()=>old,(_prepared,value)=>writes.push(value),null);
  const active={snapshot:{nodeId:()=>7}},limits={resolve:()=>({})};
  const fallback=()=>({request:{marker:1},fullRequest:{marker:2}});
  assert.equal(requests.request(active,{},limits,{},null,fallback),undefined);
  const made=requests.request(active,{},limits,{wire:'wire'},null,fallback);
  assert.deepEqual(made.fullRequest,{marker:2});
  assert.equal(requests.resolve({}, {}, ()=>{throw Error('unowned');}),undefined);
  assert.equal(requests.resolve({},made.request,(_prepared,value)=>value.marker),1);
  assert.deepEqual(writes,[undefined]);
  const original=Error('fallback failure');
  assert.throws(()=>requests.resolve({},made.request,()=>{throw original;}),value=>value===original);
  assert.deepEqual(writes,[undefined,undefined,undefined]);
});

test('native assembly rejects an unavailable document context',()=>{
  const requests=createNativeAssemblyRequests(()=>undefined,()=>undefined,()=>{},null);
  const active={snapshot:{nodeId:()=>{throw Error('must not inspect node');}}};
  assert.equal(requests.request(active,{}, {resolve:()=>({})},{wire:'wire'},null,()=>{}),undefined);
});
