import {readWindowDocumentURL,resolveWindowDocumentURL,anyPendingWindowDocumentURL} from './window-url-state.mjs';
import {isNativeCssNode, privateBaseOwner, privateBaseChildren, privateBaseRoot, privateBaseChildrenEmpty, privateBaseLeaf, privateBaseInitialNoBase,privateBaseElement,privateBaseShadowRoot,privateBaseShadowHost,privateBaseShadowDocument,readPrivateElementPlainAttribute} from './dom.mjs';
// A base element reflects href against the current document URL, but the
// document uses the URL frozen at the base element's lifecycle boundary.
const URLParser = globalThis.URL;
const apply = Reflect.apply;
const baseWeakGet = WeakMap.prototype.get, baseWeakSet = WeakMap.prototype.set, baseWeakDelete = WeakMap.prototype.delete;
const baseIsArray = Array.isArray, baseRegexTest = RegExp.prototype.test;
const baseURLHref = URLParser && Object.getOwnPropertyDescriptor(URLParser.prototype, 'href')?.get;
const baseURLProtocol = URLParser && Object.getOwnPropertyDescriptor(URLParser.prototype, 'protocol')?.get;
let treeIntrinsics = null;
// Supplied only when the DOM host has installed its private tree accessors.
export function installDocumentBaseTreeIntrinsics(intrinsics) {
  if (intrinsics !== null && (!intrinsics || typeof intrinsics.owner !== 'function' || typeof intrinsics.children !== 'function' || typeof intrinsics.root !== 'function' || typeof intrinsics.documentURL !== 'function')) throw new TypeError('Incomplete private document base provider');
  treeIntrinsics = intrinsics === null ? null : {__proto__: null, owner: intrinsics.owner, children: intrinsics.children, root: intrinsics.root, documentURL: intrinsics.documentURL};
}
// The DOM module may install these before this module finishes cycle initialization.
var baseChildren, baseRoot, baseAttribute, isBaseElement, baseShadowRoot, baseShadowHost, baseShadowDocument;
export function installDocumentBaseIntrinsics(children, root, attribute, isBase, shadowRoot, shadowHost, shadowDocument) {
  baseChildren = children;
  baseRoot = root;
  baseAttribute = attribute;
  isBaseElement = isBase;
  baseShadowRoot = shadowRoot;
  baseShadowHost = shadowHost;
  baseShadowDocument = shadowDocument;
}
function baseElement(node) { return isNativeCssNode(node) ? privateBaseElement(node) : isBaseElement(node); }
function shadowRootOf(node) { return isNativeCssNode(node) ? privateBaseShadowRoot(node) : baseShadowRoot(node); }
function shadowHostOf(node) { return isNativeCssNode(node) ? privateBaseShadowHost(node) : baseShadowHost(node); }
function shadowDocumentOf(doc) { return isNativeCssNode(doc) ? privateBaseShadowDocument(doc) : baseShadowDocument(doc); }
function readBaseAttribute(node) { return isNativeCssNode(node) ? readPrivateElementPlainAttribute(node,'href') : apply(baseAttribute,node,['href']); }
function baseOwner(node) { return isNativeCssNode(node) ? privateBaseOwner(node) : treeIntrinsics ? treeIntrinsics.owner(node) : node.ownerDocument; }
function children(node) { return isNativeCssNode(node) ? privateBaseChildren(node) : treeIntrinsics ? treeIntrinsics.children(node) : apply(baseChildren, node, []); }
function rootOf(node) { return isNativeCssNode(node) ? privateBaseRoot(node) : treeIntrinsics ? treeIntrinsics.root(node) : apply(baseRoot, node, []); }

export function documentURL(doc) {
  if (isNativeCssNode(doc)) return resolveWindowDocumentURL(doc);
  return treeIntrinsics ? treeIntrinsics.documentURL(doc) : doc.defaultView?.location?.href || 'about:blank';
}

function parseURL(value, base) {
  try { return new URLParser(value, base); } catch { return null; }
}

const documentBases = new WeakMap(), documentBaseOverrides = new WeakMap();
export function cloneXmlDocumentBase(source, target) {
  apply(baseWeakSet, documentBaseOverrides, [target, documentBaseURL(source)]);
}
export function privateDocumentURL(doc) { return readWindowDocumentURL(doc); }

