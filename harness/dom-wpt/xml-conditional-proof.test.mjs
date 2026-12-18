import { test } from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';
import { contextualFragmentEvidence } from './npm-xml-worker.mjs';
import { makeDocumentProbe } from './nodes-document-worker.mjs';

test('both workers measure conditional capability before fixture scripts',async()=>{
 assert.equal(contextualFragmentEvidence({createRange:()=>({createContextualFragment(){}})}),'present');
 assert.equal(contextualFragmentEvidence({createRange:()=>({})}),'absent');
 assert.equal(contextualFragmentEvidence({createRange(){throw Error('failed')}}),'error');
 const harness=`globalThis.setup=()=>{};globalThis.add_result_callback=()=>{};globalThis.add_completion_callback=fn=>globalThis.finish=fn;globalThis.done=()=>finish([],{status:0});globalThis.Event=class{};globalThis.dispatchEvent=()=>{};`;
 for(const [createRange,want] of [[()=>({createContextualFragment(){}}),'present'],[()=>({}),'absent'],[()=>{throw Error('failed')},'error']]) {
  const context={document:{createRange}};
  const output=await vm.runInNewContext(makeDocumentProbe([harness,`document.createRange=()=>({})`],false,0,true),context);
  assert.equal(JSON.parse(output).contextualFragment,want);
 }
});
