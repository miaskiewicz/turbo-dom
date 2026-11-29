(async () => {
  const host = document.createElement('div');
  host.innerHTML = '<button id=inv interestfor=target>inv</button><div id=target>target</div><button id=other>other</button>';
  document.body.append(host);
  const inv = host.querySelector('#inv'), target = host.querySelector('#target'), other = host.querySelector('#other');
  const read = () => ({ source: inv.matches(':interest-source'), destination: target.matches(':interest-target'), other: other.matches(':interest-source') });
  try {
    inv.focus();
    let baseline;
    for (let attempt = 0; attempt < 20; attempt++) {
      baseline = read();
      if (baseline.source && baseline.destination) break;
      await new Promise(resolve => setTimeout(resolve, 50));
    }
    if (!baseline.source || !baseline.destination || baseline.other) return { featureObserved: false, baseline };
    const originalIndex = Object.getOwnPropertyDescriptor(Array.prototype, '0');
    const originalPush = Object.getOwnPropertyDescriptor(Array.prototype, 'push');
    let setterCalls = 0, pushCalls = 0, setterControl = false, ownControl = false, selectorError = null, poisoned;
    Object.defineProperty(Array.prototype, '0', { configurable: true, set() { setterCalls++; throw Error('guest array index setter'); } });
    Object.defineProperty(Array.prototype, 'push', { configurable: true, writable: true, value() { pushCalls++; throw Error('guest push'); } });
    try {
      try { const inherited = []; inherited[0] = 'x'; } catch (error) { setterControl = error.message === 'guest array index setter'; }
      const own = []; Object.defineProperty(own, '0', { value: 'x', writable: true, enumerable: true, configurable: true });
      ownControl = own.length === 1 && own[0] === 'x';
      setterCalls = 0;
      try { poisoned = read(); } catch (error) { selectorError = { name: error.name, message: error.message }; }
    } finally {
      if (originalIndex) Object.defineProperty(Array.prototype, '0', originalIndex); else delete Array.prototype[0];
      Object.defineProperty(Array.prototype, 'push', originalPush);
    }
    return { featureObserved: true, baseline, setterControl, ownControl, poisoned, selectorError, setterCalls, pushCalls };
  } finally {
    inv.blur(); host.remove();
  }
})()
