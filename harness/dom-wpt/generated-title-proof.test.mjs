import {prepareNativeAssertionFixture as prepareBatteryReport,compareNativeAssertionFixture as compareBattery,oracleNativeAssertionFixture as failureOracle} from './test-support/native-assertion-unit-fixture.mjs';
import { chromeDeliveryFixture } from './test-support/chrome-delivery-fixture.mjs';
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import {readFileSync,writeFileSync,mkdtempSync,mkdirSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {TITLE_SOURCES,titleFor,validTitleResources,titleEvidence,consumeTitleSentinel} from './generated-title-proof.mjs';
import {validWindowHost} from './cohorts/npm-window-events.mjs';
import {provisionalHost} from './battery-plan.mjs';



import {WPT_REVISION} from './official-manifest.mjs';
const root=process.env.WPT_ROOT, probe=process.env.WPT_NATIVE_PROBE, hash=x=>createHash('sha256').update(x).digest('hex');
const resources=file=>Object.fromEntries([file,'resources/testharness.js','resources/testharnessreport.js'].map(x=>[x,hash(readFileSync(join(root,x)))]));
const worker=name=>fileURLToPath(new URL('./'+name,import.meta.url));
test('old results fail closed and only exact sentinel is accepted',()=>{
 for(const file of Object.keys(TITLE_SOURCES))for(const engine of ['npm','browserEnv']){assert.equal(validWindowHost(engine,{file}),false);assert.equal(validWindowHost(engine,{file,windowHost:titleEvidence(file),outputSuppressed:true}),true);assert.equal(provisionalHost(engine,{args:[file]}),'pinned-generated-title');assert.equal(validWindowHost(engine,{file,outputSuppressed:true,windowHost:{...titleEvidence(file),assertion:'missing'}}),false)}
 const row={name:'__wpt_title_sentinel__',status:1,message:'assert_equals: generated title assertion sentinel expected 2 but got 1'};for(const rows of [[],[{...row,status:0}],[row,row]])assert.equal(consumeTitleSentinel(rows,0),false);const rows=[row];assert.equal(consumeTitleSentinel(rows,0),true);assert.deepEqual(rows,[]);
});
for(const native of [false,true])test(`pinned real ${native?'native':'npm'} route delivers titles and keeps actual outcomes`,{skip:!root||(native&&!probe),timeout:60000},()=>{
 for(const file of Object.keys(TITLE_SOURCES)){
  const variant='/'+file.replace(/\.js$/,'.html'),res=resources(file);assert.equal(validTitleResources(file,res),true);
  const args=native?[root,file,variant,probe,JSON.stringify(res)]:[root,file,variant,JSON.stringify(res)];
  const run=spawnSync(process.execPath,[worker(native?'browser-env-generated.mjs':'nodes-generated-worker.mjs'),...args],{encoding:'utf8',timeout:25000});assert.equal(run.status,0,run.stderr);
  const data=JSON.parse(run.stdout);assert.equal(data.complete.status,0);assert.equal(data.results.length,1);assert.equal(data.results[0].name,titleFor(file));assert.deepEqual(data.windowHost,titleEvidence(file));assert.equal(data.outputSuppressed,true);
  assert.ok([0,1].includes(data.results[0].status));
  if(file.endsWith('Event-isTrusted.any.js'))assert.equal(data.results[0].status,0,'pinned Chrome and both real runtimes pass isTrusted');
  assert.equal(validTitleResources(file,{...res,[file]:'0'.repeat(64)}),false);
 }
});
test('real npm route refuses swallowed WPT assertions',{skip:!root,timeout:60000},()=>{
 const dir=mkdtempSync(join(tmpdir(),'generated-title-npm-'));try{const preload=join(dir,'poison.mjs');writeFileSync(preload,`import vm from 'node:vm';const old=vm.runInContext;vm.runInContext=function(code,ctx,opts){const value=Reflect.apply(old,this,[code,ctx,opts]);if(opts?.filename==='resources/testharness.js')Reflect.apply(old,this,['assert_equals=()=>{}',ctx]);return value};`);for(const file of Object.keys(TITLE_SOURCES)){const variant='/'+file.replace(/\.js$/,'.html');const run=spawnSync(process.execPath,['--import',preload,worker('nodes-generated-worker.mjs'),root,file,variant,JSON.stringify(resources(file))],{encoding:'utf8',timeout:25000});assert.equal(run.status,0,run.stderr);const data=JSON.parse(run.stdout);assert.equal(data.outcome,'unsupported');assert.match(data.reason,/sentinel failed/);assert.equal(data.windowHost,undefined)}}finally{rmSync(dir,{recursive:true,force:true})}
});
test('native generated probe rejects swallowed WPT assertion',{skip:!root||!probe,timeout:60000},()=>{
 const dir=mkdtempSync(join(tmpdir(),'generated-title-native-'));try{const wrap=join(dir,'probe.cjs');writeFileSync(wrap,`#!/usr/bin/env node\nconst fs=require('node:fs'),cp=require('node:child_process');const path=process.argv[2];let s=fs.readFileSync(path,'utf8');const needle='      if(i===0){';if(s.split(needle).length!==2)process.exit(91);s=s.replace(needle,'assert_equals=()=>{};\\n'+needle);fs.writeFileSync(path,s);const r=cp.spawnSync(${JSON.stringify(probe)},[path],{encoding:'utf8'});process.stdout.write(r.stdout);process.stderr.write(r.stderr);process.exit(r.status??92);`,{mode:0o755});for(const file of Object.keys(TITLE_SOURCES)){const variant='/'+file.replace(/\.js$/,'.html');const run=spawnSync(process.execPath,[worker('browser-env-generated.mjs'),root,file,variant,wrap,JSON.stringify(resources(file))],{encoding:'utf8',timeout:25000});assert.ok(run.status!==0 || JSON.parse(run.stdout).outcome==='harness-error',run.stdout);assert.ok(!run.stdout.includes('pinned-generated-title'));}}finally{rmSync(dir,{recursive:true,force:true})}
});

test('old reports fail comparator and oracle; evidence remains provisional',()=>{
 for(const file of Object.keys(TITLE_SOURCES))for(const engine of ['npm','browserEnv']){
  const variant='/'+file.replace(/\.js$/,'.html'), resources={[file]:'a'.repeat(64),'resources/testharness.js':'b'.repeat(64)}, row={source:file,url:variant,type:'testharness'};
  const result={file,variant,type:'testharness',outcome:'complete',complete:{status:0},resources,results:[{name:titleFor(file),status:1,message:'real failure'}]};
  const make=(engine,r)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},totals:{fail:1},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},reports:[engine==='chrome'?chromeDeliveryFixture(r):r]});
  const chrome=make('chrome',{...result,browserVersion:'158.0.8127.88',results:[{name:titleFor(file),status:0}]});
  const old=prepareBatteryReport(result,engine,row,resources);assert.equal(old.outcome,'harness-error');assert.equal(old.results[0].message,'real failure');assert.equal(compareBattery(make(engine,result),chrome).variants[0].outcome,'uncomparable');assert.match(failureOracle(make(engine,result),chrome).failures[0].attribution,/evidence-missing/);
  const proof={...result,windowHost:titleEvidence(file),outputSuppressed:true};const compared=compareBattery(make(engine,proof),chrome);assert.equal(compared.variants[0].outcome,'compared');assert.equal(compared.subtests[0].outcome,'window-host-needs-confirmation');assert.equal(failureOracle(make(engine,proof),chrome).failures[0].attribution,'window-host-needs-confirmation');
 }
});

