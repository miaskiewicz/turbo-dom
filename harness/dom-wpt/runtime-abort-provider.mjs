import { AbortController, AbortSignal } from '../../src/runtime/abort.mjs';
import { EventTarget } from '../../src/runtime/events.mjs';
// Check the production provider, then exercise the algorithm/event boundary.
export function validRuntimeAbortProvider(window) {
  if (window.AbortController !== AbortController || window.AbortSignal !== AbortSignal || window.DOMException !== globalThis.DOMException) return false;
  try {
    const controller = new AbortController(), target = new EventTarget();
    const dependent = AbortSignal.any([controller.signal]);
    let calls = 0, observed = false;
    target.addEventListener('x', () => calls++, { signal: controller.signal });
    controller.signal.addEventListener('abort', () => {
      target.dispatchEvent(new window.Event('x'));
      observed = dependent.aborted;
    });
    target.dispatchEvent(new window.Event('x'));
    controller.abort('provider-proof');
    if (calls !== 1 || !observed || dependent.reason !== 'provider-proof') return false;
    for (const signal of [null, {}, Object.create(AbortSignal.prototype)]) {
      let threw = false;
      try { target.addEventListener('x', null, { signal }); } catch (error) { threw = error instanceof TypeError; }
      if (!threw) return false;
    }
    return true;
  } catch { return false; }
}
