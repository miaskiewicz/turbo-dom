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
  // Intrinsics captured at install, so a page that later replaces String.prototype.split / trim,
  // Array.prototype.slice, Array.isArray or RegExp[@@split] cannot influence option parsing or be
  // observed by it (turbo-dom#199; the margin is hand-parsed char by char, never via String#split
  // or a regex). The per-observer `observed` Set makes the fire-once delivery cancellable (B3).
  const arrayIsArray = Array.isArray;
  const strCharCodeAt = String.prototype.charCodeAt, strSlice = String.prototype.slice;
  const SetCtor = Set, setProto = Set.prototype;
  const setAdd = setProto.add, setHas = setProto.has, setDelete = setProto.delete, setClear = setProto.clear;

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
    put(states, this, { callback, observed: new SetCtor() });
  }, 'ResizeObserver', 1, true, true);
  // Fire the callback ONCE, async, with one initial entry (never a loop). The pending delivery is
  // CANCELLABLE: disconnect() drops every pending target and unobserve(target) drops that one, so
  // a component that observes then immediately disconnects gets no callback (B3, like Chrome).
  method(ResizeObserver.prototype, 'disconnect', 0, function () { apply(setClear, state(states, this).observed, []); });
  method(ResizeObserver.prototype, 'observe', 1, function (target) {
    const data = state(states, this), observer = this;
    apply(setAdd, data.observed, [target]);
    microtask(function () {
      if (!apply(setHas, data.observed, [target])) return;
      apply(setDelete, data.observed, [target]);
      try { apply(data.callback, observer, [[resizeEntry(target)], observer]); } catch (error) { /* a callback throw must not crash the render tier */ }
    });
  });
  method(ResizeObserver.prototype, 'unobserve', 1, function (target) { apply(setDelete, state(states, this).observed, [target]); });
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

  // CSS margin shorthand expanded to four serialized values (top right bottom left). The value is
  // split on ASCII-whitespace runs CHAR BY CHAR (captured String.prototype.charCodeAt / slice),
  // never String#split or a regex, so a page that patches those cannot alter or observe it (B1).
  const expandMargin = (value) => {
    const str = StringValue(value);
    const tokens = [];
    let start = -1;
    for (let i = 0; i <= str.length; i++) {
      const c = i < str.length ? apply(strCharCodeAt, str, [i]) : 32;
      const ws = c === 9 || c === 10 || c === 12 || c === 13 || c === 32;
      if (ws) { if (start >= 0) { apply(push, tokens, [apply(strSlice, str, [start, i])]); start = -1; } }
      else if (start < 0) start = i;
    }
    const top = tokens[0] || '0px', right = tokens[1] || top, bottom = tokens[2] || top, left = tokens[3] || right;
    return top + ' ' + right + ' ' + bottom + ' ' + left;
  };
  // threshold: a single number or a sequence, each in [0, 1]; returned sorted ascending. Uses the
  // captured Array.isArray and index iteration (never the page-replaceable array @@iterator) so a
  // patched builtin can neither change the result nor see the parse (B1). Two passes, matching
  // Chrome's Web IDL order: every value is converted to a `double` FIRST, so a non-finite entry
  // (Infinity / NaN / an unparsable string) raises the restricted-double TypeError before any
  // in-range check; only then are the finite values range-checked (the RangeError).
  const parseThresholds = (value) => {
    const list = arrayIsArray(value) ? value : [value === undefined ? 0 : value];
    const out = [];
    for (let i = 0; i < list.length; i++) {
      const number = NumberValue(list[i]);
      if (!isFinite(number)) throw new TypeErrorValue("Failed to construct 'IntersectionObserver': Failed to read the 'threshold' property from 'IntersectionObserverInit': The provided double value is non-finite.");
      apply(push, out, [number]);
    }
    for (let i = 0; i < out.length; i++) {
      if (out[i] < 0 || out[i] > 1) throw new RangeErrorValue("Failed to construct 'IntersectionObserver': Threshold values must be numbers between 0 and 1");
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
      observed: new SetCtor(),
    });
  }, 'IntersectionObserver', 1, true, true);
  for (const name of ['root', 'rootMargin', 'scrollMargin', 'thresholds', 'delay', 'trackVisibility']) reader(IntersectionObserver.prototype, states, name);
  // Cancellable fire-once delivery, as for ResizeObserver above (B3).
  method(IntersectionObserver.prototype, 'disconnect', 0, function () { apply(setClear, state(states, this).observed, []); });
  method(IntersectionObserver.prototype, 'observe', 1, function (target) {
    const data = state(states, this), observer = this;
    apply(setAdd, data.observed, [target]);
    microtask(function () {
      if (!apply(setHas, data.observed, [target])) return;
      apply(setDelete, data.observed, [target]);
      try { apply(data.callback, observer, [[intersectionEntry(target)], observer]); } catch (error) { /* same */ }
    });
  });
  method(IntersectionObserver.prototype, 'takeRecords', 0, function () { state(states, this); return []; });
  method(IntersectionObserver.prototype, 'unobserve', 1, function (target) { apply(setDelete, state(states, this).observed, [target]); });
  expose('IntersectionObserver', IntersectionObserver);
})();
