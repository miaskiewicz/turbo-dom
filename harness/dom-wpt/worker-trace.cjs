// Separate fd keeps diagnostics out of the worker's JSON report.
const childProcess = require('node:child_process');
const {writeSync} = require('node:fs');
const {syncBuiltinESMExports} = require('node:module');
const {performance} = require('node:perf_hooks');

const start = performance.now();
function trace(stage, detail = {}) {
  try { writeSync(3, JSON.stringify({stage, elapsedMs:Math.round(performance.now()-start), ...detail})+'\n'); } catch {}
}
trace('started', {pid:process.pid});
const spawnSync = childProcess.spawnSync;
childProcess.spawnSync = function(executable, args, options) {
  trace('probe-start', {executable, timeoutMs:options?.timeout ?? null});
  const result = spawnSync.apply(this, arguments);
  for (const line of String(result.stderr ?? '').split('\n')) {
    if (line.startsWith('turbo-dom-wpt-conformance:')) {
      try { trace('dom-conformance', JSON.parse(line.slice('turbo-dom-wpt-conformance:'.length))); } catch {}
    }
  }
  trace('probe-end', {status:result.status, signal:result.signal, errorCode:result.error?.code ?? null});
  return result;
};
const spawn = childProcess.spawn;
childProcess.spawn = function(executable, args, options) {
  const child = spawn.apply(this, arguments);
  const config = Array.isArray(args) ? options : args;
  trace('child-start', {executable, detached:config?.detached === true});
  return child;
};
syncBuiltinESMExports();
process.on('exit', code => trace('exit', {code, usage:process.resourceUsage()}));

// Run registered exit cleanup, including Playwright's browser process cleanup.
process.prependOnceListener('SIGTERM', () => process.exit(143));
