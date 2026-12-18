import {validNativeAssertionEvidence} from './native-assertion-scope.mjs';
import { validChromeDelivery } from './chrome-delivery.mjs';
import { NODELIST_PROOF_MODEL } from './nodelist-iteration-proof.mjs';
import { validShadowQueryEvidence } from './range-shadow-query.mjs';
import { sameSelectedReports } from './common-selection.mjs';
import { expectsPrecreatedLoad, validPrecreatedLoad, loadProvisionalOutcome } from './cohorts/interface-objects.mjs';
import { expectsWindowHost, validWindowHost } from './cohorts/npm-window-events.mjs';
// Describe the plan's uncovered variants; this is not an execution report.
import { existsSync, readFileSync, realpathSync, writeFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { plan, readCohorts } from './battery-plan.mjs';
import { dispatch } from './dispatch.mjs';
import { loadOfficialManifest, WPT_REVISION } from './official-manifest.mjs';
import { batteryOutcome, preflightResource } from './battery-run.mjs';
import { frameRequirements, validFrameEvidence } from './frame-realm-document.mjs';
import { expectsClassicHost, validClassicEvidence } from './cohorts/range-classic.mjs';
import { validVirtualClock } from './virtual-clock-evidence.mjs';

const engines = ['browserEnv', 'npm', 'chrome'];
const CHROME_158_SHA256 = '61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97';
export const assumedTools = Object.freeze({ chrome:'configured', playwright:'configured', probe:'configured', documentProbe:'configured', asyncProbe:'configured', classicProbe:'configured' });
export function uncoveredReport(rows, cohorts, routeAvailable) {
  const records = [];
  for (const row of rows.filter(row => row.source.startsWith('dom/'))) {
    for (const engine of engines) {
      const reviewed = row.support[engine] === 'reviewed';
      const route = reviewed ? routeAvailable(row, engine) : false;
      if (route === true || route?.status === 'ready') continue;
      const reasons = [];
      for (const cohort of cohorts.filter(item => item.path === row.source)) {
        if (cohort.support[engine] !== 'reviewed') reasons.push(cohort.reason);
        for (const variant of cohort.variants ?? []) {
          if (variant.url === row.url && variant.support[engine] !== 'reviewed') reasons.push(variant.reason);
        }
      }
      if (route && typeof route === 'object' && route.reason) reasons.push(route.reason);
      const category = row.type !== 'testharness' ? 'unsupported-test-type' : route?.status === 'unsupported' ? 'preflight-unsupported' : route?.status === 'error' ? 'preflight-error' : reviewed ? 'reviewed-no-route' : 'unsupported-or-unreviewed';
      const fallback = /\.(?:worker|sharedworker|serviceworker)\.html(?:[?#]|$)/.test(row.url) ? 'Worker realm or exact variant has no approved route.' : /[?#]/.test(row.url) ? 'Query or fragment variant has no approved route.' : 'Source or exact variant has not been approved for this engine.';
      records.push({ engine, source:row.source, variant:row.url, type:row.type, metadata:row.metadata,
        category, reasons:[...new Set(reasons)].sort(),
        note: category === 'unsupported-test-type' ? 'No adapter for this WPT test type.' : category === 'preflight-unsupported' || category === 'preflight-error' ? 'Resource or host preflight did not pass.' : reviewed ? 'Reviewed source has no available adapter route.' : fallback });
    }
  }
  return { schema:1, revision:WPT_REVISION, scope:'dom', kind:'uncovered WPT plan; not execution results',
    note:'Resource preflight is checked with configured binaries assumed. Adapter-specific admission and actual execution are not proven, so this list is not a complete runtime unsupported report. Reasons reflect source reviews and known host limitations.', records };
}
// Fold in actual battery outcomes when all three reports are available. Missing
// rows stay explicitly unrun; a complete WPT file may still contain failures.
export function applyRuntimeReports(report, rows, batteries, expectedResources) {
  const expected = rows.filter(row => row.source.startsWith('dom/'));
  const keys = new Map(expected.map(row => [`${row.source}\0${row.url}`, row]));
  if (keys.size !== expected.length) throw new Error('duplicate plan variant');
  if (!sameSelectedReports(batteries.npm, batteries.chrome) || !sameSelectedReports(batteries.browserEnv, batteries.chrome)) throw new Error('common WPT selection mismatch');
  const byEngine = {}, evidence = {};
  let implementation, trackedDiff;
  for (const engine of engines) {
    const battery = batteries[engine];
    if (!battery || battery.engine !== engine || battery.scope !== 'dom' || battery.revision !== WPT_REVISION || !Array.isArray(battery.reports) || typeof battery.implementation !== 'string' || !battery.sourceState || !battery.binaryHashes) throw new Error(`invalid ${engine} battery`);
    if (engine === 'chrome' && battery.binaryHashes.chrome !== CHROME_158_SHA256) throw new Error('Chrome control does not match pinned binary');
    if (implementation !== undefined && implementation !== battery.implementation) throw new Error('engine reports use different implementations');
    implementation = battery.implementation;
    const diff = battery.sourceState.trackedDiffSha256;
    if (typeof diff !== 'string' || !/^[a-f0-9]{64}$/.test(diff)) throw new Error('missing tracked source hash');
    if (trackedDiff !== undefined && trackedDiff !== diff) throw new Error('engine reports use different tracked source changes');
    trackedDiff = diff;
    const seen = new Map();
    for (const item of battery.reports) {
      const key = `${item.file}\0${item.variant}`;
      if (!keys.has(key) || seen.has(key) || item.type !== keys.get(key).type) throw new Error(`unexpected or duplicate ${engine} battery variant`);
      if (!['complete', 'unsupported', 'harness-error', 'timeout', 'incomplete'].includes(item.outcome)) throw new Error(`invalid ${engine} outcome`);
      seen.set(key, item);
    }
    byEngine[engine] = seen;
    evidence[engine] = { implementation:battery.implementation, sourceState:battery.sourceState, binaryHashes:battery.binaryHashes };
  }
  function valid(engine, key, item) {
    if (engine === 'chrome' && !validChromeDelivery(item)) return false;
    if (item && !validNativeAssertionEvidence(engine,item)) return false;
    if (item && !validShadowQueryEvidence(engine,item)) return false;
    if (item && !validPrecreatedLoad(engine, item)) return false;
    if (item && !validWindowHost(engine, item)) return false;
    if (item && !validVirtualClock(engine, item)) return false;
    if (!item || item.outcome !== 'complete' || batteryOutcome(item) !== 'complete') return false;
    if (expectsClassicHost(engine, item.file) && !validClassicEvidence(item.classicHost, item.file, engine)) return false;
    const frame = engine === 'browserEnv' ? frameRequirements(item.file) : null;
    if (frame && !validFrameEvidence(item.frameHost, frame)) return false;
    const wanted = expectedResources.get(`${engine}\0${key}`);
    if (!wanted || !item.resources) return false;
    const actualKeys = Object.keys(item.resources).sort(), wantedKeys = Object.keys(wanted).sort();
    if (!wantedKeys.includes(keys.get(key).source) || !wantedKeys.includes('resources/testharness.js') || JSON.stringify(actualKeys) !== JSON.stringify(wantedKeys)) return false;
    if (wantedKeys.some(name => item.resources[name] !== wanted[name])) return false;
    const names = item.results.map(result => result.name);
    return names.every(name => typeof name === 'string') && new Set(names).size === names.length;
  }
  const records = [];
  for (const engine of engines) for (const [key, row] of keys) {
    const item = byEngine[engine].get(key), control = byEngine.chrome.get(key);
    let complete = valid(engine, key, item) && valid('chrome', key, control);
    if (complete) {
      const names = item.results.map(result => result.name).sort();
      const chromeNames = control.results.map(result => result.name).sort();
      complete = JSON.stringify(names) === JSON.stringify(chromeNames);
    }
    const precreatedLoad = expectsPrecreatedLoad(engine, row.source);
    const splitWindow = expectsWindowHost(engine, row.source);
    const classic = expectsClassicHost(engine, row.source);
    const staged = engine === 'browserEnv' && (item?.frameHost?.frames?.some(frame => frame.replaced) || item?.frameHost?.namedGlobals?.length);
    const virtual = engine !== 'chrome' && item?.clock === 'virtual';
    if (complete && !staged && !classic && !virtual && !splitWindow && !precreatedLoad) continue;
    const outcome = precreatedLoad && complete ? loadProvisionalOutcome(item) : splitWindow && complete ? 'window-host-needs-confirmation' : classic && complete ? 'classic-host-needs-confirmation' : staged && complete ? 'staged-frame-needs-confirmation' : virtual && complete ? 'virtual-clock-needs-confirmation' : item ? (item.outcome === 'complete' ? 'unverified' : item.outcome || 'invalid') : 'not-run';
    records.push({ engine, source:row.source, variant:row.url, type:row.type, metadata:row.metadata,
      category:`runtime-${outcome}`, loadHost:item?.loadHost ?? null, windowHost:item?.windowHost ?? null, frameHost:item?.frameHost ?? null, classicHost:item?.classicHost ?? null, clock:item?.clock ?? null, resources:item?.resources ?? {}, chromeDelivery:item?.chromeDelivery ?? null, reasons:[precreatedLoad && complete ? 'Synthetic lifecycle event requires confirmation in a browser host.' : splitWindow && complete ? (item?.windowHost?.source === 'exact-inline-and-helpers' ? 'The original fixture and helpers use the real Node realm with a separate Window; browser confirmation is required.' : item?.windowHost?.tokenListProof?.model === 'guarded-tokenlist-count-and-captured-assertion-v1' ? 'The fixture uses the real Node realm with a separate Window, guarded iteration and suppressed reporter output; browser confirmation is required.' : item?.windowHost?.model === 'guarded-tokenlist-count-and-captured-assertion-v1' ? 'The fixture iteration is guarded and reporter output is suppressed; confirmation is required.' : item?.windowHost?.model === NODELIST_PROOF_MODEL ? 'The fixture loop is guarded and reporter output is suppressed; confirmation is required.' : item?.windowHost?.model === 'src-element-assertion-probe' ? 'A separate listener assertion probe requires browser confirmation.' : item?.windowHost?.model === 'listener-assertion-probe' ? 'Listener assertion reporting uses a separate synthetic probe.' : item?.windowHost?.model === 'custom-event-sentinel' ? 'The synthetic CustomEvent assertion check requires browser confirmation.' : item?.windowHost?.model === 'inline-handler-sentinel' ? 'The inline handler sentinel requires browser confirmation.' : item?.windowHost?.model === 'inert-image-document' ? 'The probe does not load the image; browser behavior requires confirmation.' : item?.windowHost?.model === 'generated-title' ? 'Generated title and error realm require confirmation.' : 'Separate VM global and real Window require confirmation.') : classic && complete ? 'Preparsed document and suppressed harness output require confirmation.' : staged && complete ? 'Staged frame replacement or named-global shim requires confirmation.' : virtual && complete ? 'Virtual timer and task behavior requires confirmation in a browser host.' : item?.reason || item?.error || 'No verified complete result with pinned resources and matching Chrome subtests.'],
      note:'The actual battery did not verify coverage for this exact variant and engine.' });
  }
  report.kind = 'uncovered WPT variants from actual battery reports';
  report.note = 'A complete file with pinned resources and the exact Chrome subtest identities counts as covered even when it contains failures. Missing, unsupported, timed-out, incomplete, staged, unverified and harness-error files remain uncovered. Untracked source content and binary-to-source identity are not proven by these hashes.';
  report.records = records;
  report.runtimeEvidence = evidence;
  return report;
}
export function markdownReport(report) {
  const counts = Object.fromEntries(engines.map(engine => [engine, report.records.filter(row => row.engine === engine).length]));
  const lines = ['# Uncovered DOM WPT variants', '', `Pinned WPT revision: \`${report.revision}\`.`, '',
    report.runtimeEvidence ? 'This inventory uses the supplied battery reports. Coverage requires pinned resources and exact Chrome subtest identities; a covered file can still contain failures.' : 'This is a plan, not a test result. The JSON file records each engine, exact variant, category, and review reasons. Resource preflight is checked, but adapter admission, binaries and execution are not proven. Runtime unsupported cases can be missing.', '',
    `Uncovered engine-variant records: browser-env ${counts.browserEnv}, npm ${counts.npm}, Chrome ${counts.chrome}.`, '',
    ...(report.issue ? [`Tracking issue: [${report.issue}](${report.issue}).`, ''] : []),
    '| Engine | Variant | Type | Category | Reason |', '| --- | --- | --- | --- | --- |'];
  for (const row of report.records) {
    const reason = [row.note, ...row.reasons].join(' ').replaceAll('|', '\\|').replaceAll('\n', ' ');
    lines.push(`| ${row.engine} | \`${row.variant.replaceAll('|', '\\|')}\` | ${row.type} | ${row.category} | ${reason} |`);
  }
  return lines.join('\n') + '\n';
}
async function main(args) {
  const value = flag => { const index = args.indexOf(flag); return index < 0 ? null : args[index + 1]; };
  const rootArg = value('--wpt'), json = value('--json'), markdown = value('--markdown');
  if (!rootArg || !json || !markdown) throw new Error('Usage: uncovered-report.mjs --wpt PATH --json PATH --markdown PATH');
  const local = fileURLToPath(new URL('.', import.meta.url));
  const cohorts = await readCohorts(join(local, 'cohorts'));
  const files = loadOfficialManifest(join(local, 'official-dom-manifest.json'), realpathSync(rootArg));
  const nodeDoc = await import('./nodes-document-worker.mjs');
  if (execFileSync('git', ['-C', realpathSync(rootArg), 'status', '--porcelain', '--untracked-files=no'], { encoding:'utf8' }).trim()) throw new Error('WPT checkout has tracked changes');
  const trackedFiles = new Set(files.map(file => file.path));
  const rows = plan(files, cohorts);
  const expectedResources = new Map();
  const report = uncoveredReport(rows, cohorts, (row, engine) => {
    const route = dispatch(row, engine, assumedTools, nodeDoc.NODE_DOCUMENT_CASES);
    if (!route || !existsSync(join(local, route.script))) return false;
    const result = preflightResource(realpathSync(rootArg), row, engine, trackedFiles);
    if (result.status === 'ready') expectedResources.set(`${engine}\0${row.source}\0${row.url}`, result.resources);
    return result;
  });
  const reportPaths = { browserEnv:value('--browser-env-report'), npm:value('--npm-report'), chrome:value('--chrome-report') };
  if (Object.values(reportPaths).some(Boolean)) {
    if (Object.values(reportPaths).some(path => !path)) throw new Error('all three engine reports are required');
    const batteries = Object.fromEntries(engines.map(engine => [engine, JSON.parse(readFileSync(reportPaths[engine], 'utf8'))]));
    applyRuntimeReports(report, rows, batteries, expectedResources);
    report.runtimeReportSha256 = Object.fromEntries(engines.map(engine => [engine, createHash('sha256').update(readFileSync(reportPaths[engine])).digest('hex')]));
  }
  const issue = value('--issue-url');
  if (issue && !/^https:\/\/github\.com\/miaskiewicz\/turbo-dom\/issues\/\d+$/.test(issue)) throw new Error('invalid tracking issue URL');
  if (issue) report.issue = issue;
  const repo = realpathSync(join(local, '../..'));
  report.generatorImplementation = execFileSync('git', ['-C', repo, 'rev-parse', 'HEAD'], { encoding:'utf8' }).trim();
  report.generatorSourceStatus = execFileSync('git', ['-C', repo, 'status', '--porcelain', '--untracked-files=all'], { encoding:'utf8' }).trim();
  report.generatorTrackedDiffSha256 = createHash('sha256').update(execFileSync('git', ['-C', repo, 'diff', '--binary', 'HEAD'])).digest('hex');
  writeFileSync(json, JSON.stringify(report, null, 2) + '\n');
  writeFileSync(markdown, markdownReport(report));
}
if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) await main(process.argv.slice(2));
