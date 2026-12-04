(() => {
  'use strict';
  // HTML-in-Canvas interface exposure + behaviour (miaskiewicz/turbo-dom#598): the
  // `CanvasPaintEvent` / `ElementGeometryUpdateEvent` events and the non-constructable
  // `ElementImage` interface, which Chrome 158 exposes on a default window. Key ORDER is
  // deliberately not compared (own names are sorted); key_order.js owns prototype ordering and
  // these interfaces are outside the committed Chrome 156 key-order control.
  const el = (typeof document !== 'undefined' && document.createElement) ? document.createElement('div') : {};
  const run = (f) => { try { f(); return ['ok']; } catch (error) { return ['throw', error.name, error.message]; } };
  const ownNames = (object) => Object.getOwnPropertyNames(object).sort();
  const parentTag = (object) => Object.prototype.toString.call(Object.getPrototypeOf(object));
  const wdesc = (name) => {
    const descriptor = Object.getOwnPropertyDescriptor(globalThis, name);
    return descriptor ? { writable: descriptor.writable, enumerable: descriptor.enumerable, configurable: descriptor.configurable } : null;
  };
  const out = {};
  // Interface exposure + shape.
  for (const name of ['CanvasPaintEvent', 'ElementGeometryUpdateEvent', 'ElementImage']) {
    const C = globalThis[name];
    const entry = { type: typeof C, global: wdesc(name) };
    if (typeof C === 'function') {
      entry.length = C.length;
      entry.name = C.name;
      entry.protoNames = ownNames(C.prototype);
      entry.protoParent = parentTag(C.prototype);
      entry.toStringTag = C.prototype[Symbol.toStringTag];
    }
    out[name] = entry;
  }
  // Event constructor, dictionary member (FrozenArray<Element>, [SameObject]) and dispatch.
  const eventCases = (name, member) => {
    const C = globalThis[name];
    const result = {};
    result.zeroArg = run(() => new C());
    const basic = new C('test');
    result.basic = {
      type: basic.type, bubbles: basic.bubbles, cancelable: basic.cancelable,
      isTrusted: basic.isTrusted, memberLength: basic[member].length,
      memberIsArray: Array.isArray(basic[member]), instanceofEvent: basic instanceof Event,
    };
    result.sameObject = basic[member] === basic[member];
    const full = new C('test', { [member]: [el], bubbles: true, cancelable: true });
    result.full = {
      memberFirstIsEl: full[member][0] === el, memberLength: full[member].length,
      bubbles: full.bubbles, cancelable: full.cancelable,
    };
    // A null init is a valid (empty) dictionary in Chrome; the member defaults to an empty array.
    const nulled = new C('test', null);
    result.nullInit = { type: nulled.type, memberLength: nulled[member].length };
    const target = new EventTarget();
    let sawSame = false, trustedInListener = null;
    target.addEventListener('test', (received) => { sawSame = received === full; trustedInListener = received.isTrusted; });
    const returned = target.dispatchEvent(full);
    result.dispatch = { returned, listenerSawSame: sawSame, isTrustedAfter: full.isTrusted, trustedInListener };
    return result;
  };
  out.events = {
    CanvasPaintEvent: eventCases('CanvasPaintEvent', 'changedElements'),
    ElementGeometryUpdateEvent: eventCases('ElementGeometryUpdateEvent', 'elements'),
  };
  // ElementImage is host-produced only: every page construction form throws, and the brand
  // guard on close() rejects a forged receiver.
  const EI = globalThis.ElementImage;
  out.elementImage = {
    newZero: run(() => new EI()),
    newOne: run(() => new EI(el)),
    newTwo: run(() => new EI(el, {})),
    callNoNew: run(() => EI()),
    closeForged: run(() => EI.prototype.close.call({})),
  };
  return out;
})()
