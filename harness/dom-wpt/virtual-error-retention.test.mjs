import { test } from 'node:test';
import { createHash } from 'node:crypto';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync, writeFileSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { makeAsyncProbe } from './browser-env-async.mjs';
import { summarizeBatteryReports } from './battery-run.mjs';
const root=process.env.WPT_CHECKOUT, probe=process.env.WPT_ASYNC_PROBE;
const harness=()=>readFileSync(join(root,'resources/testharness.js'),'utf8');
function execute(scripts,options={},timeout=10000){const dir=mkdtempSync(join(tmpdir(),'virtual-error-'));try{const file=join(dir,'probe.js');writeFileSync(file,makeAsyncProbe(scripts,options));return spawnSync(probe,[file],{encoding:'utf8',timeout,maxBuffer:8*1024*1024})}finally{rmSync(dir,{recursive:true,force:true})}}
function partial(run){assert.equal(run.status,0,run.stderr);const data=JSON.parse(run.stdout);assert.equal(data.outcome,'harness-error');assert.equal(data.complete,null);assert.deepEqual(data.results,[]);return data;}
test('virtual host retains delivered rows outside totals after script error', {skip:!root||!probe},()=>{
 const data=partial(execute([harness(),`test(()=>{},'pass');test(()=>assert_true(false),'fail');__wptResults=[];JSON.stringify=()=>{throw Error('poison')};throw Error('boom')`]));
 assert.deepEqual(data.partialResults.map(({name,status})=>({name,status})),[{name:'pass',status:0},{name:'fail',status:1}]);
 const totals=summarizeBatteryReports([{type:'testharness'}],[{...data,file:'dom/nodes/MutationObserver-callback-order.window.js',clock:'virtual'}],'browserEnv');assert.equal(totals.harnessError,1);assert.equal(totals.pass+totals.fail+totals.virtualClockPass+totals.virtualClockFail,0);
});
test('virtual host excludes abort sentinel rows on error', {skip:!root||!probe},()=>{
 const data=partial(execute([harness(),`test(()=>{},'real');throw Error('boom')`],{abortSentinel:true}));
 assert.deepEqual(data.partialResults.map(({name,status})=>({name,status})),[{name:'real',status:0}]);assert.equal(data.windowHost,undefined);
});
test('virtual completion errors keep diagnostic rows', {skip:!root||!probe},()=>{
 for(const [stage,inject] of [['done',`globalThis.done=()=>{throw {get message(){throw Error('read')}}}`],['load',`globalThis.dispatchEvent=()=>{throw Error('load')}`],['serialize',`Object.defineProperty(__wptResults,'toJSON',{value(){throw Error('serialize')}})`]]){
  const data=partial(execute([harness(),`test(()=>{},'before');${inject}`]));assert.equal(data.reason,'virtual completion failed',stage);assert.deepEqual(data.partialResults.map(({name,status})=>({name,status})),[{name:'before',status:0}],stage);
 }
});
test('virtual task error retains delivered rows and timeout stays incomplete', {skip:!root||!probe},()=>{
 const thrown=partial(execute([harness(),`test(()=>assert_false('__wptRegisterSnapshot' in globalThis),'hook hidden');globalThis.__wptRegisterSnapshot=()=>{throw Error('forged')};test(()=>{},'before');async_test(t=>{setTimeout(()=>{throw {get message(){throw Error('read')}}},0)},'pending')`]));
 assert.equal(thrown.reason,'virtual timer task failed');assert.deepEqual(thrown.partialResults.map(({name,status})=>({name,status})),[{name:'hook hidden',status:0},{name:'before',status:0}]);
 const timeout=execute([harness(),`async_test(t=>{setTimeout(()=>{while(true){}},0)},'pending')`],{},1000);assert.equal(timeout.error?.code,'ETIMEDOUT');assert.equal(timeout.stdout,'');
});

