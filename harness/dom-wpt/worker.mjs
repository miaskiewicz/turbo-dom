import { SOURCE as OPAQUE_HELPER_SOURCE, HELPER as OPAQUE_HELPER, isReviewedSource, isReviewedHelper } from './cohorts/opaque-unsupported-helper.mjs';
import { OPAQUE_HEADLESS_OUTPUT_CASES } from './cohorts/opaque-range-document.mjs';
import { readFileSync, realpathSync } from 'node:fs';
import { dirname, join, resolve, sep } from 'node:path';
import vm from 'node:vm';
import { createEnvironment } from '../../src/runtime/index.mjs';

const [rootArg, file] = process.argv.slice(2);
const root = realpathSync(rootArg);
const source = readFileSync(resolve(root, file), 'utf8');
if (file === OPAQUE_HELPER_SOURCE && !isReviewedSource(file, source)) throw new Error('unreviewed fixture bytes');
const env = createEnvironment(source);
const sandbox = {};
for (const key of env.globalKeys) {
  if (typeof key === 'string') {
    try { sandbox[key] = env.window[key]; } catch {}
  }
}
const context = vm.createContext(sandbox);
const results = [];
let complete = null;
let finish;
const done = new Promise(resolve => { finish = resolve; });
context.self = context;
context.window = context;
context.parent = context;
context.top = context;
context.globalThis = context;
context.setTimeout = setTimeout;
context.clearTimeout = clearTimeout;
context.setInterval = setInterval;
context.clearInterval = clearInterval;
context.console = console;
const scripts = [...source.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi)];
let callbacksAdded = false;
for (const [, attrs, inline] of scripts) {
  const match = /\bsrc\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))/i.exec(attrs);
  let script = inline;
  let name = file;
  if (match) {
    const src = match[1] ?? match[2] ?? match[3];
    if (src === '/resources/testharnessreport.js') continue;
    const relative = src.startsWith('/') ? src.slice(1) : join(dirname(file), src);
    const path = realpathSync(resolve(root, relative));
    if (!path.startsWith(root + sep)) throw new Error('script outside WPT root');
    name = path;
    script = readFileSync(path, 'utf8');
    if (file === OPAQUE_HELPER_SOURCE && relative === OPAQUE_HELPER && !isReviewedHelper(file, source, relative, script)) throw new Error('unreviewed helper bytes');
  }
  vm.runInContext(script, context, { filename: name, timeout: 5000 });
  if (!callbacksAdded && typeof context.add_result_callback === 'function') {
    if (OPAQUE_HEADLESS_OUTPUT_CASES.includes(file)) context.setup({ output: false });
    context.add_result_callback(t => results.push({ name: t.name, status: t.status, message: t.message }));
    context.add_completion_callback((_, status) => { complete = { status: status.status, message: status.message }; finish(); });
    callbacksAdded = true;
  }
}
// Parsing is complete; testharness uses these events to finish synchronous tests.
env.window.dispatchEvent(new env.window.Event('load'));
await Promise.race([done, new Promise(r => setTimeout(r, 10000))]);
process.stdout.write(JSON.stringify({ file, results, complete }));
process.exit(0);
