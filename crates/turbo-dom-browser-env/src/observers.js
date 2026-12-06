// ResizeObserver / IntersectionObserver (+ ResizeObserverEntry, ResizeObserverSize,
// IntersectionObserverEntry) — the Chrome 158 observer interfaces (the observers gap). Apps and
// frameworks construct these at import time (`new ResizeObserver(cb)`, lazy lists, MUI autosize,
// visibility-gated mounts); without the interface object the module throws a ReferenceError and
// the bundle dies. This is an HONEST FIRE-ONCE STUB, mirroring the JS runtime's
// `src/runtime/stubs.mjs`: `observe()` schedules the callback ONCE on a microtask with a single
// initial entry and never loops, so a component that gates first render on the first observer
// callback proceeds and settles. There is NO layout engine here, so every entry rect is honest
// zero geometry (DOMRectReadOnly-shaped) and every box size is zero — real resize / intersection
// geometry is the embedder's job (turbo-surf). The interface SHAPE (member names, lengths,
// descriptors, constructor arity, prototype chain) matches Chrome 158 exactly
// (observers_chrome158.json); the fire-once timing is turbo-dom's own contract, not Chrome's.
(function () {
  'use strict';
  const g = globalThis, ns = __tsNs, make = ns.makeNativeFunction;
  const define = Object.defineProperty, create = Object.create, freeze = Object.freeze;
  const describe = Object.getOwnPropertyDescriptor, apply = Reflect.apply;
  const TypeErrorValue = TypeError, RangeErrorValue = RangeError;
  const NumberValue = Number, StringValue = String, isFinite = Number.isFinite;
  const weakGet = WeakMap.prototype.get, weakSet = WeakMap.prototype.set;
  const push = Array.prototype.push, sort = Array.prototype.sort;
  const toStringTag = Symbol.toStringTag;

  // A species-proof private microtask (the turbo-dom#199 pattern animations.js uses): an own
  // undefined `constructor` keeps `then` off the page-replaceable Promise[@@species].
  const PromiseType = Promise, promiseThen = Promise.prototype.then;
  const tick = apply(PromiseType.resolve, PromiseType, []);
  define(tick, 'constructor', { value: undefined });
  const microtask = (fn) => { apply(promiseThen, tick, [fn]); };

  const states = new WeakMap(), roeData = new WeakMap(), rosData = new WeakMap(), ioeData = new WeakMap();
  const get = (map, key) => apply(weakGet, map, [key]);
  const put = (map, key, value) => apply(weakSet, map, [key, value]);
  const state = (map, receiver) => { const value = get(map, receiver); if (!value) throw new TypeErrorValue('Illegal invocation'); return value; };

  // Honest zero geometry. DOMRectReadOnly-shaped, frozen; positions and sizes are 0 because no
  // layout runs in the binding — the embedder supplies real rects.
  const zeroRect = () => freeze({ x: 0, y: 0, width: 0, height: 0, top: 0, right: 0, bottom: 0, left: 0 });

  const expose = (name, ctor) => {
    const proto = ctor.prototype;
    // Chrome lists the interface members before `constructor` and @@toStringTag.
    const ctorDescriptor = describe(proto, 'constructor');
    delete proto.constructor;
    define(proto, 'constructor', ctorDescriptor);
    define(proto, toStringTag, { value: name, configurable: true });
    define(ctor, 'prototype', { writable: false });
    define(g, name, { value: ctor, writable: true, configurable: true, enumerable: false });
  };
  const reader = (proto, map, name) =>
    define(proto, name, { enumerable: true, configurable: true, get: make(function () { return state(map, this)[name]; }, 'get ' + name, 0) });
  const method = (proto, name, length, fn) =>
    define(proto, name, { value: make(fn, name, length), writable: true, enumerable: true, configurable: true });
  const illegal = (name) => make(function () { throw new TypeErrorValue("Failed to construct '" + name + "': Illegal constructor"); }, name, 0, true, true);

  // ---- ResizeObserverSize ----
  const ResizeObserverSize = illegal('ResizeObserverSize');
  reader(ResizeObserverSize.prototype, rosData, 'inlineSize');
  reader(ResizeObserverSize.prototype, rosData, 'blockSize');
  expose('ResizeObserverSize', ResizeObserverSize);
  const makeSize = () => { const size = create(ResizeObserverSize.prototype); put(rosData, size, { inlineSize: 0, blockSize: 0 }); return size; };

  // ---- ResizeObserverEntry ----
  const ResizeObserverEntry = illegal('ResizeObserverEntry');
  for (const name of ['target', 'contentRect', 'contentBoxSize', 'borderBoxSize', 'devicePixelContentBoxSize']) reader(ResizeObserverEntry.prototype, roeData, name);
  expose('ResizeObserverEntry', ResizeObserverEntry);
  const resizeEntry = (target) => {
    const entry = create(ResizeObserverEntry.prototype);
    put(roeData, entry, {
      target, contentRect: zeroRect(),
      contentBoxSize: freeze([makeSize()]), borderBoxSize: freeze([makeSize()]), devicePixelContentBoxSize: freeze([makeSize()]),
    });
    return entry;
  };

  // ---- ResizeObserver ----
  const ResizeObserver = make(function (callback) {
    if (arguments.length < 1) throw new TypeErrorValue("Failed to construct 'ResizeObserver': 1 argument required, but only 0 present.");
    if (typeof callback !== 'function') throw new TypeErrorValue("Failed to construct 'ResizeObserver': parameter 1 is not of type 'Function'.");
    put(states, this, { callback });
  }, 'ResizeObserver', 1, true, true);
  // Fire the callback ONCE, async, with one initial entry (never a loop).
  method(ResizeObserver.prototype, 'disconnect', 0, function () { state(states, this); });
  method(ResizeObserver.prototype, 'observe', 1, function (target) {
    const data = state(states, this), observer = this;
    microtask(function () { try { apply(data.callback, observer, [[resizeEntry(target)], observer]); } catch (error) { /* a callback throw must not crash the render tier */ } });
  });
  method(ResizeObserver.prototype, 'unobserve', 1, function () { state(states, this); });
  expose('ResizeObserver', ResizeObserver);

  // ---- IntersectionObserverEntry ----
  const IntersectionObserverEntry = illegal('IntersectionObserverEntry');
  for (const name of ['time', 'rootBounds', 'boundingClientRect', 'intersectionRect', 'isIntersecting', 'isVisible', 'intersectionRatio', 'target']) reader(IntersectionObserverEntry.prototype, ioeData, name);
  expose('IntersectionObserverEntry', IntersectionObserverEntry);
  const intersectionEntry = (target) => {
    const entry = create(IntersectionObserverEntry.prototype);
    put(ioeData, entry, {
      time: 0, rootBounds: null, boundingClientRect: zeroRect(), intersectionRect: zeroRect(),
      isIntersecting: true, isVisible: false, intersectionRatio: 1, target,
    });
    return entry;
  };

  // CSS margin shorthand expanded to four serialized values (top right bottom left).
  const expandMargin = (value) => {
    const tokens = StringValue(value).trim().split(/\s+/).slice(0, 4);
    if (!tokens[0]) tokens[0] = '0px';
    const [top, right = top, bottom = top, left = right] = tokens;
    return top + ' ' + right + ' ' + bottom + ' ' + left;
  };
  // threshold: a single number or a sequence, each in [0, 1]; returned sorted ascending.
  const parseThresholds = (value) => {
    const list = Array.isArray(value) ? value : [value === undefined ? 0 : value];
    const out = [];
    for (const item of list) {
      const number = NumberValue(item);
      if (!isFinite(number) || number < 0 || number > 1) throw new RangeErrorValue("Failed to construct 'IntersectionObserver': Threshold values must be numbers between 0 and 1");
      apply(push, out, [number]);
    }
    apply(sort, out, [(a, b) => a - b]);
    return freeze(out);
  };

  const IntersectionObserver = make(function (callback, options) {
    if (arguments.length < 1) throw new TypeErrorValue("Failed to construct 'IntersectionObserver': 1 argument required, but only 0 present.");
    if (typeof callback !== 'function') throw new TypeErrorValue("Failed to construct 'IntersectionObserver': parameter 1 is not of type 'Function'.");
    const opts = options == null ? {} : options;
    put(states, this, {
      callback, root: opts.root == null ? null : opts.root,
      rootMargin: expandMargin(opts.rootMargin === undefined ? '0px' : opts.rootMargin),
      scrollMargin: expandMargin(opts.scrollMargin === undefined ? '0px' : opts.scrollMargin),
      thresholds: parseThresholds(opts.threshold),
      delay: isFinite(NumberValue(opts.delay)) ? NumberValue(opts.delay) : 0,
      trackVisibility: !!opts.trackVisibility,
    });
  }, 'IntersectionObserver', 1, true, true);
  for (const name of ['root', 'rootMargin', 'scrollMargin', 'thresholds', 'delay', 'trackVisibility']) reader(IntersectionObserver.prototype, states, name);
  method(IntersectionObserver.prototype, 'disconnect', 0, function () { state(states, this); });
  method(IntersectionObserver.prototype, 'observe', 1, function (target) {
    const data = state(states, this), observer = this;
    microtask(function () { try { apply(data.callback, observer, [[intersectionEntry(target)], observer]); } catch (error) { /* same */ } });
  });
  method(IntersectionObserver.prototype, 'takeRecords', 0, function () { state(states, this); return []; });
  method(IntersectionObserver.prototype, 'unobserve', 1, function () { state(states, this); });
  expose('IntersectionObserver', IntersectionObserver);
})();
