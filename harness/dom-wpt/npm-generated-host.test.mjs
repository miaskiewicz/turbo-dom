import test,{after} from 'node:test';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {mkdtempSync,mkdirSync,readFileSync,writeFileSync,rmSync,symlinkSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join,dirname} from 'node:path';
import {spawnSync} from 'node:child_process';
import {pathToFileURL} from 'node:url';
import {generatedPlan,executeGenerated} from './nodes-generated-worker.mjs';
import {expectsWindowHost,validWindowHost} from './cohorts/npm-window-events.mjs';
import {GENERATED_VM_MODEL,validGeneratedVm,consumeGeneratedVmProof} from './npm-generated-host.mjs';

const captured=[];
after(()=>{if(process.env.WPT_HOST_CONTROL_OUTPUT){mkdirSync(process.env.WPT_HOST_CONTROL_OUTPUT,{recursive:true});writeFileSync(join(process.env.WPT_HOST_CONTROL_OUTPUT,'npm-generated.json'),JSON.stringify(captured,null,2));}});
const root=process.env.WPT_TEST_ROOT;
const file='dom/collections/HTMLCollection-live-mutations.window.js';
const variant='/'+file.replace(/\.js$/,'.html');
const names=[file,'resources/testharness.js','resources/testharnessreport.js'];
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
const resources=base=>Object.fromEntries(names.map(name=>[name,sha(readFileSync(join(base,name)))]));
const worker=new URL('./nodes-generated-worker.mjs',import.meta.url).pathname;
function run(base,expected=resources(base),preload) {
  const child=spawnSync(process.execPath,[worker,base,file,variant,JSON.stringify(expected)],{encoding:'utf8',timeout:12000,stdio:['ignore','pipe','pipe','pipe'],env:{...process.env,...(preload?{NODE_OPTIONS:'--import='+pathToFileURL(preload).href}:{})}});
  assert.equal(child.status,0,child.stderr);const report=JSON.parse(child.stdout);captured.push({kind:'worker',modeAttestation:child.output[3],expected,preload:preload?readFileSync(preload,'utf8'):null,report});return report;
}
function copyFixture(base){for(const name of names){mkdirSync(dirname(join(base,name)),{recursive:true});writeFileSync(join(base,name),readFileSync(join(root,name)));}}

test('ordinary npm generated rows need explicit split VM proof',()=>{
  assert.equal(expectsWindowHost('npm',file),true);
  assert.equal(validWindowHost('npm',{file}),false);
  const generatedHost={model:GENERATED_VM_MODEL,windowIsGlobal:true,globalThisIsGlobal:true,documentIsRuntime:true,defaultViewIsRuntime:true,windowIsRuntime:false,defaultViewIsGlobal:false,runtimeErrorRealm:'foreign-to-vm',failedAssertion:'captured-failure',foreignErrorAssertion:'captured-failure'};
  assert.equal(validWindowHost('npm',{file,generatedHost}),true);
  assert.equal(validWindowHost('npm',{file,generatedHost:{...generatedHost,model:'npm-generated-vm-window-v1'}}),false);
  assert.equal(validWindowHost('npm',{file,generatedHost:{...generatedHost,model:'npm-generated-vm-window-v2'}}),false);
  assert.equal(validWindowHost('npm',{file,generatedHost:{...generatedHost,model:'npm-generated-vm-window-v3'}}),false);
  for(const key of Object.keys(generatedHost)){
    const changed={...generatedHost};delete changed[key];assert.equal(validGeneratedVm({file,generatedHost:changed}),false,key);
  }
  assert.equal(consumeGeneratedVmProof([{name:'__generated_vm_failure__',status:0}],0),false);
});

