import {test,after} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync,mkdtempSync,mkdirSync,rmSync} from 'node:fs';
import {join,dirname} from 'node:path';
import {tmpdir} from 'node:os';
import {pathToFileURL} from 'node:url';
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import {dispatch} from './dispatch.mjs';
import {createEnvironment} from '../../src/runtime/index.mjs';
import {isNativeHTMLCollection} from '../../src/runtime/collections.mjs';
import {ASSERTION_DELIVERY_MODEL,ASSERTION_CAPTURE_SHA256,ASSERTION_FAILURES} from './assertion-delivery-proof.mjs';
import {prepareBatteryReport,summarizeBatteryReports} from './battery-run.mjs';
import {provisionalHost} from './battery-plan.mjs';
import {expectsAuthoredVm} from './npm-authored-host.mjs';
import {validWindowHost} from './cohorts/npm-window-events.mjs';
import {SAME_REALM_HARNESS,SAME_REALM_REPORTER} from './npm-event-same-realm.mjs';
import {SAME_REALM_COLLECTION_SOURCES,COLLECTION_NODE_EVIDENCE,validCollectionNodeEvidence} from './npm-collection-same-realm.mjs';
const root=process.env.WPT_TEST_ROOT,files=Object.keys(SAME_REALM_COLLECTION_SOURCES),captured=[];
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
const resources=file=>({[file]:SAME_REALM_COLLECTION_SOURCES[file].sha256,'resources/testharness.js':SAME_REALM_HARNESS,'resources/testharnessreport.js':SAME_REALM_REPORTER});
after(()=>{if(process.env.WPT_HOST_CONTROL_OUTPUT){mkdirSync(process.env.WPT_HOST_CONTROL_OUTPUT,{recursive:true});writeFileSync(join(process.env.WPT_HOST_CONTROL_OUTPUT,'collection-node-main.json'),JSON.stringify(captured,null,2));}});
const defaultNative=isNativeHTMLCollection(createEnvironment('<!doctype html>').document.children);
function expectedReceipts(mode,backend='auto',native=defaultNative) {
 return [...(backend==='native'||(backend==='auto'&&native)?[{stage:'collection-backend',engine:'npm',backend,interface:'HTMLCollection',control:'genuine-native-wrapper',accepted:true}]:[]),{stage:'dom-conformance',engine:'npm',mode,control:'pi-replacement-character',accepted:mode==='spec'}];
}
function assertReceipts(receipts,mode,backend='auto',native=defaultNative) {
 assert.deepEqual(receipts,expectedReceipts(mode,backend,native));
}
function execute(file,mode='chrome-158',preload,base=root,expected=resources(file),backend='auto') {
 const args=[new URL('./npm-event-same-realm-worker.mjs',import.meta.url).pathname,base,file,JSON.stringify(expected)];
 const env={...process.env,TURBO_DOM_WPT_CONFORMANCE:mode,...(preload?{NODE_OPTIONS:'--import='+pathToFileURL(preload).href}:{})};
 if(backend==='auto')delete env.TURBO_DOM_WPT_COLLECTION_BACKEND;else env.TURBO_DOM_WPT_COLLECTION_BACKEND=backend;
 const child=spawnSync(process.execPath,args,{env,encoding:'utf8',timeout:12000,stdio:['ignore','pipe','pipe','pipe']});
 assert.equal(child.status,0,child.stderr);const report=JSON.parse(child.stdout);
 captured.push({mode,backend,args,env:{TURBO_DOM_WPT_CONFORMANCE:mode,...(backend==='auto'?{}:{TURBO_DOM_WPT_COLLECTION_BACKEND:backend}),...(preload?{NODE_OPTIONS:env.NODE_OPTIONS}:{})},preload:preload?readFileSync(preload,'utf8'):null,stdout:child.stdout,stderr:child.stderr,modeAttestation:child.output[3],report});
 const receipts=child.output[3].trim().split('\n').filter(Boolean).map(line=>JSON.parse(line));
 if(report.resources && !['resource snapshot','same-realm fixture'].some(reason=>report.reason?.startsWith(reason)))assertReceipts(receipts,mode,backend);
 return report;
}
test('collection receipts require exact mode and genuine backend sequence',()=>{
 for(const mode of ['spec','chrome-158'])for(const backend of ['js','auto','native'])for(const native of [false,true]) {
  const expected=expectedReceipts(mode,backend,native),pi={stage:'dom-conformance',engine:'npm',mode,control:'pi-replacement-character',accepted:mode==='spec'};
  const observedNative=backend==='native'||(backend==='auto'&&native);
  assertReceipts(observedNative?[{stage:'collection-backend',engine:'npm',backend,interface:'HTMLCollection',control:'genuine-native-wrapper',accepted:true},pi]:[pi],mode,backend,native);
  const wrongMode=structuredClone(expected);wrongMode.at(-1).mode=mode==='spec'?'chrome-158':'spec';
  const wrongAcceptance=structuredClone(expected);wrongAcceptance.at(-1).accepted=!pi.accepted;
  for(const bad of [[],[...expected,pi],expected.slice(0,-1),wrongMode,wrongAcceptance])assert.throws(()=>assertReceipts(bad,mode,backend,native));
  if(observedNative) {
   const wrongBackend=structuredClone(expected);wrongBackend[0].backend='js';
   const forged=structuredClone(expected);forged[0].accepted=false;
   const wrongControl=structuredClone(expected);wrongControl[0].control='prototype-lookalike';
   for(const bad of [[pi],[...expected].reverse(),wrongBackend,forged,wrongControl])assert.throws(()=>assertReceipts(bad,mode,backend,native));
  } else assert.throws(()=>assertReceipts([{stage:'collection-backend',engine:'npm',backend,interface:'HTMLCollection',control:'genuine-native-wrapper',accepted:true},pi],mode,backend,native));
 }
});
test('two exact collection routes require all private realm evidence',()=>{
 for(const file of files) {
  const row={source:file,url:'/'+file,support:{npm:'reviewed',browserEnv:'reviewed'}};
  const route=dispatch(row,'npm',{});
  assert.deepEqual(route,{script:'npm-event-same-realm-worker.mjs',args:[file]});
  assert.equal(provisionalHost('npm',route),'node-main-realm-collections');assert.equal(expectsAuthoredVm('npm',file),false);
  for(const url of ['/'+file+'?x=1','/'+file+'#x'])assert.equal(dispatch({...row,url},'npm',{}),null);
  const good={file,resources:resources(file),outputSuppressed:true,executedSourceSha256:SAME_REALM_COLLECTION_SOURCES[file].scriptSha256,windowHost:COLLECTION_NODE_EVIDENCE,assertionHost:{model:ASSERTION_DELIVERY_MODEL,captureSha256:ASSERTION_CAPTURE_SHA256,engineRoots:true,assertionRoot:true,registrationRoot:true,observations:ASSERTION_FAILURES.map(({name,message})=>({name,callable:true,identityMatches:true,threw:true,assertionPrototypeMatches:true,message}))}};
  assert.equal(validWindowHost('npm',good),true);
  for(const key of Object.keys(good)){const bad={...good};delete bad[key];assert.equal(validCollectionNodeEvidence(bad),false,key);}
  for(const key of Object.keys(good.windowHost))for(const value of [undefined,'forged'])assert.equal(validWindowHost('npm',{...good,windowHost:{...good.windowHost,[key]:value}}),false,key);
  assert.equal(validWindowHost('npm',{...good,authoredHost:{model:'old-split-vm'}}),false);
  for(const key of ['engineRoots','assertionRoot'])assert.equal(validWindowHost('npm',{...good,assertionHost:{...good.assertionHost,[key]:false}}),false,key);
  for(let i=0;i<good.assertionHost.observations.length;i++){const proof=structuredClone(good.assertionHost);proof.observations[i].identityMatches=false;assert.equal(validWindowHost('npm',{...good,assertionHost:proof}),false);}
 }
});
test('original collection scripts run unchanged in both real modes',{skip:!root},()=>{
 for(const backend of ['js','auto',...(defaultNative?['native']:[])])for(const mode of ['spec','chrome-158'])for(const file of files) {
  const report=execute(file,mode,undefined,root,resources(file),backend);assert.equal(report.complete.status,0);assert.equal(validWindowHost('npm',report),true);
  assert.deepEqual(report.resources,resources(file));assert.equal(report.executedSourceSha256,SAME_REALM_COLLECTION_SOURCES[file].scriptSha256);
  assert.equal(sha(JSON.stringify(report.results.map(row=>row.name).sort())),SAME_REALM_COLLECTION_SOURCES[file].namesSha256);
  assert.deepEqual(report.results.map(row=>row.status),file===files[0]?[0,0,0,0,0,0]:mode==='spec'?[0,0]:[0,1]);
  const row={source:file,url:'/'+file,type:'testharness'},prepared=prepareBatteryReport(report,'npm',row,resources(file),true);assert.equal(prepared.outcome,'complete');
  const totals=summarizeBatteryReports([row],[prepared],'npm');assert.equal(totals.pass,0);assert.equal(totals.fail,0);assert.equal(totals.windowHostPass,report.results.filter(row=>row.status===0).length);assert.equal(totals.windowHostFail,report.results.filter(row=>row.status===1).length);
  if(file===files[0]){const missing={...report};delete missing.classicHost;assert.equal(prepareBatteryReport(missing,'npm',row,resources(file),true).outcome,'harness-error');}
  const missing={...report};delete missing.windowHost;const rejected=prepareBatteryReport(missing,'npm',row,resources(file),true);assert.equal(rejected.outcome,'harness-error');assert.deepEqual(rejected.results,report.results);
 }
});
test('live provider mutations and constructor aliases cannot supply realm proof',{skip:!root},()=>{
 const dir=mkdtempSync(join(tmpdir(),'collection-provider-fault-')),preload=join(dir,'preload.mjs');
 const module=new URL('../../src/runtime/collections.mjs',import.meta.url).href;
 try {
  const mutations=[
   `Object.defineProperty(NodeList.prototype,'length',{configurable:true,get(){return 0}});`,
   `Object.defineProperty(HTMLCollection.prototype,'length',{configurable:true,get(){throw new TypeError('fake')}});`,
   `NodeList.prototype.values=function values(){return [][Symbol.iterator]()};`,
   `const foreign=vm.runInNewContext('Array.prototype');for(const name of ['keys','values','entries','forEach',Symbol.iterator]){Object.setPrototypeOf(foreign[name],Object.getPrototypeOf(function(){}));Array.prototype[name]=foreign[name];NodeList.prototype[name]=foreign[name]}`,
  ];
  for(const mode of ['spec','chrome-158'])for(const mutation of mutations) {
   writeFileSync(preload,`import vm from 'node:vm';import {NodeList,HTMLCollection} from ${JSON.stringify(module)};${mutation}`);
   const report=execute(files[0],mode,preload);assert.equal(report.outcome,'unsupported');assert.match(report.reason,/Collection .*proof|Collection Node Array intrinsics|Collection assertion harness failed/);assert.deepEqual(report.results,[]);
  }
  for(const mode of ['spec','chrome-158'])for(const mutation of [`globalThis.Array=vm.runInNewContext('Array');`,`globalThis.NodeList=class {static [Symbol.hasInstance](){return true}};`,`globalThis.HTMLCollection=class {};`]) {
   writeFileSync(preload,`import vm from 'node:vm';const old=vm.compileFunction;vm.compileFunction=function(code,params,options){if(options?.filename==='testharness.js'){${mutation}}return Reflect.apply(old,this,[code,params,options])};`);
   const report=execute(files[0],mode,preload);assert.equal(report.outcome,'unsupported');assert.match(report.reason,/Collection .*proof|Collection Node Array intrinsics|Collection assertion harness failed/);
  }
 } finally {rmSync(dir,{recursive:true,force:true});}
});
test('live execution controls reject lost assertions, rows and changed scripts',{skip:!root},()=>{
 const dir=mkdtempSync(join(tmpdir(),'collection-route-fault-')),preload=join(dir,'preload.mjs'),file=files[0];
 try {
  for(const mode of ['spec','chrome-158'])for(const mutation of [
   `if(options?.filename==='same-realm-sentinels.js')return;`,
   `if(options?.filename==='same-realm-sentinels.js')code='globalThis.assert_throws_js=()=>{};'+code;`,
   `if(options?.filename==='same-realm-listener-sentinel.js')return;`,
   `if(options?.filename===${JSON.stringify(file)})return;`,
   `if(options?.filename===${JSON.stringify(file)})code=code.replace('test(', 'void(');`,
   `if(options?.filename===${JSON.stringify(file)})code+='test(()=>{},"extra-collection-row");';`,
  ]) {
   writeFileSync(preload,`import vm from 'node:vm';const old=vm.runInThisContext;vm.runInThisContext=function(code,options){${mutation}return Reflect.apply(old,this,[code,options])};`);
   const report=execute(file,mode,preload);assert.ok(['unsupported','harness-error'].includes(report.outcome));assert.match(report.reason,/assertion proof|listener proof|inventory mismatch/);
  }
  writeFileSync(preload,`import vm from 'node:vm';const old=vm.runInThisContext;vm.runInThisContext=function(code,options){if(options?.filename===${JSON.stringify(file)})code='document.createElement=function(){throw Error("genuine-product-fault")};'+code;return Reflect.apply(old,this,[code,options])};`);
  const report=execute(file,'spec',preload);assert.equal(report.outcome,'unsupported');assert.match(report.reason,/genuine-product-fault/);assert.ok(report.results.some(row=>row.status===1));
 } finally {rmSync(dir,{recursive:true,force:true});}
});
test('late live assertion neutralization cannot turn Chrome failures into passes',{skip:!root},()=>{
 const dir=mkdtempSync(join(tmpdir(),'collection-late-assertion-')),preload=join(dir,'preload.mjs'),file=files[1];
 try {
  for(const mode of ['spec','chrome-158'])for(const name of ASSERTION_FAILURES.map(row=>row.name)) {
   writeFileSync(preload,`import vm from 'node:vm';const old=vm.runInThisContext;vm.runInThisContext=function(code,options){if(options?.filename===${JSON.stringify(file)})code=${JSON.stringify('globalThis.'+name+'=()=>{};')}+code;return Reflect.apply(old,this,[code,options])};`);
   const report=execute(file,mode,preload);assert.equal(report.outcome,'unsupported');assert.match(report.reason,/canonical assertion proof failed after fixture/);assert.equal(validWindowHost('npm',report),false);
  }
 } finally {rmSync(dir,{recursive:true,force:true});}
});
test('genuine collection item faults remain named WPT failures',{skip:!root},()=>{
 const dir=mkdtempSync(join(tmpdir(),'collection-item-fault-')),preload=join(dir,'preload.mjs'),module=new URL('../../src/runtime/collections.mjs',import.meta.url).href;
 try {
  writeFileSync(preload,`import {NodeList} from ${JSON.stringify(module)};NodeList.prototype.item=function(){return null};`);
  for(const mode of ['spec','chrome-158']) {const report=execute(files[0],mode,preload);assert.equal(report.complete.status,0);assert.equal(validWindowHost('npm',report),true);assert.equal(report.results.length,6);assert.ok(report.results.some(row=>row.status===1&&row.name==='Node.childNodes on an Element.'));}
 } finally {rmSync(dir,{recursive:true,force:true});}
});
test('all three original resources remain pinned with no extra closure',{skip:!root},()=>{
 const dir=mkdtempSync(join(tmpdir(),'collection-source-fault-')),file=files[0];
 try {
  for(const name of Object.keys(resources(file))){mkdirSync(dirname(join(dir,name)),{recursive:true});writeFileSync(join(dir,name),readFileSync(join(root,name)));}
  for(const name of Object.keys(resources(file))) {
   const bytes=readFileSync(join(dir,name));writeFileSync(join(dir,name),Buffer.concat([bytes,Buffer.from(' ')]));
   const expected={...resources(file),[name]:sha(readFileSync(join(dir,name)))};const report=execute(file,'spec',undefined,dir,expected);
   assert.equal(report.outcome,'unsupported');assert.match(report.reason,/resource closure changed/);writeFileSync(join(dir,name),bytes);
  }
  const report=execute(file,'spec',undefined,root,{...resources(file),'unused.js':'0'.repeat(64)});assert.equal(report.outcome,'harness-error');assert.equal(report.resourceMismatch,true);
 } finally {rmSync(dir,{recursive:true,force:true});}
});
