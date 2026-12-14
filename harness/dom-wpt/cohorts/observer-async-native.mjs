// Real V8 microtasks and zero-delay tasks in the bounded virtual clock host.
// Results stay provisional until a real browser task host confirms them.
export const OBSERVER_ASYNC_NATIVE = Object.freeze([
  'dom/nodes/MutationObserver-callback-order.window.js',
  'dom/nodes/MutationObserver-transient-registered-observers.window.js',
  'dom/nodes/moveBefore/mutation-observer-moved-subtree.window.js',
]);
export const CASES = Object.freeze(OBSERVER_ASYNC_NATIVE.map(path => ({
  path,
  support:{npm:'unreviewed',browserEnv:'reviewed',chrome:'unreviewed'},
  reason:'Exact synchronous-setup observer test; bounded virtual timer outcomes require confirmation.',
})));
