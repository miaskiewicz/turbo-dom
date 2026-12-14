import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { ABORT_PROOF_SOURCES, ABORT_PROOF_MODEL } from './abort-listener-proof.mjs';
import { HOST_ABORT_ASYNC, HOST_ABORT_PROVIDER, WINDOW_HOST_MODEL, validWindowHost } from './cohorts/npm-window-events.mjs';
import { dispatch } from './dispatch.mjs';
import { isReviewedAsync, preflightResource } from './battery-run.mjs';
import { provisionalHost } from './battery-plan.mjs';
import { heldListener } from './listener-held.mjs';
const support={npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'};
test('exact abort Window routes use provisional host evidence',()=>{
  for(const source of HOST_ABORT_ASYNC){
    const row={source,url:'/'+source.replace(/\.js$/,'.html'),support};
    const route=dispatch(row,'npm',{});
    if (heldListener('npm',source)) {
      assert.equal(route,null);
      assert.equal(validWindowHost('npm',{file:source,windowHost:{model:WINDOW_HOST_MODEL,abortProvider:HOST_ABORT_PROVIDER}}),false);
      continue;
    }
    assert.equal(route.script,'nodes-generated-worker.mjs');assert.equal(provisionalHost('npm',route),'split-window');
    assert.equal(validWindowHost('npm',{file:source,windowHost:{model:WINDOW_HOST_MODEL,abortProvider:HOST_ABORT_PROVIDER,...(ABORT_PROOF_SOURCES.includes(source)?{abortSentinel:ABORT_PROOF_MODEL}:{})}}),true);
    assert.equal(validWindowHost('npm',{file:source,windowHost:{model:WINDOW_HOST_MODEL}}),false);
    assert.equal(dispatch({...row,url:row.url+'?x=1'},'npm',{}),null);
    assert.equal(dispatch({...row,url:'/'+source.replace(/\.js$/,'.worker.html')},'npm',{}),null);
  }
});
test('pinned abort sources pass npm resource preflight only at reviewed bytes', {skip:!process.env.WPT_TEST_ROOT},()=>{
  for(const source of HOST_ABORT_ASYNC){
    const row={source,url:'/'+source.replace(/\.js$/,'.html'),support};
    assert.equal(preflightResource(process.env.WPT_TEST_ROOT,row,'npm',new Set()).status,'ready');
    if(!source.endsWith('abort-signal-any.any.js')) {
      const bytes=readFileSync(join(process.env.WPT_TEST_ROOT,source));
      assert.equal(isReviewedAsync(row,'npm',bytes),true);
      assert.equal(isReviewedAsync(row,'npm',Buffer.concat([bytes,Buffer.from(' ')])),false);
    }
  }
});
