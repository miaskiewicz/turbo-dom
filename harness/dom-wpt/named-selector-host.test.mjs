import {scopedFaultPreload} from './test-support/npm-scoped-fault.mjs';
import { chromeDeliveryFixture } from './test-support/chrome-delivery-fixture.mjs';
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {mkdtempSync,writeFileSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {fileURLToPath,pathToFileURL} from 'node:url';
import {NAMED_SELECTOR_SOURCES,NAMED_SELECTOR_PROOF,NAMED_WINDOW_PROVIDER,validWindowHost} from './cohorts/npm-window-events.mjs';
import {dispatch} from './dispatch.mjs';
import {workerRequiresResources,checkedBatteryOutcome} from './battery-run.mjs';
import {provisionalHost} from './battery-plan.mjs';
const root=process.env.WPT_TEST_ROOT,worker=fileURLToPath(new URL('./npm-window-event-worker.mjs',import.meta.url));
const harness='7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa',reporter='3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae';
const resources=file=>({[file]:NAMED_SELECTOR_SOURCES[file].hash,'resources/testharness.js':harness,'resources/testharnessreport.js':reporter});
function run(file,env={},closure=resources(file)) {const child=spawnSync(process.execPath,[worker,root,file,JSON.stringify(closure)],{encoding:'utf8',timeout:15000,env:{...process.env,...env}});assert.equal(child.status,0,child.stderr);return JSON.parse(child.stdout);}

test('named selector reports require current staged-ID and assertion evidence',()=>{
 for(const [file,spec] of Object.entries(NAMED_SELECTOR_SOURCES)) {
  const row={source:file,url:`/${file}`,support:{npm:'reviewed'}},route=dispatch(row,'npm',{});
  assert.equal(route.script,'npm-window-event-worker.mjs');assert.equal(workerRequiresResources(route.script,row),true);assert.equal(provisionalHost('npm',route),'split-window');
  const host={model:'split-vm-global-real-window',namedGlobals:[spec.id]};
  assert.equal(validWindowHost('npm',{file,windowHost:host}),false);
  assert.equal(checkedBatteryOutcome({results:[],complete:{status:0},windowHost:host},'npm',file),'harness-error');
  assert.equal(validWindowHost('npm',{file,windowHost:{...host,namedSelectorProof:'old'}}),false);
  assert.equal(validWindowHost('npm',{file,windowHost:{...host,namedSelectorProof:NAMED_SELECTOR_PROOF,namedProvider:NAMED_WINDOW_PROVIDER}}),true);
 }
});
test('real WPT worker executes exact inventories and preserves product faults',{skip:!root},()=>{
 for(const file of Object.keys(NAMED_SELECTOR_SOURCES)) {const r=run(file);assert.equal(r.complete.status,0);assert.deepEqual(r.results.map(x=>x.name),NAMED_SELECTOR_SOURCES[file].names);assert.ok(r.results.every(x=>x.status===0));assert.equal(r.windowHost.namedSelectorProof,NAMED_SELECTOR_PROOF);assert.deepEqual(r.resources,resources(file));}
 const dir=mkdtempSync(join(tmpdir(),'named-selector-fault-'));
 try {
  const preload=join(dir,'preload.mjs'),module=new URL('../../src/runtime/dom.mjs',import.meta.url).href;
  writeFileSync(preload,scopedFaultPreload('dom/nodes/querySelector-empty-id.html',`const old=Element.prototype.querySelectorAll; Element.prototype.querySelectorAll=function(s){if(s==='[id]')return [];return Reflect.apply(old,this,[s])};`));
  const report=run('dom/nodes/querySelector-empty-id.html',{NODE_OPTIONS:`--import=${pathToFileURL(preload).href}`});
  assert.equal(report.complete.status,0);assert.equal(report.results[0].status,1);assert.equal(report.windowHost.namedSelectorProof,NAMED_SELECTOR_PROOF);
  writeFileSync(preload,`import vm from 'node:vm'; const old=vm.runInContext; vm.runInContext=function(code,context,options){if(options?.filename==='named-selector-sentinel.js')return;return Reflect.apply(old,this,[code,context,options])};`);
  const suppressed=run('dom/nodes/querySelector-empty-id.html',{NODE_OPTIONS:`--import=${pathToFileURL(preload).href}`});
  assert.equal(suppressed.outcome,'unsupported');assert.match(suppressed.reason,/assertion proof failed/);assert.deepEqual(suppressed.results,[]);
  const file='dom/nodes/querySelector-empty-id.html';const drift=run(file,{}, {...resources(file),'resources/testharness.js':'0'.repeat(64)});
  assert.equal(drift.outcome,'harness-error');assert.equal(drift.resourceMismatch,true);

 } finally {rmSync(dir,{recursive:true,force:true});}
});

test('all report consumers hold saved rows without named-selector proof',async()=>{
 const {compareBattery}=await import('./battery-compare.mjs');
 const {failureOracle}=await import('./failure-oracle.mjs');
 const {applyRuntimeReports}=await import('./uncovered-report.mjs');
 const {WPT_REVISION}=await import('./official-manifest.mjs');
 for(const [file,spec] of Object.entries(NAMED_SELECTOR_SOURCES)) {
  const variant='/'+file,row={source:file,url:variant,type:'testharness'},closure=resources(file);
  const results=[{name:'pass',status:0},{name:'fail',status:1,message:'observed'}];
  const base={file,variant,type:'testharness',outcome:'complete',complete:{status:0},resources:closure,results};
  const make=(engine,report)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},totals:{fail:0,windowHostFail:1},reports:[engine==='chrome'?chromeDeliveryFixture(report):report]});
  const chrome=make('chrome',{...base,browserVersion:'158.0.8127.88',results:results.map(x=>({...x,status:0}))});
  const wanted=new Map(['npm','browserEnv','chrome'].map(e=>[`${e}\0${file}\0${variant}`,closure]));
  for(const windowHost of [undefined,{model:'split-vm-global-real-window',namedGlobals:[spec.id]},{model:'split-vm-global-real-window',namedGlobals:[spec.id],namedSelectorProof:'old'}]) {
   const candidate=make('npm',{...base,windowHost});assert.equal(compareBattery(candidate,chrome).variants[0].outcome,'uncomparable');
   assert.equal(failureOracle(candidate,chrome).failures[0].attribution,'window-host-evidence-missing');
   assert.equal(applyRuntimeReports({records:[]},[row],{npm:candidate,browserEnv:make('browserEnv',base),chrome},wanted).records.find(x=>x.engine==='npm').category,'runtime-unverified');
  }
  const candidate=make('npm',{...base,windowHost:{model:'split-vm-global-real-window',namedGlobals:[spec.id],namedSelectorProof:NAMED_SELECTOR_PROOF,namedProvider:NAMED_WINDOW_PROVIDER}});
  assert.equal(compareBattery(candidate,chrome).subtests[0].outcome,'window-host-needs-confirmation');
  assert.equal(failureOracle(candidate,chrome).failures[0].attribution,'window-host-needs-confirmation');
 }
});