test('real pinned generated fixture retains all WPT rows and host failures',{skip:!root},async()=>{
  const report=run(root);assert.equal(report.complete.status,0);assert.equal(report.results.length,5);
  assert.ok(report.results.every(row=>row.status===0));assert.equal(validWindowHost('npm',report),true);
  assert.equal(report.generatedHost.defaultViewIsGlobal,false);assert.deepEqual(report.resources,resources(root));
  const plan=generatedPlan(root,file,variant,resources(root));
  const {createEnvironment}=await import('../../src/runtime/index.mjs');
  const originalItem=createEnvironment().window.HTMLCollection.prototype.item;
  const broken=html=>{const env=createEnvironment(html);env.window.HTMLCollection.prototype.item=function(){return null};return env;};
  try { const failed=await executeGenerated(plan,broken);captured.push({kind:'broken-product-item',report:failed});assert.ok(failed.results.some(row=>row.status===1));assert.equal(validWindowHost('npm',failed),true); } finally { createEnvironment().window.HTMLCollection.prototype.item=originalItem; }
});

test('real generated host refuses missing, weakened and foreign-error assertions',{skip:!root},()=>{
  const dir=mkdtempSync(join(tmpdir(),'generated-host-negative-'));
  try{
    const preload=join(dir,'preload.mjs');
    for(const patch of ["return", "code=code.replace('assert_true(false','assert_true(true')", "code='globalThis.assert_throws_js=()=>{};'+code"]){
      writeFileSync(preload,`import vm from 'node:vm';const original=vm.runInContext;vm.runInContext=function(code,context,options){if(options?.filename==='generated-vm-host-sentinel.js'){${patch}}return Reflect.apply(original,this,[code,context,options]);};`);
      const report=run(root,resources(root),preload);assert.equal(report.outcome,'unsupported');assert.match(report.reason,/VM assertion proof/);assert.deepEqual(report.results,[]);
    }
  }finally{rmSync(dir,{recursive:true,force:true});}
});

test('generated worker rejects unexecuted resources, refreshed harness bytes and root escapes',{skip:!root},()=>{
  const dir=mkdtempSync(join(tmpdir(),'generated-resource-negative-')),outside=mkdtempSync(join(tmpdir(),'generated-outside-'));
  try{
    copyFixture(dir);const expected=resources(dir);
    writeFileSync(join(dir,'unused.js'),'ignored');
    let report=run(dir,{...expected,'unused.js':sha('ignored')});assert.equal(report.outcome,'unsupported');assert.match(report.reason,/executed scripts/);
    writeFileSync(join(dir,'resources/testharness.js'),readFileSync(join(root,'resources/testharness.js'))+' ');
    report=run(dir,resources(dir));assert.equal(report.outcome,'unsupported');assert.match(report.reason,/pinned harness/);
    writeFileSync(join(dir,'resources/testharness.js'),readFileSync(join(root,'resources/testharness.js')));
    writeFileSync(join(outside,'escape.js'),'outside');symlinkSync(join(outside,'escape.js'),join(dir,'escape.js'));
    report=run(dir,{...expected,'escape.js':sha('outside')});assert.equal(report.outcome,'harness-error');assert.equal(report.resourceMismatch,true);assert.match(report.reason,/outside WPT root/);
  }finally{rmSync(dir,{recursive:true,force:true});rmSync(outside,{recursive:true,force:true});}
});

test('generated execution uses frozen bytes after on-disk fixture mutation',{skip:!root},async()=>{
  const dir=mkdtempSync(join(tmpdir(),'generated-frozen-'));
  try{
    copyFixture(dir);const expected=resources(dir),plan=generatedPlan(dir,file,variant,expected);
    writeFileSync(join(dir,file),'throw Error("late disk mutation")');
    const report=await executeGenerated(plan);captured.push({kind:'frozen-plan-after-disk-change',report});assert.equal(report.results.length,5);assert.ok(report.results.every(row=>row.status===0));assert.deepEqual(report.resources,expected);
  }finally{rmSync(dir,{recursive:true,force:true});}
});

