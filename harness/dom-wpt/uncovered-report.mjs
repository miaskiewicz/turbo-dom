// Describe the plan's uncovered variants; this is not an execution report.
import { existsSync, realpathSync, writeFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { plan, readCohorts } from './battery-plan.mjs';
import { dispatch } from './dispatch.mjs';
import { loadOfficialManifest, WPT_REVISION } from './official-manifest.mjs';

const engines = ['browserEnv', 'npm', 'chrome'];
const assumedTools = { chrome:'configured', playwright:'configured', probe:'configured', documentProbe:'configured', asyncProbe:'configured' };
export function uncoveredReport(rows, cohorts, routeAvailable) {
  const records = [];
  for (const row of rows.filter(row => row.source.startsWith('dom/'))) {
    for (const engine of engines) {
      const reviewed = row.support[engine] === 'reviewed';
      if (reviewed && routeAvailable(row, engine)) continue;
      const reasons = [];
      for (const cohort of cohorts.filter(item => item.path === row.source)) {
        if (cohort.support[engine] !== 'reviewed') reasons.push(cohort.reason);
        for (const variant of cohort.variants ?? []) {
          if (variant.url === row.url && variant.support[engine] !== 'reviewed') reasons.push(variant.reason);
        }
      }
      const category = row.type !== 'testharness' ? 'unsupported-test-type' : reviewed ? 'reviewed-no-route' : 'unsupported-or-unreviewed';
      const fallback = /\.(?:worker|sharedworker|serviceworker)\.html(?:[?#]|$)/.test(row.url) ? 'Worker realm or exact variant has no approved route.' : /[?#]/.test(row.url) ? 'Query or fragment variant has no approved route.' : 'Source or exact variant has not been approved for this engine.';
      records.push({ engine, source:row.source, variant:row.url, type:row.type, metadata:row.metadata,
        category, reasons:[...new Set(reasons)].sort(),
        note: category === 'unsupported-test-type' ? 'No adapter for this WPT test type.' : reviewed ? 'Reviewed source has no available adapter route.' : fallback });
    }
  }
  return { schema:1, revision:WPT_REVISION, scope:'dom', kind:'uncovered WPT plan; not execution results',
    note:'Routes assume configured binaries and may still fail preflight. Reasons reflect source reviews and are not an exhaustive host capability audit.', records };
}
export function markdownReport(report) {
  const counts = Object.fromEntries(engines.map(engine => [engine, report.records.filter(row => row.engine === engine).length]));
  const lines = ['# Uncovered DOM WPT variants', '', `Pinned WPT revision: \`${report.revision}\`.`, '',
    'This is a plan, not a test result. The JSON file records each engine, exact variant, category, and review reasons. Routes assume configured binaries; preflight may reject them.', '',
    `Uncovered engine-variant records: browser-env ${counts.browserEnv}, npm ${counts.npm}, Chrome ${counts.chrome}.`, '',
    ...(report.issue ? [`Tracking issue: [${report.issue}](${report.issue}).`, ''] : []),
    '| Engine | Variant | Type | Category | Reason |', '| --- | --- | --- | --- | --- |'];
  for (const row of report.records) {
    const reason = [row.note, ...row.reasons].join(' ').replaceAll('|', '\\|').replaceAll('\n', ' ');
    lines.push(`| ${row.engine} | \`${row.variant.replaceAll('|', '\\|')}\` | ${row.type} | ${row.category} | ${reason} |`);
  }
  return lines.join('\n') + '\n';
}
async function main(args) {
  const value = flag => { const index = args.indexOf(flag); return index < 0 ? null : args[index + 1]; };
  const rootArg = value('--wpt'), json = value('--json'), markdown = value('--markdown');
  if (!rootArg || !json || !markdown) throw new Error('Usage: uncovered-report.mjs --wpt PATH --json PATH --markdown PATH');
  const local = fileURLToPath(new URL('.', import.meta.url));
  const cohorts = await readCohorts(join(local, 'cohorts'));
  const files = loadOfficialManifest(join(local, 'official-dom-manifest.json'), realpathSync(rootArg));
  const nodeDoc = await import('./nodes-document-worker.mjs');
  const report = uncoveredReport(plan(files, cohorts), cohorts, (row, engine) => {
    const route = dispatch(row, engine, assumedTools, nodeDoc.NODE_DOCUMENT_CASES);
    return Boolean(route && existsSync(join(local, route.script)));
  });
  const issue = value('--issue-url');
  if (issue && !/^https:\/\/github\.com\/miaskiewicz\/turbo-dom\/issues\/\d+$/.test(issue)) throw new Error('invalid tracking issue URL');
  if (issue) report.issue = issue;
  const repo = realpathSync(join(local, '../..'));
  report.implementation = execFileSync('git', ['-C', repo, 'rev-parse', 'HEAD'], { encoding:'utf8' }).trim();
  report.sourceStatus = execFileSync('git', ['-C', repo, 'status', '--porcelain', '--untracked-files=all'], { encoding:'utf8' }).trim();
  report.trackedDiffSha256 = createHash('sha256').update(execFileSync('git', ['-C', repo, 'diff', '--binary', 'HEAD'])).digest('hex');
  writeFileSync(json, JSON.stringify(report, null, 2) + '\n');
  writeFileSync(markdown, markdownReport(report));
}
if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) await main(process.argv.slice(2));
