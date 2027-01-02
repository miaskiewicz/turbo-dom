import {createProfileTextDecoder,isProfileTextDecoder} from './text-decoder-profile.mjs';
import {Touch,TouchList} from './touch-device.mjs';
import {OffscreenCanvas, MediaStream, MediaStreamTrack, CanvasCaptureMediaStreamTrack, canvasClone} from './canvas.mjs';
import {takeOwnedGlobalWindow} from './owned-global-window.mjs';
import {createWindowNamedAccess} from './window-named-properties.mjs';
import {registerXPathWindow,unregisterXPathWindow,xpathConstructor,getXPathSupport} from './xpath.mjs';
import { ValidityState } from './form-validity.mjs';
import { ErrorEvent, installErrorReporting, uninstallErrorReporting } from './error-reporting.mjs';
import {installBodyWindowEventHandlers} from './body-window-events.mjs';
import { AbortController, AbortSignal, readControllerSignal } from './abort.mjs';
import { DOMError } from './dom-error.mjs';
import { documentConformanceProfile, documentUsesStandard, resolveDomConformance } from './conformance.mjs';
import { createEventTargetScope, createScopedEventTargetConstructor, setEventTargetScopeWindow, registerScopedEventTarget, setEventClock, dispatchTrustedEvent, registerEventTargetConformance, installEventCreationWindowReader } from './events.mjs';
import { installObservable, getObservableSupport } from './observable.mjs';
import {parserAllowsOptionalNativeHost} from './parser.mjs';
import {NodeList, HTMLCollection, NamedNodeMap} from './collections.mjs';
import { createWindowURLState, setWindowURLLocation, resolveWindowURLToken } from './window-url-state.mjs';
import { NodeFilter } from './node-filter.mjs';
import { installVisibilityStyleReader } from './check-visibility.mjs';
import {validateCssRequestProtocol} from './css-request-protocol.mjs';
import {validateCssResultProtocol} from './css-result-protocol.mjs';
import {originalTextCodecValue} from './parser-origin.mjs';
import { isCssHostProxy } from './css-host-identity.mjs';
// Layer 3 — lazy `window`. A Proxy whose globals are factories that materialize
// on first `get` and self-replace with the concrete value (one-time Proxy cost
// per property). A test using only `document.querySelector` never constructs
// localStorage, IntersectionObserver, matchMedia, etc. The Proxy doubles as a
// tracer: it records which globals each test actually touches.

import {
  Storage, makeMatchMedia,
  makeIntersectionObserver, ResizeObserver,
  FileReader as FileReaderBase,
  makeLocation, makeHistory,
} from './stubs.mjs';
import { DOMRect, DOMRectReadOnly, DOMRectList } from './dom-rect.mjs';
import { makeGetComputedStyle } from './cascade.mjs';
import { makeDefaultGetComputedStyle } from './css-default.mjs';
import { makeCustomElements, constructCustomElement } from './custom-elements.mjs';
import { CSSStyleSheet } from './cssom.mjs';
import { expand, longhandValue, canonical, longhandAlias } from './css-shorthand.mjs';
import {
  isRuntimeElement, customElementTreeNamespace, customElementTreeLocalName, readNodeCreationWindow, Node, Attr, Element, HTMLElement, DOMTokenList, HTMLAreaElement, HTMLLinkElement, HTMLIFrameElement, HTMLCanvasElement, HTMLVideoElement, HTMLHeadingElement, HTMLHtmlElement, HTMLBodyElement, HTMLDivElement, HTMLOutputElement, HTMLSelectElement, HTMLLabelElement, HTMLScriptElement, HTMLTemplateElement, HTMLFormElement, HTMLTableElement, HTMLTableSectionElement, HTMLTableRowElement, HTMLTableCellElement, SVGAElement, HTMLAnchorElement, SVGElement, MathMLElement, CharacterData, Text, CDATASection, Comment, ProcessingInstruction, Document, HTMLDocument, XMLDocument, DOMImplementation, DocumentFragment, DocumentType, Range, AbstractRange, NodeRange, StaticRange, OpaqueRange, HTMLInputElement, HTMLTextAreaElement, Event, CustomEvent,
  MutationObserver, MutationRecord, DOMParser, XMLSerializer, ShadowRoot, NodeIterator, TreeWalker, createWindowTextRealm,
} from './dom.mjs';
import {
  EventTarget, ownEventRealmGlobal, unregisterWindowEventTarget, readWindowCurrentEvent, dispatchWindowEvent, installEventWindowBrand, registerWindowEventTarget, addWindowEventListener, removeWindowEventListener,
  UIEvent, MouseEvent, PointerEvent, KeyboardEvent, InputEvent, FocusEvent, PopStateEvent,
  CompositionEvent, WheelEvent, TouchEvent, DragEvent, ProgressEvent,
} from './events.mjs';

const OwnedWindowTypeError=TypeError;
function ownedDescriptor(raw) {
  const result={__proto__:null,configurable:raw.configurable,enumerable:raw.enumerable};
  if(windowHasOwn(raw,'value')){result.value=raw.value;result.writable=raw.writable;}
  else{result.get=raw.get;result.set=raw.set;}
  return result;
}
const ownedMapGet=Map.prototype.get,ownedMapSet=Map.prototype.set,ownedMapHas=Map.prototype.has;
const windowSet = Set, windowSetHas = Set.prototype.has, windowSetAdd = Set.prototype.add;
const windowSignalFactories = {__proto__:null,abort:AbortSignal.abort,timeout:AbortSignal.timeout,any:AbortSignal.any};
const windowEventTargetHasInstance = EventTarget[Symbol.hasInstance];
const windowEventTargetInstanceCheck = value => eventWindowApply(windowEventTargetHasInstance, EventTarget, [value]);
const windowTypeError=TypeError,windowError=Error;
const windowReflectOwnKeys = Reflect.ownKeys, windowSetPrototype = Object.setPrototypeOf, windowGetPrototype=Object.getPrototypeOf, windowReflectConstruct = Reflect.construct, windowReflectDelete = Reflect.deleteProperty, windowReflectDescriptor = Reflect.getOwnPropertyDescriptor, windowReflectDefine = Reflect.defineProperty, windowReflectSet = Reflect.set, windowDefine = Object.defineProperty, windowCreate = Object.create, windowObjectPrototype = Object.prototype, windowHasOwn = Object.hasOwn;
const conformanceInterfaces = new WeakMap([EventTarget,AbortSignal,AbortController].map(original=>{
  const raw=Object.getOwnPropertyDescriptors(original.prototype),descriptors={__proto__:null};
  for(const key of Reflect.ownKeys(raw))descriptors[key]={__proto__:null,...raw[key]};
  return [original,{__proto__:null,name:original.name,length:original.length,descriptors}];
}));
const windowInterfaceGlobals = {__proto__:null, Event:1, ErrorEvent:1, CustomEvent:1, EventTarget:1, Observable:1, Subscriber:1, AbortController:1, AbortSignal:1, Node:1, Document:1, DOMImplementation:1, ProcessingInstruction:1, DocumentType:1, Element:1, Attr:1, CharacterData:1, Text:1, Comment:1, NodeIterator:1, TreeWalker:1, NodeFilter:1, NodeList:1, HTMLCollection:1, NamedNodeMap:1, AbstractRange:1, NodeRange:1, StaticRange:1, OpaqueRange:1, HTMLInputElement:1, HTMLTextAreaElement:1};
const ownedWindowInterfaceGlobals = {__proto__:null, ...windowInterfaceGlobals, Window:1, MutationObserver:1, MutationRecord:1, XMLDocument:1, DocumentFragment:1, ShadowRoot:1, CDATASection:1, Range:1, DOMTokenList:1, XPathResult:1, XPathExpression:1, XPathEvaluator:1};
const windowHandlerPrototype = {__proto__:null, preventExtensions() { return false; }};
// Preserve unspecified fields when changing a virtual static property.
function materializeStatic(target, key, deleted) {
  if (!windowHasOwn(STATIC_BASE, key) || (deleted !== undefined && eventWindowApply(windowSetHas, deleted, [key])) || windowReflectDescriptor(target, key) !== undefined) return true;
  return windowReflectDefine(target, key, {__proto__:null, configurable:true, enumerable:windowInterfaceGlobals[key] !== 1, writable:true, value:STATIC_BASE[key]});
}
const eventWindows = new WeakSet();
const eventWindowHas = WeakSet.prototype.has, eventWindowAdd = WeakSet.prototype.add, eventWindowDelete=WeakSet.prototype.delete, eventWindowApply = Reflect.apply;
installEventWindowBrand(value => eventWindowApply(eventWindowHas, eventWindows, [value]));
installEventCreationWindowReader(readNodeCreationWindow);

// Minimal DataTransfer / clipboard primitives some libraries (user-event) need.
// Formats are normalized per WHATWG HTML: lowercase, then "text" -> "text/plain"
// and "url" -> "text/uri-list", so a reader using any alias sees the write (#596).
function normalizeDataTransferFormat(fmt) {
  const f = String(fmt).toLowerCase();
  return f === 'text' ? 'text/plain' : f === 'url' ? 'text/uri-list' : f;
}
class DataTransfer {
  constructor() { this.__data = new Map(); this.dropEffect = 'none'; this.effectAllowed = 'all'; this.items = []; this.files = []; this.types = []; }
  setData(fmt, data) { const f = normalizeDataTransferFormat(fmt); this.__data.set(f, String(data)); if (!this.types.includes(f)) this.types.push(f); }
  getData(fmt) { return this.__data.get(normalizeDataTransferFormat(fmt)) ?? ''; }
  clearData(fmt) { if (fmt) this.__data.delete(normalizeDataTransferFormat(fmt)); else this.__data.clear(); }
}
class ClipboardEvent extends Event {
  constructor(type, init = {}) { super(type, init); this.clipboardData = init.clipboardData ?? new DataTransfer(); }
}
// Gamepad API is a stub surface (no live device), but `new GamepadEvent('x', init)`
// must construct so WPT's Event-timestamp-high-resolution (and any author code
// that feature-tests the constructor) works.
class GamepadEvent extends Event {
  constructor(type, init = {}) { super(type, init); this.gamepad = init.gamepad ?? null; }
}

