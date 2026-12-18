import {OWNED_GLOBAL_SOURCES} from '../npm-owned-global-host.mjs';
import { SAME_REALM_EVENT_EVIDENCE } from '../npm-event-same-realm.mjs';
import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { readFileSync, mkdtempSync, mkdirSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { EVENT_WINDOW_BLOBS, CHANNEL_PROVIDER, INIT_EVENT_SOURCE, HISTORICAL_MUTATION_SOURCE, historicalTimeout, expectsWindowHost, validWindowHost, validRuntimeChannelProvider, shouldForwardSingleTestError, singleTestTimeout, listenerThrowReachesHost } from './npm-window-events.mjs';
import { provisionalHost, plan } from '../battery-plan.mjs';
import { dispatch } from '../dispatch.mjs';
import { CASES as EVENTS } from './events.mjs';
import { heldListener } from '../listener-held.mjs';
import { PRESTOP_SOURCES } from '../prestopped-sentinel.mjs';
const root=process.env.WPT_TEST_ROOT;
test('reviewed Window variants require their distinct provisional hosts',()=>{
  const cases=EVENTS.filter(x=>x.path!==INIT_EVENT_SOURCE && x.path!=='dom/events/CustomEvent.html' && x.path!=='dom/events/Event-subclasses-constructors.html' && x.path!==HISTORICAL_MUTATION_SOURCE && !PRESTOP_SOURCES.includes(x.path) && x.path!=='dom/events/Event-init-while-dispatching.html' && !heldListener('npm',x.path) && x.path!=='dom/events/Event-dispatch-order.html' && x.path!=='dom/events/window-event-restored-after-throwing-onerror.html' && x.path!=='dom/events/window-composed-path.html' && Object.hasOwn(EVENT_WINDOW_BLOBS,x.path));
  assert.ok(cases.length>0);
  for(const entry of cases) {
    const url='/'+entry.path;
    const [normal,query]=plan([{path:entry.path,type:'testharness',variants:[{url},{url:url+'?x=1'}]}],[entry]);
    const worker=dispatch(normal,'npm',{});
    assert.ok(worker,entry.path);
    const owned=Object.hasOwn(OWNED_GLOBAL_SOURCES,entry.path);
    assert.deepEqual(worker,{script:owned?'npm-owned-global-worker.mjs':'npm-window-event-worker.mjs',args:[entry.path]});
    assert.equal(provisionalHost('npm',worker),owned?'owned-node-global-provisional':'split-window');
    assert.equal(dispatch(query,'npm',{}),null);
    assert.equal(expectsWindowHost('npm',entry.path),true);
    assert.equal(validWindowHost('npm',{file:entry.path}),false);
    assert.equal(validWindowHost('npm',{file:entry.path,windowHost:{model:'split-vm-global-real-window',messageChannelProvider:CHANNEL_PROVIDER,errorForwarding:'synthetic-error-event',listenerThrowProbe:'passed',customSentinel:'captured-wpt-failure'}}),!owned);
    if (entry.path.endsWith('Event-dispatch-order-at-target.html')){
      assert.equal(validWindowHost('npm',{file:entry.path,windowHost:{model:'split-vm-global-real-window'}}),false);
      assert.equal(validWindowHost('npm',{file:entry.path,windowHost:{model:'split-vm-global-real-window',messageChannelProvider:'npm-runtime-message-channel'}}),false);
    }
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


test('MessageChannel evidence rejects unbranded constructor matches', async () => {
  class Channel {}
  const env={window:{MessageChannel:Channel},globalKeys:['MessageChannel']};
  assert.equal(await validRuntimeChannelProvider(env,{window:{MessageChannel:Channel}}),false);
  assert.equal(await validRuntimeChannelProvider({...env,globalKeys:[]},env),false);
});


test('npm listener assertion throws cannot be silently swallowed', async () => {
  const {createEnvironment} = await import('../../../src/runtime/index.mjs');
  const env=createEnvironment('<!doctype html>');
  const target=env.document.createElement('div');
  const marker=Error('listener assertion');let observed,continued=false;
  env.window.addEventListener('error',event=>{observed=event.error;event.preventDefault();});
  target.addEventListener('x', () => { throw marker; });
  target.addEventListener('x',()=>{continued=true;});
  assert.doesNotThrow(() => target.dispatchEvent(new env.window.Event('x')));
  assert.equal(observed,marker);assert.equal(continued,true);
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
  for (const file of ['dom/events/Event-stopImmediatePropagation.html']) {
    const host={model:'split-vm-global-real-window',errorForwarding:'synthetic-error-event'};
    assert.equal(validWindowHost('npm',{file,windowHost:host}),false);
    host.listenerThrowProbe='passed';
    assert.equal(validWindowHost('npm',{file,windowHost:host}),true);
  }
});

test('initEvent route requires listener proof and realm evidence', async()=>{
 const {CASES}=await import('./events-synchronous-async.mjs');
 const entry=CASES.find(row=>row.path===INIT_EVENT_SOURCE), url='/'+entry.path;
 const [row]=plan([{path:entry.path,type:'testharness',variants:[{url}]}],[entry]);
 assert.equal(dispatch(row,'npm',{}).script,'npm-event-same-realm-worker.mjs');
 assert.equal(validWindowHost('npm',{file:entry.path,windowHost:{model:'split-vm-global-real-window'}}),false);
 assert.equal(validWindowHost('npm',{file:entry.path,windowHost:{model:'split-vm-global-real-window',exceptionRealm:'vm-runtime-split'}}),false);
 assert.equal(validWindowHost('npm',{file:entry.path,windowHost:{model:'split-vm-global-real-window',exceptionRealm:'vm-runtime-split',initAssertions:'captured-wpt-failures'}}),false);
 assert.equal(validWindowHost('npm',{file:entry.path,windowHost:SAME_REALM_EVENT_EVIDENCE}),true);
});

test('old initEvent failures remain unverified despite realm evidence',async()=>{
  const {prepareBatteryReport}=await import('../battery-run.mjs');
  const file=INIT_EVENT_SOURCE,row={source:file,url:'/'+file,type:'testharness'},results=[{name:'a',status:1}];
  const report=prepareBatteryReport({file,results,complete:{status:0},windowHost:{model:'split-vm-global-real-window',exceptionRealm:'vm-runtime-split'}},'npm',row,{});
  assert.equal(report.outcome,'harness-error');assert.deepEqual(report.results,results);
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
  const {NAMED_WINDOW_IDS,NAMED_SELECTOR_SOURCES,NAMED_SELECTOR_PROOF,NAMED_WINDOW_PROVIDER}=await import('./npm-window-events.mjs');
  for(const [file,names] of Object.entries(NAMED_WINDOW_IDS)) {
    const host={model:'split-vm-global-real-window'};
    assert.equal(validWindowHost('npm',{file,windowHost:host}),false);
    host.namedGlobals=names.slice(1);
    assert.equal(validWindowHost('npm',{file,windowHost:host}),false);
    host.namedGlobals=[...names];
    if(Object.hasOwn(NAMED_SELECTOR_SOURCES,file)) { assert.equal(validWindowHost('npm',{file,windowHost:host}),false);host.namedSelectorProof=NAMED_SELECTOR_PROOF; }
    assert.equal(validWindowHost('npm',{file,windowHost:host}),false);
    host.namedProvider=NAMED_WINDOW_PROVIDER;
    assert.equal(validWindowHost('npm',{file,windowHost:host}),true);
  }
});


test('CustomEvent sentinel removes only its own failed synthetic result', async () => {
  const {consumeCustomEventSentinel}=await import('./npm-window-events.mjs');const existing={name:'fixture',status:0},sentinel={name:'__wpt_custom_sentinel__',status:1,message:'assert_unreached: custom sentinel assertion Reached unreachable code'},results=[existing,sentinel];
  assert.equal(consumeCustomEventSentinel(results,1),true);assert.deepEqual(results,[existing]);
  for(const bad of [{name:'__wpt_custom_sentinel__',status:0},{name:'other',status:1},{name:'__wpt_custom_sentinel__',status:1,message:'setup failed'}]){const rows=[existing,bad];assert.equal(consumeCustomEventSentinel(rows,1),false);assert.equal(rows.length,2);}
});

test('CustomEvent WPT sentinel catches non-firing and swallowed assertions', {skip:!process.env.WPT_ROOT}, async () => {
  const vm=await import('node:vm');const {createEnvironment}=await import('../../../src/runtime/index.mjs');const {CUSTOM_EVENT_SENTINEL,consumeCustomEventSentinel}=await import('./npm-window-events.mjs');
  const harness=readFileSync(join(process.env.WPT_ROOT,'resources/testharness.js'),'utf8');
  for(const mode of ['normal','no-dispatch','swallowed','setup-throws']) {
    const env=createEnvironment('<!doctype html>'),sandbox={};for(const key of env.globalKeys) if(typeof key==='string'){try{sandbox[key]=env.window[key]}catch{}}
    const context=vm.createContext(sandbox);context.window=context.self=context.parent=context.top=context.globalThis=env.window;Object.assign(context,{setTimeout:()=>1,clearTimeout:()=>{},setInterval:()=>1,clearInterval:()=>{}});
    try {
      vm.runInContext(harness,context);for(const key of Object.getOwnPropertyNames(env.window)) if(!(key in context)){try{context[key]=env.window[key]}catch{}} const results=[];context.add_result_callback(t=>results.push({name:t.name,status:t.status,message:t.message}));
      if(mode==='no-dispatch'){const create=env.document.createElement.bind(env.document);env.document.createElement=(...args)=>{const el=create(...args);el.dispatchEvent=()=>true;return el};}
      if(mode==='swallowed')context.assert_unreached=()=>{};
      if(mode==='setup-throws')env.document.createEvent=()=>{throw Error('setup failed')};
      vm.runInContext(CUSTOM_EVENT_SENTINEL,context);assert.equal(consumeCustomEventSentinel(results,0),mode==='normal');
    } finally {env.reset?.();}
  }
});
test('listener delivery proof rejects swallowed dispatch, plain errors and untrusted replay',async()=>{
 const {createEnvironment}=await import('../../../src/runtime/index.mjs');
 const {listenerThrowReachesHost}=await import('./npm-window-events.mjs');
 const env=createEnvironment(),target=env.document.createElement('i');
 try {
  assert.equal(listenerThrowReachesHost(env,target),true);
  const original=target.dispatchEvent;
  target.dispatchEvent=()=>true;assert.equal(listenerThrowReachesHost(env,target),false);
  target.dispatchEvent=event=>{
   for(const listener of target.__listeners.get(event.type).slice()){
    try{listener.callback.call(target,event);}catch(error){env.window.dispatchEvent(new env.window.ErrorEvent('error',{error}));}
   }
   return true;
  };
  assert.equal(listenerThrowReachesHost(env,target),false);
  target.dispatchEvent=original;
  assert.equal(listenerThrowReachesHost(env,target),true);
  assert.equal(listenerThrowReachesHost(env,{addEventListener(){},removeEventListener(){},dispatchEvent(){}}),false);
 }finally{env.reset();}
});
