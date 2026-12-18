import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { CASES } from './nodes-generated-extra.mjs';
import { plan } from '../battery-plan.mjs';
import { dispatch } from '../dispatch.mjs';

test('reviewed generated nodes use only the default Window route', () => {
  for (const row of CASES) {
    const url = '/' + row.path.replace(/\.js$/, '.html');
    const [normal, query] = plan([{path:row.path,type:'testharness',variants:[{url},{url:url+'?x=1'}]}], CASES);
    assert.equal(dispatch(normal, 'browserEnv', {probe:'/probe'})?.script ?? null, row.support.browserEnv === 'reviewed' ? 'browser-env-generated.mjs' : null);
    assert.equal(dispatch(normal, 'chrome', {chrome:'/chrome',playwright:'/playwright'}).script, 'generated-chrome-worker.mjs');
    assert.equal(dispatch(query, 'browserEnv', {probe:'/probe'}), null);
    assert.equal(dispatch(query, 'chrome', {chrome:'/chrome',playwright:'/playwright'}), null);
    assert.equal(dispatch(normal, 'npm', {})?.script ?? null, row.support.npm === 'reviewed' ? 'nodes-generated-worker.mjs' : null);
  }
});
