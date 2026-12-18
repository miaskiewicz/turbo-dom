import {documentUsesStandard} from './conformance.mjs';
// HTML custom elements for the JS runtime (miaskiewicz/turbo-dom#26 item 2): each element's
// custom element state (what `:defined` reads), the window's CustomElementRegistry, element
// upgrade / construction, and the lifecycle callbacks. Kept in lockstep with the Rust engine,
// whose tree records the same state (crates/turbo-dom/src/rtdom/custom_element_state.rs) and
// whose V8 binding upgrades like Chrome — both checked against the Chrome 156 control
// crates/turbo-dom-browser-env/src/custom_elements_defined_chrome156.json
// (test/custom-elements-chrome.test.mjs here).
//
// State. An element's state is fixed when it is created and changes only through upgrade
// or construction. Without either, it is the creation-time state: an HTML element whose
// local name is a valid custom element name, or that was created with an `is` value (the
// parser's `is` attribute, `createElement(name, {is})`, a clone of one), is "undefined";
// every other element is "uncustomized". A later `is` attribute edit never changes it.
// Explicit state and `is` values live in private maps only for elements that need them.
// An absent state means the creation-time state.
//
// Pay-for-what-you-use: the DOM's hooks (dom.mjs) run only once the document has a
// registry with a definition, held in private document state after `window.customElements`
// is first touched. Unarmed documents do not queue reactions.
//
// Reactions are queued per element and run when the outermost DOM call returns, element by
// element, like Chrome's [CEReactions] (see "reactions" below; miaskiewicz/turbo-dom#29 item
// 4): upgrades (constructor, then attributeChangedCallback for observed attributes and
// connectedCallback), disconnectedCallback on removal, adoptedCallback on adoption.
// Exceptions from constructors and callbacks are reported (`window.reportError`), never
// thrown into the DOM call, like Chrome; a throwing constructor leaves the element "failed".

export const UNDEFINED = 'undefined';
export const FAILED = 'failed';
export const UNCUSTOMIZED = 'uncustomized';
export const PRECUSTOMIZED = 'precustomized';
export const CUSTOM = 'custom';
import {isCssHostProxy} from './css-host-identity.mjs';
import {nativeCssTextRealmPrototype, customElementTreeAttribute, customElementTreeNewHtmlElement, customElementTreeLocalName, readPrivateElementAttributes, customElementTreeIsElement, customElementTreeIsFragment, customElementTreeChildren, customElementTreeShadow, customElementTreeNamespace, customElementTreeOwner, customElementTreeConnected, customElementTreeStateChanged, customElementTreeParsedIs} from './dom.mjs';
const cssPrototypeSet=new WeakSet(),cssPrototypeAdd=WeakSet.prototype.add,cssPrototypeHas=WeakSet.prototype.has;
const cssApply=Reflect.apply,cssPrototypeOf=Object.getPrototypeOf,cssDefine=Object.defineProperty,ceConstruct=Reflect.construct,ceSetPrototype=Object.setPrototypeOf;
const ceWeakMap=WeakMap;
const ceWeakGet=WeakMap.prototype.get,ceWeakSet=WeakMap.prototype.set,ceWeakDelete=WeakMap.prototype.delete;
const ceReactionQueues=new WeakMap(),ceDefinitions=new WeakMap(),ceRegistries=new WeakMap();
const ceExplicitStates=new WeakMap(),ceExplicitIsValues=new WeakMap();
const ceOwnDescriptor=Object.getOwnPropertyDescriptor, ceHasOwn=Object.hasOwn;
const ceRegistryGet=Function.prototype.call.bind(ceWeakGet), ceRegistrySet=Function.prototype.call.bind(ceWeakSet);
const ceArray=Array,ceArrayFrom=Array.from,ceString=String;
const ceStringIndexOf=String.prototype.indexOf,ceRegexExec=RegExp.prototype.exec;
const ceMap=Map, ceMapGet=Map.prototype.get,ceMapSet=Map.prototype.set,ceMapHas=Map.prototype.has,ceMapDelete=Map.prototype.delete;
const ceMapSize=ceOwnDescriptor(Map.prototype, "size").get;
export function documentCustomRegistry(doc) { return doc == null ? undefined : ceRegistryGet(ceRegistries, doc); }
export function setDocumentCustomRegistry(doc, registry) {
  ceRegistrySet(ceRegistries, doc, registry);
  // Preserve the old armed marker without exposing the private registry.
  const descriptor = ceOwnDescriptor(doc, "__ceRegistry");
  if (descriptor && ceHasOwn(descriptor, "value") && descriptor.writable) cssDefine(doc, "__ceRegistry", {__proto__:null, value: registry === undefined ? undefined : null});
}
const ceGet=(map,key)=>cssApply(ceWeakGet,map,[key]);
export function explicitCustomElementState(el) { return ceGet(ceExplicitStates, el); }
export function explicitCustomElementIs(el) { return ceGet(ceExplicitIsValues, el); }
const ceSet=(map,key,value)=>cssApply(ceWeakSet,map,[key,value]);
const ceList=()=>({__proto__:null,length:0});
const cePush=(list,value)=>{list[list.length++]=value;};
const cePop=(list)=>{const index=list.length-1, value=list[index]; delete list[index]; list.length=index; return value;};
const ceDefinition=el=>ceGet(ceDefinitions,el);
export function isNativeCssCustomPrototype(value){return cssApply(cssPrototypeHas,cssPrototypeSet,[value]);}
function recordCssPrototype(value){
  // CSS admission must not change custom-element registration on hosts lacking
  // a proxy identity capability. Never reflect an unproved prototype there.
  try{
    const values=[];let current=value;
    while(current!==null){const canonical=nativeCssTextRealmPrototype(current);if(canonical)current=canonical;else if(isCssHostProxy(current))return;cssDefine(values,values.length,{__proto__:null,value:current,enumerable:true,writable:true,configurable:true});current=cssPrototypeOf(current);}
    for(let index=0;index<values.length;index++)cssApply(cssPrototypeAdd,cssPrototypeSet,[values[index]]);
  }catch{}
}

