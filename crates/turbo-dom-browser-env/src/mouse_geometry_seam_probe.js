// Ground-truth mouse offset/layer geometry over LAID-OUT targets, measured in real Chrome 158, for
// the host-owned geometry seam (miaskiewicz/turbo-dom#609, hardening #606). Unlike
// mouse_geometry_probe.js (which records only the axis-aligned client rect + border — the seam an
// embedder can build from getBoundingClientRect, which cannot invert a transform), this probe also
// records the element's INVERSE WORLD TRANSFORM as a 2D affine [a, b, c, d, e, f] in the same
// convention turbo-dom-layout uses for native_world_transform: the affine that maps a VIEWPORT point
// to the target's local coordinate space whose origin is the target's border-box top-left (so the
// local point minus the border widths is Chrome's offsetX/offsetY). The affine is solved from three
// non-collinear PointerEvent dispatches (Chrome's own offset for a PointerEvent IS the border-box
// local point minus border, so local = pointerOffset + border for each sampled client point); three
// correspondences pin a general affine. This is Chrome-truthful even for transforms and SVG roots,
// which an axis-aligned rect cannot express.
//
// For every case it records the host seam the binding's mock embedder replays
// (`seam = [a, b, c, d, e, f, borderLeft, borderTop, layerLeft, layerTop, scrollX, scrollY]`) and
// Chrome's OUTPUTS for a MouseEvent, a PointerEvent, a WheelEvent and a DragEvent dispatched at the
// primary client point (offsetX/Y, layerX/Y, plus clientX/Y and target/currentTarget tags). Wheel
// and Drag inherit the whole surface from MouseEvent.prototype, so their coordinates must equal the
// MouseEvent's (integers); the PointerEvent keeps the fractional local point.
(() => {
  const doc = document, body = doc.body, out = {};
  const borderOf = (el) => {
    const s = getComputedStyle(el);
    return { left: parseFloat(s.borderLeftWidth) || 0, top: parseFloat(s.borderTopWidth) || 0 };
  };
  // The border-box local point Chrome maps a client point to: a PointerEvent's offset is that point
  // minus the border, so local = offset + border. Dispatch a transient PointerEvent and read it.
  const localAt = (el, border, clientX, clientY) => {
    let seen = null;
    const listener = (ev) => { seen = { x: ev.offsetX + border.left, y: ev.offsetY + border.top }; };
    el.addEventListener("__probe_local", listener);
    el.dispatchEvent(new PointerEvent("__probe_local", { clientX, clientY, bubbles: false }));
    el.removeEventListener("__probe_local", listener);
    return seen;
  };
  // Solve the affine local = A * client from three non-collinear client points (origin + two unit
  // steps). a,b from the +x step; c,d from the +y step; e,f from the origin.
  const solveAffine = (el, border, x0, y0) => {
    const L0 = localAt(el, border, x0, y0);
    const Lx = localAt(el, border, x0 + 10, y0);
    const Ly = localAt(el, border, x0, y0 + 10);
    const a = (Lx.x - L0.x) / 10, b = (Lx.y - L0.y) / 10;
    const c = (Ly.x - L0.x) / 10, d = (Ly.y - L0.y) / 10;
    const e = L0.x - a * x0 - c * y0, f = L0.y - b * x0 - d * y0;
    return [a, b, c, d, e, f];
  };
  // Capture Chrome's offset/layer for one event constructor at the primary point.
  const outputs = (el, type, Ctor, clientX, clientY, extra) => {
    let seen = null;
    const listener = (ev) => {
      seen = {
        targetTag: ev.target && ev.target.tagName, currentTag: ev.currentTarget && ev.currentTarget.tagName,
        clientX: ev.clientX, clientY: ev.clientY,
        offsetX: ev.offsetX, offsetY: ev.offsetY, layerX: ev.layerX, layerY: ev.layerY,
      };
    };
    el.addEventListener(type, listener);
    el.dispatchEvent(new Ctor(type, Object.assign({ clientX, clientY, bubbles: true, composed: true }, extra || {})));
    el.removeEventListener(type, listener);
    return seen;
  };
  // The layer origin in CLIENT space is the viewport image of the target's border-box ORIGIN under
  // its world transform (M_t = the world transform's translation applied to the border-box top-left):
  // layer = floor(client - layerOrigin - scroll). For an untransformed box that is its top-left; for a
  // transform it is the transformed corner, which an axis-aligned bounding rect would get wrong for a
  // rotation. It is recovered from the solved inverse affine A (local = A*client): the forward linear
  // part M_L = inverse of A's 2x2, and M_t = -M_L * (A.e, A.f). turbo-dom-layout's
  // native_world_transform gives an embedder M_t directly.
  const layerOrigin = (aff) => {
    const [a, b, c, d, e, f] = aff, det = a * d - c * b;
    const fa = d / det, fb = -b / det, fc = -c / det, fd = a / det; // M_L = inverse of [[a,c],[b,d]]
    return { left: -(fa * e + fc * f), top: -(fb * e + fd * f) };
  };
  const sample = (el, clientX, clientY, view) => {
    const w = view || window;
    const border = borderOf(el);
    const aff = solveAffine(el, border, clientX, clientY);
    const origin = layerOrigin(aff);
    const seam = aff.concat([
      border.left, border.top, origin.left, origin.top, w.scrollX, w.scrollY,
    ]);
    // The axis-aligned border-box rect (getBoundingClientRect) — documentation only, NOT in the
    // seam. It is what a getBoundingClientRect-only embedder (the #606 rect seam) would use as the
    // origin; the tests show offset = client - bbox - border diverges from Chrome where the transform
    // distorts (scale / rotation), which is exactly why the host seam carries the full affine.
    const r = el.getBoundingClientRect();
    const bbox = { left: r.left, top: r.top, width: r.width, height: r.height };
    return {
      clientX, clientY, border, scrollX: w.scrollX, scrollY: w.scrollY, seam, bbox,
      mouse: outputs(el, "probe-mouse", w.MouseEvent, clientX, clientY),
      pointer: outputs(el, "probe-pointer", w.PointerEvent, clientX, clientY),
      wheel: outputs(el, "probe-wheel", w.WheelEvent, clientX, clientY),
      drag: outputs(el, "probe-drag", w.DragEvent, clientX, clientY),
    };
  };

  // Untransformed absolutely positioned box with a 5px border and 7px padding.
  const box = doc.createElement("div");
  box.style.cssText = "position:absolute;left:40px;top:30px;width:200px;height:100px;border:5px solid black;padding:7px;margin:0";
  body.appendChild(box);
  out.positioned = sample(box, 90.7, 60.3);

  // Fractional origin: offset's round vs layer's floor on the same delta.
  const frac = doc.createElement("div");
  frac.style.cssText = "position:absolute;left:40.6px;top:30.4px;width:100px;height:50px;border:0;padding:0";
  body.appendChild(frac);
  out.fracOrigin = sample(frac, 90.7, 60.3);

  // Transformed box: translate + non-uniform scale about the default (center) transform origin — the
  // case an axis-aligned rect cannot invert.
  const tbox = doc.createElement("div");
  tbox.style.cssText = "position:absolute;left:100px;top:100px;width:120px;height:60px;border:3px solid;transform:translate(20px,10px) scale(2,1.5)";
  body.appendChild(tbox);
  out.transform = sample(tbox, 160.5, 140.5);

  // Rotated box: a true shear/rotation the rect seam flattens to its bounding box.
  const rbox = doc.createElement("div");
  rbox.style.cssText = "position:absolute;left:300px;top:100px;width:100px;height:100px;border:0;transform:rotate(30deg)";
  body.appendChild(rbox);
  out.rotated = sample(rbox, 360.5, 160.5);

  // SVG child: offset/layer map through the SVG root's user space, not the child's own bbox.
  const svg = doc.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("width", "200"); svg.setAttribute("height", "200");
  svg.style.cssText = "position:absolute;left:5px;top:5px";
  const svgRect = doc.createElementNS("http://www.w3.org/2000/svg", "rect");
  svgRect.setAttribute("x", "10"); svgRect.setAttribute("y", "10"); svgRect.setAttribute("width", "50"); svgRect.setAttribute("height", "50");
  svg.appendChild(svgRect); body.appendChild(svg);
  out.svg = sample(svgRect, 30.5, 30.5);

  // Scrolled: layer subtracts the page scroll; offset does not.
  const tall = doc.createElement("div"); tall.style.cssText = "position:absolute;top:0;height:3000px;width:1px"; body.appendChild(tall);
  window.scrollTo(0, 500);
  const scrolled = doc.createElement("div");
  scrolled.style.cssText = "position:absolute;left:10px;top:800px;width:100px;height:100px;border:2px solid";
  body.appendChild(scrolled);
  out.scrolled = sample(scrolled, 50.4, 310.6);
  window.scrollTo(0, 0);

  // Nested frame: a transformed box INSIDE a same-origin iframe. Events dispatched in the frame use
  // the frame's own viewport coordinate space and the frame window's scroll; the seam the embedder
  // builds is frame-local, so the binding must map the point in the frame's realm, not the parent's.
  const iframe = doc.createElement("iframe");
  iframe.style.cssText = "position:absolute;left:50px;top:50px;width:400px;height:300px;border:0;transform:translate(10px,10px)";
  body.appendChild(iframe);
  const fdoc = iframe.contentDocument, fwin = iframe.contentWindow, fbody = fdoc.body;
  const fbox = fdoc.createElement("div");
  fbox.style.cssText = "position:absolute;left:30px;top:40px;width:100px;height:60px;border:4px solid;transform:scale(1.5)";
  fbody.appendChild(fbox);
  out.iframe = sample(fbox, 70.5, 80.5, fwin);

  return JSON.stringify(out);
})()
