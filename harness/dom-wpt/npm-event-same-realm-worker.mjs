import {NODE_SAME_REALM_SOURCES,nodeSameRealmProgram} from './node-same-realm-program.mjs';
import {NODE_MAIN_EVIDENCE,validNodeMainResources} from './npm-node-same-realm.mjs';
import {nodeClassListObserver,nodeClassListObserverBindings} from './node-classlist-observer.mjs';
import {initializeAssertionFactory,executeAssertionHarness} from './npm-assertion-execution.mjs';
import {assertionDeliveryObservation,validAssertionDelivery} from './assertion-delivery-proof.mjs';
import {SAME_REALM_COLLECTION_SOURCES,COLLECTION_NODE_EVIDENCE,validCollectionNodeResources} from './npm-collection-same-realm.mjs';
import {verifyRuntimeCollectionRealm} from './runtime-collection-realm-proof.mjs';
import {SAME_REALM_TREEWALKER_SOURCES,treeWalkerNodeEvidence,validTreeWalkerNodeResources,TREEWALKER_HELPER_SENTINEL,consumeTreeWalkerHelperProof} from './npm-treewalker-same-realm.mjs';
import {runtimeEventBrandError} from './runtime-event-error-proof.mjs';
import {NPM_TREEWALKER} from './cohorts/npm-treewalker.mjs';
import {SAME_REALM_TOKENLIST_SOURCES,TOKENLIST_NODE_EVIDENCE,TOKENLIST_NODE_SCRIPT_SHA256} from './npm-tokenlist-same-realm.mjs';
import {guardTokenListScript,TOKENLIST_SENTINEL,consumeTokenListSentinel,validTokenListResources} from './tokenlist-iteration-proof.mjs';
import { SAME_REALM_OBSERVABLE_SOURCES, observableEvidence, observableExecutedSourceSha256, validObservableResources } from './npm-observable-same-realm.mjs';
import { guardObservableMap, OBSERVABLE_MAP_SOURCE } from './observable-map-guard.mjs';
import { guardObservablePassive, OBSERVABLE_PASSIVE_SOURCE } from './observable-passive-guard.mjs';
import { SIGNAL_GUARD_SOURCE, guardSignal, SIGNAL_GUARD } from './signal-listener-guard.mjs';
import { validRuntimeAbortProvider } from './runtime-abort-provider.mjs';
import { HOST_ABORT_PROVIDER } from './cohorts/npm-window-events.mjs';
// This child process runs pinned scripts and npm runtime in Node's own realm.
// Token-list fixtures own that global; other Window routes remain split.
import {createHash} from 'node:crypto';
import vm from 'node:vm';
import {createEnvironment} from './npm-conformance-runtime.mjs';
import {withOwnedGlobalWindow} from '../../src/runtime/owned-global-window.mjs';
import {snapshotResources} from './resource-snapshot.mjs';
import {initSentinel,validInitSentinel,INIT_EVENT_SOURCE} from './cohorts/init-event-sentinel.mjs';
import {CUSTOM_EVENT_SENTINEL,consumeCustomEventSentinel} from './cohorts/npm-window-events.mjs';
import {SAME_REALM_EVENT_EVIDENCE,SAME_REALM_EVENT_SOURCES,SAME_REALM_CUSTOM_PROOF,validSameRealmResources} from './npm-event-same-realm.mjs';

