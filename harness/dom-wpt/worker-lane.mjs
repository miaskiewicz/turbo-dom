// WPT Worker lane shim for turbo-dom.
//
// Runs a WPT `.any.js` test body in a Node `worker_threads` Worker and
// returns the subtest array (same shape the window lane uses).
//
// Scope: the shim is a NODE-WORKER host. It is NOT a browser Dedicated
// Worker — it offers the subset of the testharness surface that the
// pinned bodies actually use (test / async_test / promise_test, the
// common assert_* family, `setup`, `done`), relies on Node's own
// AbortSignal / Event / EventTarget / MessageChannel globals, and
// reports every subtest as {name, status, message} where status is one
// of "PASS" | "FAIL" | "TIMEOUT" | "NOTRUN".
//
// The shim lives under harness/dom-wpt/ (not src/), so it is covered by
// the WPT pinned-gate self-consistency contract, not src/ lint or
// complexity gates.

import { Worker } from "node:worker_threads";
import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

export const WORKER_LANE_VERSION = 1;
export const WORKER_LANE_ID = "turbo-dom.wpt.worker-lane.v1";

// Default hard ceiling. One pilot subtest schedules a 2000 ms
// step_timeout, so an 8000 ms ceiling is enough for Wave 4 batches
// without letting a hung body stall the gate.
const DEFAULT_TIMEOUT_MS = 8000;

