import {SAME_REALM_COLLECTION_SOURCES} from './npm-collection-same-realm.mjs';
import test,{after} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync,mkdtempSync,mkdirSync,rmSync,symlinkSync} from 'node:fs';
import {join,dirname} from 'node:path';
import {tmpdir} from 'node:os';
import {spawnSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {pathToFileURL} from 'node:url';
import {dispatch} from './dispatch.mjs';
import {provisionalHost} from './battery-plan.mjs';
import {AUTHORED_VM_SOURCES,expectsAuthoredVm} from './npm-authored-host.mjs';
import {validWindowHost} from './cohorts/npm-window-events.mjs';
import {NPM_TREEWALKER} from './cohorts/npm-treewalker.mjs';
import {SAME_REALM_TREEWALKER_SOURCES,treeWalkerNodeEvidence,validTreeWalkerNodeEvidence} from './npm-treewalker-same-realm.mjs';
import {SAME_REALM_HARNESS,SAME_REALM_REPORTER} from './npm-event-same-realm.mjs';
import {prepareBatteryReport,summarizeBatteryReports} from './battery-run.mjs';
const root=process.env.WPT_TEST_ROOT,files=Object.keys(SAME_REALM_TREEWALKER_SOURCES),captured=[];
const basic='dom/traversal/TreeWalker-basic.html',current='dom/traversal/TreeWalker-currentNode.html';
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
const resources=file=>({[file]:SAME_REALM_TREEWALKER_SOURCES[file].sha256,'resources/testharness.js':SAME_REALM_HARNESS,'resources/testharnessreport.js':SAME_REALM_REPORTER,...SAME_REALM_TREEWALKER_SOURCES[file].helpers});
after(()=>{if(process.env.WPT_HOST_CONTROL_OUTPUT){mkdirSync(process.env.WPT_HOST_CONTROL_OUTPUT,{recursive:true});writeFileSync(join(process.env.WPT_HOST_CONTROL_OUTPUT,'treewalker-node-main.json'),JSON.stringify(captured,null,2));}});
function run(file,preload,base=root,expected=resources(file),worker=new URL('./npm-event-same-realm-worker.mjs',import.meta.url).pathname) {
  const child=spawnSync(process.execPath,[worker,base,file,JSON.stringify(expected)],{encoding:'utf8',timeout:12000,maxBuffer:16000000,stdio:['ignore','pipe','pipe','pipe'],env:{...process.env,...(preload?{NODE_OPTIONS:'--import='+pathToFileURL(preload).href}:{})}});
  assert.equal(child.status,0,child.stderr);const report=JSON.parse(child.stdout);captured.push({worker,modeAttestation:child.output[3],preload:preload?readFileSync(preload,'utf8'):null,report});return report;
}
test('only three exact TreeWalker HTML routes move to the real npm realm',()=>{
  assert.equal(files.length,3);assert.equal(Object.keys(AUTHORED_VM_SOURCES).length,197);
  assert.deepEqual(Object.keys(AUTHORED_VM_SOURCES).filter(file=>!expectsAuthoredVm('npm',file)).sort(),Object.keys(AUTHORED_VM_SOURCES).filter(file=>Object.hasOwn(SAME_REALM_TREEWALKER_SOURCES,file)||Object.hasOwn(SAME_REALM_COLLECTION_SOURCES,file)).sort());
  for(const file of files){
    const row={source:file,url:'/'+file,support:{npm:'reviewed'}};
    const route=dispatch(row,'npm',{});assert.deepEqual(route,{script:'npm-event-same-realm-worker.mjs',args:[file]});
    assert.equal(provisionalHost('npm',route),'node-main-realm-treewalker');assert.equal(expectsAuthoredVm('npm',file),false);
    const good={file,resources:resources(file),windowHost:treeWalkerNodeEvidence(file),outputSuppressed:true,executedSourceSha256:SAME_REALM_TREEWALKER_SOURCES[file].scriptSha256,executedHelpers:SAME_REALM_TREEWALKER_SOURCES[file].helpers};
    assert.equal(validTreeWalkerNodeEvidence(good),true);assert.equal(validWindowHost('npm',good),true);
    for(const key of ['resources','windowHost','outputSuppressed','executedSourceSha256','executedHelpers']){const bad={...good};delete bad[key];assert.equal(validWindowHost('npm',bad),false,key);}
    for(const key of Object.keys(good.windowHost)){const host={...good.windowHost};delete host[key];assert.equal(validWindowHost('npm',{...good,windowHost:host}),false,key);}
    assert.equal(validWindowHost('npm',{...good,windowHost:{model:'npm-authored-split-vm-topology-v3'}}),false);
  }
});
test('all fifteen original rows pass unchanged and stay provisional',{skip:!root},()=>{
  let count=0;
  for(const file of files){
    const legacy=run(file,undefined,root,resources(file),new URL('./worker.mjs',import.meta.url).pathname);
    assert.equal(legacy.complete.status,0);assert.equal(legacy.results.filter(row=>row.status===1).length,1);
    assert.ok(legacy.results.some(row=>row.message?.includes('expected instance of function')));
    const report=run(file),entry=SAME_REALM_TREEWALKER_SOURCES[file];assert.equal(report.complete.status,0);assert.equal(report.results.length,entry.count);assert.ok(report.results.every(row=>row.status===0));
    assert.deepEqual(report.results.map(row=>row.name),legacy.results.map(row=>row.name));
    assert.equal(sha(JSON.stringify(report.results.map(row=>row.name).sort())),entry.namesSha256);assert.deepEqual(report.resources,resources(file));assert.equal(validWindowHost('npm',report),true);
    const row={source:file,url:'/'+file,type:'testharness'},prepared=prepareBatteryReport(report,'npm',row,resources(file),true);assert.equal(prepared.outcome,'complete');
    const unverified=prepareBatteryReport(legacy,'npm',row,resources(file),true);assert.equal(unverified.outcome,'harness-error');assert.deepEqual(unverified.results,legacy.results);
    const totals=summarizeBatteryReports([row],[prepared],'npm');assert.equal(totals.pass,0);assert.equal(totals.fail,0);assert.equal(totals.windowHostPass,entry.count);count+=entry.count;
    if(file===NPM_TREEWALKER){const missing={...report};delete missing.classicHost;assert.equal(prepareBatteryReport(missing,'npm',row,resources(file),true).outcome,'harness-error');}
  }
  assert.equal(count,15);
});
test('genuine factory, setter and traversal bugs remain WPT failures',{skip:!root},()=>{
  const dir=mkdtempSync(join(tmpdir(),'treewalker-product-fault-'));
  const dom=new URL('../../src/runtime/dom.mjs',import.meta.url).href;
  try{
    const preload=join(dir,'preload.mjs');
    for(const [file,patch,name] of [
      [NPM_TREEWALKER,`const old=Document.prototype.createTreeWalker;Document.prototype.createTreeWalker=function(...args){if(args.length===0)args=[this.body];return Reflect.apply(old,this,args)};`,'Required arguments to createTreeWalker should be required.'],
      [current,`const d=Object.getOwnPropertyDescriptor(TreeWalker.prototype,'currentNode'),old=d.set;d.set=function(node){if(node===null)return;return Reflect.apply(old,this,[node])};Object.defineProperty(TreeWalker.prototype,'currentNode',d);`,'Test that setting currentNode to non-Node values throws.'],
      [basic,`TreeWalker.prototype.nextNode=function(){return null};`,'Walk over nodes.'],
    ]){
      writeFileSync(preload,`import {Document,TreeWalker} from ${JSON.stringify(dom)};${patch}`);
      const report=run(file,preload);assert.equal(report.complete.status,0);assert.equal(report.results.find(row=>row.name===name).status,1);assert.equal(validWindowHost('npm',report),true);
    }
  }finally{rmSync(dir,{recursive:true,force:true});}
});
test('foreign runtime errors still fail original assert_throws_js checks',{skip:!root},()=>{
  const dir=mkdtempSync(join(tmpdir(),'treewalker-foreign-error-')),dom=new URL('../../src/runtime/dom.mjs',import.meta.url).href;
  try{
    const preload=join(dir,'preload.mjs');
    writeFileSync(preload,`import vm from 'node:vm';import {Document} from ${JSON.stringify(dom)};const Foreign=vm.runInNewContext('TypeError'),old=Document.prototype.createTreeWalker;Document.prototype.createTreeWalker=function(...args){if(args.length===0)throw new Foreign('treewalker-foreign');return Reflect.apply(old,this,args)};`);
    for(const file of [NPM_TREEWALKER,basic]){const report=run(file,preload);assert.equal(report.complete.status,0);assert.ok(report.results.some(row=>row.status===1&&row.message?.includes('treewalker-foreign')));assert.equal(validWindowHost('npm',report),true);}
  }finally{rmSync(dir,{recursive:true,force:true});}
});
test('lost assertions, foreign-error checks and listener failure delivery reject',{skip:!root},()=>{
  const dir=mkdtempSync(join(tmpdir(),'treewalker-host-fault-'));
  try{
    const preload=join(dir,'preload.mjs');
    for(const mutation of [
      `if(options?.filename==='same-realm-sentinels.js')return;`,
      `if(options?.filename==='same-realm-sentinels.js')code='globalThis.assert_throws_js=()=>{};'+code;`,
      `if(options?.filename==='same-realm-listener-sentinel.js')return;`,
    ]){
      writeFileSync(preload,`import vm from 'node:vm';const old=vm.runInThisContext;vm.runInThisContext=function(code,options){${mutation}return Reflect.apply(old,this,[code,options])};`);
      const report=run(basic,preload);assert.equal(report.outcome,'unsupported');assert.match(report.reason,/assertion proof|listener proof/);assert.deepEqual(report.results,[]);
    }
  }finally{rmSync(dir,{recursive:true,force:true});}
});
test('missing, inert or invalid original helper assertion delivery rejects',{skip:!root},()=>{
  const dir=mkdtempSync(join(tmpdir(),'treewalker-helper-fault-'));
  try{
    const preload=join(dir,'preload.mjs');
    for(const mutation of [
      `if(options?.filename==='dom/traversal/support/assert-node.js')return;`,
      `if(options?.filename==='dom/traversal/support/assert-node.js')code='globalThis.assert_node=()=>{}';`,
      `if(options?.filename==='dom/traversal/support/assert-node.js')code='globalThis.assert_node=()=>{throw new TypeError("fake helper")};';`,
      `if(options?.filename==='same-realm-treewalker-helper-sentinel.js')return;`,
    ]){
      writeFileSync(preload,`import vm from 'node:vm';const old=vm.runInThisContext;vm.runInThisContext=function(code,options){${mutation}return Reflect.apply(old,this,[code,options])};`);
      const report=run(current,preload);assert.equal(report.outcome,'unsupported');assert.match(report.reason,/helper.*(?:unavailable|proof failed)/);assert.deepEqual(report.results,[]);
    }
    writeFileSync(preload,`import vm from 'node:vm';const old=vm.runInThisContext;vm.runInThisContext=function(code,options){if(options?.filename===${JSON.stringify(basic)})code=code.replace('test(', 'void(');return Reflect.apply(old,this,[code,options])};`);
    const report=run(basic,preload);assert.equal(report.outcome,'harness-error');assert.match(report.reason,/inventory mismatch/);
  }finally{rmSync(dir,{recursive:true,force:true});}
});
test('exact source, helper, closure and root boundaries remain required',{skip:!root},()=>{
  const dir=mkdtempSync(join(tmpdir(),'treewalker-resource-fault-')),outside=mkdtempSync(join(tmpdir(),'treewalker-outside-'));
  try{
    for(const name of Object.keys(resources(basic))){mkdirSync(dirname(join(dir,name)),{recursive:true});writeFileSync(join(dir,name),readFileSync(join(root,name)));}
    for(const name of Object.keys(resources(basic))){const original=readFileSync(join(dir,name));writeFileSync(join(dir,name),Buffer.concat([original,Buffer.from(' ')]));const expected=Object.fromEntries(Object.keys(resources(basic)).map(key=>[key,sha(readFileSync(join(dir,key)))]));const report=run(basic,undefined,dir,expected);assert.equal(report.outcome,'unsupported');assert.match(report.reason,/resource closure changed/);writeFileSync(join(dir,name),original);}
    let report=run(basic,undefined,dir,{...resources(basic),extra:'0'.repeat(64)});assert.equal(report.outcome,'harness-error');assert.equal(report.resourceMismatch,true);
    writeFileSync(join(outside,'escape.js'),'outside');symlinkSync(join(outside,'escape.js'),join(dir,'escape.js'));report=run(basic,undefined,dir,{...resources(basic),'escape.js':sha('outside')});assert.equal(report.outcome,'harness-error');assert.equal(report.resourceMismatch,true);assert.match(report.reason,/outside WPT root/);
  }finally{rmSync(dir,{recursive:true,force:true});rmSync(outside,{recursive:true,force:true});}
});
