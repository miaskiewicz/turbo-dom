// Chrome 158 install-element DOM interfaces (miaskiewicz/turbo-dom#600): HTMLInstallElement
// (the <install> element), InstallResultEvent, the window/element `oninstallresult` handler and
// the install element's `onvalidationstatuschange` handler. Captures the DOM/event surface only
// (no install service; `navigator.install` belongs to the embedder, turbo-surf#556). Runs
// unchanged in Chrome and in the binding; every branch of the implementation is exercised here.
(() => {
  const win = window, doc = document;
  const own = (o, n) => Object.prototype.hasOwnProperty.call(o, n);
  const desc = (o, n) => {
    const d = Object.getOwnPropertyDescriptor(o, n);
    return d ? {
      writable: d.writable === undefined ? null : !!d.writable,
      enumerable: !!d.enumerable, configurable: !!d.configurable,
      get: typeof d.get === "function", set: typeof d.set === "function",
    } : null;
  };
  const err = (fn) => { try { fn(); return null; } catch (e) { return e.name + ": " + e.message; } };
  const HIE = win.HTMLInstallElement, IRE = win.InstallResultEvent;
  const out = {};

  out.window = {
    HTMLInstallElement: typeof win.HTMLInstallElement,
    InstallResultEvent: typeof win.InstallResultEvent,
    HTMLInstallElementDescriptor: desc(win, "HTMLInstallElement"),
    InstallResultEventDescriptor: desc(win, "InstallResultEvent"),
    oninstallresultInWindow: "oninstallresult" in win,
    oninstallresultOwnOnWindow: own(win, "oninstallresult"),
    oninstallresultDefault: win.oninstallresult,
    navigatorInstall: typeof navigator.install,
  };

  out.interface = {
    name: HIE.name,
    length: HIE.length,
    protoParent: Object.getPrototypeOf(HIE.prototype) === win.HTMLElement.prototype ? "HTMLElement" : null,
    ctorParent: Object.getPrototypeOf(HIE) === win.HTMLElement ? "HTMLElement" : null,
    ownProtoNames: Object.getOwnPropertyNames(HIE.prototype),
    toStringTag: HIE.prototype[Symbol.toStringTag],
    construct0: err(() => new HIE()),
    construct1: err(() => new HIE("x")),
    construct2: err(() => new HIE("x", "y")),
  };
  out.members = {};
  for (const n of Object.getOwnPropertyNames(HIE.prototype)) out.members[n] = desc(HIE.prototype, n);

  const el = doc.createElement("install");
  const div = doc.createElement("div");
  const svg = doc.createElementNS("http://www.w3.org/2000/svg", "rect");
  const math = doc.createElementNS("http://www.w3.org/1998/Math/MathML", "mrow");
  out.element = {
    ctorName: el.constructor.name,
    toString: Object.prototype.toString.call(el),
    outerHTML: el.outerHTML,
    instanceofHIE: el instanceof HIE,
    instanceofHTMLElement: el instanceof win.HTMLElement,
    instanceofElement: el instanceof win.Element,
    instanceofNode: el instanceof win.Node,
    ownProps: Object.getOwnPropertyNames(el),
    localName: el.localName, tagName: el.tagName, namespaceURI: el.namespaceURI,
    manifestDefault: el.manifest, manifestIdDefault: el.manifestId,
    isValidDefault: el.isValid, invalidReasonDefault: el.invalidReason,
    onvalidationstatuschangeDefault: el.onvalidationstatuschange,
    oninstallresultInEl: "oninstallresult" in el,
    oninstallresultOwnOnEl: own(el, "oninstallresult"),
    oninstallresultInDiv: "oninstallresult" in div,
    oninstallresultInSvg: "oninstallresult" in svg,
    oninstallresultInMath: "oninstallresult" in math,
    onvalidationstatuschangeInDiv: "onvalidationstatuschange" in div,
    onvalidationstatuschangeInWindow: "onvalidationstatuschange" in win,
  };

  // manifest / manifestId: reflected DOMString attributes (manifestId reflects `manifestid`).
  el.setAttribute("manifest", "app.webmanifest");
  out.element.manifestAfterSetAttr = el.manifest;
  el.manifest = "next.webmanifest";
  out.element.manifestAttrAfterSetProp = el.getAttribute("manifest");
  el.setAttribute("manifestid", "id-one");
  out.element.manifestIdAfterSetAttr = el.manifestId;
  el.manifestId = "id-two";
  out.element.manifestIdAttrAfterSetProp = el.getAttribute("manifestid");
  // readonly validation state: assignment is a no-op (no setter), element stays unverified.
  out.element.isValidAfterAssign = err(() => { "use strict"; el.isValid = true; });
  out.element.invalidReasonAfterAssign = err(() => { "use strict"; el.invalidReason = "x"; });
  out.element.isValidStays = el.isValid;
  out.element.invalidReasonStays = el.invalidReason;
  // brand checks: a reflected getter on a wrong receiver throws Illegal invocation.
  out.element.manifestWrongReceiver = err(() => Object.getOwnPropertyDescriptor(HIE.prototype, "manifest").get.call(div));
  out.element.isValidWrongReceiver = err(() => Object.getOwnPropertyDescriptor(HIE.prototype, "isValid").get.call(div));
  out.element.onvalidationstatuschangeWrongReceiver = err(() => Object.getOwnPropertyDescriptor(HIE.prototype, "onvalidationstatuschange").get.call(div));
  // the URL setter runs with no argument (lenient) and rejects a Symbol value.
  out.element.manifestSetterNoArg = err(() => Object.getOwnPropertyDescriptor(HIE.prototype, "manifest").set.call(el));
  out.element.manifestSymbol = err(() => { el.manifest = Symbol("x"); });

  // onvalidationstatuschange: install-specific event-handler IDL attribute.
  let vsc = 0;
  const vcb = () => { vsc++; };
  el.onvalidationstatuschange = vcb;
  out.element.onvalidationstatuschangeIsCb = el.onvalidationstatuschange === vcb;
  el.dispatchEvent(new Event("validationstatuschange"));
  out.element.onvalidationstatuschangeFired = vsc;
  el.onvalidationstatuschange = 42;
  out.element.onvalidationstatuschangeNonFn = el.onvalidationstatuschange;
  el.onvalidationstatuschange = null;
  out.element.onvalidationstatuschangeNull = el.onvalidationstatuschange;
  // returning false from the handler cancels a cancelable event.
  const el2 = doc.createElement("install");
  el2.onvalidationstatuschange = () => false;
  out.element.onvalidationstatuschangeCancels = el2.dispatchEvent(new Event("validationstatuschange", { cancelable: true }));

  // oninstallresult on the install element (via the GlobalEventHandlers mixin).
  let ir = 0;
  let irCtor = null;
  const icb = (e) => { ir++; irCtor = e.constructor.name; };
  el.oninstallresult = icb;
  out.element.oninstallresultIsCb = el.oninstallresult === icb;
  el.dispatchEvent(new IRE("installresult"));
  out.element.oninstallresultFired = ir;
  out.element.oninstallresultEventCtor = irCtor;
  el.oninstallresult = null;
  out.element.oninstallresultNull = el.oninstallresult;

  // oninstallresult on the window.
  let wir = 0;
  const wcb = () => { wir++; };
  win.oninstallresult = wcb;
  out.window.oninstallresultIsCb = win.oninstallresult === wcb;
  win.dispatchEvent(new IRE("installresult"));
  out.window.oninstallresultFired = wir;
  win.oninstallresult = null;
  out.window.oninstallresultNull = win.oninstallresult;
  // re-adding reuses the window callback; a non-function clears the handler; returning false
  // cancels a cancelable event dispatched at the window.
  win.oninstallresult = () => false;
  out.window.oninstallresultReAdd = typeof win.oninstallresult;
  out.window.oninstallresultCancels = win.dispatchEvent(new IRE("installresult", { cancelable: true }));
  win.oninstallresult = 7;
  out.window.oninstallresultNonFn = win.oninstallresult;

  out.event = {
    name: IRE.name,
    length: IRE.length,
    protoParent: Object.getPrototypeOf(IRE.prototype) === win.Event.prototype ? "Event" : null,
    ownProtoNames: Object.getOwnPropertyNames(IRE.prototype),
    toStringTag: IRE.prototype[Symbol.toStringTag],
    resultDescriptor: desc(IRE.prototype, "result"),
    requireType: err(() => new IRE()),
    defaultResult: new IRE("installresult").result,
    emptyDictResult: new IRE("x", {}).result,
    successResult: new IRE("x", { result: "success" }).result,
    abortedResult: new IRE("x", { result: "aborted" }).result,
    invalidResult: err(() => new IRE("x", { result: "invalid" })),
    nullResult: err(() => new IRE("x", { result: null })),
    instanceofEvent: new IRE("x") instanceof win.Event,
    type: new IRE("installresult").type,
    bubbles: new IRE("x", { result: "success", bubbles: true }).bubbles,
    cancelable: new IRE("x", { cancelable: true }).cancelable,
    isTrustedDefault: new IRE("x").isTrusted,
    resultWrongReceiver: err(() => Object.getOwnPropertyDescriptor(IRE.prototype, "result").get.call(new win.Event("x"))),
  };

  const evt = new IRE("installresult", { result: "success", bubbles: true });
  const target = new EventTarget();
  let seen = null;
  target.addEventListener("installresult", (x) => { seen = { same: x === evt, result: x.result, isTrusted: x.isTrusted, type: x.type }; });
  out.dispatch = { ret: target.dispatchEvent(evt), seen };

  return JSON.stringify(out);
})()