// The worker bootstrap. Installs a minimal testharness surface on
// `self` / `globalThis`, evaluates the pinned source, waits for every
// async test to settle (or hit the shim timeout), then posts the
// subtest array back to the parent as a single message.
const WORKER_BOOTSTRAP = `
const { parentPort, workerData } = require('node:worker_threads');

const subtests = [];
const seen = new Set();
function record(name, status, message) {
  if (seen.has(name)) return;
  seen.add(name);
  subtests.push({
    name,
    status,
    message: message == null ? null : String(message),
  });
}

class AssertionError extends Error {
  constructor(m) { super(m); this.name = 'AssertionError'; }
}

function describe(v) {
  try {
    if (v === undefined) return 'undefined';
    if (v === null) return 'null';
    if (typeof v === 'string') return JSON.stringify(v);
    if (typeof v === 'bigint') return String(v) + 'n';
    if (typeof v === 'number' || typeof v === 'boolean') return String(v);
    if (typeof v === 'symbol') return v.toString();
    return JSON.stringify(v);
  } catch { return String(v); }
}

function assert_true(actual, msg) {
  if (actual !== true) throw new AssertionError((msg ? msg + ': ' : '') + 'expected true, got ' + describe(actual));
}
function assert_false(actual, msg) {
  if (actual !== false) throw new AssertionError((msg ? msg + ': ' : '') + 'expected false, got ' + describe(actual));
}
function assert_equals(actual, expected, msg) {
  if (!Object.is(actual, expected)) {
    throw new AssertionError((msg ? msg + ': ' : '') + 'expected ' + describe(expected) + ' but got ' + describe(actual));
  }
}
function assert_not_equals(actual, expected, msg) {
  if (Object.is(actual, expected)) {
    throw new AssertionError((msg ? msg + ': ' : '') + 'got disallowed value ' + describe(actual));
  }
}
function assert_unreached(msg) {
  throw new AssertionError(msg || 'reached unreachable code');
}
function assert_throws_js(ctor, fn, msg) {
  try { fn(); }
  catch (e) {
    if (e instanceof ctor) return;
    throw new AssertionError((msg ? msg + ': ' : '') + 'wrong error type: ' + (e && e.name));
  }
  throw new AssertionError((msg ? msg + ': ' : '') + 'expected to throw');
}
function assert_throws_dom(code, fn, msg) {
  try { fn(); }
  catch (e) {
    if (e && (e.name === code || e.code === code)) return;
    throw new AssertionError((msg ? msg + ': ' : '') + 'wrong DOM error: ' + (e && e.name));
  }
  throw new AssertionError((msg ? msg + ': ' : '') + 'expected to throw');
}
function assert_array_equals(actual, expected, msg) {
  if (!Array.isArray(actual) || actual.length !== expected.length) {
    throw new AssertionError((msg ? msg + ': ' : '') + 'array length mismatch');
  }
  for (let i = 0; i < actual.length; i++) {
    if (!Object.is(actual[i], expected[i])) {
      throw new AssertionError((msg ? msg + ': ' : '') + 'array element ' + i + ' mismatch');
    }
  }
}
function assert_in_array(actual, array, msg) {
  if (!array.includes(actual)) throw new AssertionError((msg ? msg + ': ' : '') + 'value ' + describe(actual) + ' not in array');
}

const PENDING = new Set();
let doneCalled = false;
let completed = false;

function postComplete(reason) {
  if (completed) return;
  completed = true;
  parentPort.postMessage({ kind: 'complete', reason, subtests });
}

function tryComplete() {
  if (completed) return;
  if (!doneCalled && PENDING.size === 0) {
    // synchronous phase ended; let microtasks settle
    queueMicrotask(() => { if (PENDING.size === 0) postComplete('drained'); });
  }
}

function test(fn, name) {
  try {
    const t = {
      step_func(f) { return (...args) => f(...args); },
      step_func_done(f) { return (...args) => { if (f) f(...args); }; },
      step(f) { return f(); },
      done() {},
      unreached_func(m) { return () => { throw new AssertionError(m || 'unreached'); }; },
      add_cleanup() {},
    };
    fn(t);
    record(name, 'PASS');
  } catch (e) {
    record(name, 'FAIL', e && e.message);
  }
  tryComplete();
}

function async_test(fn, name) {
  PENDING.add(name);
  let settled = false;
  let timeoutHandle = null;
  function settle(status, message) {
    if (settled) return;
    settled = true;
    if (timeoutHandle) clearTimeout(timeoutHandle);
    PENDING.delete(name);
    record(name, status, message);
    tryComplete();
  }
  const t = {
    step_func(f) { return (...args) => { try { f(...args); } catch (e) { settle('FAIL', e && e.message); } }; },
    step_func_done(f) {
      return (...args) => {
        try { if (f) f(...args); settle('PASS'); }
        catch (e) { settle('FAIL', e && e.message); }
      };
    },
    step(f) { try { return f(); } catch (e) { settle('FAIL', e && e.message); } },
    step_timeout(fn, ms) {
      timeoutHandle = setTimeout(() => {
        try { fn(); } catch (e) { settle('FAIL', e && e.message); }
      }, ms);
    },
    done() { settle('PASS'); },
    unreached_func(m) { return () => settle('FAIL', m || 'unreached'); },
    add_cleanup() {},
  };
  try { fn(t); } catch (e) { settle('FAIL', e && e.message); }
}

function promise_test(fn, name) {
  PENDING.add(name);
  const t = {
    step_func(f) { return (...args) => f(...args); },
    step(f) { return f(); },
    add_cleanup() {},
    unreached_func(m) { return () => { throw new AssertionError(m || 'unreached'); }; },
  };
  Promise.resolve()
    .then(() => fn(t))
    .then(
      () => record(name, 'PASS'),
      (e) => record(name, 'FAIL', e && e.message),
    )
    .finally(() => { PENDING.delete(name); tryComplete(); });
}

function setup(_opts) {}
function done() {
  doneCalled = false; // explicit done() ends the shim
  // Flush pending async tests as TIMEOUT? No — pinned bodies that call
  // done() do so after their own tests finish. Record whatever is
  // outstanding as NOTRUN and complete.
  for (const n of PENDING) record(n, 'NOTRUN', 'pending at done()');
  PENDING.clear();
  postComplete('explicit-done');
}

function fetch_tests_from_worker() {
  // Not supported in the shim; pinned bodies do not nest workers.
  throw new AssertionError('fetch_tests_from_worker not supported in worker-lane shim');
}

const api = {
  test, async_test, promise_test, setup, done,
  assert_true, assert_false, assert_equals, assert_not_equals,
  assert_unreached, assert_throws_js, assert_throws_dom,
  assert_array_equals, assert_in_array,
  fetch_tests_from_worker,
};

// Install on self and globalThis. WPT bodies that opt into the
// dedicatedworker META:global expect self to exist and to carry the
// harness. In Node worker_threads, globalThis has no self by default.
globalThis.self = globalThis;
for (const [k, v] of Object.entries(api)) {
  globalThis[k] = v;
  self[k] = v;
}
self.GLOBAL = {
  isWindow() { return false; },
  isWorker() { return true; },
  isShadowRealm() { return false; },
};

// Report uncaught exceptions as a harness-level failure.
process.on('uncaughtException', (err) => {
  record('__uncaught__', 'FAIL', err && (err.stack || err.message));
  postComplete('uncaught');
});
process.on('unhandledRejection', (reason) => {
  record('__unhandled_rejection__', 'FAIL', reason && (reason.stack || String(reason)));
});

try {
  // Evaluate the pinned source in the global scope.
  const indirectEval = eval;
  indirectEval(workerData.source);
} catch (e) {
  record('__eval__', 'FAIL', e && (e.stack || e.message));
  postComplete('eval-error');
}

// Give the body a tick to register its tests, then settle synchronously
// if nothing async is pending.
queueMicrotask(() => tryComplete());
`;