test('virtual worker forwards script and completion faults without proof', {skip:!root||!probe},()=>{
 const file='dom/abort/AbortSignal.any.js',variant='/dom/abort/AbortSignal.any.html';
 const names=[file,'resources/testharness.js','resources/testharnessreport.js'];
 const resources=Object.fromEntries(names.map(name=>[name,createHash('sha256').update(readFileSync(join(root,name))).digest('hex')]));
 const dir=mkdtempSync(join(tmpdir(),'virtual-worker-fault-'));
 try {for(const [stage,source] of [['script',`test(()=>{},'before');throw Error('boom')`],['completion',`test(()=>{},'before');globalThis.done=()=>{throw Error('done')}`],['timer',`test(()=>{},'before');async_test(t=>{setTimeout(()=>{throw Error('timer')},0)},'pending')`],['pending',`test(()=>{},'before');async_test(t=>{},'pending')`]]){
  const wrap=join(dir,stage+'.cjs'),inject=`if(i===1)scripts[i]=${JSON.stringify(source)};`;
  writeFileSync(wrap,`#!/usr/bin/env node\nconst fs=require('fs'),cp=require('child_process');const [p]=process.argv.slice(2);let s=fs.readFileSync(p,'utf8');const needle='(0,eval)(scripts[i]);';if(s.split(needle).length!==2)process.exit(91);s=s.replace(needle,${JSON.stringify(inject)}+'\\n'+needle);fs.writeFileSync(p,s);const r=cp.spawnSync(${JSON.stringify(probe)},[p],{encoding:'utf8'});process.stdout.write(r.stdout);process.stderr.write(r.stderr);process.exit(r.status??92);`,{mode:0o755});
  const worker=new URL('./browser-env-async.mjs',import.meta.url);const run=spawnSync(process.execPath,[worker.pathname,root,file,variant,wrap,JSON.stringify(resources)],{encoding:'utf8',timeout:15000});
  assert.equal(run.status,0,run.stderr);const data=partial(run);assert.equal(data.reason,stage==='script'?'virtual script failed':stage==='timer'?'virtual timer task failed':stage==='pending'?'virtual incomplete or task budget exceeded':'virtual completion failed');assert.equal(data.windowHost,undefined);assert.deepEqual(data.partialResults.map(({name,status})=>({name,status})),[{name:'before',status:0}]);
 }}finally{rmSync(dir,{recursive:true,force:true})}
});

test('virtual callback keeps sink order and excludes failed delivery', {skip:!root||!probe},()=>{
 const stub=`let cb;globalThis.setup=()=>{};globalThis.add_result_callback=f=>cb=f;globalThis.add_completion_callback=()=>{};globalThis.emit=()=>{const order=[];const sink={get push(){order.push('push');return function(){if(order.join(',')!=='sink,push,name,status,message')throw Error('wrong order')}}};Object.defineProperty(globalThis,'__wptResults',{configurable:true,get(){order.push('sink');return sink}});cb({get name(){order.push('name');return 'first'},get status(){order.push('status');return 0},get message(){order.push('message');return null}});Object.defineProperty(globalThis,'__wptResults',{configurable:true,value:{push(){throw Error('sink failed')}},writable:true});cb({name:'not delivered',status:1,message:null})};`;
 const data=partial(execute([stub,'emit();']));assert.deepEqual(data.partialResults,[{name:'first',status:0,message:null}]);
});

