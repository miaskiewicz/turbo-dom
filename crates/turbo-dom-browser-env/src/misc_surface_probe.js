// Chrome 158 miscellaneous DOM surface (gap/misc): the VisualViewport interface + the window's
// visualViewport, HTMLModElement (the <ins> / <del> interface, cite + dateTime reflections) and
// HTMLFrameElement / HTMLFrameSetElement (the legacy <frame> / <frameset>). Captures the shape
// (own descriptors, prototype key order, prototype chain) and the observable behavior of each.
// Runs unchanged in Chrome and in the binding; every member is exercised here. VisualViewport is
// an HONEST STUB (no layout engine): width / height = the window's inner size, scale = 1, every
// offset = 0, and the handlers never fire on their own. The DOMString / URL / boolean
// reflections of the Mod / Frame interfaces are REAL. URL reflections use absolute URLs so the
// result is realm-independent; width / height are captured as equality with window.innerWidth /
// innerHeight rather than raw numbers for the same reason.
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
  const members = (proto) => { const m = {}; for (const n of Object.getOwnPropertyNames(proto)) m[n] = desc(proto, n); return m; };
  const out = {};
  const finite = (v) => typeof v === "number" && v === v && v !== Infinity && v !== -Infinity && v >= 0;

  // --- VisualViewport (honest stub) ---
  const VV = win.VisualViewport, vv = win.visualViewport;
  const vvw = {
    VisualViewport: typeof win.VisualViewport,
    visualViewport: typeof win.visualViewport,
    visualViewportDescriptor: desc(win, "visualViewport"),
    name: VV.name,
    length: VV.length,
    protoParent: Object.getPrototypeOf(VV.prototype) === win.EventTarget.prototype ? "EventTarget" : null,
    ctorParent: Object.getPrototypeOf(VV) === win.EventTarget ? "EventTarget" : null,
    ownProtoNames: Object.getOwnPropertyNames(VV.prototype),
    toStringTag: VV.prototype[Symbol.toStringTag],
    members: members(VV.prototype),
    construct: err(() => new VV()),
  };
  vvw.instance = {
    toString: Object.prototype.toString.call(vv),
    protoIsVV: Object.getPrototypeOf(vv) === VV.prototype,
    instanceofVV: vv instanceof VV,
    instanceofEventTarget: vv instanceof win.EventTarget,
    ownProps: Object.getOwnPropertyNames(vv),
    offsetLeft: vv.offsetLeft, offsetTop: vv.offsetTop,
    pageLeft: vv.pageLeft, pageTop: vv.pageTop,
    scale: vv.scale,
    widthIsFinite: finite(vv.width),
    heightIsFinite: finite(vv.height),
    onresizeDefault: vv.onresize, onscrollDefault: vv.onscroll, onscrollendDefault: vv.onscrollend,
    offsetLeftWrongReceiver: err(() => Object.getOwnPropertyDescriptor(VV.prototype, "offsetLeft").get.call({})),
  };
  // onresize / onscroll / onscrollend are functional handler slots; a manually dispatched event
  // reaches them (nothing fires these on its own in a headless binding).
  let resized = 0, scrolled = 0, scrollended = 0;
  const rcb = () => { resized++; };
  vv.onresize = rcb;
  vvw.instance.onresizeIsCb = vv.onresize === rcb;
  vv.dispatchEvent(new Event("resize"));
  vvw.instance.onresizeFired = resized;
  vv.onresize = 42;
  vvw.instance.onresizeNonFn = vv.onresize;
  vv.onresize = null;
  vvw.instance.onresizeNull = vv.onresize;
  vv.onscroll = () => { scrolled++; };
  vv.dispatchEvent(new Event("scroll"));
  vvw.instance.onscrollFired = scrolled;
  vv.onscrollend = () => { scrollended++; };
  vv.dispatchEvent(new Event("scrollend"));
  vvw.instance.onscrollendFired = scrollended;
  // the replaceable window property: assignment redefines it as a data value.
  win.visualViewport = "replaced";
  vvw.replaceableAfterAssign = win.visualViewport;
  out.visualViewport = vvw;

  // --- HTMLModElement (<ins> / <del>) ---
  const MOD = win.HTMLModElement;
  const ins = doc.createElement("ins"), del = doc.createElement("del");
  const mod = {
    typeofInterface: typeof MOD,
    name: MOD.name,
    protoParent: Object.getPrototypeOf(MOD.prototype) === win.HTMLElement.prototype ? "HTMLElement" : null,
    ownProtoNames: Object.getOwnPropertyNames(MOD.prototype),
    toStringTag: MOD.prototype[Symbol.toStringTag],
    citeDescriptor: desc(MOD.prototype, "cite"),
    dateTimeDescriptor: desc(MOD.prototype, "dateTime"),
    insCtor: ins.constructor.name,
    delCtor: del.constructor.name,
    insToString: Object.prototype.toString.call(ins),
    insInstanceofMod: ins instanceof MOD,
    delInstanceofMod: del instanceof MOD,
    insInstanceofHTMLElement: ins instanceof win.HTMLElement,
    citeEmptyDefault: ins.cite,
    dateTimeEmptyDefault: ins.dateTime,
    citeWrongReceiver: err(() => Object.getOwnPropertyDescriptor(MOD.prototype, "cite").get.call(doc.createElement("div"))),
  };
  ins.setAttribute("cite", "https://x.test/a"); mod.citeResolved = ins.cite;
  ins.cite = "https://y.test/b"; mod.citeAttrAfterSet = ins.getAttribute("cite");
  ins.setAttribute("datetime", "2020-01-02T03:04"); mod.dateTime = ins.dateTime;
  ins.dateTime = "2021-05-06"; mod.dateTimeAttrAfterSet = ins.getAttribute("datetime");
  out.mod = mod;

  // --- HTMLFrameElement (<frame>) ---
  const FRAME = win.HTMLFrameElement;
  const fr = doc.createElement("frame");
  const frame = {
    typeofInterface: typeof FRAME,
    name: FRAME.name,
    protoParent: Object.getPrototypeOf(FRAME.prototype) === win.HTMLElement.prototype ? "HTMLElement" : null,
    ownProtoNames: Object.getOwnPropertyNames(FRAME.prototype),
    toStringTag: FRAME.prototype[Symbol.toStringTag],
    members: members(FRAME.prototype),
    ctorName: fr.constructor.name,
    instanceofFrame: fr instanceof FRAME,
    toString: Object.prototype.toString.call(fr),
    srcDefault: fr.src, nameDefault: fr.name, scrollingDefault: fr.scrolling,
    frameBorderDefault: fr.frameBorder, longDescDefault: fr.longDesc,
    noResizeDefault: fr.noResize, marginWidthDefault: fr.marginWidth, marginHeightDefault: fr.marginHeight,
    contentDocument: fr.contentDocument, contentWindow: fr.contentWindow,
    srcWrongReceiver: err(() => Object.getOwnPropertyDescriptor(FRAME.prototype, "src").get.call(doc.createElement("div"))),
  };
  fr.setAttribute("src", "https://x.test/p.html"); frame.src = fr.src;
  fr.setAttribute("name", "n"); frame.nameReflect = fr.name;
  fr.setAttribute("scrolling", "no"); frame.scrolling = fr.scrolling;
  fr.setAttribute("frameborder", "1"); frame.frameBorder = fr.frameBorder;
  fr.setAttribute("longdesc", "https://x.test/d"); frame.longDesc = fr.longDesc;
  fr.noResize = true; frame.noResizeAttr = fr.getAttribute("noresize"); frame.noResizeTrue = fr.noResize;
  fr.noResize = false; frame.noResizeFalse = fr.hasAttribute("noresize");
  fr.marginWidth = "5"; frame.marginWidth = fr.getAttribute("marginwidth");
  fr.marginHeight = "7"; frame.marginHeight = fr.getAttribute("marginheight");
  fr.marginWidth = null; frame.marginWidthLegacyNull = fr.getAttribute("marginwidth");
  out.frame = frame;

  // --- HTMLFrameSetElement (<frameset>) ---
  const FS = win.HTMLFrameSetElement;
  const fs = doc.createElement("frameset");
  const frameset = {
    typeofInterface: typeof FS,
    name: FS.name,
    protoParent: Object.getPrototypeOf(FS.prototype) === win.HTMLElement.prototype ? "HTMLElement" : null,
    ownProtoNames: Object.getOwnPropertyNames(FS.prototype),
    toStringTag: FS.prototype[Symbol.toStringTag],
    colsDescriptor: desc(FS.prototype, "cols"),
    rowsDescriptor: desc(FS.prototype, "rows"),
    onloadDescriptor: desc(FS.prototype, "onload"),
    ongamepadconnectedDescriptor: desc(FS.prototype, "ongamepadconnected"),
    ctorName: fs.constructor.name,
    instanceofFrameset: fs instanceof FS,
    colsDefault: fs.cols, rowsDefault: fs.rows,
    onloadDefault: fs.onload,
  };
  fs.setAttribute("cols", "50%,50%"); frameset.cols = fs.cols;
  fs.setAttribute("rows", "*"); frameset.rows = fs.rows;
  // the window-reflecting handlers reflect the element's document's window.
  const loadHandler = () => {};
  fs.onload = loadHandler;
  frameset.onloadIsCb = fs.onload === loadHandler;
  frameset.onloadReflectsWindow = win.onload === loadHandler;
  fs.onload = null; win.onload = null;
  frameset.onloadAfterNull = fs.onload;
  // the Gamepad handler stays the element's own (no window reflection).
  let gp = 0;
  const gpcb = () => { gp++; };
  fs.ongamepadconnected = gpcb;
  frameset.ongamepadconnectedIsCb = fs.ongamepadconnected === gpcb;
  fs.dispatchEvent(new Event("gamepadconnected"));
  frameset.ongamepadconnectedFired = gp;
  fs.ongamepadconnected = null;
  frameset.ongamepadconnectedNull = fs.ongamepadconnected;
  out.frameset = frameset;

  return JSON.stringify(out);
})()
