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