test('native snapshot registration is one-shot and fails closed', {skip:!probe},()=>{
 const raw=source=>{const dir=mkdtempSync(join(tmpdir(),'virtual-snapshot-'));try{const file=join(dir,'probe.js');writeFileSync(file,source);return spawnSync(probe,[file],{encoding:'utf8',timeout:3000})}finally{rmSync(dir,{recursive:true,force:true})}};
 const prefix=`globalThis.__wptTakeTask=()=>()=>{throw Error('task')};`;
 const suffix=`delete globalThis.__wptRegisterSnapshot;(async()=>{await new Promise(()=>{})})()`;
 const first=partial(raw(prefix+`__wptRegisterSnapshot(()=>JSON.stringify([{name:'first',status:0,message:null}]));__wptRegisterSnapshot(()=>JSON.stringify([{name:'forged',status:1,message:null}]));`+suffix));
 assert.equal(first.reason,'virtual timer task failed');assert.deepEqual(first.partialResults,[{name:'first',status:0,message:null}]);
 const bad=raw(prefix+`__wptRegisterSnapshot(()=>{throw Error('snapshot')});`+suffix);assert.notEqual(bad.status,0);assert.equal(bad.stdout,'');
 const absent=raw(prefix+suffix);assert.notEqual(absent.status,0);assert.equal(absent.stdout,'');
});

test('direct V8 termination never emits a snapshot or completed report', {skip:!root||!probe},()=>{
 const cleanEnv={...process.env};delete cleanEnv.TURBO_DOM_WPT_TEST_TERMINATE;
 const dir=mkdtempSync(join(tmpdir(),'virtual-direct-termination-'));
 try {
  const normal=join(dir,'normal.js');writeFileSync(normal,makeAsyncProbe([harness(),`test(()=>assert_false('__wptTestTerminate' in globalThis),'hook absent')`]));
  const clean=spawnSync(probe,[normal],{encoding:'utf8',timeout:3000,env:cleanEnv});assert.equal(clean.status,0,clean.stderr);assert.deepEqual(JSON.parse(clean.stdout).results.map(({name,status})=>({name,status})),[{name:'hook absent',status:0}]);
  const fault=join(dir,'fault.js');writeFileSync(fault,`__wptRegisterSnapshot(()=>{throw Error('snapshot invoked')});delete globalThis.__wptRegisterSnapshot;globalThis.__wptTakeTask=()=>()=>__wptTestTerminate();(async()=>{await new Promise(()=>{})})()`);
  const stopped=spawnSync(probe,[fault],{encoding:'utf8',timeout:3000,env:{...cleanEnv,TURBO_DOM_WPT_TEST_TERMINATE:'1'}});
  assert.notEqual(stopped.status,0);assert.equal(stopped.error,undefined);assert.equal(stopped.stdout,'');assert.match(stopped.stderr,/execution terminated/);assert.doesNotMatch(stopped.stderr,/snapshot invoked|snapshot failed/);
 } finally {rmSync(dir,{recursive:true,force:true})}
});

test('virtual worker does not report completion on direct V8 termination', {skip:!root||!probe},()=>{
 const file='dom/abort/AbortSignal.any.js',variant='/dom/abort/AbortSignal.any.html';
 const names=[file,'resources/testharness.js','resources/testharnessreport.js'];
 const resources=Object.fromEntries(names.map(name=>[name,createHash('sha256').update(readFileSync(join(root,name))).digest('hex')]));
 const dir=mkdtempSync(join(tmpdir(),'virtual-worker-termination-'));
 try {const wrap=join(dir,'wrap.cjs');const inject=`if(i===1)scripts[i]=${JSON.stringify("test(()=>{},'before');async_test(t=>{setTimeout(()=>__wptTestTerminate(),0)},'pending')")};`;
  writeFileSync(wrap,`#!/usr/bin/env node\nconst fs=require('fs'),cp=require('child_process');const [p]=process.argv.slice(2);let s=fs.readFileSync(p,'utf8');const needle='(0,eval)(scripts[i]);';if(s.split(needle).length!==2)process.exit(91);s=s.replace(needle,${JSON.stringify(inject)}+'\\n'+needle);fs.writeFileSync(p,s);const r=cp.spawnSync(${JSON.stringify(probe)},[p],{encoding:'utf8'});process.stdout.write(r.stdout);process.stderr.write(r.stderr);process.exit(r.status??92);`,{mode:0o755});
  const worker=new URL('./browser-env-async.mjs',import.meta.url),env={...process.env,TURBO_DOM_WPT_TEST_TERMINATE:'1'};
  const run=spawnSync(process.execPath,[worker.pathname,root,file,variant,wrap,JSON.stringify(resources)],{encoding:'utf8',timeout:15000,env});assert.notEqual(run.status,0);assert.equal(run.stdout,'');assert.match(run.stderr,/execution terminated/);
 } finally {rmSync(dir,{recursive:true,force:true});}
});

