import { retireCanvasDocument } from './canvas.mjs';
import { formValueString } from './form-intrinsics.mjs';
import {admitEnvironmentCreation} from './owned-global-window.mjs';
export {getCollectionHostSupport} from './collection-host.mjs';
import {setDocumentCollectionBackend} from './collections.mjs';
export {getXPathSupport} from './xpath.mjs';
export { getObservableSupport } from './observable.mjs';
export { NodeFilter } from './node-filter.mjs';
import { resolveDomConformance, validateDomConformance, setDocumentConformance } from './conformance.mjs';
import {validateCssRequestProtocol} from './css-request-protocol.mjs';
import {validateCssResultProtocol} from './css-result-protocol.mjs';
// turbo-dom test runtime — assembles Layers 1–5 into a jsdom-like environment.
//
//   import { createEnvironment } from './src/runtime/index.mjs';
//   const env = createEnvironment('<!doctype html><body><div id=app></div></body>');
//   env.window.document.querySelector('#app');
//   env.reset();                 // Layer 5: cheap per-file reset
//   env.reset('<body>next</body>');

import { Document, DOMParser, prepareHtmlPiDocumentUnits, loadHtmlDocument } from './dom.mjs';
import { initializeDocumentBase, refreshDocumentBase } from './url-reflection.mjs';
import { createWindow } from './window.mjs';
import { unpack } from './buffer.mjs';
import { getParser, setParserMode, parseBufferForRuntime, parserAllowsOptionalNativeHost } from './parser.mjs';

export {
  ELEMENT_NODE, TEXT_NODE, CDATA_SECTION_NODE, PROCESSING_INSTRUCTION_NODE, COMMENT_NODE, DOCUMENT_NODE, DOCUMENT_TYPE_NODE, DOCUMENT_FRAGMENT_NODE,
  Node, Attr, Text, CDATASection, Comment, ProcessingInstruction, DocumentType, Element, HTMLElement, DOMTokenList, HTMLAnchorElement, HTMLAreaElement, HTMLLinkElement, HTMLIFrameElement, HTMLHeadingElement, HTMLHtmlElement, HTMLBodyElement, HTMLDivElement, HTMLOutputElement, HTMLLabelElement, HTMLScriptElement, HTMLTemplateElement, HTMLFormElement, HTMLDirectoryElement, HTMLFontElement, HTMLFrameElement, HTMLFrameSetElement, HTMLParamElement, HTMLUnknownElement, HTMLTableElement, HTMLTableSectionElement, HTMLTableRowElement, HTMLTableCellElement, SVGElement, SVGAElement, MathMLElement, DocumentFragment, ShadowRoot,
  DOMParser, XMLSerializer, MutationObserver, MutationRecord, Document, HTMLDocument, XMLDocument, DOMImplementation, Event, CustomEvent, parseDocument,
} from './dom.mjs';

// Custom element state seam (public API): the state behind `:defined` (custom-elements.mjs),
// for embedders that upgrade elements themselves — the JS twin of the Rust engine's
// Tree::custom_element_state / set_custom_element_state.
export { customElementState, setCustomElementState } from './custom-elements.mjs';

// Parser-selection seam (public API): inject a ready binding for a node-free host,
// or force 'wasm' | 'native' | 'auto'. See parser.mjs.
export { setParser, setParserMode, getParser } from './parser.mjs';

// Clock seam (public API): install a virtual clock so time-gated rAF loops (MUI
// transitions) terminate under a synchronous timer-drain render tier. See window.mjs.
export { setClock } from './window.mjs';

