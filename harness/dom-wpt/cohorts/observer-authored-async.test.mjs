import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { CASES, OBSERVER_HELPER, TAKE_RECORDS, HISTORICAL_MUTATION, isObserverAuthored, isObserverHelper } from './observer-authored-async.mjs';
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
    if(row.path===TAKE_RECORDS) assert.equal(route,null);
    else { assert.equal(route.script,'observer-authored-async-worker.mjs'); assert.equal(provisionalHost('browserEnv',route),'virtual-clock'); }
    assert.equal(dispatch(query,'browserEnv',{asyncProbe:'/probe'}),null);
    if(row.path===TAKE_RECORDS) assert.equal(dispatch(normal,'npm',{}),null);
    else if(row.path===HISTORICAL_MUTATION) { const npm=dispatch(normal,'npm',{});assert.equal(npm.script,'npm-window-event-worker.mjs');assert.equal(provisionalHost('npm',npm),'split-window');assert.equal(dispatch(query,'npm',{}),null); }
    else assert.equal(dispatch(normal,'npm',{}),null);
    assert.equal(expectsVirtualClock('browserEnv',row.path),true);
    assert.equal(validVirtualClock('browserEnv',{file:row.path}),false);
    assert.equal(validVirtualClock('browserEnv',{file:row.path,clock:'virtual'}),row.path!==TAKE_RECORDS);
  }
  assert.equal(unsupportedCapability('async_test(()=>{})'),'asynchronous behavior');
});

test('historical mutation event fixture is exact and virtual on native', {skip:!process.env.WPT_ROOT}, async () => {
  const { readFileSync }=await import('node:fs');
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
  assert.equal(preflightResource(root,row,'npm',tracked).status,'ready');
});

test('takeRecords npm route fails closed until script checkpoints are modeled', {skip:!process.env.WPT_ROOT}, async () => {
  const { readFileSync }=await import('node:fs');
  const { loadOfficialManifest }=await import('../official-manifest.mjs');
  const { preflightResource, checkedBatteryOutcome }=await import('../battery-run.mjs');
  const { expectsClassicHost, validClassicEvidence }=await import('./range-classic.mjs');
  const root=process.env.WPT_ROOT,file=TAKE_RECORDS,url='/'+file,bytes=readFileSync(`${root}/${file}`);
  assert.equal(isObserverAuthored(file,url,bytes),true);
  assert.equal(isObserverAuthored(file,url,Buffer.concat([bytes,Buffer.from(' ')])),false);
  assert.equal(isObserverHelper(file,url,bytes,OBSERVER_HELPER,Buffer.from('changed')),false);
  const files=loadOfficialManifest(new URL('../official-dom-manifest.json',import.meta.url).pathname,root),tracked=new Set(files.map(x=>x.path));
  for(const engine of ['browserEnv','chrome']) assert.equal(preflightResource(root,{source:file,url,type:'testharness'},engine,tracked).status,'ready',engine);
  const {readCohorts}=await import('../battery-plan.mjs');
  const cohorts=await readCohorts(new URL('.',import.meta.url).pathname);
  const [row]=plan([{path:file,type:'testharness',variants:[{url}]}],cohorts);
  assert.equal(row.support.npm,'unsupported');assert.equal(dispatch(row,'npm',{}),null);
  assert.equal(expectsClassicHost('npm',file),true);
  assert.equal(validClassicEvidence({model:'preparsed-document-output-suppressed'}),true);
  assert.equal(checkedBatteryOutcome({file,results:[{name:'a',status:0}],complete:{status:0}},'browserEnv',file),'harness-error');
});

