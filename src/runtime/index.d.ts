// Types for `@miaskiewicz/turbo-dom/runtime` (src/runtime/index.mjs).
//
// The runtime classes implement the DOM's shape but are not the lib.dom classes, so
// they are typed loosely here (members are `any`); the entry points are typed exactly.

/** A parser binding (native napi, wasm, or an injected one). */
export interface ParserBinding {
  parse(html: string): unknown;
  parseBuffer(html: string): unknown;
  parseFragment(html: string, context?: string): unknown;
  /** XML capability is required by DOMParser for XML MIME types. */
  parseHtmlPiDocumentUnits?(source: Uint16Array): Uint32Array;
  parseHtmlPiFragmentUnits?(source: Uint16Array, quirks: boolean, formAncestor: boolean, contextName?: string, contextNamespace?: string, contextEncoding?: string | null): Uint32Array;
  parseHtmlPiFragment?(source: string, quirks: boolean, formAncestor: boolean, contextName?: string, contextNamespace?: string, contextEncoding?: string | null): ReturnType<NonNullable<ParserBinding['parseXml']>>;
  parseXml?(source: string): {
    nodes: Array<{parent: number; nodeType: number; name: string; namespace?: string | null; value: string; publicId: string; systemId: string; attributes: Array<{name: string; namespace?: string | null; value: string}>}>;
    declaration?: string | null;
    wellFormed: boolean;
  };
  /** Shared codec capability. Required for fatal decoding and ISO-2022-JP. */
  TextDecoderState?: new(label: Uint8Array) => {
    decode(bytes: Uint8Array, last: boolean, fatal: boolean): string | null | undefined;
  };
  [key: string]: unknown;
}

export type ParserMode = 'wasm' | 'native' | 'auto';

/** Rust result transport; native-state-v1 opts into its distinct callback protocol. */
export type CssResultProtocol = 'wire-v1' | 'native-state-v1';
/** Input transport; templates currently require Rust wire results. */
export type CssRequestProtocol = 'wire-v1' | 'context-template-v1' | 'native-assembly-v1';

export type CustomElementState = 'undefined' | 'failed' | 'uncustomized' | 'precustomized' | 'custom';

export type DomConformance = 'chrome' | 'chrome-158' | 'spec';
export type ChromeVersion = 158 | 'latest';
export interface DomConformanceProfile {
  readonly id: 'chrome-158' | 'spec';
  readonly mode: 'chrome' | 'spec';
  readonly chromeVersion: 158 | null;
  readonly recordedChromeVersion: '158.0.8127.88' | null;
  readonly baselineVersion: 158 | null;
}
export declare const LATEST_SUPPORTED_CHROME_VERSION: 158;
export declare const SUPPORTED_CHROME_VERSIONS: readonly [158];
export declare function resolveDomConformance(mode?: DomConformance, chromeVersion?: ChromeVersion): Readonly<DomConformanceProfile>;

export interface EnvironmentOptions {
  /** Genuine native Observable host, with scoped interfaces and EventTarget.when.
   * Omission enables it for ordinary Windows with an actual native parser and supported host.
   * WASM, injected parsers, owned global Windows and unavailable hosts keep the fallback.
   * False disables it. True requires a matching species-free payload and supported context;
   * otherwise throws NotSupportedError. */
  observable?: boolean;
  /** Per-environment policy. Omission/chrome selects the latest recorded supported profile. */
  domConformance?: DomConformance;
  /** With chrome or omitted mode: pinned major version or latest (currently158). */
  chromeVersion?: ChromeVersion;
  /** Experimental local opt-in for the independent Rust CSS capability. Defaults to js. */
  cssBackend?: 'js' | 'rust';
  /** Defaults to wire-v1. native-state-v1 requires cssBackend: rust and its native capability. */
  cssResultProtocol?: CssResultProtocol;
  /** Defaults to wire-v1. Experimental protocols require Rust; context-template-v1 requires wire-v1 results. */
  cssRequestProtocol?: CssRequestProtocol;
  /** Per-environment DOM runtime. Defaults to js. The rust option requires a future Node browser-env binding. */
  domBackend?: 'js' | 'rust';
  /** Experimental HTMLCollection backend for this configured document only.
   * Auto uses the supported payload with a native parser; WASM/injected paths remain JS. */
  collectionBackend?: 'auto' | 'js' | 'native';
  /** Parser selection, applied process-wide before the first parse. */
  parser?: ParserMode;
  /** The document URL (default `http://localhost/`). */
  url?: string;
}

