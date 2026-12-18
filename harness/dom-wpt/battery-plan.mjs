import {OWNED_GLOBAL_SOURCES} from './npm-owned-global-host.mjs';
import {NODE_SAME_REALM_SOURCES} from './node-same-realm-program.mjs';
import {SAME_REALM_COLLECTION_SOURCES} from './npm-collection-same-realm.mjs';
import {SAME_REALM_TREEWALKER_SOURCES} from './npm-treewalker-same-realm.mjs';
import {SAME_REALM_TOKENLIST_SOURCES} from './npm-tokenlist-same-realm.mjs';
import {expectsAuthoredVm} from './npm-authored-host.mjs';
import { SAME_REALM_OBSERVABLE_SOURCES } from './npm-observable-same-realm.mjs';
import { ABORT_PROOF_SOURCES } from './abort-listener-proof.mjs';
import { SAME_REALM_EVENT_SOURCES } from './npm-event-same-realm.mjs';
import { FORM_DATA_HOST_SOURCE } from './form-data-host-proof.mjs';
import {titleFor} from './generated-title-proof.mjs';
import {CREATEDOC_GENERATION_SOURCE} from './createdocument-generation-proof.mjs';
import {DOCTYPE_GENERATION_SOURCE} from './doctype-generation-proof.mjs';
import {FEATURE_GENERATION_SOURCE} from './feature-generation-proof.mjs';
import {COLLECTION_ITERABLE_SOURCE} from './collection-iteration-proof.mjs';
import {TOKENLIST_ITERATION_SOURCE} from './tokenlist-iteration-proof.mjs';
import {OBSERVABLE_MAP_SOURCE} from './observable-map-guard.mjs';
import {OBSERVABLE_PASSIVE_SOURCE} from './observable-passive-guard.mjs';
import { NODELIST_ITERABLE_SOURCE } from './nodelist-iteration-proof.mjs';
import { expectsRangeLoad } from './range-load-evidence.mjs';
import { XML_CLONE_SOURCE } from './cohorts/npm-xml-clone.mjs';
import { SIGNAL_GUARD_SOURCE } from './signal-listener-guard.mjs';
import { THIS_SOURCE } from './npm-listener-this-guard.mjs';

