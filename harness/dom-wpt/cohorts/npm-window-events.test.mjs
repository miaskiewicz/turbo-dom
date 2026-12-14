import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { readFileSync, mkdtempSync, mkdirSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { EVENT_WINDOW_BLOBS, INIT_EVENT_SOURCE, HISTORICAL_MUTATION_SOURCE, historicalTimeout, expectsWindowHost, validWindowHost, validRuntimeChannelProvider, shouldForwardSingleTestError, singleTestTimeout, listenerThrowReachesHost } from './npm-window-events.mjs';
import { provisionalHost, plan } from '../battery-plan.mjs';
import { dispatch } from '../dispatch.mjs';
import { CASES as EVENTS } from './events.mjs';
const root=process.env.WPT_TEST_ROOT;
test('only reviewed variants select the provisional Window host',()=>{
  const cases=EVENTS.filter(x=>x.path!==INIT_EVENT_SOURCE && x.path!=='dom/events/Event-dispatch-order.html' && Object.hasOwn(EVENT_WINDOW_BLOBS,x.path));
  assert.equal(cases.length,23);
  for(const entry of cases) {
    const url='/'+entry.path;
    const [normal,query]=plan([{path:entry.path,type:'testharness',variants:[{url},{url:url+'?x=1'}]}],[entry]);
    const worker=dispatch(normal,'npm',{});
    assert.equal(worker.script,'npm-window-event-worker.mjs');
    assert.equal(provisionalHost('npm',worker),'split-window');
    assert.equal(dispatch(query,'npm',{}),null);
    assert.equal(expectsWindowHost('npm',entry.path),true);
    assert.equal(validWindowHost('npm',{file:entry.path}),false);
    assert.equal(validWindowHost('npm',{file:entry.path,windowHost:{model:'split-vm-global-real-window',messageChannelProvider:'npm-runtime-message-channel',errorForwarding:'synthetic-error-event',listenerThrowProbe:'passed'}}),true);
    if (entry.path.endsWith('Event-dispatch-order-at-target.html')) assert.equal(validWindowHost('npm',{file:entry.path,windowHost:{model:'split-vm-global-real-window'}}),false);
  }
});
test('worker refuses modified source or harness', {skip:!root},()=>{
  const dir=mkdtempSync(join(tmpdir(),'wpt-window-host-')),file=Object.keys(EVENT_WINDOW_BLOBS)[0];
  try {
    for(const name of [file,'resources/testharness.js','resources/testharnessreport.js']) { mkdirSync(dirname(join(dir,name)),{recursive:true});writeFileSync(join(dir,name),readFileSync(join(root,name))); }
    const worker=fileURLToPath(new URL('../npm-window-event-worker.mjs',import.meta.url));
    writeFileSync(join(dir,file),readFileSync(join(dir,file),'utf8')+' ');
    let run=spawnSync(process.execPath,[worker,dir,file],{encoding:'utf8'});
    assert.notEqual(run.status,0); assert.match(run.stderr,/unreviewed fixture or harness/);
    writeFileSync(join(dir,file),readFileSync(join(root,file)));
    writeFileSync(join(dir,'resources/testharness.js'),readFileSync(join(dir,'resources/testharness.js'),'utf8')+' ');
    run=spawnSync(process.execPath,[worker,dir,file],{encoding:'utf8'});
    assert.notEqual(run.status,0); assert.match(run.stderr,/unreviewed fixture or harness/);
  } finally { rmSync(dir,{recursive:true,force:true}); }
});


test('MessageChannel evidence requires exact runtime provider', () => {
  class Channel {}
  const env={window:{MessageChannel:Channel},globalKeys:['MessageChannel']};
  assert.equal(validRuntimeChannelProvider(env,{window:{MessageChannel:Channel}}),true);
  assert.equal(validRuntimeChannelProvider(env,{window:{MessageChannel:class Other {}}}),false);
  assert.equal(validRuntimeChannelProvider({...env,globalKeys:[]},{window:{MessageChannel:Channel}}),false);
});


test('npm listener assertion throws cannot be silently swallowed', async () => {
  const {createEnvironment} = await import('../../../src/runtime/index.mjs');
  const env=createEnvironment('<!doctype html>');
  const target=env.document.createElement('div');
  target.addEventListener('x', () => { throw new Error('listener assertion'); });
  assert.throws(() => target.dispatchEvent(new env.window.Event('x')), /listener assertion/);
});


test('single-test exception forwarding needs explicit evidence', () => {
  const file='dom/events/Event-stopImmediatePropagation.html';
  assert.equal(validWindowHost('npm',{file,windowHost:{model:'split-vm-global-real-window'}}),false);
  assert.equal(validWindowHost('npm',{file,windowHost:{model:'split-vm-global-real-window',errorForwarding:'synthetic-error-event',listenerThrowProbe:'passed'}}),true);
});


test('real VM execution timeouts are never forwarded as WPT assertions', async () => {
  const vm=await import('node:vm');
  let timeout;
  try { vm.runInNewContext('while (true) {}', {}, {timeout:10}); } catch (error) { timeout=error; }
  assert.equal(timeout?.code,'ERR_SCRIPT_EXECUTION_TIMEOUT');
  assert.equal(shouldForwardSingleTestError('dom/events/Event-stopImmediatePropagation.html',timeout),false);
  const file='dom/events/Event-stopImmediatePropagation.html';
  const prior=[{name:'prior',status:0}], result=singleTestTimeout(file,timeout,prior);
  const {prepareBatteryReport}=await import('../battery-run.mjs');
  const report=prepareBatteryReport(result,'npm',{source:file,url:'/'+file,type:'testharness'},{});
  assert.equal(report.outcome,'timeout');
  assert.deepEqual(report.results,prior);
  assert.equal(report.windowHost.errorForwarding,'synthetic-error-event');
  assert.equal(shouldForwardSingleTestError('dom/events/Event-stopImmediatePropagation.html',new Error('assertion')),true);
});

test('window path sentinel rejects swallowed listener throws', async () => {
  const {createEnvironment} = await import('../../../src/runtime/index.mjs');
  const env=createEnvironment('<!doctype html>');
  assert.equal(listenerThrowReachesHost(env),true);
  assert.equal(listenerThrowReachesHost(env,env.document.createElement('div')),true);
  const swallow={window:{Event:class {},addEventListener(){},removeEventListener(){},dispatchEvent(){}}};
  assert.equal(listenerThrowReachesHost(swallow),false);
});

test('listener assertion sources require a passed sentinel', () => {
  for (const file of ['dom/events/window-composed-path.html','dom/events/Event-stopImmediatePropagation.html']) {
    const host={model:'split-vm-global-real-window',errorForwarding:'synthetic-error-event'};
    assert.equal(validWindowHost('npm',{file,windowHost:host}),false);
    host.listenerThrowProbe='passed';
    assert.equal(validWindowHost('npm',{file,windowHost:host}),true);
  }
});

test('initEvent requires split exception-realm evidence', async()=>{
 const {CASES}=await import('./events-synchronous-async.mjs');
 const entry=CASES.find(row=>row.path===INIT_EVENT_SOURCE), url='/'+entry.path;
 const [row]=plan([{path:entry.path,type:'testharness',variants:[{url}]}],[entry]);
 assert.equal(dispatch(row,'npm',{}).script,'npm-window-event-worker.mjs');
 assert.equal(validWindowHost('npm',{file:entry.path,windowHost:{model:'split-vm-global-real-window'}}),false);
 assert.equal(validWindowHost('npm',{file:entry.path,windowHost:{model:'split-vm-global-real-window',exceptionRealm:'vm-runtime-split'}}),true);
});

test('initEvent failures stay provisional and require realm evidence',async()=>{
  const {prepareBatteryReport,summarizeBatteryReports}=await import('../battery-run.mjs');
  const file=INIT_EVENT_SOURCE,row={source:file,url:'/'+file,type:'testharness'},results=[{name:'a',status:1}];
  const report=prepareBatteryReport({file,results,complete:{status:0},windowHost:{model:'split-vm-global-real-window',exceptionRealm:'vm-runtime-split'}},'npm',row,{});
  assert.equal(report.outcome,'complete');assert.deepEqual(report.results,results);
  const totals=summarizeBatteryReports([row],[report],'npm');assert.equal(totals.fail,0);assert.equal(totals.windowHostFail,1);
  const missing=prepareBatteryReport({file,results,complete:{status:0},windowHost:{model:'split-vm-global-real-window'}},'npm',row,{});
  assert.equal(missing.outcome,'harness-error');assert.deepEqual(missing.results,results);
});

test('synthetic DOMContentLoaded needs split-window evidence',async()=>{
 const {DOMCONTENT_SOURCE:file,CASES}=await import('./events-synchronous-async.mjs');
 const entry=CASES.find(row=>row.path===file),url='/'+file;
 const [row]=plan([{path:file,type:'testharness',variants:[{url}]}],[entry]);
 assert.equal(dispatch(row,'npm',{}).script,'npm-window-event-worker.mjs');
 assert.equal(validWindowHost('npm',{file,windowHost:{model:'split-vm-global-real-window'}}),false);
 assert.equal(validWindowHost('npm',{file,windowHost:{model:'split-vm-global-real-window',domContentLoaded:'synthetic-after-scripts'}}),true);
});


test('historical mutation deadline reports timeout without dropping results', async () => {
  const {prepareBatteryReport}=await import('../battery-run.mjs');
  const results=[{name:'prior',status:0}], file=HISTORICAL_MUTATION_SOURCE;
  const raw={file,results,complete:null,...historicalTimeout(file,null),windowHost:{model:'split-vm-global-real-window'}};
  const report=prepareBatteryReport(raw,'npm',{source:file,url:'/'+file,type:'testharness'},{});
  assert.equal(report.outcome,'timeout');assert.deepEqual(report.results,results);
  assert.deepEqual(historicalTimeout(file,{status:0}),{});
});

test('reviewed move fixtures stage only their unique stable named nodes', async () => {
  const {stageNamedGlobals,NAMED_WINDOW_IDS}=await import('./npm-window-events.mjs');
  const {createEnvironment}=await import('../../../src/runtime/index.mjs');
  const env=createEnvironment('<body><div id=dest></div><div id=target><span id=inner></span></div></body>');
  try {
    const file='dom/nodes/moveBefore/moveBefore-dir.html', context={};
    const names=stageNamedGlobals(file,context,env.window,env.document);
    assert.deepEqual(names,NAMED_WINDOW_IDS[file]);
    const target=context.target;context.dest.appendChild(target);
    assert.equal(context.target,target);assert.equal(context.inner,target.firstChild);
    assert.throws(()=>stageNamedGlobals(file,{}, {target:1},env.document),/cannot be staged/);
    env.document.body.appendChild(env.document.createElement('span')).id='target';
    assert.throws(()=>stageNamedGlobals(file,{}, {},env.document),/cannot be staged/);
    assert.equal(stageNamedGlobals('dom/nodes/moveBefore/nonce.html',{}, {},env.document),undefined);
  } finally {env.reset?.()}
});

test('move fixture evidence must name each staged ID', async () => {
  const {NAMED_WINDOW_IDS}=await import('./npm-window-events.mjs');
  for(const [file,names] of Object.entries(NAMED_WINDOW_IDS)) {
    const host={model:'split-vm-global-real-window'};
    assert.equal(validWindowHost('npm',{file,windowHost:host}),false);
    host.namedGlobals=names.slice(1);
    assert.equal(validWindowHost('npm',{file,windowHost:host}),false);
    host.namedGlobals=[...names];
    assert.equal(validWindowHost('npm',{file,windowHost:host}),true);
  }
});
