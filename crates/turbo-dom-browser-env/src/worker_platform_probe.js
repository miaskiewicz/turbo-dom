(() => {
  const names = ['URL', 'URLSearchParams', 'TextEncoder', 'TextDecoder'];
  const exposure = Object.fromEntries([...names, 'window', 'document', 'Window', 'Document', 'Element', 'DOMError'].map(name => [name, typeof globalThis[name]]));
  if (names.some(name => exposure[name] !== 'function')) return JSON.stringify({ exposure });
  const url = new URL('../c?x=1', 'https://a.example/b/');
  url.searchParams.append('x', 'two words');
  const values = [new URL('https://a.example'), new URLSearchParams('a=b'), new TextEncoder(), new TextDecoder()];
  const clones = [];
  for (let i = 0; i < values.length; i++) {
    for (const [kind, value] of [['real', values[i]], ['forged', Object.create(Object.getPrototypeOf(values[i]))]]) {
      let reads = 0;
      Object.defineProperty(value, 'constructor', { get() { reads++; throw Error('guest'); } });
      let result;
      try { const copy = structuredClone(value); result = Object.getPrototypeOf(copy) === Object.prototype && Object.keys(copy).length === 0 ? 'plain' : 'other'; }
      catch (error) { result = error.name; }
      clones.push({ name: names[i], kind, result, reads });
    }
  }
  const getError = (callback) => { try { callback(); return 'accepted'; } catch (error) { return error.name; } };
  return JSON.stringify({
    exposure,
    url: [url.href, url.origin, [...url.searchParams]],
    encoding: [...new TextEncoder().encode('Aé😀')],
    decoding: new TextDecoder().decode(Uint8Array.of(65, 195, 169)),
    errors: [getError(() => new URL('/relative')), getError(() => TextEncoder.prototype.encode.call({}, 'a')), getError(() => new TextDecoder('bad-encoding'))],
    descriptors: names.map(name => { const ctor = globalThis[name], d = Object.getOwnPropertyDescriptor(ctor, 'prototype'); return [ctor.name, ctor.length, d.writable, d.enumerable, d.configurable, Function.prototype.toString.call(ctor).includes('[native code]')]; }),
    clones,
  });
})()
