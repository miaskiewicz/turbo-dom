import { EventTarget, fireAbortEvent } from './events.mjs';
import { signalStates, signalAborted, signalSubscription } from './abort-signal-state.mjs';
const token = {}, controllers = new WeakMap();
const HostDOMException = globalThis.DOMException;
const hostSetTimeout = globalThis.setTimeout;
function stateOf(signal) {
  const state = signalStates.get(signal);
  if (!state) throw new TypeError('Illegal invocation');
  return state;
}
function makeSignal() { return new AbortSignal(token); }
function abortReason(reason) { return reason === undefined ? new HostDOMException('signal is aborted without reason', 'AbortError') : reason; }
function sourcesOf(signal) {
  const state = stateOf(signal);
  return state.sources === null ? [signal] : state.sources;
}
function runAbortSteps(signal) {
  const state = stateOf(signal);
  for (const algorithm of state.algorithms) algorithm();
  state.algorithms.clear();
  fireAbortEvent(signal);
  state.retain?.();
}
function abortSignal(signal, reason) {
  const state = stateOf(signal);
  if (state.aborted) return;
  state.aborted = true; state.reason = reason;
  const dependents = [];
  for (const ref of state.dependents) {
    const dependent = ref.deref();
    if (!dependent) { state.dependents.delete(ref); continue; }
    const target = stateOf(dependent);
    if (target.aborted) continue;
    target.aborted = true; target.reason = reason;
    dependents.push(dependent);
  }
  state.dependents.clear(); state.activeDependents.clear();
  runAbortSteps(signal);
  for (const dependent of dependents) runAbortSteps(dependent);
}
export class AbortSignal extends EventTarget {
  constructor(key) {
    if (key !== token) throw new TypeError('Illegal constructor');
    super();
    signalStates.set(this, { aborted: false, reason: undefined, algorithms: new Set(), dependents: new Set(), activeDependents: new Set(), listenerCount: 0, sources: null, handler: null, handlerListener: null });
  }
  get aborted() { return stateOf(this).aborted; }
  get reason() { return stateOf(this).reason; }
  throwIfAborted() { const state = stateOf(this); if (state.aborted) throw state.reason; }
  get onabort() { return stateOf(this).handler; }
  set onabort(value) {
    const state = stateOf(this);
    state.handler = typeof value === 'function' || (value !== null && typeof value === 'object') ? value : null;
    if (state.handler && !state.handlerListener) {
      state.handlerListener = event => { if (typeof state.handler === 'function') state.handler.call(this, event); };
      super.addEventListener('abort', state.handlerListener);
    } else if (!state.handler && state.handlerListener) {
      super.removeEventListener('abort', state.handlerListener); state.handlerListener = null;
    }
  }
  static abort(reason) {
    const signal = makeSignal(), state = stateOf(signal);
    state.aborted = true; state.reason = abortReason(reason);
    return signal;
  }
  static timeout(milliseconds) {
    const delay = +milliseconds;
    if (!Number.isFinite(delay) || delay < 0 || delay >= 2 ** 64) throw new TypeError('Timeout is out of range');
    const signal = makeSignal();
    // Long delays must not overflow the host's signed 32-bit timer range.
    let left = Math.trunc(delay);
    const tick = () => {
      const part = Math.min(left, 2147483647); left -= part;
      hostSetTimeout(() => left > 0 ? tick() : abortSignal(signal, new HostDOMException('signal timed out', 'TimeoutError')), part);
    };
    tick(); return signal;
  }
  static any(signals) {
    if (signals == null || typeof signals[Symbol.iterator] !== 'function') throw new TypeError('Expected iterable signals');
    const list = Array.from(signals);
    for (const signal of list) signalAborted(signal);
    const result = makeSignal(), state = stateOf(result);
    state.sources = new Set();
    for (const signal of list) {
      if (signalAborted(signal)) {
        state.aborted = true; state.reason = signal.reason; return result;
      }
    }
    for (const signal of list) {
      if (!signalStates.has(signal)) {
        state.sources.add(signal);
        continue;
      }
      for (const source of sourcesOf(signal)) state.sources.add(source);
    }
    state.retain = () => {
      for (const source of state.sources) {
        if (!signalStates.has(source)) continue;
        const active = stateOf(source).activeDependents;
        if (!state.aborted && (state.listenerCount > 0 || state.algorithms.size > 0)) active.add(result);
        else active.delete(result);
      }
    };
    for (const source of state.sources) {
      if (signalStates.has(source)) stateOf(source).dependents.add(new WeakRef(result));
      else signalSubscription(source, () => abortSignal(result, source.reason));
    }
    return result;
  }
  get [Symbol.toStringTag]() { return 'AbortSignal'; }
}
export class AbortController {
  constructor() { controllers.set(this, makeSignal()); }
  get signal() { const signal = controllers.get(this); if (!signal) throw new TypeError('Illegal invocation'); return signal; }
  abort(reason) { const signal = controllers.get(this); if (!signal) throw new TypeError('Illegal invocation'); abortSignal(signal, abortReason(reason)); }
  get [Symbol.toStringTag]() { return 'AbortController'; }
}
