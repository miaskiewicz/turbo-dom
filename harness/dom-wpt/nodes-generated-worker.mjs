import {isWindowEventTarget} from '../../src/runtime/events.mjs';
import {runtimeEventBrandError} from './runtime-event-error-proof.mjs';
import {GENERATED_VM_MODEL,GENERATED_VM_HARNESS,GENERATED_VM_SENTINEL,consumeGeneratedVmProof} from './npm-generated-host.mjs';
import { validRuntimeAbortProvider } from './runtime-abort-provider.mjs';
import { createHarnessTimeoutOwner } from './harness-timeout-owner.mjs';
import {titleFor,validTitleResources,titleEvidence,TITLE_SENTINEL,consumeTitleSentinel} from './generated-title-proof.mjs';
import {OBSERVABLE_MAP_SOURCE,OBSERVABLE_MAP_GUARD,guardObservableMap} from './observable-map-guard.mjs';
import {OBSERVABLE_PASSIVE_SOURCE,OBSERVABLE_PASSIVE_GUARD,guardObservablePassive} from './observable-passive-guard.mjs';
import { XML_CLONE_SOURCE, XML_CLONE_MODEL, validXmlCloneResources } from './cohorts/npm-xml-clone.mjs';
import { SIGNAL_GUARD_SOURCE,SIGNAL_GUARD,guardSignal } from './signal-listener-guard.mjs';
import { CONSTRUCTIBLE_SOURCE, CONSTRUCTIBLE_GUARD, guardConstructible } from './constructible-listener-guard.mjs';
import { LEGACY_ACTIVATION_SOURCE, LEGACY_ACTIVATION_BLOB, validLegacyResources, LEGACY_SENTINEL, consumeLegacySentinel } from './legacy-activation-sentinel.mjs';
import { heldListener } from './listener-held.mjs';
import { ABORT_PROOF_SOURCES, ABORT_PROOF_MODEL, ABORT_PROOF_SCRIPT, consumeAbortProof, validAbortProofResources } from './abort-listener-proof.mjs';
import { NPM_OBSERVER_ASYNC, OBSERVER_MICROTASK_MODEL, OBSERVER_ASSERTION_MODEL, verifyObserverExecution } from './observer-npm-evidence.mjs';
import { HANDLE_LOOKUP_SOURCE, HANDLE_LOOKUP_BLOB, SIGNAL_SOURCE, SIGNAL_BLOB, listenerThrowReachesHost, EVENT_CTOR_SOURCE, EVENT_CTOR_BLOB, EVENT_CTOR_TITLE, HOST_ABORT_SOURCE, HOST_ABORT_ASYNC, HOST_ABORT_BLOB, HOST_ABORT_PROVIDER, WINDOW_HOST_MODEL, TOUCH_SOURCE, TOUCH_BLOB } from './cohorts/npm-window-events.mjs';
import { gitBlobHash, REVIEWED_ASYNC_BLOBS } from './generated-window.mjs';
import { SOURCE as ABORT_ANY, HELPER as ABORT_HELPER, BLOBS as ABORT_BLOBS } from './abort-any-window.mjs';
import { snapshotResources } from './resource-snapshot.mjs';
// Synchronous WPT generated-window scripts. A manifest review must admit each
// source: metadata validation cannot prove parser, realm or event-loop needs.
import { dirname, join, resolve } from 'node:path';
import { createHash } from 'node:crypto';
import { fileURLToPath } from 'node:url';
import vm from 'node:vm';
import { createEnvironment } from './npm-conformance-runtime.mjs';
import { collectApprovals, isReviewed, readCohorts } from './battery-plan.mjs';

const approvals = collectApprovals(await readCohorts(fileURLToPath(new URL('./cohorts', import.meta.url))));
const generated = /\.(?:window|any)\.js$/;
export class UnsupportedGenerated extends Error {}
const constructiblePlans=new WeakMap();
const generatedPlans=new WeakMap();
const generatedPlanIdentity=plan=>JSON.stringify([plan.file,plan.source,plan.scripts,plan.harness,plan.resources]);

