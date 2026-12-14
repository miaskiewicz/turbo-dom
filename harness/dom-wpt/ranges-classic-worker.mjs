// Run only reviewed Range fixtures in a host compiling each classic script in
// order in the same V8 global. A script failure is a harness error; this host
// deliberately does not emulate Window error events or async work.
import { mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve, sep } from 'node:path';
import { tmpdir } from 'node:os';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { documentScripts } from './browser-env-document.mjs';
import { assertSynchronousSource } from './generated-window.mjs';
import { RANGE_CLASSIC_CASES, CLASSIC_ADAPTED_CASES } from './cohorts/range-classic.mjs';
import { SOURCE as OPAQUE_HELPER_SOURCE, isReviewedSource, isReviewedHelper } from './cohorts/opaque-unsupported-helper.mjs';

function within(root, item) {
  const path = realpathSync(resolve(root, item));
  if (!path.startsWith(root + sep)) throw new Error('resource outside WPT root');
  return path;
}
function cli([rootArg, file, executable]) {
  if (!rootArg || !file || !executable) throw new Error('usage: ranges-classic-worker WPT_ROOT SOURCE CLASSIC_PROBE');
  if (!RANGE_CLASSIC_CASES.includes(file)) { process.stdout.write(JSON.stringify({ file, outcome:'unsupported', reason:'unreviewed fixture', results:[], complete:null })); return; }
  const root = realpathSync(rootArg), html = readFileSync(within(root, file), 'utf8'), scripts = [];
  if (file === OPAQUE_HELPER_SOURCE && !isReviewedSource(file, html)) { process.stdout.write(JSON.stringify({file, outcome:'unsupported', reason:'unreviewed fixture bytes', results:[], complete:null})); return; }
  for (const {source, inline} of documentScripts(html)) {
    if (source === '/resources/testharnessreport.js') continue;
    const item = !source ? null : source.startsWith('/') ? source.slice(1) : join(dirname(file), source);
    const script = item ? readFileSync(within(root, item), 'utf8') : inline;
    if (source !== '/resources/testharness.js' && !isReviewedHelper(file, html, item, script)) {
      try {
        assertSynchronousSource(script);
        if (/\bdocument\.(?:write|writeln|currentScript)\b|\b(?:requestAnimationFrame|onerror|unhandledrejection)\b/.test(script)) throw new Error('unsupported parser, timing or global error behavior');
      } catch (error) {
        process.stdout.write(JSON.stringify({file, outcome:'unsupported', reason:error.message, results:[], complete:null})); return;
      }
    }
    scripts.push(script);
  }
  const dir = mkdtempSync(join(tmpdir(), 'turbo-dom-wpt-classic-'));
  try {
    const probe = join(dir, 'scripts.json'), document = join(dir, 'fixture.html');
    writeFileSync(probe, JSON.stringify(scripts)); writeFileSync(document, html);
    const run = spawnSync(executable, [probe, document], {encoding:'utf8', timeout:12000, maxBuffer:8 * 1024 * 1024});
    if (run.error?.code === 'ETIMEDOUT') { process.stdout.write(JSON.stringify({file, outcome:'timeout', reason:'native probe timed out', results:[], complete:null})); return; }
    if (run.error || run.status !== 0) { process.stdout.write(JSON.stringify({file, outcome:'harness-error', reason:run.error?.message || run.stderr || `exit ${run.status}`, results:[], complete:null})); return; }
    const data = JSON.parse(run.stdout);
    process.stdout.write(JSON.stringify({file, host:run.stderr.trim(), ...(CLASSIC_ADAPTED_CASES.includes(file) ? {classicHost:{model:'preparsed-document-output-suppressed'}} : {}), ...data}));
  } finally { rmSync(dir, {recursive:true, force:true}); }
}
if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) cli(process.argv.slice(2));
