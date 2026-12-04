// Mouse-coordinate conversion and the geometry-unavailable offset/layer path
// (miaskiewicz/turbo-dom#606). Every MouseEvent coordinate is a WebIDL `long`: Chrome returns the
// stored double truncated toward zero. offsetX/offsetY and layerX/layerY are target-relative, but
// when no box exists (no target, or a detached node) Chrome's ComputeRelativePosition leaves the
// value at its page-coordinate initializer: offset = round(client) (half away from zero) and
// layer = floor(client). This probe captures ONLY those geometry-unavailable cases, so it runs
// byte-for-byte identically in branded Chrome 158 and in the bare binding (which owns no layout
// engine). The target-relative-with-layout formula is proven separately against measured Chrome
// geometry (mouse_geometry_chrome158.json + the mock-seam behavior tests). The branded
// DragEvent / PointerEvent / WheelEvent subclasses inherit the whole surface from MouseEvent.
(() => {
  const doc = document, out = {};

  // Truncation toward zero of every coordinate `long`, including negatives and page/x/y.
  const t = new MouseEvent("mousemove", {
    screenX: 11.8, screenY: 22.9, clientX: 90.7, clientY: 40.2,
    movementX: 3.7, movementY: -2.7,
  });
  out.truncation = {
    screenX: t.screenX, screenY: t.screenY,
    clientX: t.clientX, clientY: t.clientY,
    movementX: t.movementX, movementY: t.movementY,
    x: t.x, y: t.y, pageX: t.pageX, pageY: t.pageY,
  };
  const neg = new MouseEvent("mousemove", { clientX: -3.9, clientY: -0.4, screenX: -7.2 });
  out.negative = { clientX: neg.clientX, clientY: neg.clientY, screenX: neg.screenX, x: neg.x };

  // A non-dispatched event has no target: offset = round(client), layer = floor(client).
  const free = new MouseEvent("mousedown", { clientX: 90.7, clientY: 40.2 });
  out.nonDispatched = {
    target: free.target,
    offsetX: free.offsetX, offsetY: free.offsetY,
    layerX: free.layerX, layerY: free.layerY,
    pageX: free.pageX, pageY: free.pageY,
  };
  const freeFrac = new MouseEvent("mousedown", { clientX: 33.9, clientY: 22.1 });
  out.nonDispatchedFrac = {
    offsetX: freeFrac.offsetX, offsetY: freeFrac.offsetY,
    layerX: freeFrac.layerX, layerY: freeFrac.layerY,
  };

  // A detached target has no layout box, so offset/layer stay at the page-coordinate initializer.
  const detached = doc.createElement("div");
  let seen = null;
  detached.addEventListener("pick", (ev) => {
    seen = {
      targetIsDetached: ev.target === detached,
      currentIsDetached: ev.currentTarget === detached,
      offsetX: ev.offsetX, offsetY: ev.offsetY,
      layerX: ev.layerX, layerY: ev.layerY,
      pageX: ev.pageX, pageY: ev.pageY, clientX: ev.clientX,
    };
  });
  detached.dispatchEvent(new MouseEvent("pick", { clientX: 33.9, clientY: 22.1, bubbles: true }));
  out.detached = seen;
  // After dispatch (target cleared, currentTarget null) the value falls back to the initializer.
  const after = new MouseEvent("pick", { clientX: 33.9, clientY: 22.1 });
  detached.dispatchEvent(after);
  out.afterDispatch = {
    target: after.target === detached,
    offsetX: after.offsetX, offsetY: after.offsetY,
    layerX: after.layerX, layerY: after.layerY,
  };

  // relatedTarget never moves the origin: offset/layer read the target, not relatedTarget.
  const related = doc.createElement("div");
  let withRelated = null;
  detached.addEventListener("rel", (ev) => {
    withRelated = { offsetX: ev.offsetX, layerX: ev.layerX, related: ev.relatedTarget === related };
  });
  detached.dispatchEvent(new MouseEvent("rel", { clientX: 50.6, clientY: 10.1, relatedTarget: related, bubbles: true }));
  out.related = withRelated;

  // The branded subclasses inherit the conversion and the offset/layer getters unchanged.
  const inheritors = {};
  for (const name of ["PointerEvent", "WheelEvent", "DragEvent"]) {
    const Ctor = window[name];
    const e = new Ctor("gesture", { clientX: 90.7, clientY: 40.2 });
    inheritors[name] = {
      isMouseEvent: e instanceof window.MouseEvent,
      clientX: e.clientX, clientY: e.clientY,
      offsetX: e.offsetX, offsetY: e.offsetY,
      layerX: e.layerX, layerY: e.layerY,
    };
  }
  out.inheritors = inheritors;

  // initMouseEvent sets clientX/Y the same way; integer inputs sidestep the legacy path's own
  // double-to-long rounding (its own concern, not these getters) so the case stays geometry-free.
  const legacy = doc.createEvent("MouseEvent");
  legacy.initMouseEvent("click", true, true, window, 0, 5, 6, 7, 8, false, false, false, false, 0, null);
  out.legacy = {
    clientX: legacy.clientX, clientY: legacy.clientY,
    offsetX: legacy.offsetX, offsetY: legacy.offsetY,
    layerX: legacy.layerX, layerY: legacy.layerY,
  };

  return JSON.stringify(out);
})()
