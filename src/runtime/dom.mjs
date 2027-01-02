import {changeCapture,hasCapture,resetTouchDevice} from './touch-device.mjs';
import {exposeInterface} from './webidl-descriptors.mjs';
import {documentExecutionInserted,documentExecutionParsed,documentExecutionCloned,documentExecutionAttribute} from './document-execution-host.mjs';
import {readHostedFrame} from './frame-host.mjs';
import {installXPathReaders,evaluateXPath,createXPathExpression,xpathError} from './xpath.mjs';
import {documentConformance,documentUsesStandard,copyDocumentConformance} from './conformance.mjs';
import {matchAttributeValue} from './attribute-match-value.mjs';
// Layer 2 — lazy node inflation + copy-on-write tree + live collections + identity.
//
// The native parser hands us an immutable nested "buffer" (plain JS objects).
// DOM node handles inflate from it lazily: a node's children aren't built until
// something reads them. First access memoizes the handle (=== identity preserved).
// Mutation promotes the affected node to fully-owned (COW). Reads are transparent
// across the boundary — a buffer-backed read and an owned read are indistinguishable.

import { documentURL, documentBaseURL, reflectedURL, installHyperlinkComponents, refreshDocumentBase, cloneXmlDocumentBase, initializeDocumentBase, documentBaseTreeChanged, removedDocumentBaseChildren, documentBaseAttributeChanged, prepareDocumentBaseMutation, prepareDocumentBaseAttribute, unresolvedDocumentBaseURL, anyPendingDocumentBaseURL, installDocumentBaseIntrinsics } from './url-reflection.mjs';
import { registerOpaqueValueRange, opaqueValueRangeControl, opaqueValueRangeStart, opaqueValueRangeEnd, disconnectOpaqueValueRange, disconnectOpaqueValueRanges, hasActiveOpaqueRanges, forEachOpaqueControl, replaceOpaqueValueRanges, opaqueValueOffsets, opaqueInputType, opaqueInputTypeSupported } from './opaque-range.mjs';
import { formValueString, formTextareaValue } from './form-intrinsics.mjs';
import { sanitizeControlValue } from './form-control-value.mjs';
import { validity, willValidate, setCustomValidity, validationMessage, checkValidity, optionValue as formOptionValue, installFormValidationInternals } from './form-validity.mjs';
import { orderPiAttributes } from './pi-order.mjs';
import {installBodyWindowEvents} from './body-window-events.mjs';
import { DOMRect, emptyDOMRectList } from './dom-rect.mjs';
import { checkElementVisibility } from './check-visibility.mjs';
import { getParser, getExactUnitParser, parseBufferForRuntime } from './parser.mjs';
import { parserDecoderSafe } from './parser-origin.mjs';
import { installCssTrackingArm, noteCssMutation, noteCssStateChange, ensureCssState } from './css-invalidation.mjs';
import {
  isScopedEventTargetConstructor, EventTarget, Event, CustomEvent, installEventNodeBrand, dispatchTrustedEvent, markEventUninitialized,
  UIEvent, MouseEvent, KeyboardEvent, FocusEvent,
} from './events.mjs';
import { staticNodeList, liveNodeList, liveHTMLCollection, liveNamedNodeMap, installCollectionAccessors, nativeTokenListHost } from './collections.mjs';
import {createNativeTokenList} from './native-tokenlist.mjs';
import { disabledState, matchesSelector, querySelector as qsel, querySelectorAll as qselAll } from './selectors.mjs';
import { serializeInner, serializeOuter } from './html-serialize.mjs';
import { CSSStyleSheet, createObservedCssSheet, styleSheetList } from './cssom.mjs';
import { COLOR_PROPS, canonicalizeColor } from './color.mjs';
import { blockText, canonical, declarations, expand, longhandAlias, longhands, longhandValue, shorthandValue } from './css-shorthand.mjs';
import { SVGAnimatedString, SVGAnimatedLength, SVGAnimatedRect, SVG_LENGTH_ATTRS } from './svg.mjs';

const EVENT_CTORS = { __proto__: null, CustomEvent, MouseEvent, MouseEvents: MouseEvent, KeyboardEvent, KeyEvents: KeyboardEvent, UIEvent, UIEvents: UIEvent, FocusEvent };
const hyperlinkActivationHosts = new WeakMap();
export function setHyperlinkActivationHost(document, handler) {
  if (!isRuntimeDocument(document) || handler !== null && typeof handler !== 'function') throw new TypeError('Expected Document and navigation host');
  if (handler === null) hyperlinkActivationHosts.delete(document); else hyperlinkActivationHosts.set(document, handler);
}

let activeSelectorRealm=null;
const selectorApply=Reflect.apply,selectorConstruct=Reflect.construct,selectorTypeErrorConstructor=TypeError,selectorProxy=Proxy;
const selectorWeakGet=WeakMap.prototype.get,selectorWeakSet=WeakMap.prototype.set;
const selectorOperationSources=new WeakMap();
const selectorOperationNames=['matches','webkitMatchesSelector','closest','querySelector','querySelectorAll'];
function selectorTypeError(message){return selectorConstruct(activeSelectorRealm?.typeErrorConstructor??selectorTypeErrorConstructor,[message]);}
function scopedSelectorOperation(method,realm){
  const original=selectorApply(selectorWeakGet,selectorOperationSources,[method])??method;
  const wrapped=new selectorProxy(original,{apply(target,receiver,args){
    const prior=activeSelectorRealm;activeSelectorRealm=realm;
    try{return selectorApply(target,receiver,args);}finally{activeSelectorRealm=prior;}
  }});
  selectorApply(selectorWeakSet,selectorOperationSources,[wrapped,original]);return wrapped;
}
function selectorRealmTemplate(Type,template,realm){
  if(!template)return template;
  let descriptors=null;
  for(let i=0;i<selectorOperationNames.length;i++){
    const name=selectorOperationNames[i],field=template.descriptors[name];
    if(typeof field?.value!=='function')continue;
    if(!descriptors)descriptors={__proto__:null,...template.descriptors};
    descriptors[name]={__proto__:null,...field,value:scopedSelectorOperation(field.value,realm)};
  }
  return descriptors?{__proto__:null,...template,descriptors}:template;
}
// Per-node query-result cache keyed by (selector, document version). querySelectorAll
// returns a STATIC list per spec, so caching is safe until the next mutation bumps
// Document.__version (which invalidates every cached query). Big win for the repeated
// identical queries RTL/findBy/waitFor run against an unchanged tree.
//
// Some pseudo-state (`:checked`, `:focus`) changes via the checked/selected/focus
// setters and .click(), which advance the private CSS-state checkpoint WITHOUT
// bumping Document.__version. So for a state-dependent selector the cache key also
// folds that checkpoint token (exactly as getComputedStyle keys its memo), while a
// plain selector pays nothing: selNeedsCssState() is a memoized string scan and the
// token is null, so the key is byte-for-byte the old (selector, version) key. The
// per-element matcher is untouched — no classList/closure/regex added to the hot path.
const __stateSelCache = new Map();
function selNeedsCssState(sel) {
  let r = __stateSelCache.get(sel);
  if (r === undefined) {
    const s = sel.toLowerCase();
    r = s.includes(':checked') || s.includes(':focus') || s.includes(':valid') || s.includes(':invalid');
    if (__stateSelCache.size > 2000) __stateSelCache.clear();
    __stateSelCache.set(sel, r);
  }
  return r;
}
// The current CSS-state checkpoint token for a state-dependent selector, else null.
// Arms document tracking (so later state writes advance the checkpoint) and returns
// a stable token identity until the next state change — repeated state queries on an
// unchanged tree still cache.
function cssStateKey(doc, sel) {
  if (!doc || !selNeedsCssState(sel)) return null;
  return ensureCssState(doc);
}
const queryDocumentKeys=new WeakMap(),queryDocGet=WeakMap.prototype.get,queryDocSet=WeakMap.prototype.set;
function queryDocumentKey(doc){let key=cssOriginApply(queryDocGet,queryDocumentKeys,[doc]);if(!key){key={};cssOriginApply(queryDocSet,queryDocumentKeys,[doc,key]);}return key;}
function queryCacheMatches(entry, documentKey, version, state, url) {
  return entry !== undefined && entry.d === documentKey && entry.v === version && entry.s === state && entry.u === url;
}
function cachedQSA(node, sel) {
  const doc = privateOwner(node)||node, documentKey=queryDocumentKey(doc);
  const v = isRuntimeDocument(doc)?privateVersion(doc):0;
  const st = cssStateKey(doc, sel);
  const targetURL=sel.toLowerCase().includes(':target')&&isRuntimeDocument(doc)?documentURL(doc):null;
  let cache = node.__qaCache;
  if (cache) { const c = cache.get(sel); if (queryCacheMatches(c, documentKey, v, st, targetURL)) return staticNodeList(c.r); }
  else cache = node.__qaCache = new Map();
  if (cache.size > 512) cache.clear();
  const r = qselAll(node, sel);
  cache.set(sel, { d:documentKey, v, r, s: st, u:targetURL });
  return staticNodeList(r);
}
// memoize the className → class-list split (pure; the regex split showed up per
// getElementsByClassName call in profiles)
const __classSplit = new Map();
const classApply = Reflect.apply, classMapGet = Map.prototype.get, classMapSet = Map.prototype.set, classMapClear = Map.prototype.clear;
const classMapSize = Object.getOwnPropertyDescriptor(Map.prototype, 'size').get;
const classCodeAt = String.prototype.charCodeAt, classSlice = String.prototype.slice, classIndexOf = String.prototype.indexOf;
function classSpace(code) { return code === 9 || code === 10 || code === 12 || code === 13 || code === 32; }
function splitClasses(cls) {
  let tokens = classApply(classMapGet, __classSplit, [cls]);
  if (tokens !== undefined) return tokens;
  tokens = {__proto__: null, length: 0};
  let i = 0;
  while (i < cls.length) {
    while (i < cls.length && classSpace(classApply(classCodeAt, cls, [i]))) i++;
    const start = i;
    while (i < cls.length && !classSpace(classApply(classCodeAt, cls, [i]))) i++;
    if (i > start) tokens[tokens.length++] = classApply(classSlice, cls, [start, i]);
  }
  if (classApply(classMapSize, __classSplit, []) > 2000) classApply(classMapClear, __classSplit, []);
  classApply(classMapSet, __classSplit, [cls, tokens]);
  return tokens;
}
function assertReplacementNodes(newNode, oldNode) {
  if (!cssNativeNodeBrand(newNode) || !cssNativeNodeBrand(oldNode)) throw new TypeError('Expected Node');
}
function cachedQS(node, sel) {
  const doc = privateOwner(node)||node, documentKey=queryDocumentKey(doc);
  const v = isRuntimeDocument(doc)?privateVersion(doc):0;
  const st = cssStateKey(doc, sel);
  const targetURL=sel.toLowerCase().includes(':target')&&isRuntimeDocument(doc)?documentURL(doc):null;
  let cache = node.__qsCache;
  if (cache) { const c = cache.get(sel); if (queryCacheMatches(c, documentKey, v, st, targetURL)) return c.r; }
  else cache = node.__qsCache = new Map();
  if (cache.size > 512) cache.clear();
  const r = qsel(node, sel);
  cache.set(sel, { d:documentKey, v, r, s: st, u:targetURL });
  return r;
}
import { Buffer, parsedCompatibilityMode } from './buffer.mjs';
const treeBufferFirst = Buffer.prototype.firstChild, treeBufferNext = Buffer.prototype.nextSib;
const treeBufferType = Buffer.prototype.nodeType, treeBufferTag = Buffer.prototype.tagName, treeBufferMayHaveBase = Buffer.prototype.mayHaveBaseTag, treeBufferMayHaveBaseName = Buffer.prototype.mayHaveBaseName;
const treeBufferText = Buffer.prototype.text, treeBufferPublicId = Buffer.prototype.publicId;
const treeBufferSystemId = Buffer.prototype.systemId, treeBufferNamespace = Buffer.prototype.ns, treeBufferLimit = Buffer.prototype.nodeLimit, treeBufferParent = Buffer.prototype.parent;
const treeBufferAttributeCount = Buffer.prototype.attributeCount, treeBufferAttrGetPlain = Buffer.prototype.attrGetPlain, treeBufferAttrGet = Buffer.prototype.attrGet, treeBufferAttrHas = Buffer.prototype.attrHas, treeBufferAttrs = Buffer.prototype.attrs;
const treeInteger = Number.isSafeInteger;
import { installCanvas, resizeCanvasAttribute } from './canvas.mjs';
import {
  customElementConstructorUsesStandard, constructCustomElement, createCustomElement, clonedElement, insertedNode, parsedFragment, removedNode, queueMovedCustomElement,
  attributeChanged, adoptedNode, freezeParsedIs, parsedIsAttribute, reactionDepth, withReactions, isNativeCssCustomPrototype,
  documentCustomRegistry, setDocumentCustomRegistry, explicitCustomElementState, explicitCustomElementIs,
} from './custom-elements.mjs';

// Custom element reactions ([CEReactions], custom-elements.mjs): a DOM call that can queue
// reactions re-enters itself inside one reaction scope when `doc` has the hooks armed and no
// scope is open yet, so its reactions run when it returns. One predicted-false read
// otherwise. `METHOD` holds the original implementations (spy-proof re-entry).
const ceScope = (doc) => documentCustomRegistry(doc) !== undefined && reactionDepth === 0;
const METHOD = {};

// DOM versions come from ONE process-wide counter, so a version value is never reused by
// another document: a node adopted into another document cannot hit a cache entry (keyed on
// its old document's version) by coincidence (miaskiewicz/turbo-dom#29 item 2).
let VERSION = 0;
const realmConformanceOwners = new WeakMap();
const documentTextRealms = new WeakMap(), parserTextRealms = new WeakMap(), textRealmPrototypes = new WeakMap(), realmTemplates = new WeakMap(), creationRealmRecords = new WeakSet();
const realmTypeError=TypeError;
const realmGet = WeakMap.prototype.get, realmSet = WeakMap.prototype.set, realmHas = WeakMap.prototype.has;
const legacyDocumentXmlState = new WeakMap();
let setLegacyXmlStandaloneContentType;
const legacyXmlTypeError = TypeError;
const legacyXmlExec = RegExp.prototype.exec;
const legacyXmlEncoding = /(?:^|[\t\n\r ])encoding[\t\n\r ]*=[\t\n\r ]*(["'])(.*?)\1/;
const legacyXmlStandalone = /(?:^|[\t\n\r ])standalone[\t\n\r ]*=[\t\n\r ]*(["'])(yes|no)\1/;
function legacyXmlState(document) {
  if (!isRuntimeDocument(document)) throw new legacyXmlTypeError('Illegal invocation');
  let state = cssOriginApply(realmGet,legacyDocumentXmlState,[document]);
  if (state === undefined) {
    state = {__proto__:null,encoding:null,standalone:false,version:null};
    cssOriginApply(realmSet,legacyDocumentXmlState,[document,state]);
  }
  return state;
}
function installLegacyDocumentXmlProperties(prototype) {
  // DOM-DEVIATION:legacy-document-xml-properties: Chrome retains these removed XML fields.
  const methods={
    get xmlEncoding(){ return legacyXmlState(this).encoding; },
    get xmlStandalone(){ return legacyXmlState(this).standalone; },
    set xmlStandalone(value){ const state=legacyXmlState(this); state.standalone=!!value; setLegacyXmlStandaloneContentType(this,state.standalone); },
    get xmlVersion(){ const state=legacyXmlState(this); return state.version ?? (runtimeXmlBrand(this) ? '1.0' : null); },
    set xmlVersion(value){ const state=legacyXmlState(this); value=`${value}`; if(value!=='1.0') throw domError('NotSupportedError','Only XML version 1.0 is supported'); state.version=value; },
  };
  for(const name of ['xmlEncoding','xmlStandalone','xmlVersion']) {
    const descriptor=cssOriginDescriptor(methods,name);
    cssOriginDefine(prototype,name,{__proto__:null,get:descriptor.get,set:descriptor.set,enumerable:true,configurable:true});
  }
}
const realmConstruct = Reflect.construct, realmSetPrototype = Object.setPrototypeOf;
const realmDescriptors = Object.getOwnPropertyDescriptors, realmKeys = Reflect.ownKeys, realmCreate = Object.create, realmPrototypeOf = Object.getPrototypeOf;
const realmHasInstance = Function.prototype[Symbol.hasInstance];
const realmProxy = Proxy, realmWeakSet = WeakSet, realmReflectSet = Reflect.set, realmReflectDefine = Reflect.defineProperty, realmReflectDelete = Reflect.deleteProperty, realmReflectSetPrototype = Reflect.setPrototypeOf;
let runtimeCdataBrand, runtimeXmlBrand, nodeCreationRealm, storeNodeCreationRealm;
let setPrivateShadowRoot, privateShadowHost;
let runtimeCommentBrand,runtimePiBrand,privatePiTarget,privateCharacterDataValue,setPrivateCharacterDataValue,privateDoctypeIdentity,privateElementPrefix,setPrivateElementPrefix;
let cssTrackingEnabled, cssFocusStatus, cssMarkFocus, isHtmlDocument, isQuirksDocument, createHtmlPiInertDocument, isRuntimeDocument, setXmlDocument, isDocumentType, isCharacterData, isRuntimeText, isRuntimeFragment, isRuntimeShadowRoot;
const cssNodeDescriptor = Object.getOwnPropertyDescriptor;
function touchCssState(document) { if (cssTrackingEnabled(document)) noteCssStateChange(document); }
function trackedSheetOwner(element) {
  try { return cssTrackingEnabled(readNativeCssOwner(element)); }
  catch { return false; }
}

export const ELEMENT_NODE = 1;
export const TEXT_NODE = 3;
export const PROCESSING_INSTRUCTION_NODE = 7;
export const CDATA_SECTION_NODE = 4;
export const COMMENT_NODE = 8;
export const DOCUMENT_NODE = 9;
export const DOCUMENT_TYPE_NODE = 10;
export const DOCUMENT_FRAGMENT_NODE = 11;

const SVG_NS = 'http://www.w3.org/2000/svg';
const MATHML_NS = 'http://www.w3.org/1998/Math/MathML';
const HTML_NS = 'http://www.w3.org/1999/xhtml';
const XML_NS = 'http://www.w3.org/XML/1998/namespace';
const XMLNS_NS = 'http://www.w3.org/2000/xmlns/';
// An element's `__ns` is '' (HTML), 'svg' or 'math' — what the parser produces — or, for
// createElementNS in any other namespace, 'ns:' + the namespace URI ('ns:' alone is the
// null namespace). Every '' / truthy test ("HTML or not") stays a single string check.
const nsUri = (short) => (short === '' ? HTML_NS : short === 'svg' ? SVG_NS : short === 'math' ? MATHML_NS
  : short.length > 3 ? short.slice(3) : null);
const nsShort = (uri) => (uri === HTML_NS ? '' : uri === SVG_NS ? 'svg' : uri === MATHML_NS ? 'math' : 'ns:' + (uri ?? ''));

// A DOMException (a plain Error with its name where the host has none, e.g. a bare V8).
export function domError(name, message) {
  if (typeof DOMException === 'function') return new DOMException(message, name);
  const error = new Error(message);
  error.name = name;
  return error;
}
// DOM pre-insert / replace validity step 2: `node` must not be a host-including inclusive
// ancestor of `parent` (inserting a node into its own subtree would build a parent cycle).
function assertNotAncestor(parent, node) {
  let steps = 0, seen = null;
  for (let n = parent; n; n = privateHostParent(n)) {
    if (n === node) throw domError('HierarchyRequestError', 'The new child element contains the parent.');
    // Normal shallow trees avoid an allocation; a corrupted cycle cannot hang a call.
    if (++steps === 64) seen = new namespaceSeenCtor();
    if (seen) {
      if (snapshotApply(namespaceSeenHas, seen, [n])) throw domError('HierarchyRequestError', 'Invalid cyclic ancestry.');
      snapshotApply(namespaceSeenAdd, seen, [n]);
    }
  }
}
// DOM parent/type checks precede any tree edit. Argument conversion is earlier.
function assertInsertionParent(parent) {
  if (!cssNativeElementBrand(parent) && !isRuntimeDocument(parent) && !isRuntimeFragment(parent))
    throw domError('HierarchyRequestError', 'This node cannot have children.');
}
function assertDoctypeParent(parent, node) {
  if (isRuntimeDocument(node) || cssOriginApply(namespaceAttrHas, attrState, [node]) || (isDocumentType(node) && !isRuntimeDocument(parent)))
    throw domError('HierarchyRequestError', 'Invalid child type.');
}
// Does inserting `node` into `parent` run inside a [CEReactions] scope (a custom element
// registry on either document, and not already in one)?
function insertNeedsReactions(parent, node) {
  return (documentCustomRegistry(privateOwner(parent)) !== undefined || documentCustomRegistry(privateOwner(node)) !== undefined) && reactionDepth === 0;
}
function hasCeRegistry(doc) {
  return doc !== null && documentCustomRegistry(doc) !== undefined;
}
function hasCeConnected(parent) {
  const doc = privateOwner(parent);
  return doc !== null && documentCustomRegistry(doc) !== undefined && isRuntimeDocument(privateTreeRoot(parent, true));
}
// The previous sibling of a node just inserted into `kids` (at `i` before `ref`, or last).
function insertedPrevious(kids, ref, i) {
  return ref ? kids[i - 1] ?? null : kids[kids.length - 2] ?? null;
}
// Range extract / clone helpers. The character data [from, to) of `node` goes to `frag`
// (removed from `node` when `move`).
function cutData(frag, node, from, to, move) {
  const copy = node.cloneNode(false);
  copy.data = node.substringData(from, to - from);
  frag.appendChild(copy);
  if (move) node.replaceData(from, to - from, '');
}
// The child of `common` that is an inclusive ancestor of `n`.
function childOfAncestor(n, common) {
  while (n.parentNode !== common) n = n.parentNode;
  return n;
}
// A partially contained child `node` of the range's common ancestor: its data within
// [fromOff, toOff) when it is character data (then from = to = node), else a shallow clone
// holding the extract of the sub-range (from, fromOff)..(to, toOff).
function extractPartial(doc, frag, move, node, from, fromOff, to, toOff) {
  if (isCharData(node)) { cutData(frag, node, fromOff, toOff, move); return; }
  const copy = node.cloneNode(false);
  frag.appendChild(copy);
  const sub = new Range(doc);
  rangeState(sub).startContainer = from; rangeState(sub).startOffset = fromOff; rangeState(sub).endContainer = to; rangeState(sub).endOffset = toOff;
  copy.appendChild(cssOriginApply(rangeMethods.extract, sub, [move]));
}
function assertNoDoctype(contained) {
  if (contained.some((c) => c.nodeType === DOCUMENT_TYPE_NODE)) throw domError('HierarchyRequestError', 'A doctype cannot be extracted.');
}
function extractSpanBody(doc, frag, move, firstPartial, lastPartial, contained, sc, so, ec, eo) {
  if (firstPartial) extractPartial(doc, frag, move, firstPartial, sc, so, firstPartial, nodeLength(firstPartial));
  for (const c of contained) frag.appendChild(move ? c : c.cloneNode(true));
  if (lastPartial) extractPartial(doc, frag, move, lastPartial, lastPartial, 0, ec, eo);
}
// Range.insertNode pre-check: a Comment start, a parentless Text start, or inserting the
// range's start node into itself is a HierarchyRequestError.
function assertInsertableAt(sc, node) {
  if (cssOriginApply(namespaceAttrHas, attrState, [sc]) || cssOriginApply(namespaceAttrHas, attrState, [node]) || sc.nodeType === COMMENT_NODE || (isTextNode(sc) && !sc.parentNode) || sc === node) {
    throw domError('HierarchyRequestError', 'The node cannot be inserted at the range start.');
  }
}
function resolveInsertRef(sc, so, node) {
  let ref = isTextNode(sc) ? sc : (internalChildren(sc)[so] ?? null);
  const parent = ref ? ref.parentNode : sc;
  if (isTextNode(sc)) ref = sc.splitText(so);
  if (node === ref) ref = ref.nextSibling;
  return [parent, ref];
}
// createAttribute uses the attribute-name grammar and ASCII case folding.
const attributeNameCodeAt = String.prototype.charCodeAt, attributeNameFromCode = String.fromCharCode;
const attributeNameCacheCreate = Object.create;
let attributeNameCache = attributeNameCacheCreate(null), attributeNameCacheSize = 0;
let attributeNameLast, attributeNameLastFlags, attributeNameSecond, attributeNameSecondFlags, attributeNameThird, attributeNameThirdFlags, attributeNameFourth, attributeNameFourthFlags;
function rememberAttributeName(name, flags) {
  attributeNameFourth = attributeNameThird; attributeNameFourthFlags = attributeNameThirdFlags;
  attributeNameThird = attributeNameSecond; attributeNameThirdFlags = attributeNameSecondFlags;
  attributeNameSecond = attributeNameLast; attributeNameSecondFlags = attributeNameLastFlags;
  attributeNameLast = name; attributeNameLastFlags = flags;
}
function forbiddenAttributeCharacter(ch) {
  return ch === '\0' || ch === '\t' || ch === '\n' || ch === '\f' || ch === '\r' || ch === ' ' || ch === '/' || ch === '>' || ch === '=';
}
function scanAttributeNameFlags(name) {
  let flags = 1;
  for (let i = 0; i < name.length; i++) {
    const ch = name[i];
    if (forbiddenAttributeCharacter(ch)) return 0;
    if (ch >= 'A' && ch <= 'Z') flags = 2;
  }
  return flags;
}
function attributeNameFlags(name) {
  if (name.length === 0) return 0;
  if (name === attributeNameLast) return attributeNameLastFlags;
  const cached = name.length <= 128 ? attributeNameCache[name] : undefined;
  if (cached !== undefined) { rememberAttributeName(name, cached); return cached; }
  const flags = scanAttributeNameFlags(name);
  if (name.length <= 128) {
    if (attributeNameCacheSize >= 256) { attributeNameCache = attributeNameCacheCreate(null); attributeNameCacheSize = 0; }
    attributeNameCache[name] = flags;
    attributeNameCacheSize++;
    rememberAttributeName(name, flags);
  }
  return flags;
}
function validAttributeName(name) { return attributeNameFlags(name) !== 0; }
function cachedAttributeNameFlags(name) {
  return name === attributeNameLast ? attributeNameLastFlags : name === attributeNameSecond ? attributeNameSecondFlags : name === attributeNameThird ? attributeNameThirdFlags : name === attributeNameFourth ? attributeNameFourthFlags : attributeNameFlags(name);
}
function attributeNameHasUppercase(name, flags) {
  if (flags !== 0) return flags === 2;
  for (let i=0; i<name.length; i++) if (name[i] >= 'A' && name[i] <= 'Z') return true;
  return false;
}
function setElementAttributeValue(element,name,value) {
    prepareDocumentBaseAttribute(element,name);
    if (privateAttributeRows(element) === undefined) setPrivateAttributeRows(element, buildElementAttributes(element));
    const a = qualifiedAttributeRow(element,privateAttributeRows(element),name);
    const old = a ? a.value : null;
    if (a) a.value = value;
    else piAppend(privateAttributeRows(element), cssNativeAttribute({ name, value, prefix: '' }));
    resetNewlySelectable(element, name, old,a ? attributeNamespace(a) : null);
    notifyMutation(element, 'attributes', null, null, null, a ? a.name : name, old, null, a ? attributeNamespace(a) : null);
}
function attributeWriteName(element,name) {
    if (name !== 'id' && name !== 'class') {
      const flags = cachedAttributeNameFlags(name);
      if (flags === 0) throw invalidName(name);
      if (flags === 2 && collectionElementIsHtml(element) && isHtmlDocument(collectionElementDocument(element))) name = asciiLowerAttributeName(name);
    }
  return name;
}
function attributeReadName(element, name) {
  if (name === 'id' || name === 'class') return name;
  const upper = attributeNameHasUppercase(name, cachedAttributeNameFlags(name));
  return upper && collectionElementIsHtml(element) && isHtmlDocument(collectionElementDocument(element)) ? asciiLowerAttributeName(name) : name;
}
function asciiLowerAttributeName(name) {
  let result = '';
  for (let i = 0; i < name.length; i++) {
    const code = cssOriginApply(attributeNameCodeAt, name, [i]);
    result += attributeNameFromCode(code >= 65 && code <= 90 ? code + 32 : code);
  }
  return result;
}
// DOM "valid element local name" (createElement / createElementNS, Chrome 156): an ASCII
// letter followed by anything but ASCII whitespace, NULL, '/' and '>'; or ':', '_' or a
// non-ASCII code point followed by ASCII alphanumerics, '-', '.', ':', '_' and non-ASCII.
function validLocalName(name) {
  const n = name.length;
  if (n === 0) return false;
  const c0 = name.charCodeAt(0) | 0x20;
  if (c0 >= 97 && c0 <= 122) return lettersNameRestValid(name);
  const first = name.charCodeAt(0);
  if (first !== 58 && first !== 95 && first < 0x80) return false;
  for (let i = 1; i < n; i++) if (!isLocalNameCodeUnit(name.charCodeAt(i))) return false;
  return true;
}
// ASCII whitespace (9,10,12,13,32), NULL, '/' or '>': forbidden in element names and prefixes.
function isForbiddenNameChar(c) {
  return c === 32 || c === 9 || c === 10 || c === 12 || c === 13 || c === 0 || c === 47 || c === 62;
}
// After a leading ASCII letter: anything but a forbidden name char.
function lettersNameRestValid(name) {
  for (let i = 1; i < name.length; i++) if (isForbiddenNameChar(name.charCodeAt(i))) return false;
  return true;
}
// After a leading ':', '_' or non-ASCII code point: ASCII alphanumerics, '-', '.', ':',
// '_' and non-ASCII.
function isLocalNameCodeUnit(c) {
  return c >= 0x80 || c === 45 || c === 46 || c === 58 || c === 95 || (c >= 48 && c <= 57) || ((c | 0x20) >= 97 && (c | 0x20) <= 122);
}
// DOM "valid namespace prefix": non-empty, no forbidden name chars.
function validPrefix(prefix) {
  if (prefix.length === 0) return false;
  for (let i = 0; i < prefix.length; i++) if (isForbiddenNameChar(prefix.charCodeAt(i))) return false;
  return true;
}
// createElementNS "validate and extract": { prefix (null without a colon), local }; throws
// InvalidCharacterError on an invalid prefix or local name.
function splitQualifiedName(qualified) {
  let prefix = null, local = qualified;
  const colon = qualified.indexOf(':');
  if (colon !== -1) {
    prefix = qualified.slice(0, colon);
    const end = qualified.indexOf(':', colon + 1);
    local = end === -1 ? qualified.slice(colon + 1) : qualified.slice(colon + 1, end);
    if (!validPrefix(prefix)) throw invalidName(qualified);
  }
  if (!validLocalName(local)) throw invalidName(qualified);
  return { prefix, local };
}
// createElementNS's NamespaceError conditions.
function namespaceMismatch(ns, qualified, prefix) {
  return (prefix !== null && ns === null) || (prefix === 'xml' && ns !== XML_NS)
    || ((qualified === 'xmlns' || prefix === 'xmlns') !== (ns === XMLNS_NS));
}
const invalidName = (name) => domError('InvalidCharacterError', `The qualified name provided ('${name}') contains the invalid name-start character or invalid character.`);

const labelInteractiveTags = new Set(['button', 'details', 'embed', 'iframe', 'label', 'select', 'textarea']);
// Interactive descendants have their own behavior; a label must not forward their clicks.
function labelInteractive(node) {
  if (node.namespaceURI !== 'http://www.w3.org/1999/xhtml') return false;
  const name = node.localName;
  if (labelInteractiveTags.has(name)) return true;
  if (name === 'input') return (node.getAttribute('type') || '').toLowerCase() !== 'hidden';
  if (name === 'a') return node.hasAttribute('href');
  if (name === 'audio' || name === 'video') return node.hasAttribute('controls');
  return name === 'img' && node.hasAttribute('usemap');
}
function activateLabel(label, target) {
  const control = associatedLabelControl(label);
  if (!control || control.contains(target) || disabledState(control) === true) return;
  for (let node = target; node && node !== label; node = node.parentNode) if (labelInteractive(node)) return;
  control.focus();
  // Focus handlers may disable the control before its synthetic click.
  if (disabledState(control) !== true) control.click();
}

// A retained nested focus owns the remaining focus change.
function blurForFocus(document, previous, target) {
  if (!previous || previous === document.body) return false;
  document.__setActive(null, false);
  dispatchTrustedEvent(previous, new FocusEvent('blur', { relatedTarget: target }));
  const redirected = cssFocusStatus(document) !== false && document.__active;
  dispatchTrustedEvent(previous, new FocusEvent('focusout', { bubbles: true, relatedTarget: redirected ? null : target }));
  return cssFocusStatus(document) !== false && !!document.__active;
}
function retainFocus(document) {
  if (cssFocusStatus(document) === false) {
    cssMarkFocus(document, true);
    touchCssState(document);
  }
}
function publishFocus(document, target, previous) {
  const relatedTarget = previous || null;
  document.__setActive(target);
  dispatchTrustedEvent(target, new FocusEvent('focus', { relatedTarget }));
  if (document.__active === target) dispatchTrustedEvent(target, new FocusEvent('focusin', { bubbles: true, relatedTarget }));
}

// Focus follows the flat tree, including slots in closed shadow roots.
function canReceiveFocus(element) {
  if (disabledState(element) === true) return false;
  for (let node = element; node; node = node.__isShadowRoot ? node.host : node.assignedSlot || node.parentNode) {
    if (node.nodeType === DOCUMENT_NODE) return true;
    if (node.__ns === '' && node.hasAttribute('inert')) return false;
  }
  return false;
}

function focusedInRoot(active, root) {
  while (active) {
    const tree = active.getRootNode();
    if (tree === root) return active;
    active = tree.__isShadowRoot ? tree.host : null;
  }
  return null;
}

export function readHostFocus(doc) {
  const descriptor = cssNodeDescriptor(doc, '__active');
  if (!descriptor?.writable) throw domError('InvalidStateError','Invalid host focus slot');
  return cssFocusStatus(doc) === false ? null : descriptor.value;
}
export function applyHostFocus(doc,target) {
  cssOriginApply(METHOD.setActive,doc,[target]);
}
function clearDisconnectedFocus(doc) {
  const field = doc && cssNodeDescriptor(doc, '__active');
  const active = field?.value;
  if (field?.writable && cssNativeNodeBrand(active) && !isRuntimeDocument(privateTreeRoot(active, true)))
    cssOriginApply(METHOD.setActive, doc, [null, false]);
}

// Original-storage certificates are lexical and read-only to CSS consumers.
// Public internal fields remain compatible; foreign replacement is refused.
const cssNativeArrays = new WeakSet(), cssNativeAttributes = new WeakSet(), documentBaseElements = new WeakSet();
const shadowCloneOptions = new WeakMap();
const documentBaseShadowRoots = new WeakMap(), documentBaseShadowHosts = new WeakMap(), documentBaseShadowDocuments = new WeakSet();
const xmlDeclarations = new WeakMap();
const documentBaseMapGet = WeakMap.prototype.get, documentBaseMapSet = WeakMap.prototype.set;
const cssNativeElementKind = {};
const collectionForeignOwners = new WeakSet();
const visibilityPrototypeSupported = element => {
  let prototype = treeGetPrototype(element);
  while (prototype !== null) {
    if (prototype === Element.prototype || nativeCssTextRealmPrototype(prototype) === Element.prototype) return true;
    prototype = treeGetPrototype(prototype);
  }
  return false;
};
const cssOriginApply = Reflect.apply, cssOriginAdd = WeakSet.prototype.add, cssOriginHas = WeakSet.prototype.has;
const controlStateGet = WeakMap.prototype.get, controlStateSet = WeakMap.prototype.set;
const checkedState = new WeakMap(), selectedState = new WeakMap(), selectEmptyState = new WeakMap(), selectDefaultMemo = new WeakMap(), optionDirtyState = new WeakMap();
let textControlState, ensureTextControlState, clearTextControlValue, formControlName, privateAttributeIndex, setPrivateAttributeIndex, privateAttributeRows, setPrivateAttributeRows, privateAttributeSnapshot, clearPrivateAttributeSnapshot;

const readChecked = node => cssOriginApply(controlStateGet, checkedState, [node]);
const writeChecked = (node, value) => cssOriginApply(controlStateSet, checkedState, [node, value]);
const indeterminateState = new WeakMap();
const readIndeterminate = node => cssOriginApply(controlStateGet, indeterminateState, [node]) === true;
const writeIndeterminate = (node, value) => cssOriginApply(controlStateSet, indeterminateState, [node, value]);
const readSelected = node => cssOriginApply(controlStateGet, selectedState, [node]);
const writeSelected = (node, value) => {
  const select = privateMoveAncestor(node, 'select');
  if (select) cssOriginApply(controlStateSet, selectDefaultMemo, [select, undefined]);
  return cssOriginApply(controlStateSet, selectedState, [node, value]);
};
const cssOriginDescriptor = Object.getOwnPropertyDescriptor, cssOriginDefine = Object.defineProperty, attributeFreeze=Object.freeze;
const cssArrayPrototype = Array.prototype, cssSetPrototype = Object.setPrototypeOf;
function cssNativeArray(source) {
  const result = [];
  cssSetPrototype(result, null);
  if (source) for (let index=0;index<source.length;index++) result[index] = source[index];
  cssSetPrototype(result, cssArrayPrototype);
  cssOriginApply(cssOriginAdd, cssNativeArrays, [result]);
  return result;
}
function cssNativeAttribute(row) {
  const namespace=cssOriginDescriptor(row,'namespace')?.value;
  if(typeof row.name!=='string' || typeof row.value!=='string' || typeof row.prefix!=='string' || (namespace!=null && typeof namespace!=='string')) throw new TypeError('Invalid native attribute');
  cssSetPrototype(row,null); cssOriginApply(cssOriginAdd,cssNativeAttributes,[row]); return row;
}
function attributeInputField(row,key) {
  const field=cssOriginDescriptor(row,key);
  if(field && !namespaceHasOwn(field,'value')) throw new TypeError('Invalid attribute input');
  return field?.value;
}
function cssNativeAttrs(source) {
  const result=cssNativeArray();
  for(let index=0;index<source.length;index++) {
    const row=source[index], namespace=attributeInputField(row,'namespace');
    piAppend(result,cssNativeAttribute({name:attributeInputField(row,'name'),value:attributeInputField(row,'value'),prefix:attributeInputField(row,'prefix') ?? '',...(namespace===undefined ? {} : {namespace})}));
  }
  return result;
}

let cssNativeNodeBrand, cssNativeElementBrand, collectionElementDocument, collectionElementIsHtml, collectionElementNamespace, setCollectionElementDocument, privateParent, setPrivateParent, privateOwner, setPrivateOwner, privateKids, setPrivateKids, internalChildren, mutableChildren, invalidatePrivateKids, privateKidsSnapshot, privateIndex, setPrivateIndex, privateNodeAt, privateCacheWrite, privateCacheSnapshot, privateCacheEntry, treeCacheDescriptor, privateBuffer, setPrivateBuffer, treeBufferDescriptor, privateInert, setPrivateInert, treeInertDescriptor, privateTemplateDocument, privateVersion, setPrivateVersion, treeVersionDescriptor;
export function isNativeCssNode(value) { return cssNativeNodeBrand(value); }
export function isRuntimeElement(value) { return cssNativeElementBrand(value); }
export function isNativeCssArray(value) { return cssOriginApply(cssOriginHas, cssNativeArrays, [value]); }
export function isNativeCssAttribute(value) { return cssOriginApply(cssOriginHas, cssNativeAttributes, [value]); }
// ------------------------------------------------------------------ Node ----
// Assign disconnected trees stable relative order within this runtime.
const disconnectedTreeOrder = new WeakMap();
let nextDisconnectedTreeOrder = 0;
function disconnectedOrder(root) {
  let order = cssOriginApply(controlStateGet, disconnectedTreeOrder, [root]);
  if (order === undefined) { order = nextDisconnectedTreeOrder++; cssOriginApply(controlStateSet, disconnectedTreeOrder, [root, order]); }
  return order;
}

// Attributes borrow their owner's position, but are not tree children.
function documentPositionNode(node) {
  const attr = attributeState(node);
  return attr ? attributeOwner(attr) ?? node : node;
}
function documentPositionPath(node) {
  const path = treePrivateArray();
  for (; node; node = privateParent(node)) treePrivateAppend(path, node);
  return path;
}
function compareAttributeOrder(owner, a, b) {
  const rows = privateAttributeRows(owner);
  const first = attributeRowIndex(rows, row => row === a.source);
  const second = attributeRowIndex(rows, row => row === b.source);
  return first < second ? 36 : 34;
}
function comparePositionBranches(parent, a, b) {
  const children = internalChildren(parent);
  for (let i = 0; ; i++) {
    if (children[i] === a) return 4;
    if (children[i] === b) return 2;
  }
}
function comparePrivateDocumentPosition(a, b) {
  const attrA = attributeState(a), attrB = attributeState(b);
  const nodeA = documentPositionNode(a), nodeB = documentPositionNode(b);
  if (nodeA === nodeB) {
    if (attrA && attrB) return compareAttributeOrder(nodeA, attrA, attrB);
    return attrA ? 10 : 20;
  }
  return comparePositionPaths(documentPositionPath(nodeA), documentPositionPath(nodeB), attrA, attrB);
}
function comparePositionPaths(pathA, pathB, attrA, attrB) {
  let i = pathA.length - 1, j = pathB.length - 1;
  if (pathA[i] !== pathB[j]) return 33 | (disconnectedOrder(pathA[i]) < disconnectedOrder(pathB[j]) ? 4 : 2);
  while (pathA[i] === pathB[j]) { i--; j--; }
  if (i < 0) return attrA ? 4 : 20;
  if (j < 0) return attrB ? 2 : 10;
  return comparePositionBranches(pathA[i + 1], pathA[i], pathB[j]);
}

// XML parser instances are built without inheriting author-set prototype setters.
const xmlConstruct = Reflect.construct, xmlSetPrototype = Object.setPrototypeOf;
const XmlInternalTarget = cssOriginApply(Function.prototype.bind, Object, [null]);
cssOriginDefine(XmlInternalTarget, 'prototype', {value:Object.create(null)});
function constructXmlInstance(constructor, args, prototype) {
  const instance = xmlConstruct(constructor, args, XmlInternalTarget);
  const scoped=nodeCreationRealm(instance)?.scopedCanonicalPrototype?.(prototype);
  xmlSetPrototype(instance, scoped??prototype);
  if (constructor === Text || constructor === CDATASection) {
    const owner = constructor === Text ? args[0] : args[1];
    applyTextCreationRealm(instance, textDocumentRealm(owner), constructor);
  }
  return instance;
}

function optionalNativeNode(node) { return node == null || cssNativeNodeBrand(node); }
function replaceNeedsReactions(parent,newNode) {
  return (documentCustomRegistry(privateOwner(parent)) !== undefined || documentCustomRegistry(privateOwner(newNode)) !== undefined) && reactionDepth === 0;
}
function assertNodeReplacement(parent,newNode,oldNode) {
    assertNotAncestor(parent, newNode);
    if (privateParent(oldNode) !== parent) throw domError('NotFoundError', 'The node is not a child.');
    assertDoctypeParent(parent, newNode);
    if(anyPendingDocumentBaseURL() && prepareBaseInsertionURLs(parent,[newNode],oldNode)) {
      assertNotAncestor(parent,newNode);
      if(privateParent(oldNode)!==parent) throw domError('NotFoundError','The node is not a child.');
      assertDoctypeParent(parent,newNode);
    }
}
function assertNodeInsertionReference(parent,node,ref) {
  assertNotAncestor(parent,node);
  if(ref && privateParent(ref)!==parent) throw domError('NotFoundError','The reference is not a child.');
  assertDoctypeParent(parent,node);
}
function assertNodePreInsertion(parent,node,ref) {
    assertNodeInsertionReference(parent,node,ref);
    if(anyPendingDocumentBaseURL() && prepareBaseInsertionURLs(parent,[node])) {
      assertNodeInsertionReference(parent,node,ref);
    }
}
function updateLiveRemoval(parent,node,i) {
  if (liveRanges.length !== 0) liveRemove(parent, node, i);
  if (liveIterators.length !== 0) iteratorRemove(node);
}
function removeNodeChild(parent,node,doc) {
    if(anyPendingDocumentBaseURL()) {
      if(privateParent(node)!==parent) throw domError('NotFoundError', 'The node is not a child.');
      prepareDocumentBaseMutation(parent,null,node);
    }
    const kids = mutableChildren(parent);
    const i = treeIndexOf(kids, node);
    if (i === -1) throw domError('NotFoundError', 'The node is not a child.');
    const next = kids[i + 1] || null, previous = kids[i - 1] ?? null;
    opaqueBeforeRemoval(node, true);
    updateLiveRemoval(parent,node,i);
    const ce = hasCeConnected(parent);
    treeRemove(kids, i);
    invalidatePrivateKids(parent);
    setPrivateParent(node, null);
    clearDisconnectedFocus(doc);
    if (moQuiet === 0) notifyMutation(parent, 'childList', null, node, next, null, null, previous);
    else cssOriginApply(METHOD.touch, parent, [null, node]);
    if (ce) removedNode(node);
    return node;
}
function insertBeforeNode(parent, node, ref) {
    // DOM "pre-insert": check the reference child before touching the tree, and a node
    // inserted before itself goes before its next sibling (miaskiewicz/turbo-dom#34)
    assertNodePreInsertion(parent,node,ref);
    if (ref === node) {
      const kids = mutableChildren(parent), index = treeIndexOf(kids, node);
      ref = kids[index + 1] ?? null;
    }
    if (isRuntimeFragment(node)) { insertBatch(parent, [node], ref, EMPTY_NODES); return node; }
    const oldParent = privateParent(node);
    if (oldParent) cssOriginApply(METHOD.removeChild, oldParent, [node]);
    insertSingle(parent, node, ref, oldParent !== null);
    return node;
}
function equalElementAttributes(attrs, otherAttrs) {
  if (attrs.length !== otherAttrs.length) return false;
  for (let i = 0; i < attrs.length; i++) {
    const attr = attrs[i]; let found = false;
    for (let j = 0; j < otherAttrs.length; j++) {
      const otherAttr = otherAttrs[j];
      if (attributeNamespace(attr) === attributeNamespace(otherAttr) && attr.name === otherAttr.name && attr.value === otherAttr.value) { found = true; break; }
    }
    if (!found) return false;
  }
  return true;
}
function equalElementData(a,b) {
  if (collectionElementNamespace(a) !== collectionElementNamespace(b) || formControlName(a) !== formControlName(b) || privateElementPrefix(a) !== privateElementPrefix(b)) return false;
  return equalElementAttributes(readPrivateElementAttributes(a),readPrivateElementAttributes(b));
}
function equalAttributeData(a,b) {
  const attr = attributeState(a), otherAttr = attributeState(b);
  return attr.namespace === otherAttr.namespace && attr.localName === otherAttr.localName && attr.source.value === otherAttr.source.value;
}
function equalDoctypeData(a,b) {
  const record = privateDoctypeIdentity(a), otherRecord = privateDoctypeIdentity(b);
  return record.name === otherRecord.name && record.publicId === otherRecord.publicId && record.systemId === otherRecord.systemId;
}
function equalNodeData(a,b,kind) {
  if (kind === 1) return equalElementData(a,b);
  if (kind === 2) return equalAttributeData(a,b);
  if (kind === 10) return equalDoctypeData(a,b);
  if (kind === 3 || kind === 4 || kind === 7 || kind === 8) return equalCharacterData(a,b,kind);
  return true;
}
function equalCharacterData(a,b,kind) {
  return privateCharacterDataValue(a) === privateCharacterDataValue(b) && (kind !== 7 || privatePiTarget(a) === privatePiTarget(b));
}
function equalNodeTrees(first, other) {
    const left = treePrivateArray(), right = treePrivateArray();
    treePrivateAppend(left, first); treePrivateAppend(right, other);
    for (let pair = 0; pair < left.length; pair++) {
      const a = left[pair], b = right[pair];
      if (a === b) continue;
      const kind = equalityNodeKind(a);
      if (kind !== equalityNodeKind(b)) return false;
      if (!equalNodeData(a,b,kind)) return false;
      const children = internalChildren(a), otherChildren = internalChildren(b);
      if (children.length !== otherChildren.length) return false;
      for (let i = 0; i < children.length; i++) { treePrivateAppend(left, children[i]); treePrivateAppend(right, otherChildren[i]); }
    }
    return true;
}
function replaceNodeTextContent(node,value) {
    const removed = observed(node) ? cssNativeArray(internalChildren(node)) : null;
    const removedBases = node.__detachKids();
    setPrivateKids(node, cssNativeArray());
    node.__touch(null, removedBases);
    const text = valueToTextNode(node.ownerDocument, value, nodeCreationRealm(node));
    if (text !== null) { moQuiet++; try { node.appendChild(text); } finally { moQuiet--; } }
    if (removed !== null && (text !== null || removed.length !== 0)) notifyMutation(node, 'childList', text === null ? EMPTY_NODES : [text], removed, null, null, null, null);
}
function nodeContains(ancestor, other) {
    const seen = new namespaceSeenCtor();
    let n = other;
    while (n) {
      if (n === ancestor) return true;
      if (snapshotApply(namespaceSeenHas, seen, [n])) return false;
      snapshotApply(namespaceSeenAdd, seen, [n]);
      n = privateParent(n);
      if (n != null && !cssNativeNodeBrand(n)) throw new TypeError('Invalid node storage');
    }
    return false;
}
function parserNodeHasTag(nt) { return nt === ELEMENT_NODE || nt === PROCESSING_INSTRUCTION_NODE || nt === DOCUMENT_FRAGMENT_NODE; }
function parserNodeHasText(nt) { return nt === TEXT_NODE || nt === COMMENT_NODE || nt === PROCESSING_INSTRUCTION_NODE || nt === DOCUMENT_TYPE_NODE; }
function validParserNodeType(nt) {
  return nt === ELEMENT_NODE || nt === TEXT_NODE || nt === COMMENT_NODE || nt === PROCESSING_INSTRUCTION_NODE || nt === DOCUMENT_TYPE_NODE || nt === DOCUMENT_FRAGMENT_NODE;
}
function validatedParserNodeType(buf,c) {
  const nt = cssOriginApply(treeBufferType, buf, [c]);
  if (!validParserNodeType(nt)) throw new TypeError('Invalid parser node type');
  if (parserNodeHasTag(nt) && typeof cssOriginApply(treeBufferTag, buf, [c]) !== 'string') throw new TypeError('Invalid parser tag');
  if (parserNodeHasText(nt) && typeof cssOriginApply(treeBufferText, buf, [c]) !== 'string') throw new TypeError('Invalid parser text');
  return nt;
}
function parserChildEntries(buf, index) {
  const limit = cssOriginApply(treeBufferLimit, buf, []), entries = treePrivateArray(); let steps = 0;
  for (let c = cssOriginApply(treeBufferFirst, buf, [index]); c !== -1; c = cssOriginApply(treeBufferNext, buf, [c])) {
    if (!treeInteger(c) || c < 0 || c >= limit || ++steps > limit) throw new TypeError('Invalid parser child chain');
    const parentIndex = cssOriginApply(treeBufferParent, buf, [c]);
    if (parentIndex !== undefined && parentIndex !== index) throw new TypeError('Invalid parser parent edge');
    const nt = validatedParserNodeType(buf,c);
    treePrivateAppend(entries, c); treePrivateAppend(entries, nt);
  }
  return entries;
}
function nodeNativeCertificate(ownerDocument, nativeKind, nativeNamespace) {
    if (nativeKind === cssNativeElementKind && nativeNamespace !== '') {
      const record = { document: ownerDocument, namespace: nativeNamespace };
      cssOriginApply(cssOriginAdd, collectionForeignOwners, [record]);
      return record;
    }
    return nativeKind === cssNativeElementKind ? ownerDocument ?? nativeKind : undefined;
}
export class Node extends EventTarget {
  #cssNative;
  #treeParent = null;
  #treeOwner = null;
  #treeIndex = -1;
  #treeKids = null;
  #treeKidsSnapshot = null;
  #creationRealm;
  static {
    privateIndex = node => node.#treeIndex;
    setPrivateIndex = (node, index) => { node.#treeIndex = index; };
    privateKids = node => node.#treeKids;
    setPrivateKids = (node, kids) => { node.#treeKids = kids === null ? null : treePrivateArray(kids); node.#treeKidsSnapshot = null; };
    invalidatePrivateKids = node => { node.#treeKidsSnapshot = null; };
    mutableChildren = node => node.#ensureChildren();
    internalChildren = node => { node.#ensureChildren(); return node.#childrenSnapshot(); };
    privateKidsSnapshot = node => node.#childrenSnapshot();
    privateOwner = node => node.#treeOwner;
    setPrivateOwner = (node, owner) => { node.#treeOwner = owner; };
    privateParent = node => node.#treeParent;
    setPrivateParent = (node, parent) => { node.#treeParent = parent; };
    cssNativeNodeBrand = value => value !== null && (typeof value === 'object' || typeof value === 'function') && #cssNative in value;
    nodeCreationRealm = value => cssNativeNodeBrand(value) ? value.#creationRealm : null;
    storeNodeCreationRealm = (value, realm) => { value.#creationRealm = realm; };
    installEventNodeBrand(cssNativeNodeBrand, privateOwner, privateEventInShadow);
    cssNativeElementBrand = value => cssNativeNodeBrand(value) && value.#cssNative !== undefined;
    collectionElementDocument = value => {
      const stored = value.#cssNative;
      return stored === cssNativeElementKind ? null : cssOriginApply(cssOriginHas, collectionForeignOwners, [stored]) ? stored.document : stored;
    };
    collectionElementIsHtml = value => !cssOriginApply(cssOriginHas, collectionForeignOwners, [value.#cssNative]);
    collectionElementNamespace = value => collectionElementIsHtml(value) ? '' : value.#cssNative.namespace;
    setCollectionElementDocument = (value, document) => {
      if (!cssNativeElementBrand(value)) return;
      const stored = value.#cssNative;
      if (cssOriginApply(cssOriginHas, collectionForeignOwners, [stored])) stored.document = document;
      else value.#cssNative = document ?? cssNativeElementKind;
    };
  }

  constructor(ownerDocument, nativeKind = undefined, nativeNamespace = '', creationRealm = undefined) {
    super();
    this.#cssNative = nodeNativeCertificate(ownerDocument, nativeKind, nativeNamespace);
    this.#treeOwner = ownerDocument || null;
    this.#creationRealm = checkedCreationRealm(creationRealm === undefined ? textDocumentRealm(ownerDocument) : creationRealm);
    const scoped=this.#creationRealm?.scopedPrototype?.(new.target);
    if(scoped)realmSetPrototype(this,scoped);
  }

  get parentNode() { return this.#treeParent; }
  get ownerDocument() { return this.#treeOwner === this ? null : this.#treeOwner; }
  get __idx() { return this.#treeIndex; }

  get nodeType() { if (!cssNativeNodeBrand(this)) throw new TypeError('Illegal invocation'); return 0; }
  get nodeName() { if (!cssNativeNodeBrand(this)) throw new TypeError('Illegal invocation'); return ''; }
  get baseURI() { return documentBaseURL(this.ownerDocument || this); }

  // Lazy inflation: walk the SoA buffer's firstChild/nextSib for this node, build
  // handles on first access, memoize for identity. Mutation then operates on __kids
  // (COW promotion). A buffer-backed read and an owned read are indistinguishable.
  #ensureChildren() {
    if (this.#treeKids) return this.#treeKids;
    const kids = treePrivateArray();
    const doc = this.#treeOwner;
    if (this.#treeIndex >= 0 && doc && privateBuffer(doc)) {
      const buf = privateBuffer(doc);
      const entries = parserChildEntries(buf, this.#treeIndex);
      for (let i=0; i<entries.length; i+=2) {
        const c = entries[i], nt = entries[i+1];
        if (nt === DOCUMENT_FRAGMENT_NODE && cssOriginApply(treeBufferTag, buf, [c]) === 'content') continue;
        const child = privateNodeAt(doc, c, nt);
        applyNodeCreationRealm(child, nodeCreationRealm(this));
        setPrivateParent(child, this);
        treePrivateAppend(kids, child);
      }
    }
    this.#treeKids = kids;
    return kids;
  }
  #childrenSnapshot() {
    if (this.#treeKids === null) return null;
    if (this.#treeKidsSnapshot === null) this.#treeKidsSnapshot = treeFreeze(cssNativeArray(this.#treeKids));
    return this.#treeKidsSnapshot;
  }
  get __kids() { return this.#childrenSnapshot(); }
  __children() { this.#ensureChildren(); return this.#childrenSnapshot(); }

  get childNodes() { if (!cssNativeNodeBrand(this)) throw new TypeError('Illegal invocation');
    // the NodeList reads __children() live, so one cached object per node is
    // always correct — avoids re-allocating a Proxy on every .childNodes access
    // (React/RTL hit this constantly).
    if (this.__childNodesList) return this.__childNodesList;
    const self = this;
    return (this.__childNodesList = liveNodeList(() => { internalChildren(self); return privateKidsSnapshot(self); }));
  }
  get firstChild() { const k = mutableChildren(this); return k[0] ?? null; }
  get lastChild() { const k = mutableChildren(this); return k[k.length - 1] ?? null; }
  hasChildNodes() { return mutableChildren(this).length > 0; }

  get nextSibling() {
    const p = privateParent(this); if (!p) return null;
    const k = mutableChildren(p); const i = siblingIndex(k, this);
    return i >= 0 ? k[i + 1] ?? null : null;
  }
  get previousSibling() {
    const p = privateParent(this); if (!p) return null;
    const k = mutableChildren(p); const i = siblingIndex(k, this);
    return i > 0 ? k[i - 1] : null;
  }
  get parentElement() {
    const p = privateParent(this);
    return p && cssNativeElementBrand(p) ? p : null;
  }

  // ---- mutation (COW promotion happens implicitly: __children() owns the array) ----
  appendChild(node) {
    if (!cssNativeNodeBrand(this)) throw new TypeError('Illegal invocation');
    if (arguments.length === 0) throw new TypeError('Expected Node');
    return cssOriginApply(METHOD.insertBefore, this, [node, null]);
  }

  insertBefore(node, ref) {
    if (!cssNativeNodeBrand(this)) throw new TypeError('Illegal invocation');
    if (arguments.length < 2 || !cssNativeNodeBrand(node) || !optionalNativeNode(ref)) throw new TypeError('Expected Node');
    if (ref == null) ref = null;
    assertInsertionParent(this);
    if (this.#cssNative === undefined && isRuntimeDocument(this)) return insertBeforeDocument(this, node, ref);
    if (insertNeedsReactions(this, node)) return withReactions(METHOD.insertBefore, this, [node, ref]);
    return insertBeforeNode(this, node, ref);
  }

  removeChild(node) {
    if (!cssNativeNodeBrand(this)) throw new TypeError('Illegal invocation');
    if (arguments.length === 0 || !cssNativeNodeBrand(node)) throw new TypeError('Expected Node');
    const doc = privateOwner(this);
    if (documentCustomRegistry(doc) !== undefined && reactionDepth === 0) return withReactions(METHOD.removeChild, this, [node]);
    return removeNodeChild(this,node,doc);
  }

  // DOM "replace": remove the old child, then insert the new one before the old child's
  // next sibling (or the new node's own next sibling when that is it) — so replacing a
  // node with itself leaves it in place (miaskiewicz/turbo-dom#34)
  replaceChild(newNode, oldNode) {
    if (!cssNativeNodeBrand(this)) throw new TypeError('Illegal invocation');
    if (arguments.length < 2) throw new TypeError('Expected Node');
    assertReplacementNodes(newNode, oldNode);
    assertInsertionParent(this);
    if (replaceNeedsReactions(this,newNode)) return withReactions(METHOD.replaceChild, this, [newNode, oldNode]);
    assertNodeReplacement(this,newNode,oldNode);
    const documentParent = this.#cssNative === undefined && isRuntimeDocument(this);
    let ref = privateNextSibling(oldNode);
    if (ref === newNode) ref = privateNextSibling(newNode);
    if (documentParent) assertDocumentInsertion(this, [newNode], ref, [oldNode]);
    if (newNode !== oldNode) insertBatch(this, [newNode], ref, [oldNode], false, documentParent);
    else {
      cssOriginApply(METHOD.removeChild, this, [oldNode]);
      cssOriginApply(METHOD.insertBefore, this, [newNode, ref]);
    }
    return oldNode;
  }

  isEqualNode(other) {
    if (!cssNativeNodeBrand(this)) throw new TypeError('Illegal invocation');
    if (arguments.length === 0) throw new TypeError('Node argument required');
    if (other == null) return false;
    if (!cssNativeNodeBrand(other)) throw new TypeError('Expected Node');
    return equalNodeTrees(this, other);
  }
  isSameNode(other) {
    if (!cssNativeNodeBrand(this)) throw new TypeError('Illegal invocation');
    if (arguments.length === 0) throw new TypeError('Node argument required');
    if (other == null) return false;
    if (!cssNativeNodeBrand(other)) throw new TypeError('Expected Node');
    return this === other;
  }
  contains(other) {
    if (!cssNativeNodeBrand(this)) throw new TypeError('Illegal invocation');
    if (arguments.length === 0) throw new TypeError('Node argument required');
    if (other == null) return false;
    if (!cssNativeNodeBrand(other)) throw new TypeError('Expected Node');
    return nodeContains(this, other);
  }

  get isConnected() {
    if (!cssNativeNodeBrand(this)) throw new TypeError('Illegal invocation');
    const root = privateTreeRoot(this, true);
    return root !== null && isRuntimeDocument(root);
  }
  getRootNode(options = {}) {
    if (!cssNativeNodeBrand(this)) throw new TypeError('Illegal invocation');
    if (options != null && typeof options !== 'object' && typeof options !== 'function') throw new TypeError('Options must be a dictionary');
    const composed = options == null ? false : !!options.composed;
    const root = privateTreeRoot(this, composed);
    if (root === null) throw new TypeError('Invalid cyclic ancestry');
    return root;
  }
  // Append each nonempty sibling before removing it, preserving record order.
  normalize() {
    const kids = mutableChildren(this);
    for (let i = 0; i < kids.length;) {
      const k = kids[i];
      if (k.nodeType === TEXT_NODE) {
        if (k.data === '') { this.removeChild(k); continue; }
        normalizeTextRun(this, kids, k, i);
      } else if (k.nodeType === ELEMENT_NODE) k.normalize();
      i++;
    }
  }

  lookupNamespaceURI(prefix) {
    if (!cssNativeNodeBrand(this)) throw new TypeError('Illegal invocation');
    if (arguments.length < 1) throw new TypeError('Prefix required');
    prefix = normalizeAttributeNamespace(prefix);
    return namespaceLookupUri(namespaceLookupStart(this), prefix);
  }
  lookupPrefix(namespace) {
    if (!cssNativeNodeBrand(this)) throw new TypeError('Illegal invocation');
    if (arguments.length < 1) throw new TypeError('Namespace required');
    namespace = normalizeAttributeNamespace(namespace);
    if (namespace === null) return null;
    return namespaceLookupPrefix(namespaceLookupStart(this),namespace);
  }
  isDefaultNamespace(namespace) {
    if (!cssNativeNodeBrand(this)) throw new TypeError('Illegal invocation');
    if (arguments.length < 1) throw new TypeError('Namespace required');
    namespace = normalizeAttributeNamespace(namespace);
    return namespaceLookupUri(namespaceLookupStart(this), null) === namespace;
  }
  // bitmask: 1 DISCONNECTED, 2 PRECEDING, 4 FOLLOWING, 8 CONTAINS, 16 CONTAINED_BY
  compareDocumentPosition(other) {
    if (!cssNativeNodeBrand(this) || !cssNativeNodeBrand(other)) throw new TypeError('Expected Node');
    if (other === this) return 0;
    return comparePrivateDocumentPosition(this, other);
  }
  // cloneNode = DOM "clone a node" into the node's own document; importNode clones into
  // another one. Every node type implements `__clone(document, deep)`.
  cloneNode(deep = false) {
    if(!cssNativeNodeBrand(this)) throw new TypeError('Illegal invocation');
    if(isRuntimeShadowRoot(this)) throw domError('NotSupportedError','Cannot clone a ShadowRoot');
    const owner=privateOwner(this);
    if (ceScope(owner)) return withReactions(METHOD.cloneNode, this, [deep]);
    return cloneNodeInternal(this, owner, !!deep);
  }

  get textContent() {
    if (this.#cssNative === undefined && (isRuntimeDocument(this) || isDocumentType(this))) return null;
    // __sheet is only ever set on <style> elements (sheet getter gates on it), so
    // this is one predicted-false read for every other element on the hot path.
    const sheet = this.__sheet;
    if (sheet && sheet.cssRules.length) return sheetTextContent(this, sheet);
    return collectTextContent(internalChildren(this));
  }
  set textContent(value) {
    if (this.#cssNative === undefined && (isRuntimeDocument(this) || isDocumentType(this))) { if (value != null) `${value}`; return; }
    if (ceScope(this.ownerDocument)) { withReactions(METHOD.setTextContent, this, [value]); return; }
    replaceNodeTextContent(this,value);
  }

  // bump the document version so getElementsBy* caches invalidate after direct
  // __kids reassignments (innerHTML/textContent/replaceChildren) that bypass
  // insertBefore/removeChild.
  __touch(added = null, removed = null) { selectMutation(this, 'childList', added, removed, null, null); syncOpaqueControls('childList', removed); const d = privateOwner(this); if (d) { const tracked = cssTrackingEnabled(d), previous = tracked ? privateVersion(d) : undefined; setPrivateVersion(d, ++VERSION); documentBaseTreeChanged(this, added, removed); if (tracked) noteCssMutation(d, this, previous); } }

  // Clear the outgoing children's parentNode before a wholesale `__kids = []` rewrite
  // (innerHTML/textContent/replaceChildren) — removeChild does this one at a time, these
  // paths bypass it. Without it a reference held into the replaced subtree keeps reporting
  // the (now unrelated) old parent and walks back up into the live tree.
  // Parent-pointer cleanup reads __kids directly: un-inflated children have no live
  // handles. Base discovery separately skips base-free buffer-backed subtrees so
  // the ordinary React container-clear path retains lazy inflation.
  __detachKids() {
    prepareDocumentBaseMutation(this,null,true);
    const removedBases = removedDocumentBaseChildren(this);
    const kids = privateKids(this);
    if (!kids) return removedBases;
    opaqueBeforeRemoval(this, false);
    if (liveRanges.length !== 0) liveReplaceAll(this);
    if (liveIterators.length !== 0) iteratorRemoveAll(this, privateKidsSnapshot(this));
    const doc = privateOwner(this), ce = kids.length !== 0 && hasCeConnected(this);
    for (let i = 0; i < kids.length; i++) setPrivateParent(kids[i], null);
    clearDisconnectedFocus(doc);
    if (ce) for (let i = 0; i < kids.length; i++) removedNode(kids[i]);
    return removedBases;
  }

  // Element/Document/Fragment nodeValue is null per spec (CharacterData overrides).
  get nodeValue() { if (!cssNativeNodeBrand(this)) throw new TypeError('Illegal invocation'); return null; }
  set nodeValue(_v) { /* no-op for non-CharacterData nodes, per spec */ }

  // window/document path for event propagation past the document
  get __owner() { return null; }
}

Object.defineProperty(Node.prototype, 'isSameNode', {enumerable: true});

// Web IDL constants are read-only on the interface and its prototype.
for (const [name, value] of Object.entries({
  ELEMENT_NODE: 1, ATTRIBUTE_NODE: 2, TEXT_NODE: 3, CDATA_SECTION_NODE: 4,
  ENTITY_REFERENCE_NODE: 5, ENTITY_NODE: 6, PROCESSING_INSTRUCTION_NODE: 7,
  COMMENT_NODE: 8, DOCUMENT_NODE: 9, DOCUMENT_TYPE_NODE: 10,
  DOCUMENT_FRAGMENT_NODE: 11, NOTATION_NODE: 12,
  DOCUMENT_POSITION_DISCONNECTED: 1, DOCUMENT_POSITION_PRECEDING: 2,
  DOCUMENT_POSITION_FOLLOWING: 4, DOCUMENT_POSITION_CONTAINS: 8,
  DOCUMENT_POSITION_CONTAINED_BY: 16, DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC: 32,
})) {
  Object.defineProperty(Node, name, { value, enumerable: true });
  Object.defineProperty(Node.prototype, name, { value, enumerable: true });
}

// Viable next sibling (DOM spec): the first following sibling that is NOT itself
// one of the nodes being inserted. Anchoring after()/replaceWith() on the raw
// nextSibling breaks when that sibling is also an argument (e.g. a.after(b, c)
// where b already follows a) — insertBefore(b, b) then throws NotFoundError.
// Mirrors rtdom Tree::viable_next_sibling.
function viableNextSibling(node, nodes) {
  let s = privateNextSibling(node);
  while (s && treeIndexOf(nodes, s) !== -1) s = privateNextSibling(s);
  return s;
}

// ----------------------------------------------------- CharacterData ----
// Internal CSS snapshots never trust an overridden public parent accessor.
const treeParentDescriptor = cssOriginDescriptor(Node.prototype, 'parentNode');
const treeOwnerDescriptor = cssOriginDescriptor(Node.prototype, 'ownerDocument');
const treeKidsDescriptor = cssOriginDescriptor(Node.prototype, '__kids');
const treeIndexDescriptor = cssOriginDescriptor(Node.prototype, '__idx');
const treeGetPrototype = Object.getPrototypeOf, treeFreeze = Object.freeze, treeSetPrototype = Object.setPrototypeOf;
// A walk usually reads adjacent children. Keep only a number on the private,
// null-prototype array and recheck identity after any move or removal.
function siblingIndex(kids, node) {
  if (kids.length < 128) return treeIndexOf(kids, node);
  const index = wideSiblingIndex(kids, node, kids.siblingCursor ?? -1);
  kids.siblingCursor = index;
  return index;
}
function wideSiblingIndex(kids, node, last) {
  if (kids[last + 1] === node) return last + 1;
  if (kids[last - 1] === node) return last - 1;
  for (let i = 0; i < kids.length; i += 2) {
    if (kids[i] === node) return i;
    if (kids[i + 1] === node) return i + 1;
  }
  return -1;
}
function treeIndexOf(array, value) { for (let i=0; i<array.length; i++) if (array[i] === value) return i; return -1; }
function treeRemove(array, index) { for (let i=index; i+1<array.length; i++) array[i] = array[i+1]; array.length--; }
function treeInsert(array, index, value) { for (let i=array.length; i>index; i--) array[i] = array[i-1]; array[index] = value; }
function treePrivateAppend(array, value) { array[array.length] = value; }
function treePrivateArray(source) {
  const array = []; treeSetPrototype(array, null);
  if (source) for (let i = 0; i < source.length; i++) treePrivateAppend(array, source[i]);
  return array;
}
const treeWeakSet = WeakSet, treeWeakSetHas = WeakSet.prototype.has, treeWeakSetAdd = WeakSet.prototype.add;
let treeNativePrototypes;
// Used only by the two private CSS tree/document field readers below.
function knownCssTreePrototype(value) {
  value=nativeCssCaptureRealmPrototype(value) || value;
  if (!treeNativePrototypes) {
    treeNativePrototypes = new treeWeakSet();
    const types = [Node, CharacterData, Text, CDATASection, Comment, ProcessingInstruction,
      DocumentType, Attr, Element, HTMLElement, SVGElement, MathMLElement, HTMLInputElement, HTMLTextAreaElement, HTMLAnchorElement, HTMLAreaElement, HTMLLinkElement, HTMLIFrameElement, HTMLCanvasElement, HTMLVideoElement, HTMLHeadingElement, HTMLHtmlElement, HTMLBodyElement, HTMLDivElement, HTMLOutputElement, HTMLSelectElement, HTMLLabelElement, HTMLScriptElement, HTMLTemplateElement, HTMLFormElement, HTMLDirectoryElement, HTMLFontElement, HTMLFrameElement, HTMLFrameSetElement, HTMLParamElement, HTMLUnknownElement, HTMLTableElement, HTMLTableSectionElement, HTMLTableRowElement, HTMLTableCellElement, SVGAElement, DocumentFragment, ShadowRoot, Document, HTMLDocument, XMLDocument];
    for (let i = 0; i < types.length; i++) cssOriginApply(treeWeakSetAdd, treeNativePrototypes, [types[i].prototype]);
  }
  return cssOriginApply(treeWeakSetHas, treeNativePrototypes, [value]) || isNativeCssCustomPrototype(value);
}
function treeAccessorIsOriginal(name, original) {
  const descriptor = cssOriginDescriptor(Node.prototype, name);
  return !!descriptor && descriptor.get === original.get && descriptor.set === original.set;
}
export function nativeCssParentAccessorIsOriginal() { return treeAccessorIsOriginal('parentNode', treeParentDescriptor); }
export function nativeCssOwnerAccessorIsOriginal() { return treeAccessorIsOriginal('ownerDocument', treeOwnerDescriptor); }
export function nativeCssKidsAccessorIsOriginal() { return treeAccessorIsOriginal('__kids', treeKidsDescriptor); }
export function nativeCssIndexAccessorIsOriginal() { return treeAccessorIsOriginal('__idx', treeIndexDescriptor); }
function readNativeCssTreeField(node, name, original, read) {
  if (!cssNativeNodeBrand(node)) throw new TypeError('Invalid native node');
  let current = node;
  while (current !== Node.prototype && nativeCssTextRealmPrototype(current) !== Node.prototype) {
    if (current !== node && !knownCssTreePrototype(current)) throw new TypeError('Unknown node prototype');
    if (cssOriginDescriptor(current, name)) throw new TypeError(`Overridden ${name}`);
    current = treeGetPrototype(current);
    if (current === null) throw new TypeError('Invalid node prototype');
  }
  if (!treeAccessorIsOriginal(name, original)) throw new TypeError(`Overridden ${name}`);
  return read(node);
}
export function readNativeCssParent(node) { return readNativeCssTreeField(node, 'parentNode', treeParentDescriptor, privateParent); }
export function readNativeCssOwner(node) { return readNativeCssTreeField(node, 'ownerDocument', treeOwnerDescriptor, privateOwner); }
export function readNativeCssKids(node) { return readNativeCssTreeField(node, '__kids', treeKidsDescriptor, privateKidsSnapshot); }
export function readNativeCssIndex(node) { return readNativeCssTreeField(node, '__idx', treeIndexDescriptor, privateIndex); }
export function nativeCssCacheAccessorIsOriginal() { return treeAccessorIsOriginalAt(Document.prototype, '__cache', treeCacheDescriptor); }
export function nativeCssDocumentBufferAccessorIsOriginal() { return treeAccessorIsOriginalAt(Document.prototype, '__buf', treeBufferDescriptor); }
export function nativeCssInertAccessorIsOriginal() { return treeAccessorIsOriginalAt(Document.prototype, '__inert', treeInertDescriptor); }
export function nativeCssVersionAccessorIsOriginal() { return treeAccessorIsOriginalAt(Document.prototype, '__version', treeVersionDescriptor); }
function treeAccessorIsOriginalAt(owner, name, original) {
  const descriptor = cssOriginDescriptor(owner, name);
  return !!descriptor && descriptor.get === original.get && descriptor.set === original.set;
}
function readNativeCssDocumentField(document, name, descriptor, read) {
  if (!isRuntimeDocument(document)) throw new TypeError('Invalid native document');
  let current = document;
  while (current !== Document.prototype && nativeCssTextRealmPrototype(current)!==Document.prototype) {
    if (current !== document && !knownCssTreePrototype(current)) throw new TypeError('Unknown document prototype');
    if (cssOriginDescriptor(current, name)) throw new TypeError(`Overridden ${name}`);
    current = treeGetPrototype(current);
    if (current === null) throw new TypeError('Invalid document prototype');
  }
  if (!treeAccessorIsOriginalAt(Document.prototype, name, descriptor)) throw new TypeError(`Overridden ${name}`);
  return read(document);
}
export function readNativeCssCache(document) { return readNativeCssDocumentField(document, '__cache', treeCacheDescriptor, privateCacheSnapshot); }
const treeValid = () => true;
export function readNativeCssCacheEntry(document, index) {
  if (!treeInteger(index) || index < 0) throw new TypeError('Invalid cache index');
  readNativeCssDocumentField(document, '__cache', treeCacheDescriptor, treeValid);
  return privateCacheEntry(document, index);
}
export function validateNativeCssCache(document) { return readNativeCssDocumentField(document, '__cache', treeCacheDescriptor, treeValid); }
export function readNativeCssDocumentBuffer(document) { return readNativeCssDocumentField(document, '__buf', treeBufferDescriptor, privateBuffer); }
export function readNativeCssInert(document) { return readNativeCssDocumentField(document, '__inert', treeInertDescriptor, privateInert); }
export function readNativeCssVersion(document) { return readNativeCssDocumentField(document, '__version', treeVersionDescriptor, privateVersion); }

const characterSiblingIndex = Array.prototype.indexOf;
function characterElementSibling(node, step) {
  const parent = privateParent(node);
  if (!cssNativeNodeBrand(parent)) return null;
  const children = internalChildren(parent);
  const index = treeIndexOf(children,node);
  if (index < 0) return null;
  for (let i = index + step; i >= 0 && i < children.length; i += step) {
    if (cssNativeElementBrand(children[i])) return children[i];
  }
  return null;
}
export class CharacterData extends Node {
  #characterDataBrand;
  #data;
  _data;
  static {
    isCharacterData = value => value !== null && (typeof value === 'object' || typeof value === 'function') && #characterDataBrand in value;
    privateCharacterDataValue = node => node.#data;
    setPrivateCharacterDataValue = (node, value) => {
      node.#data = value;
      const field = cssOriginDescriptor(node, '_data');
      if (field && namespaceHasOwn(field, 'value') && field.writable) cssOriginDefine(node, '_data', {__proto__:null,value});
    };
  }
  constructor(ownerDocument, data, creationRealm = undefined) { super(ownerDocument, undefined, '', creationRealm); setPrivateCharacterDataValue(this, data ?? ''); }
  get nextElementSibling() { void this.#characterDataBrand; return characterElementSibling(this, 1); }
  get previousElementSibling() { void this.#characterDataBrand; return characterElementSibling(this, -1); }
  get data() { if (!isCharacterData(this)) throw new TypeError('Illegal invocation'); return privateCharacterDataValue(this); }
  set data(v) { if (!isCharacterData(this)) throw new TypeError('Illegal invocation'); const text = v === null ? '' : `${v}`; this.__replace(0, privateCharacterDataValue(this).length, text); }
  // DOM "replace data": the one path every CharacterData mutation takes, so live ranges follow.
  __replace(offset, count, s) {
    const old = privateCharacterDataValue(this);
    if (liveRanges.length !== 0) liveData(this, offset, count, s.length);
    setPrivateCharacterDataValue(this, old.slice(0, offset) + s + old.slice(offset + count));
    notifyMutation(this, 'characterData', null, null, null, null, old);
  }
  get nodeValue() { return privateCharacterDataValue(this); }
  set nodeValue(v) { this.data = v == null ? '' : v; }
  get length() { return privateCharacterDataValue(this).length; }
  get textContent() { return privateCharacterDataValue(this); }
  set textContent(v) { this.data = v == null ? '' : v; }
  substringData(offset, count) {
    if (!isCharacterData(this)) throw new TypeError('Illegal invocation');
    if (arguments.length < 2) throw new TypeError('substringData requires two arguments');
    offset >>>= 0; count >>>= 0; offset = clampData(this, offset);
    return privateCharacterDataValue(this).substr(offset, Math.min(count, privateCharacterDataValue(this).length - offset));
  }
  appendData(s) {
    if (!isCharacterData(this)) throw new TypeError('Illegal invocation');
    if (arguments.length < 1) throw new TypeError('appendData requires an argument');
    s = `${s}`; this.__replace(privateCharacterDataValue(this).length, 0, s);
  }
  insertData(offset, s) {
    if (!isCharacterData(this)) throw new TypeError('Illegal invocation');
    if (arguments.length < 2) throw new TypeError('insertData requires two arguments');
    offset >>>= 0; s = `${s}`; this.__replace(clampData(this, offset), 0, s);
  }
  deleteData(offset, count) {
    if (!isCharacterData(this)) throw new TypeError('Illegal invocation');
    if (arguments.length < 2) throw new TypeError('deleteData requires two arguments');
    offset >>>= 0; count >>>= 0; offset = clampData(this, offset);
    this.__replace(offset, Math.min(count, privateCharacterDataValue(this).length - offset), '');
  }
  replaceData(offset, count, s) {
    if (!isCharacterData(this)) throw new TypeError('Illegal invocation');
    if (arguments.length < 3) throw new TypeError('replaceData requires three arguments');
    offset >>>= 0; count >>>= 0; s = `${s}`; offset = clampData(this, offset);
    this.__replace(offset, Math.min(count, privateCharacterDataValue(this).length - offset), s);
  }
  before(...nodes) { if (!isCharacterData(this)) throw new TypeError('Illegal invocation'); childBefore(this, nodes); }
  after(...nodes) { if (!isCharacterData(this)) throw new TypeError('Illegal invocation'); childAfter(this, nodes); }
  replaceWith(...nodes) { if (!isCharacterData(this)) throw new TypeError('Illegal invocation'); childReplaceWith(this, nodes); }
  remove() { if (!isCharacterData(this)) throw new TypeError('Illegal invocation'); const parent=privateParent(this);if(parent)cssOriginApply(METHOD.removeChild,parent,[this]); }
}

export class Text extends CharacterData {
  #textBrand;
  constructor(...args) {
    const ownerDocument = args[0], data = args[1];
    super(ownerDocument, data, args[2]);
    const realm = nodeCreationRealm(this);
    if (new.target === Text && realm) realmSetPrototype(this, realm.textPrototype);
  }
  static { isRuntimeText = value => value !== null && (typeof value === 'object' || typeof value === 'function') && #textBrand in value; }
  get nodeType() { return TEXT_NODE; }
  get nodeName() { return '#text'; }
  get assignedSlot() {
    const host = this.parentNode;
    if (!host || !host.__shadow || host.__shadow.mode === 'closed') return null;
    return findSlot(host.__shadow, '');
  }
  get wholeText() {
    let s = privateCharacterDataValue(this), n = this.previousSibling;
    while (n && isTextNode(n)) { s = n.data + s; n = n.previousSibling; }
    n = this.nextSibling;
    while (n && isTextNode(n)) { s += n.data; n = n.nextSibling; }
    return s;
  }
  // DOM "split a Text node": insert the new node, move live boundaries past the offset into
  // it, then truncate this node's data.
  splitText(offset) {
    if (arguments.length < 1) throw new TypeError('splitText requires an argument');
    offset = clampData(this, offset);
    const rest = privateCharacterDataValue(this).slice(offset);
    const realm = nodeCreationRealm(this);
    const node = this.nodeType === CDATA_SECTION_NODE ? new CDATASection(cdataToken, this.ownerDocument, rest, realm) : new Text(this.ownerDocument, rest, realm);
    const parent = this.parentNode;
    if (parent) {
      parent.insertBefore(node, this.nextSibling);
      if (liveRanges.length !== 0) liveSplit(this, offset, node, parent, nodeIndex(this));
    }
    this.__replace(offset, privateCharacterDataValue(this).length - offset, '');
    return node;
  }
  __clone(doc, _deep, importedRealm) {
    return new Text(doc, privateCharacterDataValue(this), importedRealm === undefined ? nodeCreationRealm(this) : importedRealm);
  }
}

const cdataToken = Symbol('CDATASection');
const isTextNode = (node) => node.nodeType === TEXT_NODE || node.nodeType === CDATA_SECTION_NODE;
export class CDATASection extends Text {
  #cdataBrand;
  static { runtimeCdataBrand = value => value !== null && (typeof value === 'object' || typeof value === 'function') && #cdataBrand in value; }
  constructor(...args) {
    const token = args[0], ownerDocument = args[1], data = args[2];
    if (token !== cdataToken) throw new TypeError('Illegal constructor');
    super(ownerDocument, data, args[3]);
    const realm = nodeCreationRealm(this);
    if (new.target === CDATASection && realm) realmSetPrototype(this, realm.cdataPrototype);
  }
  get nodeType() { return CDATA_SECTION_NODE; }
  get nodeName() { return '#cdata-section'; }
  __clone(doc, _deep, importedRealm) {
    return new CDATASection(cdataToken, doc, privateCharacterDataValue(this), importedRealm === undefined ? nodeCreationRealm(this) : importedRealm);
  }
}

export class Comment extends CharacterData {
  #commentBrand;
  static {runtimeCommentBrand=node=>#commentBrand in node;}
  get nodeType() { return COMMENT_NODE; }
  get nodeName() { return '#comment'; }
  __clone(doc, _deep, importedRealm) { return applyNodeCreationRealm(new Comment(doc, privateCharacterDataValue(this)), importedRealm === undefined ? nodeCreationRealm(this) : importedRealm); }
}

const processingInstructionToken = Symbol('ProcessingInstruction');
// XML Name per https://www.w3.org/TR/xml/#NT-Name; the U+FFFD exception is
// deliberately shared with Chrome 158.0.8127.88 (see the deviation registry).
const processingInstructionName = /^[:A-Z_a-z\u00c0-\u00d6\u00d8-\u00f6\u00f8-\u02ff\u0370-\u037d\u037f-\u1fff\u200c-\u200d\u2070-\u218f\u2c00-\u2fef\u3001-\udfff\uf900-\ufdcf\ufdf0-\ufffd\u{10000}-\u{effff}][:A-Z_a-z\u00c0-\u00d6\u00d8-\u00f6\u00f8-\u02ff\u0370-\u037d\u037f-\u1fff\u200c-\u200d\u2070-\u218f\u2c00-\u2fef\u3001-\udfff\uf900-\ufdcf\ufdf0-\ufffd\u{10000}-\u{effff}\-\.0-9\u00b7\u0300-\u036f\u203f-\u2040]*$/u;
const processingInstructionOrdinalName = /^[:A-Z_a-z\u00aa\u00ba][:A-Z_a-z\u00aa\u00ba0-9.\-]*$/u;
const processingInstructionProfileCases=[['😀','pi-emoji-target'],['\u{effff}','pi-upper-plane-target'],['A‿','pi-legacy-connector'],['ʳA','pi-legacy-modifier'],['֑A.B','pi-legacy-hebrew-mark'],['िA','pi-legacy-devanagari-mark'],['⃣A','pi-legacy-enclosing-mark'],['AⅦ','pi-legacy-letter-number'],['豈','pi-legacy-compatibility']];
// Captured intrinsics keep page prototype edits out of pseudo-attribute parsing.
const piApply = Reflect.apply, piExec = RegExp.prototype.exec;
const piCodePointAt = String.prototype.codePointAt, piIndexOf = String.prototype.indexOf, piSlice = String.prototype.slice;
const piFromCodePoint = String.fromCodePoint;
const piDefine = Object.defineProperty;
function piAppend(array, value) { piDefine(array, array.length, { __proto__:null, value, writable: true, enumerable: true, configurable: true }); }
function piRemove(array, index) { for (let i = index; i + 1 < array.length; i++) array[i] = array[i + 1]; array.length--; }
const piHasOwn = Object.hasOwn, piSet = Set, piSetHas = Set.prototype.has, piSetAdd = Set.prototype.add, piParseInt = parseInt;
const piCall = (fn, receiver, ...args) => piApply(fn, receiver, args);
let rehomeProcessingInstruction;
// Parse the entire XML PseudoAtts production, or return no attributes.
const pseudoName = new RegExp(processingInstructionName.source.slice(1, -1), 'uy');
const pseudoSpace = c => c === ' ' || c === '\t' || c === '\n' || c === '\r';
function pseudoXmlCharacter(cp) {
  return cp === 9 || cp === 10 || cp === 13 || (cp >= 32 && cp <= 0xd7ff) || (cp >= 0xe000 && cp <= 0xfffd) || (cp >= 0x10000 && cp <= 0x10ffff);
}
function pseudoReference(ref) {
  const entities = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'" };
  if (piHasOwn(entities, ref)) return entities[ref];
  const digits = piCall(piExec, /^#([0-9]+)$/, ref) || piCall(piExec, /^#x([0-9a-fA-F]+)$/, ref);
  if (!digits) return null;
  const n = piParseInt(digits[1], ref[1] === 'x' ? 16 : 10);
  return pseudoXmlCharacter(n) ? piFromCodePoint(n) : null;
}
function pseudoLiteral(cp, spec) {
  return !spec && (cp === 9 || cp === 10 || cp === 13) ? ' ' : piFromCodePoint(cp);
}
function pseudoValue(raw, spec) {
  let value = '';
  for (let i = 0; i < raw.length;) {
    const cp = piCall(piCodePointAt, raw, i);
    if (!pseudoXmlCharacter(cp) || cp === 60) return null;
    if (cp !== 38) { value += pseudoLiteral(cp, spec); i += cp > 0xffff ? 2 : 1; continue; }
    const end = piCall(piIndexOf, raw, ';', i + 1);
    if (end < 0) return null;
    const decoded = pseudoReference(piCall(piSlice, raw, i + 1, end));
    if (decoded === null) return null;
    value += decoded;
    i = end + 1;
  }
  return value;
}
function finishPseudoAttributes(attrs,standardOrder) { return standardOrder ? attrs : orderPiAttributes(attrs); }
function skipPseudoSpace(data, i) { while (pseudoSpace(data[i])) i++; return i; }
function pseudoTerminator(data, i) { return data[i] === '>' || (data[i] === '/' && data[i + 1] === '>'); }
function parsePseudoAttribute(data, i, spec, names) {
  pseudoName.lastIndex = i;
  const match = piCall(piExec, pseudoName, data);
  if (!match || piCall(piSetHas, names, match[0])) return null;
  const name = match[0]; piCall(piSetAdd, names, name);
  i = skipPseudoSpace(data, pseudoName.lastIndex);
  if (data[i++] !== '=') return null;
  i = skipPseudoSpace(data, i);
  const quote = data[i++];
  if (quote !== '"' && quote !== "'") return null;
  const end = piCall(piIndexOf, data, quote, i);
  if (end < 0) return null;
  const value = pseudoValue(piCall(piSlice, data, i, end), spec);
  if (value === null) return null;
  return [name, value, end + 1];
}
function finishTerminatedPseudoAttributes(attrs, standardOrder, strictTerminator) { return strictTerminator ? [] : finishPseudoAttributes(attrs,standardOrder); }
function parsePseudoAttributes(data, spec, standardOrder, strictTerminator) {
  if (piCall(piExec, /[\ud800-\udfff]/u, data) !== null) return [];
  const attrs = [], names = new piSet();
  let i = skipPseudoSpace(data, 0);
  while (i < data.length) {
    // DOM-DEVIATION:pi-attribute-trailing-markup: Chrome accepts a terminating > or />.
    if (pseudoTerminator(data, i)) return finishTerminatedPseudoAttributes(attrs,standardOrder,strictTerminator);
    const parsed = parsePseudoAttribute(data, i, spec, names);
    if (parsed === null) return [];
    piAppend(attrs, [parsed[0], parsed[1]]); i = parsed[2];
    if (pseudoTerminator(data, i)) return strictTerminator ? [] : finishPseudoAttributes(attrs,standardOrder);
    if (i < data.length && !pseudoSpace(data[i])) return [];
    i = skipPseudoSpace(data, i);
  }
  // DOM-DEVIATION:pi-attribute-reparse-order: Chrome enumerates hash buckets.
  return finishPseudoAttributes(attrs,standardOrder);
}
function pseudoSpecialSpace(c, xml) {
  if (xml) {
    if (c === '\t') return '&#9;';
    if (c === '\n') return '&#10;';
    if (c === '\r') return '&#13;';
  } else if (c === '\u00a0') return '&nbsp;';
  return c;
}
function pseudoEscapedCharacter(c, xml, spec) {
  if (c === '&') return '&amp;';
  if (c === '<') return '&lt;';
  if (c === '>') return '&gt;';
  if (c === '"') return '&quot;';
  return spec ? c : pseudoSpecialSpace(c, xml);
}
function serializePseudoAttributes(attrs, xml, spec) {
  let out = '';
  for (let i = 0; i < attrs.length; i++) {
    if (i) out += ' ';
    out += `${attrs[i][0]}="`;
    const value = attrs[i][1];
    for (let j = 0; j < value.length; j++) out += pseudoEscapedCharacter(value[j], xml, spec);
    out += '"';
  }
  return out;
}
function pseudoAttributeIndex(attrs,name) {
  let i = 0; while (i < attrs.length && attrs[i][0] !== name) i++;
  return i === attrs.length ? -1 : i;
}
function togglePseudoAttribute(attrs,name,i,force) {
  if (i < 0 && (force === undefined || !!force)) { piAppend(attrs, [name, '']); return true; }
  if (i >= 0 && (force === undefined || !force)) { piRemove(attrs, i); return true; }
  return false;
}
function ordinalProcessingInstructionKey(character,i) {
  return character==='ª' ? (i===0?'pi-feminine-target':'pi-feminine-continuation') : character==='º' ? (i===0?'pi-masculine-start':'pi-masculine-continuation') : null;
}
function validOrdinalProcessingInstructionTarget(document,target) {
      let valid=true;
      for(let i=0;i<target.length;i++) {
        const key=ordinalProcessingInstructionKey(target[i],i);
        if(key&&documentUsesStandard(document,key)) valid=false;
      }
  return valid;
}
function assertProcessingInstructionData(valid,target,data) {
  if (!valid || /[\ud800-\udfff]/u.test(target) || data.includes('?>')) throw domError('InvalidCharacterError', 'Invalid processing instruction');
}
function validProcessingInstructionTarget(document,target) {
    let valid = processingInstructionName.test(target);
    if (!valid && processingInstructionOrdinalName.test(target)) {
      valid=validOrdinalProcessingInstructionTarget(document,target);
    }

    for(let i=0;i<processingInstructionProfileCases.length;i++) if(target===processingInstructionProfileCases[i][0]&&!documentUsesStandard(document,processingInstructionProfileCases[i][1])) valid=false;
    if(piCall(piExec,/\ufffd/u,target)!==null&&!documentUsesStandard(document,'pi-replacement-character')) valid=false;
  return valid;
}
function pseudoAttributeName(name) {
  if (!name || piCall(piExec, /[\0\t\n\f\r />=]/, name) !== null) throw domError('InvalidCharacterError', 'Invalid attribute name');
}
export class ProcessingInstruction extends CharacterData {
  #target;
  #owner;
  #attrs = null;
  #attrsMode;
  static {privatePiTarget=node=>node.#target;runtimePiBrand=node=>#target in node; rehomeProcessingInstruction = (node, doc) => { if (#target in node) node.#owner = doc; }; }
  constructor(...args) {
    const token = args[0], ownerDocument = args[1], target = args[2], data = args[3];
    if (token !== processingInstructionToken) throw new TypeError('Illegal constructor');
    super(ownerDocument, data); this.#target = target; this.#owner = ownerDocument;
  }
  get target() { return this.#target; }
  get nodeType() { return PROCESSING_INSTRUCTION_NODE; }
  get nodeName() { return this.#target; }
  __replace(offset, count, value) { this.#attrs = null; super.__replace(offset, count, value); }
  #attributes() {
    const mode = documentConformance(this.#owner);
    if (this.#attrs === null || this.#attrsMode !== mode) {
      this.#attrs = parsePseudoAttributes(privateCharacterDataValue(this), documentUsesStandard(this.#owner,'pi-attribute-values'), documentUsesStandard(this.#owner,'pi-attribute-reparse-order'), documentUsesStandard(this.#owner,'pi-attribute-trailing-markup')); this.#attrsMode = mode;
    }
    return this.#attrs;
  }
  // DOM-DEVIATION:pi-attribute-range: Chrome leaves Range boundaries unchanged.
  #write(attrs) {
    const old = privateCharacterDataValue(this);
    const serialized = serializePseudoAttributes(attrs, !isHtmlDocument(this.#owner), documentUsesStandard(this.#owner,'pi-attribute-values'));
    if (documentUsesStandard(this.#owner,'pi-attribute-range')) liveData(this, 0, old.length, serialized.length);
    setPrivateCharacterDataValue(this, serialized);
    this.#attrs = attrs; this.#attrsMode = documentConformance(this.#owner);
    notifyMutation(this, 'characterData', null, null, null, null, old, null, null, this.#owner);
  }
  hasAttributes() { return this.#attributes().length !== 0; }
  getAttributeNames() {
    const attrs = this.#attributes(), names = [];
    for (let i = 0; i < attrs.length; i++) piAppend(names, attrs[i][0]);
    return names;
  }
  getAttribute(name) {
    if (!(#target in this)) throw new TypeError('Illegal invocation');
    if (arguments.length < 1) throw new TypeError('Name required');
    name = `${name}`;
    const attrs = this.#attributes();
    for (let i = 0; i < attrs.length; i++) if (attrs[i][0] === name) return attrs[i][1];
    return null;
  }
  hasAttribute(name) {
    if (!(#target in this)) throw new TypeError('Illegal invocation');
    if (arguments.length < 1) throw new TypeError('Name required');
    name = `${name}`;
    const attrs = this.#attributes();
    for (let i = 0; i < attrs.length; i++) if (attrs[i][0] === name) return true;
    return false;
  }
  setAttribute(name, value) {
    if (!(#target in this)) throw new TypeError('Illegal invocation');
    if (arguments.length < 2) throw new TypeError('Name and value required');
    name = `${name}`; value = `${value}`; pseudoAttributeName(name);
    const attrs = this.#attributes();
    let i = 0; while (i < attrs.length && attrs[i][0] !== name) i++;
    if (i < attrs.length) attrs[i][1] = value; else piAppend(attrs, [name, value]);
    this.#write(attrs);
  }
  removeAttribute(name) {
    if (!(#target in this)) throw new TypeError('Illegal invocation');
    if (arguments.length < 1) throw new TypeError('Name required');
    name = `${name}`;
    const attrs = this.#attributes();
    let i = 0; while (i < attrs.length && attrs[i][0] !== name) i++;
    if (i === attrs.length) i = -1;
    if (i >= 0) { piRemove(attrs, i); this.#write(attrs); }
  }
  // DOM-DEVIATION:pi-toggle-return: Chrome returns undefined.
  toggleAttribute(name, force = undefined) {
    if (!(#target in this)) throw new TypeError('Illegal invocation');
    if (arguments.length < 1) throw new TypeError('Name required');
    name = `${name}`; pseudoAttributeName(name);
    const attrs = this.#attributes();
    const i = pseudoAttributeIndex(attrs,name);
    if (togglePseudoAttribute(attrs,name,i,force)) this.#write(attrs);
    if (documentUsesStandard(this.#owner,'pi-toggle-return')) return force === undefined ? i < 0 : !!force;
  }
  __clone(doc, _deep, importedRealm) { return applyNodeCreationRealm(new ProcessingInstruction(processingInstructionToken, doc, this.#target, privateCharacterDataValue(this)), importedRealm === undefined ? nodeCreationRealm(this) : importedRealm); }
}

for (const name of ['hasAttributes', 'getAttributeNames', 'getAttribute', 'hasAttribute', 'setAttribute', 'removeAttribute', 'toggleAttribute']) {
  Object.defineProperty(ProcessingInstruction.prototype, name, { enumerable: true });
}

export class DocumentType extends Node {
  #documentTypeBrand;
  #identity;
  get name() { return this.#identity.name; }
  get publicId() { return this.#identity.publicId; }
  get systemId() { return this.#identity.systemId; }
  static { privateDoctypeIdentity = node => node.#identity; isDocumentType = value => value !== null && (typeof value === 'object' || typeof value === 'function') && #documentTypeBrand in value; }
  constructor(ownerDocument, name, publicId, systemId) {
    super(ownerDocument);
    this.#identity = {__proto__:null,name,publicId:publicId || '',systemId:systemId || ''};
  }
  get nodeType() { return DOCUMENT_TYPE_NODE; }
  get nodeName() { return this.name; }
  before(...nodes) { if (!isDocumentType(this)) throw new TypeError('Illegal invocation'); childBefore(this, nodes); }
  after(...nodes) { if (!isDocumentType(this)) throw new TypeError('Illegal invocation'); childAfter(this, nodes); }
  replaceWith(...nodes) { if (!isDocumentType(this)) throw new TypeError('Illegal invocation'); childReplaceWith(this, nodes); }
  remove() { if (!isDocumentType(this)) throw new TypeError('Illegal invocation'); const parent=privateParent(this);if(parent)cssOriginApply(METHOD.removeChild,parent,[this]); }
  __clone(doc, _deep, importedRealm) { return applyNodeCreationRealm(new DocumentType(doc, this.#identity.name, this.#identity.publicId, this.#identity.systemId), importedRealm === undefined ? nodeCreationRealm(this) : importedRealm); } // turbo-dom#35
}

// InsertAdjacent uses ASCII case-insensitive positions.
const adjacentLower = String.prototype.toLowerCase;
function adjacentPosition(text) {
  for (let i=0;i<text.length;i++) if (cssOriginApply(classCodeAt,text,[i]) > 127) throw domError('SyntaxError', 'Invalid position');
  const value = cssOriginApply(adjacentLower,text,[]);
  if (value !== 'beforebegin' && value !== 'afterbegin' && value !== 'beforeend' && value !== 'afterend') throw domError('SyntaxError', 'Invalid position');
  return value;
}
function insertAdjacentNode(element, position, node) {
  const parent = element.parentNode;
  switch (position) {
    case 'beforebegin': if (!parent) return null; parent.insertBefore(node, element); break;
    case 'afterbegin': element.insertBefore(node, element.firstChild); break;
    case 'beforeend': element.appendChild(node); break;
    case 'afterend': if (!parent) return null; parent.insertBefore(node, element.nextSibling); break;
  }
  return node;
}

// ------------------------------------------------------------ Element ----
const classListOwners = new WeakMap();
const classListCache = new WeakMap();
const attributeTokenCache = new WeakMap();
const tokenListToken = {};
const TokenListTypeError=TypeError;
const tokenListObjectPrototype=Object.prototype,tokenListFunctionPrototype=Function.prototype;
const tokenElementToken = {}, svgAnchorToken = {};
const tokenElementConstructors = new WeakSet();
const ClassListProxy = Proxy;
let classListGetAttribute, classListSetAttribute;
function classListOwner(list) {
  const state = cssOriginApply(controlStateGet, classListOwners, [list]);
  if (!state) throw new TokenListTypeError('Illegal invocation');
  return state.owner;
}
function tokenListState(list) {
  const state = cssOriginApply(controlStateGet, classListOwners, [list]);
  if (!state) throw new TokenListTypeError('Illegal invocation');
  return state;
}
function tokenListRaw(list) {
  const state=tokenListState(list);
  return cssOriginApply(classListGetAttribute,state.owner,[null,state.attribute]) || '';
}
function tokenListStandardPolicy(list) {
  return documentUsesStandard(privateOwner(tokenListState(list).owner),'tokenlist-native-mutation-quirks');
}
function tokenListInterface(owner, namespace, name) {
  if (!cssNativeElementBrand(owner) || collectionElementNamespace(owner)!==namespace || formControlName(owner)!==name) throw new TypeError('Illegal invocation');
}
function tokenListFor(owner, attribute, supported) {
  let cache=cssOriginApply(controlStateGet,attributeTokenCache,[owner]);
  if(!cache){cache={__proto__:null};cssOriginApply(controlStateSet,attributeTokenCache,[owner,cache]);}
  if(!cache[attribute])cache[attribute]=new DOMTokenList(tokenListToken,owner,attribute,supported);
  return cache[attribute];
}
const tokenListFromCharCode=String.fromCharCode;
function tokenListLower(value) {
  let result='';for(let i=0;i<value.length;i++){const code=cssOriginApply(classListCharCode,value,[i]);result+=code>=65&&code<=90?tokenListFromCharCode(code+32):value[i];}return result;
}
function emptyReplacementTokens(tokens) { return !tokens[0].length || !tokens[1].length; }
function classListIndexKey(key) { return typeof key === 'string' && key.length > 0 && key.length <= 10; }
function classListIndex(key) {
  if (!classListIndexKey(key)) return -1;
  if (key.length > 1 && key[0] === '0') return -1;
  let value = 0;
  for (let i=0;i<key.length;i++) {
    const code = cssOriginApply(classListCharCode,key,[i]);
    if (code < 48 || code > 57) return -1;
    value = value * 10 + code - 48;
  }
  return value < 4294967295 ? value : -1;
}
const classListReflectGet = Reflect.get, classListReflectHas = Reflect.has, classListReflectOwnKeys = Reflect.ownKeys;
const classListReflectDescriptor = Reflect.getOwnPropertyDescriptor, classListReflectDelete = Reflect.deleteProperty;
const classListReflectDefine = Reflect.defineProperty, classListReflectSet = Reflect.set;
const ClassListSet = Set, classListSetHas = Set.prototype.has, classListSetAdd = Set.prototype.add;
const classListJoin = Array.prototype.join, classListCharCode = String.prototype.charCodeAt, classListSlice = String.prototype.slice;
function classListPush(list, value) { cssOriginDefine(list, list.length, {__proto__:null,value,writable:true,enumerable:true,configurable:true}); }
function classListFind(list, value) { for (let i=0;i<list.length;i++) if (list[i] === value) return i; return -1; }
function classListSpace(code) { return code === 9 || code === 10 || code === 12 || code === 13 || code === 32; }
function classListRead(list) {
  const value = tokenListRaw(list);
  const result = [], seen = new ClassListSet(); let start = 0;
  for (let i=0;i<=value.length;i++) {
    if (i !== value.length && !classListSpace(cssOriginApply(classListCharCode,value,[i]))) continue;
    if (i > start) { const token = cssOriginApply(classListSlice,value,[start,i]); if (!cssOriginApply(classListSetHas,seen,[token])) { cssOriginApply(classListSetAdd,seen,[token]); classListPush(result,token); } }
    start = i+1;
  }
  return result;
}
function classListWrite(list, tokens) {
  const state=tokenListState(list);
  // DOM-DEVIATION:tokenlist-empty-update: Chrome writes an absent empty attribute.
  if(!tokens.length && documentUsesStandard(privateOwner(state.owner),'tokenlist-empty-update') && cssOriginApply(classListGetAttribute,state.owner,[null,state.attribute])===null)return;
  cssOriginApply(classListSetAttribute,state.owner,[null,state.attribute,cssOriginApply(classListJoin,tokens,[' '])]);
}
function classListConvert(values) {
  const converted = [];
  for (let i=0;i<values.length;i++) classListPush(converted,`${values[i]}`);
  return converted;
}
function classListValidate(token) {
  if (!token.length) throw domError('SyntaxError', 'Token must not be empty');
  for (let i=0;i<token.length;i++) if (classListSpace(cssOriginApply(classListCharCode,token,[i]))) throw domError('InvalidCharacterError', 'Token must not contain ASCII whitespace');
}
function classListRequired(count, needed) { if (count < needed) throw new TokenListTypeError('Token argument required'); }
function classListFor(owner) {
  if (!cssNativeElementBrand(owner)) throw new TypeError('Illegal invocation');
  let list = cssOriginApply(controlStateGet,classListCache,[owner]);
  if (!list) { list = new DOMTokenList(tokenListToken,owner,'class',null); cssOriginApply(controlStateSet,classListCache,[owner,list]); }
  return list;
}
const classListProxy = {
  __proto__: null,
  get(target, key, receiver) {
    const index = classListIndex(key);
    if (index >= 0) { const list=classListRead(target); if(index<list.length)return list[index]; }
    return classListReflectGet(target, key, receiver);
  },
  has(target, key) {
    const index = classListIndex(key);
    return index >= 0 && index < classListRead(target).length || classListReflectHas(target, key);
  },
  ownKeys(target) {
    const tokens=classListRead(target), own=classListReflectOwnKeys(target), result=[];
    for (let i=0;i<tokens.length;i++) classListPush(result,`${i}`);
    for (let i=0;i<own.length;i++) classListPush(result,own[i]);
    return result;
  },
  getOwnPropertyDescriptor(target, key) {
    const index = classListIndex(key);
    if (index >= 0) {
      const list = classListRead(target);
      return index < list.length ? {__proto__:null, value:list[index], writable:false, enumerable:true, configurable:true} : undefined;
    }
    const descriptor=classListReflectDescriptor(target, key);
    return descriptor ? {__proto__:null, ...descriptor} : undefined;
  },
  preventExtensions() { return false; },
  deleteProperty(target, key) { const index = classListIndex(key); return index >= 0 ? index >= classListRead(target).length : classListReflectDelete(target, key); },
  defineProperty(target, key, descriptor) { return classListIndex(key) >= 0 ? false : classListReflectDefine(target, key, descriptor); },
  set(target, key, value, receiver) {
    if (classListIndex(key) >= 0) return !tokenListStandardPolicy(target);
    return classListReflectSet(target, key, value, receiver);
  },
};
export class DOMTokenList {
  constructor(...args) {
    const token=args[0],el=args[1],attribute=args[2],supported=args[3];
    if(token!==tokenListToken)throw new TokenListTypeError('Illegal constructor');
    // A retained list must not read a reused document buffer after reset.
    ensureElementAttributes(el);
    const state={__proto__:null,owner:el,attribute,supported};
    cssOriginApply(controlStateSet, classListOwners, [this, state]);
    const prototype=nodeCreationRealm(el)?.tokenListPrototype??DOMTokenList.prototype;
    realmSetPrototype(this,prototype);
    const host=nativeTokenListHost(privateOwner(el));
    // DOM-DEVIATION:tokenlist-native-mutation-quirks: Chrome quietly accepts Reflect mutations, but throws for strict writes.
    const proxy = host ? createNativeTokenList(host,prototype,this,classListRead,classListIndex,tokenListStandardPolicy) : new ClassListProxy(this, classListProxy);
    cssOriginApply(controlStateSet, classListOwners, [proxy, state]);
    return proxy;
  }
  __list() { return classListRead(this); }
  __set(list) { classListWrite(this, list); }
  contains(token) {
    classListOwner(this); classListRequired(arguments.length,1);
    token = `${token}`;
    return classListFind(classListRead(this),token) >= 0;
  }
  add(...tokens) {
    classListOwner(this); tokens=classListConvert(tokens);
    for (let i=0;i<tokens.length;i++) classListValidate(tokens[i]);
    const list=classListRead(this), seen=new ClassListSet();
    for (let i=0;i<list.length;i++) cssOriginApply(classListSetAdd,seen,[list[i]]);
    for (let i=0;i<tokens.length;i++) if (!cssOriginApply(classListSetHas,seen,[tokens[i]])) { cssOriginApply(classListSetAdd,seen,[tokens[i]]); classListPush(list,tokens[i]); }
    classListWrite(this,list);
  }
  remove(...tokens) {
    classListOwner(this); tokens=classListConvert(tokens);
    for (let i=0;i<tokens.length;i++) classListValidate(tokens[i]);
    const list=classListRead(this), result=[], removed=new ClassListSet();
    const state=tokenListState(this);
    if (tokens.length && cssOriginApply(classListGetAttribute,state.owner,[null,state.attribute]) === null) return;
    for (let i=0;i<tokens.length;i++) cssOriginApply(classListSetAdd,removed,[tokens[i]]);
    for (let i=0;i<list.length;i++) if (!cssOriginApply(classListSetHas,removed,[list[i]])) classListPush(result,list[i]);
    classListWrite(this,result);
  }
  toggle(token, force) {
    classListOwner(this); classListRequired(arguments.length,1);
    token=`${token}`; classListValidate(token);
    const list=classListRead(this), index=classListFind(list,token);
    if (index < 0) {
      if (force !== undefined && !force) return false;
      classListPush(list,token); classListWrite(this,list); return true;
    }
    if (force !== undefined && !!force) return true;
    const result=[]; for (let i=0;i<list.length;i++) if (i!==index) classListPush(result,list[i]);
    classListWrite(this,result); return false;
  }
  replace(oldToken, newToken) {
    classListOwner(this); classListRequired(arguments.length,2);
    const tokens=classListConvert([oldToken,newToken]);
    if (emptyReplacementTokens(tokens)) throw domError('SyntaxError', 'Token must not be empty');
    classListValidate(tokens[0]); classListValidate(tokens[1]);
    const list=classListRead(this), index=classListFind(list,tokens[0]);
    if (index < 0) return false;
    const result=[], existing=classListFind(list,tokens[1]);
    const position=existing >= 0 && existing < index ? existing : index;
    for (let i=0;i<list.length;i++) {
      if (i===position) classListPush(result,tokens[1]);
      else if (i!==index && i!==existing) classListPush(result,list[i]);
    }
    classListWrite(this,result); return true;
  }
  get length() { return classListRead(this).length; }
  item(i) { classListOwner(this); classListRequired(arguments.length,1); const index=i >>> 0, list=classListRead(this); return index < list.length ? list[index] : null; }
  get value() { return tokenListRaw(this); }
  set value(value) { const state=tokenListState(this); const text = `${value}`; cssOriginApply(classListSetAttribute, state.owner, [null, state.attribute, text]); }
  supports(token) {
    const state=tokenListState(this);classListRequired(arguments.length,1);token=`${token}`;
    if(state.supported===null)throw new TokenListTypeError('This attribute has no supported tokens');
    return classListFind(state.supported,tokenListLower(token))>=0;
  }
  toString() { return tokenListRaw(this); }
}
for(const name of ['length','item','contains','add','remove','toggle','replace','supports','value','toString'])Object.defineProperty(DOMTokenList.prototype,name,{enumerable:true});
Object.defineProperty(DOMTokenList.prototype.toggle,'length',{value:1,configurable:true});
Object.defineProperty(DOMTokenList.prototype, Symbol.toStringTag, {value: 'DOMTokenList', configurable: true});
for (const name of ['keys', 'values', 'entries', 'forEach'])
  Object.defineProperty(DOMTokenList.prototype, name, {value:Array.prototype[name], writable:true, enumerable:true, configurable:true});
Object.defineProperty(DOMTokenList.prototype, Symbol.iterator, {value:Array.prototype.values, writable:true, configurable:true});

// Keep the existing Attr snapshot reads while routing writes through the same
// conversion, mutation and lifecycle hooks as setAttribute.
const attributeSnapshotCache = new WeakMap();
const attrState = new WeakMap();
const attributeStateGet = WeakMap.prototype.get, attributeStateSet = WeakMap.prototype.set;
const attrToken = Symbol('Attr');
function attributeState(attr) { return cssOriginApply(controlStateGet, attrState, [attr]); }
function attributeStateName(state) { return state.prefix ? `${state.prefix}:${state.localName}` : state.localName; }
function attributeOwner(state) { return state.owner && attributeRowIndex(privateAttributeRows(state.owner), row => row === state.source) >= 0 ? state.owner : null; }
function qualifiedAttributeName(a) { return a.prefix ? `${a.prefix}:${a.name}` : a.name; }
function attributeNamespace(a) { return a.namespace ?? (a.prefix === 'xlink' ? 'http://www.w3.org/1999/xlink' : null); }
function normalizeAttributeNamespace(ns) { if (ns == null) return null; ns = `${ns}`; return ns === '' ? null : ns; }
const snapshotApply = Reflect.apply;
let snapshotSetAttribute, snapshotSetAttributeNS, snapshotRemoveAttributeNS, snapshotGetAttribute, snapshotGetAttributeNS, snapshotRemoveAttributeNode, namedAttributeIntrinsics,snapshotGetAttributeNode,snapshotGetAttributeNodeNS,snapshotSetAttributeNode,snapshotSetAttributeNodeNS;
export class Attr extends Node {
  constructor(token, document, source, owner = null) {
    if (token !== attrToken) throw new TypeError('Illegal constructor');
    super(document); cssOriginApply(controlStateSet, attrState, [this, {source, owner, localName:source.name, prefix:source.prefix || '', namespace:attributeNamespace(source)}]);
    cssOriginApply(controlStateSet, attributeSnapshotCache, [source, this]);
  }
  get nodeType() { if (!attributeState(this)) throw new TypeError('Illegal invocation'); return 2; }
  get name() { return attributeStateName(attributeState(this)); }
  get nodeName() { return attributeStateName(attributeState(this)); }
  get localName() { return attributeState(this).localName; }
  get prefix() { return attributeState(this).prefix || null; }
  get namespaceURI() { return attributeState(this).namespace; }
  get specified() { if (!attributeState(this)) throw new TypeError('Illegal invocation'); return true; }
  get ownerElement() { return attributeOwner(attributeState(this)); }
  get value() { return attributeState(this).source.value; }
  set value(value) { setAttributeValue(this,value); }
  get nodeValue() { return attributeState(this).source.value; }
  set nodeValue(value) { setAttributeValue(this,value == null ? '' : value); }
  get textContent() { return attributeState(this).source.value; }
  set textContent(value) { setAttributeValue(this,value == null ? '' : value); }
  __clone(doc) { const state = attributeState(this); return new Attr(attrToken, doc, cssNativeAttribute({name:state.localName,prefix:state.prefix,namespace:state.namespace,value:state.source.value})); }
}
function setAttributeValue(attr,value) {
  const state=attributeState(attr);
  if(!state) throw new TypeError('Illegal invocation');
  const serialized=`${value}`, {source}=state;
  let owner=attributeOwner(state);
  if(owner) { const before=owner; prepareDocumentBaseAttribute(owner,source.name,attributeNamespace(source)); owner=attributeOwner(state); if(owner && owner!==before) throw new TypeError('Attribute owner changed during URL conversion'); }
  if(owner) { const namespace=attributeNamespace(source), name=qualifiedAttributeName(source); if(namespace!==null) snapshotApply(snapshotSetAttributeNS,owner,[namespace,name,serialized]); else snapshotApply(snapshotSetAttribute,owner,[name,serialized]); }
  else source.value=serialized;
}
function attributeSnapshot(owner, source, prefixOverride) {
  const cached=cssOriginApply(controlStateGet,attributeSnapshotCache,[source]); if(cached) return cached;
  const attr=applyNodeCreationRealm(new Attr(attrToken,privateOwner(owner),source,owner),nodeCreationRealm(owner));
  if(prefixOverride!==undefined) attributeState(attr).prefix=prefixOverride;
  return attr;
}
const namespaceChildren = Node.prototype.__children;
const namespaceSeenCtor = WeakSet, namespaceSeenHas = WeakSet.prototype.has, namespaceSeenAdd = WeakSet.prototype.add;
const namespaceHasOwn = Object.hasOwn, namespaceAttrHas = WeakMap.prototype.has;
let namespaceBuildAttrs;
function namespaceOwnData(node, key) {
  const descriptor = cssOriginDescriptor(node, key);
  if (descriptor && !namespaceHasOwn(descriptor, 'value')) throw new TypeError('Invalid node storage');
  return descriptor?.value;
}
function namespaceLookupParent(node) {
  const parent = privateParent(node);
  return cssNativeElementBrand(parent) ? parent : null;
}
function namespaceLookupAttrs(element) { return ensureElementAttributes(element); }

function namespaceLookupRow(attrs,index) { return attrs[index]; }
function namespaceLookupAttrNamespace(attr) {
  const namespace = namespaceOwnData(attr, 'namespace');
  return namespace ?? (namespaceOwnData(attr, 'prefix') === 'xlink' ? 'http://www.w3.org/1999/xlink' : null);
}
function namespaceLookupStart(node) {
  if (cssNativeElementBrand(node)) return node;
  if (snapshotApply(namespaceAttrHas, attrState, [node])) return attributeOwner(attributeState(node));
  if (isRuntimeDocument(node)) {
    const children = snapshotApply(namespaceChildren, node, []);
    for (let i=0; i<children.length; i++) if (cssNativeElementBrand(children[i])) return children[i];
    return null;
  }
  return namespaceLookupParent(node);
}
function namespaceDeclaredPrefix(element,namespace) {
      const attrs = namespaceLookupAttrs(element);
      for (let i=0; i<attrs.length; i++) {
        const attr = namespaceLookupRow(attrs, i), name = namespaceOwnData(attr, 'name');
        if (namespaceLookupAttrNamespace(attr) === XMLNS_NS && namespaceOwnData(attr, 'prefix') === 'xmlns' && namespaceOwnData(attr, 'value') === namespace) return name;
      }
  return null;
}
function namespaceLookupPrefix(start,namespace) {
    const seen = new namespaceSeenCtor();
    for (let element = start; element; element = namespaceLookupParent(element)) {
      if (snapshotApply(namespaceSeenHas, seen, [element])) return null;
      snapshotApply(namespaceSeenAdd, seen, [element]);
      const prefix = namespaceOwnData(element, '__prefix') ?? null;
      if (prefix && nsUri(namespaceOwnData(element, '__ns')) === namespace) return prefix;
      const declared = namespaceDeclaredPrefix(element,namespace);
      if (declared !== null) return declared;
    }
    return null;
}
function namespaceDeclaredUri(element,prefix) {
    const attrs = namespaceLookupAttrs(element);
    const name = prefix === null ? 'xmlns' : prefix;
    const wantedPrefix = prefix === null ? '' : 'xmlns';
    for (let i=0; i<attrs.length; i++) {
      const attr = namespaceLookupRow(attrs, i);
      if (namespaceLookupAttrNamespace(attr) === XMLNS_NS && namespaceOwnData(attr, 'name') === name && namespaceOwnData(attr, 'prefix') === wantedPrefix) return {value:namespaceOwnData(attr, 'value') || null};
    }
  return null;
}
function namespaceLookupUri(element, prefix) {
  const seen = new namespaceSeenCtor();
  while (element) {
    if (snapshotApply(namespaceSeenHas, seen, [element])) return null;
    snapshotApply(namespaceSeenAdd, seen, [element]);
    if (prefix === 'xml') return XML_NS;
    if (prefix === 'xmlns') return XMLNS_NS;
    const namespace = nsUri(namespaceOwnData(element, '__ns'));
    if (namespace && (namespaceOwnData(element, '__prefix') ?? null) === prefix) return namespace;
    const declared = namespaceDeclaredUri(element,prefix);
    if (declared !== null) return declared.value;
    element = namespaceLookupParent(element);
  }
  return null;
}

function prepareAttributeNodeOwner(owner,state) {
  let previousOwner = attributeOwner(state);
  if (previousOwner && previousOwner !== owner) throw domError('InUseAttributeError', 'Attribute is already in use');
  prepareDocumentBaseAttribute(owner,state.source.name,attributeNamespace(state.source));
  previousOwner=attributeOwner(state);
  if(previousOwner && previousOwner!==owner) throw domError('InUseAttributeError','Attribute is already in use');
}
function replaceAttributeNodeRow(state,attrs,index,spec,previous) {
  state.source.name=state.localName; state.source.namespace=state.namespace;
  state.source.prefix=index>=0 && !spec ? attrs[index].prefix : state.prefix; // DOM-DEVIATION:attribute-node-prefix: Chrome retains the element slot prefix.
  if (index < 0) piAppend(attrs, state.source); else { attributeState(previous).owner=null; attrs[index] = state.source; }
}
function setAttributeNodeInternal(owner, attr) {
  if(!cssNativeElementBrand(owner)) throw new TypeError('Illegal invocation');
  const state = attributeState(attr);
  if (!state) throw new TypeError('Expected Attr');
  prepareAttributeNodeOwner(owner,state);
  const attrs = privateAttributeRows(owner) ?? (setPrivateAttributeRows(owner, buildElementAttributes(owner)));
  const index = attributeRowIndex(attrs, row => attributeNamespace(row) === state.namespace && row.name === state.localName);
  const spec=index>=0 && documentUsesStandard(privateOwner(owner),'attribute-node-prefix');
  const previous = index < 0 ? null : attributeSnapshot(owner,attrs[index],spec ? undefined : state.prefix);
  if (previous === attr) return attr;
  const old = previous ? attributeState(previous).source.value : null;
  replaceAttributeNodeRow(state,attrs,index,spec,previous);
  state.owner = owner; setPrivateOwner(attr, privateOwner(owner));
  resetNewlySelectable(owner, qualifiedAttributeName(state.source), old,attributeNamespace(state.source));
  notifyMutation(owner, 'attributes', null, null, null, state.source.name, old, null, attributeNamespace(state.source));
  return previous;
}

function attributeRowIndex(rows, match) { for (let i=0;i<rows.length;i++) if (match(rows[i])) return i; return -1; }
function attributeRowFind(rows, match) { const i=attributeRowIndex(rows, match); return i<0 ? undefined : rows[i]; }
function attributeRowRemove(rows, index) { const attr=cssOriginApply(controlStateGet,attributeSnapshotCache,[rows[index]]); if(attr) attributeState(attr).owner=null; for (let i=index;i<rows.length-1;i++) rows[i]=rows[i+1]; rows.length--; }
function qualifiedAttributeIndex(element,rows,name) {
  let first=-1;
  for(let i=0;i<rows.length;i++) if(qualifiedAttributeName(rows[i])===name) {
    if(!rows[i].prefix || documentUsesStandard(privateOwner(element),'attribute-null-namespace-priority')) return i; // DOM-DEVIATION:attribute-null-namespace-priority: Chrome prefers an unprefixed local-name match over a prefixed match.
    if(first<0) first=i;
  }
  return first;
}
function qualifiedAttributeRow(element,rows,name) { const index=qualifiedAttributeIndex(element,rows,name); return index<0 ? undefined : rows[index]; }
function attributeRowsMap(rows, convert) { const result=[]; for(let i=0;i<rows.length;i++) piAppend(result,convert(rows[i])); return result; }
function ensureElementAttributes(element) { return privateAttributeRows(element) ?? setPrivateAttributeRows(element, buildElementAttributes(element)); }
function attributeProjection() { const rows=privateAttributeRows(this); return rows===undefined ? undefined : cssNativeAttrs(rows); }
function ignoreAttributeProjection() {}

function asciiAttributeNameEqual(a,b) {
  if(a===b) return true;
  if(a.length!==b.length) return false;
  for(let i=0;i<a.length;i++) { let x=cssOriginApply(attributeNameCodeAt,a,[i]), y=cssOriginApply(attributeNameCodeAt,b,[i]); if(x>=65 && x<=90) x+=32; if(y>=65 && y<=90) y+=32; if(x!==y) return false; }
  return true;
}
const selectorDecodeFragment=decodeURIComponent;
export function selectorTargetElement(element){
  if(!cssNativeElementBrand(element))return false;
  const document=collectionElementDocument(element);
  if(!isRuntimeDocument(document))return false;
  let root=element;while(privateParent(root))root=privateParent(root);
  if(root!==document)return false;
  const url=documentURL(document),hash=url.indexOf('#');
  if(hash<0||hash===url.length-1)return false;
  const raw=url.slice(hash+1);let id;
  try{id=selectorDecodeFragment(raw);}catch{id=raw;}
  const target=cssOriginApply(selectorDocumentIdLookup,document,[id]);
  if(target)return target===element;
  return selectorNamedAnchor(document,id)===element;
}
function selectorNamedAnchor(document,id) {
  const anchors=cssOriginApply(selectorDocumentAnchors,document,['a']);
  for(const anchor of anchors)if(readPrivateElementPlainAttribute(anchor,'name')===id)return anchor;
  return null;
}
export function selectorForeignAttributeNameInsensitive(element) { const owner=privateOwner(element); return !collectionElementIsHtml(element) && isHtmlDocument(owner) && !documentUsesStandard(owner,'foreign-attribute-selector-case'); } // DOM-DEVIATION:foreign-attribute-selector-case: Chrome folds foreign attribute names in HTML.
function readPrivateFoldedAttribute(element,name) {
  const rows=ensureElementAttributes(element);
  for(let i=0;i<rows.length;i++){const row=rows[i];if(asciiAttributeNameEqual(row.name,name)&&row.prefix===''&&row.namespace==null)return row.value;}
  return null;
}
export function readPrivateElementPlainAttribute(element,name,fold=false) {
  if(fold)return readPrivateFoldedAttribute(element,name);
  const rows=privateAttributeRows(element);if(rows===undefined)return lazyElementAttribute(element,name,treeBufferAttrGetPlain);
  for(let i=0;i<rows.length;i++){const row=rows[i];if(row.name===name&&row.prefix===''&&row.namespace==null)return row.value;}
  return null;
}
function matchesPrivateFoldedAttribute(element,name,operation,wanted,ci) {
  const rows=ensureElementAttributes(element);
  for(let i=0;i<rows.length;i++)if(asciiAttributeNameEqual(rows[i].name,name)&&matchAttributeValue(operation,rows[i].value,wanted,ci))return true;
  return false;
}
export function matchesPrivateElementAttributeValue(element,name,operation,wanted,ci,fold=false) {
  if(fold)return matchesPrivateFoldedAttribute(element,name,operation,wanted,ci);
  const rows=ensureElementAttributes(element);
  for(let i=0;i<rows.length;i++)if(rows[i].name===name&&matchAttributeValue(operation,rows[i].value,wanted,ci))return true;
  return false;
}
export function readPrivateElementAttributeCount(element) {
  const rows=privateAttributeRows(element); if(rows!==undefined) return rows.length;
  const index=privateAttributeIndex(element), owner=privateOwner(element), buffer=owner && privateBuffer(owner);
  return index>=0 && buffer ? cssOriginApply(treeBufferAttributeCount,buffer,[index]) : 0;
}
export function readPrivateElementAttributes(element) { return privateAttributeSnapshot(element); }
export function nativeCssNodeKind(node) {
  if(!cssNativeNodeBrand(node))return null;
  if(cssNativeElementBrand(node))return 'element';
  if(isRuntimeText(node))return 'text';
  if(runtimeCommentBrand(node)||runtimePiBrand(node))return 'comment';
  if(isDocumentType(node))return 'doctype';
  if(isRuntimeShadowRoot(node))return 'shadow';
  if(isRuntimeFragment(node))return 'fragment';
  return null;
}
export function readPrivateElementNamespace(element) { return nsUri(collectionElementNamespace(element)); }
function lazyElementAttribute(element, name, reader, absent = null) {
  const index = privateAttributeIndex(element), owner = privateOwner(element), buffer = owner && privateBuffer(owner);
  return index >= 0 && buffer ? cssOriginApply(reader, buffer, [index, name]) : absent;
}
function parsedElementAttributes(element, source) {
  const rows=cssNativeAttrs(source), foreign=collectionElementNamespace(element)!=='';
  for(let i=0;i<rows.length;i++) {
    const row=rows[i];
    if(row.prefix==='xmlns' || (foreign && row.prefix==='' && row.name==='xmlns')) row.namespace=XMLNS_NS;
    else if(row.prefix==='xml') row.namespace=XML_NS;
    else if(row.prefix==='xlink') row.namespace='http://www.w3.org/1999/xlink';
  }
  return rows;
}
function buildElementAttributes(element) {
  const index = privateAttributeIndex(element), owner = privateOwner(element), buffer = owner && privateBuffer(owner);
  return index>=0 && buffer ? parsedElementAttributes(element,cssOriginApply(treeBufferAttrs,buffer,[index])) : cssNativeArray();
}

const templateElements = new WeakSet();
let rehomeCollectionElement;
function customElementTarget(target) {
  return target !== Element && target !== HTMLElement && target !== SVGElement && target !== MathMLElement && target !== HTMLInputElement && target !== HTMLTextAreaElement && target !== HTMLAnchorElement && target !== XmlInternalTarget && !cssOriginApply(cssOriginHas,tokenElementConstructors,[target]);
}
export class Element extends Node {
  #textState;
  #formName;
  #attributeIndex = -1;
  #attributeRows;
  #attributeSnapshot;
  #attributesMap;
  #prefix = null;
  #localName; #shadowRoot = null;
  get localName() { return this.#localName; }
  get shadowRoot() { return this.#shadowRoot; }
  __ns; __attrIdx; __content;
  __childNodesList; __childrenList; __qaCache; __qsCache; __computedStyle; __shadow; __sheet;
  static {
    setPrivateShadowRoot = (element,root) => { element.#shadowRoot = root; };
    privateElementPrefix = element => element.#prefix;
    setPrivateElementPrefix = (element, prefix) => { element.#prefix = prefix; };
    privateAttributeRows = element => element.#attributeRows;
    setPrivateAttributeRows = (element, rows) => { element.#attributeRows = rows; element.#attributeSnapshot=undefined; return rows; };
    clearPrivateAttributeSnapshot = element => { element.#attributeSnapshot=undefined; };
    privateAttributeSnapshot = element => {
      if(element.#attributeSnapshot===undefined) { const result=cssNativeAttrs(ensureElementAttributes(element)); for(let i=0;i<result.length;i++) attributeFreeze(result[i]); element.#attributeSnapshot=attributeFreeze(result); }
      return element.#attributeSnapshot;
    };
    privateAttributeIndex = element => element.#attributeIndex;
    setPrivateAttributeIndex = (element, index) => {
      element.#attributeIndex = index;
      const field = cssOriginDescriptor(element, '__attrIdx');
      if (field && namespaceHasOwn(field, 'value') && field.writable) cssOriginDefine(element, '__attrIdx', {__proto__:null, value:index});
    };
    formControlName = element => element.#formName;
    textControlState = element => element.#textState;
    ensureTextControlState = element => element.#textState ??= {__proto__: null, value: undefined, start: undefined, end: undefined, direction: undefined};
    clearTextControlValue = element => { if (element.#textState) { element.#textState.value = undefined; element.#textState.dirty = false; } };
    rehomeCollectionElement = (node, document) => {
      setCollectionElementDocument(node, document);
    };
    installCollectionAccessors((element, name) => {
      const attrs = privateAttributeRows(element);
      if (attrs !== undefined) {
        for (let i=0;i<attrs.length;i++) { const entry=attrs[i]; if (entry.name === name && !entry.prefix && attributeNamespace(entry) === null) return entry.value; }
        return null;
      }
      return lazyElementAttribute(element, name, treeBufferAttrGet);
    }, element => collectionElementIsHtml(element),(element,decision='htmlcollection-id-priority')=>documentUsesStandard(privateOwner(element),decision),node=>isRuntimeDocument(node)?node:privateOwner(node));
  }
  constructor(ownerDocument, localName, namespace = '') {
    // A custom element subclass constructor: `new C()` / an
    // upgrade's super() for a defined C (custom-elements.mjs); internal construction never
    // takes this branch.
    if (customElementTarget(new.target)) {
      const custom = constructCustomElement(new.target);
      if (custom !== null) return custom;
    }
    super(ownerDocument, cssNativeElementKind, namespace);
    if (localName === 'base' && namespace === '') cssOriginApply(cssOriginAdd, documentBaseElements, [this]);
    registerLabelKind(this, localName, namespace);
    this.#formName = localName;
    if(namespace===''&&localName==='template')cssOriginApply(cssOriginAdd,templateElements,[this]);
    this.#localName = localName;
    this.__ns = namespace;            // '', 'svg', 'math'
    cssOriginDefine(this, '__attrs', {__proto__:null, get:attributeProjection, set:ignoreAttributeProjection, enumerable:true, configurable:true});
    this.__attrIdx = -1;              // buffer index for lazy attr inflation
    this.__content = undefined;       // <template> contents (a fragment in the inert document), lazy
    this.#shadowRoot = null;           // open shadow root, if attached
    // Predeclare the hot lazy fields (left at their "absent" sentinel) so every
    // Element shares ONE hidden class. Without this, fields added on demand in
    // varying order across elements make the shared query/match/style/event code
    // megamorphic on property loads. Costs a few in-object slots, buys monomorphism.
    this.__childNodesList = undefined; // childNodes NodeList (memoized live view)
    this.__childrenList = undefined;   // children HTMLCollection (memoized live view)
    this.__qaCache = undefined;        // querySelectorAll cache (selector → {v,r})
    this.__qsCache = undefined;        // querySelector cache
    this.__computedStyle = undefined;  // getComputedStyle snapshot (version-keyed)
    this.__shadow = undefined;         // attached shadow root (open or closed)
    this.__sheet = undefined;          // CSSOM CSSStyleSheet for <style> (lazy, CSS-in-JS)
  }

  get nodeType() { return ELEMENT_NODE; }
  // HTML <template> contents: a fragment owned by the document's inert "template contents
  // owner document" (no browsing context, no custom element registry), created on first
  // read. <meta>'s `content` reflects its attribute; no other element has the property.
  get content() {
    if (this.__ns === '') {
      if (cssOriginApply(cssOriginHas,templateElements,[this])) return this.__content ?? (this.__content = applyNodeCreationRealm(new DocumentFragment(privateTemplateDocument(privateOwner(this))), nodeCreationRealm(this)));
      if (this.#localName === 'meta') return this.getAttribute('content') ?? '';
    }
    return undefined;
  }
  set content(value) {
    if (this.__ns === '') {
      if (this.#localName === 'meta') { this.setAttribute('content', value); return; }
      if (this.#localName === 'template') return; // read-only
    }
    Object.defineProperty(this, 'content', { value, writable: true, enumerable: true, configurable: true });
  }
  // the qualified name, uppercased for HTML elements (an HTML document)
  get tagName() {
    const p = this.__prefix, q = p === undefined ? this.localName : `${p}:${this.localName}`;
    return this.__ns || !isHtmlDocument(this.ownerDocument) ? q : q.replace(/[a-z]/g, c => String.fromCharCode(c.charCodeAt(0) - 32));
  }
  get nodeName() { return this.tagName; }
  get namespaceURI() { return nsUri(this.__ns); }
  // createElementNS's prefix (`__prefix`, set only on the elements that have one)
  get prefix() { if (!isRuntimeElement(this)) throw new TypeError('Illegal invocation'); return this.__prefix ?? null; }

  // ---- attributes ----
  // attrs inflate lazily: a buffer-backed element leaves __attrs undefined and
  // builds the array from the SoA only when an attribute is first touched (many
  // elements are inflated for traversal but never have attrs read).
  __buildAttrs() { return buildElementAttributes(this); }
  getAttribute(name) {
    if (!cssNativeElementBrand(this)) throw new TypeError('Illegal invocation');
    if (arguments.length === 0) throw new TypeError('One argument required');
    if (typeof name !== 'string') name = `${name}`;
    name = attributeReadName(this, name);
    const at = privateAttributeRows(this);
    if (at !== undefined) return qualifiedAttributeRow(this,at,name)?.value ?? null;
    return lazyElementAttribute(this, name, treeBufferAttrGet);
  }
  hasAttribute(name) {
    if (!cssNativeElementBrand(this)) throw new TypeError('Illegal invocation');
    if (arguments.length === 0) throw new TypeError('One argument required');
    if (typeof name !== 'string') name = `${name}`;
    name = attributeReadName(this, name);
    const at = privateAttributeRows(this);
    if (at !== undefined) { for (let i = 0; i < at.length; i++) if (qualifiedAttributeName(at[i]) === name) return true; return false; }
    return lazyElementAttribute(this, name, treeBufferAttrHas, false);
  }
  hasAttributes() {
    if (!cssNativeElementBrand(this)) throw new TypeError('Illegal invocation');
    return readPrivateElementAttributeCount(this)!==0;
  }
  getAttributeNames() { return attributeRowsMap(ensureElementAttributes(this), (a) => qualifiedAttributeName(a)); }
  setAttribute(name, value) {
    if (!cssNativeElementBrand(this)) throw new TypeError('Illegal invocation');
    if (arguments.length < 2) throw new TypeError('Two arguments required');
    name = `${name}`; value = `${value}`;
    name = attributeWriteName(this,name);
    setElementAttributeValue(this,name,value);
  }
  removeAttribute(name) {
    if (!cssNativeElementBrand(this)) throw new TypeError('Illegal invocation');
    if (arguments.length === 0) throw new TypeError('One argument required');
    name=attributeReadName(this, `${name}`);
    prepareDocumentBaseAttribute(this,name);
    if (privateAttributeRows(this) === undefined) setPrivateAttributeRows(this, buildElementAttributes(this));
    const attrs=privateAttributeRows(this), index=qualifiedAttributeIndex(this,attrs,name);
    if(index<0) return;
    const a=attrs[index]; attributeRowRemove(attrs,index);
    if (a) {
      resetNewlySelectable(this, name, a.value,attributeNamespace(a));
      notifyMutation(this, 'attributes', null, null, null, a.name, a.value, null, attributeNamespace(a));
    }
  }
  toggleAttribute(name, force = undefined) {
    if (!cssNativeElementBrand(this)) throw new TypeError('Illegal invocation');
    if (arguments.length === 0) throw new TypeError('One argument required');
    name = `${name}`;
    if (force !== undefined) force = !!force;
    if (!validAttributeName(name)) throw invalidName(name);
    if (collectionElementIsHtml(this) && isHtmlDocument(collectionElementDocument(this))) name = asciiLowerAttributeName(name);
    return toggleElementAttribute(this,name,force);
  }
  get attributes() {
    if(this.#attributesMap) return this.#attributesMap;
    const rows=()=>ensureElementAttributes(this);
    const item=index=>{const attrs=rows();return index<attrs.length ? attributeSnapshot(this,attrs[index]) : undefined;};
    const native=namedAttributeIntrinsics;
    return this.#attributesMap=liveNamedNodeMap({length:()=>rows().length,item,
      names:()=>{const attrs=rows(),names=[];for(let i=0;i<attrs.length;i++){const name=qualifiedAttributeName(attrs[i]);if(attributeReadName(this,name)===name)piAppend(names,name);}return names;},
      getNamedItem:name=>snapshotApply(native.get,this,[name]),
      getNamedItemNS:(ns,name)=>snapshotApply(native.getNS,this,[ns,name]),
      setNamedItem:attr=>snapshotApply(native.set,this,[attr]),
      setNamedItemNS:attr=>snapshotApply(native.setNS,this,[attr]),
      removeNamedItem:name=>{const attr=snapshotApply(native.get,this,[name]);if(!attr)throw domError('NotFoundError','Attribute not found');return snapshotApply(native.remove,this,[attr]);},
      removeNamedItemNS:(ns,name)=>{const attr=snapshotApply(native.getNS,this,[ns,name]);if(!attr)throw domError('NotFoundError','Attribute not found');return snapshotApply(native.remove,this,[attr]);},
    });
  }

  get id() { return this.getAttributeNS(null, 'id') || ''; }
  set id(v) { this.setAttributeNS(null, 'id', v); }

  // label / form-control association (used by RTL getByLabelText)
  get control() {
    return associatedLabelControl(this);
  }
  get labels() {
    if (!isLabelable(this)) return labelKind(this) === 'input' ? null : undefined;
    const out = [];
    collectAssociatedLabels(this, out);
    return out;
  }
  get className() { return this.getAttributeNS(null, 'class') || ''; }
  set className(v) { this.setAttributeNS(null, 'class', v); }
  get classList() { return classListFor(this); }
  set classList(value) { classListFor(this).value = value; }

  get dataset() {
    if (!this.__dataset) this.__dataset = makeDataset(this);
    return this.__dataset;
  }

  // CSSOM seam for CSS-in-JS (emotion/styled-components/MUI): a <style> exposes a
  // CSSStyleSheet so engines can insertRule() at runtime. Created lazily on first
  // read (only emotion-touched <style>s ever get one), so plain documents pay
  // nothing. Rules inserted here flow into the cascade via cascade.mjs reading
  // this.__sheet. Non-<style> elements have no sheet (null), matching the platform.
  get sheet() {
    if (this.localName !== 'style') return null;
    return this.__sheet ?? (this.__sheet = trackedSheetOwner(this) ? createObservedCssSheet(this) : new CSSStyleSheet(this));
  }

  // ---- form-control properties (on the prototype so libraries that read
  //      element.constructor.prototype descriptors — e.g. user-event — find them) ----
  get value() {
    const t = controlValueTag(this);
    if (t === 'select') return selectValue(this);
    if (t === 'option') return this.hasAttribute('value') ? this.getAttribute('value') : this.textContent;
    if (checkableValueControl(this,t)) return this.getAttribute('value') ?? 'on';
    if (t === 'textarea' || t === 'input') return textControlValue(this);
    return undefined;
  }
  set value(x) {
    const t = controlValueTag(this);
    if (t === 'select') { const value = `${x}`; setSelectSelection(this, value, false); return; }
    if (t === 'option') { this.setAttribute('value', x); return; }
    const value = normalizeControlValue(this, x);
    if (checkableValueControl(this,t)) { this.setAttribute('value', value); return; }
    const previous = supportsTextSelection(this) ? textControlValue(this) : null;
    if (previous !== null) updateOpaqueValue(this, 0, previous.length, previous, value);
    const state = ensureTextControlState(this);
    state.value = value;
    state.dirty = true;
    if (previous !== null && previous !== value) {
      state.start = state.end = value.length;
      state.direction = 'none';
    }
    touchCssState(privateOwner(this));
  }
  get defaultValue() { return isTextareaControl(this) ? this.textContent : this.getAttribute('value') ?? ''; }
  set defaultValue(v) {
    if (isTextareaControl(this)) this.textContent = String(v);
    else this.setAttribute('value', v);
  }
  get valueAsNumber() { const v = this.value; return v === '' || v == null ? NaN : Number(v); }
  set valueAsNumber(n) { this.value = String(n); }
  get valueAsDate() { const v = this.value; const d = v ? new Date(v) : null; return d && !isNaN(d) ? d : null; }
  set valueAsDate(d) { this.value = d instanceof Date ? d.toISOString().slice(0, 10) : ''; }

  get selectionStart() { return supportsTextSelection(this) ? textControlState(this)?.start ?? 0 : null; }
  set selectionStart(v) {
    requireTextSelection(this);
    const start = v >>> 0;
    const state = textControlState(this);
    writeTextSelection(this, start, Math.max(start, state?.end ?? 0), state?.direction);
  }
  get selectionEnd() { return supportsTextSelection(this) ? textControlState(this)?.end ?? 0 : null; }
  set selectionEnd(v) {
    requireTextSelection(this);
    const state = textControlState(this);
    writeTextSelection(this, state?.start ?? 0, v, state?.direction);
  }
  get selectionDirection() { return supportsTextSelection(this) ? textControlState(this)?.direction ?? 'none' : null; }
  set selectionDirection(v) {
    requireTextSelection(this);
    const state = textControlState(this);
    writeTextSelection(this, state?.start ?? 0, state?.end ?? 0, String(v));
  }
  setSelectionRange(start, end, direction = 'none') {
    if (arguments.length < 2) throw new TypeError('Two selection boundaries are required.');
    requireTextSelection(this);
    writeTextSelection(this, start, end, String(direction));
  }
  setRangeText(replacement, start = this.selectionStart, end = this.selectionEnd, mode = 'preserve') {
    requireTextSelection(this);
    if (arguments.length === 0 || arguments.length === 2) throw new TypeError('Provide a replacement or a replacement and both boundaries.');
    if (!['select', 'start', 'end', 'preserve'].includes(mode)) throw new TypeError('Unknown selection mode.');
    replaceControlRangeText(this,replacement,start,end,mode);
  }
  select() {
    if (supportsTextSelection(this)) writeTextSelection(this, 0, textControlValue(this).length);
  }

  get checked() { const value = readChecked(this); return value !== undefined ? value : this.hasAttribute('checked'); }
  set checked(x) { writeChecked(this, !!x); if (x) excludeOtherRadios(this); touchCssState(privateOwner(this)); }
  get defaultChecked() { return this.hasAttribute('checked'); }
  set defaultChecked(x) { if (x) this.setAttribute('checked', ''); else this.removeAttribute('checked'); }

  get type() {
    if (isInputControl(this)) return inputControlType(this);
    if (this.#localName === 'button') return (this.getAttribute('type') || 'submit').toLowerCase();
    return this.getAttribute('type') || undefined;
  }
  set type(x) { this.setAttributeNS(null, 'type', x); }
  get disabled() { return this.hasAttribute('disabled'); }
  set disabled(x) { if (x) this.setAttribute('disabled', ''); else this.removeAttribute('disabled'); }
  get readOnly() { return this.hasAttribute('readonly'); }
  set readOnly(x) { if (x) this.setAttribute('readonly', ''); else this.removeAttribute('readonly'); }
  get required() { return this.hasAttribute('required'); }
  set required(x) { if (x) this.setAttribute('required', ''); else this.removeAttribute('required'); }
  get name() { return this.getAttribute('name') ?? ''; }
  set name(x) { this.setAttribute('name', x); }
  get placeholder() { return this.getAttribute('placeholder') ?? ''; }
  set placeholder(x) { this.setAttribute('placeholder', x); }
  // IDL-attribute reflection: React assigns these as element PROPERTIES; without a
  // reflecting setter the value never reaches a content attribute, so getAttribute/
  // toHaveAttribute see nothing. Mirrors the canonical lowercased attribute name.
  get inputMode() { return this.getAttribute('inputmode') ?? ''; }
  set inputMode(x) { this.setAttribute('inputmode', x); }
  get spellcheck() { const v = this.getAttribute('spellcheck'); return v == null ? true : v !== 'false'; }
  set spellcheck(x) { this.setAttribute('spellcheck', x ? 'true' : 'false'); }
  get autocomplete() { return this.getAttribute('autocomplete') ?? ''; }
  set autocomplete(x) { this.setAttribute('autocomplete', x); }
  get accept() { return this.getAttribute('accept') ?? ''; }
  set accept(x) { this.setAttribute('accept', x); }
  get min() { return this.getAttribute('min') ?? ''; }
  set min(x) { this.setAttribute('min', x); }
  get max() { return this.getAttribute('max') ?? ''; }
  set max(x) { this.setAttribute('max', x); }
  get step() { return this.getAttribute('step') ?? ''; }
  set step(x) { this.setAttribute('step', x); }
  get pattern() { return this.getAttribute('pattern') ?? ''; }
  set pattern(x) { this.setAttribute('pattern', x); }
  get maxLength() { return this.hasAttribute('maxlength') ? parseInt(this.getAttribute('maxlength'), 10) : -1; }
  set maxLength(x) { this.setAttribute('maxlength', String(x)); }
  get minLength() { return this.hasAttribute('minlength') ? parseInt(this.getAttribute('minlength'), 10) : -1; }
  set minLength(x) { this.setAttribute('minlength', String(x)); }
  get colSpan() { const v = parseInt(this.getAttribute('colspan'), 10); return v > 0 ? v : 1; }
  set colSpan(x) { this.setAttribute('colspan', String(x)); }
  get rowSpan() { const v = parseInt(this.getAttribute('rowspan'), 10); return v > 0 ? v : 1; }
  set rowSpan(x) { this.setAttribute('rowspan', String(x)); }
  get href() { return reflectedURL(this, 'href'); }
  set href(x) { this.setAttribute('href', x); }
  get download() { return this.getAttribute('download') ?? ''; }
  set download(x) { this.setAttribute('download', x); }
  get rel() { return this.getAttribute('rel') ?? ''; }
  set rel(x) { this.setAttribute('rel', x); }
  get referrerPolicy() { return this.getAttribute('referrerpolicy') ?? ''; }
  set referrerPolicy(x) { this.setAttribute('referrerpolicy', x); }
  get src() { return reflectedURL(this, 'src'); }
  set src(x) { this.setAttribute('src', x); }
  get action() { return reflectedURL(this, 'action'); }
  set action(x) { this.setAttribute('action', x); }
  get alt() { return this.getAttribute('alt') ?? ''; }
  set alt(x) { this.setAttribute('alt', x); }

  // option
  get selected() {
    // WHATWG selectedness: in a single <select> with no explicitly-selected option,
    // the first non-disabled option is selected and all others are not — this governs
    // every option regardless of a stale false selection an exclusive select
    // left behind. `undefined` = regime not applicable (multiple select, no <select>
    // parent, or some option explicitly selected) → honor the option's own state.
    if (this.#localName === 'option') {
      const auto = autoSelectedOption(this);
      if (auto !== undefined) return auto === this;
    }
    const value = readSelected(this); return value !== undefined ? value : this.hasAttribute('selected');
  }
  set selected(x) {
    const wasSelected = this.#localName === 'option' && privateSelectedForMove(this);
    const changed = wasSelected !== !!x;
    // DOM-DEVIATION:option-selected-noop: Chrome skips unchanged selectedness writes.
    const standard = documentUsesStandard(privateOwner(this), 'option-selected-noop');
    if (!changed && !standard) return;
    cssOriginApply(controlStateSet, optionDirtyState, [this, true]);
    writeSelected(this, !!x);
    touchCssState(privateOwner(this));
    if (this.#localName === 'option') updateSelectedOptionParent(this, !!x);
  }
  get defaultSelected() { return this.hasAttribute('selected'); }
  set defaultSelected(value) { if (value) this.setAttribute('selected', ''); else this.removeAttribute('selected'); }
  get text() { return this.textContent; }
  set text(v) { this.textContent = v; }

  // select
  get options() { return this.#localName === 'select' ? this.getElementsByTagName('option') : undefined; }
  get multiple() { return this.hasAttribute('multiple'); }
  set multiple(x) { if (x) this.setAttribute('multiple', ''); else this.removeAttribute('multiple'); }
  get selectedOptions() { return Array.from(this.getElementsByTagName('option')).filter((o) => o.selected); }
  get selectedIndex() {
    // `.selected` already folds in the auto-default (first enabled option of a
    // single-select), so findIndex agrees with the getter / selectedOptions.
    return Array.from(this.getElementsByTagName('option')).findIndex((o) => o.selected);
  }
  set selectedIndex(idx) { const index = +idx >> 0; setSelectSelection(this, index, true); }

  get style() {
    if (!cssNativeElementBrand(this)) throw new TypeError('Illegal invocation');
    // minimal honest CSSOM: parse/serialize the inline style attribute
    if (!this.__style) this.__style = makeStyle(this);
    return this.__style;
  }
  set style(value) {
    if (!cssNativeElementBrand(this)) throw new TypeError('Illegal invocation');
    if (!this.__style) this.__style = makeStyle(this);
    this.__style.cssText = value;
  }

  // ---- element-only traversal (live) ----
  // version-cache the element-filtered child array (like cachedQSA): re-filter only
  // when the DOM version changes, not on every children/childElementCount/first/last
  // access. Live — every mutation bumps Document.__version, invalidating the cache.
  __elementChildren() {
    const d = this.ownerDocument, v = d ? (d.__version || 0) : 0;
    if (this.__childrenArr !== undefined && this.__childrenArrV === v) return this.__childrenArr;
    this.__childrenArrV = v;
    return (this.__childrenArr = internalChildren(this).filter((n) => n.nodeType === ELEMENT_NODE));
  }
  get children() {
    if (this.__childrenList) return this.__childrenList;
    const self = this;
    return (this.__childrenList = liveHTMLCollection(() => self.__elementChildren(), self));
  }
  get childElementCount() { return this.__elementChildren().length; }
  get firstElementChild() { return this.__elementChildren()[0] ?? null; }
  get lastElementChild() { const e = this.__elementChildren(); return e[e.length - 1] ?? null; }
  // one indexOf + scan, not nextSibling-per-step (each of which re-runs indexOf → O(n²)
  // when text nodes sit between elements). Reads __children() live — no cache.
  get nextElementSibling() {
    const p = this.parentNode; if (!p) return null;
    const k = internalChildren(p); let i = k.indexOf(this); if (i < 0) return null;
    for (i++; i < k.length; i++) if (k[i].nodeType === ELEMENT_NODE) return k[i];
    return null;
  }
  get previousElementSibling() {
    const p = this.parentNode; if (!p) return null;
    const k = internalChildren(p); let i = k.indexOf(this);
    for (i--; i >= 0; i--) if (k[i].nodeType === ELEMENT_NODE) return k[i];
    return null;
  }

  // ---- modern insertion ----
  replaceChildren(...nodes) { if (!cssNativeElementBrand(this)) throw new TypeError('Illegal invocation'); return cssOriginApply(replaceChildrenCore, this, nodes); }
  moveBefore(node, child) { if (!cssNativeElementBrand(this)) throw new TypeError('Illegal invocation'); if (arguments.length < 2) throw new TypeError('Two arguments required'); parentMoveBefore(this, node, child); }
  append(...nodes) { if (!cssNativeElementBrand(this)) throw new TypeError('Illegal invocation'); parentAppend(this, nodes); }
  prepend(...nodes) { if (!cssNativeElementBrand(this)) throw new TypeError('Illegal invocation'); parentPrepend(this, nodes); }
  before(...nodes) { if (!cssNativeElementBrand(this)) throw new TypeError('Illegal invocation'); childBefore(this, nodes); }
  after(...nodes) { if (!cssNativeElementBrand(this)) throw new TypeError('Illegal invocation'); childAfter(this, nodes); }
  replaceWith(...nodes) { if (!cssNativeElementBrand(this)) throw new TypeError('Illegal invocation'); childReplaceWith(this, nodes); }
  remove() { if (!cssNativeElementBrand(this)) throw new TypeError('Illegal invocation'); const parent=privateParent(this);if(parent)cssOriginApply(METHOD.removeChild,parent,[this]); }

  // ---- queries ----
  matches(sel) { if(!cssNativeElementBrand(this))throw selectorTypeError('Illegal invocation'); if (typeof sel !== 'string') { if (arguments.length === 0) throw selectorTypeError('Selector required'); if(typeof sel==='symbol')throw selectorTypeError('Cannot convert a Symbol value to a string');sel = `${sel}`; } return matchesSelector(this, sel); }
  webkitMatchesSelector(sel) {
    if (!cssNativeElementBrand(this)) throw selectorTypeError('Illegal invocation');
    if (arguments.length === 0) throw selectorTypeError('One argument is required');
    if(typeof sel==='symbol')throw selectorTypeError('Cannot convert a Symbol value to a string');
    return matchesSelector(this, `${sel}`);
  }
  closest(sel) { if(!cssNativeElementBrand(this))throw selectorTypeError('Illegal invocation'); if (typeof sel !== 'string') { if (arguments.length === 0) throw selectorTypeError('Selector required'); if(typeof sel==='symbol')throw selectorTypeError('Cannot convert a Symbol value to a string');sel = `${sel}`; } let n = this; while (n && n.nodeType === ELEMENT_NODE) { if (matchesSelector(n, sel, this)) return n; n = n.parentNode; } return null; }
  querySelector(sel) { if(!cssNativeElementBrand(this))throw selectorTypeError('Illegal invocation'); if (typeof sel !== 'string') { if (arguments.length === 0) throw selectorTypeError('Selector required'); if(typeof sel==='symbol')throw selectorTypeError('Cannot convert a Symbol value to a string');sel = `${sel}`; } return cachedQS(this, sel); }
  querySelectorAll(sel) { if(!cssNativeElementBrand(this))throw selectorTypeError('Illegal invocation'); if (typeof sel !== 'string') { if (arguments.length === 0) throw selectorTypeError('Selector required'); if(typeof sel==='symbol')throw selectorTypeError('Cannot convert a Symbol value to a string');sel = `${sel}`; } return cachedQSA(this, sel); }
  getElementsByTagName(tag) { if (arguments.length < 1) throw new TypeError('Required arguments missing');
    const self = this, raw = String(tag), t = isHtmlDocument(collectionElementDocument(this)) ? asciiLowerTagName(raw) : raw;
    let cv = -1, ca, cachedDoc; // version-cache the subtree walk within this collection (live; re-walk on mutation)
    return liveHTMLCollection(() => { const d = self.ownerDocument, v = d ? (d.__version || 0) : 0; if (d === cachedDoc && v === cv) return ca; cachedDoc = d; cv = v; return (ca = collectByTag(self, raw, t)); }, self);
  }
  getElementsByTagNameNS(namespace, localName) {
    if (!cssNativeElementBrand(this)) throw new TypeError('Illegal invocation');
    if (arguments.length < 2) throw new TypeError('Two arguments required');
    return makeNamespaceTagCollection(this, namespace == null ? null : `${namespace}`, `${localName}`);
  }
  getElementsByClassName(cls) {
    if (arguments.length === 0) throw new TypeError('Class name required');
    cls = `${cls}`;
    const self = this, classes = splitClasses(cls);
    let cv = -1, ca;
    return liveHTMLCollection(() => { const d = self.ownerDocument, v = d ? (d.__version || 0) : 0; if (v === cv) return ca; cv = v; return (ca = collectByClass(self, classes)); }, self);
  }

  // ---- innerHTML / outerHTML ----
  get innerHTML() { return serializeInner(this, !isHtmlDocument(this.ownerDocument)); }
  set innerHTML(html) {
    if (ceScope(this.ownerDocument)) { withReactions(METHOD.setInnerHTML, this, [html]); return; }
    // a <template>'s markup replaces its contents (in the inert document), not its children
    const target = this.__ns === '' && this.#localName === 'template' ? this.content : this;
    replaceAllWithMarkup(target, this, html);
  }
  get outerHTML() { return serializeOuter(this, !isHtmlDocument(this.ownerDocument)); }
  set outerHTML(html) { setOuterHTML(this, html); }
  get innerText() { return this.textContent; }
  set innerText(v) { this.textContent = v; }

  // The markup is parsed with this element (afterbegin / beforeend) or its parent as the
  // context, straight into nodes of this document (turbo-dom#39: it used to parse through a
  // createElement(this.localName) scratch element — a constructed custom element, the
  // namespace lost).
  insertAdjacentHTML(position, html) {
    if (ceScope(this.ownerDocument)) { withReactions(METHOD.insertAdjacentHTML, this, [position, html]); return; }
    const where = String(position).toLowerCase();
    let parent = this, ref = null;
    switch (where) {
      case 'beforebegin': parent = this.parentNode; ref = this; break;
      case 'afterbegin': ref = this.firstChild; break;
      case 'beforeend': break;
      case 'afterend': parent = this.parentNode; ref = this.nextSibling; break;
      default: throw domError('SyntaxError', `The value provided ('${position}') is not one of 'beforeBegin', 'afterBegin', 'beforeEnd', or 'afterEnd'.`);
    }
    if (parent === null || parent.nodeType === DOCUMENT_NODE) throw domError('NoModificationAllowedError', 'The element has no parent.');
    const nodes = parseMarkup(parent.nodeType === ELEMENT_NODE ? parent : null, html, this.ownerDocument, nodeCreationRealm(this));
    insertBatch(parent, nodes, ref, EMPTY_NODES);
  }

  __clone(doc, deep, importedRealm) {
    const el = applyNodeCreationRealm(newElement(doc, formControlName(this), collectionElementNamespace(this)), importedRealm === undefined ? nodeCreationRealm(this) : importedRealm);
    const prefix = privateElementPrefix(this); if (prefix !== null) { cssOriginDefine(el,'__prefix',{__proto__:null,value:prefix,writable:true,enumerable:true,configurable:true}); setPrivateElementPrefix(el, prefix); }
    setPrivateAttributeRows(el, cssNativeAttrs(privateAttributeRows(this) ?? ensureElementAttributes(this)));
    if (isInputControl(this)) writeIndeterminate(el, readIndeterminate(this));
    if (needsCeClone(this)) clonedElement(this, el);
    if (deep) cloneDeep(this, el, doc, importedRealm);
    cloneElementShadow(this, el, doc, importedRealm);
    return el;
  }

  click() {
    // WHATWG "click in progress" flag: a nested .click() on the same element
    // (e.g. a parent onClick that re-clicks this element on the bubble path) is
    // a no-op, which breaks the otherwise-infinite re-entrancy.
    if (this.__clickInProgress || disabledState(this) === true) return;
    this.__clickInProgress = true;
    try { this.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true, composed: true, detail: 1 })); }
    finally { this.__clickInProgress = false; }
  }
  // pre-click activation (runs BEFORE click listeners; undone if preventDefault)
  __preClickActivation() {
    if (this.localName !== 'input') return null;
    const t = (this.getAttribute('type') || 'text').toLowerCase();
    // Write the internal field directly — NOT via the `checked` setter, which
    // React wraps with its value-tracker. Going through the setter would update
    // React's tracked value too, hiding the change and suppressing onChange.
    if (t === 'checkbox') {
      const oldIndeterminate = readIndeterminate(this);
      writeIndeterminate(this, false);
      const old = this.checked; writeChecked(this, !old);
      touchCssState(privateOwner(this));
      return { undo: () => { const type=inputControlType(this);if(type==='checkbox'||type==='radio'){writeChecked(this, old);writeIndeterminate(this, oldIndeterminate);touchCssState(privateOwner(this));} }, fireChange: true };
    }
    if (t === 'radio') {
      if (this.checked) return null;
      const group = this.__radioGroup();
      const prev = group.find((r) => r.checked) || null;
      group.forEach((r) => { writeChecked(r, false); });
      writeChecked(this, true);
      touchCssState(privateOwner(this));
      return { undo: () => { const type=inputControlType(this);if(type==='checkbox'||type==='radio'){writeChecked(this, false);if(prev)writeChecked(prev,true);touchCssState(privateOwner(this));} }, fireChange: true };
    }
    return null;
  }
  __radioGroup() {
    const name = this.getAttribute('name');
    if (!name) return [this];
    const root = this.getRootNode(), form = this.form;
    const inputs = root.localName === 'input' ? [root] : collectByTag(root, 'input');
    return inputs.filter(i => i.type === 'radio' && i.name === name && i.form === form);
  }

  // default actions applied post-dispatch when not preventDefault'd
  __runDefaultAction(e) {
    if (e.type !== 'click') return;
    runClickDefaultAction(this, e);
  }
  focus() {
    if (!canReceiveFocus(this)) return;
    const doc = this.ownerDocument;
    const prev = doc.__active;
    const previousTarget = cssFocusStatus(doc) === false ? null : prev;
    if (prev === this) { retainFocus(doc); return; }
    if (blurForFocus(doc, prev, this)) return;
    if (this.ownerDocument !== doc || !canReceiveFocus(this)) return;
    publishFocus(doc, this, previousTarget);
  }
  blur() {
    const doc = this.ownerDocument;
    if (doc.__active !== this) return;
    doc.__setActive(doc.body, false);
    dispatchTrustedEvent(this, new FocusEvent('blur'));
    dispatchTrustedEvent(this, new FocusEvent('focusout', { bubbles: true }));
  }
  checkVisibility(options = undefined) {
    if (!cssNativeElementBrand(this)) throw new TypeError('Illegal invocation');
    return checkElementVisibility(this, options, visibilityPrototypeSupported);
  }
  getBoundingClientRect() { return new DOMRect(0, 0, synthWidth(this), synthHeight(this)); }
  getClientRects() { const r = this.getBoundingClientRect(); return (r.width || r.height) ? [r] : []; }
  scrollIntoView() {}
  // CSSOM-View minimal scroll — accept dict `{ top, left }`, number args, or
  // no args (the `scrollBy(x, y)` shape passes relative deltas). Writes go
  // through the scrollTop / scrollLeft setters so clamping and scroll-event
  // dispatch stay consistent across API entry points (WPT dom/events/scrolling).
  scroll(xOrOpts, y) { applyScrollTo(this, xOrOpts, y, false); }
  scrollTo(xOrOpts, y) { applyScrollTo(this, xOrOpts, y, false); }
  scrollBy(xOrOpts, y) { applyScrollTo(this, xOrOpts, y, true); }
  // synthetic box model (no real layout) — see synthWidth/synthHeight below
  get offsetWidth() { return synthWidth(this); } get offsetHeight() { return synthHeight(this); }
  get offsetTop() { return 0; } get offsetLeft() { return 0; }
  get offsetParent() { return null; }
  get clientWidth() { return clientWidthOf(this); } get clientHeight() { return clientHeightOf(this); }
  get clientTop() { return 0; } get clientLeft() { return 0; }
  get scrollWidth() { return scrollWidthOf(this); } get scrollHeight() { return scrollHeightOf(this); }
  get scrollTop() { return this.__scrollTop || 0; }
  set scrollTop(v) { setScrollOffset(this, 'top', v); }
  get scrollLeft() { return this.__scrollLeft || 0; }
  set scrollLeft(v) { setScrollOffset(this, 'left', v); }

  // Attribute rows store local name, prefix and namespace separately.
  getAttributeNS(ns, name) {
    if (!cssNativeElementBrand(this)) throw new TypeError('Illegal invocation');
    if (arguments.length < 2) throw new TypeError('Two arguments required');
    ns = normalizeAttributeNamespace(ns); name = `${name}`;
    if (ns === null && (name === 'id' || name === 'class') && privateAttributeRows(this) === undefined) {
      return lazyElementAttribute(this, name, treeBufferAttrGetPlain);
    }
    const a = attributeRowFind(ensureElementAttributes(this), x => attributeNamespace(x) === ns && x.name === name);
    return a ? a.value : null;
  }
  hasAttributeNS(ns, name) {
    if (!cssNativeElementBrand(this)) throw new TypeError('Illegal invocation');
    if (arguments.length < 2) throw new TypeError('Two arguments required');
    return snapshotApply(snapshotGetAttributeNS,this,[ns,name]) !== null;
  }
  setAttributeNS(ns, name, value) {
    if (!cssNativeElementBrand(this)) throw new TypeError('Illegal invocation');
    if (arguments.length < 3) throw new TypeError('Three arguments required');
    ns = normalizeAttributeNamespace(ns); name = `${name}`; value = `${value}`;
    const {prefix, local} = splitQualifiedName(name);
    if (namespaceMismatch(ns, name, prefix)) throw domError('NamespaceError', 'Invalid attribute namespace');
    prepareDocumentBaseAttribute(this,local,ns);
    const attrs = privateAttributeRows(this) ?? (setPrivateAttributeRows(this, buildElementAttributes(this)));
    let a = attributeRowFind(attrs, x => attributeNamespace(x) === ns && x.name === local);
    const old = a ? a.value : null;
    if (a) a.value = value;
    else { a = cssNativeAttribute({name:local, value, prefix:prefix || '', namespace:ns}); piAppend(attrs, a); }
    resetNewlySelectable(this, name, old,ns);
    notifyMutation(this, 'attributes', null, null, null, local, old, null, ns);
  }
  removeAttributeNS(ns, name) {
    if (!cssNativeElementBrand(this)) throw new TypeError('Illegal invocation');
    if (arguments.length < 2) throw new TypeError('Two arguments required');
    ns = normalizeAttributeNamespace(ns); name = `${name}`;
    prepareDocumentBaseAttribute(this,name,ns);
    const attrs = privateAttributeRows(this) ?? (setPrivateAttributeRows(this, buildElementAttributes(this)));
    const index = attributeRowIndex(attrs, x => attributeNamespace(x) === ns && x.name === name);
    if (index < 0) return;
    const a = attrs[index]; attributeRowRemove(attrs, index);
    resetNewlySelectable(this, qualifiedAttributeName(a), a.value,ns);
    notifyMutation(this, 'attributes', null, null, null, a.name, a.value, null, ns);
  }
  getAttributeNode(name) {
    if (!cssNativeElementBrand(this)) throw new TypeError('Illegal invocation');
    if (arguments.length === 0) throw new TypeError('One argument required');
    name = attributeReadName(this, `${name}`);
    const a = qualifiedAttributeRow(this,ensureElementAttributes(this),name);
    return a ? attributeSnapshot(this,a) : null;
  }
  getAttributeNodeNS(ns, name) {
    if (!cssNativeElementBrand(this)) throw new TypeError('Illegal invocation');
    if (arguments.length < 2) throw new TypeError('Two arguments required');
    ns = normalizeAttributeNamespace(ns); name = `${name}`;
    const a = attributeRowFind(ensureElementAttributes(this), x => attributeNamespace(x) === ns && x.name === name);
    return a ? attributeSnapshot(this,a) : null;
  }
  // Attr-node methods are thin shims over the name-based API (no real Attr class).
  // node.attributes is a LIVE NamedNodeMap (see the getter), so React 19's
  // releaseSingletonInstance `while (attrs.length) removeAttributeNode(attrs[0])`
  // shrinks the map each pass and terminates — not a snapshot that loops forever.
  setAttributeNode(attr) { return setAttributeNodeInternal(this,attr); }
  setAttributeNodeNS(attr) { return setAttributeNodeInternal(this,attr); }
  removeAttributeNode(attr) { if (arguments.length < 1) throw new TypeError('Required arguments missing');
    if (!cssNativeElementBrand(this)) throw new TypeError('Illegal invocation');
    const state = attributeState(attr);
    if (!state || attributeOwner(state) !== this) throw domError('NotFoundError', 'Attribute is not owned by this element');
    prepareDocumentBaseAttribute(this,state.source.name,attributeNamespace(state.source));
    if(attributeOwner(state)!==this) throw domError('NotFoundError','Attribute is not owned by this element');
    snapshotApply(snapshotRemoveAttributeNS, this, [attributeNamespace(state.source), state.source.name]);
    return attr;
  }


  // adjacency
  insertAdjacentElement(position, el) {
    if (!cssNativeElementBrand(this)) throw new TypeError('Illegal invocation');
    if (arguments.length < 2) throw new TypeError('Two arguments required');
    const text = `${position}`;
    if (!cssNativeElementBrand(el)) throw new TypeError('Element required');
    const p = adjacentPosition(text);
    return insertAdjacentNode(this, p, el);
  }
  insertAdjacentText(position, text) {
    if (!cssNativeElementBrand(this)) throw new TypeError('Illegal invocation');
    if (arguments.length < 2) throw new TypeError('Two arguments required');
    const convertedPosition = `${position}`, convertedText = `${text}`;
    const p = adjacentPosition(convertedPosition);
    insertAdjacentNode(this, p, applyTextCreationRealm(this.ownerDocument.createTextNode(convertedText), nodeCreationRealm(this), Text));
  }

  // commonly-reflected properties
  get tabIndex() { return this.hasAttribute('tabindex') ? parseInt(this.getAttribute('tabindex'), 10) || 0 : (/^(a|button|input|select|textarea)$/.test(this.localName) ? 0 : -1); }
  set tabIndex(v) { this.setAttribute('tabindex', String(v)); }
  get title() { return this.getAttribute('title') ?? ''; } set title(v) { this.setAttribute('title', v); }
  get lang() { return this.getAttribute('lang') ?? ''; } set lang(v) { this.setAttribute('lang', v); }
  get dir() { return this.getAttribute('dir') ?? ''; } set dir(v) { this.setAttribute('dir', v); }
  get inert() { return this.hasAttribute('inert'); }
  set inert(value) { if (value) this.setAttribute('inert', ''); else this.removeAttribute('inert'); }
  get hidden() { return this.hasAttribute('hidden'); } set hidden(v) { if (v) this.setAttribute('hidden', ''); else this.removeAttribute('hidden'); }
  get role() { return this.getAttribute('role'); } set role(v) { this.setAttribute('role', v); }
  // exposeInterface applies the same private brand check to each accessor.
  get contentEditable() {
    const raw = readPrivateElementPlainAttribute(this, 'contenteditable');
    const value = raw === null ? 'inherit' : asciiLowerAttributeName(raw);
    if (value === '') return 'true';
    return value === 'true' || value === 'false' || value === 'plaintext-only' ? value : 'inherit';
  }
  set contentEditable(value) {
    if (typeof value === 'symbol') throw new TypeError('Cannot convert a Symbol value to a string');
    const keyword = asciiLowerAttributeName(`${value}`);
    if (keyword === 'inherit') cssOriginApply(METHOD.removeAttribute, this, ['contenteditable']);
    else if (keyword === 'true' || keyword === 'false' || keyword === 'plaintext-only') cssOriginApply(METHOD.setAttribute, this, ['contenteditable', keyword]);
    else throw domError('SyntaxError', 'Invalid contentEditable value');
  }
  get isContentEditable() {
    for (let node = this; cssNativeElementBrand(node); node = privateParent(node)) {
      const raw = readPrivateElementPlainAttribute(node, 'contenteditable');
      if (raw === null) continue;
      const value = asciiLowerAttributeName(raw);
      if (value === '' || value === 'true' || value === 'plaintext-only') return true;
      if (value === 'false') return false;
    }
    return false;
  }
  get hreflang() { return this.getAttribute('hreflang') ?? ''; }
  get target() { return this.getAttribute('target') ?? ''; } set target(v) { this.setAttribute('target', v); }

  setPointerCapture(id) { changeCapture(this,id,true,arguments.length); }
  releasePointerCapture(id) { changeCapture(this,id,false,arguments.length); }
  hasPointerCapture(id) { return hasCapture(this,id,arguments.length); }

  // animations (no-op stubs)
  animate() { return { play() {}, pause() {}, cancel() {}, finish() {}, finished: Promise.resolve(), onfinish: null, cancel_: null }; }
  getAnimations() { return []; }
  requestFullscreen() { return Promise.resolve(); }

  // The npm raster path does not include an image encoder.
  toDataURL() { return 'data:,'; }

  // shadow DOM. Flipping doc.__hasShadow arms the gated slow paths (event
  // retargeting in events.mjs, scoped cascade in cascade.mjs); before the first
  // attachShadow every benchmarked path runs exactly as it did with no shadow code.
  attachShadow(init) { if (arguments.length < 1) throw new TypeError('Required arguments missing');
    const clonable = !!init.clonable, delegatesFocus = !!init.delegatesFocus, mode = init.mode || 'open';
    if (cssOriginApply(documentBaseMapGet, documentBaseShadowRoots, [this])) throw domError('NotSupportedError', 'Shadow root already attached');
    const slotAssignment=init.slotAssignment===undefined?'named':`${init.slotAssignment}`;
    if(slotAssignment!=='named'&&slotAssignment!=='manual')throw new TypeError('Invalid slot assignment');
    const root = attachElementShadow(this, mode, delegatesFocus, clonable, !!init.serializable, slotAssignment);
    return root;
  }

  // ---- <slot> projection (all on-demand; never touched by parse/query/events) ----
  // A light-DOM child's assigned slot: the matching <slot> in its parent host's
  // shadow tree, or null when the parent isn't a shadow host / no slot matches.
  get slot() { return this.getAttribute('slot') ?? ''; }
  set slot(value) { this.setAttribute('slot', `${value}`); }
  get customElementRegistry() { return documentCustomRegistry(privateOwner(this)) ?? null; }
  get assignedSlot() {
    const host = this.parentNode;
    if (!host || !host.__shadow) return null;
    return findSlot(host.__shadow, this.getAttribute('slot') || '');
  }
  // <slot>.assignedNodes(): the host's light children routed to this slot by name
  // (default slot ← unnamed children + text). With {flatten:true} an empty slot
  // falls back to its own children (the slot's default content).
  assignedNodes(options) {
    if (this.localName !== 'slot') return [];
    const root = this.getRootNode();
    if (!root.__isShadowRoot) return [];
    const slotName = this.getAttribute('name') || '';
    const out = collectAssigned(internalChildren(root.host), slotName);
    if (out.length === 0 && options && options.flatten) {
      return internalChildren(this).filter((n) => n.nodeType === ELEMENT_NODE || isTextNode(n));
    }
    return out;
  }
  assignedElements(options) { return this.assignedNodes(options).filter((n) => n.nodeType === ELEMENT_NODE); }

  get validity() { return validity(this); }
  get willValidate() { return willValidate(this); }
  get validationMessage() { return validationMessage(this); }
  setCustomValidity(message) {
    if (arguments.length === 0) throw new TypeError('A message is required.');
    setCustomValidity(this, message); touchCssState(collectionElementDocument(this));
  }
  checkValidity() { return checkValidity(this); }
  reportValidity() { return checkValidity(this); }

  // forms
  get form() {
    if (this.#localName === 'label') return associatedLabelControl(this)?.form ?? null;
    if (this.#localName === 'option') return this.closest('select')?.form ?? null;
    if (!/^(input|select|textarea|button|fieldset|output|object)$/.test(this.localName)) return null;
    if (this.hasAttribute('form')) {
      return explicitControlForm(this);
    }
    return this.closest('form');
  }
  get elements() {
    if (this.localName !== 'form') return undefined;
    return liveHTMLCollection(() => collectByTag(this.getRootNode(), '*').filter((e) => /^(input|select|textarea|button|fieldset|output|object)$/.test(e.localName) && !(e.localName === 'input' && e.type === 'image') && e.form === this), this);
  }
  submit() {
    if (this.#localName !== 'form') return;
    // The form submission algorithm fires `submit` at the form. Chrome 158
    // does not propagate it past the form (observed against
    // dom-events-event-dispatch-single-activation-behavior nested-form
    // subtests, where outer form's `onsubmit` must not fire from inner
    // form's submission) — clip the event path to just this form so the
    // outer form of a programmatically nested pair stays unaffected.
    const self = this;
    dispatchTrustedEvent(this, new Event('submit', { bubbles: true, cancelable: true }), (path) => { path.length = 1; path[0] = self; });
  }
  requestSubmit() { this.submit(); }
  reset() {
    if (this.localName !== 'form') return;
    // Same bubbling clip as submit(): the reset event does not propagate past
    // the form it was dispatched on, matching Chrome 158's observed behavior
    // for programmatically nested forms.
    const self = this;
    if (!dispatchTrustedEvent(this, new Event('reset', { bubbles: true, cancelable: true }), (path) => { path.length = 1; path[0] = self; })) return;
    for (const el of this.elements) resetControl(el);
    syncOpaqueControls('reset', null);
    touchCssState(privateOwner(this));
  }
}


const opaqueControlSnapshots = new WeakMap(), textControlInterfaceToken = {}, OpaqueWeakSet = WeakSet;
let isInputControl, isTextareaControl;
const opaqueConnectedGetter = Object.getOwnPropertyDescriptor(Node.prototype, 'isConnected').get;
const opaqueBufferAttribute = Buffer.prototype.attrGetPlain;
function textControlAttribute(control, name) { return readPrivateElementPlainAttribute(control,name); }
function createControlValueRange(control, start, end, count, input) {
  if (!(input ? isInputControl(control) : isTextareaControl(control))) throw new TypeError('Illegal invocation');
  if (count < 2) throw new TypeError('Two offsets required');
  // Convert first; valueOf can change the control or throw.
  const offsets = opaqueValueOffsets(start, end, () => {
    if (input && !opaqueInputTypeSupported(inputControlType(control))) throw domError('NotSupportedError', 'Unsupported input type');
    return textControlValue(control).length;
  });
  if (!offsets) throw domError('IndexSizeError', 'Offset exceeds the value length');
  const range = new OpaqueRange(rangeInterfaceToken);
  registerOpaqueValueRange(control, range, offsets.start, offsets.end);
  cssOriginApply(rangeWeakSet, opaqueControlSnapshots, [control, {__proto__:null, value:textControlValue(control), type:input ? inputControlType(control) : null}]);
  return range;
}
const htmlElementToken={};
export class HTMLElement extends Element {
  constructor(document,localName,token) {
    if(token!==htmlElementToken) {
      const custom=constructCustomElement(new.target);
      if(custom!==null)return custom;
      throw new TypeError('Illegal constructor');
    }
    super(document,localName,'');
  }
}
Object.defineProperty(HTMLElement,'length',{value:0,configurable:true});
Object.defineProperty(HTMLElement.prototype,Symbol.toStringTag,{value:'HTMLElement',configurable:true});

export class HTMLInputElement extends HTMLElement {
  #controlBrand;
  static { isInputControl = value => cssNativeElementBrand(value) && #controlBrand in value; }
  constructor(doc, tag, ns, token) {
    if (token !== textControlInterfaceToken) { const custom = constructCustomElement(new.target); if (custom !== null) return custom; throw new TypeError('Illegal constructor'); }
    super(doc, tag, htmlElementToken);
  }
  createValueRange(start, end) { return createControlValueRange(this, start, end, arguments.length, true); }
  get indeterminate() { if (!isInputControl(this)) throw new TypeError('Illegal invocation'); return readIndeterminate(this); }
  set indeterminate(value) { if (!isInputControl(this)) throw new TypeError('Illegal invocation'); writeIndeterminate(this, !!value); touchCssState(privateOwner(this)); }
}
export class HTMLTextAreaElement extends HTMLElement {
  #controlBrand;
  static { isTextareaControl = value => cssNativeElementBrand(value) && #controlBrand in value; }
  constructor(doc, tag, ns, token) {
    if (token !== textControlInterfaceToken) { const custom = constructCustomElement(new.target); if (custom !== null) return custom; throw new TypeError('Illegal constructor'); }
    super(doc, tag, htmlElementToken);
  }
  createValueRange(start, end) { return createControlValueRange(this, start, end, arguments.length, false); }
}
for (const Type of [HTMLInputElement, HTMLTextAreaElement]) {
  Object.defineProperty(Type, 'length', {value:0});
  Object.defineProperty(Type.prototype, Symbol.toStringTag, {value:Type.name, configurable:true});
  for (const name of ['value', 'defaultValue', 'type', 'checked', 'defaultChecked', 'selected', 'disabled', 'required', 'readOnly', 'selectionStart', 'selectionEnd', 'selectionDirection', 'setSelectionRange', 'setRangeText', 'select']) Object.defineProperty(Type.prototype, name, Object.getOwnPropertyDescriptor(Element.prototype, name));
  Object.defineProperty(Type.prototype, 'createValueRange', {...Object.getOwnPropertyDescriptor(Type.prototype, 'createValueRange'), enumerable:true});
}
// Each real text-control interface checks its own private receiver brand.
for (const [Type, brand] of [[HTMLInputElement,isInputControl],[HTMLTextAreaElement,isTextareaControl]]) {
  for (const key of ['validity','willValidate','validationMessage','checkValidity','reportValidity','setCustomValidity']) {
    const descriptor=Object.getOwnPropertyDescriptor(Element.prototype,key);
    if (descriptor.get) {
      const get=descriptor.get;
      descriptor.get=function() { if(!brand(this)) throw new TypeError('Illegal invocation');return cssOriginApply(get,this,[]); };
    } else {
      const method=descriptor.value;
      descriptor.value=function(...args) { if(!brand(this)) throw new TypeError('Illegal invocation');return cssOriginApply(method,this,args); };
    }
    Object.defineProperty(Type.prototype,key,{...descriptor,enumerable:true});
  }
}
function updateOpaqueValue(control, start, end, oldValue, newValue) {
  if (!hasActiveOpaqueRanges() || !cssOriginApply(rangeWeakGet, opaqueControlSnapshots, [control])) return;
  replaceOpaqueValueRanges(control, start, end, oldValue, newValue);
  cssOriginApply(rangeWeakGet, opaqueControlSnapshots, [control]).value = newValue;
}
function syncOpaqueControls(type, removed) {
  if (!hasActiveOpaqueRanges()) return;
  forEachOpaqueControl(control => {
    const snapshot = cssOriginApply(rangeWeakGet, opaqueControlSnapshots, [control]);
    if(!snapshot)return;
    const currentType = isInputControl(control) ? inputControlType(control) : null;
    if (snapshot.type !== currentType) { disconnectOpaqueValueRanges(control); return; }
    const value = textControlValue(control);
    if (type !== 'reset' && isInputControl(control) && !textControlState(control)?.dirty) snapshot.value = value;
    else updateOpaqueValue(control, 0, snapshot.value.length, snapshot.value, value);
  });
}

// ------------------------------------------------------------- SVGElement ----
// SVG elements expose their geometry/identity attributes as SVGAnimated{String,Length,
// Rect} objects (el.className.baseVal, rect.width.baseVal.value, svg.viewBox.baseVal),
// not the plain strings/numbers HTML uses. A real subclass keeps these off every HTML
// element (zero regression, zero hot-path cost — the wrappers are built on access only).
// Instantiated by newElement() whenever the namespace is "svg".
Object.defineProperty(Element.prototype, 'webkitMatchesSelector', {enumerable: true});
classListGetAttribute = Element.prototype.getAttributeNS;
classListSetAttribute = Element.prototype.setAttributeNS;

export class SVGElement extends Element {
  // className is a readonly SVGAnimatedString in the spec; we still allow assigning a
  // string (common habit) by writing the class attribute, but reads return the wrapper.
  get className() { return new SVGAnimatedString(this, 'class'); }
  set className(v) { this.setAttributeNS(null, 'class', String(v)); }

  get viewBox() { return new SVGAnimatedRect(this, 'viewBox'); }

  // Honest geometry stubs (consistent with stubs.mjs — no layout engine, so zeros).
  getBBox() { return { x: 0, y: 0, width: 0, height: 0 }; }
  getCTM() { return null; }
  getScreenCTM() { return null; }
  get ownerSVGElement() {
    let p = this.parentNode;
    while (p && p.nodeType === ELEMENT_NODE) { if (p.localName === 'svg') return p; p = p.parentNode; }
    return null;
  }
}
// Length-valued geometry attributes → SVGAnimatedLength (built lazily per read).
for (const attr of SVG_LENGTH_ATTRS) {
  Object.defineProperty(SVGElement.prototype, attr, {
    configurable: true,
    get() { return new SVGAnimatedLength(this, attr); },
    set(v) { this.setAttribute(attr, v != null && v.baseVal ? String(v.baseVal.value) : String(v)); },
  });
}

// MathML-namespace elements are MathMLElements (turbo-dom#87); the interface adds no members
// over Element here (style / dataset / focus live on Element in this runtime).
export class MathMLElement extends Element {}

const htmlAnchorToken = {};
export class HTMLAnchorElement extends HTMLElement {
  constructor(...args) {
    const [token, document, localName = 'a'] = args;
    if (token !== htmlAnchorToken) {
      const custom = new.target ? constructCustomElement(new.target) : null;
      if (custom !== null) return custom;
      throw new TypeError('Illegal constructor');
    }
    super(document, localName, htmlElementToken);
  }
}


const legacyElementToken = {}, legacyElementTypes = new WeakMap(), legacyInterfaceNames = new WeakMap();
const legacyNameExec=RegExp.prototype.exec;
const legacyReservedNames=new Set(['annotation-xml','color-profile','font-face','font-face-src','font-face-uri','font-face-format','font-face-name','missing-glyph']);
function legacyCustomName(name) {
  const first=piCall(classCodeAt,name,0);
  return first>=97 && first<=122 && piCall(piIndexOf,name,'-')>=0 && !cssOriginApply(legacyNameExec,/[\x00\t\n\f\r \/>A-Z]/,[name]) && !cssOriginApply(classListSetHas,legacyReservedNames,[name]);
}
function legacyElementClass(name,localName) {
  const Type = class extends HTMLElement {
    constructor(token, document, tag) {
      if (token !== legacyElementToken) throw new TypeError('Illegal constructor');
      super(document, tag, htmlElementToken);
      cssOriginApply(realmSet, legacyElementTypes, [this, Type]);
    }
  };
  cssOriginDefine(Type, 'name', {value:name, configurable:true});
  cssOriginDefine(Type, 'length', {value:0, configurable:true});
  cssOriginDefine(Type,Symbol.hasInstance,{__proto__:null,configurable:true,value:function(value){return this===Type ? cssOriginApply(realmGet,legacyElementTypes,[value])===Type : cssOriginApply(realmHasInstance,this,[value]);}});
  cssOriginDefine(Type.prototype, Symbol.toStringTag, {value:name, configurable:true});
  cssOriginApply(cssOriginAdd, tokenElementConstructors, [Type]);
  cssOriginApply(realmSet,legacyInterfaceNames,[Type,localName]);
  return Type;
}
export const HTMLDirectoryElement = legacyElementClass('HTMLDirectoryElement','dir');
export const HTMLFontElement = legacyElementClass('HTMLFontElement','font');
export const HTMLFrameElement = legacyElementClass('HTMLFrameElement','frame');
export const HTMLFrameSetElement = legacyElementClass('HTMLFrameSetElement','frameset');
export const HTMLParamElement = legacyElementClass('HTMLParamElement','param');
export const HTMLUnknownElement = legacyElementClass('HTMLUnknownElement');
const knownHtmlNames = new Set(('a abbr acronym address area article aside audio b base basefont bdi bdo big blockquote body br button canvas caption center cite code col colgroup data datalist dd del details dfn dialog dir div dl dt em embed fencedframe fieldset figcaption figure font footer form frame frameset h1 h2 h3 h4 h5 h6 head header hgroup hr html i iframe img input ins kbd label legend li link listing main map mark marquee menu meta meter nav nobr noembed noframes noscript object ol optgroup option output p param picture plaintext pre progress q rb rp rt rtc ruby s samp script search section select selectedcontent slot small source span strike strong style sub summary sup table tbody td template textarea tfoot th thead time title tr track tt u ul var video wbr xmp').split(' '));
function legacyElementType(tag, ns) {
  if (ns !== '') return null;
  switch(tag) {
    case 'dir': return HTMLDirectoryElement;
    case 'font': return HTMLFontElement;
    case 'frame': return HTMLFrameElement;
    case 'frameset': return HTMLFrameSetElement;
    case 'param': return HTMLParamElement;
  }
  return cssOriginApply(classListSetHas, knownHtmlNames, [tag]) || legacyCustomName(tag) ? null : HTMLUnknownElement;
}
function applyLegacyElementRealm(node, realm) {
  const Type = cssOriginApply(realmGet, legacyElementTypes, [node]);
  if (Type) realmSetPrototype(node, realm ? realm.legacyPrototype(Type) : Type.prototype);
}

const hyperlinkTokens=['noopener','noreferrer','opener'];
const linkRelTokens=['alternate','apple-touch-icon','apple-touch-icon-precomposed','canonical','compression-dictionary','dns-prefetch','icon','manifest','modulepreload','next','preconnect','prefetch','preload','prerender','stylesheet'];
const sandboxTokens=['allow-downloads','allow-forms','allow-modals','allow-orientation-lock','allow-pointer-lock','allow-popups','allow-popups-to-escape-sandbox','allow-presentation','allow-same-origin','allow-scripts','allow-storage-access-by-user-activation','allow-top-navigation','allow-top-navigation-by-user-activation','allow-same-site-none-cookies'];
function tokenElementClass(name,tag) {
  const Type=class extends HTMLElement {
    constructor(...args){const token=args[0],document=args[1];if(token!==tokenElementToken){const custom=new.target?constructCustomElement(new.target):null;if(custom!==null)return custom;throw new TypeError('Illegal constructor');}super(document,args[2]??tag,htmlElementToken);}
  };
  cssOriginDefine(Type,'name',{value:name,configurable:true});cssOriginApply(cssOriginAdd,tokenElementConstructors,[Type]);
  cssOriginDefine(Type.prototype,Symbol.toStringTag,{value:name,configurable:true});return Type;
}
export const HTMLAreaElement=tokenElementClass('HTMLAreaElement','area');
export const HTMLLinkElement=tokenElementClass('HTMLLinkElement','link');
export const HTMLIFrameElement=tokenElementClass('HTMLIFrameElement','iframe');
export const HTMLCanvasElement=tokenElementClass('HTMLCanvasElement','canvas');
export const HTMLVideoElement=tokenElementClass('HTMLVideoElement','video');
installCanvas(HTMLCanvasElement,HTMLVideoElement,tokenListInterface,
  (c,name)=>cssOriginApply(classListGetAttribute,c,[null,name]),
  (c,name,value)=>cssOriginApply(classListSetAttribute,c,[null,name,value]),collectionElementDocument,domError);
for(const name of ['contentWindow','contentDocument'])cssOriginDefine(HTMLIFrameElement.prototype,name,{
  configurable:true,enumerable:true,get(){tokenListInterface(this,'','iframe');return readHostedFrame(this,collectionElementDocument(this),name);},
});
export const HTMLHeadingElement=tokenElementClass('HTMLHeadingElement','h1');
export const HTMLHtmlElement=tokenElementClass('HTMLHtmlElement','html');
export const HTMLBodyElement=tokenElementClass('HTMLBodyElement','body');
for(const [Type,tag]of [[HTMLBodyElement,'body'],[HTMLFrameSetElement,'frameset']])installBodyWindowEvents(Type,node=>{
  tokenListInterface(node,'',tag);
  return collectionElementDocument(node)?.defaultView??null;
});
export const HTMLDivElement=tokenElementClass('HTMLDivElement','div');
export const HTMLOutputElement=tokenElementClass('HTMLOutputElement','output');
export const HTMLLabelElement=tokenElementClass('HTMLLabelElement','label');
export const HTMLScriptElement=tokenElementClass('HTMLScriptElement','script');
export const HTMLTemplateElement=tokenElementClass('HTMLTemplateElement','template');
export const HTMLFormElement=tokenElementClass('HTMLFormElement','form');
export const HTMLSelectElement=tokenElementClass('HTMLSelectElement','select');
cssOriginDefine(HTMLSelectElement.prototype,'value',cssOriginDescriptor(Element.prototype,'value'));
export const HTMLTableElement=tokenElementClass('HTMLTableElement','table');
export const HTMLTableSectionElement=tokenElementClass('HTMLTableSectionElement','tbody');
export const HTMLTableRowElement=tokenElementClass('HTMLTableRowElement','tr');
export const HTMLTableCellElement=tokenElementClass('HTMLTableCellElement','td');
const tableCollections=new WeakMap(), tableMapGet=WeakMap.prototype.get, tableMapSet=WeakMap.prototype.set;
const tableRemoveChild=Node.prototype.removeChild, tableIncludes=Array.prototype.includes;
function tableTag(node) {return cssNativeElementBrand(node)&&collectionElementNamespace(node)===''?formControlName(node):null;}
function tableInterface(node,tags) {
  const tag=tableTag(node);
  if(tag===null || !cssOriginApply(tableIncludes,tags,[tag]))throw new TypeError('Illegal invocation');
}
function tableDirectChildren(root,tags) {
  const children=internalChildren(root),result=[];
  for(let i=0;i<children.length;i++)if(cssOriginApply(tableIncludes,tags,[tableTag(children[i])]))piAppend(result,children[i]);
  return result;
}
function appendTableSectionRows(child, tag, head, body, foot) {
  const rows=tableDirectChildren(child,['tr']),target=tag==='thead'?head:tag==='tfoot'?foot:body;
  for(let j=0;j<rows.length;j++)piAppend(target,rows[j]);
}
function tableRows(root) {
  const children=internalChildren(root),head=[],body=[],foot=[];
  for(let i=0;i<children.length;i++) {
    const child=children[i],tag=tableTag(child);
    if(tag==='tr')piAppend(body,child);
    else if(tag==='thead'||tag==='tbody'||tag==='tfoot') {
      appendTableSectionRows(child,tag,head,body,foot);
    }
  }
  for(let i=0;i<body.length;i++)piAppend(head,body[i]);
  for(let i=0;i<foot.length;i++)piAppend(head,foot[i]);
  return head;
}
function tableCollection(root,name,read) {
  let state=cssOriginApply(tableMapGet,tableCollections,[root]);
  if(!state){state={__proto__:null};cssOriginApply(tableMapSet,tableCollections,[root,state]);}
  return state[name]??=(liveHTMLCollection(()=>read(root), root));
}
for(const [Type,tags,name,read] of [
  [HTMLTableElement,['table'],'tBodies',root=>tableDirectChildren(root,['tbody'])],
  [HTMLTableElement,['table'],'rows',tableRows],
  [HTMLTableSectionElement,['thead','tbody','tfoot'],'rows',root=>tableDirectChildren(root,['tr'])],
  [HTMLTableRowElement,['tr'],'cells',root=>tableDirectChildren(root,['td','th'])]
]){
  const descriptor=cssOriginDescriptor({get [name](){tableInterface(this,tags);return tableCollection(this,name,read);}},name);
  cssOriginDefine(Type.prototype,name,descriptor);
}
cssOriginDefine(HTMLTableElement.prototype,'deleteRow',{enumerable:true,configurable:true,writable:true,value:({deleteRow(index){
  tableInterface(this,['table']);
  if(!arguments.length)throw new TypeError('Index required');
  index=(+index)>>0;
  const rows=tableRows(this);
  if(index < -1 || index>=rows.length)throw domError('IndexSizeError','Row index out of range');
  const row=rows[index===-1?rows.length-1:index];
  if(row)cssOriginApply(tableRemoveChild,privateParent(row),[row]);
}}).deleteRow});

export class SVGAElement extends SVGElement {
  constructor(...args){const token=args[0],document=args[1];if(token!==svgAnchorToken)throw new TypeError('Illegal constructor');super(document,'a','svg');}
}
cssOriginApply(cssOriginAdd,tokenElementConstructors,[SVGAElement]);
cssOriginDefine(SVGAElement.prototype,Symbol.toStringTag,{value:'SVGAElement',configurable:true});
function installTokenAttribute(Type,namespace,tag,property,attribute,supported) {
  const get=function(){tokenListInterface(this,namespace,tag);return tokenListFor(this,attribute,supported);};
  const set=function(value){const list=cssOriginApply(get,this,[]);list.value=value;};
  cssOriginDefine(get,'name',{value:'get '+property,configurable:true});cssOriginDefine(set,'name',{value:'set '+property,configurable:true});
  cssOriginDefine(Type.prototype,property,{get,set,enumerable:true,configurable:true});
}
for(const [Type,namespace,tag,property,attribute,supported] of [
 [HTMLAnchorElement,'','a','relList','rel',hyperlinkTokens],[HTMLAreaElement,'','area','relList','rel',hyperlinkTokens],
 [HTMLLinkElement,'','link','relList','rel',linkRelTokens],[HTMLLinkElement,'','link','sizes','sizes',null],
 [HTMLIFrameElement,'','iframe','sandbox','sandbox',sandboxTokens],[HTMLOutputElement,'','output','htmlFor','for',null],
 [HTMLFormElement,'','form','relList','rel',hyperlinkTokens],[SVGAElement,'svg','a','relList','rel',hyperlinkTokens]
])installTokenAttribute(Type,namespace,tag,property,attribute,supported);
for(const [Type,tag] of [[HTMLLabelElement,'label'],[HTMLScriptElement,'script'],[HTMLTemplateElement,'template']]){
 cssOriginDefine(Type.prototype,'htmlFor',{enumerable:true,configurable:true,
 get(){tokenListInterface(this,'',tag);return cssOriginApply(classListGetAttribute,this,[null,'for'])||'';},
 set(value){tokenListInterface(this,'',tag);const text=`${value}`;cssOriginApply(classListSetAttribute,this,[null,'for',text]);}});
}
const tokenElementTypes = {__proto__:null,
 html:HTMLHtmlElement,body:HTMLBodyElement,div:HTMLDivElement,
 table:HTMLTableElement, thead:HTMLTableSectionElement, tbody:HTMLTableSectionElement, tfoot:HTMLTableSectionElement,
 tr:HTMLTableRowElement, td:HTMLTableCellElement, th:HTMLTableCellElement, area:HTMLAreaElement, link:HTMLLinkElement,
 h1:HTMLHeadingElement,h2:HTMLHeadingElement,h3:HTMLHeadingElement,h4:HTMLHeadingElement,h5:HTMLHeadingElement,h6:HTMLHeadingElement,
 canvas:HTMLCanvasElement, video:HTMLVideoElement,
 iframe:HTMLIFrameElement, output:HTMLOutputElement, label:HTMLLabelElement, script:HTMLScriptElement,
 template:HTMLTemplateElement, form:HTMLFormElement, select:HTMLSelectElement,
};
function tokenElementType(tag,ns) {
 if(ns==='svg'&&tag==='a')return SVGAElement;
 if(ns!=='')return null;
 return tokenElementTypes[tag] ?? null;
}

// createElement's ElementCreationOptions `is` (a string options argument is ignored, as Chrome).
const isOption = (options) => (options !== null && typeof options === 'object' && options.is !== undefined ? String(options.is) : null);

// Element factory: SVG namespace → SVGElement, MathML → MathMLElement, everything else → Element. One place so
// every construction site (buffer inflation, innerHTML, cloneNode, createElementNS) agrees.
function newElement(doc, tag, ns) {
  const Legacy=legacyElementType(tag,ns);
  if(Legacy) { const node=new Legacy(legacyElementToken,doc,tag); applyLegacyElementRealm(node,nodeCreationRealm(node)); return node; }
  const Type=tokenElementType(tag,ns);if(Type)return new Type(Type===SVGAElement?svgAnchorToken:tokenElementToken,doc,tag);
  return newBasicElement(doc, tag, ns);
}
function activateHyperlink(element,event) {
  if(element.isConnected && element.hasAttribute('href')) hyperlinkActivationHosts.get(privateOwner(element))?.(element,event);
}
function newBasicHtmlElement(doc,tag) {
  if(tag==='input')return new HTMLInputElement(doc,tag,'',textControlInterfaceToken);
  if(tag==='textarea')return new HTMLTextAreaElement(doc,tag,'',textControlInterfaceToken);
  if(tag==='a')return new HTMLAnchorElement(htmlAnchorToken,doc,tag);
  return new HTMLElement(doc,tag,htmlElementToken);
}
function newBasicElement(doc, tag, ns) {
  if(ns==='svg')return new SVGElement(doc,tag,ns);
  if(ns==='math')return new MathMLElement(doc,tag,ns);
  if(ns==='')return newBasicHtmlElement(doc,tag);
  return new Element(doc,tag,ns);
}


// ---------------------------------------------------- DocumentFragment ----
export class DocumentFragment extends Node {
  #fragmentBrand;
  static { isRuntimeFragment = value => value !== null && (typeof value === 'object' || typeof value === 'function') && #fragmentBrand in value; }
  get nodeType() { return DOCUMENT_FRAGMENT_NODE; }
  get nodeName() { return '#document-fragment'; }
  querySelector(sel) { if(!isRuntimeFragment(this))throw selectorTypeError('Illegal invocation'); if (typeof sel !== 'string') { if (arguments.length === 0) throw selectorTypeError('Selector required'); if(typeof sel==='symbol')throw selectorTypeError('Cannot convert a Symbol value to a string');sel = `${sel}`; } return cachedQS(this, sel); }
  querySelectorAll(sel) { if(!isRuntimeFragment(this))throw selectorTypeError('Illegal invocation'); if (typeof sel !== 'string') { if (arguments.length === 0) throw selectorTypeError('Selector required'); if(typeof sel==='symbol')throw selectorTypeError('Cannot convert a Symbol value to a string');sel = `${sel}`; } return cachedQSA(this, sel); }
  getElementById(id) {
    void this.#fragmentBrand;
    if (arguments.length === 0) throw new TypeError('One argument required');
    id = `${id}`;
    if (id === '') return null;
    const lists = cssNativeArray(), positions = cssNativeArray();
    let children = cssOriginApply(labelChildren, this, []), index = 0, depth = 0;
    for (;;) {
      if (index >= children.length) {
        if (depth === 0) return null;
        children = lists[--depth]; index = positions[depth];
        continue;
      }
      const node = children[index++];
      if (!cssNativeElementBrand(node)) continue;
      if (cssOriginApply(classListGetAttribute, node, [null, 'id']) === id) return node;
      const next = cssOriginApply(labelChildren, node, []);
      if (next.length) {
        lists[depth] = children; positions[depth++] = index;
        children = next; index = 0;
      }
    }
  }
  get children() { if (this.__childrenList) return this.__childrenList; const self = this; return (this.__childrenList = liveHTMLCollection(() => internalChildren(self).filter((n) => n.nodeType === ELEMENT_NODE), self)); }
  // ParentNode element traversal (template content, fragments)
  get firstElementChild() { return internalChildren(this).find((n) => n.nodeType === ELEMENT_NODE) ?? null; }
  get lastElementChild() { return internalChildren(this).findLast((n) => n.nodeType === ELEMENT_NODE) ?? null; }
  get childElementCount() { return internalChildren(this).filter((n) => n.nodeType === ELEMENT_NODE).length; }
  replaceChildren(...nodes) { if (!isRuntimeFragment(this)) throw new TypeError('Illegal invocation'); return cssOriginApply(replaceChildrenCore, this, nodes); }
  moveBefore(node, child) { if (!isRuntimeFragment(this)) throw new TypeError('Illegal invocation'); if (arguments.length < 2) throw new TypeError('Two arguments required'); parentMoveBefore(this, node, child); }
  append(...nodes) { if (!isRuntimeFragment(this)) throw new TypeError('Illegal invocation'); parentAppend(this, nodes); }
  prepend(...nodes) { if (!isRuntimeFragment(this)) throw new TypeError('Illegal invocation'); parentPrepend(this, nodes); }
  __clone(doc, deep, importedRealm) {
    const f = applyNodeCreationRealm(new DocumentFragment(doc), importedRealm === undefined ? nodeCreationRealm(this) : importedRealm);
    if (deep) setPrivateKids(f, cssNativeArray(cloneKids(this, f, doc, importedRealm))); // direct __kids build (see Element.__clone)
    return f;
  }
}

// A real shadow root: a detached document-fragment subtree with a back-reference
// to its host element. `__isShadowRoot` is the duck-typed flag events.mjs and
// Node.getRootNode/isConnected branch on (no import cycle). Encapsulation is free
// — the host's __children() never includes this subtree, so querySelector /
// getElementsBy* / matching never reach in.
export class ShadowRoot extends DocumentFragment {
  #shadowBrand;
  #host; #mode; #delegatesFocus;
  get host() { return this.#host; }
  get mode() { return this.#mode; }
  get delegatesFocus() { return this.#delegatesFocus; }
  get serializable() { void this.#shadowBrand; return cssOriginApply(documentBaseMapGet,shadowCloneOptions,[this]).serializable; }
  get slotAssignment() { void this.#shadowBrand; return cssOriginApply(documentBaseMapGet,shadowCloneOptions,[this]).slotAssignment; }
  get customElementRegistry() { return documentCustomRegistry(privateOwner(this)) ?? null; }
  get onslotchange() { void this.#shadowBrand; return this.__onslotchange ?? null; }
  set onslotchange(value) { void this.#shadowBrand; const old=this.__onslotchange; if(old)this.removeEventListener('slotchange',old); this.__onslotchange=typeof value==='function'?value:null; if(this.__onslotchange)this.addEventListener('slotchange',this.__onslotchange); }
  static { privateShadowHost = node=>node.#host; isRuntimeShadowRoot = value => value !== null && (typeof value === 'object' || typeof value === 'function') && #shadowBrand in value; }
  constructor(host, mode = 'open', delegatesFocus = false, clonable = false, serializable = false, slotAssignment = 'named') {
    super(host.ownerDocument);
    applyNodeCreationRealm(this, nodeCreationRealm(host));
    cssOriginApply(documentBaseMapSet, shadowCloneOptions, [this, {__proto__:null, mode, delegatesFocus:!!delegatesFocus, clonable:!!clonable,serializable:!!serializable,slotAssignment}]);
    this.#host = host;
    this.#mode = mode;
    this.#delegatesFocus = !!delegatesFocus;
    this.__isShadowRoot = true;
  }
  get clonable() {
    const options = cssOriginApply(documentBaseMapGet, shadowCloneOptions, [this]);
    if (!options) throw new TypeError('Illegal invocation');
    return options.clonable;
  }
  get nodeName() { return '#document-fragment'; }
  get innerHTML() { return serializeInner(this, !isHtmlDocument(this.ownerDocument)); }
  set innerHTML(html) {
    if (ceScope(this.ownerDocument)) { withReactions(METHOD.setShadowInnerHTML, this, [html]); return; }
    replaceAllWithMarkup(this, null, html); // no context element → body
  }
  getElementById(id) {
    let found = null;
    const visit = (node) => {
      const kids = internalChildren(node);
      for (let i = 0; i < kids.length; i++) {
        const c = kids[i];
        if (c.nodeType !== ELEMENT_NODE) continue;
        if (c.getAttributeNS(null, 'id') === id) { found = c; return; }
        visit(c);
        if (found) return;
      }
    };
    visit(this);
    return found;
  }
  getElementsByTagName(tag) { if (arguments.length < 1) throw new TypeError('Required arguments missing');
    const self = this, raw = String(tag), t = isHtmlDocument(namespaceOwnData(this, 'ownerDocument')) ? asciiLowerTagName(raw) : raw;
    let cv = -1, ca, cachedDoc; // version-cache the subtree walk within this collection (live; re-walk on mutation)
    return liveHTMLCollection(() => { const d = self.ownerDocument, v = d ? (d.__version || 0) : 0; if (d === cachedDoc && v === cv) return ca; cachedDoc = d; cv = v; return (ca = collectByTag(self, raw, t)); }, self);
  }
  getElementsByClassName(cls) {
    if (arguments.length === 0) throw new TypeError('Class name required');
    cls = `${cls}`;
    const self = this, classes = splitClasses(cls);
    let cv = -1, ca;
    return liveHTMLCollection(() => { const d = self.ownerDocument, v = d ? (d.__version || 0) : 0; if (v === cv) return ca; cv = v; return (ca = collectByClass(self, classes)); }, self);
  }
  // the topmost root of any node within is this shadow root, never the document
  get activeElement() { return focusedInRoot(this.ownerDocument.__active, this); }
}

// ------------------------------------------------------------ helpers ----
// Web IDL converts every Node-or-DOMString before entering the DOM algorithm.
const variadicSetPrototype = Object.setPrototypeOf, variadicArrayPrototype = Array.prototype;
function variadicArray() { const array = []; variadicSetPrototype(array, null); return array; }
function convertNodeArguments(nodes) {
  let convertedAlready = true;
  for (let i=0; i<nodes.length; i++) if (typeof nodes[i] !== 'string' && !cssNativeNodeBrand(nodes[i])) { convertedAlready = false; break; }
  if (convertedAlready) return nodes;
  const converted = variadicArray();
  for (let i=0; i<nodes.length; i++) converted[i] = cssNativeNodeBrand(nodes[i]) ? nodes[i] : `${nodes[i]}`;
  variadicSetPrototype(converted, variadicArrayPrototype);
  return converted;
}
function toNode(doc, n, realm) { return typeof n === 'string' ? new Text(doc, n, realm) : n; }
function nodesToTreeNodes(doc, nodes, realm) {
  // The rest or conversion array is private and has an own slot for each item.
  for (let i=0; i<nodes.length; i++) if (typeof nodes[i] === 'string') nodes[i] = toNode(doc, nodes[i], realm);
  return nodes;
}

// Fragment-parse `html` with `context` (an element; null = <body>) into owned nodes of
// `doc`. Elements in other namespaces parse like <body> too.
// Fragment-buffer memo: like index.mjs parseBufferCached, but keyed on (context, html) and
// holding a read-only Buffer. The SoA is immutable, so one Buffer can back every innerHTML=
// with the same markup; each call inflates FRESH owned nodes from it (never the buffer).
const __fragCache = new Map();
const __FRAG_CACHE_MAX = 64;
function parseFragmentBufferCached(binding, html, context) {
  const key = context + '\x00' + html;
  const hit = __fragCache.get(key);
  if (hit !== undefined) return hit;
  const buf = new Buffer(binding.parseFragmentBuffer(html, context));
  // Evict the single oldest entry on overflow (Map keeps insertion order).
  if (__fragCache.size >= __FRAG_CACHE_MAX) __fragCache.delete(__fragCache.keys().next().value);
  __fragCache.set(key, buf);
  return buf;
}
// Inflate a fragment subtree into FULLY-OWNED nodes of `doc`, straight from the SoA columns
// (the lazy twin of __inflateNested — same owned shape, read from the buffer not a JS tree).
function inflateOwnedTemplateContent(node,doc,buf,idx) {
    const limit = cssOriginApply(treeBufferLimit, buf, []); let steps = 0;
    for (let c = cssOriginApply(treeBufferFirst, buf, [idx]); c !== -1; c = cssOriginApply(treeBufferNext, buf, [c])) {
      if (!treeInteger(c) || c < 0 || c >= limit || ++steps > limit) throw new TypeError('Invalid parser child chain');
      if (cssOriginApply(treeBufferType, buf, [c]) === DOCUMENT_FRAGMENT_NODE && cssOriginApply(treeBufferTag, buf, [c]) === 'content') {
        node.__content = inflateOwnedFromBuffer(privateTemplateDocument(doc), buf, c, DOCUMENT_FRAGMENT_NODE);
        break;
      }
    }
}
function inflateOwnedElement(doc, buf, idx) {
  const tag = cssOriginApply(treeBufferTag, buf, [idx]);
  const node = newElement(doc, tag, cssOriginApply(treeBufferNamespace, buf, [idx]));
  setPrivateAttributeRows(node, parsedElementAttributes(node,cssOriginApply(treeBufferAttrs, buf, [idx])));
  // the fragment parser reads `is` at creation, like the initial parse (custom-elements.mjs)
  if (node.__ns === '' && privateAttributeRows(node).length !== 0) parsedIsAttribute(node);
  if (tag === 'template') {
    inflateOwnedTemplateContent(node,doc,buf,idx);
  }
  return node;
}
function inflateOwnedKids(doc, buf, idx, node) {
  const kids = [];
  for (let c = buf.firstChild(idx); c !== -1; c = buf.nextSib(c)) {
    const nt = buf.nodeType(c);
    // a template's `content` fragment is not a child — it's `.content` (handled above)
    if (nt === DOCUMENT_FRAGMENT_NODE && buf.tagName(c) === 'content') continue;
    const child = inflateOwnedFromBuffer(doc, buf, c, nt);
    setPrivateParent(child, node);
    kids.push(child);
  }
  return kids;
}
function constructOwnedFromBuffer(doc, buf, idx, nt) {
  let node;
  switch (nt) {
    case ELEMENT_NODE: node = inflateOwnedElement(doc, buf, idx); break;
    case TEXT_NODE: node = new Text(doc, cssOriginApply(treeBufferText, buf, [idx])); break;
    case COMMENT_NODE: node = new Comment(doc, cssOriginApply(treeBufferText, buf, [idx])); break;
    case PROCESSING_INSTRUCTION_NODE: node = constructXmlInstance(ProcessingInstruction, [processingInstructionToken, doc, cssOriginApply(treeBufferTag, buf, [idx]), cssOriginApply(treeBufferText, buf, [idx])], ProcessingInstruction.prototype); break;
    case DOCUMENT_TYPE_NODE: node = new DocumentType(doc, cssOriginApply(treeBufferText, buf, [idx]), cssOriginApply(treeBufferPublicId, buf, [idx]), cssOriginApply(treeBufferSystemId, buf, [idx])); break;
    case DOCUMENT_FRAGMENT_NODE: node = new DocumentFragment(doc); break;
    default: node = new Comment(doc, ''); break;
  }
  return node;
}
function inflateOwnedFromBuffer(doc, buf, idx, nt) {
  const node = constructOwnedFromBuffer(doc, buf, idx, nt);
  if (nt !== TEXT_NODE && nt !== COMMENT_NODE && nt !== PROCESSING_INSTRUCTION_NODE && nt !== DOCUMENT_TYPE_NODE) setPrivateKids(node, cssNativeArray(inflateOwnedKids(doc, buf, idx, node)));
  return node;
}
// The html5lib context string for a fragment parse: "" (no element / body context),
// a bare local name (HTML), or "<ns> <local>" for an svg/math context element.
function fragmentContextName(context) {
  if (context === null) return '';
  const ns = context.__ns;
  if (ns === '') return context.localName;
  return ns === 'svg' || ns === 'math' ? `${ns} ${context.localName}` : '';
}
// SoA fast path: the fragment root's top-level children, inflated as owned nodes of `doc`.
function bufferFragmentNodes(doc, buf) {
  const nodes = [];
  for (let c = buf.firstChild(0); c !== -1; c = buf.nextSib(c)) nodes.push(inflateOwnedFromBuffer(doc, buf, c, buf.nodeType(c)));
  return nodes;
}
// Fallback (injected bindings with no parseFragmentBuffer): the nested parse tree.
// (template contents never sit at the top level: they hang off their <template>)
function nestedFragmentNodes(doc, frag) {
  const nodes = [];
  for (const rawChild of frag.children) nodes.push(doc.__inflateNested(rawChild));
  return nodes;
}
const htmlPiCharCodeAt = String.prototype.charCodeAt, htmlPiNativeWellFormed = String.prototype.isWellFormed;
const htmlPiStartsWith = String.prototype.startsWith, htmlPiEndsWith = String.prototype.endsWith;
function htmlPiOnlyScript(source) {
  return piCall(htmlPiStartsWith, source, '<script>') && piCall(htmlPiEndsWith, source, '</script>')
    && piCall(piIndexOf, source, '</', 8) === source.length - 9;
}
function htmlPiRawTextName(name) {
  return name === 'title' || name === 'textarea' || name === 'script' || name === 'style'
      || name === 'xmp' || name === 'iframe' || name === 'noembed' || name === 'noframes';
}
function htmlPiRawTextWithoutEndTag(name, source) {
  return (htmlPiRawTextName(name) || name === 'plaintext') && piCall(piIndexOf, source, '</') < 0;
}
function htmlPiWellFormed(source) {
  if (typeof htmlPiNativeWellFormed === 'function') return piCall(htmlPiNativeWellFormed, source);
  for (let i = 0; i < source.length; i++) {
    const unit = piCall(htmlPiCharCodeAt, source, i);
    if (unit >= 0xd800 && unit <= 0xdbff) {
      const next = piCall(htmlPiCharCodeAt, source, ++i);
      if (!(next >= 0xdc00 && next <= 0xdfff)) return false;
    } else if (unit >= 0xdc00 && unit <= 0xdfff) return false;
  }
  return true;
}
function htmlPiOwnValue(object, name) {
  const field = cssOriginDescriptor(object, name);
  return field && piHasOwn(field, 'value') ? field.value : undefined;
}
const htmlPiSafeInteger = Number.isSafeInteger;
function htmlPiBufferedContext(owner, buffer, context, index) {
  if (!buffer || !htmlPiSafeInteger(index) || index < 0 || privateIndex(context) !== index) return false;
  const cached = privateCacheEntry(owner, index);
  return !!cached && piHasOwn(cached, 'value') && cached.value === context;
}
function htmlPiBufferedEncoding(context, index) {
  let value;
  try {
    const owner = collectionElementDocument(context), buffer = owner && privateBuffer(owner);
    if (!htmlPiBufferedContext(owner, buffer, context, index)) return undefined;
    if (cssOriginApply(treeBufferType, buffer, [index]) !== 1 || cssOriginApply(treeBufferNamespace, buffer, [index]) !== 'math'
      || cssOriginApply(treeBufferTag, buffer, [index]) !== 'annotation-xml') return undefined;
    const count = cssOriginApply(treeBufferAttributeCount, buffer, [index]);
    if (!htmlPiSafeInteger(count) || count > 4096) return undefined;
    value=cssOriginApply(treeBufferAttrGetPlain, buffer, [index, 'encoding']);
  } catch {}
  return value;
}
function htmlPiEncoding(context) {
  const attrs=privateAttributeRows(context);
  if(attrs===undefined) { const index=privateAttributeIndex(context); return index===-1 ? null : htmlPiBufferedEncoding(context,index); }
  if(attrs.length>4096) return undefined;
  for(let i=0;i<attrs.length;i++) { const row=attrs[i]; if(row.name==='encoding' && row.prefix==='' && attributeNamespace(row)===null) return row.value; }
  return null;
}

function htmlPiFormElement(node) {
  if(cssOriginDescriptor(node,'localName'))return undefined;
  const name = formControlName(node);
  const ns = cssOriginDescriptor(node, '__ns');
  if (typeof name !== 'string' || !ns || !piHasOwn(ns, 'value')) return undefined;
  const namespace = collectionElementNamespace(node);
  if (ns.value !== namespace) return undefined;
  return name === 'form' && namespace === '';
}
function htmlPiFormAncestor(context) {
  let node = context;
  for (let count = 0; node !== null && count < 1024; count++) {
    if (!cssNativeNodeBrand(node)) return undefined;
    if (cssNativeElementBrand(node)) {
      const form = htmlPiFormElement(node);
      if (form !== false) return form;
    }
    node = privateParent(node);
  }
  return node === null ? false : undefined;
}
const htmlPiUint16Array = Uint16Array, htmlPiFromCharCode = String.fromCharCode, htmlPiWeakSet = WeakSet, htmlPiFreeze = Object.freeze;
const htmlPiDocumentRecords = new htmlPiWeakSet(), htmlPiDocumentLoadToken = Symbol('htmlPiDocumentLoad');
let htmlPiDocumentLoad;
const htmlPiIsView = ArrayBuffer.isView, htmlPiTypedProto = Object.getPrototypeOf(Uint32Array.prototype);
const htmlPiTypedLength = Object.getOwnPropertyDescriptor(htmlPiTypedProto, 'length').get;
const htmlPiTypedBuffer = Object.getOwnPropertyDescriptor(htmlPiTypedProto, 'buffer').get;
const htmlPiTypedTag = Object.getOwnPropertyDescriptor(htmlPiTypedProto, Symbol.toStringTag).get;
const htmlPiBufferLength = Object.getOwnPropertyDescriptor(ArrayBuffer.prototype, 'byteLength').get;
const htmlPiBufferResizable = Object.getOwnPropertyDescriptor(ArrayBuffer.prototype, 'resizable')?.get;
const htmlPiNamespaces = [null, HTML_NS, 'http://www.w3.org/2000/svg', 'http://www.w3.org/1998/Math/MathML',
  'http://www.w3.org/1999/xlink', 'http://www.w3.org/XML/1998/namespace', 'http://www.w3.org/2000/xmlns/'];
const htmlPiSourceLimit = 8 * 1024 * 1024;
const htmlPiTypeError = TypeError, htmlPiRangeError = RangeError;
function htmlPiToUnits(source) {
  // Both callers first admit this immutable string through htmlPiUnitBinding.
  const units = new htmlPiUint16Array(source.length);
  for (let i=0; i<source.length; i++) units[i] = piCall(htmlPiCharCodeAt, source, i);
  return units;
}
function htmlPiUnitParser(binding,name) {
  if (!parserDecoderSafe({cachedTextCodecs:true})) throw new htmlPiTypeError('Unsafe UTF-16 parser intrinsics');
  const parse = htmlPiOwnValue(binding,name);
  if (typeof parse !== 'function') throw new htmlPiTypeError('Exact UTF-16 parser unavailable');
  return parse;
}
function htmlPiUnitBinding(source,preferCombinedNative=false) {
  if (source.length > htmlPiSourceLimit) throw new htmlPiRangeError('PI source too large');
  return getExactUnitParser(preferCombinedNative);
}
function htmlPiWireNodeType(type) { return type===1 || type===3 || type===7 || type===8 || type===9 || type===10 || type===11; }
function htmlPiWireParentIndex(i,parent,type,documentMode) {
  return i===0 ? parent===0 && type===(documentMode ? 9 : 11) : parent!==0 && parent<=i;
}
function htmlPiWireNodeMetadata(i,parent,type,ns,attrCount,documentMode) {
  if (!htmlPiWireParentIndex(i,parent,type,documentMode) || !htmlPiWireNodeType(type)) throw new TypeError('Invalid PI node');
  if ((type===9 && i!==0) || (type===10 && !documentMode)) throw new TypeError('Invalid PI node');
  htmlPiWireNodeAttributes(type,ns,attrCount);
}
function htmlPiWireNamespace(type,ns) {
  if ((type===1 && (ns<1 || ns>3)) || (type!==1 && ns!==0)) throw new TypeError('Invalid PI namespace');
}
function htmlPiWireNodeAttributes(type,ns,attrCount) {
  if (ns>=htmlPiNamespaces.length || (type!==1 && type!==10 && attrCount!==0) || (type===10 && attrCount!==2)) throw new TypeError('Invalid PI node');
  htmlPiWireNamespace(type,ns);
}
function htmlPiWireRoot(name,value,documentMode) {
  if (name!=='' || (documentMode ? value!=='CSS1Compat' && value!=='BackCompat' : value!=='')) throw new TypeError('Invalid PI root');
}
function htmlPiWireDocumentElement(state,name,ns) {
  if(state.element || name!=='html' || htmlPiNamespaces[ns]!==HTML_NS) throw new TypeError('Invalid PI document element');
}
function htmlPiWireDocumentChild(state,type,name,ns) {
  if(type===1) {
    htmlPiWireDocumentElement(state,name,ns);
    state.element=true;
  } else if(type===10) {
    if(state.doctype || state.element) throw new TypeError('Invalid PI doctype');
    state.doctype=true;
  } else if(type!==7 && type!==8) throw new TypeError('Invalid PI document child');
}
function htmlPiWireTemplate(owner,type,templateSeen) {
  const template=owner.nodeType===1 && owner.name==='template' && owner.namespace===HTML_NS;
  if(type===11) {
    if(!template || cssOriginApply(cssOriginHas,templateSeen,[owner])) throw new TypeError('Invalid PI fragment');
    cssOriginApply(cssOriginAdd,templateSeen,[owner]);
  } else if(template) throw new TypeError('Invalid template child');
}
function htmlPiWireContainer(owner) { return !!owner && (owner.nodeType===1 || owner.nodeType===11 || owner.nodeType===9); }
function htmlPiWireParent(parent,type,name,ns,nodes,stack,state,templateSeen) {
  const parentIndex=parent-1;
  while(stack.length && htmlPiOwnValue(stack, `${stack.length-1}`)!==parentIndex) stack.length--;
  if(!stack.length) throw new TypeError('Invalid PI node order');
  const owner=htmlPiOwnValue(nodes, `${parentIndex}`);
  if(!htmlPiWireContainer(owner)) throw new TypeError('Invalid PI parent');
  if (type===10 && owner.nodeType!==9) throw new TypeError('Invalid PI doctype parent');
  if (owner.nodeType===9) htmlPiWireDocumentChild(state,type,name,ns);
  htmlPiWireTemplate(owner,type,templateSeen);
}
function htmlPiWireAttributes(read,string,attrCount) {
  const attributes=cssNativeArray();
  for(let j=0;j<attrCount;j++) {
    const ans=read(),an=read(),av=read();
    if(ans>=htmlPiNamespaces.length)throw new TypeError('Invalid PI attribute namespace');
    piAppend(attributes,{name:string(an),namespace:htmlPiNamespaces[ans],value:string(av)});
  }
  return attributes;
}
function htmlPiWireDoctype(attributes) {
  const first=htmlPiOwnValue(attributes,'0'),second=htmlPiOwnValue(attributes,'1');
  if(!first || !second || first.name!=='' || second.name!=='' || first.namespace!==null || second.namespace!==null) throw new TypeError('Invalid PI doctype data');
  const publicId=first.value,systemId=second.value;attributes.length=0;
  return {publicId,systemId};
}
function htmlPiWireNode(read,string,remaining,i,documentMode,nodes,stack,state,templateSeen) {
  const parent=read(),type=read(),ns=read(),nameLength=read(),valueLength=read(),attrCount=read();
  htmlPiWireNodeMetadata(i,parent,type,ns,attrCount,documentMode);
  const name=string(nameLength),value=string(valueLength);
  if (attrCount * 3 > remaining()) throw new TypeError('Invalid PI attribute count');
  if (i===0) htmlPiWireRoot(name,value,documentMode);
  if (i>0) htmlPiWireParent(parent,type,name,ns,nodes,stack,state,templateSeen);
  const attributes=htmlPiWireAttributes(read,string,attrCount);
  let publicId='',systemId='';
  if(type===10) { const ids=htmlPiWireDoctype(attributes);publicId=ids.publicId;systemId=ids.systemId; }
  piAppend(nodes,{parent:parent-1,nodeType:type,name,namespace:htmlPiNamespaces[ns],value,attributes,publicId,systemId});
  if(type===1 || type===9 || type===11) piAppend(stack,i);
}
function htmlPiWireTemplates(nodes,templateSeen) {
  for(let i=0;i<nodes.length;i++) {
    const node=htmlPiOwnValue(nodes,`${i}`);
    if(node.nodeType===1 && node.name==='template' && node.namespace===HTML_NS && !cssOriginApply(cssOriginHas,templateSeen,[node])) throw new TypeError('Missing PI template content');
  }
}
function htmlPiWireRecords(read,string,remaining,count,documentMode) {
  const nodes=cssNativeArray(),stack=cssNativeArray(),templateSeen=new htmlPiWeakSet(),state={element:false,doctype:false};
  for(let i=0;i<count;i++) htmlPiWireNode(read,string,remaining,i,documentMode,nodes,stack,state,templateSeen);
  htmlPiWireTemplates(nodes,templateSeen);
  return {nodes,documentElement:state.element};
}
function freezeHtmlPiDocumentRecords(result) {
  const nodes=result.nodes;
  for(let i=0;i<nodes.length;i++) {
    const node=htmlPiOwnValue(nodes,`${i}`);
    for(let j=0;j<node.attributes.length;j++)htmlPiFreeze(htmlPiOwnValue(node.attributes,`${j}`));
    htmlPiFreeze(node.attributes);htmlPiFreeze(node);
  }
  htmlPiFreeze(nodes);htmlPiFreeze(result);cssOriginApply(cssOriginAdd,htmlPiDocumentRecords,[result]);
}
function htmlPiWireLength(wire) {
  if (!htmlPiIsView(wire) || cssOriginApply(htmlPiTypedTag, wire, []) !== 'Uint32Array') throw new TypeError('Invalid PI wire');
  const buffer = cssOriginApply(htmlPiTypedBuffer, wire, []);
  const bytes = cssOriginApply(htmlPiBufferLength, buffer, []);
  if (bytes === 0 || (htmlPiBufferResizable && cssOriginApply(htmlPiBufferResizable, buffer, []))) throw new TypeError('Invalid PI buffer');
  const length = cssOriginApply(htmlPiTypedLength, wire, []);
  if (length < 2 || length > 16777216) throw new TypeError('Invalid PI wire length');
  return length;
}
function htmlPiWireReader(wire) {
  const length=htmlPiWireLength(wire);
  let at=0;
  const read=()=>{if(at >= length) throw new TypeError('Truncated PI wire');return wire[at++];};
  const string=length=>{
    if (length > wireLengthRemaining()) throw new TypeError('Truncated PI string');
    let value='', chunk=cssNativeArray();
    for(let i=0;i<length;i++){const unit=read();if(unit>65535)throw new TypeError('Invalid PI unit');piAppend(chunk,unit);
      if(chunk.length===512){value+=cssOriginApply(htmlPiFromCharCode,null,chunk);chunk=cssNativeArray();}}
    return value+cssOriginApply(htmlPiFromCharCode,null,chunk);
  };
  const wireLengthRemaining=()=>length-at;
  return {read,string,remaining:wireLengthRemaining};
}
function htmlPiMaterializeUnits(wire, documentMode = false) {
  const {read,string,remaining:wireLengthRemaining}=htmlPiWireReader(wire);
  if (read() !== 0x50493136) throw new TypeError('Invalid PI wire magic');
  const count=read();if(count === 0 || count > 1000000) throw new TypeError('Invalid PI node count');
  const {nodes,documentElement}=htmlPiWireRecords(read,string,wireLengthRemaining,count,documentMode);
  if(wireLengthRemaining()!==0)throw new TypeError('Trailing PI wire');
  if(documentMode && !documentElement) throw new TypeError('Missing PI document element');
  const result={nodes};
  if(documentMode) freezeHtmlPiDocumentRecords(result);
  return result;
}
export function prepareHtmlPiDocumentUnits(source,preferCombinedNative=false) {
  if (htmlPiWellFormed(source)) return null;
  const binding=htmlPiUnitBinding(source,preferCombinedNative), parse=htmlPiUnitParser(binding,'parseHtmlPiDocumentUnits');
  return htmlPiMaterializeUnits(cssOriginApply(parse, binding, [htmlPiToUnits(source)]), true);
}
function buildHtmlPiDocumentKids(doc, result, buffer) {
  const fragment=constructXmlInstance(DocumentFragment,[doc],DocumentFragment.prototype);
  setPrivateKids(fragment, cssNativeArray());
  let inert;
  const templateDocument=owner=>{
    if(owner!==doc) return owner;
    if(!inert) inert=createHtmlPiInertDocument(buffer,result.nodes[0].value,doc);
    return inert;
  };
  materializeParserRecords(result,fragment,doc,true,templateDocument);
  const children=internalChildren(fragment);
  for(let i=0;i<children.length;i++) setPrivateParent(children[i],doc);
  return {children,inert};
}
export function loadHtmlDocument(doc, soa, exact) {
  resetTouchDevice(doc);
  if (!exact) return doc.__load(soa);
  if (!isRuntimeDocument(doc) || !cssOriginApply(cssOriginHas,htmlPiDocumentRecords,[exact])) throw new TypeError('Invalid PI document records');
  const buffer=new Buffer(soa), built=buildHtmlPiDocumentKids(doc,exact,buffer);
  const prepared={buffer,children:built.children,inert:built.inert,mode:exact.nodes[0].value};
  return cssOriginApply(htmlPiDocumentLoad,doc,[soa,prepared,htmlPiDocumentLoadToken]);
}
function fragmentPiParser(binding,source,name,hasPiMarker,unitMode) {
  return unitMode ? htmlPiUnitParser(binding,'parseHtmlPiFragmentUnits')
    : hasPiMarker && !htmlPiOnlyScript(source) && !htmlPiRawTextWithoutEndTag(name, source)
      ? htmlPiOwnValue(binding, 'parseHtmlPiFragment') : undefined;
}
function fragmentPiFormContext(context,contextNamespace,contextName,encoding) {
  return encoding !== undefined && (contextNamespace === '' || contextNamespace === 'svg' || contextNamespace === 'math')
      && htmlPiOwnValue(context, '__ns') === contextNamespace && typeof contextName === 'string'
    ? htmlPiFormAncestor(context) : undefined;
}
function fragmentPiContext(piParser,doc,context) {
  const piContext = typeof piParser === 'function' && isHtmlDocument(doc)
    && context !== null && cssNativeElementBrand(context);
  const contextNamespace = piContext ? collectionElementNamespace(context) : undefined;
  const contextName = piContext && !cssOriginDescriptor(context,'localName') ? formControlName(context) : undefined;
  const encoding = contextNamespace === 'math' && contextName === 'annotation-xml' ? htmlPiEncoding(context) : null;
  const formAncestor=fragmentPiFormContext(context,contextNamespace,contextName,encoding);
  return {contextNamespace,contextName,encoding,formAncestor};
}
function parsePiFragment(doc,binding,piParser,source,unitMode,formAncestor,contextName,contextNamespace,encoding) {
    const fragment = constructXmlInstance(DocumentFragment, [doc], DocumentFragment.prototype);
    setPrivateKids(fragment, cssNativeArray());
    const result = cssOriginApply(piParser, binding, [unitMode ? htmlPiToUnits(source) : source, isQuirksDocument(doc), formAncestor, contextName, contextNamespace, encoding]);
    materializeParserRecords(unitMode ? htmlPiMaterializeUnits(result) : result, fragment, doc, true);
    const nodes = internalChildren(fragment);
    for (let i = 0; i < nodes.length; i++) setPrivateParent(nodes[i], null);
  return nodes;
}
function upgradeParsedFragment(doc,nodes) { if (nodes.length !== 0 && documentCustomRegistry(doc) !== undefined) parsedFragment(nodes); }
// All four private callers pass their captured creation realm.
function parseMarkup(context, html, doc, realm) {
  const source = formValueString(html);
  // innerHTML="" (and textContent-style clears): no parse, no boundary cross.
  if (source === '') return [];
  const name = fragmentContextName(context);
  const hasPiMarker = piCall(piIndexOf, source, '<?') >= 0;
  const unitMode = hasPiMarker && !htmlPiWellFormed(source);
  const binding = unitMode ? htmlPiUnitBinding(source) : getParser();
  const piParser = fragmentPiParser(binding,source,name,hasPiMarker,unitMode);
  let nodes;
  const {contextNamespace,contextName,encoding,formAncestor} = fragmentPiContext(piParser,doc,context);
  if (formAncestor !== undefined) {
    nodes = parsePiFragment(doc,binding,piParser,source,unitMode,formAncestor,contextName,contextNamespace,encoding);
  } else {
    if(unitMode) throw new htmlPiTypeError('Exact UTF-16 fragment context unavailable');
    nodes = typeof binding.parseFragmentBuffer === 'function'
      ? bufferFragmentNodes(doc, parseFragmentBufferCached(binding, source, name))
      : nestedFragmentNodes(doc, binding.parseFragment(source, name));
  }
  for (let i=0;i<nodes.length;i++) retargetMaterializedRealm(nodes[i], realm);
  // custom elements: upgrades queued at creation (custom-elements.mjs parsedFragment)
  documentExecutionParsed(doc,nodes);
  upgradeParsedFragment(doc,nodes);
  return nodes;
}

// innerHTML: the parsed nodes replace all of `target`'s children (created first, so their
// upgrades queue before the old children's disconnectedCallbacks, as in Chrome).
function replaceAllWithMarkup(target, context, html) {
  const kids = parseMarkup(context, html === null ? '' : html, privateOwner(target),nodeCreationRealm(target));
  prepareBaseInsertionURLs(target,kids,true);
  const removed = observed(target) ? cssNativeArray(internalChildren(target)) : null;
  const removedBases = target.__detachKids();
  for (let i = 0; i < kids.length; i++) setPrivateParent(kids[i], target);
  setPrivateKids(target, cssNativeArray(kids));
  target.__touch(kids, removedBases);
  if (removed !== null && (kids.length !== 0 || removed.length !== 0)) notifyMutation(target, 'childList', cssNativeArray(kids), removed, null, null, null, null);
}

function assertReplacementChildren(parent,nodes) {
  for(let i=0;i<nodes.length;i++) { assertNotAncestor(parent,nodes[i]); assertDoctypeParent(parent,nodes[i]); }
}
function replaceChildrenCore(...nodes) {
    if (!cssNativeNodeBrand(this)) throw new TypeError('Illegal invocation');
    nodes = convertNodeArguments(nodes);
    if (ceScope(privateOwner(this))) return withReactions(METHOD.replaceChildren, this, nodes);
    assertReplacementChildren(this,nodes);
    const doc = privateOwner(this);
    let added = nodesToTreeNodes(doc, nodes,nodeCreationRealm(this));
    if(prepareBaseInsertionURLs(this,added,true)) assertReplacementChildren(this,added);
    if (isRuntimeDocument(this)) {
      added = prepareDocumentVariadic(added);
      // DOM-DEVIATION:document-replace-all-validity: Chrome 158 validates the old children before replace-all.
      assertDocumentInsertion(this, added, null, documentUsesStandard(this,'document-replace-all-validity')?cssNativeArray(internalChildren(this)):EMPTY_NODES);
    }
    if (observed(this)) { insertBatch(this, added, null, cssNativeArray(internalChildren(this)), false, undefined, true); return; }
    const removedBases = cssOriginApply(METHOD.detachKids, this, []);
    setPrivateKids(this, cssNativeArray());
    cssOriginApply(METHOD.touch, this, [null, removedBases]);
    for (let i=0; i<added.length; i++) cssOriginApply(METHOD.appendChild, this, [added[i]]);
}

function privateMoveElements(root,kind,includeRoot=false) {
  const result=cssNativeArray(),pending=treePrivateArray();treePrivateAppend(pending,root);
  while(pending.length){
    const at=pending.length-1,node=pending[at];pending.length=at;
    if((node!==root||includeRoot)&&cssNativeElementBrand(node)&&(kind===null||labelKind(node)===kind))piAppend(result,node);
    const children=internalChildren(node);
    for(let i=children.length-1;i>=0;i--)treePrivateAppend(pending,children[i]);
  }
  return result;
}
function privateMoveAncestor(node,kind) {
  for(let parent=privateParent(node);parent;parent=privateParent(parent))if(labelKind(parent)===kind)return parent;
  return null;
}
function privateMoveForm(input) {
  const id=readPrivateElementPlainAttribute(input,'form');
  if(id===null)return privateMoveAncestor(input,'form');
  if(id==='')return null;
  const elements=privateMoveElements(privateTreeRoot(input,false),null,true);
  for(let i=0;i<elements.length;i++)if(readPrivateElementPlainAttribute(elements[i],'id')===id)return labelKind(elements[i])==='form'?elements[i]:null;
  return null;
}
function privateOptionDisabled(option) {
  if(readPrivateElementPlainAttribute(option,'disabled')!==null)return true;
  for(let parent=privateParent(option);parent&&labelKind(parent)!=='select';parent=privateParent(parent))if(labelKind(parent)==='optgroup'&&readPrivateElementPlainAttribute(parent,'disabled')!==null)return true;
  return false;
}
function privateSelectedForMove(option) {
  const selected = autoSelectedOption(option);
  return selected === undefined ? readSelected(option) ?? readPrivateElementPlainAttribute(option, 'selected') !== null : selected === option;
}

function privateSelectAfterMove(option) {
  writeSelected(option,true);touchCssState(privateOwner(option));
  const select=privateMoveAncestor(option,'select');
  if(!select)return;
  cssOriginApply(controlStateSet, selectEmptyState, [select, false]);
  if(readPrivateElementPlainAttribute(select,'multiple')===null){const options=privateMoveElements(select,'option');for(let i=0;i<options.length;i++)if(options[i]!==option)writeSelected(options[i],false);}
}
function replaceControlRangeText(control,replacement,start,end,mode) {
    // Chrome initializes a clean input's editing buffer before replacement.
    const value = isInputControl(control) && !textControlState(control)?.dirty ? '' : textControlValue(control);
    const oldStart = control.selectionStart, oldEnd = control.selectionEnd;
    start >>>= 0; end >>>= 0;
    if (start > end) throw domError('IndexSizeError', 'The start exceeds the end.');
    start = Math.min(start, value.length); end = Math.min(end, value.length);
    const text = String(replacement), replacementEnd = start + text.length;
    const next = normalizeControlValue(control, value.slice(0, start) + text + value.slice(end));
    updateOpaqueValue(control, start, end, value, next);
    const state = ensureTextControlState(control);
    state.value = next;
    state.dirty = true;
    if (next !== value) { state.start = state.end = next.length; state.direction = 'none'; }
    touchCssState(privateOwner(control));
    setReplacementSelection(control, mode, oldStart, oldEnd, start, end, replacementEnd);
}
function explicitControlForm(control) {
      const root = control.getRootNode(), id = control.getAttribute('form');
      const first = root.nodeType === ELEMENT_NODE && root.getAttributeNS(null, 'id') === id ? root : collectByTag(root, '*').find(el => el.getAttributeNS(null, 'id') === id);
      return first?.localName === 'form' ? first : null;
}
function toggleElementAttribute(element,name,force) {
    prepareDocumentBaseAttribute(element,name);
    const attrs = privateAttributeRows(element) ?? (setPrivateAttributeRows(element, buildElementAttributes(element)));
    const found=qualifiedAttributeRow(element,attrs,name);
    if (found) {
      if (force === true) return true;
      snapshotApply(snapshotRemoveAttributeNS, element, [attributeNamespace(found), found.name]);
      return false;
    }
    if (force === false) return false;
    snapshotApply(snapshotSetAttribute, element, [name, '']);
    return true;
}
function controlValueTag(control) { return isInputControl(control) ? 'input' : isTextareaControl(control) ? 'textarea' : control.localName; }
function checkableValueControl(control,tag) { return tag === 'input' && (control.type === 'checkbox' || control.type === 'radio'); }
function checkedRadioControl(input) { return labelKind(input)==='input' && inputControlType(input)==='radio' && (readChecked(input)??(readPrivateElementPlainAttribute(input,'checked')!==null)); }
function excludeOtherRadios(input) {
  if(!checkedRadioControl(input))return;
  const name=readPrivateElementPlainAttribute(input,'name');if(!name)return;
  const root=privateTreeRoot(input,false);if(root===null)throw new TypeError('Invalid cyclic ancestry');
  const form=privateMoveForm(input),inputs=privateMoveElements(root,'input',true);
  for(let i=0;i<inputs.length;i++){const other=inputs[i];if(other!==input&&inputControlType(other)==='radio'&&readPrivateElementPlainAttribute(other,'name')===name&&privateMoveForm(other)===form)writeChecked(other,false);}
}
function movedCustomSubtree(node) {
  if(cssNativeElementBrand(node)) {
    queueMovedCustomElement(node);
    const shadow=cssOriginApply(documentBaseMapGet,documentBaseShadowRoots,[node]);
    if(shadow)movedCustomSubtree(shadow);
  }
  const children=internalChildren(node);
  for(let i=0;i<children.length;i++)movedCustomSubtree(children[i]);
}
function validMoveNode(parent,node,document) { return !!privateParent(node) && privateOwner(node)===document && privateTreeRoot(node,true)===privateTreeRoot(parent,true) && (cssNativeElementBrand(node)||isCharacterData(node)); }
function detachMovedNode(parent,node,child,document) {
  const old=privateParent(node);
  if(!old||privateOwner(node)!==document||privateTreeRoot(node,true)!==privateTreeRoot(parent,true))throw domError('HierarchyRequestError','Invalid move.');
  assertNotAncestor(parent,node);
  if(child!==null&&privateParent(child)!==parent)throw domError('NotFoundError','The reference is not a child.');
  const kids=mutableChildren(old),index=treeIndexOf(kids,node);
  const next=kids[index+1]??null,previous=kids[index-1]??null;
  opaqueBeforeRemoval(node,true);
  updateLiveRemoval(old,node,index);
  treeRemove(kids,index);invalidatePrivateKids(old);setPrivateParent(node,null);
  notifyMutation(old,'childList',null,node,next,null,null,previous);
}
function finishMovedNode(parent,node,options) {
  if(isRuntimeDocument(privateTreeRoot(node,true))&&hasCeRegistry(privateOwner(parent)))movedCustomSubtree(node);
  const inputs=privateMoveElements(node,'input',true);
  for(const input of inputs)excludeOtherRadios(input);
  for(let i=0;i<options.length;i++)if(privateSelectedForMove(options[i]))privateSelectAfterMove(options[i]);
}
function prepareMovedNode(parent,node,child) {
  if(anyPendingDocumentBaseURL())prepareBaseInsertionURLs(parent,[node]);
  if(isRuntimeDocument(parent))assertDocumentInsertion(parent,[node],child,EMPTY_NODES);
  const options=privateMoveElements(node,'option',true);
  for(let i=0;i<options.length;i++)writeSelected(options[i],privateSelectedForMove(options[i]));
  return options;
}
function assertMoveReference(parent,child) { if(child!=null&&privateParent(child)!==parent)throw domError('NotFoundError','The reference is not a child.'); }
function parentMoveBefore(parent,node,child) {
  if(!cssNativeNodeBrand(node)||!optionalNativeNode(child))throw new TypeError('Expected Node');
  const document=privateOwner(parent)||parent;
  if(!validMoveNode(parent,node,document))throw domError('HierarchyRequestError','Invalid move.');
  assertNotAncestor(parent,node);
  assertMoveReference(parent,child);
  if(ceScope(privateOwner(parent))){withReactions(parentMoveBefore,null,[parent,node,child]);return;}
  child ??= null;
  if(child===node)child=privateNextSibling(node);
  const options=prepareMovedNode(parent,node,child);
  detachMovedNode(parent,node,child,document);
  insertSingle(parent,node,child,true,true);
  finishMovedNode(parent,node,options);
}

// ParentNode append / ChildNode before / after / replaceWith share one reaction scope.
function parentAppend(parent, nodes) {
  if (!cssNativeNodeBrand(parent)) throw new TypeError('Illegal invocation');
  nodes = convertNodeArguments(nodes);
  if (ceScope(privateOwner(parent))) { withReactions(parentAppend, null, [parent, nodes]); return; }
  let added = nodesToTreeNodes(privateOwner(parent), nodes,nodeCreationRealm(parent));
  const documentParent = isRuntimeDocument(parent);
  if(documentParent) prepareBaseInsertionURLs(parent,added);
  if (documentParent) added = prepareDocumentVariadic(added);
  insertBatch(parent, added, null, EMPTY_NODES, false, documentParent);
}
function parentPrepend(parent, nodes) {
  if (!cssNativeNodeBrand(parent)) throw new TypeError('Illegal invocation');
  nodes = convertNodeArguments(nodes);
  if (ceScope(privateOwner(parent))) { withReactions(parentPrepend, null, [parent, nodes]); return; }
  let added = nodesToTreeNodes(privateOwner(parent), nodes,nodeCreationRealm(parent));
  const documentParent = isRuntimeDocument(parent);
  if(documentParent) prepareBaseInsertionURLs(parent,added);
  if (documentParent) added = prepareDocumentVariadic(added);
  insertBatch(parent, added, viablePreviousSibling(parent, null, nodes), EMPTY_NODES, true, documentParent);
}
function childBefore(child, nodes) {
  if (!cssNativeNodeBrand(child)) throw new TypeError('Illegal invocation');
  nodes = convertNodeArguments(nodes);
  const p = privateParent(child);
  if (!p) return;
  if (ceScope(privateOwner(child))) { withReactions(childBefore, null, [child, nodes]); return; }
  insertBatch(p, (nodes.length === 0 ? nodes : nodesToTreeNodes(privateOwner(child), nodes,nodeCreationRealm(child))), viablePreviousSibling(p, child, nodes), EMPTY_NODES, true);
}
function childAfter(child, nodes) {
  if (!cssNativeNodeBrand(child)) throw new TypeError('Illegal invocation');
  nodes = convertNodeArguments(nodes);
  const p = privateParent(child);
  if (!p) return;
  if (ceScope(privateOwner(child))) { withReactions(childAfter, null, [child, nodes]); return; }
  insertBatch(p, (nodes.length === 0 ? nodes : nodesToTreeNodes(privateOwner(child), nodes,nodeCreationRealm(child))), viableNextSibling(child, nodes), EMPTY_NODES);
}
// DOM "replaceWith": the node is removed before the replacements go in (a node passed among
// its own replacements just moves; turbo-dom#40)
function childReplaceWith(child, nodes) {
  if (!cssNativeNodeBrand(child)) throw new TypeError('Illegal invocation');
  nodes = convertNodeArguments(nodes);
  const p = privateParent(child);
  if (!p) return;
  if (ceScope(privateOwner(child))) { withReactions(childReplaceWith, null, [child, nodes]); return; }
  insertBatch(p, (nodes.length === 0 ? nodes : nodesToTreeNodes(privateOwner(child), nodes,nodeCreationRealm(child))), viableNextSibling(child, nodes), treeIndexOf(nodes, child) !== -1 ? EMPTY_NODES : [child]);
}

// outerHTML setter: the parsed markup replaces the element (no-op when detached).
function setOuterHTML(el, html) {
  const parent = el.parentNode;
  if (parent === null) return;
  if (parent.nodeType === DOCUMENT_NODE) throw domError('NoModificationAllowedError', 'The element\'s parent is the document.');
  if (ceScope(el.ownerDocument)) { withReactions(setOuterHTML, null, [el, html]); return; }
  const nodes = parseMarkup(parent.nodeType === ELEMENT_NODE ? parent : null, html, el.ownerDocument, nodeCreationRealm(el));
  insertBatch(parent, nodes, el.nextSibling, [el]);
}

// ChildNode before()/prepend(): the first preceding sibling of `child` (null: from the
// end) that is not one of the nodes being moved.
function viablePreviousSibling(parent, child, nodes) {
  let n = child === null ? null : privatePreviousSibling(child);
  while (n !== null && treeIndexOf(nodes, n) !== -1) n = privatePreviousSibling(n);
  return n;
}

// childList records are batched by insertBatch while this is non-zero.
let moQuiet = 0;
const observed = (node) => { const d = privateOwner(node), state = d && mutationDocumentState(d); return !!state && state.count !== 0; };

// DOM "insert a fragment" / "replace all" for the multi-node APIs: the nodes leave their old
// parents (recorded there), \`replaced\` children of \`parent\` go, and the nodes go in before
// \`ref\` (after it when \`afterRef\`; null = at the start) — ONE childList record, as in Chrome.
// Document.__inflateNested helpers: an element (attributes, `is`, template contents) and a
// container's children (the template `content` fragment is not a child).
const isContentFragment = (c) => c.nodeType === DOCUMENT_FRAGMENT_NODE && c.name === 'content';
function inflateBufferNode(doc, idx, nt) {
  const buf = privateBuffer(doc);
  if (nt === undefined) nt = cssOriginApply(treeBufferType, buf, [idx]);
  let node;
  switch (nt) {
    case ELEMENT_NODE: node = inflateBufferElement(doc, buf, idx); break;
    case TEXT_NODE: node = new Text(doc, cssOriginApply(treeBufferText, buf, [idx])); break;
    case COMMENT_NODE: node = new Comment(doc, cssOriginApply(treeBufferText, buf, [idx])); break;
    case PROCESSING_INSTRUCTION_NODE: node = constructXmlInstance(ProcessingInstruction, [processingInstructionToken, doc, cssOriginApply(treeBufferTag, buf, [idx]), cssOriginApply(treeBufferText, buf, [idx])], ProcessingInstruction.prototype); break;
    case DOCUMENT_TYPE_NODE: node = new DocumentType(doc, cssOriginApply(treeBufferText, buf, [idx]), cssOriginApply(treeBufferPublicId, buf, [idx]), cssOriginApply(treeBufferSystemId, buf, [idx])); break;
    case DOCUMENT_FRAGMENT_NODE: node = new DocumentFragment(doc); break;
    default: node = new Comment(doc, ''); break;
  }
  setPrivateIndex(node, idx);
  return node;
}
function inflateBufferElement(doc, buf, idx) {
  const tag = cssOriginApply(treeBufferTag, buf, [idx]);
  const node = newElement(doc, tag, cssOriginApply(treeBufferNamespace, buf, [idx]));
  setPrivateAttributeIndex(node, idx);
  if (tag === 'template') {
    const limit = cssOriginApply(treeBufferLimit, buf, []); let steps = 0;
    for (let c = cssOriginApply(treeBufferFirst, buf, [idx]); c !== -1; c = cssOriginApply(treeBufferNext, buf, [c])) {
      if (!treeInteger(c) || c < 0 || c >= limit || ++steps > limit) throw new TypeError('Invalid parser child chain');
      if (cssOriginApply(treeBufferType, buf, [c]) === DOCUMENT_FRAGMENT_NODE && cssOriginApply(treeBufferTag, buf, [c]) === 'content') {
        node.__content = privateNodeAt(privateTemplateDocument(doc), c);
        break;
      }
    }
  }
  return node;
}
function inflateNestedElement(doc, raw) {
  const node = newElement(doc, raw.name, raw.namespace || '');
  setPrivateAttributeRows(node, parsedElementAttributes(node,raw.attrs));
  // the fragment parser reads `is` at creation, like the initial parse (custom-elements.mjs)
  if (node.__ns === '' && raw.attrs.length !== 0) parsedIsAttribute(node);
  if (raw.name === 'template') {
    const contentRaw = raw.children.find(isContentFragment);
    if (contentRaw) node.__content = privateTemplateDocument(doc).__inflateNested(contentRaw);
  }
  return node;
}
function inflateNestedKids(doc, raw, node) {
  const kids = [];
  for (const rc of raw.children) {
    if (isContentFragment(rc)) continue;
    const child = doc.__inflateNested(rc);
    setPrivateParent(child, node);
    kids.push(child);
  }
  return kids;
}
// The nodes to insert, in order: a fragment's children (emptied, ONE record on the
// fragment) or the node itself (removed from its old parent).
function uniqueDetachedNodes(flat) {
  // A repeated node occupies only its last position in the temporary fragment.
  if (flat.length < 2) return flat;
  const seen = new namespaceSeenCtor(), backwards = [];
  for (let index = flat.length - 1; index >= 0; index--) {
    const node = flat[index];
    if (!snapshotApply(namespaceSeenHas, seen, [node])) {
      snapshotApply(namespaceSeenAdd, seen, [node]);
      documentAppend(backwards, node);
    }
  }
  if (backwards.length === flat.length) return flat;
  const result = [];
  for (let index = backwards.length - 1; index >= 0; index--) documentAppend(result, backwards[index]);
  return result;
}
function detachInsertNode(node,quietParent) {
  const parent=privateParent(node);
  if(!parent)return;
  if(parent===quietParent)moQuiet++;
  try { cssOriginApply(METHOD.removeChild,parent,[node]); } finally { if(parent===quietParent)moQuiet--; }
}
function detachForInsert(nodes, documentParent = false, quietParent = null) {
  const flat = [];
  for (let index = 0; index < nodes.length; index++) {
    const n = nodes[index];
    if (isRuntimeFragment(n)) {
      const kids = internalChildren(n);
      moQuiet++;
      try { for (let i = 0; i < kids.length; i++) cssOriginApply(METHOD.removeChild, n, [kids[i]]); } finally { moQuiet--; }
      if (kids.length !== 0) notifyMutation(n, 'childList', EMPTY_NODES, kids, null, null, null, null);
      for (let i = 0; i < kids.length; i++) documentAppend(flat, kids[i]);
    } else {
      detachInsertNode(n,quietParent);
      documentAppend(flat, n);
    }
  }
  return uniqueDetachedNodes(flat);
}

// Collect text content from children (hot-path: single text child returns directly).
function collectTextContent(kids) {
  if (kids.length === 1 && isTextNode(kids[0])) return kids[0].data;
  let s = '';
  for (let i = 0; i < kids.length; i++) {
    const c = kids[i];
    if (isTextNode(c)) s += c.data;
    else if (c.nodeType === ELEMENT_NODE || c.nodeType === DOCUMENT_FRAGMENT_NODE) s += c.textContent;
  }
  return s;
}
const labelableNames = {__proto__: null, button: true, input: true, meter: true, output: true, progress: true, select: true, textarea: true};
const labelLowercase = String.prototype.toLowerCase;
const labelKinds = new WeakMap(), labelDocumentRoots = new WeakSet();
let labelRoot, labelChildren;
function registerLabelKind(element, name, namespace) {
  if (namespace === '' && (name === 'label' || name === 'form' || name === 'option' || name === 'optgroup' || labelableNames[name] === true)) cssOriginApply(documentBaseMapSet, labelKinds, [element, name]);
}
function labelKind(element) { return cssOriginApply(documentBaseMapGet, labelKinds, [element]); }
function labelAttribute(element, name) {
  const attrs = privateAttributeRows(element);
  if (attrs !== undefined) {
    for (let i = 0; i < attrs.length; i++) if (attrs[i].name === name) return attrs[i].value;
    return null;
  }
  return lazyElementAttribute(element, name, treeBufferAttrGet);
}
function walkLabelDescendants(root, visit, leave) {
  const frames = {__proto__: null, 0: {kids: cssOriginApply(labelChildren, root, []), index: 0, node: null}};
  let depth = 0;
  while (depth >= 0) {
    const frame = frames[depth];
    if (frame.index === frame.kids.length) {
      if (frame.node && leave) leave(frame.node);
      depth--;
      continue;
    }
    const child = frame.kids[frame.index++];
    if (cssNativeElementBrand(child) && visit(child)) return child;
    const next = frames[++depth] || (frames[depth] = {__proto__: null});
    next.kids = cssOriginApply(labelChildren, child, []); next.index = 0; next.node = child;
  }
  return null;
}
function findLabelDescendant(root, predicate) { return walkLabelDescendants(root, predicate, null); }
function isLabelable(el) {
  const kind = labelKind(el);
  return labelableNames[kind] === true
    && !(kind === 'input' && cssOriginApply(labelLowercase, labelAttribute(el, 'type') || '', []) === 'hidden');
}
function associatedLabelControl(label) {
  if (labelKind(label) !== 'label') return null;
  const id = labelAttribute(label, 'for');
  return id === null ? findLabelDescendant(label, isLabelable) : explicitLabelControl(label, id);
}
function associationRoot(element) {
  const root = cssOriginApply(labelRoot, element, []);
  return cssOriginApply(cssOriginHas, labelDocumentRoots, [root])
    || cssOriginApply(documentBaseMapGet, documentBaseShadowHosts, [root]) ? root : null;
}
function explicitLabelControl(label, id) {
  if (id === '') return null;
  const root = associationRoot(label);
  if (!root) return null;
  // The first ID match blocks later matches even when it is not labelable.
  const candidate = findLabelDescendant(root, node => labelAttribute(node, 'id') === id);
  return candidate && isLabelable(candidate) ? candidate : null;
}
// `el.labels` is read for every labelable element during RTL / dom-accessibility-api
// getByRole / getByLabelText, so the association root's label walk is memoized (like
// `__computedStyle` / synthetic geometry) instead of re-walking per `.labels` read. The index
// maps every control -> its labels in document order and is stored on the root (document OR
// shadow root), keyed on the owning document's `__version`; one walk serves every `.labels`
// read of that root until the next mutation bumps the version. The build walks only
// `internalChildren(root)`, so each tree's associations stay scoped — shadow encapsulation holds.
function collectAssociatedLabels(el, out) {
  const root = associationRoot(el);
  if (!root) return;
  const labels = cssOriginApply(documentBaseMapGet, labelIndexFor(root), [el]);
  if (labels !== undefined) for (let i = 0; i < labels.length; i++)
    cssOriginDefine(out, out.length, {__proto__: null, value: labels[i], writable: true, enumerable: true, configurable: true});
}
// Both a document and its shadow roots use the private owner document's version.
function labelIndexFor(root) {
  const version = privateOwner(root).__version;
  const cached = root.__labelIndex;
  if (cached !== undefined && cached.__v === version) return cached.map;
  const map = buildLabelIndex(root);
  root.__labelIndex = {__v: version, map};
  return map;
}
// One walk reproducing the per-element semantics: `<label for>` resolves against the FIRST
// element with that id (which blocks later duplicates even when not labelable), nested labels
// resolve to their first labelable descendant, and labels land in document order.
function buildLabelIndex(root) {
  const state = {firstById: {__proto__: null},
    records: {__proto__: null, length: 0}, pending: {__proto__: null, length: 0}, active: {__proto__: null, length: 0}};
  walkLabelDescendants(root, node => indexVisit(node, state), node => indexLeave(node, state));
  const map = new WeakMap(), forCache = {__proto__: null};
  for (let i = 0; i < state.records.length; i++) {
    const row = state.records[i];
    const control = row.id === null ? row.control : resolveForTarget(row.id, state.firstById, forCache);
    if (control) {
      let list = cssOriginApply(documentBaseMapGet, map, [control]);
      if (list === undefined) cssOriginApply(documentBaseMapSet, map, [control, (list = [])]);
      list[list.length] = row.label;
    }
  }
  return map;
}
// Resolve (and cache per distinct `for` id, so a labelability check reads attrs once however
// many labels share the id) the first element with `forId`, if it is labelable.
function resolveForTarget(forId, firstById, forCache) {
  let control = forCache[forId];
  if (control !== undefined) return control;
  const first = forId === '' ? undefined : firstById[forId];
  control = first !== undefined && isLabelable(first) ? first : null;
  forCache[forId] = control;
  return control;
}
// Per-element enter: record the first element seen for each id, the `<label>` rows in document
// order, and resolve a nested label's control to its first labelable descendant via `pending`.
function indexVisit(node, state) {
  const id = labelAttribute(node, 'id');
  if (id !== null && id !== '' && state.firstById[id] === undefined) state.firstById[id] = node;
  if (labelKind(node) === 'label') {
    const row = {label: node, id: labelAttribute(node, 'for'), control: null};
    state.records[state.records.length++] = row;
    state.active[state.active.length++] = row;
    if (row.id === null) state.pending[state.pending.length++] = row;
  }
  if (isLabelable(node)) {
    for (let i = 0; i < state.pending.length; i++) state.pending[i].control = node;
    state.pending.length = 0;
  }
  return false;
}
// Leaving a label that never found a labelable descendant drops it from the pending stack.
function indexLeave(node, state) {
  if (labelKind(node) !== 'label') return;
  const row = state.active[--state.active.length];
  if (state.pending[state.pending.length - 1] === row) state.pending.length--;
}
function resetControl(el) {
  const tag = el.localName;
  if (tag === 'input') {
    const t = (el.getAttribute('type') || 'text').toLowerCase();
    if (t === 'checkbox' || t === 'radio') writeChecked(el, el.hasAttribute('checked'));
    else clearTextControlValue(el);
  } else if (tag === 'textarea') {
    clearTextControlValue(el);
  } else if (tag === 'select') {
    for (const o of el.getElementsByTagName('option')) { writeSelected(o, o.hasAttribute('selected')); cssOriginApply(controlStateSet, optionDirtyState, [o, false]); }
    cssOriginApply(controlStateSet, selectEmptyState, [el, false]);
  }
}
function controlFormOwner(el) {
  const f = el.form || el.closest('form');
  return f?.isConnected ? f : null;
}
function submitIfType(el, type) {
  if (!el.isConnected || disabledState(el) === true) return;
  const isSubmit = type === 'submit' || type === 'image';
  const isReset = type === 'reset';
  if (!isSubmit && !isReset) return;
  const f = controlFormOwner(el);
  if (!f) return;
  if (isSubmit) f.requestSubmit(); else f.reset();
}
const DEFAULT_CLICK_ACTIONS = {
  __proto__: null,
  input(el) { submitIfType(el, (el.getAttribute('type') || 'text').toLowerCase()); },
  button(el) { submitIfType(el, (el.getAttribute('type') || 'submit').toLowerCase()); },
  label(el, e) { activateLabel(el, e.target); },
  a(el, e) { activateHyperlink(el, e); },
  area(el, e) { activateHyperlink(el, e); },
  summary(el) { activateSummary(el); },
};
function runClickDefaultAction(el, e) {
  const action = DEFAULT_CLICK_ACTIONS[el.localName];
  if (action) action(el, e);
}
function activateSummary(summary) {
  const details = summary.parentNode;
  if (!details || details.namespaceURI !== 'http://www.w3.org/1999/xhtml' || details.localName !== 'details') return;
  if (details.hasAttribute('open')) details.removeAttribute('open');
  else details.setAttribute('open', '');
  queueMicrotask(() => { try { dispatchTrustedEvent(details, new Event('toggle')); } catch {} });
}
function needsCeClone(el) {
  return collectionElementNamespace(el) === '' && (explicitCustomElementState(el) !== undefined || explicitCustomElementIs(el) !== undefined || privateAttributeIndex(el) >= 0 || piCall(piIndexOf,formControlName(el),'-') !== -1);
}
function attachElementShadow(host, mode, delegatesFocus, clonable, serializable=false, slotAssignment='named') {
  const root = new ShadowRoot(host, mode, delegatesFocus, clonable, serializable, slotAssignment);
  host.__shadow = root;
  cssOriginApply(documentBaseMapSet, documentBaseShadowRoots, [host, root]);
  cssOriginApply(documentBaseMapSet, documentBaseShadowHosts, [root, host]);
  if (mode === 'open') setPrivateShadowRoot(host,root);
  const doc = privateOwner(host);
  if (doc) { cssOriginApply(cssOriginAdd, documentBaseShadowDocuments, [doc]); doc.__hasShadow = true; touchCssState(doc); }
  return root;
}
function cloneElementShadow(source, copy, doc, importedRealm) {
  const shadow = cssOriginApply(documentBaseMapGet, documentBaseShadowRoots, [source]);
  const options = cssOriginApply(documentBaseMapGet, shadowCloneOptions, [shadow]);
  if (!options?.clonable) return;
  const root = attachElementShadow(copy, options.mode, options.delegatesFocus, true,options.serializable,options.slotAssignment);
  setPrivateKids(root, cssNativeArray(cloneKids(shadow, root, doc, importedRealm)));
}
function cloneDeep(source, el, doc,importedRealm) {
  setPrivateKids(el, cssNativeArray(cloneKids(source, el, doc,importedRealm)));
  if (collectionElementNamespace(source) === '' && formControlName(source) === 'template') {
    const content = el.content;
    setPrivateKids(content, cssNativeArray(cloneKids(source.content, content, privateOwner(content),importedRealm)));
  }
}
function selectValue(el) {
  // `.selected` folds in the auto-default, so the selected option (if any,
  // including the single-select first-enabled default) carries the value.
  const s = Array.from(el.getElementsByTagName('option')).find((o) => o.selected);
  return s ? s.value : '';
}

// Bulk select setters may leave no option selected. Only selection-related
// mutations restart the single-select default algorithm.
function setSelectSelection(select, value, byIndex) {
  const options = privateMoveElements(select, 'option');
  let found = false;
  for (let i = 0; i < options.length; i++) {
    const option = options[i];
    const match = !found && (byIndex ? i === value : formOptionValue(option) === value);
    writeSelected(option, match);
    if (match) { found = true; cssOriginApply(controlStateSet, optionDirtyState, [option, true]); }
  }
  cssOriginApply(controlStateSet, selectEmptyState, [select, !found]);
  touchCssState(privateOwner(select));
}
function selectDisplaySize(select) {
  const value = readPrivateElementPlainAttribute(select, 'size') ?? '';
  const match = piCall(piExec, /^[\t\n\f\r ]*\+?([0-9]+)/, value);
  const size = match ? +match[1] : 0;
  return size > 0 && size <= 0xffffffff ? size : 1;
}
function autoSelectedOption(option) {
  const select = privateMoveAncestor(option, 'select');
  if (!select || readPrivateElementPlainAttribute(select, 'multiple') !== null) return undefined;
  const version = privateVersion(privateOwner(select));
  const memo = cssOriginApply(controlStateGet, selectDefaultMemo, [select]);
  if (memo && memo.version === version) return memo.option;
  const selected = computeSelectDefault(select);
  cssOriginApply(controlStateSet, selectDefaultMemo, [select, {version, option:selected}]);
  return selected;
}
function computeSelectDefault(select) {
  const options = privateMoveElements(select, 'option');
  let selected = null, first = null;
  for (let i = 0; i < options.length; i++) {
    const candidate = options[i], state = readSelected(candidate);
    if (state ?? readPrivateElementPlainAttribute(candidate, 'selected') !== null) selected = candidate;
    if (first === null && !privateOptionDisabled(candidate)) first = candidate;
  }
  if (selected !== null) return selected;
  if (cssOriginApply(controlStateGet, selectEmptyState, [select]) || selectDisplaySize(select) > 1) return null;
  return first;
}
function deselectOtherOptions(select, selected) {
  const options = privateMoveElements(select, 'option');
  for (let i = 0; i < options.length; i++) if (options[i] !== selected) writeSelected(options[i], false);
}
function updateSelectedOptionParent(option, selected) {
  const select = privateMoveAncestor(option, 'select');
  if (!select) return;
  cssOriginApply(controlStateSet, selectEmptyState, [select, false]);
  if (selected && readPrivateElementPlainAttribute(select, 'multiple') === null) deselectOtherOptions(select, option);
}
function selectionAttributeTarget(target, kind, name) {
  if (kind === 'select') return name === 'size' || name === 'multiple' ? target : null;
  if (kind !== 'option' && kind !== 'optgroup') return null;
  return name === 'disabled' || name === 'selected' ? privateMoveAncestor(target, 'select') : null;
}
function containsSelectionOption(nodes) {
  for (let i = 0; i < nodes.length; i++) if (privateMoveElements(nodes[i], 'option', true).length) return true;
  return false;
}
function selectionTreeTarget(target, kind, added, removed) {
  const select = kind === 'select' ? target : privateMoveAncestor(target, 'select');
  if (!select) return null;
  const nodes = recordNodes(added), old = recordNodes(removed);
  const changed = containsSelectionOption(nodes) || containsSelectionOption(old);
  return changed ? select : null;
}
function updateDefaultOptionSelection(option, select) {
  if (cssOriginApply(controlStateGet, optionDirtyState, [option])) return;
  const selected = readPrivateElementPlainAttribute(option, 'selected') !== null;
  writeSelected(option, selected);
  if (selected && select && readPrivateElementPlainAttribute(select, 'multiple') === null) deselectOtherOptions(select, option);
}
function selectMutation(target, type, added, removed, name, namespace) {
  const kind = cssNativeElementBrand(target) ? labelKind(target) : null;
  let select = null;
  if (type === 'attributes') {
    if (namespace !== null) return;
    select = selectionAttributeTarget(target, kind, name);
    if (kind === 'option' && name === 'selected') updateDefaultOptionSelection(target, select);
  } else if (type === 'childList') select = selectionTreeTarget(target, kind, added, removed);
  if (select) cssOriginApply(controlStateSet, selectEmptyState, [select, false]);
}

function valueToTextNode(doc, value, realm) {
  return value === '' || value == null ? null : new Text(doc, String(value), realm);
}
// <style> textContent when CSSOM sheet has injected rules (predicted-false path).
function sheetTextContent(el, sheet) {
  const kids = internalChildren(el);
  let css = '';
  for (let i = 0; i < kids.length; i++) if (kids[i].nodeType === TEXT_NODE) css += kids[i].data;
  for (let i = 0; i < sheet.cssRules.length; i++) css += (css ? '\n' : '') + sheet.cssRules[i].cssText;
  return css;
}
// Merge the text run starting at kids[i] (k = kids[i], known non-empty Text).
function lastNonemptyText(kids,i) {
  let last=null;
  for(let j=i+1;j<kids.length && kids[j].nodeType===TEXT_NODE;j++) if(kids[j].data!=='')last=kids[j];
  return last;
}
function normalizeTextRun(parent, kids, k, i) {
  const lastNonempty = lastNonemptyText(kids,i);
  let mergeRanges = lastNonempty !== null;
  while (i + 1 < kids.length && kids[i + 1].nodeType === TEXT_NODE) {
    const next=kids[i+1],length=k.length,data=next.data;
    if(data!=='')k.__replace(length,0,data);
    if(liveRanges.length!==0&&mergeRanges)liveMerge(parent,k,i,length,i+1);
    if(next===lastNonempty)mergeRanges=false;
    parent.removeChild(next);
  }
}
// Single-node insert into `parent` before `ref` (null = append). Called after pre-insert
// validation and removal from the old parent. Module-scope helper — no per-call closure.
// Only live, connected controls in the removed shadow-including subtree disconnect.
// Walk private parent links from registered controls, avoiding subtree inflation.
function privateHostParent(node) {
  return privateParent(node) ?? cssOriginApply(documentBaseMapGet, documentBaseShadowHosts, [node]) ?? null;
}
// Snapshot roots without public tree reads or repeated ancestry walks.
function privateEventInShadow(node, cache) {
  let visited=null, inside;
  for(;;){
    const known=cssOriginApply(documentBaseMapGet,cache,[node]);
    if(known!==undefined){if(known===null)throw new TypeError('Cyclic event ancestry');inside=known;break;}
    cssOriginApply(documentBaseMapSet,cache,[node,null]);
    visited={__proto__:null,node,next:visited};
    const parent=privateParent(node);
    if(!parent){inside=isRuntimeShadowRoot(node);break;}
    node=parent;
  }
  for(let entry=visited;entry;entry=entry.next)cssOriginApply(documentBaseMapSet,cache,[entry.node,inside]);
  return inside;
}
function privateTreeRoot(node, composed) {
  let steps = 0, seen = null;
  for (;;) {
    if (++steps === 64) seen = new namespaceSeenCtor();
    if (seen) {
      if (cssOriginApply(namespaceSeenHas, seen, [node])) return null;
      cssOriginApply(namespaceSeenAdd, seen, [node]);
    }
    const parent = privateParent(node);
    const next = parent ?? (composed ? cssOriginApply(documentBaseMapGet, documentBaseShadowHosts, [node]) : null);
    if (!next) return node;
    node = next;
  }
}
function opaqueConnected(node) {
  const seen = new namespaceSeenCtor();
  while (node) {
    if (isRuntimeDocument(node)) return true;
    if (cssOriginApply(namespaceSeenHas, seen, [node])) return false;
    cssOriginApply(namespaceSeenAdd, seen, [node]);
    node = privateHostParent(node);
  }
  return false;
}
function opaqueBeforeRemoval(root, includeRoot) {
  if (!hasActiveOpaqueRanges() || !opaqueConnected(root)) return;
  const kids = privateKids(root);
  // A known leaf without a shadow root can only contain a range on itself.
  // Parser-backed nodes with uninflated children remain on the general path.
  if (includeRoot && !cssOriginApply(documentBaseMapGet, documentBaseShadowRoots, [root]) &&
      (kids === null ? privateIndex(root) < 0 : kids.length === 0)) {
    disconnectOpaqueValueRanges(root);
    return;
  }
  forEachOpaqueControl(control => {
    const seen = new namespaceSeenCtor();
    let previous = null, node = control;
    while (node) {
      if (node === root) {
        // Replacing light children leaves the root's own shadow tree connected.
        if (includeRoot || (previous !== null && privateParent(previous) === root)) disconnectOpaqueValueRanges(control);
        return;
      }
      if (cssOriginApply(namespaceSeenHas, seen, [node])) return;
      cssOriginApply(namespaceSeenAdd, seen, [node]);
      previous = node;
      node = privateHostParent(node);
    }
  });
}
function pendingBaseInsertionSource(parent,nodes) {
  if(unresolvedDocumentBaseURL(parent)) return true;
  for(let i=0;i<nodes.length;i++) { const from=privateParent(nodes[i]); if(from && unresolvedDocumentBaseURL(from)) return true; }
  return false;
}
function snapshotBaseInsertionSources(nodes) {
  const before=treePrivateArray();
  for(let i=0;i<nodes.length;i++) treePrivateAppend(before,{__proto__:null,node:nodes[i],parent:privateParent(nodes[i]),owner:privateOwner(nodes[i])});
  return before;
}
function assertBaseInsertionSources(parent,owner,before) {
  if(privateOwner(parent)!==owner) throw new TypeError('Tree changed during URL conversion');
  for(let i=0;i<before.length;i++) if(privateParent(before[i].node)!==before[i].parent || privateOwner(before[i].node)!==before[i].owner) throw new TypeError('Tree changed during URL conversion');
}
function prepareBaseInsertionURLs(parent,nodes,removed=null) {
  if(!anyPendingDocumentBaseURL() || !pendingBaseInsertionSource(parent,nodes)) return false;
  const owner=privateOwner(parent), before=snapshotBaseInsertionSources(nodes);
  let resolved=prepareDocumentBaseMutation(parent,nodes,removed);
  for(let i=0;i<before.length;i++) if(before[i].parent) resolved=prepareDocumentBaseMutation(before[i].parent,null,before[i].node) || resolved;
  if(resolved) assertBaseInsertionSources(parent,owner,before);
  return resolved;
}

function recheckSingleInsertion(parent,node,ref,detached,adopting) {
  if (detached || adopting) {
    assertNotAncestor(parent, node);
    if (ref !== null && privateParent(ref) !== parent) throw domError('NotFoundError', 'The reference is not a child.');
  }
}
function finishSingleInsertion(parent,node,ref,kids,i,moving,doc) {
  if (moQuiet === 0) notifyMutation(parent, 'childList', node, null, ref || null, null, null, insertedPrevious(kids, ref, i));
  else cssOriginApply(METHOD.touch, parent, [node]);
  if (!moving && hasCeRegistry(doc)) insertedNode(node);
  if (!moving) clearNonceOnConnect(node);
  if(moQuiet===0)documentExecutionInserted(doc,[node]);
}
// HTML [[CryptographicNonce]] — a non-move insertion into a shadow-including
// document clears the `nonce` content attribute (the slot is kept, but this
// runtime does not expose scripts so the content attribute is the only read
// surface we need to match). moveBefore skips this per spec (turbo-dom moveBefore WPT nonce case).
function clearNonceOnConnect(node) {
  if (!cssNativeElementBrand(node) || !collectionElementIsHtml(node)) return;
  const attrs = privateAttributeRows(node);
  if (attrs === undefined) return;
  const a = qualifiedAttributeRow(node, attrs, 'nonce');
  if (!a || a.value === '') return;
  let root = node; while (privateParent(root)) root = privateParent(root);
  if (!isRuntimeDocument(root) && !isRuntimeShadowRoot(root)) return;
  setElementAttributeValue(node, 'nonce', '');
}
function insertSingle(parent, node, ref, detached,moving=false) {
  const doc = privateOwner(parent), adopting = privateOwner(node) !== doc;
  if (adopting) adopt(node, doc);
  const kids = mutableChildren(parent);
  // Detachment/adoption can still run page code. Recheck after those paths and
  // before the private link write, so reentry cannot create a cycle.
  recheckSingleInsertion(parent,node,ref,detached,adopting);
  const i = ref === null ? -1 : treeIndexOf(kids, ref);
  if (ref !== null && i < 0) throw domError('NotFoundError', 'The reference is not a child.');
  if (liveRanges.length !== 0) liveInsert(parent, ref ? i : kids.length, 1);
  if (ref) treeInsert(kids, i, node); else treePrivateAppend(kids, node);
  invalidatePrivateKids(parent);
  setPrivateParent(node, parent);
  finishSingleInsertion(parent,node,ref,kids,i,moving,doc);
}
function compareBoundaryByHow(r, source, how) {
  const thisEnd = how === 1 || how === 2, srcEnd = how === 2 || how === 3;
  return compareBoundary(
    thisEnd ? rangeState(r).endContainer : rangeState(r).startContainer, thisEnd ? rangeState(r).endOffset : rangeState(r).startOffset,
    srcEnd ? rangeState(source).endContainer : rangeState(source).startContainer, srcEnd ? rangeState(source).endOffset : rangeState(source).startOffset);
}
function privateNextSibling(node) {
  const parent = privateParent(node);
  if (!parent) return null;
  const kids = mutableChildren(parent), index = treeIndexOf(kids, node);
  return index < 0 ? null : kids[index + 1] ?? null;
}
function privatePreviousSibling(node) {
  const parent = privateParent(node);
  if (!parent) return null;
  const kids = mutableChildren(parent), index = treeIndexOf(kids, node);
  return index > 0 ? kids[index - 1] : null;
}
function resolveBefore(parent, ref, afterRef) {
  if (!afterRef) return ref;
  if (ref === null) return mutableChildren(parent)[0] ?? null;
  const owner = privateParent(ref);
  if (!owner) return null;
  const kids = mutableChildren(owner), index = treeIndexOf(kids, ref);
  return index < 0 ? null : kids[index + 1] ?? null;
}
function documentNextSibling(parent, node) {
  const children = cssOriginApply(namespaceChildren, parent, []);
  let index = 0; while (index < children.length && children[index] !== node) index++;
  return children[index + 1] ?? null;
}
function assertDocumentReference(parent,node,ref) {
  assertNotAncestor(parent, node);
  if (ref && privateParent(ref) !== parent) throw domError('NotFoundError', 'The reference is not a child.');
  assertDocumentInsertion(parent, [node], ref, EMPTY_NODES);
}
function insertBeforeDocument(parent, node, ref) {
  if (insertNeedsReactions(parent, node)) return withReactions(METHOD.insertBefore, parent, [node, ref]);
  assertDocumentReference(parent,node,ref);
  if(anyPendingDocumentBaseURL() && prepareBaseInsertionURLs(parent,[node])) {
    assertDocumentReference(parent,node,ref);
  }
  if (ref === node) {
    ref = documentNextSibling(parent, node);
  }
  if (isRuntimeFragment(node)) { insertBatch(parent, [node], ref, EMPTY_NODES); return node; }
  const oldParent = privateParent(node);
  if (oldParent) cssOriginApply(METHOD.removeChild, oldParent, [node]);
  insertSingle(parent, node, ref, oldParent !== null);
  return node;
}
// Chrome empties fragment and multi-argument inputs before Document validation.
function prepareDocumentVariadic(nodes) {
  return nodes.length > 1 || (nodes.length === 1 && isRuntimeFragment(nodes[0])) ? detachForInsert(nodes, true) : nodes;
}
// Check a Document's prospective children before detaching anything. Private
// brands keep page-overridden nodeType getters out of the decision.
const documentSet = Set, documentSetAdd = Set.prototype.add, documentSetHas = Set.prototype.has;
function documentAppend(array, value) { cssOriginDefine(array, array.length, {__proto__:null, value, writable:true, enumerable:true, configurable:true}); }
function documentInsertionNodes(nodes) {
  const added = [];
  for (let i = 0; i < nodes.length; i++) {
    const node = nodes[i];
    if (!cssNativeNodeBrand(node) || isRuntimeDocument(node)) throw domError('HierarchyRequestError', 'Invalid child type.');
    if (isRuntimeFragment(node)) {
      const children = cssOriginApply(namespaceChildren, node, []);
      for (let j = 0; j < children.length; j++) documentAppend(added, children[j]);
    } else documentAppend(added, node);
  }
  return added;
}
function documentInsertionIndex(original,ref,afterRef) {
  let originalIndex = original.length;
  if (ref !== null) {
    originalIndex = 0;
    while (originalIndex < original.length && original[originalIndex] !== ref) originalIndex++;
    if (originalIndex === original.length) throw domError('NotFoundError', 'The reference is not a child.');
    if (afterRef) originalIndex++;
  } else if (afterRef) originalIndex = 0;
  return originalIndex;
}
function documentRemainingChildren(original,originalIndex,removed) {
  const remaining = []; let index = 0;
  for (let i = 0; i < original.length; i++) {
    if (i < originalIndex && !cssOriginApply(documentSetHas, removed, [original[i]])) index++;
    if (!cssOriginApply(documentSetHas, removed, [original[i]])) documentAppend(remaining, original[i]);
  }
  return {remaining,index};
}
function documentUniqueAdded(added) {
  // Repeated nodes occupy the last supplied position.
  const seen = new documentSet(), unique = [];
  for (let i = added.length - 1; i >= 0; i--) if (!cssOriginApply(documentSetHas, seen, [added[i]])) {
    cssOriginApply(documentSetAdd, seen, [added[i]]);documentAppend(unique, added[i]);
  }
  return unique;
}
function assertDocumentInsertion(parent, nodes, ref, replaced, afterRef = false) {
  const added = documentInsertionNodes(nodes);
  const removed = new documentSet(), original = cssOriginApply(namespaceChildren, parent, []);
  for (let i = 0; i < replaced.length; i++) cssOriginApply(documentSetAdd, removed, [replaced[i]]);
  const originalIndex = documentInsertionIndex(original,ref,afterRef);
  const {remaining,index} = documentRemainingChildren(original,originalIndex,removed);
  const unique = documentUniqueAdded(added);
  let elements = 0, doctypes = 0, hasElement = false;
  function check(node) {
    if (isRuntimeText(node)) throw domError('HierarchyRequestError', 'A document cannot contain text.');
    if (cssNativeElementBrand(node)) { if (++elements > 1) throw domError('HierarchyRequestError', 'A document has at most one element.'); hasElement = true; }
    else if (isDocumentType(node)) { if (++doctypes > 1 || hasElement) throw domError('HierarchyRequestError', 'Invalid document type order.'); }
    else if (!isCharacterData(node)) throw domError('HierarchyRequestError', 'Invalid child type.');
  }
  for (let i = 0; i < index; i++) check(remaining[i]);
  for (let i = unique.length - 1; i >= 0; i--) check(unique[i]);
  for (let i = index; i < remaining.length; i++) check(remaining[i]);
}
function assertBatchInsertion(parent,nodes,ref,replaced,afterRef,documentParent) {
  if (documentParent) assertDocumentInsertion(parent, nodes, ref, replaced, afterRef);
  for (let i = 0; i < nodes.length; i++) { assertNotAncestor(parent, nodes[i]); assertDoctypeParent(parent, nodes[i]); }
  if(prepareBaseInsertionURLs(parent,nodes,replaced)) {
    if(ref!==null && privateParent(ref)!==parent) throw domError('NotFoundError','The reference is not a child.');
    if(documentParent) assertDocumentInsertion(parent,nodes,ref,replaced,afterRef);
    for(let i=0;i<nodes.length;i++) { assertNotAncestor(parent,nodes[i]); assertDoctypeParent(parent,nodes[i]); }
  }
}
function writeBatchInsertion(parent,gone,flat,before) {
  let previous;
  moQuiet++;
  try {
    for (let i = 0; i < gone.length; i++) cssOriginApply(METHOD.removeChild, parent, [gone[i]]);
    const kids = mutableChildren(parent), index = before === null ? kids.length : treeIndexOf(kids, before);
    previous = index > 0 ? kids[index - 1] : null;
    for (let i = 0; i < flat.length; i++) cssOriginApply(METHOD.insertBefore, parent, [flat[i], before]);
  } finally { moQuiet--; }
  return previous;
}
function replacedChildren(parent,replaced) {
  const gone=[];
  for(let i=0;i<replaced.length;i++)if(privateParent(replaced[i])===parent)documentAppend(gone,replaced[i]);
  return gone;
}
function insertBatch(parent, nodes, ref, replaced, afterRef = false, documentParent = undefined, replaceAll = false) {
  if (documentParent === undefined) documentParent = isRuntimeDocument(parent);
  assertBatchInsertion(parent,nodes,ref,replaced,afterRef,documentParent);
  const flat = detachForInsert(nodes, documentParent, replaceAll ? parent : null);
  const before = resolveBefore(parent, ref, afterRef), gone = replacedChildren(parent,replaced);
  const previous = writeBatchInsertion(parent,gone,flat,before);
  const removed = replaceAll ? replaced : gone;
  if (flat.length !== 0 || removed.length !== 0) notifyMutation(parent, 'childList', flat, removed, before, null, null, previous);
  clearNonceOnConnectBatch(flat);
  documentExecutionInserted(privateOwner(parent),flat);
}
function clearNonceOnConnectBatch(nodes) { for (let i = 0; i < nodes.length; i++) clearNonceOnConnect(nodes[i]); }

// Deep clones of `source`'s children, created in `doc` and parented to `parent`.
function cloneKids(source, parent, doc,importedRealm) {
  const src = internalChildren(source), kids = new Array(src.length);
  for (let i = 0; i < src.length; i++) { const cl = cloneNodeInternal(src[i],doc,true,importedRealm); setPrivateParent(cl, parent); kids[i] = cl; }
  return kids;
}

// Light-DOM children routed to a slot of `slotName`: elements whose `slot` attribute matches,
// plus text nodes (only to the default slot).
function collectAssigned(kids, slotName) {
  const out = [];
  for (const c of kids) {
    if (c.nodeType === ELEMENT_NODE) { if ((c.getAttribute('slot') || '') === slotName) out.push(c); }
    else if (isTextNode(c) && slotName === '') out.push(c);
  }
  return out;
}

// First <slot> within a shadow tree whose name matches (default slot: name '').
function findSlot(shadowRoot, name) {
  let found = null;
  const visit = (node) => {
    const kids = internalChildren(node);
    for (let i = 0; i < kids.length; i++) {
      const c = kids[i];
      if (c.nodeType !== ELEMENT_NODE) continue;
      if (c.localName === 'slot' && (c.getAttribute('name') || '') === name) { found = c; return; }
      visit(c);
      if (found) return;
    }
  };
  visit(shadowRoot);
  return found;
}

// The elements with qualified name `raw` (DOM "list of elements with qualified name"): HTML
// elements compare against the lowercased `tag`, others (SVG camelCase, other namespaces)
// against `raw` exactly. Only a name with a colon can match a prefixed element.
function tagMatchesHtml(c, tag, colon) {
  if (c.localName === tag) return c.__prefix === undefined;
  return colon && c.__prefix !== undefined && `${c.__prefix}:${c.localName}` === tag;
}
function tagMatchesForeign(c, raw, colon) {
  if (c.localName === raw) return c.__prefix === undefined;
  return colon && c.__prefix !== undefined && `${c.__prefix}:${c.localName}` === raw;
}
export function selectorSupportsSensitiveFlag(node){return documentUsesStandard(privateOwner(node),'dom-selector-sensitive-flag');}
export function selectorDocumentIsHtml(element){return isHtmlDocument(collectionElementDocument(element));}
export function selectorQueryShadowRoot(node){let root=node;while(privateParent(root))root=privateParent(root);return isRuntimeShadowRoot(root)?root:null;}
function collectByTag(root, raw, tag = raw) {
  const out = [];
  const all = raw === '*';
  const colon = raw.indexOf(':') !== -1;
  const visit = (node) => {
    const kids = internalChildren(node);
    for (let i = 0; i < kids.length; i++) {
      const c = kids[i];
      if (!cssNativeElementBrand(c)) continue;
      if (all || (c.__ns === '' ? tagMatchesHtml(c, tag, colon) : tagMatchesForeign(c, raw, colon))) out.push(c);
      visit(c);
    }
  };
  visit(root);
  return out;
}
function detachAdoptedAttribute(node) {
    if (cssOriginApply(namespaceAttrHas, attrState, [node])) { const state=attributeState(node); let owner=attributeOwner(state); if(owner) { prepareDocumentBaseAttribute(owner,state.source.name,attributeNamespace(state.source)); owner=attributeOwner(state); if(owner) snapshotApply(snapshotRemoveAttributeNode,owner,[node]); } }
}
function adoptNeedsReactions(document,node) { return (documentCustomRegistry(document) !== undefined || documentCustomRegistry(privateOwner(node)) !== undefined) && reactionDepth === 0; }
function documentElementById(document,id) {
    const v = document.__version || 0;
    const cache = document.__idCache;
    if (cache) { const c = cache.get(id); if (c !== undefined && c.v === v) return c.el; }
    let found = null;
    const visit = (node) => {
      const kids = internalChildren(node);
      for (let i = 0; i < kids.length; i++) {
        const c = kids[i];
        if (c.nodeType !== ELEMENT_NODE) continue;
        if (c.getAttributeNS(null, 'id') === id) { found = c; return; }
        visit(c);
        if (found) return;
      }
    };
    visit(document);
    (document.__idCache || (document.__idCache = new Map())).set(id, { v, el: found });
    return found;
}
function namespaceTagMatches(node,namespace,localName) {
  return (namespace === '*' || nsUri(collectionElementNamespace(node)) === namespace) && (localName === '*' || formControlName(node) === localName);
}
function makeNamespaceTagCollection(root, namespace, localName) {
  if (namespace === '') namespace = null;
  let cachedVersion = -1, result;
  return liveHTMLCollection(() => {
    const version = VERSION;
    if (version === cachedVersion) return result;
    const found = [], pending = cssNativeArray();
    pending[0] = root;
    while (pending.length) {
      const node = pending[pending.length - 1];
      pending.length--;
      if (node !== root && namespaceTagMatches(node,namespace,localName)) found.push(node);
      const children = cssOriginApply(labelChildren, node, []);
      for (let i = children.length - 1; i >= 0; i--) {
        if (cssNativeElementBrand(children[i])) pending[pending.length] = children[i];
      }
    }
    cachedVersion = version; result = found;
    return result;
  }, root);
}
// allocation-free whole-word class membership (no ClassList, no split)
function classTokenBounds(cn,idx,length) {
  return (idx === 0 || classSpace(classApply(classCodeAt, cn, [idx - 1]))) && (idx + length === cn.length || classSpace(classApply(classCodeAt, cn, [idx + length])));
}
function elHasClass(el, cls, insensitive) {
  let cn = el.getAttributeNS(null, 'class');
  if(insensitive){cn=cn===null?null:asciiLowerTagName(cn);cls=asciiLowerTagName(cls);}
  if (!cn) return false;
  if (cn === cls) return true;
  const L = cls.length;
  let idx = classApply(classIndexOf, cn, [cls]);
  while (idx !== -1) {
    if (classTokenBounds(cn,idx,L)) return true;
    idx = classApply(classIndexOf, cn, [cls, idx + 1]);
  }
  return false;
}
function collectByClass(root, classes) {
  const out = [];
  const document=collectionElementDocument(root) || root;
  const insensitive=isRuntimeDocument(document) && isQuirksDocument(document);
  if (classes.length === 0) return out;
  const visit = (node) => {
    const kids = internalChildren(node);
    for (let i = 0; i < kids.length; i++) {
      const c = kids[i];
      if (c.nodeType !== ELEMENT_NODE) continue;
      let ok = true;
      for (let j = 0; j < classes.length; j++) if (!elHasClass(c, classes[j], insensitive)) { ok = false; break; }
      if (ok) out.push(c);
      visit(c);
    }
  };
  visit(root);
  return out;
}


// ---- synthetic geometry --------------------------------------------------
// Honest zero geometry deadlocks layout-driven React: a component measures 0,
// setState()s to "fix" it, re-renders, measures 0 again — forever (MUI Popper /
// autosizers / virtual lists / useLayoutEffect). So instead of a real layout
// engine we return a cheap synthetic box model whose values are (1) non-zero &
// plausible, (2) STABLE for the same DOM state, (3) internally consistent
// (children fit parents; right-left === width). Width depends only on ancestors,
// height only on descendants — no cycle. Memoized per node keyed on
// Document.__version (`__rw`/`__rh`), like __computedStyle, so a mutation
// invalidates it and a measure→setState→measure cycle sees the same value twice
// and settles. Test-time only — parse/query/match/events never call these.
const INLINE_TAGS = new Set(['a', 'abbr', 'b', 'bdi', 'bdo', 'br', 'cite', 'code', 'data', 'dfn', 'em', 'i', 'img', 'input', 'kbd', 'label', 'mark', 'output', 'q', 'rp', 'rt', 'ruby', 's', 'samp', 'select', 'small', 'span', 'strong', 'sub', 'sup', 'textarea', 'time', 'u', 'var', 'wbr']);
const LINE_HEIGHT = 18;
const CHAR_W = 8;
function viewportWidth(el) { const w = el.ownerDocument && el.ownerDocument.defaultView; return (w && w.innerWidth) || 1024; }
function synthWidth(el) {
  const doc = el.ownerDocument || el;
  const v = doc.__version || 0;
  const c = el.__rw;
  if (c && c.v === v) return c.w;
  const p = el.parentNode;
  const pw = (p && p.nodeType === ELEMENT_NODE) ? synthWidth(p) : viewportWidth(el);
  // inline boxes shrink-wrap their text (capped at the parent); blocks fill it
  const w = INLINE_TAGS.has(el.localName)
    ? Math.min(pw, Math.max(CHAR_W, (el.textContent || '').length * CHAR_W))
    : pw;
  el.__rw = { v, w };
  return w;
}
function synthTextHeight(el) {
  const chars = (el.textContent || '').length;
  const perLine = Math.max(1, Math.floor(synthWidth(el) / CHAR_W));
  return Math.max(1, Math.ceil(chars / perLine)) * LINE_HEIGHT;
}
function synthHeight(el) {
  const doc = el.ownerDocument || el;
  const v = doc.__version || 0;
  const c = el.__rh;
  if (c && c.v === v) return c.h;
  const kids = el.__children ? internalChildren(el) : [];
  let stacked = 0;
  for (let i = 0; i < kids.length; i++) { const k = kids[i]; if (k.nodeType === ELEMENT_NODE) stacked += synthHeight(k); }
  const h = stacked ? Math.max(LINE_HEIGHT, stacked) : synthTextHeight(el);
  el.__rh = { v, h };
  return h;
}

// --- Minimal scroll port (CSSOM-View, test-time only) ------------------------
// WPT dom/events/scrolling tests exercise Element.scrollTop / Element.scrollLeft
// as live getters/setters that clamp to the scrollable range and dispatch
// `scroll` (and, once the ink settles, `scrollend`). turbo-dom has no real
// layout, so the "scrollable range" is derived from the inline `style` the
// test fixture sets on the overflow container and its children. We read
// `style.height|width|overflow` directly from the style attribute string —
// never from the full CSSOM — so the port stays allocation-free for every
// element that never has a scroll offset. Positions in getBoundingClientRect
// stay 0; this only teaches the runtime enough geometry for scrollTop
// clamping and the paired scroll-event dispatch.
const STYLE_CSS_LENGTH_RE = /^\s*(-?\d*\.?\d+)\s*px\s*$/i;
function parseCssPxLength(value) {
  if (value === undefined || value === null) return null;
  const m = STYLE_CSS_LENGTH_RE.exec(String(value));
  return m ? parseFloat(m[1]) : null;
}
// Read one property from the inline style attribute without allocating the
// full CSSStyleDeclaration. Falls through to getAttribute when the private
// row isn't built yet, so the hot path for an element that never had its
// style read stays a single attribute lookup.
const STYLE_PROP_CACHE = new Map();
function inlineStyleProperty(el, prop) {
  if (el.__style) {
    // The CSSStyleDeclaration is already built (the fixture read el.style or
    // assigned to it); go through it so later test-writes are reflected.
    try { return el.__style.getPropertyValue(prop); } catch { return null; }
  }
  if (typeof el.getAttribute !== 'function') return null;
  const style = el.getAttribute('style');
  if (!style) return null;
  let re = STYLE_PROP_CACHE.get(prop);
  if (!re) {
    const escaped = prop.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
    re = new RegExp(`(?:^|;)\\s*${escaped}\\s*:\\s*([^;]+)`, 'i');
    STYLE_PROP_CACHE.set(prop, re);
  }
  const m = re.exec(style);
  return m ? m[1].trim() : null;
}
function hasScrollableOverflow(el) {
  const ov = inlineStyleProperty(el, 'overflow') || inlineStyleProperty(el, 'overflow-y') || inlineStyleProperty(el, 'overflow-x');
  if (!ov) return false;
  const k = ov.toLowerCase();
  return k === 'scroll' || k === 'auto' || k === 'overlay';
}
function clientHeightOf(el) {
  const styled = parseCssPxLength(inlineStyleProperty(el, 'height'));
  return styled !== null ? styled : synthHeight(el);
}
function clientWidthOf(el) {
  const styled = parseCssPxLength(inlineStyleProperty(el, 'width'));
  return styled !== null ? styled : synthWidth(el);
}
function scrollHeightOf(el) {
  const kids = el.__children ? internalChildren(el) : [];
  let stacked = 0;
  for (let i = 0; i < kids.length; i++) {
    const k = kids[i]; if (k.nodeType !== ELEMENT_NODE) continue;
    const h = parseCssPxLength(inlineStyleProperty(k, 'height'));
    stacked += h !== null ? h : synthHeight(k);
  }
  return Math.max(clientHeightOf(el), stacked);
}
function scrollWidthOf(el) {
  const kids = el.__children ? internalChildren(el) : [];
  let widest = 0;
  for (let i = 0; i < kids.length; i++) {
    const k = kids[i]; if (k.nodeType !== ELEMENT_NODE) continue;
    const w = parseCssPxLength(inlineStyleProperty(k, 'width'));
    widest = Math.max(widest, w !== null ? w : synthWidth(k));
  }
  return Math.max(clientWidthOf(el), widest);
}
function setScrollOffset(el, axis, raw) {
  const v = Number(raw);
  if (!Number.isFinite(v)) return;
  // Chrome/Blink clamps scrollTop / scrollLeft into the scrollable range
  // and silently rounds off negative inputs to 0. We mirror that here so a
  // sequence of writes converges on a stable value and the scroll event
  // only fires when the clamped value actually changes.
  const max = axis === 'top' ? scrollHeightOf(el) - clientHeightOf(el) : scrollWidthOf(el) - clientWidthOf(el);
  const clamped = Math.max(0, Math.min(v, Math.max(0, max)));
  const prevKey = axis === 'top' ? '__scrollTop' : '__scrollLeft';
  if ((el[prevKey] || 0) === clamped) return;
  el[prevKey] = clamped;
  scheduleScrollDispatch(el);
}
function scrollAxisWrite(el, axis, value, isBy) {
  if (value === undefined) return;
  const base = axis === 'left' ? (el.__scrollLeft || 0) : (el.__scrollTop || 0);
  setScrollOffset(el, axis, isBy ? base + Number(value) : value);
}
function applyScrollTo(el, xOrOpts, y, isBy) {
  if (xOrOpts && typeof xOrOpts === 'object') {
    scrollAxisWrite(el, 'left', xOrOpts.left, isBy);
    scrollAxisWrite(el, 'top', xOrOpts.top, isBy);
    return;
  }
  scrollAxisWrite(el, 'left', xOrOpts, isBy);
  scrollAxisWrite(el, 'top', y, isBy);
}
// Coalesce multiple scrollTop/scrollLeft writes made before the next
// microtask into one `scroll` + one `scrollend` event — the
// "once-per-frame" semantics WPT's scroll-support helpers rely on.
function scheduleScrollDispatch(el) {
  if (el.__scrollPending) return;
  el.__scrollPending = true;
  queueMicrotask(() => {
    if (!el.__scrollPending) return;
    el.__scrollPending = false;
    dispatchTrustedEvent(el, new Event('scroll', { bubbles: false }));
    dispatchTrustedEvent(el, new Event('scrollend', { bubbles: false }));
  });
}

// child index of `node` within its parent (per spec: the node's "index")
function nodeIndex(node) {
  const p = privateParent(node);
  if (!p) return 0;
  return treeIndexOf(mutableChildren(p), node);
}

// Range — DOM Range boundary-point algorithms (DOM §5.2–5.5, miaskiewicz/turbo-dom#207).
// Boundary points are (node, offset); offsets are child indices, or code-unit offsets in a
// CharacterData node. Not live: a mutation made outside the range's own methods does not
// update its boundary points. Zero geometry (no layout).
const isCharData = (n) => isTextNode(n) || n.nodeType === COMMENT_NODE || n.nodeType === PROCESSING_INSTRUCTION_NODE;
const nodeLength = (n) => (n.nodeType === DOCUMENT_TYPE_NODE ? 0 : isCharData(n) ? n.length : internalChildren(n).length);
function rootOf(n) { while (privateParent(n)) n = privateParent(n); return n; }
const isInclusiveAncestor = (a, n) => { for (; n; n = privateParent(n)) if (n === a) return true; return false; };
// tree order: true when `a` precedes `b` (same root assumed).
function precedes(a, b) {
  const chain = (n) => { const c = treePrivateArray(); for (; n; n = privateParent(n)) treeInsert(c, 0, n); return c; };
  const ca = chain(a), cb = chain(b);
  let i = 0;
  while (i < ca.length && i < cb.length && ca[i] === cb[i]) i++;
  if (i === ca.length) return i !== cb.length; // a is an ancestor of b (or b itself)
  if (i === cb.length) return false; // b is an ancestor of a
  return nodeIndex(ca[i]) < nodeIndex(cb[i]);
}
// -1 before, 0 equal, 1 after: the position of (nA, oA) relative to (nB, oB).
function compareBoundary(nA, oA, nB, oB) {
  if (nA === nB) return Math.sign(oA - oB);
  if (precedes(nB, nA)) return -compareBoundary(nB, oB, nA, oA);
  if (isInclusiveAncestor(nA, nB)) {
    let child = nB;
    while (privateParent(child) !== nA) child = privateParent(child);
    if (nodeIndex(child) < oA) return 1;
  }
  return -1;
}
function checkPoint(node, offset) {
  if (node.nodeType === DOCUMENT_TYPE_NODE) throw domError('InvalidNodeTypeError', 'The node is a doctype.');
  if (offset > nodeLength(node)) throw domError('IndexSizeError', `There is no child at offset ${offset}.`);
}
function parentOrThrow(node) {
  const p = privateParent(node);
  if (!p) throw domError('InvalidNodeTypeError', 'The node has no parent.');
  return p;
}

const rangeStates = new WeakMap();
const rangeWeakGet = WeakMap.prototype.get, rangeWeakSet = WeakMap.prototype.set;
const rangeWeakRef = typeof WeakRef === 'function' ? WeakRef : null;
const rangeDeref = rangeWeakRef ? rangeWeakRef.prototype.deref : null;
const rangeArrayPush = Array.prototype.push;
function rangeState(range) {
  const state = cssOriginApply(rangeWeakGet, rangeStates, [range]);
  if (!state) throw new TypeError('Illegal invocation');
  return state;
}
function rangeCollapsed(range) {
  const state = rangeState(range);
  return state.startContainer === state.endContainer && state.startOffset === state.endOffset;
}
const staticRangeStates = new WeakMap(), rangeInterfaceToken = {};
function abstractRangeState(range, nodeOnly = false) {
  const state = cssOriginApply(rangeWeakGet, rangeStates, [range]) ?? cssOriginApply(rangeWeakGet, staticRangeStates, [range]);
  if (!state) {
    if (nodeOnly) throw new TypeError('Illegal invocation');
    const startOffset = opaqueValueRangeStart(range), endOffset = opaqueValueRangeEnd(range);
    return {startOffset, endOffset};
  }
  return state;
}
export class AbstractRange {
  constructor(token) { if (token !== rangeInterfaceToken) throw new TypeError('Illegal constructor'); }
  get startOffset() { return abstractRangeState(this).startOffset; }
  get endOffset() { return abstractRangeState(this).endOffset; }
  get collapsed() { const state = abstractRangeState(this); return state.startContainer === state.endContainer && state.startOffset === state.endOffset; }
}
export class OpaqueRange extends AbstractRange {
  constructor(token) { super(token); }
  disconnect() { disconnectOpaqueValueRange(this); }
  getClientRects() {
    requireOpaqueGeometry(this);
    return emptyDOMRectList();
  }
  getBoundingClientRect() {
    requireOpaqueGeometry(this);
    return new DOMRect();
  }
}
function requireOpaqueGeometry(range) {
  const control = opaqueValueRangeControl(range);
  if (control !== null && cssOriginApply(opaqueConnectedGetter, control, [])) throw domError('NotSupportedError', 'Connected OpaqueRange geometry requires layout');
}
for (const name of ['disconnect', 'getClientRects', 'getBoundingClientRect']) Object.defineProperty(OpaqueRange.prototype, name, {...Object.getOwnPropertyDescriptor(OpaqueRange.prototype, name), enumerable:true});
Object.defineProperty(OpaqueRange.prototype, Symbol.toStringTag, {value:'OpaqueRange', configurable:true});
Object.defineProperty(OpaqueRange, 'length', {value:0});
export class NodeRange extends AbstractRange {
  constructor(token) { super(token); }
  get startContainer() { return abstractRangeState(this, true).startContainer; }
  get endContainer() { return abstractRangeState(this, true).endContainer; }
}
function invalidStaticRangeContainers(startContainer,endContainer) {
  return isDocumentType(startContainer) || isDocumentType(endContainer) || cssOriginApply(namespaceAttrHas, attrState, [startContainer]) || cssOriginApply(namespaceAttrHas, attrState, [endContainer]);
}
export class StaticRange extends NodeRange {
  constructor(init) {
    super(rangeInterfaceToken);
    if (init === null || (typeof init !== 'object' && typeof init !== 'function')) throw new TypeError('StaticRangeInit required');
    const endContainer = init.endContainer;
    if (!cssNativeNodeBrand(endContainer)) throw new TypeError('endContainer must be a Node');
    const endValue = init.endOffset;
    if (endValue === undefined) throw new TypeError('endOffset required');
    const endOffset = endValue >>> 0;
    const startContainer = init.startContainer;
    if (!cssNativeNodeBrand(startContainer)) throw new TypeError('startContainer must be a Node');
    const startValue = init.startOffset;
    if (startValue === undefined) throw new TypeError('startOffset required');
    const startOffset = startValue >>> 0;
    if (invalidStaticRangeContainers(startContainer,endContainer)) throw domError('InvalidNodeTypeError', 'Invalid range container');
    cssOriginApply(rangeWeakSet, staticRangeStates, [this, {__proto__:null, startContainer, startOffset, endContainer, endOffset}]);
  }
}
Object.defineProperty(AbstractRange, 'length', {value:0});
Object.defineProperty(NodeRange, 'length', {value:0});
for (const [proto, names] of [[AbstractRange.prototype, ['startOffset','endOffset','collapsed']], [NodeRange.prototype, ['startContainer','endContainer']]]) {
  for (const name of names) Object.defineProperty(proto, name, {...Object.getOwnPropertyDescriptor(proto, name), enumerable:true});
}
for (const proto of [AbstractRange.prototype, NodeRange.prototype]) {
  const constructor = Object.getOwnPropertyDescriptor(proto, 'constructor');
  delete proto.constructor;
  Object.defineProperty(proto, 'constructor', constructor);
}
for (const [proto, name] of [[AbstractRange.prototype,'AbstractRange'],[NodeRange.prototype,'NodeRange'],[StaticRange.prototype,'StaticRange']]) Object.defineProperty(proto, Symbol.toStringTag, {value:name, configurable:true});
function invalidSurroundNodeType(type) { return type === DOCUMENT_NODE || type === DOCUMENT_TYPE_NODE || type === DOCUMENT_FRAGMENT_NODE; }
export class Range {
  constructor(doc) {
    if(new.target===Range) { const realm=textDocumentRealm(doc); if(realm?.rangePrototype)realmSetPrototype(this,realm.rangePrototype); }
    const state = {__proto__: null, doc, startContainer: doc, endContainer: doc, startOffset: 0, endOffset: 0};
    cssOriginApply(rangeWeakSet, rangeStates, [this, state]);
    cssOriginApply(rangeArrayPush, liveRanges, [new rangeWeakRef(this)]);
  }
  __set(isStart, node, offset) {
    offset >>>= 0;
    checkPoint(node, offset);
    const state = rangeState(this);
    const n = isStart ? state.endContainer : state.startContainer;
    const o = isStart ? state.endOffset : state.startOffset;
    const otherRoot = rootOf(n) !== rootOf(node);
    if (isStart) {
      if (otherRoot || compareBoundary(node, offset, n, o) > 0) { rangeState(this).endContainer = node; rangeState(this).endOffset = offset; }
      rangeState(this).startContainer = node; rangeState(this).startOffset = offset;
    } else {
      if (otherRoot || compareBoundary(node, offset, n, o) < 0) { rangeState(this).startContainer = node; rangeState(this).startOffset = offset; }
      rangeState(this).endContainer = node; rangeState(this).endOffset = offset;
    }
  }
  setStart(node, offset) { if (arguments.length < 2) throw new TypeError('Required arguments missing'); cssOriginApply(rangeMethods.set, this, [true, node, offset]); }
  setEnd(node, offset) { if (arguments.length < 2) throw new TypeError('Required arguments missing'); cssOriginApply(rangeMethods.set, this, [false, node, offset]); }
  setStartBefore(node) { cssOriginApply(rangeMethods.setStart, this, [parentOrThrow(node), nodeIndex(node)]); }
  setStartAfter(node) { cssOriginApply(rangeMethods.setStart, this, [parentOrThrow(node), nodeIndex(node) + 1]); }
  setEndBefore(node) { cssOriginApply(rangeMethods.setEnd, this, [parentOrThrow(node), nodeIndex(node)]); }
  setEndAfter(node) { cssOriginApply(rangeMethods.setEnd, this, [parentOrThrow(node), nodeIndex(node) + 1]); }
  // selectNode: container is the node's parent, offsets bracket the node.
  selectNode(node) { const p = parentOrThrow(node), i = nodeIndex(node); rangeState(this).startContainer = rangeState(this).endContainer = p; rangeState(this).startOffset = i; rangeState(this).endOffset = i + 1; }
  selectNodeContents(node) {
    if (node.nodeType === DOCUMENT_TYPE_NODE) throw domError('InvalidNodeTypeError', 'The node is a doctype.');
    rangeState(this).startContainer = rangeState(this).endContainer = node; rangeState(this).startOffset = 0; rangeState(this).endOffset = nodeLength(node);
  }
  collapse(toStart = false) { if (toStart) { rangeState(this).endContainer = rangeState(this).startContainer; rangeState(this).endOffset = rangeState(this).startOffset; } else { rangeState(this).startContainer = rangeState(this).endContainer; rangeState(this).startOffset = rangeState(this).endOffset; } }
  // common ancestor: walk up from start until it contains end (per spec).
  get commonAncestorContainer() {
    let container = rangeState(this).startContainer;
    while (!isInclusiveAncestor(container, rangeState(this).endContainer)) container = container.parentNode;
    return container;
  }
  cloneRange() { const r = new Range(rangeState(this).doc); rangeState(r).startContainer = rangeState(this).startContainer; rangeState(r).endContainer = rangeState(this).endContainer; rangeState(r).startOffset = rangeState(this).startOffset; rangeState(r).endOffset = rangeState(this).endOffset; return r; }
  compareBoundaryPoints(how, source) { if (arguments.length < 2) throw new TypeError('Required arguments missing');
    how = (+how >>> 0) & 0xffff;
    if (!(how >= 0 && how <= 3)) throw domError('NotSupportedError', 'The comparison method is not supported.');
    if (rootOf(rangeState(this).startContainer) !== rootOf(rangeState(source).startContainer)) throw domError('WrongDocumentError', 'The two ranges are in different trees.');
    return compareBoundaryByHow(this, source, how);
  }
  comparePoint(node, offset) { if (arguments.length < 2) throw new TypeError('Required arguments missing');
    if (rootOf(node) !== rootOf(rangeState(this).startContainer)) throw domError('WrongDocumentError', 'The node is in a different tree.');
    offset >>>= 0;
    checkPoint(node, offset);
    if (compareBoundary(node, offset, rangeState(this).startContainer, rangeState(this).startOffset) < 0) return -1;
    if (compareBoundary(node, offset, rangeState(this).endContainer, rangeState(this).endOffset) > 0) return 1;
    return 0;
  }
  isPointInRange(node, offset) { if (arguments.length < 2) throw new TypeError('Required arguments missing');
    if (rootOf(node) !== rootOf(rangeState(this).startContainer)) return false;
    return cssOriginApply(rangeMethods.comparePoint, this, [node, offset]) === 0;
  }
  intersectsNode(node) {
    const state = rangeState(this);
    if (!cssNativeNodeBrand(node)) throw new TypeError('Expected Node');
    if (rootOf(node) !== rootOf(state.startContainer)) return false;
    const p = node.parentNode;
    if (!p) return true;
    const i = nodeIndex(node);
    return compareBoundary(p, i, rangeState(this).endContainer, rangeState(this).endOffset) < 0 && compareBoundary(p, i + 1, rangeState(this).startContainer, rangeState(this).startOffset) > 0;
  }
  // a node is contained when it lies wholly between the two boundary points.
  __contains(n) {
    return rootOf(n) === rootOf(rangeState(this).startContainer) && compareBoundary(n, 0, rangeState(this).startContainer, rangeState(this).startOffset) > 0
      && compareBoundary(n, nodeLength(n), rangeState(this).endContainer, rangeState(this).endOffset) < 0;
  }
  // where a range collapses after extract/delete: the start, or just after its
  // highest ancestor that does not contain the end.
  __collapsePoint() {
    const sc = rangeState(this).startContainer;
    if (isInclusiveAncestor(sc, rangeState(this).endContainer)) return [sc, rangeState(this).startOffset];
    let ref = sc;
    while (!isInclusiveAncestor(ref.parentNode, rangeState(this).endContainer)) ref = ref.parentNode;
    return [ref.parentNode, nodeIndex(ref) + 1];
  }
  // DOM "extract" (move = true) and "clone the contents" (move = false).
  __extract(move) {
    const frag = rangeState(this).doc.createDocumentFragment();
    if (rangeCollapsed(this)) return frag;
    const sc = rangeState(this).startContainer, so = rangeState(this).startOffset, ec = rangeState(this).endContainer, eo = rangeState(this).endOffset;
    if (sc === ec && isCharData(sc)) { cutData(frag, sc, so, eo, move); if (move) cssOriginApply(rangeMethods.collapse, this, [true]); return frag; }
    cssOriginApply(rangeMethods.extractSpan, this, [frag, move, sc, so, ec, eo]);
    return frag;
  }
  __extractSpan(frag, move, sc, so, ec, eo) {
    const common = cssOriginApply(rangeMethods.common, this, []);
    const firstPartial = isInclusiveAncestor(sc, ec) ? null : childOfAncestor(sc, common);
    const lastPartial = isInclusiveAncestor(ec, sc) ? null : childOfAncestor(ec, common);
    const contained = internalChildren(common).filter((c) => cssOriginApply(rangeMethods.contains, this, [c]));
    assertNoDoctype(contained);
    const [newNode, newOffset] = move ? cssOriginApply(rangeMethods.collapsePoint, this, []) : [null, 0];
    extractSpanBody(rangeState(this).doc, frag, move, firstPartial, lastPartial, contained, sc, so, ec, eo);
    if (move) { rangeState(this).startContainer = rangeState(this).endContainer = newNode; rangeState(this).startOffset = rangeState(this).endOffset = newOffset; }
  }
  cloneContents() { return cssOriginApply(rangeMethods.extract, this, [false]); }
  extractContents() {
    if (ceScope(rangeState(this).doc)) return withReactions(METHOD.extractContents, this, []);
    return cssOriginApply(rangeMethods.extract, this, [true]);
  }
  deleteContents() {
    if (ceScope(rangeState(this).doc)) { withReactions(METHOD.deleteContents, this, []); return; }
    if (rangeCollapsed(this)) return;
    const sc = rangeState(this).startContainer, so = rangeState(this).startOffset, ec = rangeState(this).endContainer, eo = rangeState(this).endOffset;
    if (sc === ec && isCharData(sc)) { sc.replaceData(so, eo - so, ''); cssOriginApply(rangeMethods.collapse, this, [true]); return; }
    // contained nodes whose parent is not contained, in tree order
    const doomed = [];
    (function walk(r, n) { for (const c of internalChildren(n)) { if (cssOriginApply(rangeMethods.contains, r, [c])) doomed.push(c); else walk(r, c); } })(this, cssOriginApply(rangeMethods.common, this, []));
    const [newNode, newOffset] = cssOriginApply(rangeMethods.collapsePoint, this, []);
    if (isCharData(sc)) sc.replaceData(so, sc.length - so, '');
    for (const n of doomed) n.parentNode.removeChild(n);
    if (isCharData(ec)) ec.replaceData(0, eo, '');
    rangeState(this).startContainer = rangeState(this).endContainer = newNode; rangeState(this).startOffset = rangeState(this).endOffset = newOffset;
  }
  // DOM "insert": splits a Text start node; the end point follows the insertion
  // (the live-range steps for the split and the insert, applied to this range).
  insertNode(node) {
    const state = rangeState(this);
    if (arguments.length === 0 || !cssNativeNodeBrand(node)) throw new TypeError('Node required');
    const sc = state.startContainer, so = state.startOffset;
    assertInsertableAt(sc, node);
    const wasCollapsed = rangeCollapsed(this);
    const [parent, ref] = resolveInsertRef(sc, so, node);
    if (node.parentNode) node.parentNode.removeChild(node);
    const at = ref ? nodeIndex(ref) : nodeLength(parent);
    const count = node.nodeType === DOCUMENT_FRAGMENT_NODE ? nodeLength(node) : 1;
    parent.insertBefore(node, ref);
    if (wasCollapsed) { rangeState(this).endContainer = parent; rangeState(this).endOffset = at + count; }
  }
  surroundContents(node) {
    const state = rangeState(this);
    if (arguments.length === 0 || !cssNativeNodeBrand(node)) throw new TypeError('Node required');
    if (ceScope(state.doc)) { withReactions(METHOD.surroundContents, this, [node]); return; }
    // a non-Text node partially contained: an ancestor of one boundary but not the other
    const partly = (from, other) => { for (let n = from; n; n = n.parentNode) if (!isInclusiveAncestor(n, other) && !isTextNode(n)) return true; return false; };
    if (partly(rangeState(this).startContainer, rangeState(this).endContainer) || partly(rangeState(this).endContainer, rangeState(this).startContainer)) {
      throw domError('InvalidStateError', 'The range partially selects a non-Text node.');
    }
    if (cssOriginApply(namespaceAttrHas, attrState, [node])) throw domError('InvalidNodeTypeError', 'The node cannot surround a range.');
    const t = node.nodeType;
    if (invalidSurroundNodeType(t)) throw domError('InvalidNodeTypeError', 'The node cannot surround a range.');
    const frag = cssOriginApply(rangeMethods.extract, this, [true]);
    while (node.firstChild) node.removeChild(node.firstChild);
    cssOriginApply(rangeMethods.insertNode, this, [node]);
    node.appendChild(frag);
    cssOriginApply(rangeMethods.selectNode, this, [node]);
  }
  // the range's text: the Text data between the boundary points, in tree order.
  toString() {
    const sc = rangeState(this).startContainer, so = rangeState(this).startOffset, ec = rangeState(this).endContainer, eo = rangeState(this).endOffset;
    if (sc === ec && isTextNode(sc)) return sc.data.slice(so, eo);
    let s = isTextNode(sc) ? sc.data.slice(so) : '';
    (function walk(r, n) { for (const c of internalChildren(n)) { if (isTextNode(c) && cssOriginApply(rangeMethods.contains, r, [c])) s += c.data; walk(r, c); } })(this, cssOriginApply(rangeMethods.common, this, []));
    if (isTextNode(ec)) s += ec.data.slice(0, eo);
    return s;
  }
  // DOM Parsing "createContextualFragment": parse in the start node's element context (a
  // Text/Comment start uses its parent; a document, fragment or <html> context parses as body).
  createContextualFragment(html) {
    if (arguments.length === 0) throw new TypeError("Failed to execute 'createContextualFragment' on 'Range': 1 argument required, but only 0 present.");
    const sc = rangeState(this).startContainer;
    let context = sc.nodeType === ELEMENT_NODE ? sc : isCharData(sc) ? sc.parentElement : null;
    if (context !== null && context.__ns === '' && context.localName === 'html') context = null;
    const doc=privateOwner(sc),realm=textDocumentRealm(rangeState(this).doc);
    const frag=applyNodeCreationRealm(doc.createDocumentFragment(),realm);
    const nodes=parseMarkup(context,html,doc,realm);
    for(const n of nodes)setPrivateParent(n,frag);
    setPrivateKids(frag,cssNativeArray(nodes));
    return frag;
  }
  getBoundingClientRect() { return new DOMRect(); }
  getClientRects() { return []; }
  detach() {}
}

// Internal range operations bypass page-overridden instance methods and accessors.
const rangeMethods = {
  __proto__: null, set: Range.prototype.__set, setStart: Range.prototype.setStart, setEnd: Range.prototype.setEnd,
  comparePoint: Range.prototype.comparePoint, extract: Range.prototype.__extract, extractSpan: Range.prototype.__extractSpan,
  collapsePoint: Range.prototype.__collapsePoint, contains: Range.prototype.__contains, collapse: Range.prototype.collapse,
  insertNode: Range.prototype.insertNode, selectNode: Range.prototype.selectNode, selectNodeContents: Range.prototype.selectNodeContents,
  toString: Range.prototype.toString, common: Object.getOwnPropertyDescriptor(Range.prototype, 'commonAncestorContainer').get,
};

// ---- live ranges (DOM "live range" steps; Range objects held weakly) ----
const liveRanges = Object.assign(Object.create(null), {length: 0});
function eachLive(fn) {
  let w = 0;
  for (let i = 0; i < liveRanges.length; i++) {
    const r = cssOriginApply(rangeDeref, liveRanges[i], []);
    if (r === undefined) continue;
    if(w!==i)liveRanges[w]=liveRanges[i];
    w++;
    fn(r);
  }
  for (let i = w; i < liveRanges.length; i++) delete liveRanges[i];
  liveRanges.length = w;
}
// node "insert": boundaries in `parent` past `index` shift by `count`
function liveInsert(parent, index, count) {
  eachLive((r) => {
    if (rangeState(r).startContainer === parent && rangeState(r).startOffset > index) rangeState(r).startOffset += count;
    if (rangeState(r).endContainer === parent && rangeState(r).endOffset > index) rangeState(r).endOffset += count;
  });
}
// node "remove": boundaries inside `node` go to (parent, index); later ones in parent shift
function liveRemove(parent, node, index) {
  eachLive((r) => {
    if (isInclusiveAncestor(node, rangeState(r).startContainer)) { rangeState(r).startContainer = parent; rangeState(r).startOffset = index; }
    if (isInclusiveAncestor(node, rangeState(r).endContainer)) { rangeState(r).endContainer = parent; rangeState(r).endOffset = index; }
    if (rangeState(r).startContainer === parent && rangeState(r).startOffset > index) rangeState(r).startOffset--;
    if (rangeState(r).endContainer === parent && rangeState(r).endOffset > index) rangeState(r).endOffset--;
  });
}
// "replace all": every child goes, so boundaries in or under `parent` end at (parent, 0)
function liveReplaceAll(parent) {
  eachLive((r) => {
    if (isInclusiveAncestor(parent, rangeState(r).startContainer)) { rangeState(r).startContainer = parent; rangeState(r).startOffset = 0; }
    if (isInclusiveAncestor(parent, rangeState(r).endContainer)) { rangeState(r).endContainer = parent; rangeState(r).endOffset = 0; }
  });
}
// "replace data" of `count` units at `offset` with `added` units
function liveData(node, offset, count, added) {
  eachLive((r) => {
    if (rangeState(r).startContainer === node) rangeState(r).startOffset = dataPoint(rangeState(r).startOffset, offset, count, added);
    if (rangeState(r).endContainer === node) rangeState(r).endOffset = dataPoint(rangeState(r).endOffset, offset, count, added);
  });
}
function dataPoint(at, offset, count, added) {
  if (at > offset + count) return at + added - count;
  return at > offset ? offset : at;
}
// "split a Text node" (after the new node went in at index + 1)
function liveSplit(node, offset, next, parent, index) {
  eachLive((r) => {
    if (rangeState(r).startContainer === node && rangeState(r).startOffset > offset) { rangeState(r).startContainer = next; rangeState(r).startOffset -= offset; }
    if (rangeState(r).endContainer === node && rangeState(r).endOffset > offset) { rangeState(r).endContainer = next; rangeState(r).endOffset -= offset; }
    if (rangeState(r).startContainer === parent && rangeState(r).startOffset === index + 1) rangeState(r).startOffset++;
    if (rangeState(r).endContainer === parent && rangeState(r).endOffset === index + 1) rangeState(r).endOffset++;
  });
}
// normalize: the Text siblings after `node` (at `index`) merge into it
function liveMerge(parent, node, index, length, lastNonempty) {
  for (let cur = node.nextSibling, i = index + 1; i <= lastNonempty && cur !== null && cur.nodeType === TEXT_NODE; cur = cur.nextSibling, i++) {
    eachLive((r) => {
      if (rangeState(r).startContainer === cur) { rangeState(r).startContainer = node; rangeState(r).startOffset += length; }
      if (rangeState(r).endContainer === cur) { rangeState(r).endContainer = node; rangeState(r).endOffset += length; }
      if (rangeState(r).startContainer === parent && rangeState(r).startOffset === i) { rangeState(r).startContainer = node; rangeState(r).startOffset = length; }
      if (rangeState(r).endContainer === parent && rangeState(r).endOffset === i) { rangeState(r).endContainer = node; rangeState(r).endOffset = length; }
    });
    length += cur.data.length;
  }
}
function clampData(node, offset) {
  offset >>>= 0;
  if (offset > privateCharacterDataValue(node).length) throw domError('IndexSizeError', `The offset ${offset} is larger than the data's length (${privateCharacterDataValue(node).length}).`);
  return offset;
}

for (const [name, value] of Object.entries({ START_TO_START: 0, START_TO_END: 1, END_TO_END: 2, END_TO_START: 3 })) {
  const descriptor = { value, writable: false, enumerable: true, configurable: false };
  Object.defineProperty(Range, name, descriptor);
  Object.defineProperty(Range.prototype, name, descriptor);
}

Object.setPrototypeOf(Range.prototype, NodeRange.prototype);
Object.setPrototypeOf(Range, NodeRange);

Object.defineProperty(Range.prototype, Symbol.toStringTag, { value: 'Range', configurable: true });

function makeSelection(doc) {
  const makeList = () => ({__proto__: null, length: 0});
  let ranges = makeList();
  const sel = {
    get rangeCount() { return ranges.length; },
    get isCollapsed() {
      for (let i = 0; i < ranges.length; i++) if (!rangeCollapsed(ranges[i])) return false;
      return true;
    },
    get anchorNode() { return ranges[0] ? rangeState(ranges[0]).startContainer : null; },
    get focusNode() { return ranges[0] ? rangeState(ranges[0]).endContainer : null; },
    get anchorOffset() { return ranges[0] ? rangeState(ranges[0]).startOffset : 0; },
    get focusOffset() { return ranges[0] ? rangeState(ranges[0]).endOffset : 0; },
    get type() { return ranges.length === 0 ? 'None' : rangeCollapsed(ranges[0]) ? 'Caret' : 'Range'; },
    addRange(r) { rangeState(r); ranges[ranges.length++] = r; },
    removeAllRanges() { ranges = makeList(); },
    removeRange(r) {
      let w = 0;
      for (let i = 0; i < ranges.length; i++) if (ranges[i] !== r) ranges[w++] = ranges[i];
      for (let i = w; i < ranges.length; i++) delete ranges[i];
      ranges.length = w;
    },
    getRangeAt(i) { return ranges[i]; },
    // collapse(node, offset): a single collapsed range at the point.
    collapse(node, offset = 0) { if (node == null) { ranges = makeList(); return; } const r = new Range(doc); cssOriginApply(rangeMethods.setStart, r, [node, offset]); cssOriginApply(rangeMethods.setEnd, r, [node, offset]); ranges = makeList(); ranges[ranges.length++] = r; },
    collapseToStart() { if (ranges[0]) cssOriginApply(rangeMethods.collapse, ranges[0], [true]); },
    collapseToEnd() { if (ranges[0]) cssOriginApply(rangeMethods.collapse, ranges[0], [false]); },
    // extend(node, offset): move the focus (range end) to the new point.
    extend(node, offset = 0) { if (!ranges[0]) ranges[ranges.length++] = new Range(doc); cssOriginApply(rangeMethods.setEnd, ranges[0], [node, offset]); },
    selectAllChildren(node) { const r = new Range(doc); cssOriginApply(rangeMethods.selectNodeContents, r, [node]); ranges = makeList(); ranges[ranges.length++] = r; },
    setBaseAndExtent(anchorNode, anchorOffset, focusNode, focusOffset) { const r = new Range(doc); cssOriginApply(rangeMethods.setStart, r, [anchorNode, anchorOffset]); cssOriginApply(rangeMethods.setEnd, r, [focusNode, focusOffset]); ranges = makeList(); ranges[ranges.length++] = r; },
    empty() { ranges = makeList(); },
    toString() { return ranges[0] ? cssOriginApply(rangeMethods.toString, ranges[0], []) : ''; },
  };
  return sel;
}

// NodeIterator pointers follow tree order, including the root.
const iteratorToken = {};
const iteratorHooks = new WeakMap();
const iteratorAt = Array.prototype.at;
const iteratorChildren = Node.prototype.__children;
const iteratorContains = Node.prototype.contains;
function childrenOf(node) { return cssOriginApply(iteratorChildren, node, []); }
function siblingOf(node, offset) {
  const parent = privateParent(node);
  if (!parent) return null;
  const siblings = mutableChildren(parent);
  return siblings[siblingIndex(siblings, node) + offset] ?? null;
}
const liveIterators = Object.assign(Object.create(null), {length: 0});
function eachIterator(fn) {
  let w = 0;
  for (let i = 0; i < liveIterators.length; i++) {
    const ref = liveIterators[i], iterator = cssOriginApply(rangeDeref, ref, []);
    if (iterator) { liveIterators[w++] = ref; fn(iterator); }
  }
  for (let i = w; i < liveIterators.length; i++) delete liveIterators[i];
  liveIterators.length = w;
}
function nextTree(node, root, skipChildren = false) {
  if (!skipChildren && childrenOf(node).length) return childrenOf(node)[0];
  while (node && node !== root) {
    const sibling = siblingOf(node, 1);
    if (sibling) return sibling;
    node = privateParent(node);
  }
  return null;
}
function previousTree(node, root) {
  if (node === root) return null;
  const sibling = siblingOf(node, -1);
  if (!sibling) return privateParent(node);
  node = sibling;
  while (childrenOf(node).length) node = cssOriginApply(iteratorAt, childrenOf(node), [-1]);
  return node;
}
function iteratorRemove(node) {
  eachIterator((iterator) => cssOriginApply(rangeWeakGet, iteratorHooks, [iterator]).remove(node));
}
function iteratorRemoveAll(parent, kids) {
  eachIterator((iterator) => cssOriginApply(rangeWeakGet, iteratorHooks, [iterator]).removeAll(parent, kids));
}
export class NodeIterator {
  #root; #whatToShow; #filter; #reference; #candidate = null; #active = false;
  constructor(token, root, whatToShow, filter) {
    if (token !== iteratorToken) throw new TypeError('Illegal constructor');
    this.#root = root; this.#whatToShow = whatToShow >>> 0;
    if (filter !== null && typeof filter !== 'object' && typeof filter !== 'function') throw new TypeError('NodeIterator filter must be an object');
    this.#filter = filter;
    this.#reference = { node: root, before: true };
    cssOriginApply(rangeWeakSet, iteratorHooks, [this, { remove: (node) => this.#remove(node), removeAll: (parent, kids) => this.#removeAll(parent, kids) }]);
    cssOriginApply(rangeArrayPush, liveIterators, [new rangeWeakRef(this)]);
  }
  get root() { return this.#root; }
  get referenceNode() { return this.#reference.node; }
  get pointerBeforeReferenceNode() { return this.#reference.before; }
  get whatToShow() { return this.#whatToShow; }
  get filter() { return this.#filter; }
  #adjust(pointer, removed) {
    if (!pointer || !cssOriginApply(iteratorContains, removed, [pointer.node]) || cssOriginApply(iteratorContains, removed, [this.#root])) return pointer;
    if (pointer.before) {
      const next = nextTree(removed, this.#root, true);
      if (next) return { node: next, before: true };
    }
    let node = siblingOf(removed, -1);
    if (node) while (childrenOf(node).length) node = cssOriginApply(iteratorAt, childrenOf(node), [-1]);
    else node = privateParent(removed);
    return { node, before: false };
  }
  #remove(node) {
    this.#reference = this.#adjust(this.#reference, node);
    this.#candidate = this.#adjust(this.#candidate, node);
  }
  #removeAll(parent, kids) {
    const adjust = (pointer) => {
      if (!pointer) return pointer;
      for (let i = 0; i < kids.length; i++) {
        const child = kids[i];
        if (cssOriginApply(iteratorContains, child, [pointer.node]) && !cssOriginApply(iteratorContains, child, [this.#root])) return { node: parent, before: false };
      }
      return pointer;
    };
    this.#reference = adjust(this.#reference);
    this.#candidate = adjust(this.#candidate);
  }
  #filterResult(node) {
        let result = 1;
        if (this.#filter !== null) {
          this.#active = true;
          try {
            const callback = typeof this.#filter === 'function' ? this.#filter : this.#filter.acceptNode;
            result = (+callback.call(this.#filter, node)) & 0xffff;
          } finally { this.#active = false; }
        }
    return result;
  }
  #traverse(forward) {
    if (this.#active) throw domError('InvalidStateError', 'NodeIterator filter is active.');
    this.#candidate = { ...this.#reference };
    try {
      for (;;) {
        let { node, before } = this.#candidate;
        if (forward) { if (!before) node = nextTree(node, this.#root); before = false; }
        else { if (before) node = previousTree(node, this.#root); before = true; }
        if (!node) return null;
        this.#candidate = { node, before };
        if (!(this.#whatToShow & (1 << (node.nodeType - 1)))) continue;
        const result = this.#filterResult(node);
        if (result === 1) { this.#reference = this.#candidate; return node; }
      }
    } finally { this.#candidate = null; }
  }
  nextNode() { return this.#traverse(true); }
  previousNode() { return this.#traverse(false); }
  detach() { void this.#root; }
}
Object.defineProperty(NodeIterator.prototype, Symbol.toStringTag, { value: 'NodeIterator', configurable: true });

// TreeWalker over the DOM.

const treeWalkerToken = {};
function equalityNodeKind(node) {
  if (cssOriginApply(namespaceAttrHas, attrState, [node])) return 2;
  return walkerNodeType(node);
}
function walkerNodeType(node) {
  if (cssNativeElementBrand(node)) return 1;
  if (runtimeCdataBrand(node)) return 4;
  if (isRuntimeText(node)) return 3;
  if (runtimePiBrand(node)) return 7;
  if (runtimeCommentBrand(node)) return 8;
  if (isRuntimeDocument(node)) return 9;
  if (isDocumentType(node)) return 10;
  return 11;
}
function walkerSibling(node,forward) { return siblingOf(node,forward ? 1 : -1); }
function walkerChild(node, forward) {
  const children = childrenOf(node);
  return children[forward ? 0 : children.length - 1] ?? null;
}
export class TreeWalker {
  #root; #whatToShow; #filter; #current; #active = false;
  constructor(token, root, whatToShow, filter) {
    if (token !== treeWalkerToken) throw new TypeError('Illegal constructor');
    this.#root = root; this.#whatToShow = whatToShow >>> 0;
    if (filter !== null && typeof filter !== 'object' && typeof filter !== 'function') throw new TypeError('TreeWalker filter must be an object');
    this.#filter = filter; this.#current = root;
  }
  get root() { return this.#root; }
  get whatToShow() { return this.#whatToShow; }
  get filter() { return this.#filter; }
  get currentNode() { return this.#current; }
  set currentNode(node) {
    void this.#current;
    if (!cssNativeNodeBrand(node)) throw new TypeError('TreeWalker currentNode must be a Node');
    this.#current = node;
  }
  #show(node) {
    if (this.#active) throw domError('InvalidStateError', 'TreeWalker filter is active.');
    if (!(this.#whatToShow & (1 << (walkerNodeType(node) - 1)))) return 3;
    if (this.#filter === null) return 1;
    this.#active = true;
    try {
      const callback = typeof this.#filter === 'function' ? this.#filter : this.#filter.acceptNode;
      return (+cssOriginApply(callback, typeof this.#filter === 'function' ? undefined : this.#filter, [node])) & 0xffff;
    } finally { this.#active = false; }
  }
  parentNode() {
    let node = this.#current;
    while (node !== null && node !== this.#root) {
      node = privateParent(node);
      if (node !== null && this.#show(node) === 1) return this.#current = node;
    }
    return null;
  }
  #childTraversalEnd(parent) { return parent === null || parent === this.#root || parent === this.#current; }
  #siblingTraversalEnd(node) { return node === null || node === this.#root || this.#show(node) === 1; }
  #children(forward) {
    let node = walkerChild(this.#current, forward);
    while (node !== null) {
      const result = this.#show(node);
      if (result === 1) return this.#current = node;
      if (result === 3) {
        const child = walkerChild(node, forward);
        if (child !== null) { node = child; continue; }
      }
      while (node !== null) {
        const sibling = walkerSibling(node,forward);
        if (sibling !== null) { node = sibling; break; }
        const parent = privateParent(node);
        if (this.#childTraversalEnd(parent)) return null;
        node = parent;
      }
    }
    return null;
  }
  firstChild() { return this.#children(true); }
  lastChild() { return this.#children(false); }
  #siblings(forward) {
    let node = this.#current;
    if (node === this.#root) return null;
    for (;;) {
      let sibling = walkerSibling(node,forward);
      while (sibling !== null) {
        node = sibling;
        const result = this.#show(node);
        if (result === 1) return this.#current = node;
        sibling = walkerChild(node, forward);
        if (result === 2 || sibling === null) sibling = walkerSibling(node,forward);
      }
      node = privateParent(node);
      if (this.#siblingTraversalEnd(node)) return null;
    }
  }
  nextSibling() { return this.#siblings(true); }
  previousSibling() { return this.#siblings(false); }
  previousNode() {
    let node = this.#current;
    while (node !== this.#root) {
      let sibling = siblingOf(node, -1);
      while (sibling !== null) {
        node = sibling;
        let result = this.#show(node), child;
        while (result !== 2 && (child = walkerChild(node, false)) !== null) {
          node = child; result = this.#show(node);
        }
        if (result === 1) return this.#current = node;
        sibling = siblingOf(node, -1);
      }
      const parent = privateParent(node);
      if (node === this.#root || parent === null) return null;
      node = parent;
      if (this.#show(node) === 1) return this.#current = node;
    }
    return null;
  }
  #nextAncestorSibling(node) {
      let sibling = null, temporary = node;
      while (temporary !== null) {
        if (temporary === this.#root) return null;
        sibling = siblingOf(temporary, 1);
        if (sibling !== null) break;
        temporary = privateParent(temporary);
      }
    return sibling;
  }
  nextNode() {
    let node = this.#current, result = 1;
    for (;;) {
      let child;
      while (result !== 2 && (child = walkerChild(node, true)) !== null) {
        node = child; result = this.#show(node);
        if (result === 1) return this.#current = node;
      }
      const sibling = this.#nextAncestorSibling(node);
      if (sibling === null) return null;
      node = sibling; result = this.#show(node);
      if (result === 1) return this.#current = node;
    }
  }
  detach() { void this.#root; }
}

Object.defineProperty(TreeWalker, 'length', {value: 0, configurable: true});
for (const name of ['root','whatToShow','filter','currentNode']) {
  const descriptor = Object.getOwnPropertyDescriptor(TreeWalker.prototype, name);
  Object.defineProperty(TreeWalker.prototype, name, {...descriptor, enumerable: true});
}
Object.defineProperty(TreeWalker.prototype, Symbol.toStringTag, {value: 'TreeWalker', configurable: true});

// DOMParser — HTML and XML share the installed parser binding.
let xmlTemplateDocument;
function parseXmlDocument(source, type, realm) {
  const binding = getParser(), parse = binding.parseXml;
  if (typeof parse !== 'function') throw domError('NotSupportedError', 'XML parsing is not available in this parser binding.');
  const result = cssOriginApply(parse, binding, [source]);
  const doc = constructXmlInstance(XMLDocument, [xmlDocumentToken, type], XMLDocument.prototype);
  assignDocumentTextRealm(doc, realm);
  const declaration = cssOriginDescriptor(result, 'declaration')?.value;
  if (declaration) {
    cssOriginApply(documentBaseMapSet, xmlDeclarations, [doc, declaration]);
    const state=legacyXmlState(doc), encoding=cssOriginApply(legacyXmlExec,legacyXmlEncoding,[declaration]), standalone=cssOriginApply(legacyXmlExec,legacyXmlStandalone,[declaration]);
    state.encoding=encoding===null ? null : encoding[2]; state.standalone=standalone!==null && standalone[2]==='yes';
  }
  setPrivateKids(doc, cssNativeArray());
  materializeParserRecords(result, doc, doc, false);
  documentURL(doc);
  refreshDocumentBase(doc);
  return doc;
}
function materializeParserAttributes(node,row) {
      for (let j = 0; j < row.attributes.length; j++) {
        const attr = row.attributes[j], separator = piCall(piIndexOf, attr.name, ':');
        const name = separator < 0 ? attr.name : piCall(piSlice, attr.name, separator + 1);
        const prefix = separator < 0 ? '' : piCall(piSlice, attr.name, 0, separator);
        const namespace = cssOriginDescriptor(attr, 'namespace')?.value ?? null;
        piAppend(privateAttributeRows(node), cssNativeAttribute({name, value:attr.value, prefix, namespace}));
      }
}
function parserBaseConstructor(short) {
  if(short==='svg')return SVGElement;
  if(short==='math')return MathMLElement;
  return short===''?HTMLElement:Element;
}
function parserAnchorType(local,short) { return short===''&&local==='a'?HTMLAnchorElement:null; }
function constructParserElement(owner,local,short) {
      const constructor = parserBaseConstructor(short);
      const legacy=legacyElementType(local,short);
      const specific=legacy||tokenElementType(local,short)||parserAnchorType(local,short);
      const node = constructXmlInstance(constructor, [owner, local, constructor===HTMLElement?htmlElementToken:short], specific?specific.prototype:constructor.prototype);
      if(legacy) {cssOriginApply(realmSet,legacyElementTypes,[node,legacy]);applyLegacyElementRealm(node,nodeCreationRealm(node));}
  return node;
}
function materializeParserElement(row,owner,htmlFragment) {
      const colon = piCall(piIndexOf, row.name, ':'), local = colon < 0 ? row.name : piCall(piSlice, row.name, colon + 1);
      const namespace = cssOriginDescriptor(row, 'namespace')?.value ?? null, short = nsShort(namespace);
      const node = constructParserElement(owner,local,short);
      if (colon >= 0) { const prefix = piCall(piSlice, row.name, 0, colon); cssOriginDefine(node, '__prefix', {value:prefix, writable:true, enumerable:true, configurable:true}); setPrivateElementPrefix(node, prefix); }
      setPrivateAttributeRows(node, cssNativeArray());
      materializeParserAttributes(node,row);
      if (htmlFragment && node.__ns === '' && privateAttributeRows(node).length !== 0) parsedIsAttribute(node);
  return node;
}
function materializeParserNode(row,owner,htmlFragment) {
    let node;
    if (row.nodeType === ELEMENT_NODE) {
      node = materializeParserElement(row,owner,htmlFragment);
    } else if (row.nodeType === TEXT_NODE) node = constructXmlInstance(Text, [owner, row.value], Text.prototype);
    else if (row.nodeType === CDATA_SECTION_NODE) node = constructXmlInstance(CDATASection, [cdataToken, owner, row.value], CDATASection.prototype);
    else if (row.nodeType === COMMENT_NODE) node = constructXmlInstance(Comment, [owner, row.value], Comment.prototype);
    else if (row.nodeType === PROCESSING_INSTRUCTION_NODE) node = constructXmlInstance(ProcessingInstruction, [processingInstructionToken, owner, row.name, row.value], ProcessingInstruction.prototype);
    else if (row.nodeType === DOCUMENT_TYPE_NODE) node = constructXmlInstance(DocumentType, [owner, row.name, row.publicId, row.systemId], DocumentType.prototype);
    else throw new TypeError('Invalid XML parser node');
  return node;
}
function parserTemplateRecord(row,node) { return row.nodeType === ELEMENT_NODE && cssOriginDescriptor(row, 'namespace')?.value === HTML_NS && node.localName === 'template'; }
function materializeParserRecords(result, root, doc, htmlFragment, templateDocument = xmlTemplateDocument) {
  const parents = [root], templateContents = new WeakSet();
  for (let i = 1; i < result.nodes.length; i++) {
    const row = result.nodes[i], parent = parents[row.parent], owner = parent === doc ? doc : parent.ownerDocument;
    if (row.nodeType === DOCUMENT_FRAGMENT_NODE && cssOriginApply(cssOriginHas, templateContents, [parent])) { piAppend(parents, parent); continue; }
    const node = materializeParserNode(row,owner,htmlFragment);
    if (privateKids(parent) === null) setPrivateKids(parent, cssNativeArray());
    treePrivateAppend(privateKids(parent), node); invalidatePrivateKids(parent); setPrivateParent(node, parent);
    if (parserTemplateRecord(row,node)) {
      node.__content = constructXmlInstance(DocumentFragment, [templateDocument(owner)], DocumentFragment.prototype);
      cssOriginApply(cssOriginAdd, templateContents, [node.__content]);
      piAppend(parents, node.__content);
    } else piAppend(parents, node);
  }
}
export class DOMParser {
  #brand;
  parseFromString(str, type) {
    if (!(#brand in this)) throw new TypeError('Illegal invocation');
    if (arguments.length < 2) throw new TypeError('Two arguments required');
    str = `${str}`; type = `${type}`;
    const realm = cssOriginApply(realmGet, parserTextRealms, [this]);
    if (type === 'text/html') return parseDocumentInRealm(str, realm);
    if (type !== 'text/xml' && type !== 'application/xml' && type !== 'application/xhtml+xml' && type !== 'image/svg+xml') throw new TypeError('Invalid MIME type');
    return parseXmlDocument(str, type, realm);
  }
}

// XMLSerializer — serializes a node back to markup.
export class XMLSerializer {
  #serializerBrand;
  serializeToString(node) {
    if (!(#serializerBrand in this)) throw new realmTypeError('Illegal invocation');
    if (!cssNativeNodeBrand(node)) throw new realmTypeError('Expected Node');
    if (isRuntimeDocument(node)) return (cssOriginApply(documentBaseMapGet, xmlDeclarations, [node]) || '') + serializeInner(node, true);
    if (isRuntimeFragment(node)) return serializeInner(node, true);
    return serializeOuter(node, true);
  }
}

// minimal inline-style CSSOM (honest: only inline + explicitly set props)
function makeStyle(el) {
  // The inline declaration block, re-parsed whenever the `style` attribute changed:
  // [{ name, value, important, pending }] with shorthands expanded into their longhands
  // (miaskiewicz/turbo-dom#90, css-shorthand.mjs; the V8 binding's lockstep twin). Longhand
  // values are kept as authored (colors canonicalized), with no further validation.
  let source = null, entries = [];
  const parse = () => {
    const text = el.getAttribute('style') || '';
    if (text !== source) {
      source = text;
      entries = [];
      for (const [name, value, important] of declarations(text)) {
        const set = declarationEntries(name, value);
        if (!set) continue;
        for (const entry of set) {
          const index = entries.findIndex((e) => e.name === entry.name);
          if (index >= 0) {
            // A repeated property moves to the end; an !important one keeps out a later normal one.
            if (entries[index].important && !important) continue;
            entries.splice(index, 1);
          }
          entries.push({ ...entry, important });
        }
      }
    }
    return entries;
  };
  const write = () => { source = blockText(entries); el.setAttribute('style', source); };
  const value = (prop) => {
    const name = propertyName(prop);
    const found = parse().find((e) => e.name === name);
    if (found) return found.value;
    return canonical(name) ? shorthandValue(name, entries) : '';
  };
  const priority = (prop) => {
    const name = propertyName(prop);
    const list = longhands(name);
    const all = parse();
    const important = (n) => all.some((e) => e.name === n && e.important);
    return (list ? list.every(important) : important(name)) ? 'important' : '';
  };
  const setProperty = (prop, v, prio) => {
    const text = v === null || v === undefined ? '' : String(v);
    if (!text.trim()) { removeProperty(prop); return; }
    const p = prio === null || prio === undefined ? '' : String(prio).toLowerCase();
    if (p && p !== 'important') return;
    const set = declarationEntries(prop, text);
    if (!set) return;
    applyEntries(parse(), set, p === 'important');
    write();
  };
  // removeProperty: a shorthand removes its longhands and returns '' (Chrome).
  const removeProperty = (prop) => {
    const name = propertyName(prop);
    const all = parse();
    const list = longhands(name);
    if (list) {
      const kept = all.filter((e) => !list.includes(e.name));
      if (kept.length !== all.length) { entries = kept; write(); }
      return '';
    }
    const index = all.findIndex((e) => e.name === name);
    if (index < 0) return '';
    const [removed] = all.splice(index, 1);
    write();
    return removed.value;
  };
  return new Proxy({}, {
    get(_t, key) {
      const m = selectStyleMethod(key, value, priority, setProperty, removeProperty);
      if (m) return m;
      if (key === 'item') return (i) => parse()[i]?.name ?? '';
      if (key === 'length') return parse().length;
      if (key === 'cssText') return blockText(parse());
      if (key === 'cssFloat') return value('float');
      if (key === Symbol.iterator) { const keys = parse().map((e) => e.name); return keys[Symbol.iterator].bind(keys); }
      if (typeof key !== 'string') return undefined;
      return value(kebab(key));
    },
    set(_t, key, v) {
      if (key === 'cssText') { el.setAttribute('style', String(v)); return true; }
      setProperty(key === 'cssFloat' ? 'float' : kebab(key), v, '');
      return true;
    },
    has(_t, key) { return typeof key === 'string'; },
  });
}
function selectStyleMethod(key, value, priority, setProperty, removeProperty) {
  if (key === 'getPropertyValue') return value;
  if (key === 'getPropertyPriority') return priority;
  if (key === 'setProperty') return setProperty;
  if (key === 'removeProperty') return removeProperty;
  return undefined;
}
function applyEntries(all, set, important) {
  for (const entry of set) {
    const index = all.findIndex((e) => e.name === entry.name);
    const next = { ...entry, important };
    if (index >= 0) all[index] = next; else all.push(next);
  }
}
const kebab = (s) => s.replace(/[A-Z]/g, (m) => '-' + m.toLowerCase()).replace(/^webkit-/, '-webkit-');
// A property name as CSSOM keys it: custom properties as authored, others lowercase with
// longhand aliases (`word-wrap` -> `overflow-wrap`) resolved.
function propertyName(name) {
  const text = String(name);
  if (text.startsWith('--')) return text;
  const lower = text.toLowerCase();
  return longhandAlias(lower) ?? lower;
}
// The entries a declaration sets: a shorthand's longhands, or the longhand in Chrome's
// spelling (turbo-dom#97: css-shorthand.mjs longhandValue; a value its grammar rejects is
// dropped, one without a grammar kept — this runtime has no other property grammar); null
// for an invalid value.
function declarationEntries(prop, text) {
  const name = propertyName(prop);
  if (canonical(name)) return expand(name, text);
  if (name.startsWith('--')) return [{ name, value: String(text).trim(), pending: null }];
  const spelled = longhandValue(name, text);
  if (spelled.valid === false) return null;
  let v = spelled.text;
  if (COLOR_PROPS.has(name)) { const c = canonicalizeColor(v, false); if (c) v = c; }
  return [{ name, value: v, pending: null }];
}

// Unknown input types fall back to text, for which selection applies.
const selectionSetHas=Set.prototype.has;
const nonSelectableInputs = new Set([
  'hidden', 'date', 'month', 'week', 'time', 'datetime-local', 'number', 'range',
  'color', 'checkbox', 'radio', 'file', 'submit', 'image', 'reset', 'button', 'email',
]);
function textControlValue(el) {
  return textControlState(el)?.value ?? (isTextareaControl(el) ? formTextareaValue(formControlText(el)) : normalizeControlValue(el, textControlAttribute(el, 'value') ?? ''));
}
function inputControlType(el) { return opaqueInputType(readPrivateElementPlainAttribute(el,'type')); }
function normalizeControlValue(el, value) {
  if (isInputControl(el)) return sanitizeInputValue(el, value === null ? '' : formValueString(value));
  if (isTextareaControl(el)) return formTextareaValue(formValueString(value === null ? '' : value));
  return formValueString(value);
}
function sanitizeInputValue(el,value) {
  // DOM-DEVIATION:range-value-serialization: preserve valid spelling in strict mode.
  const standard=inputControlType(el)==='range'&&documentUsesStandard(privateOwner(el),'range-value-serialization');
  return sanitizeControlValue(el,value,textControlAttribute,standard);
}
function supportsTextSelection(el) {
  return isTextareaControl(el) || (isInputControl(el) && !cssOriginApply(selectionSetHas,nonSelectableInputs,[inputControlType(el)]));
}
function inputAttributeNeedsSanitize(el,name) { return name === 'type' || (name === 'min' || name === 'max' || name === 'step') && inputControlType(el) === 'range'; }
function resetInputAttributeValue(el,name) {
  if (inputAttributeNeedsSanitize(el,name)) {
    const state=ensureTextControlState(el);
    const previous=state.value ?? textControlAttribute(el,'value') ?? '';
    state.value=sanitizeInputValue(el,previous);
  } else if (name === 'value') {
    const state=textControlState(el);
    if (state && !state.dirty) state.value=normalizeControlValue(el,textControlAttribute(el,'value')??'');
  }
}
function resetNewlySelectable(el, name, oldValue, namespace=null) {
  if (namespace !== null || !isInputControl(el)) return;
  resetInputAttributeValue(el,name);
  if (name === 'type' && oldValue !== null && cssOriginApply(selectionSetHas,nonSelectableInputs,[asciiLowerAttributeName(oldValue)]) && supportsTextSelection(el)) {
    const state = ensureTextControlState(el);
    state.start = state.end = 0;
    state.direction = 'none';
  }
}
function requireTextSelection(el) {
  if (!supportsTextSelection(el)) throw domError('InvalidStateError', 'Selection does not apply to this control.');
}
function writeTextSelection(el, start, end, direction) {
  // Operate on UTF-16 positions, after unsigned-long Web IDL conversion.
  const state = ensureTextControlState(el);
  state.end = Math.min(end >>> 0, textControlValue(el).length);
  state.start = Math.min(start >>> 0, state.end);
  state.direction = direction === 'forward' || direction === 'backward' ? direction : 'none';
  setTimeout(() => el.dispatchEvent(new Event('select', { bubbles: true })), 0);
}
function setReplacementSelection(el, mode, oldStart, oldEnd, start, end, replacementEnd) {
    if (mode === 'select') writeTextSelection(el, start, replacementEnd);
    else if (mode === 'start') writeTextSelection(el, start, start);
    else if (mode === 'end') writeTextSelection(el, replacementEnd, replacementEnd);
    else writeTextSelection(el,
      preserveSelectionPoint(oldStart, start, end, replacementEnd, start),
      preserveSelectionPoint(oldEnd, start, end, replacementEnd, replacementEnd));
}
function preserveSelectionPoint(point, start, end, replacementEnd, inside) {
  if (point > end) return point + replacementEnd - end;
  return point > start ? inside : point;
}

// element.dataset — camelCase <-> data-* attribute mapping.
const dataAttr = (key) => 'data-' + key.replace(/[A-Z]/g, (m) => '-' + m.toLowerCase());
const dataKey = (attr) => attr.slice(5).replace(/-([a-z])/g, (_, c) => c.toUpperCase());
function makeDataset(el) {
  return new Proxy({}, {
    get(_t, k) { if (typeof k !== 'string') return undefined; const v = el.getAttribute(dataAttr(k)); return v === null ? undefined : v; },
    set(_t, k, v) { el.setAttribute(dataAttr(k), String(v)); return true; },
    deleteProperty(_t, k) { el.removeAttribute(dataAttr(k)); return true; },
    has(_t, k) { return el.hasAttribute(dataAttr(k)); },
    ownKeys() { return el.getAttributeNames().filter((n) => n.startsWith('data-')).map(dataKey); },
    getOwnPropertyDescriptor(_t, k) {
      const n = dataAttr(k);
      if (el.hasAttribute(n)) return { configurable: true, enumerable: true, value: el.getAttribute(n) };
      return undefined;
    },
  });
}

// adoptNode/importNode helper: a buffer-backed node carries __idx/__attrIdx into
// the SoA buffer of its ORIGINAL document. Re-homing it to another document would
// leave those indices reading through the NEW document's buffer (wrong/garbage, or
// corruption). Materialize attrs + children off the current buffer FIRST, then sever
// the buffer linkage, then switch ownerDocument — depth-first so each level reads its
// own (old) buffer before being re-homed.
// Materialize an element's lazy attrs off the OLD buffer before we sever the buffer link,
// and freeze the parser's `is` value on HTML elements (it outlives the buffer link).
function materializeElementAttrs(node) {
  if (privateAttributeRows(node) === undefined && privateAttributeIndex(node) >= 0) setPrivateAttributeRows(node, buildElementAttributes(node));
  if (privateAttributeIndex(node) >= 0 && node.__ns === '') freezeParsedIs(node);
  setPrivateAttributeIndex(node, -1);
}
function documentBaseShadowOwnerChanged(node, doc) {
  if (cssOriginApply(documentBaseMapGet, documentBaseShadowRoots, [node])) cssOriginApply(cssOriginAdd, documentBaseShadowDocuments, [doc]);
}
function rehomeAttributeOwners(node, doc) {
  if (!cssNativeElementBrand(node)) { rehomeProcessingInstruction(node, doc); return; }
  if (privateAttributeRows(node) === undefined) return;
  for (let i=0; i<privateAttributeRows(node).length; i++) {
    const source = privateAttributeRows(node)[i];
    const attr = cssOriginApply(controlStateGet, attributeSnapshotCache, [source]);
    if (attr) setPrivateOwner(attr, doc);
  }
}
function adoptTemplateContents(node, doc) {
  if (!cssOriginApply(cssOriginHas,templateElements,[node])) return;
  const content=namespaceOwnData(node,'__content');
  if (isRuntimeFragment(content)) adoptInto(content,xmlTemplateDocument(doc));
}
function adoptInto(node, doc) {
  const old = privateOwner(node);
  if (old === doc) return;
  // a document and its inert template document share one buffer: keep the lazy links
  if (privateBuffer(old) !== null && privateBuffer(old) === privateBuffer(doc)) { rehome(node, doc); return; }
  transferMutationTarget(node, old, doc);
  if (privateIndex(node) >= 0) privateCacheWrite(old, privateIndex(node), undefined); // the old document no longer holds it
  if (cssNativeElementBrand(node)) materializeElementAttrs(node);
  const kids = internalChildren(node); // inflate off the OLD buffer
  setPrivateIndex(node, -1);
  setPrivateOwner(node, doc);
  rehomeAttributeOwners(node, doc);
  rehomeCollectionElement(node, doc);
  documentBaseShadowOwnerChanged(node, doc);
  for (let i = 0; i < kids.length; i++) adoptInto(kids[i], doc);
  const shadow = cssOriginApply(documentBaseMapGet, documentBaseShadowRoots, [node]);
  if (shadow) adoptInto(shadow, doc); // shadow-including descendants
  adoptTemplateContents(node,doc);
}
// Same buffer: switch the owner of the inflated nodes; the rest inflate in `doc` later
// (a node's children only exist once its __kids is built, so none is left behind).
function rehome(node, doc) {
  transferMutationTarget(node, privateOwner(node), doc);
  setPrivateOwner(node, doc);
  rehomeAttributeOwners(node, doc);
  rehomeCollectionElement(node, doc);
  documentBaseShadowOwnerChanged(node, doc);
  const kids = privateKids(node);
  if (kids) for (let i = 0; i < kids.length; i++) rehome(kids[i], doc);
  const shadow = cssOriginApply(documentBaseMapGet, documentBaseShadowRoots, [node]);
  if (shadow) rehome(shadow, doc);
  adoptTemplateContents(node,doc);
}

// DOM "adopt" (after the node left its old parent): re-home the subtree, bump the old
// document's version (its caches must not keep reporting the node), and run the custom
// element adoption hooks when either document has them armed. A custom element adopted
// into a document without a registry arms that document's hooks (`__ceRegistry = null`:
// no definitions, but its custom elements still get connected / disconnected callbacks).
function adopt(node, doc) {
  const old = privateOwner(node);
  adoptInto(node, doc);
  setPrivateVersion(old, ++VERSION);
  touchCssState(old);
  touchCssState(doc);
  if (documentCustomRegistry(old) !== undefined || documentCustomRegistry(doc) !== undefined) {
    if (documentCustomRegistry(doc) === undefined) setDocumentCustomRegistry(doc, null);
    adoptedNode(node, old, doc);
  }
}

// --- MutationObserver, wired to the mutation methods above via notifyMutation ---
const EMPTY_NODES = []; // shared read-only addedNodes/removedNodes for empty records

// Mutation notification — takes primitives (a single added/removed node, etc) so
// the common case (no MutationObservers — most test files) allocates NOTHING: it
// only bumps __version and returns. The MutationRecord object + its node arrays
// are built solely when an observer is actually registered.
function notifyMutationObservers(doc,target,type,added,removed,nextSibling,attributeName,oldValue,previousSibling,attributeNamespace) {
  const mo = mutationDocumentState(doc);
  if (mo && mo.count !== 0) {
    if (type === 'childList' && removed) registerTransientObservers(doc, target, removed);
    queueRecords(doc, target, type, added, removed, nextSibling, attributeName, oldValue, previousSibling, attributeNamespace);
  }
}
function noteDocumentMutation(doc,target,type,attributeName,added,removed,attributeNamespace) {
  const tracked = cssTrackingEnabled(doc), previousVersion = tracked ? privateVersion(doc) : undefined;
  setPrivateVersion(doc, ++VERSION);
  updateDocumentBase(target, type, attributeName, added, removed, attributeNamespace);
  if (tracked) noteCssMutation(doc, target, previousVersion);
}
function notifyCustomAttribute(doc,target,type,attributeName,oldValue,attributeNamespace) {
  if (type === 'attributes' && documentCustomRegistry(doc) !== undefined) attributeChanged(target, attributeName, oldValue, attributeNamespace);
}
function notifyExecutionAttribute(doc,target,type,name,namespace) {
  if(type==='attributes'&&namespace===null&&name?.startsWith('on'))documentExecutionAttribute(doc,target,name,namespace);
}
function notifyMutation(target, type, added, removed, nextSibling, attributeName, oldValue, previousSibling = null, attributeNamespace = null, ownerOverride = null) {
  if(type==='attributes' && cssNativeElementBrand(target)) clearPrivateAttributeSnapshot(target);
  selectMutation(target, type, added, removed, attributeName, attributeNamespace);
  const doc = ownerOverride ?? privateOwner(target);
  if (!doc) return;
  // bump the DOM version on every structural/attribute mutation — invalidates
  // the document's getElementsBy* caches. Unconditional (independent of observers).
  syncOpaqueControls(type,removed);
  noteDocumentMutation(doc,target,type,attributeName,added,removed,attributeNamespace);
  notifyMutationObservers(doc,target,type,added,removed,nextSibling,attributeName,oldValue,previousSibling,attributeNamespace);
  // attributeChangedCallback: queued after the mutation record, like Chrome
  notifyCustomAttribute(doc,target,type,attributeName,oldValue,attributeNamespace);
  resizeCanvasAttribute(target,attributeName,attributeNamespace);
  notifyExecutionAttribute(doc,target,type,attributeName,attributeNamespace);
}
function updateDocumentBase(target, type, attributeName, added, removed, namespace=null) {
  if (type === 'childList') documentBaseTreeChanged(target, added, removed);
  else if (type === 'attributes') documentBaseAttributeChanged(target, attributeName, namespace);
}
// One node, or the node list of a batched change (insertBatch, innerHTML, textContent).
function recordNodes(nodes) {
  return Array.isArray(nodes) ? nodes : nodes ? [nodes] : EMPTY_NODES;
}
function recordOldValue(options, type, oldValue) {
  const wanted = (type === 'attributes' && options.attributeOldValue) ||
                 (type === 'characterData' && options.characterDataOldValue);
  return wanted ? (oldValue ?? null) : null;
}
// Registration indexes keep subtree removal and delivery proportional to the
// affected ancestor chain and observer, not every prior detached subtree.
const MutationSet = Set, MutationWeakMap = WeakMap, MutationWeakSet = WeakSet;
const moCreate = Object.create;
const moSetAdd = Set.prototype.add, moSetDelete = Set.prototype.delete;
const moSetForEach = Set.prototype.forEach, moSetClear = Set.prototype.clear;
const moWeakGet = WeakMap.prototype.get, moWeakSet = WeakMap.prototype.set;
const moWeakSetAdd = WeakSet.prototype.add, moWeakSetHas = WeakSet.prototype.has, moWeakSetDelete = WeakSet.prototype.delete;
const moSort = Array.prototype.sort, moIncludes = Array.prototype.includes, moArrayFrom = Array.from, moArray = Array, moIterator = Symbol.iterator;
const moResolved = Promise.resolve(), moThen = Promise.prototype.then;
const moQueue = typeof queueMicrotask === 'function' ? queueMicrotask : callback => cssOriginApply(moThen, moResolved, [callback]);
const moStates = new MutationWeakMap(), moDocuments = new MutationWeakMap();
const setAdd = (set, value) => cssOriginApply(moSetAdd, set, [value]);
const setDelete = (set, value) => cssOriginApply(moSetDelete, set, [value]);
const setEach = (set, callback) => cssOriginApply(moSetForEach, set, [callback]);
const weakGet = (map, key) => cssOriginApply(moWeakGet, map, [key]);
const weakSet = (map, key, value) => cssOriginApply(moWeakSet, map, [key, value]);
const observerState = observer => weakGet(moStates, observer);
function mutationDocumentState(doc, create = false) {
  let state = weakGet(moDocuments, doc);
  if (!state && create) {
    state = {registrations: new MutationSet(), targets: new MutationWeakMap(), count: 0};
    weakSet(moDocuments, doc, state);
  }
  return state;
}
function addMutationRegistration(doc, reg) {
  const docState = mutationDocumentState(doc, true);
  let entries = weakGet(docState.targets, reg.target);
  if (!entries) { entries = new MutationSet(); weakSet(docState.targets, reg.target, entries); }
  setAdd(entries, reg); setAdd(docState.registrations, reg); docState.count++;
  reg.document = doc;
  const state = observerState(reg.obs);
  setAdd(state.registrations, reg);
  if (reg.source) setAdd(state.transients, reg);
}
function removeMutationRegistration(reg, moving = false) {
  const docState = mutationDocumentState(reg.document), state = observerState(reg.obs);
  setDelete(weakGet(docState.targets, reg.target), reg);
  if (setDelete(docState.registrations, reg)) docState.count--;
  setDelete(state.registrations, reg);
  if (reg.source) {
    setDelete(state.transients, reg);
    if (!moving && reg.source.transientTargets)
      cssOriginApply(moWeakSetDelete, reg.source.transientTargets, [reg.target]);
  }
}
function registerTransientObservers(doc, target, removed) {
  const nodes = recordNodes(removed);
  if (!nodes.length) return;
  for (let ancestor = target; ancestor; ancestor = privateParent(ancestor)) {
    const entries = weakGet(mutationDocumentState(doc).targets, ancestor);
    if (!entries) continue;
    setEach(entries, reg => {
      if (!reg.options.subtree) return;
      const source = reg.source || reg;
      if (!source.transientTargets) source.transientTargets = new MutationWeakSet();
      for (let i = 0; i < nodes.length; i++) {
        const node = nodes[i];
        if (!cssOriginApply(moWeakSetHas, source.transientTargets, [node])) {
          cssOriginApply(moWeakSetAdd, source.transientTargets, [node]);
          addMutationRegistration(doc, {__proto__:null, obs:reg.obs, target:node, options:reg.options, source, transientTargets:null, document:null});
        }
      }
      scheduleMutationObserver(reg.obs);
    });
  }
}
function transferMutationTarget(node, oldDoc, newDoc) {
  if (!oldDoc || oldDoc === newDoc) return;
  const state = mutationDocumentState(oldDoc);
  if (!state || !state.count) return;
  const entries = weakGet(state.targets, node);
  if (!entries) return;
  const moved = moCreate(null); moved.length = 0;
  setEach(entries, reg => { moved[moved.length++] = reg; });
  for (let i = 0; i < moved.length; i++) {
    removeMutationRegistration(moved[i], true);
    addMutationRegistration(newDoc, moved[i]);
  }
}
function mutationAttributeExcluded(options,type,attributeName,attributeNamespace) { return type === 'attributes' && (!options.attributes || (options.attributeFilter && (attributeNamespace !== null || !cssOriginApply(moIncludes, options.attributeFilter, [attributeName])))); }
function mutationRegistrationMatches(options,ancestor,target,type,attributeName,attributeNamespace) {
      if (ancestor !== target && !options.subtree) return false;
      if (type === 'childList' && !options.childList) return false;
      if (mutationAttributeExcluded(options,type,attributeName,attributeNamespace)) return false;
      if (type === 'characterData' && !options.characterData) return false;
  return true;
}
function queueRecords(doc, target, type, added, removed, nextSibling, attributeName, oldValue, previousSibling, attributeNamespace) {
  const byObserver = new MutationWeakMap(), interested = moCreate(null);
  interested.length = 0;
  for (let ancestor = target; ancestor; ancestor = privateParent(ancestor)) {
    const entries = weakGet(mutationDocumentState(doc).targets, ancestor);
    if (!entries) continue;
    setEach(entries, reg => {
      const options = reg.options;
      if (!mutationRegistrationMatches(options,ancestor,target,type,attributeName,attributeNamespace)) return;
      const value = recordOldValue(options, type, oldValue);
      let entry = weakGet(byObserver, reg.obs);
      if (!entry) {
        entry = {observer: reg.obs, oldValue: value};
        weakSet(byObserver, reg.obs, entry);
        interested[interested.length++] = entry;
      } else if (entry.oldValue === null && value !== null) entry.oldValue = value;
    });
  }
  if (!interested.length) return;
  const addedNodes = recordNodes(added), removedNodes = recordNodes(removed);
  for (let i = 0; i < interested.length; i++) {
    const {observer, oldValue: value} = interested[i];
    enqueueMutationRecord(observer, mutationRecord({
      type, target, addedNodes, removedNodes,
      previousSibling: previousSibling || null, nextSibling: nextSibling || null,
      attributeName: attributeName || null, attributeNamespace, oldValue: value,
    }));
    scheduleMutationObserver(observer);
  }
}
let nextMutationObserverId = 0;
let mutationMicrotaskQueued = false;
const pendingMutationObservers = new MutationSet();
function scheduleMutationObserver(obs) {
  setAdd(pendingMutationObservers, obs);
  if (mutationMicrotaskQueued) return;
  mutationMicrotaskQueued = true;
  moQueue(() => {
    mutationMicrotaskQueued = false;
    const notify = moCreate(null); notify.length = 0;
    setEach(pendingMutationObservers, observer => { notify[notify.length++] = observer; });
    cssOriginApply(moSort, notify, [(a, b) => observerState(a).id - observerState(b).id]);
    cssOriginApply(moSetClear, pendingMutationObservers, []);
    for (let i = 0; i < notify.length; i++) {
      const observer = notify[i], state = observerState(observer);
      setEach(state.transients, reg => removeMutationRegistration(reg));
      const records = takeMutationRecords(observer);
      if (records.length) { try { cssOriginApply(state.callback, observer, [records, observer]); } catch (e) { /* report separately from the mutator */ } }
    }
  });
}

function registerMutationObserver(document, obs, target, options) {
  const state = mutationDocumentState(document), entries = state && weakGet(state.targets, target);
  let previous;
  if (entries) setEach(entries, reg => { if (reg.obs === obs && !reg.source) previous = reg; });
  if (previous) {
    setEach(observerState(obs).transients, reg => { if (reg.source === previous) removeMutationRegistration(reg); });
    previous.transientTargets = null;
    previous.options = options;
  } else addMutationRegistration(document, {__proto__:null, obs, target, options, source:null, transientTargets:null, document:null});
}
function enqueueMutationRecord(observer, record) {
  const state = observerState(observer);
  if (!state) throw new TypeError('Illegal invocation');
  treePrivateAppend(state.records, record);
}
function takeMutationRecords(observer) {
  const state = observerState(observer);
  if (!state) throw new TypeError('Illegal invocation');
  const records = cssNativeArray(state.records); state.records = treePrivateArray();
  return records;
}
function validateMutationOptions(opts,filter) {
    if ((!opts.childList && !opts.attributes && !opts.characterData) ||
        (!opts.attributes && (opts.attributeOldValue || filter !== null)) ||
        (!opts.characterData && opts.characterDataOldValue)) throw new TypeError('Invalid MutationObserver options');
}
function mutationAttributeFilter(filterValue) {
    let filter = null;
    if (filterValue !== undefined) {
      if (filterValue === null) throw new TypeError('attributeFilter must be iterable');
      const iterator = filterValue[moIterator];
      if (typeof iterator !== 'function') throw new TypeError('attributeFilter must be iterable');
      const iterable = {[moIterator]() { return cssOriginApply(iterator, filterValue, []); }};
      filter = cssOriginApply(moArrayFrom, moArray, [iterable, value => `${value}`]);
    }
  return filter;
}
const mutationRecordStates = new WeakMap();
function mutationRecordField(record, name) {
  const state = weakGet(mutationRecordStates, record);
  if (!state) throw new TypeError('Illegal invocation');
  return state[name];
}
function mutationRecord(record) {
  const result = moCreate(MutationRecord.prototype);
  weakSet(mutationRecordStates, result, {...record, addedNodes:staticNodeList(record.addedNodes), removedNodes:staticNodeList(record.removedNodes)});
  return result;
}
export class MutationRecord {
  constructor() { throw new TypeError('Illegal constructor'); }
  get type() { return mutationRecordField(this, 'type'); }
  get target() { return mutationRecordField(this, 'target'); }
  get addedNodes() { return mutationRecordField(this, 'addedNodes'); }
  get removedNodes() { return mutationRecordField(this, 'removedNodes'); }
  get previousSibling() { return mutationRecordField(this, 'previousSibling'); }
  get nextSibling() { return mutationRecordField(this, 'nextSibling'); }
  get attributeName() { return mutationRecordField(this, 'attributeName'); }
  get attributeNamespace() { return mutationRecordField(this, 'attributeNamespace'); }
  get oldValue() { return mutationRecordField(this, 'oldValue'); }
}
Object.defineProperty(MutationRecord.prototype, Symbol.toStringTag, {value:'MutationRecord',configurable:true});
for (const name of ['type','target','addedNodes','removedNodes','previousSibling','nextSibling','attributeName','attributeNamespace','oldValue']) {
  const descriptor = Object.getOwnPropertyDescriptor(MutationRecord.prototype, name);
  Object.defineProperty(MutationRecord.prototype, name, {...descriptor,enumerable:true});
}
export class MutationObserver {
  constructor(callback) {
    if (typeof callback !== 'function') throw new TypeError('MutationObserver callback must be callable');
    weakSet(moStates, this, {id: nextMutationObserverId++, registrations: new MutationSet(), transients: new MutationSet(), records:treePrivateArray(), callback});
  }
  observe(target, options = {}) {
    if (!observerState(this)) throw new TypeError('Illegal invocation');
    if (!cssNativeNodeBrand(target)) throw new TypeError('Expected Node');
    const filter = mutationAttributeFilter(options.attributeFilter);
    const attributeOldValue = options.attributeOldValue, attributes = options.attributes;
    const characterData = options.characterData, characterDataOldValue = options.characterDataOldValue;
    const childList = options.childList, subtree = options.subtree;
    const opts = {
      childList: !!childList,
      attributes: attributes === undefined ? filter !== null || attributeOldValue !== undefined : !!attributes,
      characterData: characterData === undefined ? characterDataOldValue !== undefined : !!characterData,
      subtree: !!subtree,
      attributeOldValue: !!attributeOldValue,
      characterDataOldValue: !!characterDataOldValue,
      attributeFilter: filter,
    };
    validateMutationOptions(opts,filter);
    registerMutationObserver(privateOwner(target) || target, this, target, opts);
  }
  disconnect() {
    const state = observerState(this);
    setEach(state.registrations, reg => removeMutationRegistration(reg));
    state.records = treePrivateArray();
  }
  takeRecords() { return takeMutationRecords(this); }
  __enqueue(rec) { enqueueMutationRecord(this, rec); }
}

// ----------------------------------------------------------- Document ----
let documentParentElements;
export class Document extends Node {
  __active; defaultView; __mo; __moPending; __ceRegistry;
  #parentElements;
  #parentCollection;
  #compatMode = 'CSS1Compat';
  #htmlDocument = false;
  #contentType = 'application/xml';
  #xmlInterface = false;
  #implementation;
  #cssTracked = 0;
  #treeVersion = undefined;
  #treeBuffer = null;
  #treeInert = undefined;
  #treeCache = treePrivateArray();
  #treeCacheSnapshot = null;
  #cacheSnapshot() {
    if (this.#treeCacheSnapshot === null) this.#treeCacheSnapshot = treeFreeze(cssNativeArray(this.#treeCache));
    return this.#treeCacheSnapshot;
  }
  get __version() { return this.#treeVersion; }
  get __buf() { return this.#treeBuffer; }
  get __inert() { return this.#treeInert; }
  get __cache() { return this.#cacheSnapshot(); }
  static {
    privateVersion = document => document.#treeVersion;
    setPrivateVersion = (document, value) => { document.#treeVersion = value; };
    treeVersionDescriptor = cssOriginDescriptor(this.prototype, '__version');
    privateTemplateDocument = document => document.#templateDocument();
    privateInert = document => document.#treeInert;
    setPrivateInert = (document, value) => { document.#treeInert = value; };
    treeInertDescriptor = cssOriginDescriptor(this.prototype, '__inert');
    privateBuffer = document => document.#treeBuffer;
    setPrivateBuffer = (document, buffer) => { document.#treeBuffer = buffer; };
    treeBufferDescriptor = cssOriginDescriptor(this.prototype, '__buf');
    privateCacheWrite = (document, index, value) => { document.#treeCache[index] = value; document.#treeCacheSnapshot = null; };
    privateCacheSnapshot = document => document.#cacheSnapshot();
    privateCacheEntry = (document, index) => cssOriginDescriptor(document.#treeCache, index);
    treeCacheDescriptor = cssOriginDescriptor(this.prototype, '__cache');
    privateNodeAt = (document, index, type) => document.#nodeAt(index, type);
    runtimeXmlBrand = document => isRuntimeDocument(document) && document.#xmlInterface;
    setXmlDocument = (document, contentType) => { document.#xmlInterface = true; document.#contentType = contentType; };
    setLegacyXmlStandaloneContentType = (document, standalone) => { if(document.#htmlDocument) document.#contentType=standalone ? 'text/xml' : 'text/html'; };
    documentParentElements = document => {
      let cache = document.#parentElements;
      if (cache && cache.version === VERSION) return cache.elements;
      const version = VERSION, children = cssOriginApply(labelChildren, document, []), elements = cssNativeArray();
      for (let i = 0; i < children.length; i++) if (cssNativeElementBrand(children[i])) elements[elements.length] = children[i];
      document.#parentElements = {__proto__: null, version, elements};
      return elements;
    };
    isRuntimeDocument = (document) => typeof document === 'object' && document !== null && #htmlDocument in document;
    isHtmlDocument = (document) => isRuntimeDocument(document) && document.#htmlDocument;
    isQuirksDocument = (document) => document.#compatMode === 'BackCompat';
    createHtmlPiInertDocument = (buffer, mode, owner) => {
      const inert = copyDocumentConformance(owner,constructXmlInstance(Document, [], Document.prototype));
      assignDocumentTextRealm(inert,textDocumentRealm(owner));
      setPrivateBuffer(inert,buffer); inert.#compatMode=mode; inert.#htmlDocument=true; assignDocumentTextRealm(inert,textDocumentRealm(owner)); setPrivateInert(inert,true);
      setPrivateVersion(inert,++VERSION);
      return inert;
    };
    xmlTemplateDocument = document => {
      const inert = privateInert(document);
      if (inert === true) return document;
      if (inert !== undefined) return inert;
      const doc = copyDocumentConformance(document,constructXmlInstance(Document, [], Document.prototype));
      assignDocumentTextRealm(doc,textDocumentRealm(document));
      setPrivateBuffer(doc, privateBuffer(document));
      doc.#compatMode = document.#compatMode;
      doc.#htmlDocument = document.#htmlDocument;
      assignDocumentTextRealm(doc,textDocumentRealm(document));
      setPrivateInert(doc, true);
      setPrivateVersion(doc, ++VERSION);
      setPrivateInert(document, doc); return doc;
    };
    cssTrackingEnabled = (document) => typeof document === 'object' && document !== null && #cssTracked in document && (document.#cssTracked & 1) !== 0;
    cssFocusStatus = (document) => {
      if (typeof document !== 'object' || document === null || !(#cssTracked in document)) return undefined;
      return (document.#cssTracked & 2) !== 0;
    };
    cssMarkFocus = (document, focused) => {
      const previous = (document.#cssTracked & 2) !== 0;
      document.#cssTracked = (document.#cssTracked & 1) | (focused ? 2 : 0);
      return previous !== !!focused;
    };
    installCssTrackingArm((document) => { document.#cssTracked |= 1; }, cssFocusStatus, readNativeCssParent, readNativeCssOwner, readNativeCssKids, readNativeCssIndex, readNativeCssCacheEntry, readNativeCssVersion, node=>isRuntimeShadowRoot(node)?privateShadowHost(node):null);
  }
  constructor() {
    super(null);
    cssOriginApply(cssOriginAdd, labelDocumentRoots, [this]);
    setPrivateOwner(this, this);
    this.__active = null;         // activeElement
    this.defaultView = null;      // set by environment (window)
    this.__mo = null;             // registered MutationObservers (lazy — most files never observe())
    this.__moPending = null;      // observers with queued records awaiting microtask
    cssOriginDefine(this, "__ceRegistry", {__proto__:null, value:undefined, writable:true, enumerable:true, configurable:true});
  }
  // HTML "appropriate template contents owner document": one inert document per document
  // (itself for an inert one) — no browsing context and no registry, so template contents
  // and their clones never upgrade; it shares the buffer, so buffer-backed contents inflate
  // lazily from it and move to and from the document without being materialized.
  __templateDocument() { return this.#templateDocument(); }
  #templateDocument() {
    const inert = this.#treeInert;
    if (inert === true) return this;
    if (inert !== undefined) return inert;
    const doc = copyDocumentConformance(this,new Document());
    assignDocumentTextRealm(doc,textDocumentRealm(this));
    setPrivateBuffer(doc, privateBuffer(this));
    doc.#compatMode = this.#compatMode;
    doc.#htmlDocument = this.#htmlDocument;
    assignDocumentTextRealm(doc,textDocumentRealm(this));
    setPrivateInert(doc, true);
    setPrivateVersion(doc, ++VERSION);
    return (this.#treeInert = doc);
  }
  replaceChildren(...nodes) { if (!isRuntimeDocument(this)) throw new TypeError('Illegal invocation'); return cssOriginApply(replaceChildrenCore, this, nodes); }
  moveBefore(node, child) { if (!isRuntimeDocument(this)) throw new TypeError('Illegal invocation'); if (arguments.length < 2) throw new TypeError('Two arguments required'); parentMoveBefore(this, node, child); }
  append(...nodes) { if (!isRuntimeDocument(this)) throw new TypeError('Illegal invocation'); parentAppend(this, nodes); }
  prepend(...nodes) { if (!isRuntimeDocument(this)) throw new TypeError('Illegal invocation'); parentPrepend(this, nodes); }
  get nodeType() { return DOCUMENT_NODE; }
  get nodeName() { return '#document'; }
  // a document clone is a new document; its children are cloned into it
  __clone(_doc, deep) {
    const copy = this.#xmlInterface ? new XMLDocument(xmlDocumentToken, this.#contentType) : new Document();
    copyDocumentConformance(this,copy);
    assignDocumentTextRealm(copy,textDocumentRealm(this));
    copy.#contentType = this.#contentType;
    copy.#compatMode = this.#compatMode;
    copy.#htmlDocument = this.#htmlDocument;
    assignDocumentTextRealm(copy,textDocumentRealm(this));
    // DOM-DEVIATION:xml-document-clone-base: Chrome drops the shallow XML base override.
    if (!this.#htmlDocument && documentUsesStandard(this, 'xml-document-clone-base')) cloneXmlDocumentBase(this, copy);
    if (deep) setPrivateKids(copy, cssNativeArray(cloneKids(this, copy, copy,undefined)));
    refreshDocumentBase(copy);
    return copy;
  }

  // ---- MutationObserver registry ----
  // nodeAt: one handle per buffer index, memoized → preserves === identity.
  // `nt` (nodeType) may be passed by callers that already read it (__children),
  // avoiding a second buffer read; other callers leave it undefined.
  __nodeAt(idx, nt) { return this.#nodeAt(idx, nt); }
  #nodeAt(idx, nt) {
    if (idx < 0) return null;
    const cached = this.#treeCache[idx];
    if (cached !== undefined) return cached;
    const node = inflateBufferNode(this, idx, nt);
    this.#treeCache[idx] = node; this.#treeCacheSnapshot = null;
    return node;
  }

  // Inflate an OWNED subtree from a nested parse tree (used by innerHTML= ).
  __inflateNested(raw) {
    let node;
    switch (raw.nodeType) {
      case ELEMENT_NODE: node = inflateNestedElement(this, raw); break;
      case TEXT_NODE: node = new Text(this, raw.value); break;
      case COMMENT_NODE: node = new Comment(this, raw.value); break;
      case DOCUMENT_TYPE_NODE: node = new DocumentType(this, raw.name, raw.publicId, raw.systemId); break;
      case DOCUMENT_FRAGMENT_NODE: node = new DocumentFragment(this); break;
      default: node = new Comment(this, ''); break;
    }
    if (raw.nodeType !== TEXT_NODE && raw.nodeType !== COMMENT_NODE && raw.nodeType !== DOCUMENT_TYPE_NODE) setPrivateKids(node, cssNativeArray(inflateNestedKids(this, raw, node)));
    return node;
  }

  // Layer 5: (re)point at the SoA buffer; children inflate lazily. Arena reset.
  __load(soa, exact, token) {
    const piDocument = token === htmlPiDocumentLoadToken ? exact : null;
    this.#htmlDocument = true;
    this.#contentType = 'text/html';
    const htmlRealm=textDocumentRealm(this);
    if(htmlRealm)assignDocumentTextRealm(this,htmlRealm);else realmSetPrototype(this,HTMLDocument.prototype);
    this.#treeBuffer = piDocument ? piDocument.buffer : new Buffer(soa);
    // Older injected parser bindings have no metadata and retain their prior default.
    this.#compatMode = piDocument ? piDocument.mode : parsedCompatibilityMode(this.#treeBuffer.soa);
    setPrivateIndex(this, 0);          // node 0 is the document
    setPrivateKids(this, piDocument ? piDocument.children : null);
    this.#treeCache = treePrivateArray(); this.#treeCacheSnapshot = null;
    this.__active = null;
    this.#cssTracked &= 1;
    const mutationState = mutationDocumentState(this);
    if (mutationState) setEach(mutationState.registrations, reg => removeMutationRegistration(reg));
    this.__mo = [];          // retained for compatibility with the lazy runtime marker
    this.__moPending = null;
    setPrivateVersion(this, ++VERSION); // invalidate getElementsBy* caches
    this.__tagCache = null;
    this.__classCache = null;
    setDocumentCustomRegistry(this, undefined); // the window globals reset with the document
    this.#treeInert = piDocument ? piDocument.inert : undefined;
    touchCssState(this);
    if (piDocument) refreshDocumentBase(this); else initializeDocumentBase(this);
  }

  get documentElement() { return internalChildren(this).find((n) => n.nodeType === ELEMENT_NODE) ?? null; }
  get doctype() { return internalChildren(this).find((n) => n.nodeType === DOCUMENT_TYPE_NODE) ?? null; }
  get head() { const root = this.documentElement; return root ? internalChildren(root).find((n) => n.nodeType === ELEMENT_NODE && n.namespaceURI === HTML_NS && n.localName === 'head') ?? null : null; }
  get body() { const root = this.documentElement; return root && root.namespaceURI === HTML_NS && root.localName === 'html' ? internalChildren(root).find((n) => n.nodeType === ELEMENT_NODE && n.namespaceURI === HTML_NS && (n.localName === 'body' || n.localName === 'frameset')) ?? null : null; }
  get activeElement() { return focusedInRoot(this.__active, this) || this.body || null; }
  __setActive(el, focused = true) {
    const tracked = (this.#cssTracked & 1) !== 0;
    const previous = tracked ? cssNodeDescriptor(this, '__active') : undefined;
    this.__active = el;
    const changedFocus = cssMarkFocus(this, focused);
    if (tracked && (previous?.value !== el || changedFocus)) noteCssStateChange(this);
  }

  // Live StyleSheetList. emotion iterates this to find its own <style>'s sheet by
  // ownerNode. Touching `.sheet` here lazily creates a CSSStyleSheet per <style>
  // (test-time only — never on parse/query paths).
  get styleSheets() {
    const styles = this.getElementsByTagName('style');
    const sheets = [];
    for (let i = 0; i < styles.length; i++) sheets.push(styles[i].sheet);
    return styleSheetList(sheets);
  }

  // ---- factories (owned nodes, no buffer) ----
  createElement(tag, options = undefined) { if (arguments.length < 1) throw new TypeError('Required arguments missing');
    const raw = String(tag);
    if (!validLocalName(raw)) throw invalidName(raw);
    if (!this.#htmlDocument) return newElement(this, raw, nsShort(this.#contentType === 'application/xhtml+xml' ? HTML_NS : null));
    const flags = cachedAttributeNameFlags(raw);
    const name = flags === 1 ? raw : asciiLowerAttributeName(raw);
    if (documentCustomRegistry(this) === undefined && options === undefined) return newElement(this, name, '');
    return createCustomElement(this, name, isOption(options), true);
  }
  // DOM "create an element NS": validate and extract the qualified name (Chrome 156 keeps
  // the local name up to a second colon: 'a:b:c' -> prefix 'a', local name 'b'), then an
  // element in that namespace — HTML (custom elements), SVG, MathML, or any other / null
  // namespace (a plain, case-preserving Element).
  createElementNS(namespace, qualifiedName, options = undefined) { if (arguments.length < 2) throw new TypeError('Required arguments missing');
    const ns = normalizedCreationNamespace(namespace);
    const qualified = String(qualifiedName);
    const { prefix, local } = splitQualifiedName(qualified);
    if (namespaceMismatch(ns, qualified, prefix)) {
      throw domError('NamespaceError', `The namespace and qualified name ('${qualified}') do not match.`);
    }
    const el = ns === HTML_NS && (documentCustomRegistry(this) !== undefined || options !== undefined)
      ? createCustomElement(this, local, isOption(options), true)
      : newElement(this, local, nsShort(ns));
    if (prefix !== null) { el.__prefix = prefix; setPrivateElementPrefix(el, prefix); }
    return el;
  }
  __newHtmlElement(localName) { return newElement(this, localName, ''); }
  createTextNode(data) { if (arguments.length < 1) throw new TypeError('Required arguments missing'); return new Text(this, String(data)); }
  createCDATASection(data) {
    if (typeof this !== 'object' || this === null || !(#htmlDocument in this)) throw new TypeError('Illegal invocation');
    if (arguments.length === 0 || typeof data === 'symbol') throw new TypeError('CDATA data required');
    data = `${data}`;
    if (this.#htmlDocument) throw domError('NotSupportedError', 'CDATA is not supported in HTML documents.');
    if (data.includes(']]>')) throw domError('InvalidCharacterError', 'CDATA data contains ]]>.');
    return new CDATASection(cdataToken, this, data);
  }
  createProcessingInstruction(target, data) {
    if (typeof this !== 'object' || this === null || !(#htmlDocument in this)) throw new TypeError('Illegal invocation');
    if (arguments.length < 2 || typeof target === 'symbol' || typeof data === 'symbol') throw new TypeError('ProcessingInstruction needs target and data');
    target = `${target}`; data = `${data}`;
    // DOM-DEVIATION:pi-replacement-character: DOM's XML Name permits U+FFFD, but Chrome 158 rejects it; see docs/evidence/dom-conformance-v0.8.11/xml-pi/README.md.
    // DOM-DEVIATION:pi-emoji-target: Chrome 158 rejects this valid XML name.
    // DOM-DEVIATION:pi-upper-plane-target: Chrome 158 rejects this valid XML name.
    // DOM-DEVIATION:pi-feminine-target: Chrome 158 accepts this non-XML name.
    // DOM-DEVIATION:pi-feminine-continuation: Chrome accepts this non-XML name.
    // DOM-DEVIATION:pi-masculine-start: Chrome accepts this non-XML name.
    // DOM-DEVIATION:pi-masculine-continuation: Chrome accepts this non-XML name.
    // DOM-DEVIATION:pi-legacy-connector: Chrome rejects this valid XML name.
    // DOM-DEVIATION:pi-legacy-modifier: Chrome rejects this valid XML name.
    // DOM-DEVIATION:pi-legacy-hebrew-mark: Chrome rejects this valid XML name.
    // DOM-DEVIATION:pi-legacy-devanagari-mark: Chrome rejects this valid XML name.
    // DOM-DEVIATION:pi-legacy-enclosing-mark: Chrome rejects this valid XML name.
    // DOM-DEVIATION:pi-legacy-letter-number: Chrome rejects this valid XML name.
    // DOM-DEVIATION:pi-legacy-compatibility: Chrome rejects this valid XML name.
    const valid = validProcessingInstructionTarget(this,target);
    assertProcessingInstructionData(valid,target,data);
    return new ProcessingInstruction(processingInstructionToken, this, target, data);
  }
  createComment(data) { if (arguments.length < 1) throw new TypeError('Required arguments missing'); return new Comment(this, String(data)); }
  createDocumentFragment() { return new DocumentFragment(this); }
  createEvent(type) { if (arguments.length < 1) throw new TypeError('Required arguments missing');
    const Ctor = EVENT_CTORS[String(type)];
    return markEventUninitialized(new (Ctor || Event)(''));
  }
  createRange() { return new Range(this); }
  evaluate(source,node) { return evaluateXPath(this, arguments); }
  createExpression(source) { return createXPathExpression(this, arguments); }
  createNSResolver(node) {
    if (!isRuntimeDocument(this) || arguments.length===0 || !cssNativeNodeBrand(node)) throw new TypeError('Expected Document and Node');
    return node;
  }
  createAttribute(name) {
    if (!isRuntimeDocument(this)) throw new TypeError('Illegal invocation');
    if (arguments.length < 1) throw new TypeError('Attribute name required');
    name = `${name}`; if (!validAttributeName(name)) throw invalidName(name);
    if (this.#htmlDocument) name = asciiLowerAttributeName(name);
    return new Attr(attrToken, this, cssNativeAttribute({name, value:'', prefix:'', namespace:null}));
  }
  createAttributeNS(namespace, qualifiedName) {
    if (arguments.length < 2) throw new TypeError('Two arguments required');
    const ns = normalizeAttributeNamespace(namespace);
    const name = `${qualifiedName}`, {prefix, local} = splitQualifiedName(name);
    if (namespaceMismatch(ns, name, prefix)) throw domError('NamespaceError', 'Invalid attribute namespace');
    return new Attr(attrToken, this, cssNativeAttribute({name:local, value:'', prefix:prefix || '', namespace:ns}));
  }
  getSelection() { if (!this.__selection) this.__selection = makeSelection(this); return this.__selection; }
  // a clone created in THIS document (custom elements upgrade here, not in the source's)
  importNode(node, deep = false) {
    if (ceScope(this)) return withReactions(METHOD.importNode, this, [node, deep]);
    return cloneNodeInternal(node,this,!!deep,textDocumentRealm(this));
  }
  adoptNode(node) {
    if (!isRuntimeDocument(this) || arguments.length === 0 || !cssNativeNodeBrand(node)) throw new TypeError('Expected Document and Node');
    if (isRuntimeDocument(node)) throw domError('NotSupportedError', 'Cannot adopt a Document');
    if (isRuntimeShadowRoot(node)) throw domError('HierarchyRequestError', 'Cannot adopt a ShadowRoot');
    detachAdoptedAttribute(node);
    if (adoptNeedsReactions(this,node)) return withReactions(METHOD.adoptNode, this, [node]);
    const parent = privateParent(node);
    if (parent) cssOriginApply(METHOD.removeChild, parent, [node]);
    if (privateOwner(node) !== this) adopt(node, this);
    return node;
  }

  // TreeWalker / NodeIterator (whatToShow: 1 elements, 4 text, 0xFFFFFFFF all)
  createTreeWalker(root, whatToShow = 0xffffffff, filter = null) {
    if (!isRuntimeDocument(this) || !cssNativeNodeBrand(root)) throw new TypeError('Expected Document and Node');
    return new TreeWalker(treeWalkerToken, root, whatToShow, filter);
  }
  createNodeIterator(root, whatToShow = 0xffffffff, filter = null) {
    if (!cssNativeNodeBrand(root)) throw new TypeError('NodeIterator root must be a Node');
    return new NodeIterator(iteratorToken, root, whatToShow, filter);
  }

  getElementsByName(name) {
    const self = this; return liveHTMLCollection(() => collectByTag(self, '*').filter((e) => e.getAttribute('name') === name), self);
  }
  elementFromPoint() { return null; }
  elementsFromPoint() { return []; }
  execCommand() { return false; }
  queryCommandSupported() { return false; }
  queryCommandEnabled() { return false; }
  hasFocus() { return true; }
  write() {} writeln() {} open() { return this; } close() {}

  get title() { const t = this.querySelector('title'); return t ? t.textContent : (this.__title || ''); }
  set title(v) { const t = this.querySelector('title'); if (t) t.textContent = v; else this.__title = String(v); }
  get location() { return this.defaultView ? this.defaultView.location : null; }
  get URL() { return documentURL(this); }
  get documentURI() { return documentURL(this); }
  get scrollingElement() { return this.documentElement; }
  get fullscreenElement() { return null; }
  get implementation() {
    if (typeof this !== 'object' || this === null || !(#htmlDocument in this)) throw new TypeError('Illegal invocation');
    return this.#implementation || (this.#implementation = new DOMImplementation(domImplementationToken, this));
  }

  // ---- queries ----
  getElementById(id) {
    if (!isRuntimeDocument(this)) throw new TypeError('Illegal invocation');
    if (arguments.length === 0) throw new TypeError('One argument required');
    if (typeof id !== 'string') id = `${id}`;
    if (id === '') return null;
    return documentElementById(this,id);
  }
  get children() { void this.#htmlDocument; return this.#parentCollection ??= liveHTMLCollection(() => documentParentElements(this), this); }
  get firstElementChild() { void this.#htmlDocument; return documentParentElements(this)[0] ?? null; }
  get lastElementChild() { void this.#htmlDocument; const elements = documentParentElements(this); return elements[elements.length - 1] ?? null; }
  get childElementCount() { void this.#htmlDocument; return documentParentElements(this).length; }
  querySelector(sel) { if(!isRuntimeDocument(this))throw selectorTypeError('Illegal invocation'); if (typeof sel !== 'string') { if (arguments.length === 0) throw selectorTypeError('Selector required'); if(typeof sel==='symbol')throw selectorTypeError('Cannot convert a Symbol value to a string');sel = `${sel}`; } return cachedQS(this, sel); }
  querySelectorAll(sel) { if(!isRuntimeDocument(this))throw selectorTypeError('Illegal invocation'); if (typeof sel !== 'string') { if (arguments.length === 0) throw selectorTypeError('Selector required'); if(typeof sel==='symbol')throw selectorTypeError('Cannot convert a Symbol value to a string');sel = `${sel}`; } return cachedQSA(this, sel); }
  // version-keyed cache: getElementsBy* is called repeatedly within a single
  // query (e.g. RTL getByLabelText calls element.labels per element, each doing
  // document.getElementsByTagName('label')). Without caching that's O(n²) tree
  // walks. The cache invalidates whenever the DOM version bumps (any mutation).
  __byTag(raw, t) {
    const v = this.__version || 0;
    const c = this.__tagCache && this.__tagCache.get(raw);
    if (c && c.v === v) return c.arr;
    const arr = collectByTag(this, raw, t);
    (this.__tagCache || (this.__tagCache = new Map())).set(raw, { v, arr });
    return arr;
  }
  __byClass(key, classes) {
    const v = this.__version || 0;
    const c = this.__classCache && this.__classCache.get(key);
    if (c && c.v === v) return c.arr;
    const arr = collectByClass(this, classes);
    (this.__classCache || (this.__classCache = new Map())).set(key, { v, arr });
    return arr;
  }
  // Memoize the live HTMLCollection Proxy per key. Its getArray closure re-reads
  // the version-cached __byTag/__byClass on every access, so a memoized Proxy still
  // reflects mutations — only the per-call Proxy allocation is saved.
  getElementsByTagName(tag) { if (arguments.length < 1) throw new TypeError('Required arguments missing');
    const raw = String(tag);
    const m = this.__tagColl || (this.__tagColl = new Map());
    let coll = m.get(raw);
    if (!coll) { coll = makeDocumentTagCollection(this, raw); m.set(raw, coll); }
    return coll;
  }
  getElementsByTagNameNS(namespace, localName) {
    if (!isRuntimeDocument(this)) throw new TypeError('Illegal invocation');
    if (arguments.length < 2) throw new TypeError('Two arguments required');
    return makeNamespaceTagCollection(this, namespace == null ? null : `${namespace}`, `${localName}`);
  }
  getElementsByClassName(cls) {
    if (arguments.length === 0) throw new TypeError('Class name required');
    cls = `${cls}`;
    const m = this.__classColl || (this.__classColl = new Map());
    let coll = m.get(cls);
    if (!coll) { const self = this; const classes = splitClasses(cls); coll = liveHTMLCollection(() => self.__byClass(cls, classes), self); m.set(cls, coll); }
    return coll;
  }
  contains(node) {
    if (arguments.length === 0) throw new TypeError('Node argument required');
    return Node.prototype.contains.call(this, node);
  }

  // cookie jar: store name=value, strip attributes (path/Secure/SameSite/…),
  // dedupe by name, honor deletion via max-age<=0 or a past expires.
  get cookie() {
    if (!this.__cookieJar) return '';
    return [...this.__cookieJar].map(([k, v]) => `${k}=${v}`).join('; ');
  }
  set cookie(str) {
    if (!this.__cookieJar) this.__cookieJar = new Map();
    const parts = String(str).split(';');
    const pair = parts.shift();
    const eq = pair.indexOf('=');
    if (eq === -1) return;
    const name = pair.slice(0, eq).trim();
    if (!name) return;
    const value = pair.slice(eq + 1).trim();
    const attrs = parts.map((a) => a.trim().toLowerCase());
    const maxAge = attributeRowFind(attrs, (a) => a.startsWith('max-age='));
    const expires = attributeRowFind(attrs, (a) => a.startsWith('expires='));
    const deleted = (maxAge && parseInt(maxAge.slice(8), 10) <= 0) ||
      (expires && new Date(expires.slice(8)).getTime() <= Date.now());
    if (deleted) this.__cookieJar.delete(name);
    else this.__cookieJar.set(name, value);
  }

  // document state (honest defaults for a headless, focused, loaded page)
  get visibilityState() { return 'visible'; }
  get hidden() { return false; }
  get readyState() { return 'complete'; }
  get contentType() { return this.#contentType; }
  get customElementRegistry() { return documentCustomRegistry(this) ?? null; }
  get characterSet() { return 'UTF-8'; }
  get charset() { return this.characterSet; }
  get inputEncoding() { return this.characterSet; }
  get compatMode() { return this.#compatMode; }
  get __owner() { return this.defaultView; }
}

export { Event, CustomEvent };

cssOriginDefine(Element.prototype, 'replaceChildren', {enumerable:true});
cssOriginDefine(Document.prototype, 'replaceChildren', {enumerable:true});
cssOriginDefine(DocumentFragment.prototype, 'replaceChildren', {enumerable:true});

htmlPiDocumentLoad = Document.prototype.__load;

// The reaction scopes' re-entry targets (see `ceScope`).
const setterOf = (proto, name) => Object.getOwnPropertyDescriptor(proto, name).set;
Object.assign(METHOD, {
  setAttribute: Element.prototype.setAttribute,
  removeAttribute: Element.prototype.removeAttribute,
  insertBefore: Node.prototype.insertBefore,
  appendChild: Node.prototype.appendChild,
  removeChild: Node.prototype.removeChild,
  detachKids: Node.prototype.__detachKids,
  touch: Node.prototype.__touch,
  replaceChild: Node.prototype.replaceChild,
  replaceChildren: replaceChildrenCore,
  cloneNode: Node.prototype.cloneNode,
  setTextContent: setterOf(Node.prototype, 'textContent'),
  prepend: Element.prototype.prepend,
  setInnerHTML: setterOf(Element.prototype, 'innerHTML'),
  insertAdjacentHTML: Element.prototype.insertAdjacentHTML,
  setShadowInnerHTML: setterOf(ShadowRoot.prototype, 'innerHTML'),
  extractContents: Range.prototype.extractContents,
  deleteContents: Range.prototype.deleteContents,
  surroundContents: Range.prototype.surroundContents,
  importNode: Document.prototype.importNode,
  adoptNode: Document.prototype.adoptNode,
  setActive: Document.prototype.__setActive,
});

const xmlDocumentToken = Symbol('XMLDocument');
const domImplementationToken = Symbol('DOMImplementation');
export class HTMLDocument extends Document {
  constructor() { throw new TypeError('Illegal constructor'); }
}
export class XMLDocument extends Document {
  constructor(...args) {
    const token = args[0], contentType = args[1] === undefined ? 'application/xml' : args[1];
    if (token !== xmlDocumentToken) throw new TypeError('Illegal constructor');
    super(); setXmlDocument(this, contentType);
  }
}
class InternalHTMLDocument extends Document {}
xmlSetPrototype(InternalHTMLDocument.prototype, null);
function createHtmlPlainTitle(text) {
  if (!text.length) return false;
  for (let i=0;i<text.length;i++) { const c=text[i]; if (c==='\0' || c==='\r' || c==='&' || c==='<' || (c>='\ud800' && c<='\udfff')) return false; }
  return true;
}
const createHtmlFirstChild = Buffer.prototype.firstChild, createHtmlNextSibling = Buffer.prototype.nextSib;
const createHtmlNodeType = Buffer.prototype.nodeType, createHtmlTagName = Buffer.prototype.tagName;
const createHtmlIsArray = Array.isArray;
const createHtmlTypedPrototype = Object.getPrototypeOf(Uint8Array.prototype);
const createHtmlTypedTag = Object.getOwnPropertyDescriptor(createHtmlTypedPrototype, Symbol.toStringTag).get;
const createHtmlTypedLength = Object.getOwnPropertyDescriptor(createHtmlTypedPrototype, 'length').get;
function createHtmlArrayNamespaces(ns, html, head, title) {
  const h=cssOriginDescriptor(ns,`${html}`), d=cssOriginDescriptor(ns,`${head}`), t=cssOriginDescriptor(ns,`${title}`);
  return h?.value===0 && d?.value===0 && t?.value===0;
}
function createHtmlNamespaceBounds(html, head, title, length) { return html>=0 && head>=0 && title>=0 && html<length && head<length && title<length; }
function createHtmlNamespaces(buffer, html, head, title) {
  const soa=cssOriginDescriptor(buffer,'soa')?.value, ns=soa && cssOriginDescriptor(soa,'ns')?.value;
  if (createHtmlIsArray(ns)) return createHtmlArrayNamespaces(ns, html, head, title);
  if (cssOriginApply(createHtmlTypedTag,ns,[]) !== 'Uint8Array') return false;
  const length=cssOriginApply(createHtmlTypedLength,ns,[]);
  if (!createHtmlNamespaceBounds(html,head,title,length)) return false;
  return ns[html]===0 && ns[head]===0 && ns[title]===0;
}
function createdHtmlTag(buffer,index,name) { return cssOriginApply(createHtmlNodeType,buffer,[index]) === ELEMENT_NODE && cssOriginApply(createHtmlTagName,buffer,[index]) === name; }
function materializeCreatedHtmlTitle(doc,text) {
      const buffer = privateBuffer(doc);
      const html = cssOriginApply(createHtmlNextSibling,buffer,[cssOriginApply(createHtmlFirstChild,buffer,[0])]);
      const head = cssOriginApply(createHtmlFirstChild,buffer,[html]);
      const index = cssOriginApply(createHtmlFirstChild,buffer,[head]);
      if (cssOriginApply(createHtmlNodeType,buffer,[0]) !== DOCUMENT_NODE ||
          !createdHtmlTag(buffer,html,'html') || !createdHtmlTag(buffer,head,'head') || !createdHtmlTag(buffer,index,'title') || !createHtmlNamespaces(buffer,html,head,index)) throw new TypeError('Invalid HTML parser result');
      const element = constructXmlInstance(Element,[doc,'title',''],Element.prototype);
      setPrivateIndex(element,index); setPrivateAttributeIndex(element,index);
      const child=constructXmlInstance(Text,[doc,text],Text.prototype); setPrivateParent(child,element);
      setPrivateKids(element,cssNativeArray([child]));
      privateCacheWrite(doc,index,element);
}
function createDocumentQualifiedParts(name,standard,first,second) {
  return standard && second >= 0 ? {prefix:name.slice(0,first),local:name.slice(first + 1)} : splitQualifiedName(name);
}
function invalidStandardDocumentParts(standard,second,parts) {
  return standard && second >= 0 && (!validPrefix(parts.prefix) || !validLocalName(parts.local));
}
function createDocumentNameParts(owner,ns,name) {
    let standardParts = null;
    if (name) {
      // DOM-DEVIATION:create-document-qualified-name: Chrome truncates after the second name part.
      const standard = documentUsesStandard(owner,'create-document-qualified-name');
      const first = name.indexOf(':'), second = first < 0 ? -1 : name.indexOf(':',first + 1);
      const parts = createDocumentQualifiedParts(name,standard,first,second);
      if (invalidStandardDocumentParts(standard,second,parts)) throw invalidName(name);
      const {prefix} = parts;
      if (namespaceMismatch(ns, name, prefix)) throw domError('NamespaceError', 'Invalid namespace');
      if (standard && second >= 0) standardParts = parts;
    }
  return standardParts;
}
function createImplementationDocument(owner,ns,name,doctype,standardParts) {
    const content = ns === HTML_NS ? 'application/xhtml+xml' : ns === SVG_NS ? 'image/svg+xml' : 'application/xml';
    const doc = copyDocumentConformance(owner,new XMLDocument(xmlDocumentToken, content));
    assignDocumentTextRealm(doc,textDocumentRealm(owner));
    if (doctype) doc.appendChild(doctype);
    if (name) {
      if (standardParts) {
        const element = newElement(doc,standardParts.local,nsShort(ns));
        cssOriginDefine(element,'__prefix',{__proto__:null,value:standardParts.prefix,writable:true,enumerable:true,configurable:true});
        setPrivateElementPrefix(element,standardParts.prefix);
        doc.appendChild(element);
      } else doc.appendChild(doc.createElementNS(ns, name));
    }
    return doc;
}
function assertDocumentNameCoercion(namespace,qualifiedName) { if (typeof namespace === 'symbol' || typeof qualifiedName === 'symbol') throw new TypeError('Cannot convert Symbol'); }
function assertImplementationDoctype(doctype) { if (doctype != null && !isDocumentType(doctype)) throw new TypeError('Invalid doctype'); }
export class DOMImplementation {
  #document;
  constructor(...args) {
    const [token, document] = args;
    if (token !== domImplementationToken) throw new TypeError('Illegal constructor');
    this.#document = document;
  }
  createHTMLDocument(title = undefined) {
    if (!(#document in this)) throw new TypeError('Illegal invocation');
    const hasTitle = title !== undefined, text = hasTitle ? `${title}` : '';
    const plain = hasTitle && createHtmlPlainTitle(text);
    const source = hasTitle ? `<!doctype html><html><head><title>${plain ? text : ''}</title></head><body></body></html>` : '<!doctype html><html><head></head><body></body></html>';
    const soa = parseBufferForRuntime(source), doc = copyDocumentConformance(this.#document,new InternalHTMLDocument());
    xmlSetPrototype(doc, Document.prototype);
    assignDocumentTextRealm(doc,textDocumentRealm(this.#document));
    cssOriginDefine(doc, '__tagCache', {value:undefined,writable:true,enumerable:true,configurable:true});
    cssOriginDefine(doc, '__classCache', {value:undefined,writable:true,enumerable:true,configurable:true});
    cssOriginApply(htmlPiDocumentLoad, doc, [soa]);
    if (hasTitle && !plain) {
      materializeCreatedHtmlTitle(doc,text);
    }
    return doc;
  }
  createDocumentType(name, pub, sys) {
    const owner = this.#document;
    if (arguments.length < 3) throw new TypeError('createDocumentType requires 3 arguments');
    if (typeof name === 'symbol') throw new TypeError('Cannot convert Symbol');
    name = `${name}`;
    if (typeof pub === 'symbol') throw new TypeError('Cannot convert Symbol');
    pub = `${pub}`;
    if (typeof sys === 'symbol') throw new TypeError('Cannot convert Symbol');
    sys = `${sys}`;
    if (/[\0>\t\n\f\r ]/.test(name)) throw domError('InvalidCharacterError', 'Invalid doctype name');
    return new DocumentType(owner, name, pub, sys);
  }
  hasFeature() { if (!(#document in this)) throw new TypeError('Illegal invocation'); return true; }
  createDocument(namespace, qualifiedName, doctype = null) {
    if (!(#document in this) || arguments.length < 2) throw new TypeError('Invalid createDocument invocation');
    assertDocumentNameCoercion(namespace,qualifiedName);
    let ns = namespace == null ? null : `${namespace}`;
    if (ns === '') ns = null;
    const name = qualifiedName === null ? '' : `${qualifiedName}`;
    assertImplementationDoctype(doctype);
    const standardParts = createDocumentNameParts(this.#document,ns,name);
    return createImplementationDocument(this.#document,ns,name,doctype,standardParts);
  }
}

installLegacyDocumentXmlProperties(Document.prototype);
for (const [prototype, names] of [[CharacterData.prototype, ['nextElementSibling', 'previousElementSibling']],
  [Document.prototype, ['children', 'firstElementChild', 'lastElementChild', 'childElementCount']]]) {
  for (const name of names) Object.defineProperty(prototype, name, {__proto__: null, ...Object.getOwnPropertyDescriptor(prototype, name), enumerable: true});
}
for (const constructor of [HTMLDocument, XMLDocument, DOMImplementation, ProcessingInstruction]) {
  Object.defineProperty(constructor.prototype, Symbol.toStringTag, {value: constructor.name, configurable: true});
}

// Parse an HTML string into a fresh Document over the immutable SoA buffer.
export function parseDocument(html) { return parseDocumentInRealm(html, null); }
function parseDocumentInRealm(html, realm) {
  const source = formValueString(html), exact = prepareHtmlPiDocumentUnits(source), soa = parseBufferForRuntime(source);
  const doc = new Document();
  assignDocumentTextRealm(doc, realm);
  loadHtmlDocument(doc, soa, exact);
  return doc;
}

// The lifecycle is engine work: author-shadowed element names must not run here.

export function customElementTreeAttribute(node, name, namespace) { return namespace===undefined ? snapshotApply(snapshotGetAttribute,node,[name]) : snapshotApply(snapshotGetAttributeNS,node,[namespace,name]); }
export function customElementTreeIsElement(node) { return cssNativeElementBrand(node); }
export function customElementTreeIsFragment(node) { return isRuntimeFragment(node); }
export function customElementTreeNewHtmlElement(document,localName) { return newElement(document,localName,''); }
export function customElementTreeLocalName(node) { return formControlName(node); }
export function customElementTreeNamespace(node) { return collectionElementNamespace(node); }
export function privateBaseInitialNoBase(doc) { const buffer = privateBuffer(doc); return !!buffer && !cssOriginApply(treeBufferMayHaveBaseName, buffer, []); }
export function readPrivateTreeParent(node) { return privateParent(node); }
export function privateBaseElement(node) { return cssOriginApply(cssOriginHas,documentBaseElements,[node]); }
export function privateBaseShadowRoot(node) { return cssOriginApply(documentBaseMapGet,documentBaseShadowRoots,[node]); }
export function privateBaseShadowHost(node) { return cssOriginApply(documentBaseMapGet,documentBaseShadowHosts,[node]); }
export function privateBaseShadowDocument(doc) { return cssOriginApply(cssOriginHas,documentBaseShadowDocuments,[doc]); }
export function privateBaseOwner(node) { return privateOwner(node); }
export function privateBaseChildren(node) { return internalChildren(node); }
export function privateBaseRoot(node) { return privateTreeRoot(node, false); }
export function privateBaseLeaf(node) { const kids = privateKids(node); return kids === null ? privateIndex(node) < 0 : kids.length === 0; }
export function privateBaseChildrenEmpty(node) {
  if (privateBaseLeaf(node)) return true;
  if (privateKids(node) !== null) return false;
  const doc = privateOwner(node), buffer = doc && privateBuffer(doc);
  return !!buffer && !cssOriginApply(treeBufferMayHaveBase, buffer, []);
}
export function customElementTreeOwner(node) { return privateOwner(node); }
export function customElementTreeParsedIs(node) {
  const index = privateIndex(node), doc = privateOwner(node), buffer = doc && privateBuffer(doc);
  return index >= 0 && buffer ? cssOriginApply(treeBufferAttrGet, buffer, [index, 'is']) : null;
}
export function customElementTreeConnected(node) { return isRuntimeDocument(privateTreeRoot(node, true)); }
export function customElementTreeStateChanged(node) {
  const doc = privateOwner(node);
  if (doc) { setPrivateVersion(doc, ++VERSION); if (cssTrackingEnabled(doc)) noteCssStateChange(doc); }
}
export function customElementTreeChildren(node) { return internalChildren(node); }
export function customElementTreeShadow(node) { return cssOriginApply(documentBaseMapGet, documentBaseShadowRoots, [node]); }
installDocumentBaseIntrinsics(Node.prototype.__children, Node.prototype.getRootNode, snapshotGetAttribute,
  privateBaseElement, privateBaseShadowRoot, privateBaseShadowHost, privateBaseShadowDocument);
labelRoot = Node.prototype.getRootNode;
labelChildren = Node.prototype.__children;
namespaceBuildAttrs = Element.prototype.__buildAttrs;
snapshotGetAttribute = Element.prototype.getAttribute;
snapshotGetAttributeNS = Element.prototype.getAttributeNS;
snapshotSetAttribute = Element.prototype.setAttribute;
snapshotGetAttributeNode = Element.prototype.getAttributeNode;
snapshotGetAttributeNodeNS = Element.prototype.getAttributeNodeNS;
snapshotSetAttributeNode = Element.prototype.setAttributeNode;
snapshotSetAttributeNodeNS = Element.prototype.setAttributeNodeNS;
snapshotRemoveAttributeNode = Element.prototype.removeAttributeNode;
snapshotSetAttributeNS = Element.prototype.setAttributeNS;
snapshotRemoveAttributeNS = Element.prototype.removeAttributeNS;
snapshotRemoveAttributeNode = Element.prototype.removeAttributeNode;
namedAttributeIntrinsics={__proto__:null,get:Element.prototype.getAttributeNode,getNS:Element.prototype.getAttributeNodeNS,set:Element.prototype.setAttributeNode,setNS:Element.prototype.setAttributeNodeNS,remove:Element.prototype.removeAttributeNode};
installHyperlinkComponents(Element.prototype);
const formTextData=Object.getOwnPropertyDescriptor(CharacterData.prototype,'data').get;
function formControlText(element) {
  const stack=[],initial=privateBaseChildren(element);let text='';
  for(let i=initial.length-1;i>=0;i--)cssOriginDefine(stack,stack.length,{value:initial[i],writable:true,enumerable:true,configurable:true});
  while(stack.length) {
    const node=stack[stack.length-1];stack.length--;
    if(isRuntimeText(node)) text+=cssOriginApply(formTextData,node,[]);
    else if(cssNativeElementBrand(node)) {
      const kids=privateBaseChildren(node);
      for(let i=kids.length-1;i>=0;i--)cssOriginDefine(stack,stack.length,{value:kids[i],writable:true,enumerable:true,configurable:true});
    }
  }
  return text;
}
installFormValidationInternals({
  isElement:cssNativeElementBrand,
  name:element=>cssNativeElementBrand(element)&&collectionElementIsHtml(element)?formControlName(element):null,
  attribute:readPrivateElementPlainAttribute,
  value:textControlValue,
  checked:element=>readChecked(element)??textControlAttribute(element,'checked')!==null,
  selected:privateSelectedForMove,
  parent:readPrivateTreeParent,
  children:privateBaseChildren,
  text:formControlText,
  dispatch:(element,event)=>dispatchTrustedEvent(element,event),
});

// HTML tag queries fold ASCII only; non-ASCII code points stay unchanged.
const tagNameLowerCase = String.prototype.toLowerCase;
function asciiLowerTagName(name) { const lower = cssOriginApply(tagNameLowerCase, name, []); return lower === name ? name : asciiLowerAttributeName(name); }
function makeDocumentTagCollection(doc, raw) { const tag = isHtmlDocument(doc) ? asciiLowerTagName(raw) : raw; return liveHTMLCollection(() => doc.__byTag(raw, tag), doc); }


// Web IDL unscopable mixin members stay out of HTML handler object scopes.
for(const [prototype,names] of [[Element.prototype,['prepend','append','replaceChildren','before','after','replaceWith','remove','slot']],[Document.prototype,['prepend','append','replaceChildren']],[DocumentFragment.prototype,['prepend','append','replaceChildren']],[CharacterData.prototype,['before','after','replaceWith','remove']],[DocumentType.prototype,['before','after','replaceWith','remove']]]){
  const values=Object.create(null);for(const name of names)Object.defineProperty(values,name,{value:true,writable:true,enumerable:true,configurable:true});
  Object.defineProperty(prototype,Symbol.unscopables,{value:values,configurable:true});
}
const cloneElement=Element.prototype.__clone, cloneDocument=Document.prototype.__clone, cloneText=Text.prototype.__clone,
  cloneCdata=CDATASection.prototype.__clone, cloneComment=Comment.prototype.__clone, clonePi=ProcessingInstruction.prototype.__clone,
  cloneDoctype=DocumentType.prototype.__clone, cloneAttr=Attr.prototype.__clone, cloneFragment=DocumentFragment.prototype.__clone;
function cloneNodeInternal(node,document,deep,realm) {
  const method=cssNativeElementBrand(node)?cloneElement : isRuntimeDocument(node)?cloneDocument :
    isRuntimeText(node)?(runtimeCdataBrand(node)?cloneCdata:cloneText) : runtimeCommentBrand(node)?cloneComment :
    runtimePiBrand(node)?clonePi : isDocumentType(node)?cloneDoctype :
    cssOriginApply(namespaceAttrHas,attrState,[node])?cloneAttr : cloneFragment;
  const clone=cssOriginApply(method,node,[document,deep,realm]);
  documentExecutionCloned(privateOwner(node),node,clone);
  return clone;
}

function checkedCreationRealm(realm) {
  if (realm == null) return null;
  if (!cssOriginApply(cssOriginHas,creationRealmRecords,[realm])) throw new realmTypeError('Invalid creation realm');
  return realm;
}
function textDocumentRealm(document) {
  return cssOriginApply(realmGet, documentTextRealms, [document]) ?? null;
}
function applyTextCreationRealm(node, realm, constructor) {
  const prototype=realm ? (constructor === CDATASection ? realm.cdataPrototype : realm.textPrototype) : constructor.prototype;
  if(nodeCreationRealm(node) === realm && realmPrototypeOf(node) === prototype) return node;
  storeNodeCreationRealm(node, realm ?? null);
  realmSetPrototype(node, prototype);
  return node;
}
function applyNodeCreationRealm(node, realm) {
  if(nodeCreationRealm(node) === realm) return node;
  applyLegacyElementRealm(node, realm);
  if (isRuntimeText(node)) return applyTextCreationRealm(node, realm, runtimeCdataBrand(node) ? CDATASection : Text);
  const prototype=realm?.scopedNodePrototype?.(node);
  if(prototype)realmSetPrototype(node,prototype);
  storeNodeCreationRealm(node, realm ?? null);
  return node;
}
function retargetMaterializedRealm(node, realm) {
  const pending=cssNativeArray();pending[0]=node;
  for(let at=0;at<pending.length;at++) {
    const current=pending[at];applyNodeCreationRealm(current,realm);
    const children=privateKids(current);
    if(children)for(let i=0;i<children.length;i++)pending[pending.length]=children[i];
    const content=namespaceOwnData(current,'__content');
    if(isRuntimeFragment(content))pending[pending.length]=content;
  }
}
function assignDocumentTextRealm(document, realm, keepPrototype = false) {
  realm=checkedCreationRealm(realm);
  if (!realm) return document;
  copyDocumentConformance(cssOriginApply(realmGet, realmConformanceOwners, [realm]), document);
  cssOriginApply(realmSet, documentTextRealms, [document, realm]);
  storeNodeCreationRealm(document, realm);
  if (!keepPrototype) realmSetPrototype(document, runtimeXmlBrand(document) ? realm.xmlPrototype : isHtmlDocument(document) ? realm.htmlPrototype : realm.documentPrototype);
  return document;
}
function captureRealmTemplate(constructor,cache=realmTemplates) {
  let template=cssOriginApply(realmGet,cache,[constructor]);
  if(!template) {
    const raw=realmDescriptors(constructor.prototype), keys=realmKeys(raw), descriptors={__proto__:null};
    for(let i=0;i<keys.length;i++) descriptors[keys[i]]={__proto__:null,...raw[keys[i]]};
    template={__proto__:null,descriptors,keys};
    if(cache===scopedRealmTemplates){template.name=constructor.name;template.length=constructor.length;}
    cssOriginApply(realmSet,cache,[constructor,template]);
  }
  return template;
}
const scopedRealmTemplates=new WeakMap();
const nodeRealmTypes=[Node,CharacterData,Text,CDATASection,Comment,ProcessingInstruction,DocumentType,Attr,Element,HTMLElement,SVGElement,MathMLElement,HTMLInputElement,HTMLTextAreaElement,HTMLAnchorElement,HTMLAreaElement,HTMLLinkElement,HTMLIFrameElement, HTMLCanvasElement, HTMLVideoElement, HTMLHeadingElement,HTMLHtmlElement,HTMLBodyElement,HTMLDivElement,HTMLOutputElement,HTMLSelectElement,HTMLLabelElement,HTMLScriptElement,HTMLTemplateElement,HTMLFormElement,HTMLDirectoryElement,HTMLFontElement,HTMLFrameElement,HTMLFrameSetElement,HTMLParamElement,HTMLUnknownElement,HTMLTableElement,HTMLTableSectionElement,HTMLTableRowElement,HTMLTableCellElement,SVGAElement,DocumentFragment,ShadowRoot,Document,HTMLDocument,XMLDocument],nodeRealmParents=new WeakMap();
function realmTemplateWithoutLegacyXml(template) {

    const keys=[], descriptors={__proto__:null};
    for(let i=0;i<template.keys.length;i++) {
      const key=template.keys[i];
      if(key==='xmlEncoding'||key==='xmlStandalone'||key==='xmlVersion') continue;
      cssOriginDefine(keys,keys.length,{__proto__:null,value:key,writable:true,enumerable:true,configurable:true});
      descriptors[key]=template.descriptors[key];
    }
    return {__proto__:null,...template,descriptors,keys};
}
function copyRealmConstructorProperties(Type,bound) {
    for(const key of realmKeys(Type)) {
      if(key==='prototype'||key==='name'||key==='length'||key==='arguments'||key==='caller'||key===Symbol.hasInstance)continue;
      cssOriginDefine(bound,key,cssOriginDescriptor(Type,key));
    }
}
function isAbstractNodeConstructor(Type) {
  return Type===Node||Type===Element||Type===Attr||Type===CharacterData||Type===DocumentType||Type===ShadowRoot;
}
function normalizedCreationNamespace(namespace) {
  return namespace===null||namespace===undefined||namespace===''?null:String(namespace);
}
function defineRealmConstructorMetadata(bound,constructor,template,templateOverride) {
  cssOriginDefine(bound, 'name', {__proto__:null,value:templateOverride?template.name:constructor.name,configurable:true});
  cssOriginDefine(bound, 'length', {__proto__:null,value:templateOverride?template.length:constructor.length,configurable:true});
}
function realmConstructor(constructor, parent, prototypeParent, handler, directConstruction=false,omitLegacyXml=false,templateOverride=null) {
  const callable = function (...args) {
    if (!new.target) throw new realmTypeError('Illegal constructor');
    return handler(args, new.target);
  };
  const bound=directConstruction ? new realmProxy(callable,{__proto__:null,construct(_target,args,newTarget){return handler(args,newTarget);}}) : callable;
  let template=templateOverride??captureRealmTemplate(constructor);
  if(omitLegacyXml) template=realmTemplateWithoutLegacyXml(template);
  const unscopables=template.descriptors[Symbol.unscopables];
  if(unscopables) {
    const descriptors={__proto__:null,...template.descriptors};
    descriptors[Symbol.unscopables]={__proto__:null,...unscopables,value:realmCreate(null,realmDescriptors(unscopables.value))};
    template={__proto__:null,...template,descriptors};
  }
  const prototype = realmCreate(prototypeParent, template.descriptors);
  const constructorDescriptor={__proto__:null,value:bound,writable:true,enumerable:false,configurable:true};
  cssOriginDefine(prototype, 'constructor', constructorDescriptor);
  defineRealmConstructorMetadata(bound,constructor,template,templateOverride);
  const state = {__proto__:null,dirty:false};
  let visible;
  visible = new realmProxy(prototype, {__proto__:null,
    set(target,key,value,receiver) { if (receiver === visible) state.dirty=true; return realmReflectSet(target,key,value,receiver); },
    defineProperty(target,key,descriptor) {state.dirty=true;return realmReflectDefine(target,key,descriptor);},
    deleteProperty(target,key) {state.dirty=true;return realmReflectDelete(target,key);},
    setPrototypeOf(target,parent) {state.dirty=true;return realmReflectSetPrototype(target,parent);},
  });
  cssOriginApply(realmSet,textRealmPrototypes,[visible,{__proto__:null,canonical:constructor.prototype,state,target:prototype,parent:prototypeParent,template,constructorDescriptor}]);
  cssOriginDefine(bound, 'prototype', {__proto__:null,value:visible,writable:false});
  realmSetPrototype(bound, parent);
  return bound;
}
// Window Text families own their prototypes. Adoption never changes these records.
function appendExistingDocumentRealm(node,realm,pending) {
      assignDocumentTextRealm(node, realm);
      const cache = privateCacheSnapshot(node);
      if (cache) for (let i=0;i<cache.length;i++) if (cache[i]) pending[pending.length] = cache[i];
      const inert = privateInert(node);
      if (isRuntimeDocument(inert)) pending[pending.length] = inert;
}
function applyExistingNodeRealm(document,realm) {
  // Only visit existing handles; keep untouched parser nodes lazy.
  const pending = cssNativeArray(), seen = new realmWeakSet(); pending[0] = document;
  for (let at=0;at<pending.length;at++) {
    const node = pending[at];
    if(cssOriginApply(cssOriginHas,seen,[node]))continue;
    cssOriginApply(cssOriginAdd,seen,[node]);
    if (nodeCreationRealm(node) === null) applyNodeCreationRealm(node, realm);
    const children = privateKids(node);
    if (children) for (let i=0;i<children.length;i++) pending[pending.length] = children[i];
    const content=namespaceOwnData(node,'__content'), shadow=namespaceOwnData(node,'__shadow');
    if(isRuntimeFragment(content))pending[pending.length]=content;
    if(isRuntimeShadowRoot(shadow))pending[pending.length]=shadow;
    if (isRuntimeDocument(node)) {
      appendExistingDocumentRealm(node,realm,pending);
    }
  }
}
function registerScopedNodeTypes(nodeTypes,nodeTypeSet,nodePrototypeTypes) {
  for(let i=0;i<nodeTypes.length;i++){const Type=nodeTypes[i];cssOriginApply(cssOriginAdd,nodeTypeSet,[Type]);cssOriginApply(realmSet,nodePrototypeTypes,[Type.prototype,Type]);}
}
function scopedRealmStores(scopedTarget) {
  return {scopedConstructors:new WeakMap(),nodeTypeSet:new WeakSet(),nodePrototypeTypes:new WeakMap()};
}
export function createWindowTextRealm(document, scopedTarget = null) {
  if (!isRuntimeDocument(document) || scopedTarget!==null&&!isScopedEventTargetConstructor(scopedTarget)) throw new realmTypeError('Illegal invocation');
  const realm = {__proto__:null};
  cssOriginApply(realmSet,realmConformanceOwners,[realm,document]);
  cssOriginApply(cssOriginAdd,creationRealmRecords,[realm]);
  const makeConstructor=(Type,parent,prototype,handler,direct=false,omitLegacyXml=false)=>realmConstructor(Type,parent,prototype,handler,direct,omitLegacyXml,scopedTarget?selectorRealmTemplate(Type,cssOriginApply(realmGet,scopedRealmTemplates,[Type]),realm):null);
  const illegal = () => { throw new realmTypeError('Illegal constructor'); };
  const legacyConstructors = new WeakMap();
  const {scopedConstructors,nodeTypeSet,nodePrototypeTypes}=scopedRealmStores(scopedTarget);
  const nodeTypes=nodeRealmTypes;
  registerScopedNodeTypes(nodeTypes,nodeTypeSet,nodePrototypeTypes);
  realm.nodeConstructor=()=>getScoped(Node);
  const getSpecialScoped=Type=>{
    if(Type===Text)return getText();if(Type===Comment)return getComment();if(Type===CDATASection)return getCdata();
    if(Type===Document)return getDocument();if(Type===HTMLDocument)return getHtml();if(Type===XMLDocument)return getXml();
    return null;
  };
  const getScoped=Type=>{
    if(Type===EventTarget)return scopedTarget ?? EventTarget;
    const special=getSpecialScoped(Type);if(special)return special;
    if(cssOriginApply(realmHas,legacyInterfaceNames,[Type]))return getLegacy(Type);
    let bound=cssOriginApply(realmGet,scopedConstructors,[Type]);if(bound)return bound;
    const parentPrototype=cssOriginApply(realmGet,nodeRealmParents,[Type]);
    const parentType=Type===Node?EventTarget:cssOriginApply(realmGet,nodePrototypeTypes,[parentPrototype]);
    const parent=getScoped(parentType);
    bound=makeConstructor(Type,parent,parent.prototype,(args,target)=>{
      if(Type===DocumentFragment)return realmConstruct(Type,[document],target);
      // DOM-DEVIATION:pi-constructor: Chrome 158 has not exposed the DOM ProcessingInstruction constructor.
      if(Type===ProcessingInstruction && documentUsesStandard(document,'pi-constructor')) {
        if(args.length===0)throw new realmTypeError('Target required');
        const node=Document.prototype.createProcessingInstruction.call(document,args[0],args[1]===undefined?'':args[1]);
        realmSetPrototype(node,target.prototype);return node;
      }
      if(isAbstractNodeConstructor(Type))return illegal();
      // Preserve the original interface's validation and custom-element path.
      return realmConstruct(Type,args,target);
    });
    if(Type===ProcessingInstruction && documentUsesStandard(document,'pi-constructor')) cssOriginDefine(bound,'length',{value:1,configurable:true});
    copyRealmConstructorProperties(Type,bound);
    cssOriginApply(realmSet,scopedConstructors,[Type,bound]);return bound;
  };
  {
    realm.scopedPrototype=Type=>cssOriginApply(cssOriginHas,nodeTypeSet,[Type])?getScoped(Type).prototype:null;
    realm.scopedCanonicalPrototype=prototype=>{
      const record=cssOriginApply(realmGet,textRealmPrototypes,[prototype]);
      const Type=cssOriginApply(realmGet,nodePrototypeTypes,[record?record.canonical:prototype]);
      return Type?getScoped(Type).prototype:null;
    };
    realm.scopedNodePrototype=node=>realm.scopedCanonicalPrototype(realmPrototypeOf(node));
  }
  const getLegacy = Type => {
    let constructor=cssOriginApply(realmGet,legacyConstructors,[Type]);
    if(!constructor) {
      constructor=makeConstructor(Type,getScoped(HTMLElement),getScoped(HTMLElement).prototype,(_args,target)=>{
        if(Type===HTMLUnknownElement)return illegal();
        const readPrototype=!customElementConstructorUsesStandard(target,document,'htmlconstructor-prototype-order'); // DOM-DEVIATION:htmlconstructor-prototype-order: Chrome158 reads NewTarget.prototype before rejecting a wrong built-in interface.
        if(readPrototype)void target.prototype;
        if(target===constructor)return illegal();
        const custom=constructCustomElement(target,cssOriginApply(realmGet,legacyInterfaceNames,[Type]),document);if(custom!==null)return custom;
        return illegal();
      },true);
      cssOriginApply(realmSet,legacyConstructors,[Type,constructor]);
    }
    return constructor;
  };
  realm.legacyPrototype = Type => getLegacy(Type).prototype;
  let TextConstructor, CommentConstructor, CdataConstructor, DocumentConstructor, HtmlConstructor, XmlConstructor, ParserConstructor, RangeConstructor, TokenListConstructor;
  const getRange = () => {
    if (!RangeConstructor) { RangeConstructor=makeConstructor(Range,realmPrototypeOf(Range),realmPrototypeOf(Range.prototype),(_args,target)=>realmConstruct(Range,[document],target)); copyRealmConstructorProperties(Range,RangeConstructor); }
    return RangeConstructor;
  };
  cssOriginDefine(realm,'rangePrototype',{get(){return getRange().prototype;}});
  const getComment = () => {
    if (!CommentConstructor) CommentConstructor=makeConstructor(Comment,getScoped(CharacterData),getScoped(CharacterData).prototype,(args,target) => {
      const data=args[0] === undefined ? '' : `${args[0]}`;
      return realmConstruct(Comment,[document,data],target);
    });
    return CommentConstructor;
  };
  const getText = () => {
    if (!TextConstructor) {
      TextConstructor=makeConstructor(Text,getScoped(CharacterData),getScoped(CharacterData).prototype,(args,target) => {
        const data=args[0] === undefined ? '' : `${args[0]}`;
        return realmConstruct(Text,[document,data,realm],target);
      });
      cssOriginDefine(realm,'textPrototype',{__proto__:null,value:TextConstructor.prototype,configurable:true});
    }
    return TextConstructor;
  };
  const getCdata = () => {
    if (!CdataConstructor) {
      const Text=getText();
      CdataConstructor=makeConstructor(CDATASection,Text,Text.prototype,illegal);
      cssOriginDefine(realm,'cdataPrototype',{__proto__:null,value:CdataConstructor.prototype,configurable:true});
    }
    return CdataConstructor;
  };
  const getDocument = () => {
    if (!DocumentConstructor) {
      DocumentConstructor=makeConstructor(Document,getScoped(Node),getScoped(Node).prototype,(_args,target) => assignDocumentTextRealm(realmConstruct(Document,[],target),realm,true),false,documentUsesStandard(document,'legacy-document-xml-properties'));
      cssOriginDefine(realm,'documentPrototype',{__proto__:null,value:DocumentConstructor.prototype,configurable:true});
    }
    return DocumentConstructor;
  };
  const getHtml = () => {
    if (!HtmlConstructor) {
      const Document=getDocument();
      HtmlConstructor=makeConstructor(HTMLDocument,Document,Document.prototype,illegal);
      cssOriginDefine(realm,'htmlPrototype',{__proto__:null,value:HtmlConstructor.prototype,configurable:true});
    }
    return HtmlConstructor;
  };
  const getXml = () => {
    if (!XmlConstructor) {
      const Document=getDocument();
      XmlConstructor=makeConstructor(XMLDocument,Document,Document.prototype,illegal);
      cssOriginDefine(realm,'xmlPrototype',{__proto__:null,value:XmlConstructor.prototype,configurable:true});
    }
    return XmlConstructor;
  };
  const getParser = () => {
    if (!ParserConstructor) ParserConstructor=makeConstructor(DOMParser,Function.prototype,Object.prototype,(_args,target) => {
      const parser=realmConstruct(DOMParser,[],target);
      cssOriginApply(realmSet,parserTextRealms,[parser,realm]);
      return parser;
    });
    return ParserConstructor;
  };
  const getTokenList=()=>TokenListConstructor??(TokenListConstructor=makeConstructor(DOMTokenList,tokenListFunctionPrototype,tokenListObjectPrototype,illegal));
  for(const [name,get] of [['textPrototype',getText],['cdataPrototype',getCdata],['documentPrototype',getDocument],['htmlPrototype',getHtml],['xmlPrototype',getXml],['tokenListPrototype',getTokenList]]) {
    cssOriginDefine(realm,name,{__proto__:null,configurable:true,get(){return get().prototype;}});
  }
  assignDocumentTextRealm(document, realm);
  applyExistingNodeRealm(document,realm);
  return {get Range(){return getRange();},get Comment(){return getComment();},get DOMTokenList(){return getTokenList();},constructorFor(Type){return cssOriginApply(cssOriginHas,nodeTypeSet,[Type])?getScoped(Type):null;},get HTMLDirectoryElement(){return getLegacy(HTMLDirectoryElement);}, get HTMLFontElement(){return getLegacy(HTMLFontElement);},
    get HTMLFrameElement(){return getLegacy(HTMLFrameElement);},get HTMLFrameSetElement(){return getLegacy(HTMLFrameSetElement);},
    get HTMLParamElement(){return getLegacy(HTMLParamElement);},get HTMLUnknownElement(){return getLegacy(HTMLUnknownElement);},get Text(){return getText();},get CDATASection(){return getCdata();},get Document(){return getDocument();},
    get HTMLDocument(){return getHtml();},get XMLDocument(){return getXml();},get DOMParser(){return getParser();},setWindow(window){realm.window=window;}};
}
export function readNodeCreationWindow(node) { return nodeCreationRealm(node)?.window ?? null; }
// The document's private realm owns this exact Node constructor.
export function bindDocumentRealmTypeError(document,Constructor){
  const realm=isRuntimeDocument(document)?nodeCreationRealm(document):null;
  if(!realm||typeof Constructor!=='function')throw new realmTypeError('Invalid realm intrinsic');
  realm.typeErrorConstructor=Constructor;
}
export function readDocumentNodeConstructor(document) { return isRuntimeDocument(document) ? nodeCreationRealm(document)?.nodeConstructor() ?? null : null; }
// Runtime imports use native brands even when a window owns the visible prototype.
for (const [constructor, brand] of [[Text,isRuntimeText], [CDATASection,runtimeCdataBrand],
  [Document,isRuntimeDocument], [HTMLDocument,isHtmlDocument], [XMLDocument,runtimeXmlBrand],
  [DOMTokenList,value=>cssOriginApply(controlStateGet,classListOwners,[value])!==undefined]]) {
  cssOriginDefine(constructor, Symbol.hasInstance, {__proto__:null,configurable:true,value:function (value) {
    return this === constructor ? brand(value) : cssOriginApply(realmHasInstance, this, [value]);
  }});
}

// Module constructors also recognize real nodes with a Window-owned prototype.
// Keep ordinary membership (including prototype-only objects) unchanged.
for(const [constructor,brand] of [[Node,cssNativeNodeBrand],[Element,cssNativeElementBrand],[Attr,value=>cssOriginApply(namespaceAttrHas,attrState,[value])]]) {
  cssOriginDefine(constructor,Symbol.hasInstance,{__proto__:null,configurable:true,value:function(value){
    return this===constructor&&brand(value)||cssOriginApply(realmHasInstance,this,[value]);
  }});
}

function realmDescriptorMatches(current,original) {
  return !!current && current.value === original.value && current.get === original.get && current.set === original.set &&
    current.writable === original.writable && current.enumerable === original.enumerable && current.configurable === original.configurable;
}
// CSS reads private focus state and never calls focus/blur or extra symbol hooks.
// Keep strict realm certification for all other consumers.
function cssFocusPrototypeKeys(target,keys) {
  for(const key of realmKeys(target))if(typeof key==='string'&&treeIndexOf(keys,key)<0)return false;
  return true;
}
function cssFocusPrototypeShape(record) {
  const keys=record.template.keys, target=record.target;
  if (realmPrototypeOf(target)!==record.parent) return false;
  if(!cssFocusPrototypeKeys(target,keys))return false;
  for (const key of keys) {
    if (key==='focus' || key==='blur') continue;
    const current=cssOriginDescriptor(target,key);
    const original=key==='constructor'?record.constructorDescriptor:record.template.descriptors[key];
    if(current)realmSetPrototype(current,null);
    if(!realmDescriptorMatches(current,original))return false;
  }
  return true;
}
export function nativeCssCaptureRealmPrototype(value) {
  const strict=nativeCssTextRealmPrototype(value);
  if(strict)return strict;
  const record=cssOriginApply(realmGet,textRealmPrototypes,[value]);
  if(!record || record.canonical!==HTMLElement.prototype || !cssFocusPrototypeShape(record))return null;
  return record.canonical;
}
export function nativeCssTextRealmPrototype(value) {
  const record=cssOriginApply(realmGet,textRealmPrototypes,[value]);
  if (!record) return null;
  if (record.state.dirty) {
    const keys=record.template.keys;
    if (realmPrototypeOf(record.target) !== record.parent || realmKeys(record.target).length !== keys.length) return null;
    for (let i=0;i<keys.length;i++) {
      const current=cssOriginDescriptor(record.target,keys[i]), original=keys[i] === 'constructor' ? record.constructorDescriptor : record.template.descriptors[keys[i]];
      if (current) realmSetPrototype(current,null);
      if (!realmDescriptorMatches(current,original)) return null;
    }
    record.state.dirty=false;
  }
  return record.canonical;
}

// XPath reads private topology and values, never public node accessors.
const xpathTickets=new WeakMap(),xpathDocumentIds=new WeakMap(),xpathSlice=String.prototype.slice;let xpathDocumentId=0;
function xpathTicket(node){return cssOriginApply(documentBaseMapGet,xpathTickets,[node]);}
function xpathOwner(node){const ticket=xpathTicket(node);if(!ticket&&!cssNativeNodeBrand(node))throw xpathError('TypeError','Expected Node');const owner=ticket?privateOwner(ticket.owner):isRuntimeDocument(node)?node:privateOwner(node);if(!isRuntimeDocument(owner))throw xpathError('TypeError','Node has no genuine owner document');return owner;}
function xpathOwnData(row,key){const descriptor=cssOriginDescriptor(row,key);if(descriptor&&!namespaceHasOwn(descriptor,'value'))throw xpathError('TypeError','Invalid XPath attribute storage');return descriptor?.value;}
function xpathAttributeNamespace(row){return xpathOwnData(row,'namespace')??(xpathOwnData(row,'prefix')==='xlink'?'http://www.w3.org/1999/xlink':null);}
function xpathAttributeInfo(row){
  const name=xpathOwnData(row,'name'),prefix=xpathOwnData(row,'prefix')??'',namespace=xpathAttributeNamespace(row);
  if(typeof name!=='string'||typeof prefix!=='string'||namespace!=null&&typeof namespace!=='string')throw xpathError('TypeError','Invalid attribute storage');
  return [2,prefix?prefix+':'+name:name,name,namespace,prefix||null];
}
function xpathElementNamespace(short) {
 return short===''?HTML_NS:short==='svg'?SVG_NS:short==='math'?MATHML_NS:short.length>3?cssOriginApply(xpathSlice,short,[3]):null;
}
function xpathElementInfo(node) {
 const name=formControlName(node),prefix=privateElementPrefix(node),short=collectionElementNamespace(node);
 if(typeof name!=='string'||typeof short!=='string'||prefix!==null&&typeof prefix!=='string')throw xpathError('TypeError','Invalid element metadata');
 return [1,prefix?prefix+':'+name:name,name,xpathElementNamespace(short),prefix];
}
function xpathNodeInfo(node){
  const ticket=xpathTicket(node);if(ticket)return xpathAttributeInfo(ticket.row);
  if(!cssNativeNodeBrand(node))throw xpathError('TypeError','Expected Node');
  if(cssNativeElementBrand(node))return xpathElementInfo(node);
  if(cssOriginApply(namespaceAttrHas,attrState,[node])){const state=attributeState(node);return [2,attributeStateName(state),state.localName,state.namespace,state.prefix||null];}
  return xpathOtherNodeInfo(node);
}
function xpathOtherNodeInfo(node) {
  if(isRuntimeDocument(node))return [9,'#document','',null,null];
  if(isRuntimeFragment(node))return [11,'#document-fragment','',null,null];
  if(isDocumentType(node))return [10,privateDoctypeIdentity(node).name,'',null,null];
  if(runtimePiBrand(node))return [7,privatePiTarget(node),'',null,null];
  if(runtimeCommentBrand(node))return [8,'#comment','',null,null];
  if(isRuntimeText(node))return runtimeCdataBrand(node)?[4,'#cdata-section','',null,null]:[3,'#text','',null,null];
  throw xpathError('NotSupportedError','Unsupported XPath node');
}
function xpathNodeValue(node){
 const ticket=xpathTicket(node);
 if(ticket){const value=xpathOwnData(ticket.row,'value');if(typeof value!=='string')throw xpathError('TypeError','Invalid attribute value');return value;}
 if(cssOriginApply(namespaceAttrHas,attrState,[node])){const value=xpathOwnData(attributeState(node).source,'value');if(typeof value!=='string')throw xpathError('TypeError','Invalid attribute value');return value;}
 return isCharacterData(node)?privateCharacterDataValue(node):'';
}
function xpathAttributes(node){
 const result=cssSetPrototype([],null);if(!cssNativeElementBrand(node))return result;
 const rows=ensureElementAttributes(node);
 for(let i=0;i<rows.length;i++){
  const row=rows[i];if(xpathAttributeNamespace(row)==='http://www.w3.org/2000/xmlns/')continue;
  const ticket={__proto__:null};cssOriginApply(documentBaseMapSet,xpathTickets,[ticket,{__proto__:null,owner:node,row}]);result[result.length]=ticket;
 }
 return result;
}
function xpathAnchor(node){if(cssOriginApply(namespaceAttrHas,attrState,[node]))return attributeOwner(attributeState(node))??node;return node;}
function xpathMaterialize(node){const ticket=xpathTicket(node);return ticket?attributeSnapshot(ticket.owner,ticket.row):node;}
installXPathReaders({
 document:isRuntimeDocument,info:xpathNodeInfo,owner:xpathOwner,parent:privateParent,children:internalChildren,attributes:xpathAttributes,value:xpathNodeValue,error:domError,
 anchor:xpathAnchor,shadow:isRuntimeShadowRoot,materialize:xpathMaterialize,
 same:(candidate,node)=>{const ticket=xpathTicket(candidate);return ticket?cssOriginApply(namespaceAttrHas,attrState,[node])&&attributeState(node).source===ticket.row:candidate===node;},
 window:node=>nodeCreationRealm(node)?.window??null,
 stamp:node=>{const doc=xpathOwner(node);let id=cssOriginApply(documentBaseMapGet,xpathDocumentIds,[doc]);if(id===undefined){id=++xpathDocumentId;cssOriginApply(documentBaseMapSet,xpathDocumentIds,[doc,id]);}return id+':'+(privateVersion(doc)??0);},
});

for(const key of ['evaluate','createExpression','createNSResolver'])cssOriginDefine(Document.prototype,key,{__proto__:null,...cssOriginDescriptor(Document.prototype,key),enumerable:true});

for(const name of ['focus','blur','inert']) cssOriginDefine(HTMLElement.prototype,name,cssOriginDescriptor(Element.prototype,name));
for(const name of ['START_TO_START','START_TO_END','END_TO_END','END_TO_START']) cssOriginDefine(Range.prototype,name,{value:Range[name],enumerable:true});
for (const Type of [Node, CharacterData, DocumentType, Element, Attr, ShadowRoot, Range, NodeIterator]) cssOriginDefine(Type,'length',{value:0,configurable:true});
for (const Type of [...nodeRealmTypes, DOMImplementation, DOMParser, XMLSerializer, MutationObserver, MutationRecord, Range, AbstractRange, NodeRange, StaticRange, OpaqueRange, NodeIterator, TreeWalker, DOMTokenList]) {
  const brand=Type===Document||Type===HTMLDocument||Type===XMLDocument?isRuntimeDocument:Type===Range?value=>cssOriginApply(rangeWeakGet,rangeStates,[value])!==undefined:nodeRealmTypes.includes(Type)?Type===Element?isRuntimeElement:Type===Text?isRuntimeText:Type===Comment?value=>cssNativeNodeBrand(value)&&runtimeCommentBrand(value):cssNativeNodeBrand:null;
  exposeInterface(Type,Type.name,brand);
}
for(const [Type,names] of [[Document,['prepend','append','replaceChildren']],[DocumentType,['before','after','replaceWith','remove']],[DocumentFragment,['prepend','append','replaceChildren']],[Element,['prepend','append','replaceChildren','before','after','replaceWith','remove','slot']],[CharacterData,['before','after','replaceWith','remove']]]) {
  const values=Object.create(null); for(const name of names)values[name]=true;
  cssOriginDefine(Type.prototype,Symbol.unscopables,{value:values,configurable:true});
}
// Capture interface templates before any guest can edit shared raw prototypes.
const selectorDocumentIdLookup=Document.prototype.getElementById,selectorDocumentAnchors=Document.prototype.getElementsByTagName;
// Canonical operations also enter their own realm when called from a guest callback.
for(const Type of [Element,DocumentFragment,Document])for(const name of selectorOperationNames){
  const field=cssOriginDescriptor(Type.prototype,name);
  if(typeof field?.value==='function')cssOriginDefine(Type.prototype,name,{...field,value:scopedSelectorOperation(field.value,null)});
}
for(let i=0;i<nodeRealmTypes.length;i++) {
  const Type=nodeRealmTypes[i];
  captureRealmTemplate(Type,scopedRealmTemplates);
  cssOriginApply(realmSet,nodeRealmParents,[Type,realmPrototypeOf(Type.prototype)]);
}
captureRealmTemplate(DOMParser,scopedRealmTemplates);

// A frozen copy never exposes the mutable private identity record.
export function readPrivateDocumentTypeIdentity(node) {
  if (!isDocumentType(node)) return null;
  const identity = privateDoctypeIdentity(node);
  if (typeof identity.name !== 'string' || typeof identity.publicId !== 'string' || typeof identity.systemId !== 'string') throw new realmTypeError('Invalid doctype identity');
  return treeFreeze({__proto__:null,name:identity.name,publicId:identity.publicId,systemId:identity.systemId,
    standardQuotes:documentUsesStandard(privateOwner(node),'xml-doctype-id-quotes')});
}
