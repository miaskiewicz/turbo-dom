// Runtime-private host input. No Window method can mint trusted events.
import {
  dispatchTrustedEvent,
  eventWindowOwnsDocument,
  eventDocumentHasWindow,
  isEventTarget,
  PointerEvent,
  MouseEvent,
  TouchEvent,
  FocusEvent,
} from './events.mjs';
import {
  domError,
  readHostFocus,
  applyHostFocus,
  isRuntimeElement,
  privateBaseOwner,
  privateBaseRoot,
  privateBaseShadowHost,
  customElementTreeConnected,
  readPrivateTreeParent,
  selectorQueryShadowRoot,
} from './dom.mjs';

import { documentUsesStandard } from './conformance.mjs';

const own = Object.hasOwn;
const devices = new WeakMap();
const apply = Reflect.apply,
  define = Object.defineProperty;
const getDevice = WeakMap.prototype.get,
  setDevice = WeakMap.prototype.set,
  clearDevice = WeakMap.prototype.delete,
  hasDevice = WeakMap.prototype.has;
const weak = globalThis.WeakRef,
  deref = weak?.prototype.deref;
const endsWith = String.prototype.endsWith,
  startsWith = String.prototype.startsWith;
const values = Array.prototype.values;
const listKey = Symbol();
const source = Object.freeze({ firesTouchEvents: true });
const finite = Number.isFinite;
const freeze = Object.freeze;
const TypeError = globalThis.TypeError,
  RangeError = globalThis.RangeError;

export function resetTouchDevice(document) {
  apply(clearDevice, devices, [document]);
}

// No guest-mutable prototypes, iterators, species constructors or setters
// receive the host's contact records. TouchList exposes public snapshots only.
function sequence() {
  return { __proto__: null, length: 0 };
}
function select(items, predicate) {
  const result = sequence();
  for (let i = 0; i < items.length; i++) if (predicate(items[i])) result[result.length++] = items[i];
  return result;
}
function map(items, convert) {
  const result = sequence();
  for (let i = 0; i < items.length; i++) result[result.length++] = convert(items[i], i);
  return result;
}
function find(items, predicate) {
  for (let i = 0; i < items.length; i++) if (predicate(items[i])) return items[i];
}
const coordinates = [
  'clientX',
  'clientY',
  'pageX',
  'pageY',
  'screenX',
  'screenY',
  'radiusX',
  'radiusY',
  'rotationAngle',
  'force',
];

export class Touch {
  constructor(init) {
    if (init?.identifier === undefined || !isEventTarget(init.target))
      throw new TypeError('Expected identifier and EventTarget');
    define(this, 'identifier', { __proto__: null, value: +init.identifier | 0, enumerable: true });
    define(this, 'target', { __proto__: null, value: init.target, enumerable: true });
    for (let i = 0; i < coordinates.length; i++) {
      const key = coordinates[i];
      const value = +(init[key] ?? 0);
      if (!finite(value)) throw new TypeError('Touch coordinates must be finite');
      define(this, key, { __proto__: null, value, enumerable: true });
    }
    freeze(this);
  }
  get [Symbol.toStringTag]() {
    return 'Touch';
  }
}

