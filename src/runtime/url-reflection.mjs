// A base element reflects href against the current document URL, but the
// document uses the URL frozen at the base element's lifecycle boundary.
const URLParser = globalThis.URL;
const apply = Reflect.apply;
let baseChildren, baseRoot, baseAttribute, isBaseElement, baseShadowRoot, baseShadowHost, baseShadowDocument;
export function installDocumentBaseIntrinsics(children, root, attribute, isBase, shadowRoot, shadowHost, shadowDocument) {
  baseChildren = children;
  baseRoot = root;
  baseAttribute = attribute;
  isBaseElement = isBase;
  baseShadowRoot = shadowRoot;
  baseShadowHost = shadowHost;
  baseShadowDocument = shadowDocument;
}
function readBaseAttribute(node) { return apply(baseAttribute, node, ['href']); }

export function documentURL(doc) {
  return doc.defaultView?.location?.href || 'about:blank';
}

function parseURL(value, base) {
  try { return new URLParser(value, base); } catch { return null; }
}

const documentBases = new WeakMap();

function baseInTree(node, hrefOnly) {
  if (isBaseElement(node) && (!hrefOnly || readBaseAttribute(node) !== null)) return node;
  return firstBase(node, hrefOnly);
}

function firstBase(node, hrefOnly) {
  if (baseChildrenEmpty(node)) return null;
  for (const child of apply(baseChildren, node, [])) {
    const found = baseInTree(child, hrefOnly);
    if (found) return found;
  }
  return null;
}

// Light selection and shadow-including lifecycle detection have different scopes.
function baseChildrenEmpty(node) {
  return node.__kids === null && (node.__idx < 0 || !node.ownerDocument.__buf.soa.tagNames.includes('base'));
}
function connectedBaseMutation(node) {
  const doc = node.ownerDocument;
  let root = apply(baseRoot, node, []);
  while (root !== doc) {
    const host = baseShadowHost(root);
    if (!host) return false;
    root = apply(baseRoot, host, []);
  }
  return true;
}
function containsChangedBase(node) {
  if (isBaseElement(node)) return true;
  const shadow = baseShadowRoot(node);
  if (shadow && changedBaseChildren(shadow)) return true;
  return changedBaseChildren(node);
}
function changedBaseChildren(node) {
  if (node.__kids === null && node.__idx < 0) return false;
  if (!baseShadowDocument(node.ownerDocument) && baseChildrenEmpty(node)) return false;
  for (const child of apply(baseChildren, node, [])) if (containsChangedBase(child)) return true;
  return false;
}

function frozenBaseURL(base, doc) {
  const fallback = documentURL(doc);
  const parsed = parseURL(readBaseAttribute(base), fallback);
  if (!parsed) return 'about:blank';
  return parsed.protocol !== 'data:' && parsed.protocol !== 'javascript:' ? parsed.href : fallback;
}

// Called by mutation paths before custom-element reactions, never by URL reads.
// Chromium refreshes it for connected HTML base insertions/removals and
// href/target mutations, including changes to an inactive base.
export function refreshDocumentBase(doc) {
  const base = firstBase(doc, true);
  documentBases.set(doc, { base, url: base && !/^[\t\n\f\r ]*$/.test(readBaseAttribute(base)) ? frozenBaseURL(base, doc) : null });
}

export function initializeDocumentBase(doc) {
  documentBases.delete(doc);
  // Preserve lazy inflation for the usual base-free parsed document.
  if (!doc.__buf.soa.tagNames.includes('base')) return;
  refreshDocumentBase(doc);
}

export function removedDocumentBaseChildren(target) {
  return connectedBaseMutation(target) && changedBaseChildren(target);
}

export function documentBaseTreeChanged(target, added, removed) {
  const doc = target.ownerDocument;
  if (!connectedBaseMutation(target)) return;
  if (removed === true || baseChanged(added) || baseChanged(removed)) refreshDocumentBase(doc);
}

function baseChanged(nodes) {
  const list = Array.isArray(nodes) ? nodes : nodes ? [nodes] : [];
  return list.some(containsChangedBase);
}

export function documentBaseAttributeChanged(target, name) {
  if (!isBaseElement(target)) return;
  if (name !== 'href' && name !== 'target') return;
  if (apply(baseRoot, target, []) === target.ownerDocument) refreshDocumentBase(target.ownerDocument);
}

export function documentBaseURL(doc) {
  return documentBases.get(doc)?.url ?? documentURL(doc);
}

export function reflectedURL(element, attribute) {
  const raw = element.getAttribute(attribute);
  const doc = element.ownerDocument;
  if (attribute === 'action' && !raw) return documentURL(doc);
  if (raw === null) return isBaseElement(element) ? documentURL(doc) : '';
  const base = isBaseElement(element) ? documentURL(doc) : documentBaseURL(doc);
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
