import {test}from'node:test';
import assert from'node:assert/strict';
import {readFileSync}from'node:fs';
import {join}from'node:path';
import {NODE_SAME_REALM_SOURCES,nodeSameRealmProgram}from'./node-same-realm-program.mjs';
const root=process.env.WPT_TEST_ROOT;
test('new node route pins remain deeply immutable',()=>{
 for(const entry of Object.values(NODE_SAME_REALM_SOURCES)){
  assert.ok(Object.isFrozen(entry));assert.ok(Object.isFrozen(entry.helpers));assert.ok(Object.isFrozen(entry.program));
  for(const step of entry.program)assert.ok(Object.isFrozen(step));
 }
 assert.throws(()=>nodeSameRealmProgram('unreviewed.html','',new Map()),/source changed/);
});
test('original fixture script and helper boundaries remain exact',{skip:!root},()=>{
 for(const[file,entry]of Object.entries(NODE_SAME_REALM_SOURCES)){
  const source=readFileSync(join(root,file),'utf8'),frozen=new Map(Object.keys(entry.helpers).map(path=>['/'+path,readFileSync(join(root,path))]));
  const program=nodeSameRealmProgram(file,source,frozen);
  assert.deepEqual(program.map(({source,...metadata})=>metadata),entry.program);
  assert.equal(program[0].kind,'inline');assert.equal(program.at(-1).kind,'inline');
  assert.throws(()=>nodeSameRealmProgram(file,source+' ',frozen),/source changed/);
  for(const helper of Object.keys(entry.helpers)){
   const missing=new Map(frozen);missing.delete('/'+helper);assert.throws(()=>nodeSameRealmProgram(file,source,missing),/helper bytes changed/);
   const changed=new Map(frozen);changed.set('/'+helper,Buffer.from('test(()=>{})'));assert.throws(()=>nodeSameRealmProgram(file,source,changed),/helper bytes changed/);
   const badDecoder=Buffer.from(frozen.get('/'+helper));badDecoder.toString=()=>'';const substituted=new Map(frozen);substituted.set('/'+helper,badDecoder);
   assert.throws(()=>nodeSameRealmProgram(file,source,substituted),/decoded bytes changed/);
  }
 }
});
