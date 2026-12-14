import { createHash } from 'node:crypto';
import { execFileSync, spawnSync } from 'node:child_process';
import { readFileSync, realpathSync, readdirSync } from 'node:fs';
import { COHORT } from './cohort.mjs';
import { resultOutcome } from './result-status.mjs';
import { dirname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const PIN = 'e4262470e942d456c363f674c6b5eec749845aca';
const DEFAULT_FILES = COHORT;
const args = process.argv.slice(2);
const rootArg = args.indexOf('--wpt');
const chromeArg = args.indexOf('--chrome');
const playwrightArg = args.indexOf('--playwright');
const browserEnvArg = args.indexOf('--browser-env');
if (browserEnvArg >= 0 && chromeArg >= 0) throw new Error('select one engine');
const browserEnv = browserEnvArg >= 0 ? realpathSync(args[browserEnvArg + 1]) : null;
if ((chromeArg < 0) !== (playwrightArg < 0)) throw new Error('--chrome and --playwright must be supplied together');
const chrome = chromeArg >= 0 ? realpathSync(args[chromeArg + 1]) : null;
const playwright = playwrightArg >= 0 ? realpathSync(args[playwrightArg + 1]) : null;
if (chrome && createHash('sha256').update(readFileSync(chrome)).digest('hex') !== '61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97') throw new Error('Chrome executable does not match the repository 158 pin');
if (rootArg < 0 || !args[rootArg + 1]) throw new Error('Usage: node harness/dom-wpt/run.mjs --wpt /path/to/pinned/wpt [test-file ...]');
const root = realpathSync(args[rootArg + 1]);
const consumed = new Set([rootArg, rootArg + 1]);
for (const index of [chromeArg, playwrightArg, browserEnvArg]) if (index >= 0) { consumed.add(index); consumed.add(index + 1); }
const files = args.filter((_, i) => !consumed.has(i));
if (!files.length) files.push(...DEFAULT_FILES);
const head = execFileSync('git', ['-C', root, 'rev-parse', 'HEAD'], { encoding: 'utf8' }).trim();
if (head !== PIN) throw new Error(`WPT revision ${head} differs from pinned ${PIN}`);
const dirty = execFileSync('git', ['-C', root, 'status', '--porcelain', '--untracked-files=no'], { encoding: 'utf8' });
if (dirty) throw new Error('WPT checkout has tracked changes');
const repo = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const worker = resolve(repo, chrome ? 'harness/dom-wpt/chrome-worker.mjs' : browserEnv ? 'harness/dom-wpt/browser-env-worker.mjs' : 'harness/dom-wpt/worker.mjs');
const reports = [];
for (const file of files) {
  if (!/^dom\/[A-Za-z0-9_./-]+\.html$/.test(file) || file.split('/').includes('..')) throw new Error(`Unsupported WPT path: ${file}`);
  if (!DEFAULT_FILES.includes(file)) {
    reports.push({ file, outcome: 'unsupported', reason: 'fixture has not been reviewed for this adapter', results: [] });
    continue;
  }
  let hash, resources;
  try {
    execFileSync('git', ['-C', root, 'ls-files', '--error-unmatch', '--', file], { stdio: 'ignore' });
    const path = realpathSync(resolve(root, file));
    if (!path.startsWith(root + '/')) throw new Error('test outside WPT root');
    const source = readFileSync(path, 'utf8');
    hash = createHash('sha256').update(source).digest('hex');
    resources = {};
    for (const [, attrs] of source.matchAll(/<script\b([^>]*)>[\s\S]*?<\/script\s*>/gi)) {
      const match = /\bsrc\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))/i.exec(attrs);
      if (!match) continue;
      const src = match[1] ?? match[2] ?? match[3];
      const item = src.startsWith('/') ? src.slice(1) : join(dirname(file), src);
      const target = realpathSync(resolve(root, item));
      if (!target.startsWith(root + sep)) throw new Error('resource outside WPT root');
      const name = relative(root, target).split(sep).join('/');
      execFileSync('git', ['-C', root, 'ls-files', '--error-unmatch', '--', name], { stdio: 'ignore' });
      resources[name] = createHash('sha256').update(readFileSync(target)).digest('hex');
    }
  } catch (error) {
    reports.push({ file, outcome: 'harness-error', error: `Cannot read tracked WPT file: ${error.message}`, results: [] });
    continue;
  }
  const expected = { [file]: hash, ...resources };
  const run = spawnSync(process.execPath, [worker, root, file, ...(chrome ? [chrome, playwright] : browserEnv ? [browserEnv] : []), ...(!browserEnv ? [JSON.stringify(expected)] : [])], { encoding: 'utf8', timeout: 15000, maxBuffer: 8 * 1024 * 1024 });
  try {
    if (run.error || run.status !== 0) throw new Error(run.error?.message || run.stderr || `exit ${run.status}`);
    const result = JSON.parse(run.stdout);
    const observed = result.resources;
    const same = observed && JSON.stringify(Object.keys(observed).sort()) === JSON.stringify(Object.keys(expected).sort()) && Object.keys(expected).every(key => observed[key] === expected[key]);
    if (!browserEnv && !same) reports.push({ file, hash, resources:expected, ...result, observedResources:observed ?? null, resourceMismatch:true, outcome:'harness-error', reason:'worker resource mismatch' });
    else reports.push({ file, hash, resources, ...result, outcome: resultOutcome(result) });
  } catch (error) {
    reports.push({ file, hash, outcome: run.error?.code === 'ETIMEDOUT' ? 'timeout' : 'harness-error', error: error.message, results: [] });
  }
}
const totals = { files: reports.length, completed: 0, harnessErrors: 0, timeouts: 0, unsupported: 0, pass: 0, fail: 0, other: 0 };
for (const report of reports) {
  if (report.outcome === 'complete') totals.completed++;
  else if (report.outcome === 'timeout') totals.timeouts++;
  else if (report.outcome === 'unsupported') totals.unsupported++;
  else totals.harnessErrors++;
  for (const result of report.results) {
    if (result.status === 0) totals.pass++;
    else if (result.status === 1) totals.fail++;
    else totals.other++;
  }
}
const worktreeStatus = execFileSync('git', ['-C', repo, 'status', '--porcelain', '--untracked-files=all'], { encoding: 'utf8' });
const trackedDiff = execFileSync('git', ['-C', repo, 'diff', '--binary', 'HEAD'], { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 });
const addons = readdirSync(repo).filter(name => name.endsWith('.node')).sort().map(name => ({ name, sha256: createHash('sha256').update(readFileSync(resolve(repo, name))).digest('hex') }));
console.log(JSON.stringify({ sourceState: { dirty: Boolean(worktreeStatus), status: worktreeStatus, trackedDiffSha256: createHash('sha256').update(trackedDiff).digest('hex'), addons, note: 'Untracked source content and binary-to-source identity are not proven by these hashes.' }, suite: 'WPT DOM selected files', revision: PIN, engine: chrome ? 'Chrome 158' : browserEnv ? 'browser-env synchronous adapter' : 'npm runtime', node: process.version, implementation: execFileSync('git', ['-C', repo, 'rev-parse', 'HEAD'], { encoding: 'utf8' }).trim(), ...(browserEnv ? { probeSha256: createHash('sha256').update(readFileSync(browserEnv)).digest('hex'), probeNote: 'Build source identity must be verified separately.' } : {}), totals, reports }, null, 2));
if (totals.harnessErrors || totals.timeouts || totals.unsupported) process.exitCode = 2;
