(() => {
  const channel = new MessageChannel(), rows = [];
  const values = [
    ['URL', new URL('https://example.test/?a=b')],
    ['URLSearchParams', new URLSearchParams('a=b')],
    ['live URLSearchParams', new URL('https://example.test/?a=b').searchParams],
    ['TextEncoder', new TextEncoder()],
    ['TextDecoder', new TextDecoder()],
  ];
  for (const [name, real] of values) {
    const prototype = Object.getPrototypeOf(real);
    for (const [kind, value] of [
      ['real', real],
      ['forged', Object.create(prototype)],
      ['changed prototype', Object.setPrototypeOf(Object.create(null), prototype)],
    ]) {
      let reads = 0;
      Object.defineProperty(value, 'constructor', { get() { reads++; throw Error('guest constructor'); } });
      for (const route of ['structuredClone', 'postMessage']) {
        let result;
        try {
          if (route === 'postMessage') { channel.port2.postMessage(value); result = 'sent'; }
          else {
            const copy = structuredClone(value);
            result = Object.getPrototypeOf(copy) === Object.prototype && Object.keys(copy).length === 0 ? 'plain' : 'other';
          }
        } catch (error) { result = error.name; }
        rows.push({ name, kind, route, result, reads });
      }
    }
    Object.setPrototypeOf(real, null);
    for (const route of ['structuredClone', 'postMessage']) {
      let result;
      try { route === 'postMessage' ? channel.port2.postMessage(real) : structuredClone(real); result = 'accepted'; }
      catch (error) { result = error.name; }
      rows.push({ name, kind: 'real null prototype', route, result });
    }
  }
  channel.port1.close(); channel.port2.close();
  return JSON.stringify(rows);
})()
