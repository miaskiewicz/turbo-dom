import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { CASES, INERT_IMAGE_SOURCE, inertImageSource } from './inert-image-node.mjs';
import { unsupportedCapability } from '../battery-run.mjs';
import { plan } from '../battery-plan.mjs';
import { dispatch } from '../dispatch.mjs';
import { NODE_DOCUMENT_CASES } from '../nodes-document-worker.mjs';
test('inert image preflight is pinned and routes the exact fixture', () => {
  assert.equal(inertImageSource(INERT_IMAGE_SOURCE, Buffer.from('<img src=x>')), false);
  assert.equal(inertImageSource('dom/other.html', Buffer.from('<img>')), false);
  assert.equal(unsupportedCapability('<img src=x>'), 'external, base or nested browsing resource');
  const row=CASES[0],url='/'+row.path;
  const [normal,query]=plan([{path:row.path,type:'testharness',variants:[{url},{url:url+'?x=1'}]}], CASES);
  assert.equal(dispatch(normal,'browserEnv',{documentProbe:'/probe'},NODE_DOCUMENT_CASES).script,'nodes-document-worker.mjs');
  assert.equal(dispatch(normal,'chrome',{chrome:'/chrome',playwright:'/playwright'}).script,'chrome-worker.mjs');
  assert.equal(dispatch(query,'browserEnv',{documentProbe:'/probe'},NODE_DOCUMENT_CASES),null);
});
