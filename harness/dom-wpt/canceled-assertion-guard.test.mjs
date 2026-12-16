import test,{after} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,mkdtempSync,writeFileSync,rmSync,mkdirSync,cpSync} from 'node:fs';
import {join,dirname} from 'node:path';
import {tmpdir} from 'node:os';
import {pathToFileURL} from 'node:url';
import {createHash} from 'node:crypto';
import captured from './fixtures/native-assertion-delivery-canonical.json' with {type:'json'};
import {CANCELED_SOURCE as file,CANCELED_RESOURCES as resources,validCanceledAssertionEvidence} from './canceled-assertion-guard.mjs';
import {validWindowHost} from './cohorts/npm-window-events.mjs';
import {prepareBatteryReport,summarizeBatteryReports,workerRequiresResources} from './battery-run.mjs';
import {runWorker} from './worker-process.mjs';
import {validModeEvidence} from './conformance-mode.mjs';
const root=process.env.WPT_TEST_ROOT,packets=[],variant='/'+file;
after(()=>{if(process.env.WPT_CANCELED_PROOF_OUT){mkdirSync(process.env.WPT_CANCELED_PROOF_OUT);writeFileSync(join(process.env.WPT_CANCELED_PROOF_OUT,'controls.json'),JSON.stringify(packets,null,2),{flag:'wx'});}});
test('exact canceled-event proof gate rejects missing and forged metadata without losing raw rows',()=>{
 const good={file,variant,resources,assertionHost:captured.receipt};assert.equal(validCanceledAssertionEvidence(good),true);assert.equal(workerRequiresResources('npm-window-event-worker.mjs',{source:file}),true);
 for(const mutate of [r=>delete r.assertionHost,r=>r.assertionHost.captureSha256='stale',r=>r.assertionHost.registrationRoot=false,r=>r.assertionHost.observations[0].identityMatches=false,r=>r.assertionHost.observations[0].threw=false,r=>r.variant+='?bad',r=>r.resources[file]='forged',r=>r.resources.extra='forged']){
  const bad=structuredClone(good);mutate(bad);assert.equal(validCanceledAssertionEvidence(bad),false);assert.equal(validWindowHost('npm',bad),false);
  const rows=[{name:'original failure',status:1,message:'unchanged'}];const prepared=prepareBatteryReport({...bad,results:rows,complete:{status:0}},'npm',{source:file,url:bad.variant,type:'testharness'},resources,true);assert.equal(prepared.outcome,'harness-error');assert.equal(prepared.results,rows);
 }
 assert.equal(validCanceledAssertionEvidence({file:'unclaimed.html'}),true);
});
test('actual canceled route requires preflight resources and rejects caller-refreshed helper drift',{skip:!root},async()=>{
 const worker=new URL('./npm-window-event-worker.mjs',import.meta.url).pathname;
 const missing=await runWorker(worker,[root,file],{timeout:12000});assert.equal(missing.status,0,missing.stderr);const row=JSON.parse(missing.stdout);assert.equal(row.outcome,'harness-error');assert.equal(row.resourceMismatch,true);assert.deepEqual(row.results,[]);packets.push({kind:'missingResources',run:missing});
 const dir=mkdtempSync(join(tmpdir(),'canceled-pins-'));
 try{for(const name of Object.keys(resources)){mkdirSync(dirname(join(dir,name)),{recursive:true});cpSync(join(root,name),join(dir,name));}writeFileSync(join(dir,'resources/testharness.js'),'\n// changed',{flag:'a'});const refreshed={...resources,'resources/testharness.js':createHash('sha256').update(readFileSync(join(dir,'resources/testharness.js'))).digest('hex')};const run=await runWorker(worker,[dir,file,JSON.stringify(refreshed)],{timeout:12000});assert.notEqual(run.status,0);assert.match(run.stderr,/unreviewed fixture or harness/);assert.equal(run.stdout,'');packets.push({kind:'refreshedHelper',run});}finally{rmSync(dir,{recursive:true,force:true});}
});
async function execute(mode,body){
 const dir=mkdtempSync(join(tmpdir(),'canceled-control-'));let preload;
 try{if(body){preload=join(dir,'preload.mjs');writeFileSync(preload,`import vm from 'node:vm';const run=vm.runInContext;let calls=0,applied=0;vm.runInContext=function(source,context,options){if(options?.filename===${JSON.stringify(file)}){applied++;context.__canceledHit=()=>{calls++};Reflect.apply(run,this,[${JSON.stringify(body)},context,{filename:'private-mutant.js'}]);}return Reflect.apply(run,this,[source,context,options]);};process.on('exit',()=>process.stderr.write('canceledMutant='+JSON.stringify({calls,applied})));`);}
 const run=await runWorker(new URL('./npm-window-event-worker.mjs',import.meta.url).pathname,[root,file,JSON.stringify(resources)],{timeout:12000,env:{TURBO_DOM_WPT_CONFORMANCE:mode,...(preload?{NODE_OPTIONS:'--import='+pathToFileURL(preload).href}:{})}});packets.push({kind:'fixture',mode,body:body??null,run});assert.equal(run.status,0,run.stderr);assert.equal(run.error,undefined);assert.equal(validModeEvidence(run.execution,'npm',mode),true);return JSON.parse(run.stdout);
 }finally{rmSync(dir,{recursive:true,force:true});}
}
for(const mode of ['chrome-158','spec'])test('genuine canceled-event fixture keeps raw rows and rejects neutralization in '+mode,{skip:!root},async()=>{
 const baseline=await execute(mode);assert.equal(baseline.complete.status,0);assert.equal(baseline.results.length,1);assert.equal(baseline.results[0].status,0);assert.equal(validWindowHost('npm',baseline),true);
 for(const [name,count]of [['assert_array_equals',2],['test',1]]){
  const report=await execute(mode,`${name}=()=>__canceledHit();window.${name}=${name};`);assert.equal(packets.at(-1).run.stderr,`canceledMutant={"calls":${count},"applied":1}`);assert.equal(report.outcome,'harness-error');assert.equal(report.complete,null);if(name==='test')assert.equal(report.originalComplete,null);else assert.equal(report.originalComplete.status,0);assert.equal(validWindowHost('npm',report),false);if(name==='test')assert.deepEqual(report.results,[]);else assert.deepEqual(report.results,baseline.results);
 }
 const failed=await execute(mode,`{const original=document.createEvent;document.createEvent=function(...args){const event=Reflect.apply(original,this,args);Object.defineProperty(event,'cancelBubble',{get(){return false},set(){__canceledHit()}});return event};}`);assert.equal(packets.at(-1).run.stderr,'canceledMutant={"calls":1,"applied":1}');assert.equal(failed.complete.status,0);assert.equal(failed.results.length,1);assert.equal(failed.results[0].status,1);assert.equal(validWindowHost('npm',failed),true);const plan={source:file,url:variant,type:'testharness'},prepared=prepareBatteryReport(failed,'npm',plan,resources,true);assert.equal(prepared.outcome,'complete');assert.deepEqual(prepared.results,failed.results);assert.equal(summarizeBatteryReports([plan],[prepared],'npm').windowHostFail,1);
 const poisoned=await execute(mode,`{__canceledHit();const MainObject=Event.constructor('return Object')();Object.defineProperty(MainObject.prototype,'assertionHost',{set(){__canceledHit();throw Error('private proof inherited setter ran')},configurable:true});MainObject.prototype.toJSON=function(){if(this.file===${JSON.stringify(file)}&&this.assertionHost){__canceledHit();throw Error('private top inherited hook ran')}return this};assert_array_equals=()=>{};window.assert_array_equals=assert_array_equals;}`);assert.equal(packets.at(-1).run.stderr,'canceledMutant={"calls":1,"applied":1}');assert.equal(poisoned.outcome,'harness-error');assert.equal(poisoned.complete,null);assert.equal(validWindowHost('npm',poisoned),false);assert.deepEqual(poisoned.results,baseline.results);
});
