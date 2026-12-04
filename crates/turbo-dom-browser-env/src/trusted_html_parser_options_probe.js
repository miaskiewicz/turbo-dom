(() => {
  // turbo-dom#599: the Chrome 158 TrustedHTMLParserOptions surface and the
  // TrustedTypePolicy.createParserOptions factory, captured both from real Chrome 158 and
  // from the native binding so the two are compared leaf for leaf. Only the browsing-context-
  // free surface is probed here; cross-realm / iframe / secure-context behaviour is recorded
  // as prose evidence in the issue (the unit harness has no child browsing context).
  const key = (k) => (typeof k === 'symbol' ? String(k) : k);
  const descriptor = (object, name) => {
    const d = Object.getOwnPropertyDescriptor(object, name);
    if (!d) return null;
    const row = { key: key(name), enumerable: d.enumerable, configurable: d.configurable };
    if ('value' in d) {
      row.writable = d.writable;
      row.type = typeof d.value;
      if (typeof d.value === 'function') { row.name = d.value.name; row.length = d.value.length; }
      else if (d.value === null || ['string', 'number', 'boolean'].includes(typeof d.value)) row.value = d.value;
    } else {
      row.get = d.get ? [d.get.name, d.get.length] : null;
      row.set = d.set ? [d.set.name, d.set.length] : null;
    }
    return row;
  };
  const shape = (object) => Reflect.ownKeys(object).map((name) => descriptor(object, name));
  const error = (fn) => { try { const value = fn(); return { ok: true, value: value === undefined ? null : value }; } catch (e) { return { error: e.name, message: e.message }; } };
  const policy = trustedTypes.createPolicy('control599', { createParserOptions: (value) => value, createHTML: (value) => value });
  const inputs = [{}, { sanitizer: 'default' }, { sanitizer: null }, { runScripts: true }, { runScripts: false }, null, 'x', true, 1].map((value) => {
    try {
      const result = policy.createParserOptions(value);
      return { tag: Object.prototype.toString.call(result), string: String(result), instance: result instanceof TrustedHTMLParserOptions, ownKeys: Reflect.ownKeys(result).length };
    } catch (e) { return { error: e.name, message: e.message }; }
  });
  return {
    onWindow: typeof TrustedHTMLParserOptions,
    windowDescriptor: descriptor(window, 'TrustedHTMLParserOptions'),
    constructorShape: shape(TrustedHTMLParserOptions),
    prototypeParentIsObject: Object.getPrototypeOf(TrustedHTMLParserOptions.prototype) === Object.prototype,
    prototypeShape: shape(TrustedHTMLParserOptions.prototype),
    constructNew: error(() => { new TrustedHTMLParserOptions(); return true; }),
    constructCall: error(() => { TrustedHTMLParserOptions(); return true; }),
    policyMethod: descriptor(TrustedTypePolicy.prototype, 'createParserOptions'),
    policyPrototypeKeys: Reflect.ownKeys(TrustedTypePolicy.prototype).map(key),
    inputs,
  };
})()
