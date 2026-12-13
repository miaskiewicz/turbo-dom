import { readdirSync, realpathSync } from 'node:fs';
import { pathToFileURL, fileURLToPath } from 'node:url';
import { join } from 'node:path';
import { COHORT } from './cohort.mjs';
import { loadOfficialManifest } from './official-manifest.mjs';

const ENGINES = ['npm', 'browserEnv', 'chrome'];
export function plan(files, cohorts) {
  const approvals = new Map();
  for (const path of COHORT) approvals.set(path, new Set(ENGINES));
  for (const row of cohorts) {
    if (typeof row.path !== 'string' || !row.support || typeof row.reason !== 'string') throw new Error('invalid cohort record');
    const engines = approvals.get(row.path) ?? new Set();
    for (const engine of ENGINES) {
      if (!['reviewed', 'unsupported'].includes(row.support[engine])) throw new Error(`invalid ${engine} support for ${row.path}`);
      if (row.support[engine] === 'reviewed') engines.add(engine);
    }
    approvals.set(row.path, engines);
  }
  const variants = [];
  for (const file of files) for (const variant of file.variants) {
    const allowed = approvals.get(file.path) ?? new Set();
    const standardUrl = variant.url === `/${file.path}`;
    // Generated window wrapper paths may be dispatched once a matching worker
    // is integrated. Worker, service worker, query and fragment variants stay
    // unsupported until their host behavior is modeled.
    const generatedWindow = /\.(?:any|window)\.js$/.test(file.path) &&
      variant.url === `/${file.path.replace(/\.js$/, '.html')}`;
    const supportedFormat = file.type === 'testharness' && (standardUrl || generatedWindow);
    const support = {};
    for (const engine of ENGINES) support[engine] = supportedFormat && allowed.has(engine) ? 'reviewed' : 'unsupported';
    variants.push({ source: file.path, type: file.type, url: variant.url, metadata: variant.metadata, support });
  }
  return variants;
}

export async function readCohorts(directory) {
  let names;
  try { names = readdirSync(directory).filter(x => x.endsWith('.mjs') && !x.endsWith('.test.mjs')).sort(); }
  catch (error) { if (error.code === 'ENOENT') return []; throw error; }
  const cases = [];
  for (const name of names) {
    const module = await import(pathToFileURL(join(directory, name)).href);
    if (!Array.isArray(module.CASES)) throw new Error(`cohort missing CASES: ${name}`);
    cases.push(...module.CASES);
  }
  return cases;
}

async function cli(args) {
  const index = args.indexOf('--wpt');
  if (index < 0 || !args[index + 1]) throw new Error('Usage: node harness/dom-wpt/battery-plan.mjs --wpt /path/to/wpt [--full]');
  const root = realpathSync(args[index + 1]);
  const path = fileURLToPath(new URL('./official-dom-manifest.json', import.meta.url));
  const files = loadOfficialManifest(path, root);
  const variants = plan(files, await readCohorts(fileURLToPath(new URL('./cohorts', import.meta.url))));
  const counts = {};
  for (const suite of ['dom', 'domxpath', 'css/selectors']) {
    const rows = variants.filter(row => row.source.startsWith(`${suite}/`));
    const testharness = rows.filter(row => row.type === 'testharness');
    counts[suite] = { variants: rows.length, testharness: testharness.length };
    for (const engine of ENGINES) counts[suite][engine] = { reviewed: testharness.filter(row => row.support[engine] === 'reviewed').length, unsupported: testharness.filter(row => row.support[engine] === 'unsupported').length };
  }
  console.log(JSON.stringify({ kind: 'WPT execution plan; no tests executed', counts, ...(args.includes('--full') ? { variants } : {}) }, null, 2));
}
if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) await cli(process.argv.slice(2));
