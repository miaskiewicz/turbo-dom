import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync, realpathSync } from 'node:fs';
import { dirname, isAbsolute, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { isDeepStrictEqual } from 'node:util';

const CHROME_VERSION = '158.0.8127.88';
const CHROME_SHA256 = '61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97';
function digest(bytes) { return createHash('sha256').update(bytes).digest('hex'); }
function readWithin(root, path) {
  if (typeof path !== 'string' || isAbsolute(path) || path.split('/').includes('..')) throw new Error('invalid repository path');
  const target = realpathSync(resolve(root, path));
  if (!target.startsWith(root + sep)) throw new Error('path outside repository');
  return readFileSync(target);
}
export function validateDeviations(rootArg, registry) {
  const root = realpathSync(rootArg);
  if (registry.schema !== 1 || !Array.isArray(registry.records)) throw new Error('invalid deviation registry');
  const ids = new Set(), cases = new Set();
  for (const row of registry.records) {
    if (!/^[a-z0-9][a-z0-9-]*$/.test(row.id ?? '') || ids.has(row.id)) throw new Error('missing or duplicate deviation id');
    ids.add(row.id);
    if (!/^https:\/\/(?:dom\.spec\.whatwg\.org|encoding\.spec\.whatwg\.org|html\.spec\.whatwg\.org|www\.w3\.org)\/.*#.+/.test(row.specUrl ?? '')) throw new Error(`${row.id}: expected a specific DOM-related standard URL`);
    const direct = row.test?.kind === 'direct';
    if (direct) {
      if (!/^[a-z0-9][a-z0-9-]*$/.test(row.test.id ?? '') || Object.keys(row.test).sort().join(',') !== 'id,kind') throw new Error(`${row.id}: exact direct-control identity required`);
    } else if (!row.test?.source || !row.test?.variant || !row.test?.subtest || row.test.revision !== 'e4262470e942d456c363f674c6b5eec749845aca' || !/^[0-9a-f]{64}$/.test(row.test.sourceSha256 ?? '')) throw new Error(`${row.id}: exact WPT revision, source hash, variant and subtest required`);
    const testId = JSON.stringify(row.test);
    if (cases.has(testId)) throw new Error(`${row.id}: duplicate test identity`);
    cases.add(testId);
    if (typeof row.rationale !== 'string' || row.rationale.trim().length < 80) throw new Error(`${row.id}: detailed rationale required`);
    if (row.additionalCode !== undefined && !Array.isArray(row.additionalCode)) throw new Error(`${row.id}: additionalCode must be an array`);
    const locations = [row.code, ...(row.additionalCode ?? [])], seenLocations = new Set();
    for (const location of locations) {
      if (!location?.path || !Number.isInteger(location.line) || location.line < 1) throw new Error(`${row.id}: exact code path and line required`);
      const key = `${location.path}:${location.line}`;
      if (seenLocations.has(key)) throw new Error(`${row.id}: duplicate code location`);
      seenLocations.add(key);
      const lines = readWithin(root, location.path).toString('utf8').split('\n');
      if (!lines[location.line - 1]?.includes(`DOM-DEVIATION:${row.id}`)) throw new Error(`${row.id}: code line must contain its deviation marker`);
    }
    if (!row.documentation?.path?.startsWith('docs/')) throw new Error(`${row.id}: dedicated documentation required`);
    const documentation = readWithin(root, row.documentation.path).toString('utf8');
    const identity = direct ? [row.test.id] : [row.test.source, row.test.variant, row.test.subtest];
    if (![row.id, row.specUrl, ...identity, row.oracle?.path].every(value => value && documentation.includes(value))) throw new Error(`${row.id}: documentation must link the exact standard, test and oracle`);
    if (!row.oracle?.path?.startsWith('harness/dom-wpt/oracles/') || !row.oracle?.sha256 || !row.oracle?.controlId) throw new Error(`${row.id}: pinned direct Chrome oracle required`);
    const bytes = readWithin(root, row.oracle.path);
    if (digest(bytes) !== row.oracle.sha256) throw new Error(`${row.id}: oracle hash mismatch`);
    const oracle = JSON.parse(bytes);
    if (oracle.schema !== 1 || oracle.chromeVersion !== CHROME_VERSION || oracle.chromeExecutableSha256 !== CHROME_SHA256 || !Array.isArray(oracle.controls)) throw new Error(`${row.id}: invalid pinned Chrome oracle`);
    if (!oracle.collector?.path || !oracle.collector?.sha256 || digest(readWithin(root, oracle.collector.path)) !== oracle.collector.sha256) throw new Error(`${row.id}: collector hash mismatch`);
    const found = oracle.controls.filter(control => control.id === row.oracle.controlId);
    if (found.length !== 1 || !isDeepStrictEqual(found[0].test, row.test) ||
        !Object.hasOwn(found[0], 'standardExpected') || !Object.hasOwn(found[0], 'chromeObserved') ||
        isDeepStrictEqual(found[0].standardExpected, found[0].chromeObserved)) throw new Error(`${row.id}: direct control must prove this exact test differs from the standard`);
    if (row.candidateProbe !== undefined) {
      if (direct || !row.candidateProbe?.path?.startsWith('harness/dom-wpt/oracles/') ||
          !['text/html', 'application/xhtml+xml'].includes(row.candidateProbe.mode) ||
          !['xml-browser-env-worker.mjs', 'events-document-worker.mjs'].includes(row.candidateProbe.route) ||
          !/^[0-9a-f]{64}$/.test(row.candidateProbe.sha256 ?? '') ||
          digest(readWithin(root, row.candidateProbe.path)) !== row.candidateProbe.sha256) {
        throw new Error(`${row.id}: invalid candidate behavior probe`);
      }
      const evidence = row.candidateProbe.wptEvidence;
      if (!evidence?.startsWith('harness/dom-wpt/oracles/') ||
          !/^[0-9a-f]{64}$/.test(row.candidateProbe.wptEvidenceSha256 ?? '')) throw new Error(`${row.id}: pinned WPT signatures required`);
      const bytes = readWithin(root, evidence);
      if (digest(bytes) !== row.candidateProbe.wptEvidenceSha256) throw new Error(`${row.id}: WPT signature hash mismatch`);
      const signatures = JSON.parse(bytes);
      const matches = signatures.controls?.filter(control => control.id === row.id) ?? [];
      if (signatures.schema !== 1 || signatures.revision !== row.test.revision || signatures.candidateEngine !== 'browserEnv' ||
          !/^[0-9a-f]{40}$/.test(signatures.candidateImplementation ?? '') ||
          ![signatures.candidateDocumentProbeSha256, signatures.candidateReportSha256, signatures.chromeReportSha256].every(value => /^[0-9a-f]{64}$/.test(value ?? '')) ||
          signatures.chromeVersion !== CHROME_VERSION || signatures.chromeExecutableSha256 !== CHROME_SHA256 ||
          signatures.extractor?.path !== 'harness/dom-wpt/extract-deviation-signatures.mjs' ||
          digest(readWithin(root, signatures.extractor.path)) !== signatures.extractor.sha256 ||
          matches.length !== 1 || !isDeepStrictEqual(matches[0].test, row.test) ||
          matches[0].resources?.[row.test.source] !== row.test.sourceSha256 ||
          !Object.values(matches[0].resources ?? {}).every(value => /^[0-9a-f]{64}$/.test(value)) ||
          typeof matches[0].candidateMessage !== 'string' || !matches[0].candidateMessage ||
          typeof matches[0].chromeMessage !== 'string' || !matches[0].chromeMessage) throw new Error(`${row.id}: invalid WPT signature evidence`);
    }
  }
  return registry.records.length;
}
// A marker in tracked production code cannot be left out of the registry.
// This cannot detect an undocumented deviation that has no marker at all.
export function validateCodeMarkers(root, registry) {
  let output;
  try { output = execFileSync('git', ['-C', root, 'grep', '-n', '-I', '-e', 'DOM-DEVIATION:', '--', 'src', 'crates'], { encoding: 'utf8' }); }
  catch (error) { if (error.status === 1) return; throw error; }
  const records = new Map(registry.records.map(row => [row.id, row]));
  for (const line of output.split('\n').filter(Boolean)) {
    const match = /^(.*?):(\d+):.*?DOM-DEVIATION:([a-z0-9][a-z0-9-]*)/.exec(line);
    if (!match) throw new Error('unparseable DOM deviation marker');
    const row = records.get(match[3]);
    const locations = row ? [row.code, ...(row.additionalCode ?? [])] : [];
    if (!locations.some(location => location?.path === match[1] && location?.line === Number(match[2]))) throw new Error(`unregistered DOM deviation marker: ${match[3]}`);
  }
}
function cli(args) {
  const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
  const path = args[0] ?? 'harness/dom-wpt/deviations.json';
  const registry = JSON.parse(readWithin(root, path));
  const count = validateDeviations(root, registry);
  validateCodeMarkers(root, registry);
  console.log(`Validated ${count} explicit DOM standard deviations`);
}
if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) cli(process.argv.slice(2));
