let hostIsProxy, nativeAbortOptions;
if (typeof globalThis.AbortSignal === 'function') {
  try {
    hostIsProxy = (await import('node:util')).types.isProxy;
    const { addAbortListener } = await import('node:events');
    const probe = new globalThis.AbortController().signal;
    const add = globalThis.EventTarget.prototype.addEventListener;
    Object.defineProperty(probe, 'addEventListener', { value(type, callback, options) {
      nativeAbortOptions = options;
      return Reflect.apply(add, this, [type, callback, options]);
    } });
    const subscription = addAbortListener(probe, Function.prototype);
    subscription[Symbol.dispose]();
  } catch {}
}
export function isNativeAbortOptions(options) { return options !== undefined && options === nativeAbortOptions; }
// Shared signal state keeps abort algorithms separate from event listeners.
export const signalStates = new WeakMap();
const hostSignal = globalThis.AbortSignal;
const hostAborted = hostSignal && Object.getOwnPropertyDescriptor(hostSignal.prototype, 'aborted').get;
const hostReason = hostSignal && Object.getOwnPropertyDescriptor(hostSignal.prototype, 'reason').get;
const hostAdd = globalThis.EventTarget?.prototype.addEventListener;
const hostRemove = globalThis.EventTarget?.prototype.removeEventListener;
const hostAny = hostSignal?.any;
export function signalAborted(signal) {
  const state = signalStates.get(signal);
  if (state) { state.refresh?.(); return state.aborted; }
  if ((hostIsProxy && hostIsProxy(signal)) || !hostAborted) throw new TypeError('Expected AbortSignal');
  return Reflect.apply(hostAborted, signal, []);
}
export function signalReason(signal) {
  const state = signalStates.get(signal);
  if (state) { state.refresh?.(); return state.reason; }
  signalAborted(signal);
  return Reflect.apply(hostReason, signal, []);
}
export function signalSubscription(signal, callback) {
  const state = signalStates.get(signal);
  if (state) {
    if (state.aborted) return () => {};
    state.algorithms.add(callback); state.retain?.();
    return () => { state.algorithms.delete(callback); state.retain?.(); };
  }
  if (signalAborted(signal)) return () => {};
  // Native signals remain accepted. A private dependent avoids source event
  // listeners suppressing the subscription with stopImmediatePropagation.
  const source = hostAny ? Reflect.apply(hostAny, hostSignal, [[signal]]) : signal;
  Reflect.apply(hostAdd, source, ['abort', callback, { once: true }]);
  return () => Reflect.apply(hostRemove, source, ['abort', callback]);
}

export function signalListenerChanged(signal, type, delta) {
  const state = signalStates.get(signal);
  if (state && type === 'abort') { state.listenerCount += delta; state.retain?.(); }
}

export function weakSignalSubscription(signal, target, callback) {
  const reference = new WeakRef(target);
  return signalSubscription(signal, () => {
    const current = reference.deref();
    if (current) callback(current, signalReason(signal));
  });
}
