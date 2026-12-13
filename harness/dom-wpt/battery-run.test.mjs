import { test } from 'node:test';
import assert from 'node:assert/strict';
import { dispatch } from './battery-run.mjs';
const support = { npm:'reviewed', chrome:'reviewed', browserEnv:'reviewed' };
const tools = { chrome:'/chrome',playwright:'/pw',probe:'/probe',documentProbe:'/document' };
test('dispatch keeps engines, formats and unsupported rows separate', () => {
  const html = { source:'dom/example.html',url:'/dom/example.html',support };
  assert.equal(dispatch(html,'npm',tools).script, 'worker.mjs');
  assert.equal(dispatch(html,'chrome',tools).script, 'chrome-worker.mjs');
  assert.equal(dispatch(html,'browserEnv',tools).script, 'browser-env-worker.mjs');
  assert.equal(dispatch(html,'browserEnv',tools,['dom/example.html']).script, 'nodes-document-worker.mjs');
  const js = { source:'dom/example.window.js',url:'/dom/example.window.html',support };
  assert.equal(dispatch(js,'npm',tools).script, 'nodes-generated-worker.mjs');
  assert.equal(dispatch(js,'chrome',tools).script, 'generated-chrome-worker.mjs');
  assert.equal(dispatch(js,'browserEnv',tools).script, 'browser-env-generated.mjs');
  assert.equal(dispatch({...html,support:{...support,npm:'unsupported'}},'npm',tools), null);
  assert.equal(dispatch({...html,url:'/dom/example.html?q=1'},'npm',tools), null);
  assert.equal(dispatch(html,'chrome',{}), null);
});
