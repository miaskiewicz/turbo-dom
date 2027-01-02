import {exposeInterface} from './webidl-descriptors.mjs';
import { signalAborted, signalSubscription, signalListenerChanged, signalStates } from './abort-signal-state.mjs';

import { documentUsesStandard, conformanceUsesStandard } from './conformance.mjs';
// Event system — implemented fully (it's small and load-bearing; laziness saves
// nothing here). Capture + target + bubble phases, composedPath, stop/prevent.

// The embedder clock is shared with window.performance; capture host methods
// before page code can replace them. The clock is shared across windows; on
// hosts without performance.now, Date.now uses epoch time instead.
// Inline event-handler content attribute support. The embedder (per-url-runner,
// browser-env binding, …) installs a compiler via `setInlineEventHandlerCompiler`
// on a Document; the compiler takes (sourceCode, element) and returns a Function
// in the embedder's own realm (so that handler scope resolves the test harness's
// globals). `invoke` compiles lazily, right before snapshotting listeners for a
// node, so on<type> attributes written by the parser or by setAttribute are
// picked up without a document-wide pre-scan.
const inlineHandlerCompilers = new WeakMap();
const inlineHandlerCompiledSlots = new WeakMap();
let inlineHandlerAnyRegistered = false;
export function setInlineEventHandlerCompiler(document, compiler) {
  if (compiler === null || compiler === undefined) inlineHandlerCompilers.delete(document);
  else { inlineHandlerCompilers.set(document, compiler); inlineHandlerAnyRegistered = true; }
}
export function getInlineEventHandlerCompiler(document) { return inlineHandlerCompilers.get(document) || null; }
function resolveInlineCompiler(node) {
  if (typeof node.hasAttribute !== 'function' || typeof node.getAttribute !== 'function') return null;
  const doc = node.ownerDocument || node;
  return inlineHandlerCompilers.get(doc) || null;
}
function readInlineHandlerSource(node, type) {
  const attrName = 'on' + type;
  return node.hasAttribute(attrName) ? node.getAttribute(attrName) : null;
}
function cachedInlineFn(node, type, src) {
  let compiled = inlineHandlerCompiledSlots.get(node);
  if (!compiled) { compiled = new Map(); inlineHandlerCompiledSlots.set(node, compiled); }
  const seen = compiled.get(type);
  return { compiled, fresh: seen?.src === src };
}
function swapInlineListener(node, type, prev, fn) {
  const slot = '__on_' + type;
  if (prev) { try { node.removeEventListener(type, prev); } catch { /* ignore */ } }
  node[slot] = fn;
  if (fn) { try { node.addEventListener(type, fn); } catch { /* ignore */ } }
}
function compileInlineForNode(node, type) {
  if (!inlineHandlerAnyRegistered || !node) return;
  try {
    const compiler = resolveInlineCompiler(node);
    if (!compiler) return;
    const src = readInlineHandlerSource(node, type);
    if (src === null) return;
    const { compiled, fresh } = cachedInlineFn(node, type, src);
    if (fresh) return;
    let fn;
    try { fn = compiler(src, node, type); } catch { fn = null; }
    const finalFn = typeof fn === 'function' ? fn : null;
    compiled.set(type, { src, fn: finalFn });
    swapInlineListener(node, type, node['__on_' + type], finalFn);
  } catch { /* proxied node that disallows getAttribute from a non-script
                 caller — fall through without compiling */ }
}
export function maybeCompileInlineForNode(node, type) { compileInlineForNode(node, type); }

const eventHostPerformance = globalThis.performance;
const eventHostNow = eventHostPerformance?.now;
const eventHostDateNow = Date.now;
const eventHostTime = typeof eventHostNow === 'function' ? eventHostNow.bind(eventHostPerformance) : eventHostDateNow;
const eventFinite = Number.isFinite;
// Chrome 158 coarsens Event.timeStamp to a 5-microsecond grid so cross-origin
// authors cannot microprobe the wall clock through an Event (same policy that
// coarsens performance.now). Event.timeStamp sources its clock from the bound
// host method (captured at module load; later reassignment of globalThis
// .performance.now must NOT affect Event — see test/event-timestamp-chrome158)
// so we coarsen inside eventTimestamp itself instead of delegating to
// window.mjs's now(). A configured clock (injected via setEventClock, e.g. a
// virtual-time render tier) is assumed to already land on the coarsening grid;
// we pass its value through unchanged.
const EVENT_TIMESTAMP_COARSEN_MS = 0.005;
let configuredEventClock = null;
export function setEventClock(fn) { configuredEventClock = fn; }
export function eventTimestamp() {
  if (configuredEventClock) {
    try { const value = configuredEventClock(); if (typeof value === 'number' && eventFinite(value)) return value; } catch {}
  }
  try {
    const value = eventHostTime();
    if (typeof value !== 'number' || !eventFinite(value)) return 0;
    return Math.floor(value / EVENT_TIMESTAMP_COARSEN_MS) * EVENT_TIMESTAMP_COARSEN_MS;
  } catch { return 0; }
}

const PHASE_NONE = 0;
const PHASE_CAPTURING = 1;
const PHASE_AT_TARGET = 2;
const PHASE_BUBBLING = 3;

