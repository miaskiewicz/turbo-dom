import {scopedFaultPreload} from './test-support/npm-scoped-fault.mjs';
import { chromeDeliveryFixture } from './test-support/chrome-delivery-fixture.mjs';
import { SIGNAL_GUARD_SOURCE, SIGNAL_GUARD } from './signal-listener-guard.mjs';
import { HOST_ABORT_PROVIDER } from './cohorts/npm-window-events.mjs';
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {mkdtempSync,mkdirSync,copyFileSync,appendFileSync,writeFileSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {dirname,join} from 'node:path';
import {fileURLToPath,pathToFileURL} from 'node:url';
import {dispatch} from './dispatch.mjs';
import {provisionalHost} from './battery-plan.mjs';
import {workerRequiresResources,checkedBatteryOutcome} from './battery-run.mjs';
import {validWindowHost} from './cohorts/npm-window-events.mjs';
import {SAME_REALM_EVENT_SOURCES,SAME_REALM_EVENT_EVIDENCE,SAME_REALM_CUSTOM_PROOF,SAME_REALM_HARNESS,SAME_REALM_REPORTER,validSameRealmEvidence,validSameRealmResources} from './npm-event-same-realm.mjs';

const files=Object.keys(SAME_REALM_EVENT_SOURCES);
const hostFor=file=>file===SIGNAL_GUARD_SOURCE ? {...SAME_REALM_EVENT_EVIDENCE,abortProvider:HOST_ABORT_PROVIDER,listenerGuard:SIGNAL_GUARD} : SAME_REALM_EVENT_SOURCES[file].customSentinel ? {...SAME_REALM_EVENT_EVIDENCE,customEventSentinel:SAME_REALM_CUSTOM_PROOF} : SAME_REALM_EVENT_EVIDENCE;
const variant=file=>'/'+file.replace(/\.js$/,'.html');
const resources=file=>({[file]:SAME_REALM_EVENT_SOURCES[file].sha256,'resources/testharness.js':SAME_REALM_HARNESS,'resources/testharnessreport.js':SAME_REALM_REPORTER,...SAME_REALM_EVENT_SOURCES[file].helpers});
const worker=fileURLToPath(new URL('./npm-event-same-realm-worker.mjs',import.meta.url));
const eventModule=new URL('../../src/runtime/events.mjs',import.meta.url).href;
const root=process.env.WPT_TEST_ROOT;
function run(root,file,closure,extraEnv={}) {
  const child=spawnSync(process.execPath,[worker,root,file,JSON.stringify(closure)],{encoding:'utf8',timeout:20000,maxBuffer:4_000_000,env:{...process.env,...extraEnv}});
  assert.equal(child.status,0,child.stderr || String(child.error));
  return JSON.parse(child.stdout);
}

test('same-realm route requires exact evidence and resource closure',()=>{
  for(const file of files) {
    const row={source:file,url:variant(file),support:{npm:'reviewed'}};
    const route=dispatch(row,'npm',{});
    assert.equal(route.script,'npm-event-same-realm-worker.mjs');
    assert.equal(provisionalHost('npm',route),'node-main-realm-distinct-window');
    assert.equal(workerRequiresResources(route.script,row),true);
    assert.equal(validSameRealmResources(file,resources(file)),true);
    assert.equal(validSameRealmResources(file,{...resources(file),extra:'x'}),false);
    assert.equal(validSameRealmResources(file,{...resources(file),'resources/testharness.js':'changed'}),false);
    assert.equal(validSameRealmResources('unknown',resources(file)),false);
    assert.equal(validWindowHost('npm',{file,windowHost:hostFor(file)}),true);
    assert.equal(validWindowHost('npm',{file}),false);
    assert.equal(validWindowHost('npm',{file,windowHost:{model:'window-host',exceptionRealm:'vm-runtime-split'}}),false);
    for(const key of Object.keys(SAME_REALM_EVENT_EVIDENCE)) {
      const changed={...SAME_REALM_EVENT_EVIDENCE,[key]:'altered'};
      assert.equal(validSameRealmEvidence(changed),false,key);
      assert.equal(validWindowHost('npm',{file,windowHost:changed}),false,key);
    }
    assert.equal(checkedBatteryOutcome({results:[],complete:{status:0}},'npm',file),'harness-error');
  }
});

test('real pinned worker runs both inventories and rejects drift', {skip:!root},()=>{
  for(const file of files) {
    const report=run(root,file,resources(file));
    assert.equal(report.complete.status,0);
    assert.equal(report.results.length,SAME_REALM_EVENT_SOURCES[file].count);
    if(!['dom/ranges/Range-intersectsNode-binding.html','dom/traversal/TreeWalker-acceptNode-filter.html'].includes(file)) assert.ok(report.results.every(row=>row.status===0));
    assert.deepEqual(report.windowHost,hostFor(file));
    if(file==='dom/traversal/TreeWalker-acceptNode-filter.html') assert.equal(report.results.find(row=>row.name==='Testing with raw function filter').status,0);
  }
  const dir=mkdtempSync(join(tmpdir(),'event-realm-drift-'));
  try {
    const file=files[0];
    for(const name of Object.keys(resources(file))) {mkdirSync(dirname(join(dir,name)),{recursive:true});copyFileSync(join(root,name),join(dir,name));}
    appendFileSync(join(dir,file),'\n<!-- changed -->\n');
    const changed=createHash('sha256').update(requireRead(join(dir,file))).digest('hex');
    const report=run(dir,file,{...resources(file),[file]:changed});
    assert.equal(report.outcome,'unsupported');
    assert.match(report.reason,/closure changed/);
    assert.deepEqual(report.results,[]);
  } finally {rmSync(dir,{recursive:true,force:true});}
});

import {readFileSync as requireRead} from 'node:fs';
test('real worker exposes product faults and refuses lost listener assertions', {skip:!root},()=>{
  const dir=mkdtempSync(join(tmpdir(),'event-realm-fault-'));
  try {
    const file='dom/events/Event-initEvent.html', preload=join(dir,'preload.mjs');
    writeFileSync(preload,`import {Event} from ${JSON.stringify(eventModule)}; const old=Event.prototype.initEvent; Event.prototype.initEvent=function(...args){if(args.length===0)return;return Reflect.apply(old,this,args)};`);
    let report=run(root,file,resources(file),{NODE_OPTIONS:`--import=${pathToFileURL(preload).href}`});
    assert.equal(report.complete.status,0);
    assert.ok(report.results.some(row=>row.status===1),JSON.stringify(report));
    assert.deepEqual(report.windowHost,SAME_REALM_EVENT_EVIDENCE);
    const dataFile='dom/nodes/CharacterData-appendData.html';
    const domModule=new URL('../../src/runtime/dom.mjs',import.meta.url).href;
    writeFileSync(preload,scopedFaultPreload(dataFile,` const old=CharacterData.prototype.appendData; CharacterData.prototype.appendData=function(...args){if(args.length===0)return;return Reflect.apply(old,this,args)};`));
    report=run(root,dataFile,resources(dataFile),{NODE_OPTIONS:`--import=${pathToFileURL(preload).href}`});
    assert.equal(report.complete.status,0);
    assert.ok(report.results.some(row=>row.status===1),JSON.stringify(report));
    assert.deepEqual(report.windowHost,SAME_REALM_EVENT_EVIDENCE);
    const rangeFile='dom/ranges/Range-comparePoint-2.html';
    writeFileSync(preload,`import {Range} from ${JSON.stringify(domModule)}; const old=Range.prototype.comparePoint; Range.prototype.comparePoint=function(...args){if(args[0]===null)return 0;return Reflect.apply(old,this,args)};`);
    report=run(root,rangeFile,resources(rangeFile),{NODE_OPTIONS:`--import=${pathToFileURL(preload).href}`});
    assert.equal(report.complete.status,0);
    assert.ok(report.results.some(row=>row.status===1),JSON.stringify(report));
    assert.deepEqual(report.windowHost,SAME_REALM_EVENT_EVIDENCE);
    const staticFile='dom/ranges/StaticRange-constructor.html';
    writeFileSync(preload,`import {NodeRange} from ${JSON.stringify(domModule)}; const descriptor=Object.getOwnPropertyDescriptor(NodeRange.prototype,'startContainer'); const old=descriptor.get; descriptor.get=function(){Reflect.apply(old,this,[]);return null}; Object.defineProperty(NodeRange.prototype,'startContainer',descriptor);`);
    report=run(root,staticFile,resources(staticFile),{NODE_OPTIONS:`--import=${pathToFileURL(preload).href}`});
    assert.equal(report.complete.status,0);
    assert.ok(report.results.some(row=>row.status===1),JSON.stringify(report));
    assert.deepEqual(report.windowHost,SAME_REALM_EVENT_EVIDENCE);
    const walkerFile='dom/traversal/TreeWalker-acceptNode-filter.html';
    const badHelper={...resources(walkerFile),'dom/traversal/support/assert-node.js':'0'.repeat(64)};
    assert.equal(validSameRealmResources(walkerFile,badHelper),false);
    writeFileSync(preload,`import {TreeWalker} from ${JSON.stringify(domModule)}; TreeWalker.prototype.nextNode=function(){return null};`);
    report=run(root,walkerFile,resources(walkerFile),{NODE_OPTIONS:`--import=${pathToFileURL(preload).href}`});
    assert.equal(report.complete.status,0);
    assert.equal(report.results.find(row=>row.name==='Testing with raw function filter').status,1);
    assert.deepEqual(report.windowHost,SAME_REALM_EVENT_EVIDENCE);
    const generated='dom/events/Event-constructors.any.js';
    writeFileSync(preload,`import {Event} from ${JSON.stringify(eventModule)}; delete Event.prototype.initEvent;`);
    report=run(root,generated,resources(generated),{NODE_OPTIONS:`--import=${pathToFileURL(preload).href}`});
    assert.equal(report.complete.status,0);assert.ok(report.results.some(row=>row.status===1));assert.deepEqual(report.windowHost,SAME_REALM_EVENT_EVIDENCE);
    writeFileSync(preload,`import vm from 'node:vm'; const old=vm.runInThisContext; vm.runInThisContext=function(code,options){if(options?.filename==='dom/events/Event-constructors.any.js')code=code.replace('test(', 'void(');return Reflect.apply(old,this,[code,options])};`);
    report=run(root,generated,resources(generated),{NODE_OPTIONS:`--import=${pathToFileURL(preload).href}`});
    assert.equal(report.outcome,'harness-error');assert.match(report.reason,/inventory mismatch/);
    const custom='dom/events/CustomEvent.html';
    writeFileSync(preload,`import {CustomEvent} from ${JSON.stringify(eventModule)}; const old=CustomEvent.prototype.initCustomEvent; CustomEvent.prototype.initCustomEvent=function(...args){if(args.length===0)return;return Reflect.apply(old,this,args)};`);
    report=run(root,custom,resources(custom),{NODE_OPTIONS:`--import=${pathToFileURL(preload).href}`});
    assert.equal(report.complete.status,0);assert.equal(report.results.find(row=>row.name==='First parameter to initCustomEvent should be mandatory.').status,1);assert.deepEqual(report.windowHost,hostFor(custom));
    writeFileSync(preload,`import vm from 'node:vm'; const old=vm.runInThisContext; vm.runInThisContext=function(code,options){if(options?.filename==='same-realm-custom-sentinel.js')return;return Reflect.apply(old,this,[code,options])};`);
    report=run(root,custom,resources(custom),{NODE_OPTIONS:`--import=${pathToFileURL(preload).href}`});
    assert.equal(report.outcome,'unsupported');assert.match(report.reason,/custom event proof failed/);
    writeFileSync(preload,`import vm from 'node:vm'; const old=vm.runInThisContext; vm.runInThisContext=function(code,options){if(options?.filename==='dom/events/CustomEvent.html')code=code.replace('test(', 'void(');return Reflect.apply(old,this,[code,options])};`);
    report=run(root,custom,resources(custom),{NODE_OPTIONS:`--import=${pathToFileURL(preload).href}`});
    assert.equal(report.outcome,'harness-error');assert.match(report.reason,/inventory mismatch/);
    writeFileSync(preload,scopedFaultPreload('same-realm-listener-sentinel.js',`EventTarget.prototype.dispatchEvent=function(){return true};`));
    report=run(root,file,resources(file),{NODE_OPTIONS:`--import=${pathToFileURL(preload).href}`});
    assert.equal(report.outcome,'unsupported');
    assert.match(report.reason,/listener proof failed/);
    assert.deepEqual(report.results,[]);
  } finally {rmSync(dir,{recursive:true,force:true});}
});

test('saved reports need current same-realm evidence in every consumer',async()=>{
  const {compareBattery}=await import('./battery-compare.mjs');
  const {failureOracle}=await import('./failure-oracle.mjs');
  const {applyRuntimeReports}=await import('./uncovered-report.mjs');
  const {WPT_REVISION}=await import('./official-manifest.mjs');
  for(const file of files) {
    const url=variant(file),row={source:file,url,type:'testharness'},closure=resources(file);
    const results=[{name:'pass',status:0},{name:'fail',status:1,message:'observed'}];
    const base={file,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources:closure,results};
    const make=(engine,report)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},totals:{fail:0,windowHostFail:1},reports:[engine==='chrome'?chromeDeliveryFixture(report):report]});
    const chrome=make('chrome',{...base,browserVersion:'158.0.8127.88',results:results.map(x=>({...x,status:0}))});
    const wanted=new Map(['npm','browserEnv','chrome'].map(e=>[`${e}\0${file}\0${url}`,closure]));
    const invalidHosts=[undefined,{model:'window-host',exceptionRealm:'vm-runtime-split'},{...SAME_REALM_EVENT_EVIDENCE,listenerSentinel:'altered'}];
    if(SAME_REALM_EVENT_SOURCES[file].customSentinel) invalidHosts.push(SAME_REALM_EVENT_EVIDENCE);
    for(const windowHost of invalidHosts) {
      const report={...base,windowHost},candidate=make('npm',report);
      assert.equal(compareBattery(candidate,chrome).variants[0].outcome,'uncomparable');
      assert.equal(failureOracle(candidate,chrome).failures[0].attribution,'window-host-evidence-missing');
      const all={npm:candidate,browserEnv:make('browserEnv',base),chrome};
      assert.equal(applyRuntimeReports({records:[]},[row],all,wanted).records.find(x=>x.engine==='npm').category,'runtime-unverified');
    }
    const candidate=make('npm',{...base,windowHost:hostFor(file)});
    assert.equal(compareBattery(candidate,chrome).subtests[0].outcome,'window-host-needs-confirmation');
    assert.equal(failureOracle(candidate,chrome).failures[0].attribution,'window-host-needs-confirmation');
    const all={npm:candidate,browserEnv:make('browserEnv',base),chrome};
    assert.equal(applyRuntimeReports({records:[]},[row],all,wanted).records.find(x=>x.engine==='npm').category,'runtime-window-host-needs-confirmation');
  }
});