export class TouchList {
  #items;
  constructor(key, items) {
    if (key !== listKey) throw new TypeError('Illegal constructor');
    this.#items = items;
    for (let i = 0; i < items.length; ++i)
      define(this, i, { __proto__: null, value: items[i], enumerable: true });
    freeze(this);
  }
  get length() {
    return this.#items.length;
  }
  item(index) {
    if (!arguments.length) throw new TypeError('Index required');
    return this.#items[index >>> 0] ?? null;
  }
  [Symbol.iterator]() {
    return apply(values, this.#items, []);
  }
  get [Symbol.toStringTag]() {
    return 'TouchList';
  }
}

function lookup(element, id, count, operation) {
  if (!isRuntimeElement(element)) throw new TypeError('Illegal invocation');
  if (!count)
    throw new TypeError(
      "Failed to execute '" + operation + "' on 'Element': 1 argument required, but only 0 present.",
    );
  const pointer = +id | 0;
  const document = privateBaseOwner(element);
  const active = eventDocumentHasWindow(document);
  const device = active && apply(getDevice, devices, [document]);
  const c = device ? find(device.contacts, (c) => c.pointer === pointer) : null;
  return { __proto__: null, pointer, c, active };
}

export function hasCapture(element, id, count) {
  const { c } = lookup(element, id, count, 'hasPointerCapture');
  return !c?.internalCapture && c?.pending === element;
}

export function changeCapture(element, id, set, count) {
  const { pointer, c, active } = lookup(
    element,
    id,
    count,
    set ? 'setPointerCapture' : 'releasePointerCapture',
  );
  if (!active) return;
  if (pointer !== 1 && !c) throw domError('NotFoundError', 'No active pointer');
  if (set) setCapture(element, c);
  else if (c && !c.internalCapture && c.pending === element) c.pending = null;
}
function setCapture(element, c) {
  if (!connected(element, privateBaseOwner(element))) throw domError('InvalidStateError', 'Detached element');
  if (c?.down) {
    c.internalCapture = false;
    c.pending = element;
  }
}

function connected(element, document) {
  return (
    isRuntimeElement(element) && privateBaseOwner(element) === document && customElementTreeConnected(element)
  );
}

function prepare(device, document, phase, points) {
  if (
    phase !== 'pointerDown' &&
    phase !== 'pointerMove' &&
    phase !== 'pointerUp' &&
    phase !== 'pointerCancel'
  )
    throw new TypeError('Bad touch phase');
  const start = phase === 'pointerDown';
  if (!points.length || points.length + (start ? device.contacts.length : 0) > 10)
    throw new RangeError('Bad contact count');
  const batch = { __proto__: null };
  return map(points, ({ hit, id, x, y }, index) => {
    checkPoint(document, hit, id, x, y);
    const previous = find(device.contacts, (c) => c.id === id);
    if (batch[id] || start === !!previous) throw new TypeError('Bad contact sequence');
    batch[id] = true;
    return previous
      ? { __proto__: null, previous, hit, x, y }
      : {
          __proto__: null,
          document,
          hit,
          id,
          x,
          y,
          target: hit,
          pointer: device.last + index + 1,
          primary: !device.contacts.length && index === 0,
          internalCapture: own(points[index], 'internalHit') && points[index].internalHit === true,
          pending: null,
          captured: null,
          over: null,
          down: true,
          moved: false,
          mouse: true,
        };
  });
}
function checkPoint(document, hit, id, x, y) {
  if (!isRuntimeElement(hit) || privateBaseRoot(hit) !== document)
    throw new TypeError('Expected a connected light-DOM hit');
  if ((id | 0) !== id || !finite(x) || !finite(y)) throw new TypeError('Bad touch point');
}
function begin(device, point) {
  if (point.previous) {
    const { previous, hit, x, y } = point;
    previous.hit = hit;
    previous.x = x;
    previous.y = y;
    return previous;
  }
  device.last = point.pointer;
  device.contacts[device.contacts.length++] = point;
  return point;
}

function send(win, target, event) {
  const document = win.document;
  assertLive(win, document);
  if (target !== document) checkOwner(target, document);
  const accepted = dispatchTrustedEvent(target, event);
  if (target !== document) checkOwner(target, document);
  assertLive(win, document);
  return accepted;
}
function assertLive(win, document) {
  if (!eventWindowOwnsDocument(win, document) || !apply(hasDevice, devices, [document]))
    throw new TypeError('Window retired');
}

function pointer(win, c, target, type, relatedTarget = null) {
  const bubbles = !apply(endsWith, type, ['enter']) && !apply(endsWith, type, ['leave']);
  const cancelable = bubbles && !apply(endsWith, type, ['capture']) && type !== 'pointercancel';
  const mouse = apply(startsWith, type, ['mouse']);
  const Constructor = mouse ? MouseEvent : PointerEvent;
  const size = c.ended ? 1 : 2;
  const event = new Constructor(type, {
    __proto__: null,
    relatedTarget,
    sourceCapabilities: mouse ? source : null,
    view: win,
    bubbles,
    composed: bubbles,
    cancelable,
    pointerId: c.pointer,
    pointerType: 'touch',
    isPrimary: c.primary,
    clientX: c.x,
    clientY: c.y,
    screenX: c.x,
    screenY: c.y,
    button: c.button,
    buttons: +c.down,
    pressure: c.down ? 0.5 : 0,
    width: size,
    height: size,
  });
  return send(win, target, event);
}

function path(element) {
  const nodes = sequence();
  for (let n = element; n; n = readPrivateTreeParent(n) || privateBaseShadowHost(n))
    nodes[nodes.length++] = n;
  return nodes;
}
function boundaryPaths(from, target) {
  const leave = path(from),
    enter = path(target);
  while (leave.length && leave[leave.length - 1] === enter[enter.length - 1]) {
    leave.length--;
    enter.length--;
  }
  return { leave, enter };
}
function boundary(win, c, target, prefix = 'pointer') {
  if (target === c.over) return;
  if (c.over) checkOwner(c.over, c.document);
  const from = connected(c.over, c.document) ? c.over : null;
  const { leave, enter } = boundaryPaths(from, target);
  if (from) pointer(win, c, from, prefix + 'out', target);
  for (let i = 0; i < leave.length; i++) pointer(win, c, leave[i], prefix + 'leave', target);
  if (target) pointer(win, c, target, prefix + 'over', c.over);
  for (let i = enter.length - 1; i >= 0; i--) pointer(win, c, enter[i], prefix + 'enter', c.over);
  c.over = target;
}
function capture(win, c) {
  if (!connected(c.pending, c.document)) c.pending = null;
  if (c.captured && c.captured !== c.pending)
    pointer(win, c, connected(c.captured, c.document) ? c.captured : c.document, 'lostpointercapture');
  const pending = c.pending;
  boundary(win, c, pending || c.hit);
  if (pending && c.captured !== pending) pointer(win, c, pending, 'gotpointercapture');
  c.captured = pending;
}
function dispatchPointer(win, c, phase) {
  c.button = phase === 'pointerMove' || phase === 'pointerCancel' ? -1 : 0;
  c.down = phase === 'pointerDown' || phase === 'pointerMove';
  c.ended = phase === 'pointerUp';
  checkTree(c.target, c.document);
  capture(win, c);
  if (phase === 'pointerDown') {
    c.pending = c.hit;
    c.mouse = pointer(win, c, c.hit, 'pointerdown');
  } else if (c.down) {
    c.moved = true;
    pointer(win, c, c.over, 'pointermove');
  } else {
    pointer(win, c, c.over, phase === 'pointerUp' ? 'pointerup' : 'pointercancel');
    c.pending = null;
    if (c.captured)
      pointer(win, c, connected(c.captured, c.document) ? c.captured : c.document, 'lostpointercapture');
    boundary(win, c, null);
  }
}
function checkOwner(target, document) {
  if (privateBaseOwner(target) !== document) throw new TypeError('Touch target changed trees');
}
function checkTree(target, document) {
  checkOwner(target, document);
  if (selectorQueryShadowRoot(target)) throw new TypeError('Touch target changed trees');
}
function contact(c) {
  checkTree(c.target, c.document);
  return new Touch({
    __proto__: null,
    identifier: c.id,
    target: c.target,
    clientX: c.x,
    clientY: c.y,
    pageX: c.x,
    pageY: c.y,
    screenX: c.x,
    screenY: c.y,
    radiusX: 1,
    radiusY: 1,
    force: 0.5,
  });
}
function touch(win, device, changed, phase) {
  const type = {
    pointerDown: 'touchstart',
    pointerMove: 'touchmove',
    pointerUp: 'touchend',
    pointerCancel: 'touchcancel',
  }[phase];
  const touches = map(device.contacts, contact),
    delta = map(changed, contact);
  const sent = sequence();
  for (let i = 0; i < changed.length; i++) {
    const target = changed[i].target;
    if (find(sent, (prior) => prior === target)) continue;
    sent[sent.length++] = target;
    const forTarget = (t) => t.target === target;
    const event = new TouchEvent(type, {
      __proto__: null,
      bubbles: true,
      cancelable: type !== 'touchcancel' && !(type === 'touchend' && changed[0].moved),
      composed: true,
      view: win,
      sourceCapabilities: source,
      touches: new TouchList(listKey, touches),
      changedTouches: new TouchList(listKey, select(delta, forTarget)),
      targetTouches: new TouchList(listKey, select(touches, forTarget)),
    });
    if (!send(win, target, event)) device.tap = false;
  }
}
function focusEvent(win, target, relatedTarget, type, bubbles) {
  send(
    win,
    target,
    new FocusEvent(type, {
      __proto__: null,
      view: win,
      composed: true,
      bubbles,
      relatedTarget,
      sourceCapabilities: source,
    }),
  );
}
// The host selects focusable hits. Send trusted focus transitions through
// the private dispatcher, preserving focus changes by reentrant listeners.
function focusHit(win, c) {
  const { document, hit } = c;
  assertLive(win, document);
  const old = readHostFocus(document);
  if (old === hit) return;
  const previous = connected(old, document) ? old : null;
  if (previous) {
    applyHostFocus(document, null);
    focusEvent(win, previous, hit, 'blur', false);
    focusEvent(win, previous, readHostFocus(document) === null ? hit : null, 'focusout', true);
    if (readHostFocus(document) !== null) return;
  }
  if (!connected(hit, document)) return;
  applyHostFocus(document, hit);
  focusEvent(win, hit, previous, 'focus', false);
  if (readHostFocus(document) === hit) focusEvent(win, hit, previous, 'focusin', true);
}
function compatibility(win, device, c, focus) {
  const prior = device.hover && apply(deref, device.hover, []);
  c.over = connected(prior, c.document) ? prior : null;
  device.hover = new weak(c.hit);
  boundary(win, c, c.hit, 'mouse');
  const init = {
    __proto__: null,
    view: win,
    bubbles: true,
    cancelable: true,
    composed: true,
    sourceCapabilities: source,
    clientX: c.x,
    clientY: c.y,
    screenX: c.x,
    screenY: c.y,
  };
  if (c.mouse) {
    send(win, c.hit, new MouseEvent('mousemove', init));
    if (
      send(win, c.hit, new MouseEvent('mousedown', { __proto__: null, ...init, detail: 1, buttons: 1 })) &&
      focus &&
      focus(c.hit) === true
    )
      focusHit(win, c);
    send(win, c.hit, new MouseEvent('mouseup', { __proto__: null, ...init, detail: 1 }));
  }
  send(
    win,
    c.hit,
    new PointerEvent('click', {
      __proto__: null,
      ...init,
      detail: 1,
      pointerId: c.pointer,
      pointerType: 'touch',
    }),
  );
}

// Each tick contains changed contacts. Host coordinates are CSS pixels on
// unscrolled fixtures. Movement means the host recognized manipulation.
// The optional host focus policy returns true for a focusable tap hit.
export function dispatchHostTouches(win, phase, points, focus) {
  const document = win.document;
  if (!eventWindowOwnsDocument(win, document)) throw new TypeError('Expected a live Window');
  const device = apply(getDevice, devices, [document]) || { __proto__: null, contacts: sequence(), last: 1 };
  if (device.busy) throw new TypeError('Touch dispatch in progress');
  const plan = prepare(device, document, phase, points);
  apply(setDevice, devices, [document, device]);
  device.busy = true;
  try {
    // DOM-DEVIATION:touch-contact-batch Chrome 158 CDP splits down and up only.
    if (
      (phase === 'pointerDown' || phase === 'pointerUp') &&
      !documentUsesStandard(document, 'touch-contact-batch')
    ) {
      for (let i = 0; i < plan.length; i++) dispatchTick(win, device, phase, [plan[i]], focus);
    } else dispatchTick(win, device, phase, plan, focus);
  } catch (error) {
    device.contacts = sequence();
    throw error;
  } finally {
    device.busy = false;
  }
}

function dispatchTick(win, device, phase, plan, focus) {
  const changed = map(plan, (p) => begin(device, p));
  if (phase === 'pointerDown') device.tap = device.contacts.length === 1;
  for (let i = 0; i < changed.length; i++) dispatchPointer(win, changed[i], phase);
  device.contacts = select(device.contacts, (c) => c.down);
  touch(win, device, changed, phase);
  const c = changed[0];
  if (phase === 'pointerUp' && device.tap && !c.moved && connected(c.hit, c.document))
    compatibility(win, device, c, focus);
}
