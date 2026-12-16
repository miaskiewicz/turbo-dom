import {nativeAssertionData,nativeAssertionHarness,NATIVE_ASSERTION_FACTORY_SOURCE,nativeAssertionReceiptSource} from './native-assertion-delivery.mjs';
import {verifiedNativeLoadProbe,nativeLoadData} from './native-load-proof.mjs';
import { probeTimeoutResult } from './probe-timeout.mjs';
import { snapshotResources } from './resource-snapshot.mjs';
import { RANGE_LOAD_CASES, rangeLoadHost, validRangeResources } from './range-load-evidence.mjs';
export { RANGE_LOAD_CASES } from './range-load-evidence.mjs';
// Reviewed Range fixtures whose synchronous tests are registered on window load.
// This models a load event after scripts and before explicit testharness done();
// it does not implement timers, network, frames or parser-time script effects.
import { mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { documentScripts } from './browser-env-document.mjs';
import { assertSynchronousSource } from './generated-window.mjs';

export function makeRangeProbe(scripts, {suppressOutput=false} = {}) {
  const guardedHarness=nativeAssertionHarness(scripts[0]);
  return `(async()=>{
    globalThis.__wptTasks=[];
    globalThis.setTimeout=(fn,delay)=>{if(!delay)__wptTasks.push(fn);return 1};
    globalThis.clearTimeout=()=>{};
    globalThis.__wptResults=[];globalThis.__wptComplete=null;
    const scripts=${JSON.stringify(scripts)};
    const __domWptAssertionFactory=${guardedHarness===null?'null':NATIVE_ASSERTION_FACTORY_SOURCE};
    const __nativeAssertionStringify=JSON.stringify,__nativeAssertionSetPrototypeOf=Object.setPrototypeOf;
    let __nativeAssertionMeasure;
    let topLevelError=false;
    for(let i=0;i<scripts.length;i++){
      try { if(i===0&&__domWptAssertionFactory){
        __domWptAssertionFactory.beforeHarness();
        ${guardedHarness??''}
        __nativeAssertionMeasure=__domWptAssertionFactory.bind();
      }else{(0,eval)(scripts[i]);} }
      catch(error){
        if(i===0)return __nativeAssertionStringify({outcome:'harness-error',reason:'native assertion helper startup unverified',results:[],complete:null});
        topLevelError=true;
        dispatchEvent(new ErrorEvent('error',{message:String(error),error:error}));
        break;
      }
      if(i===0){
        setup({explicit_done:true${suppressOutput ? ',output:false' : ''}});
        add_result_callback(t=>__wptResults.push({name:t.name,status:t.status,message:t.message}));
        add_completion_callback((_,s)=>__wptComplete={status:s.status,message:s.message});
      }
    }
    dispatchEvent(new Event('load'));
    if(!topLevelError) done();
    for(let n=0;__wptTasks.length&&n<1000;n++)__wptTasks.shift()();
    await Promise.resolve();
    return __nativeAssertionStringify({__proto__:null,results:__wptResults,complete:__wptComplete${guardedHarness===null?'':',assertionHost:'+nativeAssertionReceiptSource(scripts[0])}});
  })()`;
}
export function makeVerifiedRangeProbe(scripts,options={}) {return verifiedNativeLoadProbe(makeRangeProbe(scripts,options),scripts);}
function unsupported(file, reason) {
  process.stdout.write(JSON.stringify({ file, outcome: 'unsupported', reason, results: [] }));
}
function cli([rootArg, file, executable, expectedArg]) {
  if (!rootArg || !file || !executable) throw new Error('usage: ranges-load-worker.mjs WPT_ROOT SOURCE DOCUMENT_PROBE');
  if (!RANGE_LOAD_CASES.includes(file)) { unsupported(file, 'fixture has not been reviewed for the Range load adapter'); return; }
  let snapshot;
  try { snapshot = snapshotResources(rootArg, file, JSON.parse(expectedArg)); }
  catch (error) {
    process.stdout.write(JSON.stringify({file,outcome:'harness-error',reason:`resource snapshot: ${error.message}`,resourceMismatch:true,observedResources:error.observedResources ?? {},resources:error.observedResources ?? {},results:[],complete:null}));
    return;
  }
  const {frozen,observed} = snapshot;
  if (!validRangeResources(file,observed)) { unsupported(file, 'unreviewed Range source or resource closure'); return; }
  const html = frozen.get('/'+file).toString('utf8');
  let blocks;
  try { blocks = documentScripts(html); }
  catch (error) { unsupported(file, error.message); return; }
  const scripts = [];
  for (const { source, inline } of blocks) {
    if (source === '/resources/testharnessreport.js') continue;
    const item = !source ? null : source.startsWith('/') ? source.slice(1) : join(dirname(file), source);
    const bytes = item ? frozen.get('/'+item) : null;
    if (item && !bytes) { unsupported(file, 'script absent from preflight resource closure'); return; }
    const script = item ? bytes.toString('utf8') : inline;
    if (source !== '/resources/testharness.js') {
      try { assertSynchronousSource(script); }
      catch (error) { unsupported(file, error.message); return; }
      if (/\bdocument\.(?:write|writeln|currentScript)\b|\b(?:location|requestAnimationFrame)\b/.test(script)) {
        unsupported(file, 'parser-time, navigation or frame scheduling is not modeled'); return;
      }
    }
    scripts.push(script);
  }
  const dir = mkdtempSync(join(tmpdir(), 'turbo-dom-wpt-ranges-'));
  try {
    const probe = join(dir, 'probe.js'), document = join(dir, 'fixture.html');
    writeFileSync(probe, makeVerifiedRangeProbe(scripts));
    writeFileSync(document, html);
    const run = spawnSync(executable, [probe, document], { encoding: 'utf8', timeout: 12000, maxBuffer: 8 * 1024 * 1024 });
    const timeout = probeTimeoutResult(run, file, observed);
    if (timeout) { process.stdout.write(JSON.stringify(timeout)); return; }
    if (run.error || run.status !== 0) throw new Error(run.error?.message || run.stderr || `exit ${run.status}`);
    const data = nativeLoadData(nativeAssertionData(JSON.parse(run.stdout)));
    process.stdout.write(JSON.stringify({ file, host: run.stderr.trim(), resources:observed, ...data, loadHost:rangeLoadHost('browserEnv',file,data) }));
  } finally { rmSync(dir, { recursive: true, force: true }); }
}
if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) cli(process.argv.slice(2));
