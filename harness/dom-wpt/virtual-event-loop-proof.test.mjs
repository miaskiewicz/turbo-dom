import {validNativeAssertionHost} from './native-assertion-delivery.mjs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { readFileSync,writeFileSync,mkdtempSync,rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
const root=process.env.WPT_CHECKOUT, probe=process.env.WPT_ASYNC_PROBE;
const sourcePath=new URL('./virtual-event-loop-control.js',import.meta.url),oraclePath=new URL('./oracles/virtual-event-loop-chrome-158.json',import.meta.url),collectorPath=new URL('../../scripts/virtual-event-loop-chrome-control.mjs',import.meta.url);
const hash=bytes=>createHash('sha256').update(bytes).digest('hex');
function evidence(){const source=readFileSync(sourcePath,'utf8'),raw=readFileSync(oraclePath),oracle=JSON.parse(raw);assert.equal(hash(source),'ef667b6def45c075d1a2e5448544a3817bd23bc6dc8140534f10d59ee8f2b31e');assert.equal(hash(readFileSync(collectorPath)),'c4b49076e9a3e94c1bbcff9744d3705dca3725e3de2c8b7d2a024c7e4b4e2061');assert.equal(hash(raw),'b90c9ec3aab878c34cc8040045bb09707b7c27b6e5a01ffccb738a0285c4170b');assert.equal(oracle.sourceSha256,hash(source));assert.equal(oracle.collectorSha256,hash(readFileSync(collectorPath)));assert.equal(oracle.version,'158.0.8127.88');assert.equal(oracle.chromeSha256,'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');assert.equal(oracle.harnessSha256,'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa');return {source,oracle};}
test('virtual event-loop Chrome evidence is pinned',()=>{const {oracle}=evidence();assert.equal(oracle.result.complete.status,0);assert.deepEqual(oracle.result.rows.map(({name,status})=>({name,status})),[{name:'callback failure sentinel',status:1},{name:'virtual event loop trace',status:0}]);});
test('virtual worker matches trace and detects broken delivery', {skip:!root||!probe,timeout:30000},()=>{
 const {source,oracle}=evidence(),file='dom/abort/AbortSignal.any.js',variant='/dom/abort/AbortSignal.any.html';const names=[file,'resources/testharness.js','resources/testharnessreport.js'];const resources=Object.fromEntries(names.map(name=>[name,hash(readFileSync(join(root,name)))]));
 assert.deepEqual(resources,{[file]:'64be009f125bb0111362b70540f752ae5a1b176746f9941380f48d1e66630c81','resources/testharness.js':oracle.harnessSha256,'resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae'});
 const dir=mkdtempSync(join(tmpdir(),'virtual-loop-proof-'));
 try {for(const [mode,fault] of [['normal',''],['observer',`globalThis.MutationObserver=class{observe(){} disconnect(){}};`],['cancel',`globalThis.clearTimeout=()=>{};`],['microtask','microtask'],['sentinel',`globalThis.assert_true=()=>{};`]]){
  let body=source;if(fault==='microtask'){const needle="Promise.resolve().then(() => trace.push('task microtask'));";assert.equal(body.split(needle).length,2);body=body.replace(needle,"setTimeout(() => trace.push('task microtask'),0);")}else body=fault+'\n'+body;
  const wrap=join(dir,mode+'.cjs'),inject=`if(i===1)scripts[i]=${JSON.stringify(body)};`;
  writeFileSync(wrap,`#!/usr/bin/env node\nconst fs=require('fs'),cp=require('child_process');const [p]=process.argv.slice(2);let s=fs.readFileSync(p,'utf8');const needle='(0,eval)(scripts[i]);';if(s.split(needle).length!==2)process.exit(91);s=s.replace(needle,${JSON.stringify(inject)}+'\\n'+needle);fs.writeFileSync(p,s);const r=cp.spawnSync(${JSON.stringify(probe)},[p],{encoding:'utf8'});process.stdout.write(r.stdout);process.stderr.write(r.stderr);process.exit(r.status??92);`,{mode:0o755});
  const worker=fileURLToPath(new URL('./browser-env-async.mjs',import.meta.url)),run=spawnSync(process.execPath,[worker,root,file,variant,wrap,JSON.stringify(resources)],{encoding:'utf8',timeout:15000});assert.equal(run.status,0,run.stderr);const data=JSON.parse(run.stdout);if(mode==='sentinel'){assert.equal(data.outcome,'harness-error');assert.equal(data.complete,null);assert.equal(data.originalComplete.status,0);assert.equal(validNativeAssertionHost(data.assertionHost),false)}else{assert.equal(data.complete?.status,0,mode);assert.equal(validNativeAssertionHost(data.assertionHost),true)}assert.equal(data.clock,'virtual');assert.equal(data.results.length,2,mode);
  const trace=data.results.find(x=>x.name==='virtual event loop trace'),sentinel=data.results.find(x=>x.name==='callback failure sentinel');assert.ok(trace&&sentinel,mode);
  if(mode==='normal')assert.deepEqual(data.results,oracle.result.rows);
  else if(mode==='sentinel')assert.equal(sentinel.status,0);
  else {assert.equal(trace.status,1,mode);assert.equal(sentinel.status,1,mode);}
 }}finally{rmSync(dir,{recursive:true,force:true})}
});
