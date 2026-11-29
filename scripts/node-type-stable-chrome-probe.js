// Evaluated in the oracle page with a live same-origin iframe. Keep results JSON-only.
(frameWindow) => {
  const getter = Object.getOwnPropertyDescriptor(Node.prototype, 'nodeType').get;
  const foreignGetter = Object.getOwnPropertyDescriptor(frameWindow.Node.prototype, 'nodeType').get;
  const describe = (fn) => ({ name: fn.name, length: fn.length,
    hasPrototype: Object.hasOwn(fn, 'prototype'), source: Function.prototype.toString.call(fn),
    construct: attempt(() => new fn()) });
  function attempt(fn) {
    try { const value = fn(); return { ok: true, value }; }
    catch (error) { return { ok: false, name: error.name, message: error.message,
      localTypeError: error instanceof TypeError,
      foreignTypeError: error instanceof frameWindow.TypeError }; }
  }
  const xml = document.implementation.createDocument('', 'root');
  const nodes = {
    document, element: document.createElement('div'), text: document.createTextNode('x'),
    comment: document.createComment('x'), fragment: document.createDocumentFragment(),
    attribute: document.createAttribute('x'), doctype: document.implementation.createDocumentType('html', '', ''),
    processingInstruction: xml.createProcessingInstruction('test', 'data'),
    cdata: xml.createCDATASection('x'), shadow: document.createElement('div').attachShadow({mode: 'open'}),
    svg: document.createElementNS('http://www.w3.org/2000/svg', 'svg'),
    math: document.createElementNS('http://www.w3.org/1998/Math/MathML', 'math'),
  };
  const kinds = Object.fromEntries(Object.entries(nodes).map(([name, node]) => [name,
    { direct: attempt(() => node.nodeType), local: attempt(() => getter.call(node)),
      foreign: attempt(() => foreignGetter.call(node)) }]));
  const revoked = Proxy.revocable(nodes.element, {}); revoked.revoke();
  const invalid = { undefined, null: null, number: 1, string: 'x', boolean: true,
    symbol: Symbol('x'), object: {}, prototypeImpostor: Object.create(Node.prototype),
    proxy: new Proxy(nodes.element, {}), revokedProxy: revoked.proxy, window, foreignWindow: frameWindow };
  const receivers = Object.fromEntries(Object.entries(invalid).map(([name, value]) => [name,
    { local: attempt(() => Reflect.apply(getter, value, [])), foreign: attempt(() => Reflect.apply(foreignGetter, value, [])) }]));
  const descriptor = Object.getOwnPropertyDescriptor(Node.prototype, 'nodeType');
  const child = frameWindow.document.createElement('div');
  const crossRealm = {
    parentGetterChild: attempt(() => getter.call(child)),
    childGetterParent: attempt(() => foreignGetter.call(nodes.element)),
    extraArgument: attempt(() => getter.call(child, { [Symbol.toPrimitive]() { throw Error('converted'); } })),
    beforeAdoption: attempt(() => foreignGetter.call(child)),
  };
  document.adoptNode(child);
  crossRealm.afterAdoptionParent = attempt(() => getter.call(child));
  crossRealm.afterAdoptionChild = attempt(() => foreignGetter.call(child));
  crossRealm.adoptedOwnerIsParent = child.ownerDocument === document;
  return { descriptor: { enumerable: descriptor.enumerable, configurable: descriptor.configurable,
    hasSetter: descriptor.set !== undefined, localGetter: describe(getter), foreignGetter: describe(foreignGetter) },
    kinds, receivers, crossRealm };
}
