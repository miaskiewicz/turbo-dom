import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, writeFileSync, existsSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { spawn } from 'node:child_process';
import { tmpdir } from 'node:os';
import { setTimeout as delay } from 'node:timers/promises';
import { runWorker } from './worker-process.mjs';

async function fixture(source, fn) {
  const dir = mkdtempSync(join(tmpdir(),'wpt-worker-process-test-'));
  const script = join(dir,'worker.mjs');
  writeFileSync(script,source);
  try { await fn(script,dir); } finally { rmSync(dir,{recursive:true,force:true}); }
}

test('worker report keeps timing, nested probe stages and exit usage', async () => {
  await fixture(`import {spawnSync} from 'node:child_process';
    const r=spawnSync(process.execPath,['-e','process.stdout.write("probe")'],{timeout:1000});
    process.stdout.write(JSON.stringify({probe:r.stdout.toString()}));`,async script=>{
    const run = await runWorker(script,[],{timeout:3000});
    assert.equal(run.error,undefined);
    assert.equal(run.status,0);
    assert.deepEqual(JSON.parse(run.stdout),{probe:'probe'});
    assert.deepEqual(run.execution.trace.map(row=>row.stage),['started','probe-start','probe-end','exit']);
    assert.equal(run.execution.trace[1].timeoutMs,1000);
    assert.ok(run.execution.trace.at(-1).usage.userCPUTime >= 0);
    assert.ok(run.execution.firstOutputMs >= 0);
    assert.ok(run.execution.elapsedMs < 3000);
  });
});

test('outer timeout preserves output and kills a blocked worker and its probe', {skip:process.platform==='win32'}, async () => {
  await fixture(`import {spawnSync} from 'node:child_process';
    process.stdout.write('partial-json');process.stderr.write('probe pending');
    spawnSync(process.execPath,['-e',process.argv[2]],{timeout:10000});`,async (script,dir)=>{
    const marker = join(dir,'orphan-marker');
    const source = `setTimeout(()=>require('node:fs').writeFileSync(${JSON.stringify(marker)},'alive'),900)`;
    const run = await runWorker(script,[source],{timeout:500});
    assert.equal(run.error?.code,'ETIMEDOUT');
    assert.equal(run.stdout,'partial-json');
    assert.equal(run.stderr,'probe pending');
    assert.ok(run.execution.trace.some(row=>row.stage==='probe-start'));
    assert.ok(run.execution.trace.some(row=>row.stage==='probe-end' && row.signal==='SIGTERM'));
    assert.equal(run.execution.cleanup.scope,'process-group');
    assert.deepEqual(run.execution.cleanup.errors,[]);
    await delay(700);
    assert.equal(existsSync(marker),false,'nested probe survived worker timeout');
  });
});

test('successful worker cannot leave an inherited pipe held open by its child', {skip:process.platform==='win32'}, async () => {
  await fixture(`import {spawn} from 'node:child_process';
    spawn(process.execPath,['-e','setInterval(()=>{},1000)'],{stdio:'inherit'});
    process.stdout.write('{}',()=>process.exit(0));`,async script=>{
    const run = await runWorker(script,[],{timeout:1500});
    assert.equal(run.error,undefined);
    assert.equal(run.status,0);
    assert.equal(run.stdout,'{}');
    assert.ok(run.execution.elapsedMs<1500);
  });
});

test('output cap remains a harness error and retains only bounded bytes', async () => {
  await fixture(`process.stdout.write('x'.repeat(5000));setInterval(()=>{},1000);`,async script=>{
    const run = await runWorker(script,[],{timeout:1500,maxBuffer:100});
    assert.equal(run.error?.code,'ENOBUFS');
    assert.equal(Buffer.byteLength(run.stdout),100);
    assert.ok(run.execution.stdoutBytes>=5000);
  });
});


test('timeout runs worker exit hooks for owned detached children', {skip:process.platform==='win32'}, async () => {
  await fixture(`import {spawn} from 'node:child_process';
    const child=spawn(process.execPath,['-e',process.argv[2]],{detached:true,stdio:'ignore'});
    process.on('exit',()=>{try{process.kill(-child.pid,'SIGKILL')}catch{}});
    setInterval(()=>{},1000);`,async (script,dir)=>{
    const marker=join(dir,'detached-marker');
    const source=`setTimeout(()=>require('node:fs').writeFileSync(${JSON.stringify(marker)},'alive'),900)`;
    const run=await runWorker(script,[source],{timeout:500});
    assert.equal(run.error?.code,'ETIMEDOUT');
    assert.equal(run.execution.trace.at(-1).stage,'exit');
    assert.equal(run.execution.trace.at(-1).code,143);
    await delay(700);
    assert.equal(existsSync(marker),false,'detached child survived exit cleanup');
  });
});