// Parse cache: the SoA buffer is READ-ONLY (every mutation goes to a Document's
// own __kids/__attrs/__cache overlay, never the buffer), so the same buffer can
// back many Documents. Test suites call setup with the SAME html per file
// (usually the empty default) → parse once, reuse for every file, skipping the
// native parse + boundary marshaling entirely. Bounded (fixtures are few).
const __parseCache = new Map();
const __PARSE_CACHE_MAX = 64;
let __parseCacheMRU; // last (most-recently-used) key — skip the LRU re-insert when unchanged
function parseBufferCached(html, preferCombinedNative = false) {
  const hit = __parseCache.get(html);
  if (hit !== undefined) {
    // LRU bump: re-insert so this entry is most-recently-used (Map keeps order).
    // Skip the delete+set entirely when this key is ALREADY the MRU — the common
    // case for a suite that reuses one shell HTML across every file.
    if (html !== __parseCacheMRU) { __parseCache.delete(html); __parseCache.set(html, hit); __parseCacheMRU = html; }
    return hit;
  }
  let soa = parseBufferForRuntime(html, preferCombinedNative);
  // Unpack the packed blob into typed-array views ONCE here, not per Document in
  // every Buffer ctor — the views are read-only over the shared immutable buffer,
  // so all Documents backed by this cached soa reuse them (no re-unpack per file).
  if (soa.packed) soa = unpack(soa);
  // Evict the single oldest entry, not the whole cache — a suite with >64 distinct
  // shells should keep its hot fixtures warm, not thrash every one cold on overflow.
  if (__parseCache.size >= __PARSE_CACHE_MAX) __parseCache.delete(__parseCache.keys().next().value);
  __parseCache.set(html, soa);
  __parseCacheMRU = html;
  return soa;
}

// Declarative Shadow DOM: promote every `<template shadowrootmode="open|closed">`
// into a real ShadowRoot on its parent (content moved in, template removed). This
// is a DOM walk, so it's gated by a cheap substring check on the HTML source in
// createEnvironment/reset — a document with no declarative shadow root pays
// nothing (the walk never runs).
function promoteDeclarativeShadowRoots(document) {
  for (const tpl of Array.from(document.getElementsByTagName('template'))) {
    const mode = tpl.getAttribute('shadowrootmode');
    if (mode !== 'open' && mode !== 'closed') continue;
    const host = tpl.parentNode;
    if (!host || host.nodeType !== 1 || host.__shadow) continue;
    const root = host.attachShadow({ mode, delegatesFocus: tpl.hasAttribute('shadowrootdelegatesfocus') });
    if (tpl.content) for (const c of tpl.content.__children().slice()) root.appendChild(c);
    host.removeChild(tpl);
  }
}

function validateCssBackend(backend) {
  if (backend !== 'js' && backend !== 'rust') throw new TypeError('turbo-dom: cssBackend must be "js" or "rust"');
}

function environmentBackendOptions(options) {
  const { domBackend = 'js', cssBackend = 'js', cssResultProtocol = 'wire-v1', cssRequestProtocol = 'wire-v1' } = options;
  validateCssBackend(cssBackend);
  validateCssResultProtocol(cssBackend,cssResultProtocol);
  validateCssRequestProtocol(cssBackend,cssRequestProtocol,cssResultProtocol);
  return {domBackend,cssBackend};
}

