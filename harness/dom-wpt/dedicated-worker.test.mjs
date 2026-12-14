import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { dedicatedWorker } from './dedicated-worker.mjs';

test('rejects unknown and changed sources and incorrect variant', () => {
  assert.throws(() => dedicatedWorker('dom/a.any.js', '/dom/a.any.worker.html', ''));
  assert.throws(() => dedicatedWorker('dom/events/Event-constructors.any.js', '/dom/events/Event-constructors.any.worker.html', ''));
});
test('builds the official dedicated-worker host for the reviewed blob', {skip: !process.env.WPT_ROOT}, () => {
  const file = 'dom/events/Event-constructors.any.js';
  const source = readFileSync(`${process.env.WPT_ROOT}/${file}`, 'utf8');
  const entry = dedicatedWorker(file, `/${file.replace(/\.js$/, '.worker.html')}`, source);
  assert.match(entry.worker, /importScripts\('\/resources\/testharness.js'\)/);
  assert.match(entry.worker, /done\(\)/);
  assert.match(entry.html, /fetch_tests_from_worker\(new Worker/);
  assert.throws(() => dedicatedWorker(file, `/${file.replace(/\.js$/, '.html')}`, source));
});

test('reviewed synchronous Observable worker sources stay exact', {skip: !process.env.WPT_ROOT}, async () => {
  const { CASES } = await import('./cohorts/dedicated-workers.mjs');
  const { plan } = await import('./battery-plan.mjs');
  const { dispatch } = await import('./dispatch.mjs');
  for(const name of ['filter','map','flatMap','switchMap']) {
    const file=`dom/observable/tentative/observable-${name}.any.js`, variant=`/${file.replace(/\.js$/,'.worker.html')}`;
    const source=readFileSync(`${process.env.WPT_ROOT}/${file}`,'utf8');
    const entry=dedicatedWorker(file,variant,source);
    assert.match(entry.worker,/importScripts/);
    assert.throws(()=>dedicatedWorker(file,variant,source+' '));
    const [row]=plan([{path:file,type:'testharness',variants:[{url:variant}]}],CASES);
    assert.equal(dispatch(row,'chrome',{chrome:'/chrome',playwright:'/playwright'}).script,'dedicated-worker.mjs');
    assert.equal(dispatch(row,'npm',{}),null);
    assert.equal(dispatch(row,'browserEnv',{asyncProbe:'/probe'}),null);
  }
});

test('reviewed async Observable worker sources stay exact', {skip: !process.env.WPT_ROOT}, async () => {
  const { CASES } = await import('./cohorts/dedicated-workers.mjs');
  const { plan } = await import('./battery-plan.mjs');
  const { dispatch } = await import('./dispatch.mjs');
  const { isReviewedAsync } = await import('./battery-run.mjs');
  for(const name of ['catch','every','find','first','last','reduce','take']) {
    const file=`dom/observable/tentative/observable-${name}.any.js`, url=`/${file.replace(/\.js$/,'.worker.html')}`;
    const source=readFileSync(`${process.env.WPT_ROOT}/${file}`,'utf8');
    const entry=dedicatedWorker(file,url,source);
    assert.match(entry.worker,/importScripts/);
    assert.throws(()=>dedicatedWorker(file,url,source+' '));
    const [row]=plan([{path:file,type:'testharness',variants:[{url}]}],CASES);
    assert.equal(dispatch(row,'chrome',{chrome:'/chrome',playwright:'/playwright'}).script,'dedicated-worker.mjs');
    assert.equal(isReviewedAsync(row,'chrome',Buffer.from(source)),true);
    assert.equal(isReviewedAsync(row,'npm',Buffer.from(source)),false);
    assert.equal(isReviewedAsync({...row,url:url+'?x=1'},'chrome',Buffer.from(source)),false);
    assert.equal(isReviewedAsync(row,'chrome',Buffer.from(source+' ')),false);
    assert.equal(dispatch(row,'npm',{}),null);
    assert.equal(dispatch(row,'browserEnv',{asyncProbe:'/probe'}),null);
  }
});

test('worker-only async sources do not widen Window or other engines', {skip: !process.env.WPT_ROOT}, async () => {
  const { WORKER_EXTRA_ASYNC_BLOBS }=await import('./dedicated-worker.mjs');
  const { isReviewedAsync }=await import('./battery-run.mjs');
  const { generatedWindow }=await import('./generated-window.mjs');
  for(const file of Object.keys(WORKER_EXTRA_ASYNC_BLOBS)) {
    const source=readFileSync(`${process.env.WPT_ROOT}/${file}`,'utf8'),url=`/${file.replace(/\.js$/,'.worker.html')}`,row={source:file,url};
    assert.ok(dedicatedWorker(file,url,source));
    assert.throws(()=>dedicatedWorker(file,url,source+' '));
    assert.throws(()=>generatedWindow(file,`/${file.replace(/\.js$/,'.html')}`,source));
    assert.equal(isReviewedAsync(row,'chrome',Buffer.from(source)),true);
    assert.equal(isReviewedAsync(row,'npm',Buffer.from(source)),false);
    assert.equal(isReviewedAsync({...row,url:url+'?q'},'chrome',Buffer.from(source)),false);
    assert.equal(isReviewedAsync(row,'chrome',Buffer.from(source+' ')),false);
  }
});

test('abort and passive-event worker approvals remain exact', {skip: !process.env.WPT_ROOT}, async () => {
  const { isReviewedAsync }=await import('./battery-run.mjs');
  const files=['dom/abort/event.any.js','dom/abort/AbortSignal.any.js','dom/abort/timeout.any.js','dom/events/AddEventListenerOptions-passive.any.js'];
  for(const file of files) {
    const source=readFileSync(`${process.env.WPT_ROOT}/${file}`,'utf8'),url=`/${file.replace(/\.js$/,'.worker.html')}`,row={source:file,url};
    assert.ok(dedicatedWorker(file,url,source));
    assert.throws(()=>dedicatedWorker(file,url,source+' '));
    if(file !== 'dom/abort/event.any.js') {
      assert.equal(isReviewedAsync(row,'chrome',Buffer.from(source)),true);
      assert.equal(isReviewedAsync(row,'npm',Buffer.from(source)),false);
      assert.equal(isReviewedAsync({...row,url:url+'?q'},'chrome',Buffer.from(source)),false);
      assert.equal(isReviewedAsync(row,'chrome',Buffer.from(source+' ')),false);
    }
  }
});

test('abort worker accepts only its exact frozen resource closure', {skip: !process.env.WPT_ROOT}, async () => {
  const { validAbortWorkerResources }=await import('./dedicated-worker.mjs');
  const { SOURCE, HELPER }=await import('./abort-any-window.mjs');
  const paths=['/resources/testharness.js','/resources/testharnessreport.js','/'+HELPER,'/'+SOURCE];
  const resources=new Map(paths.map(path=>[path,readFileSync(process.env.WPT_ROOT+path)]));
  assert.equal(validAbortWorkerResources(SOURCE,resources),true);
  for(const path of paths) {
    const changed=new Map(resources);changed.set(path,Buffer.concat([changed.get(path),Buffer.from(' ')]));
    assert.equal(validAbortWorkerResources(SOURCE,changed),false,path);
  }
  assert.equal(validAbortWorkerResources(SOURCE,new Map([...resources,['/extra',Buffer.from('x')]])),false);
});

test('abort helper async exception is Chrome worker only', {skip: !process.env.WPT_ROOT}, async () => {
  const { preflightResource }=await import('./battery-run.mjs');
  const { loadOfficialManifest }=await import('./official-manifest.mjs');
  const { SOURCE }=await import('./abort-any-window.mjs');
  const { CASES }=await import('./cohorts/dedicated-workers.mjs');
  const { plan }=await import('./battery-plan.mjs');
  const { dispatch }=await import('./dispatch.mjs');
  const url=`/${SOURCE.replace(/\.js$/,'.worker.html')}`;
  const files=loadOfficialManifest(new URL('./official-dom-manifest.json',import.meta.url).pathname,process.env.WPT_ROOT);
  const tracked=new Set(files.map(x=>x.path)),row={source:SOURCE,url,type:'testharness'};
  assert.equal(preflightResource(process.env.WPT_ROOT,row,'chrome',tracked).status,'ready');
  assert.equal(preflightResource(process.env.WPT_ROOT,row,'npm',tracked).status,'unsupported');
  assert.equal(preflightResource(process.env.WPT_ROOT,row,'browserEnv',tracked).status,'unsupported');
  const [planned]=plan([{path:SOURCE,type:'testharness',variants:[{url}]}],CASES);
  assert.equal(dispatch(planned,'chrome',{chrome:'/c',playwright:'/p'}).script,'dedicated-worker.mjs');
  assert.equal(dispatch(planned,'npm',{}),null);
  assert.equal(dispatch(planned,'browserEnv',{asyncProbe:'/p'}),null);
});

test('global-error Observable cases run only as exact Chrome workers', {skip: !process.env.WPT_ROOT}, async () => {
  const { CASES }=await import('./cohorts/dedicated-workers.mjs');
  const { plan }=await import('./battery-plan.mjs');
  const { dispatch }=await import('./dispatch.mjs');
  for(const name of ['finally','inspect','constructor']) {
    const file=`dom/observable/tentative/observable-${name}.any.js`,url=`/${file.replace(/\.js$/,'.worker.html')}`;
    const source=readFileSync(`${process.env.WPT_ROOT}/${file}`,'utf8');
    assert.ok(dedicatedWorker(file,url,source));
    assert.throws(()=>dedicatedWorker(file,url,source+' '));
    const [row]=plan([{path:file,type:'testharness',variants:[{url}]}],CASES);
    assert.equal(dispatch(row,'chrome',{chrome:'/c',playwright:'/p'}).script,'dedicated-worker.mjs');
    assert.equal(dispatch(row,'npm',{}),null);
    assert.equal(dispatch(row,'browserEnv',{asyncProbe:'/p'}),null);
  }
});

test('interval approval remains restricted to the exact worker source', {skip: !process.env.WPT_ROOT}, async () => {
  const { assertSynchronousSource }=await import('./generated-window.mjs');
  const file='dom/observable/tentative/observable-takeUntil.any.js',url=`/${file.replace(/\.js$/,'.worker.html')}`;
  const source=readFileSync(`${process.env.WPT_ROOT}/${file}`,'utf8');
  assert.ok(dedicatedWorker(file,url,source));
  assert.throws(()=>dedicatedWorker(file,url,source+' '));
  assert.throws(()=>assertSynchronousSource('setInterval(() => {}, 1)',{allowAsync:true}));
  assert.throws(()=>assertSynchronousSource('fetch("/")',{allowAsync:true,allowInterval:true}));
});
