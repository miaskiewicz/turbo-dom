// Same-origin child realm is supplied by the collector; this probe never changes expectations.
(child) => {
  const host = document.createElement('div');
  const shadow = host.attachShadow({mode:'open'});
  const fragment = document.createDocumentFragment();
  const element = document.createElement('span');
  const setups = [
    ['Element', Element.prototype, element, document],
    ['Document', Document.prototype, document, fragment],
    ['DocumentFragment', DocumentFragment.prototype, fragment, element],
    ['ShadowRoot', DocumentFragment.prototype, shadow, element],
  ];
  const capture = call => {
    try { const value = call(); return {kind:'return', value: value === null ? null : typeof value}; }
    catch (error) { return {kind:'throw', name:error.name, message:error.message,
      parentTypeError: error instanceof TypeError, childTypeError: error instanceof child.TypeError}; }
  };
  const rows = {};
  for (const [label, proto, receiver, invalid] of setups) {
    rows[label] = {};
    for (const method of ['querySelector', 'querySelectorAll']) {
      const fn = proto[method];
      let conversions = 0;
      const primitiveSymbol = { [Symbol.toPrimitive](hint) { conversions++; return Symbol('returned'); } };
      rows[label][method] = {
        boxedSymbol: capture(() => Reflect.apply(fn, receiver, [Object(Symbol('boxed'))])),
        returningSymbol: capture(() => Reflect.apply(fn, receiver, [primitiveSymbol])),
        conversionCount: conversions,
        missing: capture(() => Reflect.apply(fn, receiver, [])),
        undefinedArgument: capture(() => Reflect.apply(fn, receiver, [undefined])),
        invalidMissing: capture(() => Reflect.apply(fn, invalid, [])),
        invalidUndefined: capture(() => Reflect.apply(fn, invalid, [undefined])),
        invalidPoison: capture(() => Reflect.apply(fn, invalid, [{ [Symbol.toPrimitive]() { throw Error('converted before brand'); } }])),
      };
    }
  }
  const crossRealm = {};
  for (const owner of ['Element', 'Document', 'DocumentFragment']) {
    const receiver = owner === 'Element' ? element : owner === 'Document' ? document : fragment;
    crossRealm[owner] = {};
    for (const method of ['querySelector', 'querySelectorAll']) {
      const foreign = child[owner].prototype[method];
      crossRealm[owner][method] = {
        foreignGetterSymbol: capture(() => Reflect.apply(foreign, receiver, [Symbol('x')])),
        foreignGetterBoxed: capture(() => Reflect.apply(foreign, receiver, [Object(Symbol('x'))])),
        foreignGetterInvalid: capture(() => Reflect.apply(foreign, {}, [])),
      };
    }
  }
  return {rows, crossRealm};
}
