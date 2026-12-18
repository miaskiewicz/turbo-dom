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
  const fromCharCode = String.fromCharCode;
  const mathFloor = Math.floor, float32Value = Math.fround;
  const toPrecision = Number.prototype.toPrecision;
  const Exception = ns.DOMException;
  const SetCtor = Set, setProto = Set.prototype;
  const setAdd = setProto.add, setHas = setProto.has, setDelete = setProto.delete, setClear = setProto.clear;
  // root must be an Element or a Document — brand-checked through the captured Node.prototype
  // nodeType getter (never `instanceof`, which a page could defeat by replacing Element/Document).
  const nodeTypeOf = describe(g.Node.prototype, 'nodeType').get;
  // The absolute CSS length units Chrome's rootMargin / scrollMargin parser accepts, each as its
  // px factor (1in = 96px; the rest derive from it). `%` is handled separately. A relative unit
  // (em, vw, …) or a missing unit is rejected — Chrome resolves the margin to device pixels, so
  // only absolute lengths (and percentages) survive.
  const LENGTH_PX = { __proto__: null, px: 1, in: 96, cm: 96 / 2.54, mm: 96 / 25.4, pt: 96 / 72, pc: 16, q: 96 / 2.54 / 40 };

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
    // Receiver brand check first (Chrome throws "Illegal invocation" for a wrong receiver before
    // the argument/Element check), then the Element-target validation.
    const data = state(states, this), observer = this;
    requireElementTarget('ResizeObserver', arguments.length, target);
    apply(setAdd, data.observed, [target]);
    microtask(function () {
      if (!apply(setHas, data.observed, [target])) return;
      apply(setDelete, data.observed, [target]);
      try { apply(data.callback, observer, [[resizeEntry(target)], observer]); } catch (error) { /* a callback throw must not crash the render tier */ }
    });
  });
  method(ResizeObserver.prototype, 'unobserve', 1, function (target) {
    const data = state(states, this);
    requireElementTarget('ResizeObserver', arguments.length, target, 'unobserve');
    apply(setDelete, data.observed, [target]);
  });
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

  // CSS numeric-token grammar, parsed without page-replaceable string methods.
  const digit = (c) => c >= 48 && c <= 57;
  const isUnitLetter = (c) => c >= 97 && c <= 122;
  const numberOf = (str) => {
    const len = str.length;
    let i = 0, c = apply(strCharCodeAt, str, [i]);
    if (c === 43 || c === 45) i++;
    let digits = 0;
    while (i < len && digit(apply(strCharCodeAt, str, [i]))) { i++; digits++; }
    if (i < len && apply(strCharCodeAt, str, [i]) === 46) {
      i++;
      let fraction = 0;
      while (i < len && digit(apply(strCharCodeAt, str, [i]))) { i++; fraction++; }
      if (fraction === 0) return null;
      digits += fraction;
    }
    if (digits === 0) return null;
    c = apply(strCharCodeAt, str, [i]);
    if (c === 101 || c === 69) {
      i++;
      c = apply(strCharCodeAt, str, [i]);
      if (c === 43 || c === 45) i++;
      let exponent = 0;
      while (i < len && digit(apply(strCharCodeAt, str, [i]))) { i++; exponent++; }
      if (exponent === 0) return null;
    }
    return i === len ? NumberValue(str) : null;
  };
  const maxFloat = 3.4028234663852886e38;
  // Blink stores percentages as a float, and serializes six significant digits.
  const serializePercent = (n) => {
    n = float32Value(n > maxFloat ? maxFloat : n < -maxFloat ? -maxFloat : n);
    if (n === 0) return '0';
    let value = apply(toPrecision, n, [6]);
    let exponential = false, dot = -1;
    for (let i = 0; i < value.length; i++) {
      const c = apply(strCharCodeAt, value, [i]);
      if (c === 101) exponential = true;
      if (c === 46) dot = i;
    }
    if (!exponential && dot >= 0) {
      let end = value.length;
      while (end > dot + 1 && apply(strCharCodeAt, value, [end - 1]) === 48) end--;
      if (end === dot + 1) end--;
      value = apply(strSlice, value, [0, end]);
    }
    return value;
  };
  // The index where a length token's trailing unit letters begin (= token.length when there are
  // none, i.e. a unit-less token).
  const unitStart = (token) => {
    let u = token.length;
    while (u > 0 && isUnitLetter(apply(strCharCodeAt, token, [u - 1]) | 32)) u--;
    return u;
  };
  // One margin token → its canonical serialization, or null when it is not a valid
  // <length>/<percentage>. A `%` token keeps its canonical number (Chrome serializes it as a CSS
  // number: `25.0%`->`25%`, `+5%`->`5%`, `.5%`->`0.5%`). A length token's number is scaled to px by
  // its absolute unit and floored to an integer (`10.6px`->`10px`, `1cm`->`37px`, `-10.5px`->`-11px`),
  // matching Chrome's device-pixel margin. A missing / relative / unknown unit → null.
  const parseMarginToken = (token) => {
    // expandMargin only passes a nonempty run between whitespace boundaries.
    const len = token.length;
    if (apply(strCharCodeAt, token, [len - 1]) === 37) {
      const n = numberOf(apply(strSlice, token, [0, len - 1]));
      return n === null ? null : serializePercent(n) + '%';
    }
    const u = unitStart(token);
    if (u === len) return null;
    let unit = '';
    for (let i = u; i < len; i++) unit += apply(fromCharCode, StringValue, [apply(strCharCodeAt, token, [i]) | 32]);
    const factor = LENGTH_PX[unit];
    if (factor === undefined) return null;
    const n = numberOf(apply(strSlice, token, [0, u]));
    if (n === null) return null;
    const px = float32Value(mathFloor(n * factor));
    return StringValue(px > 2147483647 ? 2147483647 : px < -2147483648 ? -2147483648 : px) + 'px';
  };
  // rootMargin / scrollMargin: a CSS <length-percentage>{1,4} resolved to device pixels, expanded
  // to four values (top right bottom left), exactly as Chrome serializes them. The value is split
  // on ASCII-whitespace runs CHAR BY CHAR (captured charCodeAt / slice), never String#split or a
  // regex, so a page that patches those cannot alter or observe the parse (B1). A token that is not
  // a valid length/percentage is a SyntaxError, and a fifth token is the "Extra text" SyntaxError —
  // both DOMExceptions, like Chrome. `propName` names the option in the message.
  const isWs = (c) => c === 9 || c === 10 || c === 12 || c === 13 || c === 32;
  const expand4 = (p) => {
    const top = p[0] || '0px', right = p[1] || top, bottom = p[2] || top, left = p[3] || right;
    return top + ' ' + right + ' ' + bottom + ' ' + left;
  };
  // Parse an already-ToString'd margin (the Web IDL DOMString conversion happens in the
  // constructor's phase-1 member read, so this takes a string, not an arbitrary value).
  const expandMargin = (str, propName) => {
    const parsed = [];
    let start = -1;
    for (let i = 0; i <= str.length; i++) {
      const c = i < str.length ? apply(strCharCodeAt, str, [i]) : 32;
      if (!isWs(c)) { if (start < 0) start = i; continue; }
      if (start < 0) continue;
      if (parsed.length === 4)
        throw new Exception("Failed to construct 'IntersectionObserver': Extra text found at the end of " + propName + ".", 'SyntaxError');
      const token = parseMarginToken(apply(strSlice, str, [start, i]));
      if (token === null)
        throw new Exception("Failed to construct 'IntersectionObserver': " + propName + " must be specified in absolute length units or percent.", 'SyntaxError');
      apply(push, parsed, [token]);
      start = -1;
    }
    return expand4(parsed);
  };
  // Chrome uses an array fast path, otherwise the Web IDL iterable union.
  // Convert all restricted doubles before checking their range.
  const iteratorSymbol = Symbol.iterator, float32 = Math.fround;
  const thresholdDoubles = (value) => {
    const out = [];
    const add = (entry) => {
      const number = +entry;
      if (!isFinite(number)) throw new TypeErrorValue("Failed to construct 'IntersectionObserver': Failed to read the 'threshold' property from 'IntersectionObserverInit': The provided double value is non-finite.");
      apply(push, out, [float32(number)]);
    };
    if (arrayIsArray(value)) {
      for (let i = 0; i < value.length; i++) add(value[i]);
    } else {
      const object = value !== null && (typeof value === 'object' || typeof value === 'function');
      const iterator = object ? value[iteratorSymbol] : undefined;
      if (iterator !== undefined && iterator !== null) {
        const iterable = { [iteratorSymbol]() { return apply(iterator, value, []); } };
        for (const entry of iterable) add(entry);
      } else add(value === undefined ? 0 : value);
    }
    return out;
  };
  const finalizeThresholds = (out) => {
    for (let i = 0; i < out.length; i++) {
      if (out[i] < 0 || out[i] > 1) throw new RangeErrorValue("Failed to construct 'IntersectionObserver': Threshold values must be numbers between 0 and 1");
    }
    if (out.length === 0) apply(push, out, [0]);
    apply(sort, out, [(a, b) => a - b]);
    return freeze(out);
  };

  // root is an `(Element or Document)?`: null / undefined → null, an Element (nodeType 1) or a
  // Document (nodeType 9) is kept, anything else is the Web IDL union TypeError. The brand is the
  // captured Node.prototype nodeType getter, so a page that replaces Element / Document cannot slip
  // a fake through or make a real node fail.
  const rootOf = (value) => {
    if (value === undefined || value === null) return null;
    let nt = 0;
    try { nt = apply(nodeTypeOf, value, []); } catch (_e) { nt = 0; }
    if (nt === 1 || nt === 9) return value;
    throw new TypeErrorValue("Failed to construct 'IntersectionObserver': Failed to read the 'root' property from 'IntersectionObserverInit': The provided value is not of type '(Document or Element)'.");
  };

  // observe(target) requires at least one argument and an Element (nodeType 1) — both observers
  // reject a Document / Text / non-node like Chrome. Uses the captured nodeType getter so a page
  // that patches Element can't slip a fake through.
  const requireElementTarget = (ctorName, argc, target, methodName = 'observe') => {
    if (argc < 1)
      throw new TypeErrorValue("Failed to execute '" + methodName + "' on '" + ctorName + "': 1 argument required, but only 0 present.");
    let nt = 0;
    try { nt = apply(nodeTypeOf, target, []); } catch (_e) { nt = 0; }
    if (nt !== 1)
      throw new TypeErrorValue("Failed to execute '" + methodName + "' on '" + ctorName + "': parameter 1 is not of type 'Element'.");
  };

  const IntersectionObserver = make(function (callback, options) {
    if (arguments.length < 1) throw new TypeErrorValue("Failed to construct 'IntersectionObserver': 1 argument required, but only 0 present.");
    if (typeof callback !== 'function') throw new TypeErrorValue("Failed to construct 'IntersectionObserver': parameter 1 is not of type 'Function'.");
    const opts = options == null ? {} : options;
    if (typeof opts !== 'object' && typeof opts !== 'function')
      throw new TypeErrorValue("Failed to construct 'IntersectionObserver': The provided value is not of type 'IntersectionObserverInit'.");
    // Chrome 158's throw order (captured, two-bad-option cases): phase-1 dictionary-conversion
    // TypeErrors (root's union type, threshold's non-finite double) come first; then the
    // trackVisibility+delay NotSupportedError; then the margin SyntaxError (rootMargin before
    // scrollMargin); then the threshold [0,1] RangeError last. delay is a Web IDL `long`
    // (ToInt32), trackVisibility a boolean.
    // Phase 1: Web IDL converts every dictionary member, in ALPHABETICAL member order, reading
    // each option property exactly once (observable via side-effecting getters): delay, root,
    // rootMargin, scrollMargin, threshold, trackVisibility. The margins are ToString'd here (the
    // DOMString conversion); their SyntaxError parse is a phase-2 step. root's union TypeError and
    // threshold's non-finite TypeError are raised here.
    const delay = NumberValue(opts.delay) | 0;
    const root = rootOf(opts.root);
    // Read each option property EXACTLY ONCE (a side-effecting getter must fire once, like Chrome);
    // the `=== undefined` default-check reads a local, not the property a second time.
    const rmv = opts.rootMargin;
    const rootMarginRaw = rmv === undefined ? '0px' : StringValue(rmv);
    const smv = opts.scrollMargin;
    const scrollMarginRaw = smv === undefined ? '0px' : StringValue(smv);
    const thresholds = thresholdDoubles(opts.threshold);
    const trackVisibility = !!opts.trackVisibility;
    // Phase 2 body (Chrome's captured throw order): NotSupportedError, then margin SyntaxError
    // (rootMargin before scrollMargin), then the threshold [0,1] RangeError (in finalizeThresholds).
    if (trackVisibility && delay < 100)
      throw new Exception("Failed to construct 'IntersectionObserver': To enable the 'trackVisibility' option, you must also use a 'delay' option with a value of at least 100. Visibility is more expensive to compute than the basic intersection; enabling this option may negatively affect your page's performance. Please make sure you *really* need visibility tracking before enabling the 'trackVisibility' option.", 'NotSupportedError');
    const rootMargin = expandMargin(rootMarginRaw, 'rootMargin');
    const scrollMargin = expandMargin(scrollMarginRaw, 'scrollMargin');
    put(states, this, {
      callback, root, rootMargin, scrollMargin,
      thresholds: finalizeThresholds(thresholds),
      delay,
      trackVisibility,
      observed: new SetCtor(),
    });
  }, 'IntersectionObserver', 1, true, true);
  for (const name of ['root', 'rootMargin', 'scrollMargin', 'thresholds', 'delay', 'trackVisibility']) reader(IntersectionObserver.prototype, states, name);
  // Cancellable fire-once delivery, as for ResizeObserver above (B3).
  method(IntersectionObserver.prototype, 'disconnect', 0, function () { apply(setClear, state(states, this).observed, []); });
  method(IntersectionObserver.prototype, 'observe', 1, function (target) {
    // Receiver brand check first (Illegal invocation), then the Element-target validation.
    const data = state(states, this), observer = this;
    requireElementTarget('IntersectionObserver', arguments.length, target);
    apply(setAdd, data.observed, [target]);
    microtask(function () {
      if (!apply(setHas, data.observed, [target])) return;
      apply(setDelete, data.observed, [target]);
      try { apply(data.callback, observer, [[intersectionEntry(target)], observer]); } catch (error) { /* same */ }
    });
  });
  method(IntersectionObserver.prototype, 'takeRecords', 0, function () { state(states, this); return []; });
  method(IntersectionObserver.prototype, 'unobserve', 1, function (target) {
    const data = state(states, this);
    requireElementTarget('IntersectionObserver', arguments.length, target, 'unobserve');
    apply(setDelete, data.observed, [target]);
  });
  expose('IntersectionObserver', IntersectionObserver);
})();
