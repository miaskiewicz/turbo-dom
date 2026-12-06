// Chrome 158 observer DOM interfaces (ResizeObserver, ResizeObserverEntry, ResizeObserverSize,
// IntersectionObserver, IntersectionObserverEntry). Captures the INTERFACE SHAPE only — member
// names, lengths, descriptors, constructor arity and prototype chains — which the binding mirrors
// exactly. The fire-once callback BEHAVIOR is turbo-dom's own honest-stub contract (no layout
// engine; geometry is the embedder's job, turbo-surf) and is asserted in the Rust test, not here.
// Runs unchanged in Chrome and in the binding; every shape branch is exercised.
(() => {
  const win = window, doc = document;
  const own = (o, n) => Object.prototype.hasOwnProperty.call(o, n);
  const desc = (o, n) => {
    const d = Object.getOwnPropertyDescriptor(o, n);
    return d ? {
      writable: d.writable === undefined ? null : !!d.writable,
      enumerable: !!d.enumerable, configurable: !!d.configurable,
      get: typeof d.get === "function" ? d.get.name : null,
      getLength: typeof d.get === "function" ? d.get.length : null,
      set: typeof d.set === "function" ? d.set.name : null,
      value: typeof d.value === "function" ? "function" : (d.value === undefined && !d.get && !d.set ? "undefined" : typeof d.value),
      valueName: typeof d.value === "function" ? d.value.name : null,
      valueLength: typeof d.value === "function" ? d.value.length : null,
    } : null;
  };
  const err = (fn) => { try { fn(); return null; } catch (e) { return e.name + ": " + e.message; } };
  const chain = (ctor, parentName, parent) =>
    Object.getPrototypeOf(ctor.prototype) === parent.prototype ? parentName : null;
  const out = {};

  const RO = win.ResizeObserver, ROE = win.ResizeObserverEntry, ROS = win.ResizeObserverSize;
  const IO = win.IntersectionObserver, IOE = win.IntersectionObserverEntry;

  out.window = {
    ResizeObserver: typeof RO,
    ResizeObserverEntry: typeof ROE,
    ResizeObserverSize: typeof ROS,
    IntersectionObserver: typeof IO,
    IntersectionObserverEntry: typeof IOE,
    ResizeObserverDescriptor: desc(win, "ResizeObserver"),
    ResizeObserverEntryDescriptor: desc(win, "ResizeObserverEntry"),
    ResizeObserverSizeDescriptor: desc(win, "ResizeObserverSize"),
    IntersectionObserverDescriptor: desc(win, "IntersectionObserver"),
    IntersectionObserverEntryDescriptor: desc(win, "IntersectionObserverEntry"),
  };

  const iface = (ctor, parentName, parent) => {
    const o = {
      name: ctor.name,
      length: ctor.length,
      protoParent: chain(ctor, parentName, parent),
      ctorParent: Object.getPrototypeOf(ctor) === parent ? parentName : null,
      ownProtoNames: Object.getOwnPropertyNames(ctor.prototype),
      toStringTag: ctor.prototype[Symbol.toStringTag],
      protoFrozen: !Object.getOwnPropertyDescriptor(ctor, "prototype").writable,
      members: {},
    };
    for (const n of Object.getOwnPropertyNames(ctor.prototype)) o.members[n] = desc(ctor.prototype, n);
    return o;
  };

  out.ResizeObserver = iface(RO, "Object", Object);
  out.ResizeObserver.construct0 = err(() => new RO());
  out.ResizeObserver.constructNonFn = err(() => new RO(42));
  out.ResizeObserver.callNoNew = err(() => RO(() => {}));
  out.ResizeObserverEntry = iface(ROE, "Object", Object);
  out.ResizeObserverEntry.illegalConstruct = err(() => new ROE());
  out.ResizeObserverSize = iface(ROS, "Object", Object);
  out.ResizeObserverSize.illegalConstruct = err(() => new ROS());

  out.IntersectionObserver = iface(IO, "Object", Object);
  out.IntersectionObserver.construct0 = err(() => new IO());
  out.IntersectionObserver.constructNonFn = err(() => new IO(42));
  out.IntersectionObserver.callNoNew = err(() => IO(() => {}));
  out.IntersectionObserverEntry = iface(IOE, "Object", Object);
  out.IntersectionObserverEntry.illegalConstruct = err(() => new IOE());

  // Instance own-property shape + default accessor reads on a freshly constructed observer.
  const ro = new RO(() => {});
  out.roInstance = {
    ctorName: ro.constructor.name,
    toString: Object.prototype.toString.call(ro),
    ownProps: Object.getOwnPropertyNames(ro),
    instanceofRO: ro instanceof RO,
  };
  const io = new IO(() => {});
  out.ioInstance = {
    ctorName: io.constructor.name,
    toString: Object.prototype.toString.call(io),
    ownProps: Object.getOwnPropertyNames(io),
    instanceofIO: io instanceof IO,
    root: io.root,
    rootMargin: io.rootMargin,
    thresholds: io.thresholds,
  };
  // Constructor option parsing is observable through the accessors.
  const io2 = new IO(() => {}, { rootMargin: "10px 20px", threshold: [0, 0.5, 1] });
  out.ioOptions = {
    rootMargin: io2.rootMargin,
    thresholds: io2.thresholds,
  };
  // thresholds out of range throws (RangeError in Chrome).
  out.ioThresholdRange = err(() => new IO(() => {}, { threshold: 2 }));
  // threshold is a restricted `double`: a non-finite value (Infinity / NaN / unparsable string)
  // raises a TypeError in the Web IDL conversion BEFORE the [0, 1] RangeError, and in a sequence
  // every value is converted first — so [2, Infinity] is the non-finite TypeError, not a RangeError.
  out.ioThreshold = {
    inf: err(() => new IO(() => {}, { threshold: Infinity })),
    nan: err(() => new IO(() => {}, { threshold: NaN })),
    str: err(() => new IO(() => {}, { threshold: "abc" })),
    over: err(() => new IO(() => {}, { threshold: 2 })),
    neg: err(() => new IO(() => {}, { threshold: -0.5 })),
    arrNonFinite: err(() => new IO(() => {}, { threshold: [0.5, Infinity] })),
    arrOver: err(() => new IO(() => {}, { threshold: [0.5, 2] })),
    nonFiniteBeatsRange: err(() => new IO(() => {}, { threshold: [2, Infinity] })),
    // A finite-but-stringy value coerces through the double conversion (no throw).
    strNumber: JSON.stringify(new IO(() => {}, { threshold: "0.5" }).thresholds),
  };
  // rootMargin / scrollMargin: Chrome parses a CSS <length-percentage>{1,4}, resolves lengths to
  // device pixels (absolute units only; floored to an integer) and keeps percentages as canonical
  // numbers, then expands to four values. A unit-less / relative / unparsable token is a
  // SyntaxError; a fifth token is the "Extra text" SyntaxError.
  const margin = (v) => { const io = new IO(() => {}, { rootMargin: v }); return io.rootMargin; };
  out.ioRootMargin = {
    oneToken: margin("10px"),
    twoTokens: margin("10px 20px"),
    threeTokens: margin("1px 2px 3px"),
    fourMixed: margin("10px 20% 30px 40%"),
    empty: margin(""),
    uppercase: margin("10PX"),
    plusSign: margin("+10px"),
    decimalFloors: margin("10.6px"),
    subPixelFloors: margin("0.5px"),
    negativeFloors: margin("-10.5px"),
    scientific: margin("1e1px"),
    inch: margin("1in"),
    cm: margin("1cm"),
    pt: margin("1pt"),
    percentCanon: margin("25.0%"),
    percentHalf: margin(".5%"),
    percentOver: margin("150%"),
    percentNegative: margin("-5%"),
    scrollMarginDefault: new IO(() => {}, {}).scrollMargin,
    scrollMarginSet: new IO(() => {}, { scrollMargin: "5% 10px" }).scrollMargin,
    errUnitless: err(() => new IO(() => {}, { rootMargin: "10" })),
    errZeroUnitless: err(() => new IO(() => {}, { rootMargin: "0" })),
    errRelative: err(() => new IO(() => {}, { rootMargin: "1em" })),
    errBad: err(() => new IO(() => {}, { rootMargin: "abc" })),
    errCalc: err(() => new IO(() => {}, { rootMargin: "calc(10px)" })),
    errTooMany: err(() => new IO(() => {}, { rootMargin: "1px 2px 3px 4px 5px" })),
    errScrollMargin: err(() => new IO(() => {}, { scrollMargin: "abc" })),
  };
  // root is an (Element or Document) or null, type-checked in the Web IDL conversion (TypeError
  // otherwise); delay is a `long` (truncated toward zero); trackVisibility needs delay >= 100 or
  // Chrome's NotSupportedError.
  out.ioOptions2 = {
    rootObj: err(() => new IO(() => {}, { root: {} })),
    rootNum: err(() => new IO(() => {}, { root: 42 })),
    rootElement: (() => { const io = new IO(() => {}, { root: doc.body }); return io.root === doc.body; })(),
    rootDocument: (() => { const io = new IO(() => {}, { root: doc }); return io.root === doc; })(),
    rootNull: new IO(() => {}, { root: null }).root,
    delayDefault: new IO(() => {}).delay,
    trackVisibilityDefault: new IO(() => {}).trackVisibility,
    delayTruncates: new IO(() => {}, { delay: 50.9 }).delay,
    delayNegative: new IO(() => {}, { delay: -5 }).delay,
    trackVisibilityOk: (() => { const io = new IO(() => {}, { trackVisibility: true, delay: 100 }); return [io.delay, io.trackVisibility]; })(),
    trackVisibilityNoDelay: err(() => new IO(() => {}, { trackVisibility: true })),
    trackVisibilityLowDelay: err(() => new IO(() => {}, { trackVisibility: true, delay: 50 })),
  };
  // Constructor validation PHASE ORDER when two options are bad at once (Web IDL phase-1
  // dictionary conversion vs phase-2 body). Captures which error wins, pinning Chrome's order:
  // phase-1 TypeErrors (root union, threshold non-finite) first, then NotSupportedError, then the
  // margin SyntaxError, then the threshold RangeError.
  out.ioValidationOrder = {
    rootTypeBeatsThreshold: err(() => new IO(() => {}, { root: 123, threshold: NaN })),
    thresholdNonFiniteBeatsRootMargin: err(() => new IO(() => {}, { rootMargin: "bad", threshold: NaN })),
    thresholdNonFiniteBeatsScrollMargin: err(() => new IO(() => {}, { scrollMargin: "bad", threshold: NaN })),
    notSupportedBeatsRootMargin: err(() => new IO(() => {}, { rootMargin: "bad", trackVisibility: true, delay: 0 })),
    notSupportedBeatsScrollMargin: err(() => new IO(() => {}, { scrollMargin: "bad", trackVisibility: true, delay: 0 })),
    notSupportedBeatsThresholdRange: err(() => new IO(() => {}, { threshold: 2, trackVisibility: true, delay: 0 })),
    rootMarginBeatsThresholdRange: err(() => new IO(() => {}, { rootMargin: "bad", threshold: 2 })),
    scrollMarginBeatsThresholdRange: err(() => new IO(() => {}, { scrollMargin: "bad", threshold: 2 })),
    rootMarginBeatsScrollMargin: err(() => new IO(() => {}, { rootMargin: "bad", scrollMargin: "bad" })),
  };
  // IntersectionObserver reads its init dictionary members in Web IDL (alphabetical) order, each
  // option property EXACTLY ONCE — observable via LIVE getters installed with defineProperty (an
  // Object.assign of getter-objects would flatten them to data values and hide a double-read).
  out.ioInitReadOrder = (() => {
    const log = [];
    const o = {};
    for (const [k, v] of [["delay", 0], ["root", null], ["rootMargin", "0px"], ["scrollMargin", "0px"], ["threshold", 0], ["trackVisibility", false]])
      Object.defineProperty(o, k, { enumerable: true, get() { log.push(k); return v; } });
    try { new IO(() => {}, o); } catch (e) { log.push("THREW:" + e.name); }
    return log.join(",");
  })();
  // observe(target) requires an Element argument: 0 args and a non-Element (null / plain object /
  // Document / Text) each throw a TypeError in Chrome, for both observers.
  out.observeTargetValidation = {
    ro0: err(() => RO.prototype.observe.call(new RO(() => {}))),
    roNull: err(() => new RO(() => {}).observe(null)),
    roObj: err(() => new RO(() => {}).observe({})),
    roDoc: err(() => new RO(() => {}).observe(doc)),
    roText: err(() => new RO(() => {}).observe(doc.createTextNode("x"))),
    io0: err(() => IO.prototype.observe.call(new IO(() => {}))),
    ioNull: err(() => new IO(() => {}).observe(null)),
    ioObj: err(() => new IO(() => {}).observe({})),
    ioDoc: err(() => new IO(() => {}).observe(doc)),
    ioText: err(() => new IO(() => {}).observe(doc.createTextNode("x"))),
    roElementOk: (() => { try { new RO(() => {}).observe(doc.body); return "OK"; } catch (e) { return e.name; } })(),
    ioElementOk: (() => { try { new IO(() => {}).observe(doc.body); return "OK"; } catch (e) { return e.name; } })(),
    // A wrong receiver throws the receiver brand error ("Illegal invocation") BEFORE the arg/Element
    // check — even with no / a non-Element target.
    roWrongReceiver0: err(() => RO.prototype.observe.call({})),
    roWrongReceiverBad: err(() => RO.prototype.observe.call({}, {})),
    ioWrongReceiver0: err(() => IO.prototype.observe.call({})),
    ioWrongReceiverBad: err(() => IO.prototype.observe.call({}, {})),
  };
  // Brand checks: an accessor on the wrong receiver throws.
  out.ioRootWrongReceiver = err(() => Object.getOwnPropertyDescriptor(IO.prototype, "root").get.call({}));
  out.roObserveWrongReceiver = err(() => RO.prototype.observe.call({}, doc.body));

  return JSON.stringify(out);
})()
