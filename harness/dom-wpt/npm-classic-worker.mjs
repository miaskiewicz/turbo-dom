import {CLASSIC_ASSERTION_MODEL,CLASSIC_ASSERTION_SCRIPT,consumeClassicAssertionProof} from './npm-classic-assertion-proof.mjs';
// A synchronous, preparsed document host for explicitly reviewed classic WPTs.
// This does not model parser-time execution, frames, or global error delivery.
import { createHash } from 'node:crypto';
import { readFileSync, realpathSync } from 'node:fs';
import { dirname, join, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import vm from 'node:vm';
import { createEnvironment } from './npm-conformance-runtime.mjs';
import { documentScripts } from './browser-env-document.mjs';
import { gitBlobHash, UnsupportedGeneratedTest } from './generated-window.mjs';

// Only these bytes and their exact helper may run in this host.
import { CLASSIC_NPM_BLOBS,NPM_RANGE_TAIL_SOURCE,NPM_RANGE_TAIL_MODEL } from './cohorts/range-classic.mjs';
const HARNESS_BLOBS = Object.freeze({
  'resources/testharness.js':'dd841a084662637b32b7f064b1816ab0b35f89d1',
  'resources/testharnessreport.js':'405a2d8b06f00fe8292e0e9d5b917e193cfd416c',
});
const MUTATION_BLOB = '23c013ac6a1d7a1563739afe50f151af49b4ffa6';
const COMMON_BLOB = '97d7da542bc74d6a4c0b60eb84b529d0435908be';
export function checkClassicHelper(item, content, mutation) {
  if (Object.hasOwn(HARNESS_BLOBS, item) && gitBlobHash(content) !== HARNESS_BLOBS[item]) throw new UnsupportedGeneratedTest('unreviewed WPT harness bytes');
  if (item === 'dom/common.js' && gitBlobHash(content) !== COMMON_BLOB) throw new UnsupportedGeneratedTest('unreviewed classic helper bytes');
  if (item === 'dom/ranges/Range-mutations.js' && (!mutation || gitBlobHash(content) !== MUTATION_BLOB)) throw new UnsupportedGeneratedTest('unreviewed mutation helper bytes');
}
export function classicPlan(rootArg, file, variant) {
  if (!Object.hasOwn(CLASSIC_NPM_BLOBS, file) || variant !== `/${file}`) throw new UnsupportedGeneratedTest('unreviewed classic variant');
  const root = realpathSync(rootArg), resources = {};
  const read = item => {
    const path = realpathSync(resolve(root, item));
    if (!path.startsWith(root + sep)) throw new Error('resource outside WPT root');
    const bytes = readFileSync(path);
    resources[item] = createHash('sha256').update(bytes).digest('hex');
    return bytes.toString('utf8');
  };
  const html = read(file);
  if (gitBlobHash(html) !== CLASSIC_NPM_BLOBS[file]) throw new UnsupportedGeneratedTest('unreviewed classic fixture bytes');
  const blocks = documentScripts(html), scripts = [];
  const mutation = file.startsWith('dom/ranges/Range-mutations-');
  for (const {source, inline} of blocks) {
    if (!source) { scripts.push({name:file, source:inline}); continue; }
    const item = source.startsWith('/') ? source.slice(1) : join(dirname(file), source);
    const content = read(item);
    checkClassicHelper(item, content, mutation);
    if (item === 'resources/testharnessreport.js') continue;
    if (item !== 'resources/testharness.js' && item !== 'dom/common.js' && !(mutation && item === 'dom/ranges/Range-mutations.js')) throw new UnsupportedGeneratedTest('unreviewed classic helper');
    scripts.push({name:item, source:content});
  }
  if (scripts.length !== (mutation ? 4 : 3) || scripts[0].name !== 'resources/testharness.js' || scripts[1].name !== 'dom/common.js' || (mutation && scripts[2].name !== 'dom/ranges/Range-mutations.js')) throw new UnsupportedGeneratedTest('unexpected classic scripts');
  return {file, variant, html, scripts, resources};
}
// These two pinned fixtures declare WPT's long timeout and run full mutation grids.
export function npmClassicBudget(file){return ['dom/ranges/Range-mutations-dataChange.html','dom/ranges/Range-mutations-replaceData.html'].includes(file)?30000:5000;}
export async function executeClassic(plan, create = createEnvironment, timeout = npmClassicBudget(plan.file)) {
  const stageTail=plan.file===NPM_RANGE_TAIL_SOURCE;
  if(stageTail && (!plan.html.endsWith('</script>\n') || gitBlobHash(plan.html)!==CLASSIC_NPM_BLOBS[plan.file]))throw new UnsupportedGeneratedTest('unreviewed parser-tail fixture');
  const env = create(stageTail?plan.html.slice(0,-1):plan.html), results = [];
  const body=env.document.body,append=body?.appendChild,createText=env.document.createTextNode;
  let complete = null;
  const timers=new Set(),intervals=new Set();
  const evidence = {model:'preparsed-document-output-suppressed'};
  try {
    const sandbox = {};
    for (const key of env.globalKeys) if (typeof key === 'string') try { sandbox[key] = env.window[key]; } catch {}
    const context = vm.createContext(sandbox);
    context.self = context.window = context.parent = context.top = context.globalThis = context;
    context.setTimeout = (callback,...args) => {
      if(typeof callback!=='function')return setTimeout(callback,...args);
      let timer;timer=setTimeout(function(...values){timers.delete(timer);return Reflect.apply(callback,this,values);},...args);
      timers.add(timer);return timer;
    };
    context.clearTimeout = timer => {timers.delete(timer);clearTimeout(timer);};
    context.setInterval = (...args) => {const timer=setInterval(...args);intervals.add(timer);return timer;};
    context.clearInterval = timer => {intervals.delete(timer);clearInterval(timer);};
    try {
      vm.runInContext(plan.scripts[0].source, context, {filename:plan.scripts[0].name, timeout});
      context.setup({explicit_done:true, output:false});
      context.add_result_callback(t => results.push({name:t.name,status:t.status,message:t.message}));
      context.add_completion_callback((_,s) => { complete = {status:s.status,message:s.message}; });
      for (const script of plan.scripts.slice(1)) vm.runInContext(script.source, context, {filename:script.name, timeout});
      if(stageTail){
        if(env.document.body!==body || body?.parentNode!==env.document.documentElement)throw Error('parser lifecycle body changed');
        const tail=Reflect.apply(createText,env.document,['\n']);
        Reflect.apply(append,body,[tail]);
        if(body.lastChild!==tail)throw Error('parser-tail insertion failed');
        evidence.parserTail=NPM_RANGE_TAIL_MODEL;
      }
      if(Object.hasOwn(CLASSIC_NPM_BLOBS,plan.file)) {
        const before=results.length;
        vm.runInContext(CLASSIC_ASSERTION_SCRIPT,context,{filename:'npm-classic-assertion-sentinel.js',timeout});
        const assertionResults=results.slice(before);
        if(!consumeClassicAssertionProof(results,before))throw Error('classic assertion failure delivery unverified');
        evidence.assertion=CLASSIC_ASSERTION_MODEL;evidence.assertionResults=assertionResults;
      }
      context.done();
      env.window.dispatchEvent(new env.window.Event('load'));
    } catch (error) {
      return {file:plan.file,variant:plan.variant,resources:plan.resources,classicHost:evidence,outcome:error.code === 'ERR_SCRIPT_EXECUTION_TIMEOUT' ? 'timeout' : 'harness-error',reason:String(error.stack || error),results,complete:null};
    }
    for (let turn = 0; turn < 10 && !complete; turn++) await new Promise(resolve => setTimeout(resolve, 10));
    return {file:plan.file,variant:plan.variant,resources:plan.resources,classicHost:evidence,results,complete};
  } finally {
    for(const timer of timers)clearTimeout(timer);
    for(const timer of intervals)clearInterval(timer);
    env.reset?.();
  }
}
async function main() {
  const [root,file,variant] = process.argv.slice(2);
  try { process.stdout.write(JSON.stringify(await executeClassic(classicPlan(root,file,variant))), () => process.exit()); }
  catch (error) {
    if (!(error instanceof UnsupportedGeneratedTest)) throw error;
    process.stdout.write(JSON.stringify({file,variant,outcome:'unsupported',reason:error.message,results:[],complete:null}), () => process.exit());
  }
}
if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) await main();