const STATES = new Set([UNDEFINED, FAILED, UNCUSTOMIZED, PRECUSTOMIZED, CUSTOM]);
const ceStateSetHas = Set.prototype.has;

// Chrome's customElements.define accepts far more than the HTML spec's PotentialCustomElementName
// production. Empirically (Chrome 158): a name is valid iff it starts with ASCII [a-z], contains a
// '-', is not reserved, and contains no ASCII uppercase and none of the characters that can't
// appear in an HTML tag name — NUL, the HTML ASCII-whitespace set (tab/LF/FF/CR/space), '/', '>'.
// Every other character (all non-ASCII, other C0 controls, punctuation) is accepted. This matches
// Chrome, not the stricter spec grammar (lockstep with rtdom tree::is_custom_element_name).
const RESERVED = new Set(['annotation-xml', 'color-profile', 'font-face', 'font-face-src', 'font-face-uri',
  'font-face-format', 'font-face-name', 'missing-glyph']);
const CE_FORBIDDEN = /[\x00\t\n\f\r \/>A-Z]/;
export function isCustomName(name) {
  return !!cssApply(ceRegexExec,/^[a-z]/,[name]) && cssApply(ceStringIndexOf,name,['-'])!==-1 && !cssApply(ceRegexExec,CE_FORBIDDEN,[name]) && !cssApply(ceStateSetHas,RESERVED,[name]);
}

// A DOMException (or an Error named the same, in a host without DOMException) for a define() reject.
function ceError(msg, errName) {
  return typeof DOMException === 'function' ? new DOMException(msg, errName) : Object.assign(new Error(msg), { name: errName });
}

// Web IDL IsConstructor: a function with a [[Construct]] slot. An arrow / async / generator
// function (and any non-function) is NOT a constructor, though `typeof` is 'function'.
function isConstructor(v) {
  if (typeof v !== 'function') return false;
  try { ceConstruct(function () {}, [], v); return true; } catch { return false; }
}