export interface Environment {
  /** Frozen resolved profile, independent of later option changes. */
  readonly conformance: Readonly<DomConformanceProfile>;
  /** The lazy window (globals are created on first access). */
  window: any;
  document: Document;
  /** The global names the tests have touched since the last reset. */
  touched: Set<string>;
  /** Every global name the window can provide. */
  globalKeys: string[];
  /** Re-point the document at a fresh (or new) parse and drop per-test state. */
  reset(html?: string): void;
}

export declare function createEnvironment(html?: string, options?: EnvironmentOptions): Environment;

/** Top-level XML document ingress (XML / XHTML / SVG). Parses through the same
 * native XML parser that backs DOMParser.parseFromString and wraps the resulting
 * XMLDocument in a window. The accepted `contentType`s are `text/xml`,
 * `application/xml`, `application/xhtml+xml`, and `image/svg+xml`. */
export declare function createXmlEnvironment(xml: string, options?: EnvironmentOptions & { contentType?: 'text/xml' | 'application/xml' | 'application/xhtml+xml' | 'image/svg+xml' }): Environment;

/** Inject a ready parser binding; `null` clears it. */
export declare function setParser(binding: ParserBinding | null): void;
/** Force a parser mode; `null` consults the environment again. */
export declare function setParserMode(mode: ParserMode | null): void;
export declare function getParser(): ParserBinding;

/** Install a virtual clock (milliseconds); anything but a function restores the real one. */
export declare function setClock(fn: (() => number) | null): void;

/**
 * Install a compiler that turns on<type>="..." content attribute strings into
 * real Functions in the embedder's own realm (e.g. a vm context's global
 * scope), so inline handler bodies can read the embedder's globals. The
 * compiler receives (source, element, type) and returns a Function or null.
 */
export declare function setInlineEventHandlerCompiler(document: unknown, compiler: ((source: string, element: unknown, type: string) => (((event: Event) => unknown) | null)) | null): void;

/**
 * Install a per-Document hyperlink activation host that runs when an anchor
 * or area element with an href attribute is activated. createEnvironment
 * installs a default that writes location.hash for same-document fragment
 * navigation.
 */
export declare function setHyperlinkActivationHost(document: unknown, handler: ((element: unknown, event: Event) => void) | null): void;

export declare function customElementState(el: unknown): CustomElementState;
/** Record an element's custom element state; returns whether it changed. */
export declare function setCustomElementState(el: unknown, state: CustomElementState): boolean;

/** Parse an HTML string into a new Document. */
export declare function parseDocument(html: string): Document;

export declare const ELEMENT_NODE: 1;
export declare const TEXT_NODE: 3;
export declare const CDATA_SECTION_NODE: 4;
export declare const PROCESSING_INSTRUCTION_NODE: 7;
export declare const COMMENT_NODE: 8;
export declare const DOCUMENT_NODE: 9;
export declare const DOCUMENT_TYPE_NODE: 10;
export declare const DOCUMENT_FRAGMENT_NODE: 11;

export declare class Event {
  constructor(type: string, init?: { bubbles?: boolean; cancelable?: boolean; composed?: boolean });
  readonly type: string;
  [key: string]: any;
}
export declare class CustomEvent<T = any> extends Event {
  constructor(type: string, init?: { bubbles?: boolean; cancelable?: boolean; composed?: boolean; detail?: T });
  readonly detail: T;
}