// Walk a private indexed stack: no page-provided Array iterator runs during notification.
function firstBase(node, hrefOnly) {
  const stack = {__proto__: null, length: 0};
  const initial = children(node);
  for (let i = initial.length - 1; i >= 0; i--) stack[stack.length++] = initial[i];
  while (stack.length) {
    const at = --stack.length, current = stack[at]; delete stack[at];
    if (baseElement(current) && (!hrefOnly || readBaseAttribute(current) !== null)) return current;
    if (baseChildrenEmpty(current)) continue;
    const kids = children(current);
    for (let i = kids.length - 1; i >= 0; i--) stack[stack.length++] = kids[i];
  }
  return null;
}

// Light selection and shadow-including lifecycle detection have different scopes.
function baseChildrenEmpty(node) {
  if (isNativeCssNode(node)) return privateBaseChildrenEmpty(node);
  if (treeIntrinsics) return false;
  return node.__kids === null && (node.__idx < 0 || !node.ownerDocument.__buf.soa.tagNames.includes('base'));
}
function connectedBaseMutation(node) {
  const doc = baseOwner(node);
  let root = rootOf(node);
  while (root !== doc) {
    const host = shadowHostOf(root);
    if (!host) return false;
    root = rootOf(host);
  }
  return true;
}
function containsChangedBase(node) {
  const stack = {__proto__: null, length: 1, 0: node};
  while (stack.length) {
    const at = --stack.length, current = stack[at]; delete stack[at];
    if (baseElement(current)) return true;
    const shadow = shadowRootOf(current);
    if (shadow) stack[stack.length++] = shadow;
    if (isNativeCssNode(current) ? privateBaseLeaf(current) : !treeIntrinsics && current.__kids === null && current.__idx < 0) continue;
    if (!shadowDocumentOf(baseOwner(current)) && baseChildrenEmpty(current)) continue;
    const kids = children(current);
    for (let i = kids.length - 1; i >= 0; i--) stack[stack.length++] = kids[i];
  }
  return false;
}

function changedBaseChildren(node) {
  if (isNativeCssNode(node) ? privateBaseLeaf(node) : !treeIntrinsics && node.__kids === null && node.__idx < 0) return false;
  if (!shadowDocumentOf(baseOwner(node)) && baseChildrenEmpty(node)) return false;
  const kids = children(node);
  for (let i = 0; i < kids.length; i++) if (containsChangedBase(kids[i])) return true;
  return false;
}

function frozenBaseURL(base, doc) {
  const fallback = isNativeCssNode(doc) ? privateDocumentURL(doc) : documentURL(doc);
  if(typeof fallback!=='string') throw new TypeError('Document URL not resolved before base mutation');
  const parsed = parseURL(readBaseAttribute(base), fallback);
  if (!parsed) return 'about:blank';
  const protocol = apply(baseURLProtocol, parsed, []);
  return protocol !== 'data:' && protocol !== 'javascript:' ? apply(baseURLHref, parsed, []) : fallback;
}

// Called by mutation paths before custom-element reactions, never by URL reads.
// Chromium refreshes it for connected HTML base insertions/removals and
// href/target mutations, including changes to an inactive base.
export function refreshDocumentBase(doc) {
  const base = firstBase(doc, true);
  apply(baseWeakSet, documentBases, [doc, { base, url: base && !apply(baseRegexTest, /^[\t\n\f\r ]*$/, [readBaseAttribute(base)]) ? frozenBaseURL(base, doc) : null }]);
}

export function initializeDocumentBase(doc) {
  apply(baseWeakDelete, documentBases, [doc]);
  // Preserve lazy inflation for the usual base-free parsed document.
  if (isNativeCssNode(doc) ? privateBaseInitialNoBase(doc) : !doc.__buf.soa.tagNames.includes('base')) return;
  if(isNativeCssNode(doc)) resolveWindowDocumentURL(doc);
  refreshDocumentBase(doc);
}

export function anyPendingDocumentBaseURL() { return anyPendingWindowDocumentURL(); }
export function unresolvedDocumentBaseURL(target) { return anyPendingWindowDocumentURL() && isNativeCssNode(target) && typeof privateDocumentURL(baseOwner(target))!=='string'; }
export function prepareDocumentBaseMutation(target,added,removed) {
  if(!anyPendingWindowDocumentURL() || !isNativeCssNode(target)) return false;
  const doc=baseOwner(target);
  if(typeof privateDocumentURL(doc)==='string' || !connectedBaseMutation(target)) return false;
  if(!baseChanged(added) && !(removed===true ? changedBaseChildren(target) : baseChanged(removed))) return false;
  resolveWindowDocumentURL(doc);
  if(baseOwner(target)!==doc) throw new TypeError('Base owner changed during URL conversion');
  return true;
}
export function prepareDocumentBaseAttribute(target,name,namespace=null) {
  if(namespace!==null || (name!=='href' && name!=='target') || !baseElement(target)) return false;
  return prepareDocumentBaseMutation(target,target,null);
}

