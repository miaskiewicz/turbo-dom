// Batch 4 shared lane adapter.
//
// Runs one WPT testharness HTML (resolved under `harness/dom-wpt/wpt-resources/`
// from the pair's selection.json source + its relativeResources) against
// turbo-dom's npm JS runtime at native parser x spec DOM conformance, and
// reports structured results (summary + per-test rows + harness completion).
//
// Co-located test files call `runNpmLane(selection)` and compare the result to
// their `<slug>.baseline.json`. Four-lane sweeps (native/wasm x spec/chrome)
// drop in by setting the two env vars this module honours before import.
import {readFileSync} from 'node:fs';
import {resolve, join, dirname} from 'node:path';
import {fileURLToPath, pathToFileURL} from 'node:url';
import vm from 'node:vm';
import {createHash} from 'node:crypto';

const HERE = dirname(fileURLToPath(import.meta.url));
const REPO = resolve(HERE, '..', '..');
const RESOURCES = resolve(HERE, 'wpt-resources');

const DRAIN_ITERATIONS = 50000;
const SCRIPT_TIMEOUT_MS = 120000;

function sha256(bytes) {
  return createHash('sha256').update(bytes).digest('hex');
}

function readPinned(relativePath, expectedSha) {
  const buffer = readFileSync(join(RESOURCES, relativePath));
  const actual = sha256(buffer);
  if (expectedSha && actual !== expectedSha) {
    throw new Error(`Batch 4 resource ${relativePath} sha256 drift: expected ${expectedSha}, read ${actual}`);
  }
  return {buffer, sha256: actual, utf8: buffer.toString('utf8')};
}

