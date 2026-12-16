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

test('Window EventTarget fixture requires the owned-global provisional npm host', async () => {
  const { WINDOW_EXTENDS_EVENT_TARGET }=await import('./event-path-removed.mjs');
  const { provisionalHost }=await import('../battery-plan.mjs');
  const url='/'+WINDOW_EXTENDS_EVENT_TARGET;
  const [normal,query]=plan([{path:WINDOW_EXTENDS_EVENT_TARGET,type:'testharness',variants:[{url},{url:url+'?x=1'}]}],CASES);
  const worker=dispatch(normal,'npm',{});
  assert.deepEqual(worker,{script:'npm-owned-global-worker.mjs',args:[WINDOW_EXTENDS_EVENT_TARGET]});
  assert.equal(provisionalHost('npm',worker),'owned-node-global-provisional');
  const {validWindowHost}=await import('./npm-window-events.mjs');
  assert.equal(validWindowHost('npm',{file:WINDOW_EXTENDS_EVENT_TARGET,windowHost:{model:'split-vm-global-real-window'}}),false);
  assert.equal(dispatch(normal,'browserEnv',{documentProbe:'/probe'}).script,'events-document-worker.mjs');
  assert.equal(dispatch(normal,'chrome',{chrome:'/chrome',playwright:'/playwright'}).script,'chrome-worker.mjs');
  for(const engine of ['npm','browserEnv','chrome']) assert.equal(dispatch(query,engine,{documentProbe:'/probe',chrome:'/chrome',playwright:'/playwright'}),null);
});
