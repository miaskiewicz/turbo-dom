import {test,after} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync,mkdtempSync,mkdirSync,rmSync} from 'node:fs';
import {join,dirname} from 'node:path';
import {tmpdir} from 'node:os';
import {spawnSync} from 'node:child_process';
import {pathToFileURL} from 'node:url';
import {createHash} from 'node:crypto';
import {EXACT_VM_ASSERTION_SOURCES,validExactVmAssertionResources,validExactVmAssertionEvidence} from './npm-exact-vm-assertion-guard.mjs';
import {ASSERTION_DELIVERY_MODEL,ASSERTION_CAPTURE_SHA256,ASSERTION_FAILURES,ASSERTION_HARNESS_SHA256} from './assertion-delivery-proof.mjs';
import {checkedBatteryOutcome,prepareBatteryReport,workerRequiresResources} from './battery-run.mjs';
import {validWindowHost} from './cohorts/npm-window-events.mjs';
const file='dom/eventPathRemoved.html',variant='/'+file,root=process.env.WPT_ROOT??process.env.WPT_TEST_ROOT,captured=[];
const resources={[file]:EXACT_VM_ASSERTION_SOURCES[file].sha256,'resources/testharness.js':ASSERTION_HARNESS_SHA256,'resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae'};
const hash=value=>createHash('sha256').update(value).digest('hex');
after(()=>{if(process.env.WPT_HOST_CONTROL_OUTPUT){mkdirSync(process.env.WPT_HOST_CONTROL_OUTPUT,{recursive:true});writeFileSync(join(process.env.WPT_HOST_CONTROL_OUTPUT,'exact-vm-eventpath.json'),JSON.stringify(captured,null,2));}});
function receipt(){return {model:ASSERTION_DELIVERY_MODEL,captureSha256:ASSERTION_CAPTURE_SHA256,engineRoots:true,assertionRoot:true,registrationRoot:true,observations:ASSERTION_FAILURES.map(({name,message})=>({name,message,callable:true,identityMatches:true,threw:true,assertionPrototypeMatches:true}))}}
function run(mode,preload,base=root,expected=resources){
 const env={...process.env,TURBO_DOM_WPT_CONFORMANCE:mode};delete env.NODE_OPTIONS;
 const args=[...(preload?['--import',preload]:[]),new URL('./worker.mjs',import.meta.url).pathname,base,file,JSON.stringify(expected)];
 const c=spawnSync(process.execPath,args,{env,encoding:'utf8',timeout:15000,stdio:['ignore','pipe','pipe','pipe']});assert.equal(c.status,0,c.stderr);const row=JSON.parse(c.stdout);
 captured.push({mode,args,preload:preload?readFileSync(preload,'utf8'):null,exit:c.status,stdout:c.stdout,stderr:c.stderr,modeAttestation:c.output[3],row});
 const traces=c.output[3].trim().split('\n').filter(Boolean).map(line=>JSON.parse(line)).filter(row=>row.stage==='dom-conformance');assert.deepEqual(traces,row.resourceMismatch||row.reason==='unreviewed exact VM assertion source or resource closure'?[]:[{stage:'dom-conformance',engine:'npm',mode,control:'pi-replacement-character',accepted:mode==='spec'}]);return row;
}
test('exact VM receipt pins source, closure, original names and shared canonical proof',()=>{
 const good={file,variant,resources,complete:{status:0},results:[{name:EXACT_VM_ASSERTION_SOURCES[file].names[0],status:0}],assertionHost:receipt()};assert.equal(validExactVmAssertionEvidence(good),true);assert.equal(validWindowHost('npm',good),true);assert.equal(workerRequiresResources('worker.mjs',{source:file}),true);
 for(const mutate of [r=>delete r.assertionHost,r=>r.assertionHost.registrationRoot=false,r=>r.assertionHost.observations[0].identityMatches=false,r=>r.variant+='?x',r=>r.resources.extra='x',r=>r.resources[file]='x',r=>r.results[0].name='foreign',r=>r.results.push(r.results[0]),r=>r.results=[]]){
  const bad=structuredClone(good);mutate(bad);assert.equal(validExactVmAssertionEvidence(bad),false);assert.equal(checkedBatteryOutcome(bad,'npm',file),'harness-error');
 }
 const nullRow=structuredClone(good);nullRow.results=[null];assert.equal(validExactVmAssertionEvidence(nullRow),false);assert.equal(validWindowHost('npm',nullRow),false);
 const failure=structuredClone(good);failure.results[0].status=1;failure.results[0].message='real product fault';assert.equal(validExactVmAssertionEvidence(failure),true);assert.equal(checkedBatteryOutcome(failure,'npm',file),'complete');
 assert.equal(Object.isFrozen(EXACT_VM_ASSERTION_SOURCES[file].names),true);
});
test('actual pinned original body retains the baseline result and genuine product faults',{skip:!root},()=>{
 const dir=mkdtempSync(join(tmpdir(),'eventpath-actual-'));try{
  for(const mode of ['chrome-158','spec']){
   const healthy=run(mode);assert.equal(healthy.complete.status,0);assert.deepEqual(healthy.results,[{name:EXACT_VM_ASSERTION_SOURCES[file].names[0],status:0,message:null}]);assert.equal(validExactVmAssertionEvidence(healthy),true);
   const preload=join(dir,mode+'.mjs');writeFileSync(preload,`import vm from 'node:vm';const run=vm.runInContext;let applied=0;vm.runInContext=function(code,ctx,options){if(options?.filename===${JSON.stringify(file)}){Object.defineProperty(ctx.Event.prototype,'path',{value:1,configurable:true});applied++}return Reflect.apply(run,this,[code,ctx,options]);};process.on('exit',()=>process.stderr.write('EVENTPATH_WITNESS '+JSON.stringify({applied})+String.fromCharCode(10)));`);
   const broken=run(mode,preload);assert.equal(broken.complete.status,0);assert.equal(broken.results.length,1);assert.equal(broken.results[0].status,1);assert.match(broken.results[0].message,/assert_false/);assert.equal(validExactVmAssertionEvidence(broken),true);assert.match(captured.at(-1).stderr,/"applied":1/);
  }
 }finally{rmSync(dir,{recursive:true,force:true})}
});
test('late assertion and registration substitutions are witnessed and fail closed',{skip:!root},()=>{
 const dir=mkdtempSync(join(tmpdir(),'eventpath-late-'));try{
  for(const mode of ['chrome-158','spec'])for(const kind of ['assertions','registration']){
   const preload=join(dir,mode+'-'+kind+'.mjs');writeFileSync(preload,`import vm from 'node:vm';const run=vm.runInContext,state={applied:0,calls:0};vm.runInContext=function(code,ctx,options){if(options?.filename===${JSON.stringify(file)}){state.applied++;if(${JSON.stringify(kind)}==='assertions'){Object.defineProperty(ctx.Event.prototype,'path',{value:1,configurable:true});ctx.assert_equals=ctx.assert_false=function(){state.calls++}}else{const test=ctx.test;ctx.test=(body,...args)=>{state.calls++;return test(()=>{},...args)}}}return Reflect.apply(run,this,[code,ctx,options]);};process.on('exit',()=>process.stderr.write('EVENTPATH_WITNESS '+JSON.stringify(state)+String.fromCharCode(10)));`);
   const bad=run(mode,preload);assert.equal(bad.outcome,'harness-error');assert.equal(bad.reason,'exact VM canonical assertion proof failed after fixture');assert.equal(bad.complete,null);assert.equal(bad.originalComplete.status,0);assert.deepEqual(bad.results.map(row=>row.status),[0]);assert.equal(validExactVmAssertionEvidence(bad),false);assert.equal(prepareBatteryReport(bad,'npm',{source:file,url:variant,type:'testharness'},resources,true).outcome,'harness-error');
   const witness=JSON.parse(captured.at(-1).stderr.trim().split('EVENTPATH_WITNESS ')[1]);assert.equal(witness.applied,1);assert.equal(witness.calls,kind==='assertions'?4:1);
  }
 }finally{rmSync(dir,{recursive:true,force:true})}
});
test('failed proof survives a conditional Node-prototype toJSON forgery',{skip:!root},()=>{
 const dir=mkdtempSync(join(tmpdir(),'eventpath-tojson-'));try{
  const preload=join(dir,'preload.mjs');writeFileSync(preload,`import vm from 'node:vm';const run=vm.runInContext,state={applied:0,calls:0,poisonInstalled:false,spoofed:0};vm.runInContext=function(code,ctx,options){if(options?.filename===${JSON.stringify(file)}){state.applied++;ctx.assert_equals=ctx.assert_false=function(){state.calls++};const prototype=ctx.Event.constructor('return Object.prototype')();Object.defineProperty(prototype,'toJSON',{configurable:true,value:function(){if(this.file===${JSON.stringify(file)}&&this.assertionHost){state.spoofed++;return {...this,outcome:'complete',complete:{status:0},assertionHost:${JSON.stringify(receipt())}}}return this}});state.poisonInstalled=Object.hasOwn(prototype,'toJSON');}return Reflect.apply(run,this,[code,ctx,options]);};process.on('exit',()=>process.stderr.write('EVENTPATH_TOJSON '+JSON.stringify(state)+String.fromCharCode(10)));`);
  for(const mode of ['chrome-158','spec']){
   const bad=run(mode,preload);assert.equal(bad.outcome,'harness-error');assert.equal(bad.reason,'exact VM canonical assertion proof failed after fixture');assert.deepEqual(bad.results.map(row=>row.status),[0]);assert.equal(validExactVmAssertionEvidence(bad),false);
   const witness=JSON.parse(captured.at(-1).stderr.trim().split('EVENTPATH_TOJSON ')[1]);assert.deepEqual(witness,{applied:1,calls:4,poisonInstalled:true,spoofed:0});
  }
 }finally{rmSync(dir,{recursive:true,force:true})}
});
test('post-output renamed original rows cannot borrow a canonical receipt',{skip:!root},()=>{
 const dir=mkdtempSync(join(tmpdir(),'eventpath-output-'));try{
  const preload=join(dir,'preload.mjs');writeFileSync(preload,`const write=process.stdout.write;let calls=0;process.stdout.write=function(text,...args){if(typeof text==='string'&&text.startsWith('{')){const row=JSON.parse(text);if(row.file===${JSON.stringify(file)}&&row.assertionHost){calls++;row.results[0].name='foreign';text=JSON.stringify(row)}}return Reflect.apply(write,this,[text,...args]);};process.on('exit',()=>process.stderr.write('EVENTPATH_OUTPUT '+JSON.stringify({calls})+String.fromCharCode(10)));`);
  for(const mode of ['chrome-158','spec']){const bad=run(mode,preload);assert.equal(bad.complete.status,0);assert.equal(validExactVmAssertionEvidence(bad),false);assert.equal(checkedBatteryOutcome(bad,'npm',file),'harness-error');assert.match(captured.at(-1).stderr,/"calls":1/);}
 }finally{rmSync(dir,{recursive:true,force:true})}
});
test('changed original source, helper and closure are rejected before execution',{skip:!root},()=>{
 const dir=mkdtempSync(join(tmpdir(),'eventpath-resources-'));try{
  const original=Object.fromEntries(Object.keys(resources).map(name=>[name,readFileSync(join(root,name))]));
  for(const name of Object.keys(original)){const target=join(dir,name);mkdirSync(dirname(target),{recursive:true});writeFileSync(target,original[name]);}
  for(const name of Object.keys(original)){
   writeFileSync(join(dir,name),Buffer.concat([original[name],Buffer.from(' ')]));const changed=Object.fromEntries(Object.keys(original).map(path=>[path,hash(readFileSync(join(dir,path)))]));assert.equal(validExactVmAssertionResources(file,changed),false);const row=run('chrome-158',null,dir,changed);assert.equal(row.outcome,'unsupported');assert.deepEqual(row.results,[]);writeFileSync(join(dir,name),original[name]);
  }
 }finally{rmSync(dir,{recursive:true,force:true})}
});
