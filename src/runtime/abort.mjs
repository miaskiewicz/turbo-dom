import { EventTarget, fireAbortEvent, initializeEventTarget } from './events.mjs';
import { signalStates, signalAborted, weakSignalSubscription, isNativeAbortOptions, signalReason } from './abort-signal-state.mjs';
const token = {}, controllers = new WeakMap(), nativeActiveDependents = new WeakMap();
const controllerGet = WeakMap.prototype.get, controllerApply = Reflect.apply;
export function readControllerSignal(controller) { const signal=controllerApply(controllerGet,controllers,[controller]);if(!signal)throw new TypeError('Illegal invocation');return signal; }
const HostDOMException = globalThis.DOMException;
const hostSetTimeout = globalThis.setTimeout;
const NativeAbortSignal = globalThis.AbortSignal, NativeAbortController = globalThis.AbortController;
const SignalBase = NativeAbortSignal || EventTarget;
const nativeAny = NativeAbortSignal?.any, NativeEvent = globalThis.Event;
const nativeAborted = NativeAbortSignal && Object.getOwnPropertyDescriptor(NativeAbortSignal.prototype, 'aborted').get;
const nativeReason = NativeAbortSignal && Object.getOwnPropertyDescriptor(NativeAbortSignal.prototype, 'reason').get;
const nativeDispatch = globalThis.EventTarget?.prototype.dispatchEvent;
const nativeAdd = globalThis.EventTarget?.prototype.addEventListener, nativeRemove = globalThis.EventTarget?.prototype.removeEventListener;
const nativeKeepAlive = Function.prototype;
function syncNative(state) {
  state.nativeDispatch = true;
  try { state.nativeController?.abort(state.reason); } finally { state.nativeDispatch = false; state.nativeListeners.clear(); }
}
const addListener = EventTarget.prototype.addEventListener, removeListener = EventTarget.prototype.removeEventListener, dispatch = EventTarget.prototype.dispatchEvent;
function stateOf(signal) {
  const state = signalStates.get(signal);
  if (!state) throw new TypeError('Illegal invocation');
  state.refresh?.();
  return state;
}
function makeSignal(backing) { return new AbortSignal(token, backing); }
function abortReason(reason) { return reason === undefined ? new HostDOMException('signal is aborted without reason', 'AbortError') : reason; }
function sourcesOf(signal) {
  const state = stateOf(signal);
  return state.sources === null ? [signal] : state.sources;
}
function runAbortAlgorithms(signal) {
  const state = stateOf(signal);
  for (const algorithm of state.algorithms) algorithm();
  state.algorithms.clear();
}
function runAbortSteps(signal) {
  const state = stateOf(signal);
  state.abortStepsPending = false;
  runAbortAlgorithms(signal);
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
function signalObject(value) { return value!==null && (typeof value==='object'||typeof value==='function'); }
function retainSources(state,result,needed) {
  for (const source of state.sources) {
    let active = signalStates.get(source)?.activeDependents;
    if (!active) {
      active = nativeActiveDependents.get(source);
      if (!active) { active = new Set(); nativeActiveDependents.set(source, active); }
    }
    if (needed) active.add(result);
    else active.delete(result);
  }
}
function collectSources(list,state) {
  for (const signal of list) {
    if (!signalStates.has(signal)) {
      state.sources.add(signal);
      continue;
    }
    for (const source of sourcesOf(signal)) state.sources.add(source);
  }
}
function collectSignals(signals) {
  if (!signalObject(signals)) throw new TypeError('Expected iterable signals');
  const method = signals[Symbol.iterator];
  if (typeof method !== 'function') throw new TypeError('Expected iterable signals');
  const iterator = Reflect.apply(method, signals, []);
  if (!signalObject(iterator)) throw new TypeError('Expected iterator');
  const next = iterator.next, list = [];
  for (;;) {
    const step = Reflect.apply(next, iterator, []);
    if (!signalObject(step)) throw new TypeError('Expected iterator result');
    if (step.done) break;
    const signal = step.value;
    signalAborted(signal); list.push(signal);
  }
  return list;
}
function createNativeController(backing) {
  return !backing && NativeAbortController ? new NativeAbortController() : null;
}
export class AbortSignal extends SignalBase {
  constructor(key = undefined, backing) {
    if (key !== token) throw new TypeError('Illegal constructor');
    const nativeController = createNativeController(backing);
    const signal = backing || nativeController?.signal || Object.create(new.target.prototype);
    Object.setPrototypeOf(signal, new.target.prototype);
    initializeEventTarget(signal);
    signalStates.set(signal, { nativeController, nativeComposite: !!backing, nativeEventSeen: !!backing && Reflect.apply(nativeAborted, backing, []), nativeListeners: new Set(), aborted: false, reason: undefined, algorithms: new Set(), dependents: new Set(), activeDependents: new Set(), listenerCount: 0, sources: null, handler: null, handlerListener: null });
    const state = signalStates.get(signal);
    if (backing) state.refresh = () => {
      if (!state.aborted && Reflect.apply(nativeAborted, signal, [])) {
        state.aborted = true; state.reason = Reflect.apply(nativeReason, signal, []);
        state.abortStepsPending = true;
      }
    };
    return signal;
  }
  addEventListener(type, callback, options) {
    const state = stateOf(this);
    // Node's genuine addAbortListener uses a private, frozen options object.
    // Keep host cancellation hooks on the native backing event target.
    if ((state.nativeController || state.nativeComposite) && isNativeAbortOptions(options)) {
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
  dispatchEvent(event) {
    const state = stateOf(this);
    if (state.nativeComposite && !state.nativeEventSeen && event instanceof NativeEvent && event.isTrusted && Reflect.apply(nativeAborted, this, [])) {
      state.nativeEventSeen = true;
      const needsSteps = state.abortStepsPending;
      if (needsSteps) runAbortAlgorithms(this);
      const result = Reflect.apply(nativeDispatch, this, [event]);
      if (needsSteps) runAbortSteps(this);
      return result;
    }
    return Reflect.apply(state.nativeDispatch ? nativeDispatch : dispatch, this, [event]);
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
      Reflect.apply(addListener, this, ['abort', state.handlerListener]);
    } else if (!state.handler && state.handlerListener) {
      Reflect.apply(removeListener, this, ['abort', state.handlerListener]); state.handlerListener = null;
    }
  }
  static abort(reason = undefined) {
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
    const list=collectSignals(signals);
    // Resolve already-aborted sources through private state before native any.
    // Older Node hosts read public aborted/reason properties during setup.
    for (const signal of list) {
      if (signalAborted(signal)) {
        const result = makeSignal(), state = stateOf(result);
        state.sources = new Set();
        state.aborted = true; state.reason = signalReason(signal); syncNative(state); return result;
      }
    }
    const backing = nativeAny ? Reflect.apply(nativeAny, NativeAbortSignal, [list]) : undefined;
    const result = makeSignal(backing), state = stateOf(result);
    state.sources = new Set();
    collectSources(list,state);
    state.retain = () => {
      const needed = !state.aborted && (state.listenerCount > 0 || state.algorithms.size > 0);
      if (state.nativeComposite && !!state.nativeRetained !== needed) {
        state.nativeRetained = needed;
        Reflect.apply(needed ? nativeAdd : nativeRemove, result, ['abort', nativeKeepAlive]);
      }
      retainSources(state,result,needed);
    };
    for (const source of state.sources) {
      if (signalStates.has(source)) stateOf(source).dependents.add(new WeakRef(result));
      else if (!backing) weakSignalSubscription(source, result, abortSignal);
    }
    return result;
  }
  get [Symbol.toStringTag]() { return 'AbortSignal'; }
}
export class AbortController {
  constructor() { controllers.set(this, makeSignal()); }
  get signal() { return readControllerSignal(this); }
  abort(reason = undefined) { const signal = controllers.get(this); if (!signal) throw new TypeError('Illegal invocation'); abortSignal(signal, abortReason(reason)); }
  get [Symbol.toStringTag]() { return 'AbortController'; }
}

// Web IDL exposes interface members as enumerable own properties.
for (const constructor of [AbortSignal, AbortController]) {
  for (const key of Reflect.ownKeys(constructor.prototype)) {
    if (key === 'constructor' || typeof key === 'symbol') continue;
    Object.defineProperty(constructor.prototype, key, { enumerable: true });
  }
  Object.defineProperty(constructor.prototype, Symbol.toStringTag, {
    value: constructor.name, writable: false, enumerable: false, configurable: true,
  });
}
for (const name of ['abort', 'timeout', 'any']) {
  Object.defineProperty(AbortSignal, name, { enumerable: true });
}


// Node reads symbol flags from signal.constructor during native dispatch.
// Keep those flags when exposing the Web IDL interface constructor parent.
if (NativeAbortSignal) {
  for (let source = NativeAbortSignal; source && source !== Function.prototype; source = Object.getPrototypeOf(source)) {
    for (const key of Object.getOwnPropertySymbols(source)) {
      if (key === Symbol.hasInstance || Object.hasOwn(AbortSignal, key)) continue;
      Object.defineProperty(AbortSignal, key, Object.getOwnPropertyDescriptor(source, key));
    }
  }
}
Object.setPrototypeOf(AbortSignal, EventTarget);
