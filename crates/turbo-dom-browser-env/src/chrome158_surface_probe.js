// Chrome 158 behavior + shape probe for the Chrome-158-new DOM/canvas surface add-on
// (miaskiewicz/turbo-dom#618): the streaming/imperative *HTML family on Element.prototype and
// ShadowRoot.prototype, and the HTML-in-canvas element-image/paint members on
// HTMLCanvasElement.prototype. Captured from real branded Chrome 158 over raw CDP. The result is
// the ground truth turbo-dom's gated Chrome-158 profile is implemented and tested against: for
// every member it records the own descriptor (kind, flags, and for functions name/length/source/
// constructibility/own keys, for accessors the get/set function shapes) AND its observable
// behavior (return value shape, DOM effect, thrown errors; safe variants sanitize, Unsafe variants
// do not). A single self-contained expression evaluated with JSON.stringify(...) by the collector.
(function () {
  "use strict";
  const doc = document;
  const S = (value, depth) => {
    depth = depth || 0;
    if (value === null) return { t: "null" };
    const type = typeof value;
    if (type === "undefined") return { t: "undefined" };
    if (type === "string") return { t: "string", v: value.length > 200 ? value.slice(0, 200) + "…" : value };
    if (type === "number" || type === "boolean" || type === "bigint") return { t: type, v: String(value) };
    if (type === "symbol") return { t: "symbol", v: String(value) };
    if (type === "function") return { t: "function", name: value.name, length: value.length };
    // object
    let ctor = null;
    try { ctor = value.constructor && value.constructor.name; } catch (e) { ctor = "<throws>"; }
    let tag = null;
    try { tag = Object.prototype.toString.call(value); } catch (e) { tag = "<throws>"; }
    const info = { t: "object", ctor: ctor, tag: tag };
    // DOM node?
    try { if (typeof value.nodeType === "number") { info.nodeType = value.nodeType; info.nodeName = value.nodeName; } } catch (e) {}
    // Promise / thenable
    try { if (typeof value.then === "function") info.thenable = true; } catch (e) {}
    // stream brands
    try { if (typeof value.getWriter === "function") info.writableStream = true; } catch (e) {}
    try { if (typeof value.getReader === "function") info.readableStream = true; } catch (e) {}
    if (depth === 0) {
      const own = [];
      try { for (const k of Object.getOwnPropertyNames(value)) own.push(k); } catch (e) {}
      if (own.length) info.ownKeys = own.slice(0, 40);
    }
    return info;
  };
  const run = (fn) => {
    try { return { ok: true, value: S(fn()) }; }
    catch (e) { return { ok: false, error: { name: e && e.name, message: String(e && e.message) } }; }
  };
  const fnShape = (fn) => {
    const shape = { name: fn.name, length: fn.length, source: Function.prototype.toString.call(fn) };
    shape.ownKeys = Object.getOwnPropertyNames(fn);
    shape.hasPrototype = Object.prototype.hasOwnProperty.call(fn, "prototype");
    try { Reflect.construct(fn, []); shape.constructible = true; } catch (e) { shape.constructible = false; }
    return shape;
  };
  const descriptorOf = (proto, name) => {
    const d = Object.getOwnPropertyDescriptor(proto, name);
    if (!d) return { present: false };
    const out = { present: true, enumerable: d.enumerable, configurable: d.configurable };
    if ("value" in d) {
      out.kind = "data";
      out.writable = d.writable;
      out.valueType = typeof d.value;
      if (typeof d.value === "function") out.function = fnShape(d.value);
    } else {
      out.kind = "accessor";
      if (d.get) out.get = fnShape(d.get);
      if (d.set) out.set = fnShape(d.set);
    }
    return out;
  };
  const SCRIPT = "<b>x</b><script>window.__p=1;<\/script><img src=x onerror=1>";

  const out = { meta: { ua: navigator.userAgent, location: String(location.href) }, shape: {}, behavior: {} };

  // ---- Shape: every member on its owning prototype ----
  const E = Element.prototype, SR = ShadowRoot.prototype, C = HTMLCanvasElement.prototype, DF = DocumentFragment.prototype;
  const elementMembers = [
    "afterHTML", "afterHTMLUnsafe", "appendHTML", "appendHTMLUnsafe", "beforeHTML", "beforeHTMLUnsafe",
    "prependHTML", "prependHTMLUnsafe", "replaceWithHTML", "replaceWithHTMLUnsafe",
    "streamAfterHTML", "streamAfterHTMLUnsafe", "streamAppendHTML", "streamAppendHTMLUnsafe",
    "streamBeforeHTML", "streamBeforeHTMLUnsafe", "streamHTML", "streamHTMLUnsafe",
    "streamPrependHTML", "streamPrependHTMLUnsafe", "streamReplaceWithHTML", "streamReplaceWithHTMLUnsafe",
  ];
  const shadowMembers = [
    "appendHTML", "appendHTMLUnsafe", "prependHTML", "prependHTMLUnsafe",
    "streamAppendHTML", "streamAppendHTMLUnsafe", "streamHTML", "streamHTMLUnsafe",
    "streamPrependHTML", "streamPrependHTMLUnsafe",
  ];
  const canvasMembers = [
    "captureElementImage", "clearElementGeometry", "content", "getElementImageDefaultSize",
    "getElementTransform", "onelementgeometryupdate", "onpaint", "requestPaint", "updateElementGeometry",
  ];
  out.shape.Element = {};
  for (const m of elementMembers) out.shape.Element[m] = descriptorOf(E, m);
  out.shape.ShadowRoot = {};
  for (const m of shadowMembers) out.shape.ShadowRoot[m] = descriptorOf(SR, m);
  out.shape.HTMLCanvasElement = {};
  for (const m of canvasMembers) out.shape.HTMLCanvasElement[m] = descriptorOf(C, m);
  // changed-path references (surf-native concern, recorded for completeness)
  out.shape.DocumentFragment = { querySelector: descriptorOf(DF, "querySelector") };
  out.shape.prototypeKeyOrder = {
    Element: Object.getOwnPropertyNames(E),
    ShadowRoot: Object.getOwnPropertyNames(SR),
    HTMLCanvasElement: Object.getOwnPropertyNames(C),
  };

  // ---- Behavior ----
  const b = out.behavior;
  const freshDiv = (html) => { const d = doc.createElement("div"); if (html != null) d.innerHTML = html; return d; };
  // parented element (for before/after/replaceWith which need a parent)
  const parented = () => {
    const parent = doc.createElement("section");
    const el = doc.createElement("p");
    el.textContent = "seed";
    parent.appendChild(el);
    return { parent, el };
  };

  // Element mutators: record return + resulting markup + whether the script survived (sanitize vs not)
  const mutator = (name, needsParent, position) => {
    const rec = {};
    // no-arg (argument-count behavior)
    rec.noArg = run(() => { const d = freshDiv("<i>s</i>"); return E[name].call(d); });
    // with content
    rec.call = (function () {
      try {
        let target, container, ret;
        if (needsParent) { const p = parented(); target = p.el; container = p.parent; ret = E[name].call(target, SCRIPT); }
        else { target = freshDiv("<i>s</i>"); container = target; ret = E[name].call(target, SCRIPT); }
        return {
          ok: true,
          return: S(ret),
          containerHTML: container.innerHTML,
          scriptSurvived: container.innerHTML.indexOf("<script") >= 0,
          imgOnerror: container.innerHTML.indexOf("onerror") >= 0,
        };
      } catch (e) { return { ok: false, error: { name: e && e.name, message: String(e && e.message) } }; }
    })();
    b["Element." + name] = rec;
  };
  mutator("appendHTML", false); mutator("appendHTMLUnsafe", false);
  mutator("prependHTML", false); mutator("prependHTMLUnsafe", false);
  mutator("beforeHTML", true); mutator("beforeHTMLUnsafe", true);
  mutator("afterHTML", true); mutator("afterHTMLUnsafe", true);
  mutator("replaceWithHTML", true); mutator("replaceWithHTMLUnsafe", true);

  // Element stream* — return shape + whether it mutated when a string is passed
  for (const name of elementMembers) if (name.indexOf("stream") === 0) {
    b["Element." + name] = {
      noArg: run(() => { const d = freshDiv("<i>s</i>"); const r = E[name].call(d); return r; }),
      noArgMutated: (function () { try { const d = freshDiv("<i>s</i>"); E[name].call(d); return d.innerHTML; } catch (e) { return "<err:" + (e && e.name) + ">"; } })(),
      withString: run(() => { const d = freshDiv("<i>s</i>"); return E[name].call(d, SCRIPT); }),
    };
  }

  // ShadowRoot mutators + stream
  const makeShadow = () => { const host = doc.createElement("div"); const r = host.attachShadow({ mode: "open" }); r.innerHTML = "<span>s</span>"; return r; };
  for (const name of shadowMembers) {
    if (name.indexOf("stream") === 0) {
      b["ShadowRoot." + name] = {
        noArg: run(() => makeShadow() && SR[name].call(makeShadow())),
        withString: run(() => { const r = makeShadow(); return SR[name].call(r, SCRIPT); }),
      };
    } else {
      b["ShadowRoot." + name] = (function () {
        try { const r = makeShadow(); const ret = SR[name].call(r, SCRIPT); return { ok: true, return: S(ret), html: r.innerHTML, scriptSurvived: r.innerHTML.indexOf("<script") >= 0 }; }
        catch (e) { return { ok: false, error: { name: e && e.name, message: String(e && e.message) } }; }
      })();
    }
  }

  // Canvas members
  const mkCanvas = (connect) => { const c = doc.createElement("canvas"); c.width = 300; c.height = 150; if (connect) doc.body.appendChild(c); return c; };
  b["HTMLCanvasElement.captureElementImage"] = {
    disconnected: run(() => C.captureElementImage.call(mkCanvas(false))),
    connectedNoArg: run(() => C.captureElementImage.call(mkCanvas(true))),
    withElement: run(() => { const c = mkCanvas(true); return C.captureElementImage.call(c, doc.body); }),
  };
  b["HTMLCanvasElement.requestPaint"] = { noArg: run(() => C.requestPaint.call(mkCanvas(true))) };
  b["HTMLCanvasElement.clearElementGeometry"] = { noArg: run(() => C.clearElementGeometry.call(mkCanvas(true))), withElement: run(() => C.clearElementGeometry.call(mkCanvas(true), doc.body)) };
  b["HTMLCanvasElement.getElementImageDefaultSize"] = { noArg: run(() => C.getElementImageDefaultSize.call(mkCanvas(true))), withElement: run(() => C.getElementImageDefaultSize.call(mkCanvas(true), doc.body)) };
  b["HTMLCanvasElement.getElementTransform"] = { noArg: run(() => C.getElementTransform.call(mkCanvas(true))), withElement: run(() => C.getElementTransform.call(mkCanvas(true), doc.body)) };
  b["HTMLCanvasElement.updateElementGeometry"] = { noArg: run(() => C.updateElementGeometry.call(mkCanvas(true))), withElement: run(() => C.updateElementGeometry.call(mkCanvas(true), doc.body)) };
  b["HTMLCanvasElement.content"] = {
    get: run(() => Object.getOwnPropertyDescriptor(C, "content").get.call(mkCanvas(false))),
    getConnected: run(() => Object.getOwnPropertyDescriptor(C, "content").get.call(mkCanvas(true))),
  };
  // content: enumerated reflected attribute — set a keyword, a bogus value, and empty; read back.
  b["HTMLCanvasElement.content"].set = (function () {
    try {
      const c = mkCanvas(false);
      const desc = Object.getOwnPropertyDescriptor(C, "content");
      const trials = {};
      for (const value of ["drawable", "replaced", "FALLBACK", "", "bogus"]) {
        desc.set.call(c, value);
        trials[value === "" ? "<empty>" : value] = { read: desc.get.call(c), attr: c.getAttribute("content") };
      }
      return { ok: true, trials: trials };
    } catch (e) { return { ok: false, error: { name: e && e.name, message: String(e && e.message) } }; }
  })();
  // The content=drawable paths: the element-image/geometry methods require the drawable mode.
  const drawableCanvas = (markDescendant) => { const c = mkCanvas(true); Object.getOwnPropertyDescriptor(C, "content").set.call(c, "drawable"); const inner = doc.createElement("div"); inner.textContent = "g"; if (markDescendant) inner.setAttribute("drawable", ""); c.appendChild(inner); return { c: c, inner: inner }; };
  b["HTMLCanvasElement.drawable"] = {
    captureElementImage: run(() => { const x = drawableCanvas(); return C.captureElementImage.call(x.c, x.inner); }),
    getElementImageDefaultSize: run(() => { const x = drawableCanvas(); return C.getElementImageDefaultSize.call(x.c, x.inner); }),
    getElementTransform: run(() => { const x = drawableCanvas(); return C.getElementTransform.call(x.c, x.inner); }),
    updateElementGeometry: run(() => { const x = drawableCanvas(); return C.updateElementGeometry.call(x.c, x.inner); }),
    clearElementGeometry: run(() => { const x = drawableCanvas(); return C.clearElementGeometry.call(x.c, x.inner); }),
  };
  // Stage 3: the descendant itself carries the `drawable` attribute (the last guard satisfied).
  b["HTMLCanvasElement.drawableDescendant"] = {
    captureElementImage: run(() => { const x = drawableCanvas(true); return C.captureElementImage.call(x.c, x.inner); }),
    getElementImageDefaultSize: run(() => { const x = drawableCanvas(true); return C.getElementImageDefaultSize.call(x.c, x.inner); }),
    getElementTransform: (function () {
      try { const x = drawableCanvas(true); const m = C.getElementTransform.call(x.c, x.inner);
        return { ok: true, matrix: { ctor: (m.constructor || {}).name, is2D: m.is2D, a: m.a, b: m.b, c: m.c, d: m.d, e: m.e, f: m.f, m11: m.m11, m22: m.m22, m33: m.m33, m44: m.m44 } }; }
      catch (e) { return { ok: false, error: { name: e && e.name, message: String(e && e.message) } }; }
    })(),
    updateElementGeometry: run(() => { const x = drawableCanvas(true); return C.updateElementGeometry.call(x.c, x.inner); }),
  };
  // A stream*'s WritableStream: confirm a writer can be acquired and what write() returns, plus the
  // synchronous DOM state right after a write (streaming is async; this records the sync-observable).
  b["Element.streamAppendHTML.stream"] = (function () {
    try {
      const d = freshDiv("<i>s</i>");
      const ws = E.streamAppendHTML.call(d);
      const writer = ws.getWriter();
      const p = writer.write("<b>c</b>");
      const syncHTML = d.innerHTML;
      return { ok: true, stream: S(ws), writerCtor: (writer.constructor || {}).name, writeReturns: S(p), syncHTML: syncHTML };
    } catch (e) { return { ok: false, error: { name: e && e.name, message: String(e && e.message) } }; }
  })();

  // onpaint / onelementgeometryupdate event-handler IDL attributes
  for (const h of ["onpaint", "onelementgeometryupdate"]) {
    b["HTMLCanvasElement." + h] = (function () {
      try {
        const c = mkCanvas(true);
        const init = c[h];
        const f = function () {};
        c[h] = f;
        const after = c[h];
        c[h] = null;
        const cleared = c[h];
        c[h] = "not a function";
        const badSet = c[h];
        return { ok: true, initial: S(init), afterFunction: after === f, cleared: S(cleared), nonFunction: S(badSet) };
      } catch (e) { return { ok: false, error: { name: e && e.name, message: String(e && e.message) } }; }
    })();
  }

  return out;
})();
