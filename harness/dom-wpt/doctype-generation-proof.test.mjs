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
import {DOCTYPE_GENERATION_SOURCE as file,DOCTYPE_PROOF_MODEL,DOCTYPE_PROOF_EVIDENCE,validDoctypeResources,guardDoctypeScript,consumeDoctypeSentinel} from './doctype-generation-proof.mjs';
import {makeDocumentProbe,NODE_DOCUMENT_CASES} from './nodes-document-worker.mjs';
import {validWindowHost} from './cohorts/npm-window-events.mjs';




import {provisionalHost,readCohorts,plan} from './battery-plan.mjs';
import {dispatch} from './dispatch.mjs';
import {loadOfficialManifest,WPT_REVISION} from './official-manifest.mjs';
const names=[file,'resources/testharness.js','resources/testharnessreport.js'],hash=x=>createHash('sha256').update(x).digest('hex');
test('guard rejects changed shape and only consumes exact WPT failure',()=>{
 assert.throws(()=>guardDoctypeScript('other'),/generator shape/);
 const row={name:'__wpt_doctype_sentinel__',status:1,message:'assert_equals: doctype assertion sentinel expected 2 but got 1'};
 const rows=[{name:'prior',status:1},row];assert.equal(consumeDoctypeSentinel(rows,1),true);assert.deepEqual(rows,[{name:'prior',status:1}]);
 for(const x of [[],[{...row,status:0}],[{...row,message:'wrong'}],[row,row]])assert.equal(consumeDoctypeSentinel([...x],0),false);
 assert.equal(validDoctypeResources({}),false);
});
test('old reports fail closed; guarded proof remains provisional',()=>{
 const variant='/'+file,row={source:file,url:variant,type:'testharness'},resources={[file]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)};
 const results=[{name:'pass',status:0},{name:'fail',status:1,message:'existing failure'}], item={file,variant,type:'testharness',outcome:'complete',complete:{status:0},resources,results};
 const make=(engine,r)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},totals:{fail:1},reports:[engine==='chrome'?chromeDeliveryFixture(r):r]});
 const chrome=make('chrome',{...item,browserVersion:'158.0.8127.88',results:results.map(x=>({...x,status:0}))});
 for(const engine of ['npm','browserEnv']){
  const battery=make(engine,item);assert.equal(validWindowHost(engine,item),false);const prepared=prepareBatteryReport(item,engine,row,resources);assert.equal(prepared.outcome,'harness-error');assert.deepEqual(prepared.results,results);assert.equal(compareBattery(battery,chrome).variants[0].outcome,'uncomparable');assert.match(failureOracle(battery,chrome).failures[0].attribution,/evidence-missing/);
  const wanted=new Map(['npm','browserEnv','chrome'].map(e=>[`${e}\0${file}\0${variant}`,resources]));const uncovered=applyRuntimeReports({records:[]},[row],{npm:make('npm',item),browserEnv:make('browserEnv',item),chrome},wanted);assert.equal(uncovered.records.find(x=>x.engine===engine).category,'runtime-unverified');
  const proof={...item,windowHost:DOCTYPE_PROOF_EVIDENCE,outputSuppressed:true};assert.equal(validWindowHost(engine,proof),true);assert.equal(provisionalHost(engine,{args:[file]}),'guarded-doctype-generation');const totals=summarizeBatteryReports([row],[prepareBatteryReport(proof,engine,row,resources)],engine);assert.equal(totals.pass,0);assert.equal(totals.fail,0);assert.equal(totals.windowHostPass,1);assert.equal(totals.windowHostFail,1);const compared=compareBattery(make(engine,proof),chrome);assert.equal(compared.variants[0].outcome,'compared');assert.ok(compared.subtests.every(x=>x.outcome==='window-host-needs-confirmation'));assert.equal(failureOracle(make(engine,proof),chrome).failures[0].attribution,'window-host-needs-confirmation');for(const key of Object.keys(DOCTYPE_PROOF_EVIDENCE)){const bad={...DOCTYPE_PROOF_EVIDENCE};delete bad[key];assert.equal(validWindowHost(engine,{...proof,windowHost:bad}),false)}
 }
 assert.equal(validWindowHost('chrome',chrome.reports[0]),true);
});
test('npm route catches skipped generation and swallowed assertions',{skip:!process.env.WPT_ROOT,timeout:30000},()=>{
 const root=process.env.WPT_ROOT,dir=mkdtempSync(join(tmpdir(),'wpt-doctype-npm-')),worker=fileURLToPath(new URL('./nodes-npm-authored-worker.mjs',import.meta.url));const resources=Object.fromEntries(names.map(name=>[name,hash(readFileSync(join(root,name)))]));assert.equal(validDoctypeResources(resources),true);
 try {for(const [mode,patch] of [
 ['healthy',''],
 ['skip',`import vm from 'node:vm';const old=vm.runInContext;vm.runInContext=function(code,ctx,opts){const value=Reflect.apply(old,this,[code,ctx,opts]);if(opts?.filename==='resources/testharness.js')Reflect.apply(old,this,['{const old=Array.prototype.forEach;Array.prototype.forEach=function(cb){if(this.length===81)return;return Reflect.apply(old,this,arguments)}}',ctx]);return value};`],
 ['badfeature',`import vm from 'node:vm';const old=vm.runInContext;vm.runInContext=function(code,ctx,opts){const value=Reflect.apply(old,this,[code,ctx,opts]);if(opts?.filename==='resources/testharness.js')Reflect.apply(old,this,['DOMImplementation.prototype.createDocumentType=function(){throw Error("broken doctype")}',ctx]);return value};`],
 ['swallow',`import vm from 'node:vm';const old=vm.runInContext;vm.runInContext=function(code,ctx,opts){const value=Reflect.apply(old,this,[code,ctx,opts]);if(opts?.filename==='resources/testharness.js')Reflect.apply(old,this,['assert_equals=()=>{}',ctx]);return value};`],
 ]){const preload=join(dir,mode+'.mjs');writeFileSync(preload,patch);const run=spawnSync(process.execPath,['--import',preload,worker,root,file,JSON.stringify(resources)],{encoding:'utf8',timeout:8000});assert.equal(run.status,0,run.stderr);const result=JSON.parse(run.stdout);if(mode==='healthy'){assert.equal(result.complete.status,0);assert.equal(result.windowHost.model,DOCTYPE_PROOF_MODEL);assert.equal(result.results.length,82);}else if(mode==='skip'){assert.equal(result.outcome,'harness-error');assert.equal(result.reason,'createDocumentType generated subtest count mismatch');assert.equal(result.results.length,1);assert.equal(result.results[0].status,1);assert.match(result.results[0].message,/doctype generation count guard/);}else if(mode==='badfeature'){assert.equal(result.complete.status,0);assert.equal(result.results.length,82);assert.equal(result.results.filter(x=>x.status===1).length,81);assert.equal(result.windowHost.model,DOCTYPE_PROOF_MODEL);}else{assert.equal(result.outcome,'harness-error');assert.equal(result.reason,'createDocumentType assertion sentinel failed');assert.equal(result.results.length,82);}}
 }finally{rmSync(dir,{recursive:true,force:true})}
});
test('native real harness catches skipped generation and swallowed assertions',{skip:!process.env.WPT_ROOT || !process.env.WPT_NATIVE_DOCUMENT_PROBE,timeout:30000},()=>{
 const root=process.env.WPT_ROOT,html=readFileSync(join(root,file),'utf8'),harness=readFileSync(join(root,names[1]),'utf8'),dir=mkdtempSync(join(tmpdir(),'wpt-doctype-native-'));const scripts=[...html.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi)].filter(x=>!x[1].includes('src')).map(x=>guardDoctypeScript(x[2]));assert.equal(scripts.length,1);
 try {const doc=join(dir,'fixture.html');writeFileSync(doc,html);for(const [mode,patch] of [ ['healthy',''], ['skip',`{const old=Array.prototype.forEach;Array.prototype.forEach=function(cb){if(this.length===81)return;return Reflect.apply(old,this,arguments)}}`], ['badfeature','DOMImplementation.prototype.createDocumentType=function(){throw Error("broken doctype")}'], ['swallow','assert_equals=()=>{};'] ]){const probe=join(dir,mode+'.js');writeFileSync(probe,makeDocumentProbe([harness,patch,...scripts],false,0,false,false,false,false,false,false,false,false,false,true));const run=spawnSync(process.env.WPT_NATIVE_DOCUMENT_PROBE,[probe,doc],{encoding:'utf8',timeout:8000});assert.equal(run.status,0,run.stderr);const result=JSON.parse(run.stdout);const observed=result.outcome==='harness-error'?result.partialResults:result.results;if(result.outcome==='harness-error')assert.deepEqual(result.results,[]);if(mode==='healthy'){assert.equal(result.complete.status,0);assert.equal(observed.length,82);}else if(mode==='skip'){assert.equal(result.outcome,'harness-error');assert.equal(result.reason,'createDocumentType generated subtest count mismatch');assert.equal(observed.length,1);assert.equal(observed[0].status,1);assert.match(observed[0].message,/doctype generation count guard/);}else if(mode==='badfeature'){assert.equal(result.complete.status,0);assert.equal(observed.length,82);assert.equal(observed.filter(x=>x.status===1).length,81);}else{assert.equal(result.outcome,'harness-error');assert.equal(result.reason,'createDocumentType assertion sentinel failed');assert.equal(observed.length,82);}}
 }finally{rmSync(dir,{recursive:true,force:true})}
});
test('both workers reject changed fixture or harness',{skip:!process.env.WPT_ROOT,timeout:15000},()=>{
 const root=mkdtempSync(join(tmpdir(),'wpt-doctype-pin-')),original={};try {for(const name of names){const bytes=readFileSync(join(process.env.WPT_ROOT,name));original[name]=bytes;mkdirSync(dirname(join(root,name)),{recursive:true});writeFileSync(join(root,name),bytes)}for(const name of names){writeFileSync(join(root,name),Buffer.concat([original[name],Buffer.from(' ')]));const resources=Object.fromEntries(names.map(n=>[n,hash(readFileSync(join(root,n)))]));for(const [worker,args] of [['nodes-npm-authored-worker.mjs',[root,file,JSON.stringify(resources)]],['nodes-document-worker.mjs',[root,file,'/unused',JSON.stringify(resources)]]]){const run=spawnSync(process.execPath,[fileURLToPath(new URL('./'+worker,import.meta.url)),...args],{encoding:'utf8',timeout:5000});assert.equal(run.status,0,run.stderr);const result=JSON.parse(run.stdout);assert.equal(result.outcome,'unsupported');assert.deepEqual(result.results,[])}writeFileSync(join(root,name),original[name]);}}finally{rmSync(root,{recursive:true,force:true})}
});
test('actual native document worker emits proof only on exact successful route',{skip:!process.env.WPT_ROOT || !process.env.WPT_NATIVE_DOCUMENT_PROBE,timeout:15000},()=>{
 const resources=Object.fromEntries(names.map(name=>[name,hash(readFileSync(join(process.env.WPT_ROOT,name)))]));const run=spawnSync(process.execPath,[fileURLToPath(new URL('./nodes-document-worker.mjs',import.meta.url)),process.env.WPT_ROOT,file,process.env.WPT_NATIVE_DOCUMENT_PROBE,JSON.stringify(resources)],{encoding:'utf8',timeout:12000});assert.equal(run.status,0,run.stderr);const result=JSON.parse(run.stdout);assert.equal(result.complete.status,0);assert.equal(result.results.length,82);assert.deepEqual(result.windowHost,DOCTYPE_PROOF_EVIDENCE);assert.equal(result.outputSuppressed,true);
});
test('planner routes exact fixture for both local engines and Chrome',{skip:!process.env.WPT_ROOT},async()=>{
 const rows=plan(loadOfficialManifest(new URL('./official-dom-manifest.json',import.meta.url).pathname,process.env.WPT_ROOT),await readCohorts(new URL('./cohorts',import.meta.url).pathname));const row=rows.find(x=>x.source===file&&x.url==='/'+file);assert.ok(row);assert.deepEqual(row.support,{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'});const tools={chrome:'configured',playwright:'configured',probe:'configured',documentProbe:'configured'};for(const engine of ['npm','browserEnv']){const route=dispatch(row,engine,tools,NODE_DOCUMENT_CASES);assert.ok(route);assert.equal(provisionalHost(engine,route),'guarded-doctype-generation')}assert.ok(dispatch(row,'chrome',tools,NODE_DOCUMENT_CASES));
});

test('actual native worker refuses skipped generation and preserves failed outer row',{skip:!process.env.WPT_ROOT || !process.env.WPT_NATIVE_DOCUMENT_PROBE,timeout:15000},()=>{
 const dir=mkdtempSync(join(tmpdir(),'wpt-doctype-route-'));
 try {
  const wrapper=join(dir,'probe.cjs'), real=process.env.WPT_NATIVE_DOCUMENT_PROBE;
  const patch=`{const old=Array.prototype.forEach;Array.prototype.forEach=function(cb){if(this.length===81)return;return Reflect.apply(old,this,arguments)}}`;
  writeFileSync(wrapper,`#!/usr/bin/env node\nconst fs=require('node:fs'),cp=require('node:child_process');const [probe,doc]=process.argv.slice(2);let source=fs.readFileSync(probe,'utf8');const needle='      if(i===0){';if(source.split(needle).length!==2)process.exit(91);source=source.replace(needle,${JSON.stringify(patch)}+'\\n'+needle);fs.writeFileSync(probe,source);const r=cp.spawnSync(${JSON.stringify(real)},[probe,doc],{encoding:'utf8'});process.stdout.write(r.stdout);process.stderr.write(r.stderr);process.exit(r.status??92);`,{mode:0o755});
  const resources=Object.fromEntries(names.map(name=>[name,hash(readFileSync(join(process.env.WPT_ROOT,name)))]));
  const run=spawnSync(process.execPath,[fileURLToPath(new URL('./nodes-document-worker.mjs',import.meta.url)),process.env.WPT_ROOT,file,wrapper,JSON.stringify(resources)],{encoding:'utf8',timeout:12000});
  assert.equal(run.status,0,run.stderr);const result=JSON.parse(run.stdout);const observed=result.outcome==='harness-error'?result.partialResults:result.results;if(result.outcome==='harness-error')assert.deepEqual(result.results,[]);assert.equal(result.outcome,'harness-error');assert.equal(result.reason,'createDocumentType generated subtest count mismatch');assert.equal(observed.length,1);assert.equal(observed[0].status,1);assert.match(observed[0].message,/doctype generation count guard/);assert.equal(result.windowHost,undefined);
 } finally {rmSync(dir,{recursive:true,force:true})}
});
