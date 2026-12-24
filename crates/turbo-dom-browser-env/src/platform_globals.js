// Platform globals present in Chrome 156+ but absent from a bare V8 isolate: URL, URLSearchParams,
// TextEncoder and TextDecoder (miaskiewicz/turbo-dom gap/platform-globals). Self-contained module,
// installed after html_install.js. All real/deterministic:
//
//   * URL / URLSearchParams defer every WHATWG decision — parsing, component setters, origin,
//     IDNA, and application/x-www-form-urlencoded (de)serialization — to the rust-url backend
//     (`__tsNs.urlNative`, see native_url_dispatch). The JS here only marshals strings and keeps a
//     URL and its live `searchParams` object in sync, as the standard's "URL object" association
//     requires.
//   * TextEncoder and the UTF-8 TextDecoder fast path run in JS. Other WHATWG decoders use
//     the streaming encoding_rs backend, with BOM and fatal handling exposed by this module.
//
// Captured-intrinsics rule (turbo-dom#199): every builtin this module calls at run time is a
// reference captured at install (before any page script), invoked through the captured
// `Reflect.apply`. A page that later patches `WeakSet.prototype.add`, `String.prototype.slice`,
// `JSON.parse`, a typed-array getter, etc. cannot intercept this module — the sweep
// (patched_builtins_sweep_probe.js) proves the interface members reach no page-patchable builtin.
// WeakSet.prototype / WeakMap.prototype method capture also satisfies the turbo-dom#439 audit.
//
// The behaviour probe (platform_globals_probe.js) exercises every branch and is pinned to branded
// Chrome 158 (platform_globals_chrome158.json).
(function () {
  'use strict';
  const ns = __tsNs, bare = ns.platformGlobalsWindow === false;
  const realGlobal = globalThis, g = bare ? Object.create(realGlobal) : realGlobal;
  const make = ns.makeNativeFunction;
  const urlNative = ns.urlNative || g.__urlNative, codecNative = ns.textCodecNative || g.__textCodecNative;
  try { delete g.__textCodecNative; } catch (e) { /* always configurable here */ }
  try { delete g.__urlNative; } catch (e) { /* always configurable here */ }
  if (typeof make !== 'function' || typeof urlNative !== 'function') return;

  const apply = Reflect.apply,
    Obj = Object,
    defineProperty = Obj.defineProperty,
    getOwnPropertyDescriptor = Obj.getOwnPropertyDescriptor,
    objectKeys = Obj.keys,
    objectCreate = Obj.create,
    getPrototypeOf = Obj.getPrototypeOf,
    toStringTag = Symbol.toStringTag,
    iteratorSym = Symbol.iterator,
    TypeErr = TypeError,
    RangeErr = RangeError,
    jsonParse = JSON.parse,
    jsonStringify = JSON.stringify,
    StringCtor = String,
    fromCharCode = String.fromCharCode,
    fromCodePoint = String.fromCodePoint,
    strCharCodeAt = String.prototype.charCodeAt,
    strSlice = String.prototype.slice,
    strWellFormed = String.prototype.toWellFormed,
    arraySort = Array.prototype.sort,
    Uint8 = Uint8Array,
    ArrBuf = ArrayBuffer,
    DataViewC = DataView,
    isView = ArrayBuffer.isView,
    WeakMapC = WeakMap,
    WeakSetC = WeakSet,
    wmGet = WeakMap.prototype.get,
    wmSet = WeakMap.prototype.set,
    wsAdd = WeakSet.prototype.add,
    wsHas = WeakSet.prototype.has;
  // Keep host-provided constructors and accessor-backed providers without invoking getters.
  let decoderOwner = g, hostDecoder;
  while (decoderOwner && !hostDecoder) {
    hostDecoder = getOwnPropertyDescriptor(decoderOwner, 'TextDecoder');
    if (!hostDecoder) decoderOwner = getPrototypeOf(decoderOwner);
  }
  const keepHostDecoder = !!hostDecoder && (
    typeof hostDecoder.value === 'function' || getOwnPropertyDescriptor(hostDecoder, 'get') !== undefined ||
    getOwnPropertyDescriptor(hostDecoder, 'set') !== undefined ||
    (decoderOwner === g && !hostDecoder.configurable)
  );
  // Typed-array / DataView instance getters, captured so `decode`'s BufferSource read never touches
  // a page-patched prototype getter.
  const TAproto = getPrototypeOf(Uint8.prototype);
  const taByteLen = getOwnPropertyDescriptor(TAproto, 'byteLength').get,
    taByteOff = getOwnPropertyDescriptor(TAproto, 'byteOffset').get,
    taBuffer = getOwnPropertyDescriptor(TAproto, 'buffer').get,
    taLength = getOwnPropertyDescriptor(TAproto, 'length').get,
    taTag = getOwnPropertyDescriptor(TAproto, toStringTag).get,
    dvByteLen = getOwnPropertyDescriptor(DataViewC.prototype, 'byteLength').get,
    dvByteOff = getOwnPropertyDescriptor(DataViewC.prototype, 'byteOffset').get,
    dvBuffer = getOwnPropertyDescriptor(DataViewC.prototype, 'buffer').get,
    abByteLen = getOwnPropertyDescriptor(ArrBuf.prototype, 'byteLength').get,
    SAB = g.SharedArrayBuffer,
    sabByteLen = typeof SAB === 'function' ? getOwnPropertyDescriptor(SAB.prototype, 'byteLength').get : null,
    abResizable = getOwnPropertyDescriptor(ArrBuf.prototype, 'resizable')?.get,
    sabGrowable = typeof SAB === 'function' ? getOwnPropertyDescriptor(SAB.prototype, 'growable')?.get : null;

  // Share real platform brands with host serializers without page property reads.
  const setRecord = ns.platformSetRecord;
  const registerPlatform = (value, kind) => setRecord(value, { __proto__: null, kind });

  const mapGet = (m, k) => apply(wmGet, m, [k]);
  const mapSet = (m, k, v) => apply(wmSet, m, [k, v]);
  const setAdd = (s, v) => apply(wsAdd, s, [v]);
  const setHas = (s, v) => apply(wsHas, s, [v]);
  const charCode = (s, i) => apply(strCharCodeAt, s, [i]);
  const sliceFrom = (s, n) => apply(strSlice, s, [n]);

  // USVString coercion: a Symbol is a TypeError, everything else stringifies. (Lone surrogates are
  // replaced with U+FFFD downstream — the rust-url backend's lossy UTF-16→UTF-8 for URL, and the
  // JS encoder for the text codecs — matching the USVString conversion.)
  const usv = (value) => {
    if (typeof value === 'symbol') throw new TypeErr('Cannot convert a Symbol value to a string');
    return apply(strWellFormed, StringCtor(value), []);
  };
  const method = (proto, name, fn, len) =>
    defineProperty(proto, name, { value: make(fn, name, len), writable: true, enumerable: true, configurable: true });
  const accessor = (proto, name, get, set) =>
    defineProperty(proto, name, {
      get: make(get, 'get ' + name, 0),
      set: set ? make(set, 'set ' + name, 1) : undefined,
      enumerable: true, configurable: true,
    });
  const tag = (proto, name) => defineProperty(proto, toStringTag, { value: name, configurable: true });
  // Build a native-looking interface constructor (require `new`, correct name/length) and expose it
  // as a non-enumerable global, following the DOMException / Event pattern in browser_env.js.
  const iface = (impl, name, len) => {
    const ctor = make(impl, name, len, true, true);
    ctor.prototype = impl.prototype;
    // Chrome lists `constructor` LAST among the prototype's own names; a function's default
    // `prototype.constructor` sits first, so delete it and re-add after every member is defined.
    delete ctor.prototype.constructor;
    defineProperty(ctor.prototype, 'constructor', { value: ctor, writable: true, configurable: true });
    // Chrome marks an interface object's `prototype` { writable:false, enumerable:false,
    // configurable:false }; a plain function's is writable:true, so lock it after it is wired.
    defineProperty(ctor, 'prototype', { writable: false });
    defineProperty(g, name, { value: ctor, writable: true, configurable: true, enumerable: false });
    return ctor;
  };

  // DOM-DEVIATION:legacy-domerror: Chrome 158 still exposes this removed interface.
  let domErrorOwner = g, domErrorDescriptor;
  while (domErrorOwner && !domErrorDescriptor) {
    domErrorDescriptor = getOwnPropertyDescriptor(domErrorOwner, 'DOMError');
    if (!domErrorDescriptor) domErrorOwner = getPrototypeOf(domErrorOwner);
  }
  if (ns.platformGlobalsWindow !== false && !domErrorDescriptor) {
    const domErrorState = new WeakMapC();
    function domString(value) {
      if (typeof value === 'symbol') throw new TypeErr('Cannot convert a Symbol value to a string');
      return StringCtor(value);
    }
    function DOMErrorImpl(name, message) {
      if (arguments.length < 1) throw new TypeErr('DOMError requires an argument');
      mapSet(domErrorState, this, { name: domString(name), message: message === undefined ? '' : domString(message) });
    }
    const domErrorValue = (self) => {
      const value = mapGet(domErrorState, self);
      if (!value) throw new TypeErr('Illegal invocation');
      return value;
    };
    accessor(DOMErrorImpl.prototype, 'name', function () { return domErrorValue(this).name; });
    accessor(DOMErrorImpl.prototype, 'message', function () { return domErrorValue(this).message; });
    tag(DOMErrorImpl.prototype, 'DOMError');
    iface(DOMErrorImpl, 'DOMError', 1);
  }

  // %IteratorPrototype% (the object with the shared @@iterator that returns `this`), captured at
  // install from a pristine Array iterator. A URLSearchParams iterator's prototype inherits from it,
  // so `it[Symbol.iterator]() === it` without defining @@iterator on the iterator itself — matching
  // Chrome's Web IDL iterator prototype shape.
  const IteratorProto = getPrototypeOf(getPrototypeOf(apply(Array.prototype[iteratorSym], [], [])));

  // ---------------- URLSearchParams ----------------
  const paramsState = new WeakMapC();
  const paramsBrand = (self) => {
    const state = mapGet(paramsState, self);
    if (!state) throw new TypeErr('Illegal invocation');
    return state;
  };
  const parseQuery = (query) => jsonParse(urlNative('formParse', query));
  const serializeList = (list) => urlNative('formSerialize', jsonStringify(list));
  // Push the list back onto the associated URL's query (the URLSearchParams → URL update step): the
  // serialized pairs are stored verbatim, and an empty list drops the `?` entirely.
  const updateURL = (state) => {
    if (!state.url) return;
    const owner = mapGet(urlState, state.url);
    const serialized = serializeList(state.list);
    // `null` means the backend could not re-parse the href (defensive — see native_url_dispatch);
    // keep the current components rather than corrupting them.
    const next = urlNative('setQuery', owner.comp.href, serialized === '' ? null : serialized);
    if (next !== null) owner.comp = jsonParse(next);
  };

  function URLSearchParamsImpl(init) {
    const list = [];
    mapSet(paramsState, this, { list, url: null });
    registerPlatform(this, 'URLSearchParams');
    if (init === undefined || init === null) return;
    const objectInit = typeof init === 'object' || typeof init === 'function';
    const iterator = objectInit ? init[iteratorSym] : undefined;
    const iterable = (value, method) => ({ [iteratorSym]() { return apply(method, value, []); } });
    if (iterator !== undefined && iterator !== null) {
      // sequence<sequence<USVString>>
      for (const pair of iterable(init, iterator)) {
        if (pair === null || (typeof pair !== 'object' && typeof pair !== 'function'))
          throw new TypeErr("Failed to construct 'URLSearchParams': The provided value cannot be converted to a sequence.");
        const tuple = [];
        for (const item of pair) tuple[tuple.length] = usv(item);
        if (tuple.length !== 2)
          throw new TypeErr("Failed to construct 'URLSearchParams': Sequence initializer must only contain pair elements.");
        list[list.length] = [tuple[0], tuple[1]];
      }
    } else if (objectInit) {
      // record<USVString, USVString>
      const keys = objectKeys(init);
      for (let i = 0; i < keys.length; i++) list[list.length] = [usv(keys[i]), usv(init[keys[i]])];
    } else {
      // USVString: a single leading "?" is stripped.
      let text = usv(init);
      if (charCode(text, 0) === 0x3f) text = sliceFrom(text, 1);
      const parsed = parseQuery(text);
      for (let i = 0; i < parsed.length; i++) list[list.length] = parsed[i];
    }
  }
  const USP = URLSearchParamsImpl.prototype;
  const requireArgs = (count, need, name) => {
    if (count < need)
      throw new TypeErr("Failed to execute '" + name + "' on 'URLSearchParams': " + need +
        " argument" + (need === 1 ? '' : 's') + " required, but only " + count + " present.");
  };
  // Member definition order below is Chrome's own-name order: size, append, delete, get, getAll,
  // has, set, sort, toString, entries, forEach, keys, values, then constructor (via iface).
  accessor(USP, 'size', function () { return paramsBrand(this).list.length; });
  method(USP, 'append', function (name, value) {
    const state = paramsBrand(this);
    requireArgs(arguments.length, 2, 'append');
    state.list[state.list.length] = [usv(name), usv(value)];
    updateURL(state);
  }, 2);
  method(USP, 'delete', function (name, value) {
    const state = paramsBrand(this);
    requireArgs(arguments.length, 1, 'delete');
    const n = usv(name), hasValue = value !== undefined, v = hasValue ? usv(value) : null;
    const kept = [];
    for (let i = 0; i < state.list.length; i++) {
      const pair = state.list[i];
      if (pair[0] === n && (!hasValue || pair[1] === v)) continue;
      kept[kept.length] = pair;
    }
    state.list = kept;
    updateURL(state);
  }, 1);
  method(USP, 'get', function (name) {
    const state = paramsBrand(this);
    requireArgs(arguments.length, 1, 'get');
    const n = usv(name);
    for (let i = 0; i < state.list.length; i++) if (state.list[i][0] === n) return state.list[i][1];
    return null;
  }, 1);
  method(USP, 'getAll', function (name) {
    const state = paramsBrand(this);
    requireArgs(arguments.length, 1, 'getAll');
    const n = usv(name), out = [];
    for (let i = 0; i < state.list.length; i++) if (state.list[i][0] === n) out[out.length] = state.list[i][1];
    return out;
  }, 1);
  method(USP, 'has', function (name, value) {
    const state = paramsBrand(this);
    requireArgs(arguments.length, 1, 'has');
    const n = usv(name), hasValue = value !== undefined, v = hasValue ? usv(value) : null;
    for (let i = 0; i < state.list.length; i++)
      if (state.list[i][0] === n && (!hasValue || state.list[i][1] === v)) return true;
    return false;
  }, 1);
  method(USP, 'set', function (name, value) {
    const state = paramsBrand(this);
    requireArgs(arguments.length, 2, 'set');
    const n = usv(name), v = usv(value);
    let found = false;
    const kept = [];
    for (let i = 0; i < state.list.length; i++) {
      const pair = state.list[i];
      if (pair[0] !== n) { kept[kept.length] = pair; continue; }
      if (!found) { kept[kept.length] = [n, v]; found = true; }
    }
    if (!found) kept[kept.length] = [n, v];
    state.list = kept;
    updateURL(state);
  }, 2);
  method(USP, 'sort', function () {
    const state = paramsBrand(this);
    // Stable ascending sort by the names' UTF-16 code units (JS `<` on strings is code-unit order).
    apply(arraySort, state.list, [(a, b) => (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0)]);
    updateURL(state);
  }, 0);
  method(USP, 'toString', function () { return serializeList(paramsBrand(this).list); }, 0);
  // Iterators: each is a fresh object over the live list whose prototype is the shared
  // %URLSearchParamsIteratorPrototype% below. Per-iterator state lives in a WeakMap page script
  // cannot reach, so `next` (defined once on the prototype, as Chrome does) is the iterator's only
  // own-reachable member and `Object.prototype.toString.call(it)` is `[object URLSearchParams
  // Iterator]`.
  const iteratorStates = new WeakMapC();
  const uspIteratorProto = objectCreate(IteratorProto);
  method(uspIteratorProto, 'next', function () {
    const st = mapGet(iteratorStates, this);
    if (!st) throw new TypeErr('Illegal invocation');
    const list = st.state.list;
    if (st.index >= list.length) return { value: undefined, done: true };
    const pair = list[st.index++];
    const value = st.kind === 'key' ? pair[0] : st.kind === 'value' ? pair[1] : [pair[0], pair[1]];
    return { value, done: false };
  }, 0);
  tag(uspIteratorProto, 'URLSearchParams Iterator');
  const makeIterator = (self, kind) => {
    const state = paramsBrand(self);
    const it = objectCreate(uspIteratorProto);
    mapSet(iteratorStates, it, { state, index: 0, kind });
    return it;
  };
  method(USP, 'entries', function () { return makeIterator(this, 'entry'); }, 0);
  method(USP, 'forEach', function (callback, thisArg) {
    const state = paramsBrand(this);
    if (typeof callback !== 'function')
      throw new TypeErr("Failed to execute 'forEach' on 'URLSearchParams': parameter 1 is not of type 'Function'.");
    // Index-walk the live list so a callback that appends is observed, as Chrome does.
    for (let i = 0; i < state.list.length; i++) apply(callback, thisArg, [state.list[i][1], state.list[i][0], this]);
  }, 1);
  method(USP, 'keys', function () { return makeIterator(this, 'key'); }, 0);
  method(USP, 'values', function () { return makeIterator(this, 'value'); }, 0);
  // @@iterator is the very same function object as entries (Chrome contract).
  const paramsIterator = getOwnPropertyDescriptor(USP, 'entries');
  paramsIterator.enumerable = false;
  defineProperty(USP, iteratorSym, paramsIterator);
  tag(USP, 'URLSearchParams');
  const URLSearchParamsCtor = iface(URLSearchParamsImpl, 'URLSearchParams', 0);

  // A URLSearchParams whose list is detached (used internally by URL.searchParams).
  const newParams = () => {
    const usp = objectCreate(URLSearchParamsCtor.prototype);
    mapSet(paramsState, usp, { list: [], url: null });
    registerPlatform(usp, 'URLSearchParams');
    return usp;
  };

  // ---------------- URL ----------------
  const urlState = new WeakMapC();
  const urlBrand = (self) => {
    const state = mapGet(urlState, self);
    if (!state) throw new TypeErr('Illegal invocation');
    return state;
  };
  // Mirror the URL's current query into its live searchParams object (the URL → URLSearchParams
  // direction, after any component setter that can touch the query).
  const refreshParams = (state) => {
    if (!state.params) return;
    mapGet(paramsState, state.params).list = parseQuery(sliceFrom(state.comp.search, 1));
  };

  function URLImpl(url, base) {
    if (arguments.length < 1)
      throw new TypeErr("Failed to construct 'URL': 1 argument required, but only 0 present.");
    const input = usv(url);
    const baseArg = base === undefined ? undefined : usv(base);
    const comp = urlNative('parse', input, baseArg);
    if (comp === null) throw new TypeErr("Failed to construct 'URL': Invalid URL");
    mapSet(urlState, this, { comp: jsonParse(comp), params: null });
    registerPlatform(this, 'URL');
  }
  const UP = URLImpl.prototype;
  // A read-only component getter and a component getter+setter pair (the setter runs the WHATWG
  // member setter in the backend; an invalid value is a no-op there).
  const urlGetter = (name) => accessor(UP, name, function () { return urlBrand(this).comp[name]; });
  const urlMember = (name) => accessor(UP, name,
    function () { return urlBrand(this).comp[name]; },
    function (value) {
      const state = urlBrand(this);
      // `null` means the href could not re-parse (defensive — see native_url_dispatch); leave the
      // components unchanged rather than corrupting them.
      const next = urlNative('setMember', state.comp.href, name, usv(value));
      if (next !== null) state.comp = jsonParse(next);
      refreshParams(state);
    });
  // Member definition order below is Chrome's own-name order: origin, protocol, username, password,
  // host, hostname, port, pathname, search, searchParams, hash, href, toJSON, toString, constructor.
  urlGetter('origin');
  urlMember('protocol');
  urlMember('username');
  urlMember('password');
  urlMember('host');
  urlMember('hostname');
  urlMember('port');
  urlMember('pathname');
  urlMember('search');
  accessor(UP, 'searchParams', function () {
    const state = urlBrand(this);
    if (!state.params) {
      const usp = newParams();
      const ps = mapGet(paramsState, usp);
      ps.url = this;
      ps.list = parseQuery(sliceFrom(state.comp.search, 1));
      state.params = usp;
    }
    return state.params;
  });
  urlMember('hash');
  accessor(UP, 'href',
    function () { return urlBrand(this).comp.href; },
    function (value) {
      const state = urlBrand(this);
      const comp = urlNative('setHref', usv(value));
      if (comp === null) throw new TypeErr("Failed to set the 'href' property on 'URL': Invalid URL");
      state.comp = jsonParse(comp);
      refreshParams(state);
    });
  method(UP, 'toJSON', function () { return urlBrand(this).comp.href; }, 0);
  method(UP, 'toString', function () { return urlBrand(this).comp.href; }, 0);
  tag(UP, 'URL');
  const URLCtor = iface(URLImpl, 'URL', 1);
  // Static helpers (Chrome exposes URL.canParse since 120 and URL.parse since 126).
  defineProperty(URLCtor, 'canParse', {
    value: make(function (url, base) {
      if (arguments.length < 1)
        throw new TypeErr("Failed to execute 'canParse' on 'URL': 1 argument required, but only 0 present.");
      const input = usv(url), baseArg = base === undefined ? undefined : usv(base);
      return urlNative('parse', input, baseArg) !== null;
    }, 'canParse', 1),
    writable: true, enumerable: true, configurable: true,
  });
  defineProperty(URLCtor, 'parse', {
    value: make(function (url, base) {
      if (arguments.length < 1)
        throw new TypeErr("Failed to execute 'parse' on 'URL': 1 argument required, but only 0 present.");
      const input = usv(url), baseArg = base === undefined ? undefined : usv(base);
      const comp = urlNative('parse', input, baseArg);
      if (comp === null) return null;
      const instance = objectCreate(URLCtor.prototype);
      mapSet(urlState, instance, { comp: jsonParse(comp), params: null });
      return instance;
    }, 'parse', 1),
    writable: true, enumerable: true, configurable: true,
  });
  // Static object-URL helpers (Chrome exposes URL.createObjectURL / revokeObjectURL on the
  // interface object; libraries feature-detect them). The binding has no real object-URL store,
  // so this is an HONEST STUB: a Blob / MediaSource mints a unique `blob:` URL (never pinned — the
  // token is engine-chosen), and anything else throws Chrome's `TypeError`. `revokeObjectURL` is a
  // no-op. The constructors are captured at install (pristine), so a page that later replaces
  // `Blob` cannot defeat the brand check (turbo-dom#199 contract).
  //
  // NOTE (F5): the binding installs no `Blob` or `MediaSource` global, so BlobCtor / MediaSourceCtor
  // are null, `isBlobLike` is always false, and the mint path is UNREACHABLE — createObjectURL
  // always throws the TypeError below. This is deliberate: minting a real `blob:` URL needs an
  // embedder-supplied Blob (none exists here, and installing one is out of scope). The functions
  // stay present for Chrome parity / feature detection; when an embedder adds Blob the brand check
  // and mint path light up without further change.
  const BlobCtor = typeof g.Blob === 'function' ? g.Blob : null;
  const MediaSourceCtor = typeof g.MediaSource === 'function' ? g.MediaSource : null;
  let objectUrlSeq = 0;
  const isBlobLike = (value) =>
    (value !== null && (typeof value === 'object' || typeof value === 'function')) &&
    ((BlobCtor !== null && value instanceof BlobCtor) || (MediaSourceCtor !== null && value instanceof MediaSourceCtor));
  defineProperty(URLCtor, 'createObjectURL', {
    value: make(function (object) {
      if (arguments.length < 1)
        throw new TypeErr("Failed to execute 'createObjectURL' on 'URL': 1 argument required, but only 0 present.");
      if (!isBlobLike(object))
        throw new TypeErr("Failed to execute 'createObjectURL' on 'URL': Overload resolution failed.");
      // A fresh opaque identifier; the binding keeps no backing store, so this is honest.
      objectUrlSeq += 1;
      return 'blob:null/turbo-dom-' + objectUrlSeq;
    }, 'createObjectURL', 1),
    writable: true, enumerable: true, configurable: true,
  });
  defineProperty(URLCtor, 'revokeObjectURL', {
    value: make(function (url) {
      if (arguments.length < 1)
        throw new TypeErr("Failed to execute 'revokeObjectURL' on 'URL': 1 argument required, but only 0 present.");
      usv(url);
      // No backing store to release.
    }, 'revokeObjectURL', 1),
    writable: true, enumerable: true, configurable: true,
  });

  // ---------------- TextEncoder ----------------
  // WHATWG UTF-8 encoder over the string's code points (surrogate pairs combined; a lone surrogate
  // becomes U+FFFD, matching the USVString conversion TextEncoder.encode performs). `push(bytes)`
  // returns false to stop (encodeInto's capacity); `emitUtf8` returns the code units consumed.
  const emitUtf8 = (str, push) => {
    let read = 0;
    const length = str.length;
    for (let i = 0; i < length; i++) {
      let cp = charCode(str, i), units = 1;
      if (cp >= 0xd800 && cp <= 0xdbff) {
        // Both callers pass the captured USVString conversion's well-formed result.
        const next = charCode(str, i + 1);
        cp = 0x10000 + ((cp - 0xd800) << 10) + (next - 0xdc00); units = 2;
      }
      let b;
      if (cp < 0x80) b = [cp];
      else if (cp < 0x800) b = [0xc0 | (cp >> 6), 0x80 | (cp & 0x3f)];
      else if (cp < 0x10000) b = [0xe0 | (cp >> 12), 0x80 | ((cp >> 6) & 0x3f), 0x80 | (cp & 0x3f)];
      else b = [0xf0 | (cp >> 18), 0x80 | ((cp >> 12) & 0x3f), 0x80 | ((cp >> 6) & 0x3f), 0x80 | (cp & 0x3f)];
      if (!push(b)) break;
      read += units;
      i += units - 1;
    }
    return read;
  };
  const encoderBrand = new WeakSetC();
  function TextEncoderImpl() { setAdd(encoderBrand, this); registerPlatform(this, 'TextEncoder'); }
  const TE = TextEncoderImpl.prototype;
  const brandEncoder = (self) => { if (!setHas(encoderBrand, self)) throw new TypeErr('Illegal invocation'); };
  accessor(TE, 'encoding', function () { brandEncoder(this); return 'utf-8'; });
  method(TE, 'encode', function (input) {
    brandEncoder(this);
    const str = input === undefined ? '' : usv(input);
    const out = [];
    emitUtf8(str, (b) => { for (let i = 0; i < b.length; i++) out[out.length] = b[i]; return true; });
    // Build the view by length + index (never `new Uint8(array)`, which would iterate the array).
    const u8 = new Uint8(out.length);
    for (let i = 0; i < out.length; i++) u8[i] = out[i];
    return u8;
  }, 0);
  method(TE, 'encodeInto', function (source, destination) {
    brandEncoder(this);
    if (arguments.length < 2)
      throw new TypeErr("Failed to execute 'encodeInto' on 'TextEncoder': 2 arguments required, but only " + arguments.length + " present.");
    const str = usv(source);
    if (apply(taTag, destination, []) !== 'Uint8Array')
      throw new TypeErr("Failed to execute 'encodeInto' on 'TextEncoder': parameter 2 is not of type 'Uint8Array'.");
    const cap = apply(taLength, destination, []);
    let written = 0;
    const read = emitUtf8(str, (b) => {
      if (written + b.length > cap) return false;
      for (let i = 0; i < b.length; i++) destination[written++] = b[i];
      return true;
    });
    return { read, written };
  }, 2);
  tag(TE, 'TextEncoder');
  iface(TextEncoderImpl, 'TextEncoder', 0);

  // ---------------- TextDecoder ----------------
  // The one supported encoding family (UTF-8 labels per the Encoding Standard); any other label is
  // treated as unknown and raises RangeError, like a genuinely invalid label.
  const UTF8_LABELS = {
    __proto__: null,
    'unicode-1-1-utf-8': 1, 'unicode11utf8': 1, 'unicode20utf8': 1,
    'utf-8': 1, 'utf8': 1, 'x-unicode20utf8': 1,
  };
  // ASCII-whitespace trim + ASCII lowercase, done char by char so no String.prototype method is
  // touched at run time, then map to the one supported encoding.
  const normalizeLabel = (label) => {
    let start = 0, end = label.length;
    const ws = (c) => c === 9 || c === 10 || c === 12 || c === 13 || c === 32;
    while (start < end && ws(charCode(label, start))) start++;
    while (end > start && ws(charCode(label, end - 1))) end--;
    let normalized = '';
    for (let i = start; i < end; i++) {
      let c = charCode(label, i);
      if (c >= 65 && c <= 90) c += 32;
      normalized += fromCharCode(c);
    }
    return typeof codecNative === 'function' ? codecNative('label', normalized) : (UTF8_LABELS[normalized] ? 'utf-8' : null);
  };
  const decoderState = new WeakMapC();
  const brandDecoder = (self) => {
    const state = mapGet(decoderState, self);
    if (!state) throw new TypeErr('Illegal invocation');
    return state;
  };
  const resetSeq = (d) => { d.bytesNeeded = 0; d.bytesSeen = 0; d.codePoint = 0; d.lower = 0x80; d.upper = 0xbf; };
  const decodeThrow = () => { throw new TypeErr("Failed to execute 'decode' on 'TextDecoder': The encoded data was not valid."); };
  // The WHATWG UTF-8 decoder state machine; a byte below/above the running continuation boundary is
  // an error AND is reprocessed as a fresh lead byte (the standard's "prepend to stream").
  const decodeBytes = (d, bytes, length) => {
    let out = '', i = 0;
    while (i < length) {
      const b = bytes[i];
      if (d.bytesNeeded === 0) {
        if (b <= 0x7f) { out += fromCharCode(b); i++; }
        else if (b >= 0xc2 && b <= 0xdf) { d.bytesNeeded = 1; d.codePoint = b & 0x1f; i++; }
        else if (b >= 0xe0 && b <= 0xef) { if (b === 0xe0) d.lower = 0xa0; if (b === 0xed) d.upper = 0x9f; d.bytesNeeded = 2; d.codePoint = b & 0x0f; i++; }
        else if (b >= 0xf0 && b <= 0xf4) { if (b === 0xf0) d.lower = 0x90; if (b === 0xf4) d.upper = 0x8f; d.bytesNeeded = 3; d.codePoint = b & 0x07; i++; }
        else { if (d.fatal) decodeThrow(); out += '�'; i++; }
      } else if (b < d.lower || b > d.upper) {
        resetSeq(d);
        if (d.fatal) decodeThrow();
        out += '�';
        // reprocess b as a lead byte (do not advance i)
      } else {
        d.lower = 0x80; d.upper = 0xbf;
        d.codePoint = (d.codePoint << 6) | (b & 0x3f);
        d.bytesSeen++; i++;
        if (d.bytesSeen === d.bytesNeeded) { out += fromCodePoint(d.codePoint); resetSeq(d); }
      }
    }
    return out;
  };
  const decodeFlush = (d) => {
    if (d.bytesNeeded === 0) return '';
    resetSeq(d);
    if (d.fatal) decodeThrow();
    return '�';
  };
  // Resolve a BufferSource to a {bytes, length} without touching a page-patched prototype getter.
  // A detached ArrayBuffer (or a view over one) is a zero-length byte sequence in Chrome, so
  // decode() returns "" rather than throwing; constructing a view over detached memory throws, so
  // a throw here is treated as empty.
  const empty = () => ({ bytes: new Uint8(0), length: 0 });
  const checkedBuffer = (buffer,view=false) => {
    let ordinary=false;
    try { apply(abByteLen,buffer,[]);ordinary=true; } catch (_e) { /* shared or invalid */ }
    if(ordinary) {
      if(abResizable && apply(abResizable,buffer,[])) throw new TypeErr('Resizable buffer is not allowed');
      return;
    }
    if(!sabByteLen)throw new TypeErr('Expected BufferSource');
    apply(sabByteLen,buffer,[]);
    // DOM-DEVIATION:text-decoder-shared-input
    if(!codecNative('shared'))throw new TypeErr(view?"Failed to execute 'decode' on 'TextDecoder': The provided ArrayBufferView value must not be shared.":'Shared buffer is not allowed');
    if(sabGrowable && apply(sabGrowable,buffer,[]))throw new TypeErr('Growable buffer is not allowed');
  };
  const viewOf = (input) => {
    if(input===undefined)return empty();
    if(isView(input)) {
      let buffer,dv=false;
      try { buffer=apply(taBuffer,input,[]); } catch (_e) { dv=true;buffer=apply(dvBuffer,input,[]); }
      checkedBuffer(buffer,true);
      try {
        const offset=apply(dv?dvByteOff:taByteOff,input,[]),length=apply(dv?dvByteLen:taByteLen,input,[]);
        return {bytes:new Uint8(buffer,offset,length),length};
      }catch(_e){return empty();}
    }
    checkedBuffer(input);
    try {const bytes=new Uint8(input);return {bytes,length:apply(taLength,bytes,[])};}catch(_e){return empty();}
  };
  const decoderOptions = (options) => {
    if (options === undefined || options === null) return {};
    if (typeof options !== 'object' && typeof options !== 'function') throw new TypeErr('The provided value is not a dictionary.');
    return options;
  };
  function TextDecoderImpl(label, options) {
    const labelText = label === undefined ? 'utf-8' : usv(label);
    const opts = decoderOptions(options);
    const fatal = !!opts.fatal, ignoreBOM = !!opts.ignoreBOM;
    const normalized = normalizeLabel(labelText);
    if (normalized === null)
      throw new RangeErr("Failed to construct 'TextDecoder': The encoding label provided ('" + labelText + "') is invalid.");
    const state = {
      encoding: normalized,
      fatal,
      ignoreBOM,
      nativeToken: null,
      doNotFlush: false,
      bomSeen: false,
      bytesNeeded: 0, bytesSeen: 0, codePoint: 0, lower: 0x80, upper: 0xbf,
    };
    mapSet(decoderState, this, state);
    registerPlatform(this, 'TextDecoder');
  }
  const TD = TextDecoderImpl.prototype;
  accessor(TD, 'encoding', function () { return brandDecoder(this).encoding; });
  accessor(TD, 'fatal', function () { return brandDecoder(this).fatal; });
  accessor(TD, 'ignoreBOM', function () { return brandDecoder(this).ignoreBOM; });
  method(TD, 'decode', function (input, options) {
    const d = brandDecoder(this);
    const view = viewOf(input);
    const stream = !!decoderOptions(options).stream;
    if (!d.doNotFlush) { resetSeq(d); d.bomSeen = false; }
    d.doNotFlush = stream;
    let out;
    if (d.encoding === 'utf-8' && !d.fatal) {
      out = decodeBytes(d, view.bytes, apply(taLength, view.bytes, []));
      if (!stream) out += decodeFlush(d);
    } else {
      if (!d.nativeToken) d.nativeToken = codecNative('open', d.encoding);
      out = codecNative('decode', d.nativeToken, view.bytes, !stream, d.fatal);
      if (out === false) {
        d.nativeToken = null; d.doNotFlush = false;
        throw new TypeErr('TextDecoder stream state is unavailable');
      }
      // DOM-DEVIATION:text-decoder-fatal-reset
      // Only a fatal streaming error in spec mode returns this reset signal.
      if (out === true) {
        d.nativeToken = null;
        d.doNotFlush = false;
        decodeThrow();
      }
      if (!stream) d.nativeToken = null;
      if (out === null) decodeThrow();
    }
    if (!d.ignoreBOM && !d.bomSeen && out.length > 0) {
      if ((d.encoding === 'utf-8' || d.encoding === 'utf-16le' || d.encoding === 'utf-16be') && charCode(out, 0) === 0xfeff) out = sliceFrom(out, 1);
      d.bomSeen = true;
    }
    return out;
  }, 0);
  tag(TD, 'TextDecoder');
  if (!keepHostDecoder) iface(TextDecoderImpl, 'TextDecoder', 0);
  // Bare installs publish all constructors together; failed commits restore host slots.
  if (bare) {
    const names = ['URLSearchParams', 'URL', 'TextEncoder', 'TextDecoder'];
    const previous = [], committed = [];
    for (let i = 0; i < names.length; i++) previous[i] = getOwnPropertyDescriptor(realGlobal, names[i]);
    try {
      for (let i = 0; i < names.length; i++) {
        const descriptor = getOwnPropertyDescriptor(g, names[i]);
        if (descriptor) {
          defineProperty(realGlobal, names[i], descriptor);
          committed[committed.length] = i;
        }
      }
      ns.standalonePlatformGlobalsInstalled = true;
    } catch (error) {
      for (let i = committed.length - 1; i >= 0; i--) {
        const index = committed[i];
        if (previous[index]) defineProperty(realGlobal, names[index], previous[index]);
        else delete realGlobal[names[index]];
      }
      throw error;
    }
  }
})();
