import {nativeAssertionHarness,nativeAssertionFactory,nativeAssertionReceiptSource,nativeAssertionData} from './native-assertion-delivery.mjs';
import { FORM_DATA_HOST_SOURCE, FORM_DATA_HOST_MODEL, FORM_DATA_HOST_MARKER, FORM_DATA_HOST_PROOF, FORM_DATA_HOST_SENTINEL, FORM_DATA_HOST_NAMES, validFormDataHostResources } from './form-data-host-proof.mjs';
import {TOKEN_COVERAGE_SOURCE, TOKEN_COVERAGE_MODEL, TOKEN_COVERAGE_SENTINEL, consumeTokenCoverageSentinel, validTokenCoverageResources} from './tokenlist-coverage-proof.mjs';
import {CREATEDOC_GENERATION_SOURCE, CREATEDOC_PROOF_EVIDENCE, validCreatedocResources, guardCreatedocScript, CREATEDOC_SENTINEL, consumeCreatedocSentinel} from './createdocument-generation-proof.mjs';
import {DOCTYPE_GENERATION_SOURCE, DOCTYPE_PROOF_EVIDENCE, validDoctypeResources, guardDoctypeScript, DOCTYPE_SENTINEL, consumeDoctypeSentinel} from './doctype-generation-proof.mjs';
import {FEATURE_GENERATION_SOURCE, FEATURE_PROOF_EVIDENCE, validFeatureResources, guardFeatureScript, FEATURE_SENTINEL, consumeFeatureSentinel} from './feature-generation-proof.mjs';
import {COLLECTION_SENTINEL, consumeCollectionSentinel} from './collection-iteration-proof.mjs';
import { isPiOutputSource, validPiOutputResources, PI_SENTINEL, consumePiSentinel } from './pi-output-proof.mjs';
import {TOKENLIST_ITERATION_SOURCE, TOKENLIST_PROOF_EVIDENCE, validTokenListResources, guardTokenListScript, TOKENLIST_SENTINEL, consumeTokenListSentinel} from './tokenlist-iteration-proof.mjs';
import { NODELIST_ITERABLE_SOURCE, NODELIST_PROOF_EVIDENCE, validNodeListResources, guardNodeListScript, NODELIST_SENTINEL, consumeNodeListSentinel } from './nodelist-iteration-proof.mjs';
import { CLONE_NODE_SOURCE, validCloneNodeResources } from './cohorts/npm-clonenode.mjs';
import { CREATE_DOCUMENT, validCreateDocument, CREATE_HTML_DOCUMENT, validCreateHtmlDocument } from './cohorts/create-document.mjs';
import { NPM_CASE, validNpmCase } from './cohorts/npm-case.mjs';
import { snapshotResources } from './resource-snapshot.mjs';
import { CLASSLIST_SOURCE, CLASSLIST_MODEL, CLASSLIST_CHECK, validClasslistResources } from './classlist-observer-proof.mjs';
import { NPM_TAGNAME, TAGNAME_MODEL, validTagnameResources } from './cohorts/npm-tagname.mjs';
// Run only reviewed synchronous node fixtures with their authored HTML in the
// native browser-env document probe. Parser-time-sensitive files remain unsupported.
import { mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { documentScripts } from './browser-env-document.mjs';
import { assertSynchronousSource } from './generated-window.mjs';
import { CASES } from './cohorts/nodes.mjs';
import { NODE_CORE_DOCUMENT_CASES } from './cohorts/nodes-core-document.mjs';
import { NEXT50_CORE_DOCUMENT_CASES } from './cohorts/next50-core.mjs';
import { NEXT50_RANGE_DOCUMENT_CASES,NEXT50_RANGE_DOCUMENT_SOURCES } from './next50-range-document-program.mjs';
import { NODE_MOVE_BEFORE_CASES } from './cohorts/nodes-move-before.mjs';
import { CLASS_DOCUMENT_CASES } from './cohorts/class-document.mjs';
import { LISTS_DOCUMENT_CASES } from './cohorts/lists-extra.mjs';
import { OBSERVER_DOCUMENT_CASES } from './cohorts/observer-overlap.mjs';
import { NATIVE_NODE_EXTRA } from './cohorts/native-node-extra.mjs';
import { INERT_IMAGE_SOURCE } from './cohorts/inert-image-node.mjs';
import { ACTIVE_SOURCE, validActiveSource } from './cohorts/active-default.mjs';

// These selector-cohort cases use a static document or build nodes inside
// synchronous test() callbacks, or use one synchronous single-page test.
export const SELECTOR_NODE_DOCUMENT_CASES = Object.freeze([
  'dom/nodes/Element-matches-active-pseudo-class.html',
  'dom/nodes/DocumentFragment-querySelectorAll-after-modification.html',
  'dom/nodes/ParentNode-querySelectors-exclusive.html',
  'dom/nodes/Element-getElementsByTagName.html',
  'dom/nodes/Element-getElementsByTagNameNS.html',
  'dom/nodes/Element-matches-complex-nth-last-of-type.html',
  'dom/nodes/Element-matches-namespaced-elements.html',
  'dom/nodes/ParentNode-querySelector-dupe-id.html',
  'dom/nodes/ParentNode-querySelector-escapes.html',
  'dom/nodes/ParentNode-querySelector-external-siblings.html',
  'dom/nodes/ParentNode-querySelector-innerHTML.html',
  'dom/nodes/ParentNode-querySelector-invalid-comment-like.html',
  'dom/nodes/ParentNode-querySelector-namespace-tagname-attribute.html',
  'dom/nodes/ParentNode-querySelector-orphan-scope.html',
  'dom/nodes/ParentNode-querySelectorAll-namespace.html',
  'dom/nodes/ParentNode-querySelectorAll-scope-change.html',
]);
export const NODE_DOCUMENT_CASES = Object.freeze([...new Set([
  ...NODE_CORE_DOCUMENT_CASES,
  ...NEXT50_CORE_DOCUMENT_CASES,
  ...NEXT50_RANGE_DOCUMENT_CASES,
  ...NODE_MOVE_BEFORE_CASES,
  ...CLASS_DOCUMENT_CASES,
  ...LISTS_DOCUMENT_CASES,
  ...OBSERVER_DOCUMENT_CASES,
  ...NATIVE_NODE_EXTRA,
  INERT_IMAGE_SOURCE,
  ...CASES.filter(row => row.support.browserEnv === 'reviewed' && row.path.endsWith('.html')).map(row => row.path),
  ...SELECTOR_NODE_DOCUMENT_CASES,
])]);
// Surface a script exception through the global error event, as browser script
// execution does. WPT decides whether it is a single-test failure or a harness
// error. The testharness script itself must still initialize successfully.
export function makeDocumentProbe(scripts, output = true, harnessIndex = 0, probeContextualFragment = false, probeTagNameParser = false, probeClassObserver = false, probeNodeList = false, probeTokenList = false, dispatchDOMContentLoaded = false, probePi = false, probeCollection = false, probeFeature = false, probeDoctype = false, probeCreatedoc = false, probeTokenCoverage = false, probeFileHost = false) {
  const guardedHarness=nativeAssertionHarness(scripts[harnessIndex]),assertionFactory=nativeAssertionFactory(scripts);
  return `(async()=>{
    if (${probeFileHost} && !(await (${FORM_DATA_HOST_PROOF}))) return JSON.stringify({outcome:'unsupported',reason:'experimental File host proof failed',results:[],complete:null});
    if (${probeClassObserver} && !(${CLASSLIST_CHECK})) return JSON.stringify({outcome:'unsupported',reason:'classList observer proof failed',results:[],complete:null});
    if (${probeTagNameParser} && (!('DOMParser' in window) || typeof DOMParser !== 'function')) return JSON.stringify({outcome:'unsupported',reason:'DOMParser required for reviewed fixture',results:[],complete:null});
    const contextualFragment = ${probeContextualFragment ? "(()=>{try{return 'createContextualFragment' in document.createRange() ? 'present' : 'absent'}catch{return 'error'}})()" : 'undefined'};
    globalThis.__wptTasks=[];
    globalThis.setTimeout=(fn,delay)=>{if(!delay)__wptTasks.push(fn);return 1};
    globalThis.clearTimeout=()=>{};
    globalThis.__wptResults=[];globalThis.__wptComplete=null;
    const scripts=${JSON.stringify(scripts)};
    const __domWptAssertionFactory=${guardedHarness===null?'null':assertionFactory.source};
    const __nativeAssertionStringify=JSON.stringify,__nativeAssertionSetPrototypeOf=Object.setPrototypeOf;
    let __nativeAssertionMeasure;
    let topLevelError=false,partial,safeStringify,safeCreate,safeApply,safeSetPrototypeOf,capture=true;
    const partialFailure=reason=>{
      const report=safeCreate(null),empty=[];safeSetPrototypeOf(empty,null);
      report.outcome='harness-error';report.reason=reason;
      report.results=empty;report.partialResults=partial;report.complete=null;
      return safeStringify(report);
    };
    for(let i=0;i<scripts.length;i++){
      try { if(i===${harnessIndex}&&__domWptAssertionFactory){
      __domWptAssertionFactory.beforeHarness();
      ${guardedHarness??''}
      __nativeAssertionMeasure=__domWptAssertionFactory.bind();
    }else{(0,eval)(scripts[i]);} }
      catch(error){
        if(i<=${harnessIndex}&&!__domWptAssertionFactory) throw error;
        if(i<=${harnessIndex}) return __nativeAssertionStringify({outcome:'harness-error',reason:'native assertion helper startup unverified',results:[],complete:null});
        topLevelError=true;
        try { dispatchEvent(new ErrorEvent('error', {message:String(error), error:error})); } catch {}
        break;
      }
      if(i===${harnessIndex}){
        partial=[];Object.setPrototypeOf(partial,null);
        safeStringify=JSON.stringify;safeCreate=Object.create;safeApply=Reflect.apply;safeSetPrototypeOf=Object.setPrototypeOf;
        setup({explicit_done:true, output:${JSON.stringify(output)}});
        add_result_callback(t=>{const target=__wptResults,push=target.push,name=t.name,status=t.status,message=t.message,row=safeCreate(null);row.name=typeof name==='string'?name:null;row.status=typeof status==='number'?status:null;row.message=typeof message==='string'?message:null;safeApply(push,target,[{name,status,message}]);if(capture)partial[partial.length]=row});
        add_completion_callback((_,s)=>__wptComplete={status:s.status,message:s.message});
      }
    }
    capture=false; // Internal proof rows are not fixture results.
    if (${probeFileHost} && !topLevelError) {
      const expected=${JSON.stringify(FORM_DATA_HOST_NAMES)};
      if (__wptResults.length!==expected.length || expected.some(name=>__wptResults.filter(row=>row.name===name).length!==1)) return partialFailure('File host WPT subtest count mismatch');
      const before=__wptResults.length;
      try { (0,eval)(${JSON.stringify(FORM_DATA_HOST_SENTINEL)}); } catch {}
      const sentinel=__wptResults.slice(before);
      if (sentinel.length!==1 || sentinel[0].name!=='file host sentinel' || sentinel[0].status!==1 || sentinel[0].message!=='assert_true: file host sentinel expected true got false') return partialFailure('File host assertion sentinel failed');
      __wptResults.splice(before);
    }
    if (${probeFeature} && !topLevelError) {
      const before=__wptResults.length;let passed=false;
      try { (0,eval)(${JSON.stringify(FEATURE_SENTINEL)});passed=(${consumeFeatureSentinel.toString()})(__wptResults,before); } catch {}
      if (!passed) { __wptResults.splice(before);return partialFailure('hasFeature assertion sentinel failed'); }
      if (__wptResults.length!==137) return partialFailure('hasFeature generated subtest count mismatch');
    }
    if (${probeCreatedoc} && !topLevelError) {
      const before=__wptResults.length;let passed=false;
      try { (0,eval)(${JSON.stringify(CREATEDOC_SENTINEL)});passed=(${consumeCreatedocSentinel.toString()})(__wptResults,before); } catch {}
      if (!passed) { __wptResults.splice(before);return partialFailure('createDocument assertion sentinel failed'); }
      if (__wptResults.length!==434) return partialFailure('createDocument generated subtest count mismatch');
    }
    if (${probeDoctype} && !topLevelError) {
      const before=__wptResults.length;let passed=false;
      try { (0,eval)(${JSON.stringify(DOCTYPE_SENTINEL)});passed=(${consumeDoctypeSentinel.toString()})(__wptResults,before); } catch {}
      if (!passed) { __wptResults.splice(before);return partialFailure('createDocumentType assertion sentinel failed'); }
      if (__wptResults.length!==82) return partialFailure('createDocumentType generated subtest count mismatch');
    }
    if (${probeCollection} && !topLevelError) {
      const before=__wptResults.length;let passed=false;
      try { (0,eval)(${JSON.stringify(COLLECTION_SENTINEL)});passed=(${consumeCollectionSentinel.toString()})(__wptResults,before); } catch {}
      if (!passed) { __wptResults.splice(before);return partialFailure('HTMLCollection assertion sentinel failed'); }
    }
    if (${probeNodeList} && !topLevelError) {
      const before=__wptResults.length;let passed=false;
      try { (0,eval)(${JSON.stringify(NODELIST_SENTINEL)});passed=(${consumeNodeListSentinel.toString()})(__wptResults,before); } catch {}
      if (!passed) { __wptResults.splice(before);return partialFailure('NodeList assertion sentinel failed'); }
    }
    if (${probeTokenList} && !topLevelError) {
      const before=__wptResults.length;let passed=false;
      try { (0,eval)(${JSON.stringify(TOKENLIST_SENTINEL)});passed=(${consumeTokenListSentinel.toString()})(__wptResults,before); } catch {}
      if (!passed) { __wptResults.splice(before);return partialFailure('DOMTokenList assertion sentinel failed'); }
    }
    if (${probeTokenCoverage} && !topLevelError) {
      const before=__wptResults.length;let passed=false;
      try { (0,eval)(${JSON.stringify(TOKEN_COVERAGE_SENTINEL)});passed=(${consumeTokenCoverageSentinel.toString()})(__wptResults,before); } catch {}
      if (!passed) { __wptResults.splice(before);return partialFailure('token coverage assertion sentinel failed'); }
      if (__wptResults.length!==175) return partialFailure('token coverage generated subtest count mismatch');
    }
    if (${probePi} && !topLevelError) {
      const before=__wptResults.length;let passed=false;
      try { (0,eval)(${JSON.stringify(PI_SENTINEL)});passed=(${consumePiSentinel.toString()})(__wptResults,before); } catch {}
      if (!passed) { __wptResults.splice(before);return partialFailure('PI assertion sentinel failed'); }
    }
    capture=true;
    if(!topLevelError) {
      try {
        if (${dispatchDOMContentLoaded}) document.dispatchEvent(new Event('DOMContentLoaded', {bubbles:true}));
        done();
      } catch { topLevelError=true; }
    }
    try { dispatchEvent(new Event('load')); } catch { topLevelError=true; }
    for(let n=0;__wptTasks.length&&n<1000;n++) {
      try { __wptTasks.shift()(); } catch { topLevelError=true; break; }
    }
    if (__wptTasks.length) topLevelError=true;
    try { await Promise.resolve(); } catch { topLevelError=true; }
    if(topLevelError) return partialFailure('authored host script or lifecycle failed');
    return __nativeAssertionStringify(__nativeAssertionSetPrototypeOf({results:__wptResults,complete:__wptComplete,${guardedHarness===null?'':'assertionHost:'+nativeAssertionReceiptSource(scripts[harnessIndex],scripts.slice(0,harnessIndex).join('\n'),assertionFactory.captureSha256)+','} ...(contextualFragment === undefined ? {} : {contextualFragment}), ...(${probeFileHost} ? {fileHostProof:true} : {})},null));
  })()`;
}

const allowed = new Set(NODE_DOCUMENT_CASES);
const CREATE_DOCTYPE = 'dom/nodes/DOMImplementation-createDocumentType.html';
const CREATE_DOCTYPE_SHA256 = '291e775adc4ad5e93701c5f576ed4ce7eb71a434926dc4caddad4269e7f72a98';
export function validCreateDoctype(file, resources) { return file !== CREATE_DOCTYPE || resources[file] === CREATE_DOCTYPE_SHA256; }
const XPATH_NULLABLE = 'dom/xpath-result-single-node-value-nullable.html';
export function validXpathNullable(file, resources) { return file !== XPATH_NULLABLE || resources[file] === '42825cc0f89e425517f75a4509ff88e843c1911d753adcd06f2bc013ba21a5ed'; }
const NAME_VALIDATION = 'dom/nodes/name-validation.html';
const NAME_VALIDATION_SHA256 = 'aed845c7d41d7bc2ac11a1a4aa0dc7f9e30f160ece39533d3a1ff7768ad65627';
export function validNameValidation(file, resources) { return file !== NAME_VALIDATION || resources[file] === NAME_VALIDATION_SHA256; }
function unsupported(file, reason) {
  process.stdout.write(JSON.stringify({ file, outcome: 'unsupported', reason, results: [] }));
}
export function documentProbeTimedOut(run) { return run.error?.code === 'ETIMEDOUT'; }
function cli([rootArg, file, executable, expectedArg]) {
  if (!rootArg || !file || !executable) throw new Error('usage: nodes-document-worker.mjs WPT_ROOT SOURCE DOCUMENT_PROBE');
  if (!allowed.has(file)) { unsupported(file, 'fixture has not been reviewed for the node document adapter'); return; }
  let snapshot;
  try { snapshot = snapshotResources(rootArg, file, JSON.parse(expectedArg)); }
  catch (error) {
    process.stdout.write(JSON.stringify({file,outcome:'harness-error',reason:`resource snapshot: ${error.message}`,resourceMismatch:true,observedResources:error.observedResources ?? {},resources:error.observedResources ?? {},results:[],complete:null}));
    return;
  }
  const {frozen,observed} = snapshot;
  if(Object.hasOwn(NEXT50_RANGE_DOCUMENT_SOURCES,file) && observed[file]!==NEXT50_RANGE_DOCUMENT_SOURCES[file].sha256){unsupported(file,'reviewed authored source changed');return;}
  if (file===FEATURE_GENERATION_SOURCE && !validFeatureResources(observed)) { unsupported(file, 'hasFeature fixture or harness changed'); return; }
  if (file===CREATEDOC_GENERATION_SOURCE && !validCreatedocResources(observed)) { unsupported(file, 'createDocument fixture or harness changed'); return; }
  if (file===DOCTYPE_GENERATION_SOURCE && !validDoctypeResources(observed)) { unsupported(file, 'createDocumentType fixture or harness changed'); return; }
  if (file===TOKENLIST_ITERATION_SOURCE && !validTokenListResources(observed)) { unsupported(file, 'DOMTokenList fixture or harness changed'); return; }
  if (file===NODELIST_ITERABLE_SOURCE && !validNodeListResources(observed)) { unsupported(file, 'NodeList fixture or harness changed'); return; }
  if (!validTokenCoverageResources(file,observed)) { unsupported(file, 'token coverage fixture or harness changed'); return; }
  if (!validPiOutputResources(file,observed)) { unsupported(file, 'PI fixture or harness changed'); return; }
  if (!validCloneNodeResources(file,observed)) { unsupported(file, 'cloneNode fixture bytes changed'); return; }
  if (!validClasslistResources(file,observed)) { unsupported(file, 'classList fixture or harness bytes changed'); return; }
  if (!validTagnameResources(file, observed)) { unsupported(file, 'tagName fixture or harness bytes changed'); return; }
  if (!validActiveSource(file, observed)) { unsupported(file, 'active-state fixture bytes changed'); return; }
  if (!validNpmCase(file, observed)) { unsupported(file, 'case fixture or helper bytes changed'); return; }
  if (!validXpathNullable(file, observed)) { unsupported(file, 'XPath fixture bytes changed'); return; }
  if (!validNameValidation(file, observed)) { unsupported(file, 'name validation fixture bytes changed'); return; }
  if (!validCreateDoctype(file, observed)) { unsupported(file, 'doctype fixture bytes changed'); return; }
  if (!validFormDataHostResources(file, observed)) { unsupported(file, 'FormData host fixture or harness changed'); return; }
  if (!validCreateDocument(file, observed) || !validCreateHtmlDocument(file, observed)) { unsupported(file, 'document fixture or helper bytes changed'); return; }
  const html = frozen.get('/'+file).toString('utf8');
  let blocks;
  const harnessIndex=file===NPM_CASE || file==='dom/nodes/getElementsByClassName-30.htm'?1:0;
  try { blocks = documentScripts(html, harnessIndex); }
  catch (error) { unsupported(file, error.message); return; }
  const scripts = [];
  for (const { source, inline } of blocks) {
    if (source === '/resources/testharnessreport.js') continue;
    const item = !source ? null : source.startsWith('/') ? source.slice(1) : join(dirname(file), source);
    const bytes = item ? frozen.get('/'+item) : null;
    if (item && !bytes) { unsupported(file, 'script absent from preflight resource closure'); return; }
    let script = item ? bytes.toString('utf8') : inline;
    if (file===FEATURE_GENERATION_SOURCE && !item) {
      try { script=guardFeatureScript(script); } catch(error) { unsupported(file,error.message); return; }
    }
    if (file===CREATEDOC_GENERATION_SOURCE && !item) {
      try { script=guardCreatedocScript(script); } catch(error) { unsupported(file,error.message); return; }
    }
    if (file===DOCTYPE_GENERATION_SOURCE && !item) {
      try { script=guardDoctypeScript(script); } catch(error) { unsupported(file,error.message); return; }
    }
    if (file===TOKENLIST_ITERATION_SOURCE && !item) {
      try { script=guardTokenListScript(script); } catch(error) { unsupported(file,error.message); return; }
    }
    if (file===NODELIST_ITERABLE_SOURCE && !item) {
      try { script=guardNodeListScript(script); } catch(error) { unsupported(file,error.message); return; }
    }
    if (source !== '/resources/testharness.js') {
      try { assertSynchronousSource(script); }
      catch (error) { unsupported(file, error.message); return; }
    }
    scripts.push(script);
  }
  const dir = mkdtempSync(join(tmpdir(), 'turbo-dom-wpt-nodes-'));
  try {
    const probe = join(dir, 'probe.js'), document = join(dir, 'fixture.html');
    writeFileSync(probe, makeDocumentProbe(scripts, !NEXT50_RANGE_DOCUMENT_CASES.includes(file) && !isPiOutputSource(file) && file !== TOKENLIST_ITERATION_SOURCE && file !== TOKEN_COVERAGE_SOURCE && file !== NODELIST_ITERABLE_SOURCE && file !== FEATURE_GENERATION_SOURCE && file !== DOCTYPE_GENERATION_SOURCE && file !== CLONE_NODE_SOURCE && file !== CLASSLIST_SOURCE && file !== NAME_VALIDATION && file !== NPM_CASE && file !== CREATE_DOCTYPE && file !== CREATE_DOCUMENT && file !== CREATE_HTML_DOCUMENT && file !== ACTIVE_SOURCE, harnessIndex, false, file === NPM_TAGNAME, file === CLASSLIST_SOURCE, file === NODELIST_ITERABLE_SOURCE, file === TOKENLIST_ITERATION_SOURCE, false, isPiOutputSource(file), false, file === FEATURE_GENERATION_SOURCE, file === DOCTYPE_GENERATION_SOURCE, file === CREATEDOC_GENERATION_SOURCE, file === TOKEN_COVERAGE_SOURCE, file === FORM_DATA_HOST_SOURCE));
    writeFileSync(document, html);
    const run = spawnSync(executable, [probe, document, ...(file === FORM_DATA_HOST_SOURCE ? ['--experimental-file-host'] : [])], { encoding: 'utf8', timeout: 12000, maxBuffer: 8 * 1024 * 1024 });
    if (documentProbeTimedOut(run)) { process.stdout.write(JSON.stringify({file,outcome:'timeout',resources:observed,results:[],complete:null})); return; }
    if (run.error || run.status !== 0) throw new Error(run.error?.message || run.stderr || `exit ${run.status}`);
    const data = nativeAssertionData(JSON.parse(run.stdout));
    if (file === FORM_DATA_HOST_SOURCE && data.outcome === undefined) {
      if (!run.stderr.split(/\r?\n/).includes(FORM_DATA_HOST_MARKER) || data.fileHostProof !== true) { unsupported(file, 'experimental File host evidence missing'); return; }
      data.windowHost = {model:FORM_DATA_HOST_MODEL,proof:'brand-bytes-form-event',scope:'provisional'};
    }
    process.stdout.write(JSON.stringify({ file, host: run.stderr.trim(), resources:observed, ...(NEXT50_RANGE_DOCUMENT_CASES.includes(file) || isPiOutputSource(file) || file === TOKEN_COVERAGE_SOURCE || file === TOKENLIST_ITERATION_SOURCE || file === NODELIST_ITERABLE_SOURCE || file === FEATURE_GENERATION_SOURCE || file === DOCTYPE_GENERATION_SOURCE || file === CLONE_NODE_SOURCE || file === CLASSLIST_SOURCE || file === NAME_VALIDATION || file === CREATE_DOCTYPE || file === CREATE_DOCUMENT || file === CREATE_HTML_DOCUMENT || file === ACTIVE_SOURCE ? {outputSuppressed:true} : {}), ...((isPiOutputSource(file) && data.outcome === undefined) || (file === TOKEN_COVERAGE_SOURCE && data.outcome === undefined) || file === CLONE_NODE_SOURCE || file === CLASSLIST_SOURCE || file === NPM_CASE || file === CREATE_DOCUMENT || file === CREATE_HTML_DOCUMENT || file === ACTIVE_SOURCE ? {classicHost:{...(isPiOutputSource(file) ? {assertion:"captured-pi-failure"} : file === TOKEN_COVERAGE_SOURCE ? {assertion:TOKEN_COVERAGE_MODEL} : {}),model:'preparsed-document-output-suppressed', ...(file === ACTIVE_SOURCE ? {focusHost:'not-probed', inputHost:'no-activation'} : {})}} : {}), ...(file === CREATEDOC_GENERATION_SOURCE && data.outcome === undefined ? {windowHost:CREATEDOC_PROOF_EVIDENCE} : file === FEATURE_GENERATION_SOURCE && data.outcome === undefined ? {windowHost:FEATURE_PROOF_EVIDENCE} : file === DOCTYPE_GENERATION_SOURCE && data.outcome === undefined ? {windowHost:DOCTYPE_PROOF_EVIDENCE} : file === TOKENLIST_ITERATION_SOURCE && data.outcome === undefined ? {windowHost:TOKENLIST_PROOF_EVIDENCE} : file === NODELIST_ITERABLE_SOURCE && data.outcome === undefined ? {windowHost:NODELIST_PROOF_EVIDENCE} : file === CLASSLIST_SOURCE && data.outcome === undefined ? {windowHost:{model:CLASSLIST_MODEL}} : file === NPM_TAGNAME && data.outcome === undefined ? {windowHost:{model:TAGNAME_MODEL}} : {}), ...data }));
  } finally { rmSync(dir, { recursive: true, force: true }); }
}
if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) cli(process.argv.slice(2));
