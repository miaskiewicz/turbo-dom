// Run only reviewed synchronous event fixtures with their authored HTML in the
// native browser-env document probe. Parser-time-sensitive files remain unsupported.
import { mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve, sep } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { documentScripts } from './browser-env-document.mjs';
import { makeGeneratedProbe } from './browser-env-generated.mjs';
import { assertSynchronousSource } from './generated-window.mjs';
import { CASES } from './cohorts/events.mjs';
import { EVENT_PATH_REMOVED, WINDOW_EXTENDS_EVENT_TARGET } from './cohorts/event-path-removed.mjs';

// The source's test scripts run after its authored DOM. Files depending on
// parser-time lifecycle, asynchronous callbacks, or host-only MessageChannel
// remain outside this adapter.
export const EVENT_DOCUMENT_CASES = Object.freeze([EVENT_PATH_REMOVED, WINDOW_EXTENDS_EVENT_TARGET, ...CASES.filter(row => row.support.browserEnv === 'reviewed' && row.path.endsWith('.html')).map(row => row.path)]);
const allowed = new Set(EVENT_DOCUMENT_CASES);
function within(root, item) {
  const path = realpathSync(resolve(root, item));
  if (!path.startsWith(root + sep)) throw new Error('resource outside WPT root');
  return path;
}
function unsupported(file, reason) {
  process.stdout.write(JSON.stringify({ file, outcome: 'unsupported', reason, results: [] }));
}
function cli([rootArg, file, executable]) {
  if (!rootArg || !file || !executable) throw new Error('usage: events-document-worker.mjs WPT_ROOT SOURCE DOCUMENT_PROBE');
  if (!allowed.has(file)) { unsupported(file, 'fixture has not been reviewed for the event document adapter'); return; }
  const root = realpathSync(rootArg);
  const html = readFileSync(within(root, file), 'utf8');
  let blocks;
  try { blocks = documentScripts(html); }
  catch (error) { unsupported(file, error.message); return; }
  const scripts = [];
  for (const { source, inline } of blocks) {
    if (source === '/resources/testharnessreport.js') continue;
    const item = !source ? null : source.startsWith('/') ? source.slice(1) : join(dirname(file), source);
    const script = item ? readFileSync(within(root, item), 'utf8') : inline;
    if (source !== '/resources/testharness.js') {
      try { assertSynchronousSource(script); }
      catch (error) { unsupported(file, error.message); return; }
    }
    scripts.push(script);
  }
  const dir = mkdtempSync(join(tmpdir(), 'turbo-dom-wpt-events-'));
  try {
    const probe = join(dir, 'probe.js'), document = join(dir, 'fixture.html');
    writeFileSync(probe, makeGeneratedProbe(scripts));
    writeFileSync(document, html);
    const run = spawnSync(executable, [probe, document], { encoding: 'utf8', timeout: 12000, maxBuffer: 8 * 1024 * 1024 });
    if (run.error || run.status !== 0) throw new Error(run.error?.message || run.stderr || `exit ${run.status}`);
    const data = JSON.parse(run.stdout);
    process.stdout.write(JSON.stringify({ file, host: run.stderr.trim(), ...data }));
  } finally { rmSync(dir, { recursive: true, force: true }); }
}
if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) cli(process.argv.slice(2));
