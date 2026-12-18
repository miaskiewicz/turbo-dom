import { test } from 'node:test';
import assert from 'node:assert/strict';
import { CASES, EVENT_SYNC_BLOBS } from './cohorts/events-synchronous-async.mjs';
import { reviewedEventSource } from './events-synchronous-async-worker.mjs';

test('only the exact pinned event sources are admitted', () => {
  assert.equal(Object.keys(EVENT_SYNC_BLOBS).length, 7);
  for (const row of CASES) {
    assert.equal(row.variants[0].url, '/' + row.path);
    assert.equal(row.variants[0].support.browserEnv, 'reviewed');
    assert.equal(row.variants[0].support.chrome, 'reviewed');
    assert.match(EVENT_SYNC_BLOBS[row.path], /^[0-9a-f]{40}$/);
    assert.equal(reviewedEventSource(row.path, '<script>async_test(()=>fetch("/"))</script>'), false);
  }
  assert.equal(reviewedEventSource('dom/events/not-reviewed.html',''),false);
});

test('DOMContentLoaded fixture is source-pinned and provisional', async () => {
  const {DOMCONTENT_SOURCE}=await import('./cohorts/events-synchronous-async.mjs');
  const {validPrecreatedLoad}=await import('./cohorts/interface-objects.mjs');
  const {provisionalHost,plan}=await import('./battery-plan.mjs');
  const {dispatch}=await import('./dispatch.mjs');
  const file=DOMCONTENT_SOURCE,url='/'+file;
  const [row]=plan([{path:file,type:'testharness',variants:[{url}]}],CASES);
  assert.equal(dispatch(row,'npm',{}).script,'npm-window-event-worker.mjs');
  const route=dispatch(row,'browserEnv',{documentProbe:'/probe'});
  assert.equal(route.script,'events-synchronous-async-worker.mjs');
  assert.equal(provisionalHost('browserEnv',route),'synthetic-dom-content-loaded');
  assert.equal(validPrecreatedLoad('browserEnv',{file,loadHost:{model:'precreated-synthetic-load-event'}}),false);
  assert.equal(validPrecreatedLoad('browserEnv',{file,loadHost:{model:'synthetic-dom-content-loaded'}}),true);
});

test('native direct worker accepts exact pinned initEvent source',async()=>{
 const {readFileSync}=await import('node:fs');const root=process.env.WPT_TEST_ROOT;if(!root)return;
 const file='dom/events/Event-initEvent.html';assert.equal(reviewedEventSource(file,readFileSync(root+'/'+file,'utf8')),true);
});

test('lifecycle event runs before completion only for the pinned fixture', async () => {
  const vm=await import('node:vm');
  const {makeEventProbe}=await import('./events-synchronous-async-worker.mjs');
  const {DOMCONTENT_SOURCE}=await import('./cohorts/events-synchronous-async.mjs');
  const harness=`
    let completed;
    globalThis.setup=()=>{};
    globalThis.add_result_callback=()=>{};
    globalThis.add_completion_callback=fn=>completed=fn;
    globalThis.done=()=>{globalThis.order.push('done');completed([],{status:0})};
    globalThis.Event=class {constructor(type,init){this.type=type;this.bubbles=!!init?.bubbles}};
    globalThis.document={dispatchEvent(event){order.push(event.type+':'+event.bubbles);}};
    globalThis.dispatchEvent=event=>order.push(event.type);
    globalThis.order=[];
  `;
  for(const [file,expected] of [[DOMCONTENT_SOURCE,['DOMContentLoaded:true','done','load']],['dom/events/other.html',['done','load']]]) {
    const context={};
    const result=JSON.parse(await vm.runInNewContext(makeEventProbe(file,[harness]),context));
    assert.deepEqual(Array.from(context.order),expected);
    assert.equal(result.complete.status,0);
    assert.equal(result.outcome,undefined);
  }
  const context={};
  const result=JSON.parse(await vm.runInNewContext(makeEventProbe(DOMCONTENT_SOURCE,[harness,"document.dispatchEvent=()=>{throw Error('lifecycle failed')}"]),context));
  assert.equal(result.outcome,'harness-error');
  assert.equal(result.complete,null);
  assert.deepEqual(Array.from(context.order),['load']);
});
