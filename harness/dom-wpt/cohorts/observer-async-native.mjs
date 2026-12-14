import { NPM_OBSERVER_ASYNC } from '../observer-npm-evidence.mjs';
// Real V8 microtasks and zero-delay tasks in the bounded virtual clock host.
// Results stay provisional until a real browser task host confirms them.
export const OBSERVER_ASYNC_NATIVE = Object.freeze([
  'dom/nodes/MutationObserver-callback-order.window.js',
  'dom/nodes/MutationObserver-transient-registered-observers.window.js',
  'dom/nodes/moveBefore/mutation-observer-moved-subtree.window.js',
]);
export const CASES = Object.freeze(OBSERVER_ASYNC_NATIVE.map(path => ({
  path,
  support:{npm:NPM_OBSERVER_ASYNC.includes(path)?'unsupported':'unreviewed',browserEnv:'reviewed',chrome:'unreviewed'},
  variants:NPM_OBSERVER_ASYNC.includes(path) ? [{url:'/'+path.replace(/\.js$/,'.html'),support:{npm:'unsupported',browserEnv:'unreviewed',chrome:'unreviewed'},reason:'npm observer sentinel must prove the intended callback assertion.'}] : [],
  reason:'Exact observer test; native virtual timers and npm split-Window/Node microtasks remain provisional.',
})));