// FormData that preserves File/Blob identity. Node's global FormData clones
// entries into anonymous Blobs (losing the File reference + filename); tests that
// assert `fd.get('file') === file` need the original kept.
const formDataBrands = new WeakSet(), constructingFormEntries = new WeakSet();
const formSetHas = WeakSet.prototype.has, formSetAdd = WeakSet.prototype.add, formSetDelete = WeakSet.prototype.delete;
const formApply = Reflect.apply, formArrayPush = Array.prototype.push;
class FormDataEvent extends Event {
  #formData;
  constructor(type, init) {
    if (arguments.length < 2) throw new TypeError('FormDataEvent requires an event dictionary');
    super(type, init);
    const data = init?.formData;
    if (!formApply(formSetHas, formDataBrands, [data])) throw new TypeError('Expected FormData');
    this.#formData = data;
  }
  get formData() { return this.#formData; }
}
Object.defineProperty(FormDataEvent.prototype, 'formData', {enumerable:true});
Object.defineProperty(FormDataEvent.prototype, Symbol.toStringTag, {value:'FormDataEvent', configurable:true});

function validateFormDataArguments(form, submitter) {
  const html = 'http://www.w3.org/1999/xhtml';
  if (form !== undefined && (!(isRuntimeElement(form)) || form.namespaceURI !== html || form.localName !== 'form')) throw new TypeError('Expected an HTML form');
  if (submitter !== null && (!(isRuntimeElement(submitter)) || submitter.namespaceURI !== html)) throw new TypeError('Expected an HTMLElement');
  if (form === undefined) return;
  validateFormDataSubmitter(form, submitter, html);
}
function validateFormDataSubmitter(form, submitter, html) {
  if (submitter !== null) {
    if (!(isRuntimeElement(submitter)) || submitter.namespaceURI !== html || !((submitter.localName === 'button' && submitter.type === 'submit') || (submitter.localName === 'input' && ['submit', 'image'].includes(submitter.type)))) throw new TypeError('Expected a submit button');
    if (submitter.form !== form) throw new DOMException('Submitter belongs to another form', 'NotFoundError');
  }
}
function formControlDisabled(control, html) {
  let disabled = false;
  for (let parent = control.parentElement; parent; parent = parent.parentElement) {
    if (parent.namespaceURI !== html || parent.localName !== 'fieldset' || !parent.disabled) continue;
    const legend = Array.from(parent.children).find(child => child.namespaceURI === html && child.localName === 'legend');
    if (!legend || !legend.contains(control)) { disabled = true; break; }
  }
  return disabled;
}
function skipDisabledControl(control) { return control.disabled || control.closest('datalist'); }
function skipNamedControl(control, tag, type, name) { return !name || (tag === 'input' && ['checkbox', 'radio'].includes(type) && !control.checked); }
function hasControlDirname(tag,type) { return tag === 'textarea' || (tag === 'input' && ['hidden', 'text', 'search', 'tel', 'url', 'email', 'password'].includes(type)); }
function isNamedSubmitInput(name,tag,type) { return name && tag === 'input' && type === 'submit'; }
function isSubmitControl(tag,type) { return tag === 'button' || (tag === 'input' && ['submit', 'reset', 'button', 'image'].includes(type)); }
function submitControlValue(control) { return control.value || (control.hasAttribute('value') ? '' : 'Submit'); }
function formControlValue(control,tag,type,name) { return tag === 'button' ? control.getAttribute('value') ?? '' : tag === 'input' && type === 'hidden' && name === '_charset_' ? 'UTF-8' : control.value; }
class TurboFormData {
  #entries = [];
  constructor(form = undefined, submitter = null) {
    formApply(formSetAdd, formDataBrands, [this]);
    validateFormDataArguments(form, submitter);
    if (form === undefined) return;
    if (formApply(formSetHas, constructingFormEntries, [form])) throw new DOMException('Form entries are already being constructed', 'InvalidStateError');
    formApply(formSetAdd, constructingFormEntries, [form]);
    try {
      for (const control of form.getRootNode().querySelectorAll('input, textarea, select, button')) {
        this.#appendControl(control, form, submitter);
      }
      dispatchTrustedEvent(form, new FormDataEvent('formdata', {bubbles:true, formData:this}));
    } finally { formApply(formSetDelete, constructingFormEntries, [form]); }
  }
  #appendControl(control, form, submitter) {
    const html = 'http://www.w3.org/1999/xhtml';
    if (control.namespaceURI !== html || control.form !== form) return;
    const tag = control.localName, type = control.type, name = control.getAttribute('name');
    if (skipDisabledControl(control)) return;
    const disabled = formControlDisabled(control, html);
    if (disabled || !['input', 'textarea', 'select', 'button'].includes(tag)) return;
    if (this.#appendSubmitControl(control, submitter, tag, type, name)) return;
    if (skipNamedControl(control, tag, type, name)) return;
    this.#appendControlValue(control, tag, type, name);
    if (hasControlDirname(tag,type)) this.#appendDirname(control);
  }
  #appendSubmitControl(control, submitter, tag, type, name) {
    if (isNamedSubmitInput(name,tag,type)) {
      this.#appendDirname(control);
      if (control === submitter) this.#append(name, submitControlValue(control));
      return true;
    }
    if (isSubmitControl(tag,type)) {
      if (control !== submitter) return true;
      if (type === 'image') { const prefix = name ? `${name}.` : ''; this.#append(`${prefix}x`, '0'); this.#append(`${prefix}y`, '0'); return true; }
    }
    return false;
  }
  #appendControlValue(control, tag, type, name) {
    if (tag === 'select') this.#appendSelectedOptions(control, name);
    else if (tag === 'input' && type === 'file') this.#appendFiles(control, name);
    else this.#append(name, formControlValue(control, tag, type, name));
  }
  #appendDirname(control) {
    const dirname = control.getAttribute('dirname');
    if (dirname) this.#append(dirname, control.matches(':dir(rtl)') ? 'rtl' : 'ltr');
  }
  #appendSelectedOptions(control, name) {
    for (const option of control.options) {
      if (option.selected && !option.disabled && !(option.parentElement?.localName === 'optgroup' && option.parentElement.disabled)) this.#append(name, option.value);
    }
  }
  #appendFiles(control, name) {
    const files = control.files;
    if (files?.length) for (const file of files) this.#append(name, file);
    else this.#append(name, new TURBO_FILE([], '', {type: 'application/octet-stream'}));
  }

  #append(name, value, filename) { formApply(formArrayPush, this.#entries, [[String(name), this.#wrap(value, filename)]]); }
  append(name, value, filename) { this.#append(name, value, filename); }
  set(name, value, filename) { this.delete(name); this.#append(name, value, filename); }
  #wrap(value, filename) {
    // string values coerce; File/Blob are kept by reference (optionally re-named)
    if (value == null || typeof value !== 'object') return String(value);
    if (filename !== undefined && globalThis.Blob && value instanceof globalThis.Blob && value.name !== filename) {
      const F = makeFile(); return new F([value], String(filename), { type: value.type });
    }
    return value;
  }
  get(name) { const e = this.#entries.find((x) => x[0] === String(name)); return e ? e[1] : null; }
  getAll(name) { return this.#entries.filter((x) => x[0] === String(name)).map((x) => x[1]); }
  has(name) { return this.#entries.some((x) => x[0] === String(name)); }
  delete(name) { this.#entries = this.#entries.filter((x) => x[0] !== String(name)); }
  forEach(cb, thisArg) { for (const [k, v] of this.#entries) cb.call(thisArg, v, k, this); }
  *entries() { for (const e of this.#entries) yield [e[0], e[1]]; }
  *keys() { for (const e of this.#entries) yield e[0]; }
  *values() { for (const e of this.#entries) yield e[1]; }
  [Symbol.iterator]() { return this.entries(); }
}

// A tag-specific HTML*Element interface. Not constructible — exists so
// `el instanceof HTMLXElement` is true only for elements with the matching
// localName (matcher = string or RegExp). Avoids aliasing every interface to
// Element (which made `instanceof HTMLAnchorElement` true for ALL elements).
const interfaceHasInstance = Function.prototype[Symbol.hasInstance];
function tagClass(matcher, Base=HTMLElement) {
  const test = typeof matcher === 'string' ? (n) => n === matcher : (n) => matcher.test(n);
  // a customized built-in's super() (custom-elements.mjs) returns the element being
  // constructed or upgraded; anything else is Chrome's TypeError
  const C = function () {
    const custom = new.target ? constructCustomElement(new.target) : null;
    if (custom !== null) return custom;
    throw new TypeError('Illegal constructor');
  };
  C.prototype = Base.prototype;
  Object.defineProperty(C, Symbol.hasInstance, {
    value: function (o) {
      if (this !== C) return eventWindowApply(interfaceHasInstance, this, [o]);
      return isRuntimeElement(o) && customElementTreeNamespace(o)===(Base===SVGElement?'svg':'') && test(customElementTreeLocalName(o));
    },
  });
  return C;
}

// Capture host functions at module load — BEFORE any installGlobals() can shadow
// the bare names on globalThis (which would make these delegates call themselves).
const hostSetTimeout = globalThis.setTimeout;
const hostClearTimeout = globalThis.clearTimeout;

// MessageChannel/MessagePort — React 19's scheduler posts its work loop through a
// MessagePort hop (falling back to setTimeout only if absent). We ship a real,
// self-contained polyfill whose delivery is scheduled via the LIVE globalThis.
// setTimeout (read at call time, like rAF), so a render tier that owns setTimeout
// (a virtual-clock pump) catches every scheduler hop → React runs in virtual time,
// bounded by the drain/deadline — and it exists in the bare V8 isolate, which has
// no host MessageChannel. See the clock note in CLAUDE.md. Delivery uses delay 0 (a yield, not elapsed time — animations get
// their time from rAF's 16ms frame).
class MessagePort extends EventTarget {
  constructor() { super(); this.onmessage = null; this.onmessageerror = null; this.__other = null; }
  start() {}
  close() { this.__other = null; }
  postMessage(data) {
    const target = this.__other;
    if (!target) return;
    (globalThis.setTimeout || hostSetTimeout)(() => {
      const ev = new Event('message'); ev.data = data;
      if (typeof target.onmessage === 'function') target.onmessage(ev);
      target.dispatchEvent(ev);
    }, 0);
  }
}
export const runtimePortPostMessage = MessagePort.prototype.postMessage;
const runtimeChannelConstructors = new WeakSet(), runtimePortConstructors = new WeakSet();
const runtimeChannelHas = WeakSet.prototype.has, runtimeChannelAdd = WeakSet.prototype.add;
export function isRuntimePortConstructor(constructor) {
  return runtimeChannelApply(runtimeChannelHas, runtimePortConstructors, [constructor]);
}
export function isRuntimeChannelConstructor(constructor) {
  return runtimeChannelApply(runtimeChannelHas, runtimeChannelConstructors, [constructor]);
}
const runtimeChannels = new WeakMap();
const runtimeChannelGet = WeakMap.prototype.get, runtimeChannelSet = WeakMap.prototype.set;
const runtimeChannelApply = Reflect.apply;
export function readRuntimeChannelPorts(channel) {
  const pair = runtimeChannelApply(runtimeChannelGet, runtimeChannels, [channel]);
  return pair ? [pair[0], pair[1]] : null;
}
class MessageChannel {
  constructor() {
    const port1 = new MessagePort(), port2 = new MessagePort();
    this.port1 = port1;
    this.port2 = port2;
    port1.__other = port2;
    port2.__other = port1;
    runtimeChannelApply(runtimeChannelSet, runtimeChannels, [this, [port1, port2]]);
  }
}

runtimeChannelApply(runtimeChannelAdd, runtimeChannelConstructors, [MessageChannel]);
runtimeChannelApply(runtimeChannelAdd, runtimePortConstructors, [MessagePort]);
function captureMessagePrototype(Constructor) {
  const descriptors={__proto__:null},keys=windowReflectOwnKeys(Constructor.prototype);
  for(let i=0;i<keys.length;i++)descriptors[keys[i]]={__proto__:null,...windowReflectDescriptor(Constructor.prototype,keys[i])};
  return descriptors;
}
const observablePortDescriptors=captureMessagePrototype(MessagePort);
const observableChannelDescriptors=captureMessagePrototype(MessageChannel);
const fileReaderDescriptors=captureMessagePrototype(FileReaderBase);
function fileReaderConstructor(document, Target) {
  class FileReader extends Target {
    constructor() {
      super(); registerEventTargetConformance(this, document);
      this.result=null;this.error=null;this.readyState=0;
      this.onload=null;this.onloadend=null;this.onerror=null;
    }
  }
  for(const key of windowReflectOwnKeys(fileReaderDescriptors))if(key!=='constructor')windowDefine(FileReader.prototype,key,fileReaderDescriptors[key]);
  windowDefine(FileReader.prototype,Symbol.toStringTag,{value:'FileReader',configurable:true});
  return FileReader;
}
function scopedMessagePrototype(Constructor,descriptors,parent) {
  const prototype=windowCreate(parent,descriptors);
  windowDefine(prototype,'constructor',{__proto__:null,value:Constructor,writable:true,configurable:true});
  windowDefine(Constructor,'length',{__proto__:null,value:0,configurable:true});
  windowDefine(Constructor,'prototype',{__proto__:null,value:prototype,writable:false});
}
function observableMessageConstructors(scope,Target) {
  const Port=function MessagePort(...args){
    if(!new.target)throw new windowTypeError('Illegal constructor');
    return registerScopedEventTarget(windowReflectConstruct(MessagePortBase,args,new.target),scope);
  };
  const Channel=function MessageChannel(...args){
    if(!new.target)throw new windowTypeError('Illegal constructor');
    const channel=windowReflectConstruct(MessageChannelBase,args,new.target),pair=readRuntimeChannelPorts(channel);
    for(let i=0;i<2;i++){windowSetPrototype(pair[i],Port.prototype);registerScopedEventTarget(pair[i],scope);}
    return channel;
  };
  scopedMessagePrototype(Port,observablePortDescriptors,Target.prototype);
  scopedMessagePrototype(Channel,observableChannelDescriptors,windowObjectPrototype);
  windowSetPrototype(Port,Target);
  runtimeChannelApply(runtimeChannelAdd,runtimePortConstructors,[Port]);
  runtimeChannelApply(runtimeChannelAdd,runtimeChannelConstructors,[Channel]);
  return {Port,Channel};
}
const MessagePortBase=MessagePort,MessageChannelBase=MessageChannel;

function conformanceMessagePortConstructor(document) {
  const Constructor = new Proxy(MessagePort,{construct(target,args,newTarget){return registerEventTargetConformance(windowReflectConstruct(target,args,newTarget),document);}});
  runtimeChannelApply(runtimeChannelAdd, runtimePortConstructors, [Constructor]);
  return Constructor;
}
function conformanceMessageChannelConstructor(document) {
  const Constructor = new Proxy(MessageChannel,{construct(target,args,newTarget){const channel=windowReflectConstruct(target,args,newTarget);registerEventTargetConformance(windowReflectDescriptor(channel,'port1').value,document);registerEventTargetConformance(windowReflectDescriptor(channel,'port2').value,document);return channel;}});
  runtimeChannelApply(runtimeChannelAdd, runtimeChannelConstructors, [Constructor]);
  return Constructor;
}

// Env-independent lazy global factories — built ONCE at module load, shared by
// every window (none capture document/url/windowProxy). Materialization still
// self-replaces onto the per-env base, so each env gets its own instance; only
// the factory objects/closures are shared, saving ~28 allocations per test file.
const SHARED_LAZY = {
  localStorage: () => new Storage(),
  sessionStorage: () => new Storage(),
  ResizeObserver: () => ResizeObserver,
  // rAF: schedule via the LIVE setTimeout (so a render tier that swaps in a timer
  // queue catches the reschedule) with a non-zero frame delay, and stamp the
  // callback with the injectable clock now() — a virtual clock that ADVANCES per
  // frame lets time-gated transitions (MUI Fade/Grow, react-transition-group:
  // progress = (now-start)/duration) reach progress>=1 and stop rescheduling.
  requestAnimationFrame: () => (cb) => (globalThis.setTimeout || hostSetTimeout)(() => cb(now()), 16),
  cancelAnimationFrame: () => (id) => (globalThis.clearTimeout || hostClearTimeout)(id),
  navigator: () => ({
    userAgent: 'Mozilla/5.0 (turbo-dom) AppleWebKit/537.36',
    platform: 'turbo-dom', vendor: '', language: 'en-US', languages: ['en-US'],
    onLine: true, cookieEnabled: true, doNotTrack: null, maxTouchPoints: 0,
    hardwareConcurrency: 4, deviceMemory: 8, webdriver: false,
    clipboard: { readText: async () => '', writeText: async () => {}, read: async () => [], write: async () => {} },
    permissions: { query: async () => ({ state: 'prompt', addEventListener() {}, removeEventListener() {} }) },
    sendBeacon: () => true, vibrate: () => false,
  }),
  Storage: () => Storage,
  devicePixelRatio: () => 1,
  innerWidth: () => 1024,
  innerHeight: () => 768,
  outerWidth: () => 1024,
  outerHeight: () => 768,
  scrollX: () => 0, scrollY: () => 0, pageXOffset: () => 0, pageYOffset: () => 0,
  screenX: () => 0, screenY: () => 0, screenLeft: () => 0, screenTop: () => 0,
  screen: () => ({ width: 1024, height: 768, availWidth: 1024, availHeight: 768, colorDepth: 24, pixelDepth: 24, orientation: { type: 'landscape-primary', angle: 0, addEventListener() {}, removeEventListener() {} } }),
  visualViewport: () => ({ width: 1024, height: 768, scale: 1, offsetLeft: 0, offsetTop: 0, pageLeft: 0, pageTop: 0, addEventListener() {}, removeEventListener() {} }),
};
const hostSetInterval = globalThis.setInterval;
const hostClearInterval = globalThis.clearInterval;
const hostQueueMicrotask = globalThis.queueMicrotask;

function materializeLazy(t, k, lazy, touched) {
  // The caller selected an existing key from these private factory tables.
  const factory = lazy[k] || SHARED_LAZY[k];
  touched.add(k);
  const v = factory();
  t[k] = v;
  return v;
}

const windowURLTokens = new WeakMap();
const cssWindowBases = new WeakMap(), cssInstalledWindows = new WeakMap(), cssInstalledTargets = new WeakMap(), cssCodecGetterOrigins = new WeakMap();
const cssWindowApply=Reflect.apply, cssWindowGet=WeakMap.prototype.get, cssWindowSet=WeakMap.prototype.set, cssWindowDelete=WeakMap.prototype.delete;
const cssWindowDescriptor=Object.getOwnPropertyDescriptor, cssWindowOwn=Object.hasOwn, cssWindowFinite=Number.isFinite;
function nativeWindowAxis(base,name,fallback){
  const value=cssWindowDescriptor(base,name);
  if(value&&!cssWindowOwn(value,'value'))throw new TypeError(`CSS window ${name} accessor unavailable`);
  const number=value?value.value:fallback;
  if(typeof number!=='number'||!cssWindowFinite(number)||number<0)throw new TypeError(`CSS window ${name} unavailable`);
  return number;
}
export function createNativeCssCodecGetter(document,window,name){
  const record=cssWindowApply(cssWindowGet,cssWindowBases,[document]);
  if(!record||record.window!==window||(name!=='TextEncoder'&&name!=='TextDecoder'))throw new TypeError('CSS foreign codec getter owner');
  const get=()=>window[name];
  cssWindowApply(cssWindowSet,cssCodecGetterOrigins,[get,{record,name}]);
  return get;
}
export function bindNativeCssInstalledWindow(document,target,getters){
  if(!cssWindowApply(cssWindowGet,cssWindowBases,[document]))throw new TypeError('CSS foreign window owner');
  if(target===null||typeof target!=='object')throw new TypeError('CSS installed window target unavailable');
  const records={};
  for(const name of ['innerWidth','innerHeight','devicePixelRatio','TextEncoder','TextDecoder'])records[name]=getters[name];
  const entry={document,target,getters:records,admitted:false,previous:cssWindowApply(cssWindowGet,cssInstalledTargets,[target])};
  cssWindowApply(cssWindowSet,cssInstalledWindows,[document,entry]);
  cssWindowApply(cssWindowSet,cssInstalledTargets,[target,entry]);
}
export function unbindNativeCssInstalledWindow(document,target){
  const current=cssWindowApply(cssWindowGet,cssInstalledWindows,[document]);
  if(current?.target===target){
    cssWindowApply(cssWindowDelete,cssInstalledWindows,[document]);
    if(cssWindowApply(cssWindowGet,cssInstalledTargets,[target])===current){
      if(current.previous)cssWindowApply(cssWindowSet,cssInstalledTargets,[target,current.previous]);
      else cssWindowApply(cssWindowDelete,cssInstalledTargets,[target]);
    }
  }
}
function originalBaseCodec(base,name){
 const own=cssWindowDescriptor(base,name),value=own??cssWindowDescriptor(STATIC_BASE,name);
 return !!value&&cssWindowOwn(value,'value')&&(originalTextCodecValue(name,value.value)||(name==='TextDecoder'&&isProfileTextDecoder(value.value)));
}
export function nativeCssInstalledCodecSafe(name,field){
  const entry=cssWindowApply(cssWindowGet,cssInstalledTargets,[globalThis]);
  if(!entry||!field||cssWindowOwn(field,'value')||field.get!==entry.getters[name])return false;
  const record=cssWindowApply(cssWindowGet,cssWindowBases,[entry.document]);
  const origin=cssWindowApply(cssWindowGet,cssCodecGetterOrigins,[field.get]);
  if(!origin||origin.record!==record||origin.name!==name)return false;
  return originalBaseCodec(record.base,name);
}
function installedWindowAxis(document,base,name,fallback){
  const installed=cssWindowApply(cssWindowGet,cssInstalledWindows,[document]);
  if(!installed)return nativeWindowAxis(base,name,fallback);
  if(!installed.admitted){if(isCssHostProxy(installed.target))throw new TypeError('CSS installed window proxy unavailable');installed.admitted=true;}
  const field=cssWindowDescriptor(installed.target,name);
  if(field&&cssWindowOwn(field,'value'))return nativeWindowAxis(installed.target,name,fallback);
  if(!field||field.get!==installed.getters[name])throw new TypeError(`CSS installed window ${name} accessor unavailable`);
  return nativeWindowAxis(base,name,fallback);
}
export function readNativeCssWindowContext(document){
  const record=cssWindowApply(cssWindowGet,cssWindowBases,[document]);
  if(!record)throw new TypeError('CSS native window context unavailable');
  const base=record.base;
  return{width:installedWindowAxis(document,base,'innerWidth',SHARED_LAZY.innerWidth()),height:installedWindowAxis(document,base,'innerHeight',SHARED_LAZY.innerHeight()),devicePixelRatio:installedWindowAxis(document,base,'devicePixelRatio',SHARED_LAZY.devicePixelRatio())};
}
function copyConformanceInterface(constructor, original) {
  const metadata=cssWindowApply(cssWindowGet,conformanceInterfaces,[original]);
  for(const key of windowReflectOwnKeys(metadata.descriptors))if(key!=='constructor')windowDefine(constructor.prototype,key,metadata.descriptors[key]);
  windowDefine(constructor,'name',{__proto__:null,value:metadata.name,configurable:true});
  windowDefine(constructor,'length',{__proto__:null,value:metadata.length,configurable:true});
}
function conformanceEventTargetConstructor(document) {
  class Target extends EventTarget {
    constructor(...args){super(...args);registerEventTargetConformance(this,document);}
    static [Symbol.hasInstance](value){return this===Target ? windowEventTargetInstanceCheck(value) : eventWindowApply(windowEventTargetHasInstance,this,[value]);}
  }
  copyConformanceInterface(Target,EventTarget);return Target;
}
function observableAliasConstructor(original,prototype) {
  const Constructor=function(...args){if(!new.target)return eventWindowApply(original,this,args);return windowReflectConstruct(original,args,new.target);};
  const template=cssWindowApply(cssWindowGet,observableAliasTemplates,[original]),check=template.check;
  windowDefine(Constructor,'name',{value:template.name,configurable:true});
  windowDefine(Constructor,'length',{value:template.length,configurable:true});
  windowDefine(Constructor,'prototype',{value:prototype,writable:false});
  if(check)windowDefine(Constructor,Symbol.hasInstance,{value:function(value){return this===Constructor?eventWindowApply(check,original,[value]):eventWindowApply(interfaceHasInstance,this,[value]);}});
  return Constructor;
}
function conformanceAbortConstructors(document,scope=null,Target=EventTarget) {
  class Signal extends AbortSignal {
    constructor(){throw new windowTypeError('Illegal constructor');}
  }
  // Preserve native cancellation branding after setting the interface parent.
  for(let source=AbortSignal;source&&source!==Function.prototype;source=windowGetPrototype(source)) {
    for(const key of Object.getOwnPropertySymbols(source)) {
      if(key===Symbol.hasInstance||windowHasOwn(Signal,key))continue;
      windowDefine(Signal,key,windowReflectDescriptor(source,key));
    }
  }
  windowSetPrototype(Signal,Target);
  const bind = signal => { windowSetPrototype(signal,Signal.prototype); return scope?registerScopedEventTarget(signal,scope,true):registerEventTargetConformance(signal,document); };
  for(const name of ['abort','timeout','any'])windowDefine(Signal,name,{__proto__:null,value:new Proxy(windowSignalFactories[name],{
    apply(target,receiver,args){return bind(eventWindowApply(target,receiver,args));},
  }),writable:true,enumerable:true,configurable:true});
  class Controller {
    constructor(...args){
      const controller=windowReflectConstruct(AbortController,args,new.target);
      bind(readControllerSignal(controller));
      return controller;
    }
  }
  copyConformanceInterface(Signal,AbortSignal);copyConformanceInterface(Controller,AbortController);
  return {Signal,Controller};
}

function installWindowObservables(window,base,scope) {
  const operation=installObservable(window,scope);
  if(!operation)return [];
  base.when=operation;
  return ['Observable','Subscriber'];
}

function validateObservableOption(observable) { if (observable!==undefined && typeof observable !== 'boolean')throw new windowTypeError('turbo-dom: observable must be a boolean'); }
function windowSetup(cssBackend,cssResultProtocol,cssRequestProtocol,observable) {
  validateObservableOption(observable);
  if (cssBackend !== 'js' && cssBackend !== 'rust') throw new TypeError('turbo-dom: cssBackend must be "js" or "rust"');
  const nativeStateMode=validateCssResultProtocol(cssBackend,cssResultProtocol);
  const requestState=validateCssRequestProtocol(cssBackend,cssRequestProtocol,cssResultProtocol);
  const ownedRequest=takeOwnedGlobalWindow();
  if(observable===undefined)observable=!ownedRequest&&parserAllowsOptionalNativeHost()&&getObservableSupport().available;
  if(ownedRequest&&observable){const error=new windowError('Observable scopes cannot replace owned-global Node interfaces');error.name='NotSupportedError';throw error;}
  return {nativeStateMode,requestState,ownedRequest,observable};
}
function windowAbortConstructors(document,observable,scope,scopedProfile,Target) {
  return observable ? conformanceAbortConstructors(null,scope,Target) : scopedProfile ? conformanceAbortConstructors(document,null,Target) : null;
}
function windowTargetConstructor(document,observable,scope,scopedProfile,ownedRequest) {
  return observable ? createScopedEventTargetConstructor(scope) : scopedProfile&&!ownedRequest ? conformanceEventTargetConstructor(document) : EventTarget;
}
function windowMessageConstructor(constructors,key,scopedProfile,document) {
  if (constructors) return constructors[key];
  if (key==='Port') return scopedProfile ? conformanceMessagePortConstructor(document) : MessagePort;
  return scopedProfile ? conformanceMessageChannelConstructor(document) : MessageChannel;
}
function windowRealms(document,observable,ownedRequest) {
  const profile = documentConformanceProfile(document);
  const scopedProfile = profile.id !== resolveDomConformance().id || profile.chromeVersion !== profile.baselineVersion;
  const legacyDomError = !documentUsesStandard(document,'legacy-domerror');
  const observableScope=observable?createEventTargetScope(profile.id):null;
  const WindowEventTarget = windowTargetConstructor(document,observable,observableScope,scopedProfile,ownedRequest);
  const abortConstructors = windowAbortConstructors(document,observable,observableScope,scopedProfile,WindowEventTarget);
  const messageConstructors=observable?observableMessageConstructors(observableScope,WindowEventTarget):null;
  const textRealm=createWindowTextRealm(document,observable?WindowEventTarget:null);
  return {scopedProfile,legacyDomError,observableScope,abortConstructors,WindowEventTarget,messageConstructors,textRealm};
}
function installObservableWindowAliases(observable,base,textRealm) {
  {
    for(const key of windowReflectOwnKeys(STATIC_BASE)) {
      const raw=STATIC_BASE[key];
      const alias=cssWindowApply(cssWindowGet,observableAliasTemplates,[raw]);
      const Constructor=textRealm.constructorFor(raw)||(alias!==undefined?observableAliasConstructor(raw,textRealm.constructorFor(alias.base).prototype):null);
      if(Constructor)windowDefine(base,key,{__proto__:null,value:Constructor,writable:true,configurable:true,enumerable:false});
    }
    windowDefine(base,'DocumentFragment',{__proto__:null,value:textRealm.constructorFor(DocumentFragment),writable:true,configurable:true,enumerable:false});
  }
}
function restoreOwnedWindow(target,document,originals,keys,prototype) {
  let failed=false;
  try{windowDefine(document,'defaultView',{__proto__:null,value:null,writable:true,configurable:true,enumerable:true});}catch{failed=true;}
  const current=windowReflectOwnKeys(target);
  for(let index=0;index<current.length;index++) {
    const key=current[index];
    if(!eventWindowApply(ownedMapHas,originals,[key])&&!windowReflectDelete(target,key))failed=true;
  }
  for(let index=0;index<keys.length;index++) {
    const key=keys[index];
    try{windowDefine(target,key,eventWindowApply(ownedMapGet,originals,[key]));}catch{failed=true;}
  }
  try{windowSetPrototype(target,prototype);}catch{failed=true;}
  return failed;
}
function ownedWindowSelfKey(key) { return key==='window'||key==='self'||key==='parent'||key==='top'||key==='frames'; }
function installOwnedWindowProperty(target,base,facade,key) {
  const descriptor=windowReflectDescriptor(base,key);
  if(ownedWindowSelfKey(key))windowDefine(target,key,{__proto__:null,value:target,writable:true,configurable:true,enumerable:true});
  else if(ownedWindowInterfaceGlobals[key]===1)windowDefine(target,key,{__proto__:null,value:facade[key],writable:true,configurable:true,enumerable:false});
  else if(descriptor&&(descriptor.get||descriptor.set))windowDefine(target,key,descriptor);
  else windowDefine(target,key,{__proto__:null,configurable:true,enumerable:descriptor?.enumerable??true,get(){return facade[key];},set(value){facade[key]=value;}});
}
function optionalWindowObservables(enabled,window,base,scope) { return enabled ? installWindowObservables(window,base,scope) : []; }
function optionalWindowKeys(enabled,key) { return enabled ? [key] : []; }
export function createWindow(document, { url = 'http://localhost/', cssBackend = 'js', cssResultProtocol = 'wire-v1', cssRequestProtocol = 'wire-v1', observable } = {}) {
  return createWindowInternal(document,{url,cssBackend,cssResultProtocol,cssRequestProtocol,observable});
}
function createWindowInternal(document,{url,cssBackend,cssResultProtocol,cssRequestProtocol,observable}) {
  const setup=windowSetup(cssBackend,cssResultProtocol,cssRequestProtocol,observable);
  const {nativeStateMode,requestState,ownedRequest}=setup;
  observable=setup.observable;
  const touched = new Set();
  let windowProxy, deletedGlobals, fragmentOriginal = true;
  const isDeleted = key => deletedGlobals !== undefined && eventWindowApply(windowSetHas, deletedGlobals, [key]);
  // Non-string URL options keep their existing lazy conversion; the private move
  // seam must fail closed until navigation has materialized them.
  const urlState = createWindowURLState(document, url, cssWindowApply(cssWindowGet, windowURLTokens, [document]));
  cssWindowApply(cssWindowSet, windowURLTokens, [document, urlState]);

  // Per-env globals: only the ~11 that capture document/url/windowProxy. Everything
  // stateless (constructors, timers, stateless window methods) lives in the shared
  // module-level STATIC_BASE, built ONCE — not rebuilt per createWindow (per test
  // file). The Proxy below reads base first, then STATIC_BASE, then lazy; a
  // `window.x = y` assignment writes to base, shadowing STATIC_BASE per-env.
  const {scopedProfile,legacyDomError,observableScope,abortConstructors,WindowEventTarget,messageConstructors,textRealm}=windowRealms(document,observable,ownedRequest);
  const pendingTextRealm={__proto__:null,TextDecoder:true,Text:true,Comment:true,CDATASection:true,Document:true,HTMLDocument:true,XMLDocument:true,DOMParser:true,DOMTokenList:true,HTMLDirectoryElement:true,HTMLFontElement:true,HTMLFrameElement:true,HTMLFrameSetElement:true,HTMLParamElement:true,HTMLUnknownElement:true};
  const materializeTextRealm=(target,key) => {
    if(pendingTextRealm[key]) {
      pendingTextRealm[key]=false;
      windowDefine(target,key,{__proto__:null,value:key==='TextDecoder'?createProfileTextDecoder(documentUsesStandard(document,'text-decoder-fatal-reset'),documentUsesStandard(document,'text-decoder-shared-input')):textRealm[key],writable:true,configurable:true,enumerable:false});
    }
  };
  const base = {
    TextDecoder: STATIC_BASE.TextDecoder,
    document,
    EventTarget: WindowEventTarget,
    AbortController: abortConstructors ? abortConstructors.Controller : AbortController, AbortSignal: abortConstructors ? abortConstructors.Signal : AbortSignal,
    MessagePort: windowMessageConstructor(messageConstructors,'Port',scopedProfile,document),
    MessageChannel: windowMessageConstructor(messageConstructors,'Channel',scopedProfile,document),
    // Each constructor keeps the document of its own window.
    Range: textRealm.Range,
    HTMLDirectoryElement:undefined,HTMLFontElement:undefined,HTMLFrameElement:undefined,HTMLFrameSetElement:undefined,HTMLParamElement:undefined,HTMLUnknownElement:undefined,
    Text:undefined, Comment:undefined, CDATASection:undefined, Document:undefined, HTMLDocument:undefined, XMLDocument:undefined, DOMParser:undefined, DOMTokenList:undefined,
    // Installed from the document's text realm below.
    DocumentFragment: undefined,
    name: '',
    closed: false,
    // origin is lazy (per-env, captures url) — window.origin is rarely read, so the
    // eager `new URL(url)` parse per createWindow was usually wasted.
    // customElements is lazy (per-env `lazy` below: the registry upgrades this document's
    // elements) — rarely used, so building it eagerly per createWindow would be wasted.
    Image: function Image(w, h) { const img = document.createElement('img'); if (w != null) img.setAttribute('width', w); if (h != null) img.setAttribute('height', h); return img; },
    Audio: function Audio(src) { const a = document.createElement('audio'); if (src) a.setAttribute('src', src); return a; },
    getSelection: () => document.getSelection(),
    dispatchEvent: (e) => dispatchWindowEvent(windowProxy, e),
    addEventListener: (...a) => addWindowEventListener(windowProxy, a),
    removeEventListener: (...a) => removeWindowEventListener(windowProxy, a),
  };
  class Window extends WindowEventTarget { constructor() { throw new OwnedWindowTypeError('Illegal constructor'); } }
  windowDefine(Window.prototype, Symbol.toStringTag, {value:'Window', configurable:true});
  windowSetPrototype(base, Window.prototype);
  windowDefine(base, 'Window', {value:Window, writable:true, configurable:true, enumerable:false});

  installObservableWindowAliases(observable,base,textRealm);
  const currentEventAccessors = {
    get event() { return readWindowCurrentEvent(this==null||this===base?windowProxy:this); },
    set event(value) {
      const target=this==null||this===base?windowProxy:this;
      readWindowCurrentEvent(target);
      windowDefine(target,'event',{__proto__:null,value,writable:true,enumerable:true,configurable:true});
    },
  };
  windowDefine(base,'event',{__proto__:null,...windowReflectDescriptor(currentEventAccessors,'event'),enumerable:true});

  for (const name of ['Document','EventTarget','AbortController','AbortSignal']) windowDefine(base, name, {__proto__:null,enumerable:false});

  // DOM-DEVIATION:legacy-domerror: Chrome retains this removed interface.
  if (legacyDomError) windowDefine(base, 'DOMError', {__proto__:null,value:DOMError,writable:true,configurable:true});

  // Per-env lazy globals: ONLY those that capture document/url/windowProxy.
  // Everything env-independent lives in the module-level SHARED_LAZY (built once,
  // not re-allocated per test file) — see below. None constructed until touched.
  function queueNavigationEvent(event) {
    (globalThis.setTimeout || hostSetTimeout)(() => {
      // The Window's on<type> handler accessor (installBodyWindowEventHandlers
      // in body-window-events.mjs) installs a proper event listener, so
      // dispatchWindowEvent fires it exactly once — no direct call needed.
      dispatchWindowEvent(windowProxy, event);
    }, 0);
  }
  const lazy = {
    FileReader: () => fileReaderConstructor(document,WindowEventTarget),
    XMLHttpRequest: () => makeXHR(document,WindowEventTarget),
    performance: () => registerEventTargetConformance(Object.assign(new WindowEventTarget(), { now, timeOrigin: 0, mark() {}, measure() {}, getEntriesByName: () => [], getEntriesByType: () => [], clearMarks() {}, clearMeasures() {} }), document),
    getComputedStyle: () => cssBackend === 'js' ? makeGetComputedStyle() : makeDefaultGetComputedStyle({requireBackend:true,nativeStateMode,requestState,assemblyMode:cssRequestProtocol === "native-assembly-v1"}),
    origin: () => new URL(resolveWindowURLToken(urlState)).origin,
    // subsystem grouping: history co-materializes with (and shares) location
    location: () => { const location = makeLocation(resolveWindowURLToken(urlState), (oldURL, newURL) => {
      queueNavigationEvent(Object.assign(new Event('hashchange'), { oldURL, newURL }));
    }, state => queueNavigationEvent(new PopStateEvent('popstate', { state }))); setWindowURLLocation(urlState, location); return location; },
    history: () => makeHistory(windowProxy.location),
    // per-env so matchMedia can evaluate queries against THIS window's viewport
    matchMedia: () => makeMatchMedia(windowProxy),
    // per-env so the observer reads THIS window's innerWidth / innerHeight for
    // the viewport rootBounds when `root` is null.
    IntersectionObserver: () => makeIntersectionObserver(windowProxy),
    // the document's custom element registry (custom-elements.mjs), built on first access
    customElements: () => makeCustomElements(document),
  };

  if(getXPathSupport().available){
    lazy.XPathResult=()=>xpathConstructor(document,'XPathResult');
    lazy.XPathExpression=()=>xpathConstructor(document,'XPathExpression');
    lazy.XPathEvaluator=()=>xpathConstructor(document,'XPathEvaluator');
  }

  const namedWindowValue=createWindowNamedAccess(document);
  const isWindowAlias = key => key === 'window' || key === 'self' || key === 'globalThis' || key === 'parent' || key === 'top';
  const windowHandler = {
    __proto__:windowHandlerPrototype,
    get(t, k) {
      if (isWindowAlias(k)) return windowProxy;
      if (k in t) {materializeTextRealm(t,k);return t[k];}
      if (k in STATIC_BASE) return STATIC_BASE[k];
      if(k in lazy || k in SHARED_LAZY)return materializeLazy(t,k,lazy,touched);
      return namedWindowValue(k);
    },
    set(t, k, v) { materializeTextRealm(t,k); if (k === 'DocumentFragment' && fragmentOriginal) { windowDefine(t, k, {__proto__:null, enumerable:false}); fragmentOriginal = false; } if (!materializeStatic(t, k, deletedGlobals)) return false; return windowReflectSet(t, k, v); },
    has(t, k) {
      return k in t || k in STATIC_BASE || k in lazy || k in SHARED_LAZY ||
        isWindowAlias(k) || namedWindowValue(k)!==undefined;
    },
    // so vi.spyOn(window, 'scrollTo'/'open'/…) finds STATIC_BASE methods as own
    // props; spyOn then defineProperty's the spy onto base (target), shadowing it.
    getOwnPropertyDescriptor(t, k) {
      materializeTextRealm(t,k);
      const own = Object.getOwnPropertyDescriptor(t, k);
      if (own) return k === 'DocumentFragment' && fragmentOriginal ? {__proto__:null,...own,enumerable:false} : own;
      if (k in STATIC_BASE) return { configurable: true, enumerable: windowInterfaceGlobals[k] !== 1, writable: true, value: STATIC_BASE[k] };
      return undefined;
    },
    defineProperty(t, k, descriptor) {
      materializeTextRealm(t,k);
      if (k === 'DocumentFragment' && fragmentOriginal) { windowDefine(t, k, {__proto__:null, enumerable:false}); fragmentOriginal = false; }
      if (!materializeStatic(t, k, deletedGlobals)) return false;
      return windowReflectDefine(t, k, descriptor);
    },
    deleteProperty(t, k) {
      if (pendingTextRealm[k]) pendingTextRealm[k]=false;
      if (!windowReflectDelete(t, k)) return false;
      if (k === 'DocumentFragment') fragmentOriginal = false;
      if (windowHasOwn(STATIC_BASE, k) || windowHasOwn(lazy, k) || windowHasOwn(SHARED_LAZY, k)) {
        if (deletedGlobals === undefined) {
          deletedGlobals = new windowSet();
          const get = windowHandler.get, has = windowHandler.has, descriptor = windowHandler.getOwnPropertyDescriptor;
          windowHandler.get = (target, key) => (key in target || !isDeleted(key)) ? get(target, key) : undefined;
          windowHandler.has = (target, key) => (key in target || !isDeleted(key)) && has(target, key);
          windowHandler.getOwnPropertyDescriptor = (target, key) =>
            (windowReflectDescriptor(target, key) !== undefined || !isDeleted(key)) ? descriptor(target, key) : undefined;
        }
        eventWindowApply(windowSetAdd, deletedGlobals, [k]);
      }
      return true;
    },
  };
  const facade=new Proxy(base,windowHandler);
  windowProxy=ownedRequest?ownedRequest.target:facade;

  const installOwnedGlobals=prepareOwnedGlobals();
  function prepareOwnedGlobals() {
    let installOwnedGlobals=null;
    if(ownedRequest) {
      delete base.addEventListener;delete base.removeEventListener;delete base.dispatchEvent;
      const target=ownedRequest.target, originals=new Map();
      const prototype=windowGetPrototype(target), keys=windowReflectOwnKeys(target);
      for(let index=0;index<keys.length;index++)eventWindowApply(ownedMapSet,originals,[keys[index],ownedDescriptor(windowReflectDescriptor(target,keys[index]))]);
      let releaseEventRealm=null;
      let closed=false;
      ownedRequest.close=()=>{
        if(closed)return;closed=true;
        releaseEventRealm?.();unregisterWindowEventTarget(target,document);
        eventWindowApply(eventWindowDelete,eventWindows,[target]);
        uninstallErrorReporting(target);unregisterXPathWindow(document,target);
        cssWindowApply(cssWindowDelete,cssWindowBases,[document]);
        textRealm.setWindow(null);
        const failed=restoreOwnedWindow(target,document,originals,keys,prototype);
        if(failed)throw new OwnedWindowTypeError('Owned global Window cleanup failed');
      };
      installOwnedGlobals=()=>{
      const names=[...new Set(['window','self','parent','top','frames','Window',...observableGlobals,...windowReflectOwnKeys(base),...Object.keys(STATIC_BASE),...Object.keys(lazy),...Object.keys(SHARED_LAZY)])];
      for(const key of names){const descriptor=windowReflectDescriptor(target,key);if(descriptor&&!descriptor.configurable)throw new OwnedWindowTypeError('Owned global property is not configurable: '+key);}
      windowSetPrototype(target,Window.prototype);
      for(const key of names) {
        installOwnedWindowProperty(target,base,facade,key);
      }
      releaseEventRealm=ownEventRealmGlobal(target,document);
      };
    }

    return installOwnedGlobals;
  }

  eventWindowApply(eventWindowAdd, eventWindows, [windowProxy]);
  registerWindowEventTarget(windowProxy, document);
  registerEventTargetConformance(windowProxy,document);
  document.defaultView = windowProxy;
  textRealm.setWindow(windowProxy);
  registerXPathWindow(document,windowProxy);
  installErrorReporting(windowProxy, base);
  installBodyWindowEventHandlers(windowProxy,base,addWindowEventListener,removeWindowEventListener);
  if(observableScope)setEventTargetScopeWindow(observableScope,windowProxy);
  const observableGlobals=optionalWindowObservables(observable,windowProxy,base,observableScope);
  let visibilityStyleReader;
  installVisibilityStyleReader(document, element => {
    if (!visibilityStyleReader) visibilityStyleReader = lazy.getComputedStyle();
    return visibilityStyleReader(element);
  });
  cssWindowApply(cssWindowSet,cssWindowBases,[document,{base,window:windowProxy}]);
  installOwnedGlobals?.();


  return {
    window: windowProxy,
    // which lazy globals this test materialized (the "DOM surface used" report)
    touched: () => [...touched],
    // every global name this window can provide (for environment adapters)
    globalKeys: ['Window', ...observableGlobals, ...optionalWindowKeys(legacyDomError,'DOMError'), ...Object.keys(base), 'DocumentFragment', ...Object.keys(STATIC_BASE), ...Object.keys(lazy), ...Object.keys(SHARED_LAZY)],
    // Layer 5: drop materialized global slots, keep the class machinery warm.
    resetGlobals() {
      setWindowURLLocation(urlState, null);
      for (const k of touched) delete base[k];
      touched.clear();
    },
  };
}

// No static `node:` import — the runtime must load in a bare V8 isolate (no Node,
// no web-platform globals). Capture the HOST `performance` at module load, BEFORE
// turbo-dom installs its own `performance` global (else performanceNow → installed
// performance.now → performanceNow → ∞). Falls back to Date.now() in a bare V8.
const hostPerformance = globalThis.performance;
const performanceNow = typeof hostPerformance?.now === 'function'
  ? () => hostPerformance.now()
  : () => Date.now();

// Injectable clock. `window.performance.now()` and the rAF callback timestamp both
// read through now(), so a single setClock() drives both. Default (null) → real
// host clock, no behavior change for vitest/jest. The render tier installs a VIRTUAL
// clock that advances per drained frame so time-gated rAF loops terminate (see the
// synthetic-geometry/clock note in CLAUDE.md). Resolves performanceNow lazily, so it
// stays defined regardless of where setClock is called. (Date.now is the embedder's
// to override — turbo-dom never shadows it.)
let __clock = null;
// Chrome 158 coarsens performance.now() and every Event.timeStamp to 5 microseconds
// to prevent timing-attack sidechannels. Floor-coarsen to the same 200 Hz grid on
// every read so the clock stays monotonic and both web-observable surfaces (the
// perf.now reads + the Event constructor's captured timestamp) see the same
// resolution. Coarsening the raw source before either surface reads it preserves
// the inequality `before <= event.timeStamp <= after` that WPT's
// Event-timestamp-high-resolution + safe-resolution gates assert, and leaves the
// monotonic advance visible to rAF frame drivers (5 µs << 16 ms frame).
const EVENT_CLOCK_COARSENING_MS = 0.005;
function coarsen(t) {
  if (typeof t !== 'number' || !Number.isFinite(t)) return t;
  return Math.floor(t / EVENT_CLOCK_COARSENING_MS) * EVENT_CLOCK_COARSENING_MS;
}
function now() { return coarsen(__clock ? __clock() : performanceNow()); }
export function setClock(fn) { __clock = typeof fn === 'function' ? fn : null; setEventClock(__clock); }

// base64 without depending on the Node `Buffer` global — prefer the platform
// btoa/atob, then Buffer (Node), then a pure-JS fallback so a bare-isolate page
// that calls btoa/atob doesn't throw.
const B64 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';
// Capture the host btoa/atob/fetch ONCE at module load. installGlobals redefines
// globalThis.btoa/atob/fetch as getters that return these very wrappers, so a
// wrapper that re-read globalThis at call time would recurse into itself (#595).
// btoa/atob call the captured host directly (no test mocks them live). fetch is
// different: tests/embedders mock globalThis.fetch and expect window.fetch + XHR
// to delegate to it LIVE, so fetch resolves the global at call time and only
// falls back to the captured host when that global is our own wrapper — the
// installGlobals cycle, where globalThis.fetch getter returns turboFetch itself.
const hostBtoa = typeof globalThis.btoa === 'function' ? globalThis.btoa.bind(globalThis) : null;
const hostAtob = typeof globalThis.atob === 'function' ? globalThis.atob.bind(globalThis) : null;
const hostFetch = typeof globalThis.fetch === 'function' ? globalThis.fetch.bind(globalThis) : null;
// The live global fetch to use (a mock), or the captured host, or null. Never
// returns turboFetch itself, so invoking the result cannot recurse (#595).
function liveFetchOrHost() {
  const g = globalThis.fetch;
  return (typeof g === 'function' && g !== turboFetch) ? g : (hostFetch || null);
}
// Installed as window.fetch only when a host fetch exists, so liveFetchOrHost()
// always returns a function here (a mock, else the host).
function turboFetch(...args) { return liveFetchOrHost()(...args); }
const turboBtoa = hostBtoa
  ? (s) => hostBtoa(s)
  : typeof Buffer !== 'undefined'
    ? (s) => Buffer.from(String(s), 'binary').toString('base64')
    : (s) => {
        const str = String(s); let out = '';
        for (let i = 0; i < str.length;) {
          const c1 = str.charCodeAt(i++), c2 = str.charCodeAt(i++), c3 = str.charCodeAt(i++);
          const e1 = c1 >> 2, e2 = ((c1 & 3) << 4) | (c2 >> 4);
          let e3 = ((c2 & 15) << 2) | (c3 >> 6), e4 = c3 & 63;
          if (isNaN(c2)) { e3 = e4 = 64; } else if (isNaN(c3)) { e4 = 64; }
          out += B64[e1] + B64[e2] + (e3 === 64 ? '=' : B64[e3]) + (e4 === 64 ? '=' : B64[e4]);
        }
        return out;
      };
const turboAtob = hostAtob
  ? (s) => hostAtob(s)
  : typeof Buffer !== 'undefined'
    ? (s) => Buffer.from(String(s), 'base64').toString('binary')
    : (s) => {
        const str = String(s).replace(/[^A-Za-z0-9+/]/g, ''); let out = '';
        for (let i = 0; i < str.length;) {
          const e1 = B64.indexOf(str[i++]), e2 = B64.indexOf(str[i++]);
          const e3 = B64.indexOf(str[i++]), e4 = B64.indexOf(str[i++]);
          out += String.fromCharCode((e1 << 2) | (e2 >> 4));
          if (e3 !== -1 && e3 !== 64) out += String.fromCharCode(((e2 & 15) << 4) | (e3 >> 2));
          if (e4 !== -1 && e4 !== 64) out += String.fromCharCode(((e3 & 3) << 6) | e4);
        }
        return out;
      };

// Resolve the host base classes ONCE, with minimal fallbacks so turbo-dom loads &
// runs in a bare V8 lacking web-platform globals. Where the platform provides the
// real class (Node/browser) we extend it and keep full behavior; the fallbacks are
// only enough to not throw at load and to round-trip the few fields turbo-dom uses.
// Embedders wanting full URL parsing / Blob semantics should still polyfill the
// host globals — these are honest minimums, not a spec implementation.
const URLBase = typeof URL !== 'undefined' ? URL : class URL {
  constructor(url, base) { this.href = base ? `${base}${url}` : String(url); }
  toString() { return this.href; }
  get origin() { return ''; }
};
const BlobBase = typeof globalThis.Blob !== 'undefined' ? globalThis.Blob : class Blob {
  constructor(parts = [], opts = {}) { this.__parts = parts; this.type = opts.type || ''; this.size = 0; }
  async text() { return (this.__parts || []).join(''); }
  async arrayBuffer() { return new ArrayBuffer(0); }
  slice() { return new BlobBase(); }
};

let __objUrlSeq = 0;
function makeURL() {
  class TurboURL extends URLBase {}
  TurboURL.createObjectURL = () => `blob:turbo-dom/${++__objUrlSeq}`;
  TurboURL.revokeObjectURL = () => {};
  return TurboURL;
}
function makeFile() {
  return class File extends BlobBase {
    constructor(bits = [], name = 'file', opts = {}) { super(bits, opts); this.name = String(name); this.lastModified = opts.lastModified || 0; }
  };
}
// stateless — build the classes ONCE, not per createWindow() (per test file).
const TURBO_URL = makeURL();
const TURBO_FILE = makeFile();

// Minimal XMLHttpRequest backed by fetch — enough that libraries that construct
// one and issue a request don't crash. No-network setups still get a clean object.
function makeXHR(document, Target=EventTarget) {
  return class XMLHttpRequest extends Target {
    constructor() {
      super();
      if (document) registerEventTargetConformance(this, document);
      this.readyState = 0; this.status = 0; this.statusText = ''; this.response = ''; this.responseText = '';
      this.responseType = ''; this.timeout = 0; this.withCredentials = false;
      this.onreadystatechange = null; this.onload = null; this.onerror = null; this.onabort = null;
      this.__headers = {}; this.__method = 'GET'; this.__url = ''; this.__aborted = false;
    }
    open(method, url) { this.__method = method; this.__url = url; this.readyState = 1; this.__fire('readystatechange'); }
    setRequestHeader(k, v) { this.__headers[k] = v; }
    getResponseHeader() { return null; }
    getAllResponseHeaders() { return ''; }
    __fire(type) { this.dispatchEvent(new ProgressEvent(type)); }
    abort() { this.__aborted = true; this.readyState = 0; this.__fire('abort'); }
    send(body) {
      const doFetch = liveFetchOrHost();
      if (!doFetch) { this.readyState = 4; this.status = 0; this.__fire('error'); this.__fire('loadend'); return; }
      doFetch(this.__url, { method: this.__method, headers: this.__headers, body }).then(async (res) => {
        if (this.__aborted) return;
        this.status = res.status; this.statusText = res.statusText; this.responseText = await res.text(); this.response = this.responseText;
        this.readyState = 4; this.__fire('readystatechange'); this.__fire('load'); this.__fire('loadend');
      }).catch(() => { if (this.__aborted) return; this.readyState = 4; this.status = 0; this.__fire('error'); this.__fire('loadend'); });
    }
  };
}

// --------------------------------------------------------------- CSS.supports ----
// Honest `CSS.supports` (turbo-dom#612). "Supported" = the engine's own declaration
// grammar (the same `src/runtime/css-shorthand.mjs` machinery behind `el.style`, which the
// Rust browser-env uses for CSS.supports too — turbo-dom#322/#370) POSITIVELY validates the
// `prop: value` pair: a shorthand whose `expand()` accepts the value, or a longhand whose
// `longhandValue()` reports `valid: true`. `valid: null` is the grammar's pass-through case —
// an UNKNOWN property (`not-a-property`, `-webkit-touch-callout`) or a known property the
// engine models only as pass-through — and is treated as NOT supported, so unknown properties
// and (like jsdom) properties the engine doesn't validate return false rather than a blanket
// true. LIMITATION: a real CSS property the engine lacks a strict value grammar for (e.g.
// `cursor`) yields `valid: null` and so returns false here, even though a browser supports it;
// the engine has no complete property registry, and matching the issue's required results
// requires rejecting the pass-through case. Value errors ARE caught where a grammar exists
// (e.g. `display: not-a-value`, `color: bogus` → false).
const CSS_IDENT = /^-?[A-Za-z_][\w-]*$/;
function cssSupportsDeclaration(property, value) {
  const name = String(property).trim().toLowerCase();
  const val = String(value).trim();
  if (!val) return false;
  // A custom property accepts any non-empty value (CSS Variables; registered or not).
  if (name.startsWith('--')) return true;
  if (!CSS_IDENT.test(name)) return false;
  if (canonical(name) !== null) return expand(name, val) !== null; // shorthand
  return longhandValue(longhandAlias(name) ?? name, val).valid === true; // longhand
}

// Parse a `@supports` <supports-condition> into top-level tokens: balanced `( … )` groups,
// `and` / `or` / `not` keywords, and functional notation like `selector(…)` (unsupported).
const cssIsWs = (c) => c === ' ' || c === '\t' || c === '\n' || c === '\r' || c === '\f';
// The index just past the `)` that closes the paren opening at `start` (end of string if none).
function cssMatchParen(text, start) {
  let depth = 0;
  for (let j = start; j < text.length; j++) {
    if (text[j] === '(') depth++;
    else if (text[j] === ')' && --depth === 0) return j + 1;
  }
  return text.length;
}
// The index just past a bare word starting at `i` (stops at whitespace or a paren).
function cssScanWord(text, i) {
  let j = i;
  while (j < text.length && !cssIsWs(text[j]) && text[j] !== '(' && text[j] !== ')') j++;
  return j;
}
function cssTokenizeCondition(text) {
  const tokens = [];
  let i = 0;
  while (i < text.length) {
    if (cssIsWs(text[i])) { i++; continue; }
    if (text[i] === '(') { const end = cssMatchParen(text, i); tokens.push({ t: 'group', text: text.slice(i + 1, end - 1) }); i = end; continue; }
    const j = cssScanWord(text, i);
    const word = text.slice(i, j).toLowerCase();
    if (text[j] === '(') { tokens.push({ t: 'func', name: word }); i = cssMatchParen(text, j); } // selector(…) etc.
    else { tokens.push({ t: 'word', value: word }); i = j; }
  }
  return tokens;
}

// A group's inner text is a declaration (`prop: value`) unless it opens a nested condition.
function cssEvalGroup(inner) {
  const t = inner.trim();
  if (t[0] === '(' || /^not\s/i.test(t)) return cssEvalTokens(cssTokenizeCondition(t));
  const colon = t.indexOf(':');
  if (colon < 0) return false;
  return cssSupportsDeclaration(t.slice(0, colon), t.slice(colon + 1));
}

function cssEvalLeaf(tok) {
  if (tok.t === 'group') return cssEvalGroup(tok.text);
  return false; // selector(…)/font-tech(…)/etc are not implemented
}

// Combine a running result with the next leaf value under `op` ('and'/'or'; default 'and').
const cssApplyOp = (result, op, v) => (result === null ? v : op === 'or' ? (result || v) : (result && v));
function cssEvalTokens(tokens) {
  let result = null, op = 'and', negate = false;
  for (const tok of tokens) {
    if (tok.t === 'word') {
      if (tok.value === 'not') negate = true;
      else if (tok.value === 'and' || tok.value === 'or') op = tok.value;
      else return false; // stray junk keyword
      continue;
    }
    let v = cssEvalLeaf(tok);
    if (negate) { v = !v; negate = false; }
    result = cssApplyOp(result, op, v);
    op = 'and'; // adjacent leaves with no operator are combined leniently with `and`
  }
  return result === null ? false : result;
}

// The single-argument form: a <supports-condition>, or (jsdom-lenient, per the issue) a bare
// `prop: value` declaration with no wrapping parens.
function cssSupportsCondition(conditionText) {
  const text = String(conditionText).trim();
  if (!text) return false;
  if (text[0] !== '(' && !/^not\s/i.test(text)) {
    const colon = text.indexOf(':');
    return colon < 0 ? false : cssSupportsDeclaration(text.slice(0, colon), text.slice(colon + 1));
  }
  return cssEvalTokens(cssTokenizeCondition(text));
}

function cssSupports(a, b) {
  return arguments.length >= 2 ? cssSupportsDeclaration(a, b) : cssSupportsCondition(a);
}

// Stateless globals — identical for every window, so built ONCE at module load
// instead of per createWindow() (per test file). createWindow's Proxy falls back
// to this after its tiny per-env `base`. Nothing here captures document/url/window.
const STATIC_BASE = {
  NodeFilter, NodeIterator, TreeWalker, NodeList, HTMLCollection, NamedNodeMap, AbstractRange, NodeRange, StaticRange, OpaqueRange, DOMRect, DOMRectReadOnly, DOMRectList, ValidityState,
  // DOM + event constructors (cheap class refs)
  Node, Attr, Element, HTMLElement, CharacterData, Text, CDATASection, Comment, ProcessingInstruction, Document, HTMLDocument, XMLDocument, DOMImplementation, DocumentType, EventTarget,
  ShadowRoot,
  Event, ErrorEvent, CustomEvent,
  UIEvent, MouseEvent, PointerEvent, KeyboardEvent, InputEvent, FocusEvent, PopStateEvent,
  CompositionEvent, WheelEvent, Touch, TouchList, TouchEvent, DragEvent, ProgressEvent, ClipboardEvent,
  GamepadEvent,
  DataTransfer,
  // Tag aliases retain their namespace-specific base prototype.
  DOMTokenList, SVGElement, SVGAElement, MathMLElement,
  // SVG interface globals. Libs (and test setup mocks) do
  // `Object.defineProperty(SVGSVGElement.prototype, 'viewBox', …)` and
  // `el instanceof SVGSVGElement`; an undefined global is a hard ReferenceError.
  SVGSVGElement: tagClass('svg',SVGElement), SVGPathElement: tagClass('path',SVGElement),
  SVGGElement: tagClass('g',SVGElement), SVGCircleElement: tagClass('circle',SVGElement),
  SVGRectElement: tagClass('rect',SVGElement), SVGLineElement: tagClass('line',SVGElement),
  SVGEllipseElement: tagClass('ellipse',SVGElement), SVGPolygonElement: tagClass('polygon',SVGElement),
  SVGPolylineElement: tagClass('polyline',SVGElement), SVGTextElement: tagClass('text',SVGElement),
  SVGTSpanElement: tagClass('tspan',SVGElement), SVGUseElement: tagClass('use',SVGElement),
  SVGDefsElement: tagClass('defs',SVGElement), SVGImageElement: tagClass('image',SVGElement),
  SVGStopElement: tagClass('stop',SVGElement), SVGSymbolElement: tagClass('symbol',SVGElement),
  SVGMarkerElement: tagClass('marker',SVGElement), SVGClipPathElement: tagClass('clipPath',SVGElement),
  SVGMaskElement: tagClass('mask',SVGElement), SVGPatternElement: tagClass('pattern',SVGElement),
  SVGTitleElement: tagClass('title',SVGElement), SVGDescElement: tagClass('desc',SVGElement),
  SVGForeignObjectElement: tagClass('foreignObject',SVGElement),
  SVGGraphicsElement: Element, SVGGeometryElement: Element, SVGTextContentElement: Element,
  HTMLAnchorElement, HTMLInputElement,
  HTMLTextAreaElement, HTMLSelectElement,
  HTMLOptionElement: tagClass('option'), HTMLButtonElement: tagClass('button'),
  HTMLFormElement, HTMLImageElement: tagClass('img'),
  HTMLCanvasElement, HTMLTemplateElement, OffscreenCanvas, MediaStream, MediaStreamTrack, CanvasCaptureMediaStreamTrack,
  HTMLLabelElement, HTMLDivElement,
  HTMLSpanElement: tagClass('span'), HTMLParagraphElement: tagClass('p'),
  HTMLUListElement: tagClass('ul'), HTMLLIElement: tagClass('li'),
  HTMLBodyElement, HTMLIFrameElement,
  HTMLHeadingElement,
  // Previously-missing interfaces: undefined globals make `el instanceof HTMLXElement`
  // throw "Right-hand side of 'instanceof' is not an object" — worse than returning
  // false. RTL/React probe these constantly.
  HTMLTableElement, HTMLTableRowElement,
  HTMLTableCellElement, HTMLTableSectionElement,
  HTMLTableColElement: tagClass(/^(col|colgroup)$/), HTMLTableCaptionElement: tagClass('caption'),
  HTMLOListElement: tagClass('ol'), HTMLDListElement: tagClass('dl'),
  HTMLFieldSetElement: tagClass('fieldset'), HTMLLegendElement: tagClass('legend'),
  HTMLOptGroupElement: tagClass('optgroup'), HTMLDataListElement: tagClass('datalist'),
  HTMLOutputElement, HTMLProgressElement: tagClass('progress'),
  HTMLMeterElement: tagClass('meter'), HTMLDetailsElement: tagClass('details'),
  HTMLDialogElement: tagClass('dialog'), HTMLPreElement: tagClass('pre'),
  HTMLBRElement: tagClass('br'), HTMLHRElement: tagClass('hr'),
  HTMLQuoteElement: tagClass(/^(q|blockquote)$/), HTMLModElement: tagClass(/^(ins|del)$/),
  HTMLPictureElement: tagClass('picture'), HTMLSourceElement: tagClass('source'),
  HTMLTrackElement: tagClass('track'), HTMLVideoElement,
  HTMLAudioElement: tagClass('audio'), HTMLMediaElement: tagClass(/^(video|audio)$/),
  HTMLEmbedElement: tagClass('embed'), HTMLObjectElement: tagClass('object'),
  HTMLMapElement: tagClass('map'), HTMLAreaElement,
  HTMLScriptElement, HTMLStyleElement: tagClass('style'),
  HTMLLinkElement, HTMLMetaElement: tagClass('meta'),
  HTMLTitleElement: tagClass('title'), HTMLBaseElement: tagClass('base'),
  HTMLHeadElement: tagClass('head'), HTMLHtmlElement,
  HTMLDataElement: tagClass('data'), HTMLTimeElement: tagClass('time'),
  HTMLSlotElement: tagClass('slot'), HTMLMenuElement: tagClass('menu'),
  HTMLDocument,
  MutationObserver, MutationRecord, DOMParser, XMLSerializer, CSSStyleSheet,
  URL: TURBO_URL, URLSearchParams: typeof URLSearchParams !== 'undefined' ? URLSearchParams : undefined,
  Blob: BlobBase, File: TURBO_FILE,
  AbortController, AbortSignal, DOMException: globalThis.DOMException,
  TextEncoder: globalThis.TextEncoder, TextDecoder: globalThis.TextDecoder,
  fetch: hostFetch ? turboFetch : undefined,
  Headers: globalThis.Headers, Request: globalThis.Request, Response: globalThis.Response,
  FormData: TurboFormData, FormDataEvent, ReadableStream: globalThis.ReadableStream,
  crypto: globalThis.crypto, Crypto: globalThis.Crypto, SubtleCrypto: globalThis.SubtleCrypto,
  btoa: (s) => turboBtoa(String(s)),
  atob: (s) => turboAtob(String(s)),
  MessageChannel, MessagePort,
  BroadcastChannel: globalThis.BroadcastChannel, EventSource: globalThis.EventSource,
  requestIdleCallback: (cb) => hostSetTimeout(() => cb({ didTimeout: false, timeRemaining: () => 50 }), 0),
  cancelIdleCallback: (id) => hostClearTimeout(id),
  CSS: { supports: cssSupports, escape: (s) => String(s).replace(/[^a-zA-Z0-9_-]/g, (c) => '\\' + c) },
  Worker: class Worker { constructor() {} postMessage() {} terminate() {} addEventListener() {} removeEventListener() {} },
  // timers delegate to captured host fns (NOT bare names — installed bare names
  // would resolve back here → recursion)
  setTimeout: (...a) => hostSetTimeout(...a),
  clearTimeout: (...a) => hostClearTimeout(...a),
  setInterval: (...a) => hostSetInterval(...a),
  clearInterval: (...a) => hostClearInterval(...a),
  queueMicrotask: (...a) => hostQueueMicrotask(...a),
  structuredClone: canvasClone,
  scrollTo() {}, scroll() {}, scrollBy() {},
  open: () => null, close() {}, stop() {}, print() {}, focus() {}, blur() {},
  moveTo() {}, moveBy() {}, resizeTo() {}, resizeBy() {},
  alert() {}, confirm: () => false, prompt: () => null,
};

// Tag aliases keep their base prototype and tag checks in each scope.
const observableAliasTemplates=new WeakMap();
for(const key of windowReflectOwnKeys(STATIC_BASE)) {
  const Type=STATIC_BASE[key];
  if(typeof Type!=='function')continue;
  const base=[Element,HTMLElement,SVGElement].find(Base=>Type!==Base&&windowReflectDescriptor(Type,'prototype')?.value===Base.prototype);
  if(base)
    cssWindowApply(cssWindowSet,observableAliasTemplates,[Type,{base,name:Type.name,length:Type.length,check:windowReflectDescriptor(Type,Symbol.hasInstance)?.value}]);
}
