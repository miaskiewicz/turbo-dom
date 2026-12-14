import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { CASES } from './native-node-extra.mjs';
import { plan } from '../battery-plan.mjs';
import { dispatch } from '../dispatch.mjs';
import { NODE_DOCUMENT_CASES } from '../nodes-document-worker.mjs';
test('native node fixtures require exact authored-document routes', () => {
  for(const row of CASES){
    const url='/'+row.path;
    const [normal,query]=plan([{path:row.path,type:'testharness',variants:[{url},{url:url+'?x=1'}]}], CASES);
    assert.equal(dispatch(normal,'browserEnv',{documentProbe:'/probe'},NODE_DOCUMENT_CASES).script,'nodes-document-worker.mjs');
    assert.equal(dispatch(normal,'chrome',{chrome:'/chrome',playwright:'/playwright'}).script,'chrome-worker.mjs');
    assert.equal(dispatch(query,'browserEnv',{documentProbe:'/probe'},NODE_DOCUMENT_CASES),null);
    assert.equal(dispatch(query,'chrome',{chrome:'/chrome',playwright:'/playwright'}),null);
  }
});
