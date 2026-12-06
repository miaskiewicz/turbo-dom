// window.visualViewport + the VisualViewport interface (Chrome 158). HONEST STUB: the headless
// binding has no layout / visual-viewport pipeline, so `width` / `height` report the window's
// inner size, `scale` is always 1, and every offset (`offsetLeft` / `offsetTop` / `pageLeft` /
// `pageTop`) is 0 — the identity visual viewport, never pinch-zoomed or scrolled. `onresize` /
// `onscroll` / `onscrollend` are real event-handler IDL attributes (functional slots backed by a
// listener on the VisualViewport), but nothing in the headless binding fires those events on its
// own. The shape matches Chrome 158: an EventTarget subclass whose members key_order.js re-sorts
// into Chrome's own-key order (offsets, size, scale, the handlers, then constructor).
(function () {
  'use strict';
  const g = globalThis, ns = __tsNs, make = ns.makeNativeFunction;
  const ET = ns.eventTargetConstructor || g.EventTarget;
  if (typeof ET !== 'function') return;
  const define = Object.defineProperty, apply = Reflect.apply, construct = Reflect.construct;
  const ErrorType = TypeError, NumberValue = Number;
  const instances = new WeakSet(), wsHas = WeakSet.prototype.has, wsAdd = WeakSet.prototype.add;
  const brand = (receiver) => { if (receiver === null || typeof receiver !== 'object' || !apply(wsHas, instances, [receiver])) throw new ErrorType('Illegal invocation'); };

  const proto = Object.create(ET.prototype);
  const VisualViewport = make(function VisualViewport() { throw new ErrorType("Failed to construct 'VisualViewport': Illegal constructor"); }, 'VisualViewport', 0, true);
  VisualViewport.prototype = proto;
  define(proto, 'constructor', { value: VisualViewport, writable: true, configurable: true });
  define(proto, Symbol.toStringTag, { value: 'VisualViewport', configurable: true });
  Object.setPrototypeOf(VisualViewport, ET);
  define(VisualViewport, 'prototype', { writable: false });
  define(g, 'VisualViewport', { value: VisualViewport, writable: true, configurable: true, enumerable: false });

  const getter = (name, read) => define(proto, name, { enumerable: true, configurable: true, get: make(function () { brand(this); return read(); }, 'get ' + name, 0) });
  // The window's inner size, coerced to a finite number (0 when unset); `scale` is the identity 1.
  const size = (name) => { const value = NumberValue(g[name]); return value === value && value !== Infinity && value !== -Infinity ? value : 0; };
  getter('offsetLeft', () => 0);
  getter('offsetTop', () => 0);
  getter('pageLeft', () => 0);
  getter('pageTop', () => 0);
  getter('width', () => size('innerWidth'));
  getter('height', () => size('innerHeight'));
  getter('scale', () => 1);

  // Event-handler IDL attributes backed by a real listener on the VisualViewport, so an event
  // dispatched at it (by an embedder) still reaches the handler; nothing here dispatches one.
  // Each handler gets its own WeakMap (per-instance slot), so the three never stomp each other.
  const add = ET.prototype.addEventListener, remove = ET.prototype.removeEventListener;
  const wmGet = WeakMap.prototype.get, wmSet = WeakMap.prototype.set;
  const handler = (name, type) => {
    const handlers = new WeakMap();
    define(proto, name, {
      enumerable: true, configurable: true,
      get: make(function () { brand(this); const entry = apply(wmGet, handlers, [this]); return entry && entry.value || null; }, 'get ' + name, 0),
      set: make(function (value) {
        brand(this);
        value = typeof value === 'function' ? value : null;
        let entry = apply(wmGet, handlers, [this]);
        if (!entry) { entry = { value: null, callback: make(function (event) { const current = apply(wmGet, handlers, [this]); if (current && current.value) apply(current.value, this, [event]); }, name, 1) }; apply(wmSet, handlers, [this, entry]); }
        if (value && !entry.value) apply(add, this, [type, entry.callback]);
        if (!value && entry.value) apply(remove, this, [type, entry.callback]);
        entry.value = value;
      }, 'set ' + name, 1),
    });
  };
  handler('onresize', 'resize');
  handler('onscroll', 'scroll');
  handler('onscrollend', 'scrollend');

  // The single visual viewport of this window: a branded EventTarget.
  const instance = construct(ET, [], VisualViewport);
  apply(wsAdd, instances, [instance]);
  // window.visualViewport is [Replaceable]: the getter returns the instance, and assigning to it
  // redefines the property as a plain data value (Chrome's Replaceable setter). The accessor
  // descriptor (enumerable, configurable, get + set) matches what Chrome 158 reports on the window.
  define(g, 'visualViewport', {
    enumerable: true, configurable: true,
    get: make(function visualViewport() { return instance; }, 'get visualViewport', 0),
    set: make(function visualViewport(value) { define(g, 'visualViewport', { value, writable: true, enumerable: true, configurable: true }); }, 'set visualViewport', 1),
  });
})();
