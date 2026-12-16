import {prepareNativeAssertionFixture as prepareBatteryReport,summarizeNativeAssertionFixture as summarizeBatteryReports,compareNativeAssertionFixture as compareBattery,oracleNativeAssertionFixture as failureOracle,applyNativeAssertionFixture as applyRuntimeReports} from './test-support/native-assertion-unit-fixture.mjs';
import { chromeDeliveryFixture } from './test-support/chrome-delivery-fixture.mjs';
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import {mkdtempSync,mkdirSync,readFileSync,rmSync,writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {dirname,join} from 'node:path';
import {fileURLToPath,pathToFileURL} from 'node:url';
import {CREATEDOC_GENERATION_SOURCE as file,CREATEDOC_PROOF_MODEL,CREATEDOC_PROOF_EVIDENCE,validCreatedocResources,guardCreatedocScript,consumeCreatedocSentinel} from './createdocument-generation-proof.mjs';
import {makeDocumentProbe,NODE_DOCUMENT_CASES} from './nodes-document-worker.mjs';
import {validWindowHost} from './cohorts/npm-window-events.mjs';




import {provisionalHost,readCohorts,plan} from './battery-plan.mjs';
import {dispatch} from './dispatch.mjs';
import {loadOfficialManifest,WPT_REVISION} from './official-manifest.mjs';
const names=[file,'dom/nodes/Document-createElementNS.js','resources/testharness.js','resources/testharnessreport.js'],hash=x=>createHash('sha256').update(x).digest('hex');
test('guard rejects changed shape and only consumes exact WPT failure',()=>{
 assert.throws(()=>guardCreatedocScript('other'),/generator shape/);
 const row={name:'__wpt_createdoc_sentinel__',status:1,message:'assert_equals: createDocument assertion sentinel expected 2 but got 1'};
 const rows=[{name:'prior',status:1},row];assert.equal(consumeCreatedocSentinel(rows,1),true);assert.deepEqual(rows,[{name:'prior',status:1}]);
 for(const x of [[],[{...row,status:0}],[{...row,message:'wrong'}],[row,row]])assert.equal(consumeCreatedocSentinel([...x],0),false);
 assert.equal(validCreatedocResources({}),false);
});
test('old reports fail closed; guarded proof remains provisional',()=>{
 const variant='/'+file,row={source:file,url:variant,type:'testharness'},resources={[file]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};
 const results=[{name:'pass',status:0},{name:'fail',status:1,message:'existing failure'}], item={file,variant,type:'testharness',classicHost:{model:'preparsed-document-output-suppressed'},outcome:'complete',complete:{status:0},resources,results};
 const make=(engine,r)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},totals:{fail:1},reports:[engine==='chrome'?chromeDeliveryFixture(r):r]});
 const chrome=make('chrome',{...item,browserVersion:'158.0.8127.88',results:results.map(x=>({...x,status:0}))});
 for(const engine of ['npm','browserEnv']){
  const battery=make(engine,item);assert.equal(validWindowHost(engine,item),false);const prepared=prepareBatteryReport(item,engine,row,resources);assert.equal(prepared.outcome,'harness-error');assert.deepEqual(prepared.results,results);assert.equal(compareBattery(battery,chrome).variants[0].outcome,'uncomparable');assert.match(failureOracle(battery,chrome).failures[0].attribution,/evidence-missing/);
  const wanted=new Map(['npm','browserEnv','chrome'].map(e=>[`${e}\0${file}\0${variant}`,resources]));const uncovered=applyRuntimeReports({records:[]},[row],{npm:make('npm',item),browserEnv:make('browserEnv',item),chrome},wanted);assert.equal(uncovered.records.find(x=>x.engine===engine).category,'runtime-unverified');
  const proof={...item,windowHost:CREATEDOC_PROOF_EVIDENCE,outputSuppressed:true};assert.equal(validWindowHost(engine,proof),true);assert.equal(provisionalHost(engine,{args:[file]}),'guarded-createdocument-generation');const totals=summarizeBatteryReports([row],[prepareBatteryReport(proof,engine,row,resources)],engine);assert.equal(totals.pass,0);assert.equal(totals.fail,0);assert.equal(totals.windowHostPass,1);assert.equal(totals.windowHostFail,1);const compared=compareBattery(make(engine,proof),chrome);assert.equal(compared.variants[0].outcome,'compared');assert.ok(compared.subtests.every(x=>x.outcome==='window-host-needs-confirmation'));assert.equal(failureOracle(make(engine,proof),chrome).failures[0].attribution,'window-host-needs-confirmation');for(const key of Object.keys(CREATEDOC_PROOF_EVIDENCE)){const bad={...CREATEDOC_PROOF_EVIDENCE};delete bad[key];assert.equal(validWindowHost(engine,{...proof,windowHost:bad}),false)}
 }
 assert.equal(validWindowHost('chrome',chrome.reports[0]),true);
});
test('npm Node-main route catches live skipped generation and swallowed assertions in both policies',{skip:!process.env.WPT_ROOT,timeout:30000},()=>{
 const root=process.env.WPT_ROOT,dir=mkdtempSync(join(tmpdir(),'wpt-createdoc-live-')),worker=fileURLToPath(new URL('./nodes-npm-authored-worker.mjs',import.meta.url));
 const resources=Object.fromEntries(names.map(name=>[name,hash(readFileSync(join(root,name)))]));assert.equal(validCreatedocResources(resources),true);
 try {for(const profile of ['chrome-158','spec'])for(const mode of ['healthy','wrong-vm-hook','skip','swallow']){
  const receipt=join(dir,profile+'-'+mode+'.json'),preload=join(dir,profile+'-'+mode+'.mjs');
  const patch=`import vm from 'node:vm';import{writeFileSync}from'node:fs';import{createHash}from'node:crypto';
   const mode=${JSON.stringify(mode)},facts={nodeHarness:0,vmHarness:0,mutations:0,skippedArrays:0,swallowedAssertions:0,piReplacement:null,executed:[]};
   for(const name of ['runInThisContext','runInContext']){
    const original=vm[name];vm[name]=function(code,...args){
     const options=name==='runInContext'?args[1]:args[0],harness=options?.filename==='resources/testharness.js';
     if(harness)facts[name==='runInThisContext'?'nodeHarness':'vmHarness']++;
     if(options?.filename===${JSON.stringify(file)})facts.executed.push(createHash('sha256').update(code).digest('hex'));
     const value=Reflect.apply(original,this,[code,...args]);
     if(harness&&name==='runInThisContext'){try{document.createProcessingInstruction('\\ufffd','');facts.piReplacement=true}catch{facts.piReplacement=false}}
     if(harness&&name===(mode==='wrong-vm-hook'?'runInContext':'runInThisContext')&&mode!=='healthy'){
      facts.mutations++;
      if(mode==='swallow')globalThis.assert_equals=()=>{facts.swallowedAssertions++};
      else{const each=Array.prototype.forEach;Array.prototype.forEach=function(callback,...values){if(this.length===214){facts.skippedArrays++;return;}return Reflect.apply(each,this,[callback,...values]);};}
     }
     return value;
    };
   }
   process.once('exit',()=>writeFileSync(${JSON.stringify(receipt)},JSON.stringify(facts)));`;
  writeFileSync(preload,patch);const run=spawnSync(process.execPath,['--import',preload,worker,root,file,JSON.stringify(resources)],{encoding:'utf8',timeout:8000,env:{...process.env,TURBO_DOM_WPT_CONFORMANCE:profile}});assert.equal(run.status,0,run.stderr);
  const result=JSON.parse(run.stdout),facts=JSON.parse(readFileSync(receipt,'utf8'));assert.equal(facts.nodeHarness,1);assert.equal(facts.vmHarness,0);assert.equal(facts.piReplacement,profile==='spec');assert.deepEqual(facts.executed,['53d0a169221b59087b65c44ed3df9229a387046a739a842fd7f279bf09da00c7']);assert.deepEqual(result.resources,resources);
  if(mode==='healthy'||mode==='wrong-vm-hook'){assert.equal(facts.mutations,0);assert.equal(result.complete.status,0);assert.equal(result.windowHost.model,CREATEDOC_PROOF_MODEL);assert.equal(result.results.length,434);}
  if(mode==='skip'){assert.equal(facts.mutations,1);assert.ok(facts.skippedArrays>0);assert.equal(result.outcome,'harness-error');assert.equal(result.reason,'createDocument generated subtest count mismatch');assert.equal(result.results.length,2);assert.ok(result.results.some(row=>row.status===1&&/createDocument generation count guard/.test(row.message)));}
  if(mode==='swallow'){assert.equal(facts.mutations,1);assert.ok(facts.swallowedAssertions>0);assert.equal(result.outcome,'harness-error');assert.equal(result.reason,'createDocument assertion sentinel failed');assert.equal(result.results.length,434);}
  console.log('live-createdoc-control',JSON.stringify({profile,mode,facts,outcome:result.outcome??'complete',rows:result.results.length,reason:result.reason??null}));
 }}finally{rmSync(dir,{recursive:true,force:true});}
});
test('native real harness catches skipped generation and swallowed assertions',{skip:!process.env.WPT_ROOT || !process.env.WPT_NATIVE_DOCUMENT_PROBE,timeout:30000},()=>{
 const root=process.env.WPT_ROOT,html=readFileSync(join(root,file),'utf8'),harness=readFileSync(join(root,names[2]),'utf8'),helper=readFileSync(join(root,names[1]),'utf8'),dir=mkdtempSync(join(tmpdir(),'wpt-doctype-native-'));const scripts=[...html.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi)].filter(x=>!x[1].includes('src')).map(x=>guardCreatedocScript(x[2]));assert.equal(scripts.length,1);
 try {const doc=join(dir,'fixture.html');writeFileSync(doc,html);for(const [mode,patch] of [ ['healthy',''], ['skip',`{const old=Array.prototype.forEach;Array.prototype.forEach=function(cb){if(this.length===214)return;return Reflect.apply(old,this,arguments)}}`], ['swallow','assert_equals=()=>{};'] ]){const probe=join(dir,mode+'.js');writeFileSync(probe,makeDocumentProbe([harness,helper,patch,...scripts],false,0,false,false,false,false,false,false,false,false,false,false,true));const run=spawnSync(process.env.WPT_NATIVE_DOCUMENT_PROBE,[probe,doc],{encoding:'utf8',timeout:8000});assert.equal(run.status,0,run.stderr);const result=JSON.parse(run.stdout);const observed=result.outcome==='harness-error'?result.partialResults:result.results;if(result.outcome==='harness-error')assert.deepEqual(result.results,[]);if(mode==='healthy'){assert.equal(result.complete.status,0);assert.equal(observed.length,434);}else if(mode==='skip'){assert.equal(result.outcome,'harness-error');assert.equal(result.reason,'createDocument generated subtest count mismatch');assert.equal(observed.length,2);assert.ok(observed.some(row=>row.status===1&&/createDocument generation count guard/.test(row.message)));}else{assert.equal(result.outcome,'harness-error');assert.equal(result.reason,'createDocument assertion sentinel failed');assert.equal(observed.length,434);}}
 }finally{rmSync(dir,{recursive:true,force:true})}
});
test('both workers reject changed fixture or harness',{skip:!process.env.WPT_ROOT,timeout:15000},()=>{
 const root=mkdtempSync(join(tmpdir(),'wpt-doctype-pin-')),original={};try {for(const name of names){const bytes=readFileSync(join(process.env.WPT_ROOT,name));original[name]=bytes;mkdirSync(dirname(join(root,name)),{recursive:true});writeFileSync(join(root,name),bytes)}for(const name of names){writeFileSync(join(root,name),Buffer.concat([original[name],Buffer.from(' ')]));const resources=Object.fromEntries(names.map(n=>[n,hash(readFileSync(join(root,n)))]));for(const [worker,args] of [['nodes-npm-authored-worker.mjs',[root,file,JSON.stringify(resources)]],['nodes-document-worker.mjs',[root,file,'/unused',JSON.stringify(resources)]]]){const run=spawnSync(process.execPath,[fileURLToPath(new URL('./'+worker,import.meta.url)),...args],{encoding:'utf8',timeout:5000});assert.equal(run.status,0,run.stderr);const result=JSON.parse(run.stdout);assert.equal(result.outcome,'unsupported');assert.deepEqual(result.results,[])}writeFileSync(join(root,name),original[name]);}}finally{rmSync(root,{recursive:true,force:true})}
});
test('actual native document worker emits proof only on exact successful route',{skip:!process.env.WPT_ROOT || !process.env.WPT_NATIVE_DOCUMENT_PROBE,timeout:15000},()=>{
 const resources=Object.fromEntries(names.map(name=>[name,hash(readFileSync(join(process.env.WPT_ROOT,name)))]));const run=spawnSync(process.execPath,[fileURLToPath(new URL('./nodes-document-worker.mjs',import.meta.url)),process.env.WPT_ROOT,file,process.env.WPT_NATIVE_DOCUMENT_PROBE,JSON.stringify(resources)],{encoding:'utf8',timeout:12000});assert.equal(run.status,0,run.stderr);const result=JSON.parse(run.stdout);assert.equal(result.complete.status,0);assert.equal(result.results.length,434);assert.deepEqual(result.windowHost,CREATEDOC_PROOF_EVIDENCE);assert.equal(result.outputSuppressed,true);
});
test('planner routes exact fixture for both local engines and Chrome',{skip:!process.env.WPT_ROOT},async()=>{
 const rows=plan(loadOfficialManifest(new URL('./official-dom-manifest.json',import.meta.url).pathname,process.env.WPT_ROOT),await readCohorts(new URL('./cohorts',import.meta.url).pathname));const row=rows.find(x=>x.source===file&&x.url==='/'+file);assert.ok(row);assert.deepEqual(row.support,{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'});const tools={chrome:'configured',playwright:'configured',probe:'configured',documentProbe:'configured'};for(const engine of ['npm','browserEnv']){const route=dispatch(row,engine,tools,NODE_DOCUMENT_CASES);assert.ok(route);assert.equal(provisionalHost(engine,route),'guarded-createdocument-generation')}assert.ok(dispatch(row,'chrome',tools,NODE_DOCUMENT_CASES));
});

test('actual native worker refuses skipped generation and preserves failed outer row',{skip:!process.env.WPT_ROOT || !process.env.WPT_NATIVE_DOCUMENT_PROBE,timeout:15000},()=>{
 const dir=mkdtempSync(join(tmpdir(),'wpt-doctype-route-'));
 try {
  const wrapper=join(dir,'probe.cjs'), real=process.env.WPT_NATIVE_DOCUMENT_PROBE;
  const patch=`{const old=Array.prototype.forEach;Array.prototype.forEach=function(cb){if(this.length===214)return;return Reflect.apply(old,this,arguments)}}`;
  writeFileSync(wrapper,`#!/usr/bin/env node\nconst fs=require('node:fs'),cp=require('node:child_process');const [probe,doc]=process.argv.slice(2);let source=fs.readFileSync(probe,'utf8');const needle='      if(i===0){';if(source.split(needle).length!==2)process.exit(91);source=source.replace(needle,${JSON.stringify(patch)}+'\\n'+needle);fs.writeFileSync(probe,source);const r=cp.spawnSync(${JSON.stringify(real)},[probe,doc],{encoding:'utf8'});process.stdout.write(r.stdout);process.stderr.write(r.stderr);process.exit(r.status??92);`,{mode:0o755});
  const resources=Object.fromEntries(names.map(name=>[name,hash(readFileSync(join(process.env.WPT_ROOT,name)))]));
  const run=spawnSync(process.execPath,[fileURLToPath(new URL('./nodes-document-worker.mjs',import.meta.url)),process.env.WPT_ROOT,file,wrapper,JSON.stringify(resources)],{encoding:'utf8',timeout:12000});
  assert.equal(run.status,0,run.stderr);const result=JSON.parse(run.stdout);const observed=result.outcome==='harness-error'?result.partialResults:result.results;if(result.outcome==='harness-error')assert.deepEqual(result.results,[]);assert.equal(result.outcome,'harness-error');assert.equal(result.reason,'createDocument generated subtest count mismatch');assert.equal(observed.length,2);assert.ok(observed.some(row=>row.status===1&&/createDocument generation count guard/.test(row.message)));assert.equal(result.windowHost,undefined);
 } finally {rmSync(dir,{recursive:true,force:true})}
});
