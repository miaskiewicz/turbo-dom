import { createHash } from 'node:crypto';
import { mkdtempSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { spawnSync } from 'node:child_process';
import vm from 'node:vm';
import { snapshotResources } from './resource-snapshot.mjs';
import { documentScripts } from './browser-env-document.mjs';
import { makeAsyncProbe } from './browser-env-async.mjs';
import { nativeAssertionData } from './native-assertion-delivery.mjs';
import { createEnvironment } from './npm-conformance-runtime.mjs';
import { setHyperlinkActivationHost } from '../../src/runtime/dom.mjs';
import { dispatchTrustedEvent } from '../../src/runtime/events.mjs';
import { initializeAssertionFactory, executeAssertionHarness } from './npm-assertion-execution.mjs';
import { assertionDeliveryObservation, validAssertionDelivery } from './assertion-delivery-proof.mjs';
import { validNext50EventResources, NEXT50_EVENT_LISTENER_SENTINEL, consumeNext50EventSentinel } from './next50-events.mjs';

const [root, engine, file, executable, expectedJson] = process.argv.slice(2);
const write = data => process.stdout.write(JSON.stringify(data), () => process.exit(0));
let snapshot;
try { snapshot = snapshotResources(root, file, JSON.parse(expectedJson)); }
catch (error) { write({file, outcome:'harness-error', reason:error.message, resources:error.observedResources ?? {}, results:[], complete:null}); await new Promise(() => {}); }
const resources = snapshot.observed;
if (!validNext50EventResources(file, resources)) { write({file, outcome:'unsupported', reason:'unreviewed next50 event resource closure', resources, results:[], complete:null}); await new Promise(() => {}); }
const source = snapshot.frozen.get('/' + file).toString('utf8');
const generated = file.endsWith('.js');
const fixturePath = '/' + file.replace(/\.js$/, '.html'), fixtureUrl = 'http://wpt.invalid' + fixturePath;
const blocks = generated ? [{inline:source}] : documentScripts(source);
const program = [];
for (const block of blocks) {
  if (block.source === '/resources/testharness.js' || block.source === '/resources/testharnessreport.js') continue;
  const name = block.source ? block.source.startsWith('/') ? block.source.slice(1) : join(dirname(file), block.source) : file;
  const script = block.source ? snapshot.frozen.get('/' + name)?.toString('utf8') : block.inline;
  if (typeof script !== 'string') throw Error('script is absent from frozen resources');
  program.push({name, script});
}
const harness = snapshot.frozen.get('/resources/testharness.js').toString('utf8');
if (engine === 'browserEnv') {
  const dir = mkdtempSync(join(tmpdir(), 'turbo-dom-wpt-next50-event-'));
  try {
    const probe = join(dir, 'probe.js'), document = join(dir, 'fixture.html');
    const scripts = [harness, `setup({output:false});if(location.pathname!==${JSON.stringify(fixturePath)})throw Error('fixture URL host mismatch');`, ...program.map(step => step.script), NEXT50_EVENT_LISTENER_SENTINEL];
    writeFileSync(probe, makeAsyncProbe(scripts));
    writeFileSync(document, generated ? '<!doctype html>' : source);
    const run = spawnSync(executable, [probe, document], {encoding:'utf8', timeout:12000, maxBuffer:16 * 1024 * 1024, env:{...process.env,TURBO_DOM_WPT_DOCUMENT_URL:fixtureUrl,...(file==='dom/events/Event-dispatch-click.html'?{TURBO_DOM_WPT_JAVASCRIPT_URL_HOST:'1'}:{})}});
    if (run.error?.code === 'ETIMEDOUT') write({file, outcome:'timeout', resources, results:[], complete:null});
    else if (run.error || run.status !== 0) write({file, outcome:'harness-error', reason:run.error?.message || run.stderr, resources, results:[], complete:null});
    else {
      const data = nativeAssertionData(JSON.parse(run.stdout));
      if (!consumeNext50EventSentinel(data.results)) write({file, outcome:data.outcome === 'timeout' ? 'timeout' : 'harness-error', reason:data.reason || 'native listener assertion proof failed', resources, partialResults:data.partialResults ?? data.results ?? [], nativeFailure:data, results:[], complete:null});
      else write({file, variant:'/' + file.replace(/\.js$/, '.html'), resources, clock:'virtual', host:run.stderr.trim(), ...data, listenerAssertion:'captured-wpt-failure', ...(file==='dom/events/Event-dispatch-click.html'?{navigationHost:{model:'same-document-javascript-url-eval',authority:'probe-host-internals'}}:{})});
    }
  } finally { rmSync(dir, {recursive:true, force:true}); }
} else if (engine === 'npm') {
  const nativeTimeout = setTimeout, nativeImmediate = setImmediate;
  const env = createEnvironment(generated ? '<!doctype html>' : source, {url:fixtureUrl});
  if (env.window.location.pathname !== fixturePath) throw Error('fixture URL host mismatch');
  const host = globalThis;
  const excluded = new Set(['globalThis', 'TypeError', 'Error', 'RangeError', 'SyntaxError', 'ReferenceError', 'EvalError', 'URIError', 'AggregateError', 'Object', 'Array', 'Function', 'Promise', 'Symbol', 'Reflect']);
  for (const key of env.globalKeys) if (typeof key === 'string' && !excluded.has(key)) {
    try { Object.defineProperty(host, key, {value:env.window[key], writable:true, configurable:true, enumerable:true}); } catch {}
  }
  host.window = host.self = host.parent = host.top = env.window;
  if (file === 'dom/events/Event-dispatch-click.html') setHyperlinkActivationHost(env.document, element => {
    const href = element.href;
    if (!/^javascript:/i.test(href)) return;
    nativeTimeout(() => vm.compileFunction('with (window) { return eval(source); }', ['window', 'source'])(env.window, decodeURIComponent(href.slice(11))), 0);
  });
  const onRejection = (reason, promise) => {
    const event = new env.window.Event('unhandledrejection', {cancelable:true});
    Object.assign(event, {reason, promise});
    dispatchTrustedEvent(env.window, event);
  };
  process.on('unhandledRejection', onRejection);
  const factory = initializeAssertionFactory(host, env.window, {main:true});
  const measure = executeAssertionHarness(harness, host, factory, {main:true, filename:'resources/testharness.js'});
  for (const key of Object.getOwnPropertyNames(env.window)) if (!(key in host)) {
    try { host[key] = env.window[key]; } catch {}
  }
  if (!validAssertionDelivery(assertionDeliveryObservation(measure))) throw Error('canonical assertion proof failed');
  let results = [], complete = null, finish;
  const completion = new Promise(resolve => { finish = resolve; });
  host.setup({explicit_done:true, output:false});
  host.add_result_callback(t => results.push({name:t.name, status:t.status, message:t.message}));
  host.add_completion_callback((_, status) => { complete = {status:status.status, message:status.message}; finish(); });
  try { for (const step of program) vm.runInThisContext(step.script, {filename:step.name, timeout:5000}); }
  catch (error) { write({file, outcome:'harness-error', reason:String(error?.stack || error), resources, results, complete:null}); await new Promise(() => {}); }
  vm.runInThisContext(NEXT50_EVENT_LISTENER_SENTINEL, {filename:'next50-listener-proof.js', timeout:5000});
  if (!consumeNext50EventSentinel(results)) {
    write({file, outcome:'harness-error', reason:'listener assertion proof failed', resources, partialResults:results, results:[], complete:null});
    await new Promise(() => {});
  }
  host.done();
  env.window.dispatchEvent(new env.window.Event('load'));
  await Promise.race([completion, new Promise(resolve => nativeTimeout(resolve, 10000))]);
  await new Promise(resolve => nativeImmediate(resolve));
  process.removeListener('unhandledRejection', onRejection);
  const assertionHost = assertionDeliveryObservation(measure);
  if (!validAssertionDelivery(assertionHost)) write({file, outcome:'harness-error', reason:'canonical assertion proof changed', resources, results, complete:null});
  else write({file, variant:'/' + file.replace(/\.js$/, '.html'), resources, results, complete, assertionHost, clock:'node-real', executedProgram:program.map(step => ({name:step.name, sha256:createHash('sha256').update(step.script).digest('hex')})), windowHost:{model:'npm-next50-native-node-realm', windowIsGlobal:false, listenerAssertion:'captured-wpt-failure'}, ...(file==='dom/events/Event-dispatch-click.html'?{navigationHost:{model:'same-document-javascript-url-eval',authority:'npm-runtime-navigation-callback'}}:{})});
} else throw Error('unsupported next50 event engine');
await new Promise(() => {});