const scopeTypeError=TypeError;
const eventApply = Reflect.apply, eventDefine = Object.defineProperty, EventWeakMap=WeakMap;
const scopeDescriptor=Object.getOwnPropertyDescriptor,scopeDescriptors=Object.getOwnPropertyDescriptors,scopeKeys=Reflect.ownKeys,scopePrototype=Object.getPrototypeOf,scopeObjectPrototype=Object.prototype;
const eventBrand = new WeakSet(), dispatchingEvents = new WeakSet();
const eventAdd = WeakSet.prototype.add, eventHas = WeakSet.prototype.has, eventDelete = WeakSet.prototype.delete;
const EventDOMException = globalThis.DOMException;
const trustTokens = new WeakMap(), eventStates = new WeakMap();
const windowEventTargets = new WeakMap(), documentEventWindows = new WeakMap();
const eventRealmGlobal=globalThis;
let ownedGlobalDocument=null;
const trustGet = WeakMap.prototype.get, trustSet = WeakMap.prototype.set, trustDelete=WeakMap.prototype.delete;
function eventState(event) {
  const state = eventApply(trustGet, eventStates, [event]);
  if (!state) throw new TypeError('Illegal invocation');
  return state;
}
function makeTrustToken() {
  const token = {};
  const descriptor = Object.getOwnPropertyDescriptor({get isTrusted() {
    if (!eventApply(eventHas, eventBrand, [this])) throw new TypeError('Illegal invocation');
    return eventState(this).trusted === true;
  }}, 'isTrusted');
  eventApply(trustSet, trustTokens, [token, descriptor.get]);
  return token;
}
const eventTrust = makeTrustToken(), customTrust = makeTrustToken(), popTrust = makeTrustToken();
const windowCurrentEvents=new WeakMap();
let eventExceptionReporter=null;
export function installEventExceptionReporter(reporter) {if(eventExceptionReporter||typeof reporter!=='function')throw new TypeError('Event exception reporter already installed or invalid');eventExceptionReporter=reporter;}
export function readWindowCurrentEvent(window) {if(!isWindowEventTarget(window))throw new TypeError('Illegal invocation');return eventApply(trustGet,windowCurrentEvents,[window]);}
let creationWindowReader = null;
export function installEventCreationWindowReader(reader) {
  if (creationWindowReader || typeof reader !== 'function') throw new TypeError('Event creation window reader already installed or invalid');
  creationWindowReader = reader;
}
export function eventCreationWindow(target) {
  if (windowEventTargets.has(target)) return target;
  const creation=creationWindowReader?.(target);
  if(creation)return creation;
  const scoped=eventApply(trustGet,scopedTargets,[target]);
  if(scoped)return readEventScopeWindow(eventApply(trustGet,scopeRecords,[scoped]));
  const owner=eventApply(trustGet,targetConformanceOwners,[target]);
  return owner&&eventApply(trustGet,documentEventWindows,[owner]);
}
let nodeBrand = null, windowBrand = null, nodeOwner = null, nodeInShadow = null;
export function installEventWindowBrand(brand) {
  if (windowBrand !== null || typeof brand !== 'function') throw new TypeError('Event window brand already installed or invalid');
  windowBrand = brand;
}
export function installEventNodeBrand(brand, owner, inShadow) {
  if (nodeBrand !== null || typeof brand !== 'function' || typeof owner !== 'function' || typeof inShadow !== 'function') throw new TypeError('Event node brand already installed or invalid');
  nodeBrand = brand; nodeOwner = owner; nodeInShadow = inShadow;
}

