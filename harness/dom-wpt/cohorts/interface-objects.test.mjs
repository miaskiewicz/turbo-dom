import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { CASES, INTERFACE_OBJECTS } from './interface-objects.mjs';
import { plan, provisionalHost } from '../battery-plan.mjs';
import { dispatch } from '../dispatch.mjs';
test('interface fixture uses only its reviewed Window hosts', () => {
  const url='/'+INTERFACE_OBJECTS;
  const [normal,query]=plan([{path:INTERFACE_OBJECTS,type:'testharness',variants:[{url},{url:url+'?x=1'}]}],CASES);
  const worker=dispatch(normal,'npm',{});
  assert.equal(worker.script,'npm-window-event-worker.mjs');
  assert.equal(provisionalHost('npm',worker),'split-window');
  assert.equal(dispatch(normal,'browserEnv',{documentProbe:'/probe'}).script,'events-document-worker.mjs');
  assert.equal(dispatch(normal,'chrome',{chrome:'/chrome',playwright:'/playwright'}).script,'chrome-worker.mjs');
  for(const engine of ['npm','browserEnv','chrome']) assert.equal(dispatch(query,engine,{documentProbe:'/probe',chrome:'/chrome',playwright:'/playwright'}),null);
});

test('native interface fixture uses a provisional precreated load event', () => {
  const url='/'+INTERFACE_OBJECTS;
  const [normal]=plan([{path:INTERFACE_OBJECTS,type:'testharness',variants:[{url}]}],CASES);
  const route=dispatch(normal,'browserEnv',{documentProbe:'/probe'});
  assert.equal(route.script,'events-document-worker.mjs');
  assert.equal(provisionalHost('browserEnv',route),'precreated-load-event');
});
