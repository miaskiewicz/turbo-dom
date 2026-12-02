// Run in Chrome with a same-origin child Window supplied by the collector.
(child) => {
  if (!child || child === globalThis || !child.document || child.document === document ||
      typeof child.Element !== 'function' || child.Element === Element ||
      typeof child.TypeError !== 'function' || child.TypeError === TypeError) {
    throw new Error('probe requires an independently initialized same-origin child realm');
  }
  const host = document.createElement('div');
  const target = document.createElement('span');
  target.className = 'ok'; host.append(target); document.body.append(host);
  const frag = document.createDocumentFragment(); frag.append(document.createElement('i'));
  const shadow = document.createElement('div').attachShadow({mode:'open'});
  const methods = [
    ['matches', Element.prototype.matches, target],
    ['closest', Element.prototype.closest, target],
    ['webkitMatchesSelector', Element.prototype.webkitMatchesSelector, target],
    ['elementQuery', Element.prototype.querySelector, host],
    ['elementQueryAll', Element.prototype.querySelectorAll, host],
    ['documentQuery', Document.prototype.querySelector, document],
    ['documentQueryAll', Document.prototype.querySelectorAll, document],
    ['fragmentQuery', DocumentFragment.prototype.querySelector, frag],
    ['fragmentQueryAll', DocumentFragment.prototype.querySelectorAll, frag],
    ['shadowQuery', DocumentFragment.prototype.querySelector, shadow],
    ['shadowQueryAll', DocumentFragment.prototype.querySelectorAll, shadow],
  ];
  const marker = new Error('unique sentinel');
  const capture = (fn, receiver, arg, sentinel = marker, expected = undefined) => {
    try { const value = Reflect.apply(fn, receiver, [arg]);
      const result = {kind:'return', type: value === null ? 'null' : typeof value};
      if (expected !== undefined) result.matchesExpected = value === expected;
      return result; }
    catch (error) { return {kind:'throw', name:error.name, message:error.message,
      sentinel:error === sentinel, parentTypeError:error instanceof TypeError,
      childTypeError:error instanceof child.TypeError}; }
  };
  const make = () => {
    const log = [];
    const callable = () => {}; callable.toString = () => { log.push('function toString'); return '.ok'; };
    const fnProxy = new Proxy(function () { return '.ok'; }, {apply(target, receiver, args) {log.push('proxy apply:' + args[0]); return Reflect.apply(target, receiver, args);}});
    const rev = Proxy.revocable(function () { return '.ok'; }, {}); rev.revoke();
    const selectorProxy = new Proxy({}, {get(target, key) {log.push('get:' + String(key)); if (key === Symbol.toPrimitive) return undefined; if (key === 'toString') return () => '.ok'; return Reflect.get(target,key);}});
    const cases = {
      nonCallable: {[Symbol.toPrimitive]: 1},
      exoticObject: {[Symbol.toPrimitive]() { log.push('exotic object'); return {}; }},
      exoticFunction: {[Symbol.toPrimitive]() { log.push('exotic function'); return () => {}; }},
      exoticNull: {[Symbol.toPrimitive]: null, toString() {log.push('null toString'); return '.ok';}},
      exoticUndefined: {[Symbol.toPrimitive]: undefined, toString() {log.push('undefined toString'); return '.ok';}},
      getterThrows: {get [Symbol.toPrimitive]() {log.push('getter throws'); throw marker;}},
      proxyGetThrows: new Proxy({}, {get() {log.push('proxy throws'); throw marker;}}),
      callableProxyHook: {[Symbol.toPrimitive]: fnProxy},
      revokedProxyHook: {[Symbol.toPrimitive]: rev.proxy},
      callableSelector: callable,
      selectorProxy,
      ordinaryOrder: {toString() {log.push('toString'); return {};}, valueOf() {log.push('valueOf'); return '.ok';}},
      ordinaryFailure: {toString() {log.push('toString'); return {};}, valueOf() {log.push('valueOf'); return {}; }},
      returningSymbol: {[Symbol.toPrimitive](hint) {log.push('symbol:' + hint); return Symbol('x');}},
    };
    return {log, cases};
  };
  const results = {};
  try {
    for (const [name, method, receiver] of methods) {
      results[name] = {};
      for (const caseName of Object.keys(make().cases)) {
        const {log, cases} = make();
        results[name][caseName] = {result:capture(method, receiver, cases[caseName]), log};
      }
    }
    const foreign = document.implementation.createHTMLDocument('foreign');
    const adopted = document.createElement('div'); adopted.innerHTML = '<b class="ok"></b>';
    document.body.append(adopted);
    const adoptedChild = adopted.firstElementChild, adoptedTrace = [];
    const adoptedResult = capture(Element.prototype.querySelector, adopted, {
      [Symbol.toPrimitive](hint) { adoptedTrace.push(['before', hint, adopted.ownerDocument === document, adopted.isConnected]);
        foreign.adoptNode(adopted); adoptedTrace.push(['after', adopted.ownerDocument === foreign, adopted.isConnected]); return '.ok'; },
    }, marker, adoptedChild);
    const adoptedSymbol = document.createElement('div');
    const symbolTrace = [];
    const adoptedSymbolResult = capture(Element.prototype.querySelector, adoptedSymbol, {
      [Symbol.toPrimitive](hint) { symbolTrace.push(['before', hint, adoptedSymbol.ownerDocument === document]);
        foreign.adoptNode(adoptedSymbol); symbolTrace.push(['after', adoptedSymbol.ownerDocument === foreign]); return Symbol('x'); },
    });
    const invalidated = document.createElement('div');
    invalidated.className = 'ok'; document.body.append(invalidated);
    const detachTrace = [];
    const detachResult = capture(Element.prototype.matches, invalidated, {
      [Symbol.toPrimitive](hint) { detachTrace.push(['before', hint, invalidated.isConnected]);
        invalidated.remove(); detachTrace.push(['after', invalidated.isConnected]); return '.ok'; },
    }, marker, true);
    const childAdopted = document.createElement('div'); childAdopted.innerHTML = '<b class="ok"></b>';
    document.body.append(childAdopted);
    const childAdoptedElement = childAdopted.firstElementChild, childAdoptTrace = [];
    const childAdoptResult = capture(Element.prototype.querySelector, childAdopted, {
      [Symbol.toPrimitive](hint) { childAdoptTrace.push(['before', hint, childAdopted.ownerDocument === document, childAdopted.isConnected]);
        child.document.adoptNode(childAdopted); childAdoptTrace.push(['after', childAdopted.ownerDocument === child.document, childAdopted.isConnected]); return '.ok'; },
    }, marker, childAdoptedElement);
    const other = child.Element.prototype.querySelector;
    const crossRealm = capture(other, host, {[Symbol.toPrimitive]() { return Symbol('x'); }});
    const childReceiver = child.document.createElement('div');
    const reverseCrossRealm = capture(Element.prototype.querySelector, childReceiver, {[Symbol.toPrimitive]() { return Symbol('x'); }});
    return {results, reentrancy:{adoptedResult, adoptedTrace, ownerChanged:adopted.ownerDocument === foreign,
      adoptedSymbolResult, symbolTrace, symbolOwnerChanged:adoptedSymbol.ownerDocument === foreign,
      detachResult, detachTrace, childAdoptResult, childAdoptTrace,
      childOwnerChanged:childAdopted.ownerDocument === child.document, crossRealm, reverseCrossRealm}};
  } finally { host.remove(); }
}