test('escaped inherited pipes cannot defeat the deadline', {skip:process.platform==='win32'}, async () => {
  await fixture(`import {spawn} from 'node:child_process';
    spawn(process.execPath,['-e','setTimeout(()=>{},1800)'],{detached:true,stdio:'inherit'});
    process.stdout.write('{}',()=>process.exit(0));`,async script=>{
    const run=await runWorker(script,[],{timeout:1000});
    assert.equal(run.error?.code,'ERR_WORKER_PIPE_CLEANUP');
    assert.ok(run.execution.elapsedMs<1000);
    assert.equal(run.execution.cleanup.errors[0].code,'ERR_WORKER_PIPE_CLEANUP');
  });
});


test('blocked worker reports that detached cleanup could not be verified', {skip:process.platform==='win32'}, async () => {
  await fixture(`import {spawn} from 'node:child_process';
    const child=spawn(process.execPath,['-e',process.argv[2]],{detached:true,stdio:'ignore'});
    process.on('exit',()=>{try{process.kill(-child.pid,'SIGKILL')}catch{}});
    while(true){}`,async (script,dir)=>{
    const marker=join(dir,'unresponsive-marker');
    const source=`setTimeout(()=>require('node:fs').writeFileSync(${JSON.stringify(marker)},'alive'),900)`;
    const run=await runWorker(script,[source],{timeout:500});
    assert.equal(run.error?.code,'ETIMEDOUT');
    assert.equal(run.signal,'SIGKILL');
    assert.equal(run.execution.cleanup.detachedChildrenObserved,1);
    assert.equal(run.execution.cleanup.detachedCleanup,'unverified-worker-unresponsive');
    await delay(700);
    assert.equal(existsSync(marker),true,'fixture must show unresponsive worker limit');
  });
});


test('non-object or malformed trace cannot crash the battery', async () => {
  await fixture(`import {writeSync} from 'node:fs';
    for (const value of [null,1,'text',[],{}]) writeSync(3,JSON.stringify(value)+'\\n');
    writeSync(3,'broken-json\\n');process.stdout.write('{}');`,async script=>{
    const run=await runWorker(script,[],{timeout:1500});
    assert.equal(run.error,undefined);
    assert.equal(run.status,0);
    assert.equal(run.execution.trace.filter(row=>row.stage==='invalid-trace').length,5);
    assert.equal(run.execution.trace.filter(row=>row.stage==='truncated-trace').length,1);
  });
});


test('parent SIGTERM keeps its signal result and cleans owned worker/probe', {skip:process.platform==='win32'}, async () => {
  await fixture(`import {spawnSync} from 'node:child_process';
    spawnSync(process.execPath,['-e',process.argv[2]],{timeout:10000});`,async (script,dir)=>{
    const started=join(dir,'started'),marker=join(dir,'parent-orphan');
    const probe=`require('node:fs').writeFileSync(${JSON.stringify(started)},'started');setTimeout(()=>require('node:fs').writeFileSync(${JSON.stringify(marker)},'alive'),900)`;
    const runner=new URL('./worker-process.mjs',import.meta.url).href;
    const parent=spawn(process.execPath,['--input-type=module','-e',`import {runWorker} from ${JSON.stringify(runner)};await runWorker(${JSON.stringify(script)},[${JSON.stringify(probe)}],{timeout:5000});`],{stdio:['ignore','pipe','pipe']});
    const closed=new Promise(resolve=>parent.once('close',(code,signal)=>resolve({code,signal})));
    for(let i=0;i<100&&!existsSync(started);i++) await delay(10);
    assert.equal(existsSync(started),true,'nested probe never started');
    parent.kill('SIGTERM');
    assert.deepEqual(await closed,{code:null,signal:'SIGTERM'});
    await delay(1000);
    assert.equal(existsSync(marker),false,'parent cancellation left probe alive');
  });
});

test('explicit parent exit synchronously kills its owned worker group', {skip:process.platform==='win32'}, async () => {
  await fixture(`import {spawnSync} from 'node:child_process';
    spawnSync(process.execPath,['-e',process.argv[2]],{timeout:10000});`,async (script,dir)=>{
    const marker=join(dir,'exit-orphan');
    const probe=`setTimeout(()=>require('node:fs').writeFileSync(${JSON.stringify(marker)},'alive'),900)`;
    const runner=new URL('./worker-process.mjs',import.meta.url).href;
    const parent=spawn(process.execPath,['--input-type=module','-e',`import {runWorker} from ${JSON.stringify(runner)};runWorker(${JSON.stringify(script)},[${JSON.stringify(probe)}],{timeout:5000});setTimeout(()=>process.exit(0),300);`],{stdio:['ignore','pipe','pipe']});
    const result=await new Promise(resolve=>parent.once('close',(code,signal)=>resolve({code,signal})));
    assert.deepEqual(result,{code:0,signal:null});
    await delay(1000);
    assert.equal(existsSync(marker),false,'explicit parent exit left probe alive');
  });
});
