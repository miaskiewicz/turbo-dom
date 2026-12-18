// Synthetic canonical metadata for consumer schema tests, not execution evidence.
import canceledAssertion from './fixtures/native-assertion-delivery-canonical.json' with {type:'json'};
import {CANCELED_SOURCE,CANCELED_RESOURCES} from './canceled-assertion-guard.mjs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, existsSync, mkdtempSync, writeFileSync, rmSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { PRESTOP_SOURCES, PRESTOP_MODEL, PRESTOP_SENTINEL, validPrestopSentinel, npmPrestopSentinel } from './prestopped-sentinel.mjs';
import { createEnvironment } from '../../src/runtime/index.mjs';
import { expectsWindowHost, validWindowHost } from './cohorts/npm-window-events.mjs';
import { provisionalHost } from './battery-plan.mjs';
const root=process.env.WPT_ROOT || '/private/tmp/turbo-dom-wpt-checkout';
const probe=process.env.WPT_DOCUMENT_PROBE || '/private/tmp/turbo-dom-port-check-2cee/debug/examples/wpt_document_probe';
const available=existsSync(`${root}/${PRESTOP_SOURCES[0]}`);
test('pre-stopped outcomes require exact host proof',async()=>{
 const {workerBudget}=await import('./battery-run.mjs');
 for(const source of PRESTOP_SOURCES) assert.equal(workerBudget({script:'events-document-worker.mjs'},{source}),30000);
 assert.equal(workerBudget({script:'other.mjs'},{source:PRESTOP_SOURCES[0]}),15000);
 for(const file of PRESTOP_SOURCES)for(const engine of ['npm','browserEnv']){
  assert.equal(expectsWindowHost(engine,file),true);assert.equal(validWindowHost(engine,{file}),false);
  const proof=engine==='npm'&&file===CANCELED_SOURCE?{variant:'/'+file,resources:{...CANCELED_RESOURCES},assertionHost:structuredClone(canceledAssertion.receipt)}:{};
  assert.equal(validWindowHost(engine,{file,...proof,windowHost:{model:PRESTOP_MODEL}}),true);
  assert.equal(validWindowHost(engine,{file,windowHost:{model:'other'}}),false);
  assert.equal(provisionalHost(engine,{args:[file]}),'unstopped-foo-path');
 }
 assert.equal(validPrestopSentinel({results:[]}),false);
 assert.equal(validPrestopSentinel({results:[{name:'__wpt_unstopped_foo_path__',status:1}]}),false);
 assert.equal(validPrestopSentinel({results:[{name:'wrong',status:0}]}),false);
});
test('npm WPT sentinel rejects missing target or missed dispatch', {skip:!available},()=>{
 const harness=readFileSync(`${root}/resources/testharness.js`,'utf8');
 for(const file of PRESTOP_SOURCES) {const html=readFileSync(`${root}/${file}`,'utf8');assert.equal(npmPrestopSentinel(html,harness),true);
  const broken=mode=>markup=>{const env=createEnvironment(markup),get=env.document.getElementById.bind(env.document);env.document.getElementById=(id)=>{if(id==='target'){if(mode==='missing')return null;const el=get(id);el.dispatchEvent=()=>true;return el}return get(id)};return env};
  assert.equal(npmPrestopSentinel(html,harness,broken('missed')),false);
  assert.equal(npmPrestopSentinel(html,harness,broken('missing')),false);
  const missingCapture=markup=>{const env=createEnvironment(markup),add=env.document.addEventListener.bind(env.document);env.document.addEventListener=(type,fn,capture)=>type==='foo'&&capture===true?undefined:add(type,fn,capture);return env};
  assert.equal(npmPrestopSentinel(html,harness,missingCapture),false);
 }
});
test('native WPT sentinel rejects missed dispatch', {skip:!available || !existsSync(probe)}, async()=>{
 const {makeGeneratedProbe}=await import('./browser-env-generated.mjs');const dir=mkdtempSync(join(tmpdir(),'prestopped-wpt-'));
 try {const harness=readFileSync(`${root}/resources/testharness.js`,'utf8');for(const file of PRESTOP_SOURCES){const html=readFileSync(`${root}/${file}`,'utf8'),document=join(dir,'fixture.html'),script=join(dir,'probe.js');writeFileSync(document,html);
 for(const [patch,ok] of [['',true],[`document.getElementById('target').dispatchEvent=()=>true;`,false],[`const add=document.addEventListener.bind(document);document.addEventListener=(type,fn,capture)=>type==='foo'&&capture===true?undefined:add(type,fn,capture);`,false]]){writeFileSync(script,makeGeneratedProbe([harness,patch+PRESTOP_SENTINEL]));const run=spawnSync(probe,[script,document],{encoding:'utf8',timeout:12000});assert.equal(run.status,0,run.stderr);const data=JSON.parse(run.stdout);assert.equal(validPrestopSentinel(data),ok);}
 }}finally{rmSync(dir,{recursive:true,force:true});}
});
