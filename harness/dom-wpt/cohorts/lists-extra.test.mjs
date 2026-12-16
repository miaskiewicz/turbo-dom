import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import {TOKENLIST_ITERATION_SOURCE} from '../tokenlist-iteration-proof.mjs';
import { CASES } from './lists-extra.mjs';
import { plan } from '../battery-plan.mjs';
import { dispatch } from '../dispatch.mjs';
import { NODE_DOCUMENT_CASES } from '../nodes-document-worker.mjs';

test('reviewed lists use original authored documents and exact variants', () => {
  for (const row of CASES) {
    const url = '/' + row.path;
    const [normal, query] = plan([{path:row.path,type:'testharness',variants:[{url},{url:url+'?x=1'}]}], CASES);
    assert.equal(dispatch(normal, 'browserEnv', {documentProbe:'/probe'}, NODE_DOCUMENT_CASES).script, 'nodes-document-worker.mjs');
    const npm=dispatch(normal, 'npm', {}, NODE_DOCUMENT_CASES);
    assert.equal(npm.script,row.path===TOKENLIST_ITERATION_SOURCE?'npm-event-same-realm-worker.mjs':'worker.mjs');
    assert.deepEqual(npm.args,[row.path]);
    assert.equal(dispatch(normal, 'chrome', {chrome:'/chrome',playwright:'/playwright'}, NODE_DOCUMENT_CASES).script, 'chrome-worker.mjs');
    for (const engine of ['browserEnv','npm','chrome']) assert.equal(dispatch(query, engine, {documentProbe:'/probe',chrome:'/chrome',playwright:'/playwright'}, NODE_DOCUMENT_CASES), null);
  }
});
