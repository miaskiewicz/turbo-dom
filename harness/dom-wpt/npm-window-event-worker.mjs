import {initializeAssertionFactory,executeAssertionHarness} from './npm-assertion-execution.mjs';
import {assertionDeliveryObservation,validAssertionDelivery} from './assertion-delivery-proof.mjs';
import {CANCELED_SOURCE} from './canceled-assertion-guard.mjs';
import {captureRuntimeChannelBindings,installRuntimeChannelBindings} from './runtime-channel-provider.mjs';
import { INTERFACE_OBJECTS, INTERFACE_OBJECTS_NPM_MODEL, npmLoadFactory } from './cohorts/interface-objects.mjs';
import { snapshotResources } from './resource-snapshot.mjs';
import { HISTORICAL_PROOF_MODEL, HISTORICAL_PROOF_SCRIPT, consumeHistoricalProof } from './historical-mutation-proof.mjs';
import { PRESTOP_SOURCES, PRESTOP_MODEL, npmPrestopSentinel } from './prestopped-sentinel.mjs';
import { heldListener } from './listener-held.mjs';
import { WINDOW_PATH_MODEL, npmPathSentinel } from './window-path-guard.mjs';
// Exact fixtures use a real npm Window, but run with a separate VM global.
import { createHash } from 'node:crypto';
import { DOMCONTENT_SOURCE } from './cohorts/events-synchronous-async.mjs';
import { readFileSync, realpathSync } from 'node:fs';
import { resolve, sep } from 'node:path';
import vm from 'node:vm';
import { INIT_GUARD_SOURCES, npmInitSentinel } from './cohorts/init-event-sentinel.mjs';
import { createEnvironment } from './npm-conformance-runtime.mjs';
import { HELD_WINDOW_ERROR_SOURCE, CUSTOM_EVENT_SOURCE, CUSTOM_EVENT_SENTINEL, consumeCustomEventSentinel, EVENT_WINDOW_BLOBS, NAMED_SELECTOR_SOURCES, NAMED_SELECTOR_PROOF, NAMED_WINDOW_PROVIDER, WINDOW_HOST_MODEL, stageNamedGlobals, historicalTimeout, HISTORICAL_MUTATION_SOURCE, INIT_EVENT_SOURCE, CHANNEL_SOURCE, CHANNEL_PROVIDER, validRuntimeChannelProvider, SINGLE_ERROR_SOURCE, shouldForwardSingleTestError, singleTestTimeout, WINDOW_PATH_SOURCE, listenerThrowReachesHost } from './cohorts/npm-window-events.mjs';
const HARNESS = '7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa';
const REPORTER = '3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae';
const trustedStringify=JSON.stringify;
const [rootArg, file, expectedArg] = process.argv.slice(2), root = realpathSync(rootArg);
if(heldListener('npm',file) || [HELD_WINDOW_ERROR_SOURCE].includes(file)) { process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'outer listener delivery unverified',results:[],complete:null}),()=>process.exit(0)); await new Promise(()=>{}); }
const digest = value => createHash('sha256').update(value).digest('hex');
function resource(name) { const path=realpathSync(resolve(root,name)); if(!path.startsWith(root+sep)) throw Error('resource outside WPT root'); return readFileSync(path,'utf8'); }
let source, harness, reporter, resources;
if (file===CANCELED_SOURCE || file===HISTORICAL_MUTATION_SOURCE || Object.hasOwn(NAMED_SELECTOR_SOURCES,file)) {
  try {
    const snapshot=snapshotResources(rootArg,file,JSON.parse(expectedArg));
    resources=snapshot.observed;
    if (Object.keys(resources).length!==3 || !resources['resources/testharnessreport.js']) throw Error('unexpected resource closure');
    source=snapshot.frozen.get('/'+file).toString('utf8');
    harness=snapshot.frozen.get('/resources/testharness.js').toString('utf8');
    reporter=snapshot.frozen.get('/resources/testharnessreport.js').toString('utf8');
  } catch(error) {
    process.stdout.write(JSON.stringify({file,outcome:'harness-error',reason:`resource snapshot: ${error.message}`,resourceMismatch:true,resources:error.observedResources??{},results:[],complete:null}),()=>process.exit(0)); await new Promise(()=>{});
  }
} else { source=resource(file); harness=resource('resources/testharness.js'); reporter=resource('resources/testharnessreport.js'); }
if (!EVENT_WINDOW_BLOBS[file] || digest(source)!==EVENT_WINDOW_BLOBS[file] || digest(harness)!==HARNESS || digest(reporter)!==REPORTER) throw Error('unreviewed fixture or harness');
if (PRESTOP_SOURCES.includes(file) && !npmPrestopSentinel(source,harness)) { process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'unstopped foo path sentinel failed',results:[],complete:null}),()=>process.exit(0)); await new Promise(()=>{}); }
if (INIT_GUARD_SOURCES.includes(file) && !npmInitSentinel(file,harness)) { process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'init event listener assertion sentinel failed',results:[],complete:null}),()=>process.exit(0)); await new Promise(()=>{}); }
if(file===WINDOW_PATH_SOURCE && !npmPathSentinel(harness)) {process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'window listener assertion guard failed',results:[],complete:null}),()=>process.exit(0));await new Promise(()=>{});}
const env=createEnvironment(source), sandbox={};
const channelBindings=file===CHANNEL_SOURCE?captureRuntimeChannelBindings(env):null;
const loadEvent = npmLoadFactory(file, env.window);
for(const key of env.globalKeys) if(typeof key==='string' && !(file===CHANNEL_SOURCE && ['EventTarget','Event','MessagePort','MessageChannel'].includes(key))) { try { sandbox[key]=env.window[key]; } catch {} }
if (file===CHANNEL_SOURCE) {
  const reference=createEnvironment('<!doctype html>');
  const valid=channelBindings&&installRuntimeChannelBindings(channelBindings,sandbox)&&await validRuntimeChannelProvider(env, reference,channelBindings,sandbox);
  reference.reset?.();
  if (!valid) { process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'reviewed runtime MessageChannel unavailable',results:[],complete:null}), () => process.exit(0)); await new Promise(() => {}); }
}
if ((file===WINDOW_PATH_SOURCE || file===SINGLE_ERROR_SOURCE) && !listenerThrowReachesHost(env, file===SINGLE_ERROR_SOURCE ? env.document.createElement('div') : env.window)) { process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'listener assertion forwarding unavailable',results:[],complete:null}), () => process.exit(0)); await new Promise(() => {}); }
const context=vm.createContext(sandbox), results=[];
context.window=env.window; context.self=env.window; context.parent=env.window; context.top=env.window; context.globalThis=env.window;
Object.assign(context,{setTimeout,clearTimeout,setInterval,clearInterval,console});
const namedGlobals=stageNamedGlobals(file,context,env.window,env.document);
const guarded=file===CANCELED_SOURCE;let assertionMeasure;
if(guarded){const factory=initializeAssertionFactory(context,env.window);assertionMeasure=executeAssertionHarness(harness,context,factory);}
else vm.runInContext(harness,context,{filename:'testharness.js',timeout:5000});
for(const key of Object.getOwnPropertyNames(env.window)) if(!(key in context)) { try { context[key]=env.window[key]; } catch {} }
if(guarded&&!validAssertionDelivery(assertionDeliveryObservation(assertionMeasure)))throw Error('canceled event canonical assertion proof failed before fixture');
if (!vm.runInContext('window === document.defaultView && self === window && globalThis === window',context)) throw Error('window identity check failed');
if (file===INIT_EVENT_SOURCE && vm.runInContext("(()=>{try{document.createNodeIterator(null)}catch(e){return e.name==='TypeError' && !(e instanceof TypeError)}})()",context) !== true) { process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'expected split VM/runtime TypeError realm unavailable',results:[],complete:null}), () => process.exit(0)); await new Promise(() => {}); }
let complete=null, finish;
const done=new Promise(resolve=>{finish=resolve});
context.add_result_callback(t=>results.push({name:t.name,status:t.status,message:t.message}));
context.add_completion_callback((_,s)=>{complete={status:s.status,message:s.message};finish()});
if(Object.hasOwn(NAMED_SELECTOR_SOURCES,file)) {
  const before=results.length;
  vm.runInContext(`test(()=>assert_unreached('named-selector-sentinel'),'__named_selector_sentinel')`,context,{filename:'named-selector-sentinel.js',timeout:5000});
  const sentinel=results.splice(before);
  if(sentinel.length!==1 || sentinel[0].name!=='__named_selector_sentinel' || sentinel[0].status!==1 || sentinel[0].message!=='assert_unreached: named-selector-sentinel Reached unreachable code') {process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'named selector assertion proof failed',resources,results:[],complete:null}),()=>process.exit(0));await new Promise(()=>{});}
}

