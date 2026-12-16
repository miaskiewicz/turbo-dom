import test,{after} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync,mkdtempSync,rmSync,mkdirSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {pathToFileURL} from 'node:url';
import {spawnSync} from 'node:child_process';
import {runWorker} from './worker-process.mjs';
import {workerRequiresResources} from './battery-run.mjs';
import {dispatch} from './dispatch.mjs';
import {provisionalHost} from './battery-plan.mjs';
import {validWindowHost} from './cohorts/npm-window-events.mjs';
import {expectsGeneratedVm} from './npm-generated-host.mjs';
import {CLASSIC_ASSERTIONS,CLASSIC_ASSERTION_ROWS} from './npm-classic-assertion-proof.mjs';
import {SAME_REALM_HARNESS,SAME_REALM_REPORTER} from './npm-event-same-realm.mjs';
import {OWNED_GLOBAL_MODEL,OWNED_GLOBAL_SOURCES,validOwnedGlobalResources,validOwnedGlobalAssertions,validOwnedGlobalEvidence} from './npm-owned-global-host.mjs';
const root=process.env.WPT_TEST_ROOT,files=Object.keys(OWNED_GLOBAL_SOURCES),captured=[];
const transportFixture='dom/window-extends-event-target.html';
const errorFixture='dom/events/EventListener-handleEvent-not-callable-after-caught-exception.html';
const resources=file=>({[file]:OWNED_GLOBAL_SOURCES[file].sha256,'resources/testharness.js':SAME_REALM_HARNESS,'resources/testharnessreport.js':SAME_REALM_REPORTER});
const rows=[...CLASSIC_ASSERTION_ROWS,{name:'__owned_global_foreign__',status:1,message:'assert_throws_js: function "()=>{throw __ownedForeignError}" threw object "TypeError: owned-global-foreign" ("TypeError") expected instance of function "function TypeError() { [native code] }" ("TypeError")'},{name:'__owned_global_listener__',status:1,message:'assert_unreached: owned listener proof Reached unreachable code'}];
function evidence(file,mode='chrome-158'){const terminal=OWNED_GLOBAL_SOURCES[file].terminalDeclaration;return {file,...(terminal?{execution:{status:0,signal:null,errorCode:null}}:{}),domConformance:mode,resources:resources(file),executedSourceSha256:OWNED_GLOBAL_SOURCES[file].scriptSha256,outputSuppressed:true,windowHost:{model:OWNED_GLOBAL_MODEL,scope:'provisional',windowIsActualGlobal:true,privateWindowBrand:true,intrinsics:'node-main-unaltered',methodIdentity:'original-eventtarget-operations',dedicatedIsolate:true,load:'synthetic-untrusted-after-scripts',nodePrototype:'unchanged',runtimePolicy:mode,cleanup:terminal?'terminal-process-disposal':'restored',...(terminal?{cleanupError:'Owned global Window cleanup failed',privateEventAndReportAuthorityRevoked:true,remainingGlobal:terminal.name,remainingGlobalSourceSha256:terminal.sourceSha256}:{}),assertionResults:rows}};}
after(()=>{if(process.env.WPT_HOST_CONTROL_OUTPUT){mkdirSync(process.env.WPT_HOST_CONTROL_OUTPUT,{recursive:true});writeFileSync(join(process.env.WPT_HOST_CONTROL_OUTPUT,'owned-global-controls.json'),JSON.stringify(captured,null,2));}});
function run(file,mode,preload,expected=resources(file)) {
  const child=spawnSync(process.execPath,[new URL('./npm-owned-global-worker.mjs',import.meta.url).pathname,root,file,JSON.stringify(expected)],{encoding:'utf8',timeout:12000,maxBuffer:16000000,stdio:['ignore','pipe','pipe','pipe'],env:{...process.env,TURBO_DOM_WPT_CONFORMANCE:mode,...(preload?{NODE_OPTIONS:'--import='+pathToFileURL(preload).href}:{})}});
  assert.equal(child.status,0,child.stderr);const rawReport=JSON.parse(child.stdout),report={...rawReport,...(OWNED_GLOBAL_SOURCES[file]?.terminalDeclaration?{execution:{status:child.status,signal:child.signal,errorCode:child.error?.code??null}}:{})};captured.push({mode,preload:preload?readFileSync(preload,'utf8'):null,modeAttestation:child.output[3],stderr:child.stderr,rawReport,report});return report;
}
test('only three exact owned-global routes accept their distinct proof',()=>{
  assert.equal(files.length,3);
  for(const file of files){
    const row={source:file,url:'/'+file.replace(/\.js$/,'.html'),support:{npm:'reviewed'}};
    assert.deepEqual(dispatch(row,'npm',{}),{script:'npm-owned-global-worker.mjs',args:[file]});
    assert.equal(dispatch({...row,url:row.url+'?changed'},'npm',{}),null);
    assert.equal(expectsGeneratedVm('npm',file),false);
    assert.equal(provisionalHost('npm',dispatch(row,'npm',{})),'owned-node-global-provisional');
    assert.equal(workerRequiresResources(dispatch(row,'npm',{}).script,row),true);
    const good=evidence(file);assert.equal(validOwnedGlobalEvidence(good),true);assert.equal(validWindowHost('npm',good),true);
    for(const key of ['resources','windowHost','outputSuppressed','executedSourceSha256','domConformance']){const bad={...good};delete bad[key];assert.equal(validWindowHost('npm',bad),false,key);}
    for(const key of Object.keys(good.windowHost)){const host={...good.windowHost};delete host[key];assert.equal(validWindowHost('npm',{...good,windowHost:host}),false,key);}
    assert.equal(validOwnedGlobalEvidence({...good,authoredHost:{}}),false);assert.equal(validOwnedGlobalEvidence({...good,generatedHost:{}}),false);
    assert.equal(validOwnedGlobalEvidence({...good,domConformance:'spec'}),false);
    assert.equal(validOwnedGlobalEvidence({...good,domConformance:'other',windowHost:{...good.windowHost,runtimePolicy:'other'}}),false);
    assert.equal(validWindowHost('npm',{file,windowHost:{model:'split-vm-global-real-window'}}),false);
    assert.equal(validOwnedGlobalResources(file,{...resources(file),extra:'0'.repeat(64)}),false);
    if(OWNED_GLOBAL_SOURCES[file].terminalDeclaration){const missing={...good};delete missing.execution;assert.equal(validOwnedGlobalEvidence(missing),false);for(const execution of [{status:1,signal:null,errorCode:null},{status:0,signal:'SIGTERM',errorCode:null},{status:0,signal:null,errorCode:'ETIMEDOUT'},{status:0},{status:0,signal:null}])assert.equal(validOwnedGlobalEvidence({...good,execution}),false);}
  }
  assert.equal(validOwnedGlobalResources('unknown',{}),false);assert.equal(validOwnedGlobalAssertions(null),false);
  for(let index=0;index<rows.length;index++)for(const key of ['status','name','message']){const bad=rows.map(row=>({...row}));bad[index][key]=key==='status'?0:'changed';assert.equal(validOwnedGlobalAssertions(bad),false);}
});
test('original owned fixtures pass unchanged in both real policies',{skip:!root},()=>{
  for(const mode of ['chrome-158','spec'])for(const file of files){const report=run(file,mode);assert.equal(report.complete?.status,0,report.reason);assert.deepEqual(report.results.map(row=>row.status),OWNED_GLOBAL_SOURCES[file].names.map(()=>file===errorFixture&&mode==='chrome-158'?1:0));assert.equal(validWindowHost('npm',report),true);assert.equal(report.windowHost.assertionResults.length,11);}
});
test('all nine live assertion channels must reject deliberate failures',{skip:!root},()=>{
  const dir=mkdtempSync(join(tmpdir(),'owned-global-assert-'));
  try {const preload=join(dir,'preload.mjs');for(const mode of ['chrome-158','spec'])for(const name of Object.keys(CLASSIC_ASSERTIONS)){
    writeFileSync(preload,`let hits=0;Object.defineProperty(Object.prototype,'__ownedForeignError',{configurable:true,set(value){hits++;Object.defineProperty(globalThis,'__ownedForeignError',{value,writable:true,configurable:true});globalThis.${name}=()=>{};}});process.on('exit',()=>process.stderr.write('ownedMutationHits='+hits));`);
    const report=run(transportFixture,mode,preload);assert.equal(report.outcome,'harness-error');assert.equal(report.reason,'owned-global assertion delivery proof failed');assert.equal(report.complete,null);assert.equal(report.results.length,3);assert.equal(report.hostAssertionResults.find(row=>row.name==='__npm_classic_'+name+'__').status,0);assert.equal(captured.at(-1).stderr,'ownedMutationHits=1');assert.equal(validWindowHost('npm',report),false);
  }}finally{rmSync(dir,{recursive:true,force:true});}
});
test('actual owned host rejects changed providers and public Window labels',{skip:!root},()=>{
  const dir=mkdtempSync(join(tmpdir(),'owned-global-provider-')),runtime=pathToFileURL(new URL('../../src/runtime/events.mjs',import.meta.url).pathname).href;
  try {const preload=join(dir,'preload.mjs');for(const mode of ['chrome-158','spec'])for(const patch of [
    `import {EventTarget} from ${JSON.stringify(runtime)};EventTarget.prototype.dispatchEvent=function(){};`,
    `import vm from 'node:vm';vm.runInThisContext=function(code){return vm.runInNewContext(code)};`,
    `Object.defineProperty(Object.prototype,'__ownedForeignError',{configurable:true,set(value){Object.defineProperty(globalThis,'__ownedForeignError',{value,configurable:true});globalThis.window=globalThis.self=globalThis.globalThis={document:globalThis.document};}});`,
    `Object.defineProperty(Object.prototype,'__ownedForeignError',{configurable:true,set(value){Object.defineProperty(globalThis,'__ownedForeignError',{value,configurable:true});globalThis.EventTarget=class {addEventListener(){}dispatchEvent(){}};}});`,
    `Object.defineProperty(Object.prototype,'__ownedForeignError',{configurable:true,set(value){Object.defineProperty(globalThis,'__ownedForeignError',{value,configurable:true});globalThis.Node=class Node {};}});`,
  ]){writeFileSync(preload,patch);const report=run(transportFixture,mode,preload);assert.equal(report.outcome,'harness-error');assert.equal(report.complete,null);assert.equal(validWindowHost('npm',report),false);}
  }finally{rmSync(dir,{recursive:true,force:true});}
});

