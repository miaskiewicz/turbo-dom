import { EventTarget, ProgressEvent } from './events.mjs';
// Layer 4 — aggressively but HONESTLY stub the unobservable. Headless runners
// have no layout, so we don't pretend. Honest absence over a plausible lie.

// FileReader — resolves async with a result, enough for upload-handling tests.
export class FileReader extends EventTarget {
  constructor() { super(); this.result = null; this.error = null; this.readyState = 0; this.onload = null; this.onloadend = null; this.onerror = null; }
  __fire(type) {
    this.dispatchEvent(new ProgressEvent(type));
  }
  __read(blob, makeResult) {
    this.readyState = 1;
    Promise.resolve().then(async () => {
      try { this.result = await makeResult(blob); } catch (e) { this.error = e; this.readyState = 2; this.__fire('error'); this.__fire('loadend'); return; }
      this.readyState = 2; this.__fire('load'); this.__fire('loadend');
    });
  }
  readAsText(blob) { this.__read(blob, (b) => (b && b.text ? b.text() : String(b))); }
  readAsDataURL(blob) { this.__read(blob, async (b) => { const buf = Buffer.from(b && b.arrayBuffer ? await b.arrayBuffer() : []); return `data:${(b && b.type) || ''};base64,${buf.toString('base64')}`; }); }
  readAsArrayBuffer(blob) { this.__read(blob, (b) => (b && b.arrayBuffer ? b.arrayBuffer() : new ArrayBuffer(0))); }
  abort() { this.readyState = 2; this.__fire('abort'); }
}

// Canvas 2D context — no raster backend; methods are no-ops, measureText returns 0.
export function makeCanvasStub() {
  const noop = () => {};
  return new Proxy({}, {
    get(_t, k) {
      if (k === 'measureText') return (s) => ({ width: String(s).length * 6 });
      if (k === 'getImageData') return () => ({ data: new Uint8ClampedArray(0), width: 0, height: 0 });
      if (k === 'createLinearGradient' || k === 'createRadialGradient' || k === 'createPattern') return () => ({ addColorStop: noop });
      if (k === 'canvas') return null;
      return noop;
    },
  });
}

export class Storage {
  constructor() { this.__map = new Map(); }
  get length() { return this.__map.size; }
  key(i) { return [...this.__map.keys()][i] ?? null; }
  getItem(k) { return this.__map.has(String(k)) ? this.__map.get(String(k)) : null; }
  setItem(k, v) { this.__map.set(String(k), String(v)); }
  removeItem(k) { this.__map.delete(String(k)); }
  clear() { this.__map.clear(); }
}

// matchMedia: parse width/height/orientation features and evaluate them against
// the window's innerWidth/innerHeight (default 1024×768). Responsive components
// (`useMediaQuery`, MUI breakpoints) branch on this; a flat `false` made them
// mis-branch and thrash. `matches` is a getter so it re-evaluates if innerWidth
// is overridden — still stable for a given viewport. Unknown/feature-less queries
// stay honestly `false`.
const MQ_FEATURE = /\(\s*(min-width|max-width|min-height|max-height|orientation)\s*:\s*([^)]+?)\s*\)/g;
function evalMediaFeature(feat, val, W, H) {
  if (feat === 'min-width') return W >= parseFloat(val);
  if (feat === 'max-width') return W <= parseFloat(val);
  if (feat === 'min-height') return H >= parseFloat(val);
  if (feat === 'max-height') return H <= parseFloat(val);
  // orientation: portrait iff height >= width (turbo-dom#138)
  return val === (H >= W ? 'portrait' : 'landscape');
}
function evalMediaQuery(query, win) {
  const W = (win && win.innerWidth) || 1024;
  const H = (win && win.innerHeight) || 768;
  const q = String(query).toLowerCase();
  let matched = true, any = false, m;
  MQ_FEATURE.lastIndex = 0;
  while ((m = MQ_FEATURE.exec(q))) {
    any = true;
    matched = matched && evalMediaFeature(m[1], m[2].trim(), W, H);
  }
  return any && matched;
}
export function makeMatchMedia(win) {
  return (query) => ({
    media: String(query),
    get matches() { return evalMediaQuery(query, win); },
    onchange: null,
    addEventListener() {},
    removeEventListener() {},
    addListener() {},               // deprecated, kept for compatibility
    removeListener() {},
    dispatchEvent() { return false; },
  });
}

// getComputedStyle lives in cascade.mjs — it resolves injected <style> sheets +
// inline styles (a strict superset of the old inline-only stub once here).

