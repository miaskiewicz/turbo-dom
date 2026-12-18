import {requiresExactVmAssertion,validExactVmAssertionResources,validExactVmAssertionInventory} from './npm-exact-vm-assertion-guard.mjs';
import {initializeAssertionFactory,executeAssertionHarness} from './npm-assertion-execution.mjs';
import {assertionDeliveryObservation,validAssertionDelivery} from './assertion-delivery-proof.mjs';
import {expectsAuthoredVm,measureAuthoredVm} from './npm-authored-host.mjs';
import {CREATEDOC_GENERATION_SOURCE, CREATEDOC_PROOF_EVIDENCE, validCreatedocResources, guardCreatedocScript, CREATEDOC_SENTINEL, consumeCreatedocSentinel} from './createdocument-generation-proof.mjs';
import {DOCTYPE_GENERATION_SOURCE, DOCTYPE_PROOF_EVIDENCE, validDoctypeResources, guardDoctypeScript, DOCTYPE_SENTINEL, consumeDoctypeSentinel} from './doctype-generation-proof.mjs';
import {FEATURE_GENERATION_SOURCE, FEATURE_PROOF_EVIDENCE, validFeatureResources, guardFeatureScript, FEATURE_SENTINEL, consumeFeatureSentinel} from './feature-generation-proof.mjs';
import {COLLECTION_ITERABLE_SOURCE, COLLECTION_PROOF_EVIDENCE, validCollectionResources, guardCollectionScript, COLLECTION_SENTINEL, consumeCollectionSentinel} from './collection-iteration-proof.mjs';
import {NPM_TEXTCONTENT,validNpmTextContent} from './cohorts/npm-textcontent.mjs';
import {TOKENLIST_ITERATION_SOURCE, TOKENLIST_PROOF_EVIDENCE, validTokenListResources, guardTokenListScript, TOKENLIST_SENTINEL, consumeTokenListSentinel} from './tokenlist-iteration-proof.mjs';
import { NODELIST_ITERABLE_SOURCE, NODELIST_PROOF_EVIDENCE, validNodeListResources, guardNodeListScript, NODELIST_SENTINEL, consumeNodeListSentinel } from './nodelist-iteration-proof.mjs';
import { expectsRangeLoad, rangeLoadHost, validRangeResources } from './range-load-evidence.mjs';
import { THIS_SOURCE,THIS_GUARD,validThisResources,npmThisSentinel } from './npm-listener-this-guard.mjs';
import { CAPTURE_SOURCE,CAPTURE_GUARD,guardCapture,npmCaptureSentinel } from './capture-listener-guard.mjs';
import { CANCEL_SOURCE,CANCEL_GUARD,guardCancelBubble,npmCancelSentinel } from './cancel-bubble-guard.mjs';
import { heldListener } from './listener-held.mjs';
import { CLASSLIST_SOURCE, CLASSLIST_MODEL, CLASSLIST_CHECK, validClasslistResources } from './classlist-observer-proof.mjs';
import { DETACHED_SOURCE, DETACHED_MODEL, validDetachedResources, npmDetachedSentinel } from './detached-activation-guard.mjs';
import { INIT_EVENT_SOURCE } from './cohorts/npm-window-events.mjs';
import { SRC_ELEMENT_SOURCE, SRC_ELEMENT_SHA, npmSrcSentinel } from './cohorts/src-element-sentinel.mjs';

