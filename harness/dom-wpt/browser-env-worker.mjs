// Narrow synchronous adapter for the two reviewed TreeWalker fixtures only.
import { mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve, sep } from 'node:path';
import { spawnSync } from 'node:child_process';
import { COHORT } from './cohort.mjs';
import { readCohorts } from './battery-plan.mjs';
import { fileURLToPath } from 'node:url';

const [rootArg, file, executable] = process.argv.slice(2);
const root = realpathSync(rootArg);
const reviewed = await readCohorts(fileURLToPath(new URL('./cohorts', import.meta.url)));
const allowed = new Set([...COHORT, ...reviewed.filter(row => row.support.browserEnv === 'reviewed').map(row => row.path)]);
if (!allowed.has(file)) throw new Error('browser-env adapter only supports the reviewed synchronous fixtures');
const html = readFileSync(resolve(root, file), 'utf8');
const scripts = [];
for (const [, attrs, inline] of html.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi)) {
  const match = /\bsrc\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))/i.exec(attrs);
  if (!match) { scripts.push(inline); continue; }
  const src = match[1] ?? match[2] ?? match[3];
  if (src === '/resources/testharnessreport.js') continue;
  const relative = src.startsWith('/') ? src.slice(1) : join(dirname(file), src);
  const path = realpathSync(resolve(root, relative));
  if (!path.startsWith(root + sep)) throw new Error('script outside WPT root');
  scripts.push(readFileSync(path, 'utf8'));
}
const probe = `(async()=>{
  globalThis.__wptTasks=[];
  globalThis.setTimeout=(fn, delay)=>{if(!delay)__wptTasks.push(fn);return 1};
  globalThis.clearTimeout=()=>{};
  globalThis.__wptResults=[];globalThis.__wptComplete=null;
  const scripts=${JSON.stringify(scripts)};
  for(let i=0;i<scripts.length;i++){
    (0,eval)(scripts[i]);
    if(i===0){
      setup({explicit_done:true});
      add_result_callback(t=>__wptResults.push({name:t.name,status:t.status,message:t.message}));
      add_completion_callback((_,s)=>__wptComplete={status:s.status,message:s.message});
    }
  }
  done();dispatchEvent(new Event('load'));
  for(let n=0;__wptTasks.length&&n<1000;n++)__wptTasks.shift()();
  await Promise.resolve();
  return JSON.stringify({results:__wptResults,complete:__wptComplete});
})()`;
const dir = mkdtempSync(join(tmpdir(), 'turbo-dom-wpt-probe-'));
try {
  const probeFile = join(dir, 'probe.js');
  writeFileSync(probeFile, probe);
  const run = spawnSync(executable, [probeFile], { encoding: 'utf8', timeout: 12000 });
  if (run.error || run.status !== 0) throw new Error(run.error?.message || run.stderr || `exit ${run.status}`);
  const data = JSON.parse(run.stdout);
  process.stdout.write(JSON.stringify({ file, host: run.stderr.trim(), ...data }));
} finally { rmSync(dir, { recursive: true, force: true }); }
