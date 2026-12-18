import { execFileSync } from 'node:child_process';
import { readFileSync, realpathSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { COHORT } from './cohort.mjs';
import { loadOfficialManifest } from './official-manifest.mjs';
import { plan, readCohorts } from './battery-plan.mjs';

export const WPT_REVISION = 'e4262470e942d456c363f674c6b5eec749845aca';
const kinds = /\.(?:html?|xhtml|xml|svg)$/i;
const generated = /\.(?:any|window|worker|sharedworker|serviceworker)\.js$/i;

// This is an inventory of possible test source files, not an official WPT
// MANIFEST: HTML resources outside support directories can be mistaken for tests.
export function inventory(paths, report = null, nativeCore = false) {
  if (nativeCore && report) throw new Error('native core cannot consume WPT execution results');
  const runs = new Map();
  if (report) {
    if (report.revision !== WPT_REVISION || !Array.isArray(report.reports)) throw new Error('incompatible WPT report');
    for (const run of report.reports) {
      if (runs.has(run.file)) throw new Error(`duplicate report file: ${run.file}`);
      runs.set(run.file, run);
    }
  }
  const counts = { tracked: 0, possibleTests: 0, htmlCandidates: 0, unsupportedCandidates: 0, reviewedCandidates: 0, unreviewedCandidates: 0,
    otherFiles: 0, selected: 0, passed: 0, failed: 0, harnessError: 0, timeout: 0, unsupportedSelected: 0, nativeCoreUnsupported: 0, notRun: 0 };
  const bySection = {};
  const files = [];
  for (const path of paths) {
    if (!path.startsWith('dom/')) throw new Error(`not a DOM path: ${path}`);
    const parts = path.split('/');
    const section = parts.length > 2 ? parts[1] : '(root)';
    const support = parts.some(x => ['support', 'resources', 'tools'].includes(x)) || /-ref\.(?:html?|xhtml|xml|svg)$/i.test(path);
    const html = !support && /\.html?$/i.test(path);
    const candidate = !support && (kinds.test(path) || generated.test(path));
    let classification = candidate ? (html ? 'html-candidate' : 'unsupported-format') : 'support-or-other';
    const run = runs.get(path);
    if (run && !candidate) throw new Error(`reported file is not a candidate: ${path}`);
    const reviewed = candidate && COHORT.includes(path);
    let status = candidate ? (reviewed ? 'not-run' : 'unsupported-by-adapter') : 'not-applicable';
    let subtests = null;
    counts.tracked++;
    if (candidate) {
      counts.possibleTests++;
      if (html) counts.htmlCandidates++; else counts.unsupportedCandidates++;
      if (reviewed) counts.reviewedCandidates++; else counts.unreviewedCandidates++;
      if (run) {
        counts.selected++;
        if (run.outcome === 'timeout') { status = 'timeout'; counts.timeout++; }
        else if (run.outcome === 'unsupported') { status = 'unsupported-by-adapter'; counts.unsupportedSelected++; }
        else if (run.outcome !== 'complete' || !Array.isArray(run.results) || !run.results.length || run.complete?.status !== 0) {
          status = 'harness-error'; counts.harnessError++;
        } else {
          subtests = { pass: 0, fail: 0, other: 0 };
          for (const result of run.results) {
            if (result.status === 0) subtests.pass++;
            else if (result.status === 1) subtests.fail++;
            else subtests.other++;
          }
          if (subtests.fail || subtests.other) { status = 'failed-or-incomplete'; counts.failed++; }
          else { status = 'passed'; counts.passed++; }
        }
        runs.delete(path);
      } else {
        counts.notRun++;
        if (nativeCore) { status = 'unsupported-by-native-core'; counts.nativeCoreUnsupported++; }
      }
    } else counts.otherFiles++;
    const group = bySection[section] ??= { tracked: 0, possibleTests: 0, selected: 0 };
    group.tracked++;
    if (candidate) group.possibleTests++;
    if (run) group.selected++;
    files.push({ path, section, classification, status, ...(subtests ? { subtests } : {}) });
  }
  if (runs.size) throw new Error(`report contains files absent from WPT tree: ${[...runs.keys()].join(', ')}`);
  return { counts, bySection, files };
}

async function cli(args) {
  const index = args.indexOf('--wpt');
  if (index < 0 || !args[index + 1]) throw new Error('Usage: node harness/dom-wpt/inventory.mjs --wpt /path/to/wpt [--report report.json | --native-core] [--full]');
  const root = realpathSync(args[index + 1]);
  const revision = execFileSync('git', ['-C', root, 'rev-parse', 'HEAD'], { encoding: 'utf8' }).trim();
  if (revision !== WPT_REVISION) throw new Error(`WPT revision ${revision} differs from pinned ${WPT_REVISION}`);
  const reportIndex = args.indexOf('--report');
  const report = reportIndex >= 0 ? JSON.parse(readFileSync(args[reportIndex + 1], 'utf8')) : null;
  const tree = execFileSync('git', ['-C', root, 'ls-tree', '-r', '-z', '--name-only', 'HEAD', 'dom'], { encoding: 'utf8' });
  const nativeCore = args.includes('--native-core');
  const data = inventory(tree.split('\0').filter(Boolean), report, nativeCore);
  const official = loadOfficialManifest(fileURLToPath(new URL('./official-dom-manifest.json', import.meta.url)), root);
  const statuses = new Map(data.files.map(file => [file.path, file.status]));
  const planned = plan(official, await readCohorts(fileURLToPath(new URL('./cohorts', import.meta.url))));
  const byVariant = new Map(planned.map(row => [row.url, row]));
  const reportEngine = report?.engine === 'npm runtime' ? 'npm' : report?.engine === 'Chrome 158' ? 'chrome' : report?.engine === 'browser-env synchronous adapter' ? 'browserEnv' : null;
  const officialCounts = {};
  const crossSpecCounts = {};
  const officialVariants = [];
  for (const file of official) {
    const target = file.path.startsWith('dom/') ? officialCounts : (crossSpecCounts[file.path.startsWith('domxpath/') ? 'domxpath' : 'css/selectors'] ??= {});
    const group = target[file.type] ??= { sources: 0, variants: 0 };
    group.sources++; group.variants += file.variants.length;
    for (const variant of file.variants) {
      const support = byVariant.get(variant.url)?.support ?? {};
      const state = reportEngine && support[reportEngine] === 'reviewed' && variant.url === `/${file.path}` ? statuses.get(file.path) : 'not-run';
      officialVariants.push({ source: file.path, type: file.type, url: variant.url,
        metadata: variant.metadata, support, status: nativeCore ? 'unsupported-by-native-core' : state });
    }
  }
  const output = { revision, engine: nativeCore ? 'Rust native core' : report?.engine ?? null,
    note: 'officialCounts and officialVariants come from the pinned upstream-generated WPT manifest; cross-spec counts are separate. Legacy counts are a file-name heuristic; neither is a DOM conformance percentage.',
    counts: data.counts, sections: data.bySection, officialCounts, crossSpecCounts, ...(args.includes('--full') ? { files: data.files, officialVariants } : {}) };
  console.log(JSON.stringify(output, null, 2));
}
if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) await cli(process.argv.slice(2));
