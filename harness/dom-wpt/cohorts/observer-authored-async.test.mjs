import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { CASES, OBSERVER_HELPER, isObserverAuthored, isObserverHelper } from './observer-authored-async.mjs';
import { plan, provisionalHost } from '../battery-plan.mjs';
import { dispatch } from '../dispatch.mjs';
import { expectsVirtualClock, validVirtualClock } from '../virtual-clock-evidence.mjs';
import { unsupportedCapability } from '../battery-run.mjs';
test('authored observer routes require exact fixture and virtual evidence', () => {
  for(const row of CASES){
    const url='/'+row.path;
    assert.equal(isObserverAuthored(row.path,url,Buffer.from('changed')),false);
    assert.equal(isObserverHelper(row.path,url,Buffer.from('changed'),OBSERVER_HELPER,Buffer.from('changed')),false);
    const [normal,query]=plan([{path:row.path,type:'testharness',variants:[{url},{url:url+'?x=1'}]}], CASES);
    const route=dispatch(normal,'browserEnv',{asyncProbe:'/probe'});
    assert.equal(route.script,'observer-authored-async-worker.mjs');
    assert.equal(provisionalHost('browserEnv',route),'virtual-clock');
    assert.equal(dispatch(query,'browserEnv',{asyncProbe:'/probe'}),null);
    assert.equal(dispatch(normal,'npm',{}),null);
    assert.equal(expectsVirtualClock('browserEnv',row.path),true);
    assert.equal(validVirtualClock('browserEnv',{file:row.path}),false);
    assert.equal(validVirtualClock('browserEnv',{file:row.path,clock:'virtual'}),true);
  }
  assert.equal(unsupportedCapability('async_test(()=>{})'),'asynchronous behavior');
});
