// Web Animations: Element.animate/getAnimations, DocumentOrShadowRoot.getAnimations,
// document.timeline and the Animation, KeyframeEffect, AnimationEffect, AnimationTimeline,
// DocumentTimeline and AnimationPlaybackEvent interfaces over one timing model
// (https://drafts.csswg.org/web-animations-1/). Document timelines read the embedding's
// rendering-frame clock through a trusted host (ns.installAnimationHost): each frame runs
// "update animations and send events" before the animation-frame callbacks and commits
// pending animations after them. Keyframe effects compose into the computed-style
// snapshot (ns.animatedStyle). Declarative CSS animations and transitions are CSSAnimation /
// CSSTransition objects on the same model, created as elements resolve their style.
(function () {
  'use strict';
  const Native = globalThis.__animationsNative; delete globalThis.__animationsNative;
  const g = globalThis, ns = __tsNs, make = ns.makeNativeFunction;
  ns.visibilityFlatPath = element => Native('renderingPath', element);
  ns.visibilityFlatPathCurrent = (element, path) => Native('renderingPathCurrent', element, path);
  ns.admitEffectTransform=text=>Native('value','transform',text);
  const apply = Reflect.apply, construct = Reflect.construct, define = Object.defineProperty, create = Object.create;
  const ownKeys = Reflect.ownKeys, getOwnDescriptor = Object.getOwnPropertyDescriptor, setPrototype = Object.setPrototypeOf, getPrototype = Object.getPrototypeOf, sameValue = Object.is;
  const ErrorType = TypeError, RangeErrorType = RangeError, Exception = __tsNs.DOMException, PromiseType = Promise, promiseThen = Promise.prototype.then;
  const EventType = g.Event, TargetType = g.EventTarget;
  const listen = g.EventTarget.prototype.addEventListener, unlisten = g.EventTarget.prototype.removeEventListener;
  const floor = Math.floor, round = Math.round, abs = Math.abs, min = Math.min, max = Math.max, sqrt = Math.sqrt;
  const sin = Math.sin, cos = Math.cos, tan = Math.tan, atan2 = Math.atan2, acos = Math.acos, PI = Math.PI;
  const isFinite = Number.isFinite, iteratorSymbol = Symbol.iterator;
  const realmDocument = g.document;
  let trackTargetOwners = Native('targetTracking');
  const nodeTypeGetter = ns.domAccessor('nodeType', false, 'Node'), connectedGetter = ns.domAccessor('isConnected', false, 'Node');
  const ownerGetter = ns.domAccessor('ownerDocument', false, 'Node'), parentGetter = ns.domAccessor('parentElement', false, 'Node');
  const shadowMode = g.ShadowRoot && getOwnDescriptor(g.ShadowRoot.prototype, 'mode');
  const rootOf = g.Node.prototype.getRootNode, containsNode = g.Node.prototype.contains;
  const computedStyle = g.getComputedStyle;
  const store = () => { const map = new WeakMap(), get = WeakMap.prototype.get, set = WeakMap.prototype.set, has = WeakMap.prototype.has; return { get: key => apply(get, map, [key]), set: (key, value) => apply(set, map, [key, value]), has: key => apply(has, map, [key]) }; };
  const animations = store(), effects = store(), timelines = store(), events = store(), targets = store(), documentTimelines = store();
  const SetType = Set, setAdd = Set.prototype.add, setDelete = Set.prototype.delete, setValues = Set.prototype.values;
  const MapType = Map, mapGet = Map.prototype.get, mapSet = Map.prototype.set;
  const WeakSetType = WeakSet, weakSetAdd = WeakSet.prototype.add, weakSetHas = WeakSet.prototype.has;
  const live = new SetType();
  // Set iteration through the captured %SetIteratorPrototype%.next: for-of would look up the
  // page-replaceable %IteratorPrototype%[@@iterator] (turbo-dom#199).
  const setIteratorNext = Object.getPrototypeOf(apply(setValues, new SetType(), [])).next;
  const list = () => { const out = [], it = apply(setValues, live, []); for (let step = apply(setIteratorNext, it, []); !step.done; step = apply(setIteratorNext, it, [])) define(out, out.length, { __proto__: null, value: step.value, writable: true, enumerable: true, configurable: true }); return out; };
  const intrinsic = ns.intrinsics, toPrecision = Number.prototype.toPrecision;
  const push = (array, value) => { intrinsic.push(array, value); return array; };
  const contains = (array, value) => { for (let index = 0; index < array.length; index++) if (array[index] === value) return true; return false; };
  const sortBy = (array, key) => { for (let i = 1; i < array.length; i++) { const item = array[i], k = key(item); let j = i - 1; while (j >= 0 && key(array[j]) > k) { array[j + 1] = array[j]; j--; } array[j + 1] = item; } return array; };

  // ---- conversions and Chrome's binding messages ------------------------------------------
  const string = value => `${value}`;
  const nodeType = value => { if (value === null || (typeof value !== 'object' && typeof value !== 'function')) return 0; try { return apply(nodeTypeGetter, value, []); } catch (error) { return 0; } };
  const isElement = value => nodeType(value) === 1;
  const objectLike = value => value !== null && (typeof value === 'object' || typeof value === 'function');
  const illegal = () => new ErrorType('Illegal invocation');
  const constructing = name => `Failed to construct '${name}': `;
  const executing = (operation, name) => `Failed to execute '${operation}' on '${name}': `;
  const setting = (property, name) => `Failed to set the '${property}' property on '${name}': `;
  const invalidState = (prefix, message) => new Exception(prefix + message, 'InvalidStateError');
  const finite = (value, prefix) => { const number = +value; if (!isFinite(number)) throw new ErrorType(prefix + 'The provided double value is non-finite.'); return number; };
  const member = (prefix, name, dictionary) => `${prefix}Failed to read the '${name}' property from '${dictionary}': `;
  const enumeration = (value, allowed, prefix, name, dictionary, type) => {
    const text = string(value);
    for (let i = 0; i < allowed.length; i++) if (allowed[i] === text) return text;
    throw new ErrorType(`${member(prefix, name, dictionary)}The provided value '${text}' is not a valid enum value of type ${type}.`);
  };
  const dictionary = (value, prefix, type) => {
    if (value === undefined || value === null) return null;
    if (!objectLike(value)) throw new ErrorType(`${prefix}The provided value is not of type '${type}'.`);
    return value;
  };
  const tick = apply(PromiseType.resolve, PromiseType, []);
  // A private promise: an own undefined `constructor` keeps `then` off the page-replaceable Promise[@@species] (turbo-dom#199).
  define(tick, 'constructor', { value: undefined });
  const microtask = callback => { apply(promiseThen, tick, [callback]); };
  // Marks the promise handled natively: `then` would read the page-replaceable Promise[@@species].
  const handled = promise => { Native('handled', promise); };
  const abort = () => new Exception('The user aborted a request.', 'AbortError');

  // Number serialization at six significant digits (Blink's String::Number for CSS values).
  function format(value) {
    if (value === 0 || !isFinite(value)) return value === 0 ? '0' : string(value);
    let text = apply(toPrecision, value, [6]), exponent = '';
    const e = intrinsic.indexOf(text, 'e');
    if (e >= 0) { exponent = intrinsic.slice(text, e); text = intrinsic.slice(text, 0, e); }
    if (intrinsic.indexOf(text, '.') >= 0) { while (text[text.length - 1] === '0') text = intrinsic.slice(text, 0, -1); if (text[text.length - 1] === '.') text = intrinsic.slice(text, 0, -1); }
    text += exponent;
    return text === '-0' ? '0' : text;
  }

  // ---- easing functions (CSS Easing 2) ------------------------------------------------------
  const NUMBER = /^[+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?$/i;
  const PRESETS = { __proto__: null, ease: [0.25, 0.1, 0.25, 1], 'ease-in': [0.42, 0, 1, 1], 'ease-out': [0, 0, 0.58, 1], 'ease-in-out': [0.42, 0, 0.58, 1] };
  const linearEasing = { text: 'linear', evaluate: x => x };
  // gfx::CubicBezier, reproduced step for step so solved progress matches Chrome's values.
  function bezier(x1, y1, x2, y2) {
    const cx = 3 * x1, bx = 3 * (x2 - x1) - cx, ax = 1 - cx - bx, cy = 3 * y1, by = 3 * (y2 - y1) - cy, ay = 1 - cy - by;
    const sampleX = t => ((ax * t + bx) * t + cx) * t, sampleY = t => ((ay * t + by) * t + cy) * t, slope = t => (3 * ax * t + 2 * bx) * t + cx;
    const samples = []; for (let i = 0; i < 11; i++) push(samples, sampleX(i * 0.1));
    let start, end;
    if (x1 > 0) start = y1 / x1; else if (!y1 && x2 > 0) start = y2 / x2; else if (!y1 && !y2) start = 1; else start = 0;
    if (x2 < 1) end = (y2 - 1) / (x2 - 1); else if (y2 === 1 && x1 < 1) end = (y1 - 1) / (x1 - 1); else if (y2 === 1 && y1 === 1) end = 1; else end = 0;
    const epsilon = 1e-7;
    const solve = x => {
      let t0 = 0, t1 = 0, t2 = x, x2v = 0, d2, i;
      for (i = 1; i < 11; i++) if (x <= samples[i]) { t1 = 0.1 * i; t0 = t1 - 0.1; t2 = t0 + (t1 - t0) * (x - samples[i - 1]) / (samples[i] - samples[i - 1]); break; }
      for (i = 0; i < 4; i++) { x2v = sampleX(t2) - x; if (abs(x2v) < epsilon) return t2; d2 = slope(t2); if (abs(d2) < epsilon) break; t2 -= x2v / d2; }
      if (abs(x2v) < epsilon) return t2;
      while (t0 < t1) { x2v = sampleX(t2); if (abs(x2v - x) < epsilon) return t2; if (x > x2v) t0 = t2; else t1 = t2; t2 = (t1 + t0) * 0.5; }
      return t2;
    };
    return x => x < 0 ? start * x : x > 1 ? 1 + end * (x - 1) : sampleY(solve(x));
  }
  function steps(count, position) {
    const jumps = position === 'jump-none' ? count - 1 : position === 'jump-both' ? count + 1 : count;
    const startOffset = position === 'start' || position === 'jump-start' || position === 'jump-both' ? 1 : 0;
    return (x, before) => {
      let step = floor(x * count) + startOffset;
      if (before && x * count - floor(x * count) === 0) step -= 1;
      if (x >= 0 && step < 0) step = 0;
      if (x <= 1 && step > jumps) step = jumps;
      return step / jumps;
    };
  }
  // One linear() stop: an output and up to two input percentages; null if invalid.
  function linearStopToken(token, isLast, state) {
    const isNumber = intrinsic.test(NUMBER, token);
    if (isNumber && state.output === null && (!state.inputs.length || isLast)) { state.output = +token; return true; }
    if (intrinsic.test(/%$/, token) && intrinsic.test(NUMBER, intrinsic.slice(token, 0, -1))) { push(state.inputs, +intrinsic.slice(token, 0, -1) / 100); return true; }
    return false;
  }
  function linearStop(part) {
    const tokens = intrinsic.split(intrinsic.trim(part), /\s+/);
    const state = { output: null, inputs: [] };
    for (let j = 0; j < tokens.length; j++) if (!linearStopToken(tokens[j], j === tokens.length - 1, state)) return null;
    if (state.output === null || state.inputs.length > 2) return null;
    return { output: state.output, inputs: state.inputs };
  }
  // The first and last inputs default to 0 and the largest input (at least 1), inputs never
  // decrease, and runs of missing inputs spread evenly between their neighbours.
  function fillLinearInputs(points) {
    if (points[0].input === null) points[0].input = 0;
    if (points[points.length - 1].input === null) points[points.length - 1].input = max(1, ...points.map(point => point.input === null ? -Infinity : point.input));
    let largest = -Infinity;
    for (let i = 0; i < points.length; i++) if (points[i].input !== null) { if (points[i].input < largest) points[i].input = largest; largest = points[i].input; }
    for (let i = 1; i < points.length; i++) if (points[i].input === null) {
      let j = i; while (points[j].input === null) j++;
      const from = points[i - 1].input, to = points[j].input, span = j - i + 1;
      for (let k = i; k < j; k++) points[k].input = from + (to - from) * (k - i + 1) / span;
      i = j;
    }
  }
  function linearPoints(body) {
    const parts = intrinsic.split(body, ','), points = [];
    for (let i = 0; i < parts.length; i++) {
      const stop = linearStop(parts[i]);
      if (!stop) return null;
      const { output, inputs } = stop;
      if (!inputs.length) push(points, { output, input: null });
      for (let k = 0; k < inputs.length; k++) push(points, { output, input: inputs[k] });
    }
    if (points.length < 2) return null;
    fillLinearInputs(points);
    return points;
  }
  function cubicBezierEasing(body) {
    const values = intrinsic.map(intrinsic.split(body, ','), part => intrinsic.trim(part));
    if (values.length !== 4 || !intrinsic.every(values, value => intrinsic.test(NUMBER, value))) return null;
    const x1 = +values[0], y1 = +values[1], x2 = +values[2], y2 = +values[3];
    if (x1 < 0 || x1 > 1 || x2 < 0 || x2 > 1) return null;
    return { text: `cubic-bezier(${format(x1)}, ${format(y1)}, ${format(x2)}, ${format(y2)})`, evaluate: bezier(x1, y1, x2, y2) };
  }
  function stepsEasing(body) {
    const values = intrinsic.map(intrinsic.split(body, ','), part => intrinsic.trim(part));
    if (values.length > 2 || !intrinsic.test(/^\+?\d+$/, values[0])) return null;
    const count = +values[0], position = values.length === 2 ? intrinsic.toLowerCase(values[1]) : 'end';
    if (!intrinsic.test(/^(start|end|jump-start|jump-end|jump-none|jump-both)$/, position)) return null;
    if (count < 1 || (position === 'jump-none' && count < 2)) return null;
    const shown = position === 'end' || position === 'jump-end' ? `steps(${count})` : `steps(${count}, ${position})`;
    return { text: shown, evaluate: steps(count, position) };
  }
  function linearFunctionEasing(body) {
    const points = linearPoints(body);
    if (!points) return null;
    const shown = 'linear(' + intrinsic.join(intrinsic.map(points, point => `${format(point.output)} ${format(point.input * 100)}%`), ', ') + ')';
    return { text: shown, evaluate: x => {
      let a = 0;
      for (let i = 0; i < points.length; i++) if (points[i].input <= x) a = i;
      if (a === points.length - 1) a--;
      const from = points[a], to = points[a + 1];
      if (from.input === to.input) return to.output;
      return from.output + (x - from.input) / (to.input - from.input) * (to.output - from.output);
    } };
  }
  function parseEasing(source) {
    const text = intrinsic.trim(string(source)), lower = intrinsic.toLowerCase(text);
    if (lower === 'linear') return linearEasing;
    if (PRESETS[lower]) { const p = PRESETS[lower], evaluate = bezier(p[0], p[1], p[2], p[3]); return { text: lower, evaluate }; }
    if (lower === 'step-start') return { text: 'steps(1, start)', evaluate: steps(1, 'start') };
    if (lower === 'step-end') return { text: 'steps(1)', evaluate: steps(1, 'end') };
    let match = intrinsic.exec(/^cubic-bezier\(([^()]*)\)$/i, text);
    if (match) return cubicBezierEasing(match[1]);
    match = intrinsic.exec(/^steps\(([^()]*)\)$/i, text);
    if (match) return stepsEasing(match[1]);
    match = intrinsic.exec(/^linear\(([^()]*)\)$/i, text);
    if (match) return linearFunctionEasing(match[1]);
    return null;
  }
  const easing = (value, prefix) => { const parsed = parseEasing(value); if (!parsed) throw new ErrorType(`${prefix}'${string(value)}' is not a valid value for easing`); return parsed; };

  // ---- computed value model: numbers, lengths, colors, transforms, discrete ---------------
  const UNIT_NUMBERS = { __proto__: null, opacity: 1, 'fill-opacity': 1, 'stroke-opacity': 1, 'flood-opacity': 1, 'stop-opacity': 1 };
  const INTEGERS = { __proto__: null, 'z-index': 1, order: 1, orphans: 1, widows: 1, 'column-count': 1 };
  const NUMBERS = { __proto__: null, 'flex-grow': 1, 'flex-shrink': 1, 'font-weight': 1, 'line-height': 1, 'stroke-miterlimit': 1 };
  const COLORS = { __proto__: null, color: 1, 'background-color': 1, 'border-top-color': 1, 'border-right-color': 1, 'border-bottom-color': 1, 'border-left-color': 1, 'outline-color': 1, 'text-decoration-color': 1, 'column-rule-color': 1, 'caret-color': 1, 'accent-color': 1, fill: 1, stroke: 1, 'flood-color': 1, 'lighting-color': 1, 'stop-color': 1, 'text-emphasis-color': 1 };
  ns.isEffectColor=property=>!!COLORS[property];
  ns.admitEffectColor=(property,text)=>COLORS[property]?Native('value',property,text):null;
  const INHERITED = { __proto__: null, color: 1, visibility: 1, 'line-height': 1, 'font-weight': 1, 'letter-spacing': 1, 'word-spacing': 1, 'text-indent': 1, 'caret-color': 1, 'accent-color': 1, fill: 1, stroke: 1, 'fill-opacity': 1, 'stroke-opacity': 1, orphans: 1, widows: 1, cursor: 1, 'pointer-events': 1 };
  const INITIAL = { __proto__: null, rotate: 'none', scale: 'none', translate: 'none', filter: 'none', opacity: '1', 'fill-opacity': '1', 'stroke-opacity': '1', 'flood-opacity': '1', 'stop-opacity': '1', transform: 'none', color: 'rgb(0, 0, 0)', 'background-color': 'rgba(0, 0, 0, 0)', 'z-index': 'auto', visibility: 'visible', display: 'inline', 'flex-grow': '0', 'flex-shrink': '1', 'font-weight': '400', 'line-height': 'normal', 'letter-spacing': 'normal', 'word-spacing': '0px', 'text-indent': '0px', width: 'auto', height: 'auto', top: 'auto', right: 'auto', bottom: 'auto', left: 'auto', 'outline-color': 'currentcolor', 'text-decoration-color': 'currentcolor', 'column-rule-color': 'currentcolor', 'caret-color': 'auto', 'accent-color': 'auto' };
  const lengthProperty = name => intrinsic.test(/(width|height|margin|padding|gap|radius|letter-spacing|word-spacing|text-indent)/, name) || intrinsic.test(/size$/, name) || intrinsic.test(/^inset/, name) || intrinsic.test(/^(top|right|bottom|left|flex-basis|outline-offset|column-width|column-gap|stroke-dashoffset)$/, name);
  const initialValue = name => INITIAL[name] !== undefined ? INITIAL[name] : intrinsic.test(/^border-(top|right|bottom|left)-color$/, name) ? 'currentcolor' : intrinsic.test(/^(margin|padding)-/, name) ? '0px' : intrinsic.test(/-radius$/, name) ? '0px' : '';

  const LENGTH = /^([+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?)([a-z%]*)$/i;
  // Multiplier onto px for each absolute-length unit (null = unit must be handled specially).
  const LENGTH_PX_FACTORS = { __proto__: null, px: 1, rem: 16, in: 96, cm: 96 / 2.54, mm: 96 / 25.4, pt: 4 / 3, pc: 16 };
  function parseNumber(text) { return intrinsic.test(NUMBER, text) ? +text : null; }
  function parseLength(text, context) {
    const match = intrinsic.exec(LENGTH, text);
    if (!match) return null;
    const value = +match[1], unit = intrinsic.toLowerCase(match[2]);
    if (context.absoluteOnly && (unit === 'em' || unit === 'rem')) return null;
    if (unit === '') return value === 0 ? { kind: 'length', value: 0, unit: 'px' } : null;
    if (unit === 'em') return { kind: 'length', value: value * context.fontSize, unit: 'px' };
    if (unit === '%') return { kind: 'length', value, unit: '%' };
    const factor = LENGTH_PX_FACTORS[unit];
    return factor === undefined ? null : { kind: 'length', value: value * factor, unit: 'px' };
  }
  function propertyLengthValue(property, text, context) {
    const length = parseLength(text, context);
    if (length) return length;
    const mixed = ns.animationLengthPercentage(text);
    if (mixed) return { kind: 'length-percentage', px: mixed.px, percent: mixed.percent };
    if (property === 'stroke-dashoffset') {
      const value = parseNumber(text);
      if (value !== null) return { kind: 'length', value, unit: 'px' };
    }
    return { kind: 'discrete', text };
  }
  function lengthPercentageValue(value) {
    if (value.kind === 'length-percentage') return value;
    if (value.kind !== 'length') return null;
    return { kind: 'length-percentage', px: value.unit === 'px' ? value.value : 0, percent: value.unit === '%' ? value.value : 0 };
  }
  function mixLengthPercentage(from, to, progress) {
    return { kind: 'length-percentage', px: from.px + (to.px - from.px) * progress, percent: from.percent + (to.percent - from.percent) * progress };
  }
  function serializeLengthPercentage(value) {
    if (!value.percent) return format(value.px) + 'px';
    if (!value.px) return format(value.percent) + '%';
    return `calc(${format(value.percent)}% ${value.px < 0 ? '-' : '+'} ${format(abs(value.px))}px)`;
  }
  function lengthListValue(text, context) {
    if (!text || intrinsic.test(/(^\s*,|,\s*,|,\s*$)/, text)) return { kind: 'discrete', text };
    const tokens = intrinsic.split(text, /[\s,]+/), values = [];
    for (let i = 0; i < tokens.length; i++) {
      const value = propertyLengthValue('stroke-dashoffset', tokens[i], context);
      if (value.kind !== 'length' || !isFinite(value.value) || value.value < 0) return { kind: 'discrete', text };
      push(values, value);
    }
    return { kind: 'length-list', values, sourceUnits: text.length };
  }
  function lengthListRepeatCount(left, right) {
    let a = left.values.length, b = right.values.length;
    const sourceUnits = left.sourceUnits + right.sourceUnits;
    while (b) { const rest = a % b; a = b; b = rest; }
    const factor = left.values.length / a;
    // Repetition may otherwise expand coprime lists quadratically. Bound new work
    // by the two original sources before multiplying or allocating the result.
    return factor <= floor(sourceUnits / right.values.length) ? factor * right.values.length : null;
  }
  function lengthListsCompatible(left, right, count) {
    for (let i = 0; i < count; i++)
      if (left.values[i % left.values.length].unit !== right.values[i % right.values.length].unit) return false;
    return true;
  }
  function interpolateLengthList(from, to, progress) {
    const count = lengthListRepeatCount(from, to);
    if (count === null) throw new RangeErrorType('Repeatable animation list exceeds its source-derived work budget');
    if (!lengthListsCompatible(from, to, count)) throw new Exception('Mixed-unit animation lists are unsupported', 'NotSupportedError');
    const values = [];
    for (let i = 0; i < count; i++) {
      const left = from.values[i % from.values.length], right = to.values[i % to.values.length];
      push(values, { kind: 'length', value: max(0, left.value + (right.value - left.value) * progress), unit: left.unit });
    }
    return { kind: 'length-list', values, sourceUnits: from.sourceUnits + to.sourceUnits };
  }
  // Colors in sRGB with straight alpha: hex, rgb()/hsl()/hwb() and named keywords.
  function hsl(h, s, l) {
    const f = n => { const k = (n + h / 30) % 12, a = s * min(l, 1 - l); return l - a * max(-1, min(k - 3, 9 - k, 1)); };
    return [f(0) * 255, f(8) * 255, f(4) * 255];
  }
  function hue(token) {
    const match = intrinsic.exec(/^([+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?)(deg|rad|grad|turn)?$/i, token);
    if (!match) return null;
    const value = +match[1], unit = intrinsic.toLowerCase((match[2] || 'deg'));
    const degrees = unit === 'rad' ? value * 180 / PI : unit === 'grad' ? value * 0.9 : unit === 'turn' ? value * 360 : value;
    return ((degrees % 360) + 360) % 360;
  }
  function channel(token, scale) {
    if (intrinsic.test(/%$/, token)) { const number = parseNumber(intrinsic.slice(token, 0, -1)); return number === null ? null : number / 100 * scale; }
    return parseNumber(token);
  }
  function hexColor(hex) {
    if (hex.length === 3 || hex.length === 4) hex = intrinsic.replace(hex, /./g, digit => digit + digit);
    if (hex.length !== 6 && hex.length !== 8) return null;
    const byte = i => parseInt(intrinsic.slice(hex, i, i + 2), 16);
    return { kind: 'color', r: byte(0), g: byte(2), b: byte(4), a: hex.length === 8 ? byte(6) / 255 : 1 };
  }
  // A color function's three channels and alpha text (legacy commas or "a b c / alpha").
  function colorArguments(body) {
    let alpha = '1', parts;
    if (intrinsic.indexOf(body, ',') >= 0) { parts = intrinsic.map(intrinsic.split(body, ','), part => intrinsic.trim(part)); if (parts.length === 4) { alpha = parts[3]; parts.length = 3; } }
    else { const slash = intrinsic.split(body, '/'); if (slash.length > 2) return null; if (slash.length === 2) alpha = intrinsic.trim(slash[1]); parts = intrinsic.split(intrinsic.trim(slash[0]), /\s+/); }
    if (parts.length !== 3) return null;
    return { parts, alpha };
  }
  // hsl()/hwb() channels in sRGB; null if invalid (legacy hsl needs a percentage saturation).
  function hueChannels(name, parts, body) {
    const h = hue(parts[0]), x = channel(parts[1], 1), y = channel(parts[2], 1);
    if (h === null || x === null || y === null || !intrinsic.test(/%$/, parts[1]) && name !== 'hwb' && intrinsic.indexOf(body, ',') >= 0) return null;
    if (name !== 'hwb') return hsl(h, min(max(x, 0), 1), min(max(y, 0), 1));
    const white = x, black = y;
    if (white + black >= 1) { const gray = white / (white + black) * 255; return [gray, gray, gray]; }
    return intrinsic.map(hsl(h, 1, 0.5), value => value / 255 * (1 - white - black) * 255 + white * 255);
  }
  function functionColor(name, body) {
    const args = colorArguments(body);
    if (!args) return null;
    const parts = args.parts;
    const a = channel(args.alpha, 1);
    if (a === null) return null;
    let rgb;
    if (name[0] === 'r') { rgb = intrinsic.map(parts, part => channel(part, 255)); if (intrinsic.some(rgb, value => value === null)) return null; }
    else { rgb = hueChannels(name, parts, body); if (!rgb) return null; }
    const clamp = value => min(max(value, 0), 255);
    return { kind: 'color', r: clamp(rgb[0]), g: clamp(rgb[1]), b: clamp(rgb[2]), a: min(max(a, 0), 1) };
  }
  function parseColor(text, context) {
    const lower = intrinsic.toLowerCase(intrinsic.trim(text));
    if (lower === 'currentcolor') return context.currentColor();
    if (lower === 'transparent') return { kind: 'color', r: 0, g: 0, b: 0, a: 0 };
    let match = intrinsic.exec(/^#([0-9a-f]{3,8})$/, lower);
    if (match) return hexColor(match[1]);
    match = intrinsic.exec(/^(rgba?|hsla?|hwb)\((.*)\)$/, lower);
    if (match) return functionColor(match[1], intrinsic.trim(match[2]));
    if (intrinsic.test(/^[a-z]+$/, lower)) { const named = Native('named', lower); return named ? parseColor(named, context) : null; }
    return null;
  }
  // CSS Color 4 legacy serialization: 8-bit channels, alpha at the shortest of two or three
  // decimals that round-trips the 8-bit alpha.
  function serializeAlpha(alpha) {
    const byte = round(alpha * 255), two = round(byte / 255 * 100) / 100;
    return format(round(two * 255) === byte ? two : round(byte / 255 * 1000) / 1000);
  }
  function serializeColor(color) {
    const r = round(color.r), gg = round(color.g), b = round(color.b);
    return color.a >= 1 ? `rgb(${r}, ${gg}, ${b})` : `rgba(${r}, ${gg}, ${b}, ${serializeAlpha(color.a)})`;
  }
  // Keyframe values keep named colors; other color syntaxes serialize as rgb()/rgba().
  function specifiedColor(text) {
    const lower = intrinsic.toLowerCase(text);
    if (intrinsic.test(/^[a-z]+$/, lower)) return lower;
    const color = parseColor(text, { currentColor: () => null });
    return color ? serializeColor(color) : text;
  }

  // Transform lists: each function normalized to a primitive with numeric arguments.
  function angle(token) {
    const match = intrinsic.exec(/^([+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?)(deg|rad|grad|turn)?$/i, token);
    if (!match || (!match[2] && +match[1] !== 0)) return null;
    const value = +match[1], unit = intrinsic.toLowerCase((match[2] || 'deg'));
    return unit === 'rad' ? value : unit === 'grad' ? value * PI / 200 : unit === 'turn' ? value * 2 * PI : value * PI / 180;
  }
  function transformLength(token) { const length = parseLength(token, { fontSize: NaN, absoluteOnly: true }); return length && length.unit === 'px' ? length.value : null; }
  function transformCoordinate(token) {
    const value = propertyLengthValue('width', token, { fontSize: NaN, absoluteOnly: true });
    const coordinate = lengthPercentageValue(value);
    return coordinate && isFinite(coordinate.px) && isFinite(coordinate.percent) ? coordinate : null;
  }
  function scaleValue(token) { if (intrinsic.test(/%$/, token)) { const number = parseNumber(intrinsic.slice(token, 0, -1)); return number === null ? null : number / 100; } return parseNumber(token); }
  function parseTransform(text) {
    const lower = intrinsic.trim(text);
    if (intrinsic.test(/^none$/i, lower)) return { kind: 'transform', list: [] };
    const list = [], pattern = /\s*([a-zA-Z0-9]+)\(([^()]*)\)\s*/y;
    let index = 0;
    while (index < lower.length) {
      pattern.lastIndex = index;
      const match = intrinsic.exec(pattern, lower);
      if (!match) return null;
      index = pattern.lastIndex;
      const name = intrinsic.toLowerCase(match[1]), args = intrinsic.map(intrinsic.split(match[2], ','), part => intrinsic.trim(part));
      const fn = transformFunction(name, args);
      if (!fn) return null;
      push(list, fn);
    }
    return list.length ? { kind: 'transform', list } : null;
  }
  const argCount = (args, a, b) => args.length >= a && args.length <= b;
  const transformLengths = values => { const out = intrinsic.map(values, transformCoordinate); return intrinsic.some(out, value => value === null) ? null : out; };
  function translatePrimitive(values, three) {
    const coordinates = intrinsic.map(values, value => typeof value === 'number' ? { px: value, percent: 0 } : value);
    if (coordinates[2].percent) return null;
    const fn = { type: 'translate', v: intrinsic.map(coordinates, value => value.px), three };
    if (intrinsic.some(coordinates, value => value.percent !== 0)) fn.percent = intrinsic.map(coordinates, value => value.percent);
    return fn;
  }
  // translate*() primitives from their resolved lengths.
  const translateXY = v => translatePrimitive([v[0], v.length > 1 ? v[1] : 0, 0], false);
  const translateX = v => translatePrimitive([v[0], 0, 0], false);
  const translateY = v => translatePrimitive([0, v[0], 0], false);
  const translateZ = v => translatePrimitive([0, 0, v[0]], true);
  const translate3d = v => translatePrimitive(v, true);
  const lengthFunction = (a, b, build) => args => { let values; if (!argCount(args, a, b) || !(values = transformLengths(args))) return null; return build(values); };
  const scaleFunction = (a, b, build) => args => {
    const values = intrinsic.map(args, scaleValue); if (intrinsic.some(values, value => value === null)) return null;
    return argCount(args, a, b) ? build(values) : null;
  };
  const angleFunction = build => args => { const a = argCount(args, 1, 1) ? angle(args[0]) : null; return a === null ? null : build(a); };
  function absoluteTranslateZ(args){if(args.length!==1)return null;const z=transformLength(args[0]);return z===null?null:translateZ([z]);}
  function absoluteTranslate3d(args){
    if(args.length!==3)return null;
    const x=transformCoordinate(args[0]),y=transformCoordinate(args[1]),z=transformLength(args[2]);
    return x&&y&&z!==null?translate3d([x,y,z]):null;
  }
  const rotateZ = angleFunction(a => ({ type: 'rotate', v: [0, 0, 1, a] }));
  const TRANSFORM_FUNCTIONS = { __proto__: null,
    translate: lengthFunction(1, 2, translateXY), translatex: lengthFunction(1, 1, translateX), translatey: lengthFunction(1, 1, translateY),
    translatez: absoluteTranslateZ, translate3d: absoluteTranslate3d,
    scale: scaleFunction(1, 2, values => ({ type: 'scale', v: [values[0], values.length > 1 ? values[1] : values[0], 1] })),
    scalex: scaleFunction(1, 1, values => ({ type: 'scale', v: [values[0], 1, 1] })),
    scaley: scaleFunction(1, 1, values => ({ type: 'scale', v: [1, values[0], 1] })),
    scalez: scaleFunction(1, 1, values => ({ type: 'scale', v: [1, 1, values[0]], three: true })),
    scale3d: scaleFunction(3, 3, values => ({ type: 'scale', v: values, three: true })),
    rotate: rotateZ, rotatez: rotateZ,
    rotatex: angleFunction(a => ({ type: 'rotate', v: [1, 0, 0, a], three: true })),
    rotatey: angleFunction(a => ({ type: 'rotate', v: [0, 1, 0, a], three: true })),
    rotate3d: args => { if (!argCount(args, 4, 4)) return null; const axis = intrinsic.map(intrinsic.slice(args, 0, 3), parseNumber), a = angle(args[3]); if (a === null || intrinsic.some(axis, value => value === null)) return null; return { type: 'rotate', v: [axis[0], axis[1], axis[2], a], three: true }; },
    skew: args => { if (!argCount(args, 1, 2)) return null; const x = angle(args[0]), y = args.length > 1 ? angle(args[1]) : 0; return x === null || y === null ? null : { type: 'skew', v: [x, y] }; },
    skewx: angleFunction(x => ({ type: 'skew', v: [x, 0] })),
    skewy: angleFunction(y => ({ type: 'skew', v: [0, y] })),
    perspective: args => { if (!argCount(args, 1, 1)) return null; if (intrinsic.test(/^none$/i, args[0])) return { type: 'perspective', v: [Infinity], three: true }; const d = transformLength(args[0]); return d === null || d < 0 ? null : { type: 'perspective', v: [d], three: true }; },
    matrix: args => { const values = intrinsic.map(args, parseNumber); if (args.length !== 6 || intrinsic.some(values, value => value === null)) return null; const [a, b, c, d, e, f] = values; return { type: 'matrix', m: [a, b, 0, 0, c, d, 0, 0, 0, 0, 1, 0, e, f, 0, 1] }; },
    matrix3d: args => { const values = intrinsic.map(args, parseNumber); if (args.length !== 16 || intrinsic.some(values, value => value === null)) return null; return { type: 'matrix', m: values, three: true }; },
  };
  function transformFunction(name, args) {
    const parse = TRANSFORM_FUNCTIONS[name];
    return parse === undefined ? null : parse(args);
  }
  // 4x4 matrices in column-major order (m[col * 4 + row]), as CSS matrix3d() lists them.
  const identity = () => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
  function multiply(a, b) {
    const out = [];
    for (let col = 0; col < 4; col++) for (let row = 0; row < 4; row++) {
      let sum = 0; for (let k = 0; k < 4; k++) sum += a[k * 4 + row] * b[col * 4 + k];
      out[col * 4 + row] = sum;
    }
    return out;
  }
  function functionMatrix(fn) {
    if(symbolicTranslate(fn))throw new Exception('Reference-dependent transform matrix is unsupported','NotSupportedError');
    return absoluteFunctionMatrix(fn);
  }
  function symbolicTranslate(fn){return !!fn.percent&&intrinsic.some(fn.percent,value=>value!==0);}
  function absoluteFunctionMatrix(fn){
    const m = identity(), v = fn.v;
    switch (fn.type) {
      case 'translate': m[12] = v[0]; m[13] = v[1]; m[14] = v[2]; return m;
      case 'scale': m[0] = v[0]; m[5] = v[1]; m[10] = v[2]; return m;
      case 'skew': m[4] = tan(v[0]); m[1] = tan(v[1]); return m;
      case 'perspective': if (v[0] !== Infinity) m[11] = -1 / max(v[0], 1); return m;
      case 'matrix': return intrinsic.slice(fn.m);
      case 'rotate': {
        let [x, y, z] = v; const a = v[3], length = sqrt(x * x + y * y + z * z);
        if (!length) return m;
        x /= length; y /= length; z /= length;
        const s = sin(a), c = cos(a), t = 1 - c;
        return [t * x * x + c, t * x * y + s * z, t * x * z - s * y, 0, t * x * y - s * z, t * y * y + c, t * y * z + s * x, 0, t * x * z + s * y, t * y * z - s * x, t * z * z + c, 0, 0, 0, 0, 1];
      }
    }
    return m;
  }
  const listMatrix = list => { let m = identity(); for (let i = 0; i < list.length; i++) m = multiply(m, functionMatrix(list[i])); return m; };
  const flat = m => m[2] === 0 && m[3] === 0 && m[6] === 0 && m[7] === 0 && m[8] === 0 && m[9] === 0 && m[10] === 1 && m[11] === 0 && m[14] === 0 && m[15] === 1;
  function serializeTransform(value) {
    if (!value.list.length) return 'none';
    if (transformReferences(value)) return serializeSymbolicTransform(value.list);
    const m = listMatrix(value.list);
    if (flat(m)) return `matrix(${intrinsic.join(intrinsic.map([m[0], m[1], m[4], m[5], m[12], m[13]], format), ', ')})`;
    return `matrix3d(${intrinsic.join(intrinsic.map(m, format), ', ')})`;
  }
  const transformReferences = value => intrinsic.some(value.list, fn => !!fn.percent && intrinsic.some(fn.percent, part => part !== 0));
  function serializeSymbolicTransform(list) {
    return intrinsic.join(intrinsic.map(list, fn => {
      if (fn.type === 'translate') {
        if(intrinsic.some(fn.v,value=>!isFinite(value))||fn.percent&&intrinsic.some(fn.percent,value=>!isFinite(value)))throw new Exception('Non-finite symbolic transform is unsupported','NotSupportedError');
        const values = intrinsic.map(fn.v, (px, index) => serializeLengthPercentage({ px, percent: fn.percent ? fn.percent[index] : 0 }));
        return fn.three ? `translate3d(${intrinsic.join(values, ', ')})` : `translate(${values[0]}, ${values[1]})`;
      }
      if (fn.type === 'scale') return symbolicScale(fn);
      return symbolicTransformPrimitive(fn);
    }), ' ');
  }
  function symbolicTransformPrimitive(fn){
    if(fn.type==='rotate')return fn.three?`rotate3d(${format(fn.v[0])}, ${format(fn.v[1])}, ${format(fn.v[2])}, ${format(fn.v[3])}rad)`:`rotate(${format(fn.v[3])}rad)`;
    if(fn.type==='skew')return `skew(${format(fn.v[0])}rad, ${format(fn.v[1])}rad)`;
    if(fn.type==='perspective')return `perspective(${fn.v[0]===Infinity?'none':format(fn.v[0])+'px'})`;
    return serializeTransform({kind:'transform',list:[fn]});
  }
  function symbolicScale(fn){
    if(fn.three)return `scale3d(${intrinsic.join(intrinsic.map(fn.v,format),', ')})`;
    return fn.v[0]===fn.v[1]?`scale(${format(fn.v[0])})`:`scale(${format(fn.v[0])}, ${format(fn.v[1])})`;
  }
  // CSS Transforms 2 matrix decomposition, interpolation and recomposition.
  function decomposePerspective(m) {
    if (!(m[0][3] || m[1][3] || m[2][3])) return [0, 0, 0, 1];
    const p = intrinsic.map(m, row => intrinsic.slice(row)); for (let i = 0; i < 3; i++) p[i][3] = 0; p[3][3] = 1;
    const inverse = invert(intrinsic.concat([], p[0], p[1], p[2], p[3]));
    if (!inverse) return null;
    const rhs = [m[0][3], m[1][3], m[2][3], m[3][3]];
    // perspective = rhs * transpose(inverse(p))
    return intrinsic.map([0, 1, 2, 3], col => rhs[0] * inverse[col * 4] + rhs[1] * inverse[col * 4 + 1] + rhs[2] * inverse[col * 4 + 2] + rhs[3] * inverse[col * 4 + 3]);
  }
  function decomposeQuaternion(row, scale) {
    const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    const cross = [row[1][1] * row[2][2] - row[1][2] * row[2][1], row[1][2] * row[2][0] - row[1][0] * row[2][2], row[1][0] * row[2][1] - row[1][1] * row[2][0]];
    if (dot(row[0], cross) < 0) for (let i = 0; i < 3; i++) { scale[i] = -scale[i]; row[i] = intrinsic.map(row[i], value => -value); }
    const quaternion = [0.5 * sqrt(max(1 + row[0][0] - row[1][1] - row[2][2], 0)), 0.5 * sqrt(max(1 - row[0][0] + row[1][1] - row[2][2], 0)), 0.5 * sqrt(max(1 - row[0][0] - row[1][1] + row[2][2], 0)), 0.5 * sqrt(max(1 + row[0][0] + row[1][1] + row[2][2], 0))];
    if (row[2][1] > row[1][2]) quaternion[0] = -quaternion[0];
    if (row[0][2] > row[2][0]) quaternion[1] = -quaternion[1];
    if (row[1][0] > row[0][1]) quaternion[2] = -quaternion[2];
    return quaternion;
  }
  function decompose(source) {
    const m = [[source[0], source[1], source[2], source[3]], [source[4], source[5], source[6], source[7]], [source[8], source[9], source[10], source[11]], [source[12], source[13], source[14], source[15]]];
    if (!m[3][3]) return null;
    for (let i = 0; i < 4; i++) for (let j = 0; j < 4; j++) m[i][j] /= source[15];
    const det3 = (a) => a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1]) - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0]) + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0]);
    const perspective = decomposePerspective(m);
    if (perspective === null) return null;
    if (!(m[0][3] || m[1][3] || m[2][3]) && !det3(m)) return null;
    const translate = [m[3][0], m[3][1], m[3][2]];
    const row = [intrinsic.slice(m[0], 0, 3), intrinsic.slice(m[1], 0, 3), intrinsic.slice(m[2], 0, 3)];
    const length = v => sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
    const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    const combine = (a, b, sa, sb) => [a[0] * sa + b[0] * sb, a[1] * sa + b[1] * sb, a[2] * sa + b[2] * sb];
    const scale = [0, 0, 0], skew = [0, 0, 0];
    scale[0] = length(row[0]); row[0] = combine(row[0], row[0], 1 / scale[0], 0);
    skew[0] = dot(row[0], row[1]); row[1] = combine(row[1], row[0], 1, -skew[0]);
    scale[1] = length(row[1]); row[1] = combine(row[1], row[1], 1 / scale[1], 0); skew[0] /= scale[1];
    skew[1] = dot(row[0], row[2]); row[2] = combine(row[2], row[0], 1, -skew[1]);
    skew[2] = dot(row[1], row[2]); row[2] = combine(row[2], row[1], 1, -skew[2]);
    scale[2] = length(row[2]); row[2] = combine(row[2], row[2], 1 / scale[2], 0); skew[1] /= scale[2]; skew[2] /= scale[2];
    const quaternion = decomposeQuaternion(row, scale);
    return { translate, scale, skew, perspective, quaternion };
  }
  function invert(m) {
    const inv = [], [a00, a01, a02, a03, a10, a11, a12, a13, a20, a21, a22, a23, a30, a31, a32, a33] = m;
    const b00 = a00 * a11 - a01 * a10, b01 = a00 * a12 - a02 * a10, b02 = a00 * a13 - a03 * a10, b03 = a01 * a12 - a02 * a11, b04 = a01 * a13 - a03 * a11, b05 = a02 * a13 - a03 * a12;
    const b06 = a20 * a31 - a21 * a30, b07 = a20 * a32 - a22 * a30, b08 = a20 * a33 - a23 * a30, b09 = a21 * a32 - a22 * a31, b10 = a21 * a33 - a23 * a31, b11 = a22 * a33 - a23 * a32;
    const det = b00 * b11 - b01 * b10 + b02 * b09 + b03 * b08 - b04 * b07 + b05 * b06;
    if (!det) return null;
    const d = 1 / det;
    inv[0] = (a11 * b11 - a12 * b10 + a13 * b09) * d; inv[1] = (a02 * b10 - a01 * b11 - a03 * b09) * d; inv[2] = (a31 * b05 - a32 * b04 + a33 * b03) * d; inv[3] = (a22 * b04 - a21 * b05 - a23 * b03) * d;
    inv[4] = (a12 * b08 - a10 * b11 - a13 * b07) * d; inv[5] = (a00 * b11 - a02 * b08 + a03 * b07) * d; inv[6] = (a32 * b02 - a30 * b05 - a33 * b01) * d; inv[7] = (a20 * b05 - a22 * b02 + a23 * b01) * d;
    inv[8] = (a10 * b10 - a11 * b08 + a13 * b06) * d; inv[9] = (a01 * b08 - a00 * b10 - a03 * b06) * d; inv[10] = (a30 * b04 - a31 * b02 + a33 * b00) * d; inv[11] = (a21 * b02 - a20 * b04 - a23 * b00) * d;
    inv[12] = (a11 * b07 - a10 * b09 - a12 * b06) * d; inv[13] = (a00 * b09 - a01 * b07 + a02 * b06) * d; inv[14] = (a31 * b01 - a30 * b03 - a32 * b00) * d; inv[15] = (a20 * b03 - a21 * b01 + a22 * b00) * d;
    return inv;
  }
  function recompose(d) {
    let m = identity();
    for (let i = 0; i < 4; i++) m[i * 4 + 3] = d.perspective[i];
    const translate = identity(); translate[12] = d.translate[0]; translate[13] = d.translate[1]; translate[14] = d.translate[2];
    m = multiply(m, translate);
    const [x, y, z, w] = d.quaternion;
    const rotation = [1 - 2 * (y * y + z * z), 2 * (x * y + z * w), 2 * (x * z - y * w), 0, 2 * (x * y - z * w), 1 - 2 * (x * x + z * z), 2 * (y * z + x * w), 0, 2 * (x * z + y * w), 2 * (y * z - x * w), 1 - 2 * (x * x + y * y), 0, 0, 0, 0, 1];
    m = multiply(m, rotation);
    if (d.skew[2]) { const s = identity(); s[9] = d.skew[2]; m = multiply(m, s); }
    if (d.skew[1]) { const s = identity(); s[8] = d.skew[1]; m = multiply(m, s); }
    if (d.skew[0]) { const s = identity(); s[4] = d.skew[0]; m = multiply(m, s); }
    const scale = identity(); scale[0] = d.scale[0]; scale[5] = d.scale[1]; scale[10] = d.scale[2];
    return multiply(m, scale);
  }
  function interpolateMatrix(from, to, p) {
    const a = decompose(from), b = decompose(to);
    if (!a || !b) return p < 0.5 ? from : to;
    const lerp = (x, y) => intrinsic.map(x, (value, i) => value + (y[i] - value) * p);
    let product = a.quaternion[0] * b.quaternion[0] + a.quaternion[1] * b.quaternion[1] + a.quaternion[2] * b.quaternion[2] + a.quaternion[3] * b.quaternion[3];
    product = max(min(product, 1), -1);
    let quaternion;
    if (abs(product) >= 1) quaternion = intrinsic.slice(a.quaternion);
    else {
      const sign = product < 0 ? -1 : 1, theta = acos(abs(product)), w = sin(p * theta) / sqrt(1 - product * product);
      const scaleA = cos(p * theta) - abs(product) * w;
      quaternion = intrinsic.map(a.quaternion, (value, i) => value * scaleA + sign * b.quaternion[i] * w);
    }
    return recompose({ translate: lerp(a.translate, b.translate), scale: lerp(a.scale, b.scale), skew: lerp(a.skew, b.skew), perspective: lerp(a.perspective, b.perspective), quaternion });
  }
  const identityOf = fn => fn.type === 'scale' ? { type: 'scale', v: [1, 1, 1], three: fn.three } : fn.type === 'rotate' ? { type: 'rotate', v: [fn.v[0], fn.v[1], fn.v[2], 0], three: fn.three } : fn.type === 'skew' ? { type: 'skew', v: [0, 0] } : fn.type === 'perspective' ? { type: 'perspective', v: [Infinity], three: true } : fn.type === 'matrix' ? { type: 'matrix', m: identity() } : { type: 'translate', v: [0, 0, 0], three: fn.three };
  function sameAxis(a, b) {
    const la = sqrt(a[0] * a[0] + a[1] * a[1] + a[2] * a[2]), lb = sqrt(b[0] * b[0] + b[1] * b[1] + b[2] * b[2]);
    if (!la || !lb) return la === lb;
    return abs(a[0] / la - b[0] / lb) < 1e-9 && abs(a[1] / la - b[1] / lb) < 1e-9 && abs(a[2] / la - b[2] / lb) < 1e-9;
  }
  function interpolateAsMatrix(a, b, p) {
    return a.type === 'matrix' || b.type === 'matrix' || (a.type === 'rotate' && !sameAxis(a.v, b.v));
  }
  function interpolatePerspective(a, b, p) {
    const ia = a.v[0] === Infinity ? 0 : 1 / max(a.v[0], 1), ib = b.v[0] === Infinity ? 0 : 1 / max(b.v[0], 1), inverse = ia + (ib - ia) * p;
    return { type: 'perspective', v: [inverse ? 1 / inverse : Infinity], three: true };
  }
  function interpolateFunction(a, b, p) {
    if (a.type === 'translate') return interpolateTranslate(a,b,p);
    return interpolateOtherFunction(a,b,p);
  }
  function interpolateTranslate(a,b,p){
      const fn = { type: 'translate', v: intrinsic.map(a.v, (value, i) => value + (b.v[i] - value) * p), three: a.three || b.three };
      const left = a.percent || [0, 0, 0], right = b.percent || [0, 0, 0];
      if (a.percent || b.percent) fn.percent = intrinsic.map(left, (value, i) => value + (right[i] - value) * p);
      return fn;
  }
  function interpolateOtherFunction(a,b,p){
    if (interpolateAsMatrix(a, b, p)) return { type: 'matrix', m: interpolateMatrix(functionMatrix(a), functionMatrix(b), p), three: a.three || b.three };
    if (a.type === 'perspective') return interpolatePerspective(a, b, p);
    if (a.type === 'rotate') { const axis = sqrt(a.v[0] * a.v[0] + a.v[1] * a.v[1] + a.v[2] * a.v[2]) ? a.v : b.v; return { type: 'rotate', v: [axis[0], axis[1], axis[2], a.v[3] + (b.v[3] - a.v[3]) * p], three: a.three || b.three }; }
    return { type: a.type, v: intrinsic.map(a.v, (value, i) => value + (b.v[i] - value) * p), three: a.three || b.three };
  }
  function interpolateTransform(from, to, p) {
    if(referenceTransformMismatch(from,to))throw new Exception('Reference-dependent transform decomposition is unsupported','NotSupportedError');
    let [a,b]=paddedTransformLists(from.list,to.list);
    if (!a.length && !b.length) return from;
    let prefix = 0;
    while (prefix < min(a.length, b.length) && a[prefix].type === b[prefix].type) prefix++;
    const out = [];
    for (let i = 0; i < prefix; i++) push(out, interpolateFunction(a[i], b[i], p));
    if (prefix < max(a.length, b.length)) push(out, { type: 'matrix', m: interpolateMatrix(listMatrix(intrinsic.slice(a, prefix)), listMatrix(intrinsic.slice(b, prefix)), p) });
    return { kind: 'transform', list: out };
  }
  function referenceTransformMismatch(from,to){return (transformReferences(from)||transformReferences(to))&&!symbolicTransformCompatible(from,to);}
  function paddedTransformLists(a,b){if(!a.length)a=intrinsic.map(b,identityOf);if(!b.length)b=intrinsic.map(a,identityOf);return [a,b];}
  function accumulateFunction(a, b) {
    if(a.type==='translate')return accumulateTranslate(a,b);
    return accumulateOtherFunction(a,b);
  }
  function accumulateTranslate(a,b){
      const fn={type:'translate',v:intrinsic.map(a.v,(value,i)=>value+b.v[i]),three:a.three||b.three};
      const left=a.percent||[0,0,0],right=b.percent||[0,0,0];
      if(a.percent||b.percent)fn.percent=intrinsic.map(left,(value,i)=>value+right[i]);
      return fn;
  }
  function accumulateOtherFunction(a,b){
    if (a.type === 'scale') return { type: 'scale', v: intrinsic.map(a.v, (value, i) => value + b.v[i] - 1), three: a.three || b.three };
    if (a.type === 'rotate') return sameAxis(a.v, b.v) ? { type: 'rotate', v: [a.v[0], a.v[1], a.v[2], a.v[3] + b.v[3]], three: a.three || b.three } : null;
    if (a.type === 'skew') return { type: a.type, v: intrinsic.map(a.v, (value, i) => value + b.v[i]), three: a.three || b.three };
    return null;
  }

  // A number-valued property: unit numbers take percentages, font-weight its keywords and
  // line-height a px length.
  function numericValueFromText(property, text) {
    const n = parseNumber(text);
    if (n !== null) return n;
    if (UNIT_NUMBERS[property] && intrinsic.test(/%$/, text)) { const percent = parseNumber(intrinsic.slice(text, 0, -1)); if (percent !== null) return percent / 100; }
    if (property === 'font-weight') return text === 'normal' ? 400 : text === 'bold' ? 700 : null;
    return null;
  }
  function numericValue(property, text, context) {
    const number = numericValueFromText(property, text);
    if (number !== null) return { kind: 'number', value: number };
    if (property === 'line-height') { const length = parseLength(text, context); if (length && length.unit === 'px') return length; }
    return { kind: 'discrete', text };
  }
  function typedPropertyValue(property, text, context) {
    if (property === 'transform') return parseTransform(text) || { kind: 'discrete', text };
    if (COLORS[property]) return parseColor(text, context) || { kind: 'discrete', text };
    if (UNIT_NUMBERS[property] || INTEGERS[property] || NUMBERS[property]) return numericValue(property, text, context);
    if (lengthProperty(property)) return propertyLengthValue(property, text, context);
    return { kind: 'discrete', text };
  }
  // Unregistered custom tokens always interpolate discretely, regardless of their name.
  function parseValue(property, text, context) {
    if (text === null || text === undefined) return null;
    text = intrinsic.trim(string(text));
    if (intrinsic.slice(property, 0, 2) === '--') return { kind: 'discrete', text };
    if (property === 'stroke-dasharray') return lengthListValue(text, context);
    return typedPropertyValue(property, text, context);
  }
  function serializeNumber(property, number) {
    if (UNIT_NUMBERS[property]) number = min(max(number, 0), 1);
    if (INTEGERS[property]) number = number < 0 ? -round(-number) : round(number);
    if (property === 'font-weight') number = min(max(number, 1), 1000);
    if ((property === 'flex-grow' || property === 'flex-shrink') && number < 0) number = 0;
    return format(number);
  }
  function serializeValue(property, value) {
    switch (value.kind) {
      case 'number': return serializeNumber(property, value.value);
      case 'length': return format(value.value) + value.unit;
      case 'length-percentage': return serializeLengthPercentage(value);
      case 'length-list': return intrinsic.join(intrinsic.map(value.values, item => serializeValue(property, item)), ', ');
      case 'color': return serializeColor(value);
      case 'transform': return serializeTransform(value);
    }
    return value.text;
  }
  function interpolateTyped(from, to, p) {
    if (lengthPercentageValue(from) && lengthPercentageValue(to))
      return mixLengthPercentage(lengthPercentageValue(from), lengthPercentageValue(to), p);
    if (from.kind === 'length-list') return interpolateLengthList(from, to, p);
    if (from.kind === 'number') return { kind: 'number', value: from.value + (to.value - from.value) * p };
    if (from.kind === 'transform') return interpolateTransform(from, to, p);
    // Premultiplied sRGB interpolation.
    const alpha = from.a + (to.a - from.a) * p;
    if (alpha <= 0) return { kind: 'color', r: 0, g: 0, b: 0, a: 0 };
    const mix = key => (from[key] * from.a + (to[key] * to.a - from[key] * from.a) * p) / alpha;
    return { kind: 'color', r: min(max(mix('r'), 0), 255), g: min(max(mix('g'), 0), 255), b: min(max(mix('b'), 0), 255), a: min(alpha, 1) };
  }
  function interpolateVisibility(property, from, to, p) {
    const fromText = serializeValue(property, from), toText = serializeValue(property, to);
    if (p > 0 && p < 1 && (fromText === 'visible' || toText === 'visible')) return { kind: 'discrete', text: 'visible' };
    return p < 0.5 ? from : to;
  }
  // display flips at the end next to `none`; null for the plain discrete flip.
  function interpolateDisplay(property, from, to, p) {
    const fromText = serializeValue(property, from), toText = serializeValue(property, to);
    if (fromText === 'none' && toText !== 'none') return p <= 0 ? from : to;
    if (toText === 'none' && fromText !== 'none') return p >= 1 ? to : from;
    return null;
  }
  function interpolate(property, from, to, p) {
    if (typedPairCompatible(from, to)) return interpolateTyped(from, to, p);
    if (property === 'visibility') return interpolateVisibility(property, from, to, p);
    if (property === 'display') {
      const value = interpolateDisplay(property, from, to, p);
      if (value) return value;
    }
    return p < 0.5 ? from : to;
  }
  function typedPairCompatible(from, to) {
    if (lengthPercentageValue(from) && lengthPercentageValue(to)) return true;
    return from.kind === to.kind && from.kind !== 'discrete';
  }
  function composedLengthPercentage(underlying, value, operation) {
    if (operation === 'replace' || !underlying) return null;
    const left = lengthPercentageValue(underlying), right = lengthPercentageValue(value);
    if (!left || !right) return null;
    return { kind: 'length-percentage', px: left.px + right.px, percent: left.percent + right.percent };
  }
  function compose(property, underlying, value, operation) {
    const symbolic = composedLengthPercentage(underlying, value, operation);
    if (symbolic) return symbolic;
    if (operation === 'replace' || !underlying || underlying.kind !== value.kind || value.kind === 'discrete') return value;
    if (value.kind === 'number') return { kind: 'number', value: underlying.value + value.value };
    if (value.kind === 'color') return { kind: 'color', r: min(underlying.r + value.r, 255), g: min(underlying.g + value.g, 255), b: min(underlying.b + value.b, 255), a: min(underlying.a + value.a, 1) };
    if (value.kind === 'transform') return composeTransform(underlying, value, operation);
    return value;
  }
  // accumulate pairs matching functions; add (or a mismatched accumulate) appends the lists.
  function composeTransform(underlying, value, operation) {
    if (operation === 'accumulate' && underlying.list.length === value.list.length) {
      const out = [];
      for (let i = 0; i < value.list.length; i++) { const fn = underlying.list[i].type === value.list[i].type ? accumulateFunction(underlying.list[i], value.list[i]) : null; if (!fn) { out.length = 0; break; } push(out, fn); }
      if (out.length || !value.list.length) return { kind: 'transform', list: out };
    }
    return { kind: 'transform', list: intrinsic.concat(underlying.list, value.list) };
  }

  // ---- keyframes ----------------------------------------------------------------------------
  const COMPOSITE = ['replace', 'add', 'accumulate'], COMPOSITE_AUTO = ['replace', 'add', 'accumulate', 'auto'];
  const expand = (property, value, emit) => { if (typeof ns.expandCssShorthand === 'function') ns.expandCssShorthand(property, value, emit); };
  // Keyframe offsets: numbers, numeric/percentage strings; timeline-range offsets need a
  // scroll/view timeline and Typed OM, neither of which a document timeline models.
  function offsetValue(value, prefix, dictionaryName) {
    if (value === undefined || value === null) return null;
    if (typeof value === 'number') { if (!isFinite(value)) throw new ErrorType(`${member(prefix, 'offset', dictionaryName)}The provided double value is non-finite.`); return value; }
    const text = intrinsic.trim(string(value));
    if (intrinsic.test(NUMBER, text)) return +text;
    if (intrinsic.test(/%$/, text) && intrinsic.test(NUMBER, intrinsic.slice(text, 0, -1))) return +intrinsic.slice(text, 0, -1) / 100;
    throw new ErrorType(`${prefix}timeline offset must be of the form [timeline-range-name] <percentage>`);
  }
  function propertyNames(input) {
    const names = [], keys = ownKeys(input);
    for (let i = 0; i < keys.length; i++) {
      const key = keys[i];
      if (typeof key !== 'string') continue;
      const descriptor = getOwnDescriptor(input, key);
      if (!descriptor || !descriptor.enumerable) continue;
      const css = Native('property', key);
      if (css !== null) push(names, { idl: key, css });
    }
    return sortBy(names, name => name.idl);
  }
  // One keyframe of a keyframe sequence (null / undefined is an empty keyframe).
  function sequenceKeyframe(item, prefix) {
    if (item !== undefined && item !== null && !objectLike(item)) throw new ErrorType(`${prefix}Keyframes must be objects, or null or undefined`);
    const source = item === undefined || item === null ? {} : item;
    const composite = source.composite, easingText = source.easing, offset = source.offset;
    const frame = { __proto__: null, offset: offsetValue(offset, prefix, 'BaseKeyframe'), easing: easingText === undefined ? 'linear' : string(easingText), composite: composite === undefined ? 'auto' : enumeration(composite, COMPOSITE_AUTO, prefix, 'composite', 'BaseKeyframe', 'CompositeOperationOrAuto'), values: [] };
    const names = propertyNames(source);
    for (let i = 0; i < names.length; i++) push(frame.values, { idl: names[i].idl, css: names[i].css, text: string(source[names[i].idl]) });
    return frame;
  }
  function sequenceKeyframes(input, method, prefix) {
    const frames = [];
    if (typeof method !== 'function') throw new ErrorType(`${prefix}The object must have a callable @@iterator property.`);
    const iterator = apply(method, input, []);
    if (!objectLike(iterator)) throw new ErrorType('Result of the Symbol.iterator method is not an object');
    const next = iterator.next;
    for (;;) {
      const step = apply(next, iterator, []);
      if (!objectLike(step)) throw new ErrorType('Iterator result is not an object');
      if (step.done) break;
      push(frames, sequenceKeyframe(step.value, prefix));
    }
    return frames;
  }
  // A property-indexed member: a sequence (any iterable object) or a single value.
  const keyframeList = (value, convert) => { if (objectLike(value) && value[iteratorSymbol] !== undefined) { const out = []; for (const item of value) push(out, convert(item)); return { list: true, values: out }; } return { list: false, values: [convert(value)] }; };
  // The property-indexed keyframes, one per distinct computed offset, sorted by it.
  function indexedOffsetFrames(input) {
    const names = propertyNames(input), byOffset = [];
    for (let i = 0; i < names.length; i++) {
      const raw = input[names[i].idl];
      const values = objectLike(raw) && raw[iteratorSymbol] !== undefined ? keyframeList(raw, value => string(value)).values : [string(raw)];
      for (let j = 0; j < values.length; j++) {
        const computed = values.length === 1 ? 1 : j / (values.length - 1);
        let frame = null;
        for (let k = 0; k < byOffset.length; k++) if (byOffset[k].computed === computed) frame = byOffset[k];
        if (!frame) push(byOffset, frame = { __proto__: null, computed, offset: null, easing: 'linear', composite: 'auto', values: [] });
        push(frame.values, { idl: names[i].idl, css: names[i].css, text: values[j] });
      }
    }
    sortBy(byOffset, frame => frame.computed);
    return byOffset;
  }
  function indexedKeyframeLists(input, prefix) {
    const composite = input.composite, easingText = input.easing, offset = input.offset;
    return {
      composites: composite === undefined ? { list: false, values: [] } : keyframeList(composite, value => enumeration(value, COMPOSITE_AUTO, prefix, 'composite', 'BasePropertyIndexedKeyframe', 'CompositeOperationOrAuto')),
      easings: easingText === undefined ? { list: false, values: [] } : keyframeList(easingText, value => string(value)),
      offsets: offset === undefined || offset === null ? { list: false, values: [] } : keyframeList(offset, value => offsetValue(value, prefix, 'BasePropertyIndexedKeyframe')),
    };
  }
  function indexedKeyframes(input, prefix) {
    const frames = [];
    const { composites, easings, offsets } = indexedKeyframeLists(input, prefix);
    const byOffset = indexedOffsetFrames(input);
    for (let i = 0; i < byOffset.length && i < offsets.values.length; i++) byOffset[i].offset = offsets.values[i];
    for (let i = 0; i < byOffset.length && easings.values.length; i++) byOffset[i].easing = easings.values[i % easings.values.length];
    for (let i = 0; i < byOffset.length && composites.values.length; i++) byOffset[i].composite = composites.values[i % composites.values.length];
    for (let i = 0; i < easings.values.length; i++) easing(easings.values[i], prefix);
    for (let i = 0; i < byOffset.length; i++) push(frames, byOffset[i]);
    return frames;
  }
  function checkKeyframeOffsets(frames, prefix) {
    let previous = -Infinity;
    for (let i = 0; i < frames.length; i++) if (frames[i].offset !== null && (frames[i].offset < 0 || frames[i].offset > 1)) throw new ErrorType(`${prefix}Offsets must be null or in the range [0,1].`);
    for (let i = 0; i < frames.length; i++) if (frames[i].offset !== null) { if (frames[i].offset < previous) throw new ErrorType(`${prefix}Offsets must be monotonically non-decreasing.`); previous = frames[i].offset; }
  }
  // Values Chrome cannot parse for the property are dropped; the rest keep their specified form.
  function keptKeyframeValues(values) {
    const kept = [];
    for (let j = 0; j < values.length; j++) {
      const entry = values[j];
      let text = Native('value', entry.css, entry.text);
      if (text === null) continue;
      if (INTEGERS[entry.css] && !intrinsic.test(/^([+-]?\d+|auto|inherit|initial|unset|revert|revert-layer)$/, text) && !intrinsic.test(/^var\(/, text)) continue;
      if (COLORS[entry.css]) text = specifiedColor(text);
      else if (UNIT_NUMBERS[entry.css] && intrinsic.test(/%$/, text) && intrinsic.test(NUMBER, intrinsic.slice(text, 0, -1))) text = format(+intrinsic.slice(text, 0, -1) / 100);
      push(kept, { idl: entry.idl, css: entry.css, text });
    }
    return kept;
  }
  // https://drafts.csswg.org/web-animations-1/#process-a-keyframes-argument
  function processKeyframes(input, prefix, trusted) {
    if (input === null || input === undefined) return [];
    let frames;
    if (trusted) {
      // Producer-owned CSS input must not invoke the page's Array iterator.
      frames = [];
      for (let i = 0; i < input.length; i++) push(frames, sequenceKeyframe(input[i], prefix));
    } else {
      const method = input[iteratorSymbol];
      frames = method !== undefined && method !== null ? sequenceKeyframes(input, method, prefix) : indexedKeyframes(input, prefix);
    }
    checkKeyframeOffsets(frames, prefix);
    for (let i = 0; i < frames.length; i++) { const parsed = easing(frames[i].easing, prefix); frames[i].easing = parsed.text; frames[i].easingFn = parsed.evaluate; }
    for (let i = 0; i < frames.length; i++) frames[i].values = keptKeyframeValues(frames[i].values);
    computeOffsets(frames);
    return frames;
  }
  function computeOffsets(frames) {
    for (let i = 0; i < frames.length; i++) frames[i].computed = frames[i].offset;
    if (!frames.length) return;
    if (frames.length > 1 && frames[0].computed === null) frames[0].computed = 0;
    if (frames[frames.length - 1].computed === null) frames[frames.length - 1].computed = 1;
    for (let i = 1; i < frames.length; i++) if (frames[i].computed === null) {
      let j = i; while (frames[j].computed === null) j++;
      const from = frames[i - 1].computed, to = frames[j].computed, span = j - i + 1;
      for (let k = i; k < j; k++) frames[k].computed = from + (to - from) * (k - i + 1) / span;
      i = j;
    }
  }
  // Property-specific keyframes per animated longhand; longhands beat shorthands in a frame.
  function propertyFrames(frames) {
    const byProperty = create(null), order = [];
    for (let i = 0; i < frames.length; i++) {
      const frame = frames[i], values = create(null), explicit = create(null);
      for (let j = 0; j < frame.values.length; j++) {
        const entry = frame.values[j];
        let expanded = false;
        expand(entry.css, entry.text, (longhand, value) => { expanded = true; if (!explicit[longhand]) values[longhand] = value; });
        if (!expanded) { values[entry.css] = entry.text; explicit[entry.css] = true; }
      }
      for (const property in values) {
        if (!byProperty[property]) { byProperty[property] = []; push(order, property); }
        push(byProperty[property], { offset: frame.computed, text: values[property], composite: frame.composite, easing: frame.easingFn });
      }
    }
    return { byProperty, order };
  }

  // ---- timing -------------------------------------------------------------------------------
  const FILL = ['none', 'forwards', 'backwards', 'both', 'auto'], DIRECTION = ['normal', 'reverse', 'alternate', 'alternate-reverse'];
  // EffectTiming members in dictionary order: the default and the conversion of each.
  const TIMING_MEMBERS = [
    { key: 'delay', fallback: 0, convert: (value, prefix, name) => finite(value, member(prefix, 'delay', name)) },
    { key: 'direction', fallback: 'normal', convert: (value, prefix, name) => enumeration(value, DIRECTION, prefix, 'direction', name, 'PlaybackDirection') },
    { key: 'duration', fallback: 'auto', convert: value => typeof value === 'number' ? value : string(value) },
    { key: 'easing', fallback: 'linear', convert: value => string(value) },
    { key: 'endDelay', fallback: 0, convert: (value, prefix, name) => finite(value, member(prefix, 'endDelay', name)) },
    { key: 'fill', fallback: 'auto', convert: (value, prefix, name) => enumeration(value, FILL, prefix, 'fill', name, 'FillMode') },
    { key: 'iterationStart', fallback: 0, convert: (value, prefix, name) => finite(value, member(prefix, 'iterationStart', name)) },
    { key: 'iterations', fallback: 1, convert: value => +value },
  ];
  function readTiming(input, prefix, name, optional) {
    const out = create(null);
    for (let i = 0; i < TIMING_MEMBERS.length; i++) {
      const timingMember = TIMING_MEMBERS[i], value = input === null ? undefined : input[timingMember.key];
      if (value !== undefined) out[timingMember.key] = timingMember.convert(value, prefix, name); else if (!optional) out[timingMember.key] = timingMember.fallback;
    }
    return out;
  }
  // Blink's TimingInput order: iterationStart, iterations, duration, then easing.
  function validateTiming(timing, prefix) {
    if (timing.iterationStart !== undefined && timing.iterationStart < 0) throw new ErrorType(`${prefix}iterationStart must be non-negative`);
    if (timing.iterations !== undefined && !(timing.iterations >= 0)) throw new ErrorType(`${prefix}iterationCount must be non-negative`);
    if (timing.duration !== undefined && (typeof timing.duration === 'number' ? !(timing.duration >= 0) : timing.duration !== 'auto')) throw new ErrorType(`${prefix}duration must be non-negative or auto`);
    if (timing.easing !== undefined) { const parsed = easing(timing.easing, prefix); timing.easing = parsed.text; timing.easingFn = parsed.evaluate; }
  }
  const timingPhase = (local, beforeActive, activeAfter, backwards) =>
    local < beforeActive || (backwards && local === beforeActive) ? 'before' : local > activeAfter || (!backwards && local === activeAfter) ? 'after' : 'active';
  // The active time for a phase, or null when the fill mode leaves it unresolved.
  function phaseActiveTime(phase, fill, local, timing, active) {
    if (phase === 'before') return fill === 'backwards' || fill === 'both' ? max(local - timing.delay, 0) : null;
    if (phase === 'active') return local - timing.delay;
    return fill === 'forwards' || fill === 'both' ? max(min(local - timing.delay, active), 0) : null;
  }
  // The current iteration and the simple iteration progress for a resolved active time.
  function iterationAt(timing, phase, activeTime, active, duration) {
    const overall = duration === 0 ? (phase === 'before' ? timing.iterationStart : timing.iterationStart + timing.iterations) : activeTime / duration + timing.iterationStart;
    let simple = overall === Infinity ? timing.iterationStart % 1 : overall % 1;
    if (simple === 0 && (phase === 'active' || phase === 'after') && activeTime === active && timing.iterations !== 0) simple = 1;
    const iteration = phase === 'after' && timing.iterations === Infinity ? Infinity : simple === 1 ? floor(overall) - 1 : floor(overall);
    return { simple, iteration };
  }
  // The eased progress of the iteration in the playback direction.
  function directedProgress(timing, phase, iteration, simple) {
    let d = iteration;
    if (timing.direction === 'alternate-reverse') d += 1;
    const forwards = timing.direction === 'normal' ? true : timing.direction === 'reverse' ? false : d % 2 === 0;
    const directed = forwards ? simple : 1 - simple;
    const before = (phase === 'before' && forwards) || (phase === 'after' && !forwards);
    return timing.easingFn(directed, before);
  }
  // Effect timing state at a local time (web-animations-1 §4.8-4.11).
  function timingAt(timing, local, backwards) {
    const duration = timing.duration === 'auto' ? 0 : timing.duration;
    const active = duration === 0 || timing.iterations === 0 ? 0 : duration * timing.iterations;
    const end = max(timing.delay + active + timing.endDelay, 0);
    const state = { duration, active, end, phase: 'idle', activeTime: null, iteration: null, progress: null };
    if (local === null) return state;
    const beforeActive = max(min(timing.delay, end), 0), activeAfter = max(min(timing.delay + active, end), 0);
    const phase = timingPhase(local, beforeActive, activeAfter, backwards);
    state.phase = phase;
    const fill = timing.fill === 'auto' ? 'none' : timing.fill;
    const activeTime = phaseActiveTime(phase, fill, local, timing, active);
    state.activeTime = activeTime;
    if (activeTime === null) return state;
    const { simple, iteration } = iterationAt(timing, phase, activeTime, active, duration);
    state.iteration = iteration;
    state.progress = directedProgress(timing, phase, iteration, simple);
    return state;
  }

  // ---- timelines and the host frame clock -------------------------------------------------
  let host = null, lastClock = -Infinity, frameRequested = false, inspectionClock = null;
  const queue = [];
  // CSS synchronization can construct cancellation events. Their timestamp must
  // not consult page-replaceable performance/Date while native capture is active.
  ns.cssEffectInspectionTimestamp = () => inspectionClock === null ? 0 : inspectionClock;
  const clock = () => {
    if (inspectionClock !== null) return inspectionClock;
    if (!host) return null;
    const time = +host.now();
    if (time !== time) return null;
    if (time > lastClock) lastClock = time;
    return lastClock;
  };
  const timelineRecord = value => { const record = objectLike(value) ? timelines.get(value) : undefined; if (!record) throw illegal(); return record; };
  const timelineActive = timeline => { if (!timeline || !host) return false; const record = timelines.get(timeline); return record.document === realmDocument && Native('active', record.document); };
  function timelineTime(timeline) {
    if (!timelineActive(timeline)) return null;
    const now = clock();
    return now === null ? null : now - timelines.get(timeline).origin;
  }
  function documentTimeline(document) {
    let timeline = documentTimelines.get(document);
    if (!timeline) { timeline = construct(TimelineDelegate, [], DocumentTimeline); timelines.set(timeline, { document, origin: 0 }); documentTimelines.set(document, timeline); }
    return timeline;
  }
  const defaultTimeline = () => documentTimeline(realmDocument);
  function requestFrame() {
    if (frameRequested || !host) return;
    frameRequested = true;
    host.frame(frameHandler);
  }
  const frameHandler = { __proto__: null, update: frameUpdate, dispatch: frameDispatch, commit: frameCommit };

  // ---- animations ---------------------------------------------------------------------------
  let sequence = 0;
  function deferred(resolved, value) {
    let resolve, reject;
    const promise = new PromiseType((a, b) => { resolve = a; reject = b; });
    const record = { promise, resolve, reject, state: 'pending' };
    if (resolved) { record.state = 'resolved'; resolve(value); }
    return record;
  }
  const settle = (record, value) => { if (record.state !== 'pending') return; record.state = 'resolved'; record.resolve(value); };
  const reject = record => { if (record.state === 'pending') { record.state = 'rejected'; record.reject(abort()); } handled(record.promise); };
  const animationRecord = value => { const record = objectLike(value) ? animations.get(value) : undefined; if (!record) throw illegal(); return record; };
  const effectRecord = value => { const record = objectLike(value) ? effects.get(value) : undefined; if (!record) throw illegal(); return record; };
  const effectiveRate = record => record.pendingRate !== null ? record.pendingRate : record.rate;
  const effectEnd = record => record.effect ? timingAt(effects.get(record.effect).timing, null, false).end : 0;
  const applyPendingRate = record => { if (record.pendingRate !== null) { record.rate = record.pendingRate; record.pendingRate = null; } };
  function currentTime(record, ignoreHold) {
    if (!ignoreHold && record.hold !== null) return record.hold;
    if (record.start === null) return null;
    const time = timelineTime(record.timeline);
    return time === null ? null : (time - record.start) * record.rate;
  }
  function playState(record) {
    const time = currentTime(record);
    if (time === null && record.start === null && record.task === null) return 'idle';
    if (record.task === 'pause' || (record.start === null && record.task !== 'play')) return 'paused';
    const rate = effectiveRate(record);
    if (time !== null && ((rate > 0 && time >= effectEnd(record)) || (rate < 0 && time <= 0))) return 'finished';
    return 'running';
  }
  const effectState = record => record.effect ? timingAt(effects.get(record.effect).timing, currentTime(record), record.rate < 0) : null;
  function relevant(record) {
    if (!record.effect || record.replace === 'removed') return false;
    const state = effectState(record);
    if (state.activeTime !== null) return true;
    if (state.phase === 'active' && playState(record) !== 'finished') return true;
    return (record.rate > 0 && state.phase === 'before') || (record.rate < 0 && state.phase === 'after');
  }
  function track(animation) {
    apply(setAdd, live, [animation]);
    const record = animations.get(animation), effect = record.effect ? effects.get(record.effect) : null;
    if (effect && effect.target) index(animation, null, effect.target);
    schedule();
  }
  function wantsFrame(record) {
    if (!timelineActive(record.timeline)) return false;
    if (record.task !== null || (record.css && cssEventDue(record))) return true;
    if (playState(record) !== 'running') return false;
    // A running CSS animation reaches its next iteration (its next event) even without an end.
    if (record.css && cssKindOn(record.css.kind)) return record.rate !== 0;
    return record.rate > 0 ? effectEnd(record) !== Infinity : record.rate < 0;
  }
  function schedule() {
    if (ns.smilHasLive && ns.smilHasLive()) return requestFrame();
    if (queue.length) return requestFrame();
    for (let at = 0, all = list(); at < all.length; at++) if (wantsFrame(animations.get(all[at]))) return requestFrame();
  }
  function prune() {
    for (let at = 0, all = list(); at < all.length; at++) { const animation = all[at];
      const record = animations.get(animation);
      // A CSS animation stays until its next frame samples its last phase change.
      if (record.task !== null || record.finishTask || playState(record) === 'running' || relevant(record) || (record.css && cssEventDue(record))) continue;
      apply(setDelete, live, [animation]);
      const effect = record.effect ? effects.get(record.effect) : null;
      if (effect && effect.target) index(animation, effect.target, null);
    }
  }
  function playbackEvent(type, current, timeline) {
    const event = construct(EventType, [type, { __proto__: null }], AnimationPlaybackEvent);
    events.set(event, { currentTime: current, timelineTime: timeline });
    return event;
  }
  function queueEvent(animation, record, event, time) {
    if (record.timeline && timelines.get(record.timeline).document) { push(queue, { animation, event, time }); requestFrame(); return; }
    const dispatch = () => Native('dispatch', animation, event);
    if (host) host.task(dispatch); else microtask(dispatch);
  }
  function finishNotify(animation, record) {
    if (playState(record) !== 'finished') return;
    settle(record.finished, animation);
    const time = timelineTime(record.timeline);
    const end = record.rate < 0 ? 0 : effectEnd(record);
    const scheduled = record.start !== null && record.rate ? record.start + end / record.rate : time;
    queueEvent(animation, record, playbackEvent('finish', currentTime(record), time), scheduled);
  }
  // A finished animation holds at the seek time, or at its end (never before the previous time).
  const heldTime = (record, unconstrained, seek, limit, keep) => seek ? unconstrained : record.previousTime === null ? limit : keep(record.previousTime, limit);
  function applyFinishedHold(record, unconstrained, seek) {
    const end = effectEnd(record);
    if (record.rate > 0 && unconstrained >= end) record.hold = heldTime(record, unconstrained, seek, end, max);
    else if (record.rate < 0 && unconstrained <= 0) record.hold = heldTime(record, unconstrained, seek, 0, min);
    else if (record.rate !== 0 && timelineActive(record.timeline)) {
      if (seek && record.hold !== null) record.start = timelineTime(record.timeline) - record.hold / record.rate;
      record.hold = null;
    }
  }
  // Settles the finished promise now (synchronously) or in a microtask.
  function scheduleFinishNotify(animation, record, synchronous) {
    if (synchronous) { if (record.finishTask) record.finishTask.cancelled = true; record.finishTask = null; finishNotify(animation, record); }
    else if (!record.finishTask) {
      const task = { cancelled: false };
      record.finishTask = task;
      microtask(() => { if (task.cancelled) return; record.finishTask = null; finishNotify(animation, record); });
    }
  }
  // https://drafts.csswg.org/web-animations-1/#update-an-animations-finished-state
  function updateFinished(animation, record, seek, synchronous) {
    const unconstrained = currentTime(record, !seek);
    if (unconstrained !== null && record.start !== null && record.task === null) applyFinishedHold(record, unconstrained, seek);
    record.previousTime = currentTime(record);
    const finished = playState(record) === 'finished';
    if (finished && record.finished.state === 'pending') scheduleFinishNotify(animation, record, synchronous);
    if (!finished && record.finished.state === 'resolved') record.finished = deferred(false);
  }
  function resetPendingTasks(animation, record) {
    if (record.task === null) return;
    record.task = null;
    applyPendingRate(record);
    reject(record.ready);
    record.ready = deferred(true, animation);
  }
  function silentlySetCurrentTime(record, seek, prefix) {
    if (seek === null) { if (currentTime(record) !== null) throw new ErrorType(`${prefix}currentTime may not be changed from resolved to unresolved`); return false; }
    const active = timelineActive(record.timeline);
    if (record.hold !== null || record.start === null || !active || record.rate === 0) record.hold = seek;
    else record.start = timelineTime(record.timeline) - seek / record.rate;
    if (!active) record.start = null;
    record.previousTime = null;
    return true;
  }
  function setCurrentTime(animation, record, seek, prefix) {
    if (!silentlySetCurrentTime(record, seek, prefix)) return;
    if (record.task === 'pause') { record.hold = seek; applyPendingRate(record); record.start = null; record.task = null; settle(record.ready, animation); }
    updateFinished(animation, record, true, false);
  }
  // Auto-rewind: the start (or the end, reversed) when the current time is outside the effect.
  function rewindSeek(rate, time, end, prefix) {
    if (rate >= 0 && (time === null || time < 0 || time >= end)) return 0;
    if (rate < 0 && (time === null || time <= 0 || time > end)) {
      if (end === Infinity) throw invalidState(prefix, 'Cannot play reversed Animation with infinite target effect end.');
      return end;
    }
    return null;
  }
  // https://drafts.csswg.org/web-animations-1/#playing-an-animation-section
  function playInitialSeek(record, rewind, rate, time, end, prefix) {
    const seek = rewind ? rewindSeek(rate, time, end, prefix) : null;
    if (seek === null && record.start === null && time === null) return 0;
    return seek;
  }
  function play(animation, record, rewind, prefix) {
    const abortedPause = record.task === 'pause', rate = effectiveRate(record), time = currentTime(record), end = effectEnd(record);
    const seek = playInitialSeek(record, rewind, rate, time, end, prefix);
    if (seek !== null) record.hold = seek;
    if (record.hold !== null) record.start = null;
    let pendingReady = false;
    if (record.task !== null) { record.task = null; pendingReady = true; }
    if (record.hold === null && seek === null && !abortedPause && record.pendingRate === null) return;
    if (!pendingReady) record.ready = deferred(false);
    record.task = 'play';
    updateFinished(animation, record, false, false);
  }
  function pause(animation, record, prefix) {
    if (record.task === 'pause' || playState(record) === 'paused') return;
    let seek = null;
    if (currentTime(record) === null) {
      if (effectiveRate(record) >= 0) seek = 0;
      else { if (effectEnd(record) === Infinity) throw invalidState(prefix, 'Cannot play reversed Animation with infinite target effect end.'); seek = effectEnd(record); }
    }
    if (seek !== null) record.hold = seek;
    let pendingReady = false;
    if (record.task === 'play') { record.task = null; pendingReady = true; }
    if (!pendingReady) record.ready = deferred(false);
    record.task = 'pause';
    updateFinished(animation, record, false, false);
  }
  function commitPending(animation, record, ready) {
    const task = record.task;
    record.task = null;
    if (task === 'play') {
      if (record.hold !== null) {
        applyPendingRate(record);
        record.start = record.rate === 0 ? ready : ready - record.hold / record.rate;
        if (record.rate !== 0) record.hold = null;
      } else if (record.start !== null && record.pendingRate !== null) {
        const match = (ready - record.start) * record.rate;
        applyPendingRate(record);
        if (record.rate === 0) record.hold = match;
        record.start = record.rate === 0 ? ready : ready - match / record.rate;
      }
    } else {
      if (record.start !== null && record.hold === null) record.hold = (ready - record.start) * record.rate;
      applyPendingRate(record);
      record.start = null;
    }
    settle(record.ready, animation);
    updateFinished(animation, record, false, false);
  }
  function cancel(animation, record) {
    if (record.css) record.css.cancelTime = currentTime(record);
    if (playState(record) !== 'idle') {
      resetPendingTasks(animation, record);
      reject(record.finished);
      record.finished = deferred(false);
      queueEvent(animation, record, playbackEvent('cancel', null, timelineTime(record.timeline)), null);
    }
    record.hold = null;
    record.start = null;
    if (record.css) cssSample(record);
  }
  function setEffect(animation, record, effect) {
    if (effect === record.effect) return;
    if (effect !== null) { const previous = effects.get(effect).animation; if (previous) setEffect(previous, animations.get(previous), null); }
    if (record.effect) { const old = effects.get(record.effect); old.animation = null; index(animation, old.target, null); }
    record.effect = effect;
    if (effect) { const next = effects.get(effect); next.animation = animation; index(animation, null, next.target); }
    updateFinished(animation, record, false, false);
  }
  // Animations by effect target, for getAnimations() and the effect stack.
  function index(animation, from, to) {
    // Plain loops: the page may replace Array.prototype members (turbo-dom#199).
    const find = (entries) => { for (let at = 0; at < entries.length; at++) if (entries[at] === animation) return at; return -1; };
    if (from) { const entries = targets.get(from); if (entries) { const at = find(entries); if (at >= 0) { for (let i = at; i + 1 < entries.length; i++) entries[i] = entries[i + 1]; entries.length--; } } }
    if (to) { let entries = targets.get(to); if (!entries) targets.set(to, entries = []); if (find(entries) < 0) push(entries, animation); }
    if (trackTargetOwners) Native('target', animation, to, realmDocument);
    // The targets' computed styles change with their animations (turbo-test#125: drop reuse).
    if (ns.invalidateAnimatedStyles) ns.invalidateAnimatedStyles(from, to);
  }
  // https://drafts.csswg.org/web-animations-1/#removing-replaced-animations
  function replaceable(record) {
    return record.replace === 'active' && record.effect && timelines.get(record.timeline || {}) && playState(record) === 'finished' && effects.get(record.effect).target && effectState(record).activeTime !== null;
  }
  function removeReplaced() {
    const candidates = sortBy(intrinsic.filter(list(), animation => { const record = animations.get(animation); return record.timeline && replaceable(record); }), animation => animations.get(animation).seq);
    for (let i = 0; i < candidates.length; i++) {
      const record = animations.get(candidates[i]), effect = effects.get(record.effect);
      const properties = effect.frames.order;
      if (!properties.length) continue;
      let covered = true;
      for (let p = 0; p < properties.length && covered; p++) {
        let replaced = false;
        for (let j = i + 1; j < candidates.length && !replaced; j++) {
          const later = effects.get(animations.get(candidates[j]).effect);
          if (later.target !== effect.target || later.pseudo !== effect.pseudo || !later.frames.byProperty[properties[p]]) continue;
          replaced = true;
        }
        covered = replaced;
      }
      if (!covered) continue;
      record.replace = 'removed';
      queueEvent(candidates[i], record, playbackEvent('remove', currentTime(record), timelineTime(record.timeline)), timelineTime(record.timeline));
    }
  }
  function frameUpdate() {
    frameRequested = false;
    if (ns.smilFrame && ns.smilHasLive && ns.smilHasLive()) ns.smilFrame(clock());
    const ordered = sortBy(list(), animation => animations.get(animation).seq);
    for (let i = 0; i < ordered.length; i++) {
      const record = animations.get(ordered[i]);
      if (!timelineActive(record.timeline)) continue;
      updateFinished(ordered[i], record, false, false);
    }
    // CSS events queue in composite order: transitions, then CSS animations, each by owner.
    const css = byComposite(intrinsic.filter(ordered, animation => { const record = animations.get(animation); return !!record.css && timelineActive(record.timeline); }));
    for (let i = 0; i < css.length; i++) cssSample(animations.get(css[i]));
    removeReplaced();
  }
  function frameDispatch() {
    const pending = intrinsic.splice(queue, 0, queue.length);
    sortBy(pending, entry => entry.time === null ? -Infinity : entry.time);
    for (let i = 0; i < pending.length; i++) Native('dispatch', pending[i].animation, pending[i].event);
  }
  function frameCommit() {
    const ordered = sortBy(list(), animation => animations.get(animation).seq);
    for (let i = 0; i < ordered.length; i++) {
      const record = animations.get(ordered[i]);
      if (record.task !== null && timelineActive(record.timeline)) commitPending(ordered[i], record, timelineTime(record.timeline));
    }
    prune();
    schedule();
  }

  // ---- effect stack and computed style ------------------------------------------------------
  function fontSize(read) { const match = intrinsic.exec(/^([\d.]+)px$/, read('font-size')); return match ? +match[1] : 16; }
  // The animated value of one property on an element through its effect stack.
  function stackValue(stack, property, base, context) {
    let value = base;
    for (let i = 0; i < stack.length; i++) {
      const entry = stack[i], frames = entry.effect.frames.byProperty[property];
      if (!frames) continue;
      value = effectValue(entry, frames, property, value, context);
    }
    return value;
  }
  // https://drafts.csswg.org/web-animations-1/#the-effect-value-of-a-keyframe-animation-effect
  function effectValueResolved(frames, underlying) {
    const resolved = intrinsic.map(frames, frame => ({ offset: frame.offset, text: frame.text, composite: frame.composite, easing: frame.easing, value: null }));
    if (resolved[0].offset !== 0) { for (let index = resolved.length; index > 0; index--) resolved[index] = resolved[index - 1]; resolved[0] = { offset: 0, easing: x => x, value: underlying }; }
    if (resolved[resolved.length - 1].offset !== 1) push(resolved, { offset: 1, easing: x => x, value: underlying });
    return resolved;
  }
  function effectValue(entry, frames, property, underlying, context) {
    const progress = entry.progress;
    if (progress === null) return underlying;
    const effectComposite = entry.effect.composite;
    const keyframe = frame => frame.value || (frame.value = compose(property, underlying, parseValue(property, frame.text, context), frame.composite === 'auto' ? effectComposite : frame.composite));
    const resolved = effectValueResolved(frames, underlying);
    const zeros = intrinsic.filter(resolved, frame => frame.offset === 0), ones = intrinsic.filter(resolved, frame => frame.offset === 1);
    if (progress < 0 && zeros.length > 1) return keyframe(zeros[0]);
    if (progress >= 1 && ones.length > 1) return keyframe(ones[ones.length - 1]);
    let start = 0;
    if (progress >= 0) for (let i = 0; i < resolved.length; i++) if (resolved[i].offset <= progress && resolved[i].offset < 1) start = i;
    const end = min(start + 1, resolved.length - 1);
    const from = resolved[start], to = resolved[end];
    const distance = to.offset === from.offset ? 0 : (progress - from.offset) / (to.offset - from.offset);
    const eased = from.easing(distance, false);
    return interpolate(property, keyframe(from), keyframe(to), eased);
  }
  function effectStackEntry(animation, element, limit) {
    const record = animations.get(animation);
    if (!record.effect || (record.replace === 'removed' && animation !== limit)) return null;
    const effect = effects.get(record.effect);
    if (effect.target !== element || effect.pseudo !== null) return null;
    if (limit && record.seq > animations.get(limit).seq) return null;
    const state = timingAt(effect.timing, currentTime(record), record.rate < 0);
    if (state.activeTime === null) return null;
    return { record, effect, progress: state.progress };
  }
  function effectStack(element, limit) {
    const entries = targets.get(element);
    if (!entries || !entries.length) return null;
    const stack = [];
    for (let i = 0; i < entries.length; i++) { const entry = effectStackEntry(entries[i], element, limit); if (entry) push(stack, entry); }
    return stack.length ? sortBy(stack, entry => entry.record.seq) : null;
  }
  function stackResultProperties(stack) {
    const properties = [];
    for (let i = 0; i < stack.length; i++) for (let j = 0; j < stack[i].effect.frames.order.length; j++) { const name = stack[i].effect.frames.order[j]; if (!contains(properties, name)) push(properties, name); }
    // 'color' first (currentColor resolves against it), the rest in order.
    if (contains(properties, 'color') && properties[0] !== 'color') { let at = 0; while (properties[at] !== 'color') at++; for (; at > 0; at--) properties[at] = properties[at - 1]; properties[0] = 'color'; }
    return properties;
  }
  function stackResult(stack, read, inherited) {
    const properties = stackResultProperties(stack);
    let current = null;
    const underlyingText = property => { const text = read(property); if (text !== '') return text; if (INHERITED[property]) { const value = inherited(property); if (value) return value; } return initialValue(property); };
    const context = {
      fontSize: fontSize(read),
      currentColor: () => current || parseColor(underlyingText('color'), { currentColor: () => ({ kind: 'color', r: 0, g: 0, b: 0, a: 1 }) }),
    };
    const out = [];
    for (let i = 0; i < properties.length; i++) {
      const property = properties[i];
      const colorContext = property === 'color' ? { fontSize: context.fontSize, currentColor: () => parseColor(inherited('color') || 'rgb(0, 0, 0)', { currentColor: () => null }) } : context;
      const base = parseValue(property, underlyingText(property), colorContext) || { kind: 'discrete', text: '' };
      const value = stackValue(stack, property, base, colorContext);
      if (property === 'color' && value.kind === 'color') current = value;
      push(out, [property, serializeValue(property, value)]);
    }
    return out;
  }
  let suppressStyle = false;
  // Whether any animation targets `element`: its computed style follows the timeline, so
  // getComputedStyle never reuses it (turbo-test#125).
  ns.hasAnimations = function (element) { const entries = targets.get(element); return !!(entries && entries.length); };
  function ownCustomFramesActive(element){
      const indexed=targets.get(element)||[];
      for(let i=0;i<indexed.length;i++){
        const record=animations.get(indexed[i]),effect=record.effect&&effects.get(record.effect);
        if(effect&&intrinsic.some(effect.frames.order,name=>intrinsic.slice(name,0,2)==='--')&&effectStackEntry(indexed[i],element,null))return true;
      }
      return false;
  }
  function ownCssCustomDeclared(element,namesText){
      const names=cssAnimationNames(namesText||'');
      for(let i=0;i<names.length;i++){
        const rule=names[i]!==null&&keyframesRule(names[i],element);
        if(rule)for(let j=0;j<rule.length;j++)if(intrinsic.some(rule[j].values,pair=>intrinsic.slice(pair[0],0,2)==='--'))return true;
      }
    return false;
  }
  ns.effectOwnCustomUncertain=function(element,namesText){
    if(!animationPresentationOn)return false;
    if(ownCustomFramesActive(element))return true;
    return cssAnimationsOn&&ownCssCustomDeclared(element,namesText);
  };
  // `transform` resolves to the matrix the declared function list computes to (Chrome 156:
  // matrix(...) for a 2D list, matrix3d(...) for any 3D function; `none` for an empty list).
  // Percentage translates resolve against the border box (width for X, height for Y) from
  // `ns.layoutUsedSize(element)`; lengths against `fontSizePx` for `em` (the embedder also
  // reports it there, else 16 as a safe default). Returns null to keep the declared text:
  // unparseable, or percentages / ems with no layout box (turbo-dom#353).
  function layoutBox(element) {
    let box = null;
    try { if (typeof ns.layoutUsedSize === 'function' && element) box = ns.layoutUsedSize(element); } catch (e) {}
    return box;
  }
  // One finite entry of the layout's used-size report, else null.
  const boxMetric = (box, index) => box && isFinite(+box[index]) ? +box[index] : null;
  ns.resolveTransform = function (text, element, fontSizePx) {
    if (typeof text !== 'string') return null;
    if (intrinsic.test(/^\s*$/, text)) return text;
    if (intrinsic.test(/^\s*none\s*$/i, text)) return 'none';
    // Resolve context-independent lists before asking the host for a used box.
    const absolute = parseResolvedTransform(text, NaN, null, null, true);
    const resolved = absolute === null ? null : resolvedTransformText(absolute);
    if (resolved !== null) return resolved;
    const box = layoutBox(element);
    // turbo-dom#373: the layout reports the used font size as `box[4]` (the fifth entry,
    // added for em resolution in #353); prefer it, so an element with an inherited
    // font-size resolves `em` against the inherited value — not the declared one, which
    // may not be set yet on this element's `decl['font-size']`. Fall back to the caller's
    // `fontSizePx` (the element's declared font-size, if any), else Chrome's initial 16.
    const layoutEm = boxMetric(box, 4);
    const em = layoutEm !== null ? layoutEm : isFinite(+fontSizePx) ? +fontSizePx : 16;
    const borderW = boxMetric(box, 0);
    const borderH = boxMetric(box, 1);
    const list = parseResolvedTransform(text, em, borderW, borderH);
    return list === null ? null : resolvedTransformText(list);
  };
  function resolvedTransformText(list) {
    if (!list.length) return 'none';
    const matrix = listMatrix(list);
    for (let i = 0; i < matrix.length; i++) if (!isFinite(matrix[i])) return null;
    // Blink's matrix serialization snaps components under ~1e-6 to zero, so trig-driven
    // neighbours of a right angle (`rotateX(90deg) rotateY(45deg)`) do not leak as `6e-17`.
    for (let i = 0; i < 16; i++) if (abs(matrix[i]) < 1e-6) matrix[i] = 0;
    return serializeTransformMatrix(matrix, list);
  }
  function serializeTransformMatrix(m, list) {
    let three = false;
    for (let i = 0; i < list.length; i++) if (list[i].three) { three = true; break; }
    if (!three && flat(m)) return `matrix(${intrinsic.join(intrinsic.map([m[0], m[1], m[4], m[5], m[12], m[13]], format), ', ')})`;
    return `matrix3d(${intrinsic.join(intrinsic.map(m, format), ', ')})`;
  }
  // Parse a transform text into primitives whose `v` is already resolved to px / radians /
  // numbers. Returns null if a percentage translate has no containing-block measure or any
  // token is unparseable; `[]` for `none`.
  function parseResolvedTransform(text, em, borderW, borderH, absoluteOnly) {
    const trimmed = intrinsic.trim(text);
    if (intrinsic.test(/^none$/i, trimmed)) return [];
    const pattern = /\s*([a-zA-Z0-9]+)\(([^()]*)\)\s*/y;
    const list = [];
    let at = 0;
    while (at < trimmed.length) {
      pattern.lastIndex = at;
      const match = intrinsic.exec(pattern, trimmed);
      if (!match) return null;
      at = pattern.lastIndex;
      const name = intrinsic.toLowerCase(match[1]);
      const args = intrinsic.map(intrinsic.split(match[2], ','), part => intrinsic.trim(part));
      const fn = resolvedFunction(name, args, em, borderW, borderH, absoluteOnly);
      if (!fn) return null;
      push(list, fn);
    }
    return list;
  }
  // translate*() argument counts, the border-box measure each percentage resolves against
  // (0: none) and the primitive.
  const RESOLVED_TRANSLATES = { __proto__: null,
    translate: { min: 1, max: 2, bases: (w, h) => [w, h], build: translateXY },
    translatex: { min: 1, max: 1, bases: w => [w], build: translateX },
    translatey: { min: 1, max: 1, bases: (w, h) => [h], build: translateY },
    translatez: { min: 1, max: 1, bases: () => [0], build: translateZ },
    translate3d: { min: 3, max: 3, bases: (w, h) => [w, h, 0], build: translate3d },
  };
  function resolvedFunction(name, args, em, borderW, borderH, absoluteOnly) {
    const count = (a, b) => args.length >= a && args.length <= b;
    const resolveLen = (token, base) => {
      const parsed = parseLength(token, { fontSize: em, absoluteOnly });
      if (!parsed) return null;
      const value = parsed.unit === 'px' ? parsed.value : parsed.unit === '%' && base !== null ? parsed.value / 100 * base : null;
      return value !== null && isFinite(value) ? value : null;
    };
    const lengths = (bases) => {
      const out = [];
      for (let i = 0; i < args.length; i++) {
        const value = resolveLen(args[i], bases[i] === undefined ? null : bases[i]);
        if (value === null) return null;
        push(out, value);
      }
      return out;
    };
    if (name === 'perspective') { if (!count(1, 1)) return null; if (intrinsic.test(/^none$/i, args[0])) return { type: 'perspective', v: [Infinity], three: true }; const d = resolveLen(args[0], null); return d === null || d < 0 ? null : { type: 'perspective', v: [d], three: true }; }
    const translate = RESOLVED_TRANSLATES[name];
    if (translate === undefined) return transformFunction(name, args);
    let v;
    if (!count(translate.min, translate.max) || !(v = lengths(translate.bases(borderW, borderH)))) return null;
    return translate.build(v);
  }
  ns.animatedStyle = function (element, read, inherited, snapshots, ownDisplay, displayImportant) {
    if (suppressStyle) return null;
    cssUpdate(element, read, inherited, snapshots, ownDisplay, displayImportant);
    if (!animationPresentationOn) return null;
    const stack = effectStack(element, null);
    return stack ? stackResult(stack, read, inherited) : null;
  };

  // ---- interfaces ---------------------------------------------------------------------------
  const method = (object, name, fn, length) => define(object, name, { value: make(fn, name, length), writable: true, enumerable: true, configurable: true });
  const accessor = (object, name, get, set) => define(object, name, { get: make(get, 'get ' + name, 0), set: set ? make(set, 'set ' + name, 1) : undefined, enumerable: true, configurable: true });
  function finishInterface(constructor, delegate, name, parent, parentPrototype) {
    constructor.prototype = delegate.prototype;
    define(delegate.prototype, 'constructor', { value: constructor, writable: true, configurable: true });
    define(constructor, 'prototype', { writable: false });
    define(delegate.prototype, Symbol.toStringTag, { value: name, configurable: true });
    if (parent) setPrototype(constructor, parent);
    if (parentPrototype) setPrototype(delegate.prototype, parentPrototype);
    define(g, name, { value: constructor, writable: true, configurable: true });
  }
  // Own-key order as Chrome's IDL lists them, constructor and @@toStringTag last.
  function reorder(prototype, names) {
    const all = intrinsic.concat(names, ['constructor']);
    for (let i = 0; i < all.length; i++) { const descriptor = getOwnDescriptor(prototype, all[i]); if (!descriptor) continue; delete prototype[all[i]]; define(prototype, all[i], descriptor); }
    const tag = getOwnDescriptor(prototype, Symbol.toStringTag); delete prototype[Symbol.toStringTag]; define(prototype, Symbol.toStringTag, tag);
  }
  const requireNew = (target, name) => { if (!target) throw new ErrorType(`${constructing(name)}Please use the 'new' operator, this DOM object constructor cannot be called as a function.`); };
  const illegalConstructor = name => { const delegate = function () { requireNew(new.target, name); throw new ErrorType(`${constructing(name)}Illegal constructor`); }; return delegate; };

  // AnimationTimeline / DocumentTimeline
  const AnimationTimelineDelegate = illegalConstructor('AnimationTimeline');
  const AnimationTimeline = make(AnimationTimelineDelegate, 'AnimationTimeline', 0, true, true, false);
  finishInterface(AnimationTimeline, AnimationTimelineDelegate, 'AnimationTimeline', null, null);
  accessor(AnimationTimelineDelegate.prototype, 'currentTime', function () { timelineRecord(this); return timelineTime(this); });
  accessor(AnimationTimelineDelegate.prototype, 'duration', function () { timelineRecord(this); return null; });
  const TimelineDelegate = function DocumentTimeline(options) {
    requireNew(new.target, 'DocumentTimeline');
    const prefix = constructing('DocumentTimeline');
    const input = dictionary(options, prefix, 'DocumentTimelineOptions');
    const value = input === null ? undefined : input.originTime;
    const origin = value === undefined ? 0 : finite(value, member(prefix, 'originTime', 'DocumentTimelineOptions'));
    timelines.set(this, { document: realmDocument, origin });
  };
  const DocumentTimeline = make(TimelineDelegate, 'DocumentTimeline', 0, true, true, false);
  finishInterface(DocumentTimeline, TimelineDelegate, 'DocumentTimeline', AnimationTimeline, AnimationTimelineDelegate.prototype);

  // AnimationEffect / KeyframeEffect
  const AnimationEffectDelegate = illegalConstructor('AnimationEffect');
  const AnimationEffect = make(AnimationEffectDelegate, 'AnimationEffect', 0, true, true, false);
  finishInterface(AnimationEffect, AnimationEffectDelegate, 'AnimationEffect', null, null);
  // Script play state / timing / keyframes override the CSS animation's own properties
  // (Blink's CSSAnimation ignored-properties bits): later animation-* changes leave them alone.
  const scriptPlayState = record => { if (record.css) record.css.scriptPlayState = true; };
  const ownerTouched = effect => { if (effect.animation) { const record = animations.get(effect.animation); updateFinished(effect.animation, record, false, false); track(effect.animation); } };
  method(AnimationEffectDelegate.prototype, 'getTiming', function () {
    const timing = effectRecord(this).timing;
    return { delay: timing.delay, direction: timing.direction, duration: timing.duration, easing: timing.easing, endDelay: timing.endDelay, fill: timing.fill, iterationStart: timing.iterationStart, iterations: timing.iterations };
  }, 0);
  method(AnimationEffectDelegate.prototype, 'getComputedTiming', function () {
    const effect = effectRecord(this), timing = effect.timing;
    const record = effect.animation ? animations.get(effect.animation) : null;
    const local = record ? currentTime(record) : null;
    const state = timingAt(timing, local, record ? record.rate < 0 : false);
    return { delay: timing.delay, direction: timing.direction, duration: state.duration, easing: timing.easing, endDelay: timing.endDelay, fill: timing.fill === 'auto' ? 'none' : timing.fill, iterationStart: timing.iterationStart, iterations: timing.iterations, activeDuration: state.active, currentIteration: state.iteration, endTime: state.end, localTime: local, progress: state.progress };
  }, 0);
  method(AnimationEffectDelegate.prototype, 'updateTiming', function (timing) {
    const effect = effectRecord(this), prefix = executing('updateTiming', 'AnimationEffect');
    const input = dictionary(timing, prefix, 'OptionalEffectTiming');
    const update = readTiming(input, prefix, 'OptionalEffectTiming', true);
    validateTiming(update, prefix);
    for (const key in update) { effect.timing[key] = update[key]; if (effect.css) effect.css.timing[key] = true; }
    ownerTouched(effect);
  }, 0);
  function readEffectOptions(options, prefix) {
    // (unrestricted double or KeyframeEffectOptions): dictionaries for objects and nullish.
    if (options !== undefined && options !== null && !objectLike(options)) {
      const timing = readTiming(null, prefix, 'EffectTiming', false);
      timing.duration = +options;
      return { timing, composite: 'replace', pseudo: null, input: null };
    }
    const input = options === undefined || options === null ? null : options;
    const timing = readTiming(input, prefix, 'EffectTiming', false);
    let composite = 'replace', pseudo = null, value;
    if (input !== null && (value = input.composite) !== undefined) composite = enumeration(value, COMPOSITE, prefix, 'composite', 'KeyframeEffectOptions', 'CompositeOperation');
    if (input !== null && (value = input.pseudoElement) !== undefined && value !== null) pseudo = string(value);
    return { timing, composite, pseudo, input };
  }
  function pseudoElement(value, prefix) {
    if (value === null) return null;
    const normalized = Native('pseudo', value);
    if (normalized === null) throw new Exception(`${prefix}${value} is a syntactically invalid pseudo-element`, 'SyntaxError');
    return normalized;
  }
  function createEffect(effect, target, keyframes, options, prefix, extra, trusted) {
    const parsed = readEffectOptions(options, prefix);
    const more = extra ? extra(parsed.input) : null;
    validateTiming(parsed.timing, prefix);
    const pseudo = pseudoElement(parsed.pseudo, prefix);
    const frames = processKeyframes(keyframes, prefix, trusted);
    const record = { __proto__: null, target, pseudo, composite: parsed.composite, timing: parsed.timing, keyframes: frames, frames: propertyFrames(frames), animation: null };
    effects.set(effect, record);
    return more;
  }
  function keyframeEffectClone(dest, source, prefix) {
    if (!source || !(source.frames)) throw new ErrorType(`${prefix}parameter 1 is not of type 'KeyframeEffect'.`);
    const timing = create(null); for (const key in source.timing) timing[key] = source.timing[key];
    effects.set(dest, { __proto__: null, target: source.target, pseudo: source.pseudo, composite: source.composite, timing, keyframes: source.keyframes, frames: source.frames, animation: null });
  }
  const KeyframeEffectDelegate = function KeyframeEffect(target, keyframes, options) {
    requireNew(new.target, 'KeyframeEffect');
    const prefix = constructing('KeyframeEffect');
    if (!arguments.length) throw new ErrorType(`${prefix}1 argument required, but only 0 present.`);
    if (arguments.length === 1) { keyframeEffectClone(this, objectLike(target) ? effects.get(target) : undefined, prefix); return; }
    if (target !== null && target !== undefined && !isElement(target)) throw new ErrorType(`${prefix}parameter 1 is not of type 'Element'.`);
    if (keyframes !== null && keyframes !== undefined && !objectLike(keyframes)) throw new ErrorType(`${prefix}parameter 2 is not of type 'object'.`);
    createEffect(this, target === undefined ? null : target, keyframes, options, prefix);
  };
  const KeyframeEffect = make(KeyframeEffectDelegate, 'KeyframeEffect', 1, true, true, false);
  finishInterface(KeyframeEffect, KeyframeEffectDelegate, 'KeyframeEffect', AnimationEffect, AnimationEffectDelegate.prototype);
  const KP = KeyframeEffectDelegate.prototype;
  accessor(KP, 'target', function () { return effectRecord(this).target; }, function (value) {
    const effect = effectRecord(this);
    if (value !== null && value !== undefined && !isElement(value)) throw new ErrorType(`${setting('target', 'KeyframeEffect')}Failed to convert value to 'Element'.`);
    const next = value === undefined ? null : value;
    if (effect.animation) index(effect.animation, effect.target, next);
    effect.target = next;
    effect.inspectionModified = true;
    ownerTouched(effect);
  });
  accessor(KP, 'pseudoElement', function () { return effectRecord(this).pseudo; }, function (value) {
    const effect = effectRecord(this);
    effect.pseudo = pseudoElement(value === null ? null : string(value), setting('pseudoElement', 'KeyframeEffect'));
    effect.inspectionModified = true;
    ownerTouched(effect);
  });
  accessor(KP, 'composite', function () { return effectRecord(this).composite; }, function (value) {
    const effect = effectRecord(this), text = string(value);
    if (intrinsic.indexOf(COMPOSITE, text) >= 0) { effect.composite = text; effect.inspectionModified = true; }
  });
  method(KP, 'getKeyframes', function () {
    const effect = effectRecord(this), out = [];
    for (let i = 0; i < effect.keyframes.length; i++) {
      const frame = effect.keyframes[i], object = { offset: frame.offset, easing: frame.easing, composite: frame.composite };
      const values = keyframeOrder(frame);
      for (let j = 0; j < values.length; j++) {
        // CSS models omit custom tokens here; script-created keyframes expose them.
        if (effect.css && !effect.css.frames && intrinsic.slice(values[j].css, 0, 2) === '--') continue;
        object[values[j].idl] = values[j].text;
      }
      object.computedOffset = frame.computed;
      push(out, object);
    }
    return out;
  }, 0);
  method(KP, 'setKeyframes', function (keyframes) {
    const effect = effectRecord(this), prefix = executing('setKeyframes', 'KeyframeEffect');
    if (!arguments.length) throw new ErrorType(`${prefix}1 argument required, but only 0 present.`);
    if (keyframes !== null && keyframes !== undefined && !objectLike(keyframes)) throw new ErrorType(`${prefix}parameter 1 is not of type 'object'.`);
    const frames = processKeyframes(keyframes, prefix);
    effect.keyframes = frames; effect.frames = propertyFrames(frames);
    if (effect.css) effect.css.frames = true;
    ownerTouched(effect);
  }, 1);

  // AnimationPlaybackEvent
  const eventRecord = value => { const record = objectLike(value) ? events.get(value) : undefined; if (!record) throw illegal(); return record; };
  const PlaybackDelegate = function AnimationPlaybackEvent(type, init) {
    requireNew(new.target, 'AnimationPlaybackEvent');
    const prefix = constructing('AnimationPlaybackEvent');
    if (!arguments.length) throw new ErrorType(`${prefix}1 argument required, but only 0 present.`);
    const name = string(type);
    const input = dictionary(init, prefix, 'AnimationPlaybackEventInit');
    const read = key => input === null ? undefined : input[key];
    const eventInit = { __proto__: null, bubbles: !!read('bubbles'), cancelable: !!read('cancelable'), composed: !!read('composed') };
    const time = (key) => { const value = read(key); return value === undefined || value === null ? null : finite(value, member(prefix, key, 'AnimationPlaybackEventInit')); };
    const current = time('currentTime'), timeline = time('timelineTime');
    const event = construct(EventType, [name, eventInit], new.target);
    events.set(event, { currentTime: current, timelineTime: timeline });
    return event;
  };
  const AnimationPlaybackEvent = make(PlaybackDelegate, 'AnimationPlaybackEvent', 1, true, true, false);
  finishInterface(AnimationPlaybackEvent, PlaybackDelegate, 'AnimationPlaybackEvent', EventType, EventType.prototype);
  accessor(PlaybackDelegate.prototype, 'currentTime', function () { return eventRecord(this).currentTime; });
  accessor(PlaybackDelegate.prototype, 'timelineTime', function () { return eventRecord(this).timelineTime; });

  // AnimationEvent / TransitionEvent (turbo-dom#313): the events of CSS animations and
  // transitions. The init dictionary converts its EventInit members, then its own in code-unit
  // order: `animation` (an Animation or null), the name, `elapsedTime` (a restricted double)
  // and `pseudoElement`. `pseudoTarget` is null: no pseudo-element runs a CSS animation here.
  const cssEvents = store();
  function cssEventInit(input, prefix, dictionaryName, names) {
    const read = key => input === null ? undefined : input[key];
    const out = { name: '', elapsed: 0, pseudo: '', animation: null };
    for (let i = 0; i < names.length; i++) {
      const key = names[i], value = read(key);
      if (value === undefined) continue;
      if (key === 'animation') {
        if (value !== null && !(objectLike(value) && animations.has(value))) throw new ErrorType(`${member(prefix, key, dictionaryName)}Failed to convert value to 'Animation'.`);
        out.animation = value;
      } else if (key === 'elapsedTime') out.elapsed = finite(value, member(prefix, key, dictionaryName));
      else if (key === 'pseudoElement') out.pseudo = string(value);
      else out.name = string(value);
    }
    return out;
  }
  const cssEventInterface = (name, nameMember, names) => {
    const delegate = function (type, init) {
      requireNew(new.target, name);
      const prefix = constructing(name);
      if (!arguments.length) throw new ErrorType(`${prefix}1 argument required, but only 0 present.`);
      const text = string(type);
      const input = dictionary(init, prefix, name + 'Init');
      const read = key => input === null ? undefined : input[key];
      const eventInit = { __proto__: null, bubbles: !!read('bubbles'), cancelable: !!read('cancelable'), composed: !!read('composed') };
      const record = cssEventInit(input, prefix, name + 'Init', names);
      const event = construct(EventType, [text, eventInit], new.target);
      record.kind = name;
      cssEvents.set(event, record);
      return event;
    };
    const constructor = make(delegate, name, 1, true, true, false);
    finishInterface(constructor, delegate, name, EventType, EventType.prototype);
    const own = value => { const record = objectLike(value) ? cssEvents.get(value) : undefined; if (!record || record.kind !== name) throw illegal(); return record; };
    accessor(delegate.prototype, nameMember, function () { return own(this).name; });
    accessor(delegate.prototype, 'elapsedTime', function () { return own(this).elapsed; });
    accessor(delegate.prototype, 'pseudoElement', function () { return own(this).pseudo; });
    accessor(delegate.prototype, 'animation', function () { return own(this).animation; });
    accessor(delegate.prototype, 'pseudoTarget', function () { own(this); return null; });
    reorder(delegate.prototype, [nameMember, 'elapsedTime', 'pseudoElement', 'animation']);
    // Blink installs pseudoTarget after the constructor.
    const target = getOwnDescriptor(delegate.prototype, 'pseudoTarget'), tag = getOwnDescriptor(delegate.prototype, Symbol.toStringTag);
    delete delegate.prototype.pseudoTarget; delete delegate.prototype[Symbol.toStringTag];
    define(delegate.prototype, 'pseudoTarget', target); define(delegate.prototype, Symbol.toStringTag, tag);
    return constructor;
  };
  const AnimationEventType = cssEventInterface('AnimationEvent', 'animationName', ['animation', 'animationName', 'elapsedTime', 'pseudoElement']);
  const TransitionEventType = cssEventInterface('TransitionEvent', 'propertyName', ['animation', 'elapsedTime', 'propertyName', 'pseudoElement']);
  // A trusted CSS event as Chrome dispatches it: bubbling and cancelable, not composed;
  // `elapsed` in milliseconds.
  function cssEvent(type, record, elapsed) {
    const css = record.css, animation = css.kind === CSS_ANIMATION;
    const event = construct(EventType, [type, { __proto__: null, bubbles: true, cancelable: true }], animation ? AnimationEventType : TransitionEventType);
    cssEvents.set(event, { kind: animation ? 'AnimationEvent' : 'TransitionEvent', name: animation ? css.name : css.property, elapsed: elapsed / 1000, pseudo: '', animation: css.animation });
    return event;
  }

  // Animation
  function newAnimation(object, effect, timeline) {
    const record = { __proto__: null, timeline, effect: null, start: null, hold: null, rate: 1, pendingRate: null, task: null, ready: null, finished: deferred(false), previousTime: null, id: '', replace: 'active', seq: ++sequence, finishTask: null, handlers: create(null), range: [null, null], inspectionModified: false };
    record.ready = deferred(true, object);
    animations.set(object, record);
    if (effect) setEffect(object, record, effect);
    return record;
  }
  const AnimationDelegate = function Animation(effect, timeline) {
    requireNew(new.target, 'Animation');
    const prefix = constructing('Animation');
    if (effect !== undefined && effect !== null && !(objectLike(effect) && effects.has(effect))) throw new ErrorType(`${prefix}parameter 1 is not of type 'AnimationEffect'.`);
    if (timeline !== undefined && timeline !== null && !(objectLike(timeline) && timelines.has(timeline))) throw new ErrorType(`${prefix}parameter 2 is not of type 'AnimationTimeline'.`);
    const object = construct(TargetType, [], new.target);
    newAnimation(object, effect === undefined ? null : effect, timeline === undefined ? defaultTimeline() : timeline);
    return object;
  };
  const Animation = make(AnimationDelegate, 'Animation', 0, true, true, false);
  finishInterface(Animation, AnimationDelegate, 'Animation', TargetType, TargetType.prototype);
  const AP = AnimationDelegate.prototype;
  const mutate = (animation, record, operation) => { const result = operation(); record.inspectionModified = true; track(animation); return result; };
  accessor(AP, 'effect', function () { return animationRecord(this).effect; }, function (value) {
    const record = animationRecord(this);
    if (value !== null && value !== undefined && !(objectLike(value) && effects.has(value))) throw new ErrorType(`${setting('effect', 'Animation')}Failed to convert value to 'AnimationEffect'.`);
    mutate(this, record, () => setEffect(this, record, value === undefined ? null : value));
  });
  accessor(AP, 'timeline', function () { return animationRecord(this).timeline; }, function (value) {
    const record = animationRecord(this);
    if (value !== null && value !== undefined && !(objectLike(value) && timelines.has(value))) throw new ErrorType(`${setting('timeline', 'Animation')}Failed to convert value to 'AnimationTimeline'.`);
    const next = value === undefined ? null : value;
    if (next === record.timeline) return;
    record.timeline = next;
    if (record.start !== null) record.hold = null;
    mutate(this, record, () => updateFinished(this, record, false, false));
  });
  accessor(AP, 'startTime', function () { return animationRecord(this).start; }, function (value) {
    const record = animationRecord(this), animation = this;
    const start = value === null ? null : finite(value, setting('startTime', 'Animation'));
    mutate(animation, record, () => {
      if (timelineTime(record.timeline) === null && start !== null) record.hold = null;
      const previous = currentTime(record);
      applyPendingRate(record);
      record.start = start;
      if (start !== null) { if (record.rate !== 0) record.hold = null; } else record.hold = previous;
      if (record.task !== null) { record.task = null; settle(record.ready, animation); }
      updateFinished(animation, record, true, false);
    });
  });
  accessor(AP, 'currentTime', function () { return currentTime(animationRecord(this)); }, function (value) {
    const record = animationRecord(this), prefix = setting('currentTime', 'Animation');
    const seek = value === null ? null : finite(value, prefix);
    mutate(this, record, () => setCurrentTime(this, record, seek, prefix));
  });
  accessor(AP, 'playbackRate', function () { return animationRecord(this).rate; }, function (value) {
    const record = animationRecord(this), prefix = setting('playbackRate', 'Animation');
    const rate = finite(value, prefix);
    mutate(this, record, () => {
      record.pendingRate = null;
      const previous = currentTime(record);
      record.rate = rate;
      if (previous !== null) setCurrentTime(this, record, previous, prefix);
    });
  });
  // A declarative animation's playState / pending flush its owner's style first, as Blink's do.
  const cssOwnerStyle = record => { if (record.css && computedStyle && apply(connectedGetter, record.css.owner, [])) apply(computedStyle, g, [record.css.owner]).opacity; return record; };
  accessor(AP, 'playState', function () { return playState(cssOwnerStyle(animationRecord(this))); });
  accessor(AP, 'replaceState', function () { return animationRecord(this).replace; });
  accessor(AP, 'pending', function () { return cssOwnerStyle(animationRecord(this)).task !== null; });
  accessor(AP, 'id', function () { return animationRecord(this).id; }, function (value) { const record = animationRecord(this); record.id = string(value); });
  for (const type of ['finish', 'cancel', 'remove']) {
    const name = 'on' + type;
    const callback = make(function (event) { const current = animations.get(this).handlers[name]; if (typeof current === 'function') apply(current, this, [event]); }, name, 1);
    accessor(AP, name, function () { const record = animationRecord(this); return record.handlers[name] || null; }, function (value) {
      const record = animationRecord(this), next = objectLike(value) ? value : null, previous = record.handlers[name] || null;
      if (next && !previous) apply(listen, this, [type, callback]);
      if (!next && previous) apply(unlisten, this, [type, callback]);
      record.handlers[name] = next;
    });
  }
  // Promise attributes report a bad receiver as a rejected promise, as Web IDL requires.
  const promised = (receiver, key) => { const record = objectLike(receiver) ? animations.get(receiver) : undefined; return record ? record[key].promise : PromiseType.reject(illegal()); };
  accessor(AP, 'finished', function () { return promised(this, 'finished'); });
  accessor(AP, 'ready', function () { return promised(this, 'ready'); });
  method(AP, 'cancel', function () { const record = animationRecord(this); mutate(this, record, () => cancel(this, record)); }, 0);
  function commitStylesStack(record, effect, animation) {
    const stack = effectStack(effect.target, animation) || [];
    if (record.replace === 'removed' && !intrinsic.some(stack, entry => entry.record === record)) {
      const state = timingAt(effect.timing, currentTime(record), record.rate < 0);
      if (state.activeTime !== null) push(stack, { record, effect, progress: state.progress });
    }
    return stack;
  }
  method(AP, 'commitStyles', function () {
    const record = animationRecord(this), prefix = executing('commitStyles', 'Animation');
    const effect = record.effect ? effects.get(record.effect) : null;
    if (!effect || !effect.target || effect.pseudo !== null) throw new Exception(`${prefix}Animation not associated with a styled element`, 'NoModificationAllowedError');
    const element = effect.target;
    const rendering=rendered(element);
    if(rendering===null)throw new Exception(`${prefix}Cannot prove target renderedness.`, 'NotSupportedError');
    if (!rendering) throw new Exception(`${prefix}Target element is not rendered.`, 'InvalidStateError');
    const stack = commitStylesStack(record, effect, this);
    if (!stack.length) return;
    sortBy(stack, entry => entry.record.seq);
    const base = baseStyle(element);
    const values = stackResult(stack, base.read, base.inherited);
    const style = ns.makeInlineStyleDeclaration(element);
    for (let i = 0; i < values.length; i++) if (effect.frames.byProperty[values[i][0]]) style.setProperty(values[i][0], values[i][1]);
  }, 0);
  method(AP, 'finish', function () {
    const record = animationRecord(this), prefix = executing('finish', 'Animation');
    const rate = effectiveRate(record), end = effectEnd(record);
    if (rate === 0) throw invalidState(prefix, 'Cannot finish Animation with a playbackRate of 0.');
    if (rate > 0 && end === Infinity) throw invalidState(prefix, 'Cannot finish Animation with an infinite target effect end.');
    mutate(this, record, () => {
      applyPendingRate(record);
      const limit = record.rate > 0 ? end : 0;
      silentlySetCurrentTime(record, limit, prefix);
      if (record.start === null && timelineActive(record.timeline)) record.start = timelineTime(record.timeline) - limit / record.rate;
      if (record.task === 'pause' && record.start !== null) { record.hold = null; record.task = null; settle(record.ready, this); }
      if (record.task === 'play' && record.start !== null) { record.task = null; settle(record.ready, this); }
      updateFinished(this, record, true, true);
    });
  }, 0);
  method(AP, 'pause', function () { const record = animationRecord(this); scriptPlayState(record); mutate(this, record, () => pause(this, record, executing('pause', 'Animation'))); }, 0);
  method(AP, 'persist', function () { const record = animationRecord(this); record.replace = 'persisted'; record.inspectionModified = true; }, 0);
  method(AP, 'play', function () { const record = animationRecord(this); scriptPlayState(record); mutate(this, record, () => play(this, record, true, executing('play', 'Animation'))); }, 0);
  method(AP, 'reverse', function () {
    const record = animationRecord(this), prefix = executing('reverse', 'Animation');
    if (!timelineActive(record.timeline)) throw invalidState(prefix, 'Cannot reverse an animation with no active timeline');
    scriptPlayState(record);
    mutate(this, record, () => {
      const original = record.pendingRate;
      record.pendingRate = -effectiveRate(record);
      try { play(this, record, true, prefix); } catch (error) { record.pendingRate = original; throw error; }
    });
  }, 0);
  method(AP, 'updatePlaybackRate', function (rate) {
    const record = animationRecord(this), prefix = executing('updatePlaybackRate', 'Animation');
    if (!arguments.length) throw new ErrorType(`${prefix}1 argument required, but only 0 present.`);
    const value = finite(rate, prefix);
    mutate(this, record, () => {
      const previous = playState(record);
      record.pendingRate = value;
      if (record.task !== null) return;
      if (previous === 'idle' || previous === 'paused' || currentTime(record) === null) applyPendingRate(record);
      else if (previous === 'finished') {
        const unconstrained = currentTime(record, true), time = timelineTime(record.timeline);
        if (unconstrained !== null && time !== null) record.start = value === 0 ? time : time - unconstrained / value;
        applyPendingRate(record);
        updateFinished(this, record, false, false);
      } else play(this, record, false, prefix);
    });
  }, 1);
  accessor(AP, 'overallProgress', function () {
    const record = animationRecord(this), time = currentTime(record);
    if (!record.effect || time === null) return null;
    const end = effectEnd(record);
    if (end === 0) return time < 0 ? 0 : 1;
    return min(max(time / end, 0), 1);
  });
  accessor(AP, 'rangeStart', function () { return rangeObject(animationRecord(this).range[0]); }, function (value) {
    const record = animationRecord(this), prefix = setting('rangeStart', 'Animation');
    record.range[0] = rangeOffset(rangeInput(value, prefix, prefix), prefix, 0);
    record.inspectionModified = true;
    if (record.css && record.css.rangeSet) record.css.rangeSet[0] = true;
  });
  accessor(AP, 'rangeEnd', function () { return rangeObject(animationRecord(this).range[1]); }, function (value) {
    const record = animationRecord(this), prefix = setting('rangeEnd', 'Animation');
    // Chrome 156 reads a range end set without an offset as 1% (its options read 100%).
    record.range[1] = rangeOffset(rangeInput(value, prefix, prefix), prefix, 1);
    record.inspectionModified = true;
    if (record.css && record.css.rangeSet) record.css.rangeSet[1] = true;
  });
  reorder(AP, ['effect', 'timeline', 'startTime', 'currentTime', 'playbackRate', 'rangeStart', 'rangeEnd', 'playState', 'replaceState', 'pending', 'id', 'onfinish', 'oncancel', 'onremove', 'finished', 'ready', 'cancel', 'commitStyles', 'finish', 'pause', 'persist', 'play', 'reverse', 'updatePlaybackRate', 'overallProgress']);
  // CSSAnimation / CSSTransition: the Animation subclasses of declarative animations.
  const cssInterface = (name, member, kind, field) => {
    const delegate = illegalConstructor(name);
    const constructor = make(delegate, name, 0, true, true, false);
    finishInterface(constructor, delegate, name, Animation, AP);
    accessor(delegate.prototype, member, function () { const record = animationRecord(this); if (!record.css || record.css.kind !== kind) throw illegal(); return record.css[field]; });
    reorder(delegate.prototype, [member]);
    return constructor;
  };
  const CSSAnimation = cssInterface('CSSAnimation', 'animationName', 1, 'name');
  const CSSTransition = cssInterface('CSSTransition', 'transitionProperty', 0, 'property');
  reorder(KP, ['target', 'pseudoElement', 'composite', 'getKeyframes', 'setKeyframes']);
  reorder(AnimationEffectDelegate.prototype, ['getComputedTiming', 'getTiming', 'updateTiming']);
  reorder(AnimationTimelineDelegate.prototype, ['currentTime', 'duration']);
  reorder(PlaybackDelegate.prototype, ['currentTime', 'timelineTime']);

  function renderedPath(element,snapshots,own){
    const path=Native('renderingPath',element);
    if(!path)return null;
    setPrototype(path,null);
    let visible=path[1]&&own!=='none';
    for(let index=own?4:3;visible&&index<path.length;index++)if(ns.computedDisplay(path[index],snapshots)==='none')visible=false;
    return Native('renderingPathCurrent',element,path)?visible:null;
  }
  function rendered(element) {
    if (!apply(connectedGetter, element, [])) return false;
    const snapshots=ns.computedSnapshots(),outer=suppressStyle;
    suppressStyle=true;
    try{return renderedPath(element,snapshots,null);}finally{suppressStyle=outer;}
  }
  function renderedFrom(element, snapshots, own) {
    if (!snapshots || !own) return rendered(element);
    if (!apply(connectedGetter, element, [])) return false;
    return renderedPath(element,snapshots,own);
  }
  function baseStyle(element) {
    suppressStyle = true;
    let style, parent;
    try { style = apply(computedStyle, g, [element]); parent = apply(parentGetter, element, []); parent = parent ? apply(computedStyle, g, [parent]) : null; } finally { suppressStyle = false; }
    const values = new MapType(), parents = new MapType();
    const read = name => { let value = apply(mapGet, values, [name]); if (value === undefined) { suppressStyle = true; try { value = ns.computedStyleValue(style, name); } finally { suppressStyle = false; } apply(mapSet, values, [name, value]); } return value; };
    const inherited = name => { if (!parent) return ''; let value = apply(mapGet, parents, [name]); if (value === undefined) { suppressStyle = true; try { value = ns.computedStyleValue(parent, name); } finally { suppressStyle = false; } apply(mapSet, parents, [name, value]); } return value; };
    return { read, inherited };
  }

  // ---- keyframe property order (turbo-dom#233) ----------------------------------------------
  // Blink keeps a keyframe's properties in a WTF HashMap<PropertyHandle> whose hash is the raw
  // CSSPropertyID, and getKeyframes() enumerates its buckets: open addressing with triangular
  // probing (i += ++probe), 8 buckets to start, doubled (rehashed in bucket order) once
  // keys * 2 >= buckets. CSSPropertyID values are Chrome 156's (css_properties.json5 at
  // 156.0.8078.47: longhands then shorthands, each sorted by -priority, internal-visited first,
  // then name; numbered from 2); scripts/blink-property-ids.py regenerates the list.
  // Custom properties hash by name and keep their insertion order after the rest.
  const BLINK_PROPERTIES = 'color-scheme forced-color-adjust math-depth position position-anchor text-size-adjust -internal-visited-color appearance color direction font-family font-feature-settings font-kerning font-language-override font-optical-sizing font-palette font-size font-size-adjust font-stretch font-style font-synthesis-small-caps font-synthesis-style font-synthesis-weight font-variant-alternates font-variant-caps font-variant-east-asian font-variant-emoji font-variant-ligatures font-variant-numeric font-variant-position font-variation-settings font-weight position-area text-orientation text-rendering text-spacing-trim -webkit-font-smoothing -webkit-locale -webkit-text-orientation -webkit-writing-mode writing-mode zoom -internal-forced-visited-color -internal-visited-background-color -internal-visited-border-block-end-color -internal-visited-border-block-start-color -internal-visited-border-bottom-color -internal-visited-border-inline-end-color -internal-visited-border-inline-start-color -internal-visited-border-left-color -internal-visited-border-right-color -internal-visited-border-top-color -internal-visited-caret-color -internal-visited-column-rule-color -internal-visited-fill -internal-visited-flood-color -internal-visited-lighting-color -internal-visited-outline-color -internal-visited-stop-color -internal-visited-stroke -internal-visited-text-decoration-color -internal-visited-text-emphasis-color -internal-visited-text-fill-color -internal-visited-text-stroke-color accent-color additive-symbols align-content align-items align-self alignment-baseline all -alternative-webkit-line-clamp-longhand anchor-name anchor-scope animation-composition animation-delay animation-direction animation-duration animation-fill-mode animation-iteration-count animation-name animation-play-state animation-range-end animation-range-start animation-timeline animation-timing-function animation-trigger app-region ascent-override aspect-ratio backdrop-filter backface-visibility background-attachment background-blend-mode background-clip background-color background-image background-origin background-position-x background-position-y background-repeat background-size base-palette base-url baseline-shift baseline-source block-ellipsis block-size border-block-end-color border-block-end-style border-block-end-width border-block-start-color border-block-start-style border-block-start-width border-bottom-color border-bottom-left-radius border-bottom-right-radius border-bottom-style border-bottom-width border-collapse border-end-end-radius border-end-start-radius border-image-outset border-image-repeat border-image-slice border-image-source border-image-width border-inline-end-color border-inline-end-style border-inline-end-width border-inline-start-color border-inline-start-style border-inline-start-width border-left-color border-left-style border-left-width border-right-color border-right-style border-right-width border-shape border-start-end-radius border-start-start-radius border-top-color border-top-left-radius border-top-right-radius border-top-style border-top-width bottom box-decoration-break box-shadow box-sizing break-after break-before break-inside buffered-rendering caption-side caret-animation caret-color caret-shape clear clip clip-path clip-rule color-interpolation color-interpolation-filters color-rendering column-count column-fill column-gap column-height column-rule-break column-rule-color column-rule-inset-cap-end column-rule-inset-cap-start column-rule-inset-junction-end column-rule-inset-junction-start column-rule-style column-rule-visibility-items column-rule-width column-span column-width column-wrap contain contain-intrinsic-block-size contain-intrinsic-height contain-intrinsic-inline-size contain-intrinsic-width container-name container-type content content-visibility continue corner-bottom-left-shape corner-bottom-right-shape corner-end-end-shape corner-end-start-shape corner-start-end-shape corner-start-start-shape corner-top-left-shape corner-top-right-shape counter-increment counter-reset counter-set cursor cx cy d descent-override display dominant-baseline dynamic-range-limit empty-cells fallback field-sizing fill fill-opacity fill-rule filter flex-basis flex-direction flex-grow flex-line-count flex-shrink flex-wrap float flood-color flood-opacity flow-tolerance font-display frame-sizing grid-auto-columns grid-auto-flow grid-auto-rows grid-column-end grid-column-start grid-lanes-direction grid-lanes-pack grid-row-end grid-row-start grid-template-areas grid-template-columns grid-template-rows hanging-punctuation hash height hostname hyphenate-character hyphenate-limit-chars hyphens image-animation image-orientation image-rendering inherits initial-letter initial-value inline-size inset-block-end inset-block-start inset-inline-end inset-inline-start interactivity interest-delay-end interest-delay-start -internal-align-content-block -internal-empty-line-height -internal-font-size-delta -internal-forced-background-color -internal-forced-border-color -internal-forced-color -internal-forced-outline-color -internal-overscroll-container -internal-overscroll-position -internal-unbounded interpolate-size isolation justify-content justify-items justify-self left letter-spacing lighting-color line-break line-clamp line-gap-override line-height link-parameters list-style-image list-style-position list-style-type margin-block-end margin-block-start margin-bottom margin-inline-end margin-inline-start margin-left margin-right margin-top margin-trim marker-end marker-mid marker-start mask-clip mask-image mask-mode mask-origin mask-repeat mask-size mask-type math-shift math-style max-block-size max-content-sizing max-height max-inline-size max-lines max-width min-block-size min-height min-inline-size min-width mix-blend-mode navigation negative object-fit object-position object-view-box offset-anchor offset-distance offset-path offset-position offset-rotate opacity order origin-trial-test-property orphans outline-color outline-offset outline-style outline-width overflow-anchor overflow-block overflow-clip-margin overflow-inline overflow-wrap overflow-x overflow-y overlay override-colors overscroll-behavior-block overscroll-behavior-inline overscroll-behavior-x overscroll-behavior-y overscroll-container-type pad padding-block-end padding-block-start padding-bottom padding-inline-end padding-inline-start padding-left padding-right padding-top page page-margin-safety page-orientation paint-order path-length pathname pattern perspective perspective-origin pointer-events port position-try-fallbacks position-try-order position-visibility prefix print-color-adjust protocol quotes r range reading-flow reading-order resize result right rotate row-gap row-rule-break row-rule-color row-rule-inset-cap-end row-rule-inset-cap-start row-rule-inset-junction-end row-rule-inset-junction-start row-rule-style row-rule-visibility-items row-rule-width ruby-align ruby-overhang ruby-position rule-overlap rx ry scale scroll-axis-lock scroll-behavior scroll-initial-target scroll-margin-block-end scroll-margin-block-start scroll-margin-bottom scroll-margin-inline-end scroll-margin-inline-start scroll-margin-left scroll-margin-right scroll-margin-top scroll-marker-group scroll-padding-block-end scroll-padding-block-start scroll-padding-bottom scroll-padding-inline-end scroll-padding-inline-start scroll-padding-left scroll-padding-right scroll-padding-top scroll-snap-align scroll-snap-stop scroll-snap-type scroll-target-group scroll-timeline-axis scroll-timeline-name scrollbar-color scrollbar-gutter scrollbar-width search shape-image-threshold shape-margin shape-outside shape-rendering size size-adjust speak speak-as src stop-color stop-opacity stroke stroke-dasharray stroke-dashoffset stroke-linecap stroke-linejoin stroke-miterlimit stroke-opacity stroke-width suffix symbols syntax system tab-size table-layout text-align text-align-last text-anchor text-autospace text-box-edge text-box-trim text-combine-upright text-decoration-color text-decoration-inset text-decoration-line text-decoration-skip-ink text-decoration-skip-spaces text-decoration-style text-decoration-thickness text-emphasis-color text-emphasis-position text-emphasis-style text-fit text-indent text-justify text-overflow text-shadow text-transform text-underline-offset text-underline-position text-wrap-mode text-wrap-style timeline-scope timeline-trigger-activation-range-end timeline-trigger-activation-range-start timeline-trigger-active-range-end timeline-trigger-active-range-start timeline-trigger-name timeline-trigger-source top touch-action transform transform-box transform-origin transform-style transition-behavior transition-delay transition-duration transition-property transition-timing-function translate trigger-scope types unicode-bidi unicode-range user-select vector-effect vertical-align view-timeline-axis view-timeline-inset view-timeline-name view-transition-class view-transition-group view-transition-name view-transition-scope visibility -webkit-border-horizontal-spacing -webkit-border-image -webkit-border-vertical-spacing -webkit-box-align -webkit-box-decoration-break -webkit-box-direction -webkit-box-flex -webkit-box-ordinal-group -webkit-box-orient -webkit-box-pack -webkit-box-reflect -webkit-line-break -webkit-line-clamp -webkit-mask-box-image-outset -webkit-mask-box-image-repeat -webkit-mask-box-image-slice -webkit-mask-box-image-source -webkit-mask-box-image-width -webkit-mask-position-x -webkit-mask-position-y -webkit-perspective-origin-x -webkit-perspective-origin-y -webkit-rtl-ordering -webkit-ruby-position -webkit-tap-highlight-color -webkit-text-combine -webkit-text-decorations-in-effect -webkit-text-fill-color -webkit-text-security -webkit-text-stroke-color -webkit-text-stroke-width -webkit-transform-origin-x -webkit-transform-origin-y -webkit-transform-origin-z -webkit-user-drag -webkit-user-modify white-space-collapse widows width will-change window-drag word-break word-spacing x y z-index mask-composite -alternative-line-clamp-shorthand -alternative-webkit-line-clamp-shorthand animation animation-range background background-position border border-block border-block-color border-block-end border-block-start border-block-style border-block-width border-bottom border-color border-image border-inline border-inline-color border-inline-end border-inline-start border-inline-style border-inline-width border-left border-radius border-right border-spacing border-style border-top border-width column-rule column-rule-inset column-rule-inset-cap column-rule-inset-end column-rule-inset-junction column-rule-inset-start columns contain-intrinsic-size container corner corner-block-end corner-block-end-shape corner-block-start corner-block-start-shape corner-bottom corner-bottom-left corner-bottom-right corner-bottom-shape corner-end-end corner-end-start corner-inline-end corner-inline-end-shape corner-inline-start corner-inline-start-shape corner-left corner-left-shape corner-right corner-right-shape corner-shape corner-start-end corner-start-start corner-top corner-top-left corner-top-right corner-top-shape flex flex-flow font font-synthesis font-variant gap grid grid-area grid-column grid-lanes grid-row grid-template inset inset-block inset-inline interest-delay list-style margin margin-block margin-inline marker mask mask-position offset outline overflow overscroll-behavior padding padding-block padding-inline page-break-after page-break-before page-break-inside place-content place-items place-self position-try row-rule row-rule-inset row-rule-inset-cap row-rule-inset-end row-rule-inset-junction row-rule-inset-start rule rule-break rule-color rule-inset rule-inset-cap rule-inset-end rule-inset-junction rule-inset-start rule-style rule-visibility-items rule-width scroll-margin scroll-margin-block scroll-margin-inline scroll-padding scroll-padding-block scroll-padding-inline scroll-timeline text-box text-decoration text-emphasis text-spacing text-wrap timeline-trigger timeline-trigger-activation-range timeline-trigger-active-range transition view-timeline -webkit-column-break-after -webkit-column-break-before -webkit-column-break-inside -webkit-mask-box-image -webkit-text-stroke white-space';
  const propertyIds = create(null);
  {
    const list = intrinsic.split(BLINK_PROPERTIES, ' ');
    for (let i = 0; i < list.length; i++) propertyIds[list[i]] = i + 2;
  }
  const INSERTION = Symbol('insertion');
  const buckets = size => { const table = []; table.length = size; return table; };
  function bucketInsert(table, name) {
    const mask = table.length - 1;
    let i = propertyIds[name] & mask;
    for (let probe = 1; table[i] !== undefined; probe++) i = (i + probe) & mask;
    table[i] = name;
  }
  // Property names (CSS) in Blink's bucket order for the given insertion order.
  function blinkOrder(names) {
    let table = buckets(8), count = 0;
    const custom = [];
    for (let n = 0; n < names.length; n++) {
      const name = names[n];
      if (propertyIds[name] === undefined) { if (!contains(custom, name)) push(custom, name); continue; }
      if (contains(table, name)) continue;
      bucketInsert(table, name);
      if (++count * 2 >= table.length) {
        const old = table;
        table = buckets(old.length * 2);
        for (let i = 0; i < old.length; i++) if (old[i] !== undefined) bucketInsert(table, old[i]);
      }
    }
    const out = [];
    for (let i = 0; i < table.length; i++) if (table[i] !== undefined) push(out, table[i]);
    for (let i = 0; i < custom.length; i++) push(out, custom[i]);
    return out;
  }
  // A keyframe's values in getKeyframes() order.
  function keyframeOrder(frame) {
    const inserted = [];
    if (frame.insertion) { for (let i = 0; i < frame.insertion.length; i++) push(inserted, frame.insertion[i]); }
    else for (let i = 0; i < frame.values.length; i++) push(inserted, frame.values[i].css);
    const ordered = blinkOrder(inserted), out = [];
    for (let i = 0; i < ordered.length; i++) for (let j = 0; j < frame.values.length; j++) if (frame.values[j].css === ordered[i]) { push(out, frame.values[j]); break; }
    return out;
  }

  // ---- CSS animations and transitions (turbo-dom#187) --------------------------------------
  // Declarative animations belong to their element. Every style resolution of an element
  // (getComputedStyle, and the style flush getAnimations() runs over the document) compares
  // its animation-* / transition-* lists and transitioned values with the previous
  // resolution, and creates, keeps or cancels CSSAnimation / CSSTransition objects that run
  // on the same timing model as script animations.
  const cssStates = store();
  const CSS_TRANSITION = 0, CSS_ANIMATION = 1, SCRIPT = 2; // CSSTransition / CSSAnimation kinds above
  const firstChild = ns.domAccessor('firstChild', false, 'Node'), nextSibling = ns.domAccessor('nextSibling', false, 'Node');
  const comparePosition = g.Node.prototype.compareDocumentPosition;
  // The elements whose CSS update is running: a style read the update causes for the same
  // element does not update it again; other elements (ancestors resolved for `rendered`) update
  // as on any read, so each records its before-change style.
  let cssBusy = store();
  let cssGeneration = 0, cssKeyframes = null;
  // A comma-separated computed list; commas inside functions do not split.
  function splitList(text) {
    const out = [];
    if (intrinsic.trim(text) === '') return out;
    let depth = 0, start = 0;
    for (let i = 0; i < text.length; i++) {
      const c = text[i];
      if (c === '(') depth++;
      else if (c === ')') depth--;
      else if (c === ',' && !depth) { push(out, intrinsic.trim(intrinsic.slice(text, start, i))); start = i + 1; }
    }
    return push(out, intrinsic.trim(intrinsic.slice(text, start)));
  }
  function cssAnimationNames(text) {
    const names = Native('animationNames', text || 'none');
    if (names === null) throw new Exception('cannot prove native CSS animation-name values', 'NotSupportedError');
    setPrototype(names, null);
    return names;
  }
  ns.cssKeyframeName = text => Native('keyframeName', text);
  const pickList = (values, i, fallback) => values.length ? values[i % values.length] : fallback;
  function milliseconds(text) {
    const match = intrinsic.exec(/^([+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?)(m?s)$/i, text);
    return match ? (intrinsic.toLowerCase(match[2]) === 'ms' ? +match[1] : +match[1] * 1000) : 0;
  }
  const toUpper = String.prototype.toUpperCase;
  // A CSS property name as its IDL attribute (margin-left -> marginLeft).
  function idlName(css) {
    if (intrinsic.slice(css, 0, 2) === '--') return css;
    let out = '';
    for (let i = 0; i < css.length; i++) out += css[i] === '-' && i > 0 && i + 1 < css.length ? apply(toUpper, css[++i], []) : css[i];
    return out;
  }
  function cssState(element) { let state = cssStates.get(element); if (!state) cssStates.set(element, state = { __proto__: null, animations: [], transitions: create(null), values: create(null) }); return state; }
  function cssCreate(constructor, element, keyframes, timing, css) {
    setPrototype(css, null);
    const effect = construct(function () {}, [], KeyframeEffect);
    createEffect(effect, element, keyframes, timing, '', null, true);
    const effectData = effects.get(effect);
    insertionOrder(effectData.keyframes, keyframes);
    // What script overrode (updateTiming keys, setKeyframes); see scriptPlayState.
    effectData.css = { timing: create(null), frames: false, signature: frameSignature(keyframes) };
    const animation = construct(TargetType, [], constructor);
    const record = newAnimation(animation, effect, documentTimeline(apply(ownerGetter, element, []) || realmDocument));
    record.css = css;
    css.animation = animation;
    css.phase = 'idle';
    css.iteration = null;
    css.cancelTime = null;
    play(animation, record, true, '');
    track(animation);
    return animation;
  }
  // @keyframes declarations insert in declaration order, not Element.animate's code-unit order.
  function insertionOrder(frames, keyframes) {
    for (let i = 0; i < frames.length && i < keyframes.length; i++) if (keyframes[i][INSERTION]) frames[i].insertion = keyframes[i][INSERTION];
  }
  // A CSS keyframe input's identity: offsets, easings, composites, properties and values.
  function frameSignature(keyframes) {
    let out = '';
    for (let i = 0; i < keyframes.length; i++) {
      const frame = keyframes[i];
      out += '|' + frame.offset + ';' + frame.easing + ';' + frame.composite;
      for (const key in frame) if (key !== 'offset' && key !== 'easing' && key !== 'composite') out += ';' + key + ':' + frame[key];
    }
    return out;
  }
  const cssCancel = animation => { const record = animations.get(animation); cancel(animation, record); track(animation); };
  // ---- CSS animation and transition events (turbo-dom#313) --------------------------------
  // Blink's CSSAnimations event delegates: each CSS animation remembers the phase (and the
  // iteration) it was last sampled in. A frame's update, and a cancel, compare them with the
  // current ones and queue the events the change dispatches, to the owner element, in the
  // frame's dispatch step (before its animation-frame callbacks). Elapsed times are in ms here.
  // A switched-off kind samples without queueing.
  const cssKindOn = kind => kind === CSS_ANIMATION ? cssAnimationsOn : cssTransitionsOn;
  const earlyPhase = phase => phase === 'idle' || phase === 'before';
  const cssNow = record => effectState(record) || { phase: 'idle', iteration: null };
  function cssEventDue(record) {
    const now = cssNow(record), css = record.css;
    return now.phase !== css.phase || (now.phase === 'active' && now.iteration !== css.iteration);
  }
  function cssSample(record) {
    const css = record.css, now = cssNow(record), out = [];
    if (record.effect) (css.kind === CSS_ANIMATION ? animationEvents : transitionEvents)(effects.get(record.effect).timing, css, now, out);
    css.phase = now.phase;
    css.iteration = now.iteration;
    if (!out.length || !cssKindOn(css.kind)) return;
    const time = timelineTime(record.timeline);
    for (let i = 0; i < out.length; i++) push(queue, { animation: css.owner, event: cssEvent(out[i][0], record, out[i][1]), time });
    requestFrame();
  }
  // transitionrun leaving idle; transitionstart entering active / after from before (at the
  // start delay's skipped part) or leaving after backwards (at the duration); transitionend
  // entering after, or before backwards; transitioncancel entering idle from anything but
  // after, at the active time it was cancelled at.
  function transitionEvents(timing, css, now, out) {
    const was = css.phase, phase = now.phase;
    if (was === phase) return;
    const startAt = max(-timing.delay, 0), duration = timing.duration;
    if (was === 'idle') push(out, ['transitionrun', startAt]);
    if (phase === 'idle') {
      if (was !== 'after') push(out, ['transitioncancel', min(max(css.cancelTime - timing.delay, 0), duration)]);
      return;
    }
    if (earlyPhase(was) && phase !== 'before') push(out, ['transitionstart', startAt]);
    else if (was === 'after') push(out, ['transitionstart', duration]);
    if (phase === 'after') push(out, ['transitionend', duration]);
    else if (phase === 'before' && !earlyPhase(was)) push(out, ['transitionend', startAt]);
  }
  // animationstart entering active / after (or leaving after backwards), animationiteration on
  // an iteration change inside active (one event, at the boundary crossed first),
  // animationend entering after (or before backwards), animationcancel entering idle from
  // anything but after, at the current time it was cancelled at.
  function animationEventsSamePhase(timing, css, now, out) {
    if (now.phase === 'active' && css.iteration !== now.iteration) push(out, ['animationiteration', timing.duration * ((css.iteration > now.iteration ? now.iteration + 1 : now.iteration) - timing.iterationStart)]);
  }
  function animationEvents(timing, css, now, out) {
    const was = css.phase, phase = now.phase, span = timingAt(timing, null, false).active;
    if (was === phase) { animationEventsSamePhase(timing, css, now, out); return; }
    if (phase === 'idle') { if (was !== 'after') push(out, ['animationcancel', css.cancelTime || 0]); return; }
    const intervalStart = max(min(-timing.delay, span), 0), intervalEnd = max(min(span + timing.endDelay, span), 0);
    if (was !== 'active' && !(was === 'idle' && phase === 'before')) push(out, ['animationstart', was === 'after' ? intervalEnd : intervalStart]);
    if (phase === 'after') push(out, ['animationend', intervalEnd]);
    else if (!earlyPhase(was)) push(out, ['animationend', intervalStart]);
  }
  // Keyframe offsets of a keyframe selector list (from / to / percentages).
  function keyframeOffsets(selector) {
    const out = [], parts = splitList(selector);
    for (let i = 0; i < parts.length; i++) {
      const part = intrinsic.toLowerCase(parts[i]);
      if (part === 'from') push(out, 0);
      else if (part === 'to') push(out, 1);
      else if (intrinsic.test(/^(?:\d+\.?\d*|\.\d+)%$/, part)) push(out, +intrinsic.slice(part, 0, -1) / 100);
    }
    return out;
  }
  // The keyframes of an @keyframes rule as Element.animate input: computed colors, per-keyframe
  // animation-timing-function, and boundary keyframes from the underlying style (composite
  // 'replace') where the rule has none.
  function cssFrameValues(frame, values, properties, underlying) {
    for (let k = 0; k < values.length; k++) {
      const name = values[k][0], text = values[k][1];
      if (name === 'animation-timing-function') { frame.easing = text; continue; }
      if (intrinsic.slice(name, 0, 10) === 'animation-' || Native('property', idlName(name)) !== name) continue;
      frame.values[name] = COLORS[name] ? cssColor(text, underlying) : text;
      if (!contains(properties, name)) push(properties, name);
    }
  }
  function cssKeyframeInput(rule, easingText, underlying) {
    const byOffset = [], properties = [];
    for (let i = 0; i < rule.length; i++) {
      const offsets = keyframeOffsets(rule[i].selector);
      for (let j = 0; j < offsets.length; j++) {
        let frame = null;
        for (let k = 0; k < byOffset.length; k++) if (byOffset[k].offset === offsets[j]) frame = byOffset[k];
        if (!frame) push(byOffset, frame = { __proto__: null, offset: offsets[j], easing: easingText, composite: 'auto', values: create(null) });
        cssFrameValues(frame, rule[i].values, properties, underlying);
      }
    }
    sortBy(byOffset, frame => frame.offset);
    const all = modelProperties(byOffset);
    cssBoundary(byOffset, 0, all, easingText, underlying);
    cssBoundary(byOffset, 1, all, easingText, underlying);
    const out = [];
    for (let i = 0; i < byOffset.length; i++) {
      const frame = byOffset[i], object = { __proto__: null, offset: frame.offset, easing: frame.easing, composite: frame.composite }, order = [];
      for (const name in frame.values) { object[idlName(name)] = frame.values[name]; push(order, name); }
      object[INSERTION] = order;
      push(out, object);
    }
    return out;
  }
  // The model's property set, as Blink's CssKeyframeEffectModel builds it: the keyframe groups
  // map is filled from each keyframe's properties in bucket order, then copied into a set.
  function modelProperties(frames) {
    const inserted = [];
    for (let i = 0; i < frames.length; i++) {
      const own = [];
      for (const name in frames[i].values) push(own, name);
      const ordered = blinkOrder(own);
      for (let j = 0; j < ordered.length; j++) if (!contains(inserted, ordered[j])) push(inserted, ordered[j]);
    }
    return blinkOrder(blinkOrder(inserted));
  }
  // Properties missing from the 0% / 100% keyframes come from the underlying style
  // (GetComputedKeyframes): added in the model's property order to the first boundary keyframe
  // with the default easing, else to a new 'replace' keyframe after the existing ones.
  function missingAt(frames, offset, all) {
    const missing = [];
    for (let i = 0; i < all.length; i++) {
      let present = false;
      for (let j = 0; j < frames.length && !present; j++) present = frames[j].offset === offset && all[i] in frames[j].values;
      if (!present) push(missing, all[i]);
    }
    return missing;
  }
  function cssBoundary(frames, offset, all, easingText, underlying) {
    const missing = missingAt(frames, offset, all);
    if (!missing.length) return;
    let target = null, at = frames.length;
    for (let j = 0; j < frames.length && !target; j++) {
      if (frames[j].offset === offset && frames[j].easing === easingText) target = frames[j];
      else if (frames[j].offset > offset && at === frames.length) at = j;
    }
    if (!target) {
      target = { __proto__: null, offset, easing: easingText, composite: 'replace', values: create(null) };
      push(frames, null);
      for (let j = frames.length - 1; j > at; j--) frames[j] = frames[j - 1];
      frames[at] = target;
    }
    for (let i = 0; i < missing.length; i++) target.values[missing[i]] = COLORS[missing[i]] ? cssColor(underlying(missing[i]), underlying) : underlying(missing[i]);
  }
  function cssColor(text, underlying) {
    const color = parseColor(text, { currentColor: () => parseColor(underlying('color'), { currentColor: () => null }) });
    return color ? serializeColor(color) : text;
  }
  function cssTiming(lists, i) {
    const count = pickList(lists['iteration-count'], i, '1');
    return { __proto__: null, duration: milliseconds(pickList(lists.duration, i, '0s')), delay: milliseconds(pickList(lists.delay, i, '0s')), iterations: count === 'infinite' ? Infinity : +count, direction: pickList(lists.direction, i, 'normal'), fill: pickList(lists['fill-mode'], i, 'none'), easing: 'linear' };
  }
  function cssFrames(element, rule, lists, i, underlying) {
    // Boundary values the declared/initial tables lack come from the element's computed style.
    let computed = null;
    const boundaryValue = property => { const text = underlying(property); if (text !== '') return text; if (!computed) computed = baseStyle(element).read; return computed(property); };
    return cssKeyframeInput(rule, pickList(lists['timing-function'], i, 'ease'), boundaryValue);
  }
  function cssAnimation(element, name, rule, lists, i, underlying) {
    const animation = cssCreate(CSSAnimation, element, cssFrames(element, rule, lists, i, underlying), cssTiming(lists, i), { kind: CSS_ANIMATION, owner: element, name, rule, index: i, rangeSet: [false, false] });
    cssRange(animations.get(animation), lists, i);
    if (pickList(lists['play-state'], i, 'running') === 'paused') pause(animation, animations.get(animation), '');
    return animation;
  }
  // A kept CSS animation follows its animation-* properties and its @keyframes rule, except
  // what script overrode (Blink's CSSAnimation::Update with its ignored-properties bits).
  function cssRefresh(element, animation, rule, lists, i, underlying) {
    const record = animations.get(animation), effect = record.effect && effects.get(record.effect);
    if (!effect || !effect.css) return;
    record.css.rule = rule;
    const timed = cssRefreshTiming(effect, cssTiming(lists, i));
    const framed = !effect.css.frames && cssRefreshFrames(effect, cssFrames(element, rule, lists, i, underlying));
    if (timed || framed) ownerTouched(effect);
    cssRange(record, lists, i);
    if (!record.css.scriptPlayState) cssRefreshPlayState(animation, record, pickList(lists['play-state'], i, 'running') === 'paused');
  }
  // animation-range-start / -end, except an end script set (rangeStart / rangeEnd).
  function cssRange(record, lists, i) {
    const texts = [pickList(lists['range-start'], i, 'normal'), pickList(lists['range-end'], i, 'normal')];
    for (let side = 0; side < 2; side++) {
      if (record.css.rangeSet[side]) continue;
      try { record.range[side] = rangeOffset(rangeText(texts[side], ''), '', side ? 100 : 0); } catch (error) { record.range[side] = null; }
    }
  }
  // Timing keys script did not set follow the CSS values; whether any changed.
  function cssRefreshTiming(effect, timing) {
    let touched = false;
    for (const key in timing) if (!effect.css.timing[key] && effect.timing[key] !== timing[key]) { effect.timing[key] = timing[key]; touched = true; }
    return touched;
  }
  // The @keyframes input replaces the keyframes when it changed; whether it did.
  function cssRefreshFrames(effect, input) {
    const signature = frameSignature(input);
    if (signature === effect.css.signature) return false;
    effect.css.signature = signature;
    effect.keyframes = processKeyframes(input, '', true);
    insertionOrder(effect.keyframes, input);
    effect.frames = propertyFrames(effect.keyframes);
    return true;
  }
  function cssRefreshPlayState(animation, record, paused) {
    const state = playState(record);
    if (paused && state !== 'paused' && state !== 'idle') pause(animation, record, '');
    else if (!paused && state === 'paused') play(animation, record, false, '');
  }
  function keyframesRule(name, element) {
    if (!cssKeyframes) cssKeyframes = store();
    const root = apply(rootOf, element, []);
    const stamp = ns.computedStyleStamp ? ns.computedStyleStamp(element) : null;
    let entry = cssKeyframes.get(root);
    if (!entry || !stamp || !entry.stamp || !sameList(entry.stamp, stamp)) {
      entry = { stamp, rules: ns.cssKeyframes ? ns.cssKeyframes(element) : create(null) };
      cssKeyframes.set(root, entry);
    }
    return entry.rules[name];
  }
  // The element's existing animation of `name` not yet matched this update (kept by name).
  function ownedAnimation(state, name, kept) {
    for (let j = 0; j < state.animations.length; j++) if (state.animations[j].name === name && !contains(kept, state.animations[j])) return state.animations[j];
    return null;
  }
  function cssAnimations(element, read, underlying, hidden) {
    const state = cssState(element), names = cssAnimationNames(read('animation-name'));
    const lists = {};
    const fields = ['duration', 'delay', 'iteration-count', 'direction', 'fill-mode', 'timing-function', 'play-state', 'range-start', 'range-end'];
    for (let i = 0; i < fields.length; i++) lists[fields[i]] = splitList(read('animation-' + fields[i]));
    const kept = [];
    // No CSS animation runs on an element that is not rendered (itself or an ancestor display:none).
    for (let i = 0; i < names.length && !hidden; i++) {
      const name = names[i];
      if (name === null) continue;
      const rule = keyframesRule(name, element);
      if (!rule) continue;
      let entry = ownedAnimation(state, name, kept);
      if (entry) cssRefresh(element, entry.animation, rule, lists, i, underlying);
      else entry = { name, animation: cssAnimation(element, name, rule, lists, i, underlying) };
      animations.get(entry.animation).css.index = i;
      push(kept, entry);
    }
    for (let i = 0; i < state.animations.length; i++) if (!contains(kept, state.animations[i])) cssCancel(state.animations[i].animation);
    state.animations = kept;
  }
  // The interpolable longhands `transition-property: all` covers (the value model's properties).
  const SIDES = ['top', 'right', 'bottom', 'left'];
  const ALL_PROPERTIES = (() => {
    const out = [];
    const add = name => { if (name !== 'display' && !contains(out, name)) push(out, name); };
    const tables = [INITIAL, COLORS, UNIT_NUMBERS, INTEGERS, NUMBERS];
    for (let t = 0; t < tables.length; t++) for (const name in tables[t]) add(name);
    for (let i = 0; i < SIDES.length; i++) { add('margin-' + SIDES[i]); add('padding-' + SIDES[i]); add('border-' + SIDES[i] + '-width'); }
    const more = ['font-size', 'min-width', 'min-height', 'max-width', 'max-height', 'border-top-left-radius', 'border-top-right-radius', 'border-bottom-right-radius', 'border-bottom-left-radius', 'outline-width', 'outline-offset', 'flex-basis', 'row-gap', 'column-gap'];
    for (let i = 0; i < more.length; i++) add(more[i]);
    return out;
  })();
  // Each transitioned longhand -> its index in the transition-* lists; a later entry wins.
  // Memoized per transition-property text (pure: the result depends only on the text).
  let transitionedMemo = create(null), transitionedCount = 0;
  function transitionedFor(text) {
    let properties = transitionedMemo[text];
    if (properties === undefined) {
      if (transitionedCount >= 1024) { transitionedMemo = create(null); transitionedCount = 0; }
      properties = transitionedMemo[text] = transitionedProperties(splitList(text));
      transitionedCount++;
    }
    return properties;
  }
  function transitionedProperties(list) {
    const out = create(null);
    for (let i = 0; i < list.length; i++) {
      if (list[i] === 'all') { for (let j = 0; j < ALL_PROPERTIES.length; j++) out[ALL_PROPERTIES[j]] = i; }
      else if (Native('property', idlName(list[i])) === list[i]) out[list[i]] = i;
    }
    return out;
  }
  // A transitioned property's computed value, so equal values written differently (red / #f00,
  // 0 / 0px, 1 / 1.0) compare equal and start no transition.
  function cssComputed(property, text, context) {
    const value = parseValue(property, text, context);
    return value && value.kind !== 'discrete' ? serializeValue(property, value) : text;
  }
  function cssTransitions(element, read, underlying, hidden) {
    const state = cssState(element);
    // An element that is not rendered (itself or an ancestor display:none) runs no transitions
    // and has no before-change style: hiding cancels them, showing again starts none.
    if (hidden) {
      cssDropTransitions(state, null);
      state.values = create(null);
      return;
    }
    const properties = transitionedFor(read('transition-property'));
    const context = { fontSize: fontSize(read), currentColor: () => parseColor(underlying('color'), { currentColor: () => null }) };
    const lists = transitionLists(read);
    // The transitions one style change starts share a generation (ordered by property name).
    const seen = create(null), generation = cssGeneration + 1;
    for (const property in properties) {
      seen[property] = true;
      cssTransitionProperty(element, property, properties[property], { state, read, underlying, context, lists, generation });
    }
    for (const property in state.values) if (!seen[property]) delete state.values[property];
    cssDropTransitions(state, seen);
  }
  function transitionLists(read) {
    return { durations: splitList(read('transition-duration')), delays: splitList(read('transition-delay')),
      easings: splitList(read('transition-timing-function')), behaviors: splitList(read('transition-behavior')) };
  }
  function cssTransitionProperty(element, property, index, update) {
    const { state, read, underlying, context, lists, generation } = update;
    const value = cssComputed(property, underlying(property), context), previous = state.values[property];
    state.values[property] = value;
    const duration = milliseconds(pickList(lists.durations, index, '0s')), delay = milliseconds(pickList(lists.delays, index, '0s'));
    if (previous === undefined || previous === value || max(duration, 0) + delay <= 0) return;
    const before=cssTransitionStartValue(element,property,previous,context,state.transitions[property]);
    if (state.transitions[property]) cssCancel(state.transitions[property]);
    const behavior = intrinsic.toLowerCase(pickList(lists.behaviors, index, 'normal'));
    if (behavior !== 'allow-discrete' && transitionPair(property, before, value, context, read) === false) return;
    const timing = { __proto__: null, duration, delay, fill: 'backwards', easing: pickList(lists.easings, index, 'ease') };
    state.transitions[property] = startCssTransition(element, property, before, value, underlying, timing, generation);
  }
  function cssTransitionStartValue(element,property,previous,context,animation){
    if(!animation)return previous;
    const entry=effectStackEntry(animation,element,null);
    if(!entry)return previous;
    const frames=entry.effect.frames.byProperty[property];
    if(!frames)return previous;
    return serializeValue(property,effectValue(entry,frames,property,parseValue(property,previous,context),context));
  }
  function startCssTransition(element, property, before, value, underlying, timing, generation) {
    const idl = idlName(property), from = { __proto__: null, offset: 0, easing: 'linear', composite: 'auto' }, to = { __proto__: null, offset: 1, easing: 'linear', composite: 'auto' };
    from[idl] = COLORS[property] ? cssColor(before, underlying) : before;
    to[idl] = COLORS[property] ? cssColor(value, underlying) : value;
    return cssCreate(CSSTransition, element, [from, to], timing, { kind: CSS_TRANSITION, owner: element, property, generation: cssGeneration = generation });
  }
  // Only a proven discrete pair is suppressed under normal behavior. A parser
  // limitation remains a real candidate for strict presented-value admission.
  function transitionPair(property, before, after, context, read) {
    if (property === 'visibility') return before === 'visible' || after === 'visible';
    if (property === 'display') return false;
    const from = parseValue(property, before, context), to = parseValue(property, after, context);
    if (!from || !to) return null;
    if (transitionTypedPair(from, to)) return true;
    return transitionSizeKeyword(property, from, to, read);
  }
  function transitionTypedPair(from, to) {
    return lengthPercentageValue(from) && lengthPercentageValue(to) || from.kind === to.kind && from.kind !== 'discrete';
  }
  function transitionNoMaximum(property, keyword) {
    return keyword === 'none' && intrinsic.test(/^max-(?:width|height|inline-size|block-size)$/, property);
  }
  function transitionSizeKeyword(property, from, to, read) {
    const keyword = from.kind === 'discrete' ? from : to;
    const number = from.kind === 'discrete' ? to : from;
    if (keyword.kind !== 'discrete' || !lengthPercentageValue(number)) return null;
    if (transitionNoMaximum(property, keyword.text)) return false;
    if (keyword.text !== 'auto' || !intrinsicSizeProperty(property)) return null;
    return read('interpolate-size') === 'numeric-only' ? false : null;
  }
  function intrinsicSizeProperty(property) {
    return contains(['width', 'height', 'min-width', 'min-height', 'max-width', 'max-height',
      'inline-size', 'block-size', 'min-inline-size', 'min-block-size', 'max-inline-size', 'max-block-size', 'flex-basis'], property);
  }
  // A transition whose property is no longer transitioned (or, without `kept`, every one) is
  // dropped; a running one is cancelled.
  function cssDropTransitions(state, kept) {
    for (const property in state.transitions) {
      if (kept && kept[property]) continue;
      const animation = state.transitions[property], status = playState(animations.get(animation));
      if (status !== 'idle' && status !== 'finished') cssCancel(animation);
      delete state.transitions[property];
    }
  }
  // Everything one update reads: the animation-* / transition-* lists, display, each animation
  // name's @keyframes rule and each transitioned property's underlying value (inherited values
  // included, so an ancestor's change reaches it). With these unchanged and the element's style
  // stamp (tree version, CSSOM epoch, live-state epoch, owner document: what `rendered` reads)
  // unchanged, an update would keep every animation and start no transition, so it is skipped:
  // the update runs once per style change, not once per computed-style read (a running
  // animation recomputes the style on every read).
  const CSS_INPUTS = ['animation-name', 'animation-duration', 'animation-delay', 'animation-iteration-count', 'animation-direction', 'animation-fill-mode', 'animation-timing-function', 'animation-play-state', 'transition-property', 'transition-duration', 'transition-delay', 'transition-timing-function', 'display', 'animation-range-start', 'animation-range-end', 'transition-behavior', 'interpolate-size'];
  let cssUpdates = store();
  function cssInputs(element, read, underlying) {
    const out = [];
    for (let i = 0; i < CSS_INPUTS.length; i++) push(out, read(CSS_INPUTS[i]));
    const names = cssAnimationNames(read('animation-name'));
    for (let i = 0; i < names.length; i++) push(out, names[i] !== null && !!keyframesRule(names[i], element));
    const properties = transitionedFor(read('transition-property'));
    for (const property in properties) { push(out, property); push(out, underlying(property)); }
    return out;
  }
  function sameList(a, b) {
    if (!a || !b || a.length !== b.length) return false;
    for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return false;
    return true;
  }
  function cssUpdateUnderlying(read, inherited, displayBase) {
    return property => { const text = read(property); if (text !== '') return text; if (property === 'display' && displayBase) return displayBase(); if (INHERITED[property]) { const value = inherited(property); if (value) return value; } return initialValue(property); };
  }
  function cssInputsCached(last,stamp,inputs){return !!stamp&&!!last&&sameList(last.stamp,stamp)&&sameList(last.inputs,inputs);}
  function renderingEffect(animation){
    const record=animations.get(animation),effect=record&&record.effect&&effects.get(record.effect);
    if(!effect)return true;
    for(let i=0;i<effect.frames.order.length;i++){
      const name=effect.frames.order[i];
      if(name==='display'||intrinsic.slice(name,0,2)==='--')return true;
    }
    return false;
  }
  function pathRenderingEffects(path){
    for(let i=3;i<path.length;i++){
      const indexed=targets.get(path[i]);
      if(indexed)for(let j=0;j<indexed.length;j++)if(renderingEffect(indexed[j]))return true;
    }
    return false;
  }
  function ordinaryRenderingModel(element,model){
    return model!==null&&model===ns.cssEffectModelStamp(element)&&Native('ordinaryRenderingPath',element);
  }
  function renderingEffectsAbsent(element,snapshots,model){
    if(!ns.cssEffectOwnerInputs(snapshots,realmDocument))return false;
    if(!ordinaryRenderingModel(element,model))return false;
    const path=Native('renderingPath',element);
    if(!path||!path[1]||path[2]!==realmDocument)return false;
    setPrototype(path,null);
    if(pathRenderingEffects(path))return false;
    return Native('renderingPathCurrent',element,path)&&ns.cssEffectOwnerInputs(snapshots,realmDocument);
  }
  function cssUpdateCached(last, stamp, inputs, rendering) {
    return cssInputsCached(last,stamp,inputs)&&last.hidden===rendering.hidden&&last.base===rendering.base;
  }
  function cssRenderingModel(element,model){return model!==null&&model===ns.cssEffectModelStamp(element)?model:null;}
  function cssUpdateRecord(element,stamp,inputs,rendering,model){
    return {stamp:stamp&&ns.computedStyleStamp(element),inputs,hidden:rendering.hidden,base:rendering.base,model:model===null?null:ns.cssEffectModelStamp(element)};
  }
  function cssUpdateBody(element, read, inherited, snapshots, ownDisplay, displayImportant) {
    let own;
    const displayBase = () => { if (own === undefined) own = ownDisplay ? ownDisplay() : read('display'); return own; };
    const underlying = cssUpdateUnderlying(read, inherited, displayBase);
    const stamp = ns.computedStyleStamp ? ns.computedStyleStamp(element) : null, inputs = cssInputs(element, read, underlying), last = cssUpdates.get(element);
    if(cssInputsCached(last,stamp,inputs)&&renderingEffectsAbsent(element,snapshots,last.model))return;
    const model=ns.cssEffectModelStamp(element);
    // Underlying inputs can stay unchanged while presented display reaches an exit.
    const rendering = transitionRendering(element, read, snapshots, displayBase(), displayImportant);
    if (rendering === null) { if (inspectingEffects) inspectionUnavailable = true; return; }
    const modelStable=cssRenderingModel(element,model);
    if (cssUpdateCached(last, stamp, inputs, rendering)) { last.model=modelStable; return; }
    if (ns.noteCssUpdatePass) ns.noteCssUpdatePass();
    cssRun(element, read, underlying, rendering.hidden);
    cssState(element).display = rendering.base;
    // Stamped after the update: the invalidation its own animations cause is not a new input.
    cssUpdates.set(element,cssUpdateRecord(element,stamp,inputs,rendering,modelStable));
  }
  function transitionDisplayResolved(value) {
    if (!value || !intrinsic.test(/^[a-z-]+(?: [a-z-]+)*$/, value)) return false;
    if (contains(['inherit', 'initial', 'unset', 'revert', 'revert-layer'], value)) return false;
    return Native('value', 'display', value) !== null;
  }
  // Only scalar display is composed while synchronizing rendering state. This
  // reuses canonical private frames/easing; no transform/size/base-style reads.
  function transitionPresentedDisplay(element, base, important) {
    const entries = presentedEntries(element);
    const stack = important ? intrinsic.filter(entries, entry => entry.record.css && entry.record.css.kind === CSS_TRANSITION) : entries;
    if (!stack.length) return base;
    const value = stackValue(stack, 'display', { kind: 'discrete', text: base }, {});
    const display = serializeValue('display', value);
    return transitionDisplayResolved(display) ? display : null;
  }
  function transitionRendering(element, read, snapshots, base, displayImportant) {
    if (!transitionDisplayResolved(base)) return null;
    let own = base === 'none' ? transitionPresentedDisplay(element, base, displayImportant) : base;
    if (own === null) return null;
    if (own === 'none' && transitionCanExit(element, read)) own = cssState(element).display;
    const visible=renderedFrom(element,snapshots,own);
    return visible===null?null:{base,hidden:!visible};
  }
  function transitionCanExit(element, read) {
    if (!cssTransitionsOn) return false;
    const state = cssState(element), before = state.display;
    if (state.hidden !== false || !transitionDisplayResolved(before) || before === 'none') return false;
    const properties = transitionedFor(read('transition-property')), index = properties.display;
    if (index === undefined) return false;
    const lists = transitionLists(read);
    if (intrinsic.toLowerCase(pickList(lists.behaviors, index, 'normal')) !== 'allow-discrete') return false;
    const duration = milliseconds(pickList(lists.durations, index, '0s')), delay = milliseconds(pickList(lists.delays, index, '0s'));
    return max(duration, 0) + delay > 0;
  }
  function cssUpdate(element, read, inherited, snapshots, ownDisplay, displayImportant) {
    if (!cssAnyOn || cssBusy.get(element)) return;
    const declared = read('animation-name') || read('transition-property');
    if (!declared && !cssStates.has(element)) return;
    cssBusy.set(element, true);
    try { cssUpdateBody(element, read, inherited, snapshots, ownDisplay, displayImportant); }
    finally { cssBusy.set(element, false); }
  }
  // Private native-geometry seam. Never compose transforms/sizes here: their
  // reference boxes can call native layout, whose capture is asking this question.
  // Canonical synchronization may read scalar display alone to retain an exit box.
  // CSS synchronization is canonical and bounded to the target and its style dependencies.
  let inspectingEffects = false, inspectionUnavailable = false, inspectionTarget = null, inspectionNames = null, inspectionUnsupported = false, inspectionRenderingUncertain = false;
  const stringifyEffects = JSON.stringify;
  // Promise resolution observes `animation.then`. Reject hostile promise/prototype
  // shapes before canonical CSS synchronization could resolve a ready promise. Inspect
  // only captured ordinary objects; never traverse a page-inserted Proxy prototype.
  const arrayPrototype = Array.prototype, objectPrototype = Object.prototype;
  const objectPrototypeKeys = ownKeys(objectPrototype), objectPrototypeDescriptors = create(null);
  for (let i = 0; i < objectPrototypeKeys.length; i++) objectPrototypeDescriptors[objectPrototypeKeys[i]] = getOwnDescriptor(objectPrototype, objectPrototypeKeys[i]);
  function samePrivateDescriptor(left, right) {
    if (!left || !right) return left === right;
    const fields = ['value', 'writable', 'get', 'set', 'enumerable', 'configurable'];
    for (let i = 0; i < fields.length; i++) {
      const a = getOwnDescriptor(left, fields[i]), b = getOwnDescriptor(right, fields[i]);
      if (!!a !== !!b || (a && !sameValue(a.value, b.value))) return false;
    }
    return true;
  }
  const builtinNames = ['Object', 'Function', 'Array', 'String', 'Number', 'Boolean', 'Symbol', 'BigInt', 'Map', 'Set', 'WeakMap', 'WeakSet', 'Proxy', 'Reflect', 'Math', 'JSON', 'RegExp', 'Promise', 'Error', 'TypeError', 'RangeError', 'parseInt', 'parseFloat', 'isFinite', 'isNaN'];
  const builtinGlobals = create(null), builtinShapes = [];
  function rememberBuiltinShape(object) {
    const keys = ownKeys(object), descriptors = create(null);
    for (let i = 0; i < keys.length; i++) descriptors[keys[i]] = getOwnDescriptor(object, keys[i]);
    push(builtinShapes, { __proto__: null, object, keys, descriptors, prototype: getPrototype(object) });
  }
  function captureBuiltinShapes() {
    builtinShapes.length = 0;
    for (let i = 0; i < builtinNames.length; i++) {
      const descriptor = getOwnDescriptor(g, builtinNames[i]);
      builtinGlobals[builtinNames[i]] = descriptor;
      if (!descriptor) continue;
      const value = descriptor.value;
      if (!objectLike(value)) continue;
      rememberBuiltinShape(value);
      const prototype = getOwnDescriptor(value, 'prototype');
      if (prototype && objectLike(prototype.value)) rememberBuiltinShape(prototype.value);
    }
  }
  captureBuiltinShapes();
  // V8 may materialize new native builtin methods while deserializing a startup
  // snapshot. Rust calls this only at trusted rehydration, before any guest runs.
  ns.rehydrateCssEffectTrust = function () {
    trackTargetOwners = Native('targetTracking');
    delete ns.rehydrateCssEffectTrust;
    // Never forgive a modified original property if an embedder tries to attach
    // after page code. Only newly materialized keys on original builtin objects
    // may be adopted; shared Object/array and promise shapes remain strict.
    if (!safeSharedObjectPrototype() || !safePrototypeIndices(arrayPrototype) ||
        !safePrototypeIndices(objectPrototype)) return;
    for (let i = 0; i < builtinNames.length; i++)
      if (!samePrivateDescriptor(getOwnDescriptor(g, builtinNames[i]), builtinGlobals[builtinNames[i]])) return;
    for (let i = 0; i < builtinShapes.length; i++) {
      const shape = builtinShapes[i];
      if (getPrototype(shape.object) !== shape.prototype) return;
      for (let j = 0; j < shape.keys.length; j++)
        if (!samePrivateDescriptor(getOwnDescriptor(shape.object, shape.keys[j]), shape.descriptors[shape.keys[j]])) return;
    }
    for (let i = 0; i < promiseShapes.length; i++) if (!safePromiseShape(null, promiseShapes[i])) return;
    captureBuiltinShapes();
  };
  function assignmentUndefinedStackHook(shape) {
    const captured = builtinGlobals.Error;
    if (!captured || shape.object !== captured.value || shape.descriptors.prepareStackTrace) return false;
    const descriptor = getOwnDescriptor(shape.object, 'prepareStackTrace');
    if (!descriptor || !getOwnDescriptor(descriptor, 'value')) return false;
    return descriptor.value === undefined && descriptor.writable === true &&
      descriptor.enumerable === true && descriptor.configurable === true;
  }
  function sameBuiltinShapeKeys(shape, keys) {
    const ignoredStackHook = assignmentUndefinedStackHook(shape);
    if (keys.length !== shape.keys.length + (ignoredStackHook ? 1 : 0)) return false;
    let expected = 0;
    for (let index = 0; index < keys.length; index++) {
      const key = keys[index];
      if (ignoredStackHook && key === 'prepareStackTrace') continue;
      if (key !== shape.keys[expected++] || !samePrivateDescriptor(getOwnDescriptor(shape.object, key), shape.descriptors[key])) return false;
    }
    return true;
  }
  function safeBuiltinShapes() {
    for (let i = 0; i < builtinNames.length; i++)
      if (!samePrivateDescriptor(getOwnDescriptor(g, builtinNames[i]), builtinGlobals[builtinNames[i]])) return false;
    for (let i = 0; i < builtinShapes.length; i++) {
      const shape = builtinShapes[i];
      if (getPrototype(shape.object) !== shape.prototype || !sameBuiltinShapeKeys(shape, ownKeys(shape.object))) return false;
    }
    return true;
  }
  function safeSharedObjectPrototype() {
    const keys = ownKeys(objectPrototype);
    if (keys.length !== objectPrototypeKeys.length) return false;
    for (let i = 0; i < keys.length; i++)
      if (keys[i] !== objectPrototypeKeys[i] || !samePrivateDescriptor(getOwnDescriptor(objectPrototype, keys[i]), objectPrototypeDescriptors[keys[i]])) return false;
    return true;
  }
  const promiseShapes = [];
  for (const constructor of [CSSAnimation, CSSTransition]) {
    const chain = []; let prototype = constructor.prototype;
    while (prototype) { push(chain, prototype); prototype = getPrototype(prototype); }
    push(promiseShapes, chain);
  }
  function safePrototypeIndices(prototype) {
    const keys = ownKeys(prototype);
    for (let i = 0; i < keys.length; i++)
      if (typeof keys[i] === 'string' && intrinsic.test(/^(?:0|[1-9][0-9]*)$/, keys[i])) return false;
    return true;
  }
  function safePromiseShape(animation, chain) {
    if (animation && (getPrototype(animation) !== chain[0] || getOwnDescriptor(animation, 'then'))) return false;
    for (let i = 0; i < chain.length; i++)
      if (getPrototype(chain[i]) !== (chain[i + 1] || null) || getOwnDescriptor(chain[i], 'then')) return false;
    return true;
  }
  function safeInspectionPrototypes() {
    if (!safeBuiltinShapes() || !safeSharedObjectPrototype() || getPrototype(arrayPrototype) !== objectPrototype || !safePrototypeIndices(arrayPrototype) || !safePrototypeIndices(objectPrototype)) return false;
    for (let i = 0; i < promiseShapes.length; i++) if (!safePromiseShape(null, promiseShapes[i])) return false;
    return true;
  }
  function safeOwnedAnimationPromises(element) {
    const state = cssStates.get(element), indexed = targets.get(element);
    if (state) for (let i = 0; i < state.animations.length; i++)
      if (!safePromiseShape(state.animations[i].animation, promiseShapes[0])) return false;
    if (indexed) for (let i = 0; i < indexed.length; i++) {
      const record = animations.get(indexed[i]), descriptor = getOwnDescriptor(record, 'css');
      if (descriptor && !safePromiseShape(indexed[i], promiseShapes[descriptor.value.kind === CSS_ANIMATION ? 0 : 1])) return false;
    }
    return true;
  }
  ns.syncCssEffectInputs = function (element, read, inherited, snapshots, ownDisplay, displayImportant) {
    if (cssBusy.get(element) || suppressStyle || !safeOwnedAnimationPromises(element)) { inspectionUnavailable = true; return; }
    if (element === inspectionTarget) {
      inspectionNames = cssAnimationNames(read('animation-name'));
      const composition = splitList(read('animation-composition') || 'replace');
      for (let i = 0; i < composition.length; i++) if (composition[i] !== 'replace') inspectionUnsupported = true;
      const timeline = read('animation-timeline');
      if (timeline && timeline !== 'auto') inspectionUnsupported = true;
    }
    cssUpdate(element, read, inherited, snapshots, ownDisplay, displayImportant);
  };
  function effectInspectionEntry(animation, element, owned) {
    const record = animations.get(animation), effect = record.effect ? effects.get(record.effect) : null;
    const cssDescriptor = getOwnDescriptor(record, 'css'), css = cssDescriptor ? cssDescriptor.value : null;
    const effectCssDescriptor = effect ? getOwnDescriptor(effect, 'css') : null, effectCss = effectCssDescriptor ? effectCssDescriptor.value : null;
    const entry = create(null), state = effect ? effectState(record) : null;
    entry.identity = record.seq;
    entry.name = css && css.kind === CSS_ANIMATION ? css.name : '';
    entry.kind = css ? (css.kind === CSS_ANIMATION ? 'animation' : 'transition') : 'script';
    entry.play_state = playState(record);
    entry.phase = state ? state.phase : 'idle';
    entry.pending = record.task !== null;
    entry.contributes = !!state && state.activeTime !== null && record.replace !== 'removed' && effect.target === element;
    entry.fill = effect ? effect.timing.fill : 'auto';
    entry.finite = !!state && state.active !== Infinity && state.end !== Infinity;
    entry.replaced = record.replace === 'removed';
    let modified = !effect || !effectCss || effectCss.frames || effect.composite !== 'replace';
    if (effectCss) for (const key in effectCss.timing) modified = true;
    entry.script_modified = !!modified || !!record.inspectionModified || !!(effect && effect.inspectionModified) || !!(css && css.scriptPlayState);
    // A clock read alone is insufficient: the canonical finish task must have settled.
    // Keep cancelled, retargeted, pseudo, additive and script-owned effects conservative.
    entry.completed_non_filling = !!owned && entry.kind === 'animation' && !entry.script_modified &&
      css.owner === element && effect.target === element && effect.pseudo === null && entry.finite && !entry.pending &&
      !entry.replaced && entry.play_state === 'finished' && state.phase === 'after' &&
      state.activeTime === null && record.finished.state === 'resolved' &&
      (entry.fill === 'none' || entry.fill === 'auto') && record.rate > 0;
    return entry;
  }
  function presentedTargets(candidates) {
    const out = [], seen = new WeakSetType();
    setPrototype(out, null);
    const add = element => {
      if (!element || nodeType(element) !== 1 || apply(ownerGetter, element, []) !== realmDocument) return;
      if (apply(weakSetHas, seen, [element])) return;
      apply(weakSetAdd, seen, [element]); push(out, element);
    };
    for (let i = 0; i < candidates.length; i++) add(candidates[i]);
    const active = list();
    for (let i = 0; i < active.length; i++) {
      const record = animations.get(active[i]), effect = record.effect && effects.get(record.effect);
      if (effect) add(effect.target);
    }
    return out;
  }
  function presentedEntries(element) {
    const indexed = targets.get(element), entries = [];
    if (!indexed) return entries;
    const ordered = byComposite(intrinsic.map(indexed, animation => animation));
    for (let i = 0; i < ordered.length; i++) {
      const entry = effectStackEntry(ordered[i], element, null);
      if (entry) push(entries, entry);
    }
    return entries;
  }
  function presentedText(property, text, context) {
    // Legacy scalar value adapters cannot certify repaired DOM-string payloads.
    if (intrinsic.indexOf(text, '\ufffd') >= 0) return null;
    if (intrinsic.test(/(?:var|env)\(|currentcolor|(?:[\d.])(?:em|rem|ex|ch|lh|rlh|vw|vh|vmin|vmax)\b/i, text)) return null;
    const value = parseValue(property, text, context);
    if (!value) return null;
    if (value.kind !== 'discrete') return value;
    if (intrinsic.slice(property, 0, 2) === '--') return value;
    if (property === 'display' || property === 'visibility') return value;
    return null;
  }
  function presentedFrameCompatible(left, right) {
    if (referenceTransformPair(left,right))
      return symbolicTransformCompatible(left, right);
    if (lengthPercentageValue(left) && lengthPercentageValue(right)) return true;
    if (left.kind !== right.kind) return false;
    if (left.kind === 'length') return left.unit === right.unit;
    if (left.kind === 'length-list') {
      const count = lengthListRepeatCount(left, right);
      return count !== null && lengthListsCompatible(left, right, count);
    }
    return true;
  }
  function referenceTransformPair(left,right){return left.kind==='transform'&&right.kind==='transform'&&(transformReferences(left)||transformReferences(right));}
  function symbolicTransformCompatible(left, right) {
    if (!left.list.length || !right.list.length) return true;
    if (left.list.length !== right.list.length) return false;
    for (let i = 0; i < left.list.length; i++) if (left.list[i].type !== right.list[i].type) return false;
    return true;
  }
  function presentedFrameValuesSupported(frames, property, context) {
    let previous = null;
    for (let i = 0; i < frames.length; i++) {
      const value = presentedText(property, frames[i].text, context);
      if (!value) return false;
      if (previous && !presentedFrameCompatible(previous, value)) return false;
      previous = value;
    }
    return true;
  }
  function presentedNeedsBase(entry, frames) {
    if (frames[0].offset !== 0 || frames[frames.length - 1].offset !== 1) return true;
    if (entry.effect.composite !== 'replace') return true;
    return intrinsic.some(frames, frame => frame.composite !== 'auto' && frame.composite !== 'replace');
  }
  function presentedBaseSupported(property, read, context, last) {
    if (presentedContextProperty(property)) return false;
    const base = presentedText(property, read(property) || initialValue(property), context);
    if(property==='transform'&&base&&transformReferences(base))return false;
    return !!base && presentedFrameCompatible(last, base);
  }
  function presentedRawBoundary(rule, property, context) {
    const result = { found: false, start: false, end: false, valid: true };
    for (let i = 0; i < rule.length; i++) {
      const offsets = keyframeOffsets(rule[i].selector), values = rule[i].values;
      for (let j = 0; j < values.length; j++) {
        if (values[j][0] !== property) continue;
        result.found = true;
        if (!presentedText(property, values[j][1], context)) result.valid = false;
        if (contains(offsets, 0)) result.start = true;
        if (contains(offsets, 1)) result.end = true;
      }
    }
    return result;
  }
  function presentedCssRule(entry) {
    if (!entry.effect.css) return null;
    if (entry.effect.css.frames) return null;
    return entry.record.css.rule || null;
  }
  const presentedNeedsRawBounds = property => INHERITED[property] || intrinsic.slice(property, 0, 2) === '--';
  function presentedRawCssSupported(entry, property, context) {
    const css = entry.record.css;
    if (!css || css.kind !== CSS_ANIMATION) return true;
    const rule = presentedCssRule(entry);
    if (!rule) return false;
    const raw = presentedRawBoundary(rule, property, context);
    if (!raw.found || !raw.valid) return false;
    if (!presentedNeedsRawBounds(property)) return true;
    return raw.start && raw.end;
  }
  function presentedFramesSupported(entry, property, read, context, changingContext) {
    const frames = entry.effect.frames.byProperty[property];
    if (!frames) return true;
    if (!presentedRawCssSupported(entry, property, context)) return false;
    if (!presentedFrameValuesSupported(frames, property, context)) return false;
    if (!presentedNeedsBase(entry, frames)) return true;
    if(presentedReferenceFrames(property,frames,context))return false;
    const css = entry.record.css;
    if (changingContext || (css && css.kind === CSS_TRANSITION)) return false;
    const last = presentedText(property, frames[frames.length - 1].text, context);
    return presentedBaseSupported(property, read, context, last);
  }
  function presentedReferenceFrames(property,frames,context){return property==='transform'&&intrinsic.some(frames,frame=>{const value=presentedText(property,frame.text,context);return value&&transformReferences(value);});}
  function presentedRawPropertyPresent(entry, property, text) {
    if (Native('nonAnimatable', property)) return true;
    if (Native('property', idlName(property)) !== property) return false;
    if (entry.effect.frames.byProperty[property]) return true;
    let expanded = false, complete = true;
    expand(property, text, name => { expanded = true; if (!entry.effect.frames.byProperty[name]) complete = false; });
    return expanded && complete;
  }
  function presentedRulePropertiesPresent(rule, entry) {
    for (let i = 0; i < rule.length; i++) {
      const values = rule[i].values;
      for (let j = 0; j < values.length; j++)
        if (!presentedRawPropertyPresent(entry, values[j][0], values[j][1])) return false;
    }
    return true;
  }
  function presentedCssModelComplete(entry) {
    const css = entry.record.css;
    if (!css || css.kind !== CSS_ANIMATION) return true;
    if (entry.effect.css && entry.effect.css.frames) return true;
    if (!css.rule) return false;
    return presentedRulePropertiesPresent(css.rule, entry);
  }
  function presentedStackSupported(stack, read, changingContext) {
    const context = { fontSize: fontSize(read), currentColor: () => null };
    for (let i = 0; i < stack.length; i++) if (!presentedCssModelComplete(stack[i])) return false;
    const properties = stackResultProperties(stack);
    for (let i = 0; i < properties.length; i++) {
      for (let j = 0; j < stack.length; j++)
        if (!presentedFramesSupported(stack[j], properties[i], read, context, changingContext)) return false;
    }
    return true;
  }
  function presentedPairs(stack, read) {
    const out = []; setPrototype(out, null);
    if (!stack.length) return out;
    const pairs = stackResult(stack, read, () => '');
    for (let i = 0; i < pairs.length; i++) {
      const property = create(null); property.name = pairs[i][0]; property.value = pairs[i][1];
      out[out.length] = property;
    }
    return out;
  }
  function presentedCssSuppressionSupported(element, state) {
    if (!state || state.hidden !== true || state.animations.length || inspectionRenderingUncertain) return false;
    if (typeof ns.effectRenderingScopeSupported !== 'function' || !ns.effectRenderingScopeSupported(element)) return false;
    return Native('ordinaryRenderingPath', element);
  }
  function presentedMissingDefinitionsSupported(element, names, owned) {
    if (typeof ns.effectRenderingScopeSupported !== 'function' || !ns.effectRenderingScopeSupported(element)) return false;
    if (!Native('ordinaryRenderingPath', element)) return false;
    const unmatched = intrinsic.map(owned, entry => entry.name);
    for (let i = 0; i < names.length; i++) {
      const at = intrinsic.indexOf(unmatched, names[i]);
      if (at >= 0) unmatched[at] = null;
      else if (keyframesRule(names[i], element)) return false;
    }
    return !intrinsic.some(unmatched, name => name !== null);
  }
  function presentedMissingCssNames(element, names) {
    if (!cssAnimationsOn) return false;
    const state = cssStates.get(element), owned = state ? state.animations : [];
    if (names.length === owned.length) return false;
    // Canonical CSS synchronization removes animations from display-suppressed
    // elements while computed animation-name deliberately retains its declaration.
    return !presentedCssSuppressionSupported(element, state) && !presentedMissingDefinitionsSupported(element, names, owned);
  }
  function presentedTimelineSupported(read) {
    const timeline = read('animation-timeline');
    if (timeline && timeline !== 'auto') return false;
    const composition = splitList(read('animation-composition') || 'replace');
    return !intrinsic.some(composition, value => value !== 'replace');
  }
  function presentedSourceProperties(entries) {
    const properties = stackResultProperties(entries);
    for (let i = 0; i < entries.length; i++) {
      const css = entries[i].record.css, rule = css && css.rule;
      if (!rule) continue;
      for (let j = 0; j < rule.length; j++) {
        const values = rule[j].values;
        for (let k = 0; k < values.length; k++) if (!contains(properties, values[k][0])) push(properties, values[k][0]);
      }
    }
    return properties;
  }
  function presentedCustomPropertiesSupported(element, entries) {
    const properties = presentedSourceProperties(entries);
    if (!intrinsic.some(properties, property => intrinsic.slice(property, 0, 2) === '--')) return true;
    if (typeof ns.effectHasPropertyRules !== 'function') return false;
    return !ns.effectHasPropertyRules(element);
  }
  function presentedState(element, snapshot, entries, changingContext, names) {
    const read = property => ns.computedStyleValue(snapshot, property), result = create(null);
    if(!ns.effectTransformSupported(snapshot)){result.status='unknown';result.properties=presentedSourceProperties(entries);if(!contains(result.properties,'transform'))push(result.properties,'transform');setPrototype(result.properties,null);return result;}
    if (!presentedTimelineSupported(read) || presentedMissingCssNames(element, names) ||
        !presentedCustomPropertiesSupported(element, entries) || !ns.effectColorsSupported(snapshot, presentedSourceProperties(entries)) || !presentedStackSupported(entries, read, changingContext)) {
      result.status = 'unknown'; result.properties = presentedSourceProperties(entries); setPrototype(result.properties, null);
      return result;
    }
    const animation = [], transition = [];
    for (let i = 0; i < entries.length; i++) {
      const css = entries[i].record.css;
      push(css && css.kind === CSS_TRANSITION ? transition : animation, entries[i]);
    }
    result.status = 'certified';
    result.animation = presentedPairs(animation, read);
    result.transition = presentedPairs(transition, read);
    return result;
  }
  function presentedTargetData(element, snapshot, changingContext) {
    const data = create(null), indexed = targets.get(element) || [], entries = [];
    setPrototype(entries, null);
    for (let i = 0; i < indexed.length; i++) entries[entries.length] = effectInspectionEntry(indexed[i], element, !!animations.get(indexed[i]).css);
    data.effects = entries;
    data.css_animation_names = intrinsic.filter(cssAnimationNames(ns.computedStyleValue(snapshot, 'animation-name')), name => name !== null);
    setPrototype(data.css_animation_names, null);
    data.presentation = presentedState(element, snapshot, animationPresentationOn ? presentedEntries(element) : [], changingContext, data.css_animation_names);
    data.establishes_stacking_context = animationPresentationOn &&
      intrinsic.some(indexed, animation => presentedEffectContext(animation, element));
    return data;
  }
  function establishesContextProperty(property) {
    return contains(['opacity', 'transform', 'translate', 'rotate', 'scale', 'filter',
      'backdrop-filter', 'perspective', 'clip-path', 'mask', 'mask-image',
      'mix-blend-mode', 'isolation', 'contain'], property);
  }
  function presentedEffectContext(animation, element) {
    const record = contextEffectRecord(animation, element);
    if (!record) return false;
    const effect = effects.get(record.effect), css = record.css;
    if (!intrinsic.some(effect.frames.order, establishesContextProperty)) return false;
    if (css && css.kind === CSS_ANIMATION && cssKindOn(css.kind) && ownsContextAnimation(animation, element)) return true;
    // Creation switches do not cancel an already indexed/script-controlled
    // effect. Its context follows the same canonical relevance as presentation.
    return relevant(record);
  }
  function contextEffectRecord(animation, element) {
    const record = animations.get(animation);
    if (!record || !record.effect || record.replace === 'removed') return null;
    const effect = effects.get(record.effect);
    return effect.target === element && effect.pseudo === null ? record : null;
  }
  function ownsContextAnimation(animation, element) {
    const state = cssStates.get(element);
    return !!state && intrinsic.some(state.animations, entry => entry.animation === animation);
  }
  function presentedContextProperty(property) {
    return !!INHERITED[property] || intrinsic.test(/^(?:font|stroke|fill)(?:-|$)/, property) || property === 'zoom' || intrinsic.slice(property, 0, 2) === '--';
  }
  function presentedChangingContext(selected) {
    if (!animationPresentationOn) return false;
    let contributingTargets = 0;
    for (let i = 0; i < selected.length; i++) {
      const entries = presentedEntries(selected[i]);
      if (entries.length) contributingTargets++;
      if (contributingTargets > 1) return true;
      const properties = presentedSourceProperties(entries);
      if (intrinsic.some(properties, presentedContextProperty)) return true;
    }
    return false;
  }
  function presentedRenderingUncertain(selected) {
    if (!animationPresentationOn) return false;
    for (let i = 0; i < selected.length; i++) {
      const properties = presentedSourceProperties(presentedEntries(selected[i]));
      if (intrinsic.some(properties, property => property === 'display' || intrinsic.slice(property, 0, 2) === '--')) return true;
    }
    return false;
  }
  const notePresentedMembership=g.__notePresentedMembership;delete g.__notePresentedMembership;
  function appendPresentedTargets(selected, seen, expanded) {
    for (let index = 0; index < expanded.length; index++) {
      if(notePresentedMembership)notePresentedMembership(0,1);
      if (apply(weakSetHas, seen, [expanded[index]])) continue;
      apply(weakSetAdd, seen, [expanded[index]]); push(selected, expanded[index]);
    }
  }
  function preparePresentedTargets(selected,ownershipStamp) {
    const snapshots = [], batch = ns.createCssEffectInputBatch(false,ownershipStamp), seen = new WeakSetType();
    for (let i = 0; i < selected.length; i++) apply(weakSetAdd, seen, [selected[i]]);
    if(notePresentedMembership)notePresentedMembership(0,selected.length);
    for (let i = 0; i < selected.length; i++) {
      const element = selected[i];
      if (cssBusy.get(element)) return null;
      inspectionTarget = element; inspectionNames = null; inspectionUnsupported = false;
      const snapshot = ns.refreshCssEffectInputs(element, batch);
      if (!snapshot || inspectionUnavailable) return null;
      push(snapshots, snapshot);
      appendPresentedTargets(selected, seen, presentedTargets([]));
    }
    return snapshots;
  }
  function presentedRows(selected,ownershipStamp) {
    const snapshots = preparePresentedTargets(selected,ownershipStamp);
    if (!snapshots) return null;
    inspectionRenderingUncertain = presentedRenderingUncertain(selected);
    const changingContext = presentedChangingContext(selected), rows = []; setPrototype(rows, null);
    for (let i = 0; i < selected.length; i++) {
      const row = [selected[i], apply(stringifyEffects, null, [presentedTargetData(selected[i], snapshots[i], changingContext)])];
      setPrototype(row, null); rows[rows.length] = row;
    }
    return rows;
  }
  function ownedBatchStamp(document,verified){return verified===true?ns.cssEffectOwnershipStamp(document):null;}
  function presentationClockValid(time){return !host||(time!==null&&isFinite(time));}
  ns.samplePresentedEffects = function (document, candidates, ownershipVerified) {
    if (document !== realmDocument) return null;
    if (inspectingEffects || suppressStyle) return null;
    const ownershipStamp=ownedBatchStamp(document,ownershipVerified);
    const selected = presentedTargets(candidates);
    if (selected.length && !safeInspectionPrototypes()) return null;
    const time = clock();
    if (!presentationClockValid(time)) return null;
    inspectionClock = time; inspectingEffects = true; inspectionUnavailable = false; cssKeyframes = null;
    try {
      const rows = presentedRows(selected,ownershipStamp);
      if (!rows) return null;
      const metadata = create(null), result = create(null);
      metadata.sample_time = time; metadata.css_animations_enabled = cssAnimationsOn;
      metadata.css_transitions_enabled = cssTransitionsOn; metadata.presentation_suppressed = !animationPresentationOn;
      result.metadata = apply(stringifyEffects, null, [metadata]); result.targets = rows;
      return result;
    } finally { cssKeyframes = null; inspectingEffects = false; inspectionTarget = null; inspectionNames = null; inspectionClock = null; inspectionRenderingUncertain = false; }
  };
  // Passive index read: does not synchronize style, advance time, or queue tasks.
  // The host must separately prove no declarative effects can be created later.
  ns.hasNoIndexedCssEffects = function (element) {
    if (inspectingEffects || suppressStyle || cssBusy.get(element) || !safeInspectionPrototypes()) return null;
    if (nodeType(element) !== 1 || (apply(ownerGetter, element, []) || realmDocument) !== realmDocument) return null;
    const indexed = targets.get(element), state = cssStates.get(element);
    return (!indexed || indexed.length === 0) && (!state || state.animations.length === 0);
  };
  ns.inspectElementCssEffects = function (element) {
    if (inspectingEffects || suppressStyle || cssBusy.get(element) || !safeInspectionPrototypes()) return null;
    if (nodeType(element) !== 1 || (apply(ownerGetter, element, []) || realmDocument) !== realmDocument) return null;
    inspectionClock = clock();
    inspectingEffects = true; inspectionUnavailable = false; inspectionTarget = element; inspectionNames = null; inspectionUnsupported = false; cssKeyframes = null;
    try {
      if (!ns.refreshCssEffectInputs(element) || inspectionUnavailable) return null;
      const result = create(null), entries = [], seen = new WeakSetType();
      setPrototype(entries, null);
      const state = cssStates.get(element), owned = state ? state.animations : [];
      for (let i = 0; i < owned.length; i++) {
        apply(weakSetAdd, seen, [owned[i].animation]);
        entries[entries.length] = effectInspectionEntry(owned[i].animation, element, true);
      }
      const indexed = targets.get(element);
      if (indexed) for (let i = 0; i < indexed.length; i++) if (!apply(weakSetHas, seen, [indexed[i]]))
        entries[entries.length] = effectInspectionEntry(indexed[i], element, false);
      const names = []; setPrototype(names, null);
      if (!inspectionNames) return null;
      for (let i = 0; i < inspectionNames.length; i++) if (inspectionNames[i] !== null) names[names.length] = inspectionNames[i];
      result.unsupported = inspectionUnsupported;
      result.animation_names = names;
      result.sample_time = inspectionClock;
      result.effects = entries;
      result.css_animations_enabled = cssAnimationsOn;
      result.css_transitions_enabled = cssTransitionsOn;
      result.presentation_suppressed = !animationPresentationOn;
      return apply(stringifyEffects, null, [result]);
    } finally { cssKeyframes = null; inspectingEffects = false; inspectionTarget = null; inspectionNames = null; inspectionClock = null; inspectionRenderingUncertain = false; }
  };
  // The switched-on kinds' update (set_css_animations / set_css_transitions).
  function cssRun(element, read, underlying, hidden) {
    cssState(element).hidden = hidden;
    if (cssAnimationsOn) cssAnimations(element, read, underlying, hidden);
    if (cssTransitionsOn) cssTransitions(element, read, underlying, hidden);
  }
  // getAnimations() flushes style: every element of the tree resolves its style once.
  function cssFlushVisit(node, batch) {
    for (let child = apply(firstChild, node, []); child; child = apply(nextSibling, child, [])) {
      if (nodeType(child) !== 1) continue;
      if (!ns.refreshCssLifecycleInputs(child, batch)) throw new ErrorType('CSS effect discovery is unavailable during another style read');
      cssFlushVisit(child, batch);
    }
  }
  function cssFlush(node) {
    if (!computedStyle) return;
    if (inspectingEffects || suppressStyle) throw new ErrorType('CSS effect discovery is unavailable during another style read');
    const outerClock = inspectionClock, outerUnavailable = inspectionUnavailable;
    inspectingEffects = true; inspectionUnavailable = false; cssKeyframes = null;
    try {
      inspectionClock = outerClock === null ? clock() : outerClock;
      cssFlushVisit(node, ns.createCssEffectInputBatch(true));
    } finally { cssKeyframes = null; inspectingEffects = false; inspectionClock = outerClock; inspectionUnavailable = outerUnavailable; }
  }
  const cssClass = record => record.css ? record.css.kind : SCRIPT;
  // https://drafts.csswg.org/css-transitions-2/#animation-composite-order and its css-animations-2
  // counterpart: transitions, then CSS animations (tree order of the owner, then generation /
  // list position), then script animations in creation order.
  function compositeOrder(a, b) {
    const left = animations.get(a), right = animations.get(b), kind = cssClass(left) - cssClass(right);
    if (kind || !left.css) return kind || left.seq - right.seq;
    if (left.css.owner !== right.css.owner) return apply(comparePosition, left.css.owner, [right.css.owner]) & 4 ? -1 : 1;
    if (left.css.kind === CSS_ANIMATION) return left.css.index - right.css.index;
    return left.css.generation !== right.css.generation ? left.css.generation - right.css.generation : left.css.property < right.css.property ? -1 : 1;
  }

  // Element.animate / getAnimations and DocumentOrShadowRoot.getAnimations
  const byComposite = list => { for (let i = 1; i < list.length; i++) { const item = list[i]; let j = i - 1; while (j >= 0 && compositeOrder(list[j], item) > 0) { list[j + 1] = list[j]; j--; } list[j + 1] = item; } return list; };
  function collect(test) {
    const out = [];
    for (let at = 0, all = list(); at < all.length; at++) { const animation = all[at];
      const record = animations.get(animation);
      if (!relevant(record)) continue;
      const effect = effects.get(record.effect);
      if (effect.target && test(effect)) push(out, animation);
    }
    return byComposite(out);
  }
  const elementPrototype = g.Element.prototype;
  method(elementPrototype, 'animate', function (keyframes, options) {
    if (!isElement(this)) throw illegal();
    const prefix = executing('animate', 'Element');
    if (!arguments.length) throw new ErrorType(`${prefix}1 argument required, but only 0 present.`);
    if (keyframes !== null && keyframes !== undefined && !objectLike(keyframes)) throw new ErrorType(`${prefix}parameter 1 is not of type 'object'.`);
    const effect = construct(function () {}, [], KeyframeEffect);
    // KeyframeAnimationOptions members convert with the dictionary, before keyframes.
    const animationOptions = createEffect(effect, this, keyframes, options, prefix, input => {
      const result = { id: '', timeline: undefined, hasTimeline: false, range: [undefined, undefined] };
      if (input === null) return result;
      let value;
      if ((value = input.id) !== undefined) result.id = string(value);
      if ((value = input.rangeEnd) !== undefined) result.range[1] = rangeInput(value, prefix, member(prefix, 'rangeEnd', 'KeyframeAnimationOptions'));
      if ((value = input.rangeStart) !== undefined) result.range[0] = rangeInput(value, prefix, member(prefix, 'rangeStart', 'KeyframeAnimationOptions'));
      if ((value = input.timeline) !== undefined) {
        result.hasTimeline = true;
        if (value !== null && !(objectLike(value) && timelines.has(value))) throw new ErrorType(`${member(prefix, 'timeline', 'KeyframeAnimationOptions')}Failed to convert value to 'AnimationTimeline'.`);
        result.timeline = value;
      }
      return result;
    });
    const range = [rangeOffset(animationOptions.range[0], prefix, 0), rangeOffset(animationOptions.range[1], prefix, 100)];
    const timeline = animationOptions.hasTimeline ? animationOptions.timeline : documentTimeline(apply(ownerGetter, this, []) || realmDocument);
    const animation = construct(TargetType, [], Animation);
    const record = newAnimation(animation, effect, timeline);
    record.id = animationOptions.id;
    record.range = range;
    // Blink plays only through a timeline; an explicit null timeline leaves the animation idle.
    if (timeline !== null) play(animation, record, true, prefix);
    track(animation);
    return animation;
  }, 1);
  // ---- Timeline ranges (turbo-dom#340) -------------------------------------------------------
  // An animation's attachment range: null (normal) or a <timeline-range-name> ('none' without
  // one) and an offset { name, unit: 'px' | 'percent', value }. Ranges only place an animation
  // on a scroll or view timeline; the conversions and errors are Chrome 156's (an offset Blink
  // cannot keep as px or a percentage, such as 1em or calc(), reads 0px).
  const RANGE_NAMES = ['cover', 'contain', 'entry', 'exit', 'entry-crossing', 'exit-crossing', 'scroll'];
  const RANGE_UNITS = ['em', 'rem', 'ex', 'rex', 'ch', 'rch', 'ic', 'ric', 'cap', 'rcap', 'lh', 'rlh', 'vw', 'vh', 'vi', 'vb', 'vmin', 'vmax', 'svw', 'svh', 'svi', 'svb', 'svmin', 'svmax', 'lvw', 'lvh', 'lvi', 'lvb', 'lvmin', 'lvmax', 'dvw', 'dvh', 'dvi', 'dvb', 'dvmin', 'dvmax', 'cqw', 'cqh', 'cqi', 'cqb', 'cqmin', 'cqmax', 'cm', 'mm', 'q', 'in', 'pt', 'pc'];
  const RANGE_LENGTH = /^[+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?(px|%|[a-z]+)?$/i;
  const rangeInvalid = prefix => new ErrorType(`${prefix}Animation range must be a name <length-percent> pair`);
  // A string input: 'normal', or a range name and / or a length-percentage offset.
  function rangeText(value, prefix) {
    if (typeof value === 'symbol') throw new ErrorType(`${prefix}Cannot convert a Symbol value to a string`);
    const text = intrinsic.trim(string(value)), lower = intrinsic.toLowerCase(text);
    if (lower === 'normal') return null;
    const space = intrinsic.indexOf(text, ' '), head = intrinsic.toLowerCase(space < 0 ? text : intrinsic.slice(text, 0, space));
    const named = contains(RANGE_NAMES, head);
    const rest = named ? (space < 0 ? '' : intrinsic.trim(intrinsic.slice(text, space))) : text;
    const offset = rest === '' ? undefined : rangeLength(rest);
    if (offset === null || (!named && offset === undefined)) throw rangeInvalid(prefix);
    return { name: named ? head : 'none', offset };
  }
  // A string offset: [unit, value], ['length'] for one kept as 0px, null when it is none.
  function rangeLength(text) {
    if (intrinsic.test(/^(?:calc|min|max|clamp)\(.*\)$/i, text)) return ['length'];
    const match = intrinsic.exec(RANGE_LENGTH, text);
    if (!match) return null;
    const number = +intrinsic.slice(text, 0, text.length - (match[1] ? match[1].length : 0)), unit = match[1] ? intrinsic.toLowerCase(match[1]) : '';
    if (unit === '%') return ['percent', number];
    if (unit === 'px' || (unit === '' && number === 0)) return ['px', number];
    return contains(RANGE_UNITS, unit) ? ['length'] : null;
  }
  // Any object (null included) is a TimelineRangeOffset dictionary: offset, then rangeName.
  function rangeInput(value, prefix, memberPrefix) {
    if (value !== null && value !== undefined && !objectLike(value)) return rangeText(value, prefix);
    const input = value === null || value === undefined ? {} : value;
    const offset = input.offset, typed = ns.typedOmRange;
    let kind;
    if (offset !== undefined) {
      kind = typed.kind(offset);
      if (kind === undefined) throw new ErrorType(`${member(memberPrefix, 'offset', 'TimelineRangeOffset')}Failed to convert value to 'CSSNumericValue'.`);
    }
    const name = input.rangeName === undefined ? 'none' : enumeration(input.rangeName, ['none', ...RANGE_NAMES], memberPrefix, 'rangeName', 'TimelineRangeOffset', 'TimelineRange');
    return { name, offset: kind, typed: true };
  }
  // The stored range of a converted input (`fallback`: the end offset percentage without one).
  function rangeOffset(input, prefix, fallback) {
    if (input === undefined || input === null) return null;
    if (input.offset === null) throw new ErrorType(`${prefix}CSSNumericValue must use an absolute length or percentage for animation range.`);
    if (input.offset === undefined) return { name: input.name, unit: 'percent', value: fallback };
    const [unit, value] = input.offset;
    return unit === 'length' ? { name: input.name, unit: 'px', value: 0 } : { name: input.name, unit, value };
  }
  function rangeObject(range) {
    if (range === null) return 'normal';
    const result = {};
    result.offset = ns.typedOmRange.unit(range.value, range.unit);
    result.rangeName = range.name;
    return result;
  }
  method(elementPrototype, 'getAnimations', function (options) {
    if (!isElement(this)) throw illegal();
    const prefix = executing('getAnimations', 'Element');
    const input = dictionary(options, prefix, 'GetAnimationsOptions');
    const subtree = input !== null && !!input.subtree;
    const element = this;
    if (!apply(connectedGetter, element, [])) return [];
    // The owning document does not traverse a shadow root, including closed roots.
    // Flush this element's actual native tree before collecting its effects.
    cssFlush(apply(rootOf, element, []));
    // Pseudo-element targets count only once the pseudo-element is generated; without a
    // layout tree none is, so subtree queries skip them as Chrome does for content-less ones.
    return collect(effect => effect.pseudo === null && (effect.target === element || (subtree && apply(containsNode, element, [effect.target]))));
  }, 0);
  const root = node => apply(rootOf, node, []);
  accessor(g.Document.prototype, 'timeline', function () { if (nodeType(this) !== 9) throw illegal(); return documentTimeline(this); });
  method(g.Document.prototype, 'getAnimations', function () {
    if (nodeType(this) !== 9) throw illegal();
    const document = this;
    cssFlush(document);
    return collect(effect => root(effect.target) === document);
  }, 0);
  if (g.ShadowRoot) method(g.ShadowRoot.prototype, 'getAnimations', function () {
    try { apply(shadowMode.get, this, []); } catch (error) { throw illegal(); }
    const shadow = this;
    cssFlush(shadow);
    return collect(effect => root(effect.target) === shadow);
  }, 0);

  // Host presentation is independent of canonical effect creation and timing.
  let animationPresentationOn = true;
  ns.setAnimationPresentation = function (on) {
    on = !!on;
    if (on === animationPresentationOn) return;
    animationPresentationOn = on;
    ns.invalidateComputedStyles();
  };

  // set_css_transitions / set_css_animations (turbo-dom#313): each kind runs, and dispatches
  // its events, only while its switch is on (both are, as in Chrome). Off is jsdom 27's: no
  // CSS transition / @keyframes animation is created, so getComputedStyle reports the
  // declared value at once and no event of that kind fires. With both off the Web Animations
  // interfaces and members jsdom lacks are hidden too; either switch back on restores them as
  // they were. A switch change re-runs every element's next CSS update.
  let cssTransitionsOn = true, cssAnimationsOn = true, cssAnyOn = true, jsdomHidden = null;
  const jsdomSurface = [[g, 'Animation'], [g, 'AnimationEffect'], [g, 'AnimationTimeline'], [g, 'DocumentTimeline'], [g, 'KeyframeEffect'],
    [g, 'AnimationPlaybackEvent'], [g, 'CSSAnimation'], [g, 'CSSTransition'], [g, 'AnimationEvent'], [elementPrototype, 'animate'],
    [elementPrototype, 'getAnimations'], [g.Document.prototype, 'getAnimations'], [g.Document.prototype, 'timeline']];
  if (g.ShadowRoot) push(jsdomSurface, [g.ShadowRoot.prototype, 'getAnimations']);
  function cssSwitched() {
    cssUpdates = store();
    cssAnyOn = cssTransitionsOn || cssAnimationsOn;
    const hide = !cssAnyOn;
    if (hide === (jsdomHidden !== null)) return;
    if (hide) jsdomHidden = intrinsic.map(jsdomSurface, ([object, name]) => { const descriptor = getOwnDescriptor(object, name); delete object[name]; return descriptor; });
    else { for (let i = 0; i < jsdomSurface.length; i++) if (jsdomHidden[i]) define(jsdomSurface[i][0], jsdomSurface[i][1], jsdomHidden[i]); jsdomHidden = null; }
  }
  ns.setCssTransitions = function (on) { cssTransitionsOn = !!on; cssSwitched(); };
  ns.setCssAnimations = function (on) { cssAnimationsOn = !!on; cssSwitched(); };

  // The embedding's rendering-frame host. A runtime with its own frame scheduler installs it
  // once; otherwise a timer-driven default keeps document timelines advancing.
  const installHost = value => { host = value; lastClock = -Infinity; schedule(); };
  ns.installAnimationHost = value => { delete ns.installAnimationHost; installHost(value); };
  ns.smilHostNow = clock;
  ns.smilRequestFrame = requestFrame;
  if (ns.smilHasLive && ns.smilHasLive()) requestFrame();
  const timer = typeof g.setTimeout === 'function' ? g.setTimeout : null;
  const performance = g.performance, perfNow = performance && typeof performance.now === 'function' ? performance.now : null;
  if (timer && perfNow) {
    let frameTime = null;
    const now = () => apply(perfNow, performance, []);
    host = {
      now: () => frameTime !== null ? frameTime : now(),
      frame(handler) {
        apply(timer, g, [() => {
          frameTime = now(); handler.update();
          apply(timer, g, [() => { handler.dispatch(); handler.commit(); frameTime = null; }, 0]);
        }, 16]);
      },
      task(callback) { apply(timer, g, [callback, 0]); },
    };
  }
  if (ns.smilHasLive && ns.smilHasLive()) requestFrame();
  const recoverComputedInspection = ns.recoverComputedInspection;
  g.__captureTerminationRecovery = function () {
    inspectingEffects = false; inspectionUnavailable = false; inspectionTarget = null;
    inspectionNames = null; inspectionUnsupported = false; inspectionRenderingUncertain = false;
    inspectionClock = null; cssKeyframes = null; suppressStyle = false;
    cssBusy = store(); cssUpdates = store();
    recoverComputedInspection();
  };
})();
