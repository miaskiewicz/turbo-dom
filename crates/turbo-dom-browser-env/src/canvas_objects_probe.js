(() => {
  'use strict';
  // Path2D, CanvasGradient and CanvasPattern interface exposure + behaviour
  // (miaskiewicz/turbo-dom: canvas object group). Chrome 158 exposes the three constructors on a
  // default window; CanvasGradient / CanvasPattern are not constructible from script. Key ORDER
  // is not compared here (own names are sorted); key_order.js owns prototype ordering and these
  // interfaces are in the committed Chrome 156 key-order control.
  const run = (f) => { try { const v = f(); return ['ok', v === undefined ? null : v]; } catch (e) { return ['throw', e.name, e.message]; } };
  const ownNames = (o) => Object.getOwnPropertyNames(o).sort();
  const parentTag = (o) => Object.prototype.toString.call(Object.getPrototypeOf(o));
  const wdesc = (name) => {
    const d = Object.getOwnPropertyDescriptor(globalThis, name);
    return d ? { writable: d.writable, enumerable: d.enumerable, configurable: d.configurable } : null;
  };
  const ctx = () => document.createElement('canvas').getContext('2d');
  const out = {};

  // Interface exposure + shape.
  for (const name of ['Path2D', 'CanvasGradient', 'CanvasPattern']) {
    const C = globalThis[name];
    const entry = { type: typeof C, global: wdesc(name) };
    if (typeof C === 'function') {
      entry.length = C.length;
      entry.name = C.name;
      entry.protoNames = ownNames(C.prototype);
      entry.protoParent = parentTag(C.prototype);
      entry.toStringTag = C.prototype[Symbol.toStringTag];
      entry.noNew = run(() => C());
      // Native-function source (F4): Chrome's `function Name() { [native code] }`.
      entry.ctorSource = Function.prototype.toString.call(C);
    }
    out[name] = entry;
  }

  // Path2D construction, instanceof, tag and methods.
  {
    const p = new Path2D();
    out.path2d = {
      instanceof: p instanceof Path2D,
      tag: Object.prototype.toString.call(p),
      ctorName: p.constructor.name,
      fromString: run(() => { new Path2D('M10 10 L20 20 Z'); return 'ok'; }),
      fromBadString: run(() => { new Path2D('not a path'); return 'ok'; }),
      fromNumber: run(() => { new Path2D(5); return 'ok'; }),
      fromPath: run(() => { const a = new Path2D(); a.lineTo(1, 1); new Path2D(a); return 'ok'; }),
      methods: run(() => {
        const q = new Path2D();
        q.moveTo(0, 0); q.lineTo(10, 10); q.bezierCurveTo(1, 2, 3, 4, 5, 6);
        q.quadraticCurveTo(1, 2, 3, 4); q.arc(5, 5, 5, 0, Math.PI); q.arcTo(0, 0, 10, 10, 5);
        q.ellipse(5, 5, 5, 3, 0, 0, Math.PI); q.rect(0, 0, 10, 10); q.roundRect(0, 0, 10, 10, 2);
        q.closePath();
        return 'ok';
      }),
      addPathSelf: run(() => { const a = new Path2D(); a.rect(0, 0, 1, 1); const b = new Path2D(); b.addPath(a); return 'ok'; }),
      addPathNonPath: run(() => new Path2D().addPath({})),
      addPathNoArg: run(() => new Path2D().addPath()),
      moveToNonFinite: run(() => { new Path2D().moveTo(NaN, 0); return 'ok'; }),
      arcNegRadius: run(() => new Path2D().arc(0, 0, -1, 0, 1)),
      arcNoArgs: run(() => new Path2D().arc(0, 0)),
      roundRectLen: Path2D.prototype.roundRect.length,
      arcLen: Path2D.prototype.arc.length,
      // roundRect radii (B6): records radii, Chrome's RangeError on a negative radius or a
      // bad radius count.
      roundRectNoRadius: run(() => { new Path2D().roundRect(0, 0, 10, 10); return 'ok'; }),
      roundRectNumber: run(() => { new Path2D().roundRect(0, 0, 10, 10, 3); return 'ok'; }),
      roundRectArray: run(() => { new Path2D().roundRect(0, 0, 10, 10, [1, 2, 3, 4]); return 'ok'; }),
      roundRectDomPoint: run(() => { new Path2D().roundRect(0, 0, 10, 10, { x: 1, y: 2 }); return 'ok'; }),
      roundRectNegNumber: run(() => new Path2D().roundRect(0, 0, 10, 10, -1)),
      roundRectNegInArray: run(() => new Path2D().roundRect(0, 0, 10, 10, [1, -2])),
      roundRectTooMany: run(() => new Path2D().roundRect(0, 0, 10, 10, [1, 2, 3, 4, 5])),
      // A radius that is a non-finite number (scalar or DOMPointInit member) is an unrestricted
      // double: Chrome keeps it and does not throw (only a negative radius is a RangeError). A
      // missing DOMPointInit member defaults to 0.
      roundRectNaNNumber: run(() => { new Path2D().roundRect(0, 0, 10, 10, NaN); return 'ok'; }),
      roundRectDomPointNaN: run(() => { new Path2D().roundRect(0, 0, 10, 10, { x: NaN, y: 2 }); return 'ok'; }),
      roundRectDomPointMissingMember: run(() => { new Path2D().roundRect(0, 0, 10, 10, { x: 5 }); return 'ok'; }),
      roundRectArrayNaN: run(() => { new Path2D().roundRect(0, 0, 10, 10, [{ x: NaN, y: NaN }]); return 'ok'; }),
    };
  }

  // CanvasGradient from createLinearGradient / createRadialGradient / createConicGradient.
  {
    const c = ctx();
    const g = c.createLinearGradient(0, 0, 100, 100);
    out.gradient = {
      instanceof: g instanceof CanvasGradient,
      tag: Object.prototype.toString.call(g),
      ctorName: g.constructor.name,
      addColorStopLen: CanvasGradient.prototype.addColorStop.length,
      addOk: run(() => g.addColorStop(0, 'red')),
      addOkHex: run(() => g.addColorStop(1, '#00ff00')),
      addOffsetLow: run(() => g.addColorStop(-0.1, 'red')),
      addOffsetHigh: run(() => g.addColorStop(1.1, 'red')),
      addOffsetNaN: run(() => g.addColorStop(NaN, 'red')),
      addOffsetInf: run(() => g.addColorStop(Infinity, 'red')),
      addBadColor: run(() => g.addColorStop(0.5, 'notacolor')),
      addNoArgs: run(() => g.addColorStop(0)),
    };
    out.gradientCtors = {
      linearNonFinite: run(() => { c.createLinearGradient(NaN, 0, 1, 1); return 'ok'; }),
      linearFewArgs: run(() => c.createLinearGradient(0, 0, 1)),
      radial: run(() => { c.createRadialGradient(0, 0, 5, 0, 0, 10); return 'ok'; }),
      radialNegR: run(() => c.createRadialGradient(0, 0, -5, 0, 0, 10)),
      radialNonFinite: run(() => { c.createRadialGradient(0, 0, 5, 0, 0, NaN); return 'ok'; }),
      radialFewArgs: run(() => c.createRadialGradient(0, 0, 5, 0, 0)),
      conic: run(() => { c.createConicGradient(0, 50, 50); return 'ok'; }),
      conicNonFinite: run(() => { c.createConicGradient(Infinity, 0, 0); return 'ok'; }),
      conicFewArgs: run(() => c.createConicGradient(0, 0)),
    };
  }

  // CanvasPattern from createPattern.
  {
    const c = ctx();
    const img = document.createElement('canvas');
    img.width = 10; img.height = 10;
    const p = c.createPattern(img, 'repeat');
    out.pattern = {
      instanceof: p instanceof CanvasPattern,
      tag: Object.prototype.toString.call(p),
      ctorName: p && p.constructor.name,
      setTransformLen: CanvasPattern.prototype.setTransform.length,
      repeatX: run(() => { c.createPattern(img, 'repeat-x'); return 'ok'; }),
      repeatY: run(() => { c.createPattern(img, 'repeat-y'); return 'ok'; }),
      noRepeat: run(() => { c.createPattern(img, 'no-repeat'); return 'ok'; }),
      emptyRep: run(() => { c.createPattern(img, ''); return 'ok'; }),
      nullRep: run(() => { c.createPattern(img, null); return 'ok'; }),
      undefinedRep: run(() => { c.createPattern(img, undefined); return 'ok'; }),
      badRep: run(() => c.createPattern(img, 'bogus')),
      nullImage: run(() => c.createPattern(null, 'repeat')),
      setTransformOk: run(() => { p.setTransform(); return 'ok'; }),
      setTransformObj: run(() => { p.setTransform({ a: 1, b: 0, c: 0, d: 1, e: 0, f: 0 }); return 'ok'; }),
    };
  }

  // ctx.fill / stroke / clip accept a Path2D; fill accepts a fill-rule; a gradient fillStyle sticks.
  {
    const c = ctx();
    const p = new Path2D();
    p.rect(0, 0, 10, 10);
    out.ctxPath = {
      fillPath: run(() => { c.fill(p); return 'ok'; }),
      fillPathRule: run(() => { c.fill(p, 'evenodd'); return 'ok'; }),
      fillRule: run(() => { c.fill('nonzero'); return 'ok'; }),
      fillNoArg: run(() => { c.fill(); return 'ok'; }),
      fillBadRule: run(() => c.fill('bogus')),
      strokePath: run(() => { c.stroke(p); return 'ok'; }),
      clipPath: run(() => { c.clip(p); return 'ok'; }),
      clipPathRule: run(() => { c.clip(p, 'evenodd'); return 'ok'; }),
      gradientFillStyleType: run(() => { c.fillStyle = c.createLinearGradient(0, 0, 1, 1); return c.fillStyle instanceof CanvasGradient; }),
      patternFillStyleType: run(() => {
        const img = document.createElement('canvas'); img.width = 4; img.height = 4;
        c.fillStyle = c.createPattern(img, 'repeat');
        return c.fillStyle instanceof CanvasPattern;
      }),
    };
  }

  return out;
})()
