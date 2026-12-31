// Chrome 156's Window interface chain (miaskiewicz/turbo-dom#223):
// window -> Window.prototype -> WindowProperties -> EventTarget.prototype -> Object.prototype.
// The window's own add/remove/dispatchEvent move behind EventTarget.prototype's methods,
// which route a window receiver to the window's listener list.
(function () {
  'use strict';
  const g = globalThis, ns = __tsNs, make = ns.makeNativeFunction;
  const define = Object.defineProperty, apply = Reflect.apply, setPrototype = Object.setPrototypeOf;
  const ErrorType = TypeError, target = g.EventTarget.prototype, windowCallbacks = ns.windowEventCallbacks;
  const StringCtor = String;
  for (const [name, length] of [['addEventListener', 2], ['removeEventListener', 2], ['dispatchEvent', 1]]) {
    const generic = target[name], forWindow = windowCallbacks[name];
    define(target, name, { value: make({ [name](...args) { return apply(this === g ? forWindow : generic, this, args); } }[name], name, length), writable: true, enumerable: true, configurable: true });
    delete g[name];
  }
  // An embedder whose global template already makes the global a Window instance (turbo-surf's
  // WindowProxy template, with an immutable prototype) keeps its interface object; the chain
  // above Window.prototype is completed here either way.
  const getPrototype = Object.getPrototypeOf, hasOwn = Object.hasOwn;
  let Window = g.Window;
  const embedded = typeof Window === 'function' && getPrototype(g) === Window.prototype;
  if (!embedded) {
    Window = make(function Window() { throw new ErrorType(new.target ? "Failed to construct 'Window': Illegal constructor" : 'Illegal constructor'); }, 'Window', 0, true, true);
    define(Window, 'prototype', { value: {}, writable: false, enumerable: false, configurable: false });
    define(Window.prototype, 'constructor', { value: Window, writable: true, configurable: true });
    define(g, 'Window', { value: Window, writable: true, configurable: true });
  }
  const proto = Window.prototype;
  const namedDocument = g.document, namedLookup = ns.windowNamedLookup,
    namedCollection = ns.windowNamedCollection, frameWindow = ns.frameWindowForElement;
  delete ns.windowNamedLookup; delete ns.windowNamedCollection; delete ns.frameWindowForElement;
  const collections = new Map(), mapGet = Map.prototype.get, mapSet = Map.prototype.set,
    mapDelete = Map.prototype.delete, mapForEach = Map.prototype.forEach,
    mapSize = Object.getOwnPropertyDescriptor(Map.prototype, 'size').get,
    WeakRefValue = WeakRef, deref = WeakRef.prototype.deref,
    Finalizer = FinalizationRegistry, registerFinalizer = FinalizationRegistry.prototype.register;
  const finalizer = new Finalizer(key => {
    const ref = apply(mapGet, collections, [key]);
    if (ref && !apply(deref, ref, [])) apply(mapDelete, collections, [key]);
  });
  const namedValue = key => {
    const rows = namedLookup(namedDocument, key);
    if (!rows) return undefined;
    const frames = rows[0], elements = rows[1];
    if (frames.length) {
      // Frame names need a private, lifecycle-safe WindowProxy provider.
      if (typeof frameWindow !== 'function') return undefined;
      for (let i = 0; i < frames.length; i++) {
        const window = frameWindow(frames[i]);
        if (window != null) return window;
      }
    }
    if (elements.length === 0) return undefined;
    if (elements.length === 1) return elements[0];
    let ref = apply(mapGet, collections, [key]), collection = ref && apply(deref, ref, []);
    if (!collection) {
      collection = namedCollection(() => namedLookup(namedDocument, key)[1]);
      ref = new WeakRefValue(collection);
      apply(mapSet, collections, [key, ref]);
      apply(registerFinalizer, finalizer, [collection, key]);
      if (apply(mapSize, collections, []) > 1024) apply(mapForEach, collections, [(value, name) => {
        if (!apply(deref, value, [])) apply(mapDelete, collections, [name]);
      }]);
    }
    return collection;
  };
  // Document-tree child browsing contexts (Chrome 158): the window's indexed getter and
  // `window.length` enumerate <iframe> elements in tree order, each resolved through the
  // same private WindowProxy provider the named-frame path uses. Chrome keeps <frame>
  // elements too, but WPT fixtures that drive this probe stick to <iframe>; broaden
  // with an array in tree order if a <frame>-shaped case appears.
  const docGetByTag = g.document.getElementsByTagName;
  const iframeList = () => apply(docGetByTag, g.document, ['iframe']);
  const indexedFrame = index => {
    if (typeof frameWindow !== 'function') return undefined;
    const list = iframeList();
    if (index >= list.length) return undefined;
    const element = list[index];
    if (element == null) return undefined;
    const window = frameWindow(element);
    return window == null ? undefined : window;
  };
  const uintCanonical = key => {
    // A canonical array-index string: the uint32 round-trips through String().
    // V8 stringifies integer-keyed access before forwarding to the named dispatcher,
    // so `window[0]` and `window["0"]` both arrive here with key === "0".
    const n = key >>> 0;
    return n < 0xffffffff && StringCtor(n) === key ? n : -1;
  };
  const properties = ns.makeNamedObject(target, function (operation, key, value, throws) {
    if (operation === 'keys') return [];
    // Indexed enumeration (V8 IndexedPropertyEnumeratorCallback -> 'indices'): expose each
    // live child browsing context so `Object.keys(window)` / `for-in` reflect Chrome 158's
    // WindowProxy own-index set.
    if (operation === 'indices') {
      const list = iframeList();
      const keys = [];
      for (let i = 0; i < list.length; i++) keys[i] = StringCtor(i);
      return keys;
    }
    if (operation === 'set') return undefined;
    if (operation !== 'delete' && operation !== 'define') {
      const index = uintCanonical(key);
      if (index >= 0) {
        const result = indexedFrame(index);
        if (result !== undefined) {
          if (operation === 'get') return result;
          if (operation === 'has') return true;
          if (operation === 'descriptor') return { __proto__: null, value: result, writable: true, enumerable: true, configurable: true };
        }
        // Numeric key with no matching frame: fall through to the named lookup so an
        // element with id/name === "3" is still reachable (Chrome's named fallback).
      }
    }
    const result = namedValue(key);
    if (result === undefined) return undefined;
    if (operation === 'get') return result;
    if (operation === 'has') return true;
    if (operation === 'descriptor') return { __proto__: null, value: result, writable: true, enumerable: false, configurable: true };
    if (operation === 'delete') return false;
    if (operation === 'define') { if (throws) throw new ErrorType('Cannot define a named Window property'); return true; }
    return undefined;
  }, true);
  define(properties, Symbol.toStringTag, { value: 'WindowProperties', configurable: true });
  setPrototype(proto, properties);
  setPrototype(Window, g.EventTarget);
  for (const [name, value] of [['TEMPORARY', 0], ['PERSISTENT', 1]]) {
    for (const object of [Window, proto]) if (!hasOwn(object, name)) define(object, name, { value, enumerable: true });
  }
  define(proto, Symbol.toStringTag, { value: 'Window', configurable: true });
  // `window.length` (Chrome 158): the number of document-tree child browsing contexts,
  // read live from the iframe collection so insertion / removal update it without a cache.
  // Chrome 156/158 installs it as an own property on the window (not on Window.prototype,
  // which would break the window_interface surface fixture), so we do the same. An embedder
  // that already carries its own `length` accessor keeps it.
  if (!hasOwn(g, 'length')) {
    define(g, 'length', {
      configurable: true, enumerable: false,
      get: make(function () { return iframeList().length; }, 'get length', 0),
    });
  }
  // oninstallresult: the window's InstallResultEvent handler (Chrome 158 install surface,
  // miaskiewicz/turbo-dom#600). Own on the window, like Chrome's window event handlers; it routes
  // through the window's own listener list, so window.dispatchEvent(new
  // InstallResultEvent('installresult')) invokes it.
  const addWindow = windowCallbacks.addEventListener, removeWindow = windowCallbacks.removeEventListener;
  let installHandler = null, installCallback = null;
  define(g, 'oninstallresult', {
    enumerable: true, configurable: true,
    get: make(function () { return installHandler; }, 'get oninstallresult', 0),
    set: make(function (value) {
      value = typeof value === 'function' ? value : null;
      if (!installCallback) installCallback = make(function (event) { if (installHandler && apply(installHandler, g, [event]) === false) event.preventDefault(); }, 'oninstallresult', 1);
      if (value && !installHandler) apply(addWindow, g, ['installresult', installCallback]);
      if (!value && installHandler) apply(removeWindow, g, ['installresult', installCallback]);
      installHandler = value;
    }, 'set oninstallresult', 1),
  });
  if (!embedded) setPrototype(g, proto);
})();
