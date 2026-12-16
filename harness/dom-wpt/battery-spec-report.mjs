// Keep raw WPT observations; classify reviewed conflicts against current standards.
import {classifyStrictExpectedFailures,strictSubtestClassifications} from './strict-expected-failures.mjs';
import {readFileSync, realpathSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import {createHash} from 'node:crypto';
import {sameSelectedReports} from './common-selection.mjs';
import {validModeEvidence} from './conformance-mode.mjs';
import {checkedBatteryOutcome} from './battery-run.mjs';
import {validClassicEvidence, expectsClassicHost} from './cohorts/range-classic.mjs';
import {frameRequirements, validFrameModeEvidence} from './frame-realm-document.mjs';
import {validPrecreatedLoad} from './cohorts/interface-objects.mjs';
import {validWindowHost} from './cohorts/npm-window-events.mjs';
import {validVirtualClock} from './virtual-clock-evidence.mjs';
import {validShadowQueryEvidence} from './range-shadow-query.mjs';

const statuses = ['pass','fail','timeout','notRun','preconditionFailed'];
export function specBatteryReport(candidate) {
  if (candidate.kind !== 'WPT variant battery' || candidate.domConformance !== 'spec' || !['npm','browserEnv'].includes(candidate.engine) || !Array.isArray(candidate.reports) || !candidate.reports.length) throw Error('explicit spec WPT battery required');
  if (!sameSelectedReports(candidate,candidate)) throw Error('spec WPT selection mismatch');
  const counts = {variants:0, complete:0, unsupported:0, harnessError:0, incomplete:0, timeoutVariants:0, pass:0, fail:0, timeout:0, notRun:0, preconditionFailed:0, unknown:0, subtests:0, unscoredSubtests:0};
  const observedCounts = {pass:0,fail:0,timeout:0,notRun:0,preconditionFailed:0,unknown:0,subtests:0};
  const variants = [], subtests = [], seen = new Set();
  for (const row of candidate.reports) {
    if (seen.has(row.variant)) throw Error('duplicate spec variant');
    seen.add(row.variant); counts.variants++;
    const frame = frameRequirements(row.file);
    let outcome = checkedBatteryOutcome(row, candidate.engine, row.file);
    if (!['unsupported','timeout'].includes(outcome) && (!validModeEvidence(row.execution, candidate.engine, 'spec') || row.domConformance !== 'spec' || !validPrecreatedLoad(candidate.engine,row) || !validWindowHost(candidate.engine,row) || !validVirtualClock(candidate.engine,row) || !validShadowQueryEvidence(candidate.engine,row) || (expectsClassicHost(candidate.engine,row.file) && !validClassicEvidence(row.classicHost,row.file,candidate.engine)) || (candidate.engine === 'browserEnv' && frame && !validFrameModeEvidence(row.frameHost,frame,'spec')))) outcome = 'harness-error';
    if (outcome === 'complete') counts.complete++;
    else if (outcome === 'unsupported') counts.unsupported++;
    else if (outcome === 'harness-error') counts.harnessError++;
    else { counts.incomplete++; if (outcome === 'timeout') counts.timeoutVariants++; }
    variants.push({variant:row.variant, outcome, originalOutcome:row.outcome, complete:row.complete ?? null, reason:row.reason ?? row.error ?? (outcome !== row.outcome ? 'invalid or missing adapter/mode evidence' : null), adapterEvidence:{assertionHost:row.assertionHost ?? null, clock:row.clock ?? null, windowHost:row.windowHost ?? null, classicHost:row.classicHost ?? null, frameHost:row.frameHost ?? null, loadHost:row.loadHost ?? null}});
    const names = new Set();
    for (const test of row.results ?? []) {
      if (names.has(test.name)) throw Error('duplicate spec subtest');
      names.add(test.name);
      const status = statuses[test.status] ?? 'unknown';
      // Completed harnesses may contain timed-out, unrun or failed-precondition tests.
      // Retain all raw statuses even when adapter evidence prevents scoring.
      observedCounts[status]++; observedCounts.subtests++;
      const counted = outcome === 'complete' || outcome === 'incomplete';
      if (counted) { counts[status]++; counts.subtests++; }
      else counts.unscoredSubtests++;
      subtests.push({variant:row.variant,name:test.name,status:test.status,outcome:status,counted,message:test.message ?? null});
    }
  }
  const expectations=classifyStrictExpectedFailures(candidate,variants);
  expectations.accepted &&= counts.harnessError===0&&counts.incomplete===0&&counts.unsupported===0;
  return {kind:'WPT spec subtest report', oracle:'original WPT assertions retained; no Chrome filtering or deviation suppression; exact reviewed current-standard conflicts classified separately', revision:candidate.revision,scope:candidate.scope,engine:candidate.engine,domConformance:'spec',implementation:candidate.implementation,selection:candidate.selection,sourceState:candidate.sourceState,binaryHashes:candidate.binaryHashes,buildClaim:candidate.buildClaim,counts,observedCounts,variants,expectations,subtests:strictSubtestClassifications(subtests,expectations)};
}
if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) {
  if (process.argv.length !== 3 && !(process.argv.length===4 && process.argv[3]==='--check')) throw Error('usage: battery-spec-report.mjs candidate-spec.json [--check]');
  const bytes=readFileSync(process.argv[2]);
  const report=specBatteryReport(JSON.parse(bytes.toString('utf8')));
  console.log(JSON.stringify({candidateSha256:createHash('sha256').update(bytes).digest('hex'),...report},null,2));
  if(process.argv[3]==='--check' && !report.expectations.accepted)process.exitCode=1;
}