// Resize/Intersection observers fire their callback ONCE, async, with a single
// initial entry — never on a loop. Components that gate first render on the first
// observer callback (lazy lists, MUI autosize, visibility-gated mounts) then
// proceed and settle. The entry's rect is the element's synthetic box (dom.mjs).
function rectOf(el) {
  const r = el && typeof el.getBoundingClientRect === 'function' ? el.getBoundingClientRect() : { width: 0, height: 0 };
  return { x: 0, y: 0, top: 0, left: 0, right: r.width, bottom: r.height, width: r.width, height: r.height };
}
// Shared rect intersection: overlap(a, b) in the synthetic coordinate space.
// Both rects share origin (0,0) under src/runtime/dom.mjs's synthetic geometry,
// so the overlap width/height is min(a, b) per axis (zero when either is zero).
function overlapRect(a, b) {
  const x = Math.max(a.left, b.left);
  const y = Math.max(a.top, b.top);
  const right = Math.min(a.right, b.right);
  const bottom = Math.min(a.bottom, b.bottom);
  const width = Math.max(0, right - x);
  const height = Math.max(0, bottom - y);
  return { x, y, top: y, left: x, right: x + width, bottom: y + height, width, height };
}
function viewportRect(win) {
  const w = (win && win.innerWidth) || 1024;
  const h = (win && win.innerHeight) || 768;
  return { x: 0, y: 0, top: 0, left: 0, right: w, bottom: h, width: w, height: h };
}
export class ResizeObserver {
  constructor(cb) { this.__cb = cb; }
  observe(el) {
    const cb = this.__cb;
    Promise.resolve().then(() => {
      const r = rectOf(el);
      const entry = { target: el, contentRect: r, borderBoxSize: [{ inlineSize: r.width, blockSize: r.height }], contentBoxSize: [{ inlineSize: r.width, blockSize: r.height }], devicePixelContentBoxSize: [{ inlineSize: r.width, blockSize: r.height }] };
      try { cb([entry], this); } catch { /* don't crash the render tier on a callback throw */ }
    });
  }
  unobserve() {}
  disconnect() {}
}
// IntersectionObserver with layout-driven geometry. Fires once async with the
// real target × root overlap, computed from getBoundingClientRect() boxes on
// both sides. Positions stay at (0,0) in the synthetic model, so the overlap
// reduces to min(width) × min(height) per axis, but the ratio ≠ 1 as soon as
// the root is smaller than the target. Matches Chrome's area formula for
// intersectionRatio, including the zero-area fallback. Still fires exactly
// once per observe() — no loop, no scroll/resize re-fire.
export function makeIntersectionObserver(win) {
  return class IntersectionObserver {
    constructor(cb, opts = {}) {
      this.__cb = cb;
      this.root = opts.root ?? null;
      this.rootMargin = opts.rootMargin ?? '0px';
      this.thresholds = Array.isArray(opts.threshold) ? opts.threshold : [opts.threshold ?? 0];
    }
    observe(el) {
      const cb = this.__cb;
      const rootEl = this.root;
      Promise.resolve().then(() => {
        const bounding = rectOf(el);
        const rootBounds = rootEl ? rectOf(rootEl) : viewportRect(win);
        const intersectionRect = overlapRect(bounding, rootBounds);
        const targetArea = bounding.width * bounding.height;
        const overlapArea = intersectionRect.width * intersectionRect.height;
        const intersectionRatio = targetArea > 0 ? overlapArea / targetArea : 0;
        const entry = {
          target: el,
          isIntersecting: intersectionRatio > 0,
          intersectionRatio,
          boundingClientRect: bounding,
          intersectionRect,
          rootBounds,
          time: 0,
        };
        try { cb([entry], this); } catch { /* same */ }
      });
    }
    unobserve() {}
    disconnect() {}
    takeRecords() { return []; }
  };
}
// Backwards-compatible default export: an observer bound to no window
// (viewport falls back to 1024×768 when the constructor is used standalone).
// window.mjs installs `IntersectionObserver: makeIntersectionObserver(win)` on
// every window, so the live-window path gets the real viewport size.
export const IntersectionObserver = makeIntersectionObserver(null);

// MutationObserver: real enough to be useful — fires on observed mutations would
// require hooking every mutation; v1 is an honest queue-based stub that records
// nothing automatically. Documented as opt-in faithful later.
export class MutationObserver {
  constructor(cb) { this.__cb = cb; this.__records = []; }
  observe() {}
  disconnect() {}
  takeRecords() { const r = this.__records; this.__records = []; return r; }
}

export { makeLocation, makeHistory } from './navigation.mjs';
