import { chromeDeliveryFixture } from './test-support/chrome-delivery-fixture.mjs';
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {mkdtempSync,readFileSync,rmSync,writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {spawnSync} from 'node:child_process';
import {TOKEN_COVERAGE_SOURCE,TOKEN_COVERAGE_MODEL,validTokenCoverageResources} from './tokenlist-coverage-proof.mjs';
import {expectsClassicHost,validClassicEvidence} from './cohorts/range-classic.mjs';
import {makeDocumentProbe} from './nodes-document-worker.mjs';

const resources={[TOKEN_COVERAGE_SOURCE]:'fce5306c8e058c55a490adbb6c7d9abaea5e8b6fe14f78298e40cc9974d56a69','resources/testharness.js':'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa','resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae'};
test('token coverage route pins the closure and invalidates old evidence',()=>{
  assert.equal(validTokenCoverageResources(TOKEN_COVERAGE_SOURCE,resources),true);
  for(const key of Object.keys(resources)) assert.equal(validTokenCoverageResources(TOKEN_COVERAGE_SOURCE,{...resources,[key]:'bad'}),false);
  assert.equal(validTokenCoverageResources(TOKEN_COVERAGE_SOURCE,{...resources,extra:'bad'}),false);
  assert.equal(expectsClassicHost('browserEnv',TOKEN_COVERAGE_SOURCE),true);
  assert.equal(expectsClassicHost('npm',TOKEN_COVERAGE_SOURCE),false);
  assert.equal(validClassicEvidence({model:'preparsed-document-output-suppressed'},TOKEN_COVERAGE_SOURCE,'browserEnv'),false);
  assert.equal(validClassicEvidence({model:'preparsed-document-output-suppressed',assertion:TOKEN_COVERAGE_MODEL},TOKEN_COVERAGE_SOURCE,'browserEnv'),true);
});
test('token coverage sentinel catches swallowed failures and preserves fixture results',{skip:!process.env.WPT_ROOT || !process.env.WPT_DOCUMENT_PROBE},()=>{
  const dir=mkdtempSync(join(tmpdir(),'wpt-token-coverage-'));
  try{
    const harness=readFileSync(join(process.env.WPT_ROOT,'resources/testharness.js'),'utf8');
    const doc=join(dir,'fixture.html'),probe=join(dir,'probe.js');writeFileSync(doc,'<!doctype html><body></body>');
    for(const mode of ['valid','swallowed','short']){
      const count=mode==='short'?174:175;
      const script=`for(let i=0;i<${count};i++)test(()=>assert_equals(i, i===0 ? -1 : i),'fixture '+i);`+(mode==='swallowed'?"globalThis.assert_equals=()=>{};":"");
      writeFileSync(probe,makeDocumentProbe([harness,script],false,0,false,false,false,false,false,false,false,false,false,false,false,true));
      const run=spawnSync(process.env.WPT_DOCUMENT_PROBE,[probe,doc],{encoding:'utf8',timeout:12000});
      assert.equal(run.status,0,run.stderr);const data=JSON.parse(run.stdout);
      const observed=mode==='valid'?data.results:data.partialResults;if(mode!=='valid')assert.deepEqual(data.results,[]);assert.equal(observed.length,count);assert.equal(observed[0].name,'fixture 0');assert.equal(observed[0].status,1);
      if(mode==='valid')assert.equal(data.complete.status,0);else assert.equal(data.outcome,'harness-error');
    }
  }finally{rmSync(dir,{recursive:true,force:true});}
});

test('saved token coverage results need the new proof and remain provisional',async()=>{
  const {compareBattery}=await import('./test-support/native-assertion-unit-adapters.mjs');
  const {applyRuntimeReports}=await import('./test-support/native-assertion-unit-adapters.mjs');
  const {WPT_REVISION}=await import('./official-manifest.mjs');
  const url='/'+TOKEN_COVERAGE_SOURCE;
  const row={file:TOKEN_COVERAGE_SOURCE,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:'sample',status:0}]};
  const make=(engine,rows)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'x',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:engine==='chrome'?rows.map(row=>chromeDeliveryFixture(row)):rows});
  const control={...structuredClone(row),browserVersion:'158.0.8127.88'},chrome=make('chrome',[control]),candidate=make('browserEnv',[row]);
  assert.equal(compareBattery(candidate,chrome).variants[0].reason,'missing classic host evidence');
  row.classicHost={model:'preparsed-document-output-suppressed',assertion:TOKEN_COVERAGE_MODEL};
  for(const status of [0,1]){
    row.results[0].status=status;
    assert.equal(compareBattery(candidate,chrome).subtests[0].outcome,'classic-host-needs-confirmation');
    const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${TOKEN_COVERAGE_SOURCE}\0${url}`,resources]));
    const reports={browserEnv:candidate,npm:make('npm',[]),chrome};
    const result=applyRuntimeReports({records:[]},[{source:TOKEN_COVERAGE_SOURCE,url,type:'testharness'}],reports,expected);
    assert.equal(result.records.find(r=>r.engine==='browserEnv').category,'runtime-classic-host-needs-confirmation');
  }
  delete row.classicHost;
  const expected=new Map(['browserEnv','npm','chrome'].map(engine=>[`${engine}\0${TOKEN_COVERAGE_SOURCE}\0${url}`,resources]));
  const result=applyRuntimeReports({records:[]},[{source:TOKEN_COVERAGE_SOURCE,url,type:'testharness'}],{browserEnv:candidate,npm:make('npm',[]),chrome},expected);
  assert.equal(result.records.find(r=>r.engine==='browserEnv').category,'runtime-unverified');
});
