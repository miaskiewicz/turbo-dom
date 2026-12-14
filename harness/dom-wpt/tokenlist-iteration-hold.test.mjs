import {test} from 'node:test';
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
import {TOKENLIST_ITERATION_SOURCE as file,TOKENLIST_PROOF_EVIDENCE} from './tokenlist-iteration-proof.mjs';
import {validWindowHost} from './cohorts/npm-window-events.mjs';
import {prepareBatteryReport,summarizeBatteryReports} from './battery-run.mjs';
import {compareBattery} from './battery-compare.mjs';
import {failureOracle} from './failure-oracle.mjs';
import {applyRuntimeReports} from './uncovered-report.mjs';
import {plan,readCohorts,provisionalHost} from './battery-plan.mjs';
import {loadOfficialManifest,WPT_REVISION} from './official-manifest.mjs';
const variant='/'+file,row={source:file,url:variant,type:'testharness'},resources={[file]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};
const results=[{name:'pass',status:0},{name:'fail',status:1,message:'observed failure'}];
const item={file,variant,type:'testharness',outcome:'complete',complete:{status:0},resources,results};
const make=(engine,report)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},totals:{fail:1},reports:[report]});
const chrome=make('chrome',{...item,browserVersion:'158.0.8127.88',results:results.map(x=>({...x,status:0}))});
test('old local DOMTokenList results fail closed without losing failures',()=>{
 for(const engine of ['npm','browserEnv']){const saved={...item},battery=make(engine,saved),batteries={npm:make('npm',item),browserEnv:make('browserEnv',item),chrome},wanted=new Map(['npm','browserEnv','chrome'].map(e=>[`${e}\0${file}\0${variant}`,resources]));assert.equal(validWindowHost(engine,saved),false);const report=prepareBatteryReport(saved,engine,row,resources);assert.equal(report.outcome,'harness-error');assert.deepEqual(report.results,results);assert.equal(compareBattery(battery,chrome).variants[0].outcome,'uncomparable');assert.match(failureOracle(battery,chrome).failures[0].attribution,/evidence-missing/);assert.equal(applyRuntimeReports({records:[]},[row],batteries,wanted).records.find(x=>x.engine===engine).category,'runtime-unverified')}
 assert.equal(validWindowHost('chrome',chrome.reports[0]),true);
});
test('proof-backed rows remain provisional',()=>{
 for(const engine of ['browserEnv']){const saved={...item,windowHost:TOKENLIST_PROOF_EVIDENCE,outputSuppressed:true},report=prepareBatteryReport(saved,engine,row,resources);assert.equal(report.outcome,'complete');const totals=summarizeBatteryReports([row],[report],engine);assert.equal(totals.pass,0);assert.equal(totals.fail,0);assert.equal(totals.windowHostPass,1);assert.equal(totals.windowHostFail,1);assert.equal(validWindowHost(engine,{...saved,windowHost:{model:'wrong'}}),false);for(const key of Object.keys(TOKENLIST_PROOF_EVIDENCE)){const bad={...TOKENLIST_PROOF_EVIDENCE};delete bad[key];assert.equal(validWindowHost(engine,{...saved,windowHost:bad}),false)}}
});
test('combined plan restores native while npm stays held',{skip:!process.env.WPT_ROOT},async()=>{const root=process.env.WPT_ROOT,files=loadOfficialManifest(new URL('./official-dom-manifest.json',import.meta.url).pathname,root),rows=plan(files,await readCohorts(new URL('./cohorts',import.meta.url).pathname));const found=rows.find(x=>x.source===file&&x.url===variant);assert.ok(found);assert.deepEqual(found.support,{npm:'unsupported',browserEnv:'reviewed',chrome:'reviewed'});const {dispatch}=await import('./battery-run.mjs');const {NODE_DOCUMENT_CASES}=await import('./nodes-document-worker.mjs');const tools={chrome:'configured',playwright:'configured',probe:'configured',documentProbe:'configured'};for(const engine of ['browserEnv']){const route=dispatch(found,engine,tools,NODE_DOCUMENT_CASES);assert.ok(route);assert.equal(provisionalHost(engine,route),'guarded-tokenlist-iteration')}const frozen=JSON.parse((await import('node:fs')).readFileSync(new URL('../../docs/evidence/dom-conformance-v0.8.11/host-certification/frozen-common-5afb.json',import.meta.url)));assert.ok(frozen.variants.some(x=>x.source===file&&x.url===variant));});

test('planner labels the exact adapted local route provisional',()=>{for(const engine of ['npm','browserEnv'])assert.equal(provisionalHost(engine,{args:[file]}),'guarded-tokenlist-iteration');assert.equal(provisionalHost('chrome',{args:[file]}),null);assert.equal(provisionalHost('npm',{args:['dom/nodes/other.html']}),null)});

test('valid proof stays provisional through comparison, oracle and uncovered reports',()=>{
 const proof={...item,windowHost:TOKENLIST_PROOF_EVIDENCE,outputSuppressed:true};
 const batteries={npm:make('npm',proof),browserEnv:make('browserEnv',proof),chrome};
 const wanted=new Map(['npm','browserEnv','chrome'].map(e=>[`${e}\0${file}\0${variant}`,resources]));
 for(const engine of ['browserEnv']){
  const battery=batteries[engine];battery.totals={fail:0,windowHostFail:1};
  const compared=compareBattery(battery,chrome);assert.equal(compared.variants[0].outcome,'compared');assert.ok(compared.subtests.every(x=>x.outcome==='window-host-needs-confirmation'));
  const checked=failureOracle(battery,chrome);assert.equal(checked.failures[0].attribution,'window-host-needs-confirmation');assert.equal(checked.failures[0].controlState,'chrome-passes');
 }
 const uncovered=applyRuntimeReports({records:[]},[row],batteries,wanted);
 for(const engine of ['browserEnv']){const record=uncovered.records.find(x=>x.engine===engine);assert.equal(record.category,'runtime-window-host-needs-confirmation');assert.match(record.reasons[0],/iteration is guarded/)}
});

test('npm direct worker stays held even with proof',()=>{const saved={...item,windowHost:TOKENLIST_PROOF_EVIDENCE,outputSuppressed:true};assert.equal(validWindowHost('npm',saved),false);const run=spawnSync(process.execPath,[fileURLToPath(new URL('./worker.mjs',import.meta.url)),'/unused',file,'{}'],{encoding:'utf8',timeout:5000});assert.equal(run.status,0,run.stderr);assert.equal(JSON.parse(run.stdout).outcome,'unsupported')});
