import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createSharedRouting,SharedRoutingError} from '../src/runtime/css-shared-routing.mjs';

const limits={maxRoots:8,maxNodes:16,maxPathUnits:100,maxScopeDepth:4};
function snapshot() {
  return {roots:[{id:0,host:null,parentScope:null}],records:[
    {id:0,kind:'document',parent:null,treeScope:0,physicalPath:[0]},
    {id:1,kind:'element',parent:0,treeScope:0,physicalPath:[1,0]},
  ]};
}

test('routing rejects malformed context and node facts',()=>{
  const cases=[
    ['invalid node identity',s=>{s.roots[0].id=-1;}],
    ['duplicate context root',s=>{s.roots.push({...s.roots[0]});}],
    ['missing shadow host',s=>{s.roots.push({id:3,host:null,parentScope:0});}],
    ['foreign parent context',s=>{s.roots.push({id:3,host:1,parentScope:99});}],
    ['foreign document context',s=>{s.roots[0].host=1;}],
    ['duplicate node identity',s=>{s.records.push({...s.records[1]});}],
    ['foreign tree scope',s=>{s.records[1].treeScope=4;}],
    ['foreign physical path',s=>{s.records[1].physicalPath=[0];}],
    ['invalid physical path',s=>{s.records[1].physicalPath=[1,1,0];}],
    ['incomplete physical path',s=>{s.records[0].parent=1;}],
    ['foreign assigned slot',s=>{s.records[1].assignedSlot=99;}],
    ['foreign owned shadow',s=>{s.records[1].shadowRootId=99;}],
  ];
  for(const [reason,alter] of cases) {
    const value=snapshot();alter(value);
    assert.throws(()=>createSharedRouting(value,limits),error=>error instanceof SharedRoutingError && error.message.includes(reason),reason);
  }
});

test('routing validates limits and path units before traversal',()=>{
  for(const value of [-1,NaN,Infinity,'2',null]) {
    assert.throws(()=>createSharedRouting(snapshot(),{...limits,maxNodes:value}),/invalid limits/);
  }
  assert.throws(()=>createSharedRouting(snapshot(),{...limits,maxPathUnits:2}),/maxPathUnits limit/);
  assert.throws(()=>createSharedRouting(snapshot(),{...limits,maxNodes:1}),/maxNodes limit/);
  const value=snapshot();value.records[1].physicalPath=[1,-1,0];
  assert.throws(()=>createSharedRouting(value,limits),/invalid node identity/);
});

test('routing rejects slot, shadow and inheritance links to foreign contexts',()=>{
  const cases=[
    ['foreign assigned slot',s=>{s.records[1].assignedSlot=0;}],
    ['foreign assigned context',s=>{s.records[1].assignedSlot=1;}],
    ['foreign owned shadow',s=>{
      s.roots.push({id:3,host:0,parentScope:0});s.records[1].shadowRootId=3;
    }],
    ['foreign owned shadow',s=>{
      s.roots.push({id:4,host:1,parentScope:0},{id:3,host:1,parentScope:4});s.records[1].shadowRootId=3;
    }],
    ['foreign inheritance parent',s=>{
      s.roots.push({id:3,host:0,parentScope:0});
      s.records.push({id:3,kind:'shadow',parent:null,treeScope:3,physicalPath:[3]},
        {id:4,kind:'element',parent:3,treeScope:3,physicalPath:[4,3]});
    }],
  ];
  for(const [reason,alter] of cases) {
    const value=snapshot();alter(value);
    assert.throws(()=>createSharedRouting(value,limits),error=>error instanceof SharedRoutingError && error.message.includes(reason),reason);
  }
  assert.equal(createSharedRouting(snapshot(),limits).recordIndex(1),1);
});

test('routing rejects paths that outlive their parent chain or cross scope',()=>{
  const extra=snapshot();extra.records[1].physicalPath=[1,0,0];
  assert.throws(()=>createSharedRouting(extra,limits),/invalid physical path/);
  const foreign=snapshot();foreign.records[0].treeScope=4;
  assert.throws(()=>createSharedRouting(foreign,limits),/invalid physical path/);
});
