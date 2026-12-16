import {test,after} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync,mkdtempSync,mkdirSync,rmSync,cpSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join,dirname} from 'node:path';
import {createHash} from 'node:crypto';
import {PI_ASSERTION_NAMES} from './npm-pi-assertion-inventory.mjs';
import {validExactVmAssertionResources,validExactVmAssertionEvidence,validExactVmAssertionInventory} from './npm-exact-vm-assertion-guard.mjs';
import {ASSERTION_FAILURES,ASSERTION_DELIVERY_MODEL,ASSERTION_CAPTURE_SHA256,validAssertionDelivery} from './assertion-delivery-proof.mjs';
import {prepareBatteryReport} from './battery-run.mjs';
import {runWorker} from './worker-process.mjs';
import {validModeEvidence} from './conformance-mode.mjs';
const file='dom/nodes/processing-instruction-attributes.html',variant='/'+file;
const root=process.env.WPT_TEST_ROOT??process.env.WPT_ROOT,records=[];
const resources={[file]:'548db2d2e27ec4258022dab01e475879290399b5f1281d5b5c9c189c8c6e166c','resources/testharness.js':'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa','resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae'};
const hash=value=>createHash('sha256').update(value).digest('hex');
after(()=>{if(process.env.WPT_PI_ASSERTION_OUTPUT){mkdirSync(process.env.WPT_PI_ASSERTION_OUTPUT,{recursive:true});writeFileSync(join(process.env.WPT_PI_ASSERTION_OUTPUT,'controls.json'),JSON.stringify(records,null,2),{flag:'wx'});}});
function mock(){return {file,variant,resources:{...resources},results:PI_ASSERTION_NAMES.map((name,index)=>({name,status:index%5,message:'raw status'})),assertionHost:{model:ASSERTION_DELIVERY_MODEL,captureSha256:ASSERTION_CAPTURE_SHA256,engineRoots:true,assertionRoot:true,registrationRoot:true,observations:ASSERTION_FAILURES.map(({name,message})=>({name,message,callable:true,identityMatches:true,threw:true,assertionPrototypeMatches:true}))}};}
test('PI guard pins all original names without filtering statuses',()=>{
 const good=mock();assert.equal(PI_ASSERTION_NAMES.length,755);assert.equal(Object.isFrozen(PI_ASSERTION_NAMES),true);assert.equal(validExactVmAssertionEvidence(good),true);
 for(const change of [r=>delete r.assertionHost,r=>r.assertionHost.engineRoots=false,r=>r.assertionHost.registrationRoot=false,r=>r.assertionHost.captureSha256='stale',r=>r.assertionHost.observations[0].identityMatches=false,r=>r.resources[file]='forged',r=>r.resources.extra='forged',r=>r.variant+='?bad',r=>r.results.pop(),r=>r.results.reverse(),r=>r.results[0].name='foreign']){const bad=structuredClone(good);change(bad);assert.equal(validExactVmAssertionEvidence(bad),false);}
 assert.equal(validExactVmAssertionInventory(file,[null]),false);
});
function fault(operation){return `import vm from 'node:vm';
import {createHash} from 'node:crypto';
const file=${JSON.stringify(file)},operation=${JSON.stringify(operation)},names=${JSON.stringify(ASSERTION_FAILURES.map(x=>x.name))},original=vm.runInContext,compile=vm.compileFunction,stringify=JSON.stringify;
const state={applied:0,calls:0,registrationCalls:0,outputCalls:0,vm:false,targetCalls:0,mainCalls:0,helperVm:false};
vm.compileFunction=function(source,parameters,options){if(options?.filename==='resources/testharness.js')state.helperVm=vm.isContext(options.parsingContext);return Reflect.apply(compile,this,[source,parameters,options]);};
vm.runInContext=function(source,context,options){if(options?.filename===file){state.targetCalls++;state.vm=vm.isContext(context);if(!state.vm)throw Error('wrong PI VM');state.roots=Reflect.apply(original,vm,['({root:this===globalThis,window:this===window,self:this===self,document:document===window.document})',context,{filename:'pi-root-control.js'}]);if(!state.applied){state.applied++;
 if(operation==='all-assertions'||operation==='equals')for(const name of operation==='equals'?['assert_equals']:names){if(typeof context[name]!=='function')throw Error('missing '+name);context[name]=function(){state.calls++};}
 if(operation==='registration'){const test=context.test;context.test=function(body,...args){state.registrationCalls++;return Reflect.apply(test,this,[()=>{},...args]);};}
 }}return Reflect.apply(original,this,[source,context,options]);};
const main=vm.runInThisContext;vm.runInThisContext=function(source,options){if(options?.filename===file)state.mainCalls++;return Reflect.apply(main,this,[source,options]);};
if(operation==='drop-output'){const write=process.stdout.write;process.stdout.write=function(text,...args){if(typeof text==='string'&&text.startsWith('{')){const row=JSON.parse(text);if(row.file===file&&row.assertionHost){state.outputCalls++;state.originalResultCount=row.results.length;state.originalResultsSha256=createHash('sha256').update(stringify(row.results)).digest('hex');row.results=[];text=stringify(row);}}return Reflect.apply(write,this,[text,...args]);};}
process.on('exit',()=>process.stderr.write('PI_CONTROL '+stringify(state)+'\\n'));
`;}
async function execute(mode,operation,base=root,expected=resources,expectMode=true){
 const dir=mkdtempSync(join(tmpdir(),'pi-assertion-'));
 try{let source,preload;if(operation){source=fault(operation);preload=join(dir,'control.mjs');writeFileSync(preload,source);}
 const env={TURBO_DOM_WPT_CONFORMANCE:mode,NODE_OPTIONS:preload?'--import='+preload:''};
 const run=await runWorker(new URL('./nodes-npm-authored-worker.mjs',import.meta.url).pathname,[base,file,JSON.stringify(expected)],{env,timeout:15000});assert.equal(run.status,0,run.stderr);assert.equal(validModeEvidence(run.execution,'npm',mode),expectMode);
 const observed=JSON.parse(run.stdout),witness=operation?JSON.parse(run.stderr.trim().split('PI_CONTROL ')[1]):null;
 records.push({mode,operation,preloadSource:source??null,preloadSha256:source?hash(source):null,expectedResources:expected,run,observed,witness});return {observed,witness};
 }finally{rmSync(dir,{recursive:true,force:true});}
}
test('PI helper changes cannot be blessed by caller-refreshed hashes',{skip:!root},async()=>{
 const dir=mkdtempSync(join(tmpdir(),'pi-helper-'));
 try{for(const path of Object.keys(resources)){mkdirSync(dirname(join(dir,path)),{recursive:true});cpSync(join(root,path),join(dir,path));}const helper='resources/testharness.js';writeFileSync(join(dir,helper),'\n// changed helper',{flag:'a'});const changed={...resources,[helper]:hash(readFileSync(join(dir,helper)))};assert.equal(validExactVmAssertionResources(file,changed),false);const {observed}=await execute('spec',null,dir,changed,false);assert.equal(observed.outcome,'unsupported');assert.deepEqual(observed.results,[]);}finally{rmSync(dir,{recursive:true,force:true});}
});
for(const mode of ['chrome-158','spec'])test('PI actual VM controls retain raw failures and reject exercised mutations: '+mode,{skip:!root},async()=>{
 const {observed:baseline,witness}=await execute(mode,'roots');assert.equal(baseline.complete.status,0);assert.equal(validAssertionDelivery(baseline.assertionHost),true);assert.equal(validExactVmAssertionEvidence(baseline),true);assert.deepEqual(baseline.results.map(x=>x.name),PI_ASSERTION_NAMES);assert.ok(baseline.results.some(x=>x.status===1));assert.equal(witness.vm,true);assert.equal(witness.helperVm,true);assert.equal(witness.targetCalls,1);assert.equal(witness.mainCalls,0);assert.deepEqual(witness.roots,{root:true,window:true,self:true,document:true});
 for(const operation of ['equals','all-assertions','registration']){const {observed,witness:hit}=await execute(mode,operation);assert.equal(hit.applied,1);assert.equal(hit.vm,true);assert.equal(hit.targetCalls,1);assert.equal(hit.mainCalls,0);assert.ok(operation==='registration'?hit.registrationCalls===755:hit.calls>0);assert.equal(observed.results.length,755);assert.deepEqual(observed.results.map(x=>x.name),PI_ASSERTION_NAMES);if(operation!=='equals')assert.equal(observed.results.every(x=>x.status===0),true);assert.equal(observed.outcome,'harness-error');assert.equal(observed.complete,null);assert.equal(observed.originalComplete.status,0);assert.equal(validAssertionDelivery(observed.assertionHost),false);const prepared=prepareBatteryReport(observed,'npm',{source:file,url:variant,type:'testharness'},resources,true);assert.equal(prepared.outcome,'harness-error');assert.deepEqual(prepared.results,observed.results);}
 const {observed:dropped,witness:drop}=await execute(mode,'drop-output');assert.equal(drop.outputCalls,1);assert.equal(drop.originalResultCount,755);assert.equal(drop.originalResultsSha256,hash(JSON.stringify(baseline.results)));assert.equal(validAssertionDelivery(dropped.assertionHost),true);assert.deepEqual(dropped.results,[]);assert.equal(validExactVmAssertionEvidence(dropped),false);assert.equal(prepareBatteryReport(dropped,'npm',{source:file,url:variant,type:'testharness'},resources,true).outcome,'harness-error');
});
