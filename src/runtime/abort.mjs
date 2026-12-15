import { EventTarget, fireAbortEvent, initializeEventTarget } from './events.mjs';
import { signalStates, signalAborted, signalSubscription, isNativeAbortOptions } from './abort-signal-state.mjs';
const token = {}, controllers = new WeakMap();
const HostDOMException = globalThis.DOMException;
const hostSetTimeout = globalThis.setTimeout;
const NativeAbortSignal = globalThis.AbortSignal, NativeAbortController = globalThis.AbortController;
const SignalBase = NativeAbortSignal || EventTarget;
const nativeDispatch = globalThis.EventTarget?.prototype.dispatchEvent;
const nativeAdd = globalThis.EventTarget?.prototype.addEventListener, nativeRemove = globalThis.EventTarget?.prototype.removeEventListener;
function syncNative(state) {
  state.nativeDispatch = true;
  try { state.nativeController?.abort(state.reason); } finally { state.nativeDispatch = false; state.nativeListeners.clear(); }
}
const addListener = EventTarget.prototype.addEventListener, removeListener = EventTarget.prototype.removeEventListener, dispatch = EventTarget.prototype.dispatchEvent;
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
  syncNative(state);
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
export class AbortSignal extends SignalBase {
  constructor(key) {
    if (key !== token) throw new TypeError('Illegal constructor');
    const nativeController = NativeAbortController ? new NativeAbortController() : null;
    const signal = nativeController ? Object.setPrototypeOf(nativeController.signal, new.target.prototype) : Object.create(new.target.prototype);
    initializeEventTarget(signal);
    signalStates.set(signal, { nativeController, nativeListeners: new Set(), aborted: false, reason: undefined, algorithms: new Set(), dependents: new Set(), activeDependents: new Set(), listenerCount: 0, sources: null, handler: null, handlerListener: null });
    return signal;
  }
  addEventListener(type, callback, options) {
    const state = stateOf(this);
    // Node's genuine addAbortListener uses a private, frozen options object.
    // Keep host cancellation hooks on the native backing event target.
    if (state.nativeController && isNativeAbortOptions(options)) {
      state.nativeListeners.add(callback);
      return Reflect.apply(nativeAdd, this, [type, callback, options]);
    }
    return Reflect.apply(addListener, this, [type, callback, options]);
  }
  removeEventListener(type, callback, options) {
    const state = stateOf(this);
    if (state.nativeListeners.delete(callback)) Reflect.apply(nativeRemove, this, [type, callback, options]);
    return Reflect.apply(removeListener, this, [type, callback, options]);
  }
  dispatchEvent(event) { return Reflect.apply(stateOf(this).nativeDispatch ? nativeDispatch : dispatch, this, [event]); }
  get aborted() { return stateOf(this).aborted; }
  get reason() { return stateOf(this).reason; }
  throwIfAborted() { const state = stateOf(this); if (state.aborted) throw state.reason; }
  get onabort() { return stateOf(this).handler; }
  set onabort(value) {
    const state = stateOf(this);
    state.handler = typeof value === 'function' || (value !== null && typeof value === 'object') ? value : null;
    if (state.handler && !state.handlerListener) {
      state.handlerListener = event => { if (typeof state.handler === 'function') state.handler.call(this, event); };
      Reflect.apply(addListener, this, ['abort', state.handlerListener]);
    } else if (!state.handler && state.handlerListener) {
      Reflect.apply(removeListener, this, ['abort', state.handlerListener]); state.handlerListener = null;
    }
  }
  static abort(reason) {
    const signal = makeSignal(), state = stateOf(signal);
    state.aborted = true; state.reason = abortReason(reason); syncNative(state);
    return signal;
  }
  static timeout(milliseconds) {
    const delay = Math.trunc(+milliseconds);
    if (!Number.isFinite(delay) || delay < 0 || delay > Number.MAX_SAFE_INTEGER) throw new TypeError('Timeout is out of range');
    const signal = makeSignal();
    // Long delays must not overflow the host's signed 32-bit timer range.
    let left = Math.trunc(delay);
    const tick = () => {
      const part = Math.min(left, 2147483647); left -= part;
      const timer = hostSetTimeout(() => left > 0 ? tick() : abortSignal(signal, new HostDOMException('signal timed out', 'TimeoutError')), part);
      timer?.unref?.();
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
        state.aborted = true; state.reason = signal.reason; syncNative(state); return result;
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
