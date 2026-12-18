import { spawn } from 'node:child_process';
import { loadavg, freemem } from 'node:os';
import { performance } from 'node:perf_hooks';
import { fileURLToPath } from 'node:url';

const traceModule = fileURLToPath(new URL('./worker-trace.cjs', import.meta.url));
const sampleHost = () => ({loadAverage:loadavg(), freeMemoryBytes:freemem()});


// One signal owner waits for every active worker's bounded cleanup.
const activeWorkers = new Set();
let parentSignals = [], parentSignal = null;
const parentExit = () => { for (const worker of activeWorkers) worker.kill(); };
function ownWorker(worker) {
  if (!activeWorkers.size) {
    parentSignals = ['SIGINT','SIGTERM'].map(sig => {
      const handler = () => {
        const hadHandlers = process.listeners(sig).some(listener=>listener!==handler);
        parentSignal ??= {sig,hadHandlers};
        for (const active of activeWorkers) active.stop('ABORT_ERR');
      };
      process.prependListener(sig,handler);
      return {sig,handler};
    });
    process.once('exit',parentExit);
  }
  activeWorkers.add(worker);
  if (parentSignal) worker.stop('ABORT_ERR');
  return () => {
    activeWorkers.delete(worker);
    if (activeWorkers.size) return;
    for (const {sig,handler} of parentSignals) process.removeListener(sig,handler);
    process.removeListener('exit',parentExit);
    const interrupted = parentSignal;
    parentSignals = []; parentSignal = null;
    if (interrupted && !interrupted.hadHandlers) process.kill(process.pid,interrupted.sig);
  };
}

// Bound row runtime and reap the worker's own process group.
export function runWorker(script, args, {timeout, maxBuffer = 8 * 1024 * 1024, env} = {}) {
  if (!Number.isFinite(timeout) || timeout <= 0) throw Error('positive worker timeout required');
  if (!Number.isSafeInteger(maxBuffer) || maxBuffer <= 0) throw Error('positive worker buffer limit required');
  return new Promise(resolve => {
    const wallStart = Date.now(), startedAt = new Date(wallStart).toISOString(), start = performance.now(), hostStart = sampleHost();
    const grouped = process.platform !== 'win32';
    const child = spawn(process.execPath, ['--require',traceModule,script,...args], {
      detached:grouped, stdio:['ignore','pipe','pipe','pipe'],
      ...(env ? {env:{...process.env,...env}} : {}),
    });
    const chunks = {stdout:[],stderr:[],trace:[]}, sizes = {stdout:0,stderr:0,trace:0};
    let error, timer, forceTimer, finishTimer, finished = false, status = null, signal = null, firstOutputMs = null;
    const cleanupErrors = [];
    const kill = (sig = 'SIGKILL') => {
      if (!child.pid) return;
      try { if (grouped) process.kill(-child.pid,sig); else child.kill(sig); }
      catch (err) { if (err.code !== 'ESRCH') cleanupErrors.push({code:err.code,message:err.message}); }
    };
    const stop = code => {
      if (!error) error = Object.assign(new Error(code === 'ETIMEDOUT' ? `worker exceeded ${timeout}ms budget` : code === 'ABORT_ERR' ? 'worker cancelled by parent signal' : 'worker output exceeded buffer'), {code});
      kill('SIGTERM');
      forceTimer ??= setTimeout(()=>kill(),100);
      boundClose();
    };
    const releaseWorker = ownWorker({stop,kill});
    for (const [name,stream] of [['stdout',child.stdout],['stderr',child.stderr],['trace',child.stdio[3]]]) {
      stream.on('data', chunk => {
        if (name === 'stdout' && firstOutputMs === null) firstOutputMs = Math.round(performance.now()-start);
        const limit = name === 'trace' ? 64 * 1024 : maxBuffer;
        const available = Math.max(0,limit-sizes[name]);
        if (available) chunks[name].push(chunk.subarray(0,available));
        sizes[name] += chunk.length;
        if (name !== 'trace' && sizes[name] > limit) stop('ENOBUFS');
      });
    }
    child.on('error', err => { error ??= err; });
    child.on('exit', (code, sig) => {
      status = code; signal = sig;
      // Reap descendants even if they still hold inherited pipes.
      kill();
      boundClose();
    });
    timer = setTimeout(()=>stop('ETIMEDOUT'),timeout);
    function finish() {
      if (finished) return;
      finished = true;
      clearTimeout(timer);
      clearTimeout(forceTimer);
      clearTimeout(finishTimer);
      const stdout = Buffer.concat(chunks.stdout).toString('utf8');
      const stderr = Buffer.concat(chunks.stderr).toString('utf8');
      const trace = Buffer.concat(chunks.trace).toString('utf8').trim().split('\n').filter(Boolean).map(line=>{
        try {
          const row = JSON.parse(line);
          return row && !Array.isArray(row) && typeof row === 'object' && typeof row.stage === 'string' ? row : {stage:'invalid-trace'};
        } catch { return {stage:'truncated-trace'}; }
      });
      resolve({status,signal,error,stdout,stderr, execution:{
        script, pid:child.pid ?? null, timeoutMs:timeout, startedAt,finishedAt:new Date().toISOString(),wallElapsedMs:Date.now()-wallStart,
        elapsedMs:Math.round(performance.now()-start), firstOutputMs,
        stdoutBytes:sizes.stdout,stderrBytes:sizes.stderr,trace,traceTruncated:sizes.trace>64*1024,
        hostStart,hostEnd:sampleHost(),cleanup:{scope:grouped?'process-group':'worker-only',graceMs:100,pipeCloseLimitMs:250,detachedChildrenObserved:trace.filter(row=>row.stage==='child-start' && row.detached).length,detachedCleanup:!signal && trace.some(row=>row.stage==='exit') ? 'worker-exit-hooks' : 'unverified-worker-unresponsive',errors:cleanupErrors},
      }});
      releaseWorker();
    }
    function boundClose() {
      finishTimer ??= setTimeout(()=>{
        error ??= Object.assign(new Error('worker pipes remained open after cleanup'),{code:'ERR_WORKER_PIPE_CLEANUP'});
        cleanupErrors.push({code:'ERR_WORKER_PIPE_CLEANUP',message:'owned pipes forcibly closed; escaped descendants may remain'});
        for (const stream of [child.stdout,child.stderr,child.stdio[3]]) stream.destroy();
        child.unref();
        finish();
      },250);
    }
    child.on('close', finish);
  });
}
