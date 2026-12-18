import {validNativeAssertionEvidence} from './native-assertion-scope.mjs';
import { validChromeDelivery } from './chrome-delivery.mjs';
import { validShadowQueryEvidence } from './range-shadow-query.mjs';
import { sameSelectedReports } from './common-selection.mjs';
import { expectsPrecreatedLoad, validPrecreatedLoad, loadProvisionalOutcome } from './cohorts/interface-objects.mjs';
import { expectsWindowHost, validWindowHost } from './cohorts/npm-window-events.mjs';
import { validVirtualClock } from './virtual-clock-evidence.mjs';
import { createHash } from 'node:crypto';
import { readFileSync, realpathSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { resultOutcome } from './result-status.mjs';
import { frameRequirements, validFrameEvidence } from './frame-realm-document.mjs';
import { expectsClassicHost, validClassicEvidence } from './cohorts/range-classic.mjs';

const CHROME_VERSION = '158.0.8127.88';
const CHROME_SHA256 = '61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97';
function sameResources(a, b, source) {
  if (!a || !b || !/^[0-9a-f]{64}$/.test(a[source] ?? '')) return false;
  const keys = Object.keys(a ?? {}).sort(), other = Object.keys(b ?? {}).sort();
  return keys.length === other.length && keys.every((key, index) => key === other[index] && /^[0-9a-f]{64}$/.test(a[key]) && a[key] === b[key]);
}

// A WPT FAIL in both engines does not prove the same behavior; it needs a
// direct behavior probe before attributing a standard deviation to Chrome.
export function failureOracle(candidate, chrome) {
  if (!['npm', 'browserEnv'].includes(candidate.engine) || chrome.engine !== 'chrome' ||
      candidate.revision !== chrome.revision || candidate.scope !== chrome.scope ||
      chrome.binaryHashes?.chrome !== CHROME_SHA256 || !Array.isArray(candidate.reports) || !Array.isArray(chrome.reports) ||
      !Number.isInteger(candidate.totals?.fail)) throw new Error('incompatible candidate or pinned Chrome report');
  if (!sameSelectedReports(candidate, chrome)) throw new Error('common WPT selection mismatch');
  const controls = new Map();
  for (const row of chrome.reports) {
    if (controls.has(row.variant)) throw new Error(`duplicate Chrome variant: ${row.variant}`);
    controls.set(row.variant, row);
  }
  const failures = [], incompleteFailures = [], incompleteVariants = [], seen = new Set(), candidateVariants = new Set();
  if (!candidate.reports.length) incompleteVariants.push({engine:candidate.engine,outcome:'empty-report'});
  if (!chrome.reports.length) incompleteVariants.push({engine:'chrome',outcome:'empty-report'});
  for (const row of chrome.reports) {
    if (row.outcome !== 'complete' || resultOutcome(row) !== 'complete') incompleteVariants.push({engine:'chrome',source:row.file,variant:row.variant,outcome:row.outcome ?? null});
    else if (!validChromeDelivery(row)) incompleteVariants.push({engine:'chrome',source:row.file,variant:row.variant,outcome:'invalid-delivery-evidence'});
  }
  for (const row of candidate.reports) {
    if (!row.file || !row.variant || candidateVariants.has(row.variant)) throw new Error('missing or duplicate candidate variant');
    candidateVariants.add(row.variant);
    const countable = row.outcome === 'complete' && resultOutcome(row) === 'complete';
    const control = controls.get(row.variant);
    if (!control) incompleteVariants.push({engine:'chrome',source:row.file,variant:row.variant,outcome:'missing-control'});
    else if (control.file !== row.file || (countable && control.outcome === 'complete' && resultOutcome(control) === 'complete' && (control.browserVersion !== CHROME_VERSION || !sameResources(row.resources,control.resources,row.file)))) incompleteVariants.push({engine:'chrome',source:row.file,variant:row.variant,outcome:'mismatched-control'});
    if (!countable) incompleteVariants.push({engine:candidate.engine,source:row.file,variant:row.variant,outcome:row.outcome ?? null});
    const rows = countable ? (row.results ?? []) : [...(row.results ?? []), ...(row.partialResults ?? [])];
    for (const test of rows) {
      if (test.status !== 1) continue;
      const id = `${row.variant}\0${test.name}`;
      if (countable && seen.has(id)) throw new Error(`duplicate candidate failure: ${row.variant} ${test.name}`);
      if (countable) seen.add(id);
      const match = controls.get(row.variant);
      if (!row.file || !row.variant || !test.name) throw new Error('incomplete candidate test identity');
      const classic = expectsClassicHost(candidate.engine, row.file);
      const loadHost = expectsPrecreatedLoad(candidate.engine, row.file), invalidLoad = !validPrecreatedLoad(candidate.engine, row);
      const splitWindow = expectsWindowHost(candidate.engine, row.file), invalidWindow = !validWindowHost(candidate.engine, row);
      const invalidClock = !validVirtualClock(candidate.engine, row);
      const invalidClassic = classic && !validClassicEvidence(row.classicHost, row.file, candidate.engine);
      const frame = candidate.engine === 'browserEnv' ? frameRequirements(row.file) : null;
      const invalidFrame = frame && !validFrameEvidence(row.frameHost, frame);
      const record = { source: row.file, variant: row.variant, subtest: test.name, candidateStatus: test.status, candidateOutcome: row.outcome,
        candidateMessage: test.message ?? null, candidateLoadHost:row.loadHost ?? null, candidateWindowHost:row.windowHost ?? null, candidateClock: row.clock ?? 'host', candidateFrameHost: row.frameHost ?? null, candidateClassicHost:row.classicHost ?? null, candidateResources: row.resources ?? null,
        attribution: invalidLoad ? 'precreated-load-evidence-missing' : loadHost ? loadProvisionalOutcome(row) : invalidWindow ? 'window-host-evidence-missing' : invalidClassic ? 'classic-host-evidence-missing' : splitWindow ? 'window-host-needs-confirmation' : invalidClock ? 'virtual-clock-evidence-missing' : classic ? 'classic-host-needs-confirmation' : invalidFrame ? 'staged-frame-evidence-missing' : candidate.engine === 'npm' && test.message?.includes('expected instance of function') ? 'adapter-confounded-heuristic' : (row.frameHost?.frames?.some(frame => frame.replaced) || row.frameHost?.namedGlobals?.length) ? 'staged-frame-needs-confirmation' : row.clock === 'virtual' ? 'virtual-clock-needs-confirmation' : 'unclassified',
        controlState: 'missing', chrome: null };
      if (!validNativeAssertionEvidence(candidate.engine,row) || !validShadowQueryEvidence(candidate.engine,row) || invalidLoad || invalidWindow || invalidClock || invalidClassic || invalidFrame || row.outcome !== 'complete' || resultOutcome(row) !== 'complete') record.controlState = 'candidate-incomplete';
      else if (match && match.file === row.file && match.outcome === 'complete' && resultOutcome(match) === 'complete' &&
          match.browserVersion === CHROME_VERSION && validChromeDelivery(match) && sameResources(row.resources, match.resources, row.file)) {
        const rows = (match.results ?? []).filter(control => control.name === test.name);
        if (rows.length === 1 && [0, 1].includes(rows[0].status)) {
          record.chrome = { status: rows[0].status, message: rows[0].message ?? null,
            version: match.browserVersion, executableSha256: CHROME_SHA256, resources: match.resources, chromeDelivery:match.chromeDelivery };
          record.controlState = rows[0].status === 0 ? 'chrome-passes' : 'both-fail-needs-direct-probe';
        } else record.controlState = 'missing-or-ambiguous-subtest';
      } else if (match) record.controlState = 'incomplete-or-mismatched-control';
      (countable ? failures : incompleteFailures).push(record);
    }
  }
  for (const row of chrome.reports) if (!candidateVariants.has(row.variant)) incompleteVariants.push({engine:candidate.engine,source:row.file,variant:row.variant,outcome:'missing-candidate'});
  if (failures.length !== candidate.totals.fail + (candidate.totals.virtualClockFail ?? 0) + (candidate.totals.windowHostFail ?? 0) + (candidate.totals.classicHostFail ?? 0) + (candidate.totals.loadHostFail ?? 0)) throw new Error('candidate failure count mismatch');
  return { schema: 1, revision: candidate.revision, scope: candidate.scope, engine: candidate.engine,
    candidateImplementation: candidate.implementation, chromeImplementation: chrome.implementation,
    chromeVersion: CHROME_VERSION, chromeExecutableSha256: CHROME_SHA256,
    policy: 'DOM Standard by default; verified Chrome behavior wins. Both-fail and missing controls need direct probes.', failures, incompleteFailures, incompleteVariants };
}
function cli(args) {
  if (args.length !== 2) throw new Error('Usage: failure-oracle.mjs candidate.json chrome.json > checked-in-oracle.json');
  const candidateBytes = readFileSync(args[0]), chromeBytes = readFileSync(args[1]);
  const artifact = failureOracle(JSON.parse(candidateBytes), JSON.parse(chromeBytes));
  artifact.inputSha256 = { candidate: createHash('sha256').update(candidateBytes).digest('hex'), chrome: createHash('sha256').update(chromeBytes).digest('hex') };
  console.log(JSON.stringify(artifact, null, 2));
  if (artifact.incompleteVariants.length || artifact.incompleteFailures.length || artifact.failures.some(row => row.controlState !== 'chrome-passes')) process.exitCode = 2;
}
if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) cli(process.argv.slice(2));