// customElements.define()'s validation steps, in Chrome's order: a non-constructor (TypeError), an
// invalid custom element name (SyntaxError), a name already registered (NotSupportedError), then
// the SAME constructor reused under a second name (NotSupportedError, scanned per registry — the
// global `definitions` WeakMap spans every registry, so a ctor defined in another document must
// not trip this).
function validateDefine(reg, name, ctor) {
  if (!isConstructor(ctor)) throw new TypeError("Failed to execute 'define' on 'CustomElementRegistry': constructor argument is not a constructor");
  if (!isCustomName(name)) throw ceError(`Failed to execute 'define' on 'CustomElementRegistry': "${name}" is not a valid custom element name`, 'SyntaxError');
  if (cssApply(ceMapHas, reg.defs, [name])) throw ceError(`Failed to execute 'define' on 'CustomElementRegistry': the name "${name}" has already been used with this registry`, 'NotSupportedError');
  for (let i=0;i<reg.defList.length;i++)
    if (reg.defList[i].ctor === ctor) throw ceError("Failed to execute 'define' on 'CustomElementRegistry': this constructor has already been used with this registry", 'NotSupportedError');
  // Later in Chrome's algorithm: the constructor's prototype must be an object (a bound function,
  // which is a constructor but has no own prototype, fails here).
  const proto = ctor.prototype;
  if (typeof proto !== 'object' || proto === null) throw new TypeError("Failed to execute 'define' on 'CustomElementRegistry': constructor prototype is not an object");
}

// The `is` value the parser saw (the immutable buffer's attribute, whatever later edits did).
function parsedIs(el) {
  return customElementTreeParsedIs(el);
}

// Keep the parser's `is` value when the element loses its buffer link (adoption).
export function freezeParsedIs(el) {
  const is = parsedIs(el);
  if (is === null) return;
  ceSet(ceExplicitIsValues, el, is);
  if (explicitCustomElementState(el) === undefined) ceSet(ceExplicitStates, el, UNDEFINED);
}

// A fragment-parsed (innerHTML) element: its `is` attribute is its `is` value.
export function parsedIsAttribute(el) {
  const attrs = readPrivateElementAttributes(el);
  for (let i = 0; i < attrs.length; i++) {
    if (attrs[i].name === 'is' && attrs[i].prefix === '') { ceSet(ceExplicitIsValues, el, attrs[i].value); ceSet(ceExplicitStates, el, UNDEFINED); return; }
  }
}

// The element's `is` value (HTML: read once, at creation).
export function isValue(el) {
  const is = explicitCustomElementIs(el);
  return is !== undefined ? is : parsedIs(el);
}

// The element's custom element state: the recorded one, else the creation-time state.
export function customElementState(el) {
  if (!customElementTreeIsElement(el) || customElementTreeNamespace(el) !== '') return UNCUSTOMIZED;
  const state = explicitCustomElementState(el);
  if (state !== undefined) return state;
  const name = customElementTreeLocalName(el);
  return (cssApply(ceStringIndexOf,name,['-']) !== -1 && isCustomName(name)) || parsedIs(el) !== null ? UNDEFINED : UNCUSTOMIZED;
}

// :defined — uncustomized or custom.
export function isDefinedElement(el) {
  const state = customElementState(el);
  return isDefinedCustomElementState(state);
}

// Shared enum interpretation; primitive selector facts do not evaluate :defined.
export function isDefinedCustomElementState(state) {
  return state === UNCUSTOMIZED || state === CUSTOM;
}
export function isKnownCustomElementState(state) {
  return cssApply(ceStateSetHas, STATES, [state]);
}

// Record an element's state (an embedder's upgrade report, or this module's own). Returns
// whether the state changed; a change bumps the DOM version so cached queries and
// computed styles see it. Non-elements and non-HTML elements are ignored.
export function setCustomElementState(el, state) {
  if (!cssApply(ceStateSetHas, STATES, [state])) throw new TypeError(`unknown custom element state: ${state}`);
  if (!customElementTreeIsElement(el) || customElementTreeNamespace(el) !== '') return false;
  const before = customElementState(el);
  ceSet(ceExplicitStates, el, state);
  if (state !== CUSTOM) cssApply(ceWeakDelete, ceDefinitions, [el]);
  if (before === state) return false;
  customElementTreeStateChanged(el);
  return true;
}

// The state a copy (clone / import) starts in: "undefined" when the source is a custom
// element or was created with an `is` value, else uncustomized; the `is` value travels.
export function copyCustomElementState(source, copy) {
  const is = isValue(source);
  if (is !== null) ceSet(ceExplicitIsValues, copy, is);
  if (customElementState(source) !== UNCUSTOMIZED) ceSet(ceExplicitStates, copy, UNDEFINED);
}

