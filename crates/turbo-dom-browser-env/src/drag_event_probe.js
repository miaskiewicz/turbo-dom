// Branded DragEvent extends MouseEvent (miaskiewicz/turbo-dom#602). The interface is a
// MouseEvent subclass whose single own member, `dataTransfer`, is a readonly `DataTransfer?`
// kept behind a private record (default null; illegal invocation on a foreign receiver). It
// inherits the whole mouse/UI surface (clientX/Y, buttons, button, modifier getters,
// getModifierState, pageX/offsetX, view, detail, which). Captures the DOM/event surface only;
// the production of a DragEvent from a real drag is the embedder's half (turbo-surf). Runs
// unchanged in Chrome and in the binding; every branch of the implementation is exercised.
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
  const DE = win.DragEvent;
  const out = {};

  out.interface = {
    name: DE.name,
    length: DE.length,
    protoParent: Object.getPrototypeOf(DE.prototype) === win.MouseEvent.prototype ? "MouseEvent" : null,
    ctorParent: Object.getPrototypeOf(DE) === win.MouseEvent ? "MouseEvent" : null,
    ownProtoNames: Object.getOwnPropertyNames(DE.prototype),
    toStringTag: DE.prototype[Symbol.toStringTag],
    construct0: err(() => new DE()),
    construct1: err(() => new DE("drag")),
    dataTransferDescriptor: desc(DE.prototype, "dataTransfer"),
  };

  // The issue's canonical construction.
  const dt = new DataTransfer();
  const e = new DE("dragover", { dataTransfer: dt, clientX: 12, buttons: 1 });
  out.instance = {
    toString: Object.prototype.toString.call(e),
    ctorName: e.constructor.name,
    instanceofDragEvent: e instanceof DE,
    instanceofMouseEvent: e instanceof win.MouseEvent,
    instanceofUIEvent: e instanceof win.UIEvent,
    instanceofEvent: e instanceof win.Event,
    ownProps: Object.getOwnPropertyNames(e),
    type: e.type,
    dataTransferIsDt: e.dataTransfer === dt,
    dataTransferStable: e.dataTransfer === e.dataTransfer,
    // inherited mouse / UI fields
    clientX: e.clientX, clientY: e.clientY,
    buttons: e.buttons, button: e.button,
    screenX: e.screenX, screenY: e.screenY,
    movementX: e.movementX, movementY: e.movementY,
    ctrlKey: e.ctrlKey, shiftKey: e.shiftKey, altKey: e.altKey, metaKey: e.metaKey,
    pageX: e.pageX, pageY: e.pageY, x: e.x, y: e.y,
    offsetX: e.offsetX, offsetY: e.offsetY,
    view: e.view === win,
    detail: e.detail, which: e.which,
    getModifierStateControl: e.getModifierState("Control"),
    relatedTarget: e.relatedTarget,
    // flags
    bubbles: e.bubbles, cancelable: e.cancelable, composed: e.composed,
    isTrusted: e.isTrusted,
    defaultPrevented: e.defaultPrevented,
  };

  // modifiers + relatedTarget flow through the inherited MouseEvent machinery.
  const target = doc.createElement("div");
  const em = new DE("dragenter", { ctrlKey: true, shiftKey: true, button: 2, relatedTarget: target, bubbles: true, cancelable: true, composed: true, view: win, detail: 3 });
  out.modifiers = {
    ctrlKey: em.ctrlKey, shiftKey: em.shiftKey, altKey: em.altKey, metaKey: em.metaKey,
    button: em.button, which: em.which,
    getModifierStateShift: em.getModifierState("Shift"),
    getModifierStateAlt: em.getModifierState("Alt"),
    relatedTargetIsTarget: em.relatedTarget === target,
    bubbles: em.bubbles, cancelable: em.cancelable, composed: em.composed, detail: em.detail,
    view: em.view === win,
  };

  // Defaults and conversions for the dataTransfer init member (DataTransfer?).
  out.conversions = {
    omittedInitDataTransfer: new DE("x").dataTransfer,
    nullInitDataTransfer: new DE("x", null).dataTransfer,
    undefinedInitDataTransfer: new DE("x", undefined).dataTransfer,
    dataTransferNull: new DE("x", { dataTransfer: null }).dataTransfer,
    dataTransferUndefined: new DE("x", { dataTransfer: undefined }).dataTransfer,
    defaultClientX: new DE("x").clientX,
    defaultButtons: new DE("x").buttons,
    clientXCoerce: new DE("x", { clientX: "7" }).clientX,
    buttonsCoerce: new DE("x", { buttons: "5" }).buttons,
    buttonCoerce: new DE("x", { button: "1" }).button,
    dataTransferNumber: err(() => new DE("x", { dataTransfer: 5 })),
    dataTransferString: err(() => new DE("x", { dataTransfer: "x" })),
    dataTransferObject: err(() => new DE("x", { dataTransfer: {} })),
    dataTransferTrue: err(() => new DE("x", { dataTransfer: true })),
    dataTransferArray: err(() => new DE("x", { dataTransfer: [] })),
  };

  // Readonly / brand: no setter, strict assignment throws, foreign receivers throw.
  const getter = Object.getOwnPropertyDescriptor(DE.prototype, "dataTransfer").get;
  out.brand = {
    assignReadonly: err(() => { "use strict"; e.dataTransfer = null; }),
    assignNonStrictKept: (() => { e.dataTransfer = new DataTransfer(); return e.dataTransfer === dt; })(),
    getterOnEvent: err(() => getter.call(new win.Event("x"))),
    getterOnMouseEvent: err(() => getter.call(new win.MouseEvent("x"))),
    getterOnPlainObject: err(() => getter.call({})),
    getterOnNull: err(() => getter.call(null)),
    getterOnDragEvent: getter.call(e) === dt,
  };

  // Redispatch: a listener on an element sees the same event object, its dataTransfer wrapper
  // and inherited mouse fields; a trusted-flag stays false for a script dispatch.
  const dt2 = new DataTransfer();
  const redis = new DE("drop", { dataTransfer: dt2, clientX: 40, clientY: 50, bubbles: true, cancelable: true });
  let seen = null;
  target.addEventListener("drop", function (x) {
    seen = {
      same: x === redis,
      isDragEvent: x instanceof win.DragEvent,
      isMouseEvent: x instanceof win.MouseEvent,
      dataTransferIsDt2: x.dataTransfer === dt2,
      clientX: x.clientX, clientY: x.clientY,
      type: x.type, isTrusted: x.isTrusted,
      target: x.target === target, currentTarget: x.currentTarget === target,
      eventPhase: x.eventPhase,
    };
    x.preventDefault();
  });
  const ret = target.dispatchEvent(redis);
  out.redispatch = {
    ret, seen,
    defaultPreventedAfter: redis.defaultPrevented,
    dataTransferAfter: redis.dataTransfer === dt2,
    targetAfter: redis.target === target,
    eventPhaseAfter: redis.eventPhase,
  };

  return JSON.stringify(out);
})()
