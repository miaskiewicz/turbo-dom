function probe(makeWindow) {
  const rows = [];
  for (const name of ['Event', 'Node', 'DocumentFragment']) {
    for (const operation of ['assign', 'define-value', 'lock', 'readonly', 'deleted-define', 'deleted-assign']) {
      const {window, dispose} = makeWindow();
      try {
        let writeResult = null;
        if (operation === 'assign') window[name] = 3;
        if (operation === 'define-value') Object.defineProperty(window, name, {value: 4});
        if (operation === 'lock') Object.defineProperty(window, name, {configurable: false});
        if (operation === 'readonly') {
          Object.defineProperty(window, name, {writable: false});
          writeResult = Reflect.set(window, name, 9);
        }
        if (operation === 'deleted-define') { delete window[name]; Object.defineProperty(window, name, {value: 5}); }
        if (operation === 'deleted-assign') { delete window[name]; window[name] = 6; }
        const descriptor = Object.getOwnPropertyDescriptor(window, name);
        const value = typeof descriptor.value === 'function' ? 'function' : descriptor.value;
        rows.push([name, operation, value, descriptor.writable, descriptor.enumerable, descriptor.configurable, writeResult]);
      } finally { dispose(); }
    }
  }
  return rows;
}
