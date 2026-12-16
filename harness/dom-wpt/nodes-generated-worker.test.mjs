import { SAME_REALM_SIGNAL_EVIDENCE } from './npm-event-same-realm.mjs';
import { AbortController as RuntimeAbortController, AbortSignal as RuntimeAbortSignal } from '../../src/runtime/abort.mjs';
import { Event as RuntimeEvent } from '../../src/runtime/events.mjs';
import { test } from 'node:test';
import { createHash } from 'node:crypto';
import assert from 'node:assert/strict';
import { existsSync, mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { executeGenerated, generatedPlan, validateGeneratedUrl } from './nodes-generated-worker.mjs';

const path = 'dom/nodes/NodeList-live-mutations.window.js';
const url = '/dom/nodes/NodeList-live-mutations.window.html';
const harness = `
let onResult, onComplete;
function setup() {}
function add_result_callback(fn) { onResult = fn; }
function add_completion_callback(fn) { onComplete = fn; }
function test(fn, name) { try { fn(); onResult({name, status: 0}); }
  catch (e) { onResult({name, status: 1, message: e.message}); } }
function async_test() {}
function done() { onComplete([], {status: 0}); }
`;
function pinnedPlan(root) {
  const files = [path,'resources/testharness.js'];
  if (existsSync(join(root,'dom/nodes/helper.js'))) files.push('dom/nodes/helper.js');
  const expected=Object.fromEntries(files.map(name=>[name,createHash('sha256').update(readFileSync(join(root,name))).digest('hex')]));
  return generatedPlan(root,path,url,expected);
}
function fakeEnv() {
  class Event { constructor(type) { this.type = type; } }
  return { globalKeys: ['Event'], window: { Event, dispatchEvent() {} }, reset() {} };
}
function fixture(source, fn) {
  const root = mkdtempSync(join(tmpdir(), 'dom-nodes-generated-'));
  try {
    mkdirSync(join(root, 'resources'));
    mkdirSync(join(root, 'dom', 'nodes'), { recursive: true });
    writeFileSync(join(root, 'resources', 'testharness.js'), harness);
    writeFileSync(join(root, path), source);
    return fn(root);
  } catch (error) { rmSync(root, { recursive: true, force: true }); throw error; }
}

test('generated adapter runs helpers before the synchronous test', async () => {
  let root;
  try {
    root = fixture('// META: script=helper.js\ntest(() => { if (helper !== 42) throw Error("order"); }, "runs");', x => x);
    writeFileSync(join(root, 'dom/nodes/helper.js'), 'var helper = 42;');
    const result = await executeGenerated(pinnedPlan(root), fakeEnv);
    assert.deepEqual(result.results.map(({name, status}) => [name, status]), [['runs', 0]]);
    assert.equal(result.complete.status, 0);
  } finally { if (root) rmSync(root, { recursive: true, force: true }); }
});

test('generated adapter rejects unsupported variants, URLs and globals', () => {
  assert.doesNotThrow(() => validateGeneratedUrl('dom/a.any.js', '/dom/a.any.html'));
  assert.throws(() => validateGeneratedUrl('dom/a.any.js', '/dom/a.any.html?x=1'));
  assert.throws(() => validateGeneratedUrl('dom/a.any.js', '/dom/b.any.html'));
  const root = fixture('// META: global=worker\n', x => x);
  try {
    assert.throws(() => pinnedPlan(root), /window global/);
    writeFileSync(join(root, path), '// META: variant=?x=1\n');
    assert.throws(() => pinnedPlan(root), /unsupported META variant/);
    writeFileSync(join(root, path), '// META: script=https://example.com/a.js\n');
    assert.throws(() => pinnedPlan(root), /unsupported META script/);
  } finally { rmSync(root, { recursive: true, force: true }); }
});

test('async tests are unsupported, never DOM failures', async () => {
  const root = fixture('test(() => async_test(), "async");', x => x);
  try {
    await assert.rejects(executeGenerated(pinnedPlan(root), fakeEnv), /async WPT unsupported/);
  } finally { rmSync(root, { recursive: true, force: true }); }
});

test('host abort route rejects a mismatched constructor provider', async () => {
  const { executeGenerated } = await import('./nodes-generated-worker.mjs');
  const { HOST_ABORT_SOURCE } = await import('./cohorts/npm-window-events.mjs');
  await assert.rejects(executeGenerated({file:HOST_ABORT_SOURCE}, () => ({window:{},reset(){}})), /host abort provider unavailable/);
});

test('host abort route rejects altered source even with matching preflight hashes', () => {
  const root=mkdtempSync(join(tmpdir(),'wpt-host-abort-'));
  try {
    mkdirSync(join(root,'dom/abort'),{recursive:true});
    mkdirSync(join(root,'resources'),{recursive:true});
    const source='dom/abort/timeout.any.js',files={[source]:'tampered','resources/testharness.js':'harness','resources/testharnessreport.js':'report'};
    for (const [name,text] of Object.entries(files)) writeFileSync(join(root,name),text);
    const expected=Object.fromEntries(Object.entries(files).map(([name,text])=>[name,createHash('sha256').update(text).digest('hex')]));
    assert.throws(()=>generatedPlan(root,source,'/dom/abort/timeout.any.html',expected),/unreviewed async abort source/);
  } finally {rmSync(root,{recursive:true,force:true})}
});


test('touch fixture rejects altered source even with matching preflight hashes', async () => {
  const {TOUCH_SOURCE}=await import('./cohorts/npm-window-events.mjs');
  const root=mkdtempSync(join(tmpdir(),'wpt-touch-pin-'));
  try {
    mkdirSync(join(root,'dom/nodes'),{recursive:true}); mkdirSync(join(root,'resources'),{recursive:true});
    const files={[TOUCH_SOURCE]:'tampered','resources/testharness.js':'harness','resources/testharnessreport.js':'report'};
    for (const [name,text] of Object.entries(files)) writeFileSync(join(root,name),text);
    const expected=Object.fromEntries(Object.entries(files).map(([name,text])=>[name,createHash('sha256').update(text).digest('hex')]));
    assert.throws(()=>generatedPlan(root,TOUCH_SOURCE,'/dom/nodes/Document-createEvent-touchevent.window.html',expected),/unreviewed touch feature source/);
  } finally { rmSync(root,{recursive:true,force:true}); }
});

test('touch fixture records the observed feature branch', async () => {
  const {TOUCH_SOURCE}=await import('./cohorts/npm-window-events.mjs');
  for (const present of [true,false]) {
    const env=fakeEnv(); env.document=present ? {ontouchstart:null} : {};
    const result=await executeGenerated({file:TOUCH_SOURCE,harness,source:'test(()=>{}, "one");',scripts:[],resources:{}},()=>env);
    assert.equal(result.windowHost.touchFeature,present);
    assert.deepEqual(result.results.map(row=>row.name),['one']);
  }
});

test('async abort routes reject unreviewed bytes and providers', async () => {
  const {HOST_ABORT_ASYNC}=await import('./cohorts/npm-window-events.mjs');
  for(const file of HOST_ABORT_ASYNC){
    await assert.rejects(executeGenerated({file},()=>({window:{},reset(){}})),/host abort provider unavailable/);
    const root=mkdtempSync(join(tmpdir(),'wpt-async-abort-'));
    try {
      mkdirSync(join(root,'dom/abort/resources'),{recursive:true});mkdirSync(join(root,'resources'),{recursive:true});
      const files={[file]:'tampered','resources/testharness.js':'harness','resources/testharnessreport.js':'report'};
      if(file.endsWith('abort-signal-any.any.js')) files['dom/abort/resources/abort-signal-any-tests.js']='tampered';
      for(const [name,text] of Object.entries(files))writeFileSync(join(root,name),text);
      const expected=Object.fromEntries(Object.entries(files).map(([name,text])=>[name,createHash('sha256').update(text).digest('hex')]));
      assert.throws(()=>generatedPlan(root,file,'/'+file.replace(/\.js$/,'.html'),expected),file.endsWith('/AbortSignal.any.js')?/unreviewed abort proof resources/:/unreviewed async abort source/);
    } finally {rmSync(root,{recursive:true,force:true})}
  }
});

test('async abort route waits for its real timer and records host evidence', async () => {
  const {HOST_ABORT_ASYNC,HOST_ABORT_PROVIDER}=await import('./cohorts/npm-window-events.mjs');
  const env=fakeEnv();Object.assign(env.window,{DOMException,AbortController:RuntimeAbortController,AbortSignal:RuntimeAbortSignal,Event:RuntimeEvent});
  const asyncHarness=`let result,complete,remaining=0,doneCalled=false;function setup(){}function add_result_callback(fn){result=fn}function add_completion_callback(fn){complete=fn}function async_test(fn,name){remaining++;fn({done(){result({name,status:0});remaining--;if(doneCalled&&!remaining)complete([],{status:0})}})}function done(){doneCalled=true;if(!remaining)complete([],{status:0})}`;
  const result=await executeGenerated({file:HOST_ABORT_ASYNC[1],harness:asyncHarness,source:"async_test(t=>setTimeout(()=>t.done(),5),'timer');",scripts:[],resources:{}},()=>env);
  assert.deepEqual(result.results.map(({name,status})=>[name,status]),[['timer',0]]);
  assert.equal(result.complete.status,0);assert.equal(result.windowHost.abortProvider,HOST_ABORT_PROVIDER);
});

test('async abort timeout keeps completed results and does not invent completion', async () => {
  const {HOST_ABORT_ASYNC}=await import('./cohorts/npm-window-events.mjs');
  const env=fakeEnv();Object.assign(env.window,{DOMException,AbortController:RuntimeAbortController,AbortSignal:RuntimeAbortSignal,Event:RuntimeEvent});
  const asyncHarness=`let result;function setup(){}function add_result_callback(fn){result=fn}function add_completion_callback(){}function test(fn,name){fn();result({name,status:0})}function async_test(){}function done(){}`;
  const result=await executeGenerated({file:HOST_ABORT_ASYNC[1],harness:asyncHarness,source:"test(()=>{},'first');async_test(()=>{},'pending');",scripts:[],resources:{}},()=>env,{timeoutMs:20});
  assert.equal(result.outcome,'timeout');assert.equal(result.complete,null);assert.deepEqual(result.results.map(({name,status})=>[name,status]),[['first',0]]);
});

test('async abort resource snapshots reject changed harness and helper', {skip:!process.env.WPT_TEST_ROOT}, async () => {
  const {HOST_ABORT_ASYNC}=await import('./cohorts/npm-window-events.mjs');
  const source=HOST_ABORT_ASYNC.find(file=>file.endsWith('abort-signal-any.any.js'));
  const helper='dom/abort/resources/abort-signal-any-tests.js', harness='resources/testharness.js', reporter='resources/testharnessreport.js';
  const root=mkdtempSync(join(tmpdir(),'wpt-async-abort-resources-'));
  try {
    for(const file of [source,helper,harness,reporter]) {mkdirSync(dirname(join(root,file)),{recursive:true});writeFileSync(join(root,file),readFileSync(join(process.env.WPT_TEST_ROOT,file)));}
    const files=[source,helper,harness,reporter], expected=Object.fromEntries(files.map(file=>[file,createHash('sha256').update(readFileSync(join(root,file))).digest('hex')]));
    const variant='/'+source.replace(/\.js$/,'.html');
    assert.doesNotThrow(()=>generatedPlan(root,source,variant,expected));
    writeFileSync(join(root,harness),'changed');assert.throws(()=>generatedPlan(root,source,variant,expected),/resource differs from preflight/);
    writeFileSync(join(root,harness),readFileSync(join(process.env.WPT_TEST_ROOT,harness)));
    for (const resource of [harness,reporter]) {
      writeFileSync(join(root,resource),'changed');
      expected[resource]=createHash('sha256').update('changed').digest('hex');
      assert.throws(()=>generatedPlan(root,source,variant,expected),/unreviewed async abort harness/);
      const original=readFileSync(join(process.env.WPT_TEST_ROOT,resource));
      writeFileSync(join(root,resource),original);
      expected[resource]=createHash('sha256').update(original).digest('hex');
    }
    const extra='resources/extra.js';writeFileSync(join(root,extra),'extra');
    expected[extra]=createHash('sha256').update('extra').digest('hex');
    assert.throws(()=>generatedPlan(root,source,variant,expected),/unexpected async abort resource closure/);
    delete expected[extra];
    delete expected[reporter];
    assert.throws(()=>generatedPlan(root,source,variant,expected),/unexpected async abort resource closure/);
    expected[reporter]=createHash('sha256').update(readFileSync(join(root,reporter))).digest('hex');
    writeFileSync(join(root,helper),'changed');expected[helper]=createHash('sha256').update('changed').digest('hex');
    assert.throws(()=>generatedPlan(root,source,variant,expected),/unreviewed async abort helper/);
  } finally {rmSync(root,{recursive:true,force:true})}
});

test('event constructor title evidence is mandatory and source-scoped', async () => {
  const {EVENT_CTOR_SOURCE, EVENT_CTOR_TITLE,validWindowHost} = await import('./cohorts/npm-window-events.mjs');
  const {SAME_REALM_EVENT_EVIDENCE}=await import('./npm-event-same-realm.mjs');
  for (const engine of ['npm','browserEnv']) {
    const row={file:EVENT_CTOR_SOURCE,windowHost:{model:'generated-title',title:EVENT_CTOR_TITLE,eventTypeErrorMatchesVm:false}};
    assert.equal(validWindowHost(engine,row),engine==='browserEnv');
    if(engine==='npm') assert.equal(validWindowHost(engine,{file:EVENT_CTOR_SOURCE,windowHost:SAME_REALM_EVENT_EVIDENCE}),true);
    assert.equal(validWindowHost(engine,{file:EVENT_CTOR_SOURCE}),false);
    assert.equal(validWindowHost(engine,{...row,windowHost:{...row.windowHost,title:'wrong'}}),false);
    assert.equal(validWindowHost(engine,{...row,windowHost:{model:'generated-title',title:EVENT_CTOR_TITLE}}),false);
  }
});


test('signal listener route needs provider, realm and listener evidence', async () => {
  const {SIGNAL_SOURCE,HOST_ABORT_PROVIDER,validWindowHost}=await import('./cohorts/npm-window-events.mjs');
  const host=SAME_REALM_SIGNAL_EVIDENCE;
  assert.equal(validWindowHost('npm',{file:SIGNAL_SOURCE,windowHost:host}),true);
  for(const key of Object.keys(SAME_REALM_SIGNAL_EVIDENCE)) {const changed={...host};delete changed[key];assert.equal(validWindowHost('npm',{file:SIGNAL_SOURCE,windowHost:changed}),false);}
  const root=mkdtempSync(join(tmpdir(),'wpt-signal-'));
  try {const files={[SIGNAL_SOURCE]:'changed','resources/testharness.js':'harness','resources/testharnessreport.js':'report'}; const expected={};for(const [path,value] of Object.entries(files)){mkdirSync(dirname(join(root,path)),{recursive:true});writeFileSync(join(root,path),value);expected[path]=createHash('sha256').update(value).digest('hex');}assert.throws(()=>generatedPlan(root,SIGNAL_SOURCE,'/dom/events/AddEventListenerOptions-signal.any.html',expected),/unreviewed signal listener source/);} finally {rmSync(root,{recursive:true,force:true});}
});


test('signal route refuses forged plans', async () => {
  const {SIGNAL_SOURCE}=await import('./cohorts/npm-window-events.mjs');
  await assert.rejects(executeGenerated({file:SIGNAL_SOURCE},()=>({window:{},reset(){}})),/unverified guarded plan/);
});


test('handleEvent lookup route pins source and requires Window and listener evidence', async () => {
  const {HANDLE_LOOKUP_SOURCE,validWindowHost}=await import('./cohorts/npm-window-events.mjs');
  const host={model:'split-vm-global-real-window',windowBinding:'runtime-window',listenerThrowProbe:'passed'};
  assert.equal(validWindowHost('npm',{file:HANDLE_LOOKUP_SOURCE,windowHost:host}),false);
  for(const key of ['windowBinding','listenerThrowProbe']){const changed={...host};delete changed[key];assert.equal(validWindowHost('npm',{file:HANDLE_LOOKUP_SOURCE,windowHost:changed}),false);}
  const root=mkdtempSync(join(tmpdir(),'wpt-lookup-'));try {const files={[HANDLE_LOOKUP_SOURCE]:'changed','resources/testharness.js':'harness','resources/testharnessreport.js':'report'},expected={};for(const [path,value] of Object.entries(files)){mkdirSync(dirname(join(root,path)),{recursive:true});writeFileSync(join(root,path),value);expected[path]=createHash('sha256').update(value).digest('hex');}assert.throws(()=>generatedPlan(root,HANDLE_LOOKUP_SOURCE,'/dom/events/event-global-set-before-handleEvent-lookup.window.html',expected),/unreviewed handleEvent lookup source/);} finally {rmSync(root,{recursive:true,force:true});}
});

test('handleEvent lookup rejects swallowed listener throws', async () => {
  const {HANDLE_LOOKUP_SOURCE}=await import('./cohorts/npm-window-events.mjs');const {createEnvironment}=await import('../../src/runtime/index.mjs');
  const create=(html)=>{const env=createEnvironment(html);env.window.EventTarget=class {addEventListener(){} removeEventListener(){} dispatchEvent(){}};return env};
  await assert.rejects(executeGenerated({file:HANDLE_LOOKUP_SOURCE},create),/listener throws do not reach host/);
});


test('unrecognized harness setup callbacks remain scheduled after completion', {timeout:1000}, async () => {
  let notify;const fired=new Promise(resolve=>{notify=resolve});
  const env=fakeEnv();env.globalKeys.push('mark');env.window.mark=notify;
  const custom=harness.replace('function setup() {}',"function setup() { setTimeout(()=>mark('synthetic callback'),15); }");
  const result=await executeGenerated({file:path,harness:custom,source:"test(()=>{},'completed');",scripts:[],resources:{}},()=>env);
  assert.equal(result.complete.status,0);
  assert.equal(await fired,'synthetic callback');
});
