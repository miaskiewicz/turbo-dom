import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { readFileSync, writeFileSync, mkdtempSync, rmSync, chmodSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { makeGeneratedProbe } from './browser-env-generated.mjs';
import { summarizeBatteryReports } from './battery-run.mjs';

const root=process.env.WPT_CHECKOUT, probe=process.env.WPT_DOCUMENT_PROBE;
const worker=fileURLToPath(new URL('./browser-env-generated.mjs',import.meta.url));
const harness=()=>readFileSync(join(root,'resources/testharness.js'),'utf8');
function execute(scripts,options={},timeout=10000){
  const dir=mkdtempSync(join(tmpdir(),'generated-error-'));
  try {const js=join(dir,'probe.js'),html=join(dir,'doc.html');writeFileSync(js,makeGeneratedProbe(scripts,options));writeFileSync(html,'<!doctype html><html><head><title></title></head><body></body></html>');return spawnSync(probe,[js,html],{encoding:'utf8',timeout,maxBuffer:8*1024*1024});}
  finally {rmSync(dir,{recursive:true,force:true});}
}
function partial(run){assert.equal(run.status,0,run.stderr);const data=JSON.parse(run.stdout);assert.equal(data.outcome,'harness-error');assert.equal(data.complete,null);assert.deepEqual(data.results,[]);return data;}

test('generated host retains prior rows outside totals after script error', {skip:!root||!probe},()=>{
 const run=execute([harness(),`test(()=>{},'pass');test(()=>assert_true(false),'fail');globalThis.__wptResults=[];JSON.stringify=()=>{throw Error('poison')};throw Error('boom')`]);
 const data=partial(run);assert.deepEqual(data.partialResults.map(({name,status})=>({name,status})),[{name:'pass',status:0},{name:'fail',status:1}]);
 const totals=summarizeBatteryReports([{type:'testharness'}],[{...data,file:'dom/nodes/Node-contains.html'}],'browserEnv');assert.equal(totals.harnessError,1);assert.equal(totals.pass+totals.fail+totals.classicHostPass+totals.classicHostFail,0);
});
test('generated host excludes its title sentinel from partial rows', {skip:!root||!probe},()=>{
 const data=partial(execute([harness(),`test(()=>{},'real');throw Error('boom')`],{pinnedTitle:'Event-isTrusted',output:false}));
 assert.deepEqual(data.partialResults.map(({name,status})=>({name,status})),[{name:'real',status:0}]);
});
test('generated host does not fabricate completion on termination', {skip:!root||!probe},()=>{
 const run=execute([harness(),`test(()=>{},'before');while(true){}`],{},1000);
 assert.equal(run.error?.code,'ETIMEDOUT');assert.equal(run.stdout,'');
});
test('title worker forwards partial rows after script error', {skip:!root||!probe},()=>{
 const file='dom/events/Event-isTrusted.any.js', variant='/dom/events/Event-isTrusted.any.html';
 const names=[file,'resources/testharness.js','resources/testharnessreport.js'];
 const resources=Object.fromEntries(names.map(name=>[name,createHash('sha256').update(readFileSync(join(root,name))).digest('hex')]));
 const dir=mkdtempSync(join(tmpdir(),'generated-title-fault-'));
 try {const wrap=join(dir,'wrap.cjs');const inject=`if(i===1)scripts[i]=${JSON.stringify("test(()=>{},'real');throw Error('boom')")};`;
  writeFileSync(wrap,`#!/usr/bin/env node\nconst fs=require('fs'),cp=require('child_process');const [p]=process.argv.slice(2),d=require('path').join(__dirname,'doc.html');fs.writeFileSync(d,'<!doctype html><html><head><title></title></head><body></body></html>');let s=fs.readFileSync(p,'utf8');const needle='      try { (0,eval)(scripts[i]); }';if(s.split(needle).length!==2)process.exit(91);s=s.replace(needle,${JSON.stringify(inject)}+'\\n'+needle);fs.writeFileSync(p,s);const r=cp.spawnSync(${JSON.stringify(probe)},[p,d],{encoding:'utf8'});process.stdout.write(r.stdout);process.stderr.write(r.stderr);process.exit(r.status??92);`,{mode:0o755});chmodSync(wrap,0o755);
  const run=spawnSync(process.execPath,[worker,root,file,variant,wrap,JSON.stringify(resources)],{encoding:'utf8',timeout:15000});assert.equal(run.status,0,run.stderr);const data=partial(run);assert.deepEqual(data.partialResults.map(({name,status})=>({name,status})),[{name:'real',status:0}]);assert.equal(data.windowHost,undefined);
 } finally {rmSync(dir,{recursive:true,force:true});}
});

test('document worker forwards partial rows after script error', {skip:!root||!probe},()=>{
 const file='dom/ranges/Range-constructor.html';
 const names=[file,'resources/testharness.js','resources/testharnessreport.js'];
 const resources=Object.fromEntries(names.map(name=>[name,createHash('sha256').update(readFileSync(join(root,name))).digest('hex')]));
 const dir=mkdtempSync(join(tmpdir(),'generated-document-fault-'));
 try {const wrap=join(dir,'wrap.cjs');const inject=`if(i===1)scripts[i]=${JSON.stringify("test(()=>{},'real');throw Error('boom')")};`;
  writeFileSync(wrap,`#!/usr/bin/env node\nconst fs=require('fs'),cp=require('child_process');const [p,d]=process.argv.slice(2);let s=fs.readFileSync(p,'utf8');const needle='      try { (0,eval)(scripts[i]); }';if(s.split(needle).length!==2)process.exit(91);s=s.replace(needle,${JSON.stringify(inject)}+'\\n'+needle);fs.writeFileSync(p,s);const r=cp.spawnSync(${JSON.stringify(probe)},[p,d],{encoding:'utf8'});process.stdout.write(r.stdout);process.stderr.write(r.stderr);process.exit(r.status??92);`,{mode:0o755});chmodSync(wrap,0o755);
  const docWorker=fileURLToPath(new URL('./browser-env-document.mjs',import.meta.url));
  const run=spawnSync(process.execPath,[docWorker,root,file,wrap,JSON.stringify(resources)],{encoding:'utf8',timeout:15000});assert.equal(run.status,0,run.stderr);const data=partial(run);assert.deepEqual(data.partialResults.map(({name,status})=>({name,status})),[{name:'real',status:0}]);
 } finally {rmSync(dir,{recursive:true,force:true});}
});

test('generated snapshot preserves sink access order and excludes failed delivery', {skip:!root||!probe},()=>{
 const stub=`let cb;globalThis.setup=()=>{};globalThis.add_result_callback=f=>cb=f;globalThis.add_completion_callback=()=>{};globalThis.emit=()=>{const order=[];const sink={get push(){order.push('push');return function(){if(order.join(',')!=='sink,push,name,status,message')throw Error('wrong order')}}};Object.defineProperty(globalThis,'__wptResults',{configurable:true,get(){order.push('sink');return sink}});cb({get name(){order.push('name');return 'first'},get status(){order.push('status');return 0},get message(){order.push('message');return null}});Object.defineProperty(globalThis,'__wptResults',{configurable:true,value:{push(){throw Error('sink failed')}},writable:true});cb({name:'not delivered',status:1,message:null})};`;
 const data=partial(execute([stub,'emit();']));
 assert.deepEqual(data.partialResults,[{name:'first',status:0,message:null}]);
});

test('guarded generated worker does not claim proof after script error', {skip:!root||!probe},()=>{
 const file='dom/observable/tentative/observable-map.any.js', variant='/dom/observable/tentative/observable-map.any.html';
 const names=[file,'resources/testharness.js','resources/testharnessreport.js'];
 const resources=Object.fromEntries(names.map(name=>[name,createHash('sha256').update(readFileSync(join(root,name))).digest('hex')]));
 const dir=mkdtempSync(join(tmpdir(),'generated-guard-fault-'));
 try {const wrap=join(dir,'wrap.cjs');const inject=`if(i===1)scripts[i]=${JSON.stringify("test(()=>{},'real');throw Error('boom')")};`;
  writeFileSync(wrap,`#!/usr/bin/env node\nconst fs=require('fs'),cp=require('child_process');const [p]=process.argv.slice(2),d=require('path').join(__dirname,'doc.html');fs.writeFileSync(d,'<!doctype html><html><head><title></title></head><body></body></html>');let s=fs.readFileSync(p,'utf8');const needle='      try { (0,eval)(scripts[i]); }';if(s.split(needle).length!==2)process.exit(91);s=s.replace(needle,${JSON.stringify(inject)}+'\\n'+needle);fs.writeFileSync(p,s);const r=cp.spawnSync(${JSON.stringify(probe)},[p,d],{encoding:'utf8'});process.stdout.write(r.stdout);process.stderr.write(r.stderr);process.exit(r.status??92);`,{mode:0o755});chmodSync(wrap,0o755);
  const run=spawnSync(process.execPath,[worker,root,file,variant,wrap,JSON.stringify(resources)],{encoding:'utf8',timeout:15000});assert.equal(run.status,0,run.stderr);const data=partial(run);assert.deepEqual(data.partialResults.map(({name,status})=>({name,status})),[{name:'real',status:0}]);assert.equal(data.windowHost,undefined);
 } finally {rmSync(dir,{recursive:true,force:true});}
});

test('generated host keeps partial rows when completion stages throw', {skip:!root||!probe},()=>{
 for(const [stage,inject] of [
  ['done',`globalThis.done=()=>{throw {get message(){throw Error('message read')}}}`],
  ['load',`globalThis.dispatchEvent=()=>{throw Error('load')}`],
  ['task',`setTimeout(()=>{throw Error('task')},0)`],
  ['serialization',`JSON.stringify=()=>{throw Error('serialize')}`],
 ]) {
  const data=partial(execute([harness(),`test(()=>{},'before');${inject}`]));
  assert.equal(data.reason,'document completion failed',stage);
  assert.deepEqual(data.partialResults.map(({name,status})=>({name,status})),[{name:'before',status:0}],stage);
 }
});

test('document worker forwards completion errors without counting rows', {skip:!root||!probe},()=>{
 const file='dom/ranges/Range-constructor.html';
 const names=[file,'resources/testharness.js','resources/testharnessreport.js'];
 const resources=Object.fromEntries(names.map(name=>[name,createHash('sha256').update(readFileSync(join(root,name))).digest('hex')]));
 const dir=mkdtempSync(join(tmpdir(),'generated-document-completion-'));
 try {const wrap=join(dir,'wrap.cjs');const inject=`if(i===1)scripts[i]=${JSON.stringify("test(()=>{},'real');globalThis.done=()=>{throw Error('done')}")};`;
  writeFileSync(wrap,`#!/usr/bin/env node\nconst fs=require('fs'),cp=require('child_process');const [p,d]=process.argv.slice(2);let s=fs.readFileSync(p,'utf8');const needle='      try { (0,eval)(scripts[i]); }';if(s.split(needle).length!==2)process.exit(91);s=s.replace(needle,${JSON.stringify(inject)}+'\\n'+needle);fs.writeFileSync(p,s);const r=cp.spawnSync(${JSON.stringify(probe)},[p,d],{encoding:'utf8'});process.stdout.write(r.stdout);process.stderr.write(r.stderr);process.exit(r.status??92);`,{mode:0o755});chmodSync(wrap,0o755);
  const docWorker=fileURLToPath(new URL('./browser-env-document.mjs',import.meta.url));
  const run=spawnSync(process.execPath,[docWorker,root,file,wrap,JSON.stringify(resources)],{encoding:'utf8',timeout:15000});assert.equal(run.status,0,run.stderr);const data=partial(run);assert.equal(data.reason,'document completion failed');assert.deepEqual(data.partialResults.map(({name,status})=>({name,status})),[{name:'real',status:0}]);
 } finally {rmSync(dir,{recursive:true,force:true});}
});
