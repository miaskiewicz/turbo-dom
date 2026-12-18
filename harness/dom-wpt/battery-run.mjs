import {NEXT50_RESOURCE_FRAME_SOURCES,NEXT50_RESOURCE_FRAME_CLOSURES,isNext50ResourceFrame,isNext50ResourceFrameHelper,validNext50ResourceFrameResources} from './next50-resource-frames.mjs';
import {validNext50ResourceFrameHost} from './next50-resource-frame-proof.mjs';
import {SCRIPT_TREE_SOURCES,isScriptTreeSource,scriptTreeResources,validScriptTreeHost} from './next50-script-tree.mjs';
import {preflightNext50Core} from './next50-core-preflight.mjs';
import {preflightNext50Range} from './next50-range-preflight.mjs';
import {NEXT50_BLANK_FRAME_SOURCES,isNext50BlankFrame,isNext50BlankFrameHelper,validNext50BlankFrameResources,validNext50BlankFrameHost} from './next50-blank-frames.mjs';
import {NEXT50_EVENT_SOURCES,isNext50Event,isNext50EventHelper,next50EventPreflightSource,validNext50EventResources,validNext50EventHost} from './next50-events.mjs';
import {validAssertionDelivery} from './assertion-delivery-proof.mjs';
import {OBSERVER_NEXT50_BLOBS,isObserverNext50,isObserverNext50Helper} from './cohorts/observer-next50.mjs';
import {CANCELED_SOURCE} from './canceled-assertion-guard.mjs';
import {validNativeAssertionEvidence} from './native-assertion-scope.mjs';
import { reviewMissingImageResource } from './removed-image-resource.mjs';
import { validChromeDelivery } from './chrome-delivery.mjs';
import {CONFORMANCE_ENV, CHROME_VERSION_ENV, conformanceMode, conformanceProfile, validModeEvidence} from './conformance-mode.mjs';
import {createJournal} from './run-journal.mjs';
import {runWorker} from './worker-process.mjs';
import {addonHashes,validateBuildClaim} from './build-provenance.mjs';
import { NPM_OBSERVER_ASYNC } from './observer-npm-evidence.mjs';
import { isShadowQuery } from './range-shadow-query.mjs';
import { selectCommonPlan, selectedListDigest, validateFrozenSelection, selectFrozenSubset } from './common-selection.mjs';
import { expectsPrecreatedLoad, validPrecreatedLoad } from './cohorts/interface-objects.mjs';
import { WORKER_EXTRA_ASYNC_BLOBS } from './dedicated-worker.mjs';
import { HISTORICAL_MUTATION, TAKE_RECORDS, isObserverAuthored, isObserverHelper } from './cohorts/observer-authored-async.mjs';
import { HOST_ABORT_ASYNC, NAMED_SELECTOR_SOURCES, expectsWindowHost, validWindowHost } from './cohorts/npm-window-events.mjs';
import { createHash } from 'node:crypto';
import { execFileSync, spawnSync } from 'node:child_process';
import { existsSync, readFileSync, realpathSync } from 'node:fs';
import { dirname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { plan, readCohorts, provisionalHost } from './battery-plan.mjs';
import { dispatch } from './dispatch.mjs';
import { inertImageSource, removedImageSource } from './cohorts/inert-image-node.mjs';
import { chromeAsyncNode, validChromeAsyncHelper } from './chrome-async-nodes.mjs';
import { loadOfficialManifest, WPT_REVISION } from './official-manifest.mjs';
import { resultOutcome } from './result-status.mjs';
import { isReviewedHelper } from './cohorts/opaque-unsupported-helper.mjs';
import { expectsVirtualClock, validVirtualClock } from './virtual-clock-evidence.mjs';
import { OBSERVABLE_ASYNC_CASES } from './cohorts/observable-async-window.mjs';
import { REVIEWED_ASYNC_BLOBS, UnsupportedGeneratedTest, gitBlobHash } from './generated-window.mjs';
import { reviewedEventSource } from './events-synchronous-async-worker.mjs';
import { abortPlan, SOURCE as ABORT_SOURCE, HELPER as ABORT_HELPER } from './abort-any-window.mjs';
import { SOURCE as PASSIVE_SOURCE, BLOB as PASSIVE_BLOB } from './events-passive-npm.mjs';
import { BLOBS as FRAME_BLOBS, framePlan, frameRequirements, validFrameEvidence, validFrameModeEvidence } from './frame-realm-document.mjs';
import { expectsClassicHost, validClassicEvidence } from './cohorts/range-classic.mjs';
import {reviewedRangeOuterBudget} from './next50-range-budgets.mjs';

export { dispatch } from './dispatch.mjs';

export function recordReport(reports,journal,report) { if(journal) journal.record(reports.length,report); reports.push(report); }

// These hosts do not capture arbitrary resource fetches, browsing contexts or
// asynchronous task semantics. Reject such fixtures before executing a worker.
// This exact fixture appends an iframe as a malformed textarea child and never
// inspects its browsing context. Only the preflight scanner sees this rewrite.
export function preflightOpaqueOffset(row, authored, checkedSource) {
  if (row.source !== 'dom/ranges/tentative/OpaqueRange-offset.html' || row.url !== `/${row.source}` || gitBlobHash(authored) !== '2ebc621cf4dda3f6362fff0e102a8a1368f911f0') return checkedSource;
  return checkedSource.replace('document.createElement("iframe")', 'document.createElement("span")');
}
// The exact fixture parses inert XML strings and never fetches the base URL.
// This changes only the scanner input, not the executed source.
export function preflightInertXmlBase(row, engine, authored, checkedSource) {
  const file='dom/nodes/Document-cloneNode-base-url-xml.window.js';
  if (!['npm','browserEnv','chrome'].includes(engine) || row.source !== file || row.url !== `/${file.replace(/\.js$/, '.html')}` || gitBlobHash(authored) !== '2102982b7048f397b09cda5567bf29343b99f50f') return checkedSource;
  return checkedSource.replace(/<base\b/g, '<span');
}
export function unsupportedCapability(source, { allowAsync = false } = {}) {
  const checks = [
    ...(!allowAsync ? [[/\b(?:async_test|promise_test|promise_setup|setTimeout|setInterval)\s*\(/i, 'asynchronous behavior']] : []),
    [/\b(?:fetch|importScripts|Worker|SharedWorker|ServiceWorker)\s*\(/i, 'network or worker behavior'],
    [/<\s*(?:iframe|frame|img|image|video|audio|object|embed|base)\b/i, 'external, base or nested browsing resource'],
    [/@import\b|url\s*\(/i, 'CSS resource reference'],
    [/<\?xml-stylesheet\b/i, 'XML stylesheet resource'],
    [/<\s*link\b[^>]*\brel\s*=\s*["']?(?:stylesheet|preload|modulepreload)/i, 'stylesheet or preload resource'],
    [/\bdocument\s*\.\s*(?:write|writeln)\s*\(/i, 'parser-time document write'],
    [/\b(?:import\s*\(|import\s+[^;]+\s+from\s+|new\s+XMLHttpRequest\s*\()/i, 'dynamic or network resource'],
    [/\bcreateElement\s*\(\s*["'](?:script|iframe|img|link)["']/i, 'dynamic resource element'],
    [/<script\b[^>]*\b(?:async|defer|nomodule|type\s*=\s*["']?module)\b/i, 'unsupported script scheduling'],
  ];
  return checks.find(([pattern]) => pattern.test(source))?.[1] ?? null;
}
class UnsupportedCapability extends Error {}

export { validFrameEvidence } from './frame-realm-document.mjs';

export function batteryOutcome(result) {
  if (['unsupported','timeout','harness-error'].includes(result.outcome)) return result.outcome;
  if (Object.hasOwn(FRAME_BLOBS, result.file) && result.frameHost !== undefined && !validFrameEvidence(result.frameHost, frameRequirements(result.file))) return 'harness-error';
  if (result.complete?.status !== 0 || !Array.isArray(result.results) || !result.results.length) return 'harness-error';
  if (result.results.some(row => [2, 3, 4].includes(row.status))) return 'incomplete';
  return resultOutcome(result);
}
export function checkedBatteryOutcome(result, engine, source) {
  const outcome = batteryOutcome(result);
  if(engine==='npm'&&(Object.hasOwn(OBSERVER_NEXT50_BLOBS,source)||Object.hasOwn(NEXT50_EVENT_SOURCES,source)||Object.hasOwn(NEXT50_BLANK_FRAME_SOURCES,source)||Object.hasOwn(NEXT50_RESOURCE_FRAME_SOURCES,source)||Object.hasOwn(SCRIPT_TREE_SOURCES,source))&&['complete','incomplete'].includes(outcome)){
    if(!validAssertionDelivery(result.assertionHost))return 'harness-error';
    if(result.assertionHost.observerTextScriptSha256&&(source!=='dom/nodes/MutationObserver-textContent.html'||result.resources?.[source]!==OBSERVER_NEXT50_BLOBS[source]))return 'harness-error';
  }
  if (['complete','incomplete'].includes(outcome) && !validNativeAssertionEvidence(engine,{...result,file:source})) return 'harness-error';
  if (outcome === 'complete' && engine === 'chrome' && !validChromeDelivery({...result,file:source})) return 'harness-error';
  if (outcome === 'complete' && !validPrecreatedLoad(engine, { ...result, file:source })) return 'harness-error';
  if (outcome === 'complete' && !validWindowHost(engine, { ...result, file:source })) return 'harness-error';
  if (outcome === 'complete' && !validVirtualClock(engine, { ...result, file:source })) return 'harness-error';
  return outcome;
}

// Allow the two bounded native classic fixtures to finish before the outer worker timeout.
export function workerBudget(worker, row) {
  const rangeBudget=reviewedRangeOuterBudget(worker,row);
  if(rangeBudget!==null)return rangeBudget;
  if(worker?.script==='events-document-worker.mjs' && row.source==='dom/events/window-event-restored-after-throwing-onerror.html') return 30000;
  if(worker?.script === 'events-document-worker.mjs' && ['dom/events/Event-dispatch-bubble-canceled.html','dom/events/Event-dispatch-propagation-stopped.html'].includes(row.source)) return 30000;
  if(worker?.script==='events-document-worker.mjs' && row.source==='dom/events/window-composed-path.html') return 30000;
  if(worker?.script==='events-document-worker.mjs' && row.source==='dom/events/Event-dispatch-detached-input-and-change.html') return 30000;
  if(worker?.script === 'events-synchronous-async-worker.mjs' && ['dom/events/Event-initEvent.html','dom/events/Event-init-while-dispatching.html'].includes(row.source)) return 30000;
  if(worker?.script === 'events-document-worker.mjs' && ['dom/events/EventTarget-this-of-listener.html','dom/events/Event-cancelBubble.html','dom/events/EventListenerOptions-capture.html'].includes(row.source)) return 30000;
  if(worker?.script === 'events-document-worker.mjs' && row.source === 'dom/events/event-src-element-nullable.html') return 30000;
  if (worker?.script === 'ranges-classic-worker.mjs' && row.source === 'dom/ranges/Range-mutations-deleteData.html') return 60000;
  return worker?.script === 'ranges-classic-worker.mjs' &&
    (row.source === 'dom/ranges/Range-mutations-appendData.html' || row.source === 'dom/ranges/Range-mutations-insertData.html') ? 35000 : 15000;
}

export function workerRequiresResources(script, row) {
  if (script === 'npm-window-event-worker.mjs' && (row?.source === CANCELED_SOURCE || row?.source === 'dom/historical-mutation-events.html' || Object.hasOwn(NAMED_SELECTOR_SOURCES,row?.source))) return true;
  return ['npm-owned-global-worker.mjs','npm-event-same-realm-worker.mjs','worker.mjs','nodes-npm-authored-worker.mjs','chrome-worker.mjs','nodes-document-worker.mjs','events-document-worker.mjs','browser-env-document.mjs','browser-env-generated.mjs','browser-env-worker.mjs','nodes-generated-worker.mjs','take-records-npm-worker.mjs','ranges-load-worker.mjs','range-shadow-native-worker.mjs','xml-browser-env-worker.mjs','xml-chrome-worker.mjs','generated-chrome-worker.mjs','events-synchronous-async-worker.mjs','browser-env-async.mjs','observer-authored-async-worker.mjs','observer-next50-worker.mjs','next50-event-worker.mjs','next50-blank-frame-worker.mjs','next50-resource-frame-worker.mjs','next50-script-tree-worker.mjs','npm-xml-worker.mjs'].includes(script);
}

export function prepareBatteryReport(result, engine, row, resources, enforceResources = false) {
  let outcome = checkedBatteryOutcome({...result,file:row.source,variant:row.url}, engine, row.source);
  const missingNativeAssertion = !validNativeAssertionEvidence(engine,{...result,file:row.source,variant:row.url});
  const missingChromeDelivery = engine === 'chrome' && !validChromeDelivery({...result,file:row.source,variant:row.url});
  const missingLoad = !validPrecreatedLoad(engine, { ...result, file:row.source });
  const missingWindow = expectsWindowHost(engine,row.source) && !validWindowHost(engine,{...result,file:row.source});
  const missingClock = !validVirtualClock(engine, { ...result, file:row.source });
  const expectedVirtual = expectsVirtualClock(engine, row.source);
  const observed = result.resources;
  const sameResources = observed && JSON.stringify(Object.keys(observed).sort()) === JSON.stringify(Object.keys(resources).sort())
    && Object.keys(resources).every(name => observed[name] === resources[name]);
  const classic = expectsClassicHost(engine, row.source);
  const missingClassic = classic && !validClassicEvidence(result.classicHost, row.source, engine);
  const missingQuery = engine === 'browserEnv' && isShadowQuery(row.source,row.url) && (result.queryHost?.model !== 'synthetic-location-search' || result.queryHost?.variant !== row.url);
  const frame = engine === 'browserEnv' && Object.hasOwn(FRAME_BLOBS, row.source);
  const resourceMismatch = !['unsupported','timeout'].includes(outcome) && (expectedVirtual || classic || frame || enforceResources) && !sameResources;
  if ((missingClassic || missingQuery || missingWindow) && !['unsupported','timeout','harness-error'].includes(outcome)) outcome = 'harness-error';
  if (resourceMismatch) outcome = 'harness-error';
  return { ...result, file:row.source, variant:row.url, type:row.type, resources, outcome,
    ...(missingNativeAssertion && outcome === 'harness-error' && !result.reason ? {reason:'missing or invalid native assertion delivery evidence'} : {}),
    ...(missingChromeDelivery && outcome === 'harness-error' && !result.reason ? {reason:'missing or invalid Chrome delivery evidence'} : {}),
    ...(resourceMismatch ? {reason:expectedVirtual ? 'virtual worker resource mismatch' : frame ? 'frame worker resource mismatch' : classic ? 'classic worker resource mismatch' : 'worker resource mismatch', resourceMismatch:true, observedResources:observed ?? null} : {}),
    ...(missingWindow && outcome === 'harness-error' && !resourceMismatch && !result.reason ? {reason:'missing split-Window host evidence'} : {}),
    ...(missingClassic && outcome === 'harness-error' && !resourceMismatch ? {reason:'missing classic host evidence'} : {}),
    ...(missingQuery && outcome === 'harness-error' && !resourceMismatch ? {reason:'missing exact query host evidence'} : {}),
    ...(missingClock && outcome === 'harness-error' ? {reason:'missing virtual clock evidence'} : {}),
    ...(missingLoad && outcome === 'harness-error' && !resourceMismatch ? {reason:'missing precreated load-event evidence'} : {}) };
}

export function summarizeBatteryReports(variants, reports, engine) {
  const totals = { variants: variants.length, testharnessVariants: variants.filter(row => row.type === 'testharness').length, otherVariants: variants.filter(row => row.type !== 'testharness').length, complete: 0, unsupported: 0, harnessError: 0, timeout: 0, incompleteVariants: 0, pass: 0, fail: 0, virtualClockPass: 0, virtualClockFail: 0, windowHostPass: 0, windowHostFail: 0, loadHostPass: 0, loadHostFail: 0, classicHostPass: 0, classicHostFail: 0, timeoutSubtests: 0, notRunSubtests: 0, preconditionSkipped: 0, unknownSubtests: 0 };
  for (const report of reports) {
    const countable = report.outcome === 'complete' && resultOutcome(report) === 'complete' && (engine !== 'chrome' || validChromeDelivery(report));
    if (countable) totals.complete++;
    else if (report.outcome === 'unsupported') totals.unsupported++;
    else if (report.outcome === 'timeout') totals.timeout++;
    else if (report.outcome === 'incomplete') totals.incompleteVariants++;
    else totals.harnessError++;
    for (const result of report.results) {
      if ((result.status === 0 || result.status === 1) && !countable) continue;
      if(engine==='npm'&&['node-main-realm-observer','node-main-realm-events','node-main-realm-vm-blank-frames','node-main-realm-resource-frames','document-scoped-inline-execution'].includes(report.provisionalHost)&&(result.status===0||result.status===1)){const key=result.status===0?'provisionalHostPass':'provisionalHostFail';totals[key]=(totals[key]??0)+1;continue;}
      if (result.status === 0) { if (expectsPrecreatedLoad(engine, report.file)) totals.loadHostPass++; else if (expectsWindowHost(engine, report.file)) totals.windowHostPass++; else if (expectsClassicHost(engine, report.file)) totals.classicHostPass++; else if (report.clock === 'virtual' || !validVirtualClock(engine, report)) totals.virtualClockPass++; else totals.pass++; }
      else if (result.status === 1) { if (expectsPrecreatedLoad(engine, report.file)) totals.loadHostFail++; else if (expectsWindowHost(engine, report.file)) totals.windowHostFail++; else if (expectsClassicHost(engine, report.file)) totals.classicHostFail++; else if (report.clock === 'virtual' || !validVirtualClock(engine, report)) totals.virtualClockFail++; else totals.fail++; }
      else if (result.status === 2) totals.timeoutSubtests++;
      else if (result.status === 3) totals.notRunSubtests++;
      else if (result.status === 4) totals.preconditionSkipped++;
      else totals.unknownSubtests++;
    }
  }
  return totals;
}

function trackedResource(root, name, revision = WPT_REVISION) {
  const path = realpathSync(resolve(root, name));
  if (!path.startsWith(root + sep)) throw new Error('resource outside WPT root');
  const key = relative(root, path).split(sep).join('/');
  execFileSync('git', ['-C', root, 'ls-files', '--error-unmatch', '--', key], { stdio: 'ignore' });
  const expected = execFileSync('git', ['-C', root, 'rev-parse', '--verify', `${revision}:${key}`], { encoding:'utf8' }).trim();
  const bytes = readFileSync(path);
  const actual = createHash('sha1').update(`blob ${bytes.length}\0`).update(bytes).digest('hex');
  if (actual !== expected) throw new Error(`WPT resource differs from pinned revision: ${key}`);
  return [key, createHash('sha256').update(bytes).digest('hex')];
}
export function isReviewedAsync(row, engine, bytes) {
  const blob = createHash('sha1').update(`blob ${bytes.length}\0`).update(bytes).digest('hex');
  if (engine === 'chrome' && Object.hasOwn(WORKER_EXTRA_ASYNC_BLOBS, row.source) && row.url === `/${row.source.replace(/\.js$/, '.worker.html')}` && WORKER_EXTRA_ASYNC_BLOBS[row.source] === blob) return true;
  if (engine === 'chrome' && ['dom/abort/AbortSignal.any.js','dom/abort/timeout.any.js','dom/events/AddEventListenerOptions-passive.any.js'].includes(row.source) && row.url === `/${row.source.replace(/\.js$/, '.worker.html')}` && REVIEWED_ASYNC_BLOBS[row.source] === blob) return true;
  if (engine === 'chrome' && OBSERVABLE_ASYNC_CASES.includes(row.source) && row.url === `/${row.source.replace(/\.js$/, '.worker.html')}` && REVIEWED_ASYNC_BLOBS[row.source] === blob) return true;
  return (['chrome', 'browserEnv'].includes(engine) || (engine === 'npm' && (HOST_ABORT_ASYNC.includes(row.source) || NPM_OBSERVER_ASYNC.includes(row.source) || (row.source === PASSIVE_SOURCE && blob === PASSIVE_BLOB) || OBSERVABLE_ASYNC_CASES.includes(row.source)))) && row.url === `/${row.source.replace(/\.js$/, '.html')}` && REVIEWED_ASYNC_BLOBS[row.source] === blob;
}
export function isReviewedSynchronousEvent(row, bytes) {
  return row.url === `/${row.source}` && reviewedEventSource(row.source, bytes.toString('utf8'));
}
export function unsupportedServerFeatures(source, hasHeaders) {
  return /\.(?:https|h2|sub)\./i.test(source) || hasHeaders;
}
export function hasTrackedServerHeaders(row, trackedFiles) {
  const variant = row.url.slice(1).split(/[?#]/, 1)[0];
  const dirs = row.source.split('/').slice(0, -1);
  const inherited = dirs.map((_, i) => `${dirs.slice(0, i + 1).join('/')}/__dir__.headers`);
  return [row.source + '.headers', variant + '.headers', '__dir__.headers', ...inherited].some(path => trackedFiles.has(path));
}
function resourcesFor(root, row, engine, hasTrackedHeaders, revision = WPT_REVISION) {
  if (unsupportedServerFeatures(row.source, hasTrackedHeaders)) throw new UnsupportedCapability('WPT server origin, substitution or header behavior is unavailable');
  const bytes = readFileSync(resolve(root, row.source));
  let exactAbort = false, exactAbortWorker = false;
  if (row.source === ABORT_SOURCE && ['browserEnv', 'chrome', 'npm'].includes(engine) && row.url === `/${ABORT_SOURCE.replace(/\.js$/, '.html')}`) {
    try { abortPlan(root, row.source, row.url); exactAbort = true; }
    catch (error) { if (error instanceof UnsupportedGeneratedTest) throw new UnsupportedCapability(error.message); throw error; }
  }
  if (row.source === ABORT_SOURCE && engine === 'chrome' && row.url === `/${ABORT_SOURCE.replace(/\.js$/, '.worker.html')}`) {
    try { abortPlan(root, row.source, `/${ABORT_SOURCE.replace(/\.js$/, '.html')}`); exactAbortWorker = true; }
    catch (error) { if (error instanceof UnsupportedGeneratedTest) throw new UnsupportedCapability(error.message); throw error; }
  }
  const authored = bytes.toString('utf8');
  const preflightSource = (inertImageSource(row.source, bytes) || (row.url === `/${row.source}` && removedImageSource(row.source, bytes))) ? authored.replace(/<img\b[^>]*>/gi, '') : authored;
  const chromeNodeAsync = ['chrome','browserEnv'].includes(engine) && chromeAsyncNode(row.source, row.url, authored);
  if (chromeNodeAsync && !['/resources/testharness.js','/resources/testharnessreport.js'].every(path => validChromeAsyncHelper(path, readFileSync(resolve(root, '.' + path))))) throw new UnsupportedCapability('reviewed observer async helper changed');
  let exactFrame = false;
  if (Object.hasOwn(FRAME_BLOBS, row.source) && ['browserEnv','chrome'].includes(engine)) {
    try { framePlan(root, row.source, row.url); exactFrame = true; }
    catch (error) { if (error instanceof UnsupportedGeneratedTest) throw new UnsupportedCapability(error.message); throw error; }
  }
  let checkedSource = exactFrame ? preflightSource.replace(/<\/?iframe\b[^>]*>/gi, '') : preflightSource;
  // Four reviewed images in this exact fixture have no src or srcset.
  // Do not admit any other image-bearing source through this exception.
  if (row.source === 'dom/nodes/ParentNode-querySelector-attribute-change.html' && row.url === `/${row.source}` && gitBlobHash(authored) === '7008e38298412f493291e288a7414fc5b466b66a') {
    checkedSource = checkedSource.replace(/<img\b[^>]*>/gi, '');
  }
  if(isNext50Event(row.source,row.url,bytes))checkedSource=next50EventPreflightSource(row.source,row.url,bytes);
  if(isNext50BlankFrame(row.source,row.url,bytes))checkedSource=checkedSource.replace(/<\/?iframe\b[^>]*>/gi,'').replace(/\bcreateElement\((['\"])iframe\1\)/g,'createElement("span")');
  if(isNext50ResourceFrame(row.source,row.url,bytes))checkedSource=checkedSource.replace(/<\/?iframe\b[^>]*>/gi,'').replace(/\bcreateElement\((['\"])iframe\1\)/g,'createElement("span")');
  checkedSource = preflightNext50Core(row, authored, checkedSource);
  checkedSource = preflightNext50Range(row, authored, checkedSource);
  checkedSource = preflightOpaqueOffset(row, authored, checkedSource);
  checkedSource = preflightInertXmlBase(row, engine, authored, checkedSource);
  const danger = unsupportedCapability(checkedSource, { allowAsync: isNext50ResourceFrame(row.source,row.url,bytes) || isScriptTreeSource(row.source,row.url,bytes) || isNext50BlankFrame(row.source,row.url,bytes) || isNext50Event(row.source,row.url,bytes) || isObserverNext50(row.source,row.url,bytes) || chromeNodeAsync || ((['chrome','browserEnv','npm'].includes(engine) && row.source===HISTORICAL_MUTATION || ['chrome','browserEnv','npm'].includes(engine) && row.source===TAKE_RECORDS) && isObserverAuthored(row.source,row.url,bytes)) || exactAbort || isReviewedAsync(row, engine, bytes) || isReviewedSynchronousEvent(row, bytes) });
  if (danger) throw new UnsupportedCapability(danger);
  const [name, hash] = trackedResource(root, row.source, revision);
  const resources = { [name]: hash };
  if (/\.(?:any|window)\.js$/.test(row.source)) {
    for (const item of ['resources/testharness.js', 'resources/testharnessreport.js']) {
      const [key, value] = trackedResource(root, item, revision); resources[key] = value;
    }
    const source = readFileSync(resolve(root, row.source), 'utf8');
    for (const match of source.matchAll(/^\/\/\s*META:\s*script\s*=\s*(.*?)\s*$/gm)) {
      const src = match[1];
      if (/^(?:[a-z]+:|\/\/)/i.test(src) || /[?#]/.test(src)) throw new Error('unsupported META resource URL');
      const item = src.startsWith('/') ? src.slice(1) : join(dirname(row.source), src);
      const [key, value] = trackedResource(root, item, revision);
      const danger = unsupportedCapability(readFileSync(resolve(root, key), 'utf8'), { allowAsync: (exactAbort || exactAbortWorker) && key === ABORT_HELPER });
      if (danger) throw new UnsupportedCapability(`helper: ${danger}`);
      resources[key] = value;
    }
  } else if (/\.(?:html?|xml|xhtml|xht|svg)$/.test(row.source)) {
    let source = readFileSync(resolve(root, row.source), 'utf8');
    const svgScriptBlobs={
      'dom/nodes/Element-childElementCount-dynamic-add-svg.svg':'d149f1ea3f157845126cc7b9a67fa28518996b11',
      'dom/nodes/Element-childElementCount-dynamic-remove-svg.svg':'bf99de65aa96d827e77ad0f89ffd1cecaa9ebfca',
      'dom/nodes/Element-firstElementChild-namespace-svg.svg':'d42c08777c895d4fee24d7dd5b1ce0251f8c97f4',
    };
    if (Object.hasOwn(svgScriptBlobs,row.source) && gitBlobHash(authored) === svgScriptBlobs[row.source])
      source = source.replace(/(<\/?)(h:script)(?=[\s/>])/g, '$1script');
    for (const [, attrs] of source.matchAll(/<script\b([^>]*?)(?:\/\s*>|>[\s\S]*?<\/script\s*>)/gi)) {
      const match = /\bsrc\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))/i.exec(attrs);
      if (!match) continue;
      const src = match[1] ?? match[2] ?? match[3];
      if (/^(?:[a-z]+:|\/\/)/i.test(src) || /[?#]/.test(src)) throw new Error('unsupported script resource URL');
      const item = src.startsWith('/') ? src.slice(1) : join(dirname(row.source), src);
      const [key, value] = trackedResource(root, item, revision);
      if (!key.startsWith('resources/testharness')) {
        const helperSource = readFileSync(resolve(root, key), 'utf8');
        const danger = (isReviewedHelper(row.source, authored, key, helperSource, row.url) || isObserverNext50Helper(row.source,row.url,bytes,key,Buffer.from(helperSource)) || isNext50ResourceFrameHelper(row.source,row.url,bytes,key,Buffer.from(helperSource)) || isNext50BlankFrameHelper(row.source,row.url,bytes,key,Buffer.from(helperSource)) || isNext50EventHelper(row.source,row.url,bytes,key,Buffer.from(helperSource)) || (['browserEnv','chrome','npm'].includes(engine) && isObserverHelper(row.source,row.url,bytes,key,Buffer.from(helperSource)))) ? null : unsupportedCapability(helperSource, { allowAsync: exactAbort && key === ABORT_HELPER });
        if (danger) throw new UnsupportedCapability(`helper: ${danger}`);
      }
      resources[key] = value;
    }
  }
  if(isNext50ResourceFrame(row.source,row.url,bytes)){for(const path of NEXT50_RESOURCE_FRAME_CLOSURES[row.source]){const [key,value]=trackedResource(root,path,revision);resources[key]=value;}if(!validNext50ResourceFrameResources(row.source,resources))throw new UnsupportedCapability('resource frame closure mismatch');}
  if(isScriptTreeSource(row.source,row.url,bytes)&&!scriptTreeResources(row.source,resources))throw new UnsupportedCapability('script tree resource closure mismatch');
  if(isNext50BlankFrame(row.source,row.url,bytes)&&!validNext50BlankFrameResources(row.source,resources))throw new UnsupportedCapability('blank frame resource closure mismatch');
  if(isNext50Event(row.source,row.url,bytes)&&!validNext50EventResources(row.source,resources))throw new UnsupportedCapability('event resource closure mismatch');
  return resources;
}

export function preflightResource(root, row, engine, trackedFiles, revision = WPT_REVISION) {
  try {
    const resources = resourcesFor(root, row, engine, hasTrackedServerHeaders(row, trackedFiles), revision);
    const resourceManifest=engine==='chrome'?reviewMissingImageResource(root,row.source,row.url,resources):null;
    return { status: 'ready', resources, ...(resourceManifest?{resourceManifest}: {}) };
  } catch (error) {
    return { status: error instanceof UnsupportedCapability ? 'unsupported' : 'error', reason: error.message };
  }
}

async function cli(args) {
  const get = key => { const i = args.indexOf(key); return i < 0 ? null : args[i + 1]; };
  if (!args.includes('--execute')) throw new Error('Pass --execute to run the battery. Use battery-plan.mjs to list variants without running.');
  const rootArg = get('--wpt'), engine = get('--engine');
  if (args.includes('--dom-conformance') && (!get('--dom-conformance') || get('--dom-conformance').startsWith('--'))) throw Error('dom conformance requires a value');
  if (args.filter(value=>value==='--chrome-version').length>1) throw Error('Chrome version may be selected only once');
  if (args.includes('--chrome-version') && (!get('--chrome-version') || get('--chrome-version').startsWith('--'))) throw Error('Chrome version requires a value');
  const domProfile = conformanceProfile(get('--dom-conformance') ?? undefined,get('--chrome-version') ?? undefined);
  const domConformance = domProfile.id;
  if (!['npm','browserEnv'].includes(engine) && (args.includes('--dom-conformance') || args.includes('--chrome-version'))) throw Error('dom conformance applies to npm and browserEnv only');
  if (!rootArg || !['npm', 'chrome', 'browserEnv', 'native'].includes(engine)) throw new Error('Usage: battery-run.mjs --execute --wpt PATH --engine npm|chrome|browserEnv|native [--chrome PATH --playwright PATH --probe PATH --document-probe PATH --classic-probe PATH --native-probe PATH]');
  const root = realpathSync(rootArg);
  const local = fileURLToPath(new URL('.', import.meta.url));
  const files = loadOfficialManifest(join(local, 'official-dom-manifest.json'), root);
  const dirty = execFileSync('git', ['-C', root, 'status', '--porcelain', '--untracked-files=no'], { encoding: 'utf8' });
  if (dirty) throw new Error('WPT checkout has tracked changes');
  const cohorts = await readCohorts(join(local, 'cohorts'));
  const trackedFiles = new Set(files.map(file => file.path));
  const scope = get('--scope') ?? 'dom';
  if (!['dom', 'domxpath', 'css/selectors'].includes(scope)) throw new Error('unsupported suite scope');
  let variants = plan(files, cohorts).filter(row => row.source.startsWith(scope + '/'));
    const only = get('--only');
  const selectionPath = get('--common-selection');
  const frozenPath = get('--frozen-selection');
  if (args.includes('--frozen-selection') && (!frozenPath || frozenPath.startsWith('--'))) throw new Error('frozen selection requires a path');
  if (frozenPath && !selectionPath) throw new Error('frozen selection requires --common-selection');
  const frozenSubset=args.includes('--frozen-subset');
  if(frozenSubset&&!frozenPath)throw Error('--frozen-subset requires --frozen-selection');
  if (selectionPath && (scope !== 'dom' || only || engine === 'native')) throw new Error('common selection requires DOM WPT and cannot be combined with --only or native core');
  if (only) { variants = variants.filter(row => row.url === only); if (!variants.length) throw new Error('variant not in the official manifest'); }
  const tools = {};
  for (const [key, flag] of [['chrome','--chrome'],['playwright','--playwright'],['probe','--probe'],['documentProbe','--document-probe'],['nativeProbe','--native-probe'],['asyncProbe','--async-probe'],['classicProbe','--classic-probe']]) {
    const val = get(flag); if (val) tools[key] = realpathSync(val);
  }
  if (engine === 'browserEnv' && !tools.probe) throw new Error('browserEnv requires --probe');
  if (engine === 'chrome') {
    if (!tools.chrome || !tools.playwright) throw new Error('Chrome requires --chrome and --playwright');
    const hash = createHash('sha256').update(readFileSync(tools.chrome)).digest('hex');
    if (hash !== '61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97') throw new Error('Chrome executable does not match pin');
  }
  const binaryHashes = Object.fromEntries(['chrome','probe','documentProbe','nativeProbe','asyncProbe','classicProbe'].filter(key => tools[key]).map(key => [key, createHash('sha256').update(readFileSync(tools[key])).digest('hex')]));
  const repo = resolve(local, '../..');
  const status = execFileSync('git', ['-C', repo, 'status', '--porcelain', '--untracked-files=all'], { encoding: 'utf8' });
  const diff = execFileSync('git', ['-C', repo, 'diff', '--binary', 'HEAD'], { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 });
  const addons = addonHashes(repo);
  const sourceState = { dirty: Boolean(status), status, trackedDiffSha256: createHash('sha256').update(diff).digest('hex'), addons, note: 'Untracked content and binary-to-source identity are not proven by these hashes.' };
  const implementation = execFileSync('git', ['-C', repo, 'rev-parse', 'HEAD'], { encoding: 'utf8' }).trim();
  const claimPath=get('--build-provenance');
  if(args.includes('--build-provenance') && (!claimPath || claimPath.startsWith('--'))) throw Error('build provenance requires a path');
  const buildClaim=claimPath ? validateBuildClaim(JSON.parse(readFileSync(claimPath,'utf8')),implementation,sourceState.trackedDiffSha256) : undefined;
  if (engine === 'native') {
    if (args.includes('--journal') || args.includes('--build-provenance')) throw Error('journal and build provenance apply to WPT hosts only');
    if (!tools.nativeProbe) throw new Error('native requires --native-probe');
    const native = spawnSync(tools.nativeProbe, args.includes('--native-self-test') ? ['--self-test'] : [], { encoding: 'utf8', timeout: 30000, maxBuffer: 8 * 1024 * 1024 });
    if (native.error) throw new Error(native.error.message);
    const data = JSON.parse(native.stdout);
    if (!Array.isArray(data.cases) || typeof data.failed !== 'number' || (native.status !== 0 && data.failed === 0)) throw new Error('invalid native probe result');
    console.log(JSON.stringify({ kind: 'Rust native core probes; no WPT execution', revision: WPT_REVISION, scope, implementation, sourceState, binaryHashes, native: data,
      wpt: { unsupported: variants.length, testharnessVariants: variants.filter(row => row.type === 'testharness').length, reason: 'native core has no WPT JavaScript host', variants: variants.map(row => ({source: row.source, url: row.url, type: row.type, outcome: 'unsupported'})) } }, null, 2));
    if (data.failed) process.exitCode = 1;
    return;
  }
  let nodesDocuments = [];
  const nodeDoc = join(local, 'nodes-document-worker.mjs');
  if (existsSync(nodeDoc)) {
    const module = await import(new URL('./nodes-document-worker.mjs', import.meta.url));
    nodesDocuments = module.DOCUMENT_CASES ?? module.NODE_DOCUMENT_CASES ?? [];
  }
  let selectionEvidence;
  if (selectionPath) {
    const bytes = readFileSync(selectionPath), selection = JSON.parse(bytes.toString('utf8'));
    const available = {chrome:'configured',playwright:'configured',probe:'configured',documentProbe:'configured',asyncProbe:'configured',classicProbe:'configured'};
    variants = selectCommonPlan(selection, variants, (row, host) => {
      const route = dispatch(row, host, available, nodesDocuments);
      return route && existsSync(join(local, route.script)) ? route : null;
    }, {revision:WPT_REVISION, implementation, trackedDiffSha256:sourceState.trackedDiffSha256});
    if (frozenPath){const frozen=JSON.parse(readFileSync(frozenPath,'utf8'));if(frozenSubset)variants=selectFrozenSubset(frozen,variants,WPT_REVISION);validateFrozenSelection(frozen,variants,WPT_REVISION);}
    selectionEvidence = {sha256:selectedListDigest(variants), planSha256:createHash('sha256').update(bytes).digest('hex'), variants:variants.length};
  }
  const journalPath=get('--journal');
  if(args.includes('--journal') && (!journalPath || journalPath.startsWith('--'))) throw Error('journal requires a path');
  const journal=journalPath ? createJournal(journalPath,{revision:WPT_REVISION,scope,engine,domConformance:engine === 'chrome' ? null : domConformance,implementation,sourceState,binaryHashes,...(buildClaim?{buildClaim}:{}),...(selectionEvidence?{selection:selectionEvidence}:{}),variants:variants.map(row=>({source:row.source,url:row.url,type:row.type}))}) : null;
  const reports = [];
  const save=report=>recordReport(reports,journal,report);
  for (const row of variants) {
    const worker = dispatch(row, engine, tools, nodesDocuments);
    if (!worker || !existsSync(join(local, worker.script))) {
      save({ file: row.source, variant: row.url, type: row.type, outcome: 'unsupported', reason: row.type !== 'testharness' ? 'WPT test type has no adapter' : 'fixture or required adapter is not reviewed/available', results: [] });
      continue;
    }
    let resources;
    try { resources = resourcesFor(root, row, engine, hasTrackedServerHeaders(row, trackedFiles)); }
    catch (error) { save(error instanceof UnsupportedCapability ? { file: row.source, variant: row.url, type: row.type, outcome: 'unsupported', reason: error.message, results: [] } : { file: row.source, variant: row.url, type: row.type, outcome: 'harness-error', error: error.message, results: [] }); continue; }
    const enforceResources = workerRequiresResources(worker.script, row);
    const expectedArg = enforceResources ? [JSON.stringify(resources)] : [];
    const run = await runWorker(join(local, worker.script), [root, ...worker.args, ...expectedArg], {timeout:workerBudget(worker,row),env:{[CONFORMANCE_ENV]:engine === 'chrome' ? undefined : domConformance,[CHROME_VERSION_ENV]:undefined}});
    let report;
    try {
      if (run.error || run.status !== 0) throw new Error(run.error?.message || run.stderr || `exit ${run.status}`);
      const result = JSON.parse(run.stdout);
      if(engine==='npm'&&result.windowHost?.cleanup==='terminal-process-disposal')result.execution={...run.execution,status:run.status,signal:run.signal,errorCode:run.error?.code??null};
      if (engine === 'browserEnv' && Object.hasOwn(FRAME_BLOBS, row.source) && result.outcome !== 'unsupported' && result.outcome !== 'timeout' && !validFrameModeEvidence(result.frameHost, framePlan(root, row.source, row.url),domConformance)) throw new Error('missing or invalid staged-frame evidence');
      if(!['unsupported','timeout'].includes(result.outcome)){
        const evidence={...result,file:row.source};
        const missingProof=!validNext50ResourceFrameHost(engine,evidence,domConformance)?'resource frame':!validScriptTreeHost(engine,evidence)?'script execution':!validNext50EventHost(engine,evidence)?'event host':!validNext50BlankFrameHost(engine,evidence,domConformance)?'blank frame realm':null;
        if(missingProof){result.outcome='harness-error';result.reason??='missing or invalid '+missingProof+' proof';result.originalComplete??=result.complete;result.complete=null;}
      }
      report=prepareBatteryReport(result, engine, row, resources, enforceResources);
    } catch (error) {
      report={ file: row.source, variant: row.url, type: row.type, resources, outcome: run.error?.code === 'ETIMEDOUT' ? 'timeout' : 'harness-error', error: error.message, results: [], workerOutput:{stdout:run.stdout,stderr:run.stderr} };
    }
    if (['npm','browserEnv'].includes(engine) && report.outcome === 'complete' && !validModeEvidence(run.execution, engine, domConformance)) {
      report.outcome = 'harness-error';
      report.reason = 'missing or conflicting runtime conformance control';
    }
    const adaptation=provisionalHost(engine,worker);
    if(adaptation)report.provisionalHost=adaptation;
    report.domConformance = engine === 'chrome' ? null : domConformance;
    report.execution = {...run.execution,status:run.status,signal:run.signal,errorCode:run.error?.code ?? null};
    save(report);
  }
  const finalCommit=execFileSync('git',['-C',repo,'rev-parse','HEAD'],{encoding:'utf8'}).trim();
  const finalDiff=createHash('sha256').update(execFileSync('git',['-C',repo,'diff','--binary','HEAD'],{maxBuffer:64*1024*1024})).digest('hex');
  if(finalCommit!==implementation || finalDiff!==sourceState.trackedDiffSha256) {journal?.close();throw Error('implementation changed during battery');}
  const finalBinaries=Object.fromEntries(['chrome','probe','documentProbe','nativeProbe','asyncProbe','classicProbe'].filter(key=>tools[key]).map(key=>[key,createHash('sha256').update(readFileSync(tools[key])).digest('hex')]));
  if(JSON.stringify(addonHashes(repo))!==JSON.stringify(addons) || JSON.stringify(finalBinaries)!==JSON.stringify(binaryHashes)) {journal?.close();throw Error('binary changed during battery');}
  const totals = summarizeBatteryReports(variants, reports, engine);
  journal?.finish(totals);
  console.log(JSON.stringify({ sourceState, kind: 'WPT variant battery', revision: WPT_REVISION, scope, engine, domConformance:engine === 'chrome' ? null : domConformance,
    implementation, node: process.version,
    binaryHashes, ...(buildClaim ? {buildClaim} : {}), ...(selectionEvidence ? {selection:selectionEvidence} : {}), binaryNote: 'Build source identity must be verified separately.', totalsNote: 'Pass/fail totals exclude virtual-clock, split-Window, classic-host and precreated-load outcomes, which remain provisional.', totals, reports }, null, 2));
  if (totals.harnessError || totals.timeout || totals.incompleteVariants) process.exitCode = 2;
}
if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) await cli(process.argv.slice(2));
