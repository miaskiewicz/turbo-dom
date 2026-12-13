// A deliberately narrow browser-env adapter for synchronous generated Window tests.
// This does not implement WPT workers, async tests, variants or server origins.
import { mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve, sep } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

export function generatedMetadata(source, file, variant) {
  if (!/\.(?:any|window)\.js$/.test(file)) throw new Error('not a generated Window test source');
  const expected = '/' + file.replace(/\.js$/, '.html');
  if (variant !== expected) throw new Error('only the default Window variant matching the source is supported');
  const scripts = [];
  for (const match of source.matchAll(/^\s*\/\/\s*META:\s*([^=\s]+)\s*=\s*(.*?)\s*$/gm)) {
    const [, name, value] = match;
    if (name === 'script') scripts.push(value);
    else if (name === 'global') {
      const globals = value.split(',').map(x => x.trim());
      if (!globals.includes('window')) throw new Error('Window global is not declared');
    } else if (name === 'title') {
      if (!value) throw new Error('empty WPT title');
    } else {
      throw new Error(`unsupported WPT META: ${name}`);
    }
  }
  // The shim has no timers or task queue semantics for async tests.
  if (/\b(?:async_test|promise_test|promise_setup|fetch|importScripts|Worker|SharedWorker|ServiceWorker|setTimeout|setInterval)\s*\(/.test(source)) {
    throw new Error('asynchronous or worker test is unsupported');
  }
  return { scripts };
}

export function makeGeneratedProbe(scripts, { output = true } = {}) {
  return `(async()=>{
    globalThis.__wptTasks=[];
    globalThis.setTimeout=(fn,delay)=>{if(!delay)__wptTasks.push(fn);return 1};
    globalThis.clearTimeout=()=>{};
    globalThis.__wptResults=[];globalThis.__wptComplete=null;
    const scripts=${JSON.stringify(scripts)};
    for(let i=0;i<scripts.length;i++){
      (0,eval)(scripts[i]);
      if(i===0){
        setup({explicit_done:true${output ? '' : ',output:false'}});
        add_result_callback(t=>__wptResults.push({name:t.name,status:t.status,message:t.message}));
        add_completion_callback((_,s)=>__wptComplete={status:s.status,message:s.message});
      }
    }
    done();dispatchEvent(new Event('load'));
    for(let n=0;__wptTasks.length&&n<1000;n++)__wptTasks.shift()();
    await Promise.resolve();
    return JSON.stringify({results:__wptResults,complete:__wptComplete});
  })()`;
}

function within(root, item) {
  const path = realpathSync(resolve(root, item));
  if (!path.startsWith(root + sep)) throw new Error('resource outside WPT root');
  return path;
}

function cli([rootArg, file, variant, executable]) {
  if (!rootArg || !file || !variant || !executable) throw new Error('usage: browser-env-generated.mjs WPT_ROOT SOURCE VARIANT_URL PROBE');
  const root = realpathSync(rootArg);
  const source = readFileSync(within(root, file), 'utf8');
  let metadata;
  try { metadata = generatedMetadata(source, file, variant); }
  catch (error) { process.stdout.write(JSON.stringify({ file, variant, outcome: 'unsupported', reason: error.message, results: [] })); return; }
  const harness = readFileSync(within(root, 'resources/testharness.js'), 'utf8');
  const scripts = [harness];
  for (const resource of metadata.scripts) {
    if (/^(?:[a-z]+:|\/\/)/i.test(resource) || resource.includes('?') || resource.includes('#')) { process.stdout.write(JSON.stringify({ file, variant, outcome: 'unsupported', reason: 'unsupported script origin or variant', results: [] })); return; }
    const path = resource.startsWith('/') ? resource.slice(1) : join(dirname(file), resource);
    const script = readFileSync(within(root, path), 'utf8');
    if (/\b(?:async_test|promise_test|promise_setup|fetch|importScripts|Worker|SharedWorker|ServiceWorker|setTimeout|setInterval)\s*\(/.test(script)) { process.stdout.write(JSON.stringify({ file, variant, outcome: 'unsupported', reason: 'asynchronous helper script is unsupported', results: [] })); return; }
    scripts.push(script);
  }
  scripts.push(source);
  const dir = mkdtempSync(join(tmpdir(), 'turbo-dom-wpt-window-'));
  try {
    const probeFile = join(dir, 'probe.js');
    writeFileSync(probeFile, makeGeneratedProbe(scripts));
    const run = spawnSync(executable, [probeFile], { encoding: 'utf8', timeout: 12000, maxBuffer: 8 * 1024 * 1024 });
    if (run.error || run.status !== 0) throw new Error(run.error?.message || run.stderr || `exit ${run.status}`);
    const data = JSON.parse(run.stdout);
    process.stdout.write(JSON.stringify({ file, variant, host: run.stderr.trim(), ...data }));
  } finally { rmSync(dir, { recursive: true, force: true }); }
}
if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) cli(process.argv.slice(2));