// Only the window global and an empty variant are modeled. Metadata is
// evaluated before any test code, and unsupported cases fail closed.
export function validateGeneratedUrl(file, url) {
  if (!generated.test(file) || !url || url !== `/${file.replace(/\.js$/, '.html')}`)
    throw new UnsupportedGenerated('generated test URL or variant is unsupported');
}

export function generatedPlan(rootArg, file, variant, expected) {
  if (heldListener('npm',file)) throw new UnsupportedGenerated('listener delivery unverified');
  if (!isReviewed(approvals, file, variant, 'npm') || !generated.test(file) || file.split('/').includes('..'))
    throw new UnsupportedGenerated('generated test not reviewed for npm adapter');
  validateGeneratedUrl(file, variant);
  const {frozen,observed} = snapshotResources(rootArg, file, expected);
  if (file === XML_CLONE_SOURCE && !validXmlCloneResources(observed)) throw new UnsupportedGenerated('unreviewed XML clone resources');
  if (ABORT_PROOF_SOURCES.includes(file) && !validAbortProofResources(file,variant,frozen)) throw new UnsupportedGenerated('unreviewed abort proof resources');
  const read = path => { const bytes=frozen.get('/'+path); if (!bytes) throw new UnsupportedGenerated('helper absent from preflight resource closure'); return bytes.toString('utf8'); };
  const source = read(file);
  if (titleFor(file) && !validTitleResources(file,observed)) throw new UnsupportedGenerated('generated title resources changed');
  if (file === LEGACY_ACTIVATION_SOURCE && (gitBlobHash(source) !== LEGACY_ACTIVATION_BLOB || !validLegacyResources(observed))) throw new UnsupportedGenerated('unreviewed legacy activation source');
  if (file === HANDLE_LOOKUP_SOURCE && gitBlobHash(source) !== HANDLE_LOOKUP_BLOB) throw new UnsupportedGenerated('unreviewed handleEvent lookup source');
  if (file === SIGNAL_SOURCE && gitBlobHash(source) !== SIGNAL_BLOB) throw new UnsupportedGenerated('unreviewed signal listener source');
  if (file === EVENT_CTOR_SOURCE && gitBlobHash(source) !== EVENT_CTOR_BLOB) throw new UnsupportedGenerated('unreviewed event constructor source');
  if (file === TOUCH_SOURCE && gitBlobHash(source) !== TOUCH_BLOB) throw new UnsupportedGenerated('unreviewed touch feature source');
  if (NPM_OBSERVER_ASYNC.includes(file) && gitBlobHash(source) !== REVIEWED_ASYNC_BLOBS[file]) throw new UnsupportedGenerated('unreviewed async observer source');
  if (HOST_ABORT_ASYNC.includes(file) && gitBlobHash(source) !== (file === ABORT_ANY ? ABORT_BLOBS[file] : REVIEWED_ASYNC_BLOBS[file])) throw new UnsupportedGenerated('unreviewed async abort source');
  if (file === ABORT_ANY && gitBlobHash(read(ABORT_HELPER)) !== ABORT_BLOBS[ABORT_HELPER]) throw new UnsupportedGenerated('unreviewed async abort helper');
  if (file === HOST_ABORT_SOURCE && gitBlobHash(source) !== HOST_ABORT_BLOB) throw new UnsupportedGenerated('unreviewed host abort source');
  const scripts = [];
  for (const match of source.matchAll(/^\/\/\s*META:\s*([^=\s]+)\s*=\s*(.*?)\s*$/gm)) {
    const [, name, value] = match;
    if (name === 'script') {
      if (!value || /[?#]/.test(value) || /^(?:[a-z][a-z0-9+.-]*:|\/\/)/i.test(value))
        throw new UnsupportedGenerated('unsupported META script URL');
      const relative = value.startsWith('/') ? value.slice(1) : join(dirname(file), value);
      scripts.push({ name: value, source: read(relative) });
    } else if (name === 'global') {
      const globals = value.split(',').map(item => item.trim());
      if (!globals.includes('window') || globals.some(item => !item)) throw new UnsupportedGenerated('window global unavailable');
    } else if (name === 'title') {
      // A descriptive title has no runtime effect.
    } else {
      throw new UnsupportedGenerated(`unsupported META ${name}`);
    }
  }
  if (HOST_ABORT_ASYNC.includes(file)) {
    const expectedKeys=[file,'resources/testharness.js','resources/testharnessreport.js',...(file === ABORT_ANY ? [ABORT_HELPER] : [])].sort();
    if (JSON.stringify(Object.keys(observed).sort())!==JSON.stringify(expectedKeys)) throw new UnsupportedGenerated('unexpected async abort resource closure');
    const digest=text=>createHash('sha256').update(text).digest('hex');
    if (digest(read('resources/testharness.js'))!=='7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa' || digest(read('resources/testharnessreport.js'))!=='3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae') throw new UnsupportedGenerated('unreviewed async abort harness');
  }
  if (NPM_OBSERVER_ASYNC.includes(file)) {
    const expectedKeys=[file,'resources/testharness.js','resources/testharnessreport.js'].sort();
    if (scripts.length || JSON.stringify(Object.keys(observed).sort())!==JSON.stringify(expectedKeys)) throw new UnsupportedGenerated('unexpected observer resource closure');
    const digest=text=>createHash('sha256').update(text).digest('hex');
    if (digest(read('resources/testharness.js'))!=='7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa' || digest(read('resources/testharnessreport.js'))!=='3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae') throw new UnsupportedGenerated('unreviewed observer harness');
  }
  const guardedSource=file===OBSERVABLE_MAP_SOURCE ? guardObservableMap(source,observed) : file===OBSERVABLE_PASSIVE_SOURCE ? guardObservablePassive(source,observed) : file===CONSTRUCTIBLE_SOURCE ? guardConstructible(source,observed) : file===SIGNAL_GUARD_SOURCE ? guardSignal(source,observed) : source;
  const plan={ file, source:guardedSource, scripts, harness: read('resources/testharness.js'), resources:observed };
  if (titleFor(file)) constructiblePlans.set(plan,JSON.stringify([plan.source,plan.scripts,plan.harness,plan.resources]));
  if([CONSTRUCTIBLE_SOURCE,SIGNAL_GUARD_SOURCE,XML_CLONE_SOURCE,OBSERVABLE_PASSIVE_SOURCE,OBSERVABLE_MAP_SOURCE].includes(file)) constructiblePlans.set(plan,JSON.stringify([plan.source,plan.scripts,plan.harness,plan.resources]));
  generatedPlans.set(plan,{identity:generatedPlanIdentity(plan),snapshot:Object.freeze({...plan,scripts:Object.freeze(plan.scripts.map(script=>Object.freeze({...script}))),resources:Object.freeze({...plan.resources})})});
  return plan;
}

export async function executeGenerated(plan, create = createEnvironment, { timeoutMs = 8000 } = {}) {
  const admission=generatedPlans.get(plan);
  if(admission && admission.identity!==generatedPlanIdentity(plan)) throw new UnsupportedGenerated('unverified guarded plan: generated admission changed');
  if(([CONSTRUCTIBLE_SOURCE,SIGNAL_GUARD_SOURCE,XML_CLONE_SOURCE,OBSERVABLE_PASSIVE_SOURCE,OBSERVABLE_MAP_SOURCE].includes(plan.file) || titleFor(plan.file)) && constructiblePlans.get(plan)!==JSON.stringify([plan.source,plan.scripts,plan.harness,plan.resources])) throw new UnsupportedGenerated('unverified guarded plan');
  if (plan.file === LEGACY_ACTIVATION_SOURCE && (!validLegacyResources(plan.resources) || gitBlobHash(plan.source) !== LEGACY_ACTIVATION_BLOB || plan.scripts.length || createHash('sha256').update(plan.harness).digest('hex') !== plan.resources['resources/testharness.js'])) throw new UnsupportedGenerated('unverified legacy activation plan');
  if(admission)plan=admission.snapshot;
  const env = create(plan.file === EVENT_CTOR_SOURCE ? '<!doctype html><html><head><title>Event constructors</title></head><body></body></html>' : titleFor(plan.file) ? '<!doctype html><html><head><title>'+titleFor(plan.file)+'</title></head><body></body></html>' : '<!doctype html><html><head></head><body></body></html>');
  let ownedTimers;
  try {
    if ([HOST_ABORT_SOURCE,...HOST_ABORT_ASYNC,SIGNAL_SOURCE].includes(plan.file) && !validRuntimeAbortProvider(env.window)) throw new UnsupportedGenerated('host abort provider unavailable');
    const touchFeature = plan.file === TOUCH_SOURCE ? ('ontouchstart' in env.document) : undefined;
    const sandbox = {};
    for (const key of env.globalKeys) if (typeof key === 'string') {
      try { sandbox[key] = env.window[key]; } catch {}
    }
    const context = vm.createContext(sandbox);
    ownedTimers = typeof plan.harness === 'string' && createHash('sha256').update(plan.harness).digest('hex') === '7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa' ? createHarnessTimeoutOwner() : null;
    const initializeHarness = run => ownedTimers ? ownedTimers.capture(run) : run();
    if (plan.file === XML_CLONE_SOURCE && (typeof env.window.DOMParser !== 'function' || context.DOMParser !== env.window.DOMParser)) throw new UnsupportedGenerated('runtime DOMParser unavailable');
    context.self = context.window = context.parent = context.top = context.globalThis = context;
    context.setTimeout = ownedTimers?.setTimeout ?? setTimeout;
    context.clearTimeout = ownedTimers?.clearTimeout ?? clearTimeout;
    context.setInterval = setInterval;
    context.clearInterval = clearInterval;
    if (plan.file === HANDLE_LOOKUP_SOURCE) {
      if (!listenerThrowReachesHost(env,new env.window.EventTarget())) throw new UnsupportedGenerated('listener throws do not reach host');
      context.window = env.window;
      if (context.window !== env.window) throw new UnsupportedGenerated('runtime Window unavailable');
    }
    let signalErrorRealm;
    if (plan.file === SIGNAL_SOURCE) {
      if (!listenerThrowReachesHost(env,new env.window.EventTarget())) throw new UnsupportedGenerated('listener throws do not reach host');
      signalErrorRealm = vm.runInContext(`(() => { try { new EventTarget().addEventListener('x', () => {}, {signal:null}); return 'none'; } catch (error) { return error instanceof TypeError ? 'vm' : 'other'; } })()`, context);
    }
    let eventTypeErrorMatchesVm;
    if (titleFor(plan.file) && env.document.getElementsByTagName('title')[0]?.firstChild?.data !== titleFor(plan.file)) throw new UnsupportedGenerated('generated title unavailable');
    if (plan.file === EVENT_CTOR_SOURCE) {
      if (env.document.getElementsByTagName('title')[0]?.firstChild?.data !== EVENT_CTOR_TITLE) throw new UnsupportedGenerated('generated title unavailable');
      eventTypeErrorMatchesVm = vm.runInContext(`(() => { try { Event(''); } catch (error) { return error instanceof TypeError; } throw new Error('Event call did not throw'); })()`, context);
    }
    const results = [];
    let complete = null;
    initializeHarness(() => vm.runInContext(plan.harness, context, { filename: 'resources/testharness.js', timeout: 5000 }));
    if (typeof context.setup !== 'function' || typeof context.done !== 'function' ||
        typeof context.add_result_callback !== 'function' || typeof context.add_completion_callback !== 'function')
      throw new Error('invalid WPT testharness');
    initializeHarness(() => context.setup({ explicit_done: true, ...(titleFor(plan.file) ? {output:false} : {}) }));
    context.add_result_callback(test => results.push({ name: test.name, status: test.status, message: test.message }));
    context.add_completion_callback((_, status) => { complete = { status: status.status, message: status.message }; ownedTimers?.complete(); });
    if (titleFor(plan.file)) {
      const before=results.length;vm.runInContext(TITLE_SENTINEL,context,{filename:'generated-title-sentinel.js',timeout:5000});
      if(!consumeTitleSentinel(results,before)) { context.done(); throw new UnsupportedGenerated('generated title assertion sentinel failed'); }
    }
    if (plan.file === LEGACY_ACTIVATION_SOURCE) {
      const before=results.length;
      vm.runInContext(LEGACY_SENTINEL,context,{filename:'legacy-activation-sentinel.js',timeout:5000});
      if (!consumeLegacySentinel(results,before)) throw new UnsupportedGenerated('legacy activation sentinel failed');
    }
    if (ABORT_PROOF_SOURCES.includes(plan.file)) {
      const before=results.length;vm.runInContext(ABORT_PROOF_SCRIPT,context,{filename:'abort-listener-proof.js',timeout:5000});
      if(!consumeAbortProof(results,before)) throw new UnsupportedGenerated('abort listener assertion proof failed');
    }
    let generatedHost;
    if(admission && createHash('sha256').update(plan.harness).digest('hex')===GENERATED_VM_HARNESS) {
      let foreignError;
      try { foreignError=runtimeEventBrandError(env.window); }
      catch(error) { throw new UnsupportedGenerated('runtime event error proof failed: '+error.message); }
      context.__generatedVmForeignError=foreignError;
      try {
        const vmIntrinsics=vm.runInContext(`(()=>{
          let prototype;try {null.generatedVmIntrinsic}catch(error){prototype=Object.getPrototypeOf(error)}
          const constructor=Object.getOwnPropertyDescriptor(prototype,'constructor')?.value;
          return typeof constructor==='function' && constructor===TypeError && constructor.prototype===prototype &&
            Function.prototype.toString.call(constructor)==='function TypeError() { [native code] }' &&
            Object.getPrototypeOf(__generatedVmForeignError)!==prototype;
        })()`,context,{filename:'generated-vm-intrinsic-proof.js',timeout:5000});
        if(!vmIntrinsics)throw new UnsupportedGenerated('runtime and VM error intrinsics are unverified');
        const before=results.length;
        vm.runInContext(GENERATED_VM_SENTINEL,context,{filename:'generated-vm-host-sentinel.js',timeout:5000});
        if(!consumeGeneratedVmProof(results,before)) throw new UnsupportedGenerated('generated VM assertion proof failed');
        const topology=vm.runInContext('({windowIsGlobal:window===this,globalThisIsGlobal:globalThis===this,defaultViewIsGlobal:document.defaultView===this,observedDocument:document,observedDefaultView:document.defaultView,observedWindow:window})',context,{filename:'generated-vm-topology-proof.js',timeout:5000});
        const documentIsRuntime=topology.observedDocument===env.document;
        const defaultViewIsRuntime=topology.observedDefaultView===env.window;
        const windowIsRuntime=topology.observedWindow===env.window;
        delete topology.observedDocument;delete topology.observedDefaultView;delete topology.observedWindow;
        if(!isWindowEventTarget(env.window) || !documentIsRuntime || !defaultViewIsRuntime || context.document!==env.document || env.document.defaultView!==env.window || windowIsRuntime!==(plan.file===HANDLE_LOOKUP_SOURCE) || plan.file===HANDLE_LOOKUP_SOURCE && context.window!==env.window)throw new UnsupportedGenerated('generated VM runtime binding unverified');
        if(topology.globalThisIsGlobal!==true || topology.windowIsGlobal!==(plan.file!==HANDLE_LOOKUP_SOURCE) || topology.defaultViewIsGlobal!==false)throw new UnsupportedGenerated('generated VM top-level identity unverified');
        generatedHost={model:GENERATED_VM_MODEL,...topology,documentIsRuntime,defaultViewIsRuntime,windowIsRuntime,runtimeErrorRealm:'foreign-to-vm',failedAssertion:'captured-failure',foreignErrorAssertion:'captured-failure'};
      } finally { delete context.__generatedVmForeignError; }
    }
    let observerExecution;
    if(NPM_OBSERVER_ASYNC.includes(plan.file)) {
      if(!admission || !generatedHost)throw new UnsupportedGenerated('observer execution plan or topology unverified');
      try {observerExecution=await verifyObserverExecution(context,env,results);}
      catch(error) {throw new UnsupportedGenerated('actual observer execution proof failed: '+error.message);}
    }
    // If a script calls an async WPT API, do not misreport a caught exception as
    // a DOM failure. The harness must report this source unsupported instead.
    let asyncRequested = false;
    for (const name of ['async_test', 'promise_test', 'promise_setup']) if (!HOST_ABORT_ASYNC.includes(plan.file) && !NPM_OBSERVER_ASYNC.includes(plan.file) && typeof context[name] === 'function') {
      context[name] = () => { asyncRequested = true; throw new Error('async WPT unsupported'); };
    }
    try {
      for (const script of plan.scripts) vm.runInContext(script.source, context, { filename: script.name, timeout: 5000 });
      vm.runInContext(plan.source, context, { filename: plan.file, timeout: 5000 });
    } catch (error) {
      if (asyncRequested) throw new UnsupportedGenerated('async WPT unsupported');
      throw error;
    }
    if (asyncRequested) throw new UnsupportedGenerated('async WPT unsupported');
    if (titleFor(plan.file) && (results.length!==1 || results[0].name!==titleFor(plan.file) || ![0,1].includes(results[0].status))) { context.done(); return {file:plan.file,outcome:'harness-error',reason:'generated title test delivery mismatch',results,complete,resources:plan.resources}; }
    context.done();
    env.window.dispatchEvent(new env.window.Event('load'));
    // Allow synchronous harness completion scheduled through the event loop.
    const asyncAbort = HOST_ABORT_ASYNC.includes(plan.file) || NPM_OBSERVER_ASYNC.includes(plan.file);
    const deadline = Date.now() + (asyncAbort ? timeoutMs : 100);
    while (!complete && Date.now() < deadline) await new Promise(resolve => setTimeout(resolve, 10));
    return { file: plan.file, results, complete, resources:plan.resources, ...(generatedHost ? {generatedHost} : {}), ...(titleFor(plan.file) ? {outputSuppressed:true} : {}), ...(asyncAbort && !complete ? {outcome:'timeout',reason:'async test did not complete before deadline'} : {}), ...(titleFor(plan.file) ? {windowHost:titleEvidence(plan.file)} : plan.file === OBSERVABLE_MAP_SOURCE ? {windowHost:{model:'observable-map-guard',assertion:OBSERVABLE_MAP_GUARD}} : plan.file === OBSERVABLE_PASSIVE_SOURCE ? {windowHost:{model:'observable-passive-guard',assertion:OBSERVABLE_PASSIVE_GUARD}} : plan.file === XML_CLONE_SOURCE ? {windowHost:{model:XML_CLONE_MODEL}} : plan.file === CONSTRUCTIBLE_SOURCE ? {windowHost:{model:'constructible-listener-guard',assertion:CONSTRUCTIBLE_GUARD}} : [HOST_ABORT_SOURCE,...HOST_ABORT_ASYNC].includes(plan.file) ? {windowHost:{model:WINDOW_HOST_MODEL,abortProvider:HOST_ABORT_PROVIDER,...(ABORT_PROOF_SOURCES.includes(plan.file)?{abortSentinel:ABORT_PROOF_MODEL}:{})}} : plan.file === LEGACY_ACTIVATION_SOURCE ? {windowHost:{model:'legacy-activation-sentinel',assertion:'captured-wpt-failure',binding:'split-vm-global'}} : plan.file === TOUCH_SOURCE ? {windowHost:{model:WINDOW_HOST_MODEL,touchFeature}} : plan.file === EVENT_CTOR_SOURCE ? {windowHost:{model:'generated-title',title:EVENT_CTOR_TITLE,eventTypeErrorMatchesVm}} : plan.file === SIGNAL_SOURCE ? {windowHost:{model:WINDOW_HOST_MODEL,abortProvider:HOST_ABORT_PROVIDER,listenerThrowProbe:'passed',signalErrorRealm,listenerGuard:SIGNAL_GUARD}} : plan.file === HANDLE_LOOKUP_SOURCE ? {windowHost:{model:WINDOW_HOST_MODEL,windowBinding:'runtime-window',listenerThrowProbe:'passed'}} : NPM_OBSERVER_ASYNC.includes(plan.file) ? {windowHost:{model:WINDOW_HOST_MODEL,microtasks:OBSERVER_MICROTASK_MODEL,observerAssertion:OBSERVER_ASSERTION_MODEL,observerExecution}} : {}) };

  } catch (error) {
    ownedTimers?.complete();
    throw error;
  } finally { env.reset?.(); }
}

async function main() {
  const [root, file, variant, expectedArg] = process.argv.slice(2);
  if (!root || !file || !variant) throw new Error('Usage: nodes-generated-worker.mjs WPT_ROOT PATH WPT_URL');
  let plan;
  try { plan = generatedPlan(root, file, variant, JSON.parse(expectedArg)); }
  catch (error) {
    if (error instanceof UnsupportedGenerated) throw error;
    process.stdout.write(JSON.stringify({file,variant,outcome:'harness-error',reason:`resource snapshot: ${error.message}`,resourceMismatch:true,observedResources:error.observedResources ?? {},resources:error.observedResources ?? {},results:[],complete:null}));
    return;
  }
  if(plan.resources['resources/testharness.js']!==GENERATED_VM_HARNESS || plan.resources['resources/testharnessreport.js']!=='3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae') throw new UnsupportedGenerated('generated fixture requires pinned harness resources');
  const closure=[file,'resources/testharness.js','resources/testharnessreport.js',...plan.scripts.map(script=>script.name.startsWith('/')?script.name.slice(1):join(dirname(file),script.name))];
  if(JSON.stringify([...new Set(closure)].sort())!==JSON.stringify(Object.keys(plan.resources).sort())) throw new UnsupportedGenerated('generated resource closure differs from executed scripts');
  const result = await executeGenerated(plan);
  if ([HOST_ABORT_SOURCE,...HOST_ABORT_ASYNC,...NPM_OBSERVER_ASYNC, XML_CLONE_SOURCE, TOUCH_SOURCE, EVENT_CTOR_SOURCE, SIGNAL_SOURCE, HANDLE_LOOKUP_SOURCE, LEGACY_ACTIVATION_SOURCE].includes(file) && (result.complete?.status === 0 || result.outcome === 'timeout')) {
    // The abort fixtures may schedule real timers. After completion or timeout,
    // exit so the testharness watchdog and pending timers cannot hold the worker.
    await new Promise(resolve => process.stdout.write(JSON.stringify(result), resolve));
    process.exit(0);
  }
  process.stdout.write(JSON.stringify(result));
}
if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch(error => {
    if (error instanceof UnsupportedGenerated) {
      process.stdout.write(JSON.stringify({ file: process.argv[3], outcome: 'unsupported', reason: error.message, results: [], complete: null }));
    } else { console.error(error.message); process.exitCode = 2; }
  });
}