export function createEnvironment(html = '<!doctype html><html><head></head><body></body></html>', options = {}) {
  admitEnvironmentCreation();
  const mode = validateDomConformance(options.domConformance, options.chromeVersion);
  const profile = resolveDomConformance(mode);
  const {domBackend,cssBackend}=environmentBackendOptions(options);
  if (domBackend === 'rust') throw new Error('turbo-dom: domBackend "rust" requires a Node browser-env binding, which this build does not include');
  if (domBackend !== 'js') throw new TypeError('turbo-dom: domBackend must be "js" or "rust"');

  // Optional parser selection: options.parser === 'wasm' | 'native' | 'auto'. Applied
  // before the first parse below; process-global (the parser binding is a singleton),
  // so the last mode set wins. Embedders wanting a fully node-free path inject a
  // binding via setParser()/globalThis.__TURBO_DOM_PARSER__ instead.
  if (options.parser) setParserMode(options.parser);

  // Layer 1: native parse → immutable SoA buffer (typed arrays, one boundary copy).
  let currentHtml = formValueString(html);
  let exact = prepareHtmlPiDocumentUnits(currentHtml, cssBackend !== 'js');
  let soa = parseBufferCached(currentHtml, cssBackend !== 'js');

  // Layer 2: Document over the buffer (nodes inflate lazily from the arrays).
  const document = new Document();
  setDocumentConformance(document, profile.id);
  const collectionBackend=options.collectionBackend??'auto';
  setDocumentCollectionBackend(document,collectionBackend,collectionBackend==='auto'&&parserAllowsOptionalNativeHost());
  // declarative shadow roots only when the source even mentions them (cheap gate)
  const maybePromote = () => { if (currentHtml.includes('shadowroot')) promoteDeclarativeShadowRoots(document); };
  loadHtmlDocument(document, soa, exact);
  maybePromote();

  // Layer 3: lazy window.
  const win = createWindow(document, options);
  if (exact) refreshDocumentBase(document); else initializeDocumentBase(document);

  return {
    window: win.window,
    document,
    get conformance() { return profile; },
    touched: win.touched,
    globalKeys: win.globalKeys,

    // Layer 5: arena-style reset. Re-point at the (re)parsed buffer, drop the
    // owned overlay + node cache + materialized globals. Class machinery stays warm.
    reset(nextHtml) {
      if (nextHtml !== undefined) {
        const source = formValueString(nextHtml), units = prepareHtmlPiDocumentUnits(source, cssBackend !== 'js'), parsed = parseBufferCached(source, cssBackend !== 'js');
        currentHtml = source; soa = parsed; exact = units;
      }
      retireCanvasDocument(document);
      loadHtmlDocument(document, soa, exact);       // drops __cache + __kids overlay, keeps the buffer if reused
      maybePromote();
      win.resetGlobals();
      if (exact) refreshDocumentBase(document); else initializeDocumentBase(document);
      document.__active = null;
      document.__cookieJar = null;
    },
  };
}

// Top-level XML document ingress for XML / XHTML / SVG fixtures. Uses the same
// native XML parser that backs DOMParser.parseFromString, then wraps the result
// in a window so WPT-style harnesses that open .xhtml / .svg / .xml top-level
// documents can run end to end (dom-wpt batch 6 + batch 8). The return shape
// mirrors createEnvironment's; reset() re-parses the stored source bytes.
const XML_INGRESS_CONTENT_TYPES = new Set(['text/xml','application/xml','application/xhtml+xml','image/svg+xml']);
function validateXmlContentType(contentType) {
  if (!XML_INGRESS_CONTENT_TYPES.has(contentType)) throw new TypeError(`turbo-dom: createXmlEnvironment contentType must be one of text/xml / application/xml / application/xhtml+xml / image/svg+xml, got ${contentType}`);
  return contentType;
}
function xmlEnvironmentDocument(source, contentType, profile, collectionBackend) {
  const document = new DOMParser().parseFromString(source, contentType);
  setDocumentConformance(document, profile.id);
  setDocumentCollectionBackend(document, collectionBackend, collectionBackend === 'auto' && parserAllowsOptionalNativeHost());
  return document;
}
export function createXmlEnvironment(xml, options = {}) {
  admitEnvironmentCreation();
  const contentType = validateXmlContentType(options.contentType ?? 'application/xml');
  const mode = validateDomConformance(options.domConformance, options.chromeVersion);
  const profile = resolveDomConformance(mode);
  const {domBackend,cssBackend} = environmentBackendOptions(options);
  if (domBackend !== 'js') throw new TypeError(`turbo-dom: createXmlEnvironment supports only domBackend "js" (got ${domBackend})`);
  if (options.parser) setParserMode(options.parser);
  const collectionBackend = options.collectionBackend ?? 'auto';

  let currentXml = formValueString(xml);
  let document = xmlEnvironmentDocument(currentXml, contentType, profile, collectionBackend);
  const win = createWindow(document, { ...options, cssBackend });
  refreshDocumentBase(document);

  return {
    window: win.window,
    get document() { return document; },
    get conformance() { return profile; },
    touched: win.touched,
    globalKeys: win.globalKeys,
    reset(nextXml) {
      if (nextXml !== undefined) currentXml = formValueString(nextXml);
      retireCanvasDocument(document);
      document = xmlEnvironmentDocument(currentXml, contentType, profile, collectionBackend);
      win.resetGlobals(document);
      refreshDocumentBase(document);
    },
  };
}

export { resolveDomConformance, LATEST_SUPPORTED_CHROME_VERSION, SUPPORTED_CHROME_VERSIONS } from './conformance.mjs';