export function removedDocumentBaseChildren(target) {
  return connectedBaseMutation(target) && changedBaseChildren(target);
}

export function documentBaseTreeChanged(target, added, removed) {
  const doc = baseOwner(target);
  if (!connectedBaseMutation(target)) return;
  if (removed === true || baseChanged(added) || baseChanged(removed)) refreshDocumentBase(doc);
}

function baseChanged(nodes) {
  if (!nodes) return false;
  if (!baseIsArray(nodes)) return containsChangedBase(nodes);
  for (let i = 0; i < nodes.length; i++) if (containsChangedBase(nodes[i])) return true;
  return false;
}

export function documentBaseAttributeChanged(target, name, namespace=null) {
  if (namespace!==null || !baseElement(target)) return;
  if (name !== 'href' && name !== 'target') return;
  if (rootOf(target) === baseOwner(target)) refreshDocumentBase(baseOwner(target));
}

export function documentBaseURL(doc) {
  const cached = apply(baseWeakGet, documentBases, [doc]);
  if (cached?.base) return cached.url ?? documentURL(doc);
  return apply(baseWeakGet, documentBaseOverrides, [doc]) ?? documentURL(doc);
}

export function reflectedURL(element, attribute) {
  const raw = element.getAttribute(attribute);
  const doc = element.ownerDocument;
  if (attribute === 'action' && !raw) return documentURL(doc);
  if (raw === null) return baseElement(element) ? documentURL(doc) : '';
  const base = baseElement(element) ? documentURL(doc) : documentBaseURL(doc);
  const parsed = parseURL(raw, base);
  if (parsed) return parsed.href;
  if (attribute === 'action') return invalidAction(raw);
  return raw;
}

// Like native browser-env's invalid_form_action: Chromium retains a canonical
// serialization for invalid special URLs in form.action, unlike anchor.href.
function invalidAction(raw) {
  raw = raw.replace(/[\t\n\r]/g, '').replace(/^[\x00-\x20]+|[\x00-\x20]+$/g, '');
  const match = /^(https?|ftp|wss?):\/\/([^/?#]*)(.*)$/i.exec(raw);
  if (!match) return raw.includes(':') ? raw : '';
  if (!match[2] && !match[3]) return `${match[1].toLowerCase()}:`;
  const host = match[2].replace(/%[0-9a-f]{2}|%| |[A-Z]/gi, canonicalHostCharacter);
  const suffix = match[3];
  // Host failure must not bypass normal path/query/fragment canonicalization.
  const parsed = new URLParser(`${match[1]}://url.invalid${suffix.startsWith('/') ? '' : '/'}${suffix}`);
  return `${match[1].toLowerCase()}://${host}${parsed.pathname}${parsed.search}${parsed.hash}`;
}

function canonicalHostCharacter(character) {
  if (character === '%') return '%25';
  if (character === ' ') return '%20';
  if (character[0] !== '%') return character.toLowerCase();
  const decoded = String.fromCharCode(parseInt(character.slice(1), 16));
  return /[a-z0-9._~-]/i.test(decoded) ? decoded.toLowerCase() : character.toUpperCase();
}

function hyperlinkURL(element) {
  const raw = element.getAttribute('href');
  return raw === null ? null : parseURL(raw, documentBaseURL(element.ownerDocument));
}

export function installHyperlinkComponents(prototype) {
  Object.defineProperty(prototype, 'origin', {
    configurable: true, enumerable: true,
    get() { return hyperlinkURL(this)?.origin ?? ''; },
  });
  for (const property of ['protocol', 'username', 'password', 'host', 'hostname', 'port', 'pathname', 'search', 'hash']) {
    Object.defineProperty(prototype, property, {
      configurable: true, enumerable: true,
      get() { return hyperlinkURL(this)?.[property] ?? (property === 'protocol' ? ':' : ''); },
      set(value) {
        // Web IDL conversion can mutate/adopt this element; parse only afterward.
        const serialized = `${value}`;
        const parsed = hyperlinkURL(this);
        if (!parsed) return;
        parsed[property] = serialized;
        this.setAttribute('href', parsed.href);
      },
    });
  }
}