export declare class Node {
  readonly nodeType: number;
  readonly nodeName: string;
  [key: string]: any;
}
export declare class Attr extends Node { private constructor(); readonly name: string; readonly localName: string; readonly prefix: string | null; readonly namespaceURI: string | null; readonly ownerElement: Element | null; value: string; }
declare class CharacterData extends Node {}
export declare class Text extends CharacterData {}
export declare class CDATASection extends Text { private constructor(); }
export declare class Comment extends CharacterData {}
export declare class ProcessingInstruction extends CharacterData { private constructor(); readonly target: string; }
export declare class DocumentType extends Node {}
export interface CheckVisibilityOptions {
  checkOpacity?: boolean;
  checkVisibilityCSS?: boolean;
  contentVisibilityAuto?: boolean;
  opacityProperty?: boolean;
  visibilityProperty?: boolean;
}
export declare class Element extends Node {
  hasAttributes(): boolean;
  /** Throws when automatic skipped-content state is required but unavailable. */
  checkVisibility(options?: CheckVisibilityOptions): boolean;
}
export declare class HTMLElement extends Element { private constructor(); }
export declare class HTMLHeadingElement extends HTMLElement { private constructor(); }
export declare class HTMLHtmlElement extends HTMLElement { private constructor(); }
export declare class HTMLBodyElement extends HTMLElement { private constructor(); }
export declare class HTMLDivElement extends HTMLElement { private constructor(); }
export declare class DOMTokenList implements Iterable<string> {
  private constructor(); readonly length: number; value: string; readonly [index: number]: string;
  item(index: number): string | null; contains(token: string): boolean; add(...tokens: string[]): void; remove(...tokens: string[]): void;
  toggle(token: string, force?: boolean): boolean; replace(token: string, newToken: string): boolean; supports(token: string): boolean;
  keys(): IterableIterator<number>; values(): IterableIterator<string>; entries(): IterableIterator<[number,string]>;
  forEach(callback: (value: string,index: number,list: DOMTokenList) => void,thisArg?: unknown): void; [Symbol.iterator](): IterableIterator<string>;
}
export declare class HTMLAnchorElement extends Element { private constructor(); readonly relList: DOMTokenList; }
export declare class HTMLAreaElement extends Element { private constructor(); readonly relList: DOMTokenList; }
export declare class HTMLLinkElement extends Element { private constructor(); readonly relList: DOMTokenList; readonly sizes: DOMTokenList; }
export declare class HTMLIFrameElement extends Element { private constructor(); readonly sandbox: DOMTokenList; }
export declare class HTMLOutputElement extends Element { private constructor(); readonly htmlFor: DOMTokenList; }
export declare class HTMLDirectoryElement extends Element { private constructor(); }
export declare class HTMLFontElement extends Element { private constructor(); }
export declare class HTMLFrameElement extends Element { private constructor(); }
export declare class HTMLFrameSetElement extends Element { private constructor(); }
export declare class HTMLParamElement extends Element { private constructor(); }
export declare class HTMLUnknownElement extends Element { private constructor(); }
export declare class HTMLFormElement extends Element { private constructor(); readonly relList: DOMTokenList; }
export declare class HTMLLabelElement extends Element { private constructor(); htmlFor: string; }
export declare class HTMLScriptElement extends Element { private constructor(); htmlFor: string; }
export declare class HTMLTemplateElement extends Element { private constructor(); htmlFor: string; }
export interface HTMLCollectionOf<T extends Element> extends Iterable<T> { readonly length: number; readonly [index: number]: T; item(index: number): T | null; namedItem(name: string): T | null; }
export declare class HTMLTableElement extends Element { private constructor(); readonly tBodies: HTMLCollectionOf<HTMLTableSectionElement>; readonly rows: HTMLCollectionOf<HTMLTableRowElement>; deleteRow(index: number): void; }
export declare class HTMLTableSectionElement extends Element { private constructor(); readonly rows: HTMLCollectionOf<HTMLTableRowElement>; }
export declare class HTMLTableRowElement extends Element { private constructor(); readonly cells: HTMLCollectionOf<HTMLTableCellElement>; }
export declare class HTMLTableCellElement extends Element { private constructor(); }
export declare class SVGElement extends Element {}
export declare class SVGAElement extends SVGElement { private constructor(); readonly relList: DOMTokenList; }
export declare class MathMLElement extends Element {}
export declare class DocumentFragment extends Node {}
export declare class ShadowRoot extends DocumentFragment {}
export interface XPathSupport {
  readonly available: boolean;
  readonly backend: 'node-private-context' | null;
  readonly reason: string | null;
  readonly nodeLimit: 4096; readonly depthLimit: 128;
  readonly valueByteLimit: 1048576; readonly operationLimit: 200000; readonly deadlineMs: 1000;
}
export declare function getXPathSupport(): XPathSupport;
export type XPathNSResolver = ((prefix: string) => string | null) | { lookupNamespaceURI(prefix: string): string | null };
export interface XPathResult {
  readonly resultType: number;
  readonly numberValue: number; readonly stringValue: string; readonly booleanValue: boolean;
  readonly singleNodeValue: Node | null;
  readonly snapshotLength: number; readonly invalidIteratorState: boolean;
  iterateNext(): Node | null; snapshotItem(index: number): Node | null;
}
export interface XPathExpression { evaluate(context: Node, type?: number, result?: XPathResult | null): XPathResult; }
export interface XPathEvaluator {
  evaluate(expression: string, context: Node, resolver?: XPathNSResolver | null, type?: number, result?: XPathResult | null): XPathResult;
  createExpression(expression: string, resolver?: XPathNSResolver | null): XPathExpression;
  createNSResolver(node: Node): Node;
}
export declare class Document extends Node {
  constructor();
  readonly contentType: string;
  readonly implementation: DOMImplementation;
  createProcessingInstruction(target: string, data: string): ProcessingInstruction;
  evaluate(expression: string, context: Node, resolver?: XPathNSResolver | null, type?: number, result?: XPathResult | null): XPathResult;
  createExpression(expression: string, resolver?: XPathNSResolver | null): XPathExpression;
  createNSResolver(node: Node): Node;
}