// ---------------------------------------------------------------- registry ----

const definitions = new WeakMap(), activeConstructorDefinitions = new ceWeakMap(); // constructor -> definition (its registry's)
const ALREADY_CONSTRUCTED = {};

function report(doc, error) {
  try {
    const win = doc && doc.defaultView;
    const reportError = win && win.reportError;
    if (typeof reportError === 'function') cssApply(reportError, win, [error]);
  } catch { /* Reporting cannot interrupt the reaction queue. */ }
}

// The live registry state of a document, when it has at least one definition.
function active(doc) {
  const reg = doc && documentCustomRegistry(doc);
  return reg !== undefined && reg !== null && cssApply(ceMapSize, reg.defs, []) !== 0 ? reg : null;
}

function lookup(reg, localName, is) {
  const autonomous = cssApply(ceMapGet, reg.defs, [localName]);
  if (autonomous !== undefined && autonomous.localName === localName) return autonomous;
  if (is === null) return null;
  const customized = cssApply(ceMapGet, reg.defs, [is]);
  return customized !== undefined && customized.localName === localName ? customized : null;
}

function definitionOf(el) {
  if (customElementState(el) !== UNDEFINED) return null;
  const reg = active(customElementTreeOwner(el));
  return reg && lookup(reg, el.localName, isValue(el));
}

// ------------------------------------------------------------- reactions ----
// HTML [CEReactions]: upgrades and lifecycle callbacks are queued on the element's own
// reaction queue (private to this module) and the element on the open scope's element queue;
// the outermost DOM call of the current script level runs them when it returns, element by
// element (each element's whole queue, then the next element). dom.mjs opens a scope
// (`withReactions`) around the DOM calls that can queue reactions, only when a document
// involved has custom element hooks armed. Constructors and
// callbacks run with no scope open (`reactionDepth === 0`), so a DOM call they make opens
// its own scope and runs its reactions before returning to them. A reaction queued with no
// scope open (a single-step DOM call such as setAttribute) runs right away — the same
// moment as "when the call returns".

export let reactionDepth = 0;
let elementQueue = null;

// Run `fn.apply(self, args)` as one [CEReactions] scope.
export function withReactions(fn, self, args) {
  if (reactionDepth++ === 0) elementQueue = ceList();
  try {
    return cssApply(fn, self, args);
  } finally {
    if (--reactionDepth === 0) {
      const queue = elementQueue;
      elementQueue = null;
      for (let i = 0; i < queue.length; i++) drain(queue[i]);
    }
  }
}

// Invoke the element's queued reactions in order (later ones queued meanwhile included).
function reactionQueue(el) {
  let queue = ceGet(ceReactionQueues, el);
  if (!queue) { queue = ceList(); queue.head = 0; ceSet(ceReactionQueues, el, queue); }
  return queue;
}
function drain(el) {
  const reactions = reactionQueue(el);
  while (reactions.head < reactions.length) {
    const index = reactions.head++, reaction = reactions[index];
    delete reactions[index];
    if (reaction.fn === undefined) upgrade(el, reaction.def);
    else try { cssApply(reaction.fn, el, reaction.args); } catch (error) { report(reaction.def.registry.document, error); }
  }
  reactions.head = reactions.length = 0;
}

function enqueue(el, reaction) {
  cePush(reactionQueue(el), reaction);
  if (elementQueue !== null) cePush(elementQueue, el);
  else drain(el);
}

// HTML "enqueue a custom element callback reaction" (a no-op without that callback).
function enqueueCallback(el, def, name, args) {
  const fn = def[name];
  if (fn !== undefined) enqueue(el, { def, fn, args });
}

// HTML "enqueue a custom element upgrade reaction".
function enqueueUpgrade(el, def) {
  enqueue(el, { def, fn: undefined, args: undefined });
}

// A callback queued while the element's own reactions are running (upgrade's initial
// attributeChanged / connected): picked up by the running drain, no element queue entry.
function enqueueOwn(el, def, name, args) {
  const fn = def[name];
  if (fn !== undefined) cePush(reactionQueue(el), { def, fn, args });
}