let setEventTarget;
export class Event {
  #target = null; #timeStamp;
  static { setEventTarget = (event, target) => { event.#target = target; }; }
  static NONE = PHASE_NONE;
  static CAPTURING_PHASE = PHASE_CAPTURING;
  static AT_TARGET = PHASE_AT_TARGET;
  static BUBBLING_PHASE = PHASE_BUBBLING;

  constructor(type, init = {}, token = eventTrust) {
    if (arguments.length === 0) throw new TypeError('Event type required');
    type = `${type}`;
    if (init == null) init = {};
    else if (typeof init !== 'object' && typeof init !== 'function') throw new TypeError('Event init must be a dictionary');
    eventApply(eventAdd, eventBrand, [this]);
    eventApply(trustSet, eventStates, [this, {__proto__: null, initialized: true, stop: false, immediate: false, passive: false, path: null}]);
    const getter = eventApply(trustGet, trustTokens, [token]) || eventApply(trustGet, trustTokens, [eventTrust]);
    eventDefine(this, 'isTrusted', {__proto__: null, get: getter, enumerable: true, configurable: false});
    eventState(this).type = type;
    eventState(this).bubbles = !!init.bubbles;
    eventState(this).cancelable = !!init.cancelable;
    eventState(this).composed = !!init.composed;
    eventState(this).currentTarget = null;
    eventState(this).eventPhase = PHASE_NONE;
    eventState(this).defaultPrevented = false;
    this.#timeStamp = eventTimestamp();
  }

  get type() { return eventState(this).type; }
  get bubbles() { return eventState(this).bubbles; }
  get cancelable() { return eventState(this).cancelable; }
  get composed() { return eventState(this).composed; }
  get currentTarget() { return eventState(this).currentTarget; }
  get eventPhase() { return eventState(this).eventPhase; }
  get defaultPrevented() { return eventState(this).defaultPrevented; }
  get timeStamp() { return this.#timeStamp; }
  get target() { return this.#target; }
  get srcElement() { return this.#target; }

  stopPropagation() { eventState(this).stop = true; }
  stopImmediatePropagation() { const state = eventState(this); state.stop = true; state.immediate = true; }
  preventDefault() { const state=eventState(this); if (state.cancelable && !state.passive) state.defaultPrevented = true; }
  get cancelBubble() {
    if (!eventApply(eventHas, eventBrand, [this])) throw new TypeError('Illegal invocation');
    return eventState(this).stop;
  }
  set cancelBubble(value) {
    if (!eventApply(eventHas, eventBrand, [this])) throw new TypeError('Illegal invocation');
    if (value) eventState(this).stop = true;
  }
  get returnValue() { return !eventState(this).defaultPrevented; }
  set returnValue(v) { eventState(this); if (!v) this.preventDefault(); }

  composedPath() { const path = eventState(this).path; return path ? path.slice() : []; }

  // legacy init — react-dom's dev rethrow path uses createEvent('Event')+initEvent
  initEvent(type, bubbles = false, cancelable = false) {
    if (!eventApply(eventHas, eventBrand, [this])) throw new TypeError('Illegal invocation');
    if (arguments.length === 0 || typeof type === 'symbol') throw new TypeError('initEvent requires a type');
    const eventType = `${type}`;
    if (eventApply(eventHas, dispatchingEvents, [this])) return;
    const state = eventState(this); state.initialized = true; state.stop = false; state.immediate = false; state.trusted = false;
    eventState(this).defaultPrevented = false;
    eventState(this).type = eventType;
    eventState(this).bubbles = !!bubbles;
    eventState(this).cancelable = !!cancelable;
  }
}

for (const name of ['target','srcElement','cancelBubble','timeStamp']) {
  const descriptor = Object.getOwnPropertyDescriptor(Event.prototype, name);
  eventDefine(Event.prototype, name, {__proto__:null, ...descriptor, enumerable: true});
}

const eventInitEvent = Event.prototype.initEvent;
export function markEventUninitialized(event) { eventState(event).initialized = false; return event; }
export class CustomEvent extends Event {
  #detail;
  constructor(type, init = {}) {
    if (arguments.length === 0) throw new TypeError('Event type required');
    super(type, init, customTrust);
    this.#detail = init == null ? null : init.detail ?? null;
  }
  get detail() { return this.#detail; }
  initCustomEvent(type, bubbles = false, cancelable = false, detail = null) {
    if (!(#detail in this)) throw new TypeError('Illegal invocation');
    if (arguments.length === 0) throw new TypeError('initCustomEvent requires a type');
    eventApply(eventInitEvent, this, [type, bubbles, cancelable]);
    if (!eventApply(eventHas, dispatchingEvents, [this])) this.#detail = detail;
  }
}
eventDefine(CustomEvent.prototype, 'detail', {__proto__:null, enumerable:true});

// Typed events. Real libraries (RTL/user-event) construct these by name; we copy
// the init dict onto the instance so common props (button, key, relatedTarget…) read back.
const TYPED_DEFAULTS = {
  UIEvent: { detail: 0, sourceCapabilities: null, view: null },
  MouseEvent: { button: 0, buttons: 0, clientX: 0, clientY: 0, screenX: 0, screenY: 0, relatedTarget: null, ctrlKey: false, shiftKey: false, altKey: false, metaKey: false },
  PointerEvent: { pointerId: 0, pointerType: '', isPrimary:false, width:1, height:1, pressure:0 },
  KeyboardEvent: { key: '', code: '', location: 0, keyCode: 0, charCode: 0, ctrlKey: false, shiftKey: false, altKey: false, metaKey: false, repeat: false, isComposing: false },
  InputEvent: { data: null, inputType: '', isComposing: false },
  FocusEvent: { relatedTarget: null },
  CompositionEvent: { data: '' },
  WheelEvent: { deltaX: 0, deltaY: 0, deltaZ: 0, deltaMode: 0 },
  TouchEvent: { touches: [], targetTouches: [], changedTouches: [], ctrlKey: false, shiftKey: false, altKey: false, metaKey: false },
  DragEvent: { dataTransfer: null },
  ProgressEvent: { lengthComputable: false, loaded: 0, total: 0 },
};

const typedInternal = {};
const typedOwn = Object.hasOwn;
const modifierKeys = ['altKey','ctrlKey','metaKey','modifierAltGraph','modifierCapsLock','modifierFn','modifierNumLock','modifierScrollLock','modifierSymbol','shiftKey'];
const typedKeys = {
  UIEvent: ['detail','sourceCapabilities','view'],
  MouseEvent: [...modifierKeys,'button','buttons','clientX','clientY','movementX','movementY','region','relatedTarget','screenX','screenY'],
  KeyboardEvent: [...modifierKeys,'charCode','code','isComposing','key','keyCode','location','repeat'],
  TouchEvent: [...modifierKeys,'changedTouches','targetTouches','touches'],
  PointerEvent: ['altitudeAngle','azimuthAngle','coalescedEvents','height','isPrimary','persistentDeviceId','pointerId','pointerType','predictedEvents','pressure','tangentialPressure','tiltX','tiltY','twist','width'],
  WheelEvent: ['deltaMode','deltaX','deltaY','deltaZ','momentum','wheelDeltaX','wheelDeltaY'],
  InputEvent: ['data','dataTransfer','inputType','isComposing','targetRanges'],
};
function validateEventView(value) { if (!windowBrand || !windowBrand(value)) throw new TypeError('UIEvent view must be a Window'); }
function typedValue(name, key, value, fallback) {
  if (value === undefined) return fallback;
  if (name === 'UIEvent' && key === 'view' && value !== null) {
    validateEventView(value);
    return value;
  }
  if (typeof fallback === 'boolean') return !!value;
  if (typeof fallback === 'number') return +value;
  if (typeof fallback === 'string') return `${value}`;
  return value;
}
function assignTypedValues(event, name, init, keys, defaults) {
  for (let i = 0; i < keys.length; i++) {
    const key = keys[i], value = init[key];
    if (typedOwn(defaults, key)) event[key] = typedValue(name, key, value, defaults[key]);
  }
}
function makeTyped(name, parent = Event) {
  const defaults = TYPED_DEFAULTS[name], token = makeTrustToken();
  const keys = typedKeys[name] || Object.keys(defaults).sort();
  const cls = class extends parent {
    constructor(type, init = {}, inheritedToken, internal) {
      if (arguments.length === 0) throw new TypeError('Event type required');
      const selectedToken = internal === typedInternal ? inheritedToken : token;
      super(type, init, selectedToken, typedInternal);
      if (init == null) init = {};
      assignTypedValues(this, name, init, keys, defaults);
      if (name === 'KeyboardEvent') this.which = this.keyCode;
    }
  };
  cls.prototype['init' + name] = function (type, bubbles = false, cancelable = false, ...rest) {
    this.initEvent(type, bubbles, cancelable);
    if (rest.length) this.view = rest[0];
  };
  return cls;
}

export const UIEvent = makeTyped('UIEvent');
export const MouseEvent = makeTyped('MouseEvent', UIEvent);
export const PointerEvent = makeTyped('PointerEvent', MouseEvent);
export const KeyboardEvent = makeTyped('KeyboardEvent', UIEvent);
export const InputEvent = makeTyped('InputEvent', UIEvent);
export class PopStateEvent extends Event {
  constructor(type, init = {}) {
    if (arguments.length === 0) throw new TypeError('Event type required');
    super(type, init, popTrust);
    this.state = init == null ? null : init.state ?? null;
  }
}

export const FocusEvent = makeTyped('FocusEvent', UIEvent);
export const CompositionEvent = makeTyped('CompositionEvent', UIEvent);
export const WheelEvent = makeTyped('WheelEvent', MouseEvent);
export const TouchEvent = makeTyped('TouchEvent', UIEvent);
export const DragEvent = makeTyped('DragEvent', MouseEvent);
export const ProgressEvent = makeTyped('ProgressEvent');

// ---- shadow DOM event support ----
// Duck-typed (ShadowRoot sets `__isShadowRoot`/`host`) to avoid a dom.mjs import
// cycle. NONE of this runs unless the document has a shadow root attached — the
// hot dispatch path branches on `doc.__hasShadow` and skips it entirely.
function treeRootOf(node) { let n = node; while (n.parentNode) n = n.parentNode; return n; }
// Is `b` a shadow-including inclusive descendant of tree-root `root`? Walks up
// through parentNode, hopping shadow-root→host at each boundary.
function shadowInclusiveDescendant(b, root) {
  let n = b;
  while (n) {
    if (n === root) return true;
    n = n.parentNode || (n.__isShadowRoot ? n.host : null); // hop boundary, else stop
  }
  return false;
}
// WHATWG retarget(A, B): the version of A visible to a listener whose
// currentTarget is B. If A lives in a shadow tree that B is outside of, A is
// reported as that tree's host (and recursively, for nested shadows). The loop
// always terminates — each hop climbs one shadow boundary toward the document.
function retarget(a, b) {
  for (;;) {
    const r = treeRootOf(a);
    if (!r.__isShadowRoot || shadowInclusiveDescendant(b, r)) return a;
    a = r.host;
  }
}

const eventTargetBrands = new WeakSet();
export function isWindowEventTarget(value) { return eventApply(trustGet, windowEventTargets, [value]) !== undefined; }
export function eventDocumentHasWindow(document) { return eventApply(trustGet, documentEventWindows, [document]) !== undefined; }
export function eventWindowOwnsDocument(window, document) {
  return isWindowEventTarget(window) && eventApply(trustGet, documentEventWindows, [document]) === window;
}
export function isEventTarget(value) { return eventApply(eventHas, eventTargetBrands, [value]) || isWindowEventTarget(value); }

export function initializeEventTarget(target) { target.__listeners = null; eventTargetBrands.add(target); }
const ordinaryHasInstance = Function.prototype[Symbol.hasInstance];
const targetConformanceOwners = new WeakMap();
const scopedTargets=new WeakMap(),scopeRecords=new WeakMap(),scopedWindows=new WeakMap();
const ScopeWeakRef=typeof WeakRef==='function'?WeakRef:null,scopeDeref=ScopeWeakRef?.prototype.deref,scopeFreeze=Object.freeze;
function readEventScopeWindow(state) {return state?.window?eventApply(scopeDeref,state.window,[]):null;}
export function createEventTargetScope(profile) {
  if(!ScopeWeakRef){const error=new Error('Observable scopes require WeakRef');error.name='NotSupportedError';throw error;}
  conformanceUsesStandard(profile,'standalone-eventtarget-order');
  const token=scopeFreeze({});
  eventApply(trustSet,scopeRecords,[token,{profile,window:null,types:null,constructor:null,signals:new WeakSet()}]);
  return token;
}
function eventTargetScopeRecord(scope) {
  const state=eventApply(trustGet,scopeRecords,[scope]);
  if(!state)throw new scopeTypeError('Invalid event scope');
  return state;
}
export function setEventTargetScopeWindow(scope,window) {
  if(!isWindowEventTarget(window))throw new scopeTypeError('Invalid scoped window');
  eventTargetScopeRecord(scope).window=new ScopeWeakRef(window);
  eventApply(trustSet,scopedWindows,[window,scope]);
}
export function eventWindowHasScopedTargets(window) {
  return isWindowEventTarget(window)&&eventApply(trustGet,scopedWindows,[window])!==undefined;
}
export function eventWindowOwnsScopedTarget(window,Constructor) {
  const scope=eventApply(trustGet,scopedWindows,[window]),state=eventApply(trustGet,scopeRecords,[scope]);
  return isWindowEventTarget(window)&&!!state&&state.constructor===Constructor;
}
export function eventWindowOwnsScopedTargetInstance(window,target) {
  const scope=eventApply(trustGet,scopedWindows,[window]);
  return isWindowEventTarget(window)&&scope!==undefined&&eventApply(trustGet,scopedTargets,[target])===scope;
}
export function setEventTargetScopeTypes(scope,types) {eventTargetScopeRecord(scope).types=types;}
export function eventTargetObservableTypes(target) {
  const scope=eventApply(trustGet,scopedTargets,[target]);
  return eventApply(trustGet,scopeRecords,[scope])?.types??null;
}
export function registerScopedEventTarget(target,scope,signal=false) {
  const state=eventTargetScopeRecord(scope);
  if(!isEventTarget(target))throw new scopeTypeError('Invalid scoped target');
  eventApply(trustSet,scopedTargets,[target,scope]);
  if(signal)eventApply(eventAdd,state.signals,[target]);
  return target;
}
export function scopedEventSignal(scope,target) {return eventApply(eventHas,eventTargetScopeRecord(scope).signals,[target]);}
function targetUsesStandard(target,decision) {
  const scope=eventApply(trustGet,scopedTargets,[target]),scoped=eventApply(trustGet,scopeRecords,[scope]);
  return scoped?conformanceUsesStandard(scoped.profile,decision):documentUsesStandard(eventApply(trustGet,targetConformanceOwners,[target]),decision);
}
export function registerEventTargetConformance(target, document) {
  eventApply(trustSet, targetConformanceOwners, [target, document]); return target;
}
function ignoreListener(callback, signal) { return callback == null || (signal !== undefined && signalAborted(signal)); }
function listenerTarget(target) { return target==null&&ownedGlobalDocument?eventRealmGlobal:target; }
function dictionaryOptions(options) { return options != null && (typeof options === 'object' || typeof options === 'function'); }
function listenerCapture(options) { return dictionaryOptions(options) ? !!options.capture : !!options; }
function listenerOptions(options) {
  let capture = false, once = false, passive, signal;
  if (typeof options === 'boolean') capture = options;
  else if (dictionaryOptions(options)) {
    capture = !!options.capture; once = !!options.once;
    const passiveOption = options.passive;
    if (passiveOption !== undefined) passive = !!passiveOption;
    signal = options.signal;
    if (signal !== undefined) signalAborted(signal);
  } else capture = !!options;
  return {capture, once, passive, signal};
}
function passiveEventType(type) {
  return type === 'touchstart' || type === 'touchmove' || type === 'wheel' || type === 'mousewheel';
}
function defaultPassiveValue(type, target) {
  if (!passiveEventType(type)) return false;
  if (isWindowEventTarget(target)) return true;
  if (!nodeBrand?.(target)) return false;
  const document = nodeOwner(target) || target;
  return target === document || target === document.documentElement || target === document.body;
}
function listenerList(storage, type) {
  if (!storage.__listeners) storage.__listeners = new Map();
  let list = storage.__listeners.get(type);
  if (!list) { list = []; storage.__listeners.set(type, list); }
  return list;
}
function findListener(list, callback, capture) {
  for (let i = 0; i < list.length; i++) if (list[i].callback === callback && list[i].capture === capture) return list[i];
  return null;
}
export class EventTarget {
  __listeners = null;
  static [Symbol.hasInstance](value) { return Reflect.apply(ordinaryHasInstance, this, [value]) || (this === EventTarget && signalStates.has(value)); }
  constructor() {
    // type -> array of { callback, capture, once, passive }. Lazily created on
    // first addEventListener — most inflated nodes never get a listener, so this
    // skips a Map allocation per node (inflation is a top hot path).
    initializeEventTarget(this);
    if(ownedGlobalDocument)registerEventTargetConformance(this,ownedGlobalDocument);
  }

  addEventListener(type, callback, options = undefined) {
    const target=listenerTarget(this);
    if (!isEventTarget(target)) throw new TypeError('Expected EventTarget');
    if (arguments.length < 2) throw new TypeError('Two arguments required');
    type = `${type}`;
    const storage=eventApply(trustGet,windowEventTargets,[target])||target;
    const {capture, once, passive: passiveOption, signal} = listenerOptions(options);
    if (ignoreListener(callback, signal)) return;
    const list = listenerList(storage, type);
    if (findListener(list, callback, capture)) return;
    // `removed` tracks removal during an in-flight dispatch: invoke() iterates a
    // snapshot, so a listener the current dispatch removed must be skipped (WHATWG).
    // Initialized here to keep the listener object shape monomorphic on the hot path.
    const passive = passiveOption === undefined ? defaultPassiveValue(type, target) : passiveOption;
    const listener = { callback, capture, once, passive, removed: false, abortCleanup: null };
    list.push(listener);
    signalListenerChanged(target, type, 1);
    if (signal !== undefined) listener.abortCleanup = signalSubscription(signal, () => removeListener(target, type, listener));
  }

  removeEventListener(type, callback, options = undefined) {
    const target=listenerTarget(this);
    if (!isEventTarget(target)) throw new TypeError('Expected EventTarget');
    if (arguments.length < 2) throw new TypeError('Two arguments required');
    type = `${type}`;
    const storage=eventApply(trustGet,windowEventTargets,[target])||target;
    const capture = listenerCapture(options);
    if (!storage.__listeners) return;
    const list = storage.__listeners.get(type);
    if (!list) return;
    const listener = findListener(list, callback, capture);
    if (listener) removeListener(target, type, listener);
  }

  // Build the event path: target up through ancestors to the root.
  __eventPath() {
    const path = [];
    let node = this;
    while (node) {
      path.push(node);
      node = node.parentNode || node.__owner || null; // element->parent, then document->window
    }
    return path;
  }

  dispatchEvent(event) {
    const target=listenerTarget(this);
    if (!isEventTarget(target)) throw new TypeError('Expected EventTarget');
    return dispatchEventInternal(target, event, isWindowEventTarget(target));
  }
}

const scopedTargetConstructors=new WeakSet(),scopedTargetPrototypes=new WeakMap();
const eventConstruct=Reflect.construct;
export function isScopedEventTargetConstructor(value) {return eventApply(eventHas,scopedTargetConstructors,[value]);}
export function createScopedEventTargetConstructor(scope) {
  eventTargetScopeRecord(scope);
  const Target=function ScopedTarget(){
    if(!new.target)throw new scopeTypeError('Illegal constructor');
    return registerScopedEventTarget(eventConstruct(EventTarget,[],new.target),scope);
  };
  for(let i=0;i<scopedTargetKeys.length;i++) {
    const key=scopedTargetKeys[i];if(key!=='constructor')eventDefine(Target.prototype,key,scopedTargetDescriptors[key]);
  }
  eventDefine(Target,'name',{value:'EventTarget',configurable:true});
  eventDefine(Target,'length',{value:0,configurable:true});
  eventDefine(Target,'prototype',{writable:false});
  eventDefine(Target,Symbol.hasInstance,{value:function(value){
    return eventApply(ordinaryHasInstance,this,[value])||(this===Target&&scopedEventSignal(scope,value));
  },configurable:true});
  eventApply(eventAdd,scopedTargetConstructors,[Target]);
  eventApply(trustSet,scopedTargetPrototypes,[Target.prototype,{descriptors:scopeDescriptors(Target.prototype),keys:scopeKeys(Target.prototype),when:null}]);
  eventTargetScopeRecord(scope).constructor=Target;
  return Target;
}

function validWhenDescriptor(descriptor, method) {
  return !!descriptor && descriptor.value===method && !!descriptor.writable && !!descriptor.enumerable && !!descriptor.configurable;
}
function sameScopeDescriptor(current, original) {
  return !!current && current.value===original.value && current.get===original.get && current.set===original.set && current.writable===original.writable && current.enumerable===original.enumerable && current.configurable===original.configurable;
}
export function setEventTargetScopeWhen(scope,method) {
  const Constructor=eventTargetScopeRecord(scope).constructor;
  const state=Constructor&&eventApply(trustGet,scopedTargetPrototypes,[Constructor.prototype]);
  const descriptor=Constructor&&scopeDescriptor(Constructor.prototype,'when');
  if(!state||state.when||!validWhenDescriptor(descriptor,method))throw new scopeTypeError('Invalid scoped when operation');
  state.when=method;
}
export function nativeScopedEventTargetPrototype(prototype) {
  const state=eventApply(trustGet,scopedTargetPrototypes,[prototype]);
  if(!state||scopePrototype(prototype)!==scopeObjectPrototype||scopeKeys(prototype).length!==state.keys.length+(state.when?1:0))return null;
  for(let i=0;i<state.keys.length;i++) {
    const key=state.keys[i],current=scopeDescriptor(prototype,key),original=state.descriptors[key];
    if(!sameScopeDescriptor(current,original))return null;
  }
  if(state.when) {
    const current=scopeDescriptor(prototype,'when');
    if(!validWhenDescriptor(current,state.when))return null;
  }
  return EventTarget.prototype;
}

export function fireAbortEvent(target) { dispatchTrustedEvent(target, new Event('abort')); }

// Runtime only. Never exposed on window or the public runtime entry.
export function dispatchTrustedEvent(target, event, clipPath) {
  return dispatchEventInternal(target, event, false, true, clipPath);
}

export function dispatchWindowErrorEvent(window, event) {
  const state = eventState(event), errors = [];
  state.trusted = true; state.reportedExceptions = errors;
  try { return {uncanceled:dispatchEventInternal(window, event, true, true),errors}; }
  finally { delete state.reportedExceptions; }
}

// Window listeners live separately from document listeners.
export function registerWindowEventTarget(window, document) {
  eventApply(trustSet, windowEventTargets, [window, new EventTarget()]);
  eventApply(trustSet, documentEventWindows, [document, window]);
}
export function unregisterWindowEventTarget(window,document) {
  eventApply(trustDelete,windowEventTargets,[window]);
  eventApply(trustDelete,documentEventWindows,[document]);
  eventApply(trustDelete,windowCurrentEvents,[window]);
  eventApply(trustDelete,targetConformanceOwners,[window]);
}
export function ownEventRealmGlobal(window,document) {
  if(window!==eventRealmGlobal||ownedGlobalDocument||!isWindowEventTarget(window)||eventApply(trustGet,documentEventWindows,[document])!==window)throw new TypeError('Invalid owned global Window');
  ownedGlobalDocument=document;
  return ()=>{ownedGlobalDocument=null;unregisterWindowEventTarget(window,document);};
}
const eventTargetAddListener = EventTarget.prototype.addEventListener;
const eventTargetRemoveListener = EventTarget.prototype.removeEventListener;
const eventTargetDispatch=EventTarget.prototype.dispatchEvent;
export function originalEventTargetOperations(){return {__proto__:null,add:eventTargetAddListener,remove:eventTargetRemoveListener,dispatch:eventTargetDispatch};}
export function addWindowEventListener(window, args) {
  return eventApply(eventTargetAddListener, window, args);
}
export function removeWindowEventListener(window, args) {
  return eventApply(eventTargetRemoveListener, window, args);
}
export function dispatchWindowEvent(window, event) { return dispatchEventInternal(window, event, true); }
function dispatchDocument(target, windowTarget, domTarget) {
  if (windowTarget) return null;
  return domTarget ? nodeOwner(target) || target : target.ownerDocument || target;
}
function dispatchShadowFlags(path, state) {
  if (!nodeInShadow) return;
  const flags=new EventWeakMap();
  for(let index=0;index<path.length;index++)if(nodeBrand(path[index]))nodeInShadow(path[index],flags);
  state.shadowFlags=flags;
}
function prepareDispatchPath(target, event, windowTarget, domTarget, path, state) {
  const doc = dispatchDocument(target, windowTarget, domTarget);
  const useShadow = !!(doc && doc.__hasShadow);
  let hasListener;
  if (windowTarget) { path.push(target); hasListener = hasListenerFor(target, event.type); }
  else hasListener = useShadow ? shadowPath(target, event, path) : flatPath(target, event.type, path);
  state.path = path;
  if (hasListener) dispatchShadowFlags(path, state);
  return {hasListener, useShadow};
}
function requireIdleEvent(event) {
  if (eventApply(eventHas, dispatchingEvents, [event])) {
    if (typeof EventDOMException === 'function') throw new EventDOMException('The event is already being dispatched', 'InvalidStateError');
    const error = new Error('The event is already being dispatched'); error.name = 'InvalidStateError'; throw error;
  }
}
function dispatchDomTarget(target, windowTarget) {
  return !windowTarget && nodeBrand && nodeBrand(target);
}
function dispatchEventInternal(target, event, windowTarget, trusted = false, clipPath) {
  if (!(event instanceof Event)) throw new TypeError('dispatchEvent requires an Event');
  requireIdleEvent(event);
  const state = eventState(event);
  if (!state.initialized) throw new EventDOMException('The event is not initialized', 'InvalidStateError');
  state.trusted = trusted;
  eventApply(eventAdd, dispatchingEvents, [event]);
  const domTarget = dispatchDomTarget(target, windowTarget);
  const clearStops=!!domTarget || targetUsesStandard(target,'eventtarget-dispatch-lifecycle');
  let cleared = false;
  try {
    setEventTarget(event, target);
    const path = [];
    const {hasListener, useShadow} = prepareDispatchPath(target, event, windowTarget, domTarget, path, state);
    if (clipPath) clipPath(path);
    const activationTarget = clickActivationTarget(event, path);
    const activation = preClickActivation(activationTarget);
    dispatchCore(event, path, hasListener, useShadow, target, !!domTarget);
    finishEventDispatch(event, clearStops);
    cleared = true;
    if (activation) finishActivation(activationTarget, event, activation);
    if (activationTarget) runDefaultAction(activationTarget, event);
    return !event.defaultPrevented;
  } finally {
    if (!cleared) finishEventDispatch(event, clearStops);
  }
}
function finishEventDispatch(event, clearStops) {
  const state = eventState(event);
  if (clearStops) { state.stop = false; state.immediate = false; }
  state.passive = false; state.path = null; state.shadowFlags=null;
  eventApply(eventDelete, dispatchingEvents, [event]);
  eventState(event).currentTarget = null;
  eventState(event).eventPhase = PHASE_NONE;
}

// dispatchEvent helpers (plain functions: no per-dispatch closure).
// Capture one activation target from the dispatch path before listeners mutate the DOM.
// A nonbubbling click can activate its target, but cannot activate an ancestor.
function clickActivationTarget(event, path) {
  if (event.type !== 'click' || !(event instanceof MouseEvent || event instanceof PointerEvent)) return null;
  const end = event.bubbles ? path.length : 1;
  for (let i = 0; i < end; i++) if (hasActivationBehavior(path[i])) return path[i];
  return null;
}
function hasActivationBehavior(node) {
  if (eventApply(trustGet, windowEventTargets, [node])) return false;
  if (node.namespaceURI !== 'http://www.w3.org/1999/xhtml') return false;
  const name = node.localName;
  if (name === 'input') return (node.getAttribute('type') || '').toLowerCase() !== 'hidden';
  if (name === 'summary') return isDetailsSummary(node);
  return ordinaryActivationBehavior(node, name);
}
function ordinaryActivationBehavior(node, name) {
  return name === 'button' || name === 'label' || ((name === 'a' || name === 'area') && node.hasAttribute('href'));
}
function isDetailsSummary(node) {
  const parent = node.parentNode;
  if (parent?.namespaceURI !== 'http://www.w3.org/1999/xhtml' || parent.localName !== 'details') return false;
  return Array.from(parent.children).find(child => child.namespaceURI === 'http://www.w3.org/1999/xhtml' && child.localName === 'summary') === node;
}
function preClickActivation(target) {
  if (target && typeof target.__preClickActivation === 'function') {
    return target.__preClickActivation();
  }
  return null;
}
function dispatchCore(event, path, hasListener, useShadow, target, domTarget) {
  const relatedTarget = useShadow ? event.relatedTarget : null;
  if (hasListener) propagate(event, path, useShadow ? target : null, relatedTarget, domTarget);
  if (useShadow) restoreShadowTargets(event, target, relatedTarget);
}
function restoreShadowTargets(event, target, relatedTarget) {
  setEventTarget(event, target);
  if (relatedTarget != null) event.relatedTarget = relatedTarget;
}
function runDefaultAction(target, event) {
  if (!event.defaultPrevented && typeof target.__runDefaultAction === 'function') {
    target.__runDefaultAction(event);
  }
}
function hasListenerFor(node, type) {
  // Lazy-compile the on<type> content attribute to a listener if the embedder
  // installed a compiler. Keeps path walk's listener-less fast-skip honest.
  compileInlineForNode(node, type);
  node = eventApply(trustGet, windowEventTargets, [node]) || node;
  const l = node.__listeners && node.__listeners.get(type);
  return !!(l && l.length);
}
// The flat (shadow-free) event path from `start` into `path`; whether a node on it has a
// `type` listener.
function flatPath(start, type, path) {
  let hasListener = false;
  let node = start;
  while (node) {
    path.push(node);
    if (!hasListener) hasListener = hasListenerFor(node, type);
    const view = eventApply(trustGet, documentEventWindows, [node]);
    node = view ? (type === 'load' ? null : view) : eventApply(trustGet, windowEventTargets, [node]) ? null : node.parentNode || node.__owner || null;
  }
  return hasListener;
}
// The shadow-aware event path: a non-composed event stops at the shadow boundary enclosing
// its target; a composed event continues up through the host.
function shadowParent(node, event, targetRoot) {
  if (node.__isShadowRoot) return (!event.composed && node === targetRoot) ? null : (node.host || null);
  return node.parentNode || node.__owner || null;
}
function shadowPath(start, event, path) {
  const type = event.type;
  const targetRoot = treeRootOf(start);
  let hasListener = false;
  let node = start;
  while (node) {
    path.push(node);
    if (!hasListener) hasListener = hasListenerFor(node, type);
    const view = eventApply(trustGet, documentEventWindows, [node]);
    if (view) node = type === 'load' ? null : view;
    else if (eventApply(trustGet, windowEventTargets, [node])) node = null;
    else node = shadowParent(node, event, targetRoot);
  }
  return hasListener;
}
// The capture, target and bubble phases over `path`. `shadowTarget`: the original target
// when listeners see a retargeted `target` / `relatedTarget` (shadow), else null.
function propagateStandalone(event, target, shadowTarget, relatedTarget) {
  const spec = targetUsesStandard(target,'standalone-eventtarget-order');
  // DOM-DEVIATION:standalone-eventtarget-order: Chrome uses registration order.
  if (spec) {
    if (!eventState(event).immediate) invoke(event, target, PHASE_AT_TARGET, shadowTarget, relatedTarget, true);
    if (!eventState(event).stop) invoke(event, target, PHASE_AT_TARGET, shadowTarget, relatedTarget, false);
  } else if (!eventState(event).immediate) invoke(event, target, PHASE_AT_TARGET, shadowTarget, relatedTarget);

}
function propagate(event, path, shadowTarget, relatedTarget, domTarget) {
  // Standalone EventTarget and Window dispatches do not have a DOM path.
  if (!domTarget) {
    propagateStandalone(event, path[0], shadowTarget, relatedTarget);
    return;
  }
  // capturing: root -> just before target
  for (let i = path.length - 1; i >= 1; i--) {
    if (eventState(event).stop) break;
    invoke(event, path[i], PHASE_CAPTURING, shadowTarget, relatedTarget);
  }
  // at target
  if (!eventState(event).stop) {
    invoke(event, path[0], PHASE_AT_TARGET, shadowTarget, relatedTarget, true);
    if (!eventState(event).stop) invoke(event, path[0], PHASE_AT_TARGET, shadowTarget, relatedTarget, false);
  }
  // bubbling: target's parent -> root
  if (!event.bubbles) return;
  for (let i = 1; i < path.length; i++) {
    if (eventState(event).stop) break;
    invoke(event, path[i], PHASE_BUBBLING, shadowTarget, relatedTarget);
  }
}
// Does listener `l` skip `phase` (capture listeners skip bubbling and vice versa)?
function skipsPhase(l, phase) {
  return phase === PHASE_CAPTURING ? !l.capture : phase === PHASE_BUBBLING && l.capture;
}
function removeListener(node, type, l) {
  if (l.removed) return;
  l.removed = true;
  signalListenerChanged(node, type, -1);
  if (l.abortCleanup) { l.abortCleanup(); l.abortCleanup = null; }
  const storage = eventApply(trustGet, windowEventTargets, [node]) || node;
  const cur = storage.__listeners.get(type);
  const idx = cur ? cur.indexOf(l) : -1;
  if (idx !== -1) cur.splice(idx, 1);
}
function exposeCurrentEvent(view, node, event) {
  return view&&(!nodeBrand||!nodeBrand(node)||eventApply(trustGet,eventState(event).shadowFlags,[node])!==true);
}
function listenerOwner(node, view) {
  return eventApply(trustGet,targetConformanceOwners,[node])||eventApply(trustGet,targetConformanceOwners,[view])||(nodeBrand?.(node)?nodeOwner(node):undefined);
}
function callEventCallback(cb, node, event, view) {
  if (typeof cb === 'function') cb.call(node, event);
  else {
    const operation=cb.handleEvent;
    if(typeof operation==='function')eventApply(operation,cb,[event]);
    else {
      const owner=listenerOwner(node,view);
      // DOM-DEVIATION:event-listener-noncallable-operation: Chrome skips a non-callable operation.
      if(documentUsesStandard(owner,'event-listener-noncallable-operation'))eventApply(operation,cb,[event]);
    }
  }
}
function callListener(node, event, l) {
  eventState(event).passive = l.passive;
  const cb = l.callback, view=eventCreationWindow(node);
  const expose=exposeCurrentEvent(view,node,event);
  const previous=expose?eventApply(trustGet,windowCurrentEvents,[view]):undefined;
  if(expose)eventApply(trustSet,windowCurrentEvents,[view,event]);
  try {
    // WHATWG inner-invoke: a function callback runs with `this` = the node; an
    // object callback's handleEvent runs with `this` = the listener object.
    callEventCallback(cb, node, event, view);
  } catch(error) {
    if(!view||!eventExceptionReporter||eventState(event).reportedExceptions)throw error;
    eventExceptionReporter(view,error);
  } finally {
    if(expose)eventApply(trustSet,windowCurrentEvents,[view,previous]);
    eventState(event).passive = false;
  }
}
function listenerSnapshot(list) {
  return list.length === 1 ? list : list.slice();
}
// Run `node`'s listeners for `event` in `phase`.
function invoke(event, node, phase, shadowTarget, relatedTarget, captureFilter = null) {
  // Lazy compile of on<type> content attribute into a listener. Zero cost when
  // no compiler is installed (one WeakMap miss per node); otherwise the
  // compiled fn is added via addEventListener and lives on the usual list.
  compileInlineForNode(node, event.type);
  const storage = eventApply(trustGet, windowEventTargets, [node]) || node;
  const list = storage.__listeners && storage.__listeners.get(event.type);
  if (!list || list.length === 0) return;
  eventState(event).currentTarget = node;
  eventState(event).eventPhase = phase;
  if (shadowTarget !== null) retargetForListener(event, shadowTarget, relatedTarget, node);
  const snap = listenerSnapshot(list);
  for (let k = 0, len = snap.length; k < len; k++) {
    if (invokeListener(event, node, phase, snap[k], captureFilter)) return; // stopImmediatePropagation
  }
}
// One snapshot listener. Returns true when it called stopImmediatePropagation (invoke must stop).
// A listener removed earlier in this same dispatch, or not in this phase, is skipped (WHATWG).
function invokeListener(event, node, phase, l, captureFilter) {
  if (l.removed || (captureFilter !== null && l.capture !== captureFilter) || skipsPhase(l, phase)) return false;
  if (l.once) removeListener(node, event.type, l);
  try { callListener(node, event, l); } catch (error) {
    const errors = eventState(event).reportedExceptions;
    if (!errors) throw error;
    errors.push(error);
  }
  return eventState(event).immediate;
}
function retargetForListener(event, shadowTarget, relatedTarget, node) {
  setEventTarget(event, retarget(shadowTarget, node));
  if (relatedTarget != null) event.relatedTarget = retarget(relatedTarget, node);
}
// canceled activation: undo the pre-click toggle if default was prevented.
// Otherwise a checkbox/radio toggle fires input then change (activation
// default action) — user-event/React rely on these to see the new value.
function finishActivation(target, event, activation) {
  if (event.defaultPrevented) activation.undo();
  else if (activation.fireChange && target.isConnected) {
    dispatchTrustedEvent(target, new Event('input', { bubbles: true, composed: true }));
    dispatchTrustedEvent(target, new Event('change', { bubbles: true }));
  }
}

// on<event> handler properties (onclick, oninput, …). Defining these makes
// `'oninput' in document` true, so React skips its legacy attachEvent polyfill,
// and lets libraries assign el.onX = fn directly.
const ON_EVENTS = [
  'click', 'dblclick', 'input', 'change', 'focus', 'blur', 'focusin', 'focusout',
  'keydown', 'keyup', 'keypress', 'mousedown', 'mouseup', 'mousemove', 'mouseover',
  'mouseout', 'mouseenter', 'mouseleave', 'submit', 'reset', 'load', 'error',
  'scroll', 'wheel', 'contextmenu', 'pointerdown', 'pointerup', 'pointermove',
  'pointerenter', 'pointerleave', 'pointercancel', 'touchstart', 'touchend',
  'touchmove', 'animationstart', 'animationend', 'transitionend', 'paste', 'copy',
  'cut', 'drop', 'dragstart', 'dragover', 'dragend', 'select', 'invalid', 'beforeinput',
  'abort', 'loadstart', 'loadend', 'progress', 'readystatechange',
  'toggle', 'beforetoggle', 'cancel', 'close',
];
for (const type of ON_EVENTS) {
  const slot = '__on_' + type;
  Object.defineProperty(EventTarget.prototype, 'on' + type, {
    configurable: true,
    get() { return this[slot] || null; },
    set(fn) {
      const prev = this[slot];
      if (prev) this.removeEventListener(type, prev);
      this[slot] = (typeof fn === 'function') ? fn : null;
      if (this[slot]) this.addEventListener(type, this[slot]);
    },
  });
}

for (const Type of [Event, CustomEvent, EventTarget, UIEvent, MouseEvent, KeyboardEvent, FocusEvent]) exposeInterface(Type);
// Keep the published key order without creating discarded constant getters.
const eventPrototypeKeys = Reflect.ownKeys(Event.prototype);
const eventConstantTail = eventPrototypeKeys.slice(eventPrototypeKeys.indexOf('stopPropagation'))
  .map(key => [key, Object.getOwnPropertyDescriptor(Event.prototype, key)]);
for (const [key] of eventConstantTail) Reflect.deleteProperty(Event.prototype, key);
for (const name of ['NONE','CAPTURING_PHASE','AT_TARGET','BUBBLING_PHASE']) {
  const value = Event[name];
  for (const target of [Event,Event.prototype]) Object.defineProperty(target,name,{value,writable:false,enumerable:true,configurable:false});
}
for (const [key, descriptor] of eventConstantTail) Object.defineProperty(Event.prototype, key, descriptor);
// Capture the complete interface after handler accessors are installed.
const scopedTargetDescriptors=Object.getOwnPropertyDescriptors(EventTarget.prototype);
const scopedTargetKeys=Reflect.ownKeys(scopedTargetDescriptors);
