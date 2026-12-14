// Bounded virtual-timer adapter for exact, reviewed generated Window tests.
// This models ordered timer tasks and microtask checkpoints, not wall-clock time,
// networking, frames, navigation, rendering, or uncaught timer error events.
import { createHash } from 'node:crypto';
import { mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve, sep } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { assertSynchronousSource, generatedWindow, UnsupportedGeneratedTest } from './generated-window.mjs';
import { chromeAsyncNode, validChromeAsyncHelper } from './chrome-async-nodes.mjs';

export function makeAsyncProbe(scripts) {
  return `(async()=>{
    const queue=[]; let now=0, nextId=0;
    globalThis.setTimeout=(fn,delay=0,...args)=>{
      if(typeof fn!=='function')throw new TypeError('timer callback must be callable');
      const n=Number(delay), ms=Number.isFinite(n)?Math.max(0,n):0, id=++nextId;
      queue.push({id,due:now+ms,fn,args}); return id;
    };
    globalThis.clearTimeout=id=>{const index=queue.findIndex(task=>task.id===id);if(index>=0)queue.splice(index,1)};
    globalThis.__wptTakeTask=()=>{
      if(!queue.length)return null;
      queue.sort((a,b)=>a.due-b.due||a.id-b.id);
      if(queue[0].due>5000)return null;
      const task=queue.shift();now=task.due;
      return ()=>Reflect.apply(task.fn,globalThis,task.args);
    };
    globalThis.__wptResults=[];globalThis.__wptComplete=null;
    let completed; const completion=new Promise(resolve=>{completed=resolve});
    const scripts=${JSON.stringify(scripts)};
    for(let i=0;i<scripts.length;i++){
      (0,eval)(scripts[i]);
      if(i===0){
        setup({explicit_done:true});
        add_result_callback(t=>__wptResults.push({name:t.name,status:t.status,message:t.message}));
        add_completion_callback((_,s)=>{__wptComplete={status:s.status,message:s.message};completed()});
      }
    }
    done();dispatchEvent(new Event('load'));
    await completion;
    return JSON.stringify({results:__wptResults,complete:__wptComplete});
  })()`;
}

function within(root, item) {
  const path = realpathSync(resolve(root, item));
  if (!path.startsWith(root + sep)) throw new Error('resource outside WPT root');
  return path;
}

function cli([rootArg, file, variant, executable]) {
  if (!rootArg || !file || !variant || !executable) throw new Error('usage: browser-env-async.mjs WPT_ROOT SOURCE VARIANT_URL ASYNC_PROBE');
  const root = realpathSync(rootArg);
  const sourceBytes = readFileSync(within(root, file));
  const source = sourceBytes.toString('utf8');
  let plan;
  try {
    plan = generatedWindow(file, variant, source);
    if (!plan.allowAsync) throw new UnsupportedGeneratedTest('async source is not an exact reviewed blob');
  } catch (error) {
    if (!(error instanceof UnsupportedGeneratedTest)) throw error;
    process.stdout.write(JSON.stringify({ file, variant, outcome:'unsupported', reason:error.message, results:[], complete:null }));
    return;
  }
  const resourceBytes = new Map();
  for (const resource of plan.resources) {
    resourceBytes.set(resource, resource === `/${file}` ? sourceBytes : readFileSync(within(root, resource.slice(1))));
  }
  if (chromeAsyncNode(file, variant, source) && plan.resources.some(resource => resource !== `/${file}` && !validChromeAsyncHelper(resource, resourceBytes.get(resource)))) {
    process.stdout.write(JSON.stringify({file, variant, outcome:'unsupported', reason:'reviewed observer async helper changed', results:[], complete:null})); return;
  }
  for (const resource of plan.resources.slice(2, -1)) {
    try { assertSynchronousSource(resourceBytes.get(resource).toString('utf8')); }
    catch (error) { process.stdout.write(JSON.stringify({file, variant, outcome:'unsupported', reason:error.message, results:[], complete:null})); return; }
  }
  const scripts = [resourceBytes.get('/resources/testharness.js').toString('utf8'), ...plan.resources.slice(2).map(item=>resourceBytes.get(item).toString('utf8'))];
  const resources = Object.fromEntries([...resourceBytes].map(([path, bytes]) => [path.slice(1), createHash('sha256').update(bytes).digest('hex')]));
  const dir = mkdtempSync(join(tmpdir(), 'turbo-dom-wpt-async-'));
  try {
    const probe = join(dir, 'probe.js');
    writeFileSync(probe, makeAsyncProbe(scripts));
    const run = spawnSync(executable, [probe], {encoding:'utf8',timeout:12000,maxBuffer:8*1024*1024});
    if (run.error?.code === 'ETIMEDOUT') { process.stdout.write(JSON.stringify({file, variant, outcome:'timeout', reason:'native async probe timed out', results:[], complete:null})); return; }
    if (run.error || run.status !== 0) throw new Error(run.error?.message || run.stderr || `exit ${run.status}`);
    const data = JSON.parse(run.stdout);
    process.stdout.write(JSON.stringify({file, variant, host:run.stderr.trim(), clock:'virtual', resources, ...data}));
  } finally { rmSync(dir, {recursive:true,force:true}); }
}
if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) cli(process.argv.slice(2));
