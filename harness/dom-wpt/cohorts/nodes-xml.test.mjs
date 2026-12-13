import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { CASES, NODE_XML_CHROME_CASES, NODE_XML_BROWSER_ENV_CASES } from './nodes-xml.mjs';
import { plan } from '../battery-plan.mjs';
import { dispatch } from '../dispatch.mjs';

test('reviewed XML nodes use matching hosts and exact variants', () => {
  assert.equal(new Set(NODE_XML_CHROME_CASES).size, NODE_XML_CHROME_CASES.length);
  for (const row of CASES) {
    assert.deepEqual(row.support, { npm:'unsupported', browserEnv:NODE_XML_BROWSER_ENV_CASES.includes(row.path)?'reviewed':'unsupported', chrome:'reviewed' });
    const [normal, query] = plan([{path:row.path,type:'testharness',variants:[{url:`/${row.path}`},{url:`/${row.path}?x=1`}]}], [row]);
    assert.equal(dispatch(normal, 'chrome', {chrome:'/chrome',playwright:'/playwright'}).script, 'xml-chrome-worker.mjs');
    assert.equal(dispatch(query, 'chrome', {chrome:'/chrome',playwright:'/playwright'}), null);
    assert.equal(dispatch(normal, 'browserEnv', {documentProbe:'/probe'})?.script ?? null, NODE_XML_BROWSER_ENV_CASES.includes(row.path)?'xml-browser-env-worker.mjs':null);
    assert.equal(dispatch(query, 'browserEnv', {documentProbe:'/probe'}), null);
    assert.equal(dispatch(normal, 'npm', {}), null);
  }
});