test('admitted plans reject late field mutations and copied plans cannot claim host proof',{skip:!root},async()=>{
  for(const field of ['file','source','harness','scripts','resources']){
    const plan=generatedPlan(root,file,variant,resources(root));
    if(field==='scripts')plan.scripts.push({name:'injected.js',source:'throw Error("injected")'});
    else if(field==='resources')plan.resources.extra='0'.repeat(64);
    else plan[field]+=' ';
    await assert.rejects(executeGenerated(plan),/generated admission changed/,field);
  }
  const plan=generatedPlan(root,file,variant,resources(root));
  const copied={...plan,source:`test(()=>{},'synthetic copied plan');`};
  const report=await executeGenerated(copied);assert.equal(report.results[0].status,0);
  assert.equal(report.generatedHost,undefined);assert.equal(validWindowHost('npm',report),false);
  captured.push({kind:'copied-plan-no-admission',report});
});

test('missing or replaced runtime getters cannot forge a foreign TypeError proof',{skip:!root},async()=>{
  const {createEnvironment}=await import('../../src/runtime/index.mjs');
  const prototype=createEnvironment().window.Event.prototype,descriptor=Object.getOwnPropertyDescriptor(prototype,'target');
  const intrinsic=globalThis.TypeError;
  const foreign=await import('node:vm').then(vm=>vm.runInNewContext('TypeError'));
  const faults=[
    ()=>{delete prototype.target},
    ()=>Object.defineProperty(prototype,'target',{configurable:true,value:null}),
    ()=>Object.defineProperty(prototype,'target',{configurable:true,get(){throw new intrinsic('forged')}}),
    ()=>{globalThis.TypeError=foreign},
  ];
  try{
    for(const fault of faults){
      Object.defineProperty(prototype,'target',descriptor);globalThis.TypeError=intrinsic;
      const plan=generatedPlan(root,file,variant,resources(root));
      const broken=html=>{const env=createEnvironment(html);fault();return env;};
      await assert.rejects(executeGenerated(plan,broken),/runtime event error proof failed/);
      captured.push({kind:'runtime-getter-or-intrinsic-fault',rejected:true});
    }
  }finally{Object.defineProperty(prototype,'target',descriptor);globalThis.TypeError=intrinsic;}
  const report=await executeGenerated(generatedPlan(root,file,variant,resources(root)));
  assert.equal(validWindowHost('npm',report),true);
});

test('VM constructor aliases cannot hide behind Symbol.hasInstance',{skip:!root},()=>{
  const dir=mkdtempSync(join(tmpdir(),'generated-vm-alias-'));
  try{
    const preload=join(dir,'preload.mjs');
    writeFileSync(preload,`import vm from 'node:vm';const original=vm.runInContext;vm.runInContext=function(code,context,options){if(options?.filename==='generated-vm-intrinsic-proof.js')code="globalThis.TypeError=__generatedVmForeignError.constructor;Object.defineProperty(TypeError,Symbol.hasInstance,{configurable:true,value:()=>false});"+code;return Reflect.apply(original,this,[code,context,options])};`);
    const report=run(root,resources(root),preload);assert.equal(report.outcome,'unsupported');assert.match(report.reason,/VM error intrinsics/);assert.deepEqual(report.results,[]);
  }finally{rmSync(dir,{recursive:true,force:true});}
});

