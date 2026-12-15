// Exact WPT source whose async_test completes during synchronous dispatch.
// This adapter does not provide a task queue or admit arbitrary async tests.
import { readFileSync, realpathSync } from 'node:fs';
import { resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import vm from 'node:vm';
import { createEnvironment } from './npm-conformance-runtime.mjs';
import { generatedWindow, gitBlobHash, UnsupportedGeneratedTest } from './generated-window.mjs';

export const SOURCE = 'dom/events/AddEventListenerOptions-passive.any.js';
export const BLOB = '8e59cf5b379f2e806fa52b82d87dd09f90c212d7';
export function passivePlan(rootArg, file, variant) {
  if (file !== SOURCE || variant !== `/${SOURCE.replace(/\.js$/, '.html')}`) throw new UnsupportedGeneratedTest('not the reviewed synchronous passive event variant');
  const root = realpathSync(rootArg);
  const read = path => {
    const target = realpathSync(resolve(root, path));
    if (!target.startsWith(root + sep)) throw new Error('resource outside WPT root');
    return readFileSync(target, 'utf8');
  };
  const source = read(file);
  if (gitBlobHash(source) !== BLOB) throw new UnsupportedGeneratedTest('passive source differs from reviewed WPT blob');
  const wrapper = generatedWindow(file, variant, source);
  if (wrapper.resources.length !== 3 || !wrapper.allowAsync) throw new UnsupportedGeneratedTest('unexpected passive source metadata');
  return { file, source, harness: read('resources/testharness.js') };
}
export async function executePassive(plan, create = createEnvironment) {
  const env = create('<!doctype html><html><head></head><body></body></html>');
  const timers = new Set(), intervals = new Set();
  try {
    const sandbox = {};
    for (const key of env.globalKeys) if (typeof key === 'string') {
      try { sandbox[key] = env.window[key]; } catch {}
    }
    const context = vm.createContext(sandbox);
    context.self = context.window = context.parent = context.top = context.globalThis = context;
    // These timers only service testharness bookkeeping. The exact source has
    // no timer, task, promise, worker, frame or network dependency.
    context.setTimeout = (fn,delay,...args) => { const id=setTimeout(() => { timers.delete(id); fn(...args); },delay); timers.add(id); return id; };
    context.clearTimeout = id => { timers.delete(id); clearTimeout(id); };
    context.setInterval = (fn,delay,...args) => { const id=setInterval(fn,delay,...args); intervals.add(id); return id; };
    context.clearInterval = id => { intervals.delete(id); clearInterval(id); };
    const results = []; let complete = null;
    vm.runInContext(plan.harness, context, { filename:'resources/testharness.js', timeout:5000 });
    if (typeof context.setup !== 'function' || typeof context.done !== 'function' || typeof context.add_result_callback !== 'function' || typeof context.add_completion_callback !== 'function') throw new Error('invalid WPT testharness');
    context.setup({ explicit_done:true });
    context.add_result_callback(t => results.push({ name:t.name, status:t.status, message:t.message }));
    context.add_completion_callback((_,s) => { complete={status:s.status,message:s.message}; });
    for (const name of ['promise_test', 'promise_setup']) if (typeof context[name] === 'function') context[name] = () => { throw new UnsupportedGeneratedTest('promises are unsupported'); };
    vm.runInContext(plan.source, context, { filename:plan.file, timeout:5000 });
    context.done();
    env.window.dispatchEvent(new env.window.Event('load'));
    for (let i=0; i<10 && !complete; i++) await new Promise(resolve => setTimeout(resolve,10));
    // Pending async tests are incomplete, never a successful file.
    if (!complete) throw new Error('passive synchronous tests did not complete');
    return { file:plan.file, results, complete };
  } finally { for (const id of timers) clearTimeout(id); for (const id of intervals) clearInterval(id); env.reset?.(); }
}
async function main() {
  const [root,file,variant]=process.argv.slice(2);
  if (!root || !file || !variant) throw new Error('usage: events-passive-npm.mjs WPT_ROOT SOURCE VARIANT');
  try { process.stdout.write(JSON.stringify(await executePassive(passivePlan(root,file,variant)))); }
  catch (error) {
    if (!(error instanceof UnsupportedGeneratedTest)) throw error;
    process.stdout.write(JSON.stringify({ file, variant, outcome:'unsupported', reason:error.message, results:[], complete:null }));
  }
}
if (process.argv[1] && resolve(process.argv[1])===fileURLToPath(import.meta.url)) await main();
