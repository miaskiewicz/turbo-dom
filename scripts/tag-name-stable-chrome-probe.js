// Evaluated in the oracle page with a live same-origin iframe. Keep results JSON-only.
(frameWindow) => {
  const getter = Object.getOwnPropertyDescriptor(Element.prototype, 'tagName').get;
  const foreignGetter = Object.getOwnPropertyDescriptor(frameWindow.Element.prototype, 'tagName').get;
  function attempt(fn) {
    try { return { ok: true, value: fn() }; }
    catch (error) { return { ok: false, name: error.name, message: error.message,
      localTypeError: error instanceof TypeError,
      foreignTypeError: error instanceof frameWindow.TypeError }; }
  }
  const units = (string) => Array.from({ length: string.length }, (_, index) => string.charCodeAt(index));
  const inspect = (node) => ({ direct: attempt(() => units(node.tagName)),
    local: attempt(() => units(getter.call(node))), foreign: attempt(() => units(foreignGetter.call(node))),
    namespaceURI: node.namespaceURI, prefix: node.prefix, localName: units(node.localName) });
  const htmlDoc = document.implementation.createHTMLDocument('html');
  const xmlDoc = document.implementation.createDocument(null, 'MixedRoot');
  const nodes = {
    htmlMixed: document.createElement('DiV'), htmlCustom: document.createElement('x-MiXeD'),
    htmlOtherDocument: htmlDoc.createElement('DiV'), xmlRoot: xmlDoc.documentElement,
    xmlMixed: xmlDoc.createElement('MiXeD'), xmlPrefixed: xmlDoc.createElementNS('urn:test', 'p:MiXeD'),
    svg: document.createElementNS('http://www.w3.org/2000/svg', 'linearGradient'),
    svgPrefixed: document.createElementNS('http://www.w3.org/2000/svg', 's:linearGradient'),
    math: document.createElementNS('http://www.w3.org/1998/Math/MathML', 'math'),
    mathPrefixed: document.createElementNS('http://www.w3.org/1998/Math/MathML', 'm:MiXeD'),
  };
  const names = Object.fromEntries(Object.entries(nodes).map(([name, node]) => [name, inspect(node)]));
  const utf16 = Object.fromEntries([
    ['loneHigh', '\ud800'], ['loneLow', '\udc00'], ['astral', '\ud800\udc00'],
    ['mixedHigh', 'a\ud800'], ['mixedLow', 'a\udc00'],
  ].map(([name, value]) => [name, {
    html: attempt(() => inspect(document.createElement(value))),
    xml: attempt(() => inspect(xmlDoc.createElement(value))),
    xmlNamespace: attempt(() => inspect(xmlDoc.createElementNS('urn:test', value))),
  }]));
  const revoked = Proxy.revocable(nodes.htmlMixed, {}); revoked.revoke();
  const invalid = { undefined, null: null, number: 1, string: 'x', boolean: true,
    symbol: Symbol('x'), object: {}, prototypeImpostor: Object.create(Element.prototype),
    document, text: document.createTextNode('x'), proxy: new Proxy(nodes.htmlMixed, {}),
    revokedProxy: revoked.proxy, window, foreignWindow: frameWindow };
  const receivers = Object.fromEntries(Object.entries(invalid).map(([name, value]) => [name,
    { local: attempt(() => Reflect.apply(getter, value, [])),
      foreign: attempt(() => Reflect.apply(foreignGetter, value, [])) }]));
  const child = frameWindow.document.createElementNS('http://www.w3.org/2000/svg', 's:linearGradient');
  const crossRealm = { before: inspect(child), ownerBefore: child.ownerDocument === frameWindow.document,
    extraArgument: attempt(() => units(getter.call(child, { [Symbol.toPrimitive]() { throw Error('converted'); } }))) };
  document.adoptNode(child);
  crossRealm.after = inspect(child);
  crossRealm.ownerAfter = child.ownerDocument === document;
  return { names, utf16, receivers, crossRealm };
}
