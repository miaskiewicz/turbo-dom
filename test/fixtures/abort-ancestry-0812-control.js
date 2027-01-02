async function probeAbortAncestry(Signal, Controller, Target, HostRequest, hostFetch, NativeSignal, rebase = false) {
  const initialParent = Object.getPrototypeOf(Signal.prototype);
  const nativeGet = Object.getOwnPropertyDescriptor(NativeSignal.prototype, 'aborted').get;
  const result = {
    exactSignalParent: initialParent === Target.prototype,
    exactTargetParent: Object.getPrototypeOf(Target.prototype) === Object.prototype,
    exactConstructorParent: Object.getPrototypeOf(Signal) === Target,
    rebased: rebase,
  };
  if (rebase) Object.setPrototypeOf(Signal.prototype, Target.prototype);
  try {
    const controller = new Controller();
    const signal = controller.signal;
    result.nativeSlotBefore = nativeGet.call(signal);
    result.nativeOrdinaryInstance = Function.prototype[Symbol.hasInstance].call(NativeSignal, signal);
    result.windowInstance = signal instanceof Signal;
    let request;
    try { request = new HostRequest('https://example.test/', { signal }); result.request = 'accepted'; }
    catch (error) { result.request = error.name; }
    const reason = { exact: true };
    try { controller.abort(reason); result.abort = 'ok'; }
    catch (error) { result.abort = `${error.name}: ${error.message}`; }
    result.nativeSlotAfter = nativeGet.call(signal);
    result.reasonExact = signal.reason === reason;
    result.requestReasonExact = request ? request.signal.reason === reason : null;
    try { await hostFetch('data:text/plain,ok', { signal }); result.fetch = 'resolved'; }
    catch (error) { result.fetch = error === reason ? 'exact-reason' : error.name; }
    try { new HostRequest('https://example.test/', { signal: {} }); result.spoof = 'accepted'; }
    catch (error) { result.spoof = error.name; }
    try { new HostRequest('https://example.test/', { signal: new Proxy(signal, {}) }); result.proxy = 'accepted'; }
    catch (error) { result.proxy = error.name; }
  } finally {
    if (rebase) Object.setPrototypeOf(Signal.prototype, initialParent);
  }
  return result;
}