import { REMOVED_IMAGE_SOURCE, removedImageSource } from './cohorts/inert-image-node.mjs';
import { TAKE_RECORDS, OBSERVER_AUTHORED_BLOBS, OBSERVER_HELPER, OBSERVER_HELPER_SHA } from './cohorts/observer-authored-async.mjs';
import { NPM_CLASSLIST, validNpmClassList, hasMutationObserver } from './cohorts/npm-classlist.mjs';
import { NPM_REPLACECHILD, validNpmReplaceChild } from './cohorts/npm-replacechild.mjs';
import { NPM_TAGNAME, TAGNAME_MODEL, validTagnameResources, hasReviewedTagNameHost } from './cohorts/npm-tagname.mjs';
import { CREATE_DOCUMENT, validCreateDocument, CREATE_HTML_DOCUMENT, validCreateHtmlDocument } from './cohorts/create-document.mjs';
import { NPM_INSERTBEFORE, validNpmInsertBefore } from './cohorts/npm-insertbefore.mjs';
import { NPM_CHILDNODES, validNpmChildNodes } from './cohorts/npm-childnodes.mjs';
import { NPM_DOCUMENT_CONSTRUCTOR, validNpmDocumentConstructor } from './cohorts/npm-document-constructor.mjs';
import { NPM_TREEWALKER, validNpmTreeWalker } from './cohorts/npm-treewalker.mjs';
import { NPM_CASE, validNpmCase } from './cohorts/npm-case.mjs';
import { SOURCE as SHADOW_QUERY_SOURCE, BLOB as SHADOW_QUERY_BLOB, isShadowQuery } from './range-shadow-query.mjs';
import { gitBlobHash } from './generated-window.mjs';
import { SOURCE as OPAQUE_HELPER_SOURCE, HELPER as OPAQUE_HELPER, isReviewedSource, isReviewedHelper } from './cohorts/opaque-unsupported-helper.mjs';
import { OPAQUE_HEADLESS_OUTPUT_CASES } from './cohorts/opaque-range-document.mjs';
import { readFileSync, realpathSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { dirname, join, resolve, sep } from 'node:path';
import vm from 'node:vm';
import { createEnvironment } from './npm-conformance-runtime.mjs';

const [rootArg, file, thirdArg, fourthArg] = process.argv.slice(2);
if (heldListener('npm',file) || file === INIT_EVENT_SOURCE) { process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'listener assertion delivery is not verified',results:[],complete:null}),()=>process.exit(0)); await new Promise(()=>{}); }

