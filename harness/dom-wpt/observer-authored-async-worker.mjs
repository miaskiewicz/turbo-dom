// Pinned authored observer fixtures with real V8 microtasks and virtual tasks.
import { createHash } from 'node:crypto';
import { mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve, sep } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { documentScripts } from './browser-env-document.mjs';
import { makeAsyncProbe } from './browser-env-async.mjs';
import { HISTORICAL_MUTATION, isObserverAuthored, isObserverHelper } from './cohorts/observer-authored-async.mjs';
import { validChromeAsyncHelper } from './chrome-async-nodes.mjs';
const sha = bytes => createHash('sha256').update(bytes).digest('hex');
function within(root, item) {
  const path = realpathSync(resolve(root,item));
  if (!path.startsWith(root+sep)) throw Error('resource outside WPT root');
  return path;
}
function unsupported(file, variant, reason) {
  process.stdout.write(JSON.stringify({file,variant,outcome:'unsupported',reason,results:[],complete:null}));
}
function cli([rootArg,file,variant,executable]) {
  if(!rootArg||!file||!variant||!executable) throw Error('usage: observer-authored-async-worker WPT_ROOT SOURCE VARIANT PROBE');
  const root=realpathSync(rootArg), source=readFileSync(within(root,file));
  if(!isObserverAuthored(file,variant,source)) return unsupported(file,variant,'observer fixture bytes or variant not reviewed');
  const resources={[file]:sha(source)}, scripts=[];
  for(const block of documentScripts(source.toString('utf8'))) {
    if(!block.source) { scripts.push(block.inline); continue; }
    const path=block.source.startsWith('/')?block.source.slice(1):join(dirname(file),block.source);
    const bytes=readFileSync(within(root,path)); resources[path]=sha(bytes);
    if(path.startsWith('resources/testharness')) {
      if(!validChromeAsyncHelper('/'+path,bytes)) return unsupported(file,variant,'observer harness changed');
      if(path==='resources/testharnessreport.js') continue;
    } else if(!isObserverHelper(file,variant,source,path,bytes)) return unsupported(file,variant,'observer helper not reviewed');
    scripts.push(bytes.toString('utf8'));
  }
  if(scripts.length!==(file===HISTORICAL_MUTATION?2:3) || !resources['resources/testharness.js'] || !resources['resources/testharnessreport.js']) return unsupported(file,variant,'unexpected observer script structure');
  const dir=mkdtempSync(join(tmpdir(),'turbo-dom-wpt-observer-'));
  try {
    const probe=join(dir,'probe.js'), html=join(dir,'fixture.html');
    writeFileSync(probe,makeAsyncProbe(scripts)); writeFileSync(html,source);
    const run=spawnSync(executable,[probe,html],{encoding:'utf8',timeout:12000,maxBuffer:8*1024*1024});
    if(run.error?.code==='ETIMEDOUT') { process.stdout.write(JSON.stringify({file,variant,outcome:'timeout',reason:'native observer probe timed out',results:[],complete:null})); return; }
    if(run.error||run.status!==0) throw Error(run.error?.message||run.stderr||`exit ${run.status}`);
    process.stdout.write(JSON.stringify({file,variant,host:run.stderr.trim(),clock:'virtual',resources,...JSON.parse(run.stdout)}));
  } finally { rmSync(dir,{recursive:true,force:true}); }
}
if(process.argv[1] && fileURLToPath(import.meta.url)===realpathSync(process.argv[1])) cli(process.argv.slice(2));