test('virtual unfinished runs retain only diagnostic rows', {skip:!root||!probe},()=>{
 const pending=partial(execute([harness(),`test(()=>{},'before');async_test(t=>{},'pending')`]));
 assert.equal(pending.reason,'virtual incomplete or task budget exceeded');
 assert.deepEqual(pending.partialResults.map(({name,status})=>({name,status})),[{name:'before',status:0}]);
 const dir=mkdtempSync(join(tmpdir(),'virtual-budget-'));
 try {const file=join(dir,'probe.js');writeFileSync(file,`__wptRegisterSnapshot(()=>JSON.stringify([{name:'before',status:0,message:null}]));delete globalThis.__wptRegisterSnapshot;globalThis.__wptTakeTask=()=>()=>{};(async()=>{await new Promise(()=>{})})()`);
  const run=spawnSync(probe,[file],{encoding:'utf8',timeout:15000});const budget=partial(run);assert.equal(budget.reason,'virtual incomplete or task budget exceeded');assert.deepEqual(budget.partialResults,[{name:'before',status:0,message:null}]);
 } finally {rmSync(dir,{recursive:true,force:true});}
});

test('virtual wall-clock budget keeps rows diagnostic', {skip:!probe,timeout:16000},()=>{
 const dir=mkdtempSync(join(tmpdir(),'virtual-wall-budget-'));
 try {const file=join(dir,'probe.js');writeFileSync(file,`__wptRegisterSnapshot(()=>JSON.stringify([{name:'before',status:0,message:null}]));delete globalThis.__wptRegisterSnapshot;const word=new Int32Array(new SharedArrayBuffer(4));globalThis.__wptTakeTask=()=>()=>Atomics.wait(word,0,0,10050);(async()=>{await new Promise(()=>{})})()`);
  const run=spawnSync(probe,[file],{encoding:'utf8',timeout:14500});const data=partial(run);assert.equal(data.reason,'virtual wall-clock budget exceeded');assert.deepEqual(data.partialResults,[{name:'before',status:0,message:null}]);
 } finally {rmSync(dir,{recursive:true,force:true});}
});

test('virtual timer reports same-realm errors and runs later tasks, but stays diagnostic', {skip:!root||!probe},()=>{
 for(const handler of [`e=>{events.push(e.message);e.preventDefault()}`,`e=>{events.push(e.message)}`,`e=>{events.push(e.message);throw Error('error handler')}`]){
  const data=partial(execute([harness(),`globalThis.events=[];addEventListener('error',${handler});const n=document.createElement('i');new MutationObserver(()=>events.push('observer')).observe(n,{attributes:true});test(()=>{},'before');const a=async_test('later');setTimeout(()=>{Promise.resolve().then(()=>events.push('promise'));n.setAttribute('x','1');throw Error('timer boom')},0);setTimeout(()=>{a.step(()=>assert_array_equals(events,['Uncaught Error: timer boom','promise','observer']));a.done()},0);`]));
  assert.equal(data.reason,'virtual timer task failed');
  assert.deepEqual(data.partialResults.map(({name,status})=>({name,status})),[{name:'before',status:0},{name:'later',status:0}]);
 }
});

