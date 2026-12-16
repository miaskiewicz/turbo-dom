import test,{after} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,mkdtempSync,writeFileSync,rmSync,mkdirSync} from 'node:fs';
import {join} from 'node:path';
import {tmpdir} from 'node:os';
import {pathToFileURL} from 'node:url';
import {createHash} from 'node:crypto';
import captured from './fixtures/native-assertion-delivery-canonical.json' with {type:'json'};
import {XML_ASSERTION_SOURCE as file,XML_ASSERTION_SOURCE_SHA256,validXmlAssertionEvidence} from './npm-xml-assertion-guard.mjs';
import {validWindowHost} from './cohorts/npm-window-events.mjs';
import {prepareBatteryReport,summarizeBatteryReports} from './battery-run.mjs';
import {runWorker} from './worker-process.mjs';
import {validModeEvidence} from './conformance-mode.mjs';
const root=process.env.WPT_TEST_ROOT,packets=[];
const resources={[file]:XML_ASSERTION_SOURCE_SHA256,'resources/testharness.js':captured.harnessSha256,'resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae'};
after(()=>{const out=process.env.WPT_XML_ASSERTION_PROOF_OUT;if(out){mkdirSync(out);writeFileSync(join(out,'controls.json'),JSON.stringify(packets,null,2),{flag:'wx'});}});
test('exact XML assertion receipt rejects missing, stale and forged proof without losing rows',()=>{
 const good={file,variant:'/'+file,resources,assertionHost:structuredClone(captured.receipt)};
 assert.equal(validXmlAssertionEvidence(good),true);
 const rows=[{name:'original failure',status:1,message:'unchanged'}],plan={source:file,url:'/'+file,type:'testharness'};
 for(const mutate of [r=>delete r.assertionHost,r=>r.assertionHost.captureSha256='changed',r=>r.assertionHost.registrationRoot=false,r=>r.assertionHost.engineRoots=false,r=>r.assertionHost.observations[0].identityMatches=false,r=>r.assertionHost.observations[0].threw=false,r=>r.assertionHost.observations.pop(),r=>r.variant+='?changed',r=>r.resources[file]='forged',r=>r.resources.extra='forged']){
  const bad=structuredClone(good);mutate(bad);assert.equal(validXmlAssertionEvidence(bad),false);
  assert.equal(validWindowHost('npm',bad),false);
  const result=prepareBatteryReport({...bad,results:rows,complete:{status:0}},'npm',plan,resources,true);
  assert.equal(result.outcome,'harness-error');assert.equal(result.results,rows);
 }
 assert.equal(validXmlAssertionEvidence({file:'unclaimed.xml'}),true);
});
async function execute(mode,preload){
 for(const[name,hash]of Object.entries(resources))assert.equal(createHash('sha256').update(readFileSync(join(root,name))).digest('hex'),hash);
 const run=await runWorker(new URL('./npm-xml-worker.mjs',import.meta.url).pathname,[root,file,'/'+file,JSON.stringify(resources)],{timeout:12000,env:{TURBO_DOM_WPT_CONFORMANCE:mode,...(preload?{NODE_OPTIONS:'--import='+pathToFileURL(preload).href}:{})}});
 assert.equal(run.status,0,run.stderr);assert.equal(run.error,undefined);assert.equal(validModeEvidence(run.execution,'npm',mode),true);const report=JSON.parse(run.stdout);packets.push({mode,preload:preload?readFileSync(preload,'utf8'):null,run});return report;
}
for(const mode of ['chrome-158','spec'])test('original XML and exercised neutralization stay distinct in '+mode,{skip:!root},async()=>{
 const baseline=await execute(mode);assert.equal(baseline.complete.status,0,baseline.reason);assert.equal(baseline.results.length,1);assert.equal(baseline.results[0].status,0);assert.equal(validWindowHost('npm',baseline),true);
 const dir=mkdtempSync(join(tmpdir(),'xml-assertion-guard-'));
 try{for(const[name,calls]of [['assert_equals',2],['test',1]]){
  const preload=join(dir,name+'.mjs');writeFileSync(preload,`import vm from 'node:vm';const run=vm.runInContext;let calls=0,applied=0;vm.runInContext=function(source,context,options){if(options?.filename===${JSON.stringify(file)}){applied++;context.__xmlAssertionHit=()=>{calls++};Reflect.apply(run,this,[${JSON.stringify(name+'=()=>__xmlAssertionHit();')},context,{filename:'private-mutant.js'}]);}return Reflect.apply(run,this,[source,context,options]);};process.on('exit',()=>process.stderr.write('xmlAssertionMutant='+JSON.stringify({name:${JSON.stringify(name)},calls,applied})));`);
  const report=await execute(mode,preload),run=packets.at(-1).run;assert.equal(run.stderr,'xmlAssertionMutant='+JSON.stringify({name,calls,applied:1}));
  assert.equal(report.outcome,'harness-error');assert.equal(report.reason,'XML canonical assertion proof failed after fixture');assert.equal(report.complete,null);assert.equal(report.originalComplete.status,name==='test'?1:0);assert.equal(validWindowHost('npm',report),false);
  if(name==='assert_equals')assert.deepEqual(report.results,baseline.results);else assert.deepEqual(report.results,[]);
 }
 const semantic=join(dir,'semantic.mjs');writeFileSync(semantic,`import vm from 'node:vm';const run=vm.runInContext;let calls=0;vm.runInContext=function(source,context,options){if(options?.filename===${JSON.stringify(file)}){context.__xmlSemanticHit=()=>{calls++};Reflect.apply(run,this,["Object.defineProperty(document.getElementById('parentEl'),'firstElementChild',{get(){__xmlSemanticHit();return this}});",context,{filename:'private-dom-mutant.js'}]);}return Reflect.apply(run,this,[source,context,options]);};process.on('exit',()=>process.stderr.write('xmlSemanticHits='+calls));`);
 const failed=await execute(mode,semantic);assert.equal(packets.at(-1).run.stderr,'xmlSemanticHits=1');assert.equal(failed.outcome,undefined);assert.equal(failed.complete.status,0);assert.equal(failed.results.length,1);assert.equal(failed.results[0].status,1);assert.match(failed.results[0].message,/^assert_equals:/);assert.equal(validWindowHost('npm',failed),true);
 const plan={source:file,url:'/'+file,type:'testharness'},prepared=prepareBatteryReport(failed,'npm',plan,resources,true);
 assert.equal(prepared.outcome,'complete');assert.deepEqual(prepared.results,failed.results);
 const totals=summarizeBatteryReports([plan],[prepared],'npm');assert.equal(totals.windowHostFail,1);assert.equal(totals.windowHostPass,0);
 }finally{rmSync(dir,{recursive:true,force:true});}
});
