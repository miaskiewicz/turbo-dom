import assert from 'node:assert/strict';
import test from 'node:test';
import {nativeMemoFixture} from './helpers/css-native-memo-fixture.mjs';

test('native assembly installs deep graphs and preserves failed replacement and owner checks', () => {
 const f = nativeMemoFixture(), foreign = nativeMemoFixture();
 try {
  const facts = {...f.facts, contextRoots:[{treeScope:0,root:0,host:null,parentTreeScope:null}]};
  const limits = {...f.input.limits,routingContexts:8};
  const nodes = Array.from({length:1024}, (_, index) => ({id:index+2,parent:index===0?0:index+1,inline:null}));
  const graph = {abiVersion:1,documentId:0,nodes};
  const store = value => f.prepared.storeAssemblyMatchingV1(JSON.stringify(facts),JSON.stringify(limits),JSON.stringify(value));
  const token = store(graph);
  assert.equal(typeof token, 'string');
  const request = {abiVersion:1,targetId:2,context:f.input.targets[0].context,limits};
  const wire = JSON.stringify(request);
  const expected = f.prepared.resolveAssembledV1(wire,token);
  for (const [parent,error] of [[2,/InvalidPath/],[99999,/MissingParent/]]) {
   const bad = {...graph,nodes:[{...nodes[0],parent},...nodes.slice(1)]};
   assert.throws(() => store(bad),error);
   assert.equal(f.prepared.resolveAssembledV1(wire,token),expected);
  }
  assert.throws(() => foreign.prepared.resolveAssembledV1('bad',token),/StaleMatching/);
  assert.throws(() => f.prepared.resolveAssembledV1(JSON.stringify({...request,targetId:1025,limits:{...limits,targets:0}}),token),/ResourceLimit/);
  for (const key of ['pathNodes','inputUnits']) {
   const bad = JSON.stringify({...request,targetId:1025,limits:{...limits,targets:1024,[key]:0}});
   assert.throws(() => f.prepared.resolveAssembledV1(bad,token),/ResourceLimit/);
   assert.throws(() => f.prepared.resolveAssembledStyleStateV1(bad,token,'bad'),/ResourceLimit/);
   assert.equal(f.prepared.resolveAssembledV1(wire,token),expected);
  }
  const forward = {...graph,nodes:nodes.map((node,index)=>({...node,parent:index===1023?0:node.id+1}))};
  const next = store(forward);
  assert.notEqual(next,token);
  assert.throws(() => f.prepared.resolveAssembledV1('bad',token),/StaleMatching/);
  f.prepared.dispose();
  assert.throws(() => f.prepared.resolveAssembledV1('bad',next),/Disposed/);
 } finally {f.dispose();foreign.dispose();}
});
