// A zero-area virtual display: hosts may replace screen or its configurable metrics.
// Orientation locking is unsupported; these EventTargets still deliver real listeners.
(() => {
  'use strict';
  const g = globalThis, ns = __tsNs, make = ns.makeNativeFunction;
  const active = g.__screenOrientationActive; delete g.__screenOrientationActive;
  ns.documentActive = active;
  const ET = ns.eventTargetConstructor || g.EventTarget;
  if (typeof ET !== 'function') return;
  const define = Object.defineProperty, descriptor = Object.getOwnPropertyDescriptor;
  const create = Object.create, parent = Object.getPrototypeOf, apply = Reflect.apply, construct = Reflect.construct;
  // Respect an embedder's screen provider without invoking its accessor.
  for (let owner = g; owner; owner = parent(owner)) if (descriptor(owner, 'screen')) return;
  const ErrorType = TypeError, Exception = ns.DOMException, StringValue = String;
  const PromiseType = Promise, reject = Promise.reject;
  const readRecord = ns.platformGetRecord, writeRecord = ns.platformSetRecord;
  const brand = (kind, receiver) => { const state = readRecord(receiver); if (!state || state.kind !== kind) throw new ErrorType('Illegal invocation'); return state; };
  const factory = name => {
    const C = make(function () { throw new ErrorType('Illegal constructor'); }, name, 0, true);
    C.prototype = create(ET.prototype);
    Object.setPrototypeOf(C, ET);
    define(C, 'prototype', { writable: false });
    define(g, name, { value: C, writable: true, configurable: true });
    return C;
  };
  const ScreenType = factory('Screen'), OrientationType = factory('ScreenOrientation');
  const s = construct(ET, [], ScreenType), o = construct(ET, [], OrientationType);
  writeRecord(s, { __proto__: null, kind: 'Screen', orientation: o });
  writeRecord(o, { __proto__: null, kind: 'ScreenOrientation', document: g.document, handler: null, listener: null });
  const windowRecord = readRecord(g) || { __proto__: null, kind: 'Window' };
  windowRecord.screenObject = s; writeRecord(g, windowRecord);
  const windowScreen = receiver => { const state = readRecord(receiver); if (!state || !state.screenObject) throw new ErrorType('Illegal invocation'); return state.screenObject; };
  const getter = (proto, name, kind, read) => define(proto, name, { enumerable: true, configurable: true, get: make(function () { return read(brand(kind, this)); }, 'get ' + name, 0) });
  for (const name of ['availWidth','availHeight','width','height']) getter(ScreenType.prototype, name, 'Screen', () => 0);
  for (const name of ['colorDepth','pixelDepth']) getter(ScreenType.prototype, name, 'Screen', () => 24);
  for (const name of ['availLeft','availTop']) getter(ScreenType.prototype, name, 'Screen', () => 0);
  getter(ScreenType.prototype, 'orientation', 'Screen', state => state.orientation);
  getter(OrientationType.prototype, 'angle', 'ScreenOrientation', () => 0);
  getter(OrientationType.prototype, 'type', 'ScreenOrientation', () => 'landscape-primary');
  const addEvent = ET.prototype.addEventListener, removeEvent = ET.prototype.removeEventListener;
  define(OrientationType.prototype, 'onchange', {
    enumerable: true, configurable: true,
    get: make(function () { return brand('ScreenOrientation', this).handler; }, 'get onchange', 0),
    set: make(function (value) {
      const state = brand('ScreenOrientation', this); value = typeof value === 'function' ? value : null;
      if (!state.listener) state.listener = function (event) { if (state.handler) apply(state.handler, this, [event]); };
      if (value && !state.handler) apply(addEvent, this, ['change', state.listener]);
      if (!value && state.handler) apply(removeEvent, this, ['change', state.listener]);
      state.handler = value;
    }, 'set onchange', 1),
  });
  const safety = state => { if (typeof active === 'function' && !active(state.document)) throw new Exception('The document is not fully active.', 'InvalidStateError'); };
  const method = (name, body, length) => define(OrientationType.prototype, name, { value: make(body, name, length), enumerable: true, writable: true, configurable: true });
  method('lock', function (value) {
    try {
      const state = brand('ScreenOrientation', this);
      if (!arguments.length || typeof value === 'symbol') throw new ErrorType('A valid orientation is required.');
      value = StringValue(value);
      if (value !== 'any' && value !== 'natural' && value !== 'landscape' && value !== 'portrait' && value !== 'portrait-primary' && value !== 'portrait-secondary' && value !== 'landscape-primary' && value !== 'landscape-secondary') throw new ErrorType('Invalid orientation.');
      safety(state);
      throw new Exception('Screen orientation locking is unavailable on this device.', 'NotSupportedError');
    } catch (error) { return apply(reject, PromiseType, [error]); }
  }, 1);
  // DOM-DEVIATION:screen-orientation-unlock-activity: Chrome 158 ignores inactive unlock; the spec runs safety checks.
  const specMode = ns.domSpecMode;
  method('unlock', function () { const state = brand('ScreenOrientation', this); if (specMode(state.document, 'screen-orientation-unlock-activity')) safety(state); }, 0);
  for (const [C, name] of [[ScreenType,'Screen'],[OrientationType,'ScreenOrientation']]) {
    define(C.prototype, 'constructor', { value: C, writable: true, configurable: true });
    define(C.prototype, Symbol.toStringTag, { value: name, configurable: true });
  }
  define(g, 'screen', {
    enumerable: true, configurable: true,
    get: make(function () { return windowScreen(this); }, 'get screen', 0),
    set: make(function (value) { windowScreen(this); define(this, 'screen', { value, writable: true, enumerable: true, configurable: true }); }, 'set screen', 1),
  });
})();
