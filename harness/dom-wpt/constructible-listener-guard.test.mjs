import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import {CONSTRUCTIBLE_SOURCE,CONSTRUCTIBLE_GUARD,guardConstructible} from './constructible-listener-guard.mjs';
import {validWindowHost} from './cohorts/npm-window-events.mjs';
import {generatedPlan} from './nodes-generated-worker.mjs';
import {makeGeneratedProbe} from './browser-env-generated.mjs';

const root=process.env.WPT_TEST_ROOT;
const digest=x=>createHash('sha256').update(x).digest('hex');
function fixture(){const files=[CONSTRUCTIBLE_SOURCE,'resources/testharness.js','resources/testharnessreport.js'],bytes=Object.fromEntries(files.map(x=>[x,readFileSync(root+'/'+x,'utf8')]));return {bytes,resources:Object.fromEntries(files.map(x=>[x,digest(bytes[x])]))};}
const variant='/dom/events/EventTarget-constructible.any.html';
const resultName='A constructed EventTarget implements dispatch correctly';
test('guard pins source, resource closure and old evidence', {skip:!root},()=>{
 const {bytes,resources}=fixture(),source=bytes[CONSTRUCTIBLE_SOURCE];assert.match(guardConstructible(source,resources),/listener must run once/);
 for(const name of Object.keys(resources)){const changed={...resources,[name]:digest(bytes[name]+' ')};assert.throws(()=>guardConstructible(name===CONSTRUCTIBLE_SOURCE?source+' ':source,changed),/unreviewed constructible resources/);}
 assert.throws(()=>guardConstructible(source,{...resources,'extra.js':digest('x')}),/unreviewed constructible resources/);
 assert.throws(()=>guardConstructible(source,Object.fromEntries(Object.entries(resources).filter(([k])=>k!=='resources/testharnessreport.js'))),/unreviewed constructible resources/);
 assert.match(generatedPlan(root,CONSTRUCTIBLE_SOURCE,variant,resources).source,/listener must run once/);
 for(const engine of ['npm','browserEnv']){assert.equal(validWindowHost(engine,{file:CONSTRUCTIBLE_SOURCE}),false);assert.equal(validWindowHost(engine,{file:CONSTRUCTIBLE_SOURCE,windowHost:{model:'constructible-listener-guard',assertion:CONSTRUCTIBLE_GUARD}}),true);}
});
test('guard fails if the callback is skipped or its assertion fails in both local hosts', {skip:!root},async()=>{
 const {bytes,resources}=fixture(),guarded=guardConstructible(bytes[CONSTRUCTIBLE_SOURCE],resources),harness=bytes['resources/testharness.js'];
 const native=process.env.WPT_NATIVE_PROBE;
 const {executeGenerated}=await import('./nodes-generated-worker.mjs');
 await assert.rejects(executeGenerated({file:CONSTRUCTIBLE_SOURCE,source:guarded,harness,scripts:[],resources}),/unverified constructible plan/);
 const altered=generatedPlan(root,CONSTRUCTIBLE_SOURCE,variant,resources);altered.source=bytes[CONSTRUCTIBLE_SOURCE];await assert.rejects(executeGenerated(altered),/unverified constructible plan/);
 const {createEnvironment}=await import('../../src/runtime/index.mjs');
 for(const fault of ['skip','wrong']){
  const patch=`const oldAdd=EventTarget.prototype.addEventListener;EventTarget.prototype.addEventListener=function(type,fn,opts){if(type==='foo'&&opts?.once){${fault==='skip'?'return;':"const f=fn;fn=function(){return f.call(this,{})};"}}return oldAdd.call(this,type,fn,opts)};`;
  const create=html=>{const env=createEnvironment(html),p=env.window.EventTarget.prototype,old=p.addEventListener;p.addEventListener=function(type,fn,opts){if(type==='foo'&&opts?.once){if(fault==='skip')return;const f=fn;fn=function(){return f.call(this,{})};}return old.call(this,type,fn,opts)};const reset=env.reset;env.reset=()=>{p.addEventListener=old;reset?.();};return env;};
  const plan=generatedPlan(root,CONSTRUCTIBLE_SOURCE,variant,resources);const result=await executeGenerated(plan,create);
  assert.equal(result.results.find(x=>x.name===resultName)?.status,1,`npm ${fault}`);
  if(native){const probe=makeGeneratedProbe([harness,patch,guarded]);const {mkdtempSync,writeFileSync,rmSync}=await import('node:fs'),{tmpdir}=await import('node:os'),{join}=await import('node:path');const dir=mkdtempSync(join(tmpdir(),'construct-guard-'));try{const path=join(dir,'probe.js');writeFileSync(path,probe);const run=spawnSync(native,[path],{encoding:'utf8',timeout:12000});assert.equal(run.status,0,run.stderr);assert.equal(JSON.parse(run.stdout).results.find(x=>x.name===resultName)?.status,1,`native ${fault}`);}finally{rmSync(dir,{recursive:true,force:true});}}
 }
});