function runConstruct(el, def) {
  const previous=ceGet(activeConstructorDefinitions,def.ctor);
  ceSet(activeConstructorDefinitions,def.ctor,def);
  cePush(def.stack, el);
  let result, error, threw = false;
  try { result = ceConstruct(def.ctor, []); } catch (e) { threw = true; error = e; }
  finally {
    cePop(def.stack);
    if(previous===undefined)cssApply(ceWeakDelete,activeConstructorDefinitions,[def.ctor]);else ceSet(activeConstructorDefinitions,def.ctor,previous);
  }
  if (!threw && result !== el) {
    threw = true;
    error = new TypeError('Custom element constructors must call super() first and must not return a different object');
  }
  return threw ? { error } : null;
}

function enqueueInitialReactions(el, def) {
  if (def.attributeChangedCallback !== undefined) {
    for (let i=0;i<def.observed.length;i++) {
      const name=def.observed[i], value = customElementTreeAttribute(el,name);
      if (value !== null) enqueueOwn(el, def, 'attributeChangedCallback', [name, null, value, null]);
    }
  }
  if (customElementTreeConnected(el)) enqueueOwn(el, def, 'connectedCallback', []);
}

function upgrade(el, def) {
  if (customElementState(el) !== UNDEFINED) return;
  setCustomElementState(el, PRECUSTOMIZED);
  const fail = runConstruct(el, def);
  if (fail) { setCustomElementState(el, FAILED); report(customElementTreeOwner(el), fail.error); return; }
  ceSet(ceDefinitions, el, def);
  setCustomElementState(el, CUSTOM);
  enqueueInitialReactions(el, def);
}

// HTML "try to upgrade an element": queue an upgrade when its definition exists.
function tryUpgrade(el) {
  const def = definitionOf(el);
  if (def) enqueueUpgrade(el, def);
}

// Shadow-including inclusive descendants in shadow-including tree order (elements only).
function eachElement(root, visit, element = customElementTreeIsElement(root)) {
  if (element) {
    visit(root);
    const shadow = customElementTreeShadow(root);
    if (shadow) eachElement(shadow, visit, false);
  }
  const kids = customElementTreeChildren(root);
  for (let i = 0; i < kids.length; i++) {
    const child = kids[i], isElement = customElementTreeIsElement(child);
    if (isElement || customElementTreeIsFragment(child)) eachElement(child, visit, isElement);
  }
}

// The HTML element constructors (HTMLElement and the tag interfaces): `new C()` for a
// defined C makes a new custom element; during an upgrade it returns the element being
// upgraded. Returns null for a constructor that is not defined (the caller's fallback).
export function customElementConstructorUsesStandard(target,document,decision) {
  const active=ceGet(activeConstructorDefinitions,target);
  return documentUsesStandard(active?.registry.document ?? document,decision);
}
function constructorDefinition(newTarget,expectedDocument) {
  const registry=expectedDocument===undefined?undefined:documentCustomRegistry(expectedDocument);
  const useActive=expectedDocument!==undefined && customElementConstructorUsesStandard(newTarget,expectedDocument,'htmlconstructor-active-registry'); // DOM-DEVIATION:htmlconstructor-active-registry: Chrome158 selects the constructor realm registry even during a foreign upgrade.
  const def = expectedDocument===undefined ? ceGet(definitions,newTarget) : (useActive ? ceGet(activeConstructorDefinitions,newTarget) : undefined) ?? (registry && ceGet(registry.constructors,newTarget));
  return def;
}
export function constructCustomElement(newTarget,expectedLocalName,expectedDocument) {
  const def=constructorDefinition(newTarget,expectedDocument);
  if (def === undefined || documentCustomRegistry(def.registry.document) !== def.registry) return null;
  if(expectedLocalName!==undefined && def.localName!==expectedLocalName)throw new TypeError('Illegal constructor');
  const proto = newTarget.prototype;
  const stack = def.stack;
  if (stack.length === 0) {
    const el = expectedLocalName===undefined ? def.registry.document.__newHtmlElement(def.localName) : customElementTreeNewHtmlElement(def.registry.document,def.localName);
    if (def.localName !== def.name) ceSet(ceExplicitIsValues, el, def.name);
    ceSetPrototype(el, proto);
    ceSet(ceDefinitions, el, def);
    ceSet(ceExplicitStates, el, CUSTOM);
    return el;
  }
  const el = stack[stack.length - 1];
  if (el === ALREADY_CONSTRUCTED) throw new TypeError("Failed to construct 'HTMLElement': This instance is already constructed");
  ceSetPrototype(el, proto);
  stack[stack.length - 1] = ALREADY_CONSTRUCTED;
  return el;
}

