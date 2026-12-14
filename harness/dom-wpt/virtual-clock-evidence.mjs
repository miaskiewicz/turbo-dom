import { OBSERVER_AUTHORED_BLOBS, TAKE_RECORDS } from './cohorts/observer-authored-async.mjs';
import { REVIEWED_ASYNC_BLOBS } from './generated-window.mjs';
import { SOURCE as ABORT_SOURCE } from './abort-any-window.mjs';
import { OBSERVABLE_ASYNC_CASES } from './cohorts/observable-async-window.mjs';

// Only routes that actually run in a virtual host require this evidence.
// The npm passive-event adapter is synchronous and is not included here.
export function expectsVirtualClock(engine, source) {
  return engine === 'browserEnv' && (Object.hasOwn(REVIEWED_ASYNC_BLOBS, source) || Object.hasOwn(OBSERVER_AUTHORED_BLOBS, source) || source === ABORT_SOURCE)
    || engine === 'npm' && OBSERVABLE_ASYNC_CASES.includes(source);
}
export function validVirtualClock(engine, row) {
  if (engine === 'browserEnv' && row.file === TAKE_RECORDS) return row.clock === 'virtual' && row.observerHost?.scriptCheckpoints === 'virtual-tasks-with-microtask-drain';
  return !expectsVirtualClock(engine, row.file) || row.clock === 'virtual';
}
