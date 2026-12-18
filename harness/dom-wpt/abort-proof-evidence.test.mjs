import {prepareNativeAssertionFixture as prepareBatteryReport,summarizeNativeAssertionFixture as summarizeBatteryReports,compareNativeAssertionFixture as compareBattery,oracleNativeAssertionFixture as failureOracle,applyNativeAssertionFixture as applyRuntimeReports} from './test-support/native-assertion-unit-fixture.mjs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { ABORT_PROOF_SOURCES, ABORT_PROOF_MODEL } from './abort-listener-proof.mjs';
import { expectsWindowHost, validWindowHost, HOST_ABORT_PROVIDER, WINDOW_HOST_MODEL } from './cohorts/npm-window-events.mjs';
import {preflightResource} from './battery-run.mjs';



import { plan, readCohorts } from './battery-plan.mjs';
import { dispatch } from './dispatch.mjs';
import { loadOfficialManifest, WPT_REVISION } from './official-manifest.mjs';

for(const file of ABORT_PROOF_SOURCES) test(`abort proof gates saved reports: ${file}`,()=>{
 const variant='/'+file.replace(/\.js$/,'.html'),row={source:file,url:variant,type:'testharness'};
 const resources={[file]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)},results=[{name:'pass',status:0},{name:'fail',status:1,message:'observed'}];
 const base={file,variant,type:'testharness',outcome:'complete',complete:{status:0},resources,results,...(file.endsWith('/AbortSignal.any.js')?{clock:'virtual'}:{})};
 const make=(engine,report)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},totals:{fail:0,...(engine==='npm'?{windowHostFail:1}:engine==='browserEnv'?{windowHostFail:1}:{})},reports:[report]});
 const chrome=make('chrome',{...base,browserVersion:'158.0.8127.88',results:results.map(x=>({...x,status:0}))});
 const hosts={npm:{model:WINDOW_HOST_MODEL,abortProvider:HOST_ABORT_PROVIDER},browserEnv:{model:'abort-listener-sentinel'}};
 for(const engine of ['npm','browserEnv']){
  assert.equal(expectsWindowHost(engine,file),true);
  for(const proof of [undefined,'wrong']){
   const host={...hosts[engine],...(proof?{abortSentinel:proof}:{})},raw={...base,windowHost:host};
   assert.equal(validWindowHost(engine,raw),false);const report=prepareBatteryReport(raw,engine,row,resources);
   assert.equal(report.outcome,'harness-error');assert.deepEqual(report.results,results);
   const battery=make(engine,raw);assert.equal(compareBattery(battery,chrome).variants[0].outcome,'uncomparable');
   assert.equal(failureOracle(battery,chrome).failures[0].attribution,'window-host-evidence-missing');
   const batteries={npm:make('npm',{...base,windowHost:hosts.npm}),browserEnv:make('browserEnv',{...base,windowHost:hosts.browserEnv}),chrome};
   const expected=new Map(['npm','browserEnv','chrome'].map(e=>[`${e}\0${file}\0${variant}`,resources]));
   const uncovered=applyRuntimeReports({records:[]},[row],batteries,expected);assert.equal(uncovered.records.find(x=>x.engine===engine).category,'runtime-unverified');
  }
  const valid={...base,windowHost:{...hosts[engine],abortSentinel:ABORT_PROOF_MODEL}};assert.equal(validWindowHost(engine,valid),true);
  const report=prepareBatteryReport(valid,engine,row,resources),totals=summarizeBatteryReports([row],[report],engine);
  assert.equal(totals.pass,0);assert.equal(totals.fail,0);assert.equal(totals.windowHostPass,1);assert.equal(totals.windowHostFail,1);
 }
});
test('abort variants share reviewed routes and pinned resources',{skip:!process.env.WPT_ROOT},async()=>{
 const root=process.env.WPT_ROOT,files=loadOfficialManifest(new URL('./official-dom-manifest.json',import.meta.url).pathname,root),tracked=new Set(files.map(x=>x.path)),rows=plan(files,await readCohorts(new URL('./cohorts',import.meta.url).pathname));
 for(const file of ABORT_PROOF_SOURCES){const variant='/'+file.replace(/\.js$/,'.html'),row=rows.find(x=>x.source===file&&x.url===variant);assert.ok(row);
  for(const engine of ['npm','browserEnv','chrome']){assert.equal(row.support[engine],'reviewed');assert.ok(dispatch(row,engine,{probe:'p',asyncProbe:'a',chrome:'c',playwright:'p'}));assert.equal(preflightResource(root,row,engine,tracked).status,'ready')}
 }
});