export declare class HTMLDocument extends Document { private constructor(); }
export declare class XMLDocument extends Document { private constructor(); }
export declare class DOMImplementation {
  private constructor();
  createDocument(namespace: string | null, qualifiedName: string | null, doctype?: DocumentType | null): XMLDocument;
  createDocumentType(name: string, publicId: string, systemId: string): DocumentType;
  createHTMLDocument(title?: string): Document;
  hasFeature(): boolean;
}

export declare class DOMParser {
  parseFromString(str: string, type?: string): Document;
}
export declare class XMLSerializer {
  serializeToString(node: Node): string;
}
interface NodeListOf<T extends Node> extends Iterable<T> { readonly length: number; readonly [index: number]: T; item(index: number): T | null; }
export declare class MutationRecord {
  private constructor();
  readonly type: 'attributes' | 'characterData' | 'childList';
  readonly target: Node;
  readonly addedNodes: NodeListOf<Node>;
  readonly removedNodes: NodeListOf<Node>;
  readonly previousSibling: Node | null;
  readonly nextSibling: Node | null;
  readonly attributeName: string | null;
  readonly attributeNamespace: string | null;
  readonly oldValue: string | null;
}
export declare class MutationObserver {
  constructor(callback: (records: MutationRecord[], observer: MutationObserver) => void);
  observe(target: Node, options?: Record<string, unknown>): void;
  disconnect(): void;
  takeRecords(): MutationRecord[];
}

/** Callback-interface constants; not constructible and has no prototype. */
export declare const NodeFilter: {
  (): never;
  readonly name: 'NodeFilter';
  readonly length: 0;
  readonly FILTER_ACCEPT: 1;
  readonly FILTER_REJECT: 2;
  readonly FILTER_SKIP: 3;
  readonly SHOW_ALL: 4294967295;
  readonly SHOW_ELEMENT: 1;
  readonly SHOW_ATTRIBUTE: 2;
  readonly SHOW_TEXT: 4;
  readonly SHOW_CDATA_SECTION: 8;
  readonly SHOW_ENTITY_REFERENCE: 16;
  readonly SHOW_ENTITY: 32;
  readonly SHOW_PROCESSING_INSTRUCTION: 64;
  readonly SHOW_COMMENT: 128;
  readonly SHOW_DOCUMENT: 256;
  readonly SHOW_DOCUMENT_TYPE: 512;
  readonly SHOW_DOCUMENT_FRAGMENT: 1024;
  readonly SHOW_NOTATION: 2048;
};

/** Optional native Observable host support; this does not certify Window realm equivalence. */
export interface ObservableSupport {
  readonly available: boolean;
  readonly backend?: 'public-v8-promise-then';
  readonly reason?: string;
  readonly code?: string;
  readonly nodeAbi?: string;
  readonly target?: string;
}
export declare function getObservableSupport(): Readonly<ObservableSupport>;

/** Availability of the explicit local HTMLCollection prototype. No raw native operations. */
export interface CollectionHostSupport {
  readonly available: boolean;
  readonly backend?: 'public-v8-interceptors-v1';
  readonly nodeAbi?: '147';
  readonly target?: 'darwin-arm64';
  readonly nodeVersion?: '26.11.0';
  readonly v8Version?: '14.6.202.34-node.37';
  readonly interface?: 'HTMLCollection';
  readonly reason?: 'non-node-host' | 'prototype-target-unavailable' | 'native-api-invalid' | 'native-payload-unavailable';
}
export declare function getCollectionHostSupport(): Readonly<CollectionHostSupport>;