test('native observer worker rejects changed source, helper and harness before probe', {skip:!process.env.WPT_ROOT}, async () => {
  const {mkdtempSync,mkdirSync,readFileSync,writeFileSync,rmSync,existsSync}=await import('node:fs');
  const {dirname,join}=await import('node:path');
  const {tmpdir}=await import('node:os');
  const {createHash}=await import('node:crypto');
  const {spawnSync}=await import('node:child_process');
  const root=mkdtempSync(join(tmpdir(),'observer-pin-')), file=TAKE_RECORDS;
  const names=[file,OBSERVER_HELPER,'resources/testharness.js','resources/testharnessreport.js'], expected={};
  try {
    for(const name of names){const bytes=readFileSync(join(process.env.WPT_ROOT,name));mkdirSync(dirname(join(root,name)),{recursive:true});writeFileSync(join(root,name),bytes);expected[name]=createHash('sha256').update(bytes).digest('hex')}
    const sentinel=join(root,'executed'), probe=join(root,'probe');
    writeFileSync(probe,`#!/bin/sh\ntouch '${sentinel}'\n`,{mode:0o755});
    for(const name of [file,OBSERVER_HELPER,'resources/testharness.js','resources/testharnessreport.js']){
      const path=join(root,name), original=readFileSync(path);writeFileSync(path,Buffer.concat([original,Buffer.from(' ')]));
      const run=spawnSync(process.execPath,[new URL('../observer-authored-async-worker.mjs',import.meta.url).pathname,root,file,'/'+file,probe,JSON.stringify(expected)],{encoding:'utf8'});
      assert.equal(run.status,0);assert.equal(JSON.parse(run.stdout).outcome,'harness-error');assert.equal(existsSync(sentinel),false);
      const changed=readFileSync(path), hashes={...expected,[name]:createHash('sha256').update(changed).digest('hex')};
      const matching=spawnSync(process.execPath,[new URL('../observer-authored-async-worker.mjs',import.meta.url).pathname,root,file,'/'+file,probe,JSON.stringify(hashes)],{encoding:'utf8'});
      assert.equal(matching.status,0);assert.equal(JSON.parse(matching.stdout).outcome,'unsupported');assert.equal(existsSync(sentinel),false);writeFileSync(path,original);
    }
  } finally {rmSync(root,{recursive:true,force:true})}
});

test('npm observer worker rejects changed bytes even with changed expected hashes', {skip:!process.env.WPT_ROOT}, async () => {
  const {mkdtempSync,mkdirSync,readFileSync,writeFileSync,rmSync}=await import('node:fs');
  const {dirname,join}=await import('node:path');
  const {tmpdir}=await import('node:os');
  const {createHash}=await import('node:crypto');
  const {spawnSync}=await import('node:child_process');
  const root=mkdtempSync(join(tmpdir(),'observer-npm-pin-')), file=TAKE_RECORDS;
  const names=[file,OBSERVER_HELPER,'resources/testharness.js','resources/testharnessreport.js'], expected={};
  try {
    for(const name of names){const bytes=readFileSync(join(process.env.WPT_ROOT,name));mkdirSync(dirname(join(root,name)),{recursive:true});writeFileSync(join(root,name),bytes);expected[name]=createHash('sha256').update(bytes).digest('hex')}
    for(const name of names){
      const path=join(root,name), original=readFileSync(path), changed=Buffer.concat([original,Buffer.from(' ')]);writeFileSync(path,changed);
      const hashes={...expected,[name]:createHash('sha256').update(changed).digest('hex')};
      const run=spawnSync(process.execPath,[new URL('../worker.mjs',import.meta.url).pathname,root,file,JSON.stringify(hashes)],{encoding:'utf8'});
      assert.notEqual(run.status,0);assert.match(run.stderr,/unreviewed takeRecords/);assert.equal(run.stdout,'');writeFileSync(path,original);
    }
  } finally {rmSync(root,{recursive:true,force:true})}
});

test('native takeRecords old virtual results are rejected', async () => {
  const {checkedBatteryOutcome}=await import('../battery-run.mjs');
  const old={file:TAKE_RECORDS,clock:'virtual',results:[{name:'a',status:0}],complete:{status:0}};
  assert.equal(checkedBatteryOutcome(old,'browserEnv',TAKE_RECORDS),'harness-error');
  assert.equal(validVirtualClock('browserEnv',old),false);
});
