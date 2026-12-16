import {prepareNativeAssertionFixture as prepareBatteryReport,summarizeNativeAssertionFixture as summarizeBatteryReports,compareNativeAssertionFixture as compareBattery,oracleNativeAssertionFixture as failureOracle,applyNativeAssertionFixture as applyRuntimeReports} from './test-support/native-assertion-unit-fixture.mjs';
import {TOKENLIST_NODE_EVIDENCE,TOKENLIST_NODE_SCRIPT_SHA256} from './npm-tokenlist-same-realm.mjs';
import { chromeDeliveryFixture } from './test-support/chrome-delivery-fixture.mjs';
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
import {TOKENLIST_ITERATION_SOURCE as file,TOKENLIST_PROOF_EVIDENCE} from './tokenlist-iteration-proof.mjs';
import {validWindowHost} from './cohorts/npm-window-events.mjs';




import {plan,readCohorts,provisionalHost} from './battery-plan.mjs';
import {loadOfficialManifest,WPT_REVISION} from './official-manifest.mjs';
const variant='/'+file,row={source:file,url:variant,type:'testharness'},resources={[file]:'4364ea98b20bfd3e3689c7f958aa2cc11f01d6af90046ab9e9b76a6dbbd45f8f','resources/testharness.js':'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa','resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae'};
const hostFor=engine=>engine==='npm'?{windowHost:TOKENLIST_NODE_EVIDENCE,outputSuppressed:true,executedSourceSha256:TOKENLIST_NODE_SCRIPT_SHA256}:{windowHost:TOKENLIST_PROOF_EVIDENCE,outputSuppressed:true};
const provisionalFor=engine=>engine==='npm'?'node-main-realm-guarded-tokenlist':'guarded-tokenlist-iteration';
const results=[{name:'pass',status:0},{name:'fail',status:1,message:'observed failure'}];
const item={file,variant,type:'testharness',outcome:'complete',complete:{status:0},resources,results};
const make=(engine,report)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},totals:{fail:1},reports:[engine==='chrome'?chromeDeliveryFixture(report):report]});
const chrome=make('chrome',{...item,browserVersion:'158.0.8127.88',results:results.map(x=>({...x,status:0}))});
test('old local DOMTokenList results fail closed without losing failures',()=>{
 for(const engine of ['npm','browserEnv']){const saved={...item},battery=make(engine,saved),batteries={npm:make('npm',item),browserEnv:make('browserEnv',item),chrome},wanted=new Map(['npm','browserEnv','chrome'].map(e=>[`${e}\0${file}\0${variant}`,resources]));assert.equal(validWindowHost(engine,saved),false);const report=prepareBatteryReport(saved,engine,row,resources);assert.equal(report.outcome,'harness-error');assert.deepEqual(report.results,results);assert.equal(compareBattery(battery,chrome).variants[0].outcome,'uncomparable');assert.match(failureOracle(battery,chrome).failures[0].attribution,/evidence-missing/);assert.equal(applyRuntimeReports({records:[]},[row],batteries,wanted).records.find(x=>x.engine===engine).category,'runtime-unverified')}
 assert.equal(validWindowHost('chrome',chrome.reports[0]),true);
});
test('proof-backed rows remain provisional',()=>{
 for(const engine of ['npm','browserEnv']){const saved={...item,...hostFor(engine)},report=prepareBatteryReport(saved,engine,row,resources);assert.equal(report.outcome,'complete');const totals=summarizeBatteryReports([row],[report],engine);assert.equal(totals.pass,0);assert.equal(totals.fail,0);assert.equal(totals.windowHostPass,1);assert.equal(totals.windowHostFail,1);assert.equal(validWindowHost(engine,{...saved,windowHost:{model:'wrong'}}),false);for(const key of Object.keys(saved.windowHost)){const bad={...saved.windowHost};delete bad[key];assert.equal(validWindowHost(engine,{...saved,windowHost:bad}),false)}}
});
test('combined plan restores all three exact routes',{skip:!process.env.WPT_ROOT},async()=>{const root=process.env.WPT_ROOT,files=loadOfficialManifest(new URL('./official-dom-manifest.json',import.meta.url).pathname,root),rows=plan(files,await readCohorts(new URL('./cohorts',import.meta.url).pathname));const found=rows.find(x=>x.source===file&&x.url===variant);assert.ok(found);assert.deepEqual(found.support,{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'});const {dispatch}=await import('./battery-run.mjs');const {NODE_DOCUMENT_CASES}=await import('./nodes-document-worker.mjs');const tools={chrome:'configured',playwright:'configured',probe:'configured',documentProbe:'configured'};for(const engine of ['npm','browserEnv']){const route=dispatch(found,engine,tools,NODE_DOCUMENT_CASES);assert.ok(route);assert.equal(provisionalHost(engine,route),provisionalFor(engine))}const frozen=JSON.parse((await import('node:fs')).readFileSync(new URL('../../docs/evidence/dom-conformance-v0.8.11/host-certification/frozen-common-5afb.json',import.meta.url)));assert.ok(frozen.variants.some(x=>x.source===file&&x.url===variant));});

test('planner labels the exact adapted local route provisional',()=>{for(const engine of ['npm','browserEnv'])assert.equal(provisionalHost(engine,{args:[file]}),provisionalFor(engine));assert.equal(provisionalHost('chrome',{args:[file]}),null);assert.equal(provisionalHost('npm',{args:['dom/nodes/other.html']}),null)});

test('valid proof stays provisional through comparison, oracle and uncovered reports',()=>{
 const batteries={npm:make('npm',{...item,...hostFor('npm')}),browserEnv:make('browserEnv',{...item,...hostFor('browserEnv')}),chrome};
 const wanted=new Map(['npm','browserEnv','chrome'].map(e=>[`${e}\0${file}\0${variant}`,resources]));
 for(const engine of ['npm','browserEnv']){
  const battery=batteries[engine];battery.totals={fail:0,windowHostFail:1};
  const compared=compareBattery(battery,chrome);assert.equal(compared.variants[0].outcome,'compared');assert.ok(compared.subtests.every(x=>x.outcome==='window-host-needs-confirmation'));
  const checked=failureOracle(battery,chrome);assert.equal(checked.failures[0].attribution,'window-host-needs-confirmation');assert.equal(checked.failures[0].controlState,'chrome-passes');
 }
 const uncovered=applyRuntimeReports({records:[]},[row],batteries,wanted);
 for(const engine of ['npm','browserEnv']){const record=uncovered.records.find(x=>x.engine===engine);assert.equal(record.category,'runtime-window-host-needs-confirmation');assert.match(record.reasons[0],engine==='npm'?/Node realm/:/iteration is guarded/)}
});