const variant = fourthArg ? thirdArg : null, expectedArg = fourthArg ?? thirdArg;
if ((file === SHADOW_QUERY_SOURCE || variant !== null) && !isShadowQuery(file, variant)) throw new Error('unreviewed shadow query variant');
const root = realpathSync(rootArg);
const expected = JSON.parse(expectedArg || 'null');
if (!expected || typeof expected !== 'object' || Array.isArray(expected)) throw new Error('expected resource hashes required');
const resources = {}, scripts = [], readErrors = [];
function readResource(relative) {
  try {
    const path = realpathSync(resolve(root, relative));
    if (!path.startsWith(root + sep)) throw new Error('resource outside WPT root');
    const bytes = readFileSync(path);
    resources[relative] = createHash('sha256').update(bytes).digest('hex');
    return bytes.toString('utf8');
  } catch (error) { readErrors.push({file:relative, error:String(error.message || error)}); return ''; }
}
const source = readResource(file);
if (file === REMOVED_IMAGE_SOURCE && !removedImageSource(file, Buffer.from(source))) throw new Error('unreviewed inert image fixture');
if (file === SHADOW_QUERY_SOURCE && gitBlobHash(source) !== SHADOW_QUERY_BLOB) throw new Error('unreviewed shadow query source');
for (const [, attrs, inline] of source.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi)) {
  const match = /\bsrc\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))/i.exec(attrs);
  if (!match) { scripts.push({name:file, script:inline}); continue; }
  const src = match[1] ?? match[2] ?? match[3];
  if (/^(?:[a-z]+:|\/\/)/i.test(src) || /[?#]/.test(src)) throw new Error('unsupported script resource URL');
  const relative = src.startsWith('/') ? src.slice(1) : join(dirname(file), src);
  const script = readResource(relative);
  if (src !== '/resources/testharnessreport.js') scripts.push({name:relative, script});
}
const keys = Object.keys(resources).sort();
const same = !readErrors.length && JSON.stringify(keys) === JSON.stringify(Object.keys(expected).sort()) && keys.every(key => resources[key] === expected[key]);
if (!same) {
  process.stdout.write(JSON.stringify({file,outcome:'harness-error',reason:'worker resource mismatch',resourceMismatch:true,observedResources:resources,readErrors,resources,results:[],complete:null}), () => process.exit(0));
  await new Promise(() => {});
}
const exactVmAssertion=requiresExactVmAssertion(file);
if(exactVmAssertion&&!validExactVmAssertionResources(file,resources)){process.stdout.write(JSON.stringify({file,variant:'/'+file,outcome:'unsupported',reason:'unreviewed exact VM assertion source or resource closure',resources,results:[],complete:null}),()=>process.exit(0));await new Promise(()=>{});}
if (!validRangeResources(file,resources)) { process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'unreviewed Range source or resource closure',results:[],complete:null,resources}),()=>process.exit(0)); await new Promise(()=>{}); }
if(file===TOKENLIST_ITERATION_SOURCE) {
  let valid=false;
  try { const inline=scripts.filter(x=>x.name===file);if(validTokenListResources(resources) && inline.length===1) {inline[0].script=guardTokenListScript(inline[0].script);valid=true;} } catch {}
  if(!valid) { process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'DOMTokenList fixture or harness changed',results:[],complete:null,resources}),()=>process.exit(0));await new Promise(()=>{}); }
}
if(file===FEATURE_GENERATION_SOURCE) {
  let valid=false;
  try { const inline=scripts.filter(x=>x.name===file);if(validFeatureResources(resources) && inline.length===1) {inline[0].script=guardFeatureScript(inline[0].script);valid=true;} } catch {}
  if(!valid) { process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'hasFeature fixture or harness changed',results:[],complete:null,resources}),()=>process.exit(0));await new Promise(()=>{}); }
}
if(file===CREATEDOC_GENERATION_SOURCE) {
  let valid=false;
  try { const inline=scripts.filter(x=>x.name===file);if(validCreatedocResources(resources) && inline.length===1) {inline[0].script=guardCreatedocScript(inline[0].script);valid=true;} } catch {}
  if(!valid) { process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'createDocument fixture or harness changed',results:[],complete:null}),()=>process.exit(0)); await new Promise(()=>{}); }
}
if(file===DOCTYPE_GENERATION_SOURCE) {
  let valid=false;
  try { const inline=scripts.filter(x=>x.name===file);if(validDoctypeResources(resources) && inline.length===1) {inline[0].script=guardDoctypeScript(inline[0].script);valid=true;} } catch {}
  if(!valid) { process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'createDocumentType fixture or harness changed',results:[],complete:null,resources}),()=>process.exit(0));await new Promise(()=>{}); }
}
if(file===COLLECTION_ITERABLE_SOURCE) {
  let valid=false;
  try { const inline=scripts.filter(x=>x.name===file);if(validCollectionResources(resources) && inline.length===1) {inline[0].script=guardCollectionScript(inline[0].script);valid=true;} } catch {}
  if(!valid) { process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'HTMLCollection fixture or harness changed',results:[],complete:null,resources}),()=>process.exit(0));await new Promise(()=>{}); }
}
if(file===NODELIST_ITERABLE_SOURCE) {
  let valid=false;
  try { const inline=scripts.filter(x=>x.name===file);if(validNodeListResources(resources) && inline.length===1) {inline[0].script=guardNodeListScript(inline[0].script);valid=true;} } catch {}
  if(!valid) { process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'NodeList fixture or harness changed',results:[],complete:null,resources}),()=>process.exit(0));await new Promise(()=>{}); }
}
if(file===CAPTURE_SOURCE) { try { const inline=scripts.filter(x=>x.name===file);if(inline.length!==1)throw Error('capture inline script count');inline[0].script=guardCapture(source,inline[0].script,resources);if(!npmCaptureSentinel(scripts.find(x=>x.name==='resources/testharness.js')?.script ?? ''))throw Error('capture assertion sentinel failed'); } catch(error) {process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:error.message,results:[],complete:null,resources}),()=>process.exit(0));await new Promise(()=>{});} }
if(file===DETACHED_SOURCE && (!validDetachedResources(resources) || !npmDetachedSentinel(source,scripts.find(x=>x.name==='resources/testharness.js')?.script ?? ''))) {process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'attached input activation guard failed',results:[],complete:null,resources}),()=>process.exit(0));await new Promise(()=>{});}
if(file===CANCEL_SOURCE) { try { const inline=scripts.filter(x=>x.name===file);if(inline.length!==1)throw Error('cancelBubble inline script count');inline[0].script=guardCancelBubble(source,inline[0].script,resources);if(!npmCancelSentinel(scripts.find(x=>x.name==='resources/testharness.js')?.script ?? ''))throw Error('cancelBubble assertion sentinel failed'); } catch(error) {process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:error.message,results:[],complete:null,resources}),()=>process.exit(0));await new Promise(()=>{});} }
if(file===THIS_SOURCE && (!validThisResources(source,resources)||!npmThisSentinel(scripts.find(x=>x.name==='resources/testharness.js')?.script ?? ''))) {process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'listener assertion probe failed',results:[],complete:null,resources}),()=>process.exit(0));await new Promise(()=>{});}
if (file === SRC_ELEMENT_SOURCE && (resources[file] !== SRC_ELEMENT_SHA || !npmSrcSentinel(scripts.find(x=>x.name==='resources/testharness.js')?.script ?? ''))) { process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'srcElement assertion probe failed',results:[],complete:null,resources}),()=>process.exit(0)); await new Promise(()=>{}); }
if (file === TAKE_RECORDS && (resources[file] !== OBSERVER_AUTHORED_BLOBS[file] || resources[OBSERVER_HELPER] !== OBSERVER_HELPER_SHA || resources['resources/testharness.js'] !== '7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa' || resources['resources/testharnessreport.js'] !== '3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae')) throw new Error('unreviewed takeRecords fixture, helper or harness bytes');
if (!validTagnameResources(file,resources)) throw Error('unreviewed tagName fixture or harness');
if ((!validCreateDocument(file, resources) || !validCreateHtmlDocument(file, resources))) throw new Error('unreviewed document fixture or helper bytes');
if (!validNpmDocumentConstructor(file, resources)) throw new Error('unreviewed Document constructor fixture bytes');
if (!validNpmReplaceChild(file, resources)) throw new Error('unreviewed replacement fixture or helper bytes');
if (!validClasslistResources(file,resources)) throw Error('unreviewed classList fixture or harness');
if (!validNpmClassList(file, resources)) throw new Error('unreviewed classList fixture bytes');
if (!validNpmInsertBefore(file, resources)) throw new Error('unreviewed insertion fixture or helper bytes');
if (!validNpmChildNodes(file, resources)) throw new Error('unreviewed childNodes fixture bytes');
if (!validNpmTextContent(file, resources)) throw new Error('unreviewed textContent fixture or harness bytes');
if (!validNpmTreeWalker(file, resources)) throw new Error('unreviewed TreeWalker fixture bytes');
if (!validNpmCase(file, resources)) throw new Error('unreviewed case fixture or helper bytes');
if (file === 'dom/nodes/name-validation.html' && resources[file] !== 'aed845c7d41d7bc2ac11a1a4aa0dc7f9e30f160ece39533d3a1ff7768ad65627') throw new Error('unreviewed name validation fixture bytes');
if (file === OPAQUE_HELPER_SOURCE && !isReviewedSource(file, source)) throw new Error('unreviewed fixture bytes');
for (const {name, script} of scripts) if (file === OPAQUE_HELPER_SOURCE && name === OPAQUE_HELPER && !isReviewedHelper(file, source, name, script)) throw new Error('unreviewed helper bytes');
const env = createEnvironment(source, variant ? {url:'http://localhost'+variant} : undefined);
if (variant && (env.document.location.pathname + env.document.location.search !== variant || env.window.location.pathname + env.window.location.search !== variant)) throw new Error('shadow query URL mismatch');
if (!hasReviewedTagNameHost(file, env)) {
  process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'DOMParser required for reviewed fixture',results:[],complete:null,resources}));
  process.exit(0);
}
if (!hasMutationObserver(file, env)) { process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'MutationObserver required for reviewed fixture',results:[],complete:null,resources})); process.exit(0); }
const sandbox = {};
for (const key of env.globalKeys) {
  if (typeof key === 'string') {
    try { sandbox[key] = env.window[key]; } catch {}
  }
}
// The npm runtime and its caller share the Node realm. The reviewed document
// fixture checks TypeError identity, so run its scripts in that same realm.
const sameRealmDocument = file === CREATE_DOCUMENT;
const context = sameRealmDocument ? env.window : vm.createContext(sandbox);
if (sameRealmDocument) {
  const excluded = new Set(['globalThis', 'TypeError', 'Error', 'Object', 'Array', 'Function', 'Promise', 'Symbol', 'Reflect']);
  for (const [key, value] of Object.entries(sandbox)) if (!excluded.has(key)) {
    Object.defineProperty(globalThis, key, {value, writable:true, configurable:true, enumerable:true});
  }
  globalThis.window = env.window; globalThis.self = env.window;
  globalThis.parent = env.window; globalThis.top = env.window;
}
function runScript(script, _context, options) {
  if (!sameRealmDocument) return vm.runInContext(script, _context, options);
  const result = vm.runInThisContext(script, options);
  for (const key of Object.getOwnPropertyNames(env.window)) if (!(key in globalThis)) {
    try { globalThis[key] = env.window[key]; } catch {}
  }
  return result;
}
const results = [];
let complete = null;
let finish;
const done = new Promise(resolve => { finish = resolve; });
if (!sameRealmDocument) {
context.self = context;
context.window = context;
context.parent = context;
context.top = context;
context.globalThis = context;
}
context.setTimeout = setTimeout;
context.clearTimeout = clearTimeout;
context.setInterval = setInterval;
context.clearInterval = clearInterval;
context.console = console;
const authoredHost=expectsAuthoredVm('npm',file)?measureAuthoredVm(env,context,file,resources):null;
if(file===CLASSLIST_SOURCE && runScript(CLASSLIST_CHECK,context,{timeout:5000})!==true) { process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'classList observer proof failed',results:[],complete:null,resources}),()=>process.exit(0)); await new Promise(()=>{}); }
if(file===NPM_TAGNAME && runScript("'DOMParser' in window && typeof DOMParser === 'function'",context)!==true) { process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'DOMParser required for reviewed fixture',results:[],complete:null,resources}),()=>process.exit(0)); await new Promise(()=>{}); }
let callbacksAdded = false;
let documentRealmProof = false;
const exactReportStringify=JSON.stringify;
function serializeReport(value){return exactVmAssertion?exactReportStringify({__proto__:null,...value}):JSON.stringify(value);}
function reportFailure(outcome, reason, script, extra = {}) {
  process.stdout.write(serializeReport({file,outcome,reason,...(script?{script}:{}),results,complete,resources,...(exactVmAssertion?{variant:'/'+file}:{}),...extra}),()=>process.exit(0));
  return new Promise(()=>{});
}
let exactAssertionFactory,exactAssertionMeasure;
if(exactVmAssertion){try{exactAssertionFactory=initializeAssertionFactory(context,context);}catch{await reportFailure('harness-error','exact VM canonical assertion startup failed');}}
for (const {name, script} of scripts) {
  try {
    if(exactVmAssertion&&name==='resources/testharness.js'){
      exactAssertionMeasure=executeAssertionHarness(script,context,exactAssertionFactory,{filename:name});
      const assertionHost=assertionDeliveryObservation(exactAssertionMeasure);
      if(!validAssertionDelivery(assertionHost))await reportFailure('harness-error','exact VM canonical assertion proof failed before fixture',name,{assertionHost});
    }else runScript(script, context, { filename: name, timeout: 5000 });
  } catch (error) {
    let timedOut = false;
    try { timedOut = error?.code === 'ERR_SCRIPT_EXECUTION_TIMEOUT'; } catch {}
    await reportFailure(timedOut?'timeout':'harness-error',timedOut?'fixture script timed out':'top-level fixture script failed',name);
  }
  try {
  if (!callbacksAdded && typeof context.add_result_callback === 'function') {
    if (file===TOKENLIST_ITERATION_SOURCE || file===NODELIST_ITERABLE_SOURCE || file===COLLECTION_ITERABLE_SOURCE || file===FEATURE_GENERATION_SOURCE || file===DOCTYPE_GENERATION_SOURCE || OPAQUE_HEADLESS_OUTPUT_CASES.includes(file) || file === 'dom/nodes/name-validation.html' || file === NPM_TEXTCONTENT || file === NPM_CASE || file === NPM_TREEWALKER || file === NPM_CHILDNODES || file === NPM_INSERTBEFORE || file === NPM_CLASSLIST || file === NPM_REPLACECHILD || file === NPM_DOCUMENT_CONSTRUCTOR || file === CREATE_DOCUMENT || file === CREATE_HTML_DOCUMENT || file === TAKE_RECORDS || variant) context.setup({ output: false });
    context.add_result_callback(t => results.push({ name: t.name, status: t.status, message: t.message }));
    context.add_completion_callback((_, status) => { complete = { status: status.status, message: status.message }; finish(); });
    callbacksAdded = true;
    if (sameRealmDocument) {
      const realmTypeError = TypeError;
      const foreign = vm.runInNewContext('new TypeError("document-foreign-error")');
      let local = false;
      try { env.document.implementation.createDocument(); }
      catch (error) { local = error instanceof realmTypeError && error.constructor === realmTypeError; }
      if (!local || foreign instanceof realmTypeError) throw Error('document runtime realm mismatch');
      globalThis.__documentForeignError = foreign;
      const before = results.length;
      runScript("test(()=>assert_throws_js(TypeError,()=>{throw __documentForeignError}),'__document_foreign_realm__')", context, {filename:'document-realm-sentinel.js',timeout:5000});
      const row = results[before];
      documentRealmProof = results.length === before + 1 && row.name === '__document_foreign_realm__' && row.status === 1 && row.message.includes('document-foreign-error') && row.message.includes('expected instance of function');
      results.splice(before);
      delete globalThis.__documentForeignError;
      if (!documentRealmProof) throw Error('document foreign TypeError was accepted');
    }
  }
  } catch {
    await reportFailure('harness-error','WPT callback setup failed',name);
  }
}
if(file===FEATURE_GENERATION_SOURCE) {
  const before=results.length;let passed=false;
  try { runScript(FEATURE_SENTINEL,context,{filename:'feature-sentinel.js',timeout:5000});passed=consumeFeatureSentinel(results,before); } catch {}
  if(!passed) { results.splice(before);await reportFailure('harness-error','hasFeature assertion sentinel failed'); }
  if(results.length!==137) await reportFailure('harness-error','hasFeature generated subtest count mismatch');
}
if(file===CREATEDOC_GENERATION_SOURCE) {
  const before=results.length;let passed=false;
  try { runScript(CREATEDOC_SENTINEL,context,{filename:'createdoc-sentinel.js',timeout:5000});passed=consumeCreatedocSentinel(results,before); } catch {}
  if(!passed) { results.splice(before);await reportFailure('harness-error','createDocument assertion sentinel failed'); }
  if(results.length!==434) await reportFailure('harness-error','createDocument generated subtest count mismatch');
}
if(file===DOCTYPE_GENERATION_SOURCE) {
  const before=results.length;let passed=false;
  try { runScript(DOCTYPE_SENTINEL,context,{filename:'doctype-sentinel.js',timeout:5000});passed=consumeDoctypeSentinel(results,before); } catch {}
  if(!passed) { results.splice(before);await reportFailure('harness-error','createDocumentType assertion sentinel failed'); }
  if(results.length!==82) await reportFailure('harness-error','createDocumentType generated subtest count mismatch');
}
if(file===COLLECTION_ITERABLE_SOURCE) {
  const before=results.length;let passed=false;
  try { runScript(COLLECTION_SENTINEL,context,{filename:'collection-sentinel.js',timeout:5000});passed=consumeCollectionSentinel(results,before); } catch {}
  if(!passed) { results.splice(before);await reportFailure('harness-error','HTMLCollection assertion sentinel failed'); }
}
if(file===NODELIST_ITERABLE_SOURCE) {
  const before=results.length;let passed=false;
  try { runScript(NODELIST_SENTINEL,context,{filename:'nodelist-sentinel.js',timeout:5000});passed=consumeNodeListSentinel(results,before); } catch {}
  if(!passed) { results.splice(before);await reportFailure('harness-error','NodeList assertion sentinel failed'); }
}
if(file===TOKENLIST_ITERATION_SOURCE) {
  const before=results.length;let passed=false;
  try { runScript(TOKENLIST_SENTINEL,context,{filename:'tokenlist-sentinel.js',timeout:5000});passed=consumeTokenListSentinel(results,before); } catch {}
  if(!passed) { results.splice(before);await reportFailure('harness-error','DOMTokenList assertion sentinel failed'); }
}
// Parsing is complete; testharness uses these events to finish synchronous tests.
try { env.window.dispatchEvent(new env.window.Event('load')); }
catch { await reportFailure('harness-error','authored host load dispatch failed'); }
await Promise.race([done, new Promise(r => setTimeout(r, 10000))]);
const assertionHost=exactVmAssertion?assertionDeliveryObservation(exactAssertionMeasure):undefined;
if(exactVmAssertion&&!validExactVmAssertionInventory(file,results))await reportFailure('harness-error','exact VM original row inventory changed',undefined,{assertionHost,originalComplete:complete,complete:null});
if(exactVmAssertion&&!validAssertionDelivery(assertionHost))await reportFailure('harness-error','exact VM canonical assertion proof failed after fixture',undefined,{assertionHost,originalComplete:complete,complete:null});
process.stdout.write(serializeReport({ file, results, complete, resources, ...(exactVmAssertion?{variant:'/'+file,assertionHost}:{}), ...(authoredHost?{authoredHost}:{}), ...(sameRealmDocument ? {realmHost:{model:'runtime-node-realm',foreignErrorRejected:documentRealmProof}} : {}), ...((complete===null||complete.status===2)?{outcome:'timeout',reason:'WPT harness did not complete'}:{}), ...(expectsRangeLoad('npm',file) ? {loadHost:rangeLoadHost('npm',file)} : {}), ...(file === CREATEDOC_GENERATION_SOURCE ? {windowHost:CREATEDOC_PROOF_EVIDENCE} : file === DOCTYPE_GENERATION_SOURCE ? {windowHost:DOCTYPE_PROOF_EVIDENCE} : file === FEATURE_GENERATION_SOURCE ? {windowHost:FEATURE_PROOF_EVIDENCE} : file === COLLECTION_ITERABLE_SOURCE ? {windowHost:COLLECTION_PROOF_EVIDENCE} : file === TOKENLIST_ITERATION_SOURCE ? {windowHost:TOKENLIST_PROOF_EVIDENCE} : file === NODELIST_ITERABLE_SOURCE ? {windowHost:NODELIST_PROOF_EVIDENCE} : file === DETACHED_SOURCE ? {windowHost:{model:DETACHED_MODEL}} : file === CLASSLIST_SOURCE ? {windowHost:{model:CLASSLIST_MODEL}} : file === NPM_TAGNAME ? {windowHost:{model:TAGNAME_MODEL}} : file === THIS_SOURCE ? {windowHost:{model:'listener-this-assertion-probe',assertion:THIS_GUARD}} : file === CAPTURE_SOURCE ? {windowHost:{model:'capture-listener-guard',assertion:CAPTURE_GUARD}} : file === CANCEL_SOURCE ? {windowHost:{model:'cancel-bubble-guard',assertion:CANCEL_GUARD}} : file === SRC_ELEMENT_SOURCE ? {windowHost:{model:'src-element-assertion-probe',assertion:'failed-subtest'}} : {}), ...(file === REMOVED_IMAGE_SOURCE ? {windowHost:{model:'inert-image-document',imageHost:'unavailable'}} : {}), ...([TOKENLIST_ITERATION_SOURCE,NODELIST_ITERABLE_SOURCE,COLLECTION_ITERABLE_SOURCE,FEATURE_GENERATION_SOURCE,DOCTYPE_GENERATION_SOURCE,CREATEDOC_GENERATION_SOURCE,'dom/nodes/name-validation.html'].includes(file) ? {outputSuppressed:true} : {}), ...((variant || file === NPM_TEXTCONTENT || file === NPM_CASE || file === NPM_TREEWALKER || file === NPM_CHILDNODES || file === NPM_INSERTBEFORE || file === NPM_CLASSLIST || file === NPM_REPLACECHILD || file === NPM_DOCUMENT_CONSTRUCTOR || file === CREATE_DOCUMENT || file === CREATE_HTML_DOCUMENT || file === TAKE_RECORDS) ? {classicHost:{model:'preparsed-document-output-suppressed'}} : {}) }), () => process.exit(0));
await new Promise(() => {});