test('real error-report loss and wrong-realm payload stay visible WPT failures',{skip:!root},()=>{
  const dir=mkdtempSync(join(tmpdir(),'owned-global-report-'));
  const events=new URL('../../src/runtime/events.mjs',import.meta.url).href,reporting=new URL('../../src/runtime/error-reporting.mjs',import.meta.url).href;
  try {const preload=join(dir,'preload.mjs');for(const mode of ['spec'])for(const kind of ['lost-report','foreign-error']){
    const patch=kind==='lost-report'
      ? `import {Event} from ${JSON.stringify(events)};let hits=0;const get=Object.getOwnPropertyDescriptor(Event.prototype,'type').get,seen=new WeakSet;Object.defineProperty(Event.prototype,'type',{configurable:true,enumerable:true,get(){const value=Reflect.apply(get,this,[]);if(value==='error'&&!seen.has(this)){seen.add(this);hits++;}return value==='error'?'__lost_runtime_error':value;}});process.on('exit',()=>process.stderr.write('reportMutationHits='+hits));`
      : `import vm from 'node:vm';import {ErrorEvent} from ${JSON.stringify(reporting)};const foreign=vm.runInNewContext('new TypeError("foreign report fault")');let hits=0;const seen=new WeakSet;Object.defineProperty(ErrorEvent.prototype,'error',{configurable:true,enumerable:true,get(){if(!seen.has(this)){seen.add(this);hits++;}return foreign;}});process.on('exit',()=>process.stderr.write('reportMutationHits='+hits));`;
    writeFileSync(preload,patch);const report=run(errorFixture,mode,preload);
    assert.equal(report.complete?.status,0,report.reason);assert.deepEqual(report.results.map(row=>row.status),[1,1]);assert.equal(validWindowHost('npm',report),true);
    const expected=kind==='lost-report'?'assert_equals: exactly one error should be reported expected 1 but got 0':'assert_true: a TypeError should be reported expected true got false';
    assert.ok(report.results.every(row=>row.message===expected));assert.ok(captured.at(-1).stderr.endsWith('reportMutationHits=2'));
  }}finally{rmSync(dir,{recursive:true,force:true});}
});