if(file===HISTORICAL_MUTATION_SOURCE) {
  const before=results.length;vm.runInContext(HISTORICAL_PROOF_SCRIPT,context,{filename:'historical-mutation-proof.js',timeout:5000});
  if(!consumeHistoricalProof(results,before)) {process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'historical event delivery proof failed',results:[],complete:null}),()=>process.exit(0));await new Promise(()=>{});}
}
if(file===CUSTOM_EVENT_SOURCE) {
  const before=results.length; vm.runInContext(CUSTOM_EVENT_SENTINEL,context,{filename:'custom-event-sentinel.js',timeout:5000});
  if(!consumeCustomEventSentinel(results,before)) {process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'CustomEvent assertion sentinel failed',results:[],complete:null}),()=>process.exit(0));await new Promise(()=>{});}
}
for(const [,attrs,inline] of source.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi)) {
  const match=/\bsrc\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))/i.exec(attrs);
  if(match) { const src=match[1]??match[2]??match[3]; if(src!=='/resources/testharness.js' && src!=='/resources/testharnessreport.js') throw Error('unreviewed script'); continue; }
  try { vm.runInContext(inline,context,{filename:file,timeout:5000}); }
  catch(error) {
    const timeout=singleTestTimeout(file,error,results);
    if (timeout) { process.stdout.write(JSON.stringify(timeout), () => process.exit(0)); await new Promise(() => {}); }
    if (!shouldForwardSingleTestError(file, error)) throw error;
    const event=new env.window.Event('error');
    event.message=String(error?.message ?? error); event.error=error;
    env.window.dispatchEvent(event);
    break;
  }
}
if (file===DOMCONTENT_SOURCE) env.document.dispatchEvent(new env.window.Event('DOMContentLoaded',{bubbles:true}));
env.window.dispatchEvent(loadEvent());
// A broken registry cannot become valid by waiting. Drain already queued
// completion work briefly, then retain the completion actually observed.
const completionBudget=guarded&&!validAssertionDelivery(assertionDeliveryObservation(assertionMeasure))?10:10000;
await Promise.race([done,new Promise(resolve=>setTimeout(resolve,completionBudget))]);
if(Object.hasOwn(NAMED_SELECTOR_SOURCES,file) && JSON.stringify(results.map(row=>row.name))!==JSON.stringify(NAMED_SELECTOR_SOURCES[file].names)) {process.stdout.write(JSON.stringify({file,outcome:'harness-error',reason:'named selector subtest inventory mismatch',resources,results,complete}),()=>process.exit(0));await new Promise(()=>{});}
const result={file,results,complete,...(resources?{resources}:{}),...(file===INTERFACE_OBJECTS?{loadHost:{model:INTERFACE_OBJECTS_NPM_MODEL}}:{}),...historicalTimeout(file,complete),windowHost:{model:file===WINDOW_PATH_SOURCE?WINDOW_PATH_MODEL:PRESTOP_SOURCES.includes(file)?PRESTOP_MODEL:WINDOW_HOST_MODEL,...(file===WINDOW_PATH_SOURCE?{assertion:'failed-subtest'}:{}),...(file===HISTORICAL_MUTATION_SOURCE ? {historicalMutationProof:HISTORICAL_PROOF_MODEL} : {}),...(INIT_GUARD_SOURCES.includes(file) ? {initAssertions:'captured-wpt-failures'} : {}),...(file===CUSTOM_EVENT_SOURCE ? {customSentinel:'captured-wpt-failure'} : {}),...(namedGlobals ? {namedGlobals,namedProvider:NAMED_WINDOW_PROVIDER} : {}),...(Object.hasOwn(NAMED_SELECTOR_SOURCES,file) ? {namedSelectorProof:NAMED_SELECTOR_PROOF} : {}),...([WINDOW_PATH_SOURCE,SINGLE_ERROR_SOURCE].includes(file) ? {listenerThrowProbe:'passed'} : {}),...(file===CHANNEL_SOURCE ? {messageChannelProvider:CHANNEL_PROVIDER} : {}),...(file===INIT_EVENT_SOURCE ? {exceptionRealm:'vm-runtime-split'} : {}),...(file===DOMCONTENT_SOURCE ? {domContentLoaded:'synthetic-after-scripts'} : {}),...(file===SINGLE_ERROR_SOURCE ? {errorForwarding:'synthetic-error-event'} : {})}};
let output=result;
if(guarded){
  const assertionHost=assertionDeliveryObservation(assertionMeasure);
  output={__proto__:null,...result,variant:'/'+file,assertionHost,...(!validAssertionDelivery(assertionHost)?{outcome:'harness-error',reason:'canceled event canonical assertion proof failed after fixture',originalComplete:complete,complete:null}:{})};
}
process.stdout.write(guarded?trustedStringify(output):JSON.stringify(output), () => process.exit(0));
await new Promise(() => {});
