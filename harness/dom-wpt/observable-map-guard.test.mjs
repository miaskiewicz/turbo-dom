import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {guardObservableMap,OBSERVABLE_MAP_SOURCE} from './observable-map-guard.mjs';

test('map guard pins source, closure and admitted plan', {skip:!process.env.WPT_ROOT}, async()=>{
 const {generatedPlan,executeGenerated}=await import('./nodes-generated-worker.mjs');const {RANGE_LOAD_HARNESS}=await import('./range-load-evidence.mjs');
 const resources={...RANGE_LOAD_HARNESS,[OBSERVABLE_MAP_SOURCE]:'da0b81ddcdf6be7ca772013b6d3e3f98b3e2b00edd40c9eb58e8c3718b0a4a67'},source=readFileSync(join(process.env.WPT_ROOT,OBSERVABLE_MAP_SOURCE),'utf8');
 assert.throws(()=>guardObservableMap(source+' ',resources));assert.throws(()=>guardObservableMap(source,{...resources,'resources/testharness.js':'0'.repeat(64)}));assert.throws(()=>guardObservableMap(source,{...resources,extra:'0'.repeat(64)}));
 const plan=generatedPlan(process.env.WPT_ROOT,OBSERVABLE_MAP_SOURCE,'/'+OBSERVABLE_MAP_SOURCE.replace(/\.js$/,'.html'),resources);plan.source+=' ';await assert.rejects(executeGenerated(plan),/unverified guarded plan/);
});

test('pinned harness catches lost and swallowed map assertions on both hosts', {skip:!process.env.WPT_ROOT || !process.env.WPT_DOCUMENT_PROBE}, async()=>{
 const {generatedPlan,executeGenerated}=await import('./nodes-generated-worker.mjs');const {makeGeneratedProbe}=await import('./browser-env-generated.mjs');const {createEnvironment}=await import('../../src/runtime/index.mjs');const {RANGE_LOAD_HARNESS}=await import('./range-load-evidence.mjs');
 const {mkdtempSync,writeFileSync,rmSync}=await import('node:fs');const {tmpdir}=await import('node:os');const {spawnSync}=await import('node:child_process');
 const resources={...RANGE_LOAD_HARNESS,[OBSERVABLE_MAP_SOURCE]:'da0b81ddcdf6be7ca772013b6d3e3f98b3e2b00edd40c9eb58e8c3718b0a4a67'},source=readFileSync(join(process.env.WPT_ROOT,OBSERVABLE_MAP_SOURCE),'utf8'),harness=readFileSync(join(process.env.WPT_ROOT,'resources/testharness.js'),'utf8'),variant='/'+OBSERVABLE_MAP_SOURCE.replace(/\.js$/,'.html');
 const fake=(mode)=>class Observable {constructor(fn){this.fn=fn}map(mapper){const source=this;return {subscribe(observer){if(mode==='skip')return;let teardown;const subscriber={active:true,addTeardown(fn){teardown=fn},next(value){if(!this.active)return;try{observer.next(mapper(value))}catch(error){if(mode==='good'){this.active=false;teardown?.()}observer.error(error)}},complete(){if(this.active)observer.complete?.()}};try{source.fn(subscriber)}catch{}}}}};
 const dir=mkdtempSync(join(tmpdir(),'wpt-map-guard-'));
 try {
  const fixture=join(dir,'fixture.html'),probe=join(dir,'probe.js');writeFileSync(fixture,'<!doctype html><html><head></head><body></body></html>');
  for(const mode of ['skip','bad','good']) {
   const plan=generatedPlan(process.env.WPT_ROOT,OBSERVABLE_MAP_SOURCE,variant,resources);
   const npm=await executeGenerated(plan,html=>{const env=createEnvironment(html);env.window.Observable=fake(mode);env.globalKeys.push('Observable');return env;});
   const prefix=`globalThis.Observable=(${fake.toString()})(${JSON.stringify(mode)});\n`;writeFileSync(probe,makeGeneratedProbe([harness,prefix+guardObservableMap(source,resources)]));
   const run=spawnSync(process.env.WPT_DOCUMENT_PROBE,[probe,fixture],{encoding:'utf8',timeout:12000});assert.equal(run.status,0,run.stderr);const native=JSON.parse(run.stdout);
   for(const [engine,result] of [['npm',npm],['browserEnv',native]]){const row=result.results.find(x=>x.name==='map(): Mapper errors are emitted to Observer error() handler');assert.ok(row,`${engine} ${mode}`);assert.equal(row.status,mode==='good'?0:1,`${engine} ${mode}: ${row.message}`);}
  }
 } finally {rmSync(dir,{recursive:true,force:true});}
});

test('map generated plan rejects refreshed-hash source and harness tampering', {skip:!process.env.WPT_ROOT}, async()=>{
 const {generatedPlan}=await import('./nodes-generated-worker.mjs');const {RANGE_LOAD_HARNESS}=await import('./range-load-evidence.mjs');const {mkdtempSync,mkdirSync,writeFileSync,rmSync}=await import('node:fs');const {tmpdir}=await import('node:os');const {dirname}=await import('node:path');const {createHash}=await import('node:crypto');
 const names=[OBSERVABLE_MAP_SOURCE,...Object.keys(RANGE_LOAD_HARNESS)],root=mkdtempSync(join(tmpdir(),'wpt-map-tamper-')),variant='/'+OBSERVABLE_MAP_SOURCE.replace(/\.js$/,'.html');
 try {
  const originals=Object.fromEntries(names.map(name=>[name,readFileSync(join(process.env.WPT_ROOT,name))]));
  for(const changed of names){const resources={};for(const name of names){const bytes=name===changed?Buffer.concat([originals[name],Buffer.from(' ')]):originals[name];mkdirSync(dirname(join(root,name)),{recursive:true});writeFileSync(join(root,name),bytes);resources[name]=createHash('sha256').update(bytes).digest('hex');}assert.throws(()=>generatedPlan(root,OBSERVABLE_MAP_SOURCE,variant,resources),/unreviewed observable map resources/);}
 } finally {rmSync(root,{recursive:true,force:true});}
});
