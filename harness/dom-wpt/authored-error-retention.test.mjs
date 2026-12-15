import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { readFileSync, writeFileSync, mkdtempSync, rmSync, chmodSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { summarizeBatteryReports } from './battery-run.mjs';

const root=process.env.WPT_CHECKOUT, probe=process.env.WPT_DOCUMENT_PROBE;
const file='dom/collections/HTMLCollection-iterator.html';
const worker=fileURLToPath(new URL('./browser-env-document.mjs',import.meta.url));
function resources(){return Object.fromEntries([file,'resources/testharness.js','resources/testharnessreport.js'].map(name=>[name,createHash('sha256').update(readFileSync(join(root,name))).digest('hex')]));}
function run(executable){const r=spawnSync(process.execPath,[worker,root,file,executable,JSON.stringify(resources())],{encoding:'utf8',timeout:15000});assert.equal(r.status,0,r.stderr);return JSON.parse(r.stdout);}
function withFault(inject,fn){const dir=mkdtempSync(join(tmpdir(),'authored-fault-'));try{const wrap=join(dir,'wrap.cjs');writeFileSync(wrap,`#!/usr/bin/env node\nconst fs=require('fs'),cp=require('child_process');const [p,d]=process.argv.slice(2);let s=fs.readFileSync(p,'utf8');const needle='      try { (0,eval)(scripts[i]); }';if(s.split(needle).length!==2)process.exit(91);s=s.replace(needle,${JSON.stringify(inject)}+'\\n'+needle);fs.writeFileSync(p,s);const r=cp.spawnSync(${JSON.stringify(probe)},[p,d],{encoding:'utf8'});process.stdout.write(r.stdout);process.stderr.write(r.stderr);process.exit(r.status??92);`,{mode:0o755});chmodSync(wrap,0o755);return fn(wrap)}finally{rmSync(dir,{recursive:true,force:true})}}
function checkError(data){assert.equal(data.outcome,'harness-error');assert.equal(data.complete,null);assert.deepEqual(data.results,[]);assert.equal(data.windowHost,undefined);const totals=summarizeBatteryReports([{type:'testharness'}],[data],'browserEnv');assert.equal(totals.harnessError,1);assert.equal(totals.pass+totals.fail+totals.windowHostPass+totals.windowHostFail,0);}

test('authored collection worker retains error rows outside totals', {skip:!root||!probe},()=>{
 const script=`test(()=>{},'before');__wptResults=[];JSON.stringify=()=>{throw Error('poison')};throw Error('boom')`;
 const data=withFault(`if(i===1)scripts[i]=${JSON.stringify(script)};`,run);
 checkError(data);assert.deepEqual(data.partialResults.map(({name,status})=>({name,status})),[{name:'before',status:0}]);
});
test('authored collection worker excludes proof rows after completion error', {skip:!root||!probe},()=>{
 const baseline=run(probe);assert.equal(baseline.complete?.status,0);assert.ok(baseline.results.length>0);
 const inject=`if(i===1)scripts.push(${JSON.stringify("globalThis.done=()=>{throw Error('done')}")});`;
 const data=withFault(inject,run);checkError(data);
 assert.deepEqual(data.partialResults.map(({name,status})=>({name,status})),baseline.results.map(({name,status})=>({name,status})));
});

test('authored collection worker retains rows after load and task errors', {skip:!root||!probe},()=>{
 const baseline=run(probe);assert.equal(baseline.complete?.status,0);
 for(const [stage,script] of [['load',`globalThis.dispatchEvent=()=>{throw Error('load')}`],['task',`setTimeout(()=>{throw Error('task')},0)`]]) {
  const data=withFault(`if(i===1)scripts.push(${JSON.stringify(script)});`,run);checkError(data);
  assert.deepEqual(data.partialResults.map(({name,status})=>({name,status})),baseline.results.map(({name,status})=>({name,status})),stage);
 }
});
test('authored collection timeout is not a result', {skip:!root||!probe,timeout:20000},()=>{
 const data=withFault(`if(i===1)scripts.push(${JSON.stringify("setTimeout(()=>{while(true){}},0)")});`,run);
 assert.equal(data.outcome,'timeout');assert.deepEqual(data.results,[]);assert.equal(data.partialResults,undefined);
});

test('authored collection proof failure preserves only fixture rows outside totals', {skip:!root||!probe},()=>{
 const baseline=run(probe);assert.equal(baseline.complete?.status,0);
 const dir=mkdtempSync(join(tmpdir(),'authored-proof-fault-'));
 try {const wrap=join(dir,'wrap.cjs');const needle="      if (!passed) { __wptResults.splice(before);return partialFailure('HTMLCollection assertion sentinel failed'); }";
  writeFileSync(wrap,`#!/usr/bin/env node\nconst fs=require('fs'),cp=require('child_process');const [p,d]=process.argv.slice(2);let s=fs.readFileSync(p,'utf8');const needle=${JSON.stringify(needle)};if(s.split(needle).length!==2)process.exit(91);s=s.replace(needle,'      passed=false;\\n'+needle);fs.writeFileSync(p,s);const r=cp.spawnSync(${JSON.stringify(probe)},[p,d],{encoding:'utf8'});process.stdout.write(r.stdout);process.stderr.write(r.stderr);process.exit(r.status??92);`,{mode:0o755});chmodSync(wrap,0o755);
  const data=run(wrap);checkError(data);assert.equal(data.reason,'HTMLCollection assertion sentinel failed');
  assert.deepEqual(data.partialResults.map(({name,status})=>({name,status})),baseline.results.map(({name,status})=>({name,status})));
 } finally {rmSync(dir,{recursive:true,force:true});}
});

test('experimental File worker forwards errors without success proof', {skip:!root||!probe},()=>{
 const file='dom/nodes/getElementById-namespaced-id.html';
 const names=[file,'resources/testharness.js','resources/testharnessreport.js'];
 const expected=Object.fromEntries(names.map(name=>[name,createHash('sha256').update(readFileSync(join(root,name))).digest('hex')]));
 const dir=mkdtempSync(join(tmpdir(),'authored-file-fault-'));
 try {const wrap=join(dir,'wrap.cjs');const inject=`if(i===1)scripts[i]=${JSON.stringify("test(()=>{},'before');throw Error('boom')")};`;
  writeFileSync(wrap,`#!/usr/bin/env node\nconst fs=require('fs'),cp=require('child_process');const [p,d,mode]=process.argv.slice(2);let s=fs.readFileSync(p,'utf8');const needle='      try { (0,eval)(scripts[i]); }';if(s.split(needle).length!==2)process.exit(91);s=s.replace(needle,${JSON.stringify(inject)}+'\\n'+needle);fs.writeFileSync(p,s);const r=cp.spawnSync(${JSON.stringify(probe)},[p,d,mode],{encoding:'utf8'});process.stdout.write(r.stdout);process.stderr.write(r.stderr);process.exit(r.status??92);`,{mode:0o755});chmodSync(wrap,0o755);
  const nodeWorker=fileURLToPath(new URL('./nodes-document-worker.mjs',import.meta.url));
  const r=spawnSync(process.execPath,[nodeWorker,root,file,wrap,JSON.stringify(expected)],{encoding:'utf8',timeout:15000});assert.equal(r.status,0,r.stderr);const data=JSON.parse(r.stdout);
  assert.equal(data.outcome,'harness-error');assert.equal(data.complete,null);assert.deepEqual(data.results,[]);assert.equal(data.windowHost,undefined);assert.deepEqual(data.partialResults.map(({name,status})=>({name,status})),[{name:'before',status:0}]);
 } finally {rmSync(dir,{recursive:true,force:true});}
});