test('workers reject changed pinned source and harness resources',{skip:!root||!probe,timeout:30000},()=>{
 const dir=mkdtempSync(join(tmpdir(),'generated-title-drift-'));try{for(const file of Object.keys(TITLE_SOURCES)){
  const names=[file,'resources/testharness.js','resources/testharnessreport.js'],original=Object.fromEntries(names.map(name=>[name,readFileSync(join(root,name))]));
  for(const name of names){mkdirSync(dirname(join(dir,name)),{recursive:true});writeFileSync(join(dir,name),original[name]);}
  for(const changed of names){writeFileSync(join(dir,changed),Buffer.concat([original[changed],Buffer.from(' ')]));const map=Object.fromEntries(names.map(name=>[name,hash(readFileSync(join(dir,name)))])), variant='/'+file.replace(/\.js$/,'.html');
   for(const [w,args] of [['nodes-generated-worker.mjs',[dir,file,variant,JSON.stringify(map)]],['browser-env-generated.mjs',[dir,file,variant,probe,JSON.stringify(map)]]]) {const run=spawnSync(process.execPath,[worker(w),...args],{encoding:'utf8',timeout:5000});assert.equal(run.status,0,run.stderr);const data=JSON.parse(run.stdout);assert.equal(data.outcome,'unsupported');assert.deepEqual(data.results,[]);}
   writeFileSync(join(dir,changed),original[changed]);
  }
 }}finally{rmSync(dir,{recursive:true,force:true})}
});
