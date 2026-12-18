import {validNativeAssertionEvidence} from './native-assertion-scope.mjs';
import {validModeEvidence} from './conformance-mode.mjs';
import { validChromeDelivery } from './chrome-delivery.mjs';
import { validShadowQueryEvidence } from './range-shadow-query.mjs';
import { sameSelectedReports } from './common-selection.mjs';
import { expectsPrecreatedLoad, validPrecreatedLoad, loadProvisionalOutcome } from './cohorts/interface-objects.mjs';
import { expectsWindowHost, validWindowHost } from './cohorts/npm-window-events.mjs';
import { readFileSync, realpathSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { resultOutcome } from './result-status.mjs';
import { validVirtualClock } from './virtual-clock-evidence.mjs';
import { frameRequirements, validFrameEvidence, validFrameModeEvidence } from './frame-realm-document.mjs';
import { expectsClassicHost, validClassicEvidence } from './cohorts/range-classic.mjs';
import { collectDeviationEvidence, deviationMatcher } from './deviation-evidence.mjs';
import { dirname, resolve } from 'node:path';

const CHROME_SHA256 = '61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97';
const CHROME_VERSION = '158.0.8127.88';

// Unsupported or incomplete cases remain excluded with an explicit reason.
// A completed pair needs identical resources and subtest names and a passing
// Chrome baseline before it can establish a product difference.
export function compareBattery(candidate, chrome, evidence) {
  if (candidate.domConformance !== undefined && candidate.domConformance !== 'chrome-158') throw Error('Chrome comparison requires chrome-158 mode; use battery-spec-report.mjs for spec');
  if (candidate.domConformance === undefined && candidate.reports?.some(row => Object.hasOwn(row,'domConformance') || row.execution?.trace?.some(entry => entry.stage === 'dom-conformance'))) throw Error('missing top-level mode with per-row mode evidence; legacy downgrade forbidden');
  if (candidate.revision !== chrome.revision || candidate.scope !== chrome.scope || chrome.engine !== 'chrome' || chrome.binaryHashes?.chrome !== CHROME_SHA256) throw new Error('battery or Chrome identity mismatch');
  if (!sameSelectedReports(candidate, chrome)) throw new Error('common WPT selection mismatch');
  const deviation = deviationMatcher(evidence, candidate);
  const baseline = new Map();
  for (const row of chrome.reports) {
    if (baseline.has(row.variant)) throw new Error(`duplicate Chrome variant: ${row.variant}`);
    baseline.set(row.variant, row);
  }
  if (baseline.size !== candidate.reports.length) throw new Error('battery variant count mismatch');
  const variants = [], subtests = [];
  for (const row of candidate.reports) {
    const other = baseline.get(row.variant);
    if (!other || row.file !== other.file) throw new Error(`missing or duplicate variant: ${row.variant}`);
    baseline.delete(row.variant);
    if (row.outcome !== 'complete' || other.outcome !== 'complete' || resultOutcome(row) !== 'complete' || resultOutcome(other) !== 'complete') {
      variants.push({ variant: row.variant, outcome: 'excluded', candidate: row.outcome, chrome: other.outcome });
      continue;
    }
    if (!validShadowQueryEvidence(candidate.engine, row)) { variants.push({variant:row.variant, outcome:'uncomparable', reason:'missing exact query host evidence'}); continue; }
    if (!validPrecreatedLoad(candidate.engine, row)) { variants.push({variant:row.variant, outcome:'uncomparable', reason:'missing precreated load-event evidence'}); continue; }
    if (!validWindowHost(candidate.engine, row)) { variants.push({variant:row.variant, outcome:'uncomparable', reason:'missing split-Window host evidence'}); continue; }
    if (!validVirtualClock(candidate.engine, row)) { variants.push({variant:row.variant, outcome:'uncomparable', reason:'missing virtual clock evidence'}); continue; }
    if (other.browserVersion !== CHROME_VERSION) { variants.push({ variant:row.variant, outcome:'uncomparable', reason:'Chrome version mismatch' }); continue; }
    if (expectsClassicHost(candidate.engine, row.file) && !validClassicEvidence(row.classicHost, row.file, candidate.engine)) { variants.push({variant:row.variant, outcome:'uncomparable', reason:'missing classic host evidence'}); continue; }
    const frame = candidate.engine === 'browserEnv' ? frameRequirements(row.file) : null;
    if (frame && candidate.domConformance === 'chrome-158' && !validFrameModeEvidence(row.frameHost,frame,'chrome-158')) { variants.push({variant:row.variant,outcome:'uncomparable',reason:'missing or invalid child-frame conformance evidence'}); continue; }
    if (frame && !validFrameEvidence(row.frameHost, frame)) { variants.push({ variant:row.variant, outcome:'uncomparable', reason:'missing or invalid staged-frame evidence' }); continue; }
    if (JSON.stringify(row.resources) !== JSON.stringify(other.resources)) { variants.push({ variant: row.variant, outcome: 'uncomparable', reason: 'resource mismatch' }); continue; }
    if (candidate.domConformance === 'chrome-158' && (row.domConformance !== 'chrome-158' || !validModeEvidence(row.execution,candidate.engine,'chrome-158'))) { variants.push({variant:row.variant,outcome:'uncomparable',reason:'missing or conflicting runtime conformance control'}); continue; }
    if (!validChromeDelivery(other)) { variants.push({variant:row.variant,outcome:'uncomparable',reason:'missing or invalid Chrome delivery evidence'}); continue; }
    if (!validNativeAssertionEvidence(candidate.engine,row)) { variants.push({variant:row.variant,outcome:'uncomparable',reason:'missing or invalid native assertion delivery evidence'}); continue; }
    const controls = new Map();
    let invalid = null;
    for (const test of other.results) {
      if (![0, 1].includes(test.status) || controls.has(test.name)) { invalid = 'failing or duplicate Chrome test'; break; }
      controls.set(test.name, test);
    }
    if (!invalid && row.results.length !== controls.size) invalid = 'different subtest counts';
    const checked = [];
    if (!invalid) for (const test of row.results) {
      if (!controls.has(test.name) || ![0, 1].includes(test.status)) { invalid = 'different, duplicate or incomplete subtest'; break; }
      const chromeTest = controls.get(test.name);
      controls.delete(test.name);
      const classic = expectsClassicHost(candidate.engine, row.file);
      const staged = row.frameHost?.frames?.some(frame => frame.replaced) || row.frameHost?.namedGlobals?.length;
      const heuristic = candidate.engine === 'npm' && test.status === 1 && test.message?.includes('expected instance of function');
      const provisional = expectsPrecreatedLoad(candidate.engine, row.file) || expectsWindowHost(candidate.engine, row.file) || classic || staged || row.clock === 'virtual' || heuristic;
      const match = !provisional && chromeTest.status === 1 ? deviation(row, test, chromeTest) : null;
      const outcome = expectsPrecreatedLoad(candidate.engine, row.file) ? loadProvisionalOutcome(row) : expectsWindowHost(candidate.engine, row.file) ? 'window-host-needs-confirmation' : classic ? 'classic-host-needs-confirmation' : staged ? 'staged-frame-needs-confirmation' : row.clock === 'virtual' ? 'virtual-clock-needs-confirmation' : heuristic ? 'adapter-confounded-heuristic' : chromeTest.status === 1 ? (match ? 'chrome-match-spec-deviation-source-claim-unverified' : 'chrome-failure-unclassified') : test.status === 0 ? 'pass' : 'fail';
      checked.push({ variant: row.variant, name: test.name, status: test.status, outcome, message: test.message,
        ...(chromeTest.status === 1 ? { chromeStatus: 1, chromeMessage: chromeTest.message ?? null } : {}),
        ...(match ? { deviation: { id: match.id, specUrl: match.specUrl, documentation: match.documentation.path, oracle: match.oracle.path, oracleSha256: match.oracle.sha256, candidateProbe: match.candidateProbe.path, candidateProbeSha256: match.candidateProbe.sha256, wptEvidence: match.candidateProbe.wptEvidence, wptEvidenceSha256: match.candidateProbe.wptEvidenceSha256, candidateBinarySha256: match.binarySha256, candidateObserved: match.candidateObserved, chromeObserved: match.chromeObserved, standardExpected: match.standardExpected } } : {}) });
    }
    if (invalid) { variants.push({ variant: row.variant, outcome: 'uncomparable', reason: invalid }); continue; }
    if (checked.some(test => test.chromeStatus === 1) && !checked.some(test => test.outcome === 'chrome-match-spec-deviation-source-claim-unverified')) {
      variants.push({ variant: row.variant, outcome: 'uncomparable', reason: 'failing or duplicate Chrome test' });
      continue;
    }
    variants.push({ variant: row.variant, outcome: checked.some(test => test.chromeStatus === 1 && test.outcome !== 'chrome-match-spec-deviation-source-claim-unverified') ? 'partially-compared' : 'compared', cases: checked.length });
    subtests.push(...checked);
  }
  return { variants, subtests };
}
function cli(args) {
  if (args.length !== 2 && !(args.length === 4 && args[2] === '--candidate-probe')) throw new Error('Usage: battery-compare.mjs candidate.json chrome.json [--candidate-probe PATH]');
  const candidateBytes = readFileSync(args[0]);
  const candidate = JSON.parse(candidateBytes.toString('utf8')), chrome = JSON.parse(readFileSync(args[1], 'utf8'));
  const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
  const evidence = args.length === 4 ? collectDeviationEvidence(root, JSON.parse(readFileSync(resolve(root, 'harness/dom-wpt/deviations.json'), 'utf8')), candidate, args[3], candidateBytes) : undefined;
  const data = compareBattery(candidate, chrome, evidence);
  const counts = { compared: 0, partiallyCompared: 0, excluded: 0, uncomparable: 0, pass: 0, fail: 0, chromeMatchSpecDeviationSourceClaimUnverified: 0, chromeFailureUnclassified: 0, adapterConfoundedHeuristic: 0, virtualClockNeedsConfirmation: 0, stagedFrameNeedsConfirmation: 0, classicHostNeedsConfirmation: 0, windowHostNeedsConfirmation: 0, loadHostNeedsConfirmation: 0 };
  for (const row of data.variants) {
    if (row.outcome === 'partially-compared') counts.partiallyCompared++;
    else counts[row.outcome]++;
  }
  for (const row of data.subtests) {
    if (row.outcome === 'precreated-load-needs-confirmation' || row.outcome === 'synthetic-dom-content-loaded-needs-confirmation' || row.outcome === 'synthetic-range-load-needs-confirmation') counts.loadHostNeedsConfirmation++;
    else if (row.outcome === 'window-host-needs-confirmation') counts.windowHostNeedsConfirmation++;
    else if (row.outcome === 'adapter-confounded-heuristic') counts.adapterConfoundedHeuristic++;
    else if (row.outcome === 'classic-host-needs-confirmation') counts.classicHostNeedsConfirmation++;
    else if (row.outcome === 'staged-frame-needs-confirmation') counts.stagedFrameNeedsConfirmation++;
    else if (row.outcome === 'virtual-clock-needs-confirmation') counts.virtualClockNeedsConfirmation++;
    else if (row.outcome === 'chrome-match-spec-deviation-source-claim-unverified') counts.chromeMatchSpecDeviationSourceClaimUnverified++;
    else if (row.outcome === 'chrome-failure-unclassified') counts.chromeFailureUnclassified++;
    else counts[row.outcome]++;
  }
  console.log(JSON.stringify({ revision: candidate.revision, scope: candidate.scope, engine: candidate.engine, domConformance:candidate.domConformance ?? null, counts, ...(evidence ? { deviationEvidence: evidence } : {}), ...data }, null, 2));
}
if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) cli(process.argv.slice(2));
