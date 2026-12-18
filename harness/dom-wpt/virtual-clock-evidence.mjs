import {SCRIPT_TREE_SOURCES} from './next50-script-tree.mjs';
import {NEXT50_RESOURCE_FRAME_SOURCES} from './next50-resource-frames.mjs';
import {NEXT50_EVENT_SOURCES} from './next50-events.mjs';
import {NEXT50_BLANK_FRAME_SOURCES} from './next50-blank-frames.mjs';
import {OBSERVER_NEXT50_BLOBS} from './cohorts/observer-next50.mjs';
import { OBSERVER_AUTHORED_BLOBS, TAKE_RECORDS } from './cohorts/observer-authored-async.mjs';
import { REVIEWED_ASYNC_BLOBS } from './generated-window.mjs';
import { SOURCE as ABORT_SOURCE } from './abort-any-window.mjs';

// Only routes that actually run in a virtual host require this evidence.
// The npm passive-event adapter is synchronous and is not included here.
export function expectsVirtualClock(engine, source) {
  return engine === 'browserEnv' && (Object.hasOwn(SCRIPT_TREE_SOURCES,source) || Object.hasOwn(NEXT50_RESOURCE_FRAME_SOURCES,source) || Object.hasOwn(NEXT50_EVENT_SOURCES,source) || Object.hasOwn(NEXT50_BLANK_FRAME_SOURCES,source) || Object.hasOwn(OBSERVER_NEXT50_BLOBS, source) || Object.hasOwn(REVIEWED_ASYNC_BLOBS, source) || Object.hasOwn(OBSERVER_AUTHORED_BLOBS, source) || source === ABORT_SOURCE)
;
}
export function validVirtualClock(engine, row) {
  if (engine === 'browserEnv' && (row.file === TAKE_RECORDS || Object.hasOwn(OBSERVER_NEXT50_BLOBS,row.file))) return row.clock === 'virtual' && row.observerHost?.scriptCheckpoints === 'virtual-tasks-with-microtask-drain';
  return !expectsVirtualClock(engine, row.file) || row.clock === 'virtual';
}
