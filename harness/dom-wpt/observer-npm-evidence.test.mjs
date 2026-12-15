import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {mkdtempSync,mkdirSync,readFileSync,rmSync,writeFileSync} from 'node:fs';
import {dirname,join} from 'node:path';
import {tmpdir} from 'node:os';
import {spawnSync} from 'node:child_process';
import {createEnvironment} from '../../src/runtime/index.mjs';
import {NPM_OBSERVER_ASYNC,OBSERVER_MICROTASK_MODEL,OBSERVER_ASSERTION_MODEL,verifyObserverHost,validObserverEvidence} from './observer-npm-evidence.mjs';
import {generatedPlan,executeGenerated} from './nodes-generated-worker.mjs';
import {validWindowHost,WINDOW_HOST_MODEL} from './cohorts/npm-window-events.mjs';
import {dispatch} from './dispatch.mjs';
import {provisionalHost} from './battery-plan.mjs';
const root=process.env.WPT_TEST_ROOT;
const actualControl=JSON.parse(readFileSync(new URL('./fixtures/observer-execution-control.json',import.meta.url)));
const proofFor=file=>structuredClone(actualControl.find(row=>row.file===file));
const digest=bytes=>createHash('sha256').update(bytes).digest('hex');
test('observer variants require exact provisional host evidence',()=>{
  for(const file of NPM_OBSERVER_ASYNC){
    const row={source:file,url:'/'+file.replace(/\.js$/,'.html'),support:{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'}};
    const route=dispatch(row,'npm',{});assert.equal(route.script,'nodes-generated-worker.mjs');assert.equal(provisionalHost('npm',route),'split-window');
    assert.equal(dispatch({...row,url:row.url+'?x=1'},'npm',{}),null);
    const host={model:WINDOW_HOST_MODEL,microtasks:OBSERVER_MICROTASK_MODEL};assert.equal(validWindowHost('npm',{file,windowHost:host}),false);
    host.observerAssertion='recorded-failure';assert.equal(validWindowHost('npm',{file,windowHost:host}),false);
    host.observerAssertion=OBSERVER_ASSERTION_MODEL;assert.equal(validWindowHost('npm',{file,windowHost:host}),false);
    assert.equal(validWindowHost('npm',proofFor(file)),true);
  }
});
test('observer sentinel records assertion and rejects an inert observer', {skip:!root}, async()=>{
  const harness=readFileSync(join(root,'resources/testharness.js'),'utf8');
  assert.equal(await verifyObserverHost(createEnvironment,harness),true);
  const inert=html=>{const env=createEnvironment(html);env.window.MutationObserver=class {observe(){} disconnect(){} takeRecords(){return []}};return env};
  assert.equal(await verifyObserverHost(inert,harness),false);
  const broken=html=>{const env=createEnvironment(html);env.window.MutationObserver=class {observe(){throw new Error('setup failed')} disconnect(){} takeRecords(){return []}};return env};
  assert.equal(await verifyObserverHost(broken,harness),false);
});
test('observer source and harness changes fail even with refreshed hashes', {skip:!root},()=>{
  for(const file of NPM_OBSERVER_ASYNC){
    const dir=mkdtempSync(join(tmpdir(),'wpt-observer-npm-'));
    try {
      const files=[file,'resources/testharness.js','resources/testharnessreport.js'];
      for(const path of files){mkdirSync(dirname(join(dir,path)),{recursive:true});writeFileSync(join(dir,path),readFileSync(join(root,path)));}
      const expected=Object.fromEntries(files.map(path=>[path,digest(readFileSync(join(dir,path)))]));const variant='/'+file.replace(/\.js$/,'.html');
      assert.doesNotThrow(()=>generatedPlan(dir,file,variant,expected));
      for(const path of files){const original=readFileSync(join(dir,path)),changed=Buffer.concat([original,Buffer.from(' ')]);writeFileSync(join(dir,path),changed);const altered={...expected,[path]:digest(changed)};assert.throws(()=>generatedPlan(dir,file,variant,altered),/unreviewed async observer source|unreviewed observer harness/);writeFileSync(join(dir,path),original);}
    } finally {rmSync(dir,{recursive:true,force:true})}
  }
});
test('unadmitted observer plans cannot claim execution proof',{skip:!root},async()=>{
 const harness=readFileSync(join(root,'resources/testharness.js'),'utf8');
 await assert.rejects(executeGenerated({file:NPM_OBSERVER_ASYNC[0],source:"test(()=>{},'fake')",harness,scripts:[],resources:{}}),/observer execution plan or topology unverified/);
});

test('full cohort plan reviews observer variants', async()=>{
  const {readCohorts,plan}=await import('./battery-plan.mjs');
  const cohorts=await readCohorts(new URL('./cohorts',import.meta.url).pathname);
  for(const path of NPM_OBSERVER_ASYNC){
    const url='/'+path.replace(/\.js$/,'.html');
    const [row]=plan([{path,type:'testharness',variants:[{url}]}],cohorts);
    assert.equal(row.support.npm,'reviewed');
    assert.equal(row.support.browserEnv,'reviewed');
    assert.equal(row.support.chrome,'reviewed');
  }
});

test('observer evidence rejects pre-hardening marker',()=>{
  const host={microtasks:OBSERVER_MICROTASK_MODEL,observerAssertion:'recorded-failure'};
  assert.equal(validObserverEvidence(host),false);
  host.observerAssertion=OBSERVER_ASSERTION_MODEL;assert.equal(validObserverEvidence(host),false);
  assert.equal(validObserverEvidence(actualControl[0].windowHost),true);
});
