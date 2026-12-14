import { test } from 'node:test';
import assert from 'node:assert/strict';
import { CASES, NODE_MOVE_BEFORE_CASES, NODE_MOVE_BEFORE_CHROME_CASES, NAMED_GLOBAL_CASES } from './nodes-move-before.mjs';
import { NODE_DOCUMENT_CASES } from '../nodes-document-worker.mjs';

test('reviewed moveBefore fixtures route to the document worker', () => {
  assert.equal(new Set(NODE_MOVE_BEFORE_CASES).size, 3);
  for (const row of CASES.filter(row => NODE_MOVE_BEFORE_CASES.includes(row.path))) {
    assert.ok(NODE_DOCUMENT_CASES.includes(row.path));
    assert.equal(row.support.browserEnv, 'reviewed');
    assert.equal(row.support.chrome, 'reviewed');
    assert.equal(row.support.npm, 'unreviewed');
  }
});

test('other named-window fixtures remain Chrome-only', () => {
  assert.equal(NODE_MOVE_BEFORE_CHROME_CASES.length, 3);
  for (const row of CASES.filter(row => NODE_MOVE_BEFORE_CHROME_CASES.includes(row.path))) {
    assert.equal(row.support.chrome, 'reviewed');
    assert.equal(row.support.browserEnv, 'unreviewed');
    assert.equal(row.support.npm, 'unreviewed');
    assert.ok(!NODE_DOCUMENT_CASES.includes(row.path));
  }
});


test('only frame-free dir and lang fixtures use provisional npm ID bindings', async () => {
  const {plan,provisionalHost}=await import('../battery-plan.mjs');
  const {dispatch}=await import('../dispatch.mjs');
  const {CASES:STAGED}=await import('./staged-frames.mjs');
  for(const file of NAMED_GLOBAL_CASES) {
    const [normal,query]=plan([{path:file,type:'testharness',variants:[{url:'/'+file},{url:'/'+file+'?q'}]}],[...CASES,...STAGED]);
    const worker=dispatch(normal,'npm',{});
    if(file.endsWith('/nonce.html')) assert.equal(worker,null);
    else {assert.equal(worker.script,'npm-window-event-worker.mjs');assert.equal(provisionalHost('npm',worker),'split-window');}
    assert.equal(dispatch(query,'npm',{}),null);
  }
});
