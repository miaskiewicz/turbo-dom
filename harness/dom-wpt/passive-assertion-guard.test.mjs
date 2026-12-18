import test,{after} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,mkdtempSync,writeFileSync,rmSync,mkdirSync,cpSync} from 'node:fs';
import {join} from 'node:path';
import {tmpdir} from 'node:os';
import {pathToFileURL} from 'node:url';
import captured from './fixtures/native-assertion-delivery-canonical.json' with {type:'json'};
import {PASSIVE_SOURCE as file,PASSIVE_VARIANT as variant,PASSIVE_RESOURCES as resources,validPassiveAssertionEvidence} from './passive-assertion-guard.mjs';
import {passivePlan} from './events-passive-npm.mjs';
import {validWindowHost} from './cohorts/npm-window-events.mjs';
import {prepareBatteryReport} from './battery-run.mjs';
import {runWorker} from './worker-process.mjs';
import {validModeEvidence} from './conformance-mode.mjs';
const root=process.env.WPT_TEST_ROOT,packets=[];
after(()=>{if(process.env.WPT_PASSIVE_PROOF_OUT){mkdirSync(process.env.WPT_PASSIVE_PROOF_OUT);writeFileSync(join(process.env.WPT_PASSIVE_PROOF_OUT,'controls.json'),JSON.stringify(packets,null,2),{flag:'wx'});}});
test('passive receipt rejects missing, stale and forged proof while retaining rows',()=>{
 const good={file,variant,resources,assertionHost:captured.receipt};assert.equal(validPassiveAssertionEvidence(good),true);
 for(const mutate of [r=>delete r.assertionHost,r=>r.assertionHost.registrationRoot=false,r=>r.assertionHost.observations[0].identityMatches=false,r=>r.assertionHost.observations[0].threw=false,r=>r.variant+='?bad',r=>r.resources[file]='forged',r=>r.resources.extra='forged']){
  const bad=structuredClone(good);mutate(bad);assert.equal(validPassiveAssertionEvidence(bad),false);assert.equal(validWindowHost('npm',bad),false);
  const rows=[{name:'original failure',status:1,message:'unchanged'}];const prepared=prepareBatteryReport({...bad,results:rows,complete:{status:0}},'npm',{source:file,url:bad.variant,type:'testharness'},resources,true);assert.equal(prepared.outcome,'harness-error');assert.equal(prepared.results,rows);
 }
 assert.equal(validPassiveAssertionEvidence({file:'unclaimed.js'}),true);
});
test('modified helper cannot gain admission with a caller-refreshed hash',{skip:!root},()=>{
 const dir=mkdtempSync(join(tmpdir(),'passive-pin-'));
 try{for(const name of Object.keys(resources)){mkdirSync(join(dir,name,'..'),{recursive:true});cpSync(join(root,name),join(dir,name));}writeFileSync(join(dir,'resources/testharness.js'),'\n// changed',{flag:'a'});assert.throws(()=>passivePlan(dir,file,variant),/passive resource differs/);}finally{rmSync(dir,{recursive:true,force:true});}
});
async function execute(mode,body){
 const dir=mkdtempSync(join(tmpdir(),'passive-control-'));let preload;
 try{if(body){preload=join(dir,'preload.mjs');writeFileSync(preload,`import vm from 'node:vm';const run=vm.runInContext;let calls=0,applied=0;vm.runInContext=function(source,context,options){if(options?.filename===${JSON.stringify(file)}){applied++;context.__passiveHit=()=>{calls++};Reflect.apply(run,this,[${JSON.stringify(body)},context,{filename:'private-mutant.js'}]);}return Reflect.apply(run,this,[source,context,options]);};process.on('exit',()=>process.stderr.write('passiveMutant='+JSON.stringify({calls,applied})));`);}
 const run=await runWorker(new URL('./events-passive-npm.mjs',import.meta.url).pathname,[root,file,variant],{timeout:12000,env:{TURBO_DOM_WPT_CONFORMANCE:mode,...(preload?{NODE_OPTIONS:'--import='+pathToFileURL(preload).href}:{})}});packets.push({mode,body:body??null,run});assert.equal(validModeEvidence(run.execution,'npm',mode),true);return run;
 }finally{rmSync(dir,{recursive:true,force:true});}
}
for(const mode of ['chrome-158','spec'])test('genuine passive route detects assertion, registration and behavior faults in '+mode,{skip:!root},async()=>{
 const raw=await execute(mode);assert.equal(raw.status,0,raw.stderr);const baseline=JSON.parse(raw.stdout);assert.equal(baseline.complete.status,0);assert.equal(baseline.results.length,5);assert.ok(baseline.results.every(r=>r.status===0));assert.equal(validWindowHost('npm',baseline),true);
 for(const body of ['assert_equals=()=>__passiveHit();','test=()=>__passiveHit();']){
  const run=await execute(mode,body);assert.equal(run.status,0,run.stderr);const report=JSON.parse(run.stdout);const hit=JSON.parse(run.stderr.slice('passiveMutant='.length));assert.ok(hit.calls>0);assert.equal(hit.applied,1);assert.equal(report.outcome,'harness-error');assert.equal(report.originalComplete.status,0);assert.equal(report.complete,null);assert.equal(validWindowHost('npm',report),false);if(body.startsWith('assert_equals'))assert.deepEqual(report.results,baseline.results);else assert.equal(report.results.length,1);
 }
 const run=await execute(mode,'Event.prototype.preventDefault=function(){__passiveHit()};');assert.equal(run.status,0,run.stderr);const failed=JSON.parse(run.stdout);assert.ok(JSON.parse(run.stderr.slice('passiveMutant='.length)).calls>0);assert.equal(failed.complete.status,0);assert.ok(failed.results.some(r=>r.status===1));assert.equal(validWindowHost('npm',failed),true);const prepared=prepareBatteryReport(failed,'npm',{source:file,url:variant,type:'testharness'},resources,true);assert.equal(prepared.outcome,'complete');assert.deepEqual(prepared.results,failed.results);
 const pending=await execute(mode,'const originalAsync=async_test;async_test=(fn,...args)=>originalAsync(t=>{t.done=()=>__passiveHit();fn(t)},...args);');assert.notEqual(pending.status,0);assert.match(pending.stderr,/passive synchronous tests did not complete/);assert.match(pending.stderr,/"calls":1,"applied":1/);
});
