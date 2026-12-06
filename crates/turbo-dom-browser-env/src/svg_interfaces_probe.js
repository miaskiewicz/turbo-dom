// Per-element SVG interface identity (miaskiewicz/turbo-dom gap: svg-interfaces). For each
// common svg:* local name, captures the constructor name, @@toStringTag, the full interface
// prototype chain up to Element, an instanceof matrix against every SVG interface the binding
// installs, and the honest typed-geometry stubs (getBBox -> SVGRect, getCTM / getScreenCTM ->
// SVGMatrix, length-attribute .baseVal.value). Runs unchanged in Chrome and in the binding; the
// Rust conformance test (svg_interfaces_tests.rs) compares the binding's output against the
// committed Chrome 158 control (svg_interfaces_chrome158.json), captured by
// scripts/svg-interfaces-chrome-control.mjs. Element IDENTITY is the asserted contract; typed
// geometry is an honest stub where the binding has no layout, so geometry values are not pinned.
(() => {
  const win = window, doc = document, SVGNS = "http://www.w3.org/2000/svg";
  const own = (o, n) => Object.prototype.hasOwnProperty.call(o, n);
  // The leaf tags under test, with the interface each is expected to construct.
  const tags = [
    ["path", "SVGPathElement"], ["g", "SVGGElement"], ["rect", "SVGRectElement"],
    ["circle", "SVGCircleElement"], ["ellipse", "SVGEllipseElement"], ["line", "SVGLineElement"],
    ["polygon", "SVGPolygonElement"], ["polyline", "SVGPolylineElement"], ["use", "SVGUseElement"],
    ["text", "SVGTextElement"], ["tspan", "SVGTSpanElement"], ["defs", "SVGDefsElement"],
    ["image", "SVGImageElement"], ["clipPath", "SVGClipPathElement"],
    ["linearGradient", "SVGLinearGradientElement"], ["radialGradient", "SVGRadialGradientElement"],
    ["stop", "SVGStopElement"], ["symbol", "SVGSymbolElement"], ["marker", "SVGMarkerElement"],
    ["mask", "SVGMaskElement"], ["pattern", "SVGPatternElement"], ["style", "SVGStyleElement"],
    ["title", "SVGTitleElement"], ["desc", "SVGDescElement"],
  ];
  // Every interface name an instanceof column is captured for (leaves + the intermediates that
  // carry the shared members + the bases). An absent global reads as typeof "undefined".
  const ifaces = [
    "SVGPathElement", "SVGGElement", "SVGRectElement", "SVGCircleElement", "SVGEllipseElement",
    "SVGLineElement", "SVGPolygonElement", "SVGPolylineElement", "SVGUseElement", "SVGTextElement",
    "SVGTSpanElement", "SVGDefsElement", "SVGImageElement", "SVGClipPathElement",
    "SVGLinearGradientElement", "SVGRadialGradientElement", "SVGStopElement", "SVGSymbolElement",
    "SVGMarkerElement", "SVGMaskElement", "SVGPatternElement", "SVGStyleElement", "SVGTitleElement",
    "SVGDescElement", "SVGGeometryElement", "SVGGraphicsElement", "SVGTextPositioningElement",
    "SVGTextContentElement", "SVGGradientElement", "SVGElement", "Element", "Node",
  ];
  const out = { globals: {}, elements: {} };
  for (const name of ifaces) {
    const value = win[name];
    out.globals[name] = {
      typeof: typeof value,
      name: typeof value === "function" ? value.name : null,
      protoToStringTag: typeof value === "function" ? value.prototype[Symbol.toStringTag] : null,
      protoParent:
        typeof value === "function" && Object.getPrototypeOf(value.prototype) &&
        Object.getPrototypeOf(value.prototype).constructor
          ? Object.getPrototypeOf(value.prototype).constructor.name
          : null,
    };
  }
  // Length-attribute probes per leaf: the attribute whose SVGAnimatedLength .baseVal.value we read.
  const lengthAttr = {
    rect: "width", circle: "r", ellipse: "rx", line: "x1", use: "x", image: "width",
    linearGradient: "x1", radialGradient: "cx", marker: "markerWidth", mask: "width",
    pattern: "width",
  };
  for (const [tag, iface] of tags) {
    const el = doc.createElementNS(SVGNS, tag);
    const chain = [];
    for (let proto = Object.getPrototypeOf(el); proto; proto = Object.getPrototypeOf(proto)) {
      const ctor = proto.constructor;
      const label = ctor ? ctor.name : null;
      chain.push(label);
      if (label === "Element") break;
    }
    const instance = {};
    for (const name of ifaces) {
      const value = win[name];
      instance[name] = typeof value === "function" ? el instanceof value : null;
    }
    const record = {
      ctorName: el.constructor.name,
      expected: iface,
      localName: el.localName,
      namespaceURI: el.namespaceURI,
      toString: Object.prototype.toString.call(el),
      toStringTag: el[Symbol.toStringTag],
      protoChain: chain,
      ownProps: Object.getOwnPropertyNames(el),
      isSVGElement: el instanceof win.SVGElement,
      instanceof: instance,
      styleWorks: (() => { try { el.style.fill = "red"; return el.getAttribute("style") || el.style.fill; } catch (e) { return e.name; } })(),
    };
    // Honest typed-geometry stubs on the SVGGraphicsElement subtree.
    if (typeof el.getBBox === "function") {
      const box = el.getBBox();
      record.getBBoxCtor = box && box.constructor ? box.constructor.name : null;
      record.getBBoxKeys = box ? ["x", "y", "width", "height"].map((k) => typeof box[k]) : null;
    }
    if (typeof el.getCTM === "function") {
      const m = el.getCTM();
      record.getCTMCtor = m && m.constructor ? m.constructor.name : typeof m;
    }
    if (typeof el.getScreenCTM === "function") {
      const m = el.getScreenCTM();
      record.getScreenCTMCtor = m && m.constructor ? m.constructor.name : typeof m;
    }
    const attr = lengthAttr[tag];
    if (attr) {
      const animated = el[attr];
      record.lengthAttr = attr;
      record.animatedLengthCtor = animated && animated.constructor ? animated.constructor.name : typeof animated;
      record.baseValCtor =
        animated && animated.baseVal && animated.baseVal.constructor ? animated.baseVal.constructor.name : null;
      // .value can throw for a percentage default (gradients, mask) with no viewport to resolve
      // against; the type of a resolvable value, else the thrown error name, is honest either way.
      record.baseValValueType = animated && animated.baseVal
        ? (() => { try { return typeof animated.baseVal.value; } catch (e) { return e.name; } })()
        : null;
    }
    out.elements[tag] = record;
  }
  // F3: the FULL own-name set (in Chrome's order) of each intermediate interface prototype. The
  // bug that hid was that the intermediates carried only getBBox/getCTM — enumerating the whole
  // set pins every real member.
  out.intermediateProtoNames = {};
  for (const name of [
    "SVGGraphicsElement", "SVGGeometryElement", "SVGTextContentElement",
    "SVGTextPositioningElement", "SVGGradientElement",
  ]) {
    const ctor = win[name];
    out.intermediateProtoNames[name] =
      typeof ctor === "function" ? Object.getOwnPropertyNames(ctor.prototype) : null;
  }
  // ownerSVGElement / viewportElement live on SVGElement in Chrome (presence only — the binding
  // does not pin SVGElement's full 100+ member set).
  out.svgElementMembers = {
    ownerSVGElement: typeof Object.getOwnPropertyDescriptor(win.SVGElement.prototype, "ownerSVGElement"),
    viewportElement: typeof Object.getOwnPropertyDescriptor(win.SVGElement.prototype, "viewportElement"),
    ownerSVGElementIsAccessor: !!(Object.getOwnPropertyDescriptor(win.SVGElement.prototype, "ownerSVGElement") || {}).get,
  };
  // B2: honest value stubs are FRESH per access for methods, cached per element for length
  // attributes (so a write persists on its own element but never leaks to another).
  {
    const r1 = doc.createElementNS(SVGNS, "rect"), r2 = doc.createElementNS(SVGNS, "rect");
    const write = (() => { try { r1.width.baseVal.value = 5; return r1.width.baseVal.value; } catch (e) { return e.name; } })();
    out.valueIdentity = {
      getBBoxFresh: r1.getBBox() !== r1.getBBox(),
      getCTMFresh: r1.getCTM() !== r1.getCTM(),
      widthSameElement: r1.width === r1.width,
      widthCrossElement: r1.width === r2.width,
      widthWritePersist: write,
      otherElementUnaffected: (() => { try { return r2.width.baseVal.value; } catch (e) { return e.name; } })(),
    };
  }
  // Web IDL constants live on the interface OBJECT (static side) as well as its prototype
  // (Chrome: SVGGradientElement.SVG_SPREADMETHOD_PAD === 1, non-writable / enumerable /
  // non-configurable). Capture the static-side value + descriptor for each.
  out.interfaceConstants = {};
  for (const [name, consts] of [
    ["SVGTextContentElement", ["LENGTHADJUST_UNKNOWN", "LENGTHADJUST_SPACING", "LENGTHADJUST_SPACINGANDGLYPHS"]],
    ["SVGGradientElement", ["SVG_SPREADMETHOD_UNKNOWN", "SVG_SPREADMETHOD_PAD", "SVG_SPREADMETHOD_REFLECT", "SVG_SPREADMETHOD_REPEAT"]],
  ]) {
    const ctor = win[name];
    const rec = {};
    for (const c of consts) {
      const d = ctor ? Object.getOwnPropertyDescriptor(ctor, c) : undefined;
      rec[c] = d ? { value: d.value, writable: d.writable, enumerable: d.enumerable, configurable: d.configurable } : null;
    }
    out.interfaceConstants[name] = rec;
  }
  // A couple of cross-cutting identity facts the test asserts directly.
  out.summary = {
    pathIsGeometry: doc.createElementNS(SVGNS, "path") instanceof win.SVGGeometryElement,
    gIsGraphics: doc.createElementNS(SVGNS, "g") instanceof win.SVGGraphicsElement,
    textIsPositioning: doc.createElementNS(SVGNS, "text") instanceof win.SVGTextPositioningElement,
    textIsContent: doc.createElementNS(SVGNS, "text") instanceof win.SVGTextContentElement,
    linearGradientIsGradient: doc.createElementNS(SVGNS, "linearGradient") instanceof win.SVGGradientElement,
    rectNotPath: !(doc.createElementNS(SVGNS, "rect") instanceof win.SVGPathElement),
    svgElementForUnknown: doc.createElementNS(SVGNS, "foobar").constructor.name,
    htmlRectNotSVG: !(doc.createElement("rect") instanceof win.SVGRectElement),
  };
  return JSON.stringify(out);
})()
