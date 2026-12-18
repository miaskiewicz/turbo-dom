import {nativeAssertionHarness,NATIVE_ASSERTION_FACTORY_SOURCE,nativeAssertionReceiptSource,nativeAssertionData} from './native-assertion-delivery.mjs';
import { probeTimeoutResult } from './probe-timeout.mjs';
import { snapshotResources } from './resource-snapshot.mjs';
// Narrow synchronous adapter for the two reviewed TreeWalker fixtures only.
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { COHORT } from './cohort.mjs';


const [rootArg, file, executable, expectedArg] = process.argv.slice(2);
const allowed = new Set([...COHORT, 'dom/events/CustomEvent.html', 'dom/events/Event-constants.html', 'dom/events/Event-defaultPrevented.html', 'dom/events/Event-initEvent.html']);
if (!allowed.has(file)) throw new Error('browser-env adapter only supports the reviewed synchronous fixtures');
let snapshot;
try { snapshot = snapshotResources(rootArg, file, JSON.parse(expectedArg)); }
catch (error) {
  process.stdout.write(JSON.stringify({file,outcome:'harness-error',reason:`resource snapshot: ${error.message}`,resourceMismatch:true,observedResources:error.observedResources ?? {},resources:error.observedResources ?? {},results:[],complete:null}), () => process.exit(0));
  await new Promise(() => {});
}
const {frozen,observed} = snapshot;
const html = frozen.get('/'+file).toString('utf8');
const scripts = [];
for (const [, attrs, inline] of html.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi)) {
  const match = /\bsrc\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))/i.exec(attrs);
  if (!match) { scripts.push(inline); continue; }
  const src = match[1] ?? match[2] ?? match[3];
  if (src === '/resources/testharnessreport.js') continue;
  const relative = src.startsWith('/') ? src.slice(1) : join(dirname(file), src);
  const bytes = frozen.get('/'+relative);
  if (!bytes) throw new Error('script absent from preflight resource closure');
  scripts.push(bytes.toString('utf8'));
}
const guardedHarness=nativeAssertionHarness(scripts[0]);
const probe = `(async()=>{
  globalThis.__wptTasks=[];
  globalThis.setTimeout=(fn, delay)=>{if(!delay)__wptTasks.push(fn);return 1};
  globalThis.clearTimeout=()=>{};
  globalThis.__wptResults=[];globalThis.__wptComplete=null;
  const scripts=${JSON.stringify(scripts)};
    const __domWptAssertionFactory=${guardedHarness===null?'null':NATIVE_ASSERTION_FACTORY_SOURCE};
    const __nativeAssertionStringify=JSON.stringify,__nativeAssertionSetPrototypeOf=Object.setPrototypeOf;
    let __nativeAssertionMeasure;
  for(let i=0;i<scripts.length;i++){
    if(i===0&&__domWptAssertionFactory){
      __domWptAssertionFactory.beforeHarness();
      ${guardedHarness??''}
      __nativeAssertionMeasure=__domWptAssertionFactory.bind();
    }else{(0,eval)(scripts[i]);}
    if(i===0){
      setup({explicit_done:true});
      add_result_callback(t=>__wptResults.push({name:t.name,status:t.status,message:t.message}));
      add_completion_callback((_,s)=>__wptComplete={status:s.status,message:s.message});
    }
  }
  done();dispatchEvent(new Event('load'));
  for(let n=0;__wptTasks.length&&n<1000;n++)__wptTasks.shift()();
  await Promise.resolve();
  return __nativeAssertionStringify(__nativeAssertionSetPrototypeOf({results:__wptResults,complete:__wptComplete,${guardedHarness===null?'':'assertionHost:'+nativeAssertionReceiptSource(scripts[0])+','}},null));
})()`;
const dir = mkdtempSync(join(tmpdir(), 'turbo-dom-wpt-probe-'));
try {
  const probeFile = join(dir, 'probe.js');
  writeFileSync(probeFile, probe);
  const run = spawnSync(executable, [probeFile], { encoding: 'utf8', timeout: 12000 });
  const timeout = probeTimeoutResult(run, file, observed);
  if (timeout) process.stdout.write(JSON.stringify(timeout));
  else {
    if (run.error || run.status !== 0) throw new Error(run.error?.message || run.stderr || `exit ${run.status}`);
    const data = nativeAssertionData(JSON.parse(run.stdout));
    process.stdout.write(JSON.stringify({ file, host: run.stderr.trim(), resources:observed, ...data }));
  }
} finally { rmSync(dir, { recursive: true, force: true }); }
