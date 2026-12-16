import {nativeAssertionData} from './native-assertion-delivery.mjs';
// Pinned authored observer fixtures with real V8 microtasks and virtual tasks.
import { snapshotResources } from './resource-snapshot.mjs';
import { mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { documentScripts } from './browser-env-document.mjs';
import { makeAsyncProbe } from './browser-env-async.mjs';
import { HISTORICAL_MUTATION, TAKE_RECORDS, isObserverAuthored, isObserverHelper } from './cohorts/observer-authored-async.mjs';
import { validChromeAsyncHelper } from './chrome-async-nodes.mjs';
function unsupported(file, variant, reason) {
  process.stdout.write(JSON.stringify({file,variant,outcome:'unsupported',reason,results:[],complete:null}));
}
function cli([rootArg,file,variant,executable,expectedArg]) {
  if(!rootArg||!file||!variant||!executable) throw Error('usage: observer-authored-async-worker WPT_ROOT SOURCE VARIANT PROBE RESOURCE_HASHES_JSON');
  let snapshot;
  try { snapshot=snapshotResources(rootArg,file,JSON.parse(expectedArg)); }
  catch(error) { process.stdout.write(JSON.stringify({file,variant,outcome:'harness-error',reason:`resource snapshot: ${error.message}`,resourceMismatch:true,observedResources:error.observedResources??{},resources:error.observedResources??{},results:[],complete:null})); return; }
  const {frozen,observed:resources}=snapshot, source=frozen.get('/'+file);
  if(!isObserverAuthored(file,variant,source)) return unsupported(file,variant,'observer fixture bytes or variant not reviewed');
  const scripts=[];
  for(const block of documentScripts(source.toString('utf8'))) {
    if(!block.source) { scripts.push(block.inline); continue; }
    const path=block.source.startsWith('/')?block.source.slice(1):join(dirname(file),block.source);
    const bytes=frozen.get('/'+path); if(!bytes) return unsupported(file,variant,'resource absent from preflight');
    if(path.startsWith('resources/testharness')) {
      if(!validChromeAsyncHelper('/'+path,bytes)) return unsupported(file,variant,'observer harness changed');
      if(path==='resources/testharnessreport.js') continue;
    } else if(!isObserverHelper(file,variant,source,path,bytes)) return unsupported(file,variant,'observer helper not reviewed');
    scripts.push(bytes.toString('utf8'));
  }
  if(scripts.length!==(file===HISTORICAL_MUTATION?2:file===TAKE_RECORDS?4:3) || !resources['resources/testharness.js'] || !resources['resources/testharnessreport.js']) return unsupported(file,variant,'unexpected observer script structure');
  if(Object.keys(resources).length !== (file===HISTORICAL_MUTATION?3:4)) return unsupported(file,variant,'unexpected observer resource closure');
  const dir=mkdtempSync(join(tmpdir(),'turbo-dom-wpt-observer-'));
  try {
    const probe=join(dir,'probe.js'), html=join(dir,'fixture.html');
    writeFileSync(probe,makeAsyncProbe(scripts,{scriptCheckpoints:file===TAKE_RECORDS,historicalSentinel:file===HISTORICAL_MUTATION})); writeFileSync(html,source);
    const run=spawnSync(executable,[probe,html],{encoding:'utf8',timeout:12000,maxBuffer:8*1024*1024});
    if(run.error?.code==='ETIMEDOUT') { process.stdout.write(JSON.stringify({file,variant,outcome:'timeout',reason:'native observer probe timed out',results:[],complete:null})); return; }
    if(run.error||run.status!==0) throw Error(run.error?.message||run.stderr||`exit ${run.status}`);
    process.stdout.write(JSON.stringify({file,variant,host:run.stderr.trim(),clock:'virtual',resources,...(file===TAKE_RECORDS?{observerHost:{scriptCheckpoints:'virtual-tasks-with-microtask-drain'}}:{}),...nativeAssertionData(JSON.parse(run.stdout))}));
  } finally { rmSync(dir,{recursive:true,force:true}); }
}
if(process.argv[1] && fileURLToPath(import.meta.url)===realpathSync(process.argv[1])) cli(process.argv.slice(2));
