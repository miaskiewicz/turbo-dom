import { test } from 'node:test';
import assert from 'node:assert/strict';
import { CASES, OBSERVABLE_WINDOW_CASES } from './observable-window.mjs';
import { collectApprovals, isReviewed } from '../battery-plan.mjs';

test('Observable review covers only exact generated Window variants', () => {
  assert.equal(OBSERVABLE_WINDOW_CASES.length, 7);
  assert.equal(new Set(OBSERVABLE_WINDOW_CASES).size, OBSERVABLE_WINDOW_CASES.length);
  const approvals = collectApprovals(CASES);
  for (const path of OBSERVABLE_WINDOW_CASES) for (const engine of ['npm','browserEnv','chrome']) {
    assert.equal(isReviewed(approvals, path, `/${path.replace(/\.js$/, '.html')}`, engine), true);
    assert.equal(isReviewed(approvals, path, `/${path.replace(/\.js$/, '.worker.html')}`, engine), false);
    assert.equal(isReviewed(approvals, path, `/${path.replace(/\.js$/, '.sharedworker.html')}`, engine), false);
  }
});
