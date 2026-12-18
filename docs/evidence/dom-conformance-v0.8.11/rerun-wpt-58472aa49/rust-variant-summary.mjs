// Reproduce Rust variant counts from the archived frozen reports.
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { expectsPrecreatedLoad } from '../../../../harness/dom-wpt/cohorts/interface-objects.mjs';
import { expectsWindowHost } from '../../../../harness/dom-wpt/cohorts/npm-window-events.mjs';
import { expectsClassicHost } from '../../../../harness/dom-wpt/cohorts/range-classic.mjs';
import { validVirtualClock } from '../../../../harness/dom-wpt/virtual-clock-evidence.mjs';

const inputs = [
  ['../rerun-wpt-d3650594c/browser-env.json.gz', '211a89f8912bf793b14fda62fe8c2ed544c1a4a782b118fe50cd56461dbeb326'],
  ['../rerun-wpt-d3650594c/chrome.json.gz', 'b3a844ab0c3b2cfca4503d0052a96ac7f51f942f5d8f140737b2014af6c9a514'],
  ['browserenv-vs-chrome-d365.json.gz', 'b9d69f7a8db9bb36a5485e4f9a2834a78d2eabaca720053228062d3d9e979ae3'],
  ['browserenv-report.json.gz', '2fb9cae00fe68a7cf81624f9d8d340661b524001167c65ac6abb343f71ae16d0'],
  ['browserenv-vs-chrome.json.gz', '2f3ab47b90796ea51598f9de35368aa67aaef71680fff1ada3b4da6c3fd7d312'],
];
const read = ([path, expected]) => {
  const bytes = readFileSync(new URL(path, import.meta.url));
  const actual = createHash('sha256').update(bytes).digest('hex');
  if (actual !== expected) throw Error(`input hash mismatch: ${path}`);
  return JSON.parse(gunzipSync(bytes));
};
const [old, oldChrome, previousComparison, current, comparison] = inputs.map(read);
const selection = '2a3bf3127e6f7b9f613343575af7e1a3c84dcf49a84ec6f905dbd7c4712722c3';
if (old.implementation !== 'd3650594c14d5a66155baad0c424dccdfdbdbdf6' ||
    current.implementation !== '58472aa49693b454fe9426f339bc5ae14bae9c8f' ||
    old.selection?.sha256 !== selection || oldChrome.selection?.sha256 !== selection || current.selection?.sha256 !== selection ||
    previousComparison.revision !== old.revision || previousComparison.engine !== 'browserEnv' || previousComparison.variants.length !== 401 ||
    old.reports.length !== 401 || current.reports.length !== 401) throw Error('source or selection mismatch');
for (const [report, compared] of [[old, previousComparison], [current, comparison]]) {
  const reportVariants = new Set(report.reports.map(row => row.variant));
  const comparedVariants = new Set(compared.variants.map(row => row.variant));
  if (reportVariants.size !== 401 || comparedVariants.size !== 401 ||
      [...reportVariants].some(variant => !comparedVariants.has(variant))) throw Error('comparison variant set mismatch');
}
const raw = report => {
  const result = {zeroFailure: 0, failing: 0, empty: 0, other: 0};
  for (const row of report.reports) {
    const tests = row.results ?? [];
    if (tests.length && tests.every(t => t.status === 0) && row.complete?.status === 0) result.zeroFailure++;
    else if (tests.some(t => t.status === 1)) result.failing++;
    else if (!tests.length) result.empty++;
    else result.other++;
  }
  return result;
};
const route = row => expectsPrecreatedLoad('browserEnv', row.file) ? 'precreated-load' :
  expectsWindowHost('browserEnv', row.file) ? 'window-host' :
  expectsClassicHost('browserEnv', row.file) ? 'classic-host' :
  row.clock === 'virtual' || !validVirtualClock('browserEnv', row) ? 'virtual-clock' : 'ordinary';
