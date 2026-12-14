import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { CASES } from './observer-async-native.mjs';
import { CHROME_ASYNC_NODES } from '../chrome-async-nodes.mjs';
import { REVIEWED_ASYNC_BLOBS } from '../generated-window.mjs';
import { plan } from '../battery-plan.mjs';
import { dispatch } from '../dispatch.mjs';
import { expectsVirtualClock, validVirtualClock } from '../virtual-clock-evidence.mjs';
import { NPM_OBSERVER_ASYNC } from '../observer-npm-evidence.mjs';
test('native observer routes require exact sources and virtual clock evidence', () => {
  for(const row of CASES){
    const url='/'+row.path.replace(/\.js$/,'.html');
    assert.equal(REVIEWED_ASYNC_BLOBS[row.path],CHROME_ASYNC_NODES[row.path]);
    const [normal,query]=plan([{path:row.path,type:'testharness',variants:[{url},{url:url+'?x=1'}]}], CASES);
    assert.equal(dispatch(normal,'browserEnv',{asyncProbe:'/probe'}).script,'browser-env-async.mjs');
    assert.equal(dispatch(query,'browserEnv',{asyncProbe:'/probe'}),null);
    assert.equal(dispatch(normal,'npm',{})?.script ?? null,NPM_OBSERVER_ASYNC.includes(row.path)?'nodes-generated-worker.mjs':null);
    assert.equal(dispatch(query,'npm',{}),null);
    assert.equal(expectsVirtualClock('browserEnv',row.path),true);
    assert.equal(validVirtualClock('browserEnv',{file:row.path}),false);
    assert.equal(validVirtualClock('browserEnv',{file:row.path,clock:'virtual'}),true);
  }
});