// Is the constructor result `el` a fresh <localName> of `doc` (no parent, children or
// attributes)?
function isFreshElement(el, doc, localName) {
  return !(!el || el.nodeType !== 1 || el.localName !== localName || el.ownerDocument !== doc || el.parentNode
    || el.__children().length !== 0 || (readPrivateElementAttributes(el).length !== 0));
}

// HTML "create an element" for an HTML element of `doc` (createElement, cloneNode):
// `synchronous` runs an autonomous definition's constructor directly (createElement),
// else the element is created "undefined" and upgraded (clones).
export function createCustomElement(doc, localName, is, synchronous) {
  const reg = active(doc);
  const def = reg && lookup(reg, localName, is);
  if (def && def.localName === def.name && synchronous) {
    try {
      const el = ceConstruct(def.ctor, []);
      if (!isFreshElement(el, doc, localName)) {
        throw new TypeError(`Failed to execute 'createElement' on 'Document': The result must be a fresh <${localName}> element`);
      }
      return el;
    } catch (error) {
      report(doc, error);
      const el = doc.__newHtmlElement(localName);
      ceSet(ceExplicitStates, el, FAILED);
      return el;
    }
  }
  const el = doc.__newHtmlElement(localName);
  if (is !== null) { ceSet(ceExplicitIsValues, el, is); ceSet(ceExplicitStates, el, UNDEFINED); }
  // a customized built-in upgrades synchronously; a fresh element queues no reactions
  if (def) upgrade(el, def);
  return el;
}

// ------------------------------------------------------------- DOM hooks ----
// Called by dom.mjs only when the document has its hooks armed.
// They queue reactions; the enclosing withReactions scope runs them.

// A clone (or import) of `source`: copy the state, queue an upgrade when a definition exists.
export function clonedElement(source, copy) {
  copyCustomElementState(source, copy);
  if (active(customElementTreeOwner(copy))) tryUpgrade(copy);
}

// `node` was inserted: connectedCallback for custom elements (in any document — one adopted
// into a document without a registry stays custom), try to upgrade the others.
export function insertedNode(node) {
  if (!customElementTreeConnected(node)) return;
  const upgrades = active(customElementTreeOwner(node)) !== null;
  eachElement(node, (el) => {
    if (explicitCustomElementState(el) === CUSTOM) { const def = ceDefinition(el); if (def) enqueueCallback(el, def, 'connectedCallback', []); }
    else if (upgrades) tryUpgrade(el);
  });
}

// Elements created by an HTML fragment parse (innerHTML, insertAdjacentHTML): upgrades
// queued at creation when their definition exists, connected or not (Chrome creates them
// in the context element's document) — before the old children are removed.
export function parsedFragment(nodes) {
  if (nodes.length === 0 || !active(nodes[0].ownerDocument)) return;
  for (const node of nodes) eachElement(node, tryUpgrade);
}

// The caller walks trusted shadow-including tree state and invokes this once per element.
export function queueMovedCustomElement(el) {
  const def = ceDefinition(el);
  if (!def) return;
  if (def.connectedMoveCallback) enqueueCallback(el, def, 'connectedMoveCallback', []);
  else {
    enqueueCallback(el, def, 'disconnectedCallback', []);
    enqueueCallback(el, def, 'connectedCallback', []);
  }
}

// `node` was removed from a connected tree: disconnectedCallback for custom elements.
export function removedNode(node) {
  eachElement(node, (el) => { if (explicitCustomElementState(el) === CUSTOM) { const def = ceDefinition(el); if (def) enqueueCallback(el, def, 'disconnectedCallback', []); } });
}