const routeCounts = {}, failingVariants = [];
for (const row of current.reports) {
  const category = route(row), failures = row.results.filter(test => test.status === 1);
  const count = routeCounts[category] ??= {variants: 0, zeroFailureVariants: 0, failingVariants: 0, failedSubtests: 0};
  count.variants++;
  if (failures.length) {
    count.failingVariants++; count.failedSubtests += failures.length;
    failingVariants.push({variant: row.variant, category, failedSubtests: failures.length});
  } else if (row.results.length && row.results.every(test => test.status === 0)) count.zeroFailureVariants++;
}
const compareCounts = data => {
  const byVariant = new Map();
  for (const test of data.subtests) {
    if (!byVariant.has(test.variant)) byVariant.set(test.variant, []);
    byVariant.get(test.variant).push(test);
  }
  const count = {ordinaryMatched: 0, provisionalMatched: 0, ordinaryFailure: 0, provisionalFailure: 0, partiallyCompared: 0, uncomparable: 0, excluded: 0};
  for (const variant of data.variants) {
    if (variant.outcome === 'partially-compared') { count.partiallyCompared++; continue; }
    if (variant.outcome === 'uncomparable' || variant.outcome === 'excluded') { count[variant.outcome]++; continue; }
    if (variant.outcome !== 'compared') throw Error(`unexpected comparison outcome: ${variant.outcome}`);
    const tests = byVariant.get(variant.variant) ?? [];
    if (!tests.length) throw Error(`empty compared variant: ${variant.variant}`);
    const failed = tests.some(test => test.status === 1);
    const provisional = tests.some(test => test.outcome.endsWith('needs-confirmation') || test.outcome === 'adapter-confounded-heuristic');
    count[`${provisional ? 'provisional' : 'ordinary'}${failed ? 'Failure' : 'Matched'}`]++;
  }
  return count;
};
const uncomparable = comparison.variants.filter(v => v.outcome === 'uncomparable').map(v => ({variant: v.variant, reason: v.reason}));
const unclassified = comparison.subtests.filter(t => t.outcome === 'chrome-failure-unclassified').map(t => ({variant: t.variant, name: t.name, candidateStatus: t.status}));
const deviations = comparison.subtests.filter(t => t.outcome === 'chrome-match-spec-deviation-source-claim-unverified').map(t => ({variant: t.variant, name: t.name, id: t.deviation.id}));
const provisionalFailures = comparison.subtests.filter(t => t.status === 1 && t.outcome.endsWith('needs-confirmation')).map(t => ({variant: t.variant, name: t.name, category: t.outcome, message: t.message}));
const result = {
  kind: 'Rust frozen WPT variant summary; not host certification', source: current.implementation,
  previousSource: old.implementation, selectionSha256: selection,
  inputSha256: Object.fromEntries(inputs),
  definitions: {
    rawZeroFailure: 'Nonempty complete variant with every subtest status 0; not a Chrome parity or host-fidelity claim.',
    matchedVariant: 'Compared variant with no candidate failures; ordinary and provisional host results are separate.',
    previousComparison: 'The archived original comparison reports 291 ordinary plus 80 provisional matches. This 371 figure is not a raw zero-failure count.',
  },
  raw: {previous: raw(old), current: raw(current)},
  comparedVariants: {previousArchived: compareCounts(previousComparison), current: compareCounts(comparison)},
  rawRoutes: routeCounts, failingVariants,
  comparatorCounts: comparison.counts,
  provisionalFailures, uncomparable,
  partiallyCompared: comparison.variants.filter(v => v.outcome === 'partially-compared'),
  chromeSpecDeviationSourceClaimUnverified: deviations,
  chromeFailureUnclassified: unclassified,
  limitations: 'Provisional host outcomes remain uncertified; uncomparable and Chrome-failing rows are not promoted. Direct-probe source-to-binary identity remains caller-supplied. The historical comparator does not embed input hashes; its linkage to the prior reports follows the retained run record. Generated build inputs were fingerprinted, not independently regenerated.',
};
process.stdout.write(JSON.stringify(result, null, 2) + '\n');
