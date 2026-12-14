import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { CASES } from './observer-overlap.mjs';
import { plan } from '../battery-plan.mjs';
import { dispatch } from '../dispatch.mjs';
import { NODE_DOCUMENT_CASES } from '../nodes-document-worker.mjs';

test('observer takeRecords fixture uses the authored document', () => {
  const row=CASES[0], url='/'+row.path;
  const [normal, query]=plan([{path:row.path,type:'testharness',variants:[{url},{url:url+'?x=1'}]}], CASES);
  assert.equal(dispatch(normal,'browserEnv',{documentProbe:'/probe'},NODE_DOCUMENT_CASES).script,'nodes-document-worker.mjs');
  assert.equal(dispatch(normal,'npm',{}).script,'worker.mjs');
  assert.equal(dispatch(normal,'chrome',{chrome:'/chrome',playwright:'/playwright'}).script,'chrome-worker.mjs');
  for(const engine of ['browserEnv','npm','chrome']) assert.equal(dispatch(query,engine,{documentProbe:'/probe',chrome:'/chrome',playwright:'/playwright'},NODE_DOCUMENT_CASES),null);
});
