import { test } from 'node:test';
import assert from 'node:assert/strict';
import { CASES } from './events.mjs';

test('event and abort inventory is unique and explicit for each engine', () => {
  assert.ok(CASES.length > 150);
  assert.equal(new Set(CASES.map(item => item.path)).size, CASES.length);
  for (const item of CASES) {
    assert.match(item.path, /^dom\/(events|abort)\//);
    assert.ok(item.reason);
    for (const engine of ['npm', 'browserEnv', 'chrome']) {
      assert.ok(['reviewed', 'unreviewed', 'unsupported'].includes(item.support[engine]), item.path);
    }
  }
});

test('unmodeled generated and frame tests never become reviewed', () => {
  const find = path => CASES.find(item => item.path === path);
  const generated = find('dom/abort/event.any.js');
  assert.deepEqual(Object.values(generated.support), ['unreviewed', 'unreviewed', 'unreviewed']);
  assert.deepEqual(find('dom/abort/reason-constructor.html').support,
    { npm: 'unsupported', browserEnv: 'unsupported', chrome: 'unreviewed' });
  for (const path of ['dom/events/EventListener-addEventListener.sub.window.js']) {
    assert.ok(find(path), path);
    assert.deepEqual(Object.values(find(path).support), ['unsupported', 'unsupported', 'unsupported']);
  }
  assert.deepEqual(find('dom/events/CustomEvent.html').support,
    { npm: 'reviewed', browserEnv: 'reviewed', chrome: 'reviewed' });
  assert.equal(find('dom/events/Event-cancelBubble.html').support.browserEnv, 'reviewed');
});


test('only reviewed generated Window variants are admitted', () => {
  const find = path => CASES.find(item => item.path === path);
  const event = find('dom/abort/event.any.js');
  assert.deepEqual(event.variants[0], {
    url: '/dom/abort/event.any.html',
    support: { npm: 'reviewed', browserEnv: 'reviewed', chrome: 'reviewed' },
    reason: 'Synchronous abort events use Node host constructors; npm results remain provisional.',
  });
  for (const item of CASES) {
    for (const variant of item.variants ?? []) {
      assert.equal(variant.url, `/${item.path.replace(/\.js$/, '.html')}`);
      assert.doesNotMatch(variant.url, /\.(?:worker|sharedworker|serviceworker)\.html$/);
    }
  }
  assert.equal(find('dom/abort/timeout.any.js').variants[0].support.chrome, 'reviewed');
  assert.equal(find('dom/abort/timeout.any.js').variants[0].support.browserEnv, 'reviewed');
  assert.equal(find('dom/events/AddEventListenerOptions-once.any.js').variants[0].support.npm, 'reviewed');
  assert.equal(find('dom/events/event-global-set-before-handleEvent-lookup.window.js').variants[0].support.npm, 'reviewed');
  assert.equal(find('dom/events/Body-FrameSet-Event-Handlers.html').support.browserEnv, 'reviewed');
  assert.equal(find('dom/events/Body-FrameSet-Event-Handlers.html').support.npm, 'unsupported');
  assert.equal(find('dom/events/Event-dispatch-click.tentative.html').support.npm, 'reviewed');
  assert.equal(find('dom/events/EventTarget-this-of-listener.html').support.browserEnv, 'reviewed');
  assert.equal(find('dom/events/KeyEvent-initKeyEvent.html').support.browserEnv, 'reviewed');
  assert.equal(find('dom/events/label-default-action.html').support.npm, 'reviewed');
  assert.equal(find('dom/events/non-cancelable-when-passive/synthetic-events-cancelable.html').support.npm, 'reviewed');
  assert.equal(find('dom/events/non-cancelable-when-passive/synthetic-events-cancelable.html').support.browserEnv, 'reviewed');
  assert.equal(find('dom/events/legacy-pre-activation-behavior.window.js').variants[0].support.browserEnv, 'reviewed');
  assert.equal(find('dom/events/Event-dispatch-other-document.html').support.npm, 'reviewed');
  assert.equal(find('dom/events/Event-dispatch-detached-input-and-change.html').support.browserEnv, 'reviewed');
  assert.equal(find('dom/events/remove-all-listeners.html').support.npm, 'reviewed');
  assert.equal(find('dom/events/passive-by-default.html').support.npm, 'unsupported');
  assert.equal(find('dom/events/passive-by-default.html').support.browserEnv, 'reviewed');
  assert.equal(find('dom/events/event-handler-attribute-replace-preserves-passive.html').support.browserEnv, 'reviewed');
  assert.equal(find('dom/events/Event-propagation.html').support.npm, 'reviewed');
  assert.equal(find('dom/events/EventListenerOptions-capture.html').support.browserEnv, 'reviewed');
  assert.equal(find('dom/events/window-composed-path.html').support.npm, 'reviewed');
  assert.equal(find('dom/events/window-composed-path.html').support.browserEnv, 'reviewed');
  assert.equal(find('dom/events/Event-type.html').support.npm, 'reviewed');
  assert.equal(find('dom/events/Event-dispatch-target-moved.html').support.chrome, 'reviewed');
  assert.equal(find('dom/events/Event-dispatch-target-moved.html').support.npm, 'reviewed');
  assert.equal(find('dom/events/Event-dispatch-target-moved.html').support.browserEnv, 'reviewed');
  assert.equal(find('dom/events/Event-dispatch-order-at-target.html').support.browserEnv, 'reviewed');
});


test('srcElement listener fixture is reviewed with guarded local hosts', () => {
  const row=CASES.find(x=>x.path==='dom/events/event-src-element-nullable.html');
  assert.deepEqual(row.support,{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'});
});


test('combined cohorts route guarded srcElement hosts', async () => {
  const {readCohorts,plan}=await import('../battery-plan.mjs');const {dispatch}=await import('../dispatch.mjs');const {fileURLToPath}=await import('node:url');
  const file='dom/events/event-src-element-nullable.html',cohorts=await readCohorts(fileURLToPath(new URL('.',import.meta.url)));
  const [row]=plan([{path:file,type:'testharness',variants:[{url:'/'+file}]}],cohorts);
  assert.deepEqual(row.support,{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'});
  assert.ok(dispatch(row,'npm',{}));assert.equal(dispatch(row,'browserEnv',{documentProbe:'probe'}).script,'events-document-worker.mjs');
});

test('combined plan guards native window error listener and holds npm', async()=>{
 const {readCohorts,plan}=await import('../battery-plan.mjs');const {dispatch}=await import('../dispatch.mjs');const {fileURLToPath}=await import('node:url');
 const file='dom/events/window-event-restored-after-throwing-onerror.html',cohorts=await readCohorts(fileURLToPath(new URL('.',import.meta.url)));
 const [row]=plan([{path:file,type:'testharness',variants:[{url:'/'+file}]}],cohorts);
 assert.deepEqual(row.support,{npm:'unsupported',browserEnv:'reviewed',chrome:'reviewed'});
 assert.equal(dispatch(row,'npm',{}),null);assert.equal(dispatch(row,'browserEnv',{documentProbe:'probe'}).script,'events-document-worker.mjs');
});

test('direct npm window worker holds missed-listener fixture', async()=>{
  const {spawnSync}=await import('node:child_process');const {fileURLToPath}=await import('node:url');
  const worker=fileURLToPath(new URL('../npm-window-event-worker.mjs',import.meta.url));
  const root=process.env.WPT_TEST_ROOT;if(!root)return;
  const file='dom/events/window-event-restored-after-throwing-onerror.html';
  const run=spawnSync(process.execPath,[worker,root,file],{encoding:'utf8',timeout:5000});
  assert.equal(run.status,0,run.stderr);assert.equal(JSON.parse(run.stdout).outcome,'unsupported');
});

test('combined plan routes guarded window composed-path',async()=>{const {readCohorts,plan}=await import('../battery-plan.mjs');const {dispatch}=await import('../dispatch.mjs');const {fileURLToPath}=await import('node:url');const file='dom/events/window-composed-path.html',cohorts=await readCohorts(fileURLToPath(new URL('.',import.meta.url)));const [row]=plan([{path:file,type:'testharness',variants:[{url:'/'+file}]}],cohorts);assert.deepEqual(row.support,{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'});assert.equal(dispatch(row,'browserEnv',{documentProbe:'probe'}).script,'events-document-worker.mjs');assert.equal(dispatch(row,'npm',{}).script,'npm-window-event-worker.mjs');});

test('combined plan routes both guarded init event sources', async()=>{
 const {readCohorts,plan}=await import('../battery-plan.mjs');const {dispatch}=await import('../dispatch.mjs');const {fileURLToPath}=await import('node:url');
 const cohorts=await readCohorts(fileURLToPath(new URL('.',import.meta.url)));
 for(const file of ['dom/events/Event-initEvent.html','dom/events/Event-init-while-dispatching.html']) {
  const [row]=plan([{path:file,type:'testharness',variants:[{url:'/'+file}]}],cohorts);
  assert.deepEqual(row.support,{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'});
  assert.equal(dispatch(row,'npm',{}).script,file.endsWith('Event-initEvent.html')?'npm-event-same-realm-worker.mjs':'npm-window-event-worker.mjs');assert.equal(dispatch(row,'browserEnv',{documentProbe:'probe'}).script,'events-synchronous-async-worker.mjs');
 }
});

test('all held listener fixtures stay out of both local routes',async()=>{
 const {HELD_LISTENER_SOURCES}=await import('../listener-held.mjs');const {readCohorts,plan}=await import('../battery-plan.mjs');const {dispatch}=await import('../dispatch.mjs');const {fileURLToPath}=await import('node:url');const cohorts=await readCohorts(fileURLToPath(new URL('.',import.meta.url)));
 for(const path of HELD_LISTENER_SOURCES){const url='/'+path.replace(/\.js$/,'.html');const [row]=plan([{path,type:'testharness',variants:[{url}]}],cohorts);assert.deepEqual(row.support,{npm:'unsupported',browserEnv:'unsupported',chrome:'reviewed'},path);for(const engine of ['npm','browserEnv'])assert.equal(dispatch({...row,support:{...row.support,[engine]:'reviewed'}},engine,{documentProbe:'probe',probe:'probe'}),null);}
});

test('npm-only listener hold keeps native guard and Chrome route',async()=>{
 const {readCohorts,plan}=await import('../battery-plan.mjs');const {dispatch}=await import('../dispatch.mjs');const {fileURLToPath}=await import('node:url');const path='dom/events/EventTarget-this-of-listener.html',url='/'+path,cohorts=await readCohorts(fileURLToPath(new URL('.',import.meta.url)));
 const [row]=plan([{path,type:'testharness',variants:[{url}]}],cohorts);assert.deepEqual(row.support,{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'});assert.equal(dispatch(row,'npm',{}).script,'worker.mjs');
});


test('combined plan admits guarded detached activation for all engines', async()=>{const {readCohorts,plan}=await import('../battery-plan.mjs');const {dispatch}=await import('../dispatch.mjs');const {fileURLToPath}=await import('node:url');const file='dom/events/Event-dispatch-detached-input-and-change.html',cohorts=await readCohorts(fileURLToPath(new URL('.',import.meta.url)));const [row]=plan([{path:file,type:'testharness',variants:[{url:'/'+file}]}],cohorts);assert.deepEqual(row.support,{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'});assert.equal(dispatch(row,'browserEnv',{documentProbe:'probe'}).script,'events-document-worker.mjs');assert.ok(dispatch(row,'npm',{}));});


for(const [label,file,legacyModel] of [
 ['passive','dom/observable/tentative/observable-event-target.window.js','observable-passive-guard'],
 ['map','dom/observable/tentative/observable-map.any.js','observable-map-guard'],
]) test(`observable ${label} guard requires the current frozen Window route and receipt`,async()=>{
 const {heldListener}=await import('../listener-held.mjs');
 const {validWindowHost}=await import('./npm-window-events.mjs');
 const {observableEvidence,observableExecutedSourceSha256}=await import('../npm-observable-same-realm.mjs');
 const {OBSERVABLE_PASSIVE_GUARD}=await import('../observable-passive-guard.mjs');
 const {OBSERVABLE_MAP_GUARD}=await import('../observable-map-guard.mjs');
 const {readCohorts,plan}=await import('../battery-plan.mjs');
 const {dispatch}=await import('../dispatch.mjs');const {fileURLToPath}=await import('node:url');
 const guard=label==='passive'?OBSERVABLE_PASSIVE_GUARD:OBSERVABLE_MAP_GUARD;
 const url='/'+file.replace(/\.js$/,'.html'),cohorts=await readCohorts(fileURLToPath(new URL('.',import.meta.url)));
 const [row]=plan([{path:file,type:'testharness',variants:[{url}]}],cohorts);
 assert.deepEqual(row.support,{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'});
 for(const engine of ['npm','browserEnv']) {
  assert.equal(heldListener(engine,file),false);assert.equal(validWindowHost(engine,{file}),false);
  const legacy={file,windowHost:{model:legacyModel,assertion:guard}};
  assert.equal(validWindowHost(engine,legacy),engine==='browserEnv');
  const route=dispatch(row,engine,{documentProbe:'probe',probe:'probe'});
  assert.equal(route.script,engine==='npm'?'npm-event-same-realm-worker.mjs':'browser-env-generated.mjs');
  assert.deepEqual(route.args,engine==='npm'?[file]:[file,url,'probe']);
  assert.equal(dispatch({...row,url:url+'?changed=1'},engine,{probe:'probe'}),null);
 }
 const receipt={file,clock:'node-real',outputSuppressed:true,executedSourceSha256:observableExecutedSourceSha256(file),windowHost:observableEvidence(file)};
 assert.equal(validWindowHost('npm',receipt),true);
 for(const [key,value]of [['clock','virtual'],['outputSuppressed',false],['executedSourceSha256','forged']]) {
  const missing={...receipt};delete missing[key];assert.equal(validWindowHost('npm',missing),false,key);
  assert.equal(validWindowHost('npm',{...receipt,[key]:value}),false,key);
 }
 for(const key of Object.keys(receipt.windowHost)) {
  const missing={...receipt,windowHost:{...receipt.windowHost}};delete missing.windowHost[key];
  assert.equal(validWindowHost('npm',missing),false,key);
  assert.equal(validWindowHost('npm',{...receipt,windowHost:{...receipt.windowHost,[key]:'forged'}}),false,key);
 }
 assert.equal(validWindowHost('browserEnv',{file,windowHost:{model:legacyModel,assertion:'forged'}}),false);
});
