// Read-only report audit. This does not execute WPT or certify a host.
import { createHash } from 'node:crypto';
import { readFileSync, realpathSync, readdirSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { compareBattery } from './battery-compare.mjs';
import { dispatch } from './dispatch.mjs';
import { provisionalHost } from './battery-plan.mjs';
import { NODE_DOCUMENT_CASES } from './nodes-document-worker.mjs';
import { validateFrozenSelection } from './common-selection.mjs';

export const HOST_FIELDS = ['assertionHost','generatedHost', 'clock', 'windowHost', 'classicHost', 'loadHost', 'frameHost',
  'queryHost', 'observerHost', 'fileHostProof', 'outputSuppressed', 'classicOrigin',
  'classicParserTail', 'contextualFragment'];
const TOOLS = {chrome:'configured', playwright:'configured', probe:'configured',
  documentProbe:'configured', asyncProbe:'configured', classicProbe:'configured'};
const key = row => `${row.file ?? row.source}\0${row.variant ?? row.url}`;
const STANDARD_FIELDS = ['file','variant','type','outcome','complete','resources','results',
  'execution','host','browserVersion','reason', ...HOST_FIELDS];

// Test a single row without claiming to test whole-report selection identity.
function localPair(candidate, chrome, row, control) {
  return [{...candidate, selection:undefined, reports:[row]},
    {...chrome, selection:undefined, reports:[control]}];
}
function observation(candidate, chrome, row, control) {
  const result = compareBattery(...localPair(candidate, chrome, row, control));
  return {variant:result.variants[0], outcomes:[...new Set(result.subtests.map(x => x.outcome))].sort()};
}
function signature(value) { return JSON.stringify(value); }
function count(items) {
  const result = {};
  for (const item of items) result[item] = (result[item] ?? 0) + 1;
  return result;
}

export function auditPair(candidate, chrome, plan) {
  // Keep the full selection/Chrome identity guard before isolated mutations.
  const baseline = compareBattery(candidate, chrome);
  const controls = new Map(chrome.reports.map(row => [key(row), row]));
  const plans = new Map(plan.commonVariants.map(row => [key(row), row]));
  const rows = candidate.reports.map(row => {
    const planned = plans.get(key(row));
    if (!planned) throw new Error(`report outside preflight: ${row.variant}`);
    const control = controls.get(key(row));
    const original = observation(candidate, chrome, row, control);
    const route = dispatch({source:row.file, url:row.variant, type:row.type,
      support:{npm:'reviewed', browserEnv:'reviewed', chrome:'reviewed'}}, candidate.engine, TOOLS, NODE_DOCUMENT_CASES);
    const hostFields = HOST_FIELDS.filter(field => Object.hasOwn(row, field));
    const mutations = [];
    // Missing and malformed evidence differ: validators must reject both.
    for (const field of hostFields) for (const mode of ['remove', 'corrupt']) {
      const mutant = {...row};
      if (mode === 'remove') delete mutant[field];
      else mutant[field] = field === 'clock' ? 'invalid-clock' : null;
      const changed = observation(candidate, chrome, mutant, control);
      mutations.push({field, mode, changed:signature(changed) !== signature(original),
        result:changed.variant.outcome, reason:changed.variant.reason ?? null, outcomes:changed.outcomes,
        lostProvisional:original.outcomes.some(x=>x.endsWith('needs-confirmation')) &&
          changed.outcomes.some(x=>x==='pass' || x==='fail')});
    }
    // These controls target report integrity, not host behavior.
    const integrity = [];
    const resource = {...row, resources:{...row.resources, '__negative_control__':'invalid'}};
    const duplicate = {...row, results:[...row.results, row.results[0]]};
    const incomplete = {...row, complete:{...row.complete, status:2}};
    for (const [name, mutant] of [['resource-mismatch',resource], ['duplicate-subtest',duplicate], ['incomplete-harness',incomplete]]) {
      const changed = observation(candidate, chrome, mutant, control);
      integrity.push({name, result:changed.variant.outcome, reason:changed.variant.reason ?? null,
        independentlyAssessed:original.variant.outcome === 'compared',
        rejected:['uncomparable','excluded'].includes(changed.variant.outcome)});
    }
    return {file:row.file, variant:row.variant, route:route?.script ?? null,
      plannedProvisional:planned.provisional[candidate.engine] ?? null,
      currentProvisional:provisionalHost(candidate.engine, route), hostFields,
      unmappedReportFields:Object.keys(row).filter(field=>!STANDARD_FIELDS.includes(field)),
      baseline:original, mutations, integrity};
  });
  const assessed = rows.filter(row => row.baseline.variant.outcome === 'compared');
  const unchanged = assessed.flatMap(row => row.mutations.filter(x => !x.changed).map(x => ({file:row.file, variant:row.variant, ...x})));
  return {engine:candidate.engine, summary:{variants:rows.length,
    baselineOutcomes:count(baseline.variants.map(row => row.outcome)),
    routes:count(rows.map(row => row.route ?? 'missing')),
    planned:count(rows.map(row => row.plannedProvisional ?? 'no-known-adaptation')),
    current:count(rows.map(row => row.currentProvisional ?? 'no-known-adaptation')),
    hostFields:count(rows.flatMap(row => row.hostFields)),
    independentlyAssessedVariants:assessed.length,
    evidenceMutations:rows.reduce((n,row) => n + row.mutations.length,0),
    assessedEvidenceMutations:assessed.reduce((n,row) => n + row.mutations.length,0),
    unchangedEvidenceMutations:unchanged.length,
    lostProvisionalMutations:assessed.flatMap(row=>row.mutations).filter(row=>row.lostProvisional).length,
    unmappedReportFields:count(rows.flatMap(row=>row.unmappedReportFields)),
    integrityControls:rows.reduce((n,row) => n + row.integrity.length,0),
    integrityEscapes:assessed.flatMap(row => row.integrity).filter(row => !row.rejected).length},
    unchangedEvidenceMutations:unchanged, rows};
}

export function auditArchive(directory) {
  const inputs = {};
  const read = name => {
    const bytes = readFileSync(resolve(directory,name));
    inputs[name] = {sha256:createHash('sha256').update(bytes).digest('hex'), bytes:bytes.length};
    return JSON.parse((name.endsWith('.gz') ? gunzipSync(bytes) : bytes).toString('utf8'));
  };
  const frozen = read('frozen-selection.json'), plan = read('preflight.json.gz');
  const reports = Object.fromEntries(['npm','browserEnv','chrome'].map(engine => [engine, read(`${engine}-report.json.gz`)]));
  for (const report of Object.values(reports)) validateFrozenSelection(frozen,
    report.reports.map(row => ({source:row.file,url:row.variant})), report.revision);
  const engines = ['npm','browserEnv'].map(engine => auditPair(reports[engine], reports.chrome, plan));
  const chromeRows = reports.chrome.reports.map(row => {
    const route = dispatch({source:row.file,url:row.variant,type:row.type,support:{chrome:'reviewed'}}, 'chrome', TOOLS, NODE_DOCUMENT_CASES);
    return {file:row.file,variant:row.variant,route:route?.script ?? null,browserVersion:row.browserVersion,
      hostFields:HOST_FIELDS.filter(field => Object.hasOwn(row,field))};
  });
  const sourceFiles = [];
  const sourceRoot=fileURLToPath(new URL('.',import.meta.url));
  const visit=(directory,prefix='')=>{
    for (const entry of readdirSync(directory,{withFileTypes:true}).sort((a,b)=>a.name.localeCompare(b.name))) {
      const path=resolve(directory,entry.name), name=prefix+entry.name;
      if(entry.isDirectory()) visit(path,name+'/');
      else if(/\.(?:mjs|json)$/.test(entry.name)) sourceFiles.push([name,createHash('sha256').update(readFileSync(path)).digest('hex')]);
    }
  };
  visit(sourceRoot);
  return {kind:'retained-report adapter audit; no WPT executed', inputs,
    auditorSources:{root:'harness/dom-wpt',files:sourceFiles,sha256:createHash('sha256').update(JSON.stringify(sourceFiles)).digest('hex')},
    selection:{variants:frozen.count,sha256:frozen.selectionSha256},
    limits:[
      'Report mutations test comparator guards, not real host behavior. Unchanged evidence is an investigation target, not proof of false adaptation.',
      'Current routing is a source inventory. It does not prove which script produced archived bytes. Configured tools are placeholders.',
      'Pre-existing uncomparable variants cannot establish independent rejection of a mutation. Native browser behavior and source-to-binary identity remain unverified.',
      'Chrome is inventoried as baseline only. No independent Chrome behavioral control or mutation score is claimed.'
    ], chrome:{variants:chromeRows.length,routes:count(chromeRows.map(row=>row.route ?? 'missing')),rows:chromeRows}, engines};
}

if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  if (process.argv.length !== 3) throw new Error('usage: adapter-validation.mjs ARCHIVE_DIRECTORY');
  console.log(JSON.stringify(auditArchive(resolve(process.argv[2])),null,2));
}
