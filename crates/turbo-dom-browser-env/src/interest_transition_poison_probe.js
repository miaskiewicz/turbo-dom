(async () => {
  const define = Object.defineProperty, descriptor = Object.getOwnPropertyDescriptor;
  const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));
  const make = () => {
    const host = document.createElement('div');
    host.innerHTML = '<button id=inv interestfor=target>inv</button><div id=target>target</div><button id=other>other</button>';
    document.body.append(host);
    return { host, inv: host.querySelector('#inv'), target: host.querySelector('#target'), other: host.querySelector('#other') };
  };
  const state = ({ inv, target, other }) => ({
    source: inv.matches(':interest-source'), target: target.matches(':interest-target'),
    other: other.matches(':interest-source'), querySource: document.querySelector(':interest-source') === inv,
    queryTarget: document.querySelector(':interest-target') === target,
  });
  const capture = fn => { try { return { kind: 'return', value: fn() }; } catch (error) { return { kind: 'throw', name: error.name, message: error.message }; } };
  const restore = (object, key, old) => { if (old) define(object, key, old); else delete object[key]; };
  const baselineNodes = make();
  let baseline;
  try {
    baselineNodes.inv.focus();
    for (let attempt = 0; attempt < 20; attempt++) {
      baseline = capture(() => state(baselineNodes));
      if (baseline.kind === 'return' && baseline.value.source && baseline.value.target) break;
      await sleep(50);
    }
  } finally { baselineNodes.inv.blur(); baselineNodes.host.remove(); }
  if (baseline.kind !== 'return' || !baseline.value.source || !baseline.value.target || baseline.value.other) {
    return { featureObserved: false, baseline };
  }

  const beforeFocus = (() => {
    const nodes = make(), old = descriptor(Array.prototype, '0');
    let hits = 0, setterControl = false, focus, shown;
    define(Array.prototype, '0', { configurable: true, set() { hits++; throw Error('inherited index setter'); } });
    try {
      try { const list = []; list[0] = 1; } catch (error) { setterControl = error.message === 'inherited index setter'; }
      hits = 0;
      focus = capture(() => nodes.inv.focus());
      return { nodes, old, setterControl, focus, hits: () => hits, read: () => capture(() => state(nodes)) };
    } finally { restore(Array.prototype, '0', old); }
  })();
  // The setter is restored before the timer settles; only the synchronous focus transition is poisoned.
  await sleep(750);
  const beforeFocusResult = { setterControl: beforeFocus.setterControl, focus: beforeFocus.focus,
    setterCalls: beforeFocus.hits(), afterTimer: beforeFocus.read() };
  beforeFocus.nodes.inv.blur(); beforeFocus.nodes.host.remove();

  const afterShownNodes = make();
  afterShownNodes.inv.focus(); await sleep(750);
  const afterShownBaseline = capture(() => state(afterShownNodes));
  const oldIndex = descriptor(Array.prototype, '0'), oldPush = descriptor(Array.prototype, 'push');
  const oldIterator = descriptor(Array.prototype, Symbol.iterator), oldDefine = descriptor(Object, 'defineProperty');
  let getterCalls = 0, pushCalls = 0, iteratorCalls = 0, defineCalls = 0;
  let getterControl = false, pushControl = false, iteratorControl = false, defineControl = false, projected;
  try {
    define(Array.prototype, '0', { configurable: true, get() { getterCalls++; throw Error('inherited index getter'); } });
    define(Array.prototype, 'push', { configurable: true, writable: true, value() { pushCalls++; throw Error('guest push'); } });
    define(Array.prototype, Symbol.iterator, { configurable: true, writable: true, value() { iteratorCalls++; throw Error('guest iterator'); } });
    define(Object, 'defineProperty', { configurable: true, writable: true, value() { defineCalls++; throw Error('guest defineProperty'); } });
    try { void [][0]; } catch (error) { getterControl = error.message === 'inherited index getter'; }
    try { [].push(1); } catch (error) { pushControl = error.message === 'guest push'; }
    try { [...[]]; } catch (error) { iteratorControl = error.message === 'guest iterator'; }
    try { Object.defineProperty({}, 'x', { value: 1 }); } catch (error) { defineControl = error.message === 'guest defineProperty'; }
    getterCalls = pushCalls = iteratorCalls = defineCalls = 0;
    projected = capture(() => state(afterShownNodes));
  } finally {
    restore(Array.prototype, '0', oldIndex); restore(Array.prototype, 'push', oldPush);
    restore(Array.prototype, Symbol.iterator, oldIterator); restore(Object, 'defineProperty', oldDefine);
    afterShownNodes.inv.blur(); afterShownNodes.host.remove();
  }
  const afterShown = { baseline: afterShownBaseline, getterControl, pushControl, iteratorControl, defineControl,
    projected, getterCalls, pushCalls, iteratorCalls, defineCalls };

  const reentryNodes = make();
  let eventCount = 0, during;
  reentryNodes.target.addEventListener('interest', () => {
    eventCount++;
    reentryNodes.inv.setAttribute('interestfor', 'other');
    reentryNodes.inv.remove();
    during = capture(() => state(reentryNodes));
  });
  reentryNodes.inv.focus(); await sleep(750);
  const reentry = { eventCount, during: during ?? null, after: capture(() => state(reentryNodes)),
    invConnected: reentryNodes.inv.isConnected, interestFor: reentryNodes.inv.getAttribute('interestfor') };
  reentryNodes.host.remove();
  return { featureObserved: true, baseline, beforeFocus: beforeFocusResult, afterShown, reentry };
})()
