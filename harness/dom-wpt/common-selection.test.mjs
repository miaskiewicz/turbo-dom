import test from 'node:test';
import assert from 'node:assert/strict';
import { selectCommonPlan, sameCommonSelection, sameSelectedReports, selectedListDigest, validateFrozenSelection } from './common-selection.mjs';
const identity={revision:'r',implementation:'i',trackedDiffSha256:'d'};
const support={npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'};
const rows=[{source:'dom/a.html',url:'/dom/a.html',type:'testharness',support},{source:'dom/b.html',url:'/dom/b.html',type:'testharness',support}];
const entry=(url,state='ready')=>({source:'dom/'+url+'.html',url:'/dom/'+url+'.html',preflight:{npm:'ready',browserEnv:state,chrome:'ready'}});
const make=()=>({kind:'WPT execution plan; no tests executed',preflight:true,...identity,commonVariants:[entry('a'),entry('b','unsupported')]});
const route=()=>({script:'worker'});
test('common plan selects same ready exact variants and rejects stale or incomplete plans', () => {
  assert.deepEqual(selectCommonPlan(make(),rows,route,identity).map(row=>row.url),['/dom/a.html']);
  for(const plan of [{...make(),implementation:'other'}, {...make(),preflight:false}, {...make(),commonVariants:[entry('a')]}, {...make(),commonVariants:[entry('a'),entry('a')]}, {...make(),commonVariants:[entry('a'),entry('b','bogus')]}]) assert.throws(()=>selectCommonPlan(plan,rows,route,identity));
  assert.throws(()=>selectCommonPlan(make(),rows,(row,engine)=>row.source==='dom/a.html' && engine==='chrome'?null:route(),identity));
});
test('selected reports require the same exact list hash', () => {
  const selection={sha256:'a'.repeat(64),planSha256:'c'.repeat(64),variants:1};
  assert.equal(sameCommonSelection(undefined,undefined),true);
  assert.equal(sameCommonSelection(selection,{...selection}),true);
  assert.equal(sameCommonSelection(selection,undefined),false);
  assert.equal(sameCommonSelection(selection,{...selection,sha256:'b'.repeat(64)}),false);
  assert.equal(sameCommonSelection(selection,{...selection,variants:2}),false);
});


test('selected reports must include the complete same set', () => {
  const reports=[{file:'dom/a',variant:'/a'},{file:'dom/b',variant:'/b'}];
  const selection={sha256:selectedListDigest(reports,true),planSha256:'c'.repeat(64),variants:2};
  const a={selection,reports};
  assert.equal(sameSelectedReports(a,{selection,reports:[...a.reports].reverse()}),true);
  assert.equal(sameSelectedReports(a,{selection,reports:[a.reports[0]]}),false);
  assert.equal(sameSelectedReports(a,{selection,reports:[a.reports[0],a.reports[0]]}),false);
  const substituted={selection,reports:[a.reports[0],{file:'dom/c',variant:'/c'}]};
  assert.equal(sameSelectedReports(a,substituted),false);
  assert.equal(sameSelectedReports(substituted,substituted),false);
});


test('frozen selection binds exact variants across refreshed plans', () => {
  const frozen={wptRevision:'r',count:2,variants:rows,selectionSha256:selectedListDigest(rows)};
  assert.equal(validateFrozenSelection(frozen,[...rows].reverse(),'r'),frozen.selectionSha256);
  assert.throws(()=>validateFrozenSelection(frozen,rows.slice(0,1),'r'),/differ/);
  assert.throws(()=>validateFrozenSelection(frozen,[rows[0],{...rows[1],url:'/dom/c.html'}],'r'),/differ/);
  assert.throws(()=>validateFrozenSelection({...frozen,variants:[rows[0],rows[0]]},rows,'r'),/entries/);
  assert.throws(()=>validateFrozenSelection({...frozen,selectionSha256:'0'.repeat(64)},rows,'r'),/entries/);
  assert.throws(()=>validateFrozenSelection(frozen,rows,'other'),/invalid frozen/);
});
