import {createHash} from 'node:crypto';

// A route control proves only that one injected assertion reached the reporter.
// It never certifies the fixture or its host semantics.
const SHA256 = /^[a-f0-9]{64}$/;
function sameMap(actual, expected) {
  if (!actual || typeof actual !== 'object' || Array.isArray(actual) ||
      !expected || typeof expected !== 'object' || Array.isArray(expected)) return false;
  const keys = Object.keys(expected).sort();
  return keys.length > 0 && keys.length === Object.keys(actual).length &&
    keys.every(key => SHA256.test(expected[key]) && actual[key] === expected[key]);
}
function sameRoute(a, b) {
  return a && b && typeof b.script === 'string' && Array.isArray(b.args) &&
    a.script === b.script && JSON.stringify(a.args) === JSON.stringify(b.args);
}

// `observed` is measured by the caller; this function checks its binding but does
// not attest that the caller measured honestly or that the manifest is trusted.
export function validateRouteControl({ manifestBytes, manifestSha256, host, variant, observed, baseline, fault, sentinel }) {
  if (!(typeof manifestBytes === 'string' || Buffer.isBuffer(manifestBytes)) ||
      !SHA256.test(manifestSha256 ?? '') || createHash('sha256').update(manifestBytes).digest('hex') !== manifestSha256 ||
      !['npm','browserEnv','chrome'].includes(host) || typeof variant !== 'string' ||
      !sentinel || typeof sentinel.name !== 'string' || !sentinel.name ||
      typeof sentinel.message !== 'string' || !sentinel.message) return null;
  let manifest; try { manifest=JSON.parse(manifestBytes); } catch { return null; }
  if (!manifest || typeof manifest !== 'object' || Array.isArray(manifest) || manifest.schema !== 1 || manifest.kind !== 'source-pinned host inventory; not certification' ||
      !Array.isArray(manifest.variants) || !manifest.variants.length ||
      manifest.selection?.count !== manifest.variants.length || !SHA256.test(manifest.selection?.sha256 ?? '') ||
      !manifest.identity || !/^[a-f0-9]{40}$/.test(manifest.identity.implementation ?? '') ||
      !/^[a-f0-9]{40}$/.test(manifest.identity.sourceTree ?? '') ||
      !/^[a-f0-9]{40}$/.test(manifest.identity.wptRevision ?? '') ||
      !SHA256.test(manifest.identity.trackedDiffSha256 ?? '') ||
      !observed || JSON.stringify(observed.identity) !== JSON.stringify(manifest.identity)) return null;
  const matches=manifest.variants.filter(row => row?.url === variant);
  if (matches.length !== 1) return null;
  const entry=matches[0], route=entry.hosts?.[host];
  if (typeof entry.source !== 'string' || !entry.source || !route?.resources?.[entry.source]) return null;
  if (route?.status !== 'unproven' || route.preflight !== 'ready' ||
      !SHA256.test(route.workerSha256 ?? '') || route.workerSha256 !== observed.workerSha256 ||
      !sameRoute(observed.route, route.route) || !sameMap(observed.resources, route.resources)) return null;
  const artifacts=manifest.artifacts;
  if (!artifacts || typeof artifacts !== 'object' || Array.isArray(artifacts)) return null;
  const hashes={};
  for(const [name,record] of Object.entries(artifacts)) {
    if (!record || record.sourceProvenance !== 'unverified' || !SHA256.test(record.sha256 ?? '')) return null;
    hashes[name]=record.sha256;
  }
  if (!sameMap(observed.artifactSha256,hashes)) return null;
  for (const report of [baseline, fault]) {
    // These worker schemas omit outcome on ordinary completion.
    if (!report || report.file !== entry.source || report.outcome && report.outcome !== 'complete' ||
        report.complete?.status !== 0 || !Array.isArray(report.results) ||
        !sameMap(report.resources, route.resources)) return null;
  }
  const rows=baseline.results;
  if (!rows.length || new Set(rows.map(row => row?.name)).size !== rows.length || rows.some(row =>
      typeof row?.name !== 'string' || (row.status !== 0 && row.status !== 1) || row.name === sentinel.name)) return null;
  const witnesses=fault.results.filter(row => row?.name === sentinel.name);
  if (witnesses.length !== 1 || witnesses[0].status !== 1 || witnesses[0].message !== sentinel.message) return null;
  const original=fault.results.filter(row => row?.name !== sentinel.name);
  if (JSON.stringify(original) !== JSON.stringify(rows)) return null;
  return {manifestSha256, file:entry.source, variant, host, sentinel:sentinel.name, certification:'unproven'};
}
