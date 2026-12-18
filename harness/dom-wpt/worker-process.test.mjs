import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, writeFileSync, readFileSync, existsSync, rmSync } from 'node:fs';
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

test('concurrent parent cancellation lets every worker finish owned exit cleanup', {skip:process.platform==='win32'}, async () => {
  await fixture(`import {writeFileSync} from 'node:fs';
    writeFileSync(process.argv[2],'ready');setInterval(()=>{},1000);`,async (fast,dir)=>{
    const slow=join(dir,'slow.mjs');
    writeFileSync(slow,`import {spawn} from 'node:child_process';
      import {writeFileSync} from 'node:fs';
      const child=spawn(process.execPath,['-e',process.argv[2]],{detached:true,stdio:'ignore'});
      process.on('exit',()=>{Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,40);try{process.kill(-child.pid,'SIGKILL')}catch{};writeFileSync(process.argv[3],'cleaned')});
      setInterval(()=>{},1000);`);
    const blocked=join(dir,'blocked.mjs');
    writeFileSync(blocked,`import {writeFileSync} from 'node:fs';writeFileSync(process.argv[2],String(process.pid));Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,1800);process.exit(0);`);
    for(const sig of ['SIGINT','SIGTERM']) {
      const ready=join(dir,sig+'-fast-ready'),childReady=join(dir,sig+'-child-ready'),blockedReady=join(dir,sig+'-blocked-ready');
      const cleaned=join(dir,sig+'-cleaned'),survivor=join(dir,sig+'-survivor');
      const probe=`const fs=require('node:fs');fs.writeFileSync(${JSON.stringify(childReady)},'ready');setTimeout(()=>fs.writeFileSync(${JSON.stringify(survivor)},'alive'),900)`;
      const runner=new URL('./worker-process.mjs',import.meta.url).href;
      const source=`import {runWorker} from ${JSON.stringify(runner)};await Promise.all([runWorker(${JSON.stringify(fast)},[${JSON.stringify(ready)}],{timeout:5000}),runWorker(${JSON.stringify(slow)},[${JSON.stringify(probe)},${JSON.stringify(cleaned)}],{timeout:5000}),runWorker(${JSON.stringify(blocked)},[${JSON.stringify(blockedReady)}],{timeout:5000})]);`;
      const parent=spawn(process.execPath,['--input-type=module','-e',source],{stdio:['ignore','pipe','pipe']});
      const closed=new Promise(resolve=>parent.once('close',(code,signal)=>resolve({code,signal})));
      for(let i=0;i<100&&(!existsSync(ready)||!existsSync(childReady)||!existsSync(blockedReady));i++) await delay(10);
      assert.ok(existsSync(ready)&&existsSync(childReady)&&existsSync(blockedReady),'all owned worker branches must start');
      parent.kill(sig);
      const result=await closed;
      let blockedAlive=false;
      try{process.kill(Number(readFileSync(blockedReady,'utf8')),0);blockedAlive=true}catch(error){if(error.code!=='ESRCH')throw error}
      await delay(2000); // Let the old blocked fixture self-exit if the check fails.
      assert.equal(blockedAlive,false,'parent exit left a blocked worker alive');
      assert.deepEqual(result,{code:null,signal:sig});
      assert.equal(existsSync(cleaned),true,'fast worker exit cut off slow worker cleanup');
      assert.equal(existsSync(survivor),false,'concurrent cancellation left detached child alive');
    }
  });
});

test('concurrent cleanup preserves a caller signal handler without redelivery', {skip:process.platform==='win32'}, async () => {
  await fixture(`import {writeFileSync} from 'node:fs';writeFileSync(process.argv[2],'ready');setInterval(()=>{},1000);`,async (script,dir)=>{
    const ready=[join(dir,'ready-a'),join(dir,'ready-b')];
    const runner=new URL('./worker-process.mjs',import.meta.url).href;
    const source=`import {runWorker} from ${JSON.stringify(runner)};let calls=0,late;process.on('SIGTERM',()=>{calls++;late=runWorker(${JSON.stringify(script)},[${JSON.stringify(join(dir,'late-ready'))}],{timeout:5000})});const rows=await Promise.all(${JSON.stringify(ready)}.map(path=>runWorker(${JSON.stringify(script)},[path],{timeout:5000})));if(late)rows.push(await late);process.stdout.write(JSON.stringify({calls,errors:rows.map(row=>row.error?.code)}));`;
    const parent=spawn(process.execPath,['--input-type=module','-e',source],{stdio:['ignore','pipe','pipe']});
    let output='';parent.stdout.on('data',chunk=>{output+=chunk});
    const closed=new Promise(resolve=>parent.once('close',(code,signal)=>resolve({code,signal})));
    for(let i=0;i<100&&!ready.every(path=>existsSync(path));i++) await delay(10);
    assert.ok(ready.every(path=>existsSync(path)),'both workers must start');
    parent.kill('SIGTERM');
    assert.deepEqual(await closed,{code:0,signal:null});
    assert.deepEqual(JSON.parse(output),{calls:1,errors:['ABORT_ERR','ABORT_ERR','ABORT_ERR']});
  });
});