test('virtual timer fails closed on foreign callback and task budget exhaustion', {skip:!root||!probe},()=>{
 const foreign=partial(execute([harness(),`test(()=>{},'before');const f=document.createElement('iframe');document.body.append(f);const a=async_test('pending');setTimeout(f.contentWindow.Function('throw Error("foreign")'),0);setTimeout(()=>a.done(),0);`]));
 assert.equal(foreign.reason,'virtual timer task failed');assert.deepEqual(foreign.partialResults.map(({name})=>name),['before']);
 const budget=partial(execute([harness(),`test(()=>{},'before');async_test('pending');setTimeout(()=>{throw Error('timer')},0);function again(){setTimeout(again,0)}setTimeout(again,0);`]));
 assert.equal(budget.reason,'virtual timer task failed');assert.deepEqual(budget.partialResults.map(({name})=>name),['before']);
});


test('virtual worker keeps continued timer rows diagnostic', {skip:!root||!probe},()=>{
 const file='dom/abort/AbortSignal.any.js',variant='/dom/abort/AbortSignal.any.html';
 const names=[file,'resources/testharness.js','resources/testharnessreport.js'];
 const resources=Object.fromEntries(names.map(name=>[name,createHash('sha256').update(readFileSync(join(root,name))).digest('hex')]));
 const dir=mkdtempSync(join(tmpdir(),'virtual-worker-timer-'));
 try {
  const wrap=join(dir,'wrap.cjs');
  const source=`test(()=>{},'before');const a=async_test('later');setTimeout(()=>{throw Error('timer')},0);setTimeout(()=>a.done(),0);`;
  const inject=`if(i===1)scripts[i]=${JSON.stringify(source)};`;
  writeFileSync(wrap,`#!/usr/bin/env node\nconst fs=require('fs'),cp=require('child_process');const [p]=process.argv.slice(2);let s=fs.readFileSync(p,'utf8');const needle='(0,eval)(scripts[i]);';if(s.split(needle).length!==2)process.exit(91);s=s.replace(needle,${JSON.stringify(inject)}+'\\n'+needle);fs.writeFileSync(p,s);const r=cp.spawnSync(${JSON.stringify(probe)},[p],{encoding:'utf8'});process.stdout.write(r.stdout);process.stderr.write(r.stderr);process.exit(r.status??92);`,{mode:0o755});
  const worker=new URL('./browser-env-async.mjs',import.meta.url);
  const run=spawnSync(process.execPath,[worker.pathname,root,file,variant,wrap,JSON.stringify(resources)],{encoding:'utf8',timeout:15000});
  const data=partial(run);assert.equal(data.reason,'virtual timer task failed');assert.equal(data.windowHost,undefined);
  assert.deepEqual(data.partialResults.map(({name,status})=>({name,status})),[{name:'before',status:0},{name:'later',status:0}]);
  const totals=summarizeBatteryReports([{type:'testharness'}],[{...data,file,clock:'virtual'}],'browserEnv');
  assert.equal(totals.harnessError,1);assert.equal(totals.pass+totals.fail+totals.virtualClockPass+totals.virtualClockFail,0);
 } finally {rmSync(dir,{recursive:true,force:true});}
});

test('timer error Chrome evidence stays pinned',()=>{
 const evidence=new URL('../../docs/evidence/dom-conformance-v0.8.11/virtual-timer-errors/',import.meta.url);
 const source=readFileSync(new URL('chrome-control.cjs',evidence)),result=readFileSync(new URL('chrome-158.json',evidence));
 assert.equal(createHash('sha256').update(source).digest('hex'),'faf7ce8f3585282ce3a7850177910541b6413059a1cc888fffb6dd5b77e21897');
 assert.equal(createHash('sha256').update(result).digest('hex'),'9ef9d25ceea924e5376657ed92b179b7c3ef96cbae33b8ebb115aa14e3626191');
 const value=JSON.parse(result);assert.equal(value.chromeSha256,'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');
 assert.equal(value.harnessSha256,'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa');
 assert.deepEqual(value.result,{rows:[['before',0,null],['later',0,null]],complete:[1,'Uncaught Error: timer boom'],events:['Uncaught Error: timer boom','later timer']});
});
