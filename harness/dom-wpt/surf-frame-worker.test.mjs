import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { EventEmitter } from 'node:events';
import { PassThrough } from 'node:stream';
import { prepareSurfResources, rpcClient, stopChild, closeServer, finishSurfEvidence } from './surf-frame-worker.mjs';

test('Surf frame host rejects unknown fixture and unreviewed bytes',()=>{
  const root=mkdtempSync(join(tmpdir(),'surf-wpt-test-'));
  try {
    assert.throws(()=>prepareSurfResources(root,'dom/unknown.html',{}),/unreviewed/);
    const names=['dom/ranges/Range-extractContents-dynamic-end.html','resources/testharness.js','resources/testharnessreport.js'];
    const expected={};
    for(const name of names){const bytes=Buffer.from(name);mkdirSync(dirname(join(root,name)),{recursive:true});writeFileSync(join(root,name),bytes);expected[name]=createHash('sha256').update(bytes).digest('hex')}
    assert.throws(()=>prepareSurfResources(root,names[0],expected),/unreviewed WPT bytes/);
    expected[names[0]]='0'.repeat(64);
    assert.throws(()=>prepareSurfResources(root,names[0],expected),/differs from preflight/);
  } finally {rmSync(root,{recursive:true,force:true})}
});
test('Surf RPC attributes replies and rejects bad protocol',async()=>{
  const child=new EventEmitter();child.stdin=new PassThrough();child.stdout=new PassThrough();child.kill=()=>{};
  const rpc=rpcClient(child,1000), first=rpc.send('one',{}), second=rpc.send('two',{});
  child.stdout.write('{"id":2,"result":"second"}\n{"id":1,"result":"first"}\n');
  assert.deepEqual(await Promise.all([first,second]),['first','second']);
  const pending=rpc.send('three',{});child.stdout.write('broken\n');
  await assert.rejects(pending,/invalid Surf protocol/);
});

test('Surf cleanup escalates and bounds server close',async()=>{
  const child=new EventEmitter();child.exitCode=null;child.signalCode=null;const signals=[];
  child.kill=signal=>{signals.push(signal);if(signal==='SIGKILL'){child.signalCode=signal;queueMicrotask(()=>child.emit('exit'))}return true};
  assert.equal(await stopChild(child),true);assert.deepEqual(signals,['SIGTERM','SIGKILL']);
  let closed=false;const server={closeAllConnections(){closed=true},close(){}};
  assert.equal(await closeServer(server),false);assert.equal(closed,true);
});

test('late requests and cleanup failure remain harness errors',()=>{
 const result={outcome:'incomplete',reason:'unverified',results:[{name:'observed',status:1}],surfHost:{}};
 finishSurfEvidence(result,true,['GET /late'],false);
 assert.equal(result.outcome,'harness-error');assert.equal(result.reason,'unexpected resource request');
 assert.deepEqual(result.surfHost.unexpectedRequests,['GET /late']);assert.equal(result.results[0].status,1);
 finishSurfEvidence(result,true,['GET /late'],true);
 assert.equal(result.reason,'Surf worker cleanup timed out');assert.equal(result.surfHost.cleanupFailed,true);
});
