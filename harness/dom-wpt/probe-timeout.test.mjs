import { test } from 'node:test';
import assert from 'node:assert/strict';
import { probeTimeoutResult } from './probe-timeout.mjs';

test('native timeout retains input evidence and other errors are not timeouts', () => {
  const resources={'dom/test.html':'hash'};
  assert.deepEqual(probeTimeoutResult({error:{code:'ETIMEDOUT'}},'dom/test.html',resources), {file:'dom/test.html',resources,outcome:'timeout',reason:'native probe timed out',results:[],complete:null});
  assert.equal(probeTimeoutResult({error:{code:'ENOENT'}},'dom/test.html',resources),null);
  assert.equal(probeTimeoutResult({status:1},'dom/test.html',resources),null);
});
