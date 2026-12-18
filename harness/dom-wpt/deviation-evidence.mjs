import { createHash } from 'node:crypto';
import { execFileSync, spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { isDeepStrictEqual } from 'node:util';
import { validateCodeMarkers, validateDeviations } from './deviations.mjs';
import { dispatch } from './dispatch.mjs';
import { NODE_DOCUMENT_CASES } from './nodes-document-worker.mjs';

const verified = new WeakMap();
const EMPTY_DIFF = 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855';
const sha = bytes => createHash('sha256').update(bytes).digest('hex');

export function pinnedHistoricalSourceMatches(bytes, signature, candidate, binarySha256, location, id, historical) {
  if (!Buffer.isBuffer(bytes) || sha(bytes) !== signature.candidateReportSha256 ||
      candidate.implementation !== signature.candidateImplementation || binarySha256 !== signature.candidateDocumentProbeSha256 ||
      !historical.split('\n')[location.line - 1]?.includes(`DOM-DEVIATION:${id}`)) return false;
  try { return isDeepStrictEqual(JSON.parse(bytes.toString('utf8')), candidate); } catch { return false; }
}

// Runs only checked-in, hash-pinned controls. The build claim is supplied by the
// caller; a matching binary hash does not independently prove its source.
export function collectDeviationEvidence(rootArg, registry, candidate, probePath, candidateBytes) {
  const root = realpathSync(rootArg);
  validateDeviations(root, registry);
  validateCodeMarkers(root, registry);
  if (candidate.engine !== 'browserEnv' || candidate.scope !== 'dom' || !/^[0-9a-f]{40}$/.test(candidate.implementation ?? '') ||
      candidate.sourceState?.dirty !== false || candidate.sourceState?.trackedDiffSha256 !== EMPTY_DIFF ||
      candidate.buildClaim?.sourceCommit !== candidate.implementation ||
      candidate.buildClaim?.trackedDiffSha256 !== EMPTY_DIFF) throw new Error('unverified candidate source claim');
  const executable = realpathSync(probePath);
  const binarySha256 = sha(readFileSync(executable));
  if (binarySha256 !== candidate.binaryHashes?.documentProbe) throw new Error('candidate probe hash mismatch');
  const records = [];
  const dir = mkdtempSync(join(tmpdir(), 'dom-deviation-control-'));
  try {
    for (const row of registry.records) {
      if (!row.candidateProbe || row.test?.kind === 'direct') continue;
      const route = dispatch({ source:row.test.source, url:row.test.variant, support:{browserEnv:'reviewed'} }, 'browserEnv',
        { probe:'probe', documentProbe:'document', asyncProbe:'async', classicProbe:'classic' }, NODE_DOCUMENT_CASES);
      if (route?.script !== row.candidateProbe.route || !route.args.includes('document')) continue;
      const signature = JSON.parse(readFileSync(resolve(root, row.candidateProbe.wptEvidence), 'utf8'));
      const code = [row.code, ...(row.additionalCode ?? [])].filter(location => location.path.startsWith('crates/turbo-dom-browser-env/'));
      if (!code.length) continue;
      let same = true;
      for (const location of code) {
        try {
          const previous = execFileSync('git', ['-C', root, 'show', `${candidate.implementation}:${location.path}`], { maxBuffer: 8 * 1024 * 1024 });
          if (!previous.equals(readFileSync(resolve(root, location.path))) &&
              !pinnedHistoricalSourceMatches(candidateBytes, signature, candidate, binarySha256, location, row.id, previous.toString('utf8'))) same = false;
        } catch { same = false; }
      }
      if (!same) continue;
      const fixture = join(dir, row.candidateProbe.mode === 'text/html' ? 'fixture.html' : 'fixture.xhtml');
      writeFileSync(fixture, row.candidateProbe.mode === 'text/html' ? '<!doctype html><html><body></body></html>' : '<html xmlns="http://www.w3.org/1999/xhtml"><body/></html>');
      const args = [resolve(root, row.candidateProbe.path), fixture];
      if (row.candidateProbe.mode !== 'text/html') args.push(row.candidateProbe.mode);
      const run = spawnSync(executable, args, { encoding: 'utf8', timeout: 15000, maxBuffer: 1024 * 1024 });
      if (run.error || run.status !== 0) continue;
      try {
        const observed = JSON.parse(run.stdout);
        const oracle = JSON.parse(readFileSync(resolve(root, row.oracle.path), 'utf8'));
        const control = oracle.controls.find(entry => entry.id === row.oracle.controlId);
        const wpt = signature.controls.find(entry => entry.id === row.id);
        if (control && isDeepStrictEqual(observed, control.chromeObserved)) {
          records.push({ ...structuredClone(row), candidateObserved: observed,
            chromeObserved: control.chromeObserved, standardExpected: control.standardExpected, binarySha256, wpt });
        }
      } catch { /* No usable control. */ }
    }
  } finally { rmSync(dir, { recursive: true, force: true }); }
  const ticket = Object.freeze({ binarySha256, controls: records.length,
    note: 'Direct behavior ran on the report-matched probe; source-to-binary identity is caller-supplied.' });
  verified.set(ticket, { candidate, digest: sha(Buffer.from(JSON.stringify(candidate))), records });
  return ticket;
}

export function deviationMatcher(ticket, candidate) {
  const evidence = verified.get(ticket);
  if (!evidence || evidence.candidate !== candidate || evidence.digest !== sha(Buffer.from(JSON.stringify(candidate)))) return () => null;
  return (row, test, chromeTest) => {
    if (test.status !== 1 || chromeTest.status !== 1) return null;
    return evidence.records.find(entry => entry.test.revision === candidate.revision && entry.test.source === row.file &&
      entry.test.variant === row.variant && entry.test.subtest === test.name &&
      row.resources?.[row.file] === entry.test.sourceSha256 &&
      isDeepStrictEqual(row.resources, entry.wpt.resources) &&
      test.message === entry.wpt.candidateMessage && chromeTest.message === entry.wpt.chromeMessage) ?? null;
  };
}
