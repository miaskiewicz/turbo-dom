import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import {mkdtempSync,mkdirSync,readFileSync,rmSync,writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {batteryOutcome,prepareBatteryReport,summarizeBatteryReports} from './battery-run.mjs';
import {resultOutcome} from './result-status.mjs';

test('authored worker preserves reported failures through top-level throw and timeout',{skip:!process.env.WPT_ROOT,timeout:30000},()=>{
 const root=mkdtempSync(join(tmpdir(),'wpt-authored-failure-'));
 const file='dom/nodes/synthetic.html',names=[file,'resources/testharness.js','resources/testharnessreport.js'];
 const worker=fileURLToPath(new URL('./worker.mjs',import.meta.url));
 try {
  for(const name of names.slice(1)){mkdirSync(dirname(join(root,name)),{recursive:true});writeFileSync(join(root,name),readFileSync(join(process.env.WPT_ROOT,name)))}
  mkdirSync(dirname(join(root,file)),{recursive:true});
  for(const [kind,tail] of [['throw',"throw new Error('fixture crash')"],['done-throw',"done();dispatchEvent(new Event('load'));throw new Error('late crash')"],['timeout','while(true){}'],['pending',''],['load-throw',"document.defaultView.dispatchEvent=()=>{throw new Error('broken load')}"]]){
   const source=`<!doctype html><script src="/resources/testharness.js"></script><script src="/resources/testharnessreport.js"></script><script>setup({explicit_done:true});test(()=>assert_true(false),'observed failure');${tail}</script>`;
   writeFileSync(join(root,file),source);
   const expected=Object.fromEntries(names.map(name=>[name,createHash('sha256').update(readFileSync(join(root,name))).digest('hex')]));
   const run=spawnSync(process.execPath,[worker,root,file,JSON.stringify(expected)],{encoding:'utf8',timeout:12000});assert.equal(run.status,0,run.stderr);
   const result=JSON.parse(run.stdout);assert.equal(result.outcome,['timeout','pending'].includes(kind)?'timeout':'harness-error');assert.equal(result.results.length,1);assert.equal(result.results[0].name,'observed failure');assert.equal(result.results[0].status,1);
   const row={source:file,url:'/'+file,type:'testharness'};const report=prepareBatteryReport(result,'npm',row,expected,true);
   assert.equal(report.outcome,result.outcome);assert.equal(report.results[0].status,1);assert.equal(summarizeBatteryReports([row],[report],'npm').fail,1);
  }
  const harness=join(root,'resources/testharness.js');
  writeFileSync(harness,readFileSync(harness,'utf8')+"\nadd_result_callback=cb=>{cb({name:'setup failure',status:1,message:'synthetic'});throw new Error('broken callback')};");
  const expected=Object.fromEntries(names.map(name=>[name,createHash('sha256').update(readFileSync(join(root,name))).digest('hex')]));
  const run=spawnSync(process.execPath,[worker,root,file,JSON.stringify(expected)],{encoding:'utf8',timeout:8000});assert.equal(run.status,0,run.stderr);
  const result=JSON.parse(run.stdout);assert.equal(result.outcome,'harness-error');assert.equal(result.reason,'WPT callback setup failed');assert.equal(result.results[0].name,'setup failure');assert.equal(result.results[0].status,1);
 } finally {rmSync(root,{recursive:true,force:true})}
});

test('explicit worker failure cannot become complete after harness completion',()=>{
 const row={outcome:'harness-error',complete:{status:0},results:[{name:'observed failure',status:1}]};
 assert.equal(batteryOutcome(row),'harness-error');assert.equal(resultOutcome(row),'harness-error');assert.equal(resultOutcome({...row,outcome:'timeout'}),'timeout');
});

test('native authored host keeps failures when error delivery is broken',{skip:!process.env.WPT_ROOT || !process.env.WPT_NATIVE_DOCUMENT_PROBE,timeout:15000},async()=>{
 const {makeDocumentProbe}=await import('./nodes-document-worker.mjs');
 const harness=readFileSync(join(process.env.WPT_ROOT,'resources/testharness.js'),'utf8'),root=mkdtempSync(join(tmpdir(),'wpt-native-failure-'));
 try {
  const html=join(root,'document.html');writeFileSync(html,'<!doctype html><body></body>');
  for(const [kind,broken] of [['normal',''],['missing-error-event','globalThis.ErrorEvent=undefined;'],['throwing-dispatch',"globalThis.dispatchEvent=()=>{throw new Error('broken dispatcher')};"],['swallowed-dispatch','globalThis.dispatchEvent=()=>true;']]) {
   const path=join(root,kind+'.js');writeFileSync(path,makeDocumentProbe([harness,`test(()=>assert_true(false),'observed failure');${broken}throw new Error('fixture crash')`],false));
   const run=spawnSync(process.env.WPT_NATIVE_DOCUMENT_PROBE,[path,html],{encoding:'utf8',timeout:8000});assert.equal(run.status,0,run.stderr);
   const result=JSON.parse(run.stdout);assert.equal(result.outcome,'harness-error');assert.equal(result.partialResults.length,1);assert.equal(result.partialResults[0].name,'observed failure');assert.equal(result.partialResults[0].status,1);
  }
  const task=join(root,'throwing-task.js');writeFileSync(task,makeDocumentProbe([harness,"test(()=>assert_true(false),'observed failure');setTimeout(()=>{throw new Error('task crash')},0)"],false));
  const taskRun=spawnSync(process.env.WPT_NATIVE_DOCUMENT_PROBE,[task,html],{encoding:'utf8',timeout:8000});assert.equal(taskRun.status,0,taskRun.stderr);const taskResult=JSON.parse(taskRun.stdout);assert.equal(taskResult.outcome,'harness-error');assert.equal(taskResult.partialResults[0].status,1);
  const pending=join(root,'pending-tasks.js');writeFileSync(pending,makeDocumentProbe([harness,"test(()=>assert_true(false),'observed failure');function again(){setTimeout(again,0)};setTimeout(again,0)"],false));
  const pendingRun=spawnSync(process.env.WPT_NATIVE_DOCUMENT_PROBE,[pending,html],{encoding:'utf8',timeout:8000});assert.equal(pendingRun.status,0,pendingRun.stderr);const pendingResult=JSON.parse(pendingRun.stdout);assert.equal(pendingResult.outcome,'harness-error');assert.equal(pendingResult.partialResults[0].status,1);
 } finally {rmSync(root,{recursive:true,force:true})}
});
