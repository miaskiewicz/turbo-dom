import { test } from 'node:test';
import assert from 'node:assert/strict';
import { CASES, OBSERVABLE_ASYNC_CASES } from './observable-async-window.mjs';
import { REVIEWED_ASYNC_BLOBS, generatedWindow, gitBlobHash } from '../generated-window.mjs';
import { collectApprovals, isReviewed } from '../battery-plan.mjs';

test('promise Observable routes are exact Window variants and omit npm', () => {
  assert.equal(OBSERVABLE_ASYNC_CASES.length, 7);
  assert.equal(new Set(OBSERVABLE_ASYNC_CASES).size, 7);
  const approvals=collectApprovals(CASES);
  for(const path of OBSERVABLE_ASYNC_CASES) {
    const url=`/${path.replace(/\.js$/,'.html')}`;
    assert.equal(isReviewed(approvals,path,url,'browserEnv'),true);
    assert.equal(isReviewed(approvals,path,url,'chrome'),true);
    assert.equal(isReviewed(approvals,path,url,'npm'),false);
    assert.equal(isReviewed(approvals,path,`/${path.replace(/\.js$/,'.worker.html')}`,'browserEnv'),false);
    assert.match(REVIEWED_ASYNC_BLOBS[path],/^[0-9a-f]{40}$/);
    assert.throws(()=>generatedWindow(path,url,'promise_test(async()=>{})'));
  }
});
