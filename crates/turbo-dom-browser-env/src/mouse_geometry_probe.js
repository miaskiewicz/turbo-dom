// Ground-truth mouse offset/layer geometry over LAID-OUT targets, measured in real Chrome 158
// (miaskiewicz/turbo-dom#606). The bare binding owns no layout engine, so it cannot reproduce
// these numbers by running this probe; instead the mock-seam behavior tests feed each case's
// recorded client rect + border back through the binding's geometry seam
// (Element.getBoundingClientRect / getComputedStyle) and assert the binding reproduces Chrome's
// recorded offset/layer. For every case this records the INPUTS the seam needs (the target's
// border-box client rect, its border widths, the dispatched client point, the page scroll) and
// the OUTPUTS (offset/layer for a MouseEvent and for a PointerEvent, plus target/currentTarget).
// The `transform` and `svg` cases are documentation only: Chrome maps the point through the
// element's inverse transform / SVG-root, which an axis-aligned rect cannot express, so they are
// the embedder's richer-seam half and the behavior tests do not assert the binding matches them.
(() => {
  const doc = document, body = doc.body, out = {};
  const rectOf = (el) => { const r = el.getBoundingClientRect(); return { left: r.left, top: r.top, width: r.width, height: r.height }; };
  const borderOf = (el) => { const s = getComputedStyle(el); return { left: parseFloat(s.borderLeftWidth) || 0, top: parseFloat(s.borderTopWidth) || 0 }; };
  const sample = (el, clientX, clientY) => {
    const record = { clientX, clientY, rect: rectOf(el), border: borderOf(el), scrollX: window.scrollX, scrollY: window.scrollY };
    for (const [key, Ctor] of [["mouse", window.MouseEvent], ["pointer", window.PointerEvent]]) {
      let seen = null;
      const type = "probe-" + key;
      const listener = (ev) => {
        seen = {
          targetTag: ev.target && ev.target.tagName, currentTag: ev.currentTarget && ev.currentTarget.tagName,
          clientX: ev.clientX, clientY: ev.clientY, pageX: ev.pageX, pageY: ev.pageY,
          offsetX: ev.offsetX, offsetY: ev.offsetY, layerX: ev.layerX, layerY: ev.layerY,
        };
      };
      el.addEventListener(type, listener);
      el.dispatchEvent(new Ctor(type, { clientX, clientY, bubbles: true, composed: true }));
      el.removeEventListener(type, listener);
      record[key] = seen;
    }
    return record;
  };

  // Absolutely positioned box with a 5px border and 7px padding: offset is relative to the padding
  // edge (border-box left + border), layer to the border-box left; a PointerEvent keeps fractions.
  const box = doc.createElement("div");
  box.style.cssText = "position:absolute;left:40px;top:30px;width:200px;height:100px;border:5px solid black;padding:7px;margin:0";
  body.appendChild(box);
  out.positioned = sample(box, 90.7, 60.3);

  // A sub-pixel-snapped origin distinguishes offset's round from layer's floor on the same delta.
  const frac = doc.createElement("div");
  frac.style.cssText = "position:absolute;left:40.6px;top:30.4px;width:100px;height:50px;border:0;padding:0";
  body.appendChild(frac);
  out.fracOrigin = sample(frac, 90.7, 60.3);

  // Nested: offset/layer use the TARGET's own box, not its offset parent's.
  const parent = doc.createElement("div");
  parent.style.cssText = "position:absolute;left:20px;top:20px;width:400px;height:300px;border:4px solid";
  const child = doc.createElement("div");
  child.style.cssText = "position:absolute;left:60px;top:50px;width:120px;height:80px;border:2px solid";
  parent.appendChild(child); body.appendChild(parent);
  out.nested = sample(child, 120.4, 110.8);

  // Scrolled: layer subtracts the page scroll (document-space origin); offset does not.
  const tall = doc.createElement("div"); tall.style.cssText = "position:absolute;top:0;height:3000px;width:1px"; body.appendChild(tall);
  window.scrollTo(0, 500);
  const scrolled = doc.createElement("div");
  scrolled.style.cssText = "position:absolute;left:10px;top:800px;width:100px;height:100px;border:2px solid";
  body.appendChild(scrolled);
  out.scrolled = sample(scrolled, 50.4, 310.6);
  window.scrollTo(0, 0);

  // relatedTarget never moves the origin.
  const relBox = doc.createElement("div");
  relBox.style.cssText = "position:absolute;left:15px;top:25px;width:100px;height:100px;border:0";
  body.appendChild(relBox);
  const relTarget = doc.createElement("div");
  let relSeen = null;
  relBox.addEventListener("rel", (ev) => { relSeen = { offsetX: ev.offsetX, offsetY: ev.offsetY, layerX: ev.layerX, layerY: ev.layerY, related: ev.relatedTarget === relTarget }; });
  relBox.dispatchEvent(new MouseEvent("rel", { clientX: 70.9, clientY: 80.1, relatedTarget: relTarget, bubbles: true }));
  out.related = { clientX: 70.9, clientY: 80.1, rect: rectOf(relBox), seen: relSeen };

  // Documentation only (richer-seam half): a transformed box and an SVG child.
  const tbox = doc.createElement("div");
  tbox.style.cssText = "position:absolute;left:100px;top:100px;width:100px;height:50px;transform:translate(20px,10px) scale(2)";
  body.appendChild(tbox);
  out.transform = sample(tbox, 160.5, 140.5);

  const svg = doc.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("width", "200"); svg.setAttribute("height", "200");
  svg.style.cssText = "position:absolute;left:5px;top:5px";
  const svgRect = doc.createElementNS("http://www.w3.org/2000/svg", "rect");
  svgRect.setAttribute("x", "10"); svgRect.setAttribute("y", "10"); svgRect.setAttribute("width", "50"); svgRect.setAttribute("height", "50");
  svg.appendChild(svgRect); body.appendChild(svg);
  out.svg = sample(svgRect, 30.5, 30.5);

  return JSON.stringify(out);
})()
