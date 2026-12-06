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
  // Brand checks: an accessor on the wrong receiver throws.
  out.ioRootWrongReceiver = err(() => Object.getOwnPropertyDescriptor(IO.prototype, "root").get.call({}));
  out.roObserveWrongReceiver = err(() => RO.prototype.observe.call({}, doc.body));

  return JSON.stringify(out);
})()