export async function runNpmLane(selection, options = {}) {
  const parserMode = options.parser ?? process.env.TURBO_DOM_PARSER ?? 'native';
  const domConformance = options.domConformance ?? (process.env.TURBO_DOM_WPT_CONFORMANCE === 'chrome' ? 'chrome' : 'spec');
  const started = Date.now();

  // Pinned harness bytes (shared by every variant).
  const harness = readPinned('resources/testharness.js', '7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa');
  const reporter = readPinned('resources/testharnessreport.js', '3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae');

  const htmlInfo = readPinned(selection.source, selection.sha256);
  const html = htmlInfo.utf8;

  const inlineScripts = [];
  const extraScripts = [];
  const scriptRe = /<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi;
  let match;
  while ((match = scriptRe.exec(html))) {
    const attrs = match[1];
    const body = match[2];
    const srcMatch = attrs.match(/src\s*=\s*(?:"([^"]+)"|'([^']+)')/i);
    if (!srcMatch) { inlineScripts.push(body); continue; }
    const src = srcMatch[1] ?? srcMatch[2];
    if (src === '/resources/testharness.js' || src === '/resources/testharnessreport.js') continue;
    const entry = (selection.relativeResources || []).find((r) => r.ref === src);
    if (!entry) { extraScripts.push({src, error: `unrecognised relative script ${src}`}); continue; }
    const fixture = readPinned(entry.resolved, entry.sha256);
    extraScripts.push({src, code: fixture.utf8});
  }

  const bodyOnly = html.replace(/<script\b[^>]*>[\s\S]*?<\/script\s*>/gi, '');

  const {createEnvironment, setParserMode} = await import(pathToFileURL(join(REPO, 'src/runtime/index.mjs')));
  setParserMode(parserMode);
  const env = createEnvironment('<!doctype html><html><head></head><body></body></html>', {domConformance});

  const base = {};
  for (const key of [
    'console', 'URL', 'URLSearchParams', 'ArrayBuffer', 'Uint8Array',
    'Uint16Array', 'Uint32Array', 'Int32Array', 'Int16Array', 'Int8Array',
    'Float32Array', 'Float64Array', 'DataView', 'Promise', 'queueMicrotask',
    'Error', 'TypeError', 'RangeError', 'SyntaxError', 'ReferenceError',
    'EvalError', 'Symbol', 'Reflect', 'Proxy', 'Map', 'Set', 'WeakMap',
    'WeakSet', 'Object', 'Array', 'Function', 'JSON', 'Math', 'Date',
    'String', 'Number', 'Boolean', 'BigInt', 'RegExp', 'parseInt',
    'parseFloat', 'isNaN', 'isFinite', 'NaN', 'Infinity', 'undefined',
    'Atomics', 'encodeURI', 'decodeURI', 'encodeURIComponent',
    'decodeURIComponent',
  ]) {
    if (key in globalThis) base[key] = globalThis[key];
  }
  for (const key of env.globalKeys || []) {
    if (typeof key !== 'string') continue;
    try { base[key] = env.window[key]; } catch {}
  }
  const sandbox = new Proxy(base, {
    has(target, key) {
      if (Reflect.has(target, key)) return true;
      try {
        const value = env.window[key];
        return value !== undefined;
      } catch { return false; }
    },
    get(target, key) {
      if (Reflect.has(target, key)) return Reflect.get(target, key);
      try {
        const value = env.window[key];
        return value === undefined ? undefined : value;
      } catch { return undefined; }
    },
    set(target, key, value) { target[key] = value; return true; },
    defineProperty(target, key, descriptor) {
      return Reflect.defineProperty(target, key, descriptor);
    },
    getOwnPropertyDescriptor(target, key) { return Reflect.getOwnPropertyDescriptor(target, key); },
    ownKeys(target) { return Reflect.ownKeys(target); },
  });
  base.window = sandbox;
  base.self = sandbox;
  base.parent = sandbox;
  base.top = sandbox;
  base.globalThis = sandbox;

  const tasks = [];
  base.setTimeout = (fn, _delay, ...args) => { tasks.push(() => fn(...args)); return tasks.length; };
  base.clearTimeout = () => {};
  base.setInterval = () => 0;
  base.clearInterval = () => {};
  base.requestAnimationFrame = (fn) => { tasks.push(() => fn(1)); return tasks.length; };
  base.cancelAnimationFrame = () => {};

  let initError = null;
  try { env.document.body.innerHTML = bodyOnly; }
  catch (error) { initError = {stage: 'innerHTML', error: String(error && error.stack || error)}; }
  if (initError) { env.reset(); return {status: 'ERROR', lane: {parser: parserMode, domConformance}, ...initError, elapsedMs: Date.now() - started}; }

  const context = vm.createContext(sandbox);
  base.eval = (code) => vm.runInContext(String(code), context, {filename: 'eval', timeout: SCRIPT_TIMEOUT_MS});

  const runScript = (code, label) => {
    try { vm.runInContext(code, context, {filename: label, timeout: SCRIPT_TIMEOUT_MS}); return null; }
    catch (error) { return String(error && error.stack || error); }
  };

  const harnessError = runScript(harness.utf8, 'testharness.js');
  if (harnessError) { env.reset(); return {status: 'ERROR', lane: {parser: parserMode, domConformance}, stage: 'load-testharness', error: harnessError, elapsedMs: Date.now() - started}; }

  const results = [];
  sandbox.__results = results;
  sandbox.__completion = null;
  const installError = runScript(`
    setup({explicit_done: true, explicit_timeout: true});
    add_result_callback(function(t){ globalThis.__results.push({name: t.name, status: t.status, message: String(t.message||'').slice(0, 2048)}); });
    add_completion_callback(function(tests, status){ globalThis.__completion = {status: status.status, message: String(status.message||'').slice(0, 2048)}; });
  `, 'install-callbacks.js');
  if (installError) { env.reset(); return {status: 'ERROR', lane: {parser: parserMode, domConformance}, stage: 'install-callbacks', error: installError, elapsedMs: Date.now() - started}; }

  runScript(reporter.utf8, 'testharnessreport.js');

  const extraErrors = [];
  for (const entry of extraScripts) {
    if (entry.error) { extraErrors.push({src: entry.src, error: entry.error}); continue; }
    const err = runScript(entry.code, entry.src);
    if (err) extraErrors.push({src: entry.src, error: err});
  }

  const inlineErrors = [];
  for (let i = 0; i < inlineScripts.length; i++) {
    const err = runScript(inlineScripts[i], `<inline ${i}>`);
    if (err) inlineErrors.push({index: i, error: err});
  }

  runScript('done();', 'done()');
  for (let i = 0; i < DRAIN_ITERATIONS; i++) {
    if (!tasks.length && sandbox.__completion) break;
    const task = tasks.shift();
    if (task) {
      try { task(); }
      catch (error) { inlineErrors.push({task: i, error: String(error && error.stack || error)}); }
    } else {
      await Promise.resolve();
    }
  }

  const harnessCompletion = sandbox.__completion
    ? {status: ['OK', 'ERROR', 'TIMEOUT', 'PRECONDITION_FAILED'][sandbox.__completion.status] ?? sandbox.__completion.status, message: sandbox.__completion.message}
    : {status: 'INCOMPLETE', message: ''};

  const summary = {
    pass: results.filter((r) => r.status === 0).length,
    fail: results.filter((r) => r.status === 1).length,
    timeout: results.filter((r) => r.status === 2).length,
    notrun: results.filter((r) => r.status === 3).length,
    precondition: results.filter((r) => r.status === 4).length,
    total: results.length,
  };

  env.reset();
  return {
    status: 'OK',
    lane: {parser: parserMode, domConformance},
    url: selection.url,
    harnessCompletion,
    summary,
    results: results.map((r) => ({...r, status: ['PASS', 'FAIL', 'TIMEOUT', 'NOTRUN', 'PRECONDITION_FAILED'][r.status] ?? r.status})),
    extraScriptErrors: extraErrors,
    inlineScriptErrorCount: inlineErrors.length,
    elapsedMs: Date.now() - started,
  };
}
