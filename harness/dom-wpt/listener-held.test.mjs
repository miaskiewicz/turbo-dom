import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {HELD_LISTENER_SOURCES,HELD_NPM_LISTENER_SOURCES,heldListener} from './listener-held.mjs';
import {generatedPlan} from './nodes-generated-worker.mjs';
import {generatedMetadata} from './browser-env-generated.mjs';
import {reviewedEventSource} from './events-synchronous-async-worker.mjs';
import {EVENT_DOCUMENT_CASES} from './events-document-worker.mjs';

test('direct workers reject each held source before executing it',()=>{
 for(const file of HELD_LISTENER_SOURCES){
  assert.equal(heldListener('npm',file),true);assert.equal(heldListener('browserEnv',file),true);assert.equal(heldListener('chrome',file),false);
  if(file.endsWith('.js')){
   assert.throws(()=>generatedPlan('/missing',file,'/'+file.replace(/\.js$/,'.html'),{}),/listener delivery unverified/);
   assert.throws(()=>generatedMetadata('',file,'/'+file.replace(/\.js$/,'.html')),/listener delivery unverified/);
  } else {
   assert.equal(EVENT_DOCUMENT_CASES.includes(file),false);
   if(file.endsWith('Event-init-while-dispatching.html')){
    const root=process.env.WPT_TEST_ROOT;if(root)assert.equal(reviewedEventSource(file,readFileSync(root+'/'+file,'utf8')),false);
   }
  }
 }
});

test('npm-only listener hold preserves native evidence',()=>{
 for(const file of HELD_NPM_LISTENER_SOURCES){assert.equal(heldListener('npm',file),true);assert.equal(heldListener('browserEnv',file),false);assert.equal(heldListener('chrome',file),false);}
});

test('direct npm Window worker rejects held pre-stopped cases',async()=>{
 const {spawnSync}=await import('node:child_process');const {fileURLToPath}=await import('node:url');const worker=fileURLToPath(new URL('./npm-window-event-worker.mjs',import.meta.url));
 for(const file of ['dom/events/Event-dispatch-bubble-canceled.html','dom/events/Event-dispatch-propagation-stopped.html']) {
  const run=spawnSync(process.execPath,[worker,process.env.WPT_TEST_ROOT || '/private/tmp',file],{encoding:'utf8',timeout:5000});assert.equal(run.status,0,run.stderr);assert.equal(JSON.parse(run.stdout).outcome,'unsupported');
 }
});


test('direct local generated workers refuse held abort sources before loading',async()=>{
 const {spawnSync}=await import('node:child_process');const {fileURLToPath}=await import('node:url');const {tmpdir}=await import('node:os');
 const paths=['./nodes-generated-worker.mjs','./browser-env-generated.mjs','./browser-env-async.mjs'].map(x=>fileURLToPath(new URL(x,import.meta.url)));
 for(const file of ['dom/abort/event.any.js','dom/abort/AbortSignal.any.js'])for(const [i,worker] of paths.entries()){
  const variant='/'+file.replace(/\.js$/,'.html'),args=i===0?[tmpdir(),file,variant,'{}']:[tmpdir(),file,variant,'/unused','{}'];
  const run=spawnSync(process.execPath,[worker,...args],{encoding:'utf8',timeout:5000});assert.equal(run.status,0,run.stderr);
  const result=JSON.parse(run.stdout);assert.equal(result.outcome,'unsupported');assert.deepEqual(result.results,[]);
 }
});

test('combined plan holds local abort Window variants and retains Chrome',{skip:!process.env.WPT_ROOT},async()=>{
 const {plan,readCohorts}=await import('./battery-plan.mjs');const {loadOfficialManifest}=await import('./official-manifest.mjs');
 const root=process.env.WPT_ROOT,files=loadOfficialManifest(new URL('./official-dom-manifest.json',import.meta.url).pathname,root),rows=plan(files,await readCohorts(new URL('./cohorts',import.meta.url).pathname));
 for(const source of ['dom/abort/event.any.js','dom/abort/AbortSignal.any.js']) {
  const url='/'+source.replace(/\.js$/,'.html'),row=rows.find(x=>x.source===source&&x.url===url);assert.ok(row);
  assert.deepEqual(row.support,{npm:'unsupported',browserEnv:'unsupported',chrome:'reviewed'});
 }
});
