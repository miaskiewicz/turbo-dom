import { AbortSignal, AbortController } from '../../src/runtime/abort.mjs';
import { signalSubscription, weakSignalSubscription } from '../../src/runtime/abort-signal-state.mjs';
const controllers = [], requests = [], counts = {}, reason = {exact:true};
function make(Signal, Controller, mode, name) {
  const controller = new Controller(); controllers.push(controller);
  const signal = Signal.any([controller.signal]);
  const listener = () => { counts[name] = (counts[name] || 0) + 1; };
  if (mode === 'listener' || mode === 'removed') signal.addEventListener('abort', listener);
  if (mode === 'removed') signal.removeEventListener('abort', listener);
  if (mode === 'request') {
    const request = new Request('https://example.test/', {signal});
    request.signal.addEventListener('abort', listener);
    requests.push({name, request});
  }
  if (mode === 'algorithm' || mode === 'algorithmRemoved') {
    const cleanup = signalSubscription(signal, listener);
    if (mode === 'algorithmRemoved') cleanup();
  }
  return new WeakRef(signal);
}
const cases = {};
for (const [family, Signal, Controller] of [['runtime', AbortSignal, AbortController], ['mixed', AbortSignal, globalThis.AbortController], ['native', globalThis.AbortSignal, globalThis.AbortController]]) {
  for (const mode of ['idle', 'removed', 'listener', 'request', ...(family === 'native' ? [] : ['algorithm', 'algorithmRemoved'])]) {
    const name = family + '-' + mode;
    cases[name] = make(Signal, Controller, mode, name);
  }
}
function makeWeakTarget() {
  const controller = new globalThis.AbortController(), target = {};
  controllers.push(controller);
  weakSignalSubscription(controller.signal, target, () => { counts['weak-target'] = (counts['weak-target'] || 0) + 1; });
  return new WeakRef(target);
}
cases['weak-target'] = makeWeakTarget();
async function collect() { for (let index = 0; index < 50; index++) { await new Promise(resolve => setImmediate(resolve)); globalThis.gc(); } }
await collect();
const before = Object.fromEntries(Object.entries(cases).map(([name, ref]) => [name, !!ref.deref()]));
for (const controller of controllers) controller.abort(reason);
await collect();
const after = Object.fromEntries(Object.entries(cases).map(([name, ref]) => [name, !!ref.deref()]));
const requestReasons = Object.fromEntries(requests.map(({name, request}) => [name, request.signal.reason === reason]));
requests.length = 0;
await collect();
const released = Object.fromEntries(Object.entries(cases).map(([name, ref]) => [name, !!ref.deref()]));
console.log(JSON.stringify({before, after, released, counts, requestReasons}));
