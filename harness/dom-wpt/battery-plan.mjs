import { DOMCONTENT_SOURCE } from './cohorts/events-synchronous-async.mjs';
import { INTERFACE_OBJECTS } from './cohorts/interface-objects.mjs';
import { isShadowQuery } from './range-shadow-query.mjs';
import { existsSync, readdirSync, realpathSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { pathToFileURL, fileURLToPath } from 'node:url';
import { join } from 'node:path';
import { COHORT } from './cohort.mjs';
import { dispatch } from './dispatch.mjs';
import { loadOfficialManifest } from './official-manifest.mjs';
import { preflightResource } from './battery-run.mjs';

const ENGINES = ['npm', 'browserEnv', 'chrome'];
// Known host adaptations remain provisional even when resource preflight passes.
export function provisionalHost(engine, route) {
  if (engine === 'npm' && ['node-host-abort','touch-feature'].includes(route?.provisional)) return 'split-window';
  if (engine === 'npm' && route?.script === 'npm-window-event-worker.mjs') return 'split-window';
  if (engine === 'npm' && route?.script === 'npm-classic-worker.mjs') return 'preparsed-classic-document';
  if (engine === 'npm' && route?.script === 'observable-async-npm.mjs') return 'virtual-clock';
  if (engine !== 'browserEnv' || !route) return null;
  if (route.script === 'events-synchronous-async-worker.mjs' && route.args?.[0] === DOMCONTENT_SOURCE) return 'synthetic-dom-content-loaded';
  if (route.script === 'events-document-worker.mjs' && route.args?.[0] === INTERFACE_OBJECTS) return 'precreated-load-event';
  if (route.script === 'frame-realm-document.mjs') return 'staged-frame';
  if (route.script === 'range-shadow-native-worker.mjs') return 'preparsed-classic-document';
  if (route.script === 'ranges-classic-worker.mjs') return 'preparsed-classic-document';
  if (route.script === 'observer-authored-async-worker.mjs' || route.script === 'browser-env-async.mjs' || route.script === 'abort-any-window.mjs') return 'virtual-clock';
  return null;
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
  const local = fileURLToPath(new URL('.', import.meta.url));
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
  console.log(JSON.stringify({ kind: 'WPT execution plan; no tests executed', note: preflight ? 'Resource preflight checks tracked resources and known host limitations; adapter-specific admission, configured binaries and execution are not proven. No-known-adaptation is not a trusted execution or parity count.' : 'routeAvailable assumes configured binaries and does not guarantee preflight or execution.', counts, ...(args.includes('--full') ? { variants, ...(preflight ? { preflightResults } : {}) } : {}) }, null, 2));
}
if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) await cli(process.argv.slice(2));