import { CAPTURE_SOURCE } from './capture-listener-guard.mjs';
import { CANCEL_SOURCE } from './cancel-bubble-guard.mjs';
import { PRESTOP_SOURCES } from './prestopped-sentinel.mjs';
import { CONSTRUCTIBLE_SOURCE } from './constructible-listener-guard.mjs';
import { LEGACY_ACTIVATION_SOURCE } from './legacy-activation-sentinel.mjs';
import { EVENT_CTOR_SOURCE, REMOVED_IMAGE_SOURCE, WHEEL_HANDLER_SOURCE, CUSTOM_EVENT_SOURCE, LISTENER_THIS_SOURCE, SRC_ELEMENT_EVIDENCE_SOURCE } from './cohorts/npm-window-events.mjs';
import { expectsClassicHost } from './cohorts/range-classic.mjs';
import { INIT_GUARD_SOURCES } from './cohorts/init-event-sentinel.mjs';
import { DOMCONTENT_SOURCE } from './cohorts/events-synchronous-async.mjs';
import { INTERFACE_OBJECTS } from './cohorts/interface-objects.mjs';
import { isShadowQuery } from './range-shadow-query.mjs';
import { existsSync, readdirSync, realpathSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { pathToFileURL, fileURLToPath } from 'node:url';
import { join, resolve } from 'node:path';
import { COHORT } from './cohort.mjs';
import { dispatch } from './dispatch.mjs';
import { loadOfficialManifest, WPT_REVISION } from './official-manifest.mjs';
import { createHash } from 'node:crypto';
import { WINDOW_PATH_SOURCE } from './window-path-guard.mjs';
import { NPM_TAGNAME } from './cohorts/npm-tagname.mjs';
import { TOUCH_SOURCE } from './cohorts/npm-window-events.mjs';
import { WINDOW_ERROR_SOURCE } from './window-error-guard.mjs';
import { CLASSLIST_SOURCE } from './classlist-observer-proof.mjs';
import { DETACHED_SOURCE } from './detached-activation-guard.mjs';
import { preflightResource } from './battery-run.mjs';

const ENGINES = ['npm', 'browserEnv', 'chrome'];
// Known host adaptations remain provisional even when resource preflight passes.
export function provisionalHost(engine, route) {
  if(route?.script==='next50-resource-frame-worker.mjs')return engine==='npm'?'node-main-realm-resource-frames':engine==='browserEnv'?'virtual-clock-resource-frames':null;
  if(route?.script==='next50-script-tree-worker.mjs')return 'document-scoped-inline-execution';
  if(route?.script==='observer-next50-worker.mjs')return engine==='npm'?'node-main-realm-observer':engine==='browserEnv'?'virtual-clock-observer':null;
  if(route?.script==='next50-event-worker.mjs')return engine==='npm'?'node-main-realm-events':engine==='browserEnv'?'virtual-clock-events':null;
  if(route?.script==='next50-blank-frame-worker.mjs')return engine==='npm'?'node-main-realm-vm-blank-frames':engine==='browserEnv'?'virtual-clock-blank-frame-lifecycle':null;
  if(engine==='npm'&&route?.script==='npm-owned-global-worker.mjs'&&Object.hasOwn(OWNED_GLOBAL_SOURCES,route.args?.[0]))return 'owned-node-global-provisional';
  if(engine==='npm' && Object.hasOwn(NODE_SAME_REALM_SOURCES,route?.args?.[0]))return 'node-main-realm-node-scripts';
  if(engine==='npm' && Object.hasOwn(SAME_REALM_COLLECTION_SOURCES,route?.args?.[0]))return 'node-main-realm-collections';
  if(engine==='npm' && Object.hasOwn(SAME_REALM_TREEWALKER_SOURCES,route?.args?.[0])) return 'node-main-realm-treewalker';
  if(expectsAuthoredVm(engine,route?.args?.[0]))return 'npm-authored-split-vm-topology';
  if(engine==='npm' && Object.hasOwn(SAME_REALM_OBSERVABLE_SOURCES,route?.args?.[0])) return 'node-main-realm-observable';
  if (['npm','browserEnv'].includes(engine) && route?.args?.[0] === 'dom/nodes/name-validation.html') return 'suppressed-harness-output';
  if (engine === 'browserEnv' && route?.script === 'browser-env-generated.mjs' && ABORT_PROOF_SOURCES.includes(route.args?.[0])) return 'abort-listener-assertion-proof';
  if (engine==='npm' && Object.hasOwn(SAME_REALM_TOKENLIST_SOURCES,route?.args?.[0])) return 'node-main-realm-guarded-tokenlist';
  if (engine === 'npm' && Object.hasOwn(SAME_REALM_EVENT_SOURCES,route?.args?.[0])) return 'node-main-realm-distinct-window';
  if (engine === 'browserEnv' && route?.args?.[0] === FORM_DATA_HOST_SOURCE) return 'experimental-file-formdata-host';
  if (['npm','browserEnv'].includes(engine) && titleFor(route?.args?.[0])) return 'pinned-generated-title';
  if (['npm','browserEnv'].includes(engine) && route?.args?.[0]===TOKENLIST_ITERATION_SOURCE) return 'guarded-tokenlist-iteration';
  if (['npm','browserEnv'].includes(engine) && route?.args?.[0]===FEATURE_GENERATION_SOURCE) return 'guarded-feature-generation';
  if (['npm','browserEnv'].includes(engine) && route?.args?.[0]===CREATEDOC_GENERATION_SOURCE) return 'guarded-createdocument-generation';
  if (['npm','browserEnv'].includes(engine) && route?.args?.[0]===DOCTYPE_GENERATION_SOURCE) return 'guarded-doctype-generation';
  if (['npm','browserEnv'].includes(engine) && route?.args?.[0]===COLLECTION_ITERABLE_SOURCE) return 'guarded-collection-iteration';
  if (['npm','browserEnv'].includes(engine) && route?.args?.[0]===NODELIST_ITERABLE_SOURCE) return 'guarded-nodelist-iteration';
  if (engine==='npm' && route?.args?.[0]===XML_CLONE_SOURCE) return 'runtime-domparser-split-window';
  if (['npm','browserEnv'].includes(engine) && route?.args?.[0]===CLASSLIST_SOURCE) return 'classlist-observer-proof';
  if (engine==='browserEnv' && route?.args?.[0]===WINDOW_ERROR_SOURCE) return 'nested-window-error-proof';
  if (engine==='browserEnv' && route?.args?.[0]===TOUCH_SOURCE) return 'native-touch-feature';
  if (['npm','browserEnv'].includes(engine) && route?.args?.[0]===NPM_TAGNAME) return 'tagname-domparser-presence';
  if (['npm','browserEnv'].includes(engine) && route?.args?.[0]===SIGNAL_GUARD_SOURCE) return 'signal-listener-guard';
  if (['npm','browserEnv'].includes(engine) && route?.args?.[0]===WINDOW_PATH_SOURCE) return 'window-foo-assertion';
  if (engine==='npm' && route?.args?.[0]===THIS_SOURCE) return 'listener-this-assertion-probe';

  if (['npm','browserEnv'].includes(engine) && route?.args?.[0]===CAPTURE_SOURCE) return 'capture-listener-guard';
  if (route && expectsRangeLoad(engine,route.args?.[0])) return 'synthetic-range-load';
  if (['npm','browserEnv'].includes(engine) && route?.args?.[0]===OBSERVABLE_MAP_SOURCE) return 'observable-map-guard';
  if (['npm','browserEnv'].includes(engine) && route?.args?.[0]===OBSERVABLE_PASSIVE_SOURCE) return 'observable-passive-guard';
  if (['npm','browserEnv'].includes(engine) && route?.args?.[0]===DETACHED_SOURCE) return 'attached-input-activation';
  if (['npm','browserEnv'].includes(engine) && route?.args?.[0]===CANCEL_SOURCE) return 'cancel-bubble-guard';
  if (['npm','browserEnv'].includes(engine) && PRESTOP_SOURCES.includes(route?.args?.[0])) return 'unstopped-foo-path';
  if (['npm','browserEnv'].includes(engine) && route?.args?.[0]===CONSTRUCTIBLE_SOURCE) return 'constructible-listener-guard';
  if (engine === 'browserEnv' && INIT_GUARD_SOURCES.includes(route?.args?.[0])) return 'init-event-assertion-probe';
  if (['npm','browserEnv'].includes(engine) && route?.args?.[0] === LEGACY_ACTIVATION_SOURCE) return 'legacy-activation-sentinel';
  if (engine === 'browserEnv' && route?.args?.[0] === LISTENER_THIS_SOURCE) return 'listener-assertion-probe';
  if (engine === 'browserEnv' && route?.args?.[0] === CUSTOM_EVENT_SOURCE) return 'custom-event-sentinel';
  if (engine === 'browserEnv' && route?.args?.[0] === WHEEL_HANDLER_SOURCE) return 'inline-handler-sentinel';
  if (['npm','browserEnv'].includes(engine) && route?.args?.[0] === SRC_ELEMENT_EVIDENCE_SOURCE) return 'src-element-assertion-probe';
  if (['npm','browserEnv'].includes(engine) && route?.args?.[0] === REMOVED_IMAGE_SOURCE) return 'inert-image-document';
  if (['npm','browserEnv'].includes(engine) && route?.args?.[0] === EVENT_CTOR_SOURCE) return 'generated-title';
  if (engine === 'npm' && ['node-host-abort','touch-feature','signal-listener','handle-lookup','observer-host'].includes(route?.provisional)) return 'split-window';
  if (engine === 'npm' && route?.script === 'npm-xml-worker.mjs') return 'split-window';
  if (engine === 'npm' && route?.script === 'npm-window-event-worker.mjs') return 'split-window';
  if (route && expectsClassicHost(engine, route.args?.[0])) return 'preparsed-classic-document';
  if (engine === 'npm' && route?.script === 'npm-classic-worker.mjs') return 'preparsed-classic-document';
  if (engine === 'npm' && route?.script === 'observable-async-npm.mjs') return 'virtual-clock';
  if (engine==='npm' && route?.script==='nodes-generated-worker.mjs') return 'node-vm-generated-window';
  if (engine !== 'browserEnv' || !route) return null;
  if (route.script === 'events-synchronous-async-worker.mjs' && route.args?.[0] === DOMCONTENT_SOURCE) return 'synthetic-dom-content-loaded';
  if (route.script === 'events-document-worker.mjs' && route.args?.[0] === INTERFACE_OBJECTS) return 'precreated-load-event';
  if (route.script === 'frame-realm-document.mjs') return 'staged-frame';
  if (route.script === 'range-shadow-native-worker.mjs') return 'preparsed-classic-document';
  if (route.script === 'ranges-classic-worker.mjs') return 'preparsed-classic-document';
  if (route.script === 'observer-authored-async-worker.mjs' || route.script === 'browser-env-async.mjs' || route.script === 'abort-any-window.mjs') return 'virtual-clock';
  return null;
}

// Common DOM variants are selected by exact source and URL across all hosts.
// Resource preflight does not prove adapter admission or execution.
export function commonSelection(rows, routeFor, preflightResults = null) {
  const checks = preflightResults && new Map(preflightResults.map(item => [`${item.engine}\0${item.source}\0${item.variant}`, item]));
  return rows.filter(row => row.type === 'testharness' && row.source.startsWith('dom/')).flatMap(row => {
    const routes = Object.fromEntries(ENGINES.map(engine => [engine, row.support[engine] === 'reviewed' ? routeFor(row, engine) : null]));
    if (ENGINES.some(engine => !routes[engine])) return [];
    const provisional = Object.fromEntries(ENGINES.map(engine => [engine, provisionalHost(engine, routes[engine])]));
    const preflight = checks && Object.fromEntries(ENGINES.map(engine => [engine, checks.get(`${engine}\0${row.source}\0${row.url}`)?.status ?? 'not-checked']));
    return [{source:row.source, url:row.url, provisional, ...(checks ? {preflight} : {})}];
  });
}

export function collectApprovals(cohorts) {
  const sources = new Map(), precise = new Map();
  function record(map, key, support) {
    const prior = map.get(key) ?? {};
    for (const engine of ENGINES) {
      if (!['reviewed', 'unreviewed', 'unsupported'].includes(support?.[engine])) throw new Error(`invalid ${engine} support for ${key}`);
      if (support[engine] === 'unreviewed') continue;
      const yes = support[engine] === 'reviewed';
      prior[engine] = prior[engine] === undefined ? yes : prior[engine] && yes;
    }
    map.set(key, prior);
  }
  for (const path of COHORT) record(sources, path, { npm:'reviewed', browserEnv:'reviewed', chrome:'reviewed' });
  for (const row of cohorts) {
    if (typeof row.path !== 'string' || !row.support || typeof row.reason !== 'string') throw new Error('invalid cohort record');
    record(sources, row.path, row.support);
    for (const variant of row.variants ?? []) {
      if (typeof variant.url !== 'string' || typeof variant.reason !== 'string') throw new Error('invalid cohort variant');
      record(precise, `${row.path}\0${variant.url}`, variant.support);
    }
  }
  return { sources, precise };
}
export function isReviewed(approvals, source, url, engine) {
  const specific = approvals.precise.get(`${source}\0${url}`);
  if (specific?.[engine] !== undefined) return specific[engine];
  return Boolean(approvals.sources.get(source)?.[engine]);
}
export function plan(files, cohorts) {
  const approvals = collectApprovals(cohorts);
  const variants = [];
  for (const file of files) for (const variant of file.variants) {
    const standardUrl = variant.url === `/${file.path}`;
    // Generated window wrapper paths may be dispatched once a matching worker
    // is integrated. Worker, service worker, query and fragment variants stay
    // unsupported until their host behavior is modeled.
    const generatedWindow = /\.(?:any|window)\.js$/.test(file.path) &&
      variant.url === `/${file.path.replace(/\.js$/, '.html')}`;
    const generatedWorker = /\.any\.js$/.test(file.path) &&
      variant.url === `/${file.path.replace(/\.js$/, '.worker.html')}`;
    const supportedFormat = file.type === 'testharness' && (standardUrl || generatedWindow || generatedWorker || isShadowQuery(file.path, variant.url));
    const support = {};
    for (const engine of ENGINES) {
      // A source-level Window review never grants worker support.
      const reviewed = generatedWorker ? approvals.precise.get(`${file.path}\0${variant.url}`)?.[engine] === true : isReviewed(approvals, file.path, variant.url, engine);
      support[engine] = supportedFormat && reviewed ? 'reviewed' : 'unsupported';
    }
    variants.push({ source: file.path, type: file.type, url: variant.url, metadata: variant.metadata, support });
  }
  return variants;
}

export async function readCohorts(directory) {
  let names;
  try { names = readdirSync(directory).filter(x => x.endsWith('.mjs') && !x.endsWith('.test.mjs')).sort(); }
  catch (error) { if (error.code === 'ENOENT') return []; throw error; }
  const cases = [];
  for (const name of names) {
    const module = await import(pathToFileURL(join(directory, name)).href);
    if (!Array.isArray(module.CASES)) throw new Error(`cohort missing CASES: ${name}`);
    cases.push(...module.CASES);
    if (module.CROSS_SPEC_CASES !== undefined) {
      if (!Array.isArray(module.CROSS_SPEC_CASES)) throw new Error(`invalid CROSS_SPEC_CASES: ${name}`);
      cases.push(...module.CROSS_SPEC_CASES);
    }
  }
  return cases;
}

async function cli(args) {
  const index = args.indexOf('--wpt');
  if (index < 0 || !args[index + 1]) throw new Error('Usage: node harness/dom-wpt/battery-plan.mjs --wpt /path/to/wpt [--full]');
  const local = fileURLToPath(new URL('.', import.meta.url));
  const repo = resolve(local, '../..');
  const identity = () => ({
    implementation:execFileSync('git', ['-C', repo, 'rev-parse', 'HEAD'], {encoding:'utf8'}).trim(),
    trackedDiffSha256:createHash('sha256').update(execFileSync('git', ['-C', repo, 'diff', '--binary', 'HEAD'], {maxBuffer:64*1024*1024})).digest('hex')
  });
  const initialIdentity = identity();
  const root = realpathSync(args[index + 1]);
  const path = fileURLToPath(new URL('./official-dom-manifest.json', import.meta.url));
  const files = loadOfficialManifest(path, root);
  const variants = plan(files, await readCohorts(fileURLToPath(new URL('./cohorts', import.meta.url))));
  const preflight = args.includes('--preflight');
  if (preflight && execFileSync('git', ['-C', root, 'status', '--porcelain', '--untracked-files=no'], { encoding:'utf8' }).trim()) throw new Error('WPT checkout has tracked changes');
  const trackedFiles = new Set(files.map(file => file.path));
  const runPreflight = preflight ? preflightResource : null;
  const preflightResults = [];
  const counts = {};
  const nodeDocPath = join(local, 'nodes-document-worker.mjs');
  let nodeDocs = [];
  if (existsSync(nodeDocPath)) {
    const nodeDoc = await import(pathToFileURL(nodeDocPath).href);
    nodeDocs = nodeDoc.NODE_DOCUMENT_CASES ?? nodeDoc.DOCUMENT_CASES ?? [];
  }
  const availableTools = { chrome:'configured', playwright:'configured', probe:'configured', documentProbe:'configured', asyncProbe:'configured', classicProbe:'configured' };
  for (const suite of ['dom', 'domxpath', 'css/selectors']) {
    const rows = variants.filter(row => row.source.startsWith(`${suite}/`));
    const testharness = rows.filter(row => row.type === 'testharness');
    counts[suite] = { variants: rows.length, testharness: testharness.length };
    for (const engine of ENGINES) {
      const reviewed = testharness.filter(row => row.support[engine] === 'reviewed');
      const routed = reviewed.filter(row => { const route = dispatch(row, engine, availableTools, nodeDocs); return route && existsSync(join(local, route.script)); });
      counts[suite][engine] = { reviewed: reviewed.length, routeAvailable: routed.length, unsupported: testharness.length - reviewed.length };
      if (runPreflight) {
        const results = routed.map(row => ({ source:row.source, variant:row.url, engine, provisional:provisionalHost(engine, dispatch(row, engine, availableTools, nodeDocs)), ...runPreflight(root, row, engine, trackedFiles) }));
        preflightResults.push(...results);
        counts[suite][engine].preflight = { ready:results.filter(x => x.status === 'ready').length, readyProvisional:results.filter(x => x.status === 'ready' && x.provisional).length, readyNoKnownAdaptation:results.filter(x => x.status === 'ready' && !x.provisional).length, unsupported:results.filter(x => x.status === 'unsupported').length, error:results.filter(x => x.status === 'error').length };
      }
    }
  }
  const common = commonSelection(variants, (row, engine) => {
    const route = dispatch(row, engine, availableTools, nodeDocs);
    return route && existsSync(join(local, route.script)) ? route : null;
  }, preflight ? preflightResults : null);
  const knownProvisional = row => Object.values(row.provisional).some(Boolean);
  counts.dom.common = { reviewedRouted:common.length, provisional:common.filter(knownProvisional).length, noKnownAdaptation:common.filter(row => !knownProvisional(row)).length };
  if (preflight) {
    const ready = common.filter(row => ENGINES.every(engine => row.preflight[engine] === 'ready'));
    counts.dom.common.preflight = {ready:ready.length, provisional:ready.filter(knownProvisional).length, noKnownAdaptation:ready.filter(row => !knownProvisional(row)).length};
  }
  const { implementation, trackedDiffSha256 } = identity();
  if (implementation !== initialIdentity.implementation || trackedDiffSha256 !== initialIdentity.trackedDiffSha256) throw new Error('Implementation changed during planning');
  console.log(JSON.stringify({ revision:WPT_REVISION, implementation, trackedDiffSha256, preflight, kind: 'WPT execution plan; no tests executed', note: preflight ? 'Resource preflight checks tracked resources and known host limitations; adapter-specific admission, configured binaries and execution are not proven. No-known-adaptation is not a trusted execution or parity count.' : 'routeAvailable assumes configured binaries and does not guarantee preflight or execution.', counts, ...(args.includes('--full') ? { variants, commonVariants:common, ...(preflight ? { preflightResults } : {}) } : {}) }, null, 2));
}
if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) await cli(process.argv.slice(2));
