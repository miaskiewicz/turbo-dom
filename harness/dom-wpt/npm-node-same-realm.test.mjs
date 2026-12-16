import {test,after} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync,mkdtempSync,mkdirSync,rmSync} from 'node:fs';
import {join} from 'node:path';
import {tmpdir} from 'node:os';
import {pathToFileURL} from 'node:url';
import {spawnSync} from 'node:child_process';
import {checkedBatteryOutcome} from './battery-run.mjs';
import {dispatch} from './dispatch.mjs';
import {provisionalHost} from './battery-plan.mjs';
import {validWindowHost} from './cohorts/npm-window-events.mjs';
import {expectsAuthoredVm} from './npm-authored-host.mjs';
import {NODE_SAME_REALM_SOURCES} from './node-same-realm-program.mjs';
import {NODE_MAIN_EVIDENCE,validNodeMainEvidence} from './npm-node-same-realm.mjs';
import {ASSERTION_DELIVERY_MODEL,ASSERTION_CAPTURE_SHA256,ASSERTION_FAILURES} from './assertion-delivery-proof.mjs';
import {SAME_REALM_HARNESS,SAME_REALM_REPORTER} from './npm-event-same-realm.mjs';
const root=process.env.WPT_TEST_ROOT,files=Object.keys(NODE_SAME_REALM_SOURCES),captured=[];
const resources=file=>({[file]:NODE_SAME_REALM_SOURCES[file].sha256,'resources/testharness.js':SAME_REALM_HARNESS,'resources/testharnessreport.js':SAME_REALM_REPORTER,...NODE_SAME_REALM_SOURCES[file].helpers});
after(()=>{if(process.env.WPT_HOST_CONTROL_OUTPUT){mkdirSync(process.env.WPT_HOST_CONTROL_OUTPUT,{recursive:true});writeFileSync(join(process.env.WPT_HOST_CONTROL_OUTPUT,'node-main.json'),JSON.stringify(captured,null,2));}});
function execute(file,mode,preload){
 const env={...process.env,TURBO_DOM_WPT_CONFORMANCE:mode};if(preload)env.NODE_OPTIONS='--import='+pathToFileURL(preload).href;else delete env.NODE_OPTIONS;
 const args=[new URL('./npm-event-same-realm-worker.mjs',import.meta.url).pathname,root,file,JSON.stringify(resources(file))];
 const child=spawnSync(process.execPath,args,{env,encoding:'utf8',timeout:12000,stdio:['ignore','pipe','pipe','pipe']});
 assert.equal(child.status,0,child.stderr);const report=JSON.parse(child.stdout);captured.push({mode,args,preload:preload?readFileSync(preload,'utf8'):null,stdout:child.stdout,stderr:child.stderr,modeAttestation:child.output[3],report});return report;
}
function proof(){return {model:ASSERTION_DELIVERY_MODEL,captureSha256:ASSERTION_CAPTURE_SHA256,engineRoots:true,assertionRoot:true,registrationRoot:true,observations:ASSERTION_FAILURES.map(({name,message})=>({name,callable:true,identityMatches:true,threw:true,assertionPrototypeMatches:true,message}))}}
test('three exact node routes stay provisional and require all receipts',()=>{
 for(const file of files){
  const entry=NODE_SAME_REALM_SOURCES[file],route=dispatch({source:file,url:'/'+file,support:{npm:'reviewed'}},'npm',{});
  assert.deepEqual(route,{script:'npm-event-same-realm-worker.mjs',args:[file]});assert.equal(provisionalHost('npm',route),'node-main-realm-node-scripts');assert.equal(expectsAuthoredVm('npm',file),false);
  const observer={model:'actual-node-main-classlist-observer-v1',context:'before-original-source',order:['promise-before','observer','microtask-after','promise-after','observer-microtask','observer-promise','timer'],calls:1,observer:'canonical-runtime-private-provider',record:'one-owned-class-attribute',receiver:'same-observer',recordArrayRealm:'node-main',assertion:'captured-failure'};
  const row={file,variant:'/'+file,resources:resources(file),windowHost:NODE_MAIN_EVIDENCE,outputSuppressed:true,assertionHost:proof(),executedProgram:entry.program,...(file===files[0]?{nodeObserver:observer}:{})};
  assert.equal(validWindowHost('npm',row),true);
  for(const key of ['variant','resources','windowHost','outputSuppressed','assertionHost','executedProgram'])assert.equal(validNodeMainEvidence({...row,[key]:undefined}),false,key);
  assert.equal(validNodeMainEvidence({...row,resources:{...row.resources,extra:'a'}}),false);
  assert.equal(validNodeMainEvidence({...row,executedProgram:[...entry.program,{kind:'inline',path:'extra',sha256:'a'}]}),false);
  assert.equal(validNodeMainEvidence({...row,assertionHost:{...row.assertionHost,registrationRoot:false}}),false);
  if(file===files[0])for(const key of Object.keys(observer))assert.equal(validNodeMainEvidence({...row,nodeObserver:{...observer,[key]:undefined}}),false,key);
 }
});
test('stock node files retain every original row in both modes',{skip:!root},()=>{
 for(const mode of ['chrome-158','spec'])for(const file of files){const row=execute(file,mode);assert.equal(row.outcome,undefined,row.reason);assert.equal(row.complete.status,0);assert.equal(checkedBatteryOutcome(row,'npm',file),'complete');assert.equal(row.results.length,NODE_SAME_REALM_SOURCES[file].count);assert.deepEqual(row.results.filter(x=>x.status!==0),[]);assert.equal(validWindowHost('npm',row),true);assert.deepEqual(row.executedProgram,NODE_SAME_REALM_SOURCES[file].program);}
});
test('actual node context rejects measured assertion, registration and provider swaps',{skip:!root},()=>{
 const dir=mkdtempSync(join(tmpdir(),'node-main-fault-'));try{
  const faults=[['equals',files[0]],['registration',files[1]],['realm',files[2]],['observer',files[0]],['dropped-helper',files[1]]];
  for(const mode of ['chrome-158','spec'])for(const[name,file]of faults){
   const preload=join(dir,name+'.mjs');
   writeFileSync(preload,`import vm from 'node:vm';const run=vm.runInThisContext;let changed=false,calls=0,witness=false;const fault=${JSON.stringify(name)},file=${JSON.stringify(file)};
vm.runInThisContext=function(code,options){
 if(!changed&&options?.filename===file&&fault!=='dropped-helper'){
  changed=true;
  if(fault==='equals'){const old=globalThis.assert_equals;globalThis.assert_equals=()=>{calls++};witness=globalThis.assert_equals!==old;}
  if(fault==='registration'){const old=globalThis.test;globalThis.test=(body,...args)=>{calls++;return old(()=>{},...args)};witness=globalThis.test!==old;}
  if(fault==='realm'){const old=globalThis.TypeError;const foreign=vm.runInNewContext('TypeError');globalThis.TypeError=foreign;witness=foreign!==old&&globalThis.TypeError===foreign;calls++;}
 }
 if(fault==='dropped-helper'&&options?.filename==='dom/nodes/pre-insertion-validation-notfound.js'){code='';changed=witness=true;calls++;}
 const result=Reflect.apply(run,this,[code,options]);
 if(fault==='observer'&&options?.filename===file){const old=globalThis.MutationObserver;globalThis.MutationObserver=class{};witness=globalThis.MutationObserver!==old;calls++;}
 return result;
};process.on('exit',()=>process.stderr.write('NODE_FAULT_WITNESS '+JSON.stringify({fault,changed,calls,witness})+'\\n'));`);
   const row=execute(file,mode,preload),capture=captured.at(-1),line=capture.stderr.split('\n').find(value=>value.startsWith('NODE_FAULT_WITNESS '));
   assert.ok(line,name+': missing witness');const witness=JSON.parse(line.slice('NODE_FAULT_WITNESS '.length));assert.equal(witness.changed,true,name);assert.equal(witness.witness,true,name);assert.ok(witness.calls>0,name);
   assert.equal(validWindowHost('npm',row),false,name);
   if(name==='dropped-helper'){assert.equal(row.outcome,'harness-error');assert.equal(row.reason,'same-realm subtest inventory mismatch');assert.ok(row.results.length>0&&row.results.length<NODE_SAME_REALM_SOURCES[file].count);}
   else {
    assert.equal(row.outcome,'unsupported',name);assert.equal(row.results.length,NODE_SAME_REALM_SOURCES[file].count,name);
    if(name==='realm')assert.match(row.reason,/runtime realm proof changed/);
    else if(name==='observer')assert.equal(row.reason,'Node classList observer bindings changed during fixture');
    else {assert.equal(row.reason,'Collection canonical assertion proof failed after fixture');if(name==='registration')assert.equal(row.assertionHost.registrationRoot,false);else assert.equal(row.assertionHost.observations.find(value=>value.name==='assert_equals').identityMatches,false);}
   }
  }
 }finally{rmSync(dir,{recursive:true,force:true})}
});
