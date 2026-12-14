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

test('historical mutation event fixture is exact and virtual on native', {skip:!process.env.WPT_ROOT}, async () => {
  const { readFileSync }=await import('node:fs');
  const { HISTORICAL_MUTATION }=await import('./observer-authored-async.mjs');
  const { loadOfficialManifest }=await import('../official-manifest.mjs');
  const { preflightResource }=await import('../battery-run.mjs');
  const root=process.env.WPT_ROOT, file=HISTORICAL_MUTATION, url='/'+file;
  const bytes=readFileSync(`${root}/${file}`);
  assert.equal(isObserverAuthored(file,url,bytes),true);
  assert.equal(isObserverAuthored(file,url,Buffer.concat([bytes,Buffer.from(' ')])),false);
  assert.equal(isObserverAuthored(file,url+'?x',bytes),false);
  const files=loadOfficialManifest(new URL('../official-dom-manifest.json',import.meta.url).pathname,root),tracked=new Set(files.map(x=>x.path));
  const row={source:file,url,type:'testharness'};
  assert.equal(preflightResource(root,row,'chrome',tracked).status,'ready');
  assert.equal(preflightResource(root,row,'browserEnv',tracked).status,'ready');
  assert.equal(preflightResource(root,row,'npm',tracked).status,'unsupported');
});