// An attribute of `el` changed (`oldValue` null when it was added).
function observesAttribute(def,name) { for(let i=0;i<def.observed.length;i++) if(def.observed[i]===name) return true; return false; }
export function attributeChanged(el, name, oldValue, namespace = null) {
  const def = explicitCustomElementState(el) === CUSTOM ? ceDefinition(el) : undefined;
  if (def === undefined || def.attributeChangedCallback === undefined || !observesAttribute(def,name)) return;
  enqueueCallback(el, def, 'attributeChangedCallback', [name, oldValue, customElementTreeAttribute(el,name,namespace), namespace]);
}

// `node` was adopted from `oldDocument`: adoptedCallback for custom elements.
export function adoptedNode(node, oldDocument, newDocument) {
  eachElement(node, (el) => {
    if (explicitCustomElementState(el) === CUSTOM) { const def = ceDefinition(el); if (def) enqueueCallback(el, def, 'adoptedCallback', [oldDocument, newDocument]); }
  });
}

// --------------------------------------------------- CustomElementRegistry ----

function buildDefinition(reg, name, localName, ctor) {
  const proto = ctor.prototype;
  recordCssPrototype(proto);
  const def = { __proto__: null, registry: reg, name, localName, ctor, stack: ceList(), observed: [] };
  for (const key of ['connectedCallback', 'disconnectedCallback', 'connectedMoveCallback', 'adoptedCallback', 'attributeChangedCallback']) {
    const fn = proto[key];
    if (key === 'connectedMoveCallback' && fn !== undefined && typeof fn !== 'function') throw new TypeError('connectedMoveCallback must be callable');
    def[key] = typeof fn === 'function' ? fn : undefined;
  }
  if (def.attributeChangedCallback !== undefined) {
    const observed = ctor.observedAttributes;
    if (observed != null) def.observed = cssApply(ceArrayFrom,ceArray,[observed,ceString]);
  }
  return def;
}

function upgradeExistingCandidates(document, reg, localName, def) {
  if (document && documentCustomRegistry(document) === reg) withReactions(eachElement, null, [document, (el) => {
    if (el.localName === localName && customElementState(el) === UNDEFINED && lookup(reg, localName, isValue(el)) === def) enqueueUpgrade(el, def);
  }]);
}

// The window's registry over `document`: define / get / getName / whenDefined / upgrade.
export function makeCustomElements(document) {
  const reg = { __proto__:null, document, defs: new ceMap(), defList: ceList(), constructors:new ceWeakMap() };
  const waiters = new ceMap();
  if (document) setDocumentCustomRegistry(document, reg);
  return {
    define(name, ctor, options) {
      name = String(name);
      validateDefine(reg, name, ctor);
      const localName = options && options.extends != null ? String(options.extends) : name;
      const def = buildDefinition(reg, name, localName, ctor);
      cssApply(ceMapSet, reg.defs, [name, def]);
      cePush(reg.defList, def);
      ceSet(definitions, ctor, def);
      ceSet(reg.constructors,ctor,def);
      upgradeExistingCandidates(document, reg, localName, def);
      const w = cssApply(ceMapGet, waiters, [name]);
      if (w) { for (let i=0;i<w.length;i++) w[i](ctor); cssApply(ceMapDelete, waiters, [name]); }
    },
    get(name) { const def = cssApply(ceMapGet, reg.defs, [String(name)]); return def ? def.ctor : undefined; },
    getName(ctor) { for (let i=0;i<reg.defList.length;i++) if (reg.defList[i].ctor === ctor) return reg.defList[i].name; return null; },
    whenDefined(name) {
      name = String(name);
      const def = cssApply(ceMapGet, reg.defs, [name]);
      if (def) return Promise.resolve(def.ctor);
      return new Promise((resolve) => { const a = cssApply(ceMapGet, waiters, [name]) || ceList(); cePush(a, resolve); cssApply(ceMapSet, waiters, [name, a]); });
    },
    upgrade(root) {
      if (!root || typeof root.__children !== 'function') return;
      withReactions(eachElement, null, [root, (el) => {
        const def = el.ownerDocument && documentCustomRegistry(el.ownerDocument) === reg && customElementState(el) === UNDEFINED
          ? lookup(reg, el.localName, isValue(el)) : null;
        if (def) enqueueUpgrade(el, def);
      }]);
    },
  };
}