const [root,file,expectedArg]=process.argv.slice(2);
const nodeRoute=Object.hasOwn(NODE_SAME_REALM_SOURCES,file);
const reviewedSources={...NODE_SAME_REALM_SOURCES,...SAME_REALM_COLLECTION_SOURCES,...SAME_REALM_EVENT_SOURCES,...SAME_REALM_OBSERVABLE_SOURCES,...SAME_REALM_TOKENLIST_SOURCES,...SAME_REALM_TREEWALKER_SOURCES};
const collection=Object.hasOwn(SAME_REALM_COLLECTION_SOURCES,file);
const treewalker=Object.hasOwn(SAME_REALM_TREEWALKER_SOURCES,file);
const tokenlist=Object.hasOwn(SAME_REALM_TOKENLIST_SOURCES,file);
const observable=Object.hasOwn(SAME_REALM_OBSERVABLE_SOURCES,file);
const write=value=>process.stdout.write(JSON.stringify(value),()=>process.exit(0));
if (!Object.hasOwn(reviewedSources,file)) {write({file,outcome:'unsupported',reason:'unreviewed same-realm fixture',results:[],complete:null});await new Promise(()=>{});}
let snapshot;
try {snapshot=snapshotResources(root,file,JSON.parse(expectedArg));}
catch(error) {write({file,outcome:'harness-error',reason:`resource snapshot: ${error.message}`,resourceMismatch:true,resources:error.observedResources??{},results:[],complete:null});await new Promise(()=>{});}
const resources=snapshot.observed;
if (!(nodeRoute ? validNodeMainResources(file,resources) : collection ? validCollectionNodeResources(file,resources) : observable ? validObservableResources(file,resources) : treewalker ? validTreeWalkerNodeResources(file,resources) : tokenlist ? validTokenListResources(resources) : validSameRealmResources(file,resources))) {write({file,outcome:'unsupported',reason:'same-realm fixture or resource closure changed',resources,results:[],complete:null});await new Promise(()=>{});}
const source=snapshot.frozen.get('/'+file).toString('utf8'), harness=snapshot.frozen.get('/resources/testharness.js').toString('utf8');
const generatedTitle=reviewedSources[file].generatedTitle;
const generatedScript=reviewedSources[file].generatedScript === true;
if(generatedTitle && !source.startsWith('// META: title='+generatedTitle+'\n')) {write({file,outcome:'unsupported',reason:'generated title metadata changed',resources,results:[],complete:null});await new Promise(()=>{});}
const create=()=>createEnvironment(generatedTitle ? '<!doctype html><title>Event constructors</title>' : generatedScript ? '<!doctype html>' : source);
const env=tokenlist ? withOwnedGlobalWindow(create).environment : create(), host=globalThis, nativeSetTimeout=setTimeout, nativeSetImmediate=setImmediate, nativeLogError=console.error.bind(console), realmTypeError=TypeError;
if(generatedTitle && env.document.title!==generatedTitle) {write({file,outcome:'unsupported',reason:'generated title unavailable',resources,results:[],complete:null});await new Promise(()=>{});}
if (file===SIGNAL_GUARD_SOURCE && !validRuntimeAbortProvider(env.window)) {write({file,outcome:'unsupported',reason:'runtime abort provider proof failed',resources,results:[],complete:null});await new Promise(()=>{});}
const realmRangeError=RangeError;
const nodeFunctionPrototype=Object.getPrototypeOf(function tokenlistNodeFunction(){});
const nativeFunctionSource=Object.getOwnPropertyDescriptor(nodeFunctionPrototype,'toString').value;
let nodeTypeErrorPrototype;
try {null.tokenlistNodeError;}catch(error){nodeTypeErrorPrototype=Object.getPrototypeOf(error);}
const arrayPrototype=Object.getPrototypeOf([]),arrayConstructor=Object.getOwnPropertyDescriptor(arrayPrototype,'constructor')?.value;
const arrayMethods=Object.fromEntries(['keys','values','entries','forEach'].map(name=>[name,arrayPrototype[name]]));
const arrayIterator=arrayPrototype[Symbol.iterator];
function nodeArrayMethod(name,method) {
  if(typeof method!=='function' || Object.getPrototypeOf(method)!==nodeFunctionPrototype ||
      Reflect.apply(nativeFunctionSource,method,[])!==`function ${name}() { [native code] }`)return false;
  try {Reflect.apply(method,null,[]);return false;}
  catch(error){return Object.getPrototypeOf(error)===nodeTypeErrorPrototype;}
}
function nativeArrayUnchanged() {
  return typeof arrayConstructor==='function' && Array===arrayConstructor && arrayConstructor.prototype===arrayPrototype &&
    Object.getPrototypeOf(arrayConstructor)===nodeFunctionPrototype &&
    Reflect.apply(nativeFunctionSource,arrayConstructor,[])==='function Array() { [native code] }' &&
    realmTypeError.prototype===nodeTypeErrorPrototype && Object.getOwnPropertyDescriptor(nodeTypeErrorPrototype,'constructor')?.value===realmTypeError &&
    arrayIterator===arrayMethods.values && arrayPrototype[Symbol.iterator]===arrayIterator &&
    Object.entries(arrayMethods).every(([name,method])=>arrayPrototype[name]===method && nodeArrayMethod(name,method));
}
if((tokenlist || collection || nodeRoute) && !nativeArrayUnchanged()) {write({file,outcome:'unsupported',reason:collection?'Collection Node Array intrinsics changed':'DOMTokenList Node Array intrinsics changed',resources,results:[],complete:null});await new Promise(()=>{});}
if(observable) {
  let engineTypeError,engineRangeError;
  try {Reflect.ownKeys(null);}catch(error){engineTypeError=Object.getPrototypeOf(error).constructor;}
  try {new Array(-1);}catch(error){engineRangeError=Object.getPrototypeOf(error).constructor;}
  const engineError=Object.getPrototypeOf(engineTypeError.prototype).constructor;
  if(TypeError!==engineTypeError||RangeError!==engineRangeError||Error!==engineError) {write({file,outcome:'unsupported',reason:'Observable intrinsic error constructors changed',resources,results:[],complete:null});await new Promise(()=>{});}
}
const excluded=new Set(['globalThis','TypeError','Error','RangeError','SyntaxError','ReferenceError','EvalError','URIError','AggregateError','Object','Array','Function','Promise','Symbol','Reflect']);
if(observable && (typeof env.window.Observable!=='function' || typeof env.window.Subscriber!=='function' || !validRuntimeAbortProvider(env.window))) {write({file,outcome:'unsupported',reason:'Observable runtime provider unavailable',resources,results:[],complete:null});await new Promise(()=>{});}
for(const key of tokenlist ? [] : env.globalKeys) if(typeof key==='string' && !excluded.has(key)) {
  try {Object.defineProperty(host,key,{value:env.window[key],writable:true,configurable:true,enumerable:true});} catch {}
}
if(!tokenlist){host.window=env.window;host.self=env.window;host.parent=env.window;host.top=env.window;}
const namedGlobals=reviewedSources[file].namedGlobals??[];
const namedBindings=[];
for(const name of namedGlobals){
  if(typeof name!=='string' || name in host)throw Error('reviewed Window named binding conflict');
  const getter=()=>env.window[name];
  Object.defineProperty(host,name,{configurable:true,enumerable:true,get:getter});
  namedBindings.push([name,getter]);
}
let collectionAssertionFactory,collectionAssertionMeasure;
if(collection || nodeRoute) {
  try {collectionAssertionFactory=initializeAssertionFactory(host,env.window,{main:true});}
  catch(error) {write({file,outcome:'unsupported',reason:'Collection assertion startup failed: '+error.message,resources,results:[],complete:null});await new Promise(()=>{});}
}
function runtimeErrorIsSameRealm() {
  const targetGetter=Object.getOwnPropertyDescriptor(env.window.Event.prototype,'target').get;
  const dataGetter=Object.getOwnPropertyDescriptor(env.window.CharacterData.prototype,'data').get;
  const rangeGetter=Object.getOwnPropertyDescriptor(env.window.Range.prototype,'commonAncestorContainer').get;
  const staticGetter=Object.getOwnPropertyDescriptor(Object.getPrototypeOf(env.window.StaticRange.prototype),'startContainer').get;
  const walkerGetter=Object.getOwnPropertyDescriptor(env.window.TreeWalker.prototype,'root').get;
  const checks=[()=>walkerGetter.call({}),()=>staticGetter.call({}),()=>rangeGetter.call({}),()=>env.document.createNodeIterator(null),()=>targetGetter.call({}),()=>env.window.Event.prototype.stopPropagation.call({}),()=>dataGetter.call({})];
  if(observable) checks.push(()=>env.window.Observable.prototype.subscribe.call({}),()=>env.window.Observable.from({}));
  if(reviewedSources[file].customSentinel) { const getter=Object.getOwnPropertyDescriptor(env.window.CustomEvent.prototype,'detail').get; checks.push(()=>getter.call({})); }
  return checks.every(check=>{try {check();return false;} catch(error) {return error instanceof realmTypeError && error.constructor===realmTypeError;}});
}
if(collection || nodeRoute) {
  try {verifyRuntimeCollectionRealm(env);}
  catch(error) {write({file,outcome:'unsupported',reason:'Collection runtime realm proof failed: '+error.message,resources,results:[],complete:null});await new Promise(()=>{});}
}
if(treewalker) {
  try {const error=runtimeEventBrandError(env.window);if(Object.getPrototypeOf(error)!==realmTypeError.prototype)throw Error('wrong runtime error realm');}
  catch(error) {write({file,outcome:'unsupported',reason:'TreeWalker runtime intrinsic error proof failed: '+error.message,resources,results:[],complete:null});await new Promise(()=>{});}
}
const foreignError=vm.runInNewContext('new TypeError("same-realm-foreign")');
if (!runtimeErrorIsSameRealm() || RangeError!==realmRangeError || foreignError instanceof realmTypeError || (tokenlist ? host.window!==host : host.window===host) || host.self!==host.window || env.document.defaultView!==host.window || TypeError!==realmTypeError) {
  write({file,outcome:'unsupported',reason:'same-realm host identity proof failed',resources,results:[],complete:null});await new Promise(()=>{});
}
if(observable) {
  const reasons=[new Error('observable-observer-sentinel'),new Error('observable-source-sentinel'),new Error('observable-late-sentinel')],observed=[];
  const listener=event=>{
    const index=reasons.indexOf(event.error);
    if(index<0)return;
    observed.push({index,genuine:event instanceof env.window.ErrorEvent,trusted:event.isTrusted,cancelable:event.cancelable,target:event.target===env.window});
    // Only the three deliberately generated proof errors are canceled.
    event.preventDefault();
  };
  env.window.addEventListener('error',listener);
  try {let sink;new env.window.Observable(value=>{sink=value}).subscribe(()=>{throw reasons[0]});sink.next(null);sink.error(reasons[1]);sink.error(reasons[2]);}
  finally {env.window.removeEventListener('error',listener);}
  if(observed.length!==3 || observed.some((row,index)=>row.index!==index||!row.genuine||row.trusted!==true||row.cancelable!==true||!row.target)) {write({file,outcome:'unsupported',reason:'Observable global error reporting proof failed',resources,results:[],complete:null});await new Promise(()=>{});}
}
if(observable) {
  const order=['sync'];
  const cancelled=host.setTimeout(()=>order.push('cancelled'),0);host.clearTimeout(cancelled);
  Promise.resolve().then(()=>order.push('microtask'));
  await new Promise(resolve=>host.setTimeout(()=>{order.push('task');resolve()},0));
  if(JSON.stringify(order)!=='["sync","microtask","task"]') {write({file,outcome:'unsupported',reason:'Observable real-task ordering proof failed',resources,results:[],complete:null});await new Promise(()=>{});}
}
if(collection || nodeRoute) {
  try {collectionAssertionMeasure=executeAssertionHarness(harness,host,collectionAssertionFactory,{main:true,filename:'testharness.js'});}
  catch(error) {write({file,outcome:'unsupported',reason:'Collection assertion harness failed: '+error.message,resources,results:[],complete:null});await new Promise(()=>{});}
} else vm.runInThisContext(harness,{filename:'testharness.js',timeout:5000});
for(const key of Object.getOwnPropertyNames(env.window)) if(!(key in host)) {try {host[key]=env.window[key];} catch {}}
if((collection || nodeRoute) && !validAssertionDelivery(assertionDeliveryObservation(collectionAssertionMeasure))) {write({file,outcome:'unsupported',reason:'Collection canonical assertion proof failed before fixture',resources,results:[],complete:null});await new Promise(()=>{});}
let results=[],complete=null,finish;
const completion=new Promise(resolve=>{finish=resolve});
host.setup({explicit_done:true,output:false});
host.add_result_callback(t=>results.push({name:t.name,status:t.status,message:t.message}));
host.add_completion_callback((_,s)=>{complete={status:s.status,message:s.message};finish();});
// This fixture calls setup() before defining tests. Run its pinned helper and
// script before the sentinel rows, then retain its rows for the final report.
const earlyFixture=file==='dom/traversal/TreeWalker-acceptNode-filter.html';
let earlyRows=[];
if(earlyFixture) {
  vm.runInThisContext(snapshot.frozen.get('/dom/traversal/support/assert-node.js').toString('utf8'),{filename:'assert-node.js',timeout:5000});
  const blocks=[...source.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi)].filter(([,attrs])=>!/\bsrc\s*=/i.test(attrs));
  if(!nodeRoute && blocks.length!==1) {write({file,outcome:'unsupported',reason:'unexpected inline script count',resources,results:[],complete:null});await new Promise(()=>{});}
  try {vm.runInThisContext(blocks[0][2],{filename:file,timeout:5000});}
  catch(error) {write({file,outcome:'harness-error',reason:String(error?.stack||error),resources,results,complete:null});await new Promise(()=>{});}
  earlyRows=results.splice(0);
}
// These must fail through the real testharness; never count them as WPT rows.
host.__sameRealmForeignError=foreignError;
const sentinelScript=`test(()=>assert_unreached('same-realm-sentinel'),'__same_realm_assertion');\ntest(()=>assert_throws_js(TypeError,()=>{throw __sameRealmForeignError}),'__same_realm_foreign');`;
vm.runInThisContext(sentinelScript,{filename:'same-realm-sentinels.js',timeout:5000});
const sentinels=results.splice(0);
const assertion=sentinels.find(row=>row.name==='__same_realm_assertion'), foreign=sentinels.find(row=>row.name==='__same_realm_foreign');
if(sentinels.length!==2 || assertion?.status!==1 || assertion.message!=='assert_unreached: same-realm-sentinel Reached unreachable code' || foreign?.status!==1 || !foreign.message?.includes('same-realm-foreign') || !foreign.message?.includes('expected instance of function')) {
  write({file,outcome:'unsupported',reason:'same-realm assertion proof failed',resources,results:[],complete:null});await new Promise(()=>{});
}
if(observable) {
  host.__sameRealmForeignRangeError=vm.runInNewContext('new RangeError("same-realm-foreign-range")');
  vm.runInThisContext(`test(()=>assert_throws_js(RangeError,()=>{throw __sameRealmForeignRangeError}),'__same_realm_foreign_range');`,{filename:'observable-range-sentinel.js',timeout:5000});
  const rows=results.splice(0);
  if(rows.length!==1 || rows[0].status!==1 || !rows[0].message?.includes('same-realm-foreign-range') || !rows[0].message?.includes('expected instance of function')) {write({file,outcome:'unsupported',reason:'same-realm RangeError assertion proof failed',resources,results:[],complete:null});await new Promise(()=>{});}
}
// Check listener assertion delivery in this same host, not a split VM.
const listenerScript=file===INIT_EVENT_SOURCE ? initSentinel(file) : `(()=>{const t=async_test('__wpt_init_listener_Event');t.step(()=>{const e=new Event('type');const target=document.createElement('div');target.addEventListener('type',t.step_func(()=>assert_unreached('__wpt_init_listener_Event')));target.dispatchEvent(e)});t.done()})();`;
vm.runInThisContext(listenerScript,{filename:'same-realm-listener-sentinel.js',timeout:5000});
const listenerRows=results.splice(0);
if (!validInitSentinel(INIT_EVENT_SOURCE,{results:listenerRows,complete:null},false)) {
  write({file,outcome:'unsupported',reason:'same-realm listener proof failed',resources,results:[],complete:null});await new Promise(()=>{});
}
if(observable) {
  vm.runInThisContext(`(()=>{const t=async_test('__wpt_observable_listener');t.step(()=>{const target=new EventTarget();target.when('same-realm').subscribe(t.step_func(()=>assert_unreached('observable listener sentinel')));target.dispatchEvent(new Event('same-realm'))});t.done()})();`,{filename:'observable-listener-sentinel.js',timeout:5000});
  const rows=results.splice(0);
  if(rows.length!==1 || rows[0].name!=='__wpt_observable_listener' || rows[0].status!==1 || rows[0].message!=='assert_unreached: observable listener sentinel Reached unreachable code') {write({file,outcome:'unsupported',reason:'Observable listener proof failed',resources,results:[],complete:null});await new Promise(()=>{});}
}
if(reviewedSources[file].customSentinel) {
  vm.runInThisContext(CUSTOM_EVENT_SENTINEL,{filename:'same-realm-custom-sentinel.js',timeout:5000});
  const customRows=results.splice(0);
  if(!consumeCustomEventSentinel(customRows,0)) {write({file,outcome:'unsupported',reason:'same-realm custom event proof failed',resources,results:[],complete:null});await new Promise(()=>{});}
}
let nodeObserver;
if(nodeRoute && file==='dom/nodes/Element-classlist.html') {
 const sentinel=host.async_test('__wpt_node_main_observer');
 try {nodeObserver=await nodeClassListObserver(env,host,()=>{sentinel.step(()=>host.assert_unreached('node observer sentinel'));sentinel.done()});}
 catch(error){write({file,outcome:'unsupported',reason:'Node classList observer provider failed: '+error.message,resources,results,complete});await new Promise(()=>{});}
 const rows=results.splice(0);
 if(rows.length!==1||rows[0].name!=='__wpt_node_main_observer'||rows[0].status!==1||rows[0].message!=='assert_unreached: node observer sentinel Reached unreachable code') {write({file,outcome:'unsupported',reason:'Node classList observer assertion delivery failed',resources,results,complete});await new Promise(()=>{});}
 nodeObserver.assertion='captured-failure';
}
let nodeProgram;
if(nodeRoute){try{nodeProgram=nodeSameRealmProgram(file,source,snapshot.frozen)}catch(error){write({file,outcome:'unsupported',reason:error.message,resources,results,complete});await new Promise(()=>{});}}
const blocks=(generatedTitle || generatedScript) ? [[null,'',file===SIGNAL_GUARD_SOURCE ? guardSignal(source,resources) : observable && file===OBSERVABLE_MAP_SOURCE ? guardObservableMap(source,resources) : observable && file===OBSERVABLE_PASSIVE_SOURCE ? guardObservablePassive(source,resources) : source]] : [...source.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi)].filter(([,attrs])=>!/\bsrc\s*=/i.test(attrs));
if(!nodeRoute && blocks.length!==1) {write({file,outcome:'unsupported',reason:'unexpected inline script count',resources,results:[],complete:null});await new Promise(()=>{});}
if(tokenlist) {
  blocks[0][2]=guardTokenListScript(blocks[0][2]);
  vm.runInThisContext(TOKENLIST_SENTINEL,{filename:'same-realm-tokenlist-sentinel.js',timeout:5000});
  if(!consumeTokenListSentinel(results,0)) {write({file,outcome:'unsupported',reason:'DOMTokenList assertion sentinel failed',resources,results:[],complete:null});await new Promise(()=>{});}
}
const executedHelpers={};
if(treewalker) {
  for(const name of Object.keys(SAME_REALM_TREEWALKER_SOURCES[file].helpers)) {
    const bytes=snapshot.frozen.get('/'+name);
    vm.runInThisContext(bytes.toString('utf8'),{filename:name,timeout:5000});
    executedHelpers[name]=createHash('sha256').update(bytes).digest('hex');
  }
  if(Object.keys(executedHelpers).length) {
    if(typeof host.assert_node!=='function') {write({file,outcome:'unsupported',reason:'TreeWalker original helper unavailable',resources,results:[],complete:null});await new Promise(()=>{});}
    const before=results.length;
    try {vm.runInThisContext(TREEWALKER_HELPER_SENTINEL,{filename:'same-realm-treewalker-helper-sentinel.js',timeout:5000});}
    catch(error) {write({file,outcome:'unsupported',reason:'TreeWalker helper positive proof failed',resources,results:[],complete:null});await new Promise(()=>{});}
    if(!consumeTreeWalkerHelperProof(results,before)) {write({file,outcome:'unsupported',reason:'TreeWalker helper assertion proof failed',resources,results:[],complete:null});await new Promise(()=>{});}
  }
}
const executedSourceSha256=createHash('sha256').update(blocks[0][2]).digest('hex');
if(collection && executedSourceSha256!==SAME_REALM_COLLECTION_SOURCES[file].scriptSha256) {write({file,outcome:'unsupported',reason:'Collection original inline source changed',resources,results:[],complete:null});await new Promise(()=>{});}
if(treewalker && executedSourceSha256!==SAME_REALM_TREEWALKER_SOURCES[file].scriptSha256) {write({file,outcome:'unsupported',reason:'TreeWalker original inline source changed',resources,results:[],complete:null});await new Promise(()=>{});}
if(tokenlist && executedSourceSha256!==TOKENLIST_NODE_SCRIPT_SHA256) {write({file,outcome:'unsupported',reason:'DOMTokenList executed guard source changed',resources,results:[],complete:null});await new Promise(()=>{});}
if(observable && executedSourceSha256!==observableExecutedSourceSha256(file)) {write({file,outcome:'unsupported',reason:'Observable executed source differs from reviewed guard',resources,results:[],complete:null});await new Promise(()=>{});}
const asyncErrors=[];
const unhandledRejection=reason=>{
  let message;try {message=String(reason);}catch {message='Unprintable unhandled rejection';}
  asyncErrors.push({kind:'unhandled-rejection',message});
  try {nativeLogError('Unhandled Observable WPT rejection:',reason);}catch {process.stderr.write('Unhandled Observable WPT rejection\n');}
};
if(observable)process.on('unhandledRejection',unhandledRejection);
if(!earlyFixture) {try {if(nodeRoute){for(const step of nodeProgram)vm.runInThisContext(step.source,{filename:step.kind==='inline'?file:step.path,timeout:5000});}else vm.runInThisContext(blocks[0][2],{filename:file,timeout:5000});}
catch(error) {write({file,outcome:'harness-error',reason:String(error?.stack||error),resources,results,complete:null});await new Promise(()=>{});}}
else results=earlyRows;
host.done();env.window.dispatchEvent(new env.window.Event('load'));
await Promise.race([completion,new Promise(resolve=>nativeSetTimeout(resolve,10000))]);
if(observable) {
  // Node reports unhandled rejections after the current microtask checkpoint.
  await new Promise(resolve=>nativeSetImmediate(resolve));
  process.removeListener('unhandledRejection',unhandledRejection);
  if(asyncErrors.length) {write({file,outcome:'harness-error',reason:'Unhandled Node rejection after WPT execution',resources,results,complete,asyncErrors});await new Promise(()=>{});}
}
if(tokenlist && (host.window!==host || host.self!==host || env.document.defaultView!==host)) {write({file,outcome:'unsupported',reason:'DOMTokenList owned global changed during fixture',resources,results,complete});await new Promise(()=>{});}
if((tokenlist || collection || nodeRoute) && !nativeArrayUnchanged()) {write({file,outcome:'unsupported',reason:collection?'Collection Node Array intrinsics changed during fixture':'DOMTokenList Node Array intrinsics changed during fixture',resources,results,complete});await new Promise(()=>{});}
if(collection || nodeRoute) {
  try {verifyRuntimeCollectionRealm(env);}
  catch(error) {write({file,outcome:'unsupported',reason:'Collection runtime realm proof changed: '+error.message,resources,results,complete});await new Promise(()=>{});}
}
if(nodeRoute && nodeObserver && !nodeClassListObserverBindings(env,host)){write({file,outcome:'unsupported',reason:'Node classList observer bindings changed during fixture',resources,results,complete});await new Promise(()=>{});}
const assertionHost=(collection || nodeRoute) ? assertionDeliveryObservation(collectionAssertionMeasure) : undefined;
if(namedBindings.some(([name,getter])=>Object.getOwnPropertyDescriptor(host,name)?.get!==getter || host[name]!==env.window[name])){write({file,outcome:'unsupported',reason:'runtime Window named bindings changed',resources,results,complete});await new Promise(()=>{});}
if((collection || nodeRoute) && !validAssertionDelivery(assertionHost)) {write({file,outcome:'unsupported',reason:'Collection canonical assertion proof failed after fixture',resources,results,complete,assertionHost});await new Promise(()=>{});}
const namesHash=createHash('sha256').update(JSON.stringify(results.map(row=>row.name).sort())).digest('hex');
const expected=reviewedSources[file];
if(results.length!==expected.count || namesHash!==expected.namesSha256) {write({file,outcome:'harness-error',reason:'same-realm subtest inventory mismatch',resources,results,complete});await new Promise(()=>{});}
const windowHost=nodeRoute ? {...NODE_MAIN_EVIDENCE,...(namedGlobals.length?{namedGlobals,namedProvider:'runtime-window'}:{})} : collection ? COLLECTION_NODE_EVIDENCE : treewalker ? treeWalkerNodeEvidence(file) : tokenlist ? TOKENLIST_NODE_EVIDENCE : observable ? observableEvidence(file) : file===SIGNAL_GUARD_SOURCE ? {...SAME_REALM_EVENT_EVIDENCE,abortProvider:HOST_ABORT_PROVIDER,listenerGuard:SIGNAL_GUARD} : reviewedSources[file].customSentinel ? {...SAME_REALM_EVENT_EVIDENCE,customEventSentinel:SAME_REALM_CUSTOM_PROOF} : SAME_REALM_EVENT_EVIDENCE;
write({file,resources,results,complete,windowHost,...(nodeRoute ? {variant:'/'+file,classicHost:{model:'preparsed-document-output-suppressed'},outputSuppressed:true,assertionHost,executedProgram:nodeProgram.map(({kind,path,sha256})=>({kind,path,sha256})),...(nodeObserver?{nodeObserver}:{})}:{}),...(collection ? {outputSuppressed:true,executedSourceSha256,assertionHost,...(file==='dom/nodes/Node-childNodes.html'?{classicHost:{model:'preparsed-document-output-suppressed'}}:{})} : {}),...(treewalker ? {outputSuppressed:true,executedSourceSha256,executedHelpers,...(file===NPM_TREEWALKER ? {classicHost:{model:'preparsed-document-output-suppressed'}} : {})} : {}),...(tokenlist ? {outputSuppressed:true,executedSourceSha256} : {}),...(observable ? {clock:'node-real',outputSuppressed:true,executedSourceSha256} : {})});
await new Promise(()=>{});
