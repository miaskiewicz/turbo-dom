(async function(AbortSignal, AbortController, Request) {
  const controllers = [], requests = [], counts = {};
  const reason = { exact: true };
  function make(kind) {
    const controller = new AbortController();
    controllers.push(controller);
    const signal = AbortSignal.any([controller.signal]);
    if (kind === 'listener') signal.addEventListener('abort', () => { counts[kind] = (counts[kind] || 0) + 1; });
    if (kind === 'request') {
      const request = new Request('https://example.test/', { signal });
      request.signal.addEventListener('abort', () => { counts[kind] = (counts[kind] || 0) + 1; });
      requests.push(request);
    }
    return new WeakRef(signal);
  }
  const refs = Object.fromEntries(['idle', 'listener', 'request'].map(kind => [kind, make(kind)]));
  async function collect() {
    for (let index = 0; index < 50; index++) {
      await new Promise(resolve => setImmediate(resolve));
      globalThis.gc();
    }
  }
  const snapshot = () => Object.fromEntries(Object.entries(refs).map(([kind, ref]) => [kind, !!ref.deref()]));
  await collect();
  const before = snapshot();
  for (const controller of controllers) controller.abort(reason);
  await collect();
  const after = snapshot();
  const requestReasons = requests.map(request => request.signal.reason === reason);
  requests.length = 0;
  await collect();
  return { before, after, released: snapshot(), counts, requestReasons };
})
