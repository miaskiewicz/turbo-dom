import test,{after} from 'node:test';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync,writeFileSync,mkdtempSync,mkdirSync,rmSync,symlinkSync} from 'node:fs';
import {join,dirname} from 'node:path';
import {tmpdir} from 'node:os';
import {spawnSync} from 'node:child_process';
import {pathToFileURL} from 'node:url';
import {dispatch} from './dispatch.mjs';
import {expectsAuthoredVm} from './npm-authored-host.mjs';
import {validWindowHost} from './cohorts/npm-window-events.mjs';
import {provisionalHost} from './battery-plan.mjs';
import {TOKENLIST_ITERATION_SOURCE as file,TOKENLIST_PROOF_EVIDENCE} from './tokenlist-iteration-proof.mjs';
import {TOKENLIST_NODE_EVIDENCE,TOKENLIST_NODE_SCRIPT_SHA256,SAME_REALM_TOKENLIST_SOURCES,validTokenListNodeEvidence} from './npm-tokenlist-same-realm.mjs';
const root=process.env.WPT_TEST_ROOT;
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
const names=[file,'resources/testharness.js','resources/testharnessreport.js'];
const expected=base=>Object.fromEntries(names.map(name=>[name,sha(readFileSync(join(base,name)))]));
const captured=[];
after(()=>{if(process.env.WPT_HOST_CONTROL_OUTPUT){mkdirSync(process.env.WPT_HOST_CONTROL_OUTPUT,{recursive:true});writeFileSync(join(process.env.WPT_HOST_CONTROL_OUTPUT,'tokenlist-node-main.json'),JSON.stringify(captured,null,2));}});
function run(base=root,resources=expected(base),preload) {
  const child=spawnSync(process.execPath,[new URL('./npm-event-same-realm-worker.mjs',import.meta.url).pathname,base,file,JSON.stringify(resources)],{encoding:'utf8',timeout:12000,stdio:['ignore','pipe','pipe','pipe'],env:{...process.env,...(preload?{NODE_OPTIONS:'--import='+pathToFileURL(preload).href}:{})}});
  assert.equal(child.status,0,child.stderr);const report=JSON.parse(child.stdout);captured.push({modeAttestation:child.output[3],preload:preload?readFileSync(preload,'utf8'):null,report});return report;
}
test('one pinned token-list route needs both realm and callback evidence',()=>{
  const row={source:file,url:'/'+file,support:{npm:'reviewed',browserEnv:'reviewed'}};
  const route=dispatch(row,'npm',{});
  assert.deepEqual(route,{script:'npm-event-same-realm-worker.mjs',args:[file]});
  assert.equal(expectsAuthoredVm('npm',file),false);
  assert.equal(provisionalHost('npm',route),'node-main-realm-guarded-tokenlist');
  const resources={[file]:SAME_REALM_TOKENLIST_SOURCES[file].sha256,'resources/testharness.js':'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa','resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae'};
  const good={file,resources,windowHost:TOKENLIST_NODE_EVIDENCE,outputSuppressed:true,executedSourceSha256:TOKENLIST_NODE_SCRIPT_SHA256};
  assert.equal(validWindowHost('npm',good),true);
  for(const key of ['windowHost','outputSuppressed','executedSourceSha256','resources']){const bad={...good};delete bad[key];assert.equal(validTokenListNodeEvidence(bad),false,key);}
  for(const key of ['model','windowIsGlobal','runtimeErrorRealm','scope','assertionSentinel','tokenListProof','arrayIntrinsics','listenerSentinel','foreignErrorAssertion']){const host={...good.windowHost};delete host[key];assert.equal(validWindowHost('npm',{...good,windowHost:host}),false,key);}
  assert.equal(validWindowHost('npm',{...good,windowHost:TOKENLIST_PROOF_EVIDENCE}),false);
  assert.equal(validWindowHost('npm',{...good,windowHost:{...TOKENLIST_NODE_EVIDENCE,windowIsGlobal:false}}),false);
  assert.equal(validWindowHost('npm',{...good,windowHost:{...TOKENLIST_NODE_EVIDENCE,model:'npm-event-node-realm-v1'}}),false);
  assert.equal(validWindowHost('npm',{...good,windowHost:{...TOKENLIST_NODE_EVIDENCE,arrayIntrinsics:'engine-node-main-unchanged-v1'}}),false);
  assert.equal(validWindowHost('browserEnv',{file,windowHost:TOKENLIST_PROOF_EVIDENCE,outputSuppressed:true}),true);
});
test('real token-list fixture passes all six original rows in the runtime realm',{skip:!root},()=>{
  const report=run();assert.equal(report.complete.status,0);assert.equal(report.results.length,6);assert.ok(report.results.every(row=>row.status===0));
  assert.equal(validWindowHost('npm',report),true);assert.equal(report.windowHost.windowIsGlobal,true);assert.deepEqual(report.resources,expected(root));
  assert.equal(sha(JSON.stringify(report.results.map(row=>row.name).sort())),SAME_REALM_TOKENLIST_SOURCES[file].namesSha256);
});
test('real callback and foreign-error controls reject lost or swallowed assertions',{skip:!root},()=>{
  const dir=mkdtempSync(join(tmpdir(),'tokenlist-realm-fault-'));
  try{
    const preload=join(dir,'preload.mjs'),dom=new URL('../../src/runtime/dom.mjs',import.meta.url).href;
    for(const patch of [
      `DOMTokenList.prototype.forEach=function(){};`,
      `const old=DOMTokenList.prototype.forEach;DOMTokenList.prototype.forEach=function(fn,...args){return Reflect.apply(old,this,[(...items)=>{try{return Reflect.apply(fn,args[0],items)}catch{}},...args])};`,
    ]){
      writeFileSync(preload,`import {DOMTokenList} from ${JSON.stringify(dom)};${patch}`);
      const report=run(root,expected(root),preload);assert.equal(report.outcome,'unsupported');assert.equal(report.reason,'DOMTokenList assertion sentinel failed');assert.deepEqual(report.results,[]);
    }
    for(const mutation of [
      `if(options?.filename==='same-realm-sentinels.js')return;`,
      `if(options?.filename==='same-realm-sentinels.js')code='globalThis.assert_throws_js=()=>{};'+code;`,
      `if(options?.filename==='same-realm-listener-sentinel.js')return;`,
      `if(options?.filename==='same-realm-tokenlist-sentinel.js')return;`,
    ]){
      writeFileSync(preload,`import vm from 'node:vm';const old=vm.runInThisContext;vm.runInThisContext=function(code,options){${mutation}return Reflect.apply(old,this,[code,options])};`);
      const report=run(root,expected(root),preload);assert.equal(report.outcome,'unsupported');assert.match(report.reason,/assertion proof|listener proof|assertion sentinel/);assert.deepEqual(report.results,[]);
    }
  }finally{rmSync(dir,{recursive:true,force:true});}
});
test('empty iteration retains actual WPT failures and altered inventory rejects',{skip:!root},()=>{
  const dir=mkdtempSync(join(tmpdir(),'tokenlist-row-fault-'));
  try{
    const preload=join(dir,'preload.mjs'),dom=new URL('../../src/runtime/dom.mjs',import.meta.url).href;
    writeFileSync(preload,`import {DOMTokenList} from ${JSON.stringify(dom)};DOMTokenList.prototype.entries=function*(){};`);
    let report=run(root,expected(root),preload);assert.equal(report.complete.status,0);assert.equal(report.results.length,6);assert.equal(report.results.find(row=>row.name==='classList.entries').status,1);assert.equal(report.results.find(row=>row.name==='classList.forEach').status,1);assert.equal(validWindowHost('npm',report),true);
    writeFileSync(preload,`import vm from 'node:vm';const old=vm.runInThisContext;vm.runInThisContext=function(code,options){if(options?.filename===${JSON.stringify(file)})code=code.replace('test(', 'void(');return Reflect.apply(old,this,[code,options])};`);
    report=run(root,expected(root),preload);assert.equal(report.outcome,'harness-error');assert.match(report.reason,/inventory mismatch/);
  }finally{rmSync(dir,{recursive:true,force:true});}
});
test('Array aliases and method replacements cannot certify a Node intrinsic realm',{skip:!root},()=>{
  const dir=mkdtempSync(join(tmpdir(),'tokenlist-array-fault-'));
  try{
    const preload=join(dir,'preload.mjs');
    for(const mutation of [`globalThis.Array=vm.runInNewContext('Array');`,`Array.prototype.values=function values(){return [][Symbol.iterator]()};`]){
      writeFileSync(preload,`import vm from 'node:vm';const old=vm.runInThisContext;vm.runInThisContext=function(code,options){if(options?.filename==='testharness.js'){${mutation}}return Reflect.apply(old,this,[code,options])};`);
      const report=run(root,expected(root),preload);assert.equal(report.outcome,'unsupported');assert.match(report.reason,/Array intrinsics changed/);
    }
  }finally{rmSync(dir,{recursive:true,force:true});}
});
test('preloaded foreign native Array methods cannot become the captured Node proof',{skip:!root},()=>{
  const dir=mkdtempSync(join(tmpdir(),'tokenlist-array-preload-'));
  try{
    const preload=join(dir,'preload.mjs');
    const mutations=[
      `for(const key of ['keys','values','entries','forEach',Symbol.iterator])Array.prototype[key]=foreign[key];`,
      `Array.prototype[Symbol.iterator]=foreign[Symbol.iterator];`,
      `for(const key of ['keys','values','entries','forEach',Symbol.iterator]){Object.setPrototypeOf(foreign[key],Object.getPrototypeOf(function(){}));Array.prototype[key]=foreign[key];}`,
    ];
    for(const mutation of mutations){
      writeFileSync(preload,`import vm from 'node:vm';const foreign=vm.runInNewContext('Array.prototype');${mutation}`);
      const report=run(root,expected(root),preload);assert.equal(report.outcome,'unsupported');assert.equal(report.reason,'DOMTokenList Node Array intrinsics changed');assert.deepEqual(report.results,[]);
    }
  }finally{rmSync(dir,{recursive:true,force:true});}
});
test('changed pinned bytes, extra resources and root escapes reject',{skip:!root},()=>{
  const dir=mkdtempSync(join(tmpdir(),'tokenlist-resource-fault-')),outside=mkdtempSync(join(tmpdir(),'tokenlist-outside-'));
  try{
    for(const name of names){mkdirSync(dirname(join(dir,name)),{recursive:true});writeFileSync(join(dir,name),readFileSync(join(root,name)));}
    for(const name of names){const bytes=readFileSync(join(dir,name));writeFileSync(join(dir,name),Buffer.concat([bytes,Buffer.from(' ')]));const report=run(dir,expected(dir));assert.equal(report.outcome,'unsupported');assert.match(report.reason,/resource closure changed/);writeFileSync(join(dir,name),bytes);}
    let report=run(dir,{...expected(dir),'unused.js':'0'.repeat(64)});assert.equal(report.outcome,'harness-error');assert.equal(report.resourceMismatch,true);
    writeFileSync(join(outside,'escape.js'),'outside');symlinkSync(join(outside,'escape.js'),join(dir,'escape.js'));report=run(dir,{...expected(dir),'escape.js':sha('outside')});assert.equal(report.outcome,'harness-error');assert.equal(report.resourceMismatch,true);assert.match(report.reason,/outside WPT root/);
  }finally{rmSync(dir,{recursive:true,force:true});rmSync(outside,{recursive:true,force:true});}
});

test('owned Window identity cannot be replaced during the real fixture',{skip:!root},()=>{
  const dir=mkdtempSync(join(tmpdir(),'tokenlist-owned-window-fault-'));
  try {
    const preload=join(dir,'preload.mjs');
    writeFileSync(preload,`import vm from 'node:vm';const old=vm.runInThisContext;vm.runInThisContext=function(code,options){const result=Reflect.apply(old,this,[code,options]);if(options?.filename===${JSON.stringify(file)})Object.defineProperty(globalThis,'window',{value:{},configurable:true});return result};`);
    const report=run(root,expected(root),preload);
    assert.equal(report.outcome,'unsupported');
    assert.equal(report.reason,'DOMTokenList owned global changed during fixture');
    assert.equal(report.results.length,6);
  } finally {rmSync(dir,{recursive:true,force:true});}
});
