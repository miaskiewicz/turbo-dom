// Platform globals probe (miaskiewicz/turbo-dom gap/platform-globals): URL, URLSearchParams,
// TextEncoder, TextDecoder. Runs unchanged in branded Chrome and in the binding; every branch of
// platform_globals.js is exercised here. Thrown cases capture only `e.name` (the error TYPE), so
// the pin does not couple to Chrome's exact message wording. Returns a JSON string.
(() => {
  const win = typeof window !== 'undefined' ? window : globalThis;
  const URLc = win.URL, USP = win.URLSearchParams, TE = win.TextEncoder, TD = win.TextDecoder;
  const names = (o) => Object.getOwnPropertyNames(o);
  const errName = (fn) => { try { fn(); return 'no throw'; } catch (e) { return e.name; } };
  const bytes = (u8) => Array.prototype.slice.call(u8);
  // An interface object's own `prototype` descriptor flags (Chrome: writable:false,
  // enumerable:false, configurable:false — a plain function's would be writable:true).
  const protoDesc = (ctor) => {
    const d = Object.getOwnPropertyDescriptor(ctor, 'prototype');
    return d ? { writable: !!d.writable, enumerable: !!d.enumerable, configurable: !!d.configurable } : null;
  };
  const fnDesc = (ctor, name) => {
    const v = ctor[name];
    const d = Object.getOwnPropertyDescriptor(ctor, name);
    return {
      type: typeof v,
      name: typeof v === 'function' ? v.name : null,
      length: typeof v === 'function' ? v.length : null,
      enumerable: d ? !!d.enumerable : null,
      configurable: d ? !!d.configurable : null,
      writable: d ? !!d.writable : null,
    };
  };
  const out = {};

  // ---- interface shape ----
  out.shape = {
    URL: typeof URLc, URLSearchParams: typeof USP, TextEncoder: typeof TE, TextDecoder: typeof TD,
    URLName: URLc.name, URLLength: URLc.length,
    USPName: USP.name, USPLength: USP.length,
    TEName: TE.name, TELength: TE.length,
    TDName: TD.name, TDLength: TD.length,
    URLProtoNames: names(URLc.prototype),
    URLStatics: ['canParse', 'parse'].map((k) => typeof URLc[k]),
    USPProtoNames: names(USP.prototype),
    TEProtoNames: names(TE.prototype),
    TDProtoNames: names(TD.prototype),
    URLTag: URLc.prototype[Symbol.toStringTag],
    USPTag: USP.prototype[Symbol.toStringTag],
    TETag: TE.prototype[Symbol.toStringTag],
    TDTag: TD.prototype[Symbol.toStringTag],
    uspIteratorIsEntries: USP.prototype[Symbol.iterator] === USP.prototype.entries,
    callWithoutNew: errName(() => URLc('https://a/')),
    constructNoArg: errName(() => new URLc()),
    // Interface-object `prototype` is non-writable (F1).
    URLProtoDescriptor: protoDesc(URLc),
    USPProtoDescriptor: protoDesc(USP),
    TEProtoDescriptor: protoDesc(TE),
    TDProtoDescriptor: protoDesc(TD),
  };

  // ---- URL object-URL statics (F2): presence + the non-Blob TypeError ----
  out.objectUrl = {
    createObjectURL: fnDesc(URLc, 'createObjectURL'),
    revokeObjectURL: fnDesc(URLc, 'revokeObjectURL'),
    createNoArg: errName(() => URLc.createObjectURL()),
    createNonBlob: errName(() => URLc.createObjectURL({})),
    createNull: errName(() => URLc.createObjectURL(null)),
    revokeNoArg: errName(() => URLc.revokeObjectURL()),
    revokeString: errName(() => URLc.revokeObjectURL('blob:null/x')),
  };

  // ---- URL parsing ----
  const dump = (u) => ({
    href: u.href, origin: u.origin, protocol: u.protocol, username: u.username, password: u.password,
    host: u.host, hostname: u.hostname, port: u.port, pathname: u.pathname, search: u.search, hash: u.hash,
    toString: u.toString(), toJSON: u.toJSON(),
  });
  out.parse = {
    full: dump(new URLc('https://user:pass@example.com:8080/p/a/t/h?query=1&x=2#frag')),
    relativeAbsPath: dump(new URLc('/foo?x=1', 'https://example.com/bar/baz')),
    relativeSegment: dump(new URLc('baz', 'https://example.com/foo/bar')),
    dotSegments: dump(new URLc('https://example.com/a/b/../c/./d')),
    defaultPortDropped: dump(new URLc('http://example.com:80/path')),
    nonDefaultPort: dump(new URLc('https://example.com:444/')),
    spaceInPath: dump(new URLc('https://example.com/a b/c?d e')),
    unicodeHost: dump(new URLc('https://xn--exmple.com/')),
    idnaHost: dump(new URLc('https://x\u00e4mple.com/')),
    percentInQuery: dump(new URLc('https://example.com/?a=%20&b=c+d')),
    noPath: dump(new URLc('http://example.com')),
    file: dump(new URLc('file:///C:/dir/file.txt')),
    dataUrl: dump(new URLc('data:text/plain,hello%20world')),
    uppercaseScheme: dump(new URLc('HTTP://Example.COM/Path')),
    trailingDotsHost: dump(new URLc('https://example.com./')),
    ipv4: dump(new URLc('http://192.168.0.1:81/')),
    invalidNoScheme: errName(() => new URLc('not a url')),
    invalidSchemeOnly: errName(() => new URLc('http://')),
    invalidRelativeNoBase: errName(() => new URLc('/relative')),
    badBase: errName(() => new URLc('/foo', 'not a base')),
    symbolArg: errName(() => new URLc(Symbol('x'))),
  };

  // ---- URL setters ----
  const s1 = new URLc('https://user:pass@example.com:8080/path?a=1#frag');
  const setters = {};
  s1.protocol = 'http:'; setters.protocol = s1.href;
  s1.username = 'bob'; setters.username = s1.href;
  s1.password = 'secret'; setters.password = s1.href;
  s1.hostname = 'other.example'; setters.hostname = s1.href;
  s1.port = '9000'; setters.port = s1.href;
  s1.pathname = '/new/path'; setters.pathname = s1.href;
  s1.search = '?z=99'; setters.search = s1.href;
  s1.hash = '#top'; setters.hash = s1.href;
  s1.host = 'host.example:1234'; setters.host = s1.href;
  const s2 = new URLc('https://a.example/');
  s2.href = 'http://b.example/other?q=1';
  setters.hrefReparse = dump(s2);
  setters.hrefInvalid = errName(() => { s2.href = 'nonsense'; });
  setters.portDefaultCleared = (() => { const u = new URLc('https://x.example:8080/'); u.port = '443'; return u.href; })();
  out.setters = setters;

  // ---- URL.searchParams coupling ----
  const u3 = new URLc('https://example.com/?a=1&b=2&a=3');
  const sp = u3.searchParams;
  const coupling = {
    isUSP: sp instanceof USP,
    same: u3.searchParams === sp,
    getA: sp.get('a'), getAllA: sp.getAll('a'), size: sp.size,
    toString: sp.toString(),
  };
  sp.append('c', '4');
  coupling.afterAppendSearch = u3.search;
  coupling.afterAppendHref = u3.href;
  sp.set('a', '9');
  coupling.afterSetGetAllA = sp.getAll('a');
  coupling.afterSetSearch = u3.search;
  sp.delete('b');
  coupling.afterDeleteSearch = u3.search;
  u3.search = '?m=1&n=2';
  coupling.afterUrlSearchParams = [...u3.searchParams].map((p) => p.join('='));
  sp.sort && (u3.searchParams.sort(), coupling.afterSort = u3.search);
  const u4 = new URLc('https://example.com/?x=1');
  u4.searchParams.delete('x');
  coupling.emptyDropsQuestionMark = u4.href;
  out.coupling = coupling;

  // ---- URLSearchParams standalone ----
  const usp = {};
  usp.fromString = new USP('a=1&b=2&a=3').toString();
  usp.leadingQuestion = new USP('?a=1&b=2').get('a');
  usp.fromPairs = new USP([['x', '1'], ['y', '2']]).toString();
  usp.fromRecord = new USP({ a: '1', b: '2' }).toString();
  usp.fromEmpty = new USP().toString();
  usp.fromUndefined = new USP(undefined).toString();
  usp.plusDecodes = new USP('a=b+c').get('a');
  const p = new USP();
  p.set('a', 'b c'); usp.spaceEncodes = p.toString();
  p.append('d', 'e&f'); usp.ampEncodes = p.toString();
  p.append('g', 'h'); p.append('g', 'i');
  usp.getAllG = p.getAll('g');
  usp.hasG = p.has('g'); usp.hasGi = p.has('g', 'i'); usp.hasGz = p.has('g', 'z');
  p.delete('g', 'h'); usp.afterDeleteValueGetAllG = p.getAll('g');
  p.delete('g'); usp.afterDeleteNameHasG = p.has('g');
  const sorter = new USP('c=3&a=1&b=2&a=0');
  sorter.sort(); usp.sorted = sorter.toString();
  usp.size = new USP('a=1&b=2&c=3').size;
  // iteration
  const iter = new USP('k1=v1&k2=v2');
  usp.spread = [...iter].map((pair) => pair.join(':'));
  usp.keys = [...iter.keys()]; usp.values = [...iter.values()];
  usp.entries = [...iter.entries()].map((pair) => pair.join('='));
  const fe = [];
  iter.forEach((v, k) => fe.push(k + '=' + v));
  usp.forEach = fe;
  usp.unicode = new USP([['n\u00e9', 'v\u00ea'], ['a b', 'c&d']]).toString();
  usp.getMissing = new USP('a=1').get('zzz');
  usp.getAllMissing = new USP('a=1').getAll('zzz');
  usp.missingArg = errName(() => new USP('a=1').get());
  usp.appendMissingArg = errName(() => new USP().append('x'));
  usp.symbolValue = errName(() => new USP().append('x', Symbol('y')));
  usp.badSequence = errName(() => new USP([['only-one']]));
  usp.wrongReceiver = errName(() => USP.prototype.get.call({}, 'a'));
  // Iterator prototype shape (F7): a dedicated %URLSearchParamsIteratorPrototype% carrying
  // `[Symbol.toStringTag]` "URLSearchParams Iterator" and `next` (on the prototype, not the
  // instance), inheriting %IteratorPrototype% so `it[Symbol.iterator]() === it`; keys/values/entries
  // share the one prototype.
  {
    const it = new USP('a=1&b=2').entries();
    const proto = Object.getPrototypeOf(it);
    const nd = Object.getOwnPropertyDescriptor(proto, 'next');
    const td = Object.getOwnPropertyDescriptor(proto, Symbol.toStringTag);
    usp.iterator = {
      tag: Object.prototype.toString.call(it),
      protoTag: proto[Symbol.toStringTag],
      instanceOwnNames: Object.getOwnPropertyNames(it),
      protoOwnNames: Object.getOwnPropertyNames(proto),
      nextKind: typeof nd.value,
      nextLength: nd.value.length,
      nextName: nd.value.name,
      nextFlags: [nd.writable, nd.enumerable, nd.configurable],
      tagValue: td.value,
      tagFlags: [td.writable, td.enumerable, td.configurable],
      inheritsIteratorProto: Object.getPrototypeOf(proto) === Object.getPrototypeOf(Object.getPrototypeOf([][Symbol.iterator]())),
      selfIterator: it[Symbol.iterator]() === it,
      sharedProto: Object.getPrototypeOf(new USP().keys()) === proto && Object.getPrototypeOf(new USP().values()) === proto,
    };
  }
  out.usp = usp;

  // ---- TextEncoder ----
  const enc = new TE();
  const te = {};
  te.encoding = enc.encoding;
  te.ascii = bytes(enc.encode('ABC'));
  te.multibyte = bytes(enc.encode('h\u00e9llo \u{1D54A}'));
  te.empty = bytes(enc.encode(''));
  te.noArg = bytes(enc.encode());
  te.loneHighSurrogate = bytes(enc.encode('\uD800'));
  te.loneLowSurrogate = bytes(enc.encode('\uDC00'));
  te.surrogatePair = bytes(enc.encode('\uD83D\uDE00'));
  const dest = new Uint8Array(5);
  const info = enc.encodeInto('h\u00e9y', dest);
  te.encodeIntoInfo = { read: info.read, written: info.written };
  te.encodeIntoDest = bytes(dest);
  const small = new Uint8Array(2);
  const info2 = enc.encodeInto('h\u00e9y', small); // é needs 2 bytes: 'h' fits, 'é' would overflow
  te.encodeIntoTruncated = { read: info2.read, written: info2.written };
  te.encodeIntoBadDest = errName(() => enc.encode && new TE().encodeInto('x', [0, 0]));
  te.symbolArg = errName(() => enc.encode(Symbol('x')));
  out.te = te;

  // ---- TextDecoder ----
  const td = {};
  const dec = new TD();
  td.encoding = dec.encoding; td.fatal = dec.fatal; td.ignoreBOM = dec.ignoreBOM;
  td.labelNormalized = new TD('UTF-8').encoding;
  td.labelUtf8 = new TD('utf8').encoding;
  td.basic = dec.decode(new Uint8Array([72, 105]));
  td.multibyte = new TD().decode(new Uint8Array([104, 0xc3, 0xa9, 108, 108, 111, 32, 0xf0, 0x9d, 0x95, 0x8a]));
  td.empty = new TD().decode(new Uint8Array([]));
  td.undef = new TD().decode();
  td.fromArrayBuffer = new TD().decode(new Uint8Array([65, 66]).buffer);
  // BOM handling
  td.bomStripped = new TD().decode(new Uint8Array([0xef, 0xbb, 0xbf, 65]));
  td.bomKept = new TD('utf-8', { ignoreBOM: true }).decode(new Uint8Array([0xef, 0xbb, 0xbf, 65]));
  // invalid bytes
  td.replacement = new TD().decode(new Uint8Array([0xff, 0xfe, 65]));
  td.fatalThrows = errName(() => new TD('utf-8', { fatal: true }).decode(new Uint8Array([0xff])));
  td.fatalIncomplete = errName(() => new TD('utf-8', { fatal: true }).decode(new Uint8Array([0xc3])));
  td.nonFatalIncomplete = new TD().decode(new Uint8Array([0xc3]));
  // streaming: split a 3-byte char across two calls
  const stream = new TD();
  const part1 = stream.decode(new Uint8Array([0xf0, 0x9d]), { stream: true });
  const part2 = stream.decode(new Uint8Array([0x95, 0x8a]), { stream: true });
  const part3 = stream.decode(new Uint8Array([]));
  td.streamParts = [part1, part2 + part3];
  // streaming é split
  const stream2 = new TD();
  td.streamSplit2 = [stream2.decode(new Uint8Array([0xc3]), { stream: true }), stream2.decode(new Uint8Array([0xa9]))];
  td.badLabel = errName(() => new TD('totally-bogus-encoding'));
  td.badInput = errName(() => new TD().decode('not a buffer'));
  td.wrongReceiver = errName(() => TD.prototype.decode.call({}, new Uint8Array([65])));
  // A detached ArrayBuffer (or a view over one) is a zero-length byte sequence: decode returns ""
  // (NOT a throw). ArrayBuffer.prototype.transfer() detaches the source (a V8 intrinsic, so this
  // runs in the bare isolate too — unlike the host structuredClone).
  td.detachedBuffer = (() => { try { const ab = new ArrayBuffer(4); new Uint8Array(ab)[0] = 65; ab.transfer(); return JSON.stringify(new TD().decode(ab)); } catch (e) { return 'THREW:' + e.name; } })();
  td.detachedView = (() => { try { const ab = new ArrayBuffer(4); const v = new Uint8Array(ab); ab.transfer(); return JSON.stringify(new TD().decode(v)); } catch (e) { return 'THREW:' + e.name; } })();
  out.td = td;

  return JSON.stringify(out);
})()
