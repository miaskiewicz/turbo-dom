// The Chrome-158-new DOM/canvas surface, exposed only in turbo-dom's opt-in Chrome-158 profile
// (miaskiewicz/turbo-dom#618). An embedder installs it after the base binding; the default build
// never runs it and stays byte-for-byte Chrome 156. Every member's shape and behavior is pinned to
// real branded Chrome 158.0.8127.108 (chrome158_surface_chrome158.json), captured by
// chrome158_surface_probe.js.
//
// Three families:
//   1. Element.prototype imperative/streaming *HTML — the positional parse-and-insert mutators
//      (append/prepend/before/after/replaceWith, each a safe sanitizing form and an *Unsafe form)
//      and their stream* counterparts, which return a WritableStream.
//   2. ShadowRoot.prototype — the append/prepend subset (no before/after/replaceWith).
//   3. HTMLCanvasElement.prototype — the HTML-in-canvas element-image/paint members.
//
// The mutators reuse the base build's Chrome-sanitizer setHTML / unsafe-parse setHTMLUnsafe so the
// sanitized bytes are identical to the base sanitizer; stream* and DOMMatrix use the ambient
// WritableStream / DOMMatrix the embedder supplies (as typed_om.js already does for DOMMatrix).
(function () {
  "use strict";
  const g = globalThis,
    ns = __tsNs,
    make = ns.makeNativeFunction,
    define = Object.defineProperty,
    apply = Reflect.apply;
  const TypeErrorValue = TypeError;
  const Writable = g.WritableStream;
  const fragmentNative = g.__fragmentStreamNative;
  delete g.__fragmentStreamNative;
  // Captured String + String.prototype.toLowerCase, so a guest that patches either can't
  // redirect the ToString / case-fold in the canvas `content` reflection (same discipline as
  // the base DOM methods captured below).
  const StringOf = g.String,
    strToLowerCase = g.String.prototype.toLowerCase;
  const E = g.Element.prototype,
    SR = g.ShadowRoot.prototype,
    C = g.HTMLCanvasElement.prototype;

  // Brand checks: reuse the base accessors so a wrong receiver throws like a native method.
  const elementBrand = ns.domAccessor("nodeType", false, "Element");
  const CD = g.CharacterData.prototype;
  const characterBrand = ns.domAccessor("nodeType", false, "CharacterData");
  const brandCharacter = value => { apply(characterBrand, value, []); };
  const shadowBrand = ns.domAccessor("__isShadowRoot", false, "Node");
  const brandElement = (value) => { apply(elementBrand, value, []); };
  const brandShadow = (value) => {
    let ok = false;
    try { ok = apply(shadowBrand, value, []) === true; } catch (e) { ok = false; }
    if (!ok) throw new TypeErrorValue("Illegal invocation");
  };
  // Base DOM methods captured so guest overrides of the prototype can't redirect us.
  const setHTML = E.setHTML,
    setHTMLUnsafe = E.setHTMLUnsafe;
  const ownerDocument = ns.domAccessor("ownerDocument", false, "Node");
  const parentNode = ns.domAccessor("parentNode", false, "Node");
  const nodeType = ns.domAccessor("nodeType", false, "Node");
  const firstChild = ns.domAccessor("firstChild", false, "Node");
  const nextSibling = ns.domAccessor("nextSibling", false, "Node");
  const removeChild = g.Node.prototype.removeChild;
  const localName = ns.domAccessor("localName", false, "Element");
  const namespaceURI = ns.domAccessor("namespaceURI", false, "Element");
  const defaultCreate = g.Document.prototype.createElement;
  const createElementNS = g.Document.prototype.createElementNS;
  const HTML_NS = "http://www.w3.org/1999/xhtml";
  const getAttribute = E.getAttribute,
    setAttribute = E.setAttribute;
  const replaceChildren = E.replaceChildren,
    srReplaceChildren = SR.replaceChildren,
    fragReplaceChildren = g.DocumentFragment.prototype.replaceChildren;
  const POS = {
    append: E.append, prepend: E.prepend, before: E.before, after: E.after, replaceWith: E.replaceWith,
  };
  const CD_POS = { before: CD.before, after: CD.after, replaceWith: CD.replaceWith };
  const FRAG_POS = { append: g.DocumentFragment.prototype.append, prepend: g.DocumentFragment.prototype.prepend };
  // A <template>'s parsed children live in its `.content` DocumentFragment, not as direct children;
  // `contentHost` resolves to that fragment so append/prepend (and the scratch drain) target it, as
  // Chrome does. Every other element is its own host.
  const Template = g.HTMLTemplateElement;
  const templateDesc = Template && Object.getOwnPropertyDescriptor(Template.prototype, "content");
  const templateContent = templateDesc && templateDesc.get;
  const contentHost = (el) => {
    if (templateContent && Template && el instanceof Template) {
      try { const content = apply(templateContent, el, []); if (content) return content; } catch (e) { /* fall through */ }
    }
    return el;
  };
  const SR_POS = { append: SR.append, prepend: SR.prepend };

  // HTML fragment parsing is context-sensitive: `<tr>`/`<td>`/`<option>`/`<li>` are produced only
  // when parsed with the right context element (Chrome parses append/prepend with the receiver as
  // context, before/after/replaceWith with the receiver's PARENT). We reuse the base setHTML /
  // setHTMLUnsafe sinks on a scratch element of the CONTEXT's tag so the sanitized bytes and the
  // produced node tree both match Chrome. A node with no element context (a shadow root, or a
  // parentless node whose insert is a no-op anyway) falls back to a <div> (body-context) scratch.
  const contextTag = (node) => {
    try {
      const name = apply(localName, node, []);
      return typeof name === "string" && name ? name : "div";
    } catch (e) {
      return "div";
    }
  };
  const scratchFor = (context, target = context) => {
    const doc = apply(ownerDocument, target, []);
    const tag = contextTag(context);
    let nsUri = null;
    try { nsUri = apply(namespaceURI, context, []); } catch (e) { nsUri = null; }
    // A foreign-namespace (SVG/MathML) context parses its fragment in that namespace; an HTML (or
    // unknown) context uses the HTML path.
    return nsUri && nsUri !== HTML_NS
      ? apply(createElementNS, doc, [nsUri, tag])
      : apply(defaultCreate, doc, [tag]);
  };
  const drain = (host) => {
    // Captured firstChild getter + Node.prototype.removeChild, so a guest that patches
    // Node.prototype can't redirect the scratch parse-and-insert (same discipline as the
    // base DOM methods captured above).
    const nodes = [];
    for (let child = apply(firstChild, host, []); child; child = apply(firstChild, host, [])) {
      apply(removeChild, host, [child]);
      nodes[nodes.length] = child;
    }
    return nodes;
  };
  // Parse `html` (sanitized or not, via the base sinks) into nodes using `context`'s fragment context.
  const parseNodes = (context, converted, sanitized) => {
    const scratch = scratchFor(context);
    ns.sanitizerApplyHTML(scratch, converted, sanitized);
    return drain(contentHost(scratch));
  };
  // Insert parsed `nodes` at `position` relative to `owner`: append/prepend target the owner's
  // content host (its `.content` for a <template>), before/after/replaceWith act on the owner as a
  // child of its parent. `posTable` is POS (Element) or SR_POS (ShadowRoot).
  const insertAt = (position, owner, nodes, posTable) => {
    if (position === "append" || position === "prepend") {
      const target = contentHost(owner);
      apply(target === owner ? posTable[position] : FRAG_POS[position], target, nodes);
    } else {
      apply(posTable[position], owner, nodes);
    }
  };

  // A stream* / mutator takes one optional SetHTML(Unsafe)Options; a non-dictionary (primitive)
  // argument is the only argument-type error Chrome raises for the options slot. The safe forms name
  // SetHTMLOptions; the Unsafe forms a union with the trusted parser options.
  const optionsType = (sanitized) =>
    (sanitized ? "SetHTMLOptions" : "(SetHTMLUnsafeOptions or TrustedHTMLParserOptions)");
  // `passed` is whether the options slot was supplied (arg 1 for a mutator, arg 0 for a stream*).
  const checkOptions = (passed, options, name, owner, sanitized) => {
    if (passed && options !== null && options !== undefined &&
        typeof options !== "object" && typeof options !== "function")
      throw new TypeErrorValue("Failed to execute '" + name + "' on '" + owner +
        "': The provided value is not of type '" + optionsType(sanitized) + "'.");
  };

  // ---------- Element / ShadowRoot positional mutators ----------
  const required = (count, name, owner) => {
    if (count < 1) throw new TypeErrorValue(
      "Failed to execute '" + name + "' on '" + owner + "': 1 argument required, but only 0 present.");
  };
  const elementMutator = (name, position, sanitized, brand = brandElement, owner = "Element", positions = POS) =>
    make(function (html, options) {
      brand(this);
      required(arguments.length, name, owner);
      html = ns.sanitizerHTMLInput(html, owner, name, sanitized);
      checkOptions(arguments.length > 1, options, name, owner, sanitized);
      const converted = ns.sanitizerHTMLArguments(this, html, options, owner, name, sanitized);
      const parent = apply(parentNode, this, []);
      if (position !== "append" && position !== "prepend" && parent !== null && apply(nodeType, parent, []) === 9)
        throw new ns.DOMException("Failed to execute '" + name + "' on '" + owner + "': Invalid parent for HTML insertion", "HierarchyRequestError");
      const context = position === "append" || position === "prepend" ? this : apply(parentNode, this, []) || this;
      insertAt(position, this, parseNodes(context, converted, sanitized), positions);
    }, name, 1);
  const shadowMutator = (name, position, sanitized) =>
    make(function (html, options) {
      brandShadow(this);
      required(arguments.length, name, "ShadowRoot");
      html = ns.sanitizerHTMLInput(html, "ShadowRoot", name, sanitized);
      checkOptions(arguments.length > 1, options, name, "ShadowRoot", sanitized);
      const converted = ns.sanitizerHTMLArguments(this, html, options, "ShadowRoot", name, sanitized);
      insertAt(position, this, parseNodes(this, converted, sanitized), SR_POS);
    }, name, 1);
  const method = (proto, name, value) =>
    define(proto, name, { value: value, writable: true, enumerable: true, configurable: true });

  method(E, "appendHTML", elementMutator("appendHTML", "append", true));
  method(E, "appendHTMLUnsafe", elementMutator("appendHTMLUnsafe", "append", false));
  method(E, "prependHTML", elementMutator("prependHTML", "prepend", true));
  method(E, "prependHTMLUnsafe", elementMutator("prependHTMLUnsafe", "prepend", false));
  method(E, "beforeHTML", elementMutator("beforeHTML", "before", true));
  method(E, "beforeHTMLUnsafe", elementMutator("beforeHTMLUnsafe", "before", false));
  method(E, "afterHTML", elementMutator("afterHTML", "after", true));
  method(E, "afterHTMLUnsafe", elementMutator("afterHTMLUnsafe", "after", false));
  method(E, "replaceWithHTML", elementMutator("replaceWithHTML", "replaceWith", true));
  method(E, "replaceWithHTMLUnsafe", elementMutator("replaceWithHTMLUnsafe", "replaceWith", false));

  method(SR, "appendHTML", shadowMutator("appendHTML", "append", true));
  method(SR, "appendHTMLUnsafe", shadowMutator("appendHTMLUnsafe", "append", false));
  method(SR, "prependHTML", shadowMutator("prependHTML", "prepend", true));
  method(SR, "prependHTMLUnsafe", shadowMutator("prependHTMLUnsafe", "prepend", false));

  // ---------- stream* ----------
  // The native tokenizer keeps its open-element stack across writes. Earlier
  // nodes stay live; split tags and text never require reparsing prior chunks.
  const streamFor = (context, owner, position, config, sanitized) => {
    const childPosition = position === "append" || position === "prepend";
    const target = childPosition ? contentHost(owner) : apply(parentNode, owner, []);
    const before = position === "prepend" ? apply(firstChild, target, []) :
      position === "before" ? owner :
      position === "after" || position === "replaceWith" ? apply(nextSibling, owner, []) : null;
    const token = fragmentNative("open", scratchFor(context, target), target, before, config, sanitized);
    if (position === "replaceWith") apply(removeChild, target, [owner]);
    return new Writable({
      write: (chunk) => {
        // Chrome rejects a Symbol chunk (it cannot become a USVString); other values coerce.
        let value;
        try {
          if (typeof chunk === "symbol") throw new TypeErrorValue("Cannot stream symbols into HTML");
          value = StringOf(chunk);
          if (before && apply(parentNode, before, []) !== target)
            throw new ns.DOMException("The ref_node is no longer a child of the target.", "HierarchyRequestError");
        } catch (error) {
          fragmentNative("abort", token);
          throw error;
        }
        fragmentNative("write", token, value);
      },
      close: () => { fragmentNative("close", token); },
      abort: () => { fragmentNative("abort", token); },
    });
  };
  const elementStream = (name, position, sanitized, needsParent, clears, brand = brandElement, owner = "Element") =>
    make(function (options) {
      brand(this);
      checkOptions(arguments.length > 0, options, name, owner, sanitized);
      const config = ns.sanitizerStreamOptions(options, owner, name, sanitized);
      if (!needsParent && apply(namespaceURI, this, []) === HTML_NS && apply(localName, this, []) === "script")
        throw new ns.DOMException("Failed to execute '" + name + "' on 'Element': Cannot stream into a script element", "NotSupportedError");
      if (needsParent && apply(parentNode, this, []) === null)
        throw new ns.DOMException(
          "Failed to execute '" + name + "' on '" + owner + "': Cannot stream before/after a node with a null parent",
          "HierarchyRequestError");
      if (needsParent && apply(nodeType, apply(parentNode, this, []), []) === 9)
        throw new ns.DOMException("Cannot stream into a Document parent", "HierarchyRequestError");
      if (clears) {
        const target = contentHost(this);
        apply(target === this ? replaceChildren : fragReplaceChildren, target, []);
      }
      const context = position === "append" || position === "prepend" ? this : apply(parentNode, this, []) || this;
      return streamFor(context, this, position, config, sanitized);
    }, name, 0);
  const shadowStream = (name, position, sanitized, clears) =>
    make(function (options) {
      brandShadow(this);
      checkOptions(arguments.length > 0, options, name, "ShadowRoot", sanitized);
      const config = ns.sanitizerStreamOptions(options, "ShadowRoot", name, sanitized);
      if (clears) apply(srReplaceChildren, this, []);
      return streamFor(this, this, position, config, sanitized);
    }, name, 0);

  method(E, "streamHTML", elementStream("streamHTML", "append", true, false, true));
  method(E, "streamHTMLUnsafe", elementStream("streamHTMLUnsafe", "append", false, false, true));
  method(E, "streamAppendHTML", elementStream("streamAppendHTML", "append", true, false, false));
  method(E, "streamAppendHTMLUnsafe", elementStream("streamAppendHTMLUnsafe", "append", false, false, false));
  method(E, "streamPrependHTML", elementStream("streamPrependHTML", "prepend", true, false, false));
  method(E, "streamPrependHTMLUnsafe", elementStream("streamPrependHTMLUnsafe", "prepend", false, false, false));
  method(E, "streamBeforeHTML", elementStream("streamBeforeHTML", "before", true, true, false));
  method(E, "streamBeforeHTMLUnsafe", elementStream("streamBeforeHTMLUnsafe", "before", false, true, false));
  method(E, "streamAfterHTML", elementStream("streamAfterHTML", "after", true, true, false));
  method(E, "streamAfterHTMLUnsafe", elementStream("streamAfterHTMLUnsafe", "after", false, true, false));
  method(E, "streamReplaceWithHTML", elementStream("streamReplaceWithHTML", "replaceWith", true, true, false));
  method(E, "streamReplaceWithHTMLUnsafe", elementStream("streamReplaceWithHTMLUnsafe", "replaceWith", false, true, false));

  for (const [position, title] of [["before", "Before"], ["after", "After"], ["replaceWith", "ReplaceWith"]]) {
    for (const [safe, suffix] of [[true, ""], [false, "Unsafe"]]) {
      const name = position + "HTML" + suffix;
      method(CD, name, elementMutator(name, position, safe, brandCharacter, "CharacterData", CD_POS));
      const streamName = "stream" + title + "HTML" + suffix;
      method(CD, streamName, elementStream(streamName, position, safe, true, false, brandCharacter, "CharacterData"));
    }
  }

  method(SR, "streamHTML", shadowStream("streamHTML", "append", true, true));
  method(SR, "streamHTMLUnsafe", shadowStream("streamHTMLUnsafe", "append", false, true));
  method(SR, "streamAppendHTML", shadowStream("streamAppendHTML", "append", true, false));
  method(SR, "streamAppendHTMLUnsafe", shadowStream("streamAppendHTMLUnsafe", "append", false, false));
  method(SR, "streamPrependHTML", shadowStream("streamPrependHTML", "prepend", true, false));
  method(SR, "streamPrependHTMLUnsafe", shadowStream("streamPrependHTMLUnsafe", "prepend", false, false));

  // ---------- HTMLCanvasElement HTML-in-canvas members ----------
  const canvasBrand = ns.domAccessor("nodeType", false, "HTML:canvas");
  const brandCanvas = (value) => { apply(canvasBrand, value, []); };
  // `content` is an enumerated reflected attribute: only "drawable" is a non-default keyword; any
  // other value (missing, invalid, "replaced", ...) reads back as the default "fallback".
  const contentOf = (canvas) => {
    const raw = apply(getAttribute, canvas, ["content"]);
    return raw !== null && apply(strToLowerCase, StringOf(raw), []) === "drawable" ? "drawable" : "fallback";
  };
  // The element-image / geometry members gate on content=drawable, then on the descendant carrying
  // the `drawable` attribute; with no paint pipeline the last stage is always "no cached paint
  // record" (getElementTransform's identity matrix and the void setters are the only non-throws).
  const geometryGuard = (canvas, descendant, name) => {
    if (contentOf(canvas) !== "drawable")
      throw new ns.DOMException(
        "Failed to execute '" + name + "' on 'HTMLCanvasElement': " + name +
        " requires the canvas to have the content=drawable attribute.", "InvalidStateError");
    if (!descendant || apply(getAttribute, descendant, ["drawable"]) === null)
      throw new ns.DOMException(
        "Failed to execute '" + name + "' on 'HTMLCanvasElement': Descendants passed to " + name +
        " must have the 'drawable' attribute.", "InvalidStateError");
  };
  const noCachedPaint = (name) =>
    new ns.DOMException(
      "Failed to execute '" + name + "' on 'HTMLCanvasElement': No cached paint record for element.",
      "InvalidStateError");
  const canvasMethod = (name, length, body) => method(C, name, make(body, name, length));
  // WebIDL converts the descendant argument to its declared type BEFORE the method body runs:
  // captureElementImage / getElementTransform take a non-nullable `Element`; the others an
  // `(Element or ElementImage)` union. A non-matching value throws TypeError ahead of the content
  // guard. `ElementImage` is the base build's non-constructable interface (turbo-dom#598).
  const Elem = g.Element, ElemImage = g.ElementImage;
  const requireElement = (value, name) => {
    if (!(value instanceof Elem))
      throw new TypeErrorValue("Failed to execute '" + name +
        "' on 'HTMLCanvasElement': parameter 1 is not of type 'Element'.");
  };
  const requireElementOrImage = (value, name) => {
    if (!(value instanceof Elem) && !(ElemImage && value instanceof ElemImage))
      throw new TypeErrorValue("Failed to execute '" + name +
        "' on 'HTMLCanvasElement': The provided value is not of type '(Element or ElementImage)'.");
  };

  canvasMethod("captureElementImage", 1, function (element) {
    brandCanvas(this);
    required(arguments.length, "captureElementImage", "HTMLCanvasElement");
    requireElement(element, "captureElementImage");
    geometryGuard(this, element, "captureElementImage");
    throw noCachedPaint("captureElementImage");
  });
  canvasMethod("getElementImageDefaultSize", 1, function (element) {
    brandCanvas(this);
    required(arguments.length, "getElementImageDefaultSize", "HTMLCanvasElement");
    requireElementOrImage(element, "getElementImageDefaultSize");
    geometryGuard(this, element, "getElementImageDefaultSize");
    throw noCachedPaint("getElementImageDefaultSize");
  });
  canvasMethod("getElementTransform", 1, function (element) {
    brandCanvas(this);
    required(arguments.length, "getElementTransform", "HTMLCanvasElement");
    requireElement(element, "getElementTransform");
    geometryGuard(this, element, "getElementTransform");
    // An unpainted element has no transform: the identity matrix, matching Chrome.
    return new g.DOMMatrix();
  });
  canvasMethod("updateElementGeometry", 1, function (element) {
    brandCanvas(this);
    required(arguments.length, "updateElementGeometry", "HTMLCanvasElement");
    requireElementOrImage(element, "updateElementGeometry");
    geometryGuard(this, element, "updateElementGeometry");
    // Void: records geometry for a drawable descendant (no observable result).
  });
  canvasMethod("clearElementGeometry", 1, function (element) {
    brandCanvas(this);
    required(arguments.length, "clearElementGeometry", "HTMLCanvasElement");
    requireElementOrImage(element, "clearElementGeometry");
    // Void and otherwise unguarded: clears any recorded geometry for the descendant.
  });
  canvasMethod("requestPaint", 0, function () {
    brandCanvas(this);
    // Void: requests an element-image repaint (no paint pipeline, so nothing is scheduled).
  });

  define(C, "content", {
    get: make(function () { brandCanvas(this); return contentOf(this); }, "get content", 0),
    set: make(function (value) {
      brandCanvas(this);
      if (typeof value === "symbol")
        throw new TypeErrorValue("Failed to set the 'content' property on 'HTMLCanvasElement': Cannot convert a Symbol value to a string");
      apply(setAttribute, this, ["content", StringOf(value)]);
    }, "set content", 1),
    enumerable: true, configurable: true,
  });

  // onpaint / onelementgeometryupdate: event-handler IDL attributes over the CanvasPaintEvent /
  // ElementGeometryUpdateEvent types, following the base onslotchange pattern.
  const add = g.EventTarget.prototype.addEventListener,
    remove = g.EventTarget.prototype.removeEventListener,
    preventDefault = g.Event.prototype.preventDefault;
  const WeakMapValue = WeakMap, mapGet = WeakMapValue.prototype.get, mapSet = WeakMapValue.prototype.set;
  const handler = (name, type, proto = C, brand = brandCanvas) => {
    const handlers = new WeakMapValue();
    define(proto, name, {
      get: make(function () {
        brand(this);
        const entry = apply(mapGet, handlers, [this]);
        return entry ? entry.value : null;
      }, "get " + name, 0),
      set: make(function (value) {
        brand(this);
        // EventHandler is [LegacyTreatNonObjectAsNull]: a non-null object (even non-callable) is
        // stored and read back; only non-object primitives (and null) become null. The event is
        // dispatched to the stored value only when it is callable.
        value = typeof value === "function" || (value !== null && typeof value === "object") ? value : null;
        let entry = apply(mapGet, handlers, [this]);
        if (!entry) {
          entry = { value: null, callback: make(function (event) {
            const current = apply(mapGet, handlers, [this]);
            if (current && typeof current.value === "function" && apply(current.value, this, [event]) === false)
              apply(preventDefault, event, []);
          }, name, 1) };
          apply(mapSet, handlers, [this, entry]);
        }
        if (value && !entry.value) apply(add, this, [type, entry.callback]);
        if (!value && entry.value) apply(remove, this, [type, entry.callback]);
        entry.value = value;
      }, "set " + name, 1),
      enumerable: true, configurable: true,
    });
  };
  handler("onpaint", "paint");
  handler("onelementgeometryupdate", "elementgeometryupdate");

  const documentBrand = ns.domAccessor("nodeType", false, "Document");
  handler("oninstallresult", "installresult", g.Document.prototype, value => { apply(documentBrand, value, []); });
  // V8 inferred the private installation key as this native's source name.
  const fragmentQuery = g.DocumentFragment.prototype.querySelector;
  define(g.DocumentFragment.prototype, "querySelector", {
    value: make(function () { return apply(fragmentQuery, this, arguments); }, "querySelector", 1),
    writable: true, enumerable: true, configurable: true,
  });
})();
