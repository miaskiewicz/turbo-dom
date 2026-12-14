import { validShadowQueryEvidence } from './range-shadow-query.mjs';
import { sameSelectedReports } from './common-selection.mjs';
import { expectsPrecreatedLoad, validPrecreatedLoad } from './cohorts/interface-objects.mjs';
import { expectsWindowHost, validWindowHost } from './cohorts/npm-window-events.mjs';
import { readFileSync, realpathSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { resultOutcome } from './result-status.mjs';
import { validVirtualClock } from './virtual-clock-evidence.mjs';
import { frameRequirements, validFrameEvidence } from './frame-realm-document.mjs';
import { expectsClassicHost, validClassicEvidence } from './cohorts/range-classic.mjs';

const CHROME_SHA256 = '61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97';
const CHROME_VERSION = '158.0.8127.88';

// Unsupported or incomplete cases remain excluded with an explicit reason.
// A completed pair needs identical resources and subtest names and a passing
// Chrome baseline before it can establish a product difference.
export function compareBattery(candidate, chrome) {
  if (candidate.revision !== chrome.revision || candidate.scope !== chrome.scope || chrome.engine !== 'chrome' || chrome.binaryHashes?.chrome !== CHROME_SHA256) throw new Error('battery or Chrome identity mismatch');
  if (!sameSelectedReports(candidate, chrome)) throw new Error('common WPT selection mismatch');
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
    if (frame && !validFrameEvidence(row.frameHost, frame)) { variants.push({ variant:row.variant, outcome:'uncomparable', reason:'missing or invalid staged-frame evidence' }); continue; }
    if (JSON.stringify(row.resources) !== JSON.stringify(other.resources)) { variants.push({ variant: row.variant, outcome: 'uncomparable', reason: 'resource mismatch' }); continue; }
    const controls = new Map();
    let invalid = null;
    for (const test of other.results) {
      if (test.status !== 0 || controls.has(test.name)) { invalid = 'failing or duplicate Chrome test'; break; }
      controls.set(test.name, test);
    }
    if (!invalid && row.results.length !== controls.size) invalid = 'different subtest counts';
    const checked = [];
    if (!invalid) for (const test of row.results) {
      if (!controls.has(test.name) || ![0, 1].includes(test.status)) { invalid = 'different, duplicate or incomplete subtest'; break; }
      controls.delete(test.name);
      const classic = expectsClassicHost(candidate.engine, row.file);
      const staged = row.frameHost?.frames?.some(frame => frame.replaced) || row.frameHost?.namedGlobals?.length;
      const heuristic = candidate.engine === 'npm' && test.status === 1 && test.message?.includes('expected instance of function');
      checked.push({ variant: row.variant, name: test.name, status: test.status, outcome: expectsPrecreatedLoad(candidate.engine, row.file) ? (row.loadHost?.model === 'synthetic-dom-content-loaded' ? 'synthetic-dom-content-loaded-needs-confirmation' : 'precreated-load-needs-confirmation') : expectsWindowHost(candidate.engine, row.file) ? 'window-host-needs-confirmation' : classic ? 'classic-host-needs-confirmation' : staged ? 'staged-frame-needs-confirmation' : row.clock === 'virtual' ? 'virtual-clock-needs-confirmation' : test.status === 0 ? 'pass' : heuristic ? 'adapter-confounded-heuristic' : 'fail', message: test.message });
    }
    if (invalid) { variants.push({ variant: row.variant, outcome: 'uncomparable', reason: invalid }); continue; }
    variants.push({ variant: row.variant, outcome: 'compared', cases: checked.length });
    subtests.push(...checked);
  }
  return { variants, subtests };
}
function cli(args) {
  if (args.length !== 2) throw new Error('Usage: battery-compare.mjs candidate.json chrome.json');
  const candidate = JSON.parse(readFileSync(args[0], 'utf8')), chrome = JSON.parse(readFileSync(args[1], 'utf8'));
  const data = compareBattery(candidate, chrome);
  const counts = { compared: 0, excluded: 0, uncomparable: 0, pass: 0, fail: 0, adapterConfoundedHeuristic: 0, virtualClockNeedsConfirmation: 0, stagedFrameNeedsConfirmation: 0, classicHostNeedsConfirmation: 0, windowHostNeedsConfirmation: 0, loadHostNeedsConfirmation: 0 };
  for (const row of data.variants) counts[row.outcome]++;
  for (const row of data.subtests) {
    if (row.outcome === 'precreated-load-needs-confirmation' || row.outcome === 'synthetic-dom-content-loaded-needs-confirmation') counts.loadHostNeedsConfirmation++;
    else if (row.outcome === 'window-host-needs-confirmation') counts.windowHostNeedsConfirmation++;
    else if (row.outcome === 'adapter-confounded-heuristic') counts.adapterConfoundedHeuristic++;
    else if (row.outcome === 'classic-host-needs-confirmation') counts.classicHostNeedsConfirmation++;
    else if (row.outcome === 'staged-frame-needs-confirmation') counts.stagedFrameNeedsConfirmation++;
    else if (row.outcome === 'virtual-clock-needs-confirmation') counts.virtualClockNeedsConfirmation++;
    else counts[row.outcome]++;
  }
  console.log(JSON.stringify({ revision: candidate.revision, scope: candidate.scope, engine: candidate.engine, counts, ...data }, null, 2));
}
if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) cli(process.argv.slice(2));
