import {conformanceMode,CONFORMANCE_ENV,CHROME_VERSION_ENV} from './conformance-mode.mjs';
import {nativeAssertionHarness,NATIVE_ASSERTION_FACTORY_SOURCE,nativeAssertionReceiptSource,nativeAssertionData} from './native-assertion-delivery.mjs';
import {XML_CLONE_SOURCE,validXmlCloneResources,NATIVE_XML_CLONE_MODEL,NATIVE_XML_CLONE_URL,nativeXmlCloneProof} from './cohorts/npm-xml-clone.mjs';
import {titleFor,validTitleResources,titleEvidence,TITLE_SENTINEL,consumeTitleSentinel} from './generated-title-proof.mjs';
import {INTERFACE_OBJECT_NAMES,INTERFACE_OBJECT_SENTINEL} from './cohorts/interface-objects.mjs';
import {OBSERVABLE_MAP_SOURCE,OBSERVABLE_MAP_GUARD,guardObservableMap} from './observable-map-guard.mjs';
import {OBSERVABLE_PASSIVE_SOURCE,OBSERVABLE_PASSIVE_GUARD,guardObservablePassive} from './observable-passive-guard.mjs';
import { SIGNAL_GUARD_SOURCE,SIGNAL_GUARD,guardSignal } from './signal-listener-guard.mjs';
import { CONSTRUCTIBLE_SOURCE, CONSTRUCTIBLE_GUARD, guardConstructible } from './constructible-listener-guard.mjs';
import { LEGACY_ACTIVATION_SOURCE, LEGACY_ACTIVATION_BLOB, validLegacyResources, LEGACY_SENTINEL, LEGACY_SENTINEL_NAME, LEGACY_SENTINEL_MESSAGE } from './legacy-activation-sentinel.mjs';
import { heldListener } from './listener-held.mjs';
import { TOUCH_SOURCE, TOUCH_BLOB, NATIVE_TOUCH_MODEL } from './cohorts/npm-window-events.mjs';
import { ABORT_PROOF_SOURCES, ABORT_PROOF_MODEL, ABORT_PROOF_SCRIPT, consumeAbortProof, validAbortProofResources } from './abort-listener-proof.mjs';
import { probeTimeoutResult } from './probe-timeout.mjs';
import { EVENT_CTOR_SOURCE, EVENT_CTOR_BLOB, EVENT_CTOR_TITLE, CUSTOM_EVENT_SENTINEL } from './cohorts/npm-window-events.mjs';
import { gitBlobHash } from './generated-window.mjs';
import { snapshotResources } from './resource-snapshot.mjs';
// A deliberately narrow browser-env adapter for synchronous generated Window tests.
// This does not implement WPT workers, async tests, variants or server origins.
import { mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

export function generatedMetadata(source, file, variant) {
  if (heldListener('browserEnv',file)) throw new Error('listener delivery unverified');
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

export function makeGeneratedProbe(scripts, { output = true, eventTitle = false, wheelSentinel = false, customEventSentinel = false, listenerErrorProbe = false, legacyActivationSentinel = false, abortSentinel = false, touchFeatureProof = false, pinnedTitle = null, interfaceObjectsProof = false, xmlCloneProof = false, xmlCloneMode = 'chrome-158' } = {}) {
  const guardedHarness=nativeAssertionHarness(scripts[0]);
  return `(async()=>{
    globalThis.__wptTasks=[];
    globalThis.setTimeout=(fn,delay)=>{if(!delay)__wptTasks.push(fn);return 1};
    globalThis.clearTimeout=()=>{};
    globalThis.__wptResults=[];globalThis.__wptComplete=null;
    let windowHost;
    if (${xmlCloneProof}) windowHost=(${nativeXmlCloneProof.toString()})(document,location,DOMParser,${JSON.stringify(NATIVE_XML_CLONE_URL)},${JSON.stringify(NATIVE_XML_CLONE_MODEL)},${JSON.stringify(xmlCloneMode)});
    if (${JSON.stringify(pinnedTitle)} !== null) {
      document.title = ${JSON.stringify(pinnedTitle)};
      if (document.getElementsByTagName('title')[0]?.firstChild?.data !== ${JSON.stringify(pinnedTitle)}) throw new Error('generated title unavailable');
    }
    if (${touchFeatureProof}) windowHost={model:${JSON.stringify(NATIVE_TOUCH_MODEL)},touchFeature:'ontouchstart' in document};
    if (${eventTitle}) {
      document.title = ${JSON.stringify(EVENT_CTOR_TITLE)};
      const title = document.getElementsByTagName('title')[0]?.firstChild?.data;
      if (title !== ${JSON.stringify(EVENT_CTOR_TITLE)}) throw new Error('generated title unavailable');
      let eventTypeErrorMatchesVm;
      let caught = false;
      try { Event(''); } catch (error) { caught = true; eventTypeErrorMatchesVm = error instanceof TypeError; }
      if (!caught) throw new Error('Event call did not throw');
      windowHost = {model:'generated-title',title,eventTypeErrorMatchesVm};
    }
    if (${wheelSentinel}) {
      const marker='__wptInlineWheelSentinel';
      if (marker in globalThis) throw new Error('wheel sentinel global is occupied');
      for (const element of [document.body,document.documentElement]) {
        if (!element || element.hasAttribute('onwheel')) throw new Error('wheel sentinel target unavailable');
        try {
          for (let attempt=0;attempt<2;attempt++) {
            element.setAttribute('onwheel', 'event.preventDefault(); window.__wptInlineWheelSentinel = event.defaultPrevented');
            delete globalThis[marker];
            element.dispatchEvent(new Event('wheel',{cancelable:true}));
            if (typeof globalThis[marker] !== 'boolean') throw new Error('inline wheel handler did not run');
          }
        } finally { element.removeAttribute('onwheel'); delete globalThis[marker]; }
      }
      windowHost={model:'inline-handler-sentinel',body:'passed',root:'passed'};
    }
    const scripts=${JSON.stringify(scripts)};
    const __domWptAssertionFactory=${guardedHarness===null?'null':NATIVE_ASSERTION_FACTORY_SOURCE};
    const __nativeAssertionStringify=JSON.stringify,__nativeAssertionSetPrototypeOf=Object.setPrototypeOf;
    let __nativeAssertionMeasure;
    let partial, safeStringify, safeCreate, safeApply, safeSetPrototypeOf;
    const partialFailure=reason=>{
      const report=safeCreate(null), empty=[];
      safeSetPrototypeOf(empty,null);
      report.outcome='harness-error'; report.reason=reason;
      report.results=empty; report.partialResults=partial; report.complete=null;
      return safeStringify(report);
    };
    for(let i=0;i<scripts.length;i++){
      try { if(i===0&&__domWptAssertionFactory){
      __domWptAssertionFactory.beforeHarness();
      ${guardedHarness??''}
      __nativeAssertionMeasure=__domWptAssertionFactory.bind();
    }else{(0,eval)(scripts[i]);} }
      catch (error) {
        if(i===0&&__domWptAssertionFactory) return __nativeAssertionStringify({outcome:'harness-error',reason:'native assertion helper startup unverified',results:[],complete:null});
        return partialFailure('document script failed');
      }
      if(i===0){
        partial=[]; Object.setPrototypeOf(partial,null);
        safeStringify=JSON.stringify; safeCreate=Object.create; safeApply=Reflect.apply; safeSetPrototypeOf=Object.setPrototypeOf;
        setup({explicit_done:true${output ? '' : ',output:false'}});
        add_result_callback(t=>{const target=__wptResults,push=target.push,name=t.name,status=t.status,message=t.message,row=safeCreate(null);row.name=typeof name==='string'?name:null;row.status=typeof status==='number'?status:null;row.message=typeof message==='string'?message:null;safeApply(push,target,[{name,status,message}]);partial[partial.length]=row});
        add_completion_callback((_,s)=>__wptComplete={status:s.status,message:s.message});
        if (${interfaceObjectsProof}) {
          const before=__wptResults.length;
          (0,eval)(${JSON.stringify(INTERFACE_OBJECT_SENTINEL)});
          const row=__wptResults[before];
          if (__wptResults.length!==before+1 || row?.name!=='__wpt_interface_sentinel__' || row.status!==1 || row.message!=='assert_true: interface assertion sentinel expected true got false') throw new Error('interface assertion sentinel failed');
          __wptResults.splice(before,1);
        }
        if (${JSON.stringify(pinnedTitle)} !== null) {
          const before=__wptResults.length;
          (0,eval)(${JSON.stringify(TITLE_SENTINEL)});
          if (!(${consumeTitleSentinel.toString()})(__wptResults,before)) throw new Error('generated title assertion sentinel failed');
        }
        if (${legacyActivationSentinel}) {
          const before=__wptResults.length;
          (0,eval)(${JSON.stringify(LEGACY_SENTINEL)});
          const row=__wptResults[before];
          if (__wptResults.length!==before+1 || row?.name!==${JSON.stringify(LEGACY_SENTINEL_NAME)} || row.status!==1 || row.message!==${JSON.stringify(LEGACY_SENTINEL_MESSAGE)}) throw new Error('legacy activation sentinel failed');
          __wptResults.pop();
          windowHost={model:'legacy-activation-sentinel',assertion:'captured-wpt-failure',binding:'native-window'};
        }
        if (${abortSentinel}) {
          const before=__wptResults.length;
          (0,eval)(${JSON.stringify(ABORT_PROOF_SCRIPT)});
          if (!(${consumeAbortProof.toString()})(__wptResults,before)) throw new Error('abort listener assertion proof failed');
          windowHost={model:'abort-listener-sentinel',abortSentinel:${JSON.stringify(ABORT_PROOF_MODEL)}};
        }
        if (${customEventSentinel}) {
          const before=__wptResults.length;
          (0,eval)(${JSON.stringify(CUSTOM_EVENT_SENTINEL)});
          if (__wptResults.length!==before+1 || __wptResults[before].name!=='__wpt_custom_sentinel__' || __wptResults[before].status!==1 || __wptResults[before].message!=='assert_unreached: custom sentinel assertion Reached unreachable code') throw new Error('CustomEvent assertion sentinel failed');
          __wptResults.pop();
          windowHost={model:'custom-event-sentinel',assertion:'captured-wpt-failure'};
        }
        partial.length=0; // Internal proof rows are not fixture results.
      }
    }
    if (${interfaceObjectsProof}) {
      const guard=globalThis.__wptInterfaceGuard;
      if (!guard?.done || !guard.seen || !guard.outer || guard.inner!==guard.outer*${INTERFACE_OBJECT_NAMES.length}) return JSON.stringify({outcome:'harness-error',reason:'interface enumeration delivery incomplete',results:__wptResults,complete:null});
      const expected=['Interface objects properties should not be Enumerable',...${JSON.stringify(INTERFACE_OBJECT_NAMES)}.map(name=>'Should be able to delete '+name+'.')];
      if (__wptResults.length!==expected.length || expected.some(name=>__wptResults.filter(row=>row.name===name).length!==1)) return JSON.stringify({outcome:'harness-error',reason:'interface objects WPT rows missing',results:__wptResults,complete:null});
    }
    try {
      done();dispatchEvent(new Event('load'));
      for(let n=0;__wptTasks.length&&n<1000;n++)__wptTasks.shift()();
      await Promise.resolve();
      return __nativeAssertionStringify(__nativeAssertionSetPrototypeOf({results:__wptResults,complete:__wptComplete,${guardedHarness===null?'':'assertionHost:'+nativeAssertionReceiptSource(scripts[0])+','}windowHost${listenerErrorProbe ? ",listenerErrors:globalThis.__wptListenerErrors" : ""}},null));
    } catch (error) {
      if(!partial) throw error;
      return partialFailure('document completion failed');
    }
  })()`;
}

export function validNativeTouchResources(source,resources) { return gitBlobHash(source)===TOUCH_BLOB && resources[TOUCH_SOURCE]==='ed46e304efbc2f046cfe7d316574abe717b8c81c8a8c56c5f6040ec3c6b3bcdc' && resources['resources/testharness.js']==='7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa' && resources['resources/testharnessreport.js']==='3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae' && Object.keys(resources).length===3; }

export function generatedProbeArgs(file, probeFile) {
  return file===XML_CLONE_SOURCE ? [probeFile,'--wpt-xml-clone-http'] : [probeFile];
}

function cli([rootArg, file, variant, executable, expectedArg]) {
  if (!rootArg || !file || !variant || !executable) throw new Error('usage: browser-env-generated.mjs WPT_ROOT SOURCE VARIANT_URL PROBE');
  if (heldListener('browserEnv',file)) { process.stdout.write(JSON.stringify({file,variant,outcome:'unsupported',reason:'listener delivery unverified',results:[],complete:null})); return; }
  let snapshot;
  try { snapshot = snapshotResources(rootArg, file, JSON.parse(expectedArg)); }
  catch (error) {
    process.stdout.write(JSON.stringify({file,variant,outcome:'harness-error',reason:`resource snapshot: ${error.message}`,resourceMismatch:true,observedResources:error.observedResources ?? {},resources:error.observedResources ?? {},results:[],complete:null}));
    return;
  }
  const {frozen,observed} = snapshot;
  if (ABORT_PROOF_SOURCES.includes(file) && !validAbortProofResources(file,variant,frozen)) { process.stdout.write(JSON.stringify({file,variant,outcome:'unsupported',reason:'unreviewed abort proof resources',resources:observed,results:[],complete:null})); return; }
  if (titleFor(file) && !validTitleResources(file,observed)) { process.stdout.write(JSON.stringify({file,variant,outcome:'unsupported',reason:'generated title resources changed',results:[],resources:observed})); return; }
  const source = frozen.get('/'+file).toString('utf8');
  if (file === LEGACY_ACTIVATION_SOURCE && (gitBlobHash(source) !== LEGACY_ACTIVATION_BLOB || !validLegacyResources(observed))) { process.stdout.write(JSON.stringify({file,variant,outcome:'unsupported',reason:'unreviewed legacy activation source',results:[]})); return; }
  if (file === TOUCH_SOURCE && !validNativeTouchResources(source,observed)) {process.stdout.write(JSON.stringify({file,variant,outcome:'unsupported',reason:'touch fixture or harness bytes not reviewed',resources:observed,results:[]}));return;}
  if (file === EVENT_CTOR_SOURCE && gitBlobHash(source) !== EVENT_CTOR_BLOB) { process.stdout.write(JSON.stringify({file,variant,outcome:'unsupported',reason:'unreviewed event constructor source',results:[]})); return; }
  if (file===XML_CLONE_SOURCE && !validXmlCloneResources(observed)) { process.stdout.write(JSON.stringify({file,variant,outcome:'unsupported',reason:'unreviewed XML clone resources',results:[]})); return; }
  let metadata;
  try { metadata = generatedMetadata(source, file, variant); }
  catch (error) { process.stdout.write(JSON.stringify({ file, variant, outcome: 'unsupported', reason: error.message, results: [] })); return; }
  const harness = frozen.get('/resources/testharness.js').toString('utf8');
  const scripts = [harness];
  for (const resource of metadata.scripts) {
    if (/^(?:[a-z]+:|\/\/)/i.test(resource) || resource.includes('?') || resource.includes('#')) { process.stdout.write(JSON.stringify({ file, variant, outcome: 'unsupported', reason: 'unsupported script origin or variant', results: [] })); return; }
    const path = resource.startsWith('/') ? resource.slice(1) : join(dirname(file), resource);
    const bytes = frozen.get('/'+path);
    if (!bytes) { process.stdout.write(JSON.stringify({file,variant,outcome:'unsupported',reason:'helper absent from preflight resource closure',results:[]})); return; }
    const script = bytes.toString('utf8');
    if (/\b(?:async_test|promise_test|promise_setup|fetch|importScripts|Worker|SharedWorker|ServiceWorker|setTimeout|setInterval)\s*\(/.test(script)) { process.stdout.write(JSON.stringify({ file, variant, outcome: 'unsupported', reason: 'asynchronous helper script is unsupported', results: [] })); return; }
    scripts.push(script);
  }
  try { scripts.push(file===OBSERVABLE_MAP_SOURCE ? guardObservableMap(source,observed) : file===OBSERVABLE_PASSIVE_SOURCE ? guardObservablePassive(source,observed) : file===CONSTRUCTIBLE_SOURCE ? guardConstructible(source,observed) : file===SIGNAL_GUARD_SOURCE ? guardSignal(source,observed) : source); }
  catch(error) { process.stdout.write(JSON.stringify({file,variant,outcome:'unsupported',reason:error.message,results:[]})); return; }
  const dir = mkdtempSync(join(tmpdir(), 'turbo-dom-wpt-window-'));
  try {
    const probeFile = join(dir, 'probe.js');
    writeFileSync(probeFile, makeGeneratedProbe(scripts,{output:!titleFor(file),eventTitle:file === EVENT_CTOR_SOURCE,legacyActivationSentinel:file === LEGACY_ACTIVATION_SOURCE,abortSentinel:ABORT_PROOF_SOURCES.includes(file),touchFeatureProof:file===TOUCH_SOURCE,pinnedTitle:titleFor(file) ?? null,xmlCloneProof:file===XML_CLONE_SOURCE,xmlCloneMode:conformanceMode(process.env[CONFORMANCE_ENV],process.env[CHROME_VERSION_ENV])}));
    const run = spawnSync(executable, generatedProbeArgs(file,probeFile), { encoding: 'utf8', timeout: 12000, maxBuffer: 8 * 1024 * 1024 });
    const timeout = probeTimeoutResult(run, file, observed);
    if (timeout) { process.stdout.write(JSON.stringify(timeout)); return; }
    if (run.error || run.status !== 0) throw new Error(run.error?.message || run.stderr || `exit ${run.status}`);
    const data = nativeAssertionData(JSON.parse(run.stdout));
    if(file===XML_CLONE_SOURCE)data.domConformance=conformanceMode(process.env[CONFORMANCE_ENV],process.env[CHROME_VERSION_ENV]);
    if (titleFor(file) && data.outcome !== 'harness-error') { if (data.results?.length!==1 || data.results[0].name!==titleFor(file) || ![0,1].includes(data.results[0].status)) { process.stdout.write(JSON.stringify({file,variant,outcome:'harness-error',reason:'generated title test delivery mismatch',resources:observed,results:data.results ?? [],complete:data.complete ?? null})); return; } data.windowHost=titleEvidence(file); data.outputSuppressed=true; }
    process.stdout.write(JSON.stringify({ file, variant, host: run.stderr.trim(), resources:observed, ...data, ...(data.outcome==='harness-error' ? {} : file===OBSERVABLE_MAP_SOURCE ? {windowHost:{model:'observable-map-guard',assertion:OBSERVABLE_MAP_GUARD}} : file===OBSERVABLE_PASSIVE_SOURCE ? {windowHost:{model:'observable-passive-guard',assertion:OBSERVABLE_PASSIVE_GUARD}} : file===CONSTRUCTIBLE_SOURCE ? {windowHost:{model:'constructible-listener-guard',assertion:CONSTRUCTIBLE_GUARD}} : file===SIGNAL_GUARD_SOURCE ? {windowHost:{model:'signal-listener-guard',assertion:SIGNAL_GUARD}} : {}) }));
  } finally { rmSync(dir, { recursive: true, force: true }); }
}
if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) cli(process.argv.slice(2));