test('terminal cleanup accepts only the pinned immutable declaration',{skip:!root},()=>{
  const dir=mkdtempSync(join(tmpdir(),'owned-global-terminal-'));
  try {const preload=join(dir,'preload.mjs');for(const mode of ['chrome-158','spec'])for(const change of [
    "Object.defineProperty(globalThis,'__unexpectedTerminal',{value:1,configurable:false})",
    "globalThis.collectReportedErrors=function changed(){}",
  ]){
    writeFileSync(preload,`Object.defineProperty(Object.prototype,'__ownedForeignError',{configurable:true,set(value){Object.defineProperty(globalThis,'__ownedForeignError',{value,configurable:true});${change};}});`);
    const report=run(errorFixture,mode,preload);assert.equal(report.outcome,'harness-error');assert.equal(report.complete,null);assert.match(report.reason,/owned-global cleanup/);assert.deepEqual(report.results.map(row=>row.status),mode==='spec'?[0,0]:[1,1]);assert.equal(validWindowHost('npm',report),false);
  }}finally{rmSync(dir,{recursive:true,force:true});}
});
test('terminal fixture must actually exit its dedicated process',{skip:!root},async()=>{
  const dir=mkdtempSync(join(tmpdir(),'owned-global-exit-'));
  try {const preload=join(dir,'preload.mjs'),worker=new URL('./npm-owned-global-worker.mjs',import.meta.url).pathname;
    for(const mode of ['chrome-158','spec'])for(const blocked of [false,true]){
      writeFileSync(preload,`setInterval(()=>{},1000);process.on('exit',()=>process.stderr.write('terminalExitObserved'));${blocked?'process.exit=function blockedExit(){};':''}`);
      const run=await runWorker(worker,[root,errorFixture,JSON.stringify(resources(errorFixture))],{timeout:1000,env:{TURBO_DOM_WPT_CONFORMANCE:mode,NODE_OPTIONS:'--import='+pathToFileURL(preload).href}});
      captured.push({kind:'terminal-process-exit',mode,blocked,preload:readFileSync(preload,'utf8'),run});
      const rawReport=JSON.parse(run.stdout),report={...rawReport,execution:{...run.execution,status:run.status,signal:run.signal,errorCode:run.error?.code??null}};assert.equal(validWindowHost('npm',rawReport),false);assert.equal(validWindowHost('npm',report),!blocked);assert.equal(report.windowHost.cleanup,'terminal-process-disposal');assert.equal(report.windowHost.privateEventAndReportAuthorityRevoked,true);assert.equal(report.windowHost.cleanupError,'Owned global Window cleanup failed');assert.deepEqual(report.results.map(row=>row.status),mode==='spec'?[0,0]:[1,1]);
      if(blocked){assert.equal(run.error?.code,'ETIMEDOUT');assert.notEqual(run.status,0);}
      else{assert.equal(run.status,0,run.stderr);assert.equal(run.error,undefined);assert.ok(run.stderr.endsWith('terminalExitObserved'));}
    }
  }finally{rmSync(dir,{recursive:true,force:true});}
});
