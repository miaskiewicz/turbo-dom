import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { CASES, EVENT_PATH_REMOVED } from './event-path-removed.mjs';
import { plan } from '../battery-plan.mjs';
import { dispatch } from '../dispatch.mjs';
test('event path fixture routes only its reviewed document variant', () => {
  const url='/'+EVENT_PATH_REMOVED;
  const [normal,query]=plan([{path:EVENT_PATH_REMOVED,type:'testharness',variants:[{url},{url:url+'?x=1'}]}],CASES);
  assert.equal(dispatch(normal,'npm',{}).script,'worker.mjs');
  assert.equal(dispatch(normal,'browserEnv',{documentProbe:'/probe'}).script,'events-document-worker.mjs');
  assert.equal(dispatch(normal,'chrome',{chrome:'/chrome',playwright:'/playwright'}).script,'chrome-worker.mjs');
  for(const engine of ['npm','browserEnv','chrome']) assert.equal(dispatch(query,engine,{documentProbe:'/probe',chrome:'/chrome',playwright:'/playwright'}),null);
});
