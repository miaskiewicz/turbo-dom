import test from 'node:test';
import assert from 'node:assert/strict';
import {selectedListDigest,selectFrozenSubset,validateFrozenSelection} from './common-selection.mjs';
const revision='pinned';
const a={source:'dom/a.html',url:'/dom/a.html'},b={source:'dom/b.html',url:'/dom/b.html'};
const freeze=variants=>({wptRevision:revision,count:variants.length,selectionSha256:selectedListDigest(variants),variants});
test('explicit frozen subset keeps reviewed extras outside the suite',()=>{
 const frozen=freeze([a]);assert.deepEqual(selectFrozenSubset(frozen,[a,b],revision),[a]);
 assert.throws(()=>validateFrozenSelection(frozen,[a,b],revision),/differ/);
 assert.throws(()=>selectFrozenSubset(frozen,[b],revision),/differ/);
 assert.throws(()=>selectFrozenSubset(frozen,[a,a,b],revision),/differ/);
});
test('frozen subset rejects changed, unknown or incomplete requested pairs',()=>{
 const frozen=freeze([a,b]);assert.throws(()=>selectFrozenSubset(frozen,[a],revision),/differ/);
 assert.throws(()=>selectFrozenSubset({...frozen,count:1},[a,b],revision),/invalid/);
 assert.throws(()=>selectFrozenSubset({...frozen,selectionSha256:'0'.repeat(64)},[a,b],revision),/invalid/);
 assert.throws(()=>selectFrozenSubset(freeze([{...a,url:'/dom/a.html?changed'}]),[a,b],revision),/differ/);
});
