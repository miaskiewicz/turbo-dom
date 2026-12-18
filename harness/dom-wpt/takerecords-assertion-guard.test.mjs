import test,{after} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,mkdtempSync,writeFileSync,rmSync,mkdirSync} from 'node:fs';
import {join} from 'node:path';
import {tmpdir} from 'node:os';
import {pathToFileURL} from 'node:url';
import captured from './fixtures/native-assertion-delivery-canonical.json' with {type:'json'};
import {TAKE_RECORDS as file} from './cohorts/observer-authored-async.mjs';
import {TAKE_RECORDS_RESOURCES as resources,validTakeRecordsAssertionEvidence} from './takerecords-assertion-guard.mjs';
import {validWindowHost} from './cohorts/npm-window-events.mjs';
import {prepareBatteryReport,summarizeBatteryReports} from './battery-run.mjs';
import {runWorker} from './worker-process.mjs';
import {validModeEvidence} from './conformance-mode.mjs';
const root=process.env.WPT_TEST_ROOT,packets=[],variant='/'+file;
after(()=>{if(process.env.WPT_TAKERECORDS_PROOF_OUT){mkdirSync(process.env.WPT_TAKERECORDS_PROOF_OUT);writeFileSync(join(process.env.WPT_TAKERECORDS_PROOF_OUT,'controls.json'),JSON.stringify(packets,null,2),{flag:'wx'});}});
test('takeRecords proof gate rejects stale and missing metadata without losing raw rows',()=>{
 const good={file,variant,resources,assertionHost:captured.receipt};assert.equal(validTakeRecordsAssertionEvidence(good),true);
 for(const mutate of [r=>delete r.assertionHost,r=>r.assertionHost.captureSha256='stale',r=>r.assertionHost.registrationRoot=false,r=>r.assertionHost.observations[0].identityMatches=false,r=>r.assertionHost.observations[0].threw=false,r=>r.variant+='?bad',r=>r.resources[file]='forged',r=>r.resources.extra='forged']){
  const bad=structuredClone(good);mutate(bad);assert.equal(validTakeRecordsAssertionEvidence(bad),false);assert.equal(validWindowHost('npm',bad),false);
  const rows=[{name:'original failure',status:1,message:'unchanged'}];const prepared=prepareBatteryReport({...bad,results:rows,complete:{status:0}},'npm',{source:file,url:bad.variant,type:'testharness'},resources,true);assert.equal(prepared.outcome,'harness-error');assert.equal(prepared.results,rows);
 }
 assert.equal(validTakeRecordsAssertionEvidence({file:'unclaimed.html'}),true);
});
async function execute(mode,body,phase='final'){
 const dir=mkdtempSync(join(tmpdir(),'takerecords-control-'));let preload;
 try{if(body){preload=join(dir,'preload.mjs');writeFileSync(preload,`import vm from 'node:vm';const run=vm.runInContext;let calls=0,applied=0;vm.runInContext=function(source,context,options){if(options?.filename===${JSON.stringify(file)}){applied++;if(${JSON.stringify(phase)}==='both'||applied>=(${JSON.stringify(phase)}==='tail'?4:3)){context.__takeHit=()=>{calls++};Reflect.apply(run,this,[${JSON.stringify(body)},context,{filename:'private-mutant.js'}]);}}return Reflect.apply(run,this,[source,context,options]);};process.on('exit',()=>process.stderr.write('takeMutant='+JSON.stringify({calls,applied})));`);}
 const run=await runWorker(new URL('./take-records-npm-worker.mjs',import.meta.url).pathname,[root,file,variant,JSON.stringify(resources)],{timeout:12000,env:{TURBO_DOM_WPT_CONFORMANCE:mode,...(preload?{NODE_OPTIONS:'--import='+pathToFileURL(preload).href}:{})}});packets.push({mode,body:body??null,phase,run});assert.equal(run.status,0,run.stderr);assert.equal(run.error,undefined);assert.equal(validModeEvidence(run.execution,'npm',mode),true);return JSON.parse(run.stdout);
 }finally{rmSync(dir,{recursive:true,force:true});}
}
for(const mode of ['chrome-158','spec'])test('genuine takeRecords controls distinguish private guards, raw failures and pending tests in '+mode,{skip:!root},async()=>{
 const baseline=await execute(mode);assert.equal(baseline.complete.status,0);assert.equal(baseline.results.length,3);assert.ok(baseline.results.every(r=>r.status===0));assert.equal(validWindowHost('npm',baseline),true);
 for(const [body,phase]of [['assert_equals=()=>__takeHit();','both'],['assert_equals=()=>__takeHit();','final'],['test=()=>__takeHit();','final']]){
  const report=await execute(mode,body,phase),hit=JSON.parse(packets.at(-1).run.stderr.split('=',2)[1]);assert.ok(hit.calls>0);assert.equal(report.outcome,'harness-error');assert.equal(report.complete,null);assert.equal(report.originalComplete.status,0);assert.equal(validWindowHost('npm',report),false);
  if(phase==='both'){assert.equal(report.diagnosticPhase,'broken-observer-control');assert.equal(hit.applied,2);assert.ok(report.results.some(r=>r.name==='unreachabled test'&&r.status===1));}
  else{assert.equal(hit.applied,4);if(body.startsWith('assert_equals'))assert.deepEqual(report.results,baseline.results);else assert.deepEqual(report.results.map(r=>r.name),['unreachabled test']);}
 }
 const failed=await execute(mode,'MutationObserver.prototype.takeRecords=function(){__takeHit();return []};');assert.ok(JSON.parse(packets.at(-1).run.stderr.split('=',2)[1]).calls>0);assert.equal(failed.complete.status,0);assert.ok(failed.results.some(r=>r.status===1));assert.equal(validWindowHost('npm',failed),true);const plan={source:file,url:variant,type:'testharness'},prepared=prepareBatteryReport(failed,'npm',plan,resources,true);assert.equal(prepared.outcome,'complete');assert.deepEqual(prepared.results,failed.results);assert.ok(summarizeBatteryReports([plan],[prepared],'npm').classicHostFail>0);
 const poisoned=await execute(mode,`{__takeHit();const MainObject=Event.constructor('return Object')();MainObject.prototype.toJSON=function(){if(this.file===${JSON.stringify(file)}&&this.assertionHost){__takeHit();throw Error('private top inherited hook ran')}return this};assert_equals=()=>{};}`);assert.equal(packets.at(-1).run.stderr,'takeMutant={"calls":2,"applied":4}');assert.equal(poisoned.outcome,'harness-error');assert.equal(poisoned.complete,null);assert.equal(validWindowHost('npm',poisoned),false);assert.deepEqual(poisoned.results,baseline.results);
 const pending=await execute(mode,'unused.done=()=>__takeHit();','tail');assert.equal(packets.at(-1).run.stderr,'takeMutant={"calls":1,"applied":4}');assert.equal(pending.complete,null);assert.equal(pending.outcome,'timeout');assert.equal(validWindowHost('npm',pending),true);assert.equal(pending.results.length,2);
});
