import test,{after} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync,mkdtempSync,rmSync,mkdirSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {pathToFileURL} from 'node:url';
import {spawnSync} from 'node:child_process';
import {dispatch} from './dispatch.mjs';
import {provisionalHost} from './battery-plan.mjs';
import {validWindowHost} from './cohorts/npm-window-events.mjs';
import {expectsGeneratedVm} from './npm-generated-host.mjs';
import {CLASSIC_ASSERTIONS,CLASSIC_ASSERTION_ROWS} from './npm-classic-assertion-proof.mjs';
import {SAME_REALM_HARNESS,SAME_REALM_REPORTER} from './npm-event-same-realm.mjs';
import {OWNED_GLOBAL_MODEL,OWNED_GLOBAL_SOURCES,validOwnedGlobalResources,validOwnedGlobalAssertions,validOwnedGlobalEvidence} from './npm-owned-global-host.mjs';
const root=process.env.WPT_TEST_ROOT,files=Object.keys(OWNED_GLOBAL_SOURCES),captured=[];
const resources=file=>({[file]:OWNED_GLOBAL_SOURCES[file].sha256,'resources/testharness.js':SAME_REALM_HARNESS,'resources/testharnessreport.js':SAME_REALM_REPORTER});
const rows=[...CLASSIC_ASSERTION_ROWS,{name:'__owned_global_foreign__',status:1,message:'assert_throws_js: function "()=>{throw __ownedForeignError}" threw object "TypeError: owned-global-foreign" ("TypeError") expected instance of function "function TypeError() { [native code] }" ("TypeError")'},{name:'__owned_global_listener__',status:1,message:'assert_unreached: owned listener proof Reached unreachable code'}];
function evidence(file,mode='chrome-158'){return {file,domConformance:mode,resources:resources(file),executedSourceSha256:OWNED_GLOBAL_SOURCES[file].scriptSha256,outputSuppressed:true,windowHost:{model:OWNED_GLOBAL_MODEL,scope:'provisional',windowIsActualGlobal:true,privateWindowBrand:true,intrinsics:'node-main-unaltered',methodIdentity:'original-eventtarget-operations',dedicatedIsolate:true,load:'synthetic-untrusted-after-scripts',nodePrototype:'unchanged',runtimePolicy:mode,cleanup:'restored',assertionResults:rows}};}
after(()=>{if(process.env.WPT_HOST_CONTROL_OUTPUT){mkdirSync(process.env.WPT_HOST_CONTROL_OUTPUT,{recursive:true});writeFileSync(join(process.env.WPT_HOST_CONTROL_OUTPUT,'owned-global-controls.json'),JSON.stringify(captured,null,2));}});
function run(file,mode,preload,expected=resources(file)) {
  const child=spawnSync(process.execPath,[new URL('./npm-owned-global-worker.mjs',import.meta.url).pathname,root,file,JSON.stringify(expected)],{encoding:'utf8',timeout:12000,maxBuffer:16000000,stdio:['ignore','pipe','pipe','pipe'],env:{...process.env,TURBO_DOM_WPT_CONFORMANCE:mode,...(preload?{NODE_OPTIONS:'--import='+pathToFileURL(preload).href}:{})}});
  assert.equal(child.status,0,child.stderr);const report=JSON.parse(child.stdout);captured.push({mode,preload:preload?readFileSync(preload,'utf8'):null,modeAttestation:child.output[3],stderr:child.stderr,report});return report;
}
test('only two exact owned-global routes accept their distinct proof',()=>{
  assert.equal(files.length,2);
  for(const file of files){
    const row={source:file,url:'/'+file.replace(/\.js$/,'.html'),support:{npm:'reviewed'}};
    assert.deepEqual(dispatch(row,'npm',{}),{script:'npm-owned-global-worker.mjs',args:[file]});
    assert.equal(dispatch({...row,url:row.url+'?changed'},'npm',{}),null);
    assert.equal(expectsGeneratedVm('npm',file),false);
    assert.equal(provisionalHost('npm',dispatch(row,'npm',{})),'owned-node-global-provisional');
    const good=evidence(file);assert.equal(validOwnedGlobalEvidence(good),true);assert.equal(validWindowHost('npm',good),true);
    for(const key of ['resources','windowHost','outputSuppressed','executedSourceSha256','domConformance']){const bad={...good};delete bad[key];assert.equal(validWindowHost('npm',bad),false,key);}
    for(const key of Object.keys(good.windowHost)){const host={...good.windowHost};delete host[key];assert.equal(validWindowHost('npm',{...good,windowHost:host}),false,key);}
    assert.equal(validOwnedGlobalEvidence({...good,authoredHost:{}}),false);assert.equal(validOwnedGlobalEvidence({...good,generatedHost:{}}),false);
    assert.equal(validOwnedGlobalEvidence({...good,domConformance:'spec'}),false);
    assert.equal(validOwnedGlobalEvidence({...good,domConformance:'other',windowHost:{...good.windowHost,runtimePolicy:'other'}}),false);
    assert.equal(validWindowHost('npm',{file,windowHost:{model:'split-vm-global-real-window'}}),false);
    assert.equal(validOwnedGlobalResources(file,{...resources(file),extra:'0'.repeat(64)}),false);
  }
  assert.equal(validOwnedGlobalResources('unknown',{}),false);assert.equal(validOwnedGlobalAssertions(null),false);
  for(let index=0;index<rows.length;index++)for(const key of ['status','name','message']){const bad=rows.map(row=>({...row}));bad[index][key]=key==='status'?0:'changed';assert.equal(validOwnedGlobalAssertions(bad),false);}
});
test('both original fixtures pass unchanged in both real owned policies',{skip:!root},()=>{
  for(const mode of ['chrome-158','spec'])for(const file of files){const report=run(file,mode);assert.equal(report.complete?.status,0,report.reason);assert.deepEqual(report.results.map(row=>row.status),OWNED_GLOBAL_SOURCES[file].names.map(()=>0));assert.equal(validWindowHost('npm',report),true);assert.equal(report.windowHost.assertionResults.length,11);}
});
test('all nine live assertion channels must reject deliberate failures',{skip:!root},()=>{
  const dir=mkdtempSync(join(tmpdir(),'owned-global-assert-'));
  try {const preload=join(dir,'preload.mjs');for(const mode of ['chrome-158','spec'])for(const name of Object.keys(CLASSIC_ASSERTIONS)){
    writeFileSync(preload,`let hits=0;Object.defineProperty(Object.prototype,'__ownedForeignError',{configurable:true,set(value){hits++;Object.defineProperty(globalThis,'__ownedForeignError',{value,writable:true,configurable:true});globalThis.${name}=()=>{};}});process.on('exit',()=>process.stderr.write('ownedMutationHits='+hits));`);
    const report=run(files[0],mode,preload);assert.equal(report.outcome,'harness-error');assert.equal(report.reason,'owned-global assertion delivery proof failed');assert.equal(report.complete,null);assert.equal(report.results.length,3);assert.equal(report.hostAssertionResults.find(row=>row.name==='__npm_classic_'+name+'__').status,0);assert.equal(captured.at(-1).stderr,'ownedMutationHits=1');assert.equal(validWindowHost('npm',report),false);
  }}finally{rmSync(dir,{recursive:true,force:true});}
});
test('actual owned host rejects changed providers and public Window labels',{skip:!root},()=>{
  const dir=mkdtempSync(join(tmpdir(),'owned-global-provider-')),runtime=pathToFileURL(new URL('../../src/runtime/events.mjs',import.meta.url).pathname).href;
  try {const preload=join(dir,'preload.mjs');for(const mode of ['chrome-158','spec'])for(const patch of [
    `import {EventTarget} from ${JSON.stringify(runtime)};EventTarget.prototype.dispatchEvent=function(){};`,
    `import vm from 'node:vm';vm.runInThisContext=function(code){return vm.runInNewContext(code)};`,
    `Object.defineProperty(Object.prototype,'__ownedForeignError',{configurable:true,set(value){Object.defineProperty(globalThis,'__ownedForeignError',{value,configurable:true});globalThis.window=globalThis.self=globalThis.globalThis={document:globalThis.document};}});`,
    `Object.defineProperty(Object.prototype,'__ownedForeignError',{configurable:true,set(value){Object.defineProperty(globalThis,'__ownedForeignError',{value,configurable:true});globalThis.EventTarget=class {addEventListener(){}dispatchEvent(){}};}});`,
  ]){writeFileSync(preload,patch);const report=run(files[0],mode,preload);assert.equal(report.outcome,'harness-error');assert.equal(report.complete,null);assert.equal(validWindowHost('npm',report),false);}
  }finally{rmSync(dir,{recursive:true,force:true});}
});