/**
 * Run a pinned `.any.js` body in a Node Worker and return its subtests.
 *
 * @param {object} opts
 * @param {string} opts.source UTF-8 source of the `.any.js` body.
 * @param {number} [opts.timeoutMs]
 * @returns {Promise<{
 *   status: 'OK' | 'TIMEOUT' | 'ERROR',
 *   subtests: Array<{ name: string, status: string, message: string | null }>,
 *   durationMs: number,
 *   reason?: string,
 * }>}
 */
export function runWorkerLane(opts) {
  const { source, timeoutMs = DEFAULT_TIMEOUT_MS } = opts;
  if (typeof source !== "string") {
    return Promise.reject(new TypeError("source must be a string"));
  }
  const start = Date.now();
  return new Promise((resolveP) => {
    let settled = false;
    const worker = new Worker(WORKER_BOOTSTRAP, {
      eval: true,
      workerData: { source },
    });
    const timer = setTimeout(() => {
      if (settled) return;
      settled = true;
      worker.terminate().finally(() => {
        resolveP({
          status: "TIMEOUT",
          subtests: [],
          durationMs: Date.now() - start,
          reason: `shim timeout at ${timeoutMs}ms`,
        });
      });
    }, timeoutMs);
    worker.on("message", (msg) => {
      if (settled) return;
      if (msg && msg.kind === "complete") {
        settled = true;
        clearTimeout(timer);
        const subtests = Array.isArray(msg.subtests) ? msg.subtests : [];
        worker.terminate().finally(() => {
          resolveP({
            status: "OK",
            subtests,
            durationMs: Date.now() - start,
            reason: msg.reason,
          });
        });
      }
    });
    worker.on("error", (err) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      resolveP({
        status: "ERROR",
        subtests: [],
        durationMs: Date.now() - start,
        reason: err && (err.stack || err.message),
      });
    });
    worker.on("exit", (code) => {
      if (settled) {
        return;
      }
      settled = true;
      clearTimeout(timer);
      resolveP({
        status: "ERROR",
        subtests: [],
        durationMs: Date.now() - start,
        reason: `worker exited with code ${code} before completion`,
      });
    });
  });
}

/**
 * Convenience: resolve a pinned `.any.js` path under wpt-resources/ and
 * run it through the Worker shim.
 */
export function runWorkerLaneFromResource(relPath, opts = {}) {
  const here = dirname(fileURLToPath(import.meta.url));
  const absPath = resolve(here, "wpt-resources", relPath);
  const source = readFileSync(absPath, "utf8");
  return runWorkerLane({ ...opts, source });
}