test('replaceable global aliases and wrong provider bindings cannot forge topology',{skip:!root},()=>{
  const dir=mkdtempSync(join(tmpdir(),'generated-vm-topology-'));
  try{
    const preload=join(dir,'preload.mjs');
    const handle='dom/events/event-global-set-before-handleEvent-lookup.window.js';
    const cases=[
      [file,"context.window=context.globalThis={}"],
      [file,"context.globalThis={}"],
      [file,"context.document={defaultView:{}}"],
      [file,"code=\"let document={defaultView:{}};\"+code"],
      [handle,"context.window=context.globalThis={}"],
      [handle,"context.globalThis={}"],
      [handle,"context.window={}"],
      [handle,"code=\"let window={};\"+code"],
    ];
    for(const [fixture,mutation]of cases){
      writeFileSync(preload,`import vm from 'node:vm';const original=vm.runInContext;vm.runInContext=function(code,context,options){if(options?.filename==='generated-vm-topology-proof.js'){${mutation}}return Reflect.apply(original,this,[code,context,options])};`);
      const expected=Object.fromEntries([fixture,...names.slice(1)].map(name=>[name,sha(readFileSync(join(root,name)))]));
      const child=spawnSync(process.execPath,[worker,root,fixture,'/'+fixture.replace(/\.js$/,'.html'),JSON.stringify(expected)],{encoding:'utf8',timeout:12000,env:{...process.env,NODE_OPTIONS:'--import='+pathToFileURL(preload).href}});
      assert.equal(child.status,0,child.stderr);const report=JSON.parse(child.stdout);
      assert.equal(report.outcome,'unsupported');assert.match(report.reason,/runtime binding|top-level identity/);assert.deepEqual(report.results,[]);
      captured.push({kind:'topology-alias-or-provider-fault',fixture,mutation,report});
    }
  }finally{rmSync(dir,{recursive:true,force:true});}
});

test('preloaded getter corruption cannot become the captured runtime proof',{skip:!root},()=>{
  const dir=mkdtempSync(join(tmpdir(),'generated-getter-preload-'));
  try{
    const preload=join(dir,'preload.mjs');
    const eventModule=new URL('../../src/runtime/events.mjs',import.meta.url).href;
    const runtimeModule=new URL('../../src/runtime/index.mjs',import.meta.url).href;
    const cohort=new URL('./cohorts/npm-window-events.mjs',import.meta.url).href;
    const channelProvider=new URL('./runtime-channel-provider.mjs',import.meta.url).href;
    const faults=[
      [`delete Event.prototype.target;`,/getter unverified/],
      [`Object.defineProperty(Event.prototype,'target',{configurable:true,enumerable:true,get(){throw new TypeError('forged')}});`,/getter unverified/],
      [`class Foreign { #target=null; get target() { return this.#target; } }Object.defineProperty(Event.prototype,'target',{configurable:true,enumerable:true,get:Object.getOwnPropertyDescriptor(Foreign.prototype,'target').get});`,/valid receiver unverified/],
      [`globalThis.TypeError=vm.runInNewContext('TypeError');`,/TypeError intrinsic unverified/],
      [`{const Native=TypeError,Foreign=vm.runInNewContext('TypeError');Object.defineProperty(Native.prototype,'constructor',{configurable:true,writable:true,value:Foreign});globalThis.TypeError=Foreign}`,/TypeError intrinsic unverified/],
      [`{const Native=TypeError,Alias=new Proxy(Native,{construct(){return new Error('forged')}});Object.defineProperty(Native.prototype,'constructor',{configurable:true,writable:true,value:Alias});globalThis.TypeError=Alias}`,/TypeError intrinsic unverified/],
      [`{const Native=TypeError,Alias=function TypeError(){return new Error('forged')};Alias.prototype=Native.prototype;Object.defineProperty(Native.prototype,'constructor',{configurable:true,writable:true,value:Alias});globalThis.TypeError=Alias}`,/TypeError intrinsic unverified/],
      [`delete TypeError.prototype.constructor;globalThis.TypeError=undefined;`,/TypeError intrinsic unverified/],
    ];
    for(const [fault,reason]of faults){
      writeFileSync(preload,`import vm from 'node:vm';import {Event} from ${JSON.stringify(eventModule)};await import(${JSON.stringify(runtimeModule)});await import(${JSON.stringify(channelProvider)});${fault};await import(${JSON.stringify(cohort)});`);
      const report=run(root,resources(root),preload);assert.equal(report.outcome,'unsupported');assert.match(report.reason,reason);assert.deepEqual(report.results,[]);
    }
  }finally{rmSync(dir,{recursive:true,force:true});}
});
