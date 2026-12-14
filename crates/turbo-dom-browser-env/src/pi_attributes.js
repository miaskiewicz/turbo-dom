(function () {
  const native = globalThis.__piAttributesNative;
  delete globalThis.__piAttributesNative;
  const apply = Reflect.apply, define = Object.defineProperty, str = String;
  const kind = Object.getOwnPropertyDescriptor(Node.prototype, 'nodeType').get;
  const make = __tsNs.makeNativeFunction;
  const names = ['hasAttributes', 'getAttributeNames', 'getAttribute', 'hasAttribute', 'setAttribute', 'removeAttribute', 'toggleAttribute'];
  const lengths = [0, 0, 1, 1, 2, 1, 1];
  const convert = value => { if (typeof value === 'symbol') throw new TypeError('Cannot convert a Symbol to a string'); return str(value); };
  for (let i = 0; i < names.length; i++) {
    const op = i, name = names[i], length = lengths[i];
    const method = make(function () {
      if (apply(kind, this, []) !== 7) throw new TypeError('Illegal invocation');
      if (arguments.length < length) throw new TypeError(name + ' requires ' + length + ' arguments');
      const key = length ? convert(arguments[0]) : undefined;
      const value = op === 4 ? convert(arguments[1]) : undefined;
      const force = op === 6 && arguments[1] !== undefined ? !!arguments[1] : undefined;
      return apply(native, this, [op, key, value, force]);
    }, name, length);
    define(ProcessingInstruction.prototype, name, {value: method, writable: true, enumerable: true, configurable: true});
  }
})();
